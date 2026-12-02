// SOURCE: cyclops — 4_Firmware/exposure/tests/saturation.rs, the back-off on saturated stars
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active
//
// Too many saturated stars bring the brightness down; with plentiful stars the back-off goes as far
// down as the descent on the stars predicted would.

mod common;

use common::{CAMERA, CLEAR, NEED, NOMINAL, Sensor, World, run};
use cyclops_exposure::{Excess, Need, Policy, State};

#[test]
fn too_many_saturated_stars_bring_the_pose_down() {
    // Optics a hundred times more collecting (a 114 mm aperture instead of 11.4): at 0.1 s a dozen
    // stars saturate, more than the 3 tolerated.
    let sensor = Sensor {
        flux0: 1e8,
        ..NOMINAL
    };
    let world = World::field(sensor, 20.0, 10.5, 1);
    for seed in 0..10 {
        let mut policy = Policy::new(CAMERA, NEED).expect("valid");
        let steps = run(&mut policy, &world, 200, 2, seed, |_| CLEAR);
        assert!(steps[0].saturated > NEED.saturated_max);
        assert_eq!(
            steps[0].proposal.state,
            State::BackingOff(Excess::SaturatedStars)
        );
        assert!(steps[0].proposal.setting.exposure < 0.1);
        // Once the proposals apply, nothing saturates beyond the tolerance and the aim is held.
        for step in &steps[30..] {
            assert!(step.saturated <= NEED.saturated_max, "seed {seed}");
            assert!(step.found >= NEED.stars as usize, "seed {seed}");
        }
    }
}

#[test]
fn a_back_off_with_few_stars_takes_one_rung() {
    // The same optics, a field of a few bright stars only (V < 6), none tolerated saturated: the
    // back-off cannot count on the stars, it takes a rung at a time.
    let sensor = Sensor {
        flux0: 1e8,
        ..NOMINAL
    };
    let world = World::field(sensor, 20.0, 6.0, 1);
    let need = Need {
        saturated_max: 0,
        ..NEED
    };
    let mut policy = Policy::new(CAMERA, need).expect("valid");
    let ladder: Vec<_> = policy.ladder().collect();
    let steps = run(&mut policy, &world, 40, 0, 1, |_| CLEAR);
    let mut backed = 0;
    for step in &steps {
        if step.proposal.state == State::BackingOff(Excess::SaturatedStars) {
            assert!(step.found < NEED.stars as usize);
            let from = ladder
                .iter()
                .position(|&s| s == step.setting)
                .expect("a rung");
            let to = ladder
                .iter()
                .position(|&s| s == step.proposal.setting)
                .expect("a rung");
            assert_eq!(to + 1, from);
            backed += 1;
        }
    }
    assert!(backed >= 2);
}
