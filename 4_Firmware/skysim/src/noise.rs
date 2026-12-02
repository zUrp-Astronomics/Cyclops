// SOURCE: cyclops — 4_Firmware/skysim/src/noise.rs, the correlated noises: turbulence and the absolute's slow bias
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! The correlated noises, built on the Ornstein-Uhlenbeck process (the first-order Gauss-Markov
//! process): stationary, Gaussian, of variance σ² and correlation time T, autocovariance
//! `σ²·e^(−|Δt|/T)`, one-sided spectrum `4σ²T / (1 + (2πfT)²)`. Its steps are drawn **exactly**,
//! at any interval, and so is its integral over a window: a pose sees the mean of the turbulence
//! over [t − E, t], not a sample.

use crate::rng::Rng;

/// The most components the turbulence is built from: one an octave up to a ratio of 2¹⁵ between
/// its two frequencies, fewer per octave beyond.
pub const MAX_TURBULENCE_COMPONENTS: usize = 16;

/// One step of `dt` (s, ≥ 0) of an OU of `sigma`, `t_corr`, from `x`; one normal drawn.
pub(crate) fn ou_step(x: f64, sigma: f64, t_corr: f64, dt: f64, rng: &mut Rng) -> f64 {
    let u = dt / t_corr;
    let n = rng.normal();
    x * (-u).exp() + sigma * (-(-2.0 * u).exp_m1()).sqrt() * n
}

/// One window of `d` (s, > 0) of an OU from `x`: the value at its end and the integral over it,
/// drawn jointly from their exact Gaussian law given `x`; two normals drawn.
///
/// With `a = e^(−d/T)`: the end has mean `a·x`, variance `σ²(1 − a²)`; the integral has mean
/// `x·T·(1 − a)`, variance `σ²T²·v(d/T)`, `v(u) = 2u − 3 + 4e^(−u) − e^(−2u)`; their covariance
/// is `σ²T(1 − a)²`.
pub(crate) fn ou_window(x: f64, sigma: f64, t_corr: f64, d: f64, rng: &mut Rng) -> (f64, f64) {
    let n1 = rng.normal();
    let n2 = rng.normal();
    let u = d / t_corr;
    let m = -(-u).exp_m1();
    let var_end = sigma * sigma * (-(-2.0 * u).exp_m1());
    let var_int = sigma * sigma * t_corr * t_corr * window_variance(u);
    let cov = sigma * sigma * t_corr * m * m;
    let l11 = var_end.sqrt();
    let (l21, l22) = if l11 > 0.0 {
        let l21 = cov / l11;
        (l21, (var_int - l21 * l21).max(0.0).sqrt())
    } else {
        (0.0, var_int.max(0.0).sqrt())
    };
    let end = x * (1.0 - m) + l11 * n1;
    let integral = x * t_corr * m + l21 * n1 + l22 * n2;
    (end, integral)
}

/// `v(u) = 2u − 3 + 4e^(−u) − e^(−2u)`, by its series below 0.05 where the direct form cancels:
/// `(2/3)u³ − (1/2)u⁴ + (7/30)u⁵ − (1/12)u⁶ + (31/1260)u⁷`, the next term `−u⁸/160` under 3·10⁻⁹
/// relative there.
pub(crate) fn window_variance(u: f64) -> f64 {
    if u < 0.05 {
        let u3 = u * u * u;
        u3 * (2.0 / 3.0 + u * (-0.5 + u * (7.0 / 30.0 + u * (-1.0 / 12.0 + u * (31.0 / 1260.0)))))
    } else {
        2.0 * u - 3.0 + 4.0 * (-u).exp() - (-2.0 * u).exp()
    }
}

/// The turbulence's components: OU processes whose corner frequencies are spaced geometrically
/// from `low` to `high`, of variances ∝ f^(1/3) summing to σ². Their sum has a flat spectrum
/// under `low`, about f^(−2/3) between, f^(−2) above.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Components {
    pub(crate) count: usize,
    /// s.
    pub(crate) t_corr: [f64; MAX_TURBULENCE_COMPONENTS],
    /// rad.
    pub(crate) sigma: [f64; MAX_TURBULENCE_COMPONENTS],
}

impl Components {
    /// `sigma` rad, `low < high` Hz, both > 0 and finite (checked by the caller).
    pub(crate) fn new(sigma: f64, low: f64, high: f64) -> Self {
        let octaves = (high / low).log2().ceil();
        let count = if octaves.is_finite() && octaves >= 1.0 {
            (octaves as usize + 1).min(MAX_TURBULENCE_COMPONENTS)
        } else {
            2
        };
        let ratio = (high / low).powf(1.0 / (count - 1) as f64);
        let mut c = Components {
            count,
            t_corr: [1.0; MAX_TURBULENCE_COMPONENTS],
            sigma: [0.0; MAX_TURBULENCE_COMPONENTS],
        };
        let mut weights = [0.0; MAX_TURBULENCE_COMPONENTS];
        let mut total = 0.0;
        for (i, w) in weights.iter_mut().enumerate().take(count) {
            let f = low * ratio.powi(i as i32);
            c.t_corr[i] = 1.0 / (std::f64::consts::TAU * f);
            *w = f.cbrt();
            total += *w;
        }
        for (s, w) in c.sigma.iter_mut().zip(weights).take(count) {
            *s = sigma * (w / total).sqrt();
        }
        c
    }

    /// The one-sided spectrum of the sum, rad²/Hz, at `f` Hz.
    #[cfg(test)]
    fn psd(&self, f: f64) -> f64 {
        (0..self.count)
            .map(|i| {
                let (s, t) = (self.sigma[i], self.t_corr[i]);
                4.0 * s * s * t / (1.0 + (std::f64::consts::TAU * f * t).powi(2))
            })
            .sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_series_and_the_direct_form_meet_at_the_switch() {
        // Both are within a few 10⁻⁹ of the truth at u = 0.05 (their errors are written above).
        let u: f64 = 0.05;
        let direct = 2.0 * u - 3.0 + 4.0 * (-u).exp() - (-2.0 * u).exp();
        assert!((window_variance(u * (1.0 - 1e-12)) / direct - 1.0).abs() < 1e-8);
    }

    #[test]
    fn the_spectrum_falls_as_f_to_the_minus_two_thirds_between_the_corners() {
        // The annex B § 1.5 slope, between 0.4 Hz (v/L₀) and 263 Hz (0.3·v/D): the sum of
        // Lorentzians spaced an octave apart ripples; over two octaves in the middle of the band,
        // the log-slope is −2/3 within 0.1.
        let c = Components::new(1.0, 0.4, 263.0);
        assert_eq!(c.count, 11);
        let (f1, f2) = (5.0, 20.0);
        let slope = (c.psd(f2) / c.psd(f1)).ln() / (f2 / f1).ln();
        assert!((slope + 2.0 / 3.0).abs() < 0.1, "slope {slope}");
        let total: f64 = (0..c.count).map(|i| c.sigma[i] * c.sigma[i]).sum();
        assert!((total - 1.0).abs() < 1e-12);
    }
}
