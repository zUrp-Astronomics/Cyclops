// SOURCE: cyclops — 4_Firmware/law/tests/confidence.rs, the confidence weighs the anticipation
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! At c = 0 the anticipation is null, bit for bit; c weighs it linearly; when c falls from 1 to
//! 0 the anticipation leaves the command within the bound of step.

// The two axes are indexed together across several arrays: a range reads plainer than zips.
#![allow(clippy::needless_range_loop)]

mod common;

use common::*;
use cyclops_law::{Bounds, Input, Law, Outcome, Vector};

fn input(date: f64, periodic: Vector, confidence: f64) -> Input {
    Input {
        date,
        deviation: [3.0 * ARCSEC, -ARCSEC],
        drift: [0.4 * ARCSEC, -0.2 * ARCSEC],
        periodic,
        confidence,
        response: matmul(&rotation(0.2), &eq_response(40.0_f64.to_radians())),
        time_constant: 2.0,
        dead_zone: 0.0,
    }
}

fn loose() -> Bounds {
    Bounds {
        value: VALUE,
        step: VALUE.map(|v| 2.0 * v),
        period: 1.0,
    }
}

fn command(law: &mut Law, x: &Input) -> cyclops_law::Command {
    match law.step(x).unwrap() {
        Outcome::Command(c) => c,
        Outcome::Wait { next } => panic!("a wait until {next}"),
    }
}

/// At c = 0, any v̂_PE gives the bits of v̂_PE = 0; at c = 0.5 the command is the mean of c = 0's
/// and c = 1's, within 10⁻¹³ of its scale (the law is affine in c).
#[test]
fn at_c_0_the_anticipation_is_null_and_c_weighs_it_linearly() {
    let zero = command(&mut Law::new(loose()).unwrap(), &input(0.0, [0.0; 2], 0.0));
    let mut rng = Rng::new(40);
    for _ in 0..1000 {
        let v = [
            (2.0 * rng.uniform() - 1.0) * 5.0 * ARCSEC,
            (2.0 * rng.uniform() - 1.0) * 5.0 * ARCSEC,
        ];
        let c0 = command(&mut Law::new(loose()).unwrap(), &input(0.0, v, 0.0));
        assert_eq!(c0.command.map(f64::to_bits), zero.command.map(f64::to_bits));
        let c1 = command(&mut Law::new(loose()).unwrap(), &input(0.0, v, 1.0));
        let half = command(&mut Law::new(loose()).unwrap(), &input(0.0, v, 0.5));
        for j in 0..2 {
            let mean = 0.5 * (c0.command[j] + c1.command[j]);
            let scale = c0.command[j].abs() + c1.command[j].abs();
            assert!((half.command[j] - mean).abs() <= 1e-13 * scale);
        }
    }
}

/// From the command at c = 1 (v̂_PE of 5″/s on ξ, −2″/s on η), c falls to 0 and stays there: each
/// step is within its bound (0.5″/s and 0.3″/s) and flagged until the command reaches c = 0's, in
/// as many commands as `|Δ|/step` rounded up (the fractions are not integers), then it is c = 0's,
/// bit for bit, and moves no more.
#[test]
fn when_c_falls_to_0_the_anticipation_leaves_within_the_step_bound() {
    let v = [5.0 * ARCSEC, -2.0 * ARCSEC];
    let bounds = Bounds {
        value: VALUE,
        step: [0.5 * ARCSEC, 0.3 * ARCSEC],
        period: 1.0,
    };
    let with = command(&mut Law::new(loose()).unwrap(), &input(0.0, v, 1.0)).command;
    let without = command(&mut Law::new(loose()).unwrap(), &input(0.0, v, 0.0)).command;
    let needed: [usize; 2] = std::array::from_fn(|j| {
        let n = (with[j] - without[j]).abs() / bounds.step[j];
        assert!(
            n.fract() > 0.01 && n.fract() < 0.99,
            "an integer number of steps"
        );
        n.ceil() as usize
    });

    let mut law = Law::from_command(bounds, with).unwrap();
    for k in 0..3 {
        let c = command(&mut law, &input(k as f64, v, 1.0));
        assert_eq!(c.command, with);
        assert!(!bound(&c));
    }
    let mut previous = with;
    for k in 0..40 {
        let c = command(&mut law, &input(3.0 + k as f64, v, 0.0));
        for j in 0..2 {
            assert!((c.command[j] - previous[j]).abs() <= bounds.step[j]);
            assert_eq!(
                c.step_bound[j],
                k + 1 < needed[j],
                "column {j}, command {k}"
            );
            if k + 1 >= needed[j] {
                assert_eq!(c.command[j].to_bits(), without[j].to_bits());
            }
        }
        previous = c.command;
    }
}
