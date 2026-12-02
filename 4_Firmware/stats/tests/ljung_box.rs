// SOURCE: cyclops — 4_Firmware/stats/tests/ljung_box.rs, the Ljung-Box test of whiteness
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! The Ljung-Box statistic on two series computed by hand; its size under whiteness; its power
//! against an AR(1) at the criterion's window; the limit of its asymptotic χ²; its refusals.

mod common;

use common::{Rng, assert_rate, tolerance};
use cyclops_stats::{Error, MAX_DOF, ljung_box};

/// `|got − expected| ≤ relative·|expected|`. The hand-computed statistics take a few dozen
/// roundings of at most ε/2 = 1.1·10⁻¹⁶ each: 10⁻¹³ bounds them with room.
fn close(got: f64, expected: f64, relative: f64) -> bool {
    (got - expected).abs() <= relative * expected.abs()
}

/// x = 1, 2, 3, 4, h = 2. The mean is 2.5, the deviations −1.5, −0.5, 0.5, 1.5:
/// - c₀ = 2.25 + 0.25 + 0.25 + 2.25 = 5;
/// - c₁ = (−0.5)(−1.5) + (0.5)(−0.5) + (1.5)(0.5) = 1.25, r₁ = 0.25;
/// - c₂ = (0.5)(−1.5) + (1.5)(−0.5) = −1.5, r₂ = −0.3;
/// - Q = 4·6·(0.25²/3 + 0.3²/2) = 24·(1/48 + 0.045) = 0.5 + 1.08 = 1.58;
/// - p = Pr(χ²(2) > 1.58) = e^(−0.79) ≈ 0.454: white at 5 %.
#[test]
fn statistic_of_a_ramp_by_hand() {
    let r = ljung_box(&[1.0, 2.0, 3.0, 4.0], 2, 0.05).unwrap();
    assert!(close(r.q, 1.58, 1e-13), "Q = {}", r.q);
    assert!(
        close(r.p_value, (-0.79_f64).exp(), 1e-12),
        "p = {}",
        r.p_value
    );
    assert_eq!(r.lags, 2);
    assert!(r.white);
}

/// x = 2, −1, 0, 3, 1, h = 2. The mean is 1, the deviations 1, −2, −1, 2, 0:
/// - c₀ = 1 + 4 + 1 + 4 + 0 = 10;
/// - c₁ = (−2)(1) + (−1)(−2) + (2)(−1) + (0)(2) = −2, r₁ = −0.2;
/// - c₂ = (−1)(1) + (2)(−2) + (0)(−1) = −5, r₂ = −0.5;
/// - Q = 5·7·(0.2²/4 + 0.5²/3) = 35·(0.01 + 1/12) = 0.35 + 35/12 = 49/15;
/// - p = e^(−49/30) ≈ 0.195.
#[test]
fn statistic_of_an_irregular_series_by_hand() {
    let r = ljung_box(&[2.0, -1.0, 0.0, 3.0, 1.0], 2, 0.05).unwrap();
    assert!(close(r.q, 49.0 / 15.0, 1e-13), "Q = {}", r.q);
    assert!(
        close(r.p_value, (-49.0_f64 / 30.0).exp(), 1e-12),
        "p = {}",
        r.p_value
    );
    assert!(r.white);
    // At a risk above its p-value, the same series is rejected.
    assert!(
        !ljung_box(&[2.0, -1.0, 0.0, 3.0, 1.0], 2, 0.25)
            .unwrap()
            .white
    );
}

/// Q does not depend on the series' scale, and the series is scaled before it is squared: a
/// factor 2⁹⁰⁰ (whose squares would overflow) or 2⁻⁹⁰⁰ (whose squares would underflow) gives the
/// same Q, bit for bit.
#[test]
fn statistic_is_scale_free_without_overflow() {
    let mut rng = Rng::new(3);
    let x = rng.white(200);
    let reference = ljung_box(&x, 10, 0.05).unwrap();
    for factor in [2f64.powi(900), 2f64.powi(-900), 0.5, 1024.0] {
        let scaled: Vec<f64> = x.iter().map(|v| v * factor).collect();
        let r = ljung_box(&scaled, 10, 0.05).unwrap();
        assert_eq!(r.q.to_bits(), reference.q.to_bits(), "factor {factor:e}");
    }
    let shifted: Vec<f64> = x.iter().map(|v| v + 1.0).collect();
    let r = ljung_box(&shifted, 10, 0.05).unwrap();
    assert!(close(r.q, reference.q, 1e-9), "centred on its mean");
}

/// Under whiteness, at n = 3 000 and h = 10 (h/n = 1/300, where the χ²(h) of the p-value is a
/// good approximation of the statistic's law), over 4 000 seeded draws: the rejection rate at
/// α = 0.01, 0.05 and 0.10 is α within 4 binomial standard deviations.
#[test]
fn white_noise_is_rejected_at_the_rate_alpha() {
    let (draws, n, lags) = (4000, 3000, 10);
    let mut rng = Rng::new(42);
    let mut rejected = [0usize; 3];
    let alphas = [0.01, 0.05, 0.10];
    for _ in 0..draws {
        let r = ljung_box(&rng.white(n), lags, 0.05).unwrap();
        for (count, alpha) in rejected.iter_mut().zip(alphas) {
            if r.p_value < alpha {
                *count += 1;
            }
        }
        assert_eq!(r.white, r.p_value >= 0.05);
    }
    for (count, alpha) in rejected.into_iter().zip(alphas) {
        assert_rate(
            &format!("white, n {n}, h {lags}, α {alpha}"),
            count,
            draws,
            alpha,
        );
    }
}

/// At the criterion's window, n = 300 samples (5 min at 1 Hz), with h = 20 lags
/// (1/(f_c·Δt) for f_c = 0.05 Hz), an AR(1) of coefficient 0.5 started in its stationary law is
/// rejected at α = 0.05 in at least 99 % of 1 000 draws. Expected: r̂ₖ ≈ 0.5ᵏ, so
/// Q ≈ n·Σ 0.25ᵏ ≈ 300/3 = 100, against a critical value χ²₀.₉₅(20) = 31.4.
#[test]
fn an_ar1_of_one_half_is_rejected_at_the_criterion_window() {
    let (draws, n, lags, phi) = (1000, 300, 20, 0.5_f64);
    let mut rng = Rng::new(7);
    let mut rejected = 0;
    let mut x = vec![0.0; n];
    for _ in 0..draws {
        let mut previous = rng.normal() / (1.0 - phi * phi).sqrt();
        x[0] = previous;
        for v in x.iter_mut().skip(1) {
            previous = phi * previous + rng.normal();
            *v = previous;
        }
        if !ljung_box(&x, lags, 0.05).unwrap().white {
            rejected += 1;
        }
    }
    println!("AR(1) 0.5, n {n}, h {lags}: rejected {rejected} of {draws}");
    assert!(
        rejected * 100 >= draws * 99,
        "rejected {rejected} of {draws}"
    );
}

/// The limit of the asymptotic χ²(h): at a finite n the statistic's variance exceeds 2h, the more
/// as h/n grows, and the test rejects white noise more often than α. At h/n = 0.2 (n = 300,
/// h = 60) over 4 000 draws, the rate at α = 0.05 is above α by more than 4 binomial standard
/// deviations. At the criterion's window (n = 300, h = 20) the rate is printed, and is not below
/// α. README, « The limits ».
#[test]
fn the_size_exceeds_alpha_when_the_lags_are_a_fifth_of_the_window() {
    let (draws, n, alpha) = (4000, 300, 0.05);
    let mut rng = Rng::new(11);
    for (lags, oversized) in [(60, true), (20, false)] {
        let mut rejected = 0;
        for _ in 0..draws {
            if !ljung_box(&rng.white(n), lags, alpha).unwrap().white {
                rejected += 1;
            }
        }
        let rate = rejected as f64 / draws as f64;
        let tol = tolerance(alpha, draws);
        println!("white, n {n}, h {lags}, α {alpha}: rejected {rejected} of {draws} = {rate:.4}");
        assert!(rate >= alpha - tol, "h {lags}: rate {rate}");
        if oversized {
            assert!(
                rate > alpha + tol,
                "h {lags}: rate {rate}, not above {alpha} + {tol:.4}"
            );
        }
    }
}

#[test]
fn invalid_inputs_are_refused() {
    let x = [1.0, 2.0, 0.5, 3.0];
    assert_eq!(ljung_box(&[], 1, 0.05), Err(Error::EmptyWindow));
    assert_eq!(
        ljung_box(&[1.0, f64::NAN, 2.0], 1, 0.05),
        Err(Error::NotFinite { index: 1 })
    );
    assert_eq!(
        ljung_box(&[1.0, 2.0, f64::INFINITY], 1, 0.05),
        Err(Error::NotFinite { index: 2 })
    );
    assert_eq!(ljung_box(&x, 0, 0.05), Err(Error::NoLags));
    assert_eq!(
        ljung_box(&x, 4, 0.05),
        Err(Error::LagsNotBelowLength { lags: 4, len: 4 })
    );
    assert_eq!(
        ljung_box(&x, 10, 0.05),
        Err(Error::LagsNotBelowLength { lags: 10, len: 4 })
    );
    assert!(ljung_box(&x, 3, 0.05).is_ok());
    assert_eq!(ljung_box(&[0.0; 5], 1, 0.05), Err(Error::ConstantSeries));
    assert_eq!(ljung_box(&[0.1; 5], 1, 0.05), Err(Error::ConstantSeries));
    for alpha in [0.0, 1e-11, 0.6, 1.0, f64::NAN] {
        assert_eq!(
            ljung_box(&x, 1, alpha),
            Err(Error::RiskOutOfDomain),
            "α {alpha}"
        );
    }
    // More lags than the χ² is guaranteed for, on a window long enough to hold them.
    let mut rng = Rng::new(5);
    let long = rng.white(MAX_DOF + 2);
    assert_eq!(
        ljung_box(&long, MAX_DOF + 1, 0.05),
        Err(Error::DegreesOfFreedomOutOfDomain { dof: MAX_DOF + 1 })
    );
}
