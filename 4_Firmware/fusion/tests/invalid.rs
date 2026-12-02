// SOURCE: cyclops — 4_Firmware/fusion/tests/invalid.rs, the refusals of the fusion
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! Every invalid input is refused by its typed error, never a panic, and a refused input leaves
//! the fusion exactly as it was (its every field, through its `Debug` form, which writes each f64
//! in full).

mod common;

use common::config;
use cyclops_fusion::{Absolute, Config, Covariance, Error, Fusion, Input, Measure};

const C: Covariance = [[1e-10, 2e-11], [2e-11, 1e-10]];

fn m(date: f64, position: [f64; 2], covariance: Covariance) -> Measure {
    Measure {
        date,
        position,
        covariance,
    }
}

fn abs(date: f64, position: [f64; 2], covariance: Covariance, latency: f64) -> Absolute {
    Absolute {
        measure: m(date, position, covariance),
        latency,
    }
}

/// A fusion anchored at date 1, with a relative alone at 2 after it.
fn anchored() -> Fusion {
    let mut f = Fusion::new(config()).unwrap();
    f.frame(
        Some(&m(1.0, [1e-4, 2e-4], C)),
        Some(&abs(1.0, [3e-4, 1e-4], C, 0.3)),
    )
    .unwrap();
    f.frame(Some(&m(2.0, [1e-4, 2e-4], C)), None).unwrap();
    f
}

/// Asserts that a frame is refused with `error`, and that the fusion did not change.
fn refused_frame(f: &mut Fusion, r: Option<&Measure>, a: Option<&Absolute>, error: Error) {
    let before = format!("{f:?}");
    assert_eq!(f.frame(r, a), Err(error));
    assert_eq!(
        format!("{f:?}"),
        before,
        "the refusal {error:?} changed the state"
    );
    assert!(!error.to_string().is_empty());
}

fn refused_anchor(f: &mut Fusion, anchor: &Measure, error: Error) {
    let before = format!("{f:?}");
    assert_eq!(f.rereference(anchor), Err(error));
    assert_eq!(
        format!("{f:?}"),
        before,
        "the refusal {error:?} changed the state"
    );
}

#[test]
fn a_config_outside_its_domain_is_refused() {
    let ok = config();
    for t in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        let c = Config {
            time_constant: t,
            ..ok
        };
        assert_eq!(Fusion::new(c).err(), Some(Error::TimeConstantOutOfDomain));
    }
    for q in [-1e-20, f64::NAN, f64::INFINITY] {
        let c = Config {
            drift_density: q,
            ..ok
        };
        assert_eq!(Fusion::new(c).err(), Some(Error::DriftDensityOutOfDomain));
    }
    for k in [0.0, -3.0, f64::NAN, f64::INFINITY] {
        let c = Config { gate: k, ..ok };
        assert_eq!(Fusion::new(c).err(), Some(Error::GateOutOfDomain));
    }
    for n in [0, 1] {
        let c = Config {
            confirmations: n,
            ..ok
        };
        assert_eq!(Fusion::new(c).err(), Some(Error::ConfirmationsOutOfDomain));
    }
    // The edges of the domain are accepted: no drift, two confirmations.
    assert!(
        Fusion::new(Config {
            drift_density: 0.0,
            confirmations: 2,
            ..ok
        })
        .is_ok()
    );
}

#[test]
fn not_finite_inputs_are_refused() {
    let mut f = anchored();
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let r = Input::Relative;
        refused_frame(
            &mut f,
            Some(&m(bad, [0.0, 0.0], C)),
            None,
            Error::NotFinite { input: r },
        );
        refused_frame(
            &mut f,
            Some(&m(3.0, [bad, 0.0], C)),
            None,
            Error::NotFinite { input: r },
        );
        refused_frame(
            &mut f,
            Some(&m(3.0, [0.0, bad], C)),
            None,
            Error::NotFinite { input: r },
        );
        let a = Input::Absolute;
        refused_frame(
            &mut f,
            None,
            Some(&abs(bad, [0.0, 0.0], C, 0.1)),
            Error::NotFinite { input: a },
        );
        refused_frame(
            &mut f,
            None,
            Some(&abs(3.0, [0.0, bad], C, 0.1)),
            Error::NotFinite { input: a },
        );
        for (i, j) in [(0, 0), (0, 1), (1, 1)] {
            let mut c = C;
            c[i][j] = bad;
            c[j][i] = bad;
            refused_frame(
                &mut f,
                Some(&m(3.0, [0.0, 0.0], c)),
                None,
                Error::CovarianceNotFinite { input: r },
            );
            refused_frame(
                &mut f,
                None,
                Some(&abs(3.0, [0.0, 0.0], c, 0.1)),
                Error::CovarianceNotFinite { input: a },
            );
            refused_anchor(
                &mut f,
                &m(2.0, [0.0, 0.0], c),
                Error::CovarianceNotFinite {
                    input: Input::Anchor,
                },
            );
        }
        refused_anchor(
            &mut f,
            &m(2.0, [bad, 0.0], C),
            Error::NotFinite {
                input: Input::Anchor,
            },
        );
        refused_frame(
            &mut f,
            None,
            Some(&abs(3.0, [0.0, 0.0], C, bad)),
            Error::LatencyOutOfDomain,
        );
    }
    refused_frame(
        &mut f,
        None,
        Some(&abs(3.0, [0.0, 0.0], C, -1e-9)),
        Error::LatencyOutOfDomain,
    );
}

#[test]
fn covariances_not_symmetric_or_not_positive_definite_are_refused() {
    let mut f = anchored();
    let r = Input::Relative;
    let a = Input::Absolute;
    let asym = [[1e-10, 2e-11], [2.000_000_000_000_001e-11, 1e-10]];
    refused_frame(
        &mut f,
        Some(&m(3.0, [0.0, 0.0], asym)),
        None,
        Error::NotSymmetric { input: r },
    );
    refused_frame(
        &mut f,
        None,
        Some(&abs(3.0, [0.0, 0.0], asym, 0.1)),
        Error::NotSymmetric { input: a },
    );
    refused_anchor(
        &mut f,
        &m(2.0, [0.0, 0.0], asym),
        Error::NotSymmetric {
            input: Input::Anchor,
        },
    );
    for bad in [
        [[-1e-10, 0.0], [0.0, 1e-10]],    // a negative variance
        [[1e-10, 0.0], [0.0, -1e-10]],    // the other
        [[1e-10, 2e-10], [2e-10, 1e-10]], // a negative determinant
        [[1e-10, 1e-10], [1e-10, 1e-10]], // singular: semi-definite only
        [[0.0, 0.0], [0.0, 0.0]],         // zero: semi-definite only
    ] {
        refused_frame(
            &mut f,
            Some(&m(3.0, [0.0, 0.0], bad)),
            None,
            Error::NotPositiveDefinite { input: r },
        );
        refused_frame(
            &mut f,
            None,
            Some(&abs(3.0, [0.0, 0.0], bad, 0.1)),
            Error::NotPositiveDefinite { input: a },
        );
    }
    // An anchor may be semi-definite, not indefinite.
    for bad in [
        [[-1e-10, 0.0], [0.0, 1e-10]],
        [[0.0, 1e-12], [1e-12, 1e-10]],
        [[1e-10, 2e-10], [2e-10, 1e-10]],
        [[1e-10, 0.0], [0.0, -1e-30]],
    ] {
        refused_anchor(
            &mut f,
            &m(2.0, [0.0, 0.0], bad),
            Error::NotPositiveDefinite {
                input: Input::Anchor,
            },
        );
    }
    let mut g = f.clone();
    g.rereference(&m(2.0, [0.0, 0.0], [[1e-10, 1e-10], [1e-10, 1e-10]]))
        .unwrap();
}

#[test]
fn a_frame_must_be_one_frame_and_later_than_the_last() {
    let mut f = anchored();
    refused_frame(&mut f, None, None, Error::EmptyFrame);
    refused_frame(
        &mut f,
        Some(&m(3.0, [0.0, 0.0], C)),
        Some(&abs(3.000_000_000_000_000_4, [0.0, 0.0], C, 0.1)),
        Error::DateMismatch {
            relative: 3.0,
            absolute: 3.000_000_000_000_000_4,
        },
    );
    for date in [2.0, 1.5, -1e9] {
        refused_frame(
            &mut f,
            Some(&m(date, [0.0, 0.0], C)),
            None,
            Error::DateNotIncreasing {
                previous: 2.0,
                date,
            },
        );
    }
    // A refused frame does not advance the date: the frame at 3 still comes.
    f.frame(Some(&m(3.0, [0.0, 0.0], C)), None).unwrap();
}

#[test]
fn the_order_of_the_calls_is_checked() {
    let mut f = Fusion::new(config()).unwrap();
    refused_frame(
        &mut f,
        Some(&m(1.0, [0.0, 0.0], C)),
        None,
        Error::NotAnchored,
    );
    refused_anchor(&mut f, &m(1.0, [0.0, 0.0], C), Error::NoAimToAnchor);
    f.frame(None, Some(&abs(1.0, [0.0, 0.0], C, 0.1))).unwrap();
    refused_frame(
        &mut f,
        Some(&m(1.5, [0.0, 0.0], C)),
        None,
        Error::NotAnchored,
    );
    refused_anchor(
        &mut f,
        &m(0.9, [0.0, 0.0], C),
        Error::AnchorNotLastFrame {
            last: 1.0,
            anchor: 0.9,
        },
    );
    f.rereference(&m(1.0, [0.0, 0.0], C)).unwrap();
    f.frame(Some(&m(1.5, [0.0, 0.0], C)), None).unwrap();
}

#[test]
fn quantities_that_overflow_are_refused() {
    let huge = [[1e308, 0.0], [0.0, 1e308]];
    // The first pair: Σ_a + Σ_r overflows.
    let mut f = Fusion::new(config()).unwrap();
    refused_frame(
        &mut f,
        Some(&m(1.0, [0.0, 0.0], huge)),
        Some(&abs(1.0, [0.0, 0.0], huge, 0.1)),
        Error::NotRepresentable,
    );
    // The first pair: a − r overflows.
    refused_frame(
        &mut f,
        Some(&m(1.0, [-1e308, 0.0], C)),
        Some(&abs(1.0, [1e308, 0.0], C, 0.1)),
        Error::NotRepresentable,
    );
    // A pair after the anchor: its innovation overflows.
    let mut f = anchored();
    refused_frame(
        &mut f,
        Some(&m(3.0, [-1e308, 0.0], C)),
        Some(&abs(3.0, [1e308, 0.0], C, 0.1)),
        Error::NotRepresentable,
    );
    // A relative alone: Σ_r + P overflows, P being 10³⁰⁸ rad² after a pair of 5·10³⁰⁷ each.
    let half = [[5e307, 0.0], [0.0, 5e307]];
    let mut f = Fusion::new(config()).unwrap();
    f.frame(
        Some(&m(1.0, [0.0, 0.0], half)),
        Some(&abs(1.0, [1e308, 0.0], half, 0.1)),
    )
    .unwrap();
    refused_frame(
        &mut f,
        Some(&m(2.0, [0.0, 0.0], huge)),
        None,
        Error::NotRepresentable,
    );
    // A relative alone: r + b̂ overflows, b̂ being 10³⁰⁸ rad.
    refused_frame(
        &mut f,
        Some(&m(2.0, [1e308, 0.0], C)),
        None,
        Error::NotRepresentable,
    );
    // A change of reference: last aim − anchor overflows, and Σ_last + Σ_anchor.
    f.frame(None, Some(&abs(2.0, [1e308, 0.0], huge, 0.1)))
        .unwrap();
    refused_anchor(&mut f, &m(2.0, [-1e308, 0.0], C), Error::NotRepresentable);
    refused_anchor(&mut f, &m(2.0, [0.0, 0.0], huge), Error::NotRepresentable);
}
