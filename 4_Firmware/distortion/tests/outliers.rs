// SOURCE: cyclops — 4_Firmware/distortion/tests/outliers.rs
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! 10 % of false matches do not deform the model beyond its uncertainty. In each pointing, 15 of
//! the 150 observed stars are paired with the direction of another star of the same field — what
//! a mismatch is. The same sky without them (`false_fraction` 0: the same observed stars, their
//! true directions) is the reference.
//!
//! - every false match is rejected, and at most 2 good pairs are (the gate loses one good pair in
//!   10⁴: 0.07 expected of 675);
//! - the coefficients and the focal length are within 4 σ of the truth;
//! - and within 4 standard deviations of their **difference** with the fit without false matches:
//!   the fit with them keeps a subset (675 of 750) of the same good pairs, so the difference of
//!   two such estimates has the variance `σ²_subset − σ²_all` (the subset's estimate is the full
//!   one plus an independent part, for least squares).

mod common;
use common::*;

fn false_matches_do_not_deform(truth: Truth) {
    let mut world = World::new(truth, 3);
    world.false_fraction = 0.1;
    let dirty_sky = sky(&world);
    world.false_fraction = 0.0;
    let clean_sky = sky(&world);
    let dirty = fit(&dirty_sky);
    let clean = fit(&clean_sky);
    let mut good_lost = 0;
    let mut false_count = 0;
    for (kept, false_match) in dirty
        .inliers()
        .iter()
        .flatten()
        .zip(dirty_sky.false_match.iter().flatten())
    {
        if *false_match {
            false_count += 1;
            assert!(!kept, "a false match kept");
        } else if !kept {
            good_lost += 1;
        }
    }
    assert_eq!(false_count, 75);
    assert!(good_lost <= 2, "{good_lost} good pairs lost");
    assert_eq!(dirty.distortion().order(), clean.distortion().order());
    for z in coefficient_z(&dirty, &truth) {
        assert!(z.abs() <= 4.0, "a coefficient off by {z} σ");
    }
    let (d, c) = (dirty.distortion(), clean.distortion());
    let (dc, cc) = (d.coefficient_covariance(), c.coefficient_covariance());
    for k in 0..5 {
        if dc[k][k] > 0.0 {
            let sd = (dc[k][k] - cc[k][k]).sqrt();
            let gap = d.coefficients()[k] - c.coefficients()[k];
            assert!(
                gap.abs() <= 4.0 * sd,
                "coefficient {k}: {gap} beyond 4 × {sd}"
            );
        }
    }
    let zf = (dirty.focal() - FOCAL) / dirty.focal_variance().sqrt();
    assert!(zf.abs() <= 4.0, "the focal length off by {zf} σ");
    let sd = (dirty.focal_variance() - clean.focal_variance()).sqrt();
    assert!((dirty.focal() - clean.focal()).abs() <= 4.0 * sd);
}

#[test]
fn false_matches_do_not_deform_a_barrel() {
    false_matches_do_not_deform(Truth::barrel());
}

#[test]
fn false_matches_do_not_deform_a_decentred_lens() {
    false_matches_do_not_deform(Truth::tangential());
}
