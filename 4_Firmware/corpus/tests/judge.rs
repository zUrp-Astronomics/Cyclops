// SOURCE: cyclops — 4_Firmware/corpus/tests/judge.rs
// AUTHOR: engineer
// DATE: 2026-10-12
// STATUS: active

//! When a solution is right: the tolerances as written, each miss on its own, and the verdicts.

mod common;

use cyclops_corpus::judge::{
    CENTRE_PIXELS, FIELD_TOLERANCE, Miss, ROLL_TOLERANCE_DEG, Tolerance, Verdict,
    angle_difference_deg, judge, separation_deg,
};
use cyclops_solve::outcome::{Failure, Quality, Solution};

fn solution(ra_deg: f64, dec_deg: f64, roll_deg: f64, field_deg: f64) -> Solution {
    Solution {
        ra_deg,
        dec_deg,
        roll_deg,
        field_deg,
        mirrored: false,
        matched_stars: 30,
        quality: Quality {
            false_match_probability: 1e-20,
            rmse_arcsec: 10.0,
            p90_arcsec: 15.0,
            max_arcsec: 20.0,
            pointing_sigma_arcsec: 2.0,
        },
    }
}

#[test]
fn angles_are_measured_across_the_wraps() {
    assert!((separation_deg(359.9, 0.0, 0.1, 0.0) - 0.2).abs() < 1e-9);
    assert!((separation_deg(10.0, 89.9, 190.0, 89.9) - 0.2).abs() < 1e-9);
    assert!(separation_deg(42.0, -30.0, 42.0, -30.0).abs() < 1e-12);
    assert!((separation_deg(0.0, 0.0, 180.0, 0.0) - 180.0).abs() < 1e-9);
    assert!((angle_difference_deg(359.8, 0.1) - 0.3).abs() < 1e-9);
    assert!((angle_difference_deg(10.0, 190.0) - 180.0).abs() < 1e-9);
}

#[test]
fn the_tolerances_are_the_written_ones() {
    // 10° over 1000 pixels: 36″ a pixel; two of them, plus the reference's 6″.
    let tolerance = Tolerance::for_reference(&common::reference(100.0, 20.0));
    assert!((tolerance.centre_deg * 3600.0 - (CENTRE_PIXELS * 36.0 + 6.0)).abs() < 1e-9);
    assert_eq!(tolerance.roll_deg, ROLL_TOLERANCE_DEG);
    assert_eq!(tolerance.field, FIELD_TOLERANCE);
    assert_eq!(
        (CENTRE_PIXELS, ROLL_TOLERANCE_DEG, FIELD_TOLERANCE),
        (2.0, 0.5, 0.01)
    );
}

#[test]
fn a_solution_within_every_tolerance_is_right() {
    let reference = common::reference(100.0, 20.0);
    // 70″ off the centre (tolerance 78″), 0.4° of roll, 0.9 % of field.
    let near = solution(100.0, 20.0 + 70.0 / 3600.0, 30.4, 10.09);
    match judge(&Ok(near), &reference) {
        Verdict::Right(offsets) => {
            assert!((offsets.centre_deg * 3600.0 - 70.0).abs() < 1e-6);
            assert!((offsets.roll_deg - 0.4).abs() < 1e-9);
            assert!((offsets.field - 0.009).abs() < 1e-9);
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn each_tolerance_is_enforced_on_its_own() {
    let reference = common::reference(100.0, 20.0);
    let cases = [
        (
            solution(100.0, 20.0 + 80.0 / 3600.0, 30.0, 10.0),
            Miss::Centre,
        ),
        (solution(100.0, 20.0, 30.6, 10.0), Miss::Roll),
        (solution(100.0, 20.0, 30.0, 10.11), Miss::Field),
        (
            Solution {
                mirrored: true,
                ..solution(100.0, 20.0, 30.0, 10.0)
            },
            Miss::Parity,
        ),
    ];
    for (solution, miss) in cases {
        assert_eq!(
            judge(&Ok(solution.clone()), &reference).word(),
            "FALSE",
            "{miss}"
        );
        match judge(&Ok(solution), &reference) {
            Verdict::False(_, misses) => assert_eq!(misses, vec![miss]),
            other => panic!("{miss}: {other:?}"),
        }
    }
    // A solution elsewhere in the sky misses everything at once.
    let elsewhere = solution(250.0, -40.0, 200.0, 12.0);
    match judge(&Ok(elsewhere), &reference) {
        Verdict::False(_, misses) => {
            assert_eq!(misses, vec![Miss::Centre, Miss::Roll, Miss::Field])
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn no_valid_solution_is_missing_and_a_rejected_one_keeps_its_offsets() {
    let reference = common::reference(100.0, 20.0);
    assert_eq!(
        judge(&Err(Failure::NoMatch), &reference),
        Verdict::Missing(None)
    );
    let rejected = Failure::Rejected {
        solution: solution(100.5, 20.0, 30.0, 10.0),
        reasons: vec![],
    };
    match judge(&Err(rejected), &reference) {
        Verdict::Missing(Some(offsets)) => assert!(offsets.centre_deg > 0.4),
        other => panic!("{other:?}"),
    }
}
