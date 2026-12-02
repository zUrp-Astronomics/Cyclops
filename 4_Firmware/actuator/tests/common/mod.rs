// SOURCE: cyclops — 4_Firmware/actuator/tests/common/mod.rs, synthetic responses of known parameters
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! The truth of the tests, known by construction: the commands of a scenario, the position the
//! model gives for them, written here from its definition — a direct sum over the steps, not the
//! crate's recursion — plus, on demand, a resonance the model does not contain, and the noise of
//! each measurement drawn from its own covariance, by a seeded generator.

#![allow(dead_code)]

use cyclops_actuator::{Command, Covariance, Domain, Measurement};

/// Radians per second of arc, π/648 000: the one conversion of the tests, at their edge.
pub const ARCSEC: f64 = std::f64::consts::PI / 648_000.0;

/// The parameters of the model, in its units (rad/s for the drift, s for times).
#[derive(Clone, Copy, Debug)]
pub struct Truth {
    pub m: [[f64; 2]; 2],
    pub delay: [f64; 2],
    /// [column][direction: 0 rising, 1 falling]
    pub kappa: [[f64; 2]; 2],
    pub tau: [[f64; 2]; 2],
    pub drift: [f64; 2],
    pub p0: [f64; 2],
}

impl Truth {
    /// A coupled M, a delay per column, four different springs, a drift.
    pub fn reference() -> Truth {
        Truth {
            m: [[1.02, 0.03], [-0.04, 0.97]],
            delay: [0.35, 0.2],
            kappa: [[0.3, 0.15], [0.2, 0.4]],
            tau: [[1.0, 2.0], [1.5, 0.7]],
            drift: [0.05 * ARCSEC, -0.03 * ARCSEC],
            p0: [0.012, -0.007],
        }
    }
}

/// An oscillation of the response the model does not contain: each step Δ of a column adds to its
/// effective velocity Δ·a·e^(−x/decay)·sin(2π f x), x the time since it reached the axis.
#[derive(Clone, Copy, Debug)]
pub struct Resonance {
    pub amplitude: f64,
    pub frequency: f64,
    pub decay: f64,
}

#[derive(Clone, Debug)]
pub struct Scenario {
    pub truth: Truth,
    pub commands: Vec<Command>,
    /// The measurements' clock: from `start` to `end`, every `period`, each moved by up to
    /// ±`jitter`, a share `drop` of them lost, none inside the `gaps`.
    pub start: f64,
    pub end: f64,
    pub period: f64,
    pub jitter: f64,
    pub drop: f64,
    pub gaps: Vec<(f64, f64)>,
    /// The scale of the noise, rad: each measurement's standard deviations are drawn in
    /// [0.7, 1.3] of it, their correlation in [−0.5, 0.5].
    pub sigma: f64,
    pub resonance: Option<Resonance>,
}

/// The origin of the clock: far from zero, so that the crate's own origin is exercised.
pub const T0: f64 = 1000.5;

/// The steps of the reference: on ξ, then on η, 0 → +A → 0 → −A → 0, each level held `hold` s
/// (two rising steps and two falling ones per column), from a rest of 5 s.
pub fn round_trips(amplitude: f64, hold: f64) -> Vec<Command> {
    let mut c = vec![Command {
        t: T0,
        u: [0.0, 0.0],
    }];
    let mut t = T0 + 5.0;
    for j in 0..2 {
        for level in [amplitude, 0.0, -amplitude, 0.0] {
            let mut u = [0.0, 0.0];
            u[j] = level;
            c.push(Command { t, u });
            t += hold;
        }
    }
    c
}

impl Scenario {
    /// The reference: round trips of 20″/s held 8 s on each column, measurements at 10 Hz with
    /// ±30 ms of jitter, 10 % lost and a gap of 3 s, 0.3″ of noise.
    pub fn reference() -> Scenario {
        let commands = round_trips(20.0 * ARCSEC, 8.0);
        let end = commands.last().map(|c| c.t).unwrap_or(T0) + 8.0;
        Scenario {
            truth: Truth::reference(),
            commands,
            start: T0,
            end,
            period: 0.1,
            jitter: 0.03,
            drop: 0.1,
            gaps: vec![(T0 + 30.0, T0 + 33.0)],
            sigma: 0.3 * ARCSEC,
            resonance: None,
        }
    }

    /// The domain of the search the tests use: delays to 1.5 s, time constants from 0.05 to 8 s.
    pub fn domain() -> Domain {
        Domain {
            delay_max: 1.5,
            tau_min: 0.05,
            tau_max: 8.0,
        }
    }

    /// The noiseless position at `t`.
    pub fn position(&self, t: f64) -> [f64; 2] {
        let tr = &self.truth;
        let t0 = self.commands[0].t;
        let mut w = [0.0; 2];
        for (j, wj) in w.iter_mut().enumerate() {
            *wj = self.commands[0].u[j] * (t - t0);
            for k in 1..self.commands.len() {
                let delta = self.commands[k].u[j] - self.commands[k - 1].u[j];
                if delta == 0.0 {
                    continue;
                }
                let x = t - self.commands[k].t - tr.delay[j];
                if x < 0.0 {
                    continue;
                }
                let s = if delta > 0.0 { 0 } else { 1 };
                let (kk, tt) = (tr.kappa[j][s], tr.tau[j][s]);
                *wj += delta * (x - kk * tt * (1.0 - (-x / tt).exp()));
                if let Some(r) = self.resonance {
                    // ∫₀ˣ e^(−αs) sin(ωs) ds = [ω − e^(−αx)(α sin ωx + ω cos ωx)] / (α² + ω²)
                    let (a, om) = (1.0 / r.decay, 2.0 * std::f64::consts::PI * r.frequency);
                    let e = (-a * x).exp();
                    *wj +=
                        delta * r.amplitude * (om - e * (a * (om * x).sin() + om * (om * x).cos()))
                            / (a * a + om * om);
                }
            }
        }
        [0, 1].map(|r| tr.p0[r] + tr.drift[r] * (t - t0) + tr.m[r][0] * w[0] + tr.m[r][1] * w[1])
    }

    /// The measurements of one draw.
    pub fn measure(&self, seed: u64) -> Vec<Measurement> {
        let mut rng = Rng::new(seed);
        let mut out = Vec::new();
        let n = ((self.end - self.start) / self.period).floor() as usize;
        for i in 0..=n {
            let t = self.start + i as f64 * self.period + self.jitter * (2.0 * rng.uniform() - 1.0);
            let lost = rng.uniform() < self.drop;
            let (u1, u2, u3) = (rng.uniform(), rng.uniform(), rng.uniform());
            let (z1, z2) = (rng.normal(), rng.normal());
            if lost || t < self.start || self.gaps.iter().any(|&(a, b)| t >= a && t < b) {
                continue;
            }
            let (sx, sy, rho) = (
                self.sigma * (0.7 + 0.6 * u1),
                self.sigma * (0.7 + 0.6 * u2),
                -0.5 + u3,
            );
            // The noise is C z, C the factor of the covariance.
            let (l11, l21, l22) = (sx, rho * sy, sy * (1.0 - rho * rho).sqrt());
            let p = self.position(t);
            out.push(Measurement {
                t,
                p: [p[0] + l11 * z1, p[1] + l21 * z1 + l22 * z2],
                cov: Covariance {
                    xi_xi: sx * sx,
                    xi_eta: rho * sx * sy,
                    eta_eta: sy * sy,
                },
            });
        }
        out
    }
}

/// SplitMix64 (Steele, Lea & Flood, « Fast splittable pseudorandom number generators », OOPSLA
/// 2014), and Box-Muller for the normal draws.
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Rng {
        Rng(seed)
    }

    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// In [0, 1).
    pub fn uniform(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }

    pub fn normal(&mut self) -> f64 {
        let u1 = 1.0 - self.uniform();
        let u2 = self.uniform();
        (-2.0 * u1.ln()).sqrt() * (2.0 * std::f64::consts::PI * u2).cos()
    }
}

/// `f` of each seed of 1..=`seeds`, in the order of the seeds, computed over the machine's cores:
/// each draw is a pure function of its seed, so the result does not depend on how they are shared.
pub fn per_seed<T: Send>(seeds: u64, f: impl Fn(u64) -> T + Sync) -> Vec<T> {
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get()) as u64;
    let f = &f;
    let mut out: Vec<(u64, T)> = std::thread::scope(|s| {
        let handles: Vec<_> = (0..threads)
            .map(|k| {
                s.spawn(move || {
                    (1..=seeds)
                        .filter(|seed| seed % threads == k)
                        .map(|seed| (seed, f(seed)))
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        handles
            .into_iter()
            .flat_map(|h| h.join().expect("a draw panicked"))
            .collect()
    });
    out.sort_by_key(|(seed, _)| *seed);
    out.into_iter().map(|(_, v)| v).collect()
}

/// The upper bound of a count of rejections at level `alpha` over `n` trials, where the true
/// rate is at most `alpha`: n·α plus 3.72 binomial σ, the one-sided normal quantile of 10⁻⁴.
pub fn binomial_upper(n: usize, alpha: f64) -> f64 {
    let n = n as f64;
    n * alpha + 3.719 * (n * alpha * (1.0 - alpha)).sqrt()
}

/// The true value of a parameter of `truth`.
pub fn truth_of(truth: &Truth, p: cyclops_actuator::Param) -> f64 {
    use cyclops_actuator::{Axis, Direction, Param};
    let a = |x: Axis| match x {
        Axis::Xi => 0,
        Axis::Eta => 1,
    };
    let d = |x: Direction| match x {
        Direction::Rising => 0,
        Direction::Falling => 1,
    };
    match p {
        Param::Drift(r) => truth.drift[a(r)],
        Param::Gain { row, column } => truth.m[a(row)][a(column)],
        Param::Delay(c) => truth.delay[a(c)],
        Param::Kappa(c, s) => truth.kappa[a(c)][d(s)],
        Param::Tau(c, s) => truth.tau[a(c)][d(s)],
    }
}

/// The normalised error of a measured parameter, (estimate − truth)/σ; `None` if not measured.
pub fn z(
    id: &cyclops_actuator::Identification,
    truth: &Truth,
    p: cyclops_actuator::Param,
) -> Option<f64> {
    match id.estimate(p) {
        cyclops_actuator::Estimate::Measured { value, sigma } => {
            Some((value - truth_of(truth, p)) / sigma)
        }
        cyclops_actuator::Estimate::NotIdentifiable(_) => None,
    }
}

/// The quantile of a χ² of `k` degrees at the standard normal quantile `zq`, by Wilson & Hilferty
/// (1931; Abramowitz & Stegun 26.4.17): k(1 − 2/(9k) + zq √(2/(9k)))³, within a few 10⁻³ of it for
/// k ≥ 30.
pub fn chi2_quantile(k: f64, zq: f64) -> f64 {
    let h = 2.0 / (9.0 * k);
    k * (1.0 - h + zq * h.sqrt()).powi(3)
}

/// L⁻¹ x, L the Cholesky factor of a symmetric positive definite A: if x is drawn of covariance
/// A, the result is drawn of covariance I. Its squared norm is xᵀ A⁻¹ x.
pub fn whiten(a: &[Vec<f64>], x: &[f64]) -> Vec<f64> {
    let n = x.len();
    let mut l = vec![vec![0.0; n]; n];
    for i in 0..n {
        for j in 0..=i {
            let s = a[i][j]
                - l[i][..j]
                    .iter()
                    .zip(&l[j][..j])
                    .map(|(x, y)| x * y)
                    .sum::<f64>();
            if i == j {
                assert!(s > 0.0, "the covariance is not positive definite");
                l[i][i] = s.sqrt();
            } else {
                l[i][j] = s / l[j][j];
            }
        }
    }
    let mut y = vec![0.0; n];
    for i in 0..n {
        let mut s = x[i];
        for k in 0..i {
            s -= l[i][k] * y[k];
        }
        y[i] = s / l[i][i];
    }
    y
}
