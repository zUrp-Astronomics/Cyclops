// SOURCE: cyclops — 4_Firmware/actuator/src/tail.rs, the upper tails of the tests' laws
// AUTHOR: engineer
// DATE: 2026-10-21
// STATUS: active

//! The p-values of the crate's tests, each the upper tail of its law under the hypothesis:
//!
//! - a χ² of even degree 2m, a finite Poisson sum: P(χ²₂ₘ ≥ q) = e^(−q/2) Σ_{i<m} (q/2)ⁱ/i!
//!   (the response to the steps; a column's two gains);
//! - a χ² of one degree, P(χ²₁ ≥ q) = erfc(√(q/2)) (a column's single gain);
//! - a standard normal, two-sided, P(|Z| ≥ |z|) = erfc(|z|/√2) (a spring's κ).
//!
//! `std` has no erfc (it is unstable in Rust 1.99, `float_erf`): it is computed here, on [0, 1)
//! as 1 − erf by erf's series of positive terms, erf(x) = (2/√π) e^(−x²) Σₙ 2ⁿx^(2n+1)/(2n+1)!!
//! (Abramowitz & Stegun 7.1.6), and from 1 on by Laplace's continued fraction,
//! erfc(x) = (e^(−x²)/√π) · 1/(x + (1/2)/(x + 1/(x + (3/2)/(x + …)))) (A&S 7.1.14), evaluated
//! backwards from a fixed depth. Below 1, erfc > 0.157, so the subtraction loses at most a
//! relative 2·10⁻¹⁵; from 1, the fraction at its depth is within 2·10⁻¹⁶ of erfc (measured
//! against Python's `math.erfc`). The tests hold it to 10⁻¹³ of its values on both sides.

/// 1/√π.
const FRAC_1_SQRT_PI: f64 = 0.564_189_583_547_756_3;
/// Where the continued fraction takes over from the series.
const SWITCH: f64 = 1.0;
/// The depth of the continued fraction: at x = 1, the slowest point, its error is 2·10⁻¹⁶ of the
/// value at 250 (4·10⁻¹³ at 120); it converges faster as x grows.
const DEPTH: usize = 250;
/// The bound of the series: at x < 1 its terms fall under ε/2 of the sum before 30.
const TERMS: usize = 100;

/// P(χ²_dof ≥ q) for an even `dof` (1 for none).
pub(crate) fn chi2_upper_even(q: f64, dof: usize) -> f64 {
    if dof == 0 {
        return 1.0;
    }
    let x = q / 2.0;
    let mut term = 1.0;
    let mut sum = 1.0;
    for i in 1..dof / 2 {
        term *= x / i as f64;
        sum += term;
    }
    ((-x).exp() * sum).min(1.0)
}

/// P(χ²₁ ≥ q).
pub(crate) fn chi2_upper_1(q: f64) -> f64 {
    erfc((q / 2.0).max(0.0).sqrt())
}

/// P(|N(0, 1)| ≥ |z|).
pub(crate) fn normal_two_sided(z: f64) -> f64 {
    erfc(z.abs() / std::f64::consts::SQRT_2)
}

/// erfc(x) for x ≥ 0 (NaN for NaN).
fn erfc(x: f64) -> f64 {
    if x.is_nan() {
        return x;
    }
    if x < SWITCH {
        let x2 = x * x;
        let mut term = x;
        let mut sum = x;
        for n in 1..=TERMS {
            term *= 2.0 * x2 / (2 * n + 1) as f64;
            sum += term;
            if term <= sum * f64::EPSILON * 0.5 {
                break;
            }
        }
        return 1.0 - 2.0 * FRAC_1_SQRT_PI * (-x2).exp() * sum;
    }
    if x.is_infinite() {
        return 0.0;
    }
    // 1/(x + a₁/(x + a₂/(x + …))), aₖ = k/2.
    let mut f = x;
    for k in (1..=DEPTH).rev() {
        f = x + (k as f64 / 2.0) / f;
    }
    FRAC_1_SQRT_PI * (-x * x).exp() / f
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_upper_tail_of_an_even_chi2_matches_the_tables() {
        // Upper critical values of the χ² with 20, 40 and 2 degrees of freedom: NIST/SEMATECH
        // e-Handbook of Statistical Methods, § 1.3.6.7.4 (table given to three decimals).
        for (q, dof, p) in [
            (31.410, 20, 0.05),
            (37.566, 20, 0.01),
            (45.315, 20, 0.001),
            (55.758, 40, 0.05),
            (73.402, 40, 0.001),
            (5.991, 2, 0.05),
            (13.816, 2, 0.001),
        ] {
            let got = chi2_upper_even(q, dof);
            // Three decimals on q move the tail by less than 1 % of itself here.
            assert!((got - p).abs() < 0.01 * p, "χ²_{dof}({q}): {got} for {p}");
        }
        assert_eq!(chi2_upper_even(0.0, 0), 1.0);
    }

    #[test]
    fn erfc_matches_its_values_on_both_sides_of_the_switch() {
        // erfc to 16 digits (Python 3.14's math.erfc, within an ulp or two of the exact value):
        // on the series, at the switch, and on the continued fraction.
        for (x, e) in [
            (0.0, 1.0),
            (0.5, 0.479_500_122_186_953_5),
            (0.999, 0.157_714_729_793_503_07),
            (1.0, 0.157_299_207_050_285_1),
            (2.0, 4.677_734_981_047_266e-3),
            (2.121_320_343_559_642_4, 2.699_796_063_260_191_3e-3), // 3/√2: P(|Z| ≥ 3)
            (2.9, 4.109_787_809_945_886e-5),
            (3.0, 2.209_049_699_858_544e-5),
            (3.5, 7.430_983_723_414_128e-7),
            (5.0, 1.537_459_794_428_035e-12),
            (10.0, 2.088_487_583_762_545e-45),
        ] {
            let got = erfc(x);
            assert!(
                (got - e).abs() <= 1e-13 * e,
                "erfc({x}) = {got}, not {e}: {:e}",
                (got - e) / e
            );
        }
        assert_eq!(erfc(f64::INFINITY), 0.0);
        assert!(erfc(f64::NAN).is_nan());
    }

    #[test]
    fn the_one_degree_and_the_normal_tails_are_the_same_law() {
        // P(χ²₁ ≥ z²) = P(|Z| ≥ |z|); at 3σ, 0.0027 rounded; at 1.96, 0.05.
        for z in [0.1, 1.0, 1.959_963_984_540_054, 3.0, 4.5, -2.0] {
            let (a, b) = (chi2_upper_1(z * z), normal_two_sided(z));
            assert!((a - b).abs() <= 1e-14 * b, "{z}: {a} {b}");
        }
        assert!((normal_two_sided(1.959_963_984_540_054) - 0.05).abs() < 1e-15);
        assert!((normal_two_sided(3.0) - 0.0027).abs() < 1e-6);
        assert_eq!(chi2_upper_1(0.0), 1.0);
    }
}
