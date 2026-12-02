// SOURCE: cyclops — 4_Firmware/estim/src/lib.rs, the hold filter
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! `cyclops-estim`: the hold filter of Cyclops (#274), a Kalman filter in the tangent plane of the
//! sky (ξ, η), radians and radians per second.
//!
//! **The measurement convention** (the architect's, 2026-10-19). The gap is taken as target minus
//! aim. The measured gap is
//!
//!   z = e + p + v,   v ~ N(0, R), R given with each measurement,
//!
//! - **e**, the gap off the periodic error, moved by the drift and by the whole applied command:
//!   ė = −(d + u_eff);
//! - **d**, the drift, a random walk of density q_d;
//! - **u_eff = M·w**, the command through the mount's response: w_j, the command of column j after
//!   its pure delay L_j and its spring (κ, τ) of the step's direction ([`Response`]);
//! - **p = G·θ**, the periodic error: θ_i, the sum of the lines of motor axis i, carried to the sky
//!   by the geometric Jacobian G (2×2, from the axes to the tangent plane), given at each step.
//!
//! A line is a pair of states (c, s), c being its contribution to θ_i. It turns by k·Δφ_i, where k
//! is in cycles per motor turn and Δφ_i the **measured** increment of motor angle between two
//! steps: it does not turn with time.
//!
//! **The state**, in this order: e_ξ, e_η, d_ξ, d_η, then (c, s) of each admitted line
//! ([`GAP`], [`DRIFT`], [`line_index`]).
//!
//! **What the law receives** ([`Prediction::law`]): the total gap ê(t_a) = e + p, the drift d̂, and
//! v̂_PE(t_a) = −dp/dt, the aim's velocity due to the periodic error at the sign of d in
//! ė = −(d + u_eff), so that the law's −c·v̂_PE cancels it.
//!
//! A brick of the kernel, ring 0 (the workshop's `plans/anneaux-noyau.md`): pure and deterministic
//! (the instants are arguments; no clock, no I/O, no thread, no global state, no randomness), total
//! (every input gives a result or a typed [`Error`], never a panic, and a refused input leaves the
//! filter as it was), bounded (the memory is allocated at construction from a [`Capacity`]; a step
//! and a prediction allocate nothing). SI inside.

mod response;

use response::{Column, Settle, march};
use std::fmt;

/// A vector of the tangent plane `[ξ, η]` (rad, or rad/s), or of the two motor axes.
pub type Vector = [f64; 2];

/// A 2×2 matrix, row-major: `m[row][column]`.
pub type Matrix = [[f64; 2]; 2];

/// The most lines a filter can hold: its capacity is at most this. Two axes of the 16 lines
/// `cyclops-pec` returns at most per axis. It bounds the stack arrays of a prediction.
pub const MAX_LINES: usize = 32;

/// The largest dimension of the state: e, d and two states per line.
pub const MAX_DIMENSION: usize = 4 + 2 * MAX_LINES;

/// The indices of e_ξ and e_η in the state.
pub const GAP: [usize; 2] = [0, 1];

/// The indices of d_ξ and d_η in the state.
pub const DRIFT: [usize; 2] = [2, 3];

/// The index of the state c of the admitted line in `slot` ([`Verdict::Admitted`]); its s
/// follows it.
pub const fn line_index(slot: usize) -> usize {
    4 + 2 * slot
}

/// The least separation ρ of a line from the drift for it to become a state: one octave above
/// the drift's band (README, « The admission of a line »).
pub const SEPARATION_MIN: f64 = 2.0;

/// The separation of a line from the drift, dimensionless: ρ = k·|φ̇| / (q_d/r)^(1/4), the line's
/// angular frequency in time over the bandwidth of the steady (e, d) filter.
///
/// - `k`: cycles per motor turn; `rate`: the expected motor shaft's velocity |φ̇_i|, rad/s, so that
///   k·|φ̇| is in rad/s;
/// - `drift_density`: q_d, rad²/s³; `noise_density`: r, rad²·s.
///
/// ρ does not change with the unit of angle: q_d and r carry the same one. A line that does not
/// move in time (k·|φ̇| = 0) has ρ = 0, a constant drift (q_d = 0) gives ρ = ∞ to any other.
pub fn separation(k: f64, rate: f64, drift_density: f64, noise_density: f64) -> f64 {
    let omega = k * rate.abs();
    if omega == 0.0 {
        return 0.0;
    }
    if drift_density == 0.0 {
        return f64::INFINITY;
    }
    omega / (drift_density / noise_density).sqrt().sqrt()
}

/// A motor axis: the board's axis 1 (RA or azimuth) and axis 2 (declination or altitude).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    One,
    Two,
}

impl Axis {
    /// Its index in a [`Vector`] of the axes and in the columns of G.
    pub const fn index(self) -> usize {
        match self {
            Axis::One => 0,
            Axis::Two => 1,
        }
    }
}

/// A spring: a share κ of a step goes through a first order of time constant τ.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spring {
    /// κ, dimensionless, finite (not bound to [0, 1]: `actuator` reports what it measures).
    pub kappa: f64,
    /// τ, s, finite and > 0.
    pub tau: f64,
}

/// The mount's response to the command, as `cyclops-actuator` identifies it: column j of the
/// command reaches the axes after `delay[j]`, a step Δ of it then adds
/// Δ·[(1 − κ) + κ(1 − e^(−x/τ))], with the (κ, τ) of its column and of its direction, and the sky
/// moves by M times what arrived.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Response {
    /// M, dimensionless, finite (it is not inverted: a singular M is accepted).
    pub gain: Matrix,
    /// L_j, s, finite and ≥ 0.
    pub delay: Vector,
    /// The spring of a rising step (Δ > 0) of each column.
    pub rising: [Spring; 2],
    /// The spring of a falling step (Δ < 0) of each column.
    pub falling: [Spring; 2],
}

impl Response {
    fn springs(&self, column: usize) -> [Spring; 2] {
        [self.rising[column], self.falling[column]]
    }
}

/// A line of the periodic error, offered to the filter.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LineSpec {
    /// The motor axis whose shaft carries it.
    pub axis: Axis,
    /// k, cycles per motor turn, finite and > 0 (`cyclops-pec`'s unit).
    pub k: f64,
    /// The expected |φ̇_i| of its axis, rad/s of the motor shaft, finite and ≥ 0: an input of the
    /// admission rule only. The filter turns the line by the Δφ it is given, never by this.
    pub rate: f64,
    /// q_l, rad² of axis angle per radian of the line's phase, finite and ≥ 0: the random walk of
    /// its (c, s), each gaining the variance q_l·k·|Δφ_i| per step. Its amplitude and phase change
    /// with the shaft's travel (another tooth, another stretch of belt), not with the clock.
    pub density: f64,
}

/// What the filter is told of the mount and of its noises.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Model<'a> {
    /// q_d, rad²/s³, finite and ≥ 0: d gains the variance q_d·h in h seconds.
    pub drift_density: f64,
    /// r, rad²·s, finite and > 0: a **nominal** density of the measurement noise, σ² of a
    /// measurement times the nominal interval between two (0.3″ at 5 Hz: (0.3″)²·0.2 s). An input
    /// of the admission rule only: each measurement brings its own R.
    pub noise_density: f64,
    /// The Mahalanobis distance beyond which a measurement is rejected, finite and > 0: rejected
    /// when its NIS exceeds `gate²`. Under the model, an honest measurement is rejected with the
    /// probability e^(−gate²/2) (χ² of two degrees).
    pub gate: f64,
    pub response: Response,
    /// The lines offered, at most [`Capacity::lines`]. Each is admitted or refused by the rule
    /// ([`Verdict`]).
    pub lines: &'a [LineSpec],
}

/// The prior of a state entering the filter: zero mean, these standard deviations.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Prior {
    /// σ of e at the start, rad, finite and > 0.
    pub gap: f64,
    /// σ of d at the start, rad/s, finite and > 0.
    pub drift: f64,
    /// σ of c and of s of a line entering the filter, rad, finite and > 0.
    pub line: f64,
}

/// The bounds fixed at construction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Capacity {
    /// The most lines offered, at most [`MAX_LINES`].
    pub lines: usize,
    /// The most changes of command in transit through the delay of one column. A change that
    /// finds the ring full is refused ([`Error::DelayFull`]).
    pub delay_depth: usize,
}

/// Where the filter starts: an instant, the command in force there, established (the spring at
/// rest, nothing in transit), and the geometry there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Start {
    /// s.
    pub t: f64,
    /// rad/s, sky frame.
    pub command: Vector,
    /// G, from the axes to the tangent plane, dimensionless.
    pub geometry: Matrix,
}

/// A measured gap.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Measurement {
    /// z, the total gap (target minus aim), rad.
    pub z: Vector,
    /// R, rad², exactly symmetric and positive definite: it comes from the measurement (the
    /// dispersion of the registration's stars), not from a model.
    pub covariance: Matrix,
}

/// One step of the filter.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Input {
    /// The instant, s, after the previous step's: the steps may be irregular.
    pub t: f64,
    /// The command applied from this instant on (rad/s, sky frame), feedback and feedforward
    /// together: the mount does not tell them apart. It holds until the next step.
    pub command: Vector,
    /// Δφ, the measured increment of each motor shaft's angle since the previous step, rad.
    pub angle: Vector,
    /// G at this instant. It may be singular: what it hides is not learnt (README).
    pub geometry: Matrix,
    /// A measurement dated at this instant, if any.
    pub measurement: Option<Measurement>,
    /// Per motor axis: it crosses its backlash, or it is clipped. Learning d, and the lines of a
    /// frozen axis, stops; the prediction goes on.
    pub freeze: [bool; 2],
}

/// A planned step, for [`Filter::predict`]: as an [`Input`], the expected Δφ and G instead of the
/// measured ones, and no measurement.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Planned {
    /// s, increasing from the filter's instant; the last one is t_a.
    pub t: f64,
    /// The command planned from this instant on, rad/s.
    pub command: Vector,
    /// The expected Δφ since the previous planned instant (or the filter's), rad.
    pub angle: Vector,
    /// The expected G at this instant.
    pub geometry: Matrix,
}

/// The innovation of a measurement.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Innovation {
    /// ν = z − (ê + p̂), rad.
    pub nu: Vector,
    /// S, its covariance, rad².
    pub covariance: Matrix,
    /// νᵀS⁻¹ν, χ² of two degrees under the model.
    pub nis: f64,
}

/// What became of a step's measurement.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Outcome {
    NoMeasurement,
    Accepted(Innovation),
    /// The NIS exceeded `gate²`: the measurement did not enter the state.
    Rejected(Innovation),
}

/// Why a line was refused.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Refusal {
    /// Its separation from the drift ([`separation`]) is under [`SEPARATION_MIN`].
    NotSeparable { ratio: f64 },
}

/// What the admission rule decided for an offered line, in the order offered.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Verdict {
    /// The line is a state: its (c, s) are at [`line_index`]`(slot)`.
    Admitted {
        slot: usize,
        ratio: f64,
    },
    Refused(Refusal),
}

/// The propagation of the filter to t_a.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Prediction {
    /// t_a, s.
    pub t: f64,
    /// e(t_a), the gap off the periodic error, rad.
    pub gap: Vector,
    /// p(t_a) = G(t_a)·θ(t_a), the periodic error's share of the gap, rad.
    pub periodic: Vector,
    /// d(t_a), rad/s.
    pub drift: Vector,
    /// v̂_PE(t_a) = −dp/dt at t_a, rad/s (README, « What the law receives »).
    pub pe_velocity: Vector,
    /// The joint covariance of (e_ξ, e_η, p_ξ, p_η, d_ξ, d_η, v_ξ, v_η), in their units.
    pub covariance: [[f64; 8]; 8],
}

/// The three quantities the law u = M̂⁻¹[DZ(ê(t_a))/T_c − d̂ − c·v̂_PE(t_a)] takes, as it takes them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LawInputs {
    /// ê(t_a) = e + p, the total predicted gap, rad: what the feedback cancels.
    pub gap: Vector,
    /// d̂, rad/s.
    pub drift: Vector,
    /// v̂_PE(t_a) = −dp/dt, rad/s.
    pub pe_velocity: Vector,
    /// The joint covariance of (ê_ξ, ê_η, d̂_ξ, d̂_η, v̂_ξ, v̂_η).
    pub covariance: [[f64; 6]; 6],
}

impl Prediction {
    /// The three quantities of the law, with their joint covariance.
    pub fn law(&self) -> LawInputs {
        // (ê, d̂, v̂) = L·(e, p, d, v), ê = e + p.
        let mut map = [[0.0; 8]; 6];
        for r in 0..2 {
            map[r][r] = 1.0;
            map[r][2 + r] = 1.0;
            map[2 + r][4 + r] = 1.0;
            map[4 + r][6 + r] = 1.0;
        }
        let c = &self.covariance;
        let mut covariance = [[0.0; 6]; 6];
        for (a, row) in covariance.iter_mut().enumerate() {
            for (b, out) in row.iter_mut().enumerate() {
                let mut sum = 0.0;
                for (i, &li) in map[a].iter().enumerate() {
                    if li != 0.0 {
                        for (j, &lj) in map[b].iter().enumerate() {
                            sum += li * c[i][j] * lj;
                        }
                    }
                }
                *out = sum;
            }
        }
        LawInputs {
            gap: [
                self.gap[0] + self.periodic[0],
                self.gap[1] + self.periodic[1],
            ],
            drift: self.drift,
            pe_velocity: self.pe_velocity,
            covariance,
        }
    }
}

/// A quantity of the inputs, named by a refusal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quantity {
    Time,
    Command,
    AngleIncrement,
    Geometry,
    Measurement,
    MeasurementCovariance,
    DriftDensity,
    NoiseDensity,
    Gate,
    Gain,
    Delay,
    Kappa,
    Tau,
    /// k of the offered line at this index.
    Wavenumber(usize),
    /// The expected rate of the offered line at this index.
    Rate(usize),
    /// q_l of the offered line at this index.
    LineDensity(usize),
    PriorGap,
    PriorDrift,
    PriorLine,
}

/// Why an input is refused. A refused input leaves the filter as it was.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Error {
    /// NaN or an infinity.
    NotFinite(Quantity),
    /// Finite, outside its domain: k ≤ 0, r ≤ 0, τ ≤ 0, a delay, a density or a rate < 0, a gate
    /// or a prior ≤ 0.
    OutOfDomain(Quantity),
    /// The step's instant is not after the previous one (a step of zero or negative length).
    TimeNotIncreasing { previous: f64, t: f64 },
    /// R is not exactly symmetric.
    CovarianceNotSymmetric,
    /// R is not positive definite.
    CovarianceNotPositiveDefinite,
    /// More lines offered than the capacity, or a capacity over [`MAX_LINES`].
    TooManyLines { given: usize, capacity: usize },
    /// The memory a capacity asks for cannot be had.
    CapacityTooLarge,
    /// A change of command of this column finds its delay's ring full.
    DelayFull { column: usize, depth: usize },
    /// A prediction needs at least one planned step: its last one is t_a.
    EmptyPlan,
    /// A result is not finite: the inputs, each finite, are too large together.
    Overflow,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::NotFinite(q) => write!(f, "{q:?} is not finite"),
            Error::OutOfDomain(q) => write!(f, "{q:?} is outside its domain"),
            Error::TimeNotIncreasing { previous, t } => {
                write!(f, "the instant {t} s is not after {previous} s")
            }
            Error::CovarianceNotSymmetric => write!(f, "R is not exactly symmetric"),
            Error::CovarianceNotPositiveDefinite => write!(f, "R is not positive definite"),
            Error::TooManyLines { given, capacity } => {
                write!(f, "{given} lines for a capacity of {capacity}")
            }
            Error::CapacityTooLarge => write!(f, "the capacity asks for more memory than there is"),
            Error::DelayFull { column, depth } => {
                write!(f, "column {column}: {depth} changes already in transit")
            }
            Error::EmptyPlan => write!(f, "a prediction needs at least one planned step"),
            Error::Overflow => write!(f, "a result is not finite"),
        }
    }
}

impl std::error::Error for Error {}

fn finite(x: f64, q: Quantity) -> Result<f64, Error> {
    if x.is_finite() {
        Ok(x)
    } else {
        Err(Error::NotFinite(q))
    }
}

fn finite_vector(v: &Vector, q: Quantity) -> Result<(), Error> {
    for &x in v {
        finite(x, q)?;
    }
    Ok(())
}

fn finite_matrix(m: &Matrix, q: Quantity) -> Result<(), Error> {
    for row in m {
        finite_vector(row, q)?;
    }
    Ok(())
}

/// `x > 0` (strictly), finite.
fn positive(x: f64, q: Quantity) -> Result<(), Error> {
    if finite(x, q)? > 0.0 {
        Ok(())
    } else {
        Err(Error::OutOfDomain(q))
    }
}

/// `x ≥ 0`, finite.
fn non_negative(x: f64, q: Quantity) -> Result<(), Error> {
    if finite(x, q)? >= 0.0 {
        Ok(())
    } else {
        Err(Error::OutOfDomain(q))
    }
}

fn check_measurement(m: &Measurement) -> Result<(), Error> {
    finite_vector(&m.z, Quantity::Measurement)?;
    let r = &m.covariance;
    finite_matrix(r, Quantity::MeasurementCovariance)?;
    if r[0][1] != r[1][0] {
        return Err(Error::CovarianceNotSymmetric);
    }
    if !(r[0][0] > 0.0 && r[0][0] * r[1][1] - r[0][1] * r[0][1] > 0.0) {
        return Err(Error::CovarianceNotPositiveDefinite);
    }
    Ok(())
}

fn check_model(model: &Model, capacity: usize) -> Result<(), Error> {
    non_negative(model.drift_density, Quantity::DriftDensity)?;
    positive(model.noise_density, Quantity::NoiseDensity)?;
    positive(model.gate, Quantity::Gate)?;
    let response = &model.response;
    finite_matrix(&response.gain, Quantity::Gain)?;
    for column in 0..2 {
        non_negative(response.delay[column], Quantity::Delay)?;
        for spring in [response.rising[column], response.falling[column]] {
            finite(spring.kappa, Quantity::Kappa)?;
            positive(spring.tau, Quantity::Tau)?;
        }
    }
    if model.lines.len() > capacity {
        return Err(Error::TooManyLines {
            given: model.lines.len(),
            capacity,
        });
    }
    for (i, line) in model.lines.iter().enumerate() {
        positive(line.k, Quantity::Wavenumber(i))?;
        non_negative(line.rate, Quantity::Rate(i))?;
        non_negative(line.density, Quantity::LineDensity(i))?;
    }
    Ok(())
}

/// A line admitted as a state.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Line {
    axis: usize,
    k: f64,
    density: f64,
}

/// A vector of `len` zeros, or [`Error::CapacityTooLarge`] instead of aborting.
fn zeros<T: Copy>(len: usize, zero: T) -> Result<Vec<T>, Error> {
    let mut v = Vec::new();
    v.try_reserve_exact(len)
        .map_err(|_| Error::CapacityTooLarge)?;
    v.resize(len, zero);
    Ok(v)
}

/// The hold filter. See the crate's documentation and its README.
#[derive(Clone, Debug)]
pub struct Filter {
    // What it was told.
    drift_density: f64,
    gate: f64,
    response: Response,
    prior: Prior,
    capacity: usize,
    lines: Vec<Line>,
    verdicts: Vec<Verdict>,
    // Its state.
    t: f64,
    geometry: Matrix,
    columns: [Column; 2],
    n: usize,
    x: Vec<f64>,
    p: Vec<f64>,
    // Its scratch, the size of the largest state, so that a step allocates nothing.
    x1: Vec<f64>,
    p1: Vec<f64>,
    p2: Vec<f64>,
    pht: Vec<[f64; 2]>,
    gain: Vec<[f64; 2]>,
    bht: Vec<[f64; 2]>,
}

impl Filter {
    /// A filter at `start`, with the lines of `model` the rule admits ([`Filter::verdicts`]).
    pub fn new(
        capacity: Capacity,
        model: &Model,
        prior: Prior,
        start: Start,
    ) -> Result<Filter, Error> {
        if capacity.lines > MAX_LINES {
            return Err(Error::TooManyLines {
                given: capacity.lines,
                capacity: MAX_LINES,
            });
        }
        positive(prior.gap, Quantity::PriorGap)?;
        positive(prior.drift, Quantity::PriorDrift)?;
        positive(prior.line, Quantity::PriorLine)?;
        finite(start.t, Quantity::Time)?;
        finite_vector(&start.command, Quantity::Command)?;
        finite_matrix(&start.geometry, Quantity::Geometry)?;
        check_model(model, capacity.lines)?;
        let dimension = 4 + 2 * capacity.lines;
        let square = dimension * dimension;
        let ring = |_| zeros(capacity.delay_depth, (0.0, 0.0));
        let mut lines = Vec::new();
        lines
            .try_reserve_exact(capacity.lines)
            .map_err(|_| Error::CapacityTooLarge)?;
        let mut verdicts = Vec::new();
        verdicts
            .try_reserve_exact(capacity.lines)
            .map_err(|_| Error::CapacityTooLarge)?;
        let mut filter = Filter {
            drift_density: model.drift_density,
            gate: model.gate,
            response: model.response,
            prior,
            capacity: capacity.lines,
            lines,
            verdicts,
            t: start.t,
            geometry: start.geometry,
            columns: [
                Column::new(start.command[0], capacity.delay_depth, ring(0)?),
                Column::new(start.command[1], capacity.delay_depth, ring(1)?),
            ],
            n: 4,
            x: zeros(dimension, 0.0)?,
            p: zeros(square, 0.0)?,
            x1: zeros(dimension, 0.0)?,
            p1: zeros(square, 0.0)?,
            p2: zeros(square, 0.0)?,
            pht: zeros(dimension, [0.0; 2])?,
            gain: zeros(dimension, [0.0; 2])?,
            bht: zeros(dimension, [0.0; 2])?,
        };
        for r in 0..2 {
            filter.p[GAP[r] * 4 + GAP[r]] = prior.gap * prior.gap;
            filter.p[DRIFT[r] * 4 + DRIFT[r]] = prior.drift * prior.drift;
        }
        filter.admit(model);
        Ok(filter)
    }

    /// Changes the model: the noises, the gate, the response, the lines. The rule is applied
    /// again to every line offered. An admitted line that was already a state (same axis, same k,
    /// bit for bit) keeps its state and covariance; a new one enters at the prior; a line no
    /// longer admitted leaves the state, marginalised. The changes in transit keep the instants
    /// they were sent at and arrive after the new delay; the deficits of the springs decay with the
    /// new τ. e, d and their covariance are kept.
    pub fn reconfigure(&mut self, model: &Model) -> Result<(), Error> {
        check_model(model, self.capacity)?;
        self.drift_density = model.drift_density;
        self.gate = model.gate;
        self.response = model.response;
        self.admit(model);
        Ok(())
    }

    /// Applies the rule to the lines of a checked model and rebuilds the state around them.
    fn admit(&mut self, model: &Model) {
        let old_lines = self.lines.clone();
        let old_n = self.n;
        let mut used = [false; MAX_LINES];
        // map[slot] = the old slot of the same line, if any.
        let mut map = [None; MAX_LINES];
        self.lines.clear();
        self.verdicts.clear();
        for spec in model.lines {
            let ratio = separation(spec.k, spec.rate, model.drift_density, model.noise_density);
            if ratio >= SEPARATION_MIN {
                let slot = self.lines.len();
                let axis = spec.axis.index();
                map[slot] = old_lines.iter().enumerate().position(|(o, line)| {
                    !used[o] && line.axis == axis && line.k.to_bits() == spec.k.to_bits()
                });
                if let Some(o) = map[slot] {
                    used[o] = true;
                }
                self.lines.push(Line {
                    axis,
                    k: spec.k,
                    density: spec.density,
                });
                self.verdicts.push(Verdict::Admitted { slot, ratio });
            } else {
                self.verdicts
                    .push(Verdict::Refused(Refusal::NotSeparable { ratio }));
            }
        }
        let n = 4 + 2 * self.lines.len();
        let old = |i: usize| -> Option<usize> {
            if i < 4 {
                Some(i)
            } else {
                map[(i - 4) / 2].map(|o| line_index(o) + (i - 4) % 2)
            }
        };
        let line_variance = self.prior.line * self.prior.line;
        for i in 0..n {
            self.x1[i] = old(i).map_or(0.0, |o| self.x[o]);
            for j in 0..n {
                self.p1[i * n + j] = match (old(i), old(j)) {
                    (Some(a), Some(b)) => self.p[a * old_n + b],
                    _ if i == j => line_variance,
                    _ => 0.0,
                };
            }
        }
        self.n = n;
        self.x[..n].copy_from_slice(&self.x1[..n]);
        self.p[..n * n].copy_from_slice(&self.p1[..n * n]);
    }

    /// The verdict of each line offered, in the order offered.
    pub fn verdicts(&self) -> &[Verdict] {
        &self.verdicts
    }

    /// The instant of the last step (or of the start), s.
    pub fn time(&self) -> f64 {
        self.t
    }

    /// The dimension of the state: 4 plus two per admitted line.
    pub fn dimension(&self) -> usize {
        self.n
    }

    /// The state's mean, in the order of the crate's documentation.
    pub fn mean(&self) -> &[f64] {
        &self.x[..self.n]
    }

    /// The state's covariance, row-major, `dimension()²` entries, exactly symmetric.
    pub fn covariance(&self) -> &[f64] {
        &self.p[..self.n * self.n]
    }

    /// One step: the prediction from the previous instant to `input.t`, under the commands in
    /// force; the update by the measurement, if any and not rejected; then `input.command` is
    /// applied from `input.t` on.
    pub fn step(&mut self, input: &Input) -> Result<Outcome, Error> {
        // The checks, before anything changes.
        let t1 = finite(input.t, Quantity::Time)?;
        if t1 <= self.t {
            return Err(Error::TimeNotIncreasing {
                previous: self.t,
                t: t1,
            });
        }
        finite_vector(&input.command, Quantity::Command)?;
        finite_vector(&input.angle, Quantity::AngleIncrement)?;
        finite_matrix(&input.geometry, Quantity::Geometry)?;
        if let Some(m) = &input.measurement {
            check_measurement(m)?;
        }
        let h = t1 - self.t;
        if !h.is_finite() {
            return Err(Error::Overflow);
        }

        // The response over (t, t1], on copies.
        let mut settle = [self.columns[0].settle, self.columns[1].settle];
        let mut integral = [0.0; 2];
        let mut applied = [0; 2];
        for (j, column) in self.columns.iter().enumerate() {
            let delay = self.response.delay[j];
            (integral[j], applied[j]) = march(
                &mut settle[j],
                &self.response.springs(j),
                self.t,
                t1,
                column.pending().map(|(sent, value)| (sent + delay, value)),
            );
        }
        for (j, column) in self.columns.iter().enumerate() {
            let changes = input.command[j] != column.sent;
            let room = column.in_transit() - applied[j] < column.depth();
            if changes && self.response.delay[j] > 0.0 && !room {
                return Err(Error::DelayFull {
                    column: j,
                    depth: column.depth(),
                });
            }
        }

        // The prediction, into the scratch.
        let n = self.n;
        let m = self.response.gain;
        let x1 = &mut self.x1[..n];
        x1.copy_from_slice(&self.x[..n]);
        for r in 0..2 {
            x1[GAP[r]] -= h * self.x[DRIFT[r]] + m[r][0] * integral[0] + m[r][1] * integral[1];
        }
        for (slot, line) in self.lines.iter().enumerate() {
            let (sin, cos) = (line.k * input.angle[line.axis]).sin_cos();
            let (c, s) = (line_index(slot), line_index(slot) + 1);
            (x1[c], x1[s]) = (cos * x1[c] - sin * x1[s], sin * x1[c] + cos * x1[s]);
        }
        let p1 = &mut self.p1[..n * n];
        p1.copy_from_slice(&self.p[..n * n]);
        propagate(p1, n, h, self.drift_density, &self.lines, &input.angle);

        // The update.
        let outcome = match &input.measurement {
            None => Outcome::NoMeasurement,
            Some(measurement) => update(
                Update {
                    x: &mut *x1,
                    p: &mut *p1,
                    b: &mut self.p2[..n * n],
                    pht: &mut self.pht[..n],
                    gain: &mut self.gain[..n],
                    bht: &mut self.bht[..n],
                    n,
                    lines: &self.lines,
                    gate: self.gate,
                },
                &input.geometry,
                measurement,
                &input.freeze,
            )?,
        };
        if !(x1.iter().all(|v| v.is_finite()) && p1.iter().all(|v| v.is_finite())) {
            return Err(Error::Overflow);
        }

        // The commit.
        self.x[..n].copy_from_slice(x1);
        self.p[..n * n].copy_from_slice(p1);
        for (j, column) in self.columns.iter_mut().enumerate() {
            column.settle = settle[j];
            column.consume(applied[j]);
            let value = input.command[j];
            if value != column.sent {
                if self.response.delay[j] > 0.0 {
                    column.push(t1, value);
                } else {
                    // No delay: the change arrives now, its spring starts now.
                    let springs = self.response.springs(j);
                    march(
                        &mut column.settle,
                        &springs,
                        t1,
                        t1,
                        [(t1, value)].into_iter(),
                    );
                    column.sent = value;
                }
            }
        }
        self.t = t1;
        self.geometry = input.geometry;
        Ok(outcome)
    }

    /// The propagation to t_a, the last planned instant, under the planned commands, Δφ and G. The
    /// filter does not change.
    pub fn predict(&self, plan: &[Planned]) -> Result<Prediction, Error> {
        let Some(last) = plan.last() else {
            return Err(Error::EmptyPlan);
        };
        let mut previous = self.t;
        for planned in plan {
            let t = finite(planned.t, Quantity::Time)?;
            if t <= previous {
                return Err(Error::TimeNotIncreasing { previous, t });
            }
            previous = t;
            finite_vector(&planned.command, Quantity::Command)?;
            finite_vector(&planned.angle, Quantity::AngleIncrement)?;
            finite_matrix(&planned.geometry, Quantity::Geometry)?;
        }
        let t_a = last.t;
        let span = t_a - self.t;

        // ∫ w over [t, t_a]: the changes in transit, then the planned ones, in order of arrival.
        let mut integral = [0.0; 2];
        for (j, column) in self.columns.iter().enumerate() {
            let delay = self.response.delay[j];
            let mut settle: Settle = column.settle;
            let mut sent = column.sent;
            let planned = plan.iter().filter_map(move |planned| {
                let value = planned.command[j];
                let change = value != sent;
                sent = value;
                change.then_some((planned.t + delay, value))
            });
            integral[j] = march(
                &mut settle,
                &self.response.springs(j),
                self.t,
                t_a,
                column
                    .pending()
                    .map(|(at, value)| (at + delay, value))
                    .chain(planned),
            )
            .0;
        }

        // The shafts' travel, and the rates and dG/dt over the last planned interval.
        let mut travel = [0.0; 2];
        let mut path = [0.0; 2];
        for planned in plan {
            for a in 0..2 {
                travel[a] += planned.angle[a];
                path[a] += planned.angle[a].abs();
            }
        }
        let (t_before, g_before) = match plan.len() {
            1 => (self.t, self.geometry),
            len => (plan[len - 2].t, plan[len - 2].geometry),
        };
        let h_last = t_a - t_before;
        let g = last.geometry;
        let mut rate = [0.0; 2];
        let mut g_dot = [[0.0; 2]; 2];
        for a in 0..2 {
            rate[a] = last.angle[a] / h_last;
            for r in 0..2 {
                g_dot[r][a] = (g[r][a] - g_before[r][a]) / h_last;
            }
        }

        // W: the outputs (e, p, d, v) at t_a as linear functions of today's state.
        let n = self.n;
        let mut w = [[0.0; MAX_DIMENSION]; 8];
        for r in 0..2 {
            w[r][GAP[r]] = 1.0;
            w[r][DRIFT[r]] = -span;
            w[4 + r][DRIFT[r]] = 1.0;
        }
        for (slot, line) in self.lines.iter().enumerate() {
            let a = line.axis;
            let (sin, cos) = (line.k * travel[a]).sin_cos();
            let (c, s) = (line_index(slot), line_index(slot) + 1);
            let speed = line.k * rate[a];
            for r in 0..2 {
                // p_r gets G·c(t_a), c(t_a) = cos·c − sin·s.
                w[2 + r][c] = g[r][a] * cos;
                w[2 + r][s] = -g[r][a] * sin;
                // v_r = −(Ġ·c(t_a) − G·k·φ̇·s(t_a)), s(t_a) = sin·c + cos·s.
                w[6 + r][c] = -g_dot[r][a] * cos + g[r][a] * speed * sin;
                w[6 + r][s] = g_dot[r][a] * sin + g[r][a] * speed * cos;
            }
        }
        let mut mean = [0.0; 8];
        for (o, row) in w.iter().enumerate() {
            mean[o] = row[..n].iter().zip(self.mean()).map(|(a, b)| a * b).sum();
        }
        let m = self.response.gain;
        for r in 0..2 {
            mean[r] -= m[r][0] * integral[0] + m[r][1] * integral[1];
        }

        // W·P·Wᵀ.
        let p = self.covariance();
        let mut pw = [[0.0; MAX_DIMENSION]; 8];
        for (o, out) in pw.iter_mut().enumerate() {
            for (i, cell) in out[..n].iter_mut().enumerate() {
                *cell = p[i * n..(i + 1) * n]
                    .iter()
                    .zip(&w[o][..n])
                    .map(|(a, b)| a * b)
                    .sum();
            }
        }
        let mut covariance = [[0.0; 8]; 8];
        for a in 0..8 {
            for b in 0..8 {
                covariance[a][b] = w[a][..n].iter().zip(&pw[b][..n]).map(|(x, y)| x * y).sum();
            }
        }

        // The process noise over the span, at t_a. (e, d): the integrated random walk over the
        // whole span. The lines: isotropic, so the turns in between do not matter.
        let q = self.drift_density;
        for r in 0..2 {
            covariance[r][r] += q * span * span * span / 3.0;
            covariance[r][4 + r] -= q * span * span / 2.0;
            covariance[4 + r][r] -= q * span * span / 2.0;
            covariance[4 + r][4 + r] += q * span;
        }
        for line in &self.lines {
            let a = line.axis;
            let noise = line.density * line.k * path[a];
            let speed = line.k * rate[a];
            for r in 0..2 {
                for s in 0..2 {
                    let (gr, gs) = (g[r][a], g[s][a]);
                    let (dr, ds) = (g_dot[r][a], g_dot[s][a]);
                    covariance[2 + r][2 + s] += noise * gr * gs;
                    covariance[2 + r][6 + s] -= noise * gr * ds;
                    covariance[6 + s][2 + r] -= noise * gr * ds;
                    covariance[6 + r][6 + s] += noise * (dr * ds + gr * gs * speed * speed);
                }
            }
        }
        symmetrize_fixed(&mut covariance);

        let prediction = Prediction {
            t: t_a,
            gap: [mean[0], mean[1]],
            periodic: [mean[2], mean[3]],
            drift: [mean[4], mean[5]],
            pe_velocity: [mean[6], mean[7]],
            covariance,
        };
        if mean.iter().all(|v| v.is_finite()) && covariance.iter().flatten().all(|v| v.is_finite())
        {
            Ok(prediction)
        } else {
            Err(Error::Overflow)
        }
    }
}

/// P ← F·P·Fᵀ + Q over one step of `h` seconds and the shafts' increments `angle`.
fn propagate(p: &mut [f64], n: usize, h: f64, q: f64, lines: &[Line], angle: &Vector) {
    let rotations = |slot: usize| {
        let line: &Line = &lines[slot];
        (line.k * angle[line.axis]).sin_cos()
    };
    // Rows: e_r ← e_r − h·d_r; (c, s) ← R·(c, s).
    for r in 0..2 {
        let (e, d) = (GAP[r] * n, DRIFT[r] * n);
        for j in 0..n {
            p[e + j] -= h * p[d + j];
        }
    }
    for slot in 0..lines.len() {
        let (sin, cos) = rotations(slot);
        let (c, s) = (line_index(slot) * n, (line_index(slot) + 1) * n);
        for j in 0..n {
            (p[c + j], p[s + j]) = (
                cos * p[c + j] - sin * p[s + j],
                sin * p[c + j] + cos * p[s + j],
            );
        }
    }
    // Columns, the same.
    for i in 0..n {
        let row = &mut p[i * n..(i + 1) * n];
        for r in 0..2 {
            row[GAP[r]] -= h * row[DRIFT[r]];
        }
        for slot in 0..lines.len() {
            let (sin, cos) = rotations(slot);
            let (c, s) = (line_index(slot), line_index(slot) + 1);
            (row[c], row[s]) = (cos * row[c] - sin * row[s], sin * row[c] + cos * row[s]);
        }
    }
    // Q. (e, d) on each sky axis: d gains q·h; e = −∫d gains q·h³/3, their covariance −q·h²/2.
    for r in 0..2 {
        let (e, d) = (GAP[r], DRIFT[r]);
        p[e * n + e] += q * h * h * h / 3.0;
        p[e * n + d] -= q * h * h / 2.0;
        p[d * n + e] -= q * h * h / 2.0;
        p[d * n + d] += q * h;
    }
    for (slot, line) in lines.iter().enumerate() {
        let noise = line.density * line.k * angle[line.axis].abs();
        for i in [line_index(slot), line_index(slot) + 1] {
            p[i * n + i] += noise;
        }
    }
    symmetrize(p, n);
}

/// The buffers and the parameters of an update.
struct Update<'a> {
    x: &'a mut [f64],
    p: &'a mut [f64],
    b: &'a mut [f64],
    pht: &'a mut [[f64; 2]],
    gain: &'a mut [[f64; 2]],
    bht: &'a mut [[f64; 2]],
    n: usize,
    lines: &'a [Line],
    gate: f64,
}

/// M·Hᵀ for a matrix M given by rows (`row(i)` is its row i), H = [I₂, 0₂, G·selection].
fn times_ht(m: &[f64], n: usize, lines: &[Line], g: &Matrix, out: &mut [[f64; 2]]) {
    for (i, cell) in out.iter_mut().enumerate() {
        let row = &m[i * n..(i + 1) * n];
        for r in 0..2 {
            let mut sum = row[GAP[r]];
            for (slot, line) in lines.iter().enumerate() {
                sum += g[r][line.axis] * row[line_index(slot)];
            }
            cell[r] = sum;
        }
    }
}

/// The measurement update, in the Joseph form: P ← (I − KH)·P·(I − KH)ᵀ + K·R·Kᵀ, which stays
/// symmetric positive definite for any gain K — the frozen rows of K are zero, so K is not the
/// optimal gain then.
// The indices of the 2×2 blocks are the formulas' own.
#[allow(clippy::needless_range_loop)]
fn update(
    u: Update,
    g: &Matrix,
    measurement: &Measurement,
    freeze: &[bool; 2],
) -> Result<Outcome, Error> {
    let n = u.n;
    // P·Hᵀ, H·x, S = H·P·Hᵀ + R.
    times_ht(u.p, n, u.lines, g, u.pht);
    let mut predicted = [0.0; 2];
    let mut s = measurement.covariance;
    for r in 0..2 {
        predicted[r] = u.x[GAP[r]];
        for c in 0..2 {
            s[r][c] += u.pht[GAP[r]][c];
        }
        for (slot, line) in u.lines.iter().enumerate() {
            predicted[r] += g[r][line.axis] * u.x[line_index(slot)];
            for c in 0..2 {
                s[r][c] += g[r][line.axis] * u.pht[line_index(slot)][c];
            }
        }
    }
    let off = (s[0][1] + s[1][0]) / 2.0;
    s[0][1] = off;
    s[1][0] = off;
    let det = s[0][0] * s[1][1] - off * off;
    if !(det > 0.0 && s[0][0] > 0.0 && det.is_finite()) {
        return Err(Error::Overflow);
    }
    let inverse = [[s[1][1] / det, -off / det], [-off / det, s[0][0] / det]];
    let nu = [
        measurement.z[0] - predicted[0],
        measurement.z[1] - predicted[1],
    ];
    let s_nu = [
        inverse[0][0] * nu[0] + inverse[0][1] * nu[1],
        inverse[1][0] * nu[0] + inverse[1][1] * nu[1],
    ];
    let nis = nu[0] * s_nu[0] + nu[1] * s_nu[1];
    let innovation = Innovation {
        nu,
        covariance: s,
        nis,
    };
    if !nis.is_finite() {
        return Err(Error::Overflow);
    }
    if nis > u.gate * u.gate {
        return Ok(Outcome::Rejected(innovation));
    }

    // K = P·Hᵀ·S⁻¹, its frozen rows zero.
    for (k, pht) in u.gain.iter_mut().zip(u.pht.iter()) {
        for c in 0..2 {
            k[c] = pht[0] * inverse[0][c] + pht[1] * inverse[1][c];
        }
    }
    if freeze[0] || freeze[1] {
        for r in DRIFT {
            u.gain[r] = [0.0; 2];
        }
        for (slot, line) in u.lines.iter().enumerate() {
            if freeze[line.axis] {
                u.gain[line_index(slot)] = [0.0; 2];
                u.gain[line_index(slot) + 1] = [0.0; 2];
            }
        }
    }
    for (x, k) in u.x.iter_mut().zip(u.gain.iter()) {
        *x += k[0] * nu[0] + k[1] * nu[1];
    }

    // B = (I − KH)·P = P − K·(P·Hᵀ)ᵀ, P symmetric.
    for i in 0..n {
        let ki = u.gain[i];
        for j in 0..n {
            let hp = u.pht[j];
            u.b[i * n + j] = u.p[i * n + j] - (ki[0] * hp[0] + ki[1] * hp[1]);
        }
    }
    // P ← B·(I − KH)ᵀ + K·R·Kᵀ = B − (B·Hᵀ)·Kᵀ + K·R·Kᵀ.
    times_ht(u.b, n, u.lines, g, u.bht);
    let r = &measurement.covariance;
    for i in 0..n {
        let ki = u.gain[i];
        let kr = [
            ki[0] * r[0][0] + ki[1] * r[1][0],
            ki[0] * r[0][1] + ki[1] * r[1][1],
        ];
        let bh = u.bht[i];
        for j in 0..n {
            let kj = u.gain[j];
            u.p[i * n + j] =
                u.b[i * n + j] - (bh[0] * kj[0] + bh[1] * kj[1]) + (kr[0] * kj[0] + kr[1] * kj[1]);
        }
    }
    symmetrize(u.p, n);
    Ok(Outcome::Accepted(innovation))
}

/// (P + Pᵀ)/2, so that P is exactly symmetric.
fn symmetrize(p: &mut [f64], n: usize) {
    for i in 0..n {
        for j in i + 1..n {
            let mean = (p[i * n + j] + p[j * n + i]) / 2.0;
            p[i * n + j] = mean;
            p[j * n + i] = mean;
        }
    }
}

#[allow(clippy::needless_range_loop)]
fn symmetrize_fixed<const N: usize>(c: &mut [[f64; N]; N]) {
    for i in 0..N {
        for j in i + 1..N {
            let mean = (c[i][j] + c[j][i]) / 2.0;
            c[i][j] = mean;
            c[j][i] = mean;
        }
    }
}
