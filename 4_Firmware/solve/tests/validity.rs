// SOURCE: cyclops — 4_Firmware/solve/tests/validity.rs
// AUTHOR: engineer
// DATE: 2026-10-11
// STATUS: active

//! The three conditions of validity, each alone, together, at their edges and on NaN; and the
//! default values as written.

use cyclops_solve::outcome::{Quality, Solution};
use cyclops_solve::validity::{Rejection, Validity};

/// A solution that passes every default condition at an expected field of 22°.
fn good() -> Solution {
    Solution {
        ra_deg: 83.8,
        dec_deg: -1.2,
        roll_deg: 0.0,
        field_deg: 22.0,
        mirrored: false,
        matched_stars: 40,
        quality: Quality {
            false_match_probability: 1e-30,
            rmse_arcsec: 6.0,
            p90_arcsec: 9.0,
            max_arcsec: 15.0,
            pointing_sigma_arcsec: 1.0,
        },
    }
}

#[test]
fn the_default_values_are_the_written_ones() {
    let validity = Validity::default();
    assert_eq!(validity.match_threshold, 1e-5);
    assert_eq!(validity.min_matched_stars, 10);
    assert_eq!(validity.field_tolerance, 0.05);
    assert_eq!(validity.check_parameters(), Ok(()));
}

#[test]
fn a_good_solution_is_valid() {
    assert_eq!(Validity::default().check(&good(), 22.0), Vec::new());
}

#[test]
fn the_solver_threshold_is_checked_on_the_solution() {
    let validity = Validity::default();
    for probability in [1e-5, 1e-3, 0.5, f64::NAN] {
        let mut solution = good();
        solution.quality.false_match_probability = probability;
        let rejections = validity.check(&solution, 22.0);
        assert_eq!(rejections.len(), 1, "{probability}: {rejections:?}");
        assert!(matches!(
            rejections[0],
            Rejection::SolverThreshold { threshold, .. } if threshold == 1e-5
        ));
    }
    let mut solution = good();
    solution.quality.false_match_probability = 0.99e-5;
    assert_eq!(validity.check(&solution, 22.0), Vec::new());
}

#[test]
fn too_few_matched_stars_is_rejected() {
    let validity = Validity::default();
    let mut solution = good();
    solution.matched_stars = 9;
    assert_eq!(
        validity.check(&solution, 22.0),
        vec![Rejection::TooFewMatches {
            matched: 9,
            minimum: 10
        }]
    );
    solution.matched_stars = 10;
    assert_eq!(validity.check(&solution, 22.0), Vec::new());
}

#[test]
fn the_field_gate_is_centred_on_the_expected_field() {
    let validity = Validity::default();
    // 22° ± 5 %: 20.9° to 23.1°, edges included.
    let (low, high) = validity.field_gate_deg(22.0);
    assert!((low - 20.9).abs() < 1e-6 && (high - 23.1).abs() < 1e-6);
    for (field, valid) in [
        (low, true),
        (high, true),
        (22.5, true),
        (20.8, false),
        (23.2, false),
        (11.0, false),
        (44.0, false),
        (f64::NAN, false),
    ] {
        let mut solution = good();
        solution.field_deg = field;
        let rejections = validity.check(&solution, 22.0);
        assert_eq!(rejections.is_empty(), valid, "{field}: {rejections:?}");
        if !valid {
            assert!(matches!(rejections[..], [Rejection::FieldGate { .. }]));
        }
    }
    // The same solution against another expected field: the gate moves with it.
    assert!(validity.check(&good(), 22.0).is_empty());
    assert!(!validity.check(&good(), 20.0).is_empty());
}

#[test]
fn every_failed_condition_is_reported() {
    let mut solution = good();
    solution.quality.false_match_probability = 0.1;
    solution.matched_stars = 4;
    solution.field_deg = 30.0;
    let rejections = Validity::default().check(&solution, 22.0);
    assert_eq!(rejections.len(), 3, "{rejections:?}");
    assert!(matches!(rejections[0], Rejection::SolverThreshold { .. }));
    assert!(matches!(rejections[1], Rejection::TooFewMatches { .. }));
    assert!(matches!(rejections[2], Rejection::FieldGate { .. }));
}

#[test]
fn parameters_that_would_make_a_condition_meaningless_are_refused() {
    let refused = |change: fn(&mut Validity)| {
        let mut validity = Validity::default();
        change(&mut validity);
        validity.check_parameters().is_err()
    };
    assert!(refused(|v| v.match_threshold = 0.0));
    assert!(refused(|v| v.match_threshold = -1e-5));
    assert!(refused(|v| v.match_threshold = f64::NAN));
    assert!(refused(|v| v.match_threshold = f64::INFINITY));
    assert!(refused(|v| v.field_tolerance = 0.0));
    assert!(refused(|v| v.field_tolerance = 1.0));
    assert!(refused(|v| v.field_tolerance = f32::NAN));
}
