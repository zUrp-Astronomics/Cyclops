// SOURCE: cyclops — 4_Firmware/stats/src/ljung_box.rs, the whiteness of a scalar series
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! The Ljung-Box test of whiteness (G. M. Ljung & G. E. P. Box, « On a measure of lack of fit in
//! time series models », Biometrika 65, 1978): on a series x₀ … xₙ₋₁ and h lags,
//!
//! `Q = n(n+2)·Σₖ₌₁ʰ r̂ₖ²/(n−k)`, `r̂ₖ = Σₜ₌ₖⁿ⁻¹ (xₜ−x̄)(xₜ₋ₖ−x̄) / Σₜ₌₀ⁿ⁻¹ (xₜ−x̄)²`,
//!
//! whose distribution under whiteness tends to χ²(h) as n grows with h fixed. The innovations of
//! a filter are not the residuals of a fitted ARMA model: no parameter is subtracted from h.

use crate::chi2::ChiSquared;
use crate::{Error, check_risk};

/// The result of a Ljung-Box test.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LjungBox {
    /// The statistic Q, dimensionless.
    pub q: f64,
    /// The number of lags h, which is also the degrees of freedom of the χ² it is compared with.
    pub lags: usize,
    /// `Pr(χ²(h) > Q)`: the probability, under whiteness, of a statistic at least this large.
    pub p_value: f64,
    /// `p_value ≥ α`: the series is not rejected as white at the risk α.
    pub white: bool,
}

/// The Ljung-Box test of the series `innovations` (any unit: Q is scale-free) over `lags` lags,
/// decided at the risk `alpha` in `[RISK_MIN, RISK_MAX]`.
///
/// The series is centred on its mean. It is refused if it is empty, holds a NaN or an infinity,
/// is constant, or has no more samples than `lags`; `lags` must be from 1 to `MAX_DOF`. The cost
/// is n·h products, with no allocation. The series is first divided by its largest magnitude, so
/// that no square overflows or underflows whatever its scale: Q does not depend on the scale, and
/// scaling the series by a power of two (that keeps its values normal) gives the same Q, bit
/// for bit.
///
/// The χ²(h) of the p-value is asymptotic: at a finite n its size exceeds α, the more as h/n
/// grows (README, « The limits »).
pub fn ljung_box(innovations: &[f64], lags: usize, alpha: f64) -> Result<LjungBox, Error> {
    check_risk(alpha)?;
    let n = innovations.len();
    if n == 0 {
        return Err(Error::EmptyWindow);
    }
    if let Some(index) = innovations.iter().position(|x| !x.is_finite()) {
        return Err(Error::NotFinite { index });
    }
    if lags == 0 {
        return Err(Error::NoLags);
    }
    if lags >= n {
        return Err(Error::LagsNotBelowLength { lags, len: n });
    }
    let chi2 = ChiSquared::new(lags)?;

    let scale = innovations.iter().fold(0.0_f64, |m, x| m.max(x.abs()));
    if scale == 0.0 {
        return Err(Error::ConstantSeries);
    }
    let nf = n as f64;
    let mean = innovations.iter().map(|x| x / scale).sum::<f64>() / nf;
    let deviation = |t: usize| innovations[t] / scale - mean;

    let c0: f64 = (0..n).map(|t| deviation(t) * deviation(t)).sum();
    if c0 == 0.0 {
        return Err(Error::ConstantSeries);
    }
    let mut sum = 0.0;
    for k in 1..=lags {
        let ck: f64 = (k..n).map(|t| deviation(t) * deviation(t - k)).sum();
        let r = ck / c0;
        sum += r * r / (n - k) as f64;
    }
    let q = nf * (nf + 2.0) * sum;
    let p_value = chi2.sf(q)?;
    Ok(LjungBox {
        q,
        lags,
        p_value,
        white: p_value >= alpha,
    })
}
