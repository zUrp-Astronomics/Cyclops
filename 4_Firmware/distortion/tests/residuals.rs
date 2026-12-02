// SOURCE: cyclops — 4_Firmware/distortion/tests/residuals.rs
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! The residuals of stars **outside the fit** follow their law. Each pointing has 100 held-out
//! stars, drawn like the others and never given to the fit; `Calibration::project` predicts
//! each, with the covariance of that prediction from the parameters, and the normalized residual
//! `d² = rᵀ(C_star + C_prediction)⁻¹r` must be χ²(2): mean 2, `P(d² > 5.991) = 5 %`.
//!
//! Four truths: a barrel and a decentred lens (of the model), the latter also with its optical
//! centre 23 px from the one given, and an **equidistant lens**, outside the model's hypotheses
//! (every odd order, `f·atan(r/f)`): what the truncated model leaves must not show in the law.
//!
//! Tolerances. The n = 500 residuals share the parameters' error: with `f̄` the mean share of the
//! prediction in each `S` (`tr(S⁻¹C_prediction)/2`, read from the fit), the mean of d² has a
//! variance at most `4/n` (the stars' own noise) plus `8·f̄²` (the shared part: `εᵀMε` with
//! `tr(MΣ) = 2f̄` has a variance `2·tr((MΣ)²) ≤ 8f̄²`); the mean is accepted within 4 of those
//! standard deviations. The rate above the 95 % quantile within 4 binomial standard deviations
//! `√(0.05·0.95/n)`, plus the same shared part (a share f of the variance moves a quantile's rate
//! by at most ~f).

mod common;
use common::*;
use cyclops_distortion::Point;

fn residuals_follow_their_law(truth: Truth, principal: Point) {
    let mut world = World::new(truth, 7);
    world.held_out = 100;
    world.principal = principal;
    let sky = sky(&world);
    let cal = fit(&sky);
    let mut d2 = Vec::new();
    let mut share = 0.0;
    for (g, held) in sky.held_out.iter().enumerate() {
        for p in held {
            let m = cal.project(g, p.catalogue).expect("a star of the field");
            let s = add(&p.covariance, &m.covariance);
            let r = [p.observed[0] - m.position[0], p.observed[1] - m.position[1]];
            d2.push(mahalanobis2(r, &s));
            // tr(S⁻¹·C_prediction)/2.
            let det = s[0][0] * s[1][1] - s[0][1] * s[1][0];
            let c = m.covariance;
            share += (s[1][1] * c[0][0] - 2.0 * s[0][1] * c[0][1] + s[0][0] * c[1][1]) / det / 2.0;
        }
    }
    let n = d2.len() as f64;
    let f = share / n;
    assert!(
        f < 0.1,
        "the prediction's share {f} stays small: the parameters are well determined"
    );
    let mean = d2.iter().sum::<f64>() / n;
    let tol = 4.0 * (4.0 / n + 8.0 * f * f).sqrt();
    assert!(
        (mean - 2.0).abs() <= tol,
        "{truth:?}: mean d² = {mean}, 2 ± {tol}"
    );
    let q95 = -2.0 * 0.05_f64.ln();
    let rate = d2.iter().filter(|&&x| x > q95).count() as f64 / n;
    let tol = 4.0 * (0.05 * 0.95 / n).sqrt() + f;
    assert!(
        (rate - 0.05).abs() <= tol,
        "{truth:?}: {rate} above the 95 % quantile, 0.05 ± {tol}"
    );
}

#[test]
fn the_residuals_of_a_barrel_follow_their_law() {
    residuals_follow_their_law(Truth::barrel(), [0.0, 0.0]);
}

#[test]
fn the_residuals_of_a_decentred_lens_follow_their_law() {
    residuals_follow_their_law(Truth::tangential(), [0.0, 0.0]);
}

#[test]
fn the_residuals_of_an_equidistant_lens_follow_their_law() {
    residuals_follow_their_law(Truth::Equidistant, [0.0, 0.0]);
}

#[test]
fn the_residuals_of_a_decentred_optical_centre_follow_their_law() {
    residuals_follow_their_law(Truth::tangential(), [20.0, -12.0]);
}
