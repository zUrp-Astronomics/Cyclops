// SOURCE: cyclops — 4_Firmware/exposure/tests/prediction.rs, the descent's prediction is conservative
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active
//
// The descent predicts the stars of a darker rung by scaling each star's SNR by
// min(1, t'/t) × min(1, g'/g), a lower bound of the ratio of the SNRs whatever the regime (README,
// « The prediction »). On noise-free skies, where the measured SNR is the true one, a descent
// therefore never lands on a rung short of the aim — in the sky-limited regime, where the SNR goes
// as √t and the bound is loose, and where read noise dominates, where it is nearly exact, along
// the poses and along the gains.

mod common;

use common::{CAMERA, NEED, NOMINAL, Sensor, Sky, Step, World, run_from};
use cyclops_exposure::{Policy, Setting, State};

fn never_short_after_a_descent(world: &World, sky: Sky, first: Setting, label: &str) -> Vec<Step> {
    let mut policy = Policy::new(CAMERA, NEED).expect("valid");
    let steps = run_from(&mut policy, first, world, 200, 0, 1, |_| sky);
    let mut descents = 0;
    for pair in steps.windows(2) {
        if pair[0].proposal.state == State::Lowering {
            descents += 1;
            assert!(
                pair[1].found >= NEED.stars as usize,
                "{label}: {:?} → {:?}: {} stars",
                pair[0].setting,
                pair[1].setting,
                pair[1].found
            );
        }
    }
    assert!(descents >= 1, "{label}: no descent");
    steps
}

const QUIET: Sensor = Sensor {
    background_noise: 0.0,
    snr_noise: 0.0,
    full_scale: 1e12,
    ..NOMINAL
};

#[test]
fn sky_limited() {
    let world = World::field(QUIET, 200.0, 10.5, 2);
    let sky = Sky {
        transmission: 1.0,
        background: 2000.0,
    };
    let first = Setting {
        exposure: 2.0,
        gain: 1.0,
    };
    never_short_after_a_descent(&world, sky, first, "sky-limited");
}

#[test]
fn read_noise_limited_along_the_poses() {
    // No background, 30 e⁻ of read noise before the gain: the SNR of the faint stars goes as t.
    let sensor = Sensor {
        read_before: 30.0,
        read_after: 0.0,
        ..QUIET
    };
    let world = World::field(sensor, 200.0, 10.5, 2);
    let sky = Sky {
        transmission: 1.0,
        background: 0.0,
    };
    let first = Setting {
        exposure: 2.0,
        gain: 1.0,
    };
    never_short_after_a_descent(&world, sky, first, "read noise, poses");
}

#[test]
fn read_noise_limited_along_the_gains() {
    // No background, 30 e⁻ of read noise after the gain at gain 1: at a fixed pose the SNR of the
    // faint stars goes as g. The descent starts at the top and crosses the gains.
    let sensor = Sensor {
        read_before: 0.0,
        read_after: 30.0,
        ..QUIET
    };
    let world = World::field(sensor, 200.0, 10.5, 2);
    let sky = Sky {
        transmission: 1.0,
        background: 0.0,
    };
    let first = Setting {
        exposure: NEED.exposure_max,
        gain: CAMERA.gain_max,
    };
    let steps = never_short_after_a_descent(&world, sky, first, "read noise, gains");
    // Descents from one gain rung to another, the pose at the ceiling.
    assert!(steps.iter().any(|s| s.proposal.state == State::Lowering
        && s.setting.exposure == NEED.exposure_max
        && s.proposal.setting.exposure == NEED.exposure_max
        && s.proposal.setting.gain < s.setting.gain));
}
