// SOURCE: cyclops — 4_Firmware/exposure/tests/sky_change.rs, a sky that changes
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active
//
// The policy follows the sky: a cloud that passes (the stars fall, then come back), a background
// that rises slowly (the Moon, the dawn).

mod common;

use common::{CAMERA, CLEAR, NEED, NOMINAL, Sky, World, predicted_noise_free, run, rung};
use cyclops_exposure::{BACKGROUND_CLIMB, Excess, Limit, Policy, Setting, State};

const DELAY: usize = 2;

#[test]
fn a_cloud_passes_and_the_pose_comes_back() {
    // A cloud lets 5 % of the starlight through from frame 100 to frame 299.
    let world = World::field(NOMINAL, 20.0, 10.5, 1);
    let cloud = |k: usize| {
        if (100..300).contains(&k) {
            Sky {
                transmission: 0.05,
                ..CLEAR
            }
        } else {
            CLEAR
        }
    };
    let ladder: Vec<Setting> = Policy::new(CAMERA, NEED).expect("valid").ladder().collect();
    let top = ladder.len() - 1;
    for seed in 0..10 {
        let mut policy = Policy::new(CAMERA, NEED).expect("valid");
        let steps = run(&mut policy, &world, 600, DELAY, seed, cloud);
        let before = rung(&policy, steps[99].setting);
        assert!(steps[99].found >= NEED.stars as usize);
        // Under the cloud: it climbs at once, then says it is stuck without stars.
        assert_eq!(steps[100].proposal.state, State::Rising, "seed {seed}");
        let under = steps[299].proposal.state;
        assert!(
            matches!(under, State::Ceiling { starved: true, .. }),
            "seed {seed}: {under:?}"
        );
        // After it: back to the aim, at most two rungs above the rung it held before (the descent
        // is conservative: below), within one applied frame per rung to come down (a back-off or
        // a descent each takes at least one).
        let back = steps[300..]
            .iter()
            .position(|s| {
                s.found >= NEED.stars as usize
                    && s.proposal.state == State::Stable
                    && rung(&policy, s.setting) <= before + 2
            })
            .expect("it comes back");
        assert!(
            back <= (top - before) * (DELAY + 1),
            "seed {seed}: {back} frames"
        );
        let after: Vec<usize> = steps[300 + back..]
            .iter()
            .map(|s| rung(&policy, s.setting))
            .collect();
        assert!(
            after.windows(2).all(|w| w[0] == w[1]),
            "seed {seed}: it moves again"
        );
    }
    // Why two rungs above at most: from three rungs above, the stars predicted two rungs above
    // (on the truth, without noise) clear the descent's threshold aim + 2√aim by more than two
    // standard deviations of a Poisson count — an over-estimate of the prediction's noise, which
    // comes only from the stars near the threshold — so the descent goes on below. From two
    // rungs above, the prediction one rung above is at the threshold, and from one rung above,
    // at the rung held before, under it: the descent is conservative (tests/hysteresis.rs).
    let mut policy = Policy::new(CAMERA, NEED).expect("valid");
    let steps = run(&mut policy, &world, 100, DELAY, 0, |_| CLEAR);
    let before = rung(&policy, steps[99].setting);
    let predicted =
        predicted_noise_free(&world, ladder[before + 3], ladder[before + 2], CLEAR) as f64;
    let aim = f64::from(NEED.stars);
    assert!(
        predicted - 2.0 * predicted.sqrt() >= aim + 2.0 * aim.sqrt(),
        "{predicted}"
    );
}

#[test]
fn a_rising_background_brings_the_brightness_down() {
    // The background rises by 1 % per frame, from 50 e⁻/s/px to 20 000 over 600 frames: the
    // Moon rising, the dawn.
    let world = World::field(NOMINAL, 20.0, 10.5, 1);
    let moon = |k: usize| Sky {
        transmission: 1.0,
        background: 50.0 * 1.01f64.powi(k as i32),
    };
    for seed in 0..10 {
        let mut policy = Policy::new(CAMERA, NEED).expect("valid");
        let steps = run(&mut policy, &world, 600, DELAY, seed, moon);
        let first = steps
            .iter()
            .position(|s| s.proposal.state == State::BackingOff(Excess::Background))
            .expect("a back-off on the background");
        // From the first back-off, the brightness proposed never rises again while the background
        // does.
        for pair in steps[first..].windows(2) {
            let b = |s: Setting| s.exposure * s.gain;
            assert!(
                b(pair[1].proposal.setting) <= b(pair[0].proposal.setting),
                "seed {seed}"
            );
        }
        // A background above the camera's limit is answered at once: never more frames in a row
        // than the proposal takes to apply, and never further above it than the rise over those
        // frames (1 % per frame, 3 frames: 3 %) and three standard deviations of the
        // estimate's noise (0.5 %): 5 %.
        let mut run_length = 0;
        for step in &steps {
            if step.background > CAMERA.background_max {
                run_length += 1;
                assert!(run_length <= DELAY + 1, "seed {seed}");
                assert!(
                    step.background < CAMERA.background_max * 1.05,
                    "seed {seed}"
                );
            } else {
                run_length = 0;
            }
        }
        // The stars run out under the background: it says so, the background as the limit.
        let last = steps.last().expect("frames").proposal.state;
        assert!(
            matches!(
                last,
                State::Ceiling {
                    limit: Limit::Background,
                    ..
                }
            ),
            "seed {seed}: {last:?}"
        );
    }
}

#[test]
fn a_climb_never_aims_into_the_background() {
    // A sky too poor in stars for the aim, under a strong background: the climb stops at the last
    // rung whose predicted background is under BACKGROUND_CLIMB × background_max, and stays there.
    let world = World::field(NOMINAL, 2.0, 10.5, 4);
    let bright = Sky {
        transmission: 1.0,
        background: 400.0,
    };
    let mut policy = Policy::new(CAMERA, NEED).expect("valid");
    let steps = run(&mut policy, &world, 200, DELAY, 3, |_| bright);
    // The prediction starts from the measured background, whose estimate has a noise of 0.5 %:
    // six standard deviations, 3 %, above the limit at most.
    let limit = BACKGROUND_CLIMB * CAMERA.background_max;
    for step in &steps {
        let s = step.proposal.setting;
        let level = bright.background * s.exposure * s.gain / NOMINAL.full_scale;
        assert!(level <= limit * 1.03, "{s:?}: {level}");
    }
    assert_eq!(
        steps.last().expect("frames").proposal.state,
        State::Ceiling {
            limit: Limit::Background,
            starved: true
        }
    );
}
