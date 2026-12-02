// SOURCE: cyclops — 4_Firmware/estim/tests/common/mod.rs, the truth of the hold filter's tests
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! The truth the filter is judged against, written from the physics, not from the filter:
//!
//! - **a mount that integrates its command**: the position the command moves is the sum, over the
//!   steps sent, of each step's own response from its definition — Δ·[(x) − κτ(1 − e^(−x/τ))], x
//!   after its arrival — a direct sum, not the filter's recursion of deficits;
//! - **a drift**, a Wiener process of density q_d, drawn with its integral by the Brownian bridge
//!   (the trapezoid plus an independent term of variance q·h³/12), not by the filter's matrix;
//! - **shafts that turn and carry their defects**: each motor angle φ_i(t) advances at its rate;
//!   each line is a(t)·cos(kφ) + b·sin(kφ) in a fixed frame, its (a, b) a random walk in the
//!   shaft's travel; its velocity is the derivative of that function;
//! - **an aim that results**: the gap e = e₀ − ∫d − M·∫w, the periodic error p = G(t)·θ(φ(t)),
//!   G(t) a rotation by a parallactic angle times diag(cos h, 1), with its analytic derivative;
//! - **measurements**: z = e + p + noise, drawn from each measurement's own R.
//!
//! The initial state is drawn from the filter's prior, so that the filter's covariance is the true
//! one from the first step: the normalised errors follow their laws exactly, under the model.
//!
//! **The laws.** χ² quantiles by Wilson & Hilferty (1931, PNAS 17, 684), accurate to a few 10⁻³
//! relative for the degrees used here (≥ 100), at z = 3.8906, the two-sided 10⁻⁴ point of the
//! standard normal (Abramowitz & Stegun, Table 26.1): each statistical check fails by chance with
//! a probability of 10⁻⁴.

#![allow(dead_code)]
// The linear algebra of the tests reads as its formulas, by index.
#![allow(clippy::needless_range_loop)]

use cyclops_estim::{
    Axis, Capacity, Filter, Input, LawInputs, LineSpec, Matrix, Measurement, Model, Outcome,
    Planned, Prior, Response, Spring, Start, Vector,
};
use std::f64::consts::{PI, TAU};

/// One second of arc, in rad: the only conversion of the tests, at their edge.
pub const ARCSEC: f64 = PI / 648_000.0;

/// The two-sided 10⁻⁴ point of the standard normal (Abramowitz & Stegun, Table 26.1).
pub const Z: f64 = 3.8906;

/// SplitMix64 (Steele, Lea & Flood 2014): small, seeded, good enough for test noise.
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0xD1B5_4A32_D192_ED03)
    }

    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Uniform in (0, 1).
    pub fn uniform(&mut self) -> f64 {
        ((self.next_u64() >> 11) as f64 + 0.5) / (1u64 << 53) as f64
    }

    /// Standard normal (Box-Muller, one of the pair).
    pub fn normal(&mut self) -> f64 {
        let (u1, u2) = (self.uniform(), self.uniform());
        (-2.0 * u1.ln()).sqrt() * (TAU * u2).cos()
    }

    /// A draw of N(0, c), through the Cholesky factor of c.
    pub fn gaussian(&mut self, c: &Matrix) -> Vector {
        let l00 = c[0][0].sqrt();
        let l10 = c[1][0] / l00;
        let l11 = (c[1][1] - l10 * l10).sqrt();
        let (z0, z1) = (self.normal(), self.normal());
        [l00 * z0, l10 * z0 + l11 * z1]
    }
}

/// The χ²(ν) quantile at the normal point z, by Wilson & Hilferty.
pub fn chi2_quantile(nu: f64, z: f64) -> f64 {
    let a = 2.0 / (9.0 * nu);
    nu * (1.0 - a + z * a.sqrt()).powi(3)
}

/// Asserts that `sum`, a χ²(`dof`) under the model, is within its two-sided 10⁻⁴ interval.
pub fn assert_chi2(sum: f64, dof: f64, what: &str) {
    let (low, high) = (chi2_quantile(dof, -Z), chi2_quantile(dof, Z));
    assert!(
        (low..=high).contains(&sum),
        "{what}: χ²({dof}) = {sum:.1}, mean {:.4}, outside [{low:.1}, {high:.1}]",
        sum / dof
    );
}

/// The smallest c with P(X > c) < p for X Poisson of mean λ (the tail summed term by term).
pub fn poisson_upper(lambda: f64, p: f64) -> u64 {
    let mut term = (-lambda).exp();
    let mut cdf = term;
    let mut c = 0;
    while 1.0 - cdf >= p {
        c += 1;
        term *= lambda / c as f64;
        cdf += term;
    }
    c
}

/// The Cholesky factorisation of a row-major n×n matrix succeeds with pivots > 0.
pub fn is_positive_definite(p: &[f64], n: usize) -> bool {
    let mut l = vec![0.0; n * n];
    for i in 0..n {
        for j in 0..=i {
            let mut sum = p[i * n + j];
            for k in 0..j {
                sum -= l[i * n + k] * l[j * n + k];
            }
            if i == j {
                // A NaN pivot fails too.
                if sum.is_nan() || sum <= 0.0 {
                    return false;
                }
                l[i * n + i] = sum.sqrt();
            } else {
                l[i * n + j] = sum / l[j * n + j];
            }
        }
    }
    true
}

/// xᵀC⁻¹x for a small symmetric positive definite C (Gauss-Jordan, tests only).
pub fn mahalanobis(x: &[f64], c: &[Vec<f64>]) -> f64 {
    let n = x.len();
    let mut a: Vec<Vec<f64>> = c.to_vec();
    let mut b = x.to_vec();
    for col in 0..n {
        let pivot = (col..n)
            .max_by(|&i, &j| a[i][col].abs().total_cmp(&a[j][col].abs()))
            .unwrap();
        a.swap(col, pivot);
        b.swap(col, pivot);
        for row in 0..n {
            if row != col {
                let f = a[row][col] / a[col][col];
                for k in col..n {
                    a[row][k] -= f * a[col][k];
                }
                b[row] -= f * b[col];
            }
        }
    }
    (0..n).map(|i| x[i] * b[i] / a[i][i]).sum()
}

/// The inverse of a symmetric positive definite matrix (Gauss-Jordan with partial pivoting, on the
/// matrix scaled to a unit diagonal first, so that states of very different units do not lose the
/// small ones; tests only).
pub fn inverse(p: &[f64], n: usize) -> Vec<f64> {
    let scale: Vec<f64> = (0..n).map(|i| p[i * n + i].sqrt()).collect();
    let mut a: Vec<f64> = (0..n * n)
        .map(|k| p[k] / (scale[k / n] * scale[k % n]))
        .collect();
    let mut b: Vec<f64> = (0..n * n)
        .map(|k| if k / n == k % n { 1.0 } else { 0.0 })
        .collect();
    for col in 0..n {
        let pivot = (col..n)
            .max_by(|&i, &j| a[i * n + col].abs().total_cmp(&a[j * n + col].abs()))
            .unwrap();
        for k in 0..n {
            a.swap(col * n + k, pivot * n + k);
            b.swap(col * n + k, pivot * n + k);
        }
        let d = a[col * n + col];
        for k in 0..n {
            a[col * n + k] /= d;
            b[col * n + k] /= d;
        }
        for row in 0..n {
            if row != col {
                let f = a[row * n + col];
                for k in 0..n {
                    a[row * n + k] -= f * a[col * n + k];
                    b[row * n + k] -= f * b[col * n + k];
                }
            }
        }
    }
    (0..n * n)
        .map(|k| b[k] / (scale[k / n] * scale[k % n]))
        .collect()
}

/// The law of the synthesis § 4, as the law brick will write it, with M̂ = M, c = 1, no dead zone
/// and no bound: u = M⁻¹·[ê(t_a)/T_c − d̂ − c·v̂_PE(t_a)].
pub fn law(m: &Matrix, inputs: &LawInputs, t_c: f64) -> Vector {
    let c = 1.0;
    let v = [
        inputs.gap[0] / t_c - inputs.drift[0] - c * inputs.pe_velocity[0],
        inputs.gap[1] / t_c - inputs.drift[1] - c * inputs.pe_velocity[1],
    ];
    let det = m[0][0] * m[1][1] - m[0][1] * m[1][0];
    [
        (m[1][1] * v[0] - m[0][1] * v[1]) / det,
        (-m[1][0] * v[0] + m[0][0] * v[1]) / det,
    ]
}

/// The geometry of an alt-az mount: G(t) = Rot(q(t))·diag(cos h(t), 1).
#[derive(Clone, Copy, Debug)]
pub struct Geometry {
    pub altitude: f64,
    pub altitude_rate: f64,
    pub parallactic: f64,
    pub parallactic_rate: f64,
}

impl Geometry {
    pub fn at(&self, t: f64) -> Matrix {
        let h = self.altitude + self.altitude_rate * t;
        let q = self.parallactic + self.parallactic_rate * t;
        let (sq, cq) = q.sin_cos();
        [[cq * h.cos(), -sq], [sq * h.cos(), cq]]
    }

    /// dG/dt, analytic.
    pub fn rate(&self, t: f64) -> Matrix {
        let h = self.altitude + self.altitude_rate * t;
        let q = self.parallactic + self.parallactic_rate * t;
        let (sq, cq) = q.sin_cos();
        let (dh, dq) = (self.altitude_rate, self.parallactic_rate);
        [
            [-sq * dq * h.cos() - cq * h.sin() * dh, -cq * dq],
            [cq * dq * h.cos() - sq * h.sin() * dh, -sq * dq],
        ]
    }
}

/// A line of the truth: a·cos(kφ) + b·sin(kφ) on its axis's shaft.
#[derive(Clone, Copy, Debug)]
pub struct TruthLine {
    pub axis: usize,
    pub k: f64,
    pub density: f64,
    pub ab: [f64; 2],
}

/// One step of a column of the command, from its definition.
#[derive(Clone, Copy, Debug)]
struct Step {
    arrival: f64,
    delta: f64,
    spring: Spring,
}

/// The column's integral of the command, ∫w from the start.
#[derive(Clone, Debug)]
struct TruthColumn {
    start: f64,
    u0: f64,
    last: f64,
    /// Steps whose spring is spent (x > 60τ, e^(−60) < 10⁻²⁶): Σ Δ and Σ (Δ·arrival + κΔτ).
    settled_delta: f64,
    settled_offset: f64,
    active: Vec<Step>,
}

impl TruthColumn {
    fn integral(&self, t: f64) -> f64 {
        let mut w = self.u0 * (t - self.start) + self.settled_delta * t - self.settled_offset;
        for step in &self.active {
            let x = t - step.arrival;
            if x > 0.0 {
                let Spring { kappa, tau } = step.spring;
                w += step.delta * (x - kappa * tau * (1.0 - (-x / tau).exp()));
            }
        }
        w
    }

    fn settle(&mut self, t: f64) {
        let (spent, active): (Vec<Step>, Vec<Step>) = self
            .active
            .iter()
            .partition(|s| t - s.arrival > 60.0 * s.spring.tau);
        for s in spent {
            self.settled_delta += s.delta;
            self.settled_offset += s.delta * s.arrival + s.spring.kappa * s.delta * s.spring.tau;
        }
        self.active = active;
    }
}

/// The scenario of a test: the mount and how it is told to the filter.
#[derive(Clone, Debug)]
pub struct Scenario {
    pub gain: Matrix,
    pub delay: Vector,
    pub rising: [Spring; 2],
    pub falling: [Spring; 2],
    pub drift_density: f64,
    /// (axis, k, density) of each line.
    pub lines: Vec<(Axis, f64, f64)>,
    /// The motor shafts' rates, rad/s.
    pub rates: Vector,
    pub geometry: Geometry,
    pub prior: Prior,
    /// The nominal σ of a relative measurement, rad, and its nominal interval, s.
    pub sigma: f64,
    pub interval: f64,
    pub gate: f64,
    pub capacity: Capacity,
}

impl Scenario {
    /// The reference: the demo mount's orders. M close to I, the delays and the asymmetric
    /// springs of `actuator`'s reference; a drift band of 1/20 s⁻¹ for 0.3″ at 5 Hz; three lines on
    /// two shafts turning at 0.13 and 0.08 rad/s (a 1800:1 reduction at the sidereal rate), of
    /// periods 48, 12 and 39 s; 3″ of prior on each line.
    pub fn reference() -> Scenario {
        let sigma = 0.3 * ARCSEC;
        let interval = 0.2;
        let r = sigma * sigma * interval;
        let band: f64 = 0.05;
        Scenario {
            gain: [[1.02, 0.03], [-0.04, 0.97]],
            delay: [0.35, 0.2],
            rising: [
                Spring {
                    kappa: 0.3,
                    tau: 1.0,
                },
                Spring {
                    kappa: 0.2,
                    tau: 1.5,
                },
            ],
            falling: [
                Spring {
                    kappa: 0.15,
                    tau: 2.0,
                },
                Spring {
                    kappa: 0.4,
                    tau: 0.7,
                },
            ],
            drift_density: r * band.powi(4),
            lines: vec![
                (Axis::One, 1.0, (0.01 * ARCSEC).powi(2)),
                (Axis::One, 4.0, (0.01 * ARCSEC).powi(2)),
                (Axis::Two, 2.0, (0.01 * ARCSEC).powi(2)),
            ],
            rates: [0.13, 0.08],
            geometry: Geometry {
                altitude: 0.9,
                altitude_rate: 5e-5,
                parallactic: 0.4,
                parallactic_rate: 7e-5,
            },
            prior: Prior {
                gap: 20.0 * ARCSEC,
                drift: 0.5 * ARCSEC,
                line: 3.0 * ARCSEC,
            },
            sigma,
            interval,
            gate: 1e3,
            capacity: Capacity {
                lines: 4,
                delay_depth: 4,
            },
        }
    }

    pub fn noise_density(&self) -> f64 {
        self.sigma * self.sigma * self.interval
    }

    pub fn specs(&self) -> Vec<LineSpec> {
        self.lines
            .iter()
            .map(|&(axis, k, density)| LineSpec {
                axis,
                k,
                rate: self.rates[axis.index()],
                density,
            })
            .collect()
    }

    pub fn response(&self) -> Response {
        Response {
            gain: self.gain,
            delay: self.delay,
            rising: self.rising,
            falling: self.falling,
        }
    }

    pub fn model<'a>(&self, specs: &'a [LineSpec]) -> Model<'a> {
        Model {
            drift_density: self.drift_density,
            noise_density: self.noise_density(),
            gate: self.gate,
            response: self.response(),
            lines: specs,
        }
    }

    /// The mount, its state drawn from the filter's prior.
    pub fn mount(&self, seed: u64) -> Mount {
        let mut rng = Rng::new(seed);
        let prior = self.prior;
        let e0 = [prior.gap * rng.normal(), prior.gap * rng.normal()];
        let drift = [prior.drift * rng.normal(), prior.drift * rng.normal()];
        let phi = [TAU * rng.uniform(), TAU * rng.uniform()];
        let lines = self
            .lines
            .iter()
            .map(|&(axis, k, density)| TruthLine {
                axis: axis.index(),
                k,
                density,
                ab: [prior.line * rng.normal(), prior.line * rng.normal()],
            })
            .collect();
        let command = [0.0; 2];
        let column = |j: usize| TruthColumn {
            start: 0.0,
            u0: command[j],
            last: command[j],
            settled_delta: 0.0,
            settled_offset: 0.0,
            active: Vec::new(),
        };
        Mount {
            gain: self.gain,
            delay: self.delay,
            rising: self.rising,
            falling: self.falling,
            drift_density: self.drift_density,
            lines,
            geometry: self.geometry,
            t: 0.0,
            e0,
            drift,
            drift_integral: [0.0; 2],
            phi,
            rate: self.rates,
            columns: [column(0), column(1)],
            rng,
        }
    }

    pub fn filter(&self, specs: &[LineSpec], mount: &Mount) -> Filter {
        Filter::new(
            self.capacity,
            &self.model(specs),
            self.prior,
            Start {
                t: mount.t,
                command: mount.command(),
                geometry: mount.g(),
            },
        )
        .expect("the scenario is valid")
    }
}

/// The simulated mount and sky.
pub struct Mount {
    pub gain: Matrix,
    pub delay: Vector,
    pub rising: [Spring; 2],
    pub falling: [Spring; 2],
    pub drift_density: f64,
    pub lines: Vec<TruthLine>,
    pub geometry: Geometry,
    pub t: f64,
    e0: Vector,
    pub drift: Vector,
    drift_integral: Vector,
    pub phi: Vector,
    pub rate: Vector,
    columns: [TruthColumn; 2],
    pub rng: Rng,
}

impl Mount {
    /// Advances the sky to `t`; returns the shafts' increments Δφ.
    pub fn advance(&mut self, t: f64) -> Vector {
        let h = t - self.t;
        assert!(h > 0.0);
        let q = self.drift_density;
        for r in 0..2 {
            let d0 = self.drift[r];
            let d1 = d0 + (q * h).sqrt() * self.rng.normal();
            let bridge = (q * h * h * h / 12.0).sqrt() * self.rng.normal();
            self.drift_integral[r] += h * (d0 + d1) / 2.0 + bridge;
            self.drift[r] = d1;
        }
        let angle = [self.rate[0] * h, self.rate[1] * h];
        for a in 0..2 {
            self.phi[a] += angle[a];
        }
        for line in &mut self.lines {
            let sigma = (line.density * line.k * angle[line.axis].abs()).sqrt();
            line.ab[0] += sigma * self.rng.normal();
            line.ab[1] += sigma * self.rng.normal();
        }
        self.t = t;
        for column in &mut self.columns {
            column.settle(t);
        }
        angle
    }

    /// The command sent now, from now on.
    pub fn send(&mut self, u: Vector) {
        for j in 0..2 {
            let column = &mut self.columns[j];
            let delta = u[j] - column.last;
            if delta != 0.0 {
                let spring = if delta > 0.0 {
                    self.rising[j]
                } else {
                    self.falling[j]
                };
                column.active.push(Step {
                    arrival: self.t + self.delay[j],
                    delta,
                    spring,
                });
                column.last = u[j];
            }
        }
    }

    pub fn command(&self) -> Vector {
        [self.columns[0].last, self.columns[1].last]
    }

    pub fn g(&self) -> Matrix {
        self.geometry.at(self.t)
    }

    /// e, the gap off the periodic error.
    pub fn gap(&self) -> Vector {
        let w = [
            self.columns[0].integral(self.t),
            self.columns[1].integral(self.t),
        ];
        let m = self.gain;
        [
            self.e0[0] - self.drift_integral[0] - (m[0][0] * w[0] + m[0][1] * w[1]),
            self.e0[1] - self.drift_integral[1] - (m[1][0] * w[0] + m[1][1] * w[1]),
        ]
    }

    /// θ_i, the periodic error of each shaft, and its derivative in φ_i.
    fn theta(&self) -> (Vector, Vector) {
        let mut theta = [0.0; 2];
        let mut slope = [0.0; 2];
        for line in &self.lines {
            let (s, c) = (line.k * self.phi[line.axis]).sin_cos();
            theta[line.axis] += line.ab[0] * c + line.ab[1] * s;
            slope[line.axis] += line.k * (-line.ab[0] * s + line.ab[1] * c);
        }
        (theta, slope)
    }

    /// p = G·θ.
    pub fn periodic(&self) -> Vector {
        self.periodic_with(&self.g())
    }

    /// G·θ for a G of the caller's.
    pub fn periodic_with(&self, g: &Matrix) -> Vector {
        let (theta, _) = self.theta();
        [
            g[0][0] * theta[0] + g[0][1] * theta[1],
            g[1][0] * theta[0] + g[1][1] * theta[1],
        ]
    }

    /// dp/dt = Ġ·θ + G·θ'(φ)·φ̇.
    pub fn periodic_rate(&self) -> Vector {
        let g = self.g();
        let g_dot = self.geometry.rate(self.t);
        let (theta, slope) = self.theta();
        let theta_dot = [slope[0] * self.rate[0], slope[1] * self.rate[1]];
        let mut out = [0.0; 2];
        for r in 0..2 {
            for a in 0..2 {
                out[r] += g_dot[r][a] * theta[a] + g[r][a] * theta_dot[a];
            }
        }
        out
    }

    /// The (c, s) of a line in the filter's convention: c its contribution to θ, s = c's quadrature,
    /// so that dc/dφ = −k·s.
    pub fn line_state(&self, l: usize) -> Vector {
        let line = &self.lines[l];
        let (s, c) = (line.k * self.phi[line.axis]).sin_cos();
        [
            line.ab[0] * c + line.ab[1] * s,
            line.ab[0] * s - line.ab[1] * c,
        ]
    }

    /// The truth in the filter's layout, every line admitted, in order.
    pub fn state(&self) -> Vec<f64> {
        let e = self.gap();
        let mut x = vec![e[0], e[1], self.drift[0], self.drift[1]];
        for l in 0..self.lines.len() {
            x.extend(self.line_state(l));
        }
        x
    }

    /// A measurement of covariance `r`, drawn now.
    pub fn measure(&mut self, r: Matrix) -> Measurement {
        self.measure_with(r, &self.g())
    }

    /// A measurement of covariance `r` under a G of the caller's.
    pub fn measure_with(&mut self, r: Matrix, g: &Matrix) -> Measurement {
        let (e, p) = (self.gap(), self.periodic_with(g));
        let n = self.rng.gaussian(&r);
        Measurement {
            z: [e[0] + p[0] + n[0], e[1] + p[1] + n[1]],
            covariance: r,
        }
    }

    /// A measurement covariance of its own: σ from 0.7 to 1.3 times `sigma` on each axis, a
    /// correlation within ±0.5.
    pub fn draw_covariance(&mut self, sigma: f64) -> Matrix {
        let s0 = sigma * (0.7 + 0.6 * self.rng.uniform());
        let s1 = sigma * (0.7 + 0.6 * self.rng.uniform());
        let c = s0 * s1 * (self.rng.uniform() - 0.5);
        [[s0 * s0, c], [c, s1 * s1]]
    }
}

/// The normalised error (truth − estimate)ᵀ·P⁻¹·(truth − estimate) of the whole state.
pub fn nees(filter: &Filter, truth: &[f64]) -> f64 {
    let n = filter.dimension();
    let err: Vec<f64> = truth
        .iter()
        .zip(filter.mean())
        .map(|(t, m)| t - m)
        .collect();
    let p = filter.covariance();
    let c: Vec<Vec<f64>> = (0..n).map(|i| p[i * n..(i + 1) * n].to_vec()).collect();
    mahalanobis(&err, &c)
}

/// How a run is played: the measurements' cadence and losses, the commands' cadence, the windows
/// without measurement, the windows on the absolute alone (1 Hz, σ 1″), the freezes.
#[derive(Clone, Debug)]
pub struct Schedule {
    pub jitter: f64,
    pub loss: f64,
    pub command_interval: f64,
    /// The horizon of the prediction the law takes, s.
    pub horizon: f64,
    /// The law's T_c, s.
    pub t_c: f64,
    pub gaps: Vec<(f64, f64)>,
    pub absolute: Vec<(f64, f64)>,
    pub freezes: Vec<(f64, f64, usize)>,
    /// Outliers after this instant: a measurement in `rate` is moved by `sigmas` times its σ, in
    /// a random direction.
    pub outliers: Option<(f64, f64, f64)>,
}

impl Schedule {
    pub fn reference() -> Schedule {
        Schedule {
            jitter: 0.15,
            loss: 0.1,
            command_interval: 0.5,
            horizon: 0.3,
            t_c: 2.0,
            gaps: vec![],
            absolute: vec![],
            freezes: vec![],
            outliers: None,
        }
    }

    fn within(windows: &[(f64, f64)], t: f64) -> bool {
        windows.iter().any(|&(a, b)| (a..b).contains(&t))
    }
}

/// What a step of a run saw.
pub struct Seen {
    pub t: f64,
    pub outcome: Outcome,
    pub absolute: bool,
    pub outlier: bool,
    /// The input the filter was given.
    pub input: Input,
}

/// A mount and its filter, played together.
pub struct Run {
    pub scenario: Scenario,
    pub schedule: Schedule,
    pub mount: Mount,
    pub filter: Filter,
    next_measure: f64,
    next_command: f64,
}

impl Run {
    pub fn new(scenario: Scenario, schedule: Schedule, seed: u64) -> Run {
        let specs = scenario.specs();
        let mount = scenario.mount(seed);
        let filter = scenario.filter(&specs, &mount);
        Run {
            next_measure: scenario.interval,
            next_command: schedule.command_interval * 0.37,
            scenario,
            schedule,
            mount,
            filter,
        }
    }

    /// The law's command at `t`, from the filter's prediction at `t + horizon`.
    pub fn command_at(&self, t: f64) -> Vector {
        let t_a = t + self.schedule.horizon;
        let span = t_a - self.filter.time();
        let plan = [Planned {
            t: t_a,
            command: self.mount.command(),
            angle: [self.mount.rate[0] * span, self.mount.rate[1] * span],
            geometry: self.mount.geometry.at(t_a),
        }];
        let prediction = self.filter.predict(&plan).expect("a valid plan");
        law(&self.scenario.gain, &prediction.law(), self.schedule.t_c)
    }

    /// Plays the run until `until`, each step seen by `seen`.
    pub fn play(&mut self, until: f64, mut seen: impl FnMut(&Run, &Seen)) {
        loop {
            let t = self.next_measure.min(self.next_command);
            if t > until {
                return;
            }
            let measuring = self.next_measure <= self.next_command;
            let commanding = self.next_command <= self.next_measure;
            let mut command = self.mount.command();
            if commanding {
                command = self.command_at(t);
                self.next_command = t + self.schedule.command_interval;
            }
            let angle = self.mount.advance(t);
            self.mount.send(command);
            let absolute = Schedule::within(&self.schedule.absolute, t);
            let mut measurement = None;
            let mut outlier = false;
            if measuring {
                let interval = if absolute {
                    1.0
                } else {
                    self.scenario.interval
                };
                let jitter = self.schedule.jitter * (2.0 * self.mount.rng.uniform() - 1.0);
                self.next_measure = t + interval * (1.0 + jitter);
                let lost = self.mount.rng.uniform() < self.schedule.loss;
                if !lost && !Schedule::within(&self.schedule.gaps, t) {
                    let sigma = if absolute {
                        1.0 * ARCSEC
                    } else {
                        self.scenario.sigma
                    };
                    let r = self.mount.draw_covariance(sigma);
                    let mut m = self.mount.measure(r);
                    if let Some((after, rate, sigmas)) = self.schedule.outliers
                        && t > after
                        && self.mount.rng.uniform() < rate
                    {
                        let angle = TAU * self.mount.rng.uniform();
                        m.z[0] += sigmas * r[0][0].sqrt() * angle.cos();
                        m.z[1] += sigmas * r[1][1].sqrt() * angle.sin();
                        outlier = true;
                    }
                    measurement = Some(m);
                }
            }
            let mut freeze = [false; 2];
            for &(a, b, axis) in &self.schedule.freezes {
                if (a..b).contains(&t) {
                    freeze[axis] = true;
                }
            }
            let input = Input {
                t,
                command,
                angle,
                geometry: self.mount.g(),
                measurement,
                freeze,
            };
            let outcome = self.filter.step(&input).expect("a valid step");
            seen(
                self,
                &Seen {
                    t,
                    outcome,
                    absolute,
                    outlier,
                    input,
                },
            );
        }
    }
}
