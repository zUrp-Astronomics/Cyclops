// SOURCE: cyclops — 4_Firmware/solve/tests/processing.rs
// AUTHOR: engineer
// DATE: 2026-10-11 (revised 2026-10-21, #321: the search cut on what is left of the budget, its
// extraction not small against its search)
// STATUS: active

//! The processing of one image around the solver: the time bound, the timings and the timestamp
//! an outcome carries, validity applied to what the solver returns, and the refusal of a field
//! the database was not made for.
//!
//! The time bound is proved on the solver's clock given by the test (`Solver::with_clock`), not
//! on the wall clock: no verdict here depends on the machine's speed. The one test on the wall
//! clock gives a budget of a nanosecond, which a slower machine overruns all the more.

mod common;

use std::time::Duration;

use cyclops_solve::image::Image;
use cyclops_solve::outcome::{Failure, Outcome, Stage};
use cyclops_solve::solver::{Params, Solver};
use cyclops_solve::synthetic::{self, Pointing, Rendering};
use cyclops_solve::validity::Rejection;

fn witness_image(solver: &Solver) -> Image {
    let pointing = Pointing {
        ra_deg: 83.8,
        dec_deg: -1.2,
        roll_deg: 0.0,
    };
    let pixels = synthetic::star_field(
        solver.database(),
        &pointing,
        22.0,
        common::WIDTH,
        common::HEIGHT,
        &Rendering::default(),
    );
    common::image(pixels)
}

/// A field that no pattern of the database matches: 64 stars on a jittered grid, so that the
/// solver has its full 24 pattern stars to try, over 512 × 384 pixels. Searched in full, it ends
/// in no match: a search that ends otherwise was cut.
fn long_search_image() -> Image {
    let (width, height) = (512u32, 384u32);
    let mut pixels = vec![200.0; (width * height) as usize];
    let mut random = synthetic::Random::new(11);
    for row in 0..8 {
        for column in 0..8 {
            let x = (f64::from(column) + 0.25 + 0.5 * random.uniform()) * f64::from(width) / 8.0;
            let y = (f64::from(row) + 0.25 + 0.5 * random.uniform()) * f64::from(height) / 8.0;
            let flux = 2000.0 + 30000.0 * random.uniform() as f32;
            synthetic::add_star(&mut pixels, width, x, y, flux, 1.2);
        }
    }
    synthetic::add_noise(&mut pixels, 5.0, 12);
    Image::from_luminance(width, height, pixels).expect("image")
}

/// An hour: a time the tests' scripted clocks say has passed, which no test lasts.
const HOUR: Duration = Duration::from_secs(3600);

/// The solver on the test database, validity at its defaults, under `budget`, its time bound
/// measured on a clock that gives `readings` (`common::scripted_clock`).
fn solver_on_clock(budget: Duration, readings: &[Duration]) -> Solver {
    common::solver_with_budget(budget).with_clock(common::scripted_clock(readings))
}

#[test]
fn an_outcome_carries_both_times_and_the_solution() {
    let mut solver = common::solver_unreached_budget();
    let image = witness_image(&solver);
    let outcome = solver.process(&image, 22.0);
    assert!(outcome.result.is_ok(), "{:?}", outcome.result);
    assert!(outcome.extraction > Duration::ZERO);
    assert!(outcome.solve.is_some_and(|solve| solve > Duration::ZERO));
    assert!(outcome.stars_extracted > 0);
}

#[test]
fn the_times_of_an_outcome_are_read_on_the_solver_s_clock() {
    // Its start at 1 s, its extraction ended at 3 s, its search from 4 s to 9 s.
    let s = Duration::from_secs;
    let mut solver = solver_on_clock(HOUR, &[s(1), s(3), s(4), s(9)]);
    let image = witness_image(&solver);
    let outcome = solver.process(&image, 22.0);
    assert!(outcome.result.is_ok(), "{:?}", outcome.result);
    assert_eq!(outcome.extraction, s(2));
    assert_eq!(outcome.solve, Some(s(5)));
}

#[test]
fn a_spent_budget_after_extraction_is_a_timeout_and_the_solver_does_not_run() {
    // On the wall clock: an extraction takes more than a nanosecond, the slower the machine the
    // more.
    let mut solver = common::solver_with_budget(Duration::from_nanos(1));
    let image = witness_image(&solver);
    let outcome = solver.process(&image, 22.0);
    match outcome.result {
        Err(Failure::Timeout {
            stage: Stage::Extraction,
            elapsed,
            budget,
        }) => {
            assert_eq!(budget, Duration::from_nanos(1));
            assert_eq!(elapsed, outcome.extraction);
        }
        other => panic!("expected a timeout at extraction, got {other:?}"),
    }
    assert_eq!(outcome.solve, None);
    assert!(outcome.stars_extracted > 0, "the extraction itself ran");
}

#[test]
fn an_extraction_that_ends_at_the_budget_is_a_timeout() {
    // The budget spent exactly: no time is left for the solver.
    let mut solver = solver_on_clock(HOUR, &[Duration::ZERO, HOUR]);
    let image = witness_image(&solver);
    let outcome = solver.process(&image, 22.0);
    assert_eq!(
        outcome.result,
        Err(Failure::Timeout {
            stage: Stage::Extraction,
            elapsed: HOUR,
            budget: HOUR,
        })
    );
    assert_eq!(outcome.solve, None);
}

#[test]
fn a_search_given_no_time_left_is_cut_by_the_solver_and_is_a_timeout() {
    // The property: the solver is given what is left of the budget, `budget − extraction`, as its
    // own timeout, and it is the solver that stops the search, not a full search reported late.
    //
    // The solver's clock says the extraction took an hour, then stops: it says no time passes in
    // the search. Under a budget of an hour and half a millisecond, what is left is half a
    // millisecond, 0 ms in whole milliseconds: tetra3 stops the search at its first look at its
    // clock (its wall clock, `elapsed > 0 ms`), whatever the machine's speed — a slower machine
    // only gets there later. A solver given the whole budget, or the budget plus the extraction,
    // would search an hour or two, that is in full: no match. And the processing's own clock says
    // no time passed past the budget: the timeout can only be the solver's.
    let budget = HOUR + Duration::from_micros(500);
    let mut solver = solver_on_clock(budget, &[Duration::ZERO, HOUR]);
    let outcome: Outcome = solver.process(&long_search_image(), 22.0);
    assert_eq!(
        outcome.result,
        Err(Failure::Timeout {
            stage: Stage::Solve,
            elapsed: HOUR,
            budget,
        })
    );
    assert_eq!(outcome.solve, Some(Duration::ZERO));

    // The same image, the same clock, a budget that leaves the search its full length: searched
    // in full, no match — what was cut above would have ended otherwise.
    let mut solver = solver_on_clock(HOUR + HOUR, &[Duration::ZERO, HOUR]);
    assert_eq!(
        solver.process(&long_search_image(), 22.0).result,
        Err(Failure::NoMatch)
    );
}

#[test]
fn a_solution_found_past_the_budget_is_a_timeout() {
    // The search ends a millisecond past the budget, by the solver's clock: the solution it found
    // is not returned. Ending at the budget itself, it is.
    let found_at = |end: Duration| {
        let mut solver =
            solver_on_clock(HOUR, &[Duration::ZERO, Duration::ZERO, Duration::ZERO, end]);
        let image = witness_image(&solver);
        solver.process(&image, 22.0)
    };
    let late = HOUR + Duration::from_millis(1);
    let outcome = found_at(late);
    assert_eq!(
        outcome.result,
        Err(Failure::Timeout {
            stage: Stage::Solve,
            elapsed: late,
            budget: HOUR,
        })
    );
    assert_eq!(outcome.solve, Some(late));
    let outcome = found_at(HOUR);
    assert!(outcome.result.is_ok(), "{:?}", outcome.result);
}

#[test]
fn a_solution_outside_the_field_gate_is_rejected_with_its_reason() {
    // tetra3's own field search starts from the declared field but does not stop at the gate:
    // it solves this 24° image declared at 22° (gate 20.9° to 23.1°) at its true field. Only
    // the gate turns it down.
    let mut solver = common::solver_unreached_budget();
    let pointing = Pointing {
        ra_deg: 83.8,
        dec_deg: -1.2,
        roll_deg: 0.0,
    };
    let pixels = synthetic::star_field(
        solver.database(),
        &pointing,
        24.0,
        common::WIDTH,
        common::HEIGHT,
        &Rendering::default(),
    );
    let outcome = solver.process(&common::image(pixels), 22.0);
    match outcome.result {
        Err(Failure::Rejected { solution, reasons }) => {
            assert!(
                matches!(reasons[..], [Rejection::FieldGate { expected_deg, .. }] if expected_deg == 22.0),
                "{reasons:?}"
            );
            assert!((solution.field_deg - 24.0).abs() < 0.05, "{solution:?}");
        }
        other => panic!("expected a rejection by the field gate, got {other:?}"),
    }
}

#[test]
fn a_solution_with_too_few_matched_stars_is_rejected_with_its_reason() {
    let mut params = Params {
        time_budget: common::UNREACHED_BUDGET,
        ..Params::default()
    };
    params.validity.min_matched_stars = 1000;
    let mut solver = Solver::load(&cyclops_stardb::test_base_path(), params).unwrap();
    let image = witness_image(&solver);
    match solver.process(&image, 22.0).result {
        Err(Failure::Rejected { solution, reasons }) => assert_eq!(
            reasons,
            vec![Rejection::TooFewMatches {
                matched: solution.matched_stars,
                minimum: 1000
            }]
        ),
        other => panic!("expected a rejection for too few matches, got {other:?}"),
    }
}

#[test]
fn a_field_outside_the_database_band_is_refused_before_extraction() {
    let mut solver = common::solver();
    assert_eq!(solver.band_deg().0.round(), 20.0);
    assert_eq!(solver.band_deg().1.round(), 24.0);
    let image = witness_image(&solver);
    for field in [15.0, 19.9, 24.1, 60.0, f64::NAN, -22.0] {
        let outcome = solver.process(&image, field);
        assert!(
            matches!(outcome.result, Err(Failure::FieldOutsideDatabase { .. })),
            "{field}: {:?}",
            outcome.result
        );
        assert_eq!(outcome.extraction, Duration::ZERO);
        assert_eq!(outcome.solve, None);
    }
}

#[test]
fn a_raw_frame_that_cannot_be_read_is_a_typed_failure_with_its_timestamp() {
    let mut solver = common::solver();
    let pixels = common::flat(200.0);
    let (mut header, data) =
        synthetic::raw_frame(&pixels, common::WIDTH, common::HEIGHT, 1_234_567);
    header.pixel_format = "RGB888".into();
    let outcome = solver.process_frame(&header, &data, 22.0);
    assert!(
        matches!(outcome.result, Err(Failure::Image(_))),
        "{:?}",
        outcome.result
    );
    assert_eq!(outcome.sensor_timestamp_ns, Some(1_234_567));
    assert_eq!(outcome.solve, None);
}
