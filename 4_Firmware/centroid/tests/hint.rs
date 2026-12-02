// SOURCE: cyclops — 4_Firmware/centroid/tests/hint.rs, the expected FWHM is a start, not an answer
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! **The expected FWHM** (the brief's optional input) is the fit's first σ, nothing more: with it,
//! without it, or with a wrong one (a factor of 3 either way), the fit converges to the same star —
//! the positions within 10⁻³ σ of each other, the same flags. Measured, it changes almost nothing
//! to the convergence either (the README, « The expected FWHM »).

mod common;

use common::*;

#[test]
fn the_same_star_from_any_start() {
    let mut rng = Rng::new(5);
    for (fwhm, snr, profile) in [
        (1.5, 30.0, Profile::Gaussian),
        (2.5, 100.0, Profile::Moffat(2.5)),
        (5.0, 30.0, Profile::Moffat(4.0)),
        (5.0, 500.0, Profile::Gaussian),
    ] {
        let side = side(fwhm, profile);
        let mut c = centroider(side);
        let mid = ((side - 1) / 2) as f64;
        for _ in 0..20 {
            let t = Truth {
                x: mid + rng.range(-0.5, 0.5),
                y: mid + rng.range(-0.5, 0.5),
                flux: flux_for_snr(snr, fwhm, profile, side),
                fwhm,
                profile,
            };
            let pixels = Scene {
                width: side,
                height: side,
                sky: SKY,
                stars: vec![t],
            }
            .render(Some(&mut rng));
            let without = measure(&mut c, &pixels, side, None);
            assert!(!without.flags.not_converged);
            let sigma = without.covariance[0][0]
                .sqrt()
                .min(without.covariance[1][1].sqrt());
            for hint in [fwhm, fwhm / 3.0, fwhm * 3.0] {
                let with = measure(&mut c, &pixels, side, Some(hint));
                assert_eq!(
                    with.flags,
                    without.flags,
                    "{} {fwhm} px, hint {hint}",
                    profile.name()
                );
                for k in 0..2 {
                    let d = (with.position[k] - without.position[k]).abs();
                    assert!(
                        d <= 1e-3 * sigma,
                        "{} {fwhm} px, hint {hint}: {d:e} px apart, σ {sigma:e}",
                        profile.name()
                    );
                }
            }
        }
    }
}
