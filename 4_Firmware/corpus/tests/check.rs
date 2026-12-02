// SOURCE: cyclops — 4_Firmware/corpus/tests/check.rs
// AUTHOR: engineer
// DATE: 2026-10-12
// STATUS: active

//! What the job asserts: no false solution, whatever the count; at least the floor of images
//! right; and no pass before the floor is written. And what it solves at: the product's defaults
//! but the time bound.

use cyclops_corpus::check::{Status, Tally, assess, params};
use cyclops_corpus::judge::{Miss, Offsets, Verdict};
use cyclops_corpus::manifest::Floor;
use cyclops_solve::solver::{NO_TIME_BOUND, Params};

fn offsets() -> Offsets {
    Offsets {
        centre_deg: 0.001,
        roll_deg: 0.01,
        field: 0.001,
        mirrored: false,
    }
}

fn right() -> Status {
    Status::Judged(Verdict::Right(offsets()))
}

fn false_() -> Status {
    Status::Judged(Verdict::False(offsets(), vec![Miss::Centre]))
}

fn missing() -> Status {
    Status::Judged(Verdict::Missing(None))
}

fn floor(right: usize) -> Floor {
    Floor {
        right,
        date: "2026-10-12".into(),
        commit: "4464f40".into(),
    }
}

#[test]
fn the_tally_counts_each_verdict() {
    let statuses = [
        right(),
        right(),
        false_(),
        missing(),
        Status::NoReference,
        Status::Error,
    ];
    assert_eq!(
        Tally::of(&statuses),
        Tally {
            images: 6,
            right: 2,
            false_: 1,
            missing: 1,
            unjudged: 2,
        }
    );
}

#[test]
fn at_or_above_the_floor_without_a_false_solution_passes() {
    let tally = Tally::of(&[right(), right(), missing()]);
    assert!(assess(&tally, Some(&floor(2))).is_empty());
    assert!(assess(&tally, Some(&floor(1))).is_empty());
}

#[test]
fn under_the_floor_fails_with_the_measurement_named() {
    let tally = Tally::of(&[right(), missing(), Status::Error]);
    let failures = assess(&tally, Some(&floor(2)));
    assert_eq!(failures.len(), 1, "{failures:?}");
    assert!(failures[0].contains("1 image(s) right, under the floor of 2"));
    assert!(failures[0].contains("2026-10-12") && failures[0].contains("4464f40"));
}

#[test]
fn one_false_solution_fails_whatever_the_count() {
    // Above the floor, and still a failure.
    let tally = Tally::of(&[right(), right(), right(), false_()]);
    let failures = assess(&tally, Some(&floor(1)));
    assert_eq!(failures.len(), 1, "{failures:?}");
    assert!(failures[0].contains("1 false solution"));
}

#[test]
fn without_a_floor_the_run_is_a_measurement_and_does_not_pass() {
    let tally = Tally::of(&[right()]);
    let failures = assess(&tally, None);
    assert_eq!(failures.len(), 1, "{failures:?}");
    assert!(failures[0].contains("no floor"));
}

#[test]
fn the_corpus_solves_at_every_default_but_the_time_bound() {
    // No time bound: no image counts as not right because the machine was slow. Every other
    // parameter is the product's default.
    let corpus = params();
    assert_eq!(corpus.time_budget, NO_TIME_BOUND);
    assert_eq!(
        Params {
            time_budget: Params::default().time_budget,
            ..corpus
        },
        Params::default()
    );
}
