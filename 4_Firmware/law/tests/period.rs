// SOURCE: cyclops — 4_Firmware/law/tests/period.rs, the command period
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! The law commands at its own cadence: no new command before `last + period`, whatever the
//! cadence of the calls; the loop estimating at 8 Hz and commanding at 1 Hz holds the type 2.

// The two axes are indexed together across several arrays: a range reads plainer than zips.
#![allow(clippy::needless_range_loop)]

mod common;

use common::*;
use cyclops_law::{Bounds, Error, Input, Law, Outcome};

fn input(date: f64) -> Input {
    Input {
        date,
        deviation: [3.0 * ARCSEC, -ARCSEC],
        drift: [0.4 * ARCSEC, -0.2 * ARCSEC],
        periodic: [0.0, 0.0],
        confidence: 1.0,
        response: eq_response(40.0_f64.to_radians()),
        time_constant: 2.0,
        dead_zone: 0.0,
    }
}

/// With a period of 1 s and calls every 0.125 s: the first call commands at once; the seven
/// next wait, each saying the next date, 1 s; the eighth commands, and says 2 s. A late call
/// (2.3 s) commands and puts the next at 3.3 s; a call at the last command's own date waits; a
/// call before it is refused, and the law is unchanged.
#[test]
fn no_new_command_before_its_period() {
    let bounds = Bounds {
        value: VALUE,
        step: VALUE,
        period: 1.0,
    };
    let mut law = Law::new(bounds).unwrap();
    let mut issued = Vec::new();
    for k in 0..16 {
        let t = k as f64 * 0.125;
        match law.step(&input(t)).unwrap() {
            Outcome::Command(c) => {
                assert_eq!(c.date, t);
                assert_eq!(c.next, t + 1.0);
                issued.push(t);
            }
            Outcome::Wait { next } => {
                assert_eq!(next, issued.last().unwrap() + 1.0);
                assert!(t < next);
            }
        }
    }
    assert_eq!(issued, [0.0, 1.0]);
    match law.step(&input(2.3)).unwrap() {
        Outcome::Command(c) => assert_eq!(c.next, 2.3 + 1.0),
        other => panic!("{other:?}"),
    }
    assert_eq!(
        law.step(&input(2.3)).unwrap(),
        Outcome::Wait { next: 2.3 + 1.0 }
    );
    let before = law;
    assert_eq!(
        law.step(&input(2.2)),
        Err(Error::DateNotIncreasing {
            previous: 2.3,
            date: 2.2
        })
    );
    assert_eq!(law, before);
}

/// The loop estimating at 8 Hz and commanding every second (8 samples): commands only at the
/// whole seconds, held between, and without noise the deviation under the drift tends to 0 as at
/// the step h (within 10⁻¹⁵ rad after 300 s; the rounding's tolerance of `type2`).
#[test]
fn the_loop_commands_at_its_own_cadence_and_holds_the_type_2() {
    let mut s = standard();
    s.sigma = 0.0;
    let mut bounds = loose_bounds(&s);
    bounds.period = 1.0;
    let mut law = Law::new(bounds).unwrap();
    let trace = run(&s, &mut law, REST, 4800, 50, &|_| 1.0);
    for (k, x) in trace.iter().enumerate() {
        match x.outcome {
            Outcome::Command(c) => {
                assert_eq!(k % 8, 0, "a command at t = {} s", x.t);
                assert!(!bound(&c));
            }
            Outcome::Wait { next } => {
                assert_ne!(k % 8, 0, "no command at t = {} s", x.t);
                assert_eq!(next, (k / 8 + 1) as f64);
                assert_eq!(x.command, trace[k - 1].command);
            }
        }
    }
    for x in &trace[2400..] {
        assert!(
            x.deviation.iter().all(|e| e.abs() <= 1e-15),
            "t = {} s: e = {:?}",
            x.t,
            x.deviation
        );
    }
}
