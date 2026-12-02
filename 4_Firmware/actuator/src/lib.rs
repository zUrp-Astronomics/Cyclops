// SOURCE: cyclops — 4_Firmware/actuator/src/lib.rs, the identification of the mount's response to a rate step
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! `cyclops-actuator`: the identification of the mount's response to the rate command, from the
//! commands sent and the sky positions measured.
//!
//! A brick of the kernel (ring 0, the workshop's `plans/anneaux-noyau.md`): it computes, and
//! nothing else — no I/O, no clock, no thread, no global state; every input, time included, is an
//! argument; the same input gives the same result, bit for bit. It neither commands the mount nor
//! chooses the steps: it identifies, and says what it could not.
//!
//! **The model.** Cyclops commands an offset of velocity in the sky frame, u = (u_ξ, u_η), in
//! rad/s, piecewise constant; the board turns it into axis rates without a ramp, so each change is
//! a step. The measured sky position p = (ξ, η), in rad, answers as
//!
//! ṗ(t) = M·w(t) + d,
//!
//! - M, 2×2, dimensionless, close to the identity, coupling included (column j is the response
//!   to u_j);
//! - w_j, the effective command of column j: a step Δ at t_k reaches it after the pure delay L_j,
//!   and from then on adds Δ·[(1 − κ) + κ(1 − e^(−x/τ))], x = t − t_k − L_j: a share κ of the step
//!   arrives through a first order of time constant τ, the spring of the transmission. (κ, τ)
//!   belong to the column **and to the direction of the step** (rising, Δ > 0; falling, Δ < 0);
//! - d, a constant drift, in rad/s.
//!
//! The command in force at the first command's instant is taken as established: the spring at
//! rest, w = u. It does not change before the first measurement (else the input is refused): every
//! step the model holds is seen from its start. Each measurement carries its own 2×2 covariance,
//! and the noise is taken to be white and Gaussian with it.
//!
//! [`identify`] returns each parameter of [`Param`] as an [`Estimate`]: measured, with its
//! standard deviation, or not identifiable, with its [`Reason`]; their joint covariance; the
//! statistic of each test of detection it played ([`Identification::column_test`],
//! [`Identification::spring_test`]), decided at the levels of [`Levels`] the caller gives; and the
//! quality of the fit ([`Fit`]): the normalised residual and the test of the response to the steps,
//! its statistic and its p-value — no verdict: what a p calls for is the caller's to decide. The
//! method and its reasons are in the crate's `README.md`.

mod fit;
mod linalg;
mod model;
mod residual;
mod tail;

/// An axis of the sky frame: a row of M (a component of the position) or a column (a component
/// of the command).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    /// ξ, the first component.
    Xi,
    /// η, the second component.
    Eta,
}

impl Axis {
    pub(crate) fn index(self) -> usize {
        match self {
            Axis::Xi => 0,
            Axis::Eta => 1,
        }
    }
}

/// The direction of a step of the command of one column.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    /// The command increases (Δ > 0).
    Rising,
    /// The command decreases (Δ < 0).
    Falling,
}

impl Direction {
    pub(crate) fn index(self) -> usize {
        match self {
            Direction::Rising => 0,
            Direction::Falling => 1,
        }
    }
}

/// A command: from instant `t` (s) on, until the next one, the offset of velocity `u` = (u_ξ, u_η)
/// (rad/s, sky frame).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Command {
    /// Its instant, s, on the measurements' clock. What lies between it and the axis answering —
    /// the transport, the board's loop — is the delay L the crate identifies.
    pub t: f64,
    /// The offset of velocity, rad/s.
    pub u: [f64; 2],
}

/// The covariance of a position measurement, rad². Symmetric by construction: its three distinct
/// entries.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Covariance {
    /// var(ξ), rad².
    pub xi_xi: f64,
    /// cov(ξ, η), rad².
    pub xi_eta: f64,
    /// var(η), rad².
    pub eta_eta: f64,
}

/// A measurement of the sky position.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Measurement {
    /// Its date, s, on the commands' clock (the middle of the exposure).
    pub t: f64,
    /// The position (ξ, η), rad, in a fixed tangent plane.
    pub p: [f64; 2],
    /// Its covariance.
    pub cov: Covariance,
}

/// Where the search looks for the delay and the spring's time constant: the physical prior of the
/// caller, who chose the steps. An estimate at an edge of this domain is not a measurement: it is
/// returned as not identifiable ([`Reason::DelayAtDomainEdge`], [`Reason::TimeConstantAtDomainEdge`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Domain {
    /// The longest delay searched, s; the delay is searched in [0, `delay_max`].
    pub delay_max: f64,
    /// The shortest time constant of the spring searched, s (> 0).
    pub tau_min: f64,
    /// The longest time constant of the spring searched, s.
    pub tau_max: f64,
}

/// A parameter of the model.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Param {
    /// M[row][column], dimensionless: the response of the position's `row` to the command's
    /// `column`.
    Gain {
        /// The component of the position.
        row: Axis,
        /// The component of the command.
        column: Axis,
    },
    /// L of a column, s.
    Delay(Axis),
    /// κ of a column and a direction, dimensionless: the share of the step that goes through the
    /// spring. Not constrained to [0, 1]: a value outside says the model does not fit.
    Kappa(Axis, Direction),
    /// τ of a column and a direction, s: the time constant of the spring.
    Tau(Axis, Direction),
    /// d of a component of the position, rad/s.
    Drift(Axis),
}

impl Param {
    /// Every parameter, in the order of [`Identification`]'s tables.
    pub const ALL: [Param; 16] = {
        use Axis::{Eta, Xi};
        use Direction::{Falling, Rising};
        [
            Param::Drift(Xi),
            Param::Drift(Eta),
            Param::Gain {
                row: Xi,
                column: Xi,
            },
            Param::Gain {
                row: Xi,
                column: Eta,
            },
            Param::Gain {
                row: Eta,
                column: Xi,
            },
            Param::Gain {
                row: Eta,
                column: Eta,
            },
            Param::Delay(Xi),
            Param::Delay(Eta),
            Param::Kappa(Xi, Rising),
            Param::Kappa(Xi, Falling),
            Param::Kappa(Eta, Rising),
            Param::Kappa(Eta, Falling),
            Param::Tau(Xi, Rising),
            Param::Tau(Xi, Falling),
            Param::Tau(Eta, Rising),
            Param::Tau(Eta, Falling),
        ]
    };

    /// Its place in [`Param::ALL`].
    pub(crate) fn slot(self) -> usize {
        match self {
            Param::Drift(r) => r.index(),
            Param::Gain { row, column } => 2 + 2 * row.index() + column.index(),
            Param::Delay(c) => 6 + c.index(),
            Param::Kappa(c, s) => 8 + 2 * c.index() + s.index(),
            Param::Tau(c, s) => 12 + 2 * c.index() + s.index(),
        }
    }
}

/// Why a parameter is not identifiable from these data.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    /// The command of this column never changes while measurements follow: its response, delay
    /// and spring are not excited.
    NoStepOnColumn,
    /// The command of this column never changes in this direction while measurements follow.
    NoStepInDirection,
    /// The command of `column` is constant and not zero: at constant command only d + M·u is
    /// observable, so the drift cannot be told from that column's response.
    DriftConfoundedWithCommand {
        /// The column held constant.
        column: Axis,
    },
    /// The column's response is not told apart from the noise and the other terms: its gains are
    /// compatible with zero at the level [`Levels::column`] (a χ² of 2 degrees, 1 when a single
    /// gain is kept) — too weak an excitation, or one that moves with another column. Its delay
    /// and spring follow. With [`Identification::column_test`] `None`, the test was not played:
    /// the joint information of the two gains is not positive (a determinant ≤ 0), or a gain
    /// carries none of its own.
    ColumnResponseNotDetected,
    /// κ of this column and direction is compatible with zero at the level [`Levels::spring`]
    /// (its z two-sided, [`Identification::spring_test`]): without a spring, its time constant has
    /// no effect on the data. κ itself is measured.
    SpringNotDetected,
    /// The delay sits at an edge of [0, `delay_max`]: the data do not resolve it inside the domain.
    DelayAtDomainEdge,
    /// τ sits at an edge of [`tau_min`, `tau_max`]: shorter than the data resolve, or longer
    /// (then the spring is a change of gain). κ is not identified without it.
    ///
    /// [`tau_min`]: Domain::tau_min
    /// [`tau_max`]: Domain::tau_max
    TimeConstantAtDomainEdge,
    /// The data carry no information on this parameter that the others do not already carry, to
    /// the precision of the computation (a pivot under 10⁻¹⁰ of its information).
    NoInformation,
}

/// What is known of a parameter.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Estimate {
    /// Its value and standard deviation, in the parameter's unit ([`Param`]).
    Measured {
        /// The estimate.
        value: f64,
        /// Its standard deviation, from the inverse of the Fisher information at the estimate,
        /// with the measurements' covariances taken as true, conditional on the parameters
        /// returned as not identifiable.
        sigma: f64,
    },
    /// Not identifiable, and why.
    NotIdentifiable(Reason),
}

/// The levels of the two tests of detection, each a probability in (0, 1): the p at or under
/// which the test calls the effect detected — its statistic at or above the quantile of that
/// level. They are the caller's decision, not the crate's (ring 2, the workshop's
/// `plans/anneaux-noyau.md`). The nominal level is not the rate of false detections: each test is
/// taken at the delay and time constants that fit best, which raises it (`README.md`, « The tests
/// of detection »).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Levels {
    /// The test of a column's response: its gains against zero, a χ² of 2 degrees, or of 1 when a
    /// single gain is kept. Under it, [`Reason::ColumnResponseNotDetected`].
    pub column: f64,
    /// The test of a spring: κ against zero, its z two-sided. Under it,
    /// [`Reason::SpringNotDetected`]; above it, τ is fitted.
    pub spring: f64,
}

impl Levels {
    /// The default of each level, the two-sided p of 3σ rounded: 0.0027.
    pub const DEFAULT: f64 = 0.0027;
}

impl Default for Levels {
    fn default() -> Self {
        Levels {
            column: Levels::DEFAULT,
            spring: Levels::DEFAULT,
        }
    }
}

/// A χ² test: a χ² of `dof` degrees under its hypothesis.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Test {
    /// Its degrees of freedom.
    pub dof: usize,
    /// The statistic.
    pub q: f64,
    /// P(χ²_dof ≥ q).
    pub p_value: f64,
}

/// Where the test of a spring was taken. It is played twice: with every τ held at the start's,
/// where a spring not detected keeps its τ held for good; then, for a spring detected there, at
/// the optimum, its τ held at its fitted value. The one returned is the last played, the one whose
/// verdict stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpringStage {
    /// The first pass, every τ held at the start's.
    TauHeld,
    /// At the optimum of the second pass.
    Optimum,
}

/// The test of a spring: κ against zero, at its τ held.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpringTest {
    /// κ/σ_κ, signed.
    pub z: f64,
    /// P(|N(0, 1)| ≥ |z|), two-sided.
    pub p_value: f64,
    /// Where it was taken.
    pub stage: SpringStage,
}

/// The quality of the fit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fit {
    /// The number of measurements used.
    pub measurements: usize,
    /// Σ rᵀ R⁻¹ r over the measurements, r the residual and R its covariance.
    pub chi2: f64,
    /// Its degrees of freedom: twice the measurements, less the parameters fitted.
    pub dof: usize,
    /// χ²/dof, the normalised residual: 1 under the model, with a standard deviation √(2/dof).
    /// Above, the covariances understate the noise or the model misses something.
    pub chi2_per_dof: f64,
    /// The response to the steps: the residual of the 20 measurements that follow each step,
    /// weighted by the step, summed by column and rank after the step (`README.md`, « The
    /// residual »). Its p is conservative under the model; a small one says the steps leave a
    /// dynamic unexplained (a resonance, a stick-slip), which the estimates then carry. No verdict
    /// is drawn from it here: the level is the caller's.
    pub step_response: Test,
    /// The iterations of Levenberg-Marquardt, both passes.
    pub iterations: usize,
}

/// The result of [`identify`].
#[derive(Clone, Debug, PartialEq)]
pub struct Identification {
    estimates: [Estimate; 16],
    covariance: [[f64; 16]; 16],
    column_tests: [Option<Test>; 2],
    spring_tests: [[Option<SpringTest>; 2]; 2],
    /// The quality of the fit.
    pub fit: Fit,
}

impl Identification {
    /// What is known of `param`.
    pub fn estimate(&self, param: Param) -> Estimate {
        self.estimates[param.slot()]
    }

    /// The test of detection of `column`'s response, its gains against zero (2 degrees, 1 when a
    /// single gain is kept), decided at [`Levels::column`]; `None` when it was not played: the
    /// column has no step, no gain with information of its own, or the joint information of its
    /// two gains is not positive.
    pub fn column_test(&self, column: Axis) -> Option<Test> {
        self.column_tests[column.index()]
    }

    /// The test of the spring of `column` in `direction`, decided at [`Levels::spring`], at the
    /// last place it was played ([`SpringStage`]); `None` when it was not: no step in that
    /// direction, or no information on κ at the first pass.
    pub fn spring_test(&self, column: Axis, direction: Direction) -> Option<SpringTest> {
        self.spring_tests[column.index()][direction.index()]
    }

    /// The covariance of two measured parameters, in the product of their units; `None` when
    /// either is not identifiable.
    pub fn covariance(&self, a: Param, b: Param) -> Option<f64> {
        match (self.estimate(a), self.estimate(b)) {
            (Estimate::Measured { .. }, Estimate::Measured { .. }) => {
                Some(self.covariance[a.slot()][b.slot()])
            }
            _ => None,
        }
    }
}

/// Why the inputs are refused, or the fit did not end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    /// No command at all.
    NoCommand,
    /// Fewer measurements than 100: the floor set for the test of whiteness, five measurements per
    /// lag, kept when that test was removed (#312) so that what is accepted did not change.
    NotEnoughMeasurements {
        /// The measurements given.
        have: usize,
        /// The least accepted.
        need: usize,
    },
    /// A command's instant or value is NaN or infinite.
    CommandNotFinite {
        /// Its index.
        index: usize,
    },
    /// A command's instant is beyond 10⁹ s, or a component of its value beyond 1 rad/s.
    CommandOutOfRange {
        /// Its index.
        index: usize,
    },
    /// A command's instant is not after the previous one's.
    CommandTimeNotIncreasing {
        /// Its index.
        index: usize,
    },
    /// A measurement's date, position or covariance is NaN or infinite.
    MeasurementNotFinite {
        /// Its index.
        index: usize,
    },
    /// A measurement's date is beyond 10⁹ s, a component of its position beyond 10 rad, or its
    /// covariance has a variance above 1 rad², or an eigen-scale under 10⁻¹² rad (10⁻²⁴ rad² on a
    /// pivot of its factor).
    MeasurementOutOfRange {
        /// Its index.
        index: usize,
    },
    /// A measurement's date is not after the previous one's.
    MeasurementTimeNotIncreasing {
        /// Its index.
        index: usize,
    },
    /// A measurement's covariance is not positive definite.
    CovarianceNotPositiveDefinite {
        /// Its index.
        index: usize,
    },
    /// The first measurement is dated before the first command: the command in force then is not
    /// known.
    MeasurementBeforeFirstCommand,
    /// The command changes before the first measurement: what follows that step is not seen from
    /// its start, and the command the measurements follow is not established. A column stepped
    /// there and held would let its response pass into the drift. Give as first command the one
    /// in force when the measurements start.
    CommandChangeBeforeFirstMeasurement {
        /// The index of the command that changes it.
        index: usize,
    },
    /// The domain is not 0 < `delay_max`, 0 < `tau_min` < `tau_max`, all finite and at most 10⁶ s.
    InvalidDomain,
    /// A level of [`Levels`] is not in (0, 1) (NaN included).
    InvalidLevels,
    /// Levenberg-Marquardt did not converge within its bound of iterations.
    NotConverged {
        /// The iterations made.
        iterations: usize,
    },
}

/// Identifies M, the delays, the springs and the drift from `commands` (increasing instants, no
/// change before the first measurement) and `measurements` (increasing dates, none before the
/// first command), the delay and the time constants being searched within `domain`, the
/// detection of each column's response and of each spring decided at `levels`.
///
/// Memory and time are linear in the number of commands plus the number of measurements; the
/// iterations are bounded by constants (`README.md`, « Bounds »).
pub fn identify(
    commands: &[Command],
    measurements: &[Measurement],
    domain: &Domain,
    levels: &Levels,
) -> Result<Identification, Error> {
    fit::validate(commands, measurements, domain, levels)?;
    fit::identify(commands, measurements, domain, levels)
}
