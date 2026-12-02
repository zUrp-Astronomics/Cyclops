// SOURCE: cyclops — 4_Firmware/register/tests/timing.rs, the time per frame on the host
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! The time of a registration per frame, on the host, for 300 stars and for 20 (10 % missing,
//! 10 % intruders, 5 % spurious; the affine asked for). Not a check: a measure, run by hand, in
//! release, and written into the README:
//!
//! ```text
//! cargo test --locked --release -p cyclops-register --test timing -- --ignored --nocapture
//! ```

mod common;

use common::{HELD, Recipe, Scene};
use cyclops_register::{Input, Model, Register};
use std::time::Instant;

#[test]
#[ignore = "a measure, run by hand in release"]
fn time_per_frame() {
    for stars in [300, 20] {
        let scenes: Vec<_> = (0..50)
            .map(|s| Scene::new(s, &Recipe::rough(stars)))
            .collect();
        let mut reg = Register::new(stars, 2 * stars);
        let rounds = 20_000 / stars.max(1) * 10;
        let start = Instant::now();
        let mut sink = 0.0;
        for r in 0..rounds {
            let scene = &scenes[r % scenes.len()];
            let out = reg
                .register(&Input {
                    reference: &scene.reference,
                    frame: &scene.frame,
                    prediction: scene.prediction,
                    held: HELD,
                    model: Model::Affine,
                })
                .unwrap();
            sink += out.solution.map_or(0.0, |s| s.held.delta[0]);
        }
        let per = start.elapsed().as_secs_f64() / rounds as f64;
        println!(
            "{stars} stars: {:.1} µs per frame ({rounds} frames; {sink:.0})",
            per * 1e6
        );
    }
}
