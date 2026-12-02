// SOURCE: cyclops — 4_Firmware/estim/tests/consistency.rs, the filter's laws on the simulated mount
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! The simulated mount of the reference scenario (`common::Scenario::reference`): a drift, three
//! lines on two shafts, the asymmetric springs, the delays, a closed loop whose commands carry the
//! law's anticipation, measurements irregular (5 Hz ± 15 %, 10 % lost), windows on the absolute
//! alone (1 Hz, 1″) and a freeze of axis 1. Under the model, the innovations are independent χ²(2)
//! and the state's normalised errors follow their laws: the filter's covariance is the true one.

mod common;

use common::{ARCSEC, Run, Scenario, Schedule, Z, assert_chi2, nees};
use cyclops_estim::Outcome;

const SEEDS: u64 = 60;
const DURATION: f64 = 480.0;

fn schedule() -> Schedule {
    Schedule {
        absolute: vec![(200.0, 260.0)],
        freezes: vec![(300.0, 315.0, 0)],
        ..Schedule::reference()
    }
}

#[test]
fn under_the_model_the_nis_and_the_normalised_errors_follow_their_laws() {
    let mut nis_sum = 0.0;
    let mut nis_count = 0usize;
    let mut absolute = 0usize;
    let mut nees_sum = 0.0;
    let n = 10;
    let mut z_sum = vec![0.0; n];
    let mut z_square = vec![0.0; n];
    for seed in 0..SEEDS {
        let mut run = Run::new(Scenario::reference(), schedule(), seed);
        run.play(DURATION, |_, seen| {
            if let Outcome::Accepted(innovation) = seen.outcome {
                nis_sum += innovation.nis;
                nis_count += 1;
                absolute += seen.absolute as usize;
            } else {
                assert!(
                    !matches!(seen.outcome, Outcome::Rejected(_)),
                    "nothing is rejected at this gate"
                );
            }
        });
        assert_eq!(run.filter.dimension(), n);
        let truth = run.mount.state();
        nees_sum += nees(&run.filter, &truth);
        let p = run.filter.covariance();
        for i in 0..n {
            let z = (truth[i] - run.filter.mean()[i]) / p[i * n + i].sqrt();
            z_sum[i] += z;
            z_square[i] += z * z;
        }
    }
    assert!(absolute > 0 && absolute < nis_count / 10);
    assert_chi2(
        nis_sum,
        2.0 * nis_count as f64,
        "the NIS of every measurement",
    );
    assert_chi2(nees_sum, (n as u64 * SEEDS) as f64, "the NEES at the end");
    let seeds = SEEDS as f64;
    for i in 0..n {
        let mean = z_sum[i] / seeds;
        assert!(
            mean.abs() <= Z / seeds.sqrt(),
            "state {i}: the normalised error's mean {mean:.3}"
        );
        assert_chi2(z_square[i], seeds, &format!("state {i}: Σz²"));
    }
    // The lines are learnt, not left at their prior: their σ fell well under the prior's 3″.
    let run = {
        let mut run = Run::new(Scenario::reference(), schedule(), 0);
        run.play(DURATION, |_, _| {});
        run
    };
    let p = run.filter.covariance();
    for i in 4..n {
        assert!(p[i * n + i].sqrt() < 0.3 * ARCSEC, "state {i}");
    }
}
