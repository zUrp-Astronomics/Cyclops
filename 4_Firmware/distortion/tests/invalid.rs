// SOURCE: cyclops — 4_Firmware/distortion/tests/invalid.rs
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! Every invalid input is refused by its typed error, never a panic: values not finite, a focal
//! length not positive, covariances not symmetric or not positive definite, directions not unit,
//! fewer pairs than parameters, a star behind the camera, too few pairs left after the rejection,
//! stars that determine nothing.

mod common;
use common::*;
use cyclops_distortion::{ApplyError, Error, Input, Pair, Pointing, calibrate};

fn base() -> Sky {
    let mut w = World::new(Truth::barrel(), 13);
    w.pointings = 2;
    w.stars = 30;
    sky(&w)
}

fn refused(sky: &Sky, want: Error) {
    assert_eq!(
        calibrate(CENTRE, sky.initial_focal(), &sky.pointings()).unwrap_err(),
        want
    );
}

#[test]
fn the_reference_sky_fits() {
    assert!(calibrate(CENTRE, FOCAL, &base().pointings()).is_ok());
}

#[test]
fn values_not_finite_are_refused() {
    let s = base();
    assert_eq!(
        calibrate([f64::NAN, 0.0], FOCAL, &s.pointings()).unwrap_err(),
        Error::NotFinite(Input::OpticalCentre)
    );
    assert_eq!(
        calibrate(CENTRE, f64::INFINITY, &s.pointings()).unwrap_err(),
        Error::NotFinite(Input::Focal)
    );
    let mut t = base();
    t.initial[1].0[2] = f64::NAN;
    refused(&t, Error::NotFinite(Input::Centre { pointing: 1 }));
    let mut t = base();
    t.initial[0].1 = f64::NEG_INFINITY;
    refused(&t, Error::NotFinite(Input::Roll { pointing: 0 }));
    let mut t = base();
    t.pairs[1][4].observed[1] = f64::NAN;
    refused(
        &t,
        Error::NotFinite(Input::Observed {
            pointing: 1,
            pair: 4,
        }),
    );
    let mut t = base();
    t.pairs[0][2].covariance[1][1] = f64::INFINITY;
    refused(
        &t,
        Error::NotFinite(Input::Covariance {
            pointing: 0,
            pair: 2,
        }),
    );
    let mut t = base();
    t.pairs[0][3].catalogue[0] = f64::NAN;
    refused(
        &t,
        Error::NotFinite(Input::Catalogue {
            pointing: 0,
            pair: 3,
        }),
    );
}

#[test]
fn a_focal_length_not_positive_is_refused() {
    let s = base();
    assert_eq!(
        calibrate(CENTRE, 0.0, &s.pointings()).unwrap_err(),
        Error::FocalNotPositive
    );
    assert_eq!(
        calibrate(CENTRE, -FOCAL, &s.pointings()).unwrap_err(),
        Error::FocalNotPositive
    );
}

#[test]
fn covariances_not_positive_definite_are_refused() {
    let mut t = base();
    t.pairs[1][0].covariance = [[0.01, 0.002], [0.0021, 0.01]];
    refused(
        &t,
        Error::CovarianceNotSymmetric {
            pointing: 1,
            pair: 0,
        },
    );
    for c in [
        [[0.0, 0.0], [0.0, 0.01]],
        [[0.01, 0.01], [0.01, 0.01]],
        [[0.01, 0.02], [0.02, 0.01]],
        [[-0.01, 0.0], [0.0, 0.01]],
    ] {
        let mut t = base();
        t.pairs[1][5].covariance = c;
        refused(
            &t,
            Error::CovarianceNotPositiveDefinite {
                pointing: 1,
                pair: 5,
            },
        );
    }
}

#[test]
fn directions_not_unit_are_refused() {
    let mut t = base();
    let v = t.pairs[0][7].catalogue;
    t.pairs[0][7].catalogue = [v[0] * 1.001, v[1] * 1.001, v[2] * 1.001];
    match calibrate(CENTRE, FOCAL, &t.pointings()).unwrap_err() {
        Error::NotUnit {
            input:
                Input::Catalogue {
                    pointing: 0,
                    pair: 7,
                },
            norm,
        } => assert!((norm - 1.001).abs() < 1e-12),
        e => panic!("{e:?}"),
    }
    let mut t = base();
    t.initial[1].0 = [2.0, 0.0, 0.0];
    refused(
        &t,
        Error::NotUnit {
            input: Input::Centre { pointing: 1 },
            norm: 2.0,
        },
    );
    // Within the tolerance, accepted: f64 normalization lands within 10⁻¹⁵.
    let mut t = base();
    let v = t.pairs[0][7].catalogue;
    t.pairs[0][7].catalogue = [
        v[0] * (1.0 + 1e-12),
        v[1] * (1.0 + 1e-12),
        v[2] * (1.0 + 1e-12),
    ];
    assert!(calibrate(CENTRE, FOCAL, &t.pointings()).is_ok());
}

#[test]
fn fewer_pairs_than_parameters_are_refused() {
    let s = base();
    assert_eq!(
        calibrate(CENTRE, FOCAL, &[]).unwrap_err(),
        Error::NoPointing
    );
    let one = |pairs: &'static [Pair]| Pointing {
        centre: s.initial[0].0,
        roll: s.initial[0].1,
        pairs,
    };
    let leaked: &'static [Pair] = Box::leak(s.pairs[0].clone().into_boxed_slice());
    // One pair: its pointing's attitude is not determined.
    assert_eq!(
        calibrate(CENTRE, FOCAL, &[one(&leaked[..1])]).unwrap_err(),
        Error::PointingTooFewPairs {
            pointing: 0,
            pairs: 1
        }
    );
    // Three pairs for one pointing: 3 < 4 parameters (three angles and the focal length).
    assert_eq!(
        calibrate(CENTRE, FOCAL, &[one(&leaked[..3])]).unwrap_err(),
        Error::TooFewPairs {
            pairs: 3,
            parameters: 4
        }
    );
    // Two pointings of three: 6 < 7.
    assert_eq!(
        calibrate(CENTRE, FOCAL, &[one(&leaked[..3]), one(&leaked[3..6])]).unwrap_err(),
        Error::TooFewPairs {
            pairs: 6,
            parameters: 7
        }
    );
    // Four pairs for one pointing: as many as the parameters, accepted.
    assert!(calibrate(CENTRE, FOCAL, &[one(&leaked[..4])]).is_ok());
}

#[test]
fn a_star_behind_the_camera_is_refused() {
    let mut t = base();
    let v = t.pairs[1][9].catalogue;
    t.pairs[1][9].catalogue = [-v[0], -v[1], -v[2]];
    refused(
        &t,
        Error::BehindCamera {
            pointing: 1,
            pair: 9,
        },
    );
}

/// After the rejection, too few pairs are left.
#[test]
fn too_few_pairs_left_after_the_rejection_are_refused() {
    // Pointing 1 of two pairs matched to the same catalogue star, 600 px apart on the sensor: no
    // attitude images one direction at two places, one of them is rejected, and one pair does not
    // determine an attitude. (Two pairs of two different directions would always be kept: a
    // rotation fits any two, tilting the camera far off its initial value if it must — the
    // README, « The limits ».)
    let mut t = base();
    t.pairs[1].truncate(2);
    t.pairs[1][1].catalogue = t.pairs[1][0].catalogue;
    let o = t.pairs[1][0].observed;
    t.pairs[1][1].observed = [
        if o[0] < CENTRE[0] {
            o[0] + 600.0
        } else {
            o[0] - 600.0
        },
        o[1],
    ];
    let e = calibrate(CENTRE, FOCAL, &t.pointings()).unwrap_err();
    assert!(
        matches!(
            e,
            Error::PointingTooFewInliers {
                pointing: 1,
                inliers: 0 | 1
            }
        ),
        "{e:?}"
    );
    // Two pointings, four and three pairs, one of the three paired with the direction of another
    // star of its field (what a mismatch is): 6 kept for 7 parameters.
    let mut t = base();
    let field: Vec<_> = t.pairs[1].iter().map(|p| p.catalogue).collect();
    t.pairs[0].truncate(4);
    t.pairs[1].truncate(3);
    t.pairs[1][1].catalogue = field[10];
    refused(
        &t,
        Error::TooFewInliers {
            inliers: 6,
            parameters: 7,
        },
    );
}

#[test]
fn stars_that_determine_nothing_are_refused() {
    // Every star observed at the optical centre: no radius, no scale.
    let mut t = base();
    for p in t.pairs.iter_mut().flatten() {
        p.observed = CENTRE;
    }
    refused(&t, Error::Singular);
}

/// The prediction of a star refuses what it cannot project, and every error says what it is.
#[test]
fn a_prediction_refuses_what_it_cannot_project() {
    let s = base();
    let cal = calibrate(CENTRE, FOCAL, &s.pointings()).unwrap();
    let v = s.pairs[0][0].catalogue;
    assert_eq!(
        cal.project(2, v),
        Err(ApplyError::UnknownPointing { pointing: 2 })
    );
    assert_eq!(
        cal.project(0, [v[0], f64::NAN, v[2]]),
        Err(ApplyError::NotFinite)
    );
    assert!(matches!(
        cal.project(0, [2.0 * v[0], 2.0 * v[1], 2.0 * v[2]]),
        Err(ApplyError::NotUnit { norm }) if (norm - 2.0).abs() < 1e-12
    ));
    assert_eq!(
        cal.project(0, [-v[0], -v[1], -v[2]]),
        Err(ApplyError::BehindCamera)
    );
    assert!(cal.project(0, v).is_ok());
    assert!(
        Error::PointingTooFewPairs {
            pointing: 3,
            pairs: 1
        }
        .to_string()
        .contains("pointing 3")
    );
    assert!(
        ApplyError::UnknownPointing { pointing: 2 }
            .to_string()
            .contains('2')
    );
}
