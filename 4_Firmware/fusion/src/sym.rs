// SOURCE: cyclops — 4_Firmware/fusion/src/sym.rs, the 2×2 symmetric matrices of the fusion
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! What the fusion needs of 2×2 covariances, and no more: the checks of an input, the sums and
//! scalings the filter writes, and the Mahalanobis distance. A matrix is written whole
//! (`[[c00, c01], [c10, c11]]`) but computed from its upper triangle, the lower one mirrored: a
//! result is exactly symmetric whenever its operands are.

use crate::{Covariance, Vector};

/// Why a covariance is refused. The caller adds which input it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Fault {
    /// A term is NaN or infinite.
    Infinite,
    /// The two off-diagonal terms differ.
    Asymmetric,
    /// Not positive definite (semi-definite, when that is asked).
    Indefinite,
}

/// Refuses a covariance that is not finite, not exactly symmetric, or not positive definite in
/// floating point — the pivots of its Cholesky factorization strictly positive. With
/// `semi`, positive semi-definite is enough (the pivots non-negative; a zero first pivot needs a
/// zero off-diagonal term).
pub(crate) fn check(c: &Covariance, semi: bool) -> Result<(), Fault> {
    if !c.iter().flatten().all(|v| v.is_finite()) {
        return Err(Fault::Infinite);
    }
    if c[0][1] != c[1][0] {
        return Err(Fault::Asymmetric);
    }
    let (a, b, d) = (c[0][0], c[0][1], c[1][1]);
    let ok = if semi {
        if a > 0.0 {
            // b·(b/a) rather than b²/a: no overflow for large terms.
            d - b * (b / a) >= 0.0
        } else {
            a == 0.0 && b == 0.0 && d >= 0.0
        }
    } else {
        a > 0.0 && d - b * (b / a) > 0.0
    };
    if ok { Ok(()) } else { Err(Fault::Indefinite) }
}

fn from_upper(a: f64, b: f64, d: f64) -> Covariance {
    [[a, b], [b, d]]
}

/// `x + y`.
pub(crate) fn add(x: &Covariance, y: &Covariance) -> Covariance {
    from_upper(x[0][0] + y[0][0], x[0][1] + y[0][1], x[1][1] + y[1][1])
}

/// `s·x`.
pub(crate) fn scale(s: f64, x: &Covariance) -> Covariance {
    from_upper(s * x[0][0], s * x[0][1], s * x[1][1])
}

/// `x + v·I`.
pub(crate) fn add_isotropic(x: &Covariance, v: f64) -> Covariance {
    from_upper(x[0][0] + v, x[0][1], x[1][1] + v)
}

/// Whether every term is finite.
pub(crate) fn finite(x: &Covariance) -> bool {
    x.iter().flatten().all(|v| v.is_finite())
}

/// The Mahalanobis distance `√(νᵀS⁻¹ν)`, through the Cholesky factor of S (no determinant, which
/// would overflow before S does). `None` when S is not positive definite in floating point, or a
/// term is not finite: a sum of positive definite covariances can lose its definiteness to
/// rounding only when it is nearly singular.
pub(crate) fn distance(nu: &Vector, s: &Covariance) -> Option<f64> {
    if !finite(s) || !nu.iter().all(|v| v.is_finite()) || s[0][0] <= 0.0 {
        return None;
    }
    let l00 = s[0][0].sqrt();
    let l10 = s[0][1] / l00;
    let pivot = s[1][1] - l10 * l10;
    if !pivot.is_finite() || pivot <= 0.0 {
        return None;
    }
    let l11 = pivot.sqrt();
    let y0 = nu[0] / l00;
    let y1 = (nu[1] - l10 * y0) / l11;
    let d = y0.hypot(y1);
    // An infinite distance is a disagreement, not a failure: ν is finite and S is positive
    // definite, the pair is only too far apart to be represented.
    if d.is_nan() { None } else { Some(d) }
}
