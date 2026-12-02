// SOURCE: cyclops — 4_Firmware/centroid/tests/truth.rs, the tests' own physics, checked
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active
// REVISED: 2026-10-21, #313: `moments` also returns the kurtosis

//! The synthetic stars the other tests are judged against (`common`) are checked here, apart from
//! the crate:
//! - **the integration over a pixel** has converged: doubling the sub-cells moves no pixel by more
//!   than 10⁻⁹ of the flux (the noise of the brightest pixel at SNR 500 is above 10⁻³ of it);
//! - **the profiles have unit flux**: over a window of ±12 FWHM, the Gaussian sums to 1 within
//!   10⁻¹²; a Moffat to its enclosed fraction, `1 − (1 + R²/α²)^(1−β)` for the disk of radius R,
//!   bracketed by the disks inscribed in and circumscribing the square;
//! - **their FWHM is their FWHM**: each profile is at half its peak at FWHM/2;
//! - **the Poisson generator** has the mean and the variance λ, within 4 σ of their sampling
//!   error, at λ = 3 (Knuth), 30 and 30 000 (PTRS).

mod common;

use common::*;

const FWHM: [f64; 4] = [0.7, 1.5, 2.5, 5.0];
const FAMILIES: [Profile; 3] = [
    Profile::Gaussian,
    Profile::Moffat(2.5),
    Profile::Moffat(4.0),
];

#[test]
fn integration_converged() {
    for profile in FAMILIES {
        for fwhm in FWHM {
            let t = Truth {
                x: 5.3,
                y: 4.85,
                flux: 1.0,
                fwhm,
                profile,
            };
            for j in 0..11 {
                for i in 0..11 {
                    let a = t.pixel(i, j, 1);
                    let b = t.pixel(i, j, 2);
                    assert!(
                        (a - b).abs() <= 1e-9,
                        "{} {fwhm} px, pixel ({i}, {j}): {a:e} against {b:e}",
                        profile.name()
                    );
                }
            }
        }
    }
}

#[test]
fn unit_flux() {
    for profile in FAMILIES {
        for fwhm in [1.5f64, 2.5] {
            let half = (12.0 * fwhm).ceil() as usize;
            let side = 2 * half + 1;
            let t = Truth {
                x: half as f64,
                y: half as f64,
                flux: 1.0,
                fwhm,
                profile,
            };
            let mut sum = 0.0;
            for j in 0..side {
                for i in 0..side {
                    sum += t.pixel(i, j, 1);
                }
            }
            match profile {
                Profile::Gaussian => assert!((sum - 1.0).abs() < 1e-12, "{fwhm}: {sum}"),
                Profile::Moffat(beta) => {
                    let alpha = fwhm / (2.0 * (2f64.powf(1.0 / beta) - 1.0).sqrt());
                    let enclosed = |r: f64| 1.0 - (1.0 + r * r / (alpha * alpha)).powf(1.0 - beta);
                    let r = half as f64 + 0.5;
                    assert!(
                        enclosed(r) <= sum && sum <= enclosed(r * std::f64::consts::SQRT_2),
                        "{} {fwhm}: {sum} outside [{}, {}]",
                        profile.name(),
                        enclosed(r),
                        enclosed(r * std::f64::consts::SQRT_2)
                    );
                }
            }
        }
    }
}

#[test]
fn half_maximum_at_half_the_fwhm() {
    for profile in FAMILIES {
        for fwhm in FWHM {
            let value = |r: f64| match profile {
                Profile::Gaussian => {
                    let s = fwhm / FWHM_PER_SIGMA;
                    (-0.5 * r * r / (s * s)).exp()
                }
                Profile::Moffat(beta) => {
                    let alpha = fwhm / (2.0 * (2f64.powf(1.0 / beta) - 1.0).sqrt());
                    (1.0 + r * r / (alpha * alpha)).powf(-beta)
                }
            };
            assert!(
                (value(fwhm / 2.0) - 0.5).abs() < 1e-12,
                "{}",
                profile.name()
            );
        }
    }
}

#[test]
fn poisson() {
    let mut rng = Rng::new(17);
    for lambda in [3.0, 30.0, 30_000.0] {
        let n = 200_000;
        let draws: Vec<f64> = (0..n).map(|_| rng.poisson(lambda)).collect();
        let (mean, var, _) = moments(&draws);
        let nf = n as f64;
        // The sampling error of the mean is √(λ/n); of the variance, √((2λ² + λ)/n) (the fourth
        // central moment of a Poisson is 3λ² + λ).
        assert!(
            (mean - lambda).abs() <= 4.0 * (lambda / nf).sqrt(),
            "λ {lambda}: mean {mean}"
        );
        assert!(
            (var - lambda).abs() <= 4.0 * ((2.0 * lambda * lambda + lambda) / nf).sqrt(),
            "λ {lambda}: variance {var}"
        );
        assert!(draws.iter().all(|&k| k >= 0.0 && k.fract() == 0.0));
    }
}
