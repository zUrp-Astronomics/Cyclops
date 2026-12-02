// SOURCE: cyclops — 4_Firmware/law/tests/common/mod.rs, the simulated loop of the law's tests
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! The loop the law's tests close, and the calculation of their tolerances.
//!
//! **The mount** ([`Scenario`], [`run`]): `ė = −(d + v_PE + M·u)`, in the convention of the
//! crate (the deviation is target − aim; d and v_PE are velocities of the aim). u is held between
//! two samples (and between two commands); M differs from the law's M̂ by a few percent (a gain of
//! +3 % and −2 % on the two columns, then a rotation of 2°). The periodic error is written here:
//! one or two sinusoids of the angle of one shaft turning at a constant rate, its position
//! `p(t) = Re(P·e^{ikφ(t)})` per sky axis, `v_PE = ṗ`, and the plant integrates it exactly
//! (`e` loses `p(t+h) − p(t)` over a step).
//!
//! **The measure**: `y_k = e_k + n_k`, n white and Gaussian of σ per axis, seeded.
//!
//! **The observer**, minimal and the tests' own (no dependency on `estim`): an α-β filter per sky
//! axis, at the step h, which knows its inputs M̂·u and v̂_PE:
//! - predict: `f = ê − h·(d̂ + M̂·u) − (p̂(t+h) − p̂(t))`;
//! - update: `r = y − f`, `ê ← f + α·r`, `d̂ ← d̂ − (β/h)·r`.
//!
//! v̂_PE is drawn from the true v_PE: `P̂ = (1 + a)·e^{iψ}·P`, an error of amplitude a and of
//! phase ψ given by the test. The law receives ê and d̂ of the observer, and as v̂_PE the mean
//! estimated velocity over the step the command will be held, `(p̂(t+h) − p̂(t))/h`.
//!
//! **The calculation** ([`solve`]): with no bound binding and no dead zone the whole loop is
//! linear and time-invariant at the step h (when the command period is h). For an input of the
//! form `x_k = Re(X·z^k)`, `z = e^{iωh}`, every signal is `Re(X'·z^k)`; [`solve`] writes the four
//! vector equations of the plant, the observer's two and the law's, and solves them for the
//! complex amplitudes of e, ê, d̂ and u. From it:
//! - the periodic steady state of the loop under each line of the periodic error;
//! - the transfer of the measure's noise to e, ê and e − ê, and their stationary variances,
//!   `σ²·(1/K)·Σ_k |H(e^{2πik/K})|²` (the trapezoid on the unit circle, exact but for the
//!   aliasing of the impulse response beyond K samples, which has decayed by then: [`variances`]);
//! - the observer's own error recursion, which bounds the overshoot after a saturation
//!   ([`windup_gain`]).
//!
//! The law's formula is written once more here, in the equations: the calculation does not call
//! the law.

#![allow(dead_code)]
// The two axes are indexed together across several arrays: a range reads plainer than zips.
#![allow(clippy::needless_range_loop)]

use cyclops_law::{Bounds, Input, Law, Matrix, Outcome, Vector};
use std::f64::consts::{PI, TAU};

/// One second of arc, in rad: the conversion of the tests, at their edge.
pub const ARCSEC: f64 = PI / 648_000.0;

/// The sidereal rate, in rad/s: 2π per sidereal day of 86 164.0905 s (15.041″/s).
pub const SIDEREAL: f64 = TAU / 86_164.090_5;

/// The board's bounds of value in the command's frame, in rad/s: |ρ| ≤ 1, so column 1 within the
/// sidereal rate; |δ| ≤ 15″/s (annex C § 4.1 and § 4.6).
pub const VALUE: Vector = [SIDEREAL, 15.0 * ARCSEC];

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
}

/// A complex number, for the calculation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct C {
    pub re: f64,
    pub im: f64,
}

impl C {
    pub const ZERO: C = C { re: 0.0, im: 0.0 };
    pub const ONE: C = C { re: 1.0, im: 0.0 };

    pub fn new(re: f64, im: f64) -> C {
        C { re, im }
    }
    pub fn real(re: f64) -> C {
        C { re, im: 0.0 }
    }
    /// `r·e^{iθ}`.
    pub fn polar(r: f64, theta: f64) -> C {
        C::new(r * theta.cos(), r * theta.sin())
    }
    pub fn abs(self) -> f64 {
        self.re.hypot(self.im)
    }
    pub fn norm2(self) -> f64 {
        self.re * self.re + self.im * self.im
    }
    pub fn add(self, o: C) -> C {
        C::new(self.re + o.re, self.im + o.im)
    }
    pub fn sub(self, o: C) -> C {
        C::new(self.re - o.re, self.im - o.im)
    }
    pub fn mul(self, o: C) -> C {
        C::new(
            self.re * o.re - self.im * o.im,
            self.re * o.im + self.im * o.re,
        )
    }
    pub fn scale(self, k: f64) -> C {
        C::new(self.re * k, self.im * k)
    }
    pub fn div(self, o: C) -> C {
        let d = o.norm2();
        C::new(
            (self.re * o.re + self.im * o.im) / d,
            (self.im * o.re - self.re * o.im) / d,
        )
    }
}

/// `a·b` for 2×2 matrices.
pub fn matmul(a: &Matrix, b: &Matrix) -> Matrix {
    let mut m = [[0.0; 2]; 2];
    for i in 0..2 {
        for j in 0..2 {
            m[i][j] = a[i][0] * b[0][j] + a[i][1] * b[1][j];
        }
    }
    m
}

/// `m·v`.
pub fn apply(m: &Matrix, v: Vector) -> Vector {
    [
        m[0][0] * v[0] + m[0][1] * v[1],
        m[1][0] * v[0] + m[1][1] * v[1],
    ]
}

/// The inverse of a 2×2 matrix, written plainly (the tests' own).
pub fn inverse(m: &Matrix) -> Matrix {
    let det = m[0][0] * m[1][1] - m[0][1] * m[1][0];
    [
        [m[1][1] / det, -m[0][1] / det],
        [-m[1][0] / det, m[0][0] / det],
    ]
}

/// The rotation of angle θ.
pub fn rotation(theta: f64) -> Matrix {
    let (s, c) = theta.sin_cos();
    [[c, -s], [s, c]]
}

/// M̂ in EQ at the declination δ: `diag(cos δ, 1)` (annex C § 1.1), in rad/s of sky per rad/s of
/// command.
pub fn eq_response(declination: f64) -> Matrix {
    [[declination.cos(), 0.0], [0.0, 1.0]]
}

/// The true M of the tests: M̂ with a gain of +3 % on column 1 and −2 % on column 2, then turned
/// by 2°.
pub fn truth_of(response: &Matrix) -> Matrix {
    matmul(
        &rotation(2.0_f64.to_radians()),
        &matmul(response, &[[1.03, 0.0], [0.0, 0.98]]),
    )
}

/// One line of the periodic error: a harmonic of the shaft's angle, its complex amplitude of
/// position per sky axis, in rad.
#[derive(Clone, Copy, Debug)]
pub struct Line {
    pub harmonic: f64,
    pub amplitude: [C; 2],
}

/// The loop of a test.
#[derive(Clone, Debug)]
pub struct Scenario {
    /// The step of the simulation, of the measure and of the observer, in s.
    pub h: f64,
    /// M̂, the law's.
    pub response: Matrix,
    /// M, the mount's.
    pub truth: Matrix,
    /// d, in rad/s.
    pub drift: Vector,
    /// The rate of the shaft, in rad/s.
    pub shaft_rate: f64,
    /// The lines of the periodic error.
    pub lines: Vec<Line>,
    /// The error of v̂_PE: amplitude a and phase ψ (rad), `P̂ = (1 + a)·e^{iψ}·P`.
    pub estimate_error: (f64, f64),
    /// σ of the measure, per axis, in rad.
    pub sigma: f64,
    /// The observer's gains.
    pub alpha: f64,
    pub beta: f64,
    /// T_c, in s.
    pub time_constant: f64,
    /// The width of the dead zone, in rad.
    pub dead_zone: f64,
    /// The law receives d̂ (true) or zero (false: the negative control of the type 2).
    pub law_drift: bool,
    /// The sign the law's v̂_PE is given: 1, or −1 for the negative control of the anticipation.
    pub periodic_sign: f64,
    /// The date of a run's first sample, in s.
    pub start_time: f64,
}

/// The tests' standard loop: EQ at δ = 40°, the relative way at 8 Hz (h = 0.125 s, a binary
/// fraction, so that the dates k·h are exact), σ = 0.3″ (annex C § 4.3), T_c = 2 s, the observer
/// α = 0.5, β = 0.01 (ê fast, d̂ slow: a few seconds), d = (0.5, −0.3)″/s (annex C § 1.1: 0.5″/s
/// without a model), no periodic error, no dead zone.
pub fn standard() -> Scenario {
    let response = eq_response(40.0_f64.to_radians());
    Scenario {
        h: 0.125,
        truth: truth_of(&response),
        response,
        drift: [0.5 * ARCSEC, -0.3 * ARCSEC],
        shaft_rate: TAU / 40.0,
        lines: Vec::new(),
        estimate_error: (0.0, 0.0),
        sigma: 0.3 * ARCSEC,
        alpha: 0.5,
        beta: 0.01,
        time_constant: 2.0,
        dead_zone: 0.0,
        law_drift: true,
        periodic_sign: 1.0,
        start_time: 0.0,
    }
}

/// Bounds that never bind in the linear tests: the board's values, a step of 2″/s, the period h.
pub fn loose_bounds(s: &Scenario) -> Bounds {
    Bounds {
        value: VALUE,
        step: [2.0 * ARCSEC, 2.0 * ARCSEC],
        period: s.h,
    }
}

impl Scenario {
    /// `P̂` of a line.
    pub fn estimated(&self, line: &Line) -> [C; 2] {
        let k = C::polar(1.0 + self.estimate_error.0, self.estimate_error.1);
        [line.amplitude[0].mul(k), line.amplitude[1].mul(k)]
    }

    /// The position of the periodic error at t, true or estimated, in rad.
    pub fn periodic_position(&self, t: f64, estimated: bool) -> Vector {
        let mut p = [0.0; 2];
        for line in &self.lines {
            let a = if estimated {
                self.estimated(line)
            } else {
                line.amplitude
            };
            let rot = C::polar(1.0, line.harmonic * self.shaft_rate * t);
            for i in 0..2 {
                p[i] += a[i].mul(rot).re;
            }
        }
        p
    }

    /// The angular frequency of a line, in rad/s.
    pub fn omega(&self, line: &Line) -> f64 {
        line.harmonic * self.shaft_rate
    }
}

/// The state of the loop: the mount's deviation, the observer's ê and d̂.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct State {
    pub deviation: Vector,
    pub estimate: Vector,
    pub drift: Vector,
}

/// One sample of a run, at t_k = start_time + k·h.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sample {
    pub t: f64,
    /// e(t_k), the truth, in rad.
    pub deviation: Vector,
    /// ê and d̂ of the observer at t_k.
    pub estimate: Vector,
    pub drift: Vector,
    /// The law's answer at t_k.
    pub outcome: Outcome,
    /// The command held over [t_k, t_k + h), in rad/s.
    pub command: Vector,
}

/// Runs the loop for `steps` samples from `start`; c is `confidence(t)`. The noise of the
/// measure is drawn at every step (σ = 0 gives none), so that runs of one seed differ only in
/// what the test changes.
pub fn run(
    s: &Scenario,
    law: &mut Law,
    start: State,
    steps: usize,
    seed: u64,
    confidence: &dyn Fn(f64) -> f64,
) -> Vec<Sample> {
    let mut rng = Rng::new(seed);
    let mut e = start.deviation;
    let mut e_hat = start.estimate;
    let mut d_hat = start.drift;
    let mut held = law.last().0;
    let mut out = Vec::with_capacity(steps);
    for k in 0..steps {
        let t = s.start_time + k as f64 * s.h;
        let next_t = s.start_time + (k + 1) as f64 * s.h;
        let p_hat0 = s.periodic_position(t, true);
        let p_hat1 = s.periodic_position(next_t, true);
        let v_hat = [
            s.periodic_sign * (p_hat1[0] - p_hat0[0]) / s.h,
            s.periodic_sign * (p_hat1[1] - p_hat0[1]) / s.h,
        ];
        let input = Input {
            date: t,
            deviation: e_hat,
            drift: if s.law_drift { d_hat } else { [0.0, 0.0] },
            periodic: v_hat,
            confidence: confidence(t),
            response: s.response,
            time_constant: s.time_constant,
            dead_zone: s.dead_zone,
        };
        let outcome = law.step(&input).expect("the loop's inputs are valid");
        if let Outcome::Command(c) = outcome {
            held = c.command;
        }
        out.push(Sample {
            t,
            deviation: e,
            estimate: e_hat,
            drift: d_hat,
            outcome,
            command: held,
        });
        // The mount.
        let p0 = s.periodic_position(t, false);
        let p1 = s.periodic_position(next_t, false);
        let mu = apply(&s.truth, held);
        for i in 0..2 {
            e[i] -= s.h * (s.drift[i] + mu[i]) + (p1[i] - p0[i]);
        }
        // The observer.
        let m_hat_u = apply(&s.response, held);
        for i in 0..2 {
            let f = e_hat[i] - s.h * (d_hat[i] + m_hat_u[i]) - (p_hat1[i] - p_hat0[i]);
            let y = e[i] + s.sigma * rng.normal();
            let r = y - f;
            e_hat[i] = f + s.alpha * r;
            d_hat[i] -= s.beta / s.h * r;
        }
    }
    out
}

/// The fixed point of the loop under the drift alone: e = ê = 0, `u = −M⁻¹·d`, `d̂ = −M̂·u`.
pub fn drift_fixed_point(s: &Scenario) -> (State, Vector) {
    let u = apply(&inverse(&s.truth), s.drift);
    let u = [-u[0], -u[1]];
    let m_hat_u = apply(&s.response, u);
    (
        State {
            deviation: [0.0, 0.0],
            estimate: [0.0, 0.0],
            drift: [-m_hat_u[0], -m_hat_u[1]],
        },
        u,
    )
}

/// The complex amplitudes of the loop at `z = e^{iωh}`: `[E, Ê, D̂, U]`, each a 2-vector.
pub type Amplitudes = [[C; 2]; 4];

/// Solves the linear loop at z for the inputs: the true periodic position P, its estimate P̂, the
/// measure's noise N (complex amplitudes per sky axis); `c` is the confidence times the sign the
/// law's v̂_PE is given. The equations, rows of two:
/// - the mount: `(z−1)·E + h·M·U = −(z−1)·P`;
/// - the observer's ê: `−αz·E + (z−1+α)·Ê + (1−α)h·D̂ + (1−α)h·M̂·U = −(1−α)(z−1)·P̂ + αz·N`;
/// - the observer's d̂: `(β/h)z·E − (β/h)·Ê + (z−1+β)·D̂ + β·M̂·U = −(β/h)(z−1)·P̂ − (β/h)z·N`;
/// - the law: `−Ê/T_c + D̂ + M̂·U = −c·(z−1)·P̂/h`.
pub fn solve(s: &Scenario, z: C, p: [C; 2], p_hat: [C; 2], n: [C; 2], c: f64) -> Amplitudes {
    solve_with_offset(s, z, p, p_hat, n, c, [C::ZERO; 2])
}

/// [`solve`], with an offset O of the law's deviation: the law receives `ê − O` (its row becomes
/// `−Ê/T_c + D̂ + M̂·U = −c·(z−1)·P̂/h − O/T_c`). A dead zone is that: `DZ(ê) = ê − o` with o the
/// projection of ê on the zone's disc, `|o| ≤ w/2`.
pub fn solve_with_offset(
    s: &Scenario,
    z: C,
    p: [C; 2],
    p_hat: [C; 2],
    n: [C; 2],
    c: f64,
    offset: [C; 2],
) -> Amplitudes {
    let (h, a, b, tc) = (s.h, s.alpha, s.beta, s.time_constant);
    let zm1 = z.sub(C::ONE);
    let mut m = [[C::ZERO; 8]; 8];
    let mut rhs = [C::ZERO; 8];
    let eye = |i: usize, j: usize| if i == j { 1.0 } else { 0.0 };
    for i in 0..2 {
        // The mount.
        let r = i;
        m[r][i] = zm1;
        for j in 0..2 {
            m[r][6 + j] = C::real(h * s.truth[i][j]);
        }
        rhs[r] = zm1.mul(p[i]).scale(-1.0);
        // The observer's ê.
        let r = 2 + i;
        m[r][i] = z.scale(-a);
        m[r][2 + i] = zm1.add(C::real(a));
        m[r][4 + i] = C::real((1.0 - a) * h);
        for j in 0..2 {
            m[r][6 + j] = C::real((1.0 - a) * h * s.response[i][j]);
        }
        rhs[r] = zm1
            .mul(p_hat[i])
            .scale(-(1.0 - a))
            .add(z.mul(n[i]).scale(a));
        // The observer's d̂.
        let r = 4 + i;
        m[r][i] = z.scale(b / h);
        m[r][2 + i] = C::real(-b / h);
        m[r][4 + i] = zm1.add(C::real(b));
        for j in 0..2 {
            m[r][6 + j] = C::real(b * s.response[i][j]);
        }
        rhs[r] = zm1
            .mul(p_hat[i])
            .scale(-b / h)
            .sub(z.mul(n[i]).scale(b / h));
        // The law.
        let r = 6 + i;
        for j in 0..2 {
            m[r][2 + j] = C::real(-eye(i, j) / tc);
            m[r][4 + j] = C::real(eye(i, j));
            m[r][6 + j] = C::real(s.response[i][j]);
        }
        rhs[r] = zm1
            .mul(p_hat[i])
            .scale(-c / h)
            .sub(offset[i].scale(1.0 / tc));
    }
    let x = gauss(m, rhs);
    [[x[0], x[1]], [x[2], x[3]], [x[4], x[5]], [x[6], x[7]]]
}

/// Gaussian elimination with partial pivoting.
fn gauss(mut m: [[C; 8]; 8], mut rhs: [C; 8]) -> [C; 8] {
    for col in 0..8 {
        let pivot = (col..8)
            .max_by(|&i, &j| m[i][col].abs().total_cmp(&m[j][col].abs()))
            .unwrap();
        m.swap(col, pivot);
        rhs.swap(col, pivot);
        assert!(m[col][col].abs() > 0.0, "the loop's equations are singular");
        for row in col + 1..8 {
            let f = m[row][col].div(m[col][col]);
            for k in col..8 {
                m[row][k] = m[row][k].sub(f.mul(m[col][k]));
            }
            rhs[row] = rhs[row].sub(f.mul(rhs[col]));
        }
    }
    let mut x = [C::ZERO; 8];
    for row in (0..8).rev() {
        let mut acc = rhs[row];
        for k in row + 1..8 {
            acc = acc.sub(m[row][k].mul(x[k]));
        }
        x[row] = acc.div(m[row][row]);
    }
    x
}

/// The transfer of the measure's noise at z: column j is the response to a unit noise on sky
/// axis j.
pub fn noise_transfer(s: &Scenario, z: C) -> [Amplitudes; 2] {
    let zero = [C::ZERO; 2];
    [
        solve(s, z, zero, zero, [C::ONE, C::ZERO], 0.0),
        solve(s, z, zero, zero, [C::ZERO, C::ONE], 0.0),
    ]
}

/// The noise's power density at z, per sky axis: `σ²·Σ_j |H_ij(z)|²` for e (`which = 0`), ê (1),
/// and e − ê (`which = None`), in rad² per sample.
pub fn noise_density(s: &Scenario, z: C, which: Option<usize>) -> [f64; 2] {
    let t = noise_transfer(s, z);
    let mut out = [0.0; 2];
    for (i, o) in out.iter_mut().enumerate() {
        for col in &t {
            let x = match which {
                Some(w) => col[w][i],
                None => col[0][i].sub(col[1][i]),
            };
            *o += x.norm2();
        }
        *o *= s.sigma * s.sigma;
    }
    out
}

/// The stationary standard deviations, per sky axis, in rad, of e, ê and e − ê under the noise
/// alone, by the trapezoid on K = 4096 points of the unit circle.
pub fn variances(s: &Scenario) -> [[f64; 2]; 3] {
    const K: usize = 4096;
    let mut acc = [[0.0; 2]; 3];
    for k in 0..K {
        let z = C::polar(1.0, TAU * k as f64 / K as f64);
        for (slot, which) in [Some(0), Some(1), None].into_iter().enumerate() {
            let d = noise_density(s, z, which);
            for i in 0..2 {
                acc[slot][i] += d[i] / K as f64;
            }
        }
    }
    acc.map(|a| a.map(f64::sqrt))
}

/// The ℓ1 norms of the impulse responses from the law's offset (see [`solve_with_offset`]) to e,
/// `Σ_k |g_ij[k]|`, dimensionless: row i the sky axis of e, column j the axis of the offset. The
/// impulse response is the inverse DFT of the transfer on K = 4096 points of the unit circle
/// (exact but for the aliasing beyond K samples, decayed by then). An offset bounded by `b_j`
/// moves e_i by at most `Σ_j ‖g_ij‖₁·b_j`.
pub fn offset_gain(s: &Scenario) -> [[f64; 2]; 2] {
    const K: usize = 4096;
    let zero = [C::ZERO; 2];
    let mut transfer = vec![[[C::ZERO; 2]; 2]; K];
    for (m, t) in transfer.iter_mut().enumerate() {
        let z = C::polar(1.0, TAU * m as f64 / K as f64);
        for j in 0..2 {
            let mut o = [C::ZERO; 2];
            o[j] = C::ONE;
            let a = solve_with_offset(s, z, zero, zero, zero, 0.0, o);
            for i in 0..2 {
                t[i][j] = a[0][i];
            }
        }
    }
    let twiddle: Vec<C> = (0..K)
        .map(|m| C::polar(1.0, TAU * m as f64 / K as f64))
        .collect();
    let mut out = [[0.0; 2]; 2];
    for k in 0..K {
        for i in 0..2 {
            for j in 0..2 {
                let mut g = C::ZERO;
                for (m, t) in transfer.iter().enumerate() {
                    g = g.add(t[i][j].mul(twiddle[(m * k) % K]));
                }
                out[i][j] += g.abs() / K as f64;
            }
        }
    }
    out
}

/// The observer's error after a unit step of the velocity it does not know: ε = e − ê and
/// δ = d_eff − d̂ follow `ε ← (1−α)(ε − hδ)`, `δ ← δ + (β/h)(ε − hδ)` from (0, 1), whatever the
/// command (the observer knows M̂·u; the mount's `d_eff = d + (M − M̂)·u` is what it learns). The
/// deviation under the linear law then follows `e ← (1 − h/T_c)·e + h·(ε/T_c − δ)`, and since
/// `0 < 1 − h/T_c < 1` its excursion is at most the sum of its forcing: this returns
/// `L = Σ_k h·|ε_k/T_c − δ_k|`, in s. A change of d_eff of total variation D moves e by at most
/// `L·D`.
pub fn windup_gain(s: &Scenario) -> f64 {
    let (mut eps, mut delta) = (0.0_f64, 1.0_f64);
    let mut sum = 0.0;
    for _ in 0..200_000 {
        sum += s.h * (eps / s.time_constant - delta).abs();
        let r = eps - s.h * delta;
        eps = (1.0 - s.alpha) * r;
        delta += s.beta / s.h * r;
    }
    sum
}

/// The deviation's norm.
pub fn norm(v: Vector) -> f64 {
    v[0].hypot(v[1])
}

/// The commands of a run.
pub fn commands(trace: &[Sample]) -> Vec<cyclops_law::Command> {
    trace
        .iter()
        .filter_map(|x| match x.outcome {
            Outcome::Command(c) => Some(c),
            Outcome::Wait { .. } => None,
        })
        .collect()
}

/// The loop at rest: e, ê and d̂ null.
pub const REST: State = State {
    deviation: [0.0, 0.0],
    estimate: [0.0, 0.0],
    drift: [0.0, 0.0],
};

/// The periodic steady state of the loop under its drift and its lines, at k = 0, for the
/// confidence c (times the sign of the law's v̂_PE): the state, the command, and each line's
/// amplitudes. Started there, a run without noise is that steady state from its first sample.
pub fn periodic_steady_state(s: &Scenario, c: f64) -> (State, Vector, Vec<Amplitudes>) {
    let (mut state, mut u) = drift_fixed_point(s);
    let mut all = Vec::new();
    for line in &s.lines {
        let z = C::polar(1.0, s.omega(line) * s.h);
        let a = solve(s, z, line.amplitude, s.estimated(line), [C::ZERO; 2], c);
        for i in 0..2 {
            state.deviation[i] += a[0][i].re;
            state.estimate[i] += a[1][i].re;
            state.drift[i] += a[2][i].re;
            u[i] += a[3][i].re;
        }
        all.push(a);
    }
    (state, u, all)
}

/// Every float of a run, as bits.
pub fn bits(trace: &[Sample]) -> Vec<u64> {
    let mut out = Vec::new();
    for x in trace {
        out.push(x.t.to_bits());
        for v in [x.deviation, x.estimate, x.drift, x.command] {
            out.extend(v.map(f64::to_bits));
        }
        match x.outcome {
            Outcome::Command(c) => {
                out.push(1);
                out.push(c.date.to_bits());
                out.push(c.next.to_bits());
                out.push(c.condition.to_bits());
                out.extend(c.command.map(f64::to_bits));
                out.extend(c.value_bound.map(u64::from));
                out.extend(c.step_bound.map(u64::from));
                out.push(u64::from(c.dead_zone));
            }
            Outcome::Wait { next } => {
                out.push(0);
                out.push(next.to_bits());
            }
        }
    }
    out
}

/// Whether a command was held by a bound.
pub fn bound(c: &cyclops_law::Command) -> bool {
    c.value_bound.iter().chain(c.step_bound.iter()).any(|&b| b)
}
