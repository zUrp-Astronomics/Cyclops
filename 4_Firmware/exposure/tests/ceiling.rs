// SOURCE: cyclops — 4_Firmware/exposure/tests/ceiling.rs, the ceiling reached without enough stars
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active
//
// The policy climbs while the stars are missing, up to the top of the ladder (the cadence's pose,
// the highest gain); there without enough stars, it says so and searches no further.

mod common;

use common::{CAMERA, NEED, NOMINAL, Sky, World, run, rung};
use cyclops_exposure::{Limit, MAX_CLIMB, Need, Policy, State};

/// A sky with no background to stop the climb: only the top does.
const BLACK: Sky = Sky {
    transmission: 1.0,
    background: 0.0,
};

#[test]
fn no_star_climbs_to_the_top_and_says_so() {
    let world = World {
        sensor: NOMINAL,
        fluxes: Vec::new(),
    };
    for delay in [0, 2] {
        let mut policy = Policy::new(CAMERA, NEED).expect("valid");
        let start = rung(&policy, policy.initial());
        let top = policy.ladder().len() - 1;
        let steps = run(&mut policy, &world, 1000, delay, 1, |_| BLACK);
        // No star: each climb is MAX_CLIMB rungs.
        let climbs = (top - start).div_ceil(MAX_CLIMB);
        let at_top = steps
            .iter()
            .position(|s| rung(&policy, s.setting) == top)
            .expect("the top is reached");
        assert!(
            at_top <= climbs * (delay + 1),
            "delay {delay}: frame {at_top}"
        );
        // There, it says so, and stays: no search further.
        for step in &steps[at_top..] {
            assert_eq!(
                step.proposal.state,
                State::Ceiling {
                    limit: Limit::Top,
                    starved: true
                }
            );
            assert_eq!(rung(&policy, step.proposal.setting), top);
        }
    }
}

#[test]
fn a_usable_measure_short_of_the_aim_is_not_starved() {
    // Enough stars for the minimum (10), not for the aim (300). The bright stars saturate at the
    // highest gains: tolerated here, so that only the top stops the climb.
    let world = World::field(NOMINAL, 20.0, 10.5, 1);
    let need = Need {
        stars: 300,
        saturated_max: u32::MAX,
        ..NEED
    };
    let mut policy = Policy::new(CAMERA, need).expect("valid");
    let steps = run(&mut policy, &world, 200, 2, 1, |_| BLACK);
    let last = steps.last().expect("frames");
    assert!(last.found >= need.stars_min as usize && last.found < need.stars as usize);
    assert_eq!(
        last.proposal.state,
        State::Ceiling {
            limit: Limit::Top,
            starved: false
        }
    );
}

#[test]
fn the_pose_never_exceeds_the_cadence() {
    let world = World {
        sensor: NOMINAL,
        fluxes: Vec::new(),
    };
    let need = Need {
        exposure_max: 0.15,
        ..NEED
    };
    let mut policy = Policy::new(CAMERA, need).expect("valid");
    let steps = run(&mut policy, &world, 100, 0, 1, |_| BLACK);
    assert!(steps.iter().all(|s| s.proposal.setting.exposure <= 0.15));
    assert_eq!(
        steps.last().expect("frames").proposal.setting.exposure,
        0.15
    );
}
