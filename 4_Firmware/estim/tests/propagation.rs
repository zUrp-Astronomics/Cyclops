// SOURCE: cyclops — 4_Firmware/estim/tests/propagation.rs, the prediction at t_a and what the law gets
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! The propagation to the instant a command acts, t_a, 0.7 s ahead over three planned steps whose
//! commands change (their steps arrive through the delays and the springs inside the horizon), the
//! shafts turning and G turning with them. The truth is then played along the same plan.
//!
//! - e, p, d and v̂_PE = −dp/dt at t_a against the truth: their joint NEES follows χ²(8), and that
//!   of the law's three, (e + p, d, v), χ²(6);
//! - the filter does not change;
//! - **what the law receives cancels what it must**: with M̂ = M, c = 1, no dead zone, the law's
//!   command applied as an established response gives d(e + p)/dt = −ê/T_c + (d̂ − d) +
//!   (v̂_PE + dp/dt). The residual ε = d(e + p)/dt + ê/T_c is therefore the error of d̂ plus that of
//!   v̂_PE, of covariance taken from the joint covariance returned: its NIS follows χ²(2). With
//!   v̂_PE of the other sign, ε carries 2·dp/dt and the test fails — checked here too.

mod common;

use common::{ARCSEC, Run, Scenario, Schedule, Z, assert_chi2, chi2_quantile, law, mahalanobis};
use cyclops_estim::{Planned, Prediction};

const SEEDS: u64 = 100;
const WARM: f64 = 240.0;
const T_C: f64 = 2.0;

/// The plan from the filter's instant, and the truth played along it: (prediction, truth of
/// (e, p, d, v), truth of d and dp/dt, the run).
fn propagate(seed: u64) -> (Prediction, [f64; 8], Run) {
    let mut run = Run::new(Scenario::reference(), Schedule::reference(), 2000 + seed);
    run.play(WARM, |_, _| {});
    let t0 = run.filter.time();
    let u = run.mount.command();
    let steps = [
        (0.2, [u[0] + 5.0 * ARCSEC, u[1] - 3.0 * ARCSEC]),
        (0.45, [u[0] - 4.0 * ARCSEC, u[1] + 6.0 * ARCSEC]),
        (0.7, [u[0] - 4.0 * ARCSEC, u[1] + 2.0 * ARCSEC]),
    ];
    let mut previous = t0;
    let plan: Vec<Planned> = steps
        .iter()
        .map(|&(dt, command)| {
            let t = t0 + dt;
            let h = t - previous;
            previous = t;
            Planned {
                t,
                command,
                angle: [run.mount.rate[0] * h, run.mount.rate[1] * h],
                geometry: run.mount.geometry.at(t),
            }
        })
        .collect();
    let mean = run.filter.mean().to_vec();
    let covariance = run.filter.covariance().to_vec();
    let prediction = run.filter.predict(&plan).expect("a valid plan");
    // The filter has not changed, bit for bit.
    let same = |a: &[f64], b: &[f64]| a.iter().zip(b).all(|(x, y)| x.to_bits() == y.to_bits());
    assert!(same(run.filter.mean(), &mean) && same(run.filter.covariance(), &covariance));
    // The truth along the plan: each planned command sent at its instant.
    for planned in &plan {
        run.mount.advance(planned.t);
        run.mount.send(planned.command);
    }
    let (e, p, d, rate) = (
        run.mount.gap(),
        run.mount.periodic(),
        run.mount.drift,
        run.mount.periodic_rate(),
    );
    let truth = [e[0], e[1], p[0], p[1], d[0], d[1], -rate[0], -rate[1]];
    (prediction, truth, run)
}

fn rows(c: &[[f64; 8]; 8]) -> Vec<Vec<f64>> {
    c.iter().map(|r| r.to_vec()).collect()
}

#[test]
fn the_prediction_at_t_a_follows_the_truth_played_along_the_plan() {
    let (mut sum, mut law_sum) = (0.0, 0.0);
    for seed in 0..SEEDS {
        let (prediction, truth, _) = propagate(seed);
        let estimate = [
            prediction.gap[0],
            prediction.gap[1],
            prediction.periodic[0],
            prediction.periodic[1],
            prediction.drift[0],
            prediction.drift[1],
            prediction.pe_velocity[0],
            prediction.pe_velocity[1],
        ];
        let error: Vec<f64> = truth.iter().zip(estimate).map(|(t, e)| t - e).collect();
        sum += mahalanobis(&error, &rows(&prediction.covariance));
        // The law's three, (e + p, d, v), against the truth under their joint covariance.
        let law = prediction.law();
        let estimate = [law.gap, law.drift, law.pe_velocity].concat();
        let truth = [
            truth[0] + truth[2],
            truth[1] + truth[3],
            truth[4],
            truth[5],
            truth[6],
            truth[7],
        ];
        let error: Vec<f64> = truth.iter().zip(estimate).map(|(t, e)| t - e).collect();
        let c: Vec<Vec<f64>> = law.covariance.iter().map(|r| r.to_vec()).collect();
        law_sum += mahalanobis(&error, &c);
    }
    assert_chi2(sum, 8.0 * SEEDS as f64, "the NEES of (e, p, d, v) at t_a");
    assert_chi2(
        law_sum,
        6.0 * SEEDS as f64,
        "the NEES of the law's (ê, d̂, v̂)",
    );
}

#[test]
fn what_the_law_receives_cancels_the_drift_and_the_periodic_error() {
    let (mut right, mut flipped) = (0.0, 0.0);
    let mut pe_speed = 0.0;
    for seed in 0..SEEDS {
        let (prediction, truth, run) = propagate(seed);
        let m = run.scenario.gain;
        let d = [truth[4], truth[5]];
        let p_dot = [-truth[6], -truth[7]];
        pe_speed += (p_dot[0].powi(2) + p_dot[1].powi(2)).sqrt() / SEEDS as f64;
        let residual = |inputs: cyclops_estim::LawInputs| {
            let u = law(&m, &inputs, T_C);
            // The truth's rate of the total gap under the law's command, established: ė = −(d + M·u).
            let mut epsilon = [0.0; 2];
            for r in 0..2 {
                let rate = -(d[r] + m[r][0] * u[0] + m[r][1] * u[1]) + p_dot[r];
                epsilon[r] = rate + inputs.gap[r] / T_C;
            }
            // ε = (d̂ − d) + (v̂ + dp/dt): its covariance from the joint one, rows (d̂, v̂) = 2..6.
            let c = inputs.covariance;
            let sigma: Vec<Vec<f64>> = (0..2)
                .map(|r| {
                    (0..2)
                        .map(|s| {
                            c[2 + r][2 + s] + c[2 + r][4 + s] + c[4 + r][2 + s] + c[4 + r][4 + s]
                        })
                        .collect()
                })
                .collect();
            mahalanobis(&epsilon, &sigma)
        };
        let inputs = prediction.law();
        right += residual(inputs);
        let mut wrong = inputs;
        wrong.pe_velocity = [-inputs.pe_velocity[0], -inputs.pe_velocity[1]];
        flipped += residual(wrong);
    }
    // The periodic error moves the aim: the test has something to cancel.
    assert!(
        pe_speed > 0.2 * ARCSEC,
        "dp/dt of {:.3}″/s",
        pe_speed / ARCSEC
    );
    assert_chi2(right, 2.0 * SEEDS as f64, "the residual of the law");
    let high = chi2_quantile(2.0 * SEEDS as f64, Z);
    assert!(
        flipped > 100.0 * high,
        "with v̂_PE of the other sign the residual's χ² is {flipped:.0}, against {high:.0}"
    );
}
