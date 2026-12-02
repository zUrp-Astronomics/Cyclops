// SOURCE: cyclops — 4_Firmware/stats/tests/floor.rs, the RMS against a predicted floor
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! The RMS against its floor: by hand, on noise of known σ, at any scale, and its refusals.

mod common;

use common::Rng;
use cyclops_stats::{Error, rms_against_floor};

/// e = (3, −4): RMS = √((9 + 16)/2) = √12.5 = 3.5355. Against a floor of 3, the ratio is 1.1785:
/// within 20 %. Against 2.9, 1.2191: not within. A bias counts: e = (2, 2, 2) has an RMS of 2.
#[test]
fn rms_and_ratio_by_hand() {
    let r = rms_against_floor(&[3.0, -4.0], 3.0, 0.2).unwrap();
    assert!(
        (r.rms - 12.5_f64.sqrt()).abs() <= 1e-15 * r.rms,
        "rms {}",
        r.rms
    );
    assert!(
        (r.ratio - 12.5_f64.sqrt() / 3.0).abs() <= 1e-15,
        "ratio {}",
        r.ratio
    );
    assert!(r.within);
    let r = rms_against_floor(&[3.0, -4.0], 2.9, 0.2).unwrap();
    assert!(!r.within, "ratio {}", r.ratio);
    assert_eq!(rms_against_floor(&[2.0; 3], 1.0, 0.0).unwrap().rms, 2.0);
    let zero = rms_against_floor(&[0.0; 4], 1.0, 0.0).unwrap();
    assert_eq!((zero.rms, zero.ratio, zero.within), (0.0, 0.0, true));
}

/// Over 300 samples of white noise of σ = 1 µrad (the criterion's window at 1 Hz), the RMS is σ
/// within a relative 1/√(2N) = 4.1 % (one standard deviation): within 20 % of a floor σ in every
/// one of 1 000 draws (20 % is 4.9 standard deviations), and never within 20 % of a floor σ/1.5
/// (the RMS would have to fall to 0.8·σ, 4.9 standard deviations below σ).
#[test]
fn noise_of_known_sigma_against_its_floor() {
    let (draws, n, sigma) = (1000, 300, 1e-6);
    let mut rng = Rng::new(9);
    for _ in 0..draws {
        let e: Vec<f64> = (0..n).map(|_| sigma * rng.normal()).collect();
        let at = rms_against_floor(&e, sigma, 0.2).unwrap();
        assert!(at.within, "ratio {}", at.ratio);
        let below = rms_against_floor(&e, sigma / 1.5, 0.2).unwrap();
        assert!(!below.within, "ratio {}", below.ratio);
    }
}

/// The residuals are scaled before they are squared: at 10²⁰⁰ (whose squares overflow) and at
/// 10⁻²⁰⁰ (whose squares underflow), the RMS of (3, −4)·s is √12.5·s, within 20 % of a floor 3·s.
#[test]
fn rms_at_any_scale() {
    for scale in [1e200, 1e-200] {
        let r = rms_against_floor(&[3.0 * scale, -4.0 * scale], 3.0 * scale, 0.2).unwrap();
        let expected = 12.5_f64.sqrt() * scale;
        assert!(
            (r.rms - expected).abs() <= 1e-14 * expected,
            "rms {:e}",
            r.rms
        );
        assert!(r.within);
    }
}

#[test]
fn invalid_inputs_are_refused() {
    let e = [1.0, -1.0];
    assert_eq!(rms_against_floor(&[], 1.0, 0.2), Err(Error::EmptyWindow));
    assert_eq!(
        rms_against_floor(&[1.0, f64::NAN], 1.0, 0.2),
        Err(Error::NotFinite { index: 1 })
    );
    assert_eq!(
        rms_against_floor(&[f64::NEG_INFINITY], 1.0, 0.2),
        Err(Error::NotFinite { index: 0 })
    );
    for floor in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        assert_eq!(
            rms_against_floor(&e, floor, 0.2),
            Err(Error::FloorOutOfDomain),
            "floor {floor}"
        );
    }
    for margin in [-0.1, f64::NAN, f64::INFINITY] {
        assert_eq!(
            rms_against_floor(&e, 1.0, margin),
            Err(Error::MarginOutOfDomain),
            "margin {margin}"
        );
    }
    assert_eq!(
        rms_against_floor(&[1e300], 1e-300, 0.2),
        Err(Error::RatioOverflow)
    );
}
