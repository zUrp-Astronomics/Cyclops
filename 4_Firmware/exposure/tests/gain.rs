// SOURCE: cyclops — 4_Firmware/exposure/tests/gain.rs, the pose first, the gain beyond its ceiling
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active
//
// The rule of choice (README, « Gain or pose »): the pose climbs first, up to the ceiling; the gain
// rises only at the ceiling's pose; on the way down the gain falls first.

mod common;

use common::{CAMERA, CLEAR, NEED, NOMINAL, Sky, World, run, run_from};
use cyclops_exposure::{Excess, Need, Policy, Setting, State};

#[test]
fn the_ladder_puts_the_pose_first() {
    let policy = Policy::new(CAMERA, NEED).expect("valid");
    let ceiling = NEED.exposure_max;
    for setting in policy.ladder() {
        assert!(
            setting.gain == CAMERA.gain_min || setting.exposure == ceiling,
            "a gain above the lowest below the ceiling's pose: {setting:?}"
        );
    }
}

#[test]
fn a_faint_sky_raises_the_gain_only_at_the_ceiling_pose() {
    // Two stars brighter than V = 8 in the field, a dark sky: the aim is out of reach, the
    // policy climbs the whole ladder.
    let world = World::field(NOMINAL, 2.0, 10.5, 3);
    let dark = Sky {
        transmission: 1.0,
        background: 5.0,
    };
    let mut policy = Policy::new(CAMERA, NEED).expect("valid");
    let steps = run(&mut policy, &world, 60, 2, 11, |_| dark);
    assert!(
        steps
            .iter()
            .any(|s| s.proposal.setting.gain > CAMERA.gain_min)
    );
    for step in &steps {
        let s = step.proposal.setting;
        assert!(
            s.gain == CAMERA.gain_min || s.exposure == NEED.exposure_max,
            "{s:?}"
        );
    }
}

#[test]
fn a_back_off_from_the_top_lowers_the_gain_first() {
    // A ring 2 that starts at the top of the ladder, on a sky bright enough to saturate there:
    // the gain falls to its lowest before the pose leaves the ceiling. The aim is out of reach
    // (400 stars) so that no descent on plentiful stars jumps over the rungs, and no saturated
    // star is tolerated, so that the back-off goes on below the ceiling's pose.
    let world = World::field(NOMINAL, 20.0, 10.5, 1);
    let need = Need {
        stars: 400,
        saturated_max: 0,
        ..NEED
    };
    let mut policy = Policy::new(CAMERA, need).expect("valid");
    let top = policy.ladder().last().expect("a ladder");
    let steps = run_from(&mut policy, top, &world, 60, 0, 5, |_| CLEAR);
    // The background (0.53 of the range at 2 s and gain 16) and the saturated stars, both.
    assert_eq!(
        steps[0].proposal.state,
        State::BackingOff(Excess::Background)
    );
    assert!(steps[0].saturated > 0);
    let proposals: Vec<Setting> = steps.iter().map(|s| s.proposal.setting).collect();
    let first_short = proposals
        .iter()
        .position(|s| s.exposure < NEED.exposure_max)
        .expect("the pose leaves the ceiling");
    assert!(
        proposals[..first_short]
            .iter()
            .all(|s| s.exposure == NEED.exposure_max)
    );
    assert!(
        proposals[first_short..]
            .iter()
            .all(|s| s.gain == CAMERA.gain_min)
    );
    // And the gains went down without coming back up before the pose moved.
    for pair in proposals[..first_short].windows(2) {
        assert!(pair[1].gain <= pair[0].gain, "{pair:?}");
    }
}
