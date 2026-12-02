// SOURCE: cyclops — 4_Firmware/estim/tests/separation.rs, the admission of a line as a state
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! The rule: a line is a state when ρ = k·|φ̇| / (q_d/r)^(1/4) ≥ 2 (README, « The admission of a
//! line »). Proved here:
//! - the ratio and its threshold, through the verdicts;
//! - it does not change with the unit of angle;
//! - a constant drift and a long line: the line is refused, with its reason;
//! - a line admitted at the edge (ρ = 2.002) leaves the drift's estimate within its uncertainty;
//! - the computation the threshold rests on: the steady (e, d) filter hands to d̂ the share
//!   1/√(1 + ρ⁴) of an unmodelled line's velocity, measured on the filter itself;
//! - a change of the model applies the rule again, keeping the states of the lines still admitted.

mod common;

use common::{ARCSEC, Run, Scenario, Schedule, assert_chi2, mahalanobis};
use cyclops_estim::{
    Axis, Capacity, DRIFT, Error, Filter, Input, LineSpec, Measurement, Model, Prior, Refusal,
    SEPARATION_MIN, Start, Verdict, separation,
};

fn line(axis: Axis, k: f64, rate: f64) -> LineSpec {
    LineSpec {
        axis,
        k,
        rate,
        density: 0.0,
    }
}

fn verdicts(scenario: &Scenario, specs: &[LineSpec]) -> Vec<Verdict> {
    let mut model = scenario.model(specs);
    model.lines = specs;
    let filter = Filter::new(
        Capacity {
            lines: specs.len(),
            delay_depth: 4,
        },
        &model,
        scenario.prior,
        Start {
            t: 0.0,
            command: [0.0; 2],
            geometry: [[1.0, 0.0], [0.0, 1.0]],
        },
    )
    .unwrap();
    filter.verdicts().to_vec()
}

fn ratio(verdict: &Verdict) -> f64 {
    match verdict {
        Verdict::Admitted { ratio, .. } | Verdict::Refused(Refusal::NotSeparable { ratio }) => {
            *ratio
        }
    }
}

#[test]
fn the_rule_is_the_line_against_the_drift_band() {
    let scenario = Scenario::reference();
    let (q, r) = (scenario.drift_density, scenario.noise_density());
    let band = (q / r).powf(0.25);
    assert!((band - 0.05).abs() < 1e-12);
    // ρ = k·|φ̇|/band: the sign of the rate does not count; the threshold is admitted.
    let rho = separation(3.0, -0.1, q, r);
    assert!((rho - 0.3 / band).abs() < 1e-12 * rho);
    let edge = SEPARATION_MIN * band;
    let specs = [
        line(Axis::One, 1.0, edge * (1.0 + 1e-9)),
        line(Axis::One, 1.0, edge * (1.0 - 1e-9)),
        line(Axis::Two, 0.5, 2.0 * edge),
        line(Axis::Two, 7.0, 0.0),
    ];
    let v = verdicts(&scenario, &specs);
    assert!(matches!(v[0], Verdict::Admitted { slot: 0, .. }));
    assert!(matches!(
        v[1],
        Verdict::Refused(Refusal::NotSeparable { .. })
    ));
    assert!(matches!(v[2], Verdict::Admitted { slot: 1, .. }));
    assert_eq!(v[3], Verdict::Refused(Refusal::NotSeparable { ratio: 0.0 }));
    // A constant drift separates every line that moves, none that does not.
    assert_eq!(separation(1.0, 0.1, 0.0, r), f64::INFINITY);
    assert_eq!(separation(1.0, 0.0, 0.0, r), 0.0);
}

#[test]
fn the_rule_does_not_change_with_the_unit_of_angle() {
    let radians = Scenario::reference();
    // The same mount told in seconds of arc: q_d and r scaled by (1/ARCSEC)².
    let s = 1.0 / ARCSEC;
    let arcsec = Scenario {
        drift_density: radians.drift_density * s * s,
        sigma: radians.sigma * s,
        prior: Prior {
            gap: radians.prior.gap * s,
            drift: radians.prior.drift * s,
            line: radians.prior.line * s,
        },
        ..radians.clone()
    };
    // ρ from 0.1 to 10, none within 10⁻⁶ of the threshold.
    let specs: Vec<LineSpec> = (0..16)
        .map(|i| line(Axis::One, 1.0, 0.005 * 1.37f64.powi(i)))
        .collect();
    for chunk in specs.chunks(4) {
        let (a, b) = (verdicts(&radians, chunk), verdicts(&arcsec, chunk));
        for (x, y) in a.iter().zip(&b) {
            assert!((ratio(x) / ratio(y) - 1.0).abs() < 1e-12);
            assert!((ratio(x) / SEPARATION_MIN - 1.0).abs() > 1e-6);
            assert_eq!(
                matches!(x, Verdict::Admitted { .. }),
                matches!(y, Verdict::Admitted { .. })
            );
        }
    }
    let all: Vec<f64> = specs
        .chunks(4)
        .flat_map(|c| verdicts(&radians, c))
        .map(|v| ratio(&v))
        .collect();
    assert!(all[0] < 0.2 && all[15] > 9.0);
}

#[test]
fn a_constant_drift_and_a_long_line_the_line_is_refused() {
    // A line of period 30 min in time, on the shaft of axis 1: a wheel's, or the motor pulley's.
    let scenario = Scenario {
        lines: vec![(Axis::One, 1.0, (0.01 * ARCSEC).powi(2))],
        rates: [std::f64::consts::TAU / 1800.0, 0.08],
        ..Scenario::reference()
    };
    let specs = scenario.specs();
    let mount = scenario.mount(5);
    let filter = scenario.filter(&specs, &mount);
    match filter.verdicts() {
        [Verdict::Refused(Refusal::NotSeparable { ratio })] => {
            assert!(*ratio < 0.1, "ρ = {ratio}");
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(filter.dimension(), 4);
}

#[test]
fn a_line_admitted_at_the_edge_leaves_the_drift_within_its_uncertainty() {
    // ρ = 2.002: one line on axis 1, the drift a random walk of the model's density, nearly
    // constant over the run (0.02″/s in 8 min).
    let scenario = Scenario {
        lines: vec![(Axis::One, 1.0, (0.01 * ARCSEC).powi(2))],
        rates: [0.1001, 0.08],
        ..Scenario::reference()
    };
    const SEEDS: u64 = 60;
    let mut sum = 0.0;
    for seed in 0..SEEDS {
        let mut run = Run::new(scenario.clone(), Schedule::reference(), 4000 + seed);
        assert!(matches!(
            run.filter.verdicts(),
            [Verdict::Admitted { ratio, .. }] if *ratio < 2.01
        ));
        run.play(480.0, |_, _| {});
        let (p, n) = (run.filter.covariance(), run.filter.dimension());
        let error: Vec<f64> = DRIFT
            .iter()
            .map(|&i| run.mount.drift[i - 2] - run.filter.mean()[i])
            .collect();
        let c: Vec<Vec<f64>> = DRIFT
            .iter()
            .map(|&i| DRIFT.iter().map(|&j| p[i * n + j]).collect())
            .collect();
        sum += mahalanobis(&error, &c);
    }
    assert_chi2(sum, 2.0 * SEEDS as f64, "the NEES of d̂");
}

/// The drift's share of an unmodelled line: a filter without lines is given z = A·sin(ωt), no
/// noise, every 0.2 s with R = r/0.2 (the nominal density), until steady; d̂ is then projected on
/// cos and sin over whole periods. Its amplitude over the line's velocity Aω is the share. The
/// sampled filter departs from the continuous one at the second order in the steps' phase ω·Δt
/// (≤ 0.04 here) and band·Δt (0.01): its shares are within (ω·Δt)² of the continuous filter's
/// 1/√(1 + ρ⁴). (Measured: 1·10⁻⁶ to 7·10⁻⁵, some 24 times under.)
#[test]
fn the_drift_takes_the_share_the_rule_computes_of_an_unmodelled_line() {
    let scenario = Scenario::reference();
    let dt = scenario.interval;
    let r_density = scenario.noise_density();
    let band = (scenario.drift_density / r_density).powf(0.25);
    let model = Model {
        lines: &[],
        ..scenario.model(&[])
    };
    for rho in [0.5, 1.0, 2.0, 4.0] {
        let omega = rho * band;
        let mut filter = Filter::new(
            Capacity {
                lines: 0,
                delay_depth: 0,
            },
            &model,
            scenario.prior,
            Start {
                t: 0.0,
                command: [0.0; 2],
                geometry: [[1.0, 0.0], [0.0, 1.0]],
            },
        )
        .unwrap();
        let amplitude = 2.0 * ARCSEC;
        let variance = r_density / dt;
        let period = std::f64::consts::TAU / omega;
        let settle = 20.0 / band;
        let end = settle + 4.0 * period;
        let (mut cc, mut ss, mut cs, mut yc, mut ys) = (0.0, 0.0, 0.0, 0.0, 0.0);
        let mut k = 1;
        loop {
            let t = k as f64 * dt;
            if t > end {
                break;
            }
            let z = amplitude * (omega * t).sin();
            filter
                .step(&Input {
                    t,
                    command: [0.0; 2],
                    angle: [0.0; 2],
                    geometry: [[1.0, 0.0], [0.0, 1.0]],
                    measurement: Some(Measurement {
                        z: [z, 0.0],
                        covariance: [[variance, 0.0], [0.0, variance]],
                    }),
                    freeze: [false; 2],
                })
                .unwrap();
            if t > end - 4.0 * period {
                let (s, c) = (omega * t).sin_cos();
                let d = filter.mean()[DRIFT[0]];
                (cc, ss, cs, yc, ys) = (cc + c * c, ss + s * s, cs + c * s, yc + d * c, ys + d * s);
            }
            k += 1;
        }
        let det = cc * ss - cs * cs;
        let (a, b) = ((yc * ss - ys * cs) / det, (ys * cc - yc * cs) / det);
        let share = a.hypot(b) / (amplitude * omega);
        let want = 1.0 / (1.0 + rho.powi(4)).sqrt();
        assert!(
            (share / want - 1.0).abs() < (omega * dt).powi(2),
            "ρ = {rho}: d̂ takes {share:.4} of the line's velocity, the computation {want:.4}"
        );
    }
}

#[test]
fn a_change_of_the_model_applies_the_rule_again() {
    let mut run = Run::new(Scenario::reference(), Schedule::reference(), 9);
    run.play(120.0, |_, _| {});
    let filter = &mut run.filter;
    let (before_mean, before_cov) = (filter.mean().to_vec(), filter.covariance().to_vec());
    assert_eq!(filter.dimension(), 10);
    // Axis 2 expected 8 times slower: its line (ρ = 3.2) falls to 0.4 and leaves the state.
    let mut specs = run.scenario.specs();
    specs[2].rate = 0.01;
    filter.reconfigure(&run.scenario.model(&specs)).unwrap();
    assert!(matches!(
        filter.verdicts()[2],
        Verdict::Refused(Refusal::NotSeparable { ratio }) if ratio < 0.5
    ));
    assert_eq!(filter.dimension(), 8);
    // The states kept are kept bit for bit, the line refused marginalised away.
    for i in 0..8 {
        assert_eq!(filter.mean()[i].to_bits(), before_mean[i].to_bits());
        for j in 0..8 {
            assert_eq!(
                filter.covariance()[i * 8 + j].to_bits(),
                before_cov[i * 10 + j].to_bits()
            );
        }
    }
    // Back at its rate, it enters again at the prior: no memory of what it was.
    specs[2].rate = 0.08;
    filter.reconfigure(&run.scenario.model(&specs)).unwrap();
    assert_eq!(filter.dimension(), 10);
    let prior = run.scenario.prior.line.powi(2);
    for i in 8..10 {
        assert_eq!(filter.mean()[i], 0.0);
        for j in 0..10 {
            let want = if i == j { prior } else { 0.0 };
            assert_eq!(filter.covariance()[i * 10 + j], want);
        }
    }
    // A line offered beyond the capacity is refused by an error, and nothing changes.
    let before = filter.covariance().to_vec();
    let too_many = vec![specs[0]; 5];
    assert_eq!(
        filter.reconfigure(&run.scenario.model(&too_many)),
        Err(Error::TooManyLines {
            given: 5,
            capacity: 4
        })
    );
    assert_eq!(filter.covariance(), &before[..]);
}
