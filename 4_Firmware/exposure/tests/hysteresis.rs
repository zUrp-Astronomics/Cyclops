// SOURCE: cyclops — 4_Firmware/exposure/tests/hysteresis.rs, no pumping
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active
//
// The policy does not pump (README, « The hysteresis »). At the limit, on a simulated sky, the
// asymmetry of its rules — climb as soon as the count is short, come down only on a prediction
// that keeps the aim with a margin — leaves at most one move over long seeded series. And on a
// scripted sky made to defeat the prediction, or to saturate the rung above a short one, the holds
// bound the reversals: each doubles the next hold, up to HOLD_LONGEST frames.

mod common;

use common::{
    CAMERA, CLEAR, NEED, NOMINAL, Sky, Step, World, drive, events, mean_found,
    predicted_noise_free, pumps, run, rung,
};
use cyclops_exposure::{
    Excess, HOLD_DECAY, HOLD_FIRST, HOLD_LONGEST, Limit, Need, Policy, Setting, State,
};

/// The most reversals the holds admit in `frames` frames: the first free, then one per hold, each
/// hold doubling from HOLD_FIRST to HOLD_LONGEST.
fn reversals_bound(frames: u64) -> usize {
    let (mut elapsed, mut len, mut count) = (0, HOLD_FIRST, 1);
    loop {
        len = (len * 2).min(HOLD_LONGEST);
        elapsed += len;
        if elapsed > frames {
            return count;
        }
        count += 1;
    }
}

fn at_the_limit(sky: Sky, label: &str) {
    let world = World::field(NOMINAL, 20.0, 10.5, 1);
    let probe = Policy::new(CAMERA, NEED).expect("valid");
    let ladder: Vec<Setting> = probe.ladder().collect();
    // The aim set at the mean count of the rung 0.28 s: that rung's count is over the aim one
    // frame in two.
    let limit = ladder
        .iter()
        .position(|s| (s.exposure - 0.28).abs() < 0.01)
        .expect("a rung");
    let aim = mean_found(&world, ladder[limit], sky, 2000, 17).round() as u32;
    let need = Need { stars: aim, ..NEED };
    // The precondition, computed on the truth: from the rung above, the stars predicted at the
    // limit rung miss the descent's threshold (aim + 2√aim) by more than three standard
    // deviations of a Poisson count. Then nothing brings the policy back down once it climbed.
    let predicted = predicted_noise_free(&world, ladder[limit + 1], ladder[limit], sky) as f64;
    let threshold = f64::from(aim) + 2.0 * f64::from(aim).sqrt();
    assert!(
        predicted + 3.0 * predicted.sqrt() < threshold,
        "{label}: predicted {predicted}, threshold {threshold}"
    );
    for seed in 0..10 {
        let mut policy = Policy::new(CAMERA, need).expect("valid");
        let steps = run(&mut policy, &world, 5000, 2, seed, |_| sky);
        let reached = steps
            .iter()
            .position(|s| s.found >= aim as usize)
            .expect("reached");
        let rungs: Vec<usize> = steps[reached..]
            .iter()
            .map(|s| rung(&policy, s.setting))
            .collect();
        let distinct = rungs.windows(2).filter(|w| w[0] != w[1]).count();
        assert!(
            distinct <= 1,
            "{label}, seed {seed}: {distinct} moves after the aim"
        );
        assert!(
            rungs.windows(2).all(|w| w[1] >= w[0]),
            "{label}, seed {seed}: came down"
        );
        assert_eq!(
            pumps(&steps, HOLD_FIRST as usize),
            0,
            "{label}, seed {seed}"
        );
    }
}

#[test]
fn at_the_limit_one_move_at_most_over_long_series() {
    // The background of the periurban sky (annex B: 19 mag/″²), and a dark one, where the read
    // noise dominates and the scaling of the SNR with the pose is nearly linear: the prediction
    // is then nearly exact, and only the margin keeps the descent away.
    at_the_limit(CLEAR, "periurban");
    at_the_limit(
        Sky {
            transmission: 1.0,
            background: 0.5,
        },
        "dark",
    );
}

/// The scripted sky that defeats the prediction: up to `short` included, one star fewer than the
/// aim; above, four times the aim at an SNR of 1000, which predicts the aim kept far below.
fn deceiving(
    policy: &Policy,
    short: usize,
) -> impl FnMut(usize, Setting) -> (Vec<f64>, u32, f64) + '_ {
    move |_, setting| {
        if rung(policy, setting) <= short {
            (vec![6.0; NEED.stars as usize - 1], 0, 0.01)
        } else {
            (vec![1000.0; 4 * NEED.stars as usize], 0, 0.01)
        }
    }
}

/// The frames of the events (a state entered) that `wanted` selects.
fn event_frames(steps: &[Step], wanted: impl Fn(State) -> bool) -> Vec<usize> {
    let mut frames = Vec::new();
    let mut before = false;
    for (k, step) in steps.iter().enumerate() {
        let now = wanted(step.proposal.state);
        if now && !before {
            frames.push(k);
        }
        before = now;
    }
    frames
}

/// Each event after the first comes at least the doubled hold after the one before.
fn spaced_by_doubling_holds(frames: &[usize], label: &str) {
    let mut len = HOLD_FIRST;
    for (k, pair) in frames.windows(2).enumerate() {
        len = (len * 2).min(HOLD_LONGEST);
        let gap = (pair[1] - pair[0]) as u64;
        assert!(
            gap > len,
            "{label}: reversal {}: {gap} frames, the hold {len}",
            k + 1
        );
    }
}

#[test]
fn a_sky_that_defeats_the_prediction_cannot_make_it_pump() {
    const FRAMES: usize = 20_000;
    let probe = Policy::new(CAMERA, NEED).expect("valid");
    let short = rung(&probe, probe.initial()) + 2;
    let mut policy = probe.clone();
    let start = policy.initial();
    let steps = {
        let script = deceiving(&probe, short);
        drive(&mut policy, start, FRAMES, script)
    };
    // Without the hold, it would come down every other frame. With it, each descent into the
    // short rungs is followed by a climb, and the next descent waits a hold twice as long.
    let descents = event_frames(&steps, |s| s == State::Lowering);
    assert!(
        descents.len() >= 2,
        "the scripted sky deceives the prediction"
    );
    assert!(
        descents.len() <= reversals_bound(FRAMES as u64),
        "{} descents, bound {}",
        descents.len(),
        reversals_bound(FRAMES as u64)
    );
    spaced_by_doubling_holds(&descents, "descents");
    assert_eq!(pumps(&steps, HOLD_FIRST as usize), 0);
}

#[test]
fn a_saturating_rung_above_a_short_one_cannot_make_it_pump() {
    const FRAMES: usize = 20_000;
    let probe = Policy::new(CAMERA, NEED).expect("valid");
    let short = rung(&probe, probe.initial()) + 2;
    let mut policy = probe.clone();
    let start = policy.initial();
    // Up to `short`, one star fewer than the aim; above, the aim, and ten saturated stars.
    let steps = drive(&mut policy, start, FRAMES, |_, setting| {
        if rung(&probe, setting) <= short {
            (vec![20.0; NEED.stars as usize - 1], 0, 0.01)
        } else {
            (vec![20.0; NEED.stars as usize], 10, 0.01)
        }
    });
    let back_offs = event_frames(&steps, |s| s == State::BackingOff(Excess::SaturatedStars));
    assert!(back_offs.len() >= 2);
    assert!(back_offs.len() <= reversals_bound(FRAMES as u64));
    spaced_by_doubling_holds(&back_offs, "back-offs");
    // Between the probes, the policy says why it stays: the rung above saturated.
    assert!(steps.iter().any(|s| s.proposal.state
        == State::Ceiling {
            limit: Limit::SaturatedStars,
            starved: false
        }));
    // A probe is one frame up and back; never twice in a row.
    assert_eq!(pumps(&steps, HOLD_FIRST as usize), 0);
}

#[test]
fn the_holds_shorten_again_when_the_sky_stops_deceiving() {
    let probe = Policy::new(CAMERA, NEED).expect("valid");
    let short = rung(&probe, probe.initial()) + 2;
    // Deceived long enough for the descent hold to reach its longest.
    let mut policy = probe.clone();
    let start = policy.initial();
    let deceived = {
        let script = deceiving(&probe, short);
        drive(&mut policy, start, 12_000, script)
    };
    let descents = event_frames(&deceived, |s| s == State::Lowering);
    assert!(descents.len() >= reversals_bound(4000));
    // A cloud, scripted: three frames short (a climb), then plenty, which a descent follows once
    // the hold is over. `after` is the frames from the cloud's end to the descent.
    let honest = |cloud: usize| {
        move |k: usize, _: Setting| {
            if (cloud..cloud + 3).contains(&k) {
                (vec![6.0; 5], 0, 0.01)
            } else {
                (vec![1000.0; 4 * NEED.stars as usize], 0, 0.01)
            }
        }
    };
    let after = |steps: &[Step], cloud: usize| {
        steps[cloud + 3..]
            .iter()
            .position(|s| s.proposal.state == State::Lowering)
            .expect("a descent")
    };
    let last = *deceived.last().expect("frames");
    // Right after the deceit, the hold is the longest: the descent waits ~HOLD_LONGEST frames.
    let mut slow = policy.clone();
    let steps = drive(&mut slow, last.proposal.setting, 2000, honest(10));
    assert!(after(&steps, 10) as u64 >= HOLD_LONGEST - 3);
    // After 7 decays without a reversal (HOLD_LONGEST → HOLD_FIRST), the descent follows within
    // two first holds (the cloud's climb follows the quiet descents: a reversal, which doubles
    // HOLD_FIRST once).
    let quiet = 7 * HOLD_DECAY as usize + 100;
    let steps = drive(
        &mut policy,
        last.proposal.setting,
        quiet + 100,
        honest(quiet),
    );
    assert!((after(&steps, quiet) as u64) <= 2 * HOLD_FIRST);
    assert_eq!(events(&steps[..quiet], |s| s == State::Rising), 0);
}
