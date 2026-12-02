// SOURCE: cyclops — 4_Firmware/register/tests/held_point.rs, the held point within its covariance
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! When the model retained contains the rotation, the held point's displacement is found within
//! its covariance: over many seeds its normalised error `eᵀ·C⁻¹·e` follows χ² with 2 degrees of
//! freedom (mean 2, variance 4; P(> 5.991) = 5 %).
//!
//! **Why exactly χ²₂.** The model is linear in the noise: `x = A·X + t + (n_f − A·n_r)`, the design
//! taken at the measured reference positions X, so the weighted least squares is unbiased and its
//! covariance `N⁻¹` exact when the weights are the noise's inverse covariance. They are, but for
//! Â in place of A in `Â·C_r·Âᵀ` (a relative error of 10⁻³: negligible) and for the robust loop's
//! cut at r² > 11.83 (0.27 % of the honest pairs: negligible). The intruders are off by 2 to 5 px
//! for a combined σ under 0.3 px, beyond 6.7σ: the cut takes them all.
//!
//! **The tolerances.** Over K seeds the mean of χ²₂ has σ = 2/√K and the fraction above 5.991 has
//! σ = √(0.05·0.95/K); each is held at 4σ (a false failure once in 16 000 runs per assertion).

mod common;

use common::{HELD, Recipe, Scene, normalised_error};
use cyclops_register::{Input, Model, Register};

struct Tally {
    n: usize,
    sum: f64,
    tail: usize,
}

fn run(recipe: &Recipe, model: Model, seeds: u64, base: u64) -> Tally {
    let mut reg = Register::new(recipe.stars, recipe.stars * 2);
    let mut t = Tally {
        n: 0,
        sum: 0.0,
        tail: 0,
    };
    for seed in 0..seeds {
        let scene = Scene::new(base + seed, recipe);
        let out = reg
            .register(&Input {
                reference: &scene.reference,
                frame: &scene.frame,
                prediction: scene.prediction,
                held: HELD,
                model,
            })
            .expect("a valid input");
        let sol = out.solution.expect("a solution");
        assert_eq!(sol.model, model, "seed {seed}: the model asked for");
        let e = normalised_error(sol.held.delta, scene.true_delta(HELD), &sol.held.covariance);
        t.n += 1;
        t.sum += e;
        if e > 5.991_464_547_107_982 {
            t.tail += 1;
        }
    }
    t
}

fn assert_chi2_2(t: &Tally, what: &str) {
    let k = t.n as f64;
    let mean = t.sum / k;
    let tail = t.tail as f64 / k;
    let (sm, st) = (2.0 / k.sqrt(), (0.05 * 0.95 / k).sqrt());
    assert!(
        (mean - 2.0).abs() <= 4.0 * sm,
        "{what}: mean of e² {mean:.4}, expected 2 ± {:.4}",
        4.0 * sm
    );
    assert!(
        (tail - 0.05).abs() <= 4.0 * st,
        "{what}: fraction above the 95 % quantile {tail:.4}, expected 0.05 ± {:.4}",
        4.0 * st
    );
}

#[test]
fn the_similarity_finds_the_held_point_within_its_covariance() {
    assert_chi2_2(
        &run(&Recipe::rough(300), Model::Similarity, 300, 1_000),
        "300 stars",
    );
    assert_chi2_2(
        &run(&Recipe::rough(40), Model::Similarity, 1500, 2_000),
        "40 stars",
    );
    assert_chi2_2(
        &run(&Recipe::clean(5), Model::Similarity, 1500, 4_000),
        "5 stars",
    );
}

#[test]
fn the_affine_finds_the_held_point_within_its_covariance() {
    // A differential shear on top of the rotation: what a similarity would not absorb.
    let shear = |mut r: Recipe| {
        r.linear[0][1] += 4e-5;
        r.linear[1][1] -= 2e-5;
        r
    };
    assert_chi2_2(
        &run(&shear(Recipe::rough(300)), Model::Affine, 300, 6_000),
        "300 stars",
    );
    assert_chi2_2(
        &run(&shear(Recipe::rough(40)), Model::Affine, 1500, 7_000),
        "40 stars",
    );
    assert_chi2_2(
        &run(&shear(Recipe::clean(5)), Model::Affine, 1500, 9_000),
        "5 stars",
    );
}
