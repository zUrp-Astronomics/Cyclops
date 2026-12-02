// SOURCE: cyclops — 4_Firmware/solve/src/validity.rs
// AUTHOR: engineer
// DATE: 2026-10-11
// STATUS: active

//! When a solution is valid.
//!
//! A solution the solver returns is used only if it passes **three** conditions, each checked
//! here, on the solution itself, whatever the solver did to get there:
//!
//! 1. **the solver's acceptance, at its threshold**: the false-match probability bound of the
//!    solution is below [`Validity::match_threshold`], the threshold the solver was given;
//! 2. **enough matched stars**: at least [`Validity::min_matched_stars`];
//! 3. **the field gate**: the solved horizontal field of view is within
//!    [`Validity::field_tolerance`] (a fraction) of the field the image was expected to have.
//!
//! A solution that fails one or more is rejected, with every condition it fails.
//!
//! The age of a solution, measured from its sensor timestamp, is the fourth condition of a
//! correction; it only makes sense live, and is not checked here.
//!
//! The default values are written below. They are starting values, not measured ones: the
//! measurement campaign on real frames is to set the final ones.

use std::fmt;

use crate::outcome::Solution;

/// The three parameters of validity.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Validity {
    /// The false-match probability a solution must be under. It is also the threshold the
    /// solver searches with (`tetra3::SolveConfig::match_threshold`).
    pub match_threshold: f64,
    /// The fewest matched stars a solution may have.
    pub min_matched_stars: u32,
    /// Half-width of the field gate, as a fraction of the expected horizontal field: the gate is
    /// `expected × (1 ± field_tolerance)`. The solver's field search is given the same range,
    /// but does not stop at it: the gate is what holds the field.
    pub field_tolerance: f32,
}

/// tetra3's own default threshold (`SolveConfig::default()`), the one the criterion of zero
/// false solutions is to be measured at. Written here rather than read from tetra3, so that a
/// new tetra3 version cannot move it silently.
pub const DEFAULT_MATCH_THRESHOLD: f64 = 1e-5;

/// Ten stars: twice the five a lost-in-space solve needs at the very least (four for the
/// pattern, one to verify it).
pub const DEFAULT_MIN_MATCHED_STARS: u32 = 10;

/// 5 % of the expected field: about ±1.1° for the 16 mm lens (22.2°). It covers a focal length
/// off by a few percent from the lens's marking, and is far narrower than a database band.
pub const DEFAULT_FIELD_TOLERANCE: f32 = 0.05;

impl Default for Validity {
    fn default() -> Validity {
        Validity {
            match_threshold: DEFAULT_MATCH_THRESHOLD,
            min_matched_stars: DEFAULT_MIN_MATCHED_STARS,
            field_tolerance: DEFAULT_FIELD_TOLERANCE,
        }
    }
}

/// One failed condition of validity.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Rejection {
    /// The false-match probability is not under the threshold.
    SolverThreshold { probability: f64, threshold: f64 },
    /// Fewer matched stars than the minimum.
    TooFewMatches { matched: u32, minimum: u32 },
    /// The solved field is outside the gate around the expected field.
    FieldGate {
        solved_deg: f64,
        expected_deg: f64,
        tolerance: f32,
    },
}

impl fmt::Display for Rejection {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Rejection::SolverThreshold {
                probability,
                threshold,
            } => write!(
                f,
                "false-match probability {probability:e} is not under the threshold {threshold:e}"
            ),
            Rejection::TooFewMatches { matched, minimum } => {
                write!(f, "{matched} matched stars, {minimum} needed")
            }
            Rejection::FieldGate {
                solved_deg,
                expected_deg,
                tolerance,
            } => write!(
                f,
                "field {solved_deg:.3}° outside the gate {expected_deg}° ± {}%",
                tolerance * 100.0
            ),
        }
    }
}

impl Validity {
    /// Checks the parameters themselves: a NaN or a negative value would make a condition always
    /// true or always false.
    pub fn check_parameters(&self) -> Result<(), String> {
        if !(self.match_threshold.is_finite() && self.match_threshold > 0.0) {
            return Err(format!(
                "match_threshold must be a positive number, got {}",
                self.match_threshold
            ));
        }
        if !(self.field_tolerance.is_finite()
            && self.field_tolerance > 0.0
            && self.field_tolerance < 1.0)
        {
            return Err(format!(
                "field_tolerance must be in (0, 1), got {}",
                self.field_tolerance
            ));
        }
        Ok(())
    }

    /// The field gate around `expected_deg`, `[low, high]` in degrees.
    pub fn field_gate_deg(&self, expected_deg: f64) -> (f64, f64) {
        let tolerance = f64::from(self.field_tolerance);
        (
            expected_deg * (1.0 - tolerance),
            expected_deg * (1.0 + tolerance),
        )
    }

    /// The conditions `solution` fails, in the order of the module documentation; empty when it
    /// is valid. A NaN anywhere fails the condition it is in.
    pub fn check(&self, solution: &Solution, expected_field_deg: f64) -> Vec<Rejection> {
        let mut rejections = Vec::with_capacity(3);
        let probability = solution.quality.false_match_probability;
        if probability.is_nan() || probability >= self.match_threshold {
            rejections.push(Rejection::SolverThreshold {
                probability,
                threshold: self.match_threshold,
            });
        }
        if solution.matched_stars < self.min_matched_stars {
            rejections.push(Rejection::TooFewMatches {
                matched: solution.matched_stars,
                minimum: self.min_matched_stars,
            });
        }
        let (low, high) = self.field_gate_deg(expected_field_deg);
        if !(low..=high).contains(&solution.field_deg) {
            rejections.push(Rejection::FieldGate {
                solved_deg: solution.field_deg,
                expected_deg: expected_field_deg,
                tolerance: self.field_tolerance,
            });
        }
        rejections
    }
}
