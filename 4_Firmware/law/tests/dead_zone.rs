// SOURCE: cyclops — 4_Firmware/law/tests/dead_zone.rs, the dead zone acts on the feedback alone
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! The dead zone is a disc of radius w/2 around ê = 0: inside, no feedback, but −d̂ and the
//! anticipation pass; outside, ê is shrunk radially by w/2; at w = 0, it is ê itself.

// The two axes are indexed together across several arrays: a range reads plainer than zips.
#![allow(clippy::needless_range_loop)]

mod common;

use common::*;
use cyclops_law::{Bounds, Input, Law, Outcome, Vector};

const W: f64 = 2.0 * ARCSEC;

fn law() -> Law {
    Law::new(Bounds {
        value: VALUE,
        step: VALUE.map(|v| 2.0 * v),
        period: 1.0,
    })
    .unwrap()
}

fn input(deviation: Vector, dead_zone: f64) -> Input {
    Input {
        date: 0.0,
        deviation,
        drift: [0.4 * ARCSEC, -0.2 * ARCSEC],
        periodic: [1.5 * ARCSEC, 0.3 * ARCSEC],
        confidence: 0.7,
        response: matmul(&rotation(0.3), &eq_response(40.0_f64.to_radians())),
        time_constant: 2.0,
        dead_zone,
    }
}

fn command(x: &Input) -> cyclops_law::Command {
    match law().step(x).unwrap() {
        Outcome::Command(c) => c,
        Outcome::Wait { .. } => unreachable!(),
    }
}

/// `M̂⁻¹·(feedback − d̂ − c·v̂_PE)`, written independently.
fn formula(x: &Input, feedback: Vector) -> Vector {
    let bracket: Vector =
        std::array::from_fn(|i| feedback[i] - x.drift[i] - x.confidence * x.periodic[i]);
    apply(&inverse(&x.response), bracket)
}

fn assert_close(u: Vector, expected: Vector) {
    for j in 0..2 {
        assert!(
            (u[j] - expected[j]).abs() <= 1e-13 * expected[j].abs().max(1e-6),
            "u[{j}] = {:e}, expected {:e}",
            u[j],
            expected[j]
        );
    }
}

/// An error in the zone produces no feedback: the command is `M̂⁻¹·(−d̂ − c·v̂_PE)` (within 10⁻¹³
/// of the formula written independently), the same bits for every ê in the zone (its centre,
/// points across it, its edge from inside), and flagged.
#[test]
fn an_error_in_the_zone_gives_no_feedback_but_the_drift_and_the_anticipation_pass() {
    let centre = command(&input([0.0, 0.0], W));
    assert!(centre.dead_zone);
    assert_close(centre.command, formula(&input([0.0, 0.0], W), [0.0, 0.0]));
    let mut rng = Rng::new(30);
    for _ in 0..1000 {
        let (r, theta) = (
            W / 2.0 * rng.uniform().sqrt(),
            std::f64::consts::TAU * rng.uniform(),
        );
        let c = command(&input([r * theta.cos(), r * theta.sin()], W));
        assert!(c.dead_zone);
        assert_eq!(
            c.command.map(f64::to_bits),
            centre.command.map(f64::to_bits)
        );
    }
    let c = command(&input([W / 2.0, 0.0], W));
    assert!(c.dead_zone);
    assert_eq!(c.command, centre.command);
}

/// Outside the zone, the feedback is ê shrunk by w/2 along itself, over T_c: within 10⁻¹³ of
/// `(1 − (w/2)/|ê|)·ê/T_c` through the formula; the zone is a disc, not a square — (0.4w, 0.4w)
/// is outside though each component is below w/2.
#[test]
fn outside_the_zone_the_feedback_is_shrunk_radially() {
    let mut rng = Rng::new(31);
    for _ in 0..1000 {
        let r = W / 2.0 * (1.0 + 20.0 * rng.uniform()) + 1e-12;
        let theta = std::f64::consts::TAU * rng.uniform();
        let e = [r * theta.cos(), r * theta.sin()];
        let x = input(e, W);
        let c = command(&x);
        assert!(!c.dead_zone);
        let k = (1.0 - W / 2.0 / norm(e)) / x.time_constant;
        assert_close(c.command, formula(&x, e.map(|v| v * k)));
    }
    let corner = [0.4 * W, 0.4 * W];
    let x = input(corner, W);
    let c = command(&x);
    assert!(!c.dead_zone);
    assert_ne!(c.command, command(&input([0.0, 0.0], W)).command);
    let k = (1.0 - W / 2.0 / norm(corner)) / x.time_constant;
    assert_close(c.command, formula(&x, corner.map(|v| v * k)));
}

/// At a width of 0 there is no zone: the feedback is ê/T_c, the same bits as the formula's
/// bracket, and ê = 0 is not flagged.
#[test]
fn a_null_width_is_no_zone() {
    let e = [0.7 * ARCSEC, -1.3 * ARCSEC];
    let x = input(e, 0.0);
    let c = command(&x);
    assert!(!c.dead_zone);
    assert_close(c.command, formula(&x, e.map(|v| v / x.time_constant)));
    let c = command(&input([0.0, 0.0], 0.0));
    assert!(!c.dead_zone);
    assert_eq!(c.command, command(&input([0.0, 0.0], W)).command);
}
