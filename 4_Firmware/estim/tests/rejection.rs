// SOURCE: cyclops — 4_Firmware/estim/tests/rejection.rs, outliers and the gate
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! Outliers — a measurement in 50 moved by 30 of its σ, a family outside the model — are injected
//! into the reference run after its first minute. The gate is set at the distance an honest
//! measurement exceeds with the probability 10⁻³ (√(−2 ln 10⁻³) = 3.717: the χ²(2) tail is
//! e^(−x/2)). Every outlier is rejected, and the honest measurements are rejected no more than
//! that rate allows; what an accepted measurement returns is its innovation, its covariance and
//! its NIS; a rejected measurement leaves the state as a step without it.

mod common;

use common::{ARCSEC, Run, Scenario, Schedule, poisson_upper};
use cyclops_estim::{Input, Measurement, Outcome};

const SEEDS: u64 = 12;
const RATE: f64 = 1e-3;

fn gated() -> Scenario {
    Scenario {
        gate: (-2.0 * RATE.ln()).sqrt(),
        ..Scenario::reference()
    }
}

#[test]
fn outliers_are_rejected_and_honest_measurements_at_the_expected_rate() {
    let (mut outliers, mut honest, mut false_rejections) = (0u64, 0u64, 0u64);
    for seed in 0..SEEDS {
        let schedule = Schedule {
            outliers: Some((60.0, 0.02, 30.0)),
            ..Schedule::reference()
        };
        let mut run = Run::new(gated(), schedule, 3000 + seed);
        let gate = run.scenario.gate;
        run.play(480.0, |_, seen| {
            let innovation = match seen.outcome {
                Outcome::NoMeasurement => return,
                Outcome::Accepted(i) | Outcome::Rejected(i) => i,
            };
            // The NIS is the innovation's distance under its covariance.
            let [[a, b], [c, d]] = innovation.covariance;
            assert_eq!(b, c);
            let det = a * d - b * c;
            let [x, y] = innovation.nu;
            let nis = (d * x * x - 2.0 * b * x * y + a * y * y) / det;
            assert!((nis - innovation.nis).abs() <= 1e-9 * nis.max(1.0));
            let rejected = matches!(seen.outcome, Outcome::Rejected(_));
            assert_eq!(rejected, innovation.nis > gate * gate);
            if seen.outlier {
                outliers += 1;
                assert!(rejected, "seed {seed}: an outlier accepted at {} s", seen.t);
            } else {
                honest += 1;
                false_rejections += rejected as u64;
            }
        });
    }
    assert!(outliers > 100, "{outliers} outliers");
    let bound = poisson_upper(honest as f64 * RATE, 1e-4);
    assert!(
        false_rejections <= bound,
        "{false_rejections} honest measurements rejected of {honest}, at most {bound} expected"
    );
}

#[test]
fn a_rejected_measurement_leaves_the_state_as_a_step_without_it() {
    let mut run = Run::new(gated(), Schedule::reference(), 7);
    run.play(120.0, |_, _| {});
    let mut twin = run.filter.clone();
    let t = run.filter.time() + 0.2;
    let angle = run.mount.advance(t);
    let r = run.mount.draw_covariance(run.scenario.sigma);
    let mut far = run.mount.measure(r);
    far.z[0] += 20.0 * ARCSEC;
    let input = Input {
        t,
        command: run.mount.command(),
        angle,
        geometry: run.mount.g(),
        measurement: Some(Measurement { ..far }),
        freeze: [false; 2],
    };
    assert!(matches!(run.filter.step(&input), Ok(Outcome::Rejected(_))));
    assert_eq!(
        twin.step(&Input {
            measurement: None,
            ..input
        }),
        Ok(Outcome::NoMeasurement)
    );
    let bits = |v: &[f64]| v.iter().map(|x| x.to_bits()).collect::<Vec<_>>();
    assert_eq!(bits(run.filter.mean()), bits(twin.mean()));
    assert_eq!(bits(run.filter.covariance()), bits(twin.covariance()));
}
