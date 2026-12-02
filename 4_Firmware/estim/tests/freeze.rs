// SOURCE: cyclops — 4_Firmware/estim/tests/freeze.rs, the freeze of a backlash crossing
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! Axis 1 crosses its backlash for 20 s: its freeze flag is up. d̂ does not move, bit for bit, and
//! the lines of axis 1 are not learnt — they only turn, their amplitude kept — while the line of
//! axis 2 and the gap go on learning. Once the flag is down, d̂ learns again. That the covariance
//! stays the true one under a frozen gain (the Joseph form) is in `consistency.rs`, whose run
//! holds a freeze.

mod common;

use common::{Run, Scenario, Schedule};
use cyclops_estim::{DRIFT, Outcome, line_index};

const FREEZE: (f64, f64) = (120.0, 140.0);

fn amplitude(mean: &[f64], slot: usize) -> f64 {
    mean[line_index(slot)].hypot(mean[line_index(slot) + 1])
}

#[test]
fn a_frozen_axis_leaves_the_drift_and_its_lines_unlearnt() {
    let schedule = Schedule {
        freezes: vec![(FREEZE.0, FREEZE.1, 0)],
        ..Schedule::reference()
    };
    let mut run = Run::new(Scenario::reference(), schedule, 11);
    run.play(FREEZE.0 - 1e-9, |_, _| {});
    let drift = [run.filter.mean()[DRIFT[0]], run.filter.mean()[DRIFT[1]]];
    let amplitudes = [0, 1, 2].map(|slot| amplitude(run.filter.mean(), slot));
    let mut updates = 0;
    let mut learnt = false;
    let mut moved_after = false;
    let mut previous = run.filter.mean().to_vec();
    run.play(FREEZE.1 + 30.0, |run, seen| {
        let mean = run.filter.mean();
        if seen.t < FREEZE.1 {
            assert!(seen.input.freeze[0] && !seen.input.freeze[1]);
            assert_eq!(mean[DRIFT[0]].to_bits(), drift[0].to_bits());
            assert_eq!(mean[DRIFT[1]].to_bits(), drift[1].to_bits());
            for slot in [0, 1] {
                let a = amplitude(mean, slot);
                assert!((a / amplitudes[slot] - 1.0).abs() < 1e-12, "slot {slot}");
            }
            if matches!(seen.outcome, Outcome::Accepted(_)) {
                updates += 1;
                // The line of axis 2 learns: its amplitude moves beyond the rounding of a turn.
                if (amplitude(mean, 2) / amplitude(&previous, 2) - 1.0).abs() > 1e-9 {
                    learnt = true;
                }
            }
        } else if mean[DRIFT[0]] != drift[0] {
            moved_after = true;
        }
        previous = mean.to_vec();
    });
    assert!(updates > 50, "{updates} measurements during the freeze");
    assert!(learnt, "the line of axis 2 learnt during the freeze");
    assert!(moved_after, "d̂ learns again after it");
}
