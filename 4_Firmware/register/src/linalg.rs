// SOURCE: cyclops — 4_Firmware/register/src/linalg.rs, the 2×2s and the 6×6 Cholesky
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! The few matrices of the registration: symmetric 2×2s (a covariance, its inverse, a Mahalanobis
//! distance) by their Cholesky factor, so that no determinant overflows; and the p×p normal matrix
//! (p ≤ 6) by an equilibrated Cholesky. Cut for their caller (`plans/anneaux-noyau.md`: no shared
//! crate of computation).

use crate::{Covariance2, Covariance6, PSD_TOLERANCE};

/// The null 2×2.
pub const ZERO2: Covariance2 = Covariance2 {
    xx: 0.0,
    xy: 0.0,
    yy: 0.0,
};

/// The Cholesky factor `[[l11, 0], [l21, l22]]` of a symmetric 2×2, if it is positive definite in
/// f64: `l11² = xx`, `l22² = yy − l21² > 0`, everything finite.
pub fn cholesky2(c: &Covariance2) -> Option<(f64, f64, f64)> {
    if !(c.xx > 0.0) {
        return None;
    }
    let l11 = c.xx.sqrt();
    let l21 = c.xy / l11;
    let s22 = c.yy - l21 * l21;
    if !(s22 > 0.0) || !l11.is_finite() || !l21.is_finite() || !s22.is_finite() {
        return None;
    }
    Some((l11, l21, s22.sqrt()))
}

/// `dᵀ·C⁻¹·d`, +∞ when C is not positive definite in f64 or the result overflows.
pub fn mahalanobis2(d: [f64; 2], c: &Covariance2) -> f64 {
    let Some((l11, l21, l22)) = cholesky2(c) else {
        return f64::INFINITY;
    };
    let z1 = d[0] / l11;
    let z2 = (d[1] - l21 * z1) / l22;
    let d2 = z1 * z1 + z2 * z2;
    if d2.is_finite() { d2 } else { f64::INFINITY }
}

/// `C⁻¹`, through `L⁻ᵀ·L⁻¹`; `None` when C is not positive definite in f64 or the inverse
/// overflows.
pub fn inverse2(c: &Covariance2) -> Option<Covariance2> {
    let (l11, l21, l22) = cholesky2(c)?;
    let m11 = 1.0 / l11;
    let m22 = 1.0 / l22;
    let m21 = -l21 * m11 * m22;
    let w = Covariance2 {
        xx: m11 * m11 + m21 * m21,
        xy: m21 * m22,
        yy: m22 * m22,
    };
    (w.xx.is_finite() && w.xy.is_finite() && w.yy.is_finite()).then_some(w)
}

/// `A·C·Aᵀ`, for A a 2×2 and C symmetric.
pub fn sandwich2(a: &[[f64; 2]; 2], c: &Covariance2) -> Covariance2 {
    // A·C, row by row.
    let r0 = [
        a[0][0] * c.xx + a[0][1] * c.xy,
        a[0][0] * c.xy + a[0][1] * c.yy,
    ];
    let r1 = [
        a[1][0] * c.xx + a[1][1] * c.xy,
        a[1][0] * c.xy + a[1][1] * c.yy,
    ];
    Covariance2 {
        xx: r0[0] * a[0][0] + r0[1] * a[0][1],
        xy: r0[0] * a[1][0] + r0[1] * a[1][1],
        yy: r1[0] * a[1][0] + r1[1] * a[1][1],
    }
}

/// `C₁ + C₂`.
pub fn add2(a: &Covariance2, b: &Covariance2) -> Covariance2 {
    Covariance2 {
        xx: a.xx + b.xx,
        xy: a.xy + b.xy,
        yy: a.yy + b.yy,
    }
}

/// `J·Σ·Jᵀ` for J the 2×6 Jacobian of a transform's image of the point X with respect to
/// `(a₀₀, a₀₁, a₁₀, a₁₁, t₀, t₁)`: `[[X₀, X₁, 0, 0, 1, 0], [0, 0, X₀, X₁, 0, 1]]`.
pub fn image_covariance(x: [f64; 2], s: &Covariance6) -> Covariance2 {
    let j = [
        [x[0], x[1], 0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, x[0], x[1], 0.0, 1.0],
    ];
    let mut js = [[0.0; 6]; 2];
    for r in 0..2 {
        for (k, out) in js[r].iter_mut().enumerate() {
            let mut acc = 0.0;
            for (m, jr) in j[r].iter().enumerate() {
                acc += jr * s[m][k];
            }
            *out = acc;
        }
    }
    let dot = |a: &[f64; 6], b: &[f64; 6]| {
        let mut acc = 0.0;
        for k in 0..6 {
            acc += a[k] * b[k];
        }
        acc
    };
    Covariance2 {
        xx: dot(&js[0], &j[0]),
        xy: dot(&js[0], &j[1]),
        yy: dot(&js[1], &j[1]),
    }
}

/// The inverse of the symmetric p×p matrix `n` (its upper-left block, p ≤ 6), by the Cholesky
/// factorisation of its equilibration `D·N·D`, `D = diag(1/√N_kk)`; `None` when a diagonal entry
/// is not > 0, a pivot is not > 0, or anything is not finite.
pub fn inverse_spd(n: &[[f64; 6]; 6], p: usize) -> Option<[[f64; 6]; 6]> {
    let mut d = [0.0; 6];
    for k in 0..p {
        if !(n[k][k] > 0.0) || !n[k][k].is_finite() {
            return None;
        }
        d[k] = 1.0 / n[k][k].sqrt();
    }
    // The equilibrated matrix, factored in place: s = L·Lᵀ, L lower.
    let mut l = [[0.0; 6]; 6];
    for i in 0..p {
        for j in 0..=i {
            let mut acc = d[i] * n[i][j] * d[j];
            for k in 0..j {
                acc -= l[i][k] * l[j][k];
            }
            if i == j {
                if !(acc > 0.0) || !acc.is_finite() {
                    return None;
                }
                l[i][i] = acc.sqrt();
            } else {
                l[i][j] = acc / l[j][j];
            }
        }
    }
    // L⁻¹, lower, by forward substitution.
    let mut m = [[0.0; 6]; 6];
    for i in 0..p {
        m[i][i] = 1.0 / l[i][i];
        for j in 0..i {
            let mut acc = 0.0;
            for k in j..i {
                acc -= l[i][k] * m[k][j];
            }
            m[i][j] = acc / l[i][i];
        }
    }
    // N⁻¹ = D·L⁻ᵀ·L⁻¹·D, symmetric by construction.
    let mut inv = [[0.0; 6]; 6];
    for i in 0..p {
        for j in 0..=i {
            let mut acc = 0.0;
            for k in i..p {
                acc += m[k][i] * m[k][j];
            }
            let v = d[i] * acc * d[j];
            if !v.is_finite() {
                return None;
            }
            inv[i][j] = v;
            inv[j][i] = v;
        }
    }
    Some(inv)
}

/// Whether a 6×6 is exactly symmetric and positive semi-definite within [`PSD_TOLERANCE`]: the
/// pivoted Cholesky factorisation (LDLᵀ, the largest remaining diagonal as pivot) of the matrix
/// scaled by its largest entry; a pivot ≤ the tolerance ends it, and every remaining entry must
/// then be within the tolerance of zero (a PSD matrix's entries are bounded by its diagonal's).
/// The matrix must be finite (checked before).
pub fn is_psd6(c: &Covariance6) -> bool {
    let mut scale: f64 = 0.0;
    for i in 0..6 {
        for j in 0..6 {
            if c[i][j] != c[j][i] {
                return false;
            }
            scale = scale.max(c[i][j].abs());
        }
    }
    if scale == 0.0 {
        return true;
    }
    let mut a = [[0.0; 6]; 6];
    for i in 0..6 {
        for j in 0..6 {
            a[i][j] = c[i][j] / scale;
        }
    }
    let mut left = [true; 6];
    for _ in 0..6 {
        let mut p = usize::MAX;
        for i in 0..6 {
            if left[i] && (p == usize::MAX || a[i][i] > a[p][p]) {
                p = i;
            }
        }
        let d = a[p][p];
        if d <= PSD_TOLERANCE {
            for i in 0..6 {
                for j in 0..6 {
                    if left[i] && left[j] && a[i][j].abs() > PSD_TOLERANCE {
                        return false;
                    }
                }
            }
            return true;
        }
        left[p] = false;
        for i in 0..6 {
            for j in 0..6 {
                if left[i] && left[j] {
                    a[i][j] -= a[i][p] * a[p][j] / d;
                }
            }
        }
    }
    true
}
