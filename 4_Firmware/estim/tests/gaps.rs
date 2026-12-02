// SOURCE: cyclops — 4_Firmware/estim/tests/gaps.rs, a gap of five minutes and the return
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! Mixed cadences (5 Hz ± 15 %, 10 % lost, a minute on the absolute alone at 1 Hz) and a gap of
//! five minutes without any measurement, the commands going on. The covariance of the gap grows at
//! every step of the hole; at the return, the first measurement's NIS follows its χ²(2) over many
//! seeds — the growth was the true one, neither too little (the filter would reject or jump) nor
//! too much — and the covariance closes again to where it was.

mod common;

use common::{Run, Scenario, Schedule, assert_chi2};
use cyclops_estim::{GAP, Outcome};

const SEEDS: u64 = 120;
const HOLE: (f64, f64) = (150.0, 450.0);
const END: f64 = 600.0;

fn gap_variance(run: &Run) -> f64 {
    let (p, n) = (run.filter.covariance(), run.filter.dimension());
    GAP.iter().map(|&i| p[i * n + i]).sum()
}

#[test]
fn a_gap_of_five_minutes_grows_the_covariance_and_the_return_is_consistent() {
    let mut first_nis = 0.0;
    for seed in 0..SEEDS {
        let schedule = Schedule {
            absolute: vec![(60.0, 120.0)],
            gaps: vec![HOLE],
            ..Schedule::reference()
        };
        let mut run = Run::new(Scenario::reference(), schedule, 1000 + seed);
        let mut before = None;
        let mut previous = f64::NAN;
        let mut grew = 0;
        let mut first = None;
        let mut steady = None;
        run.play(END, |run, seen| {
            let variance = gap_variance(run);
            if seen.t < HOLE.0 {
                if seen.input.measurement.is_some() {
                    before = Some(variance);
                }
            } else if seen.t < HOLE.1 {
                assert!(seen.input.measurement.is_none());
                if !previous.is_nan() {
                    assert!(variance > previous, "seed {seed}: at {} s", seen.t);
                    grew += 1;
                }
            } else if first.is_none() {
                if let Outcome::Accepted(innovation) = seen.outcome {
                    first = Some(innovation.nis);
                }
            } else if seen.t > END - 1.0 && seen.input.measurement.is_some() {
                steady = Some(variance);
            }
            previous = variance;
        });
        assert!(grew > 1000, "seed {seed}: {grew} steps in the hole");
        first_nis += first.expect("a measurement after the hole");
        // Closed again: 150 s after the return, the covariance is back where it was 150 s after the
        // start, under the same cadence. It does not depend on the measured values, only on the
        // draws of each measurement's own R (σ within ±30 %): a tenth of margin for them. (It is
        // lower in fact, about 0.87 of it: the lines were learnt meanwhile.)
        let (before, steady) = (before.unwrap(), steady.unwrap());
        assert!(
            steady < 1.1 * before,
            "seed {seed}: {steady:e} after the return, {before:e} before the hole"
        );
    }
    assert_chi2(
        first_nis,
        2.0 * SEEDS as f64,
        "the NIS of the first measurement after the hole",
    );
}
