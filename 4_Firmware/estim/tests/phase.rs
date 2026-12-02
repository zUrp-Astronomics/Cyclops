// SOURCE: cyclops — 4_Firmware/estim/tests/phase.rs, a shaft that changes speed
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! Halfway through, the shaft of axis 1 turns three times faster (a goto's end, a change of
//! tracking rate). The lines turn by the measured Δφ, so they stay in phase: the NIS after the
//! change and the lines' NEES at the end follow their laws. A twin filter, given the same steps but
//! the Δφ the old rate would have given — an oscillator in time, its frequency fixed, the
//! HarmonicGuider's way — loses the phase of axis 1's lines, and its NIS leaves its law. This is
//! what tells the filter from an oscillator in time.

mod common;

use common::{Run, Scenario, Schedule, Z, assert_chi2, chi2_quantile, mahalanobis};
use cyclops_estim::{Input, Outcome, line_index};

const SEEDS: u64 = 20;
const CHANGE: f64 = 180.0;
const END: f64 = 360.0;

#[test]
fn the_lines_stay_in_phase_when_the_shaft_changes_speed() {
    let (mut nis, mut count) = (0.0, 0usize);
    let (mut twin_nis, mut twin_count) = (0.0, 0usize);
    let mut lines_nees = 0.0;
    for seed in 0..SEEDS {
        let mut run = Run::new(Scenario::reference(), Schedule::reference(), 5000 + seed);
        run.play(CHANGE, |_, _| {});
        let old_rate = run.mount.rate[0];
        run.mount.rate[0] *= 3.0;
        let mut twin = run.filter.clone();
        let mut previous = run.filter.time();
        run.play(END, |_, seen| {
            if let Outcome::Accepted(i) = seen.outcome {
                nis += i.nis;
                count += 1;
            }
            let mut angle = seen.input.angle;
            angle[0] = old_rate * (seen.t - previous);
            previous = seen.t;
            if let Ok(Outcome::Accepted(i)) = twin.step(&Input {
                angle,
                ..seen.input
            }) {
                twin_nis += i.nis;
                twin_count += 1;
            }
        });
        // The lines' joint NEES, the three of them (6 states), at the end.
        let (p, n) = (run.filter.covariance(), run.filter.dimension());
        let truth = run.mount.state();
        let idx: Vec<usize> = (0..3)
            .flat_map(|l| [line_index(l), line_index(l) + 1])
            .collect();
        let error: Vec<f64> = idx
            .iter()
            .map(|&i| truth[i] - run.filter.mean()[i])
            .collect();
        let c: Vec<Vec<f64>> = idx
            .iter()
            .map(|&i| idx.iter().map(|&j| p[i * n + j]).collect())
            .collect();
        lines_nees += mahalanobis(&error, &c);
    }
    assert_chi2(nis, 2.0 * count as f64, "the NIS after the change");
    assert_chi2(lines_nees, 6.0 * SEEDS as f64, "the lines' NEES at the end");
    let high = chi2_quantile(2.0 * twin_count as f64, Z);
    assert!(
        twin_nis > 10.0 * high,
        "the oscillator in time: NIS mean {:.2}, its bound {:.3}",
        twin_nis / twin_count as f64,
        high / twin_count as f64
    );
}
