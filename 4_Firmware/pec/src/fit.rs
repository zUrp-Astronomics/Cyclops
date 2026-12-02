// SOURCE: cyclops — 4_Firmware/pec/src/fit.rs, the model of the residual and its least squares
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! The model of the residual — a quadratic trend in φ plus lines — its weighted least-squares fit
//! (Levenberg-Marquardt on every parameter, the lines' wavenumbers included), its covariance, and
//! the exact gain in χ² of a trial line added to it.
//!
//! Everything here works on [`Data`], the samples as `lib.rs` prepared them: φ shifted, the
//! residual scaled to order 1, the weights normalised. The conversions back to the caller's units
//! are `lib.rs`'s.

/// The parameters of the trend: a polynomial of degree 2 in φ, on the Legendre basis.
pub(crate) const TREND: usize = 3;

/// The parameters of a line: the coefficients of its cosine and its sine, and its wavenumber.
pub(crate) const LINE: usize = 3;

/// Levenberg-Marquardt's bounds: its iterations, and the damping attempts of one iteration.
const MAX_ITERATIONS: usize = 100;
const MAX_DAMPINGS: usize = 40;

/// The samples, prepared (`lib.rs`), one entry per sample in every vector.
pub(crate) struct Data {
    /// φ − φ_min, rad: the scan's abscissa, in [0, span].
    pub(crate) u: Vec<f64>,
    /// φ − φ_ref, rad, φ_ref the weighted mean of φ: the lines' abscissa, where a line's phase and
    /// its wavenumber are uncorrelated.
    pub(crate) v: Vec<f64>,
    /// The trend's abscissa, φ mapped onto [−1, 1].
    pub(crate) s: Vec<f64>,
    /// The residual, divided by the largest |y|.
    pub(crate) y: Vec<f64>,
    /// The weights, (σ_min/σ)², in (0, 1].
    pub(crate) w: Vec<f64>,
}

impl Data {
    pub(crate) fn len(&self) -> usize {
        self.y.len()
    }
}

/// A line of the model: `a·cos(k·v) + b·sin(k·v)`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Wave {
    pub(crate) a: f64,
    pub(crate) b: f64,
    /// Cycles per motor turn (rad of phase per rad of φ).
    pub(crate) k: f64,
    /// Stands for a pair closer than the resolution that the fit could not hold apart, its
    /// weaker line removed (`lib.rs`, `finish`); the fit ignores it.
    pub(crate) split: bool,
}

impl Wave {
    pub(crate) fn amplitude(&self) -> f64 {
        self.a.hypot(self.b)
    }
}

/// The trend's coefficients and the lines.
#[derive(Clone, Debug)]
pub(crate) struct Model {
    pub(crate) trend: [f64; TREND],
    pub(crate) waves: Vec<Wave>,
}

impl Model {
    pub(crate) fn params(&self) -> usize {
        TREND + LINE * self.waves.len()
    }

    fn value(&self, s: f64, v: f64) -> f64 {
        let t = trend_basis(s);
        let mut f = self.trend[0] * t[0] + self.trend[1] * t[1] + self.trend[2] * t[2];
        for w in &self.waves {
            let (sn, cs) = (w.k * v).sin_cos();
            f += w.a * cs + w.b * sn;
        }
        f
    }

    /// The model's value and its derivatives with respect to every parameter, in the order
    /// trend, then (a, b, k) per line.
    fn row(&self, s: f64, v: f64, out: &mut [f64]) -> f64 {
        let t = trend_basis(s);
        out[..TREND].copy_from_slice(&t);
        let mut f = self.trend[0] * t[0] + self.trend[1] * t[1] + self.trend[2] * t[2];
        for (w, d) in self
            .waves
            .iter()
            .zip(out[TREND..].as_chunks_mut::<LINE>().0)
        {
            let (sn, cs) = (w.k * v).sin_cos();
            d[0] = cs;
            d[1] = sn;
            d[2] = v * (w.b * cs - w.a * sn);
            f += w.a * cs + w.b * sn;
        }
        f
    }

    fn stepped(&self, delta: &[f64]) -> Model {
        let mut m = self.clone();
        for (t, d) in m.trend.iter_mut().zip(delta) {
            *t += d;
        }
        for (w, d) in m.waves.iter_mut().zip(delta[TREND..].as_chunks::<LINE>().0) {
            w.a += d[0];
            w.b += d[1];
            w.k += d[2];
        }
        m
    }

    fn within(&self, k_range: (f64, f64)) -> bool {
        self.waves
            .iter()
            .all(|w| w.k >= k_range.0 && w.k <= k_range.1)
    }
}

/// The Legendre polynomials P0, P1, P2 at `s` ∈ [−1, 1]: the trend's basis, well conditioned.
pub(crate) fn trend_basis(s: f64) -> [f64; TREND] {
    [1.0, s, 1.5 * s * s - 0.5]
}

/// The weighted residual `y − model` into `out`, and χ².
pub(crate) fn residual(data: &Data, model: &Model, out: &mut [f64]) -> f64 {
    let mut chi2 = 0.0;
    for (i, r) in out.iter_mut().enumerate() {
        *r = data.y[i] - model.value(data.s[i], data.v[i]);
        chi2 += data.w[i] * *r * *r;
    }
    chi2
}

fn chi2(data: &Data, model: &Model) -> f64 {
    let mut chi2 = 0.0;
    for i in 0..data.len() {
        let r = data.y[i] - model.value(data.s[i], data.v[i]);
        chi2 += data.w[i] * r * r;
    }
    chi2
}

/// The normal equations at `model`: `a` = JᵀWJ (p×p, row-major), `g` = JᵀW·r; returns χ².
fn normal(data: &Data, model: &Model, a: &mut [f64], g: &mut [f64], row: &mut [f64]) -> f64 {
    let p = g.len();
    a.fill(0.0);
    g.fill(0.0);
    let mut chi2 = 0.0;
    for i in 0..data.len() {
        let w = data.w[i];
        let r = data.y[i] - model.row(data.s[i], data.v[i], row);
        chi2 += w * r * r;
        for j in 0..p {
            let wj = w * row[j];
            g[j] += wj * r;
            for (q, rq) in row.iter().enumerate().skip(j) {
                a[j * p + q] += wj * rq;
            }
        }
    }
    for j in 0..p {
        for q in 0..j {
            a[j * p + q] = a[q * p + j];
        }
    }
    chi2
}

/// Cholesky in place: `a` (n×n, symmetric positive definite, row-major) becomes L, lower. False if
/// a pivot falls under 1e-13 of its diagonal entry, which a matrix singular to the precision of
/// its sums does: the caller treats it, it never divides by it.
pub(crate) fn cholesky(a: &mut [f64], n: usize) -> bool {
    for j in 0..n {
        let diag = a[j * n + j];
        let mut d = diag;
        for k in 0..j {
            d -= a[j * n + k] * a[j * n + k];
        }
        if !d.is_finite() || d <= 1e-13 * diag {
            return false;
        }
        let d = d.sqrt();
        a[j * n + j] = d;
        for i in j + 1..n {
            let mut s = a[i * n + j];
            for k in 0..j {
                s -= a[i * n + k] * a[j * n + k];
            }
            a[i * n + j] = s / d;
        }
    }
    true
}

/// Solves `L·Lᵀ·x = b` in place, L from [`cholesky`].
pub(crate) fn solve(l: &[f64], n: usize, b: &mut [f64]) {
    for i in 0..n {
        let mut s = b[i];
        for k in 0..i {
            s -= l[i * n + k] * b[k];
        }
        b[i] = s / l[i * n + i];
    }
    for i in (0..n).rev() {
        let mut s = b[i];
        for k in i + 1..n {
            s -= l[k * n + i] * b[k];
        }
        b[i] = s / l[i * n + i];
    }
}

/// The inverse of `L·Lᵀ`, n×n row-major.
pub(crate) fn inverse(l: &[f64], n: usize) -> Vec<f64> {
    let mut inv = vec![0.0; n * n];
    let mut col = vec![0.0; n];
    for j in 0..n {
        col.fill(0.0);
        col[j] = 1.0;
        solve(l, n, &mut col);
        for (i, c) in col.iter().enumerate() {
            inv[i * n + j] = *c;
        }
    }
    inv
}

/// Fits every parameter of `model` by Levenberg-Marquardt, the lines' wavenumbers kept inside
/// `k_range`; returns χ². Bounded: at most [`MAX_ITERATIONS`] iterations of at most
/// [`MAX_DAMPINGS`] attempts; it stops when an iteration gains less than 1e-13 of χ², or when no
/// damping lowers χ² (the minimum, to the precision of the sums).
pub(crate) fn refine(data: &Data, model: &mut Model, k_range: (f64, f64)) -> f64 {
    let p = model.params();
    let (mut a, mut g, mut row) = (vec![0.0; p * p], vec![0.0; p], vec![0.0; p]);
    let (mut m, mut delta) = (vec![0.0; p * p], vec![0.0; p]);
    let mut chi2 = normal(data, model, &mut a, &mut g, &mut row);
    let mut lambda = 1e-6;
    for _ in 0..MAX_ITERATIONS {
        let max_diag = (0..p).map(|j| a[j * p + j]).fold(0.0, f64::max);
        let mut accepted = None;
        for _ in 0..MAX_DAMPINGS {
            m.copy_from_slice(&a);
            for j in 0..p {
                m[j * p + j] += lambda * (a[j * p + j] + 1e-12 * max_diag);
            }
            if cholesky(&mut m, p) {
                delta.copy_from_slice(&g);
                solve(&m, p, &mut delta);
                let trial = model.stepped(&delta);
                if trial.within(k_range) {
                    let c = chi2_of_trial(data, &trial);
                    if c <= chi2 {
                        accepted = Some((trial, c));
                        break;
                    }
                }
            }
            lambda *= 10.0;
        }
        let Some((trial, c)) = accepted else { break };
        let gain = chi2 - c;
        *model = trial;
        lambda = (lambda / 10.0).max(1e-15);
        chi2 = normal(data, model, &mut a, &mut g, &mut row);
        if gain <= 1e-13 * chi2 {
            break;
        }
    }
    chi2
}

fn chi2_of_trial(data: &Data, model: &Model) -> f64 {
    let c = chi2(data, model);
    if c.is_finite() { c } else { f64::INFINITY }
}

/// The inverse of JᵀWJ at `model` (row-major, unscaled: multiply by the residual's variance
/// factor for the covariance) and χ²; None if JᵀWJ is singular to the precision of its sums.
pub(crate) fn covariance(data: &Data, model: &Model) -> Option<(Vec<f64>, f64)> {
    let p = model.params();
    let (mut a, mut g, mut row) = (vec![0.0; p * p], vec![0.0; p], vec![0.0; p]);
    let chi2 = normal(data, model, &mut a, &mut g, &mut row);
    if !cholesky(&mut a, p) {
        return None;
    }
    Some((inverse(&a, p), chi2))
}

/// A trial line: the gain in χ² of adding `a·cos(k·v) + b·sin(k·v)` to the model, the model's
/// other linear coefficients refitted.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Trial {
    pub(crate) k: f64,
    pub(crate) gain: f64,
    pub(crate) a: f64,
    pub(crate) b: f64,
}

/// The linear basis of the current model, its wavenumbers fixed (trend, then cos and sin of each
/// line), and what the exact gain of a trial line needs from it.
pub(crate) struct Basis {
    p: usize,
    /// One row per sample, `p` columns.
    rows: Vec<f64>,
    /// Cholesky of BᵀWB.
    chol: Vec<f64>,
    xb_c: Vec<f64>,
    xb_s: Vec<f64>,
    zc: Vec<f64>,
    zs: Vec<f64>,
}

impl Basis {
    /// None if BᵀWB is singular to the precision of its sums.
    pub(crate) fn new(data: &Data, model: &Model) -> Option<Basis> {
        let p = TREND + 2 * model.waves.len();
        let n = data.len();
        let mut rows = vec![0.0; n * p];
        let mut chol = vec![0.0; p * p];
        for (i, row) in rows.chunks_exact_mut(p).enumerate() {
            row[..TREND].copy_from_slice(&trend_basis(data.s[i]));
            for (w, d) in model.waves.iter().zip(row[TREND..].as_chunks_mut::<2>().0) {
                let (sn, cs) = (w.k * data.v[i]).sin_cos();
                d[0] = cs;
                d[1] = sn;
            }
            let wi = data.w[i];
            for j in 0..p {
                let wj = wi * row[j];
                for (q, rq) in row.iter().enumerate().skip(j) {
                    chol[j * p + q] += wj * rq;
                }
            }
        }
        for j in 0..p {
            for q in 0..j {
                chol[j * p + q] = chol[q * p + j];
            }
        }
        if !cholesky(&mut chol, p) {
            return None;
        }
        Some(Basis {
            p,
            rows,
            chol,
            xb_c: vec![0.0; p],
            xb_s: vec![0.0; p],
            zc: vec![0.0; p],
            zs: vec![0.0; p],
        })
    }

    /// The exact gain of a trial line at `k`, given the residual `r` of the model's fit (which is
    /// orthogonal to the basis, so that only the trial's own vectors are projected). None where the
    /// trial is collinear with the basis to the precision of the sums.
    pub(crate) fn trial(&mut self, data: &Data, r: &[f64], k: f64) -> Option<Trial> {
        let p = self.p;
        let (mut cc, mut ss, mut cs, mut cr, mut sr) = (0.0, 0.0, 0.0, 0.0, 0.0);
        self.xb_c.fill(0.0);
        self.xb_s.fill(0.0);
        for (i, row) in self.rows.chunks_exact(p).enumerate() {
            let w = data.w[i];
            let (sn, cn) = (k * data.v[i]).sin_cos();
            let (wc, ws) = (w * cn, w * sn);
            cc += wc * cn;
            ss += ws * sn;
            cs += wc * sn;
            cr += wc * r[i];
            sr += ws * r[i];
            for ((bc, bs), b) in self.xb_c.iter_mut().zip(self.xb_s.iter_mut()).zip(row) {
                *bc += wc * b;
                *bs += ws * b;
            }
        }
        self.zc.copy_from_slice(&self.xb_c);
        self.zs.copy_from_slice(&self.xb_s);
        solve(&self.chol, p, &mut self.zc);
        solve(&self.chol, p, &mut self.zs);
        let dot = |x: &[f64], z: &[f64]| x.iter().zip(z).map(|(a, b)| a * b).sum::<f64>();
        let (dot_cc, dot_ss, dot_cs) = (
            dot(&self.xb_c, &self.zc),
            dot(&self.xb_s, &self.zs),
            dot(&self.xb_c, &self.zs),
        );
        let (pc, ps, pcs) = (cc - dot_cc, ss - dot_ss, cs - dot_cs);
        let det = pc * ps - pcs * pcs;
        if !det.is_finite() || det <= 1e-12 * cc * ss {
            return None;
        }
        let a = (ps * cr - pcs * sr) / det;
        let b = (pc * sr - pcs * cr) / det;
        Some(Trial {
            k,
            gain: (a * cr + b * sr).max(0.0),
            a,
            b,
        })
    }
}
