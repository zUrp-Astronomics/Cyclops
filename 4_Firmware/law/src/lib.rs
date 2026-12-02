// SOURCE: cyclops — 4_Firmware/law/src/lib.rs, the control law of the holding
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! `cyclops-law`: the control law of the holding (#275).
//!
//! ```text
//! u = bound( limit_Δu( M̂⁻¹ [ DZ(ê(t_a))/T_c − d̂ − c·v̂_PE(t_a) ] ) )
//! ```
//!
//! (the workshop's `syntheses/2026-10-18-modele-boucle-fermee.md` § 4; its annex C § 4.1).
//!
//! **The convention of the signs.** The deviation is the target minus the aim. A mount that
//! receives no command sees its deviation evolve as `ė = −(d + v_PE)`: d is the drift, v_PE the
//! velocity of the aim due to the periodic error, on the same side as d (annex C § 3.2). Under a
//! command u the aim moves by `M·u` more, so `ė = −(d + v_PE + M·u)`. Every input of this crate is
//! in that convention: ê is a deviation (target − aim), d̂ and v̂_PE are velocities of the aim.
//! With it, `−d̂` cancels the drift and `−c·v̂_PE` cancels the periodic error; with the other sign of
//! v̂_PE the anticipation would double it.
//!
//! **Two frames.**
//! - The bracket lives in the sky's tangent plane (ξ, η): ê in rad, d̂ and v̂_PE in rad/s.
//! - u lives in the frame of the board's command: its two columns (ρ, δ) of `:SXRr` and `:SXRd`,
//!   in rad/s — column 1 is ρ times the sidereal rate, column 2 is δ. The conversions to ρ
//!   (dimensionless) and δ (″/s) are ring 2's. The bounds are the board's facts in that frame,
//!   constant there.
//! - M̂ maps the command's frame to the tangent plane, in rad/s of sky per rad/s of command:
//!   `v_sky = M̂·u`, `M̂[i][j]` the response of sky axis i to command column j (about
//!   `s·diag(cos δ, 1)` in EQ, annex C § 1.1).
//!
//! A brick of the core, ring 0 (the workshop's `plans/anneaux-noyau.md`): pure and deterministic
//! (the dates are arguments: no clock, no I/O, no thread, no global state, no randomness; the
//! computation uses only `+ − × ÷` and `sqrt`, correctly rounded by IEEE 754, so the same calls
//! give the same bits on every platform), total (every input gives a result or a typed [`Error`],
//! never a panic, and a refused call leaves the [`Law`] as it was), bounded (a [`Law`] is eight
//! scalars and a flag; nothing allocates). SI inside: radians, seconds, radians per second.

use std::fmt;

/// A 2-vector: `[ξ, η]` in the tangent plane, or `[column 1, column 2]` in the command's frame.
pub type Vector = [f64; 2];

/// A 2×2 matrix, row-major: `m[i][j]` is row i, column j.
pub type Matrix = [[f64; 2]; 2];

/// The bounds of a [`Law`], fixed at its construction, in the command's frame. Their values come
/// from the board (|ρ| ≤ 1, |δ| ≤ 15″/s, annex C § 4.1 and § 4.6) and from the measured step
/// response; ring 2 chooses them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bounds {
    /// The bound of the value of each component of u, in rad/s, finite and > 0:
    /// `|u[j]| ≤ value[j]`.
    pub value: Vector,
    /// The bound of the step of each component from one command to the next, in rad/s, finite
    /// and > 0: `|u[j] − u_previous[j]| ≤ step[j]`. Each command is a step of velocity for the
    /// board, which has no ramp (`applyTrackingRates` sets `fstep` at once).
    pub step: Vector,
    /// The command period, in s, finite and > 0: no new command less than `period` after the last
    /// one. The law commands at its own cadence, slower than the estimation's.
    pub period: f64,
}

/// The inputs of one call, in the convention of the signs of the crate's documentation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Input {
    /// The date of the call, in s, on the clock of the commands, any origin; finite. A command
    /// issued by this call carries it.
    pub date: f64,
    /// ê(t_a), in rad: the total deviation (target − aim, periodic error included) propagated to
    /// the instant t_a where the command will act; finite.
    pub deviation: Vector,
    /// d̂, in rad/s: the drift, the velocity of the aim under a null command, without the periodic
    /// error; finite.
    pub drift: Vector,
    /// v̂_PE(t_a), in rad/s: the velocity of the aim due to the periodic error, at t_a, on the side
    /// of d; finite.
    pub periodic: Vector,
    /// c, dimensionless, in [0, 1]: the confidence in the anticipation. At 0 the command is the
    /// feedback and −d̂ alone.
    pub confidence: f64,
    /// M̂, in rad/s of sky per rad/s of command; finite and invertible (its computed inverse
    /// finite). Ill-conditioned is accepted: its conditioning is returned with the command.
    pub response: Matrix,
    /// T_c, in s, finite and > 0: the time constant of the feedback.
    pub time_constant: f64,
    /// The width of the dead zone, in rad, finite and ≥ 0: the feedback is null on the disc of
    /// radius `dead_zone / 2` around ê = 0, and shrinks ê radially by that radius outside it.
    pub dead_zone: f64,
}

/// A command, and what constrained it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Command {
    /// The date of the command, in s: the input's.
    pub date: f64,
    /// u, in rad/s, in the command's frame: column 1 is ρ times the sidereal rate, column 2 is δ.
    pub command: Vector,
    /// The earliest date of the next command, in s: `date + period`.
    pub next: f64,
    /// Per component: the bound of value held it (the law asked for more, in that direction).
    pub value_bound: [bool; 2],
    /// Per component: the bound of step held it.
    pub step_bound: [bool; 2],
    /// ê was inside the dead zone (a width > 0 and `|ê| ≤ width/2`): the feedback was null.
    pub dead_zone: bool,
    /// The conditioning of M̂ in the 2-norm, `σ_max/σ_min`, dimensionless, ≥ 1 (+∞ only beyond the
    /// range of f64). Ring 2 decides what a large one means.
    pub condition: f64,
}

/// What a call gives.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Outcome {
    /// A new command: the last one's period has elapsed, or it is the first.
    Command(Command),
    /// Not yet: the last command holds until `next`, in s.
    Wait { next: f64 },
}

/// Which input is not finite.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    Date,
    Deviation,
    Drift,
    Periodic,
    Response,
}

/// Why a construction or a call is refused. A refused call leaves the [`Law`] as it was.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Error {
    /// A component of `Bounds::value` is not finite and > 0.
    ValueBoundOutOfDomain,
    /// A component of `Bounds::step` is not finite and > 0.
    StepBoundOutOfDomain,
    /// `Bounds::period` is not finite and > 0.
    PeriodOutOfDomain,
    /// The initial command is not finite, or outside the bound of value: the bounds could not be
    /// both held from it.
    InitialCommandOutOfBounds,
    /// An input is NaN or infinite.
    NotFinite { field: Field },
    /// c is not in [0, 1].
    ConfidenceOutOfDomain,
    /// T_c is not finite and > 0.
    TimeConstantOutOfDomain,
    /// The width of the dead zone is not finite and ≥ 0.
    DeadZoneOutOfDomain,
    /// M̂ is not invertible: its computed inverse is not finite.
    NotInvertible,
    /// The date is earlier than the last command's.
    DateNotIncreasing { previous: f64, date: f64 },
    /// A computed quantity is not representable: the bracket or `M̂⁻¹·bracket` overflows, or the
    /// next date does.
    NotRepresentable,
}

impl fmt::Display for Field {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Field::Date => "the date",
            Field::Deviation => "the deviation ê",
            Field::Drift => "the drift d̂",
            Field::Periodic => "the periodic velocity v̂_PE",
            Field::Response => "the response M̂",
        })
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Error::ValueBoundOutOfDomain => {
                write!(f, "each bound of value must be finite and > 0 rad/s")
            }
            Error::StepBoundOutOfDomain => {
                write!(f, "each bound of step must be finite and > 0 rad/s")
            }
            Error::PeriodOutOfDomain => write!(f, "the command period must be finite and > 0 s"),
            Error::InitialCommandOutOfBounds => {
                write!(
                    f,
                    "the initial command must be finite and within the bound of value"
                )
            }
            Error::NotFinite { field } => write!(f, "{field} is not finite"),
            Error::ConfidenceOutOfDomain => write!(f, "the confidence must be in [0, 1]"),
            Error::TimeConstantOutOfDomain => {
                write!(f, "the time constant must be finite and > 0 s")
            }
            Error::DeadZoneOutOfDomain => {
                write!(f, "the width of the dead zone must be finite and ≥ 0 rad")
            }
            Error::NotInvertible => write!(f, "the response M̂ is not invertible"),
            Error::DateNotIncreasing { previous, date } => write!(
                f,
                "the date {date} s is earlier than the last command's, {previous} s"
            ),
            Error::NotRepresentable => write!(f, "a computed quantity is not representable"),
        }
    }
}

impl std::error::Error for Error {}

/// The control law: its bounds, the last command and its date.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Law {
    bounds: Bounds,
    /// The last command, in rad/s; at construction, the initial command.
    last: Vector,
    /// The date of the last command, in s; none before the first.
    last_date: Option<f64>,
}

impl Law {
    /// A law whose first step is bounded against a null command: the board carries no offset.
    pub fn new(bounds: Bounds) -> Result<Law, Error> {
        Law::from_command(bounds, [0.0, 0.0])
    }

    /// A law whose first step is bounded against `initial`, in rad/s in the command's frame: the
    /// offset the board already carries, which ring 2 reads back. It must be within the bound of
    /// value.
    pub fn from_command(bounds: Bounds, initial: Vector) -> Result<Law, Error> {
        if !bounds.value.iter().all(|&m| m.is_finite() && m > 0.0) {
            return Err(Error::ValueBoundOutOfDomain);
        }
        if !bounds.step.iter().all(|&s| s.is_finite() && s > 0.0) {
            return Err(Error::StepBoundOutOfDomain);
        }
        if !(bounds.period.is_finite() && bounds.period > 0.0) {
            return Err(Error::PeriodOutOfDomain);
        }
        // `!(|u| ≤ m)` also refuses NaN.
        if !(0..2).all(|j| initial[j].abs() <= bounds.value[j]) {
            return Err(Error::InitialCommandOutOfBounds);
        }
        Ok(Law {
            bounds,
            last: initial,
            last_date: None,
        })
    }

    /// The last command, in rad/s (the initial one before the first), and its date, in s (none
    /// before the first).
    pub fn last(&self) -> (Vector, Option<f64>) {
        (self.last, self.last_date)
    }

    /// One call. Every input is checked, then: before the period has elapsed since the last
    /// command, [`Outcome::Wait`]; otherwise a new [`Command`], which becomes the last one.
    pub fn step(&mut self, input: &Input) -> Result<Outcome, Error> {
        let Input {
            date,
            deviation,
            drift,
            periodic,
            confidence,
            response,
            time_constant,
            dead_zone,
        } = *input;
        if !date.is_finite() {
            return Err(Error::NotFinite { field: Field::Date });
        }
        for (v, field) in [
            (&deviation, Field::Deviation),
            (&drift, Field::Drift),
            (&periodic, Field::Periodic),
        ] {
            if !v.iter().all(|x| x.is_finite()) {
                return Err(Error::NotFinite { field });
            }
        }
        if !response.iter().flatten().all(|x| x.is_finite()) {
            return Err(Error::NotFinite {
                field: Field::Response,
            });
        }
        if !(0.0..=1.0).contains(&confidence) {
            return Err(Error::ConfidenceOutOfDomain);
        }
        if !(time_constant.is_finite() && time_constant > 0.0) {
            return Err(Error::TimeConstantOutOfDomain);
        }
        if !(dead_zone.is_finite() && dead_zone >= 0.0) {
            return Err(Error::DeadZoneOutOfDomain);
        }
        let (inverse, condition) = invert(&response)?;
        if let Some(previous) = self.last_date {
            if date < previous {
                return Err(Error::DateNotIncreasing { previous, date });
            }
            let next = previous + self.bounds.period;
            if date < next {
                return Ok(Outcome::Wait { next });
            }
        }
        let next = date + self.bounds.period;
        if !next.is_finite() {
            return Err(Error::NotRepresentable);
        }

        // The bracket, in the tangent plane, rad/s.
        let (feedback, in_dead_zone) = dead_zone_feedback(deviation, dead_zone);
        let mut bracket = [0.0; 2];
        for i in 0..2 {
            bracket[i] = feedback[i] / time_constant - drift[i] - confidence * periodic[i];
        }
        // M̂⁻¹·bracket, in the command's frame, rad/s.
        let mut raw = [0.0; 2];
        for (j, row) in inverse.iter().enumerate() {
            raw[j] = row[0] * bracket[0] + row[1] * bracket[1];
        }
        if !raw.iter().all(|x| x.is_finite()) {
            return Err(Error::NotRepresentable);
        }

        let mut command = [0.0; 2];
        let mut value_bound = [false; 2];
        let mut step_bound = [false; 2];
        for j in 0..2 {
            let (m, s, previous) = (self.bounds.value[j], self.bounds.step[j], self.last[j]);
            let step_high = step_up(previous, s);
            let step_low = step_down(previous, s);
            let high = m.min(step_high);
            let low = (-m).max(step_low);
            command[j] = if raw[j] > high {
                value_bound[j] = m <= step_high;
                step_bound[j] = step_high <= m;
                high
            } else if raw[j] < low {
                value_bound[j] = -m >= step_low;
                step_bound[j] = step_low >= -m;
                low
            } else {
                raw[j]
            };
        }

        self.last = command;
        self.last_date = Some(date);
        Ok(Outcome::Command(Command {
            date,
            command,
            next,
            value_bound,
            step_bound,
            dead_zone: in_dead_zone,
            condition,
        }))
    }
}

/// DZ(ê), radial: null on the disc of radius `width/2`, ê shrunk by that radius outside it; and
/// whether ê was inside (a width > 0 only). At a width of 0 it is ê itself, bit for bit.
fn dead_zone_feedback(deviation: Vector, width: f64) -> (Vector, bool) {
    let radius = 0.5 * width;
    let norm = norm(deviation);
    if norm <= radius {
        return ([0.0, 0.0], width > 0.0);
    }
    if radius == 0.0 {
        return (deviation, false);
    }
    let factor = (norm - radius) / norm;
    ([deviation[0] * factor, deviation[1] * factor], false)
}

/// The Euclidean norm, scaled so that no square overflows or underflows; `sqrt` and the four
/// operations only, so it is the same on every IEEE 754 platform (`hypot` is the C library's).
fn norm(v: Vector) -> f64 {
    let scale = v[0].abs().max(v[1].abs());
    if scale == 0.0 {
        return 0.0;
    }
    let (x, y) = (v[0] / scale, v[1] / scale);
    scale * (x * x + y * y).sqrt()
}

/// The inverse of M̂ and its conditioning `σ_max/σ_min`. M̂ is scaled by its largest entry first,
/// so that an invertible M̂ of tiny or huge entries is not refused for an underflowing or
/// overflowing determinant; it is refused when its inverse is not finite.
fn invert(m: &Matrix) -> Result<(Matrix, f64), Error> {
    let scale = m.iter().flatten().fold(0.0_f64, |a, x| a.max(x.abs()));
    if scale == 0.0 {
        return Err(Error::NotInvertible);
    }
    let (a, b, c, d) = (
        m[0][0] / scale,
        m[0][1] / scale,
        m[1][0] / scale,
        m[1][1] / scale,
    );
    let det = a * d - b * c;
    if det == 0.0 || !det.is_finite() {
        return Err(Error::NotInvertible);
    }
    let inverse = [
        [d / det / scale, -b / det / scale],
        [-c / det / scale, a / det / scale],
    ];
    if !inverse.iter().flatten().all(|x| x.is_finite()) {
        return Err(Error::NotInvertible);
    }
    // σ_max² + σ_min² = ‖M‖_F², σ_max·σ_min = |det|: σ_max² = (F² + √(F⁴ − 4det²))/2, and
    // σ_max/σ_min = σ_max²/|det|. The difference of squares is factored, and clamped at 0
    // against rounding (it is ≥ 0 exactly).
    let frobenius = a * a + b * b + c * c + d * d;
    let gap = ((frobenius - 2.0 * det.abs()) * (frobenius + 2.0 * det.abs())).max(0.0);
    let largest = 0.5 * (frobenius + gap.sqrt());
    Ok((inverse, largest / det.abs()))
}

/// The largest float x with `x − previous ≤ step` as computed: `previous + step`, stepped down by
/// at most two ulps when its rounding went above (a rounding error is at most half an ulp of the
/// sum, and the ulp below a power of two is half the one above). The bound is held exactly, in
/// floating point, not only in the reals.
fn step_up(previous: f64, step: f64) -> f64 {
    let mut x = previous + step;
    while x - previous > step {
        x = x.next_down();
    }
    x
}

/// The smallest float x with `previous − x ≤ step` as computed; see [`step_up`].
fn step_down(previous: f64, step: f64) -> f64 {
    let mut x = previous - step;
    while previous - x > step {
        x = x.next_up();
    }
    x
}
