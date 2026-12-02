// SOURCE: cyclops — 4_Firmware/distortion/src/fit.rs, the joint fit of the distortion and the attitudes
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! The fit: the parameters are, in this order, a small rotation `δ_g` per pointing (3 each, rad,
//! in the camera's frame: `R_g ← exp([δ_g]×)·R_g`), the common focal length `f` (px), and the
//! active coefficients of the model (px). Each pair contributes its residual
//! `o − (c + D(f·π(R_g·v)))`, whitened by the Cholesky factor of its covariance; the normal
//! equations are accumulated pair by pair (no Jacobian is stored) and solved by
//! Levenberg-Marquardt.
//!
//! The robust part (the README says why): a Cauchy loss of scale re-estimated from the median
//! residual, by reweighting, then a hard gate on the Mahalanobis distance in units of that scale
//! (never below the covariances as given), repeated until the set of inliers is stable.

use crate::Order;
use crate::linalg::{Mat3, cholesky, cholesky_solve, mat_mul, mat_vec, rotation_exp};
use crate::model::eval;

/// The gate: a pair is an inlier when its squared Mahalanobis distance is at most
/// `−2·ln(10⁻⁴)` — the χ²(2) quantile 1 − 10⁻⁴ (`P(χ²₂ > x) = e^(−x/2)`): a good pair is lost
/// once in 10 000.
pub(crate) const GATE: f64 = 18.420_680_743_952_367;

/// The Cauchy constant, in units of the scale: 2.3849, the loss's 95 % efficiency under Gaussian
/// noise (Holland & Welsch 1977).
const CAUCHY: f64 = 2.3849;

/// The median of the norm of a whitened 2-D Gaussian residual (Rayleigh of unit scale):
/// `√(2·ln 2)`.
const RAYLEIGH_MEDIAN: f64 = 1.177_410_022_515_474_6;

/// The bounds of the loops: none is reached in the tests; each ends on a result, never a panic.
const LM_ITERATIONS: usize = 200;
const REWEIGHTINGS: usize = 50;
const REJECTIONS: usize = 20;

/// One pair, ready to fit: its observed position (px), the lower Cholesky factor of its
/// covariance `[l00, l10, l11]`, and its direction in the catalogue's frame.
pub(crate) struct PairData {
    pub o: [f64; 2],
    pub l: [f64; 3],
    pub v: [f64; 3],
}

/// The pairs, grouped by pointing, with the frame they are fitted in.
pub(crate) struct Problem {
    pub centre: [f64; 2],
    pub rho: f64,
    pub groups: Vec<Vec<PairData>>,
}

/// What the fit moves.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct State {
    pub rot: Vec<Mat3>,
    pub f: f64,
    /// `[a1, a2, a3, b1, b2, Δc_x, Δc_y]`, px.
    pub coef: [f64; 7],
}

/// The model's parameters an [`Order`] frees, as indices into
/// `[a1, a2, a3, b1, b2, Δc_x, Δc_y]`: the five coefficients, then the offset of the optical
/// centre from the one the caller gave.
#[derive(Clone, Copy)]
pub(crate) struct Active {
    pub idx: [usize; 7],
    pub n: usize,
}

impl Active {
    pub fn of(order: Order) -> Active {
        let mut idx = [0; 7];
        let mut n = 0;
        let mut push = |k: usize| {
            idx[n] = k;
            n += 1;
        };
        (0..order.radial as usize).for_each(&mut push);
        if order.tangential {
            push(3);
            push(4);
        }
        if order.centre {
            push(5);
            push(6);
        }
        Active { idx, n }
    }

    pub fn list(&self) -> &[usize] {
        &self.idx[..self.n]
    }
}

const fn order(radial: u8, tangential: bool, centre: bool) -> Order {
    Order {
        radial,
        tangential,
        centre,
    }
}

/// The candidates of the criterion: every radial order 0 to 3, with or without the tangential
/// terms, with or without the centre — sixteen, by number of parameters (the criterion keeps the
/// first of equal scores).
pub(crate) const CANDIDATES: [Order; 16] = [
    order(0, false, false),
    order(1, false, false),
    order(2, false, false),
    order(0, true, false),
    order(0, false, true),
    order(3, false, false),
    order(1, true, false),
    order(1, false, true),
    order(2, true, false),
    order(2, false, true),
    order(0, true, true),
    order(3, true, false),
    order(3, false, true),
    order(1, true, true),
    order(2, true, true),
    order(3, true, true),
];

/// The models the rejection of the false matches is made with, nested: the richest admissible is
/// taken (the README, « The false matches »).
pub(crate) const REJECTION: [Order; 7] = [
    order(0, false, false),
    order(1, false, false),
    order(2, false, false),
    order(1, true, false),
    order(2, true, false),
    order(3, true, false),
    order(3, true, true),
];

/// A model of `k` parameters needs at least `10·k` stars (inliers, all pointings together).
pub(crate) const STARS_PER_PARAMETER: usize = 10;

/// The prediction of one direction: the observed position (px) and its derivatives in the local
/// parameters `[δx, δy, δz, f, active parameters of the model…]`.
pub(crate) struct Prediction {
    pub pos: [f64; 2],
    pub cols: [[f64; 2]; 11],
}

impl Problem {
    pub fn pointings(&self) -> usize {
        self.groups.len()
    }

    pub fn parameters(&self, act: &Active) -> usize {
        3 * self.pointings() + 1 + act.n
    }

    /// The global index of the local parameter `k` of the pointing `g`.
    fn global(&self, g: usize, k: usize) -> usize {
        match k {
            0..=2 => 3 * g + k,
            3 => 3 * self.pointings(),
            _ => 3 * self.pointings() + 1 + (k - 4),
        }
    }

    /// `None` for a direction behind the camera (it has no image).
    pub fn predict(&self, st: &State, g: usize, v: &[f64; 3], act: &Active) -> Option<Prediction> {
        let q = mat_vec(&st.rot[g], v);
        if q[2] <= 0.0 || q[2].is_nan() {
            return None;
        }
        let iz = 1.0 / q[2];
        let u = [q[0] * iz, q[1] * iz];
        let c5 = [st.coef[0], st.coef[1], st.coef[2], st.coef[3], st.coef[4]];
        let e = eval(&c5, self.rho, [st.f * u[0], st.f * u[1]]);
        let pos = [
            self.centre[0] + st.coef[5] + e.d[0],
            self.centre[1] + st.coef[6] + e.d[1],
        ];
        // ∂q/∂δ = −[q]×; ∂s/∂q = f·[[1/q_z, 0, −u_x/q_z], [0, 1/q_z, −u_y/q_z]].
        let m = [[0.0, q[2], -q[1]], [-q[2], 0.0, q[0]], [q[1], -q[0], 0.0]];
        let dsdq = [
            [st.f * iz, 0.0, -st.f * u[0] * iz],
            [0.0, st.f * iz, -st.f * u[1] * iz],
        ];
        let jd = |w: [f64; 2]| {
            [
                e.j[0][0] * w[0] + e.j[0][1] * w[1],
                e.j[1][0] * w[0] + e.j[1][1] * w[1],
            ]
        };
        let mut cols = [[0.0; 2]; 11];
        for (k, col) in cols.iter_mut().enumerate().take(3) {
            let ds = [
                dsdq[0][0] * m[0][k] + dsdq[0][1] * m[1][k] + dsdq[0][2] * m[2][k],
                dsdq[1][0] * m[0][k] + dsdq[1][1] * m[1][k] + dsdq[1][2] * m[2][k],
            ];
            *col = jd(ds);
        }
        cols[3] = jd(u);
        for (i, &c) in act.list().iter().enumerate() {
            cols[4 + i] = match c {
                5 => [1.0, 0.0],
                6 => [0.0, 1.0],
                _ => e.dp[c],
            };
        }
        Some(Prediction { pos, cols })
    }

    /// The whitened residual of a pair, `L⁻¹·(o − prediction)`, and the whitened derivatives of the
    /// prediction.
    fn whitened(
        &self,
        st: &State,
        g: usize,
        p: &PairData,
        act: &Active,
    ) -> Option<([f64; 2], [[f64; 2]; 11])> {
        let pr = self.predict(st, g, &p.v, act)?;
        let w = |r: [f64; 2]| {
            let e0 = r[0] / p.l[0];
            [e0, (r[1] - p.l[1] * e0) / p.l[2]]
        };
        let e = w([p.o[0] - pr.pos[0], p.o[1] - pr.pos[1]]);
        let mut cols = pr.cols;
        for c in cols.iter_mut().take(4 + act.n) {
            *c = w(*c);
        }
        Some((e, cols))
    }

    /// The squared Mahalanobis distance of every pair (flat, pointing by pointing); infinite for
    /// a direction behind the camera.
    pub fn distances(&self, st: &State, act: &Active) -> Vec<f64> {
        let mut d = Vec::new();
        for (g, group) in self.groups.iter().enumerate() {
            for p in group {
                d.push(match self.whitened(st, g, p, act) {
                    Some((e, _)) => e[0] * e[0] + e[1] * e[1],
                    None => f64::INFINITY,
                });
            }
        }
        d
    }

    /// `Σ w·|e|²` over the pairs of non-zero weight; `None` when one of them has no image or the
    /// sum is not finite.
    fn cost(&self, st: &State, act: &Active, w: &[f64]) -> Option<f64> {
        let mut c = 0.0;
        let mut i = 0;
        for (g, group) in self.groups.iter().enumerate() {
            for p in group {
                if w[i] > 0.0 {
                    let (e, _) = self.whitened(st, g, p, act)?;
                    c += w[i] * (e[0] * e[0] + e[1] * e[1]);
                }
                i += 1;
            }
        }
        if c.is_finite() { Some(c) } else { None }
    }

    /// The normal equations `a = Σ w·J̃ᵀJ̃`, `b = Σ w·J̃ᵀẽ` at `st`, and the cost.
    pub fn normal(
        &self,
        st: &State,
        act: &Active,
        w: &[f64],
        a: &mut [f64],
        b: &mut [f64],
    ) -> Option<f64> {
        let np = self.parameters(act);
        a.iter_mut().for_each(|x| *x = 0.0);
        b.iter_mut().for_each(|x| *x = 0.0);
        let mut c = 0.0;
        let mut i = 0;
        let m = 4 + act.n;
        for (g, group) in self.groups.iter().enumerate() {
            for p in group {
                if w[i] > 0.0 {
                    let (e, cols) = self.whitened(st, g, p, act)?;
                    c += w[i] * (e[0] * e[0] + e[1] * e[1]);
                    for k in 0..m {
                        let gk = self.global(g, k);
                        b[gk] += w[i] * (cols[k][0] * e[0] + cols[k][1] * e[1]);
                        for l in 0..m {
                            let gl = self.global(g, l);
                            a[gk * np + gl] +=
                                w[i] * (cols[k][0] * cols[l][0] + cols[k][1] * cols[l][1]);
                        }
                    }
                }
                i += 1;
            }
        }
        if c.is_finite() && a.iter().all(|x| x.is_finite()) {
            Some(c)
        } else {
            None
        }
    }

    /// `st` moved by the step `delta`; `None` when the focal length would not stay positive.
    fn step(&self, st: &State, act: &Active, delta: &[f64]) -> Option<State> {
        let mut next = st.clone();
        for (g, r) in next.rot.iter_mut().enumerate() {
            *r = mat_mul(
                &rotation_exp(&[delta[3 * g], delta[3 * g + 1], delta[3 * g + 2]]),
                r,
            );
        }
        let base = 3 * self.pointings();
        next.f += delta[base];
        if !(next.f > 0.0 && next.f.is_finite()) {
            return None;
        }
        for (i, &c) in act.list().iter().enumerate() {
            next.coef[c] += delta[base + 1 + i];
        }
        Some(next)
    }

    /// Levenberg-Marquardt (Marquardt's scaling by the diagonal) on the weighted cost, from `st`.
    /// Stops when an accepted step gains less than 10⁻¹⁰ of the cost, or when no step gains at all;
    /// returns the cost at `st`, infinite when it cannot be evaluated.
    pub fn lm(&self, st: &mut State, act: &Active, w: &[f64]) -> f64 {
        let np = self.parameters(act);
        let mut a = vec![0.0; np * np];
        let mut b = vec![0.0; np];
        let Some(mut cost) = self.normal(st, act, w, &mut a, &mut b) else {
            return f64::INFINITY;
        };
        let mut lambda = 1e-3;
        let mut m = vec![0.0; np * np];
        for _ in 0..LM_ITERATIONS {
            let mut accepted = None;
            while lambda <= 1e16 {
                m.copy_from_slice(&a);
                for i in 0..np {
                    m[i * np + i] += lambda * a[i * np + i];
                }
                if cholesky(&mut m, np) {
                    let mut delta = b.clone();
                    cholesky_solve(&m, np, &mut delta);
                    let trial = self.step(st, act, &delta);
                    let c = trial.as_ref().and_then(|t| self.cost(t, act, w));
                    if let (Some(trial), Some(c)) = (trial, c)
                        && c < cost
                    {
                        accepted = Some((trial, c));
                        lambda = (lambda / 10.0).max(1e-12);
                        break;
                    }
                }
                lambda *= 10.0;
            }
            let Some((trial, c)) = accepted else {
                return cost;
            };
            let gain = cost - c;
            *st = trial;
            match self.normal(st, act, w, &mut a, &mut b) {
                Some(c) => cost = c,
                None => return f64::INFINITY,
            }
            if gain <= 1e-10 * cost {
                break;
            }
        }
        cost
    }
}

/// The median of `x` (a copy sorted by `total_cmp`), `x` not empty.
fn median(x: &[f64]) -> f64 {
    let mut s = x.to_vec();
    s.sort_by(f64::total_cmp);
    let n = s.len();
    if n % 2 == 1 {
        s[n / 2]
    } else {
        0.5 * (s[n / 2 - 1] + s[n / 2])
    }
}

/// The robust scale of the residuals at `st`: the median Mahalanobis distance over the median of a
/// unit Rayleigh, never below 1 (the covariances as given). Above 1 when the bulk of the pairs is
/// not explained to its covariances — the model too poor for them, or the covariances too small.
fn scale(problem: &Problem, st: &State, act: &Active) -> (Vec<f64>, f64) {
    let d2 = problem.distances(st, act);
    let d: Vec<f64> = d2.iter().map(|x| x.sqrt()).collect();
    (d2, (median(&d) / RAYLEIGH_MEDIAN).max(1.0))
}

/// The robust fit of the model `act` from `st`: reweighting under a Cauchy loss whose scale is the
/// robust scale of the residuals, then the gate `d² ≤ GATE·scale²`, refitted until the inliers are
/// stable. Returns the inliers (flat).
pub(crate) fn robust(problem: &Problem, st: &mut State, act: &Active) -> Vec<bool> {
    let n: usize = problem.groups.iter().map(Vec::len).sum();
    let mut w = vec![1.0; n];
    for _ in 0..REWEIGHTINGS {
        problem.lm(st, act, &w);
        let (d2, s) = scale(problem, st, act);
        let mut change: f64 = 0.0;
        for (wi, d2i) in w.iter_mut().zip(&d2) {
            let z2 = d2i / (CAUCHY * s * CAUCHY * s);
            let next = if z2.is_finite() {
                1.0 / (1.0 + z2)
            } else {
                0.0
            };
            change = change.max((next - *wi).abs());
            *wi = next;
        }
        if change < 1e-6 {
            break;
        }
    }
    let gate = |st: &State| -> Vec<bool> {
        let (d2, s) = scale(problem, st, act);
        d2.iter().map(|x| *x <= GATE * s * s).collect()
    };
    let mut inliers = gate(st);
    for _ in 0..REJECTIONS {
        let w: Vec<f64> = inliers.iter().map(|&k| if k { 1.0 } else { 0.0 }).collect();
        problem.lm(st, act, &w);
        let next = gate(st);
        if next == inliers {
            break;
        }
        inliers = next;
    }
    inliers
}
