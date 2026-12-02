// SOURCE: cyclops — 4_Firmware/pec/src/fap.rs, the false-alarm probability of a line
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! The probability that noise alone gives, somewhere in the searched band, a line at least as
//! strong as the one found: an **upper bound**, so that the rate of false lines stays under the
//! level the caller asks for.
//!
//! The statistic of a line is `z = (Δχ²/2) / s²`: the gain in χ² of its two coefficients, over
//! the residual's variance factor `s² = χ²/ν` of the model that contains it (ν its degrees of
//! freedom). At one fixed wavenumber, under pure noise, z follows Fisher's F(2, ν):
//! `P(z' > z) = (1 + 2z/ν)^{−ν/2}`, which tends to `e^{−z}` as ν grows.
//!
//! Over the band, the maximum of the periodogram is bounded by the probability at the band's start
//! plus the expected number of upcrossings of the level z (Davies' bound). For the 2-degree
//! periodogram the upcrossings follow Rice's formula for the envelope of a Gaussian process
//! (`R² = 2z`): `ν_R = √(λ₂/2π)·R·e^{−R²/2}` per unit of k, with λ₂ = the weighted variance of φ
//! (the curvature of the periodogram's correlation at zero lag). Over a band of width Δk:
//! `τ(z) = Δk·√(λ₂·z/π)·e^{−z}`. It is the bound of Baluev (2008, MNRAS 385, 1279, « Assessing
//! the statistical significance of periodogram peaks »), whose `W·√z·e^{−z}` it equals with
//! `W = Δf·√(4π·Var t)`; its finite-ν form carries the same factor `(1 + 2z/ν)^{−(ν−1)/2}`, kept
//! without Baluev's γ_H < 1, which only makes the bound larger.

use std::f64::consts::PI;

/// `Δk·√λ₂`, the band's width in units of the data's own resolution: what the search's
/// « look elsewhere » costs.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Band {
    pub(crate) width_times_spread: f64,
}

impl Band {
    /// The upper bound of the false-alarm probability of a line of statistic `z`, its model
    /// having `nu` degrees of freedom. 1 for z ≤ 0 (or NaN), 0 for z = +∞.
    pub(crate) fn false_alarm(&self, z: f64, nu: f64) -> f64 {
        if z.is_nan() || z <= 0.0 {
            return 1.0;
        }
        if z == f64::INFINITY {
            return 0.0;
        }
        let log_base = (2.0 * z / nu).ln_1p();
        let single = (-0.5 * nu * log_base).exp();
        let upcrossings =
            self.width_times_spread * (z / PI).sqrt() * (-0.5 * (nu - 1.0) * log_base).exp();
        (single + upcrossings).min(1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// With many degrees of freedom the bound is `e^{−z}·(1 + Δk·√(λ₂·z/π))` (where under 1), the formula of the
    /// module's comment; it is 1 at z = 0 and decreases with z.
    #[test]
    fn is_the_asymptotic_bound_and_decreases() {
        let band = Band {
            width_times_spread: 1000.0,
        };
        let nu = 1e12;
        for z in [10.0f64, 20.0, 40.0] {
            let expected = (-z).exp() * (1.0 + 1000.0 * (z / PI).sqrt());
            let got = band.false_alarm(z, nu);
            assert!(
                ((got - expected) / expected).abs() < 1e-6,
                "{got} {expected}"
            );
        }
        assert_eq!(band.false_alarm(0.0, 100.0), 1.0);
        assert_eq!(band.false_alarm(f64::NAN, 100.0), 1.0);
        assert_eq!(band.false_alarm(f64::INFINITY, 100.0), 0.0);
        let mut last = 1.0;
        for i in 1..200 {
            let p = band.false_alarm(i as f64 * 0.25, 50.0);
            assert!(p <= last);
            last = p;
        }
    }
}
