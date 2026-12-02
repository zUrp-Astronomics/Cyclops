// SOURCE: cyclops — 4_Firmware/solve/tests/negative.rs
// AUTHOR: engineer
// DATE: 2026-10-11
// STATUS: active

//! The negative corpus: synthetic images in which any solution is false by construction —
//! nothing in them is a star of the sky at its place. Black and flat images, noise, cloudy skies,
//! stars placed at random (from one star to hundreds), hot pixels. Every image is declared with
//! a field of the test database's band (20°, 22° and 24°).
//!
//! **The assertion: no solution is accepted.** Under the default validity parameters, the ones
//! the witnesses of `witness.rs` solve with: without the witnesses, this corpus could pass with
//! a solver that solves nothing.
//!
//! There is no time bound (`common::UNREACHED_BUDGET`), and a timeout fails the test: a search
//! cut short has not shown that it accepts nothing, and a slow test machine must neither turn a
//! search into a pass nor fail it. What can still cut a search is tetra3's backstop of ten
//! million patterns, a count, the same on every machine.
//!
//! Real fields poor in stars do not belong here: whether a solution there is false is for an
//! independent resolution to say, in the measurement campaign.

mod common;

use common::{FIELDS_DEG, clouds, flat, hot_pixels, image, noise, random_stars};
use cyclops_solve::outcome::Failure;

/// Processes `pixels` at each field of [`FIELDS_DEG`]; panics if a solution is accepted or a
/// search was cut short. Returns the failures, for the counts the test prints.
fn assert_none_accepted(name: &str, pixels: Vec<f32>) -> Vec<&'static str> {
    let mut solver = common::solver_unreached_budget();
    let image = image(pixels);
    let mut kinds = Vec::new();
    for field in FIELDS_DEG {
        let outcome = solver.process(&image, field);
        match &outcome.result {
            Ok(solution) => panic!(
                "{name}, declared {field}°: a solution was accepted on an image without sky: \
                 {solution:?}"
            ),
            Err(failure @ Failure::Timeout { .. }) => {
                panic!("{name}, declared {field}°: the search was cut short: {failure}")
            }
            Err(failure) => {
                println!(
                    "{name}, declared {field}°: {} stars, {failure}",
                    outcome.stars_extracted
                );
                kinds.push(failure.kind());
            }
        }
    }
    kinds
}

#[test]
fn black_and_flat_images() {
    assert_none_accepted("black", flat(0.0));
    assert_none_accepted("flat", flat(200.0));
    assert_none_accepted("saturated", flat(16380.0));
}

#[test]
fn noise_only() {
    for seed in 1..=3 {
        assert_none_accepted(&format!("noise σ5 seed {seed}"), noise(5.0, seed));
    }
    assert_none_accepted("noise σ50", noise(50.0, 4));
}

#[test]
fn cloudy_skies() {
    for seed in 1..=4 {
        assert_none_accepted(&format!("clouds seed {seed}"), clouds(seed));
    }
}

#[test]
fn hot_pixels_only() {
    for (count, seed) in [(50, 1), (500, 2)] {
        assert_none_accepted(&format!("{count} hot pixels"), hot_pixels(count, seed));
    }
}

#[test]
fn few_random_stars() {
    // From one star (nothing to solve) to the few that a pattern and its check need.
    for count in [1, 2, 3, 4, 5, 6, 7, 8, 10, 12] {
        for seed in 1..=2 {
            let name = format!("{count} random stars, seed {seed}");
            assert_none_accepted(&name, random_stars(count, seed, noise(5.0, seed)));
        }
    }
}

#[test]
fn many_random_stars() {
    // As many stars as a real field of the band holds (about 100 to the database's limit), and
    // more.
    for count in [20, 40, 80, 150, 300] {
        for seed in 1..=2 {
            let name = format!("{count} random stars, seed {seed}");
            assert_none_accepted(&name, random_stars(count, 100 + seed, noise(5.0, seed)));
        }
    }
}

#[test]
fn random_stars_behind_clouds() {
    for (count, seed) in [(8, 1), (30, 2), (100, 3)] {
        let name = format!("{count} random stars in clouds, seed {seed}");
        assert_none_accepted(&name, random_stars(count, 200 + seed, clouds(seed)));
    }
}
