// SOURCE: cyclops — 4_Firmware/stats/src/lib.rs, the consistency tests of a filter
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! `cyclops-stats`: the tests that say whether a filter is consistent (#242).
//!
//! The stopping criterion of the autocalibration holds three conditions over two consecutive
//! windows of 5 min (the workshop's `syntheses/2026-10-18-modele-boucle-fermee.md` § 6, its
//! annex C § 5). This crate gives the first two:
//! 1. the filter's innovations are white ([`ljung_box`]) and their normalized square stays in its
//!    χ² interval ([`nis`]);
//! 2. the RMS is within a margin of the predicted floor ([`rms_against_floor`]).
//!
//! The third, no significant new harmonic, is the search of the lines (`pec`, another brick).
//! Combining two windows, and choosing the windows, the lags and the risk, is ring 2's.
//!
//! Underneath, the χ² distribution ([`ChiSquared`]): its distribution function, its survival
//! function and its quantiles, from 1 to [`MAX_DOF`] degrees of freedom, with the precision written
//! on [`ChiSquared`] and proved against mpmath (`README.md`).
//!
//! A brick of the core, ring 0 (the workshop's `plans/anneaux-noyau.md`): pure and deterministic
//! (no clock, no I/O, no thread, no global state, no randomness; every sum runs in the order of
//! the window), total (every input gives a result or a typed [`Error`], never a panic), bounded
//! (no allocation at all: each function reads its window and returns a value). There is no
//! sliding form: a window in, a result out.

mod chi2;
mod floor;
mod ljung_box;
mod nis;

pub use chi2::{ChiSquared, MAX_DOF, PROBABILITY_MAX, PROBABILITY_MIN};
pub use floor::{Floor, rms_against_floor};
pub use ljung_box::{LjungBox, ljung_box};
pub use nis::{Consistency, MAX_DIMENSION, Nis, nis};

use std::fmt;

/// The smallest risk level a decision takes. A decision at a risk below this is not one the
/// criterion needs, and the NIS interval's quantiles at `α/2` stay inside the guaranteed domain
/// of [`ChiSquared::quantile`].
pub const RISK_MIN: f64 = 1e-10;

/// The largest risk level a decision takes: above one half, a test rejects more often than it
/// accepts under its own hypothesis.
pub const RISK_MAX: f64 = 0.5;

/// Why an input is refused. Every function of the crate returns one of these instead of a
/// result it cannot guarantee.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    /// The window has no sample.
    EmptyWindow,
    /// A value of the sample `index` is NaN or infinite.
    NotFinite { index: usize },
    /// The innovations and the covariances do not have the same number of samples.
    LengthMismatch {
        innovations: usize,
        covariances: usize,
    },
    /// The innovations' dimension is outside `1..=MAX_DIMENSION`.
    DimensionOutOfDomain { dimension: usize },
    /// The covariance of the sample `index` is not exactly symmetric.
    NotSymmetric { index: usize },
    /// The covariance of the sample `index` is not positive definite.
    NotPositiveDefinite { index: usize },
    /// The normalized square of the sample `index`, or the sum up to it, is not representable.
    Overflow { index: usize },
    /// The series of the Ljung-Box test has no variance: its autocorrelation is not defined.
    ConstantSeries,
    /// The Ljung-Box test is asked for no lag.
    NoLags,
    /// The Ljung-Box test is asked for as many lags as the window has samples, or more.
    LagsNotBelowLength { lags: usize, len: usize },
    /// The degrees of freedom are outside `1..=MAX_DOF`, the domain where the χ² is guaranteed.
    DegreesOfFreedomOutOfDomain { dof: usize },
    /// The argument of the χ² distribution function is negative, NaN or infinite.
    ArgumentOutOfDomain,
    /// The probability of a quantile is outside `[PROBABILITY_MIN, PROBABILITY_MAX]`, or NaN.
    ProbabilityOutOfDomain,
    /// The risk level is outside `[RISK_MIN, RISK_MAX]`, or NaN.
    RiskOutOfDomain,
    /// The predicted floor is not finite and strictly positive.
    FloorOutOfDomain,
    /// The margin over the floor is not finite and non-negative.
    MarginOutOfDomain,
    /// The ratio of the RMS to the floor is not representable.
    RatioOverflow,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Error::EmptyWindow => write!(f, "the window has no sample"),
            Error::NotFinite { index } => write!(f, "sample {index}: a value is NaN or infinite"),
            Error::LengthMismatch {
                innovations,
                covariances,
            } => write!(
                f,
                "{innovations} innovations but {covariances} covariances: one per sample"
            ),
            Error::DimensionOutOfDomain { dimension } => write!(
                f,
                "dimension {dimension}: the innovations' dimension must be 1 to {MAX_DIMENSION}"
            ),
            Error::NotSymmetric { index } => {
                write!(f, "sample {index}: the covariance is not exactly symmetric")
            }
            Error::NotPositiveDefinite { index } => {
                write!(f, "sample {index}: the covariance is not positive definite")
            }
            Error::Overflow { index } => {
                write!(f, "sample {index}: the normalized square overflows")
            }
            Error::ConstantSeries => write!(f, "the series is constant: no autocorrelation"),
            Error::NoLags => write!(f, "the Ljung-Box test needs at least one lag"),
            Error::LagsNotBelowLength { lags, len } => write!(
                f,
                "{lags} lags on a window of {len} samples: the lags must be fewer than the samples"
            ),
            Error::DegreesOfFreedomOutOfDomain { dof } => write!(
                f,
                "{dof} degrees of freedom: the chi-squared is guaranteed from 1 to {MAX_DOF}"
            ),
            Error::ArgumentOutOfDomain => {
                write!(
                    f,
                    "the chi-squared argument must be finite and non-negative"
                )
            }
            Error::ProbabilityOutOfDomain => write!(
                f,
                "a quantile's probability must be in [{PROBABILITY_MIN:e}, {PROBABILITY_MAX}]"
            ),
            Error::RiskOutOfDomain => {
                write!(f, "the risk level must be in [{RISK_MIN:e}, {RISK_MAX}]")
            }
            Error::FloorOutOfDomain => write!(f, "the floor must be finite and strictly positive"),
            Error::MarginOutOfDomain => write!(f, "the margin must be finite and non-negative"),
            Error::RatioOverflow => write!(f, "the ratio of the RMS to the floor overflows"),
        }
    }
}

impl std::error::Error for Error {}

/// Refuses a risk level outside `[RISK_MIN, RISK_MAX]` (NaN included).
fn check_risk(alpha: f64) -> Result<(), Error> {
    if (RISK_MIN..=RISK_MAX).contains(&alpha) {
        Ok(())
    } else {
        Err(Error::RiskOutOfDomain)
    }
}
