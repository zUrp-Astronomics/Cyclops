// SOURCE: cyclops — 4_Firmware/actuator/src/fit.rs, the fit of the model and what it can say
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! The identification itself: the inputs checked, the structure of the excitation read, a start
//! found by a grid on a relaxed model that is linear once the delays and time constants are fixed,
//! Levenberg-Marquardt on the exact model within the domain, then what the Fisher information says
//! is and is not identifiable, decided by the tests of detection at the caller's levels, and the
//! test of the response to the steps. `README.md`, « The method », says why.
//!
//! The internal unknowns, 18 at most, laid out as: p₀ (0, 1) the position at t₀, a nuisance;
//! d (2, 3); M row by row (4..8); L by column (8, 9); κ by column then direction (10..14); ln τ
//! likewise (14..18). The public slot of a parameter ([`Param::ALL`]) is its index less 2.

use crate::linalg::{self, Mat, N, Vect};
use crate::model::{March, Step};
use crate::residual::{self, Residual};
use crate::tail;
use crate::{
    Axis, Command, Domain, Error, Estimate, Fit, Identification, Levels, Measurement, Reason,
    SpringStage, SpringTest, Test,
};

const P0: usize = 0;
const DRIFT: usize = 2;
const DELAY: usize = 8;

fn gain(r: usize, j: usize) -> usize {
    4 + 2 * r + j
}
fn kappa(j: usize, s: usize) -> usize {
    10 + 2 * j + s
}
fn lntau(j: usize, s: usize) -> usize {
    14 + 2 * j + s
}
/// The relaxed model's spring coefficient c = M[r][j]·κ_js, in the place of L, κ, ln τ.
fn coef(r: usize, j: usize, s: usize) -> usize {
    8 + 4 * r + 2 * j + s
}

/// The floor of the measurements accepted: five per lag of the test of whiteness, which #312
/// removed; kept, so that what is accepted did not change with it.
pub(crate) const MIN_MEASUREMENTS: usize = 100;
const T_MAX: f64 = 1e9;
const U_MAX: f64 = 1.0;
const P_MAX: f64 = 10.0;
const VAR_MAX: f64 = 1.0;
const PIVOT_SQ_MIN: f64 = 1e-24;
const DOMAIN_MAX: f64 = 1e6;

/// Points of the grid per nonlinear unknown, and sweeps of the coordinate search.
const GRID: usize = 9;
const SWEEPS: usize = 2;
const MAX_ITERATIONS: usize = 200;
/// An accepted step that lowers χ² by less than this ends the search: χ² counts in units of the
/// noise's variance, so 10⁻⁶ moves the estimates by a thousandth of their σ. The share of χ² covers
/// the rounding of a large one.
const CONVERGED: f64 = 1e-6;
const CONVERGED_SHARE: f64 = 1e-12;
const LAMBDA_START: f64 = 1e-3;
/// A damping this large moves nothing: no step lowers χ² any more.
const LAMBDA_MAX: f64 = 1e16;
/// Information below this share of its own, after the parameters before it, is none.
const MIN_PIVOT: f64 = 1e-10;
/// How close to an edge of the domain, as a share of it, is at the edge.
const EDGE: f64 = 1e-9;

pub(crate) fn validate(
    commands: &[Command],
    measurements: &[Measurement],
    domain: &Domain,
    levels: &Levels,
) -> Result<(), Error> {
    if commands.is_empty() {
        return Err(Error::NoCommand);
    }
    let finite_in = |v: f64, max: f64| v.is_finite() && v > 0.0 && v <= max;
    if !(domain.delay_max.is_finite()
        && finite_in(domain.delay_max, DOMAIN_MAX)
        && finite_in(domain.tau_min, DOMAIN_MAX)
        && finite_in(domain.tau_max, DOMAIN_MAX)
        && domain.tau_min < domain.tau_max)
    {
        return Err(Error::InvalidDomain);
    }
    if !(levels.column > 0.0 && levels.column < 1.0 && levels.spring > 0.0 && levels.spring < 1.0) {
        return Err(Error::InvalidLevels);
    }
    for (index, c) in commands.iter().enumerate() {
        if !(c.t.is_finite() && c.u.iter().all(|v| v.is_finite())) {
            return Err(Error::CommandNotFinite { index });
        }
        if c.t.abs() > T_MAX || c.u.iter().any(|v| v.abs() > U_MAX) {
            return Err(Error::CommandOutOfRange { index });
        }
        if index > 0 && c.t <= commands[index - 1].t {
            return Err(Error::CommandTimeNotIncreasing { index });
        }
    }
    if measurements.len() < MIN_MEASUREMENTS {
        return Err(Error::NotEnoughMeasurements {
            have: measurements.len(),
            need: MIN_MEASUREMENTS,
        });
    }
    for (index, m) in measurements.iter().enumerate() {
        let c = &m.cov;
        if !(m.t.is_finite()
            && m.p.iter().all(|v| v.is_finite())
            && c.xi_xi.is_finite()
            && c.xi_eta.is_finite()
            && c.eta_eta.is_finite())
        {
            return Err(Error::MeasurementNotFinite { index });
        }
        // Finite from here: a comparison is never with NaN.
        if c.xi_xi <= 0.0 {
            return Err(Error::CovarianceNotPositiveDefinite { index });
        }
        let l21 = c.xi_eta / c.xi_xi.sqrt();
        let l22_sq = c.eta_eta - l21 * l21;
        if l22_sq <= 0.0 {
            return Err(Error::CovarianceNotPositiveDefinite { index });
        }
        if m.t.abs() > T_MAX
            || m.p.iter().any(|v| v.abs() > P_MAX)
            || c.xi_xi > VAR_MAX
            || c.eta_eta > VAR_MAX
            || c.xi_xi < PIVOT_SQ_MIN
            || l22_sq < PIVOT_SQ_MIN
        {
            return Err(Error::MeasurementOutOfRange { index });
        }
        if index > 0 && m.t <= measurements[index - 1].t {
            return Err(Error::MeasurementTimeNotIncreasing { index });
        }
    }
    if measurements[0].t < commands[0].t {
        return Err(Error::MeasurementBeforeFirstCommand);
    }
    let first = measurements[0].t;
    for (index, pair) in commands.windows(2).enumerate() {
        if pair[1].t >= first {
            break;
        }
        if pair[1].u != pair[0].u {
            return Err(Error::CommandChangeBeforeFirstMeasurement { index: index + 1 });
        }
    }
    Ok(())
}

/// A measurement, its time from t₀, its position from the first measurement's, and the factor of
/// its covariance, R = C Cᵀ, C = [[l11, 0], [l21, l22]].
struct Meas {
    t: f64,
    y: [f64; 2],
    l11: f64,
    l21: f64,
    l22: f64,
}

impl Meas {
    /// C⁻¹ v.
    fn whiten(&self, v: [f64; 2]) -> [f64; 2] {
        let a = v[0] / self.l11;
        [a, (v[1] - self.l21 * a) / self.l22]
    }
}

struct Data {
    steps: [Vec<Step>; 2],
    u0: [f64; 2],
    meas: Vec<Meas>,
}

/// χ², the Fisher information and the gradient (Jᵀ R⁻¹ r) over a list of unknowns.
struct Acc {
    cost: f64,
    f: Mat,
    g: Vect,
}

impl Acc {
    fn new() -> Self {
        Acc {
            cost: 0.0,
            f: [[0.0; N]; N],
            g: [0.0; N],
        }
    }

    /// Adds one measurement: `j[a][k]`, ∂ of component a of the model by unknown k, and the
    /// residual, both raw; they are whitened here over `idx`.
    fn add(&mut self, m: &Meas, idx: &[usize], j: &[[f64; N]; 2], r: [f64; 2]) {
        let rw = m.whiten(r);
        let mut jw = [[0.0; N]; 2];
        for &k in idx {
            let w = m.whiten([j[0][k], j[1][k]]);
            jw[0][k] = w[0];
            jw[1][k] = w[1];
        }
        for a in 0..2 {
            self.cost += rw[a] * rw[a];
            for &p in idx {
                let jp = jw[a][p];
                if jp == 0.0 {
                    continue;
                }
                self.g[p] += jp * rw[a];
                for &q in idx {
                    self.f[p][q] += jp * jw[a][q];
                }
            }
        }
    }
}

/// The exact model at `theta`, over the unknowns `idx`; `sink` receives each measurement's raw
/// residual.
fn evaluate(
    data: &Data,
    theta: &Vect,
    idx: &[usize],
    mut sink: impl FnMut(&Meas, [f64; 2]),
) -> Acc {
    let column = |j: usize| {
        March::new(
            &data.steps[j],
            data.u0[j],
            theta[DELAY + j],
            [theta[kappa(j, 0)], theta[kappa(j, 1)]],
            [theta[lntau(j, 0)].exp(), theta[lntau(j, 1)].exp()],
        )
    };
    let mut march = [column(0), column(1)];
    let mut acc = Acc::new();
    for m in &data.meas {
        let cv = [march[0].at(m.t), march[1].at(m.t)];
        let mut jac = [[0.0; N]; 2];
        let mut r = [0.0; 2];
        for row in 0..2 {
            let mut p = theta[P0 + row] + theta[DRIFT + row] * m.t;
            jac[row][P0 + row] = 1.0;
            jac[row][DRIFT + row] = m.t;
            for (j, v) in cv.iter().enumerate() {
                let g = theta[gain(row, j)];
                p += g * v.w;
                jac[row][gain(row, j)] = v.w;
                jac[row][DELAY + j] = g * v.dw_dl;
                for s in 0..2 {
                    jac[row][kappa(j, s)] = g * v.dw_dkappa[s];
                    jac[row][lntau(j, s)] = g * v.dw_dlntau[s];
                }
            }
            r[row] = m.y[row] - p;
        }
        acc.add(m, idx, &jac, r);
        sink(m, r);
    }
    acc
}

/// The relaxed model — p₀ + d t + Σ_j M_·j w_lin,j − Σ_js c_·js b_js, linear in (p₀, d, M, c) —
/// at the delays and time constants given, solved by weighted least squares over `idx`: its χ²
/// and its solution, or `None` when its normal equations are singular.
fn relaxed(data: &Data, delay: [f64; 2], tau: [[f64; 2]; 2], idx: &[usize]) -> Option<(f64, Vect)> {
    let column = |j: usize| March::new(&data.steps[j], data.u0[j], delay[j], [0.0; 2], tau[j]);
    let mut march = [column(0), column(1)];
    let mut acc = Acc::new();
    for m in &data.meas {
        let cv = [march[0].at(m.t), march[1].at(m.t)];
        let mut jac = [[0.0; N]; 2];
        for row in 0..2 {
            jac[row][P0 + row] = 1.0;
            jac[row][DRIFT + row] = m.t;
            for (j, v) in cv.iter().enumerate() {
                jac[row][gain(row, j)] = v.w_lin;
                for s in 0..2 {
                    jac[row][coef(row, j, s)] = -v.b[s];
                }
            }
        }
        acc.add(m, idx, &jac, m.y);
    }
    // An unknown the data say nothing of on their own (a step seen by one measurement) stays at
    // zero: the start needs a solution, not every unknown.
    let (kept, n) = linalg::informative(&acc.f, idx, MIN_PIVOT);
    let kept = &kept[..n];
    let l = linalg::cholesky(&acc.f, kept)?;
    let mut g = [0.0; N];
    for (i, &k) in kept.iter().enumerate() {
        g[i] = acc.g[k];
    }
    let x = linalg::solve(&l, n, &g);
    let mut theta = [0.0; N];
    let mut drop = 0.0;
    for (i, &k) in kept.iter().enumerate() {
        theta[k] = x[i];
        drop += g[i] * x[i];
    }
    Some((acc.cost - drop, theta))
}

fn list(mask: &[bool; N]) -> ([usize; N], usize) {
    let mut idx = [0; N];
    let mut n = 0;
    for (k, &on) in mask.iter().enumerate() {
        if on {
            idx[n] = k;
            n += 1;
        }
    }
    (idx, n)
}

fn at_edge(v: f64, lo: f64, hi: f64) -> bool {
    let e = EDGE * (hi - lo);
    v - lo <= e || hi - v <= e
}

/// Levenberg-Marquardt within the bounds `lo`, `hi`; an unknown at a bound that the gradient
/// pushes outward is held for the step. The damping follows the ratio of the fall of χ² to the
/// fall its quadratic model predicts (Nielsen's rule: Madsen, Nielsen & Tingleff, « Methods for
/// non-linear least squares problems », 2nd ed., 2004, § 3.2). Returns the iterations made.
fn levenberg_marquardt(
    data: &Data,
    theta: &mut Vect,
    free: &[bool; N],
    lo: &Vect,
    hi: &Vect,
) -> Result<usize, Error> {
    let (fidx, nf) = list(free);
    let fidx = &fidx[..nf];
    let mut acc = evaluate(data, theta, fidx, |_, _| {});
    let mut lambda = LAMBDA_START;
    let mut nu = 2.0;
    for iteration in 1..=MAX_ITERATIONS {
        let mut active = [0; N];
        let mut na = 0;
        for &k in fidx {
            let held =
                (theta[k] <= lo[k] && acc.g[k] <= 0.0) || (theta[k] >= hi[k] && acc.g[k] >= 0.0);
            if !held {
                active[na] = k;
                na += 1;
            }
        }
        let active = &active[..na];
        let mut damped = acc.f;
        for &k in active {
            let dk = if acc.f[k][k] > 0.0 { acc.f[k][k] } else { 1.0 };
            damped[k][k] += lambda * dk;
        }
        let step = linalg::cholesky(&damped, active).map(|l| {
            let mut g = [0.0; N];
            for (i, &k) in active.iter().enumerate() {
                g[i] = acc.g[k];
            }
            linalg::solve(&l, active.len(), &g)
        });
        let mut accepted = false;
        if let Some(delta) = step {
            let mut trial = *theta;
            for (i, &k) in active.iter().enumerate() {
                trial[k] = (theta[k] + delta[i]).clamp(lo[k], hi[k]);
            }
            // The fall the quadratic model predicts for the step taken: 2gᵀδ − δᵀFδ.
            let mut predicted = 0.0;
            for &p in active {
                let dp = trial[p] - theta[p];
                predicted += 2.0 * acc.g[p] * dp;
                for &q in active {
                    predicted -= dp * acc.f[p][q] * (trial[q] - theta[q]);
                }
            }
            let next = evaluate(data, &trial, fidx, |_, _| {});
            if next.cost.is_finite() && next.cost < acc.cost {
                let fall = acc.cost - next.cost;
                let rho = if predicted > 0.0 {
                    fall / predicted
                } else {
                    1.0
                };
                *theta = trial;
                acc = next;
                lambda = (lambda * (1.0 / 3.0_f64).max(1.0 - (2.0 * rho - 1.0).powi(3))).max(1e-12);
                nu = 2.0;
                accepted = true;
                if fall <= CONVERGED.max(CONVERGED_SHARE * acc.cost) {
                    return Ok(iteration);
                }
            }
        }
        if !accepted {
            lambda *= nu;
            nu *= 2.0;
            if lambda > LAMBDA_MAX {
                return Ok(iteration);
            }
        }
    }
    Err(Error::NotConverged {
        iterations: MAX_ITERATIONS,
    })
}

/// The inverse of the information over `mask` (in the full index), dropping, and marking as
/// [`Reason::NoInformation`], what carries none of its own.
fn covariance(f: &Mat, mask: &mut [bool; N], reasons: &mut [Option<Reason>; N]) -> Mat {
    loop {
        let (idx, n) = list(mask);
        let idx = &idx[..n];
        if let Some(l) = linalg::cholesky(f, idx) {
            let inv = linalg::inverse(&l, n);
            let mut full = [[0.0; N]; N];
            for (a, &p) in idx.iter().enumerate() {
                for (b, &q) in idx.iter().enumerate() {
                    full[p][q] = inv[a][b];
                }
            }
            return full;
        }
        let (kept, nk) = linalg::informative(f, idx, MIN_PIVOT);
        let kept = &kept[..nk];
        let mut dropped = false;
        for &p in idx {
            if !kept.contains(&p) {
                mask[p] = false;
                reasons[p].get_or_insert(Reason::NoInformation);
                dropped = true;
            }
        }
        if !dropped {
            // Rounding at the threshold: the last unknown, the most derived, goes.
            let p = idx[n - 1];
            mask[p] = false;
            reasons[p].get_or_insert(Reason::NoInformation);
        }
    }
}

pub(crate) fn identify(
    commands: &[Command],
    measurements: &[Measurement],
    domain: &Domain,
    levels: &Levels,
) -> Result<Identification, Error> {
    let t0 = commands[0].t;
    let t_last = measurements[measurements.len() - 1].t;
    let y0 = measurements[0].p;

    // The steps that measurements follow, by column.
    let mut steps: [Vec<Step>; 2] = [Vec::new(), Vec::new()];
    for k in 1..commands.len() {
        if commands[k].t >= t_last {
            break;
        }
        for (j, column) in steps.iter_mut().enumerate() {
            let delta = commands[k].u[j] - commands[k - 1].u[j];
            if delta != 0.0 {
                column.push(Step {
                    t: commands[k].t - t0,
                    delta,
                    dir: if delta > 0.0 { 0 } else { 1 },
                });
            }
        }
    }
    let meas: Vec<Meas> = measurements
        .iter()
        .map(|m| {
            let l11 = m.cov.xi_xi.sqrt();
            let l21 = m.cov.xi_eta / l11;
            Meas {
                t: m.t - t0,
                y: [m.p[0] - y0[0], m.p[1] - y0[1]],
                l11,
                l21,
                l22: (m.cov.eta_eta - l21 * l21).sqrt(),
            }
        })
        .collect();
    let data = Data {
        steps,
        u0: commands[0].u,
        meas,
    };

    // What the excitation's structure leaves identifiable, before any fit.
    let mut reasons: [Option<Reason>; N] = [None; N];
    let mut free = [false; N];
    let mut lin = [false; N];
    for r in 0..2 {
        free[P0 + r] = true;
        free[DRIFT + r] = true;
        lin[P0 + r] = true;
        lin[DRIFT + r] = true;
    }
    let mut dir_present = [[false; 2]; 2];
    for j in 0..2 {
        for step in &data.steps[j] {
            dir_present[j][step.dir] = true;
        }
        if data.steps[j].is_empty() {
            for k in [
                gain(0, j),
                gain(1, j),
                DELAY + j,
                kappa(j, 0),
                kappa(j, 1),
                lntau(j, 0),
                lntau(j, 1),
            ] {
                reasons[k] = Some(Reason::NoStepOnColumn);
            }
            if data.u0[j] != 0.0 {
                let column = if j == 0 { Axis::Xi } else { Axis::Eta };
                for r in 0..2 {
                    reasons[DRIFT + r] = Some(Reason::DriftConfoundedWithCommand { column });
                }
            }
            continue;
        }
        for r in 0..2 {
            free[gain(r, j)] = true;
            lin[gain(r, j)] = true;
        }
        free[DELAY + j] = true;
        for s in 0..2 {
            if dir_present[j][s] {
                free[kappa(j, s)] = true;
                free[lntau(j, s)] = true;
                for r in 0..2 {
                    lin[coef(r, j, s)] = true;
                }
            } else {
                reasons[kappa(j, s)] = Some(Reason::NoStepInDirection);
                reasons[lntau(j, s)] = Some(Reason::NoStepInDirection);
            }
        }
    }

    // The domain, and the start: a coordinate search on a grid over the delays and time
    // constants, each point the relaxed linear model solved.
    let mut lo = [f64::NEG_INFINITY; N];
    let mut hi = [f64::INFINITY; N];
    let (ln_min, ln_max) = (domain.tau_min.ln(), domain.tau_max.ln());
    for j in 0..2 {
        lo[DELAY + j] = 0.0;
        hi[DELAY + j] = domain.delay_max;
        for s in 0..2 {
            lo[lntau(j, s)] = ln_min;
            hi[lntau(j, s)] = ln_max;
        }
    }
    let (lidx, nl) = list(&lin);
    let lidx = &lidx[..nl];
    let mut delay = [0.0; 2];
    let mut lt = [[0.5 * (ln_min + ln_max); 2]; 2];
    let tau_of = |lt: &[[f64; 2]; 2]| {
        [
            [lt[0][0].exp(), lt[0][1].exp()],
            [lt[1][0].exp(), lt[1][1].exp()],
        ]
    };
    let mut nonlinear: Vec<(usize, usize)> = Vec::new(); // (column, 0 = L, 1 + s = ln τ_s)
    for j in 0..2 {
        if free[DELAY + j] {
            nonlinear.push((j, 0));
        }
        for s in 0..2 {
            if free[lntau(j, s)] {
                nonlinear.push((j, 1 + s));
            }
        }
    }
    let mut best = relaxed(&data, delay, tau_of(&lt), lidx);
    for _ in 0..SWEEPS {
        for &(j, which) in &nonlinear {
            let (a, b) = if which == 0 {
                (0.0, domain.delay_max)
            } else {
                (ln_min, ln_max)
            };
            for i in 0..GRID {
                let v = a + (b - a) * i as f64 / (GRID - 1) as f64;
                let (mut d, mut l) = (delay, lt);
                if which == 0 {
                    d[j] = v;
                } else {
                    l[j][which - 1] = v;
                }
                if let Some(trial) = relaxed(&data, d, tau_of(&l), lidx)
                    && best.as_ref().is_none_or(|b| trial.0 < b.0)
                {
                    best = Some(trial);
                    delay = d;
                    lt = l;
                }
            }
        }
    }
    let mut theta = [0.0; N];
    if let Some((_, x)) = best {
        theta[..8].copy_from_slice(&x[..8]);
        for j in 0..2 {
            let norm = x[gain(0, j)] * x[gain(0, j)] + x[gain(1, j)] * x[gain(1, j)];
            for s in 0..2 {
                if free[kappa(j, s)] && norm > 0.0 {
                    theta[kappa(j, s)] = (x[gain(0, j)] * x[coef(0, j, s)]
                        + x[gain(1, j)] * x[coef(1, j, s)])
                        / norm;
                }
            }
        }
    }
    for j in 0..2 {
        theta[DELAY + j] = delay[j];
        for s in 0..2 {
            theta[lntau(j, s)] = lt[j][s];
        }
    }

    // The exact model, first with the time constants held at the start's: a spring is detected
    // or not there, by the test of κ at τ held that the end applies again. Without a spring, τ
    // has no effect, and freeing it would only let the search crawl along κ·τ. A p that is not a
    // number (out of reach behind the guards on the information) changes nothing: it frees no τ
    // here, and holds none back at the end.
    let mut spring_tests: [[Option<SpringTest>; 2]; 2] = [[None; 2]; 2];
    let mut held = free;
    for j in 0..2 {
        for s in 0..2 {
            held[lntau(j, s)] = false;
        }
    }
    let mut iterations = levenberg_marquardt(&data, &mut theta, &held, &lo, &hi)?;
    let mut free = held;
    {
        let (hidx, nh) = list(&held);
        let acc = evaluate(&data, &theta, &hidx[..nh], |_, _| {});
        let mut cond = held;
        let mut scratch = reasons;
        let cov = covariance(&acc.f, &mut cond, &mut scratch);
        for j in 0..2 {
            for s in 0..2 {
                let kk = kappa(j, s);
                if !held[kk] {
                    continue;
                }
                if !cond[kk] {
                    // τ acts through κ only: no information on κ, none on τ.
                    reasons[lntau(j, s)] = Some(Reason::NoInformation);
                    continue;
                }
                let test = spring_test(theta[kk], cov[kk][kk], SpringStage::TauHeld);
                spring_tests[j][s] = Some(test);
                if test.p_value <= levels.spring {
                    free[lntau(j, s)] = true;
                } else {
                    reasons[lntau(j, s)] = Some(Reason::SpringNotDetected);
                }
            }
        }
    }
    iterations += levenberg_marquardt(&data, &mut theta, &free, &lo, &hi)?;
    let (fidx, nf) = list(&free);
    let fidx = &fidx[..nf];
    let mut raw: Vec<Residual> = Vec::with_capacity(data.meas.len());
    let acc = evaluate(&data, &theta, fidx, |m, r| {
        raw.push(Residual {
            t: m.t,
            r,
            cov: [m.l11 * m.l11, m.l11 * m.l21, m.l21 * m.l21 + m.l22 * m.l22],
        });
    });

    // What the information says.
    let mut keep = free;
    for j in 0..2 {
        if keep[DELAY + j] && at_edge(theta[DELAY + j], lo[DELAY + j], hi[DELAY + j]) {
            keep[DELAY + j] = false;
            reasons[DELAY + j] = Some(Reason::DelayAtDomainEdge);
        }
    }
    {
        let (order, n) = list(&keep);
        let (kept, nk) = linalg::informative(&acc.f, &order[..n], MIN_PIVOT);
        for &k in &order[..n] {
            if !kept[..nk].contains(&k) {
                keep[k] = false;
                reasons[k].get_or_insert(Reason::NoInformation);
            }
        }
    }
    let mut column_tests: [Option<Test>; 2] = [None; 2];
    for (j, column_test) in column_tests.iter_mut().enumerate() {
        let gains: Vec<usize> = [gain(0, j), gain(1, j)]
            .into_iter()
            .filter(|&k| keep[k])
            .collect();
        if data.steps[j].is_empty() {
            continue;
        }
        let dynamics = [
            DELAY + j,
            kappa(j, 0),
            kappa(j, 1),
            lntau(j, 0),
            lntau(j, 1),
        ];
        if gains.is_empty() {
            // The information on L, κ and τ goes through the gains (g·∂w/∂·): none on the gains,
            // none of its own on them, whatever a relative pivot let through.
            for k in dynamics {
                keep[k] = false;
                reasons[k].get_or_insert(Reason::NoInformation);
            }
            continue;
        }
        let mut cond = keep;
        for k in dynamics {
            cond[k] = false;
        }
        let mut scratch = reasons;
        let cov = covariance(&acc.f, &mut cond, &mut scratch);
        // The gains against zero, by their joint information: a χ² of as many degrees as gains.
        let test = match gains[..] {
            [a] if cond[a] => {
                let q = theta[a] * theta[a] / cov[a][a];
                Some(Test {
                    dof: 1,
                    q,
                    p_value: tail::chi2_upper_1(q),
                })
            }
            [a, b] if cond[a] && cond[b] => {
                let (caa, cab, cbb) = (cov[a][a], cov[a][b], cov[b][b]);
                let det = caa * cbb - cab * cab;
                let (x, y) = (theta[a], theta[b]);
                (det > 0.0).then(|| {
                    let q = (cbb * x * x - 2.0 * cab * x * y + caa * y * y) / det;
                    Test {
                        dof: 2,
                        q,
                        p_value: tail::chi2_upper_even(q, 2),
                    }
                })
            }
            _ => None,
        };
        *column_test = test;
        if !test.is_some_and(|t| t.p_value <= levels.column) {
            for k in gains.iter().copied().chain(dynamics) {
                reasons[k].get_or_insert(Reason::ColumnResponseNotDetected);
            }
            for k in dynamics {
                keep[k] = false;
            }
        }
    }
    for (j, column) in spring_tests.iter_mut().enumerate() {
        for (s, spring) in column.iter_mut().enumerate() {
            let (kk, kt) = (kappa(j, s), lntau(j, s));
            if !(keep[kk] && keep[kt]) {
                continue;
            }
            let mut cond = keep;
            cond[kt] = false;
            let mut scratch = reasons;
            let cov = covariance(&acc.f, &mut cond, &mut scratch);
            let rejected = cond[kk] && {
                let test = spring_test(theta[kk], cov[kk][kk], SpringStage::Optimum);
                *spring = Some(test);
                test.p_value > levels.spring
            };
            if rejected {
                keep[kt] = false;
                reasons[kt] = Some(Reason::SpringNotDetected);
            } else if at_edge(theta[kt], lo[kt], hi[kt]) {
                keep[kt] = false;
                keep[kk] = false;
                reasons[kt] = Some(Reason::TimeConstantAtDomainEdge);
                reasons[kk] = Some(Reason::TimeConstantAtDomainEdge);
            }
        }
    }
    let cov = covariance(&acc.f, &mut keep, &mut reasons);

    // The public tables: the internal index less 2; τ through its logarithm.
    let scale = |k: usize| if k >= 14 { theta[k].exp() } else { 1.0 };
    let value = |k: usize| if k >= 14 { theta[k].exp() } else { theta[k] };
    let mut estimates = [Estimate::NotIdentifiable(Reason::NoInformation); 16];
    let mut covariance_out = [[0.0; 16]; 16];
    for (slot, estimate) in estimates.iter_mut().enumerate() {
        let k = slot + 2;
        *estimate = match reasons[k] {
            Some(reason) => Estimate::NotIdentifiable(reason),
            // A value or a σ not finite is no measurement (an information of 10⁻³⁰⁰ passes a
            // relative pivot and inverts to ∞): never returned as one.
            None if keep[k] => {
                let (v, sigma) = (value(k), scale(k) * cov[k][k].sqrt());
                if v.is_finite() && sigma.is_finite() && sigma > 0.0 {
                    Estimate::Measured { value: v, sigma }
                } else {
                    Estimate::NotIdentifiable(Reason::NoInformation)
                }
            }
            None => Estimate::NotIdentifiable(Reason::NoInformation),
        };
        for (other, c) in covariance_out[slot].iter_mut().enumerate() {
            *c = scale(k) * scale(other + 2) * cov[k][other + 2];
        }
    }

    let n = data.meas.len();
    let dof = 2 * n - nf;
    let (q, dof_steps) = residual::step_response(&data.steps, &raw);
    Ok(Identification {
        estimates,
        covariance: covariance_out,
        column_tests,
        spring_tests,
        fit: Fit {
            measurements: n,
            chi2: acc.cost,
            dof,
            chi2_per_dof: acc.cost / dof as f64,
            step_response: Test {
                dof: dof_steps,
                q,
                p_value: tail::chi2_upper_even(q, dof_steps),
            },
            iterations,
        },
    })
}

/// The test of a spring: κ of variance `var` (τ held) against zero.
fn spring_test(kappa: f64, var: f64, stage: SpringStage) -> SpringTest {
    let z = kappa / var.sqrt();
    SpringTest {
        z,
        p_value: tail::normal_two_sided(z),
        stage,
    }
}
