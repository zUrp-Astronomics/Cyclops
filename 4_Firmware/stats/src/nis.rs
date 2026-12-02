// SOURCE: cyclops — 4_Firmware/stats/src/nis.rs, the consistency of a filter by its NIS
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! The normalized innovation squared (NIS) over a window, and its χ² interval (Y. Bar-Shalom,
//! X. R. Li, T. Kirubarajan, « Estimation with Applications to Tracking and Navigation », 2001,
//! § 5.4.2): for each sample, `εᵢ = νᵢᵀ Sᵢ⁻¹ νᵢ`, with νᵢ the innovation and Sᵢ its predicted
//! covariance. If the filter is consistent, the innovations are Gaussian, independent, of
//! covariance Sᵢ, and `N·ε̄` follows χ²(N·m). The window's mean ε̄ is compared with
//! `[χ²(N·m)⁻¹(α/2)/N, χ²(N·m)⁻¹(1−α/2)/N]`.
//!
//! The independence is the whiteness of the innovations, which this test assumes and
//! [`ljung_box`](crate::ljung_box) checks.

use crate::chi2::ChiSquared;
use crate::{Error, check_risk};

/// The largest dimension of the innovations: the domain of the brief (1 to 4), the one the tests
/// prove.
pub const MAX_DIMENSION: usize = 4;

/// The verdict of the NIS test.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Consistency {
    /// The mean NIS is inside its interval.
    Consistent,
    /// The mean NIS is above its interval: the innovations are larger than the filter predicts,
    /// its covariance is too small.
    TooOptimistic,
    /// The mean NIS is below its interval: the innovations are smaller than the filter predicts,
    /// its covariance is too large.
    TooPessimistic,
}

/// The result of the NIS test over a window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Nis {
    /// The mean NIS ε̄, dimensionless; m when the filter is consistent.
    pub mean: f64,
    /// The degrees of freedom N·m of the χ² of `N·ε̄`.
    pub dof: usize,
    /// The lower bound of the interval, `χ²(N·m)⁻¹(α/2)/N`.
    pub lower: f64,
    /// The upper bound of the interval, `χ²(N·m)⁻¹(1−α/2)/N`.
    pub upper: f64,
    /// Where ε̄ falls.
    pub verdict: Consistency,
}

/// The NIS test of a window of innovations of dimension `M` and of their predicted covariances,
/// one per sample, at the risk `alpha` in `[RISK_MIN, RISK_MAX]`: ε̄ is outside its interval with
/// probability α when the filter is consistent, half above and half below.
///
/// The innovations and the covariances are in consistent units (rad and rad², for instance): the
/// NIS is dimensionless. Each covariance must be finite, exactly symmetric (a filter that rounds
/// its covariance asymmetrically symmetrizes it first) and positive definite; its Cholesky factor
/// is computed on the stack. `M` must be from 1 to [`MAX_DIMENSION`], the window non-empty, and
/// N·M at most `MAX_DOF`. No allocation.
pub fn nis<const M: usize>(
    innovations: &[[f64; M]],
    covariances: &[[[f64; M]; M]],
    alpha: f64,
) -> Result<Nis, Error> {
    check_risk(alpha)?;
    if !(1..=MAX_DIMENSION).contains(&M) {
        return Err(Error::DimensionOutOfDomain { dimension: M });
    }
    if innovations.len() != covariances.len() {
        return Err(Error::LengthMismatch {
            innovations: innovations.len(),
            covariances: covariances.len(),
        });
    }
    let n = innovations.len();
    if n == 0 {
        return Err(Error::EmptyWindow);
    }
    let dof = n.saturating_mul(M);
    let chi2 = ChiSquared::new(dof)?;

    let mut sum = 0.0;
    for (index, (nu, s)) in innovations.iter().zip(covariances).enumerate() {
        let e = normalized_square(nu, s).map_err(|fault| fault.at(index))?;
        sum += e;
        if !sum.is_finite() {
            return Err(Error::Overflow { index });
        }
    }
    let nf = n as f64;
    let mean = sum / nf;
    let lower = chi2.quantile(alpha / 2.0)? / nf;
    let upper = chi2.quantile(1.0 - alpha / 2.0)? / nf;
    let verdict = if mean > upper {
        Consistency::TooOptimistic
    } else if mean < lower {
        Consistency::TooPessimistic
    } else {
        Consistency::Consistent
    };
    Ok(Nis {
        mean,
        dof,
        lower,
        upper,
        verdict,
    })
}

/// What is wrong with one sample, before its index is known.
enum Fault {
    NotFinite,
    NotSymmetric,
    NotPositiveDefinite,
    Overflow,
}

impl Fault {
    fn at(self, index: usize) -> Error {
        match self {
            Fault::NotFinite => Error::NotFinite { index },
            Fault::NotSymmetric => Error::NotSymmetric { index },
            Fault::NotPositiveDefinite => Error::NotPositiveDefinite { index },
            Fault::Overflow => Error::Overflow { index },
        }
    }
}

/// `νᵀ S⁻¹ ν = |L⁻¹ν|²`, with `S = L·Lᵀ` its Cholesky factorization, computed column by column
/// with the forward substitution.
// The triangular indices are the algorithm's: iterators over them would hide it.
#[allow(clippy::needless_range_loop)]
fn normalized_square<const M: usize>(nu: &[f64; M], s: &[[f64; M]; M]) -> Result<f64, Fault> {
    if !nu.iter().chain(s.iter().flatten()).all(|v| v.is_finite()) {
        return Err(Fault::NotFinite);
    }
    for i in 0..M {
        for j in 0..i {
            if s[i][j] != s[j][i] {
                return Err(Fault::NotSymmetric);
            }
        }
    }
    let mut l = [[0.0_f64; M]; M];
    let mut z = [0.0_f64; M];
    for j in 0..M {
        let mut pivot = s[j][j];
        for k in 0..j {
            pivot -= l[j][k] * l[j][k];
        }
        let positive = pivot.is_finite() && pivot > 0.0;
        if !positive {
            return Err(Fault::NotPositiveDefinite);
        }
        let diagonal = pivot.sqrt();
        l[j][j] = diagonal;
        for i in j + 1..M {
            let mut v = s[i][j];
            for k in 0..j {
                v -= l[i][k] * l[j][k];
            }
            l[i][j] = v / diagonal;
        }
        let mut w = nu[j];
        for k in 0..j {
            w -= l[j][k] * z[k];
        }
        z[j] = w / diagonal;
    }
    let e: f64 = z.iter().map(|v| v * v).sum();
    if e.is_finite() {
        Ok(e)
    } else {
        Err(Fault::Overflow)
    }
}
