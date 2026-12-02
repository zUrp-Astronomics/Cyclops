// SOURCE: cyclops — 4_Firmware/distortion/tests/weighting.rs
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! The fit is weighted by the covariances. To a sky of 750 precise stars (σ 0.03 to 0.15 px), 300
//! stars of the same pointings are added, a hundred times noisier (σ 3 to 15 px), each with the
//! covariance of its noise. Weighted, they carry about `(0.09/9)² · 300/750 ≈ 4·10⁻⁵` of the
//! information: the fit must move by about `√(4·10⁻⁵) ≈ 0.006 σ`. It is accepted within 0.1 σ of
//! the fit without them, coefficient by coefficient and for the focal length. An unweighted fit
//! would give them the weight of the others and move by a sizeable fraction of σ.

mod common;
use common::*;

#[test]
fn noisy_stars_with_their_covariance_do_not_move_the_fit() {
    let world = World::new(Truth::barrel(), 12);
    let precise = sky(&world);
    let mut noisy_world = world;
    noisy_world.noise = 100.0;
    let mut rng = Rng::new(1012);
    let mut mixed = sky(&world);
    for (g, pairs) in mixed.pairs.iter_mut().enumerate() {
        pairs.extend(stars(&noisy_world, &mut rng, &precise.truth[g], 60));
    }
    let a = fit(&precise);
    let b = fit(&mixed);
    assert_eq!(a.distortion().order(), b.distortion().order());
    assert!(
        b.inliers().iter().flatten().all(|&k| k),
        "the noisy stars are consistent with their covariance"
    );
    let cov = a.distortion().coefficient_covariance();
    let (ca, cb) = (a.distortion().coefficients(), b.distortion().coefficients());
    for (k, row) in cov.iter().enumerate() {
        if row[k] > 0.0 {
            let gap = (ca[k] - cb[k]) / row[k].sqrt();
            assert!(gap.abs() <= 0.1, "coefficient {k} moved by {gap} σ");
        }
    }
    let gap = (a.focal() - b.focal()) / a.focal_variance().sqrt();
    assert!(gap.abs() <= 0.1, "the focal length moved by {gap} σ");
}
