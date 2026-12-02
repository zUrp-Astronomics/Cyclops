// SOURCE: cyclops — 4_Firmware/actuator/tests/invalid.rs, invalid inputs refused by a typed error
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! Every input outside the crate's domain is refused by the error that says why, and nothing
//! panics.

mod common;

use common::Scenario;
use cyclops_actuator::{Command, Covariance, Domain, Error, Levels, Measurement, identify};

fn reference() -> (Vec<Command>, Vec<Measurement>, Domain) {
    let sc = Scenario::reference();
    (sc.commands.clone(), sc.measure(1), Scenario::domain())
}

#[test]
fn no_command_is_refused() {
    let (_, m, d) = reference();
    assert_eq!(
        identify(&[], &m, &d, &Levels::default()),
        Err(Error::NoCommand)
    );
}

#[test]
fn too_few_measurements_are_refused() {
    let (c, m, d) = reference();
    assert_eq!(
        identify(&c, &m[..99], &d, &Levels::default()),
        Err(Error::NotEnoughMeasurements {
            have: 99,
            need: 100
        })
    );
    assert!(identify(&c, &m[..100], &d, &Levels::default()).is_ok());
}

#[test]
fn commands_out_of_order_or_out_of_range_are_refused() {
    let (c, m, d) = reference();
    let mut bad = c.clone();
    bad[3].t = bad[2].t;
    assert_eq!(
        identify(&bad, &m, &d, &Levels::default()),
        Err(Error::CommandTimeNotIncreasing { index: 3 })
    );
    let mut bad = c.clone();
    bad[2].u[1] = f64::NAN;
    assert_eq!(
        identify(&bad, &m, &d, &Levels::default()),
        Err(Error::CommandNotFinite { index: 2 })
    );
    let mut bad = c.clone();
    bad[4].t = f64::INFINITY;
    assert_eq!(
        identify(&bad, &m, &d, &Levels::default()),
        Err(Error::CommandNotFinite { index: 4 })
    );
    let mut bad = c.clone();
    bad[1].u[0] = 1.5;
    assert_eq!(
        identify(&bad, &m, &d, &Levels::default()),
        Err(Error::CommandOutOfRange { index: 1 })
    );
}

#[test]
fn measurements_not_dated_increasing_are_refused() {
    let (c, m, d) = reference();
    let mut bad = m.clone();
    bad[50].t = bad[49].t;
    assert_eq!(
        identify(&c, &bad, &d, &Levels::default()),
        Err(Error::MeasurementTimeNotIncreasing { index: 50 })
    );
    let mut bad = m.clone();
    bad.swap(10, 11);
    assert_eq!(
        identify(&c, &bad, &d, &Levels::default()),
        Err(Error::MeasurementTimeNotIncreasing { index: 11 })
    );
}

#[test]
fn nan_anywhere_in_a_measurement_is_refused() {
    let (c, m, d) = reference();
    let fields: [fn(&mut Measurement); 6] = [
        |x| x.t = f64::NAN,
        |x| x.p[0] = f64::NAN,
        |x| x.p[1] = f64::INFINITY,
        |x| x.cov.xi_xi = f64::NAN,
        |x| x.cov.xi_eta = f64::NAN,
        |x| x.cov.eta_eta = f64::NEG_INFINITY,
    ];
    for set in fields {
        let mut bad = m.clone();
        set(&mut bad[7]);
        assert_eq!(
            identify(&c, &bad, &d, &Levels::default()),
            Err(Error::MeasurementNotFinite { index: 7 })
        );
    }
}

#[test]
fn a_covariance_not_positive_definite_is_refused() {
    let (c, m, d) = reference();
    let v = m[0].cov.xi_xi;
    for cov in [
        Covariance {
            xi_xi: 0.0,
            xi_eta: 0.0,
            eta_eta: v,
        },
        Covariance {
            xi_xi: -v,
            xi_eta: 0.0,
            eta_eta: v,
        },
        Covariance {
            xi_xi: v,
            xi_eta: 0.0,
            eta_eta: 0.0,
        },
        // Correlation of 1: singular.
        Covariance {
            xi_xi: v,
            xi_eta: v,
            eta_eta: v,
        },
        Covariance {
            xi_xi: v,
            xi_eta: 2.0 * v,
            eta_eta: v,
        },
    ] {
        let mut bad = m.clone();
        bad[20].cov = cov;
        assert_eq!(
            identify(&c, &bad, &d, &Levels::default()),
            Err(Error::CovarianceNotPositiveDefinite { index: 20 }),
            "{cov:?}"
        );
    }
}

#[test]
fn a_measurement_out_of_range_is_refused() {
    let (c, m, d) = reference();
    let v = m[0].cov.xi_xi;
    let cases: [fn(&mut Measurement, f64); 5] = [
        |x, _| x.p[1] = 11.0,
        |x, _| x.t = 2e9,
        |x, v| {
            x.cov = Covariance {
                xi_xi: 2.0,
                xi_eta: 0.0,
                eta_eta: v,
            }
        },
        // A σ of 10⁻¹³ rad.
        |x, v| {
            x.cov = Covariance {
                xi_xi: 1e-26,
                xi_eta: 0.0,
                eta_eta: v,
            }
        },
        // Positive definite, of correlation 1 − 10⁻¹³: its second pivot, v(1 − ρ²) ≈ 4·10⁻²⁵ rad²,
        // is a σ under 10⁻¹² rad.
        |x, v| {
            x.cov = Covariance {
                xi_xi: v,
                xi_eta: v * (1.0 - 1e-13),
                eta_eta: v,
            }
        },
    ];
    for (i, set) in cases.iter().enumerate() {
        let mut bad = m.clone();
        set(&mut bad[30], v);
        assert_eq!(
            identify(&c, &bad, &d, &Levels::default()),
            Err(Error::MeasurementOutOfRange { index: 30 }),
            "case {i}"
        );
    }
}

#[test]
fn a_measurement_before_the_first_command_is_refused() {
    let (mut c, m, d) = reference();
    c[0].t = m[0].t + 0.01;
    assert_eq!(
        identify(&c, &m, &d, &Levels::default()),
        Err(Error::MeasurementBeforeFirstCommand)
    );
}

#[test]
fn an_invalid_domain_is_refused() {
    let (c, m, d) = reference();
    for bad in [
        Domain {
            delay_max: 0.0,
            ..d
        },
        Domain {
            delay_max: -1.0,
            ..d
        },
        Domain {
            delay_max: f64::NAN,
            ..d
        },
        Domain { tau_min: 0.0, ..d },
        Domain { tau_min: 9.0, ..d },
        Domain { tau_min: 8.0, ..d },
        Domain {
            tau_max: f64::INFINITY,
            ..d
        },
        Domain { tau_max: 2e6, ..d },
    ] {
        assert_eq!(
            identify(&c, &m, &bad, &Levels::default()),
            Err(Error::InvalidDomain),
            "{bad:?}"
        );
    }
}

/// A level is a probability strictly between 0 and 1: 0 would never detect, 1 always.
#[test]
fn a_level_outside_zero_one_is_refused() {
    let (c, m, d) = reference();
    let ok = Levels::default();
    for bad in [
        0.0,
        1.0,
        -0.1,
        1.5,
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
    ] {
        for levels in [Levels { column: bad, ..ok }, Levels { spring: bad, ..ok }] {
            assert_eq!(
                identify(&c, &m, &d, &levels),
                Err(Error::InvalidLevels),
                "{levels:?}"
            );
        }
    }
    // The edges of the open interval are accepted.
    let levels = Levels {
        column: f64::MIN_POSITIVE,
        spring: 1.0 - f64::EPSILON,
    };
    assert!(identify(&c, &m, &d, &levels).is_ok());
}

/// The review of #249: ξ stepped to 20″/s before the measurements and held there, η's round trips
/// after them. Over the measured range ξ's command never changes: only d + M·u is observable, and
/// the drift came out measured, 10⁴ σ from its truth, the residual white. A change of the command
/// before the first measurement is refused: what the measurements follow must be established.
/// The same record, its first command the one in force when the measurements start, is accepted,
/// and says the drift is confounded with ξ's command.
#[test]
fn a_command_changed_before_the_first_measurement_is_refused() {
    use common::{ARCSEC, T0};
    use cyclops_actuator::{Axis, Estimate, Param, Reason};
    let a = 20.0 * ARCSEC;
    let mut sc = Scenario::reference();
    let mut commands = vec![
        Command {
            t: T0,
            u: [0.0, 0.0],
        },
        Command {
            t: T0 + 5.0,
            u: [a, 0.0],
        },
    ];
    let mut t = T0 + 105.0;
    for level in [a, 0.0, -a, 0.0] {
        commands.push(Command { t, u: [a, level] });
        t += 8.0;
    }
    sc.commands = commands;
    sc.start = T0 + 100.0;
    sc.end = t + 8.0;
    sc.gaps.clear();
    let m = sc.measure(1);
    assert_eq!(
        identify(&sc.commands, &m, &Scenario::domain(), &Levels::default()),
        Err(Error::CommandChangeBeforeFirstMeasurement { index: 1 })
    );
    let mut rebased = sc.commands[1..].to_vec();
    rebased[0].t = m[0].t;
    let id = identify(&rebased, &m, &Scenario::domain(), &Levels::default()).expect("identified");
    for r in [Axis::Xi, Axis::Eta] {
        assert_eq!(
            id.estimate(Param::Drift(r)),
            Estimate::NotIdentifiable(Reason::DriftConfoundedWithCommand { column: Axis::Xi })
        );
    }
}
