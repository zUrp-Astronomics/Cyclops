// SOURCE: cyclops — 4_Firmware/centroid/src/erf.rs, the error function, written by hand
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! The error function, which integrates a Gaussian over a pixel: `std` has none on a stable
//! compiler (`f64::erf` is the unstable `float_erf`), and a dependency for forty lines is not
//! worth its justification.
//!
//! - `|x| ≤ 2.5`: the series of positive terms `erf(x) = (2/√π)·x·e^(−x²)·Σ (2x²)ⁿ/(1·3···(2n+1))`
//!   (Abramowitz & Stegun 7.1.6), summed until a term is below 10⁻¹⁷ of the sum: no cancellation;
//! - `2.5 < |x| < 6`: `1 − erfc(x)`, erfc by its continued fraction (A&S 7.1.14),
//!   `erfc(x) = e^(−x²)/√π · 1/(x + ½/(x + 1/(x + (3/2)/(x + …))))`, evaluated from 40 levels
//!   down: at x = 2.5 the truncation is below 10⁻¹⁸;
//! - `|x| ≥ 6`: ±1, since erfc(6) = 2.2·10⁻¹⁷ is below half an ulp of 1.
//!
//! **What is guaranteed**: an absolute error of at most 2·10⁻¹⁵, checked against mpmath at 50
//! digits (`reference/erf_reference.txt`, the unit test below). The pixel integral is a difference
//! of two erf, used as an absolute quantity (a fraction of the flux), so an absolute error is the
//! one that matters: 2·10⁻¹⁵ of the flux is ten orders below the noise of a star at SNR 500.

const SWITCH: f64 = 2.5;
const SATURATE: f64 = 6.0;
const LEVELS: usize = 40;
const TWO_OVER_SQRT_PI: f64 = std::f64::consts::FRAC_2_SQRT_PI;

/// The error function, `(2/√π)·∫₀ˣ e^(−t²) dt`; NaN for NaN.
pub(crate) fn erf(x: f64) -> f64 {
    let a = x.abs();
    let value = if a <= SWITCH {
        let x2 = a * a;
        let (mut term, mut sum) = (1.0f64, 1.0f64);
        let mut n = 0.0f64;
        // At most ~45 terms on [0, 2.5]; the bound only guards a NaN.
        for _ in 0..100 {
            n += 1.0;
            term *= 2.0 * x2 / (2.0 * n + 1.0);
            sum += term;
            if term < 1e-17 * sum {
                break;
            }
        }
        TWO_OVER_SQRT_PI * a * (-x2).exp() * sum
    } else if a < SATURATE {
        let mut f = a;
        for k in (1..=LEVELS).rev() {
            f = a + (k as f64 * 0.5) / f;
        }
        1.0 - (-a * a).exp() * (0.5 * TWO_OVER_SQRT_PI) / f
    } else if a.is_nan() {
        return f64::NAN;
    } else {
        1.0
    };
    if x < 0.0 { -value } else { value }
}

#[cfg(test)]
mod tests {
    use super::erf;

    const REFERENCE: &str = include_str!("../reference/erf_reference.txt");

    /// Every reference point, the switch and the saturation included, within 2·10⁻¹⁵.
    #[test]
    fn against_mpmath() {
        let mut count = 0;
        let mut worst = 0.0f64;
        for line in REFERENCE.lines().filter(|l| !l.starts_with('#')) {
            let mut fields = line.split_whitespace();
            let x: f64 = fields.next().unwrap().parse().unwrap();
            let reference: f64 = fields.next().unwrap().parse().unwrap();
            let error = (erf(x) - reference).abs();
            assert!(
                error <= 2e-15,
                "erf({x:e}) = {:e}, mpmath {reference:e}",
                erf(x)
            );
            worst = worst.max(error);
            count += 1;
        }
        assert!(count > 1000, "{count} reference points");
        eprintln!("erf: {count} points, worst absolute error {worst:e}");
    }

    /// Odd, bounded by one, monotonic across the switch and the saturation.
    #[test]
    fn shape() {
        for &x in &[0.0, 1e-300, 0.3, 2.5, 3.7, 6.0, 1e300] {
            assert_eq!(erf(-x), -erf(x));
            assert!(erf(x).abs() <= 1.0);
        }
        assert_eq!(erf(f64::INFINITY), 1.0);
        assert!(erf(f64::NAN).is_nan());
        for &s in &[2.5f64, 6.0] {
            let below = erf(s - 1e-12);
            let at = erf(s);
            let above = erf(s + 1e-12);
            assert!(
                below <= at && at <= above,
                "{below:e} {at:e} {above:e} at {s}"
            );
        }
    }
}
