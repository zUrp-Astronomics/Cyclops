// SOURCE: cyclops — 4_Firmware/actuator/tests/unmodelled.rs, a dynamic the model does not contain is said
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! A response the model does not explain leaves in the residual what the steps do not account
//! for, and the response to the steps says so with its p, rather than letting κ and τ absorb it
//! silently. The level is the caller's: each property names the one it is stated at.

mod common;

use common::{Resonance, Scenario, per_seed};
use cyclops_actuator::{Levels, identify};

#[test]
fn a_resonance_of_the_response_is_seen_by_the_response_to_the_steps() {
    // Each step rings at 1.5 Hz, decaying in 1.5 s, with 0.6 of the step in velocity. (The power
    // of the test against this ringing, over 1 000 draws, is in README, « The residual ».)
    let mut sc = Scenario::reference();
    let plain = sc.clone();
    sc.resonance = Some(Resonance {
        amplitude: 0.6,
        frequency: 1.5,
        decay: 1.5,
    });
    // What was added, on the sky: about 8 σ of the noise at its first swing, less after.
    let ringing = (0..7000)
        .map(|i| {
            let t = sc.start + 0.01 * i as f64;
            let (a, b) = (sc.position(t), plain.position(t));
            (a[0] - b[0]).abs().max((a[1] - b[1]).abs())
        })
        .fold(0.0, f64::max);
    assert!(
        ringing > 7.0 * sc.sigma && ringing < 9.0 * sc.sigma,
        "{} σ",
        ringing / sc.sigma
    );

    let levels = Levels::default();
    let id =
        identify(&sc.commands, &sc.measure(1), &Scenario::domain(), &levels).expect("identified");
    // Far below any level a caller would take: 10⁻³⁴ on this draw.
    assert!(
        id.fit.step_response.p_value < 1e-6,
        "{:?}",
        id.fit.step_response
    );
    // The same draw without the resonance is not rejected at 1 %.
    let id = identify(
        &plain.commands,
        &plain.measure(1),
        &Scenario::domain(),
        &levels,
    )
    .expect("identified");
    assert!(
        id.fit.step_response.p_value > 0.01,
        "{:?}",
        id.fit.step_response
    );
}

/// The level of the next test: 1 %.
const LEVEL: f64 = 0.01;

/// A ringing of about 4 σ at its first swing, at the edge of what the test sees. Its power at 1 %
/// was measured at 790 of 1 000 draws (README, « The residual »); the bound asks a majority, 26 of
/// 50, which that power misses with a probability under 10⁻⁵ (the binomial of mean 39.5 and σ 2.9,
/// 4.7 σ below). A test that saw nothing of it would reject at its level, 1 %: 0.5 of 50.
#[test]
fn a_resonance_at_the_edge_of_the_test_is_seen_on_most_draws() {
    let mut sc = Scenario::reference();
    let plain = sc.clone();
    sc.resonance = Some(Resonance {
        amplitude: 0.3,
        frequency: 1.5,
        decay: 1.5,
    });
    let ringing = (0..7000)
        .map(|i| {
            let t = sc.start + 0.01 * i as f64;
            let (a, b) = (sc.position(t), plain.position(t));
            (a[0] - b[0]).abs().max((a[1] - b[1]).abs())
        })
        .fold(0.0, f64::max);
    assert!(
        ringing > 3.5 * sc.sigma && ringing < 4.5 * sc.sigma,
        "{} σ",
        ringing / sc.sigma
    );
    let p: Vec<f64> = per_seed(50, |seed| {
        identify(
            &sc.commands,
            &sc.measure(seed),
            &Scenario::domain(),
            &Levels::default(),
        )
        .expect("identified")
        .fit
        .step_response
        .p_value
    });
    let seen = p.iter().filter(|&&p| p <= LEVEL).count();
    assert!(seen >= 26, "{seen} of 50 draws rejected at {LEVEL}");
}
