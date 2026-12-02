// SOURCE: cyclops — 4_Firmware/register/tests/transform.rs, the transform within its covariance
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! The transform itself: a field turned by 5′ (a minute of an alt-az's field rotation), scaled by
//! 1 + 10⁻⁴, moved by (12.3, −7.8) px, with 10 % missing, 10 % intruders and 5 % spurious. Over 50
//! seeds of 300 stars, each fitted parameter of the similarity — its rotation and scale as
//! `(a, b)`, its translation — is within 4σ of the truth, and its scale's σ is under 3·10⁻⁵, so a
//! scale of 10⁻⁴ is resolved (at more than 3σ); on 20 stars, the same within 4σ.
//!
//! **The normalised residual** `Σχ²/Σdof` over the 50 fields of 300 stars is what the honest
//! covariances and the cut predict: the kept residuals are χ²₂ truncated at CLIP, of mean
//! `2 − (CLIP + 2)·e^{−CLIP/2}` = 1.9627, over a kept fraction `1 − e^{−CLIP/2}` = 0.9973 of the
//! honest stars, so `1.9627 / (2 × 0.9973)` = 0.9840 (the leverage `p/2n` shortens both sums
//! alike). Its σ is about `√(4·Σdof/2)/Σdof`, 0.009 over 27 000 degrees of freedom: held at 4σ.

mod common;

use common::{HELD, Recipe, Scene};
use cyclops_register::{Input, Model, Register};

fn check(stars: usize, seeds: u64, base: u64) -> (f64, f64, f64) {
    let recipe = Recipe::rough(stars);
    let mut reg = Register::new(stars, 2 * stars);
    let mut worst_scale_sigma: f64 = 0.0;
    let (mut chi2, mut dof) = (0.0, 0.0);
    for seed in 0..seeds {
        let scene = Scene::new(base + seed, &recipe);
        let sol = reg
            .register(&Input {
                reference: &scene.reference,
                frame: &scene.frame,
                prediction: scene.prediction,
                held: HELD,
                model: Model::Similarity,
            })
            .unwrap()
            .solution
            .unwrap();
        let fitted = [
            sol.transform.linear[0][0],
            sol.transform.linear[1][0],
            sol.transform.translation[0],
            sol.transform.translation[1],
        ];
        let truth = [
            scene.linear[0][0],
            scene.linear[1][0],
            scene.translation[0],
            scene.translation[1],
        ];
        for (k, idx) in [0, 2, 4, 5].iter().enumerate() {
            let sigma = sol.covariance[*idx][*idx].sqrt();
            assert!(
                (fitted[k] - truth[k]).abs() <= 4.0 * sigma,
                "{stars} stars, seed {seed}, parameter {k}: {} ± {sigma:e} for {}",
                fitted[k],
                truth[k]
            );
        }
        worst_scale_sigma = worst_scale_sigma.max(sol.covariance[0][0].sqrt());
        chi2 += sol.residual.chi2;
        dof += sol.residual.dof as f64;
    }
    (worst_scale_sigma, chi2, dof)
}

#[test]
fn the_similarity_is_found_within_its_covariance() {
    let (s, chi2, dof) = check(300, 50, 20_000);
    assert!(s < 3e-5, "σ of the scale {s:e}");
    let clip = cyclops_register::CLIP;
    let tail = (-clip / 2.0).exp();
    let expected = (2.0 - (clip + 2.0) * tail) / (2.0 * (1.0 - tail));
    let sigma = (2.0 * dof).sqrt() / dof;
    let ratio = chi2 / dof;
    assert!(
        (ratio - expected).abs() <= 4.0 * sigma,
        "χ²/dof = {ratio:.4} for {expected:.4} ± {:.4}",
        4.0 * sigma
    );
    check(20, 200, 30_000);
}
