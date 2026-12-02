// SOURCE: cyclops — 4_Firmware/exposure/tests/start.rs, the start and the ladder
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active
//
// Without history the policy proposes 0.1 s (spec, § La mesure: « Elle part de 100 ms »), or the
// nearest pose the camera and the cadence admit; the ladder holds the camera's ends and keeps its
// steps between a quarter and three quarters of a stop.

mod common;

use common::{CAMERA, NEED};
use cyclops_exposure::{Camera, Need, Policy, RUNG_RATIO, Setting};

fn initial(camera: Camera, need: Need) -> Setting {
    Policy::new(camera, need).expect("valid").initial()
}

#[test]
fn without_history_the_pose_is_100_ms_at_the_lowest_gain() {
    assert_eq!(
        initial(CAMERA, NEED),
        Setting {
            exposure: 0.1,
            gain: 1.0
        }
    );
}

#[test]
fn without_history_the_pose_is_the_nearest_admitted() {
    let slow = Camera {
        exposure_min: 0.2,
        ..CAMERA
    };
    assert_eq!(initial(slow, NEED).exposure, 0.2);
    let short = Camera {
        exposure_max: 0.08,
        ..CAMERA
    };
    assert_eq!(initial(short, NEED).exposure, 0.08);
    // The cadence's ceiling below 100 ms: the start is the ceiling.
    let fast = Need {
        exposure_max: 0.05,
        ..NEED
    };
    assert_eq!(initial(CAMERA, fast).exposure, 0.05);
    // A camera of a single pose.
    let fixed = Camera {
        exposure_min: 0.3,
        exposure_max: 0.3,
        ..CAMERA
    };
    assert_eq!(initial(fixed, NEED).exposure, 0.3);
}

#[test]
fn the_start_is_a_rung_even_next_to_an_end() {
    // 0.1 s is 11 % above the camera's minimum, closer than the quarter stop that drops the other
    // rungs of the series: it is kept, the policy starts there.
    let camera = Camera {
        exposure_min: 0.09,
        ..CAMERA
    };
    let policy = Policy::new(camera, NEED).expect("valid");
    let poses: Vec<f64> = policy.ladder().map(|s| s.exposure).collect();
    assert_eq!(poses[0], 0.09);
    assert_eq!(poses[1], 0.1);
    assert_eq!(policy.initial().exposure, 0.1);
}

#[test]
fn the_ladder_holds_the_ends_and_steps_of_half_a_stop() {
    for (camera, need) in [
        (CAMERA, NEED),
        (
            Camera {
                exposure_min: 1e-3,
                exposure_max: 1.0,
                gain_min: 1.0,
                gain_max: 1.0,
                background_max: 0.5,
            },
            Need {
                exposure_max: 5.0,
                ..NEED
            },
        ),
        (
            Camera {
                exposure_min: 32e-6,
                exposure_max: 1000.0,
                gain_min: 2.5,
                gain_max: 400.0,
                background_max: 0.9,
            },
            Need {
                exposure_max: 0.33,
                ..NEED
            },
        ),
    ] {
        let ladder: Vec<Setting> = Policy::new(camera, need).expect("valid").ladder().collect();
        let ceiling = camera.exposure_max.min(need.exposure_max);
        assert_eq!(
            ladder[0],
            Setting {
                exposure: camera.exposure_min,
                gain: camera.gain_min
            }
        );
        assert_eq!(
            *ladder.last().unwrap(),
            Setting {
                exposure: ceiling,
                gain: camera.gain_max
            }
        );
        // Between neighbours, a ratio of t·g from a quarter stop to three quarters (the ends of
        // the ranges), half a stop elsewhere; one rounding of the products allowed.
        let (low, high) = (
            RUNG_RATIO.sqrt() * (1.0 - 1e-12),
            RUNG_RATIO.powf(1.5) * (1.0 + 1e-12),
        );
        for pair in ladder.windows(2) {
            let ratio = (pair[1].exposure * pair[1].gain) / (pair[0].exposure * pair[0].gain);
            assert!(low <= ratio && ratio <= high, "{pair:?}: ratio {ratio}");
        }
        // No pose above the ceiling, the cadence's included.
        assert!(ladder.iter().all(|s| s.exposure <= ceiling));
    }
}
