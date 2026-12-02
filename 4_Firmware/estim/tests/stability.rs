// SOURCE: cyclops — 4_Firmware/estim/tests/stability.rs, a million steps
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! 10⁶ steps of inputs drawn far wider than a night's — steps from 1 ms to 10 s with gaps of
//! minutes, measurements from 10⁻⁹ to 10⁻³ rad of σ with correlations up to ±0.99, G drawn
//! anywhere and singular one step in 20, the shafts jumping, freezes, commands stepping both ways
//! through the delays and springs — and the covariance stays exactly symmetric and positive
//! definite at every step (its Cholesky factorisation succeeds). The Joseph form is what holds it.
//!
//! **Sized for the debug build of `ci/check.sh`**: one line (a state of 6), so that the million
//! steps and their million factorisations take about 10 s there. A larger state changes nothing
//! the test proves: every operation is the same per entry.
//!
//! The same run proves the bound: the state's buffers are never reallocated (their addresses do
//! not change across a million steps), and a change of command that finds the delay's ring full is
//! refused, the filter unchanged.

mod common;

use common::{Rng, is_positive_definite};
use cyclops_estim::{
    Axis, Capacity, Error, Filter, Input, LineSpec, Measurement, Model, Prior, Response, Spring,
    Start,
};

const STEPS: usize = 1_000_000;

fn filter() -> Filter {
    let line = [LineSpec {
        axis: Axis::Two,
        k: 3.0,
        rate: 0.1,
        density: 1e-14,
    }];
    let spring = |kappa, tau| Spring { kappa, tau };
    Filter::new(
        Capacity {
            lines: 1,
            delay_depth: 2,
        },
        &Model {
            drift_density: 1e-18,
            noise_density: 1e-13,
            gate: 1e300,
            response: Response {
                gain: [[1.1, 0.2], [-0.1, 0.9]],
                delay: [0.3, 0.05],
                rising: [spring(0.3, 1.0), spring(0.6, 0.2)],
                falling: [spring(-0.2, 3.0), spring(0.1, 0.5)],
            },
            lines: &line,
        },
        Prior {
            gap: 1e-3,
            drift: 1e-5,
            line: 1e-4,
        },
        Start {
            t: 0.0,
            command: [0.0; 2],
            geometry: [[1.0, 0.0], [0.0, 1.0]],
        },
    )
    .unwrap()
}

#[test]
fn a_million_steps_keep_the_covariance_symmetric_positive_definite() {
    let mut f = filter();
    assert_eq!(f.dimension(), 6);
    let mut rng = Rng::new(42);
    let (mean_at, cov_at) = (f.mean().as_ptr(), f.covariance().as_ptr());
    let mut t = 0.0;
    let mut sent = [0.0; 2];
    let mut full = 0;
    let (mut mean, mut cov) = ([0.0; 6], [0.0; 36]);
    for k in 0..STEPS {
        let dt = if rng.uniform() < 1e-4 {
            60.0 + 240.0 * rng.uniform()
        } else {
            10f64.powf(-3.0 + 4.0 * rng.uniform())
        };
        t += dt;
        let command = if rng.uniform() < 0.3 {
            [1e-4 * rng.normal(), 1e-4 * rng.normal()]
        } else {
            sent
        };
        let geometry = if rng.uniform() < 0.05 {
            [[0.0, rng.normal()], [0.0, rng.normal()]]
        } else {
            [[rng.normal(), rng.normal()], [rng.normal(), rng.normal()]]
        };
        let measurement = (rng.uniform() < 0.8).then(|| {
            let s0 = 10f64.powf(-9.0 + 6.0 * rng.uniform());
            let s1 = 10f64.powf(-9.0 + 6.0 * rng.uniform());
            let c = 0.99 * (2.0 * rng.uniform() - 1.0) * s0 * s1;
            Measurement {
                z: [1e-4 * rng.normal(), 1e-4 * rng.normal()],
                covariance: [[s0 * s0, c], [c, s1 * s1]],
            }
        });
        let input = Input {
            t,
            command,
            angle: [10.0 * rng.normal(), 10.0 * rng.normal()],
            geometry,
            measurement,
            freeze: [rng.uniform() < 0.05, rng.uniform() < 0.05],
        };
        mean.copy_from_slice(f.mean());
        cov.copy_from_slice(f.covariance());
        match f.step(&input) {
            Ok(_) => sent = command,
            Err(Error::DelayFull { depth: 2, .. }) => {
                // Two changes already in transit on a column: the third is refused and nothing
                // changes; the step is played again without the change.
                full += 1;
                assert_eq!(f.time(), t - dt);
                assert!(f.mean() == mean && f.covariance() == cov);
                f.step(&Input {
                    command: sent,
                    ..input
                })
                .unwrap();
            }
            Err(e) => panic!("step {k}: {e}"),
        }
        let (p, n) = (f.covariance(), f.dimension());
        for i in 0..n {
            for j in 0..i {
                assert_eq!(p[i * n + j].to_bits(), p[j * n + i].to_bits());
            }
        }
        assert!(is_positive_definite(p, n), "step {k}");
    }
    assert!(full > 0, "the ring was never full");
    assert_eq!(f.mean().as_ptr(), mean_at);
    assert_eq!(f.covariance().as_ptr(), cov_at);
}
