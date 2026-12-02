// SOURCE: cyclops — 4_Firmware/law/tests/determinism.rs, two identical runs are identical
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! The law is deterministic: two identical runs, through the noise, the periodic error, the dead
//! zone, the saturation, the step bound, a fall of the confidence and a command period above the
//! step, are identical bit for bit; and a copy of the law taken midway continues identically.

// The two axes are indexed together across several arrays: a range reads plainer than zips.
#![allow(clippy::needless_range_loop)]

mod common;

use common::*;
use cyclops_law::Law;

fn scenario() -> Scenario {
    let mut s = standard();
    s.lines = vec![Line {
        harmonic: 1.0,
        amplitude: [C::polar(20.0 * ARCSEC, 0.3), C::polar(2.0 * ARCSEC, -1.0)],
    }];
    s.estimate_error = (0.1, 0.1);
    s.dead_zone = 1.0 * ARCSEC;
    s
}

fn law(s: &Scenario) -> Law {
    let mut bounds = loose_bounds(s);
    bounds.step = [0.5 * ARCSEC, 0.5 * ARCSEC];
    bounds.period = 0.5;
    Law::new(bounds).unwrap()
}

/// A large initial error (saturation, step bound), the dead zone, c from 1 to 0 at 150 s.
#[test]
fn two_identical_runs_are_identical_bit_for_bit() {
    let s = scenario();
    let start = State {
        deviation: [300.0 * ARCSEC, -200.0 * ARCSEC],
        estimate: [300.0 * ARCSEC, -200.0 * ARCSEC],
        drift: [0.0, 0.0],
    };
    let confidence = |t: f64| if t < 150.0 { 1.0 } else { 0.0 };
    let one = run(&s, &mut law(&s), start, 2400, 70, &confidence);
    let two = run(&s, &mut law(&s), start, 2400, 70, &confidence);
    let issued = commands(&one);
    for (what, seen) in [
        (
            "a bound of value",
            issued.iter().any(|c| c.value_bound.contains(&true)),
        ),
        (
            "a bound of step",
            issued.iter().any(|c| c.step_bound.contains(&true)),
        ),
        ("the dead zone", issued.iter().any(|c| c.dead_zone)),
        ("a wait", issued.len() < one.len()),
    ] {
        assert!(seen, "the run never met {what}");
    }
    assert_eq!(bits(&one), bits(&two));

    let mut first = law(&s);
    let _ = run(&s, &mut first, start, 1000, 71, &confidence);
    let mut copy = first;
    let after = State {
        deviation: [1.0 * ARCSEC, 2.0 * ARCSEC],
        estimate: [1.5 * ARCSEC, 2.5 * ARCSEC],
        drift: [0.1 * ARCSEC, 0.0],
    };
    let later = Scenario {
        start_time: 1000.0 * s.h,
        ..s.clone()
    };
    let a = run(&later, &mut first, after, 1000, 72, &confidence);
    let b = run(&later, &mut copy, after, 1000, 72, &confidence);
    assert_eq!(bits(&a), bits(&b));
    assert_eq!(first, copy);
}
