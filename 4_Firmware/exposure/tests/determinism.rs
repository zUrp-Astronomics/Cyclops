// SOURCE: cyclops — 4_Firmware/exposure/tests/determinism.rs, the same inputs give the same outputs
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active
//
// The policy is a pure function of the frames observed: two executions on the same inputs are
// identical bit for bit, and a clone taken mid-run goes on as the original.

mod common;

use common::{CAMERA, CLEAR, NEED, NOMINAL, Sky, Step, World, drive, run};
use cyclops_exposure::{Policy, Setting};

/// Every field of every step, the floating-point ones by their bits.
fn bits(steps: &[Step]) -> Vec<String> {
    steps
        .iter()
        .map(|s| {
            format!(
                "{:x} {:x} {} {} {:x} {:x} {:x} {:?}",
                s.setting.exposure.to_bits(),
                s.setting.gain.to_bits(),
                s.found,
                s.saturated,
                s.background.to_bits(),
                s.proposal.setting.exposure.to_bits(),
                s.proposal.setting.gain.to_bits(),
                s.proposal.state,
            )
        })
        .collect()
}

/// A night: a cloud, then the Moon rising.
fn night(k: usize) -> Sky {
    match k {
        200..400 => Sky {
            transmission: 0.1,
            ..CLEAR
        },
        600.. => Sky {
            transmission: 1.0,
            background: 50.0 * 1.01f64.powi(k as i32 - 600),
        },
        _ => CLEAR,
    }
}

#[test]
fn two_executions_are_identical_bit_for_bit() {
    let world = World::field(NOMINAL, 20.0, 10.5, 1);
    let mut first = Policy::new(CAMERA, NEED).expect("valid");
    let mut second = Policy::new(CAMERA, NEED).expect("valid");
    let a = run(&mut first, &world, 1000, 2, 42, night);
    let b = run(&mut second, &world, 1000, 2, 42, night);
    assert_eq!(bits(&a), bits(&b));
    // The run went through every kind of answer, not a constant.
    let states: std::collections::BTreeSet<String> = a
        .iter()
        .map(|s| format!("{:?}", s.proposal.state))
        .collect();
    assert!(states.len() >= 4, "{states:?}");
}

#[test]
fn a_clone_goes_on_as_the_original() {
    // A scripted sky, a pure function of the frame and the setting: the count grows with t·g.
    let script = |k: usize, s: Setting| {
        let stars = ((s.exposure * s.gain * 300.0) as usize).min(400) + k % 7;
        (vec![12.0; stars], u32::from(k.is_multiple_of(50)) * 9, 0.01)
    };
    let mut original = Policy::new(CAMERA, NEED).expect("valid");
    let start = original.initial();
    let before = drive(&mut original, start, 300, script);
    let mut copy = original.clone();
    let from = before.last().expect("frames").proposal.setting;
    let a = drive(&mut original, from, 300, script);
    let b = drive(&mut copy, from, 300, script);
    assert_eq!(bits(&a), bits(&b));
}
