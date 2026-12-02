// SOURCE: cyclops — 4_Firmware/actuator/tests/identifiability.rs, what is not identifiable is said, with its reason
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! Each [`Reason`] on the excitation that produces it, and what stays measured beside it: no
//! parameter is returned with a value it was not measured to have.

mod common;

use common::{ARCSEC, Scenario, T0, z};
use cyclops_actuator::{
    Axis, Command, Direction, Domain, Estimate, Identification, Levels, Param, Reason, SpringStage,
    identify,
};

use Axis::{Eta, Xi};
use Direction::{Falling, Rising};

fn column(c: Axis) -> [Param; 7] {
    [
        Param::Gain { row: Xi, column: c },
        Param::Gain {
            row: Eta,
            column: c,
        },
        Param::Delay(c),
        Param::Kappa(c, Rising),
        Param::Kappa(c, Falling),
        Param::Tau(c, Rising),
        Param::Tau(c, Falling),
    ]
}

fn reason(id: &Identification, p: Param) -> Option<Reason> {
    match id.estimate(p) {
        Estimate::NotIdentifiable(r) => Some(r),
        Estimate::Measured { .. } => None,
    }
}

/// Every parameter of `params` is measured, within 4 σ of the truth (6·10⁻⁵ each).
fn within(id: &Identification, sc: &Scenario, params: &[Param]) {
    for &p in params {
        let zp = z(id, &sc.truth, p).unwrap_or_else(|| panic!("{p:?}: {:?}", id.estimate(p)));
        assert!(zp.abs() < 4.0, "{p:?}: z = {zp}");
    }
}

#[test]
fn without_a_spring_kappa_is_compatible_with_zero_and_tau_is_not_identifiable() {
    let mut sc = Scenario::reference();
    sc.truth.kappa = [[0.0; 2]; 2];
    let id = identify(
        &sc.commands,
        &sc.measure(1),
        &Scenario::domain(),
        &Levels::default(),
    )
    .expect("identified");
    for c in [Xi, Eta] {
        for s in [Rising, Falling] {
            match id.estimate(Param::Kappa(c, s)) {
                Estimate::Measured { value, sigma } => {
                    assert!(
                        value.abs() < 3.0 * sigma,
                        "κ {c:?} {s:?} = {value} ± {sigma}"
                    )
                }
                e => panic!("κ {c:?} {s:?}: {e:?}"),
            }
            assert_eq!(
                reason(&id, Param::Tau(c, s)),
                Some(Reason::SpringNotDetected)
            );
            // The statistic that decided, at the first pass, τ held at the start's: above the
            // level, so not detected.
            let t = id.spring_test(c, s).expect("played");
            assert_eq!(t.stage, SpringStage::TauHeld, "{c:?} {s:?}");
            assert!(t.p_value > Levels::DEFAULT, "{c:?} {s:?}: {t:?}");
        }
    }
    within(
        &id,
        &sc,
        &[
            Param::Drift(Xi),
            Param::Drift(Eta),
            Param::Gain {
                row: Xi,
                column: Xi,
            },
            Param::Gain {
                row: Xi,
                column: Eta,
            },
            Param::Gain {
                row: Eta,
                column: Xi,
            },
            Param::Gain {
                row: Eta,
                column: Eta,
            },
            Param::Delay(Xi),
            Param::Delay(Eta),
        ],
    );
    // The response to the steps is not rejected at 1 %.
    assert!(id.fit.step_response.p_value > 0.01, "{:?}", id.fit);
}

#[test]
fn a_direction_never_stepped_is_not_identifiable() {
    // ξ rises twice (0 → A → 2A) and stays; η makes its round trips.
    let mut sc = Scenario::reference();
    let a = 20.0 * ARCSEC;
    for c in sc.commands.iter_mut() {
        c.u[0] = if c.t >= T0 + 13.0 {
            2.0 * a
        } else if c.t >= T0 + 5.0 {
            a
        } else {
            0.0
        };
    }
    let id = identify(
        &sc.commands,
        &sc.measure(1),
        &Scenario::domain(),
        &Levels::default(),
    )
    .expect("identified");
    assert_eq!(
        reason(&id, Param::Kappa(Xi, Falling)),
        Some(Reason::NoStepInDirection)
    );
    assert_eq!(
        reason(&id, Param::Tau(Xi, Falling)),
        Some(Reason::NoStepInDirection)
    );
    // Its spring's test is not played; the other direction's is, and detects.
    assert_eq!(id.spring_test(Xi, Falling), None);
    let t = id.spring_test(Xi, Rising).expect("played");
    assert!(t.p_value <= Levels::DEFAULT, "{t:?}");
    let mut rest: Vec<Param> = Param::ALL.to_vec();
    rest.retain(|p| *p != Param::Kappa(Xi, Falling) && *p != Param::Tau(Xi, Falling));
    within(&id, &sc, &rest);
}

#[test]
fn a_column_held_constant_hides_its_response_and_the_drift() {
    // η held at 5″/s all along: d + M·u is observable, not d.
    let mut sc = Scenario::reference();
    for c in sc.commands.iter_mut() {
        c.u[1] = 5.0 * ARCSEC;
    }
    let id = identify(
        &sc.commands,
        &sc.measure(1),
        &Scenario::domain(),
        &Levels::default(),
    )
    .expect("identified");
    for p in column(Eta) {
        assert_eq!(reason(&id, p), Some(Reason::NoStepOnColumn), "{p:?}");
    }
    for r in [Xi, Eta] {
        assert_eq!(
            reason(&id, Param::Drift(r)),
            Some(Reason::DriftConfoundedWithCommand { column: Eta })
        );
    }
    within(&id, &sc, &column(Xi));
}

#[test]
fn a_column_held_at_zero_hides_its_response_only() {
    let mut sc = Scenario::reference();
    for c in sc.commands.iter_mut() {
        c.u[1] = 0.0;
    }
    let id = identify(
        &sc.commands,
        &sc.measure(1),
        &Scenario::domain(),
        &Levels::default(),
    )
    .expect("identified");
    for p in column(Eta) {
        assert_eq!(reason(&id, p), Some(Reason::NoStepOnColumn), "{p:?}");
    }
    // Nothing tested on a column without a step; ξ's response is detected, by both gains.
    assert_eq!(id.column_test(Eta), None);
    assert_eq!(id.spring_test(Eta, Rising), None);
    assert_eq!(id.spring_test(Eta, Falling), None);
    let t = id.column_test(Xi).expect("played");
    assert!(t.dof == 2 && t.p_value <= Levels::DEFAULT, "{t:?}");
    within(&id, &sc, &column(Xi));
    within(&id, &sc, &[Param::Drift(Xi), Param::Drift(Eta)]);
}

#[test]
fn a_column_stepped_too_weakly_is_not_detected() {
    // η's steps of 0.002″/s: 0.016″ over a hold, against 0.3″ of noise per measurement. At
    // 20″/s η's gains are known to 3·10⁻⁴; at 10⁻⁴ of it, to about 3: their truth, near 1, is a
    // third of a σ.
    let mut sc = Scenario::reference();
    for c in sc.commands.iter_mut() {
        c.u[1] *= 1e-4;
    }
    let id = identify(
        &sc.commands,
        &sc.measure(1),
        &Scenario::domain(),
        &Levels::default(),
    )
    .expect("identified");
    for p in [
        Param::Gain {
            row: Xi,
            column: Eta,
        },
        Param::Gain {
            row: Eta,
            column: Eta,
        },
    ] {
        assert_eq!(
            reason(&id, p),
            Some(Reason::ColumnResponseNotDetected),
            "{p:?}"
        );
    }
    // The test was played, on both gains, and its p is above the level: the statistic that
    // decided is returned with the reason.
    let t = id.column_test(Eta).expect("played");
    assert!(t.dof == 2 && t.p_value > Levels::DEFAULT, "{t:?}");
    // Its delay and springs follow, by that reason or by one found before it (the first found is
    // kept: a delay at the edge of the domain, a spring not detected).
    for p in column(Eta) {
        assert!(reason(&id, p).is_some(), "{p:?}: {:?}", id.estimate(p));
    }
    within(&id, &sc, &column(Xi));
}

#[test]
fn a_step_seen_by_a_single_measurement_carries_no_information_on_its_spring() {
    // η's only step comes 10 ms before the last measurement, which alone follows it: on that one
    // date, the spring's effect is a multiple of the gains'.
    let mut sc = Scenario::reference();
    sc.commands.truncate(5);
    let measurements = sc.measure(1);
    let last = measurements.last().expect("measurements").t;
    sc.commands.push(Command {
        t: last - 0.01,
        u: [0.0, 20.0 * ARCSEC],
    });
    let id = identify(
        &sc.commands,
        &measurements,
        &Scenario::domain(),
        &Levels::default(),
    )
    .expect("identified");
    assert_eq!(
        reason(&id, Param::Kappa(Eta, Rising)),
        Some(Reason::NoInformation)
    );
    assert_eq!(
        reason(&id, Param::Tau(Eta, Rising)),
        Some(Reason::NoInformation)
    );
    // Without information on κ, its test is not played.
    assert_eq!(id.spring_test(Eta, Rising), None);
    assert_eq!(
        reason(&id, Param::Kappa(Eta, Falling)),
        Some(Reason::NoStepInDirection)
    );
    for p in column(Eta) {
        assert!(reason(&id, p).is_some(), "{p:?}: {:?}", id.estimate(p));
    }
    within(&id, &sc, &column(Xi));
}

#[test]
fn time_constants_outside_the_domain_are_not_identifiable_nor_their_kappa() {
    // The true τ are 0.7 to 2 s; the domain stops at 0.5 s.
    let sc = Scenario::reference();
    let domain = Domain {
        tau_max: 0.5,
        ..Scenario::domain()
    };
    let id =
        identify(&sc.commands, &sc.measure(1), &domain, &Levels::default()).expect("identified");
    for c in [Xi, Eta] {
        for s in [Rising, Falling] {
            for p in [Param::Kappa(c, s), Param::Tau(c, s)] {
                assert_eq!(
                    reason(&id, p),
                    Some(Reason::TimeConstantAtDomainEdge),
                    "{p:?}"
                );
            }
        }
    }
    // And the response to the steps says the model, so bounded, does not fit: its p is far below
    // any level a caller would take (10⁻¹³² on this draw).
    assert!(id.fit.step_response.p_value < 1e-6, "{:?}", id.fit);
}

#[test]
fn delays_outside_the_domain_are_not_identifiable() {
    // The true delays are 0.35 and 0.2 s; the domain stops at 0.1 s.
    let sc = Scenario::reference();
    let domain = Domain {
        delay_max: 0.1,
        ..Scenario::domain()
    };
    let id =
        identify(&sc.commands, &sc.measure(1), &domain, &Levels::default()).expect("identified");
    for c in [Xi, Eta] {
        assert_eq!(
            reason(&id, Param::Delay(c)),
            Some(Reason::DelayAtDomainEdge)
        );
    }
    // The response to the steps says it (10⁻⁶⁹ on this draw).
    assert!(id.fit.step_response.p_value < 1e-6, "{:?}", id.fit);
}

#[test]
fn commands_after_the_last_measurement_excite_nothing() {
    // The measurements stop at 4.9 s, at 25 Hz; the round trips start at 5 s.
    let mut sc = Scenario::reference();
    sc.end = T0 + 4.9;
    sc.period = 0.04;
    sc.jitter = 0.01;
    sc.gaps.clear();
    let id = identify(
        &sc.commands,
        &sc.measure(1),
        &Scenario::domain(),
        &Levels::default(),
    )
    .expect("identified");
    for c in [Xi, Eta] {
        for p in column(c) {
            assert_eq!(reason(&id, p), Some(Reason::NoStepOnColumn), "{p:?}");
        }
    }
    within(&id, &sc, &[Param::Drift(Xi), Param::Drift(Eta)]);
}
