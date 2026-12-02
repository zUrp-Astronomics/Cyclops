// SOURCE: cyclops — 4_Firmware/actuator/tests/regression.rs, inputs a review found, kept
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! Inputs `validate` accepts, however far from a mount, on which a parameter came out wrong: each
//! is kept with the property it broke.

use cyclops_actuator::{
    Command, Covariance, Domain, Error, Estimate, Levels, Measurement, Param, identify,
};

/// The second review of #249: a column stepped, but whose gains carry no information, kept its κ
/// measured with σ = ∞ and the value of the start (1.1·10¹⁵⁰). All of its commands change before its
/// first measurement — the case the third review found, where nothing sees the steps from their
/// start — and such an input is now refused. Its delay and springs following its gains, and the last
/// guard on what is not finite, are held, within the contract, by the draws below.
#[test]
fn the_input_of_the_second_review_is_refused() {
    let u = [[0.0, 0.0], [0.5, 0.0], [0.5, -0.7], [0.0, -0.7], [0.0, 0.3]];
    let commands: Vec<Command> = u
        .iter()
        .enumerate()
        .map(|(k, &u)| Command {
            t: 123.4 + 0.002 * k as f64,
            u,
        })
        .collect();
    let measurements: Vec<Measurement> = (0..100)
        .map(|i| Measurement {
            t: 123.4 + 0.0101 * (i + 1) as f64,
            p: [9.9 * (i as f64).sin(), 9.9 * ((7 * i % 13) as f64 / 13.0)],
            cov: Covariance {
                xi_xi: 1e-12,
                xi_eta: 0.0,
                eta_eta: 1e-12,
            },
        })
        .collect();
    let domain = Domain {
        delay_max: 1e-6,
        tau_min: 1e-300,
        tau_max: 1e-5,
    };
    assert_eq!(
        identify(&commands, &measurements, &domain, &Levels::default()),
        Err(Error::CommandChangeBeforeFirstMeasurement { index: 1 })
    );
}

/// SplitMix64, as `common`'s, kept local: this file draws inputs, not scenarios.
struct Rng(u64);

impl Rng {
    fn uniform(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
    }

    /// Log-uniform in [lo, hi].
    fn log(&mut self, lo: f64, hi: f64) -> f64 {
        (lo.ln() + (hi.ln() - lo.ln()) * self.uniform()).exp()
    }
}

/// Inputs drawn anywhere in what `validate` accepts — spacings from 10⁻⁶ s to 10 s, commands to
/// 1 rad/s, the first measurement before the second command, positions to 10 rad, σ from 10⁻¹⁰ to
/// 0.8 rad, correlations to 0.99, domains from 10⁻³⁰⁰ s to 10⁶ s: none panics, and nothing returned
/// as measured is not finite.
#[test]
fn on_any_accepted_input_nothing_measured_is_not_finite() {
    let mut rng = Rng(0x5eed_0232);
    let mut accepted = 0;
    for case in 0..300 {
        let n_cmd = 1 + (rng.uniform() * 8.0) as usize;
        let mut t = 100.0 * (rng.uniform() - 0.5);
        let t_first = t;
        let mut commands = Vec::new();
        for _ in 0..n_cmd {
            let u = [2.0 * rng.uniform() - 1.0, 2.0 * rng.uniform() - 1.0];
            let u = if rng.uniform() < 0.3 { [u[0], 0.0] } else { u };
            commands.push(Command { t, u });
            t += rng.log(1e-6, 10.0);
        }
        // The first measurement before the second command: no change of the command precedes it.
        let mut tm = match commands.get(1) {
            Some(c) => t_first + (c.t - t_first) * rng.uniform(),
            None => t_first + rng.log(1e-6, 1.0),
        };
        let step = rng.log(1e-6, 1.0);
        let scale = rng.log(1e-9, 9.9);
        let sigma = rng.log(1e-10, 0.4);
        let mut measurements = Vec::new();
        for i in 0..(100 + (rng.uniform() * 60.0) as usize) {
            let (sx, sy) = (sigma * rng.log(0.5, 2.0), sigma * rng.log(0.5, 2.0));
            let rho = 0.99 * (2.0 * rng.uniform() - 1.0);
            measurements.push(Measurement {
                t: tm,
                p: [
                    scale * (i as f64).sin(),
                    scale * (2.0 * rng.uniform() - 1.0),
                ],
                cov: Covariance {
                    xi_xi: sx * sx,
                    xi_eta: rho * sx * sy,
                    eta_eta: sy * sy,
                },
            });
            tm += step * (0.5 + rng.uniform());
        }
        let tau_min = rng.log(1e-300, 1e3);
        let domain = Domain {
            delay_max: rng.log(1e-9, 1e6),
            tau_min,
            tau_max: (tau_min * rng.log(1.001, 1e8)).min(1e6),
        };
        let id = match identify(&commands, &measurements, &domain, &Levels::default()) {
            Ok(id) => id,
            Err(e) => {
                // The draws stay in the domain; what may still be refused is the search.
                assert!(
                    matches!(e, cyclops_actuator::Error::NotConverged { .. }),
                    "case {case}: {e:?}"
                );
                continue;
            }
        };
        accepted += 1;
        for p in Param::ALL {
            if let Estimate::Measured { value, sigma } = id.estimate(p) {
                assert!(
                    value.is_finite() && sigma.is_finite() && sigma > 0.0,
                    "case {case}, {p:?}: {value} ± {sigma}"
                );
            }
            for q in Param::ALL {
                if let Some(c) = id.covariance(p, q) {
                    assert!(c.is_finite(), "case {case}, cov({p:?}, {q:?}) = {c}");
                }
            }
        }
    }
    // Most draws reach the fit: the property is not tested on refusals.
    // 287 when written; the bound leaves room for a search that ends otherwise.
    assert!(accepted > 200, "{accepted} of 300 accepted");
}
