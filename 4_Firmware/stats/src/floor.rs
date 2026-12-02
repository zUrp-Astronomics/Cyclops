// SOURCE: cyclops — 4_Firmware/stats/src/floor.rs, the RMS against a predicted floor
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! The second condition of the stopping criterion: the RMS of the error is within a margin of the
//! floor the model predicts (the workshop's synthesis § 6: « un RMS à 20 % au plus du plancher
//! prédit »; the floor itself, `σ_m·√(g/(2 − g))` plus the part of the disturbances above f_c, is
//! computed by the caller).

use crate::Error;

/// The RMS of a window against its floor.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Floor {
    /// `√(Σ eᵢ²/N)`, in the unit of the residuals (rad). Not centred: a bias counts.
    pub rms: f64,
    /// `rms / floor`, dimensionless.
    pub ratio: f64,
    /// `ratio ≤ 1 + margin`.
    pub within: bool,
}

/// The RMS of `residuals` (rad) against the predicted `floor` (rad, finite and strictly positive):
/// within when it is at most `floor·(1 + margin)`, `margin` finite and non-negative (0.2 for
/// « 20 % at most »).
///
/// The residuals are divided by their largest magnitude before they are squared, so that no
/// square overflows or underflows. Refused: an empty window, a NaN or an infinity, a ratio that
/// overflows (an RMS more than 1.8·10³⁰⁸ times its floor). No allocation.
pub fn rms_against_floor(residuals: &[f64], floor: f64, margin: f64) -> Result<Floor, Error> {
    if !(floor.is_finite() && floor > 0.0) {
        return Err(Error::FloorOutOfDomain);
    }
    if !(margin.is_finite() && margin >= 0.0) {
        return Err(Error::MarginOutOfDomain);
    }
    if residuals.is_empty() {
        return Err(Error::EmptyWindow);
    }
    if let Some(index) = residuals.iter().position(|e| !e.is_finite()) {
        return Err(Error::NotFinite { index });
    }
    let scale = residuals.iter().fold(0.0_f64, |m, e| m.max(e.abs()));
    let rms = if scale == 0.0 {
        0.0
    } else {
        let sum: f64 = residuals.iter().map(|e| (e / scale) * (e / scale)).sum();
        scale * (sum / residuals.len() as f64).sqrt()
    };
    let ratio = rms / floor;
    if !ratio.is_finite() {
        return Err(Error::RatioOverflow);
    }
    Ok(Floor {
        rms,
        ratio,
        within: ratio <= 1.0 + margin,
    })
}
