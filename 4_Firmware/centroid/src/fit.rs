// SOURCE: cyclops — 4_Firmware/centroid/src/fit.rs, the fit of a pixel-integrated Gaussian
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active
// REVISED: 2026-10-21, #313: a comment, the domain renamed

//! The estimator without threshold. Every pixel `(i, j)` inside the window's frame is fitted by
//!
//! ```text
//! μ_ij = B + F·X_i·Y_j,   X_i = Φ((i + ½ − x)/σ) − Φ((i − ½ − x)/σ)   (and Y_j in y)
//! ```
//!
//! a round Gaussian of flux F and width σ **integrated exactly over the pixel** (Φ the normal
//! distribution function, from `erf`), on the background B measured on the frame. Why this model:
//! - integrated over the pixel, it has no phase bias of its own: a Gaussian star is fitted
//!   without bias at any sampling, where a model sampled at the pixel's centre is biased under
//!   ~2 px of FWHM;
//! - separable: a pixel costs a product, and the `w + h` integrals are computed once per
//!   evaluation;
//! - four parameters: on a profile it does not suppose (a Moffat), it is wrong in the wings, but
//!   symmetric, so the position stays unbiased to first order; what remains is measured
//!   (`tests/phase_bias.rs`, the README).
//!
//! **The weights**: `w = 1/V(μ)`, the noise model at the **model's** value, not the data's (the
//! data's would bias the flux low). They are recomputed at each iterate and frozen within a step:
//! the fixed point solves `Σ w·(d − μ)·∂μ/∂p = 0`, the quasi-likelihood score, of zero mean at
//! the truth whatever the weights' error.
//!
//! **The minimization**: Levenberg-Marquardt on `p = (x, y, F, s = ln σ)` (the log keeps σ > 0),
//! Marquardt's diagonal scaling; a step is accepted when it lowers the cost under the frozen
//! weights; each step is bounded to 1 px in position and to a factor e^½ in σ. It has converged
//! when the Gauss-Newton decrement `δᵀAδ` (the χ² the step gains, in units of the noise) is under
//! 10⁻¹⁰, at most 50 steps. It fails (`converged = false`) when it does not, when the position
//! leaves the window, or σ leaves `[0.05, size]` px.
//!
//! **The covariance** is `A⁻¹`, `A = Σ w·∇μ∇μᵀ` at the solution: the noise model is trusted, it is
//! not rescaled by the χ² (the brief: no error term of the model).

// The indices of the 4 × 4 normal matrix and of its triangular factor are the algorithm's:
// iterators over them would hide it.
#![allow(clippy::needless_range_loop)]

use crate::erf::erf;
use crate::{Guess, Noise, Pixels};

const MAX_STEPS: usize = 50;
const MAX_REJECTIONS: usize = 40;
const DECREMENT: f64 = 1e-10;
const SIGMA_MIN: f64 = 0.05;
const MAX_POSITION_STEP: f64 = 1.0;
const MAX_LOG_SIGMA_STEP: f64 = 0.5;
/// The first σ when no FWHM is expected: 1 px (FWHM 2.35 px), inside the required domain.
const DEFAULT_SIGMA: f64 = 1.0;

/// The working memory, for the inside of the largest window.
#[derive(Clone, Debug)]
pub(crate) struct Scratch {
    /// Φ at the pixels' edges, then per pixel: the integral, ∂/∂centre, σ·∂/∂σ; for x then y.
    edges: Vec<f64>,
    x: Axis,
    y: Axis,
    /// The weights, frozen within a step, per pixel inside.
    weights: Vec<f64>,
}

#[derive(Clone, Debug)]
struct Axis {
    value: Vec<f64>,
    centre: Vec<f64>,
    scale: Vec<f64>,
}

impl Axis {
    fn new(n: usize) -> Self {
        Axis {
            value: vec![0.0; n],
            centre: vec![0.0; n],
            scale: vec![0.0; n],
        }
    }
}

impl Scratch {
    pub(crate) fn new(width: usize, height: usize) -> Self {
        let (nx, ny) = (width - 2, height - 2);
        Scratch {
            edges: vec![0.0; nx.max(ny) + 1],
            x: Axis::new(nx),
            y: Axis::new(ny),
            weights: vec![0.0; nx * ny],
        }
    }
}

/// Where the fit starts.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Start {
    pub(crate) parameters: [f64; 4],
}

/// The result of the fit, in the window's coordinates.
pub(crate) struct Fitted {
    /// `(x, y, F, ln σ)`: px, px, ADU, ln px.
    pub(crate) parameters: [f64; 4],
    /// The covariance of `(x, y, F, ln σ)`; infinite on the diagonal when A is not invertible.
    pub(crate) covariance: [[f64; 4]; 4],
    /// `A⁻¹·Σ w·∂μ/∂p`: how the parameters move per ADU of background error.
    pub(crate) background_sensitivity: [f64; 4],
    /// `(Σ P)²/Σ P²` of the fitted pixel profile, P = X_i·Y_j: its noise-equivalent area, px.
    pub(crate) equivalent_area: f64,
    pub(crate) converged: bool,
}

/// The first parameters: the brightest pixel inside, within one pixel of the guess (rounded), and
/// its 3 × 3 barycentre of positive excess, clamped to that pixel; σ from the expected FWHM, else
/// 1 px; F such that a centred star of that σ gives the brightest pixel's excess.
pub(crate) fn start(pixels: &Pixels<'_>, background: f64, guess: &Guess) -> Start {
    let (w, h) = (pixels.width, pixels.height);
    let clamp = |c: f64, size: usize| (c.round().max(1.0) as usize).min(size - 2);
    let (gi, gj) = (clamp(guess.position[0], w), clamp(guess.position[1], h));
    let (mut bi, mut bj, mut best) = (gi, gj, f64::NEG_INFINITY);
    for j in gj.saturating_sub(1).max(1)..=(gj + 1).min(h - 2) {
        for i in gi.saturating_sub(1).max(1)..=(gi + 1).min(w - 2) {
            let e = pixels.at(i, j) - background;
            if e > best {
                (bi, bj, best) = (i, j, e);
            }
        }
    }
    let (mut sx, mut sy, mut s) = (0.0, 0.0, 0.0);
    for j in bj - 1..=bj + 1 {
        for i in bi - 1..=bi + 1 {
            let e = (pixels.at(i, j) - background).max(0.0);
            sx += e * (i as f64 - bi as f64);
            sy += e * (j as f64 - bj as f64);
            s += e;
        }
    }
    let (dx, dy) = if s > 0.0 {
        ((sx / s).clamp(-0.5, 0.5), (sy / s).clamp(-0.5, 0.5))
    } else {
        (0.0, 0.0)
    };
    let sigma = guess
        .fwhm
        .map_or(DEFAULT_SIGMA, |f| f / crate::FWHM_PER_SIGMA)
        .clamp(0.2, (w.min(h) as f64) / 2.0);
    let centre = erf(0.5 / (std::f64::consts::SQRT_2 * sigma));
    let flux = best.max(1.0) / (centre * centre);
    Start {
        parameters: [bi as f64 + dx, bj as f64 + dy, flux, sigma.ln()],
    }
}

/// The pixel integrals of one axis at centre `c` and width `sigma`, for the pixels `1..=n`; with
/// their derivatives when `derivatives`.
fn axis(c: f64, sigma: f64, n: usize, edges: &mut [f64], out: &mut Axis, derivatives: bool) {
    let k = 1.0 / (std::f64::consts::SQRT_2 * sigma);
    // Edge e of pixel i = e + 1 is at i − ½; edges[e] = erf((edge − c)/(σ√2)), e = 0..=n.
    for (e, slot) in edges[..=n].iter_mut().enumerate() {
        *slot = erf((e as f64 + 0.5 - c) * k);
    }
    for p in 0..n {
        out.value[p] = 0.5 * (edges[p + 1] - edges[p]);
    }
    if derivatives {
        let norm = 1.0 / (2.0 * std::f64::consts::PI).sqrt();
        let mut previous = {
            let t = (0.5 - c) / sigma;
            (t, norm * (-0.5 * t * t).exp())
        };
        for p in 0..n {
            let t = (p as f64 + 1.5 - c) / sigma;
            let phi = norm * (-0.5 * t * t).exp();
            let (tb, phib) = previous;
            out.centre[p] = -(phi - phib) / sigma;
            out.scale[p] = -(t * phi - tb * phib);
            previous = (t, phi);
        }
    }
}

/// `Σ w·(d − μ)²` at p, with the weights in `scratch.weights`; when `refresh`, the weights are
/// first set to `1/V(μ(p))`, and A, the gradient and the background's direction are accumulated.
struct Evaluation {
    cost: f64,
    normal: [[f64; 4]; 4],
    gradient: [f64; 4],
    background: [f64; 4],
    profile_sum: f64,
    profile_square: f64,
}

fn evaluate(
    pixels: &Pixels<'_>,
    background: f64,
    noise: &Noise,
    p: [f64; 4],
    scratch: &mut Scratch,
    refresh: bool,
) -> Evaluation {
    let (nx, ny) = (pixels.width - 2, pixels.height - 2);
    let sigma = p[3].exp();
    // The inside's pixel 1 is at index 0: its centre at window coordinate 1.
    axis(p[0], sigma, nx, &mut scratch.edges, &mut scratch.x, refresh);
    axis(p[1], sigma, ny, &mut scratch.edges, &mut scratch.y, refresh);
    let flux = p[2];
    let mut e = Evaluation {
        cost: 0.0,
        normal: [[0.0; 4]; 4],
        gradient: [0.0; 4],
        background: [0.0; 4],
        profile_sum: 0.0,
        profile_square: 0.0,
    };
    for j in 0..ny {
        let (yv, yc, ys) = (scratch.y.value[j], scratch.y.centre[j], scratch.y.scale[j]);
        for i in 0..nx {
            let xv = scratch.x.value[i];
            let profile = xv * yv;
            let mu = background + flux * profile;
            let d = pixels.at(i + 1, j + 1);
            let r = d - mu;
            let slot = j * nx + i;
            if refresh {
                scratch.weights[slot] = 1.0 / noise.variance(mu);
            }
            let w = scratch.weights[slot];
            e.cost += w * r * r;
            if refresh {
                let (xc, xs) = (scratch.x.centre[i], scratch.x.scale[i]);
                let g = [
                    flux * xc * yv,
                    flux * xv * yc,
                    profile,
                    flux * (xs * yv + xv * ys),
                ];
                for a in 0..4 {
                    let wg = w * g[a];
                    e.gradient[a] += wg * r;
                    e.background[a] += wg;
                    for b in 0..=a {
                        e.normal[a][b] += wg * g[b];
                    }
                }
                e.profile_sum += profile;
                e.profile_square += profile * profile;
            }
        }
    }
    for a in 0..4 {
        for b in 0..a {
            e.normal[b][a] = e.normal[a][b];
        }
    }
    e
}

/// Fits from `start`.
pub(crate) fn fit(
    pixels: &Pixels<'_>,
    background: f64,
    noise: &Noise,
    start: Start,
    scratch: &mut Scratch,
) -> Fitted {
    let (w, h) = (pixels.width as f64, pixels.height as f64);
    let sigma_max = w.max(h);
    let mut p = start.parameters;
    let mut lambda = 1e-3;
    let mut converged = false;
    let mut failed = false;
    let mut eval = evaluate(pixels, background, noise, p, scratch, true);
    for _ in 0..MAX_STEPS {
        let a = eval.normal;
        let mut accepted = None;
        for _ in 0..MAX_REJECTIONS {
            let mut damped = a;
            for (k, row) in damped.iter_mut().enumerate() {
                row[k] = a[k][k] * (1.0 + lambda);
            }
            let Some(mut delta) = solve(&damped, &eval.gradient) else {
                lambda *= 10.0;
                continue;
            };
            delta[0] = delta[0].clamp(-MAX_POSITION_STEP, MAX_POSITION_STEP);
            delta[1] = delta[1].clamp(-MAX_POSITION_STEP, MAX_POSITION_STEP);
            delta[3] = delta[3].clamp(-MAX_LOG_SIGMA_STEP, MAX_LOG_SIGMA_STEP);
            let trial = [
                p[0] + delta[0],
                p[1] + delta[1],
                p[2] + delta[2],
                p[3] + delta[3],
            ];
            let cost = evaluate(pixels, background, noise, trial, scratch, false).cost;
            if cost <= eval.cost && cost.is_finite() {
                accepted = Some((trial, delta));
                break;
            }
            lambda *= 10.0;
        }
        let Some((trial, delta)) = accepted else {
            // No step lowers the cost: a minimum to rounding, if the last Gauss-Newton decrement
            // says the gradient is null; a failure otherwise.
            converged = decrement(&a, &eval.gradient).is_some_and(|d| d < DECREMENT);
            failed = !converged;
            break;
        };
        let small = quadratic(&a, &delta) < DECREMENT;
        p = trial;
        lambda = (lambda * 0.1).max(1e-12);
        let sigma = p[3].exp();
        if !(-0.5..=w - 0.5).contains(&p[0])
            || !(-0.5..=h - 0.5).contains(&p[1])
            || !(SIGMA_MIN..=sigma_max).contains(&sigma)
        {
            failed = true;
            break;
        }
        eval = evaluate(pixels, background, noise, p, scratch, true);
        if small {
            converged = true;
            break;
        }
    }
    if failed {
        // The parameters where it stopped; the evaluation is refreshed there for the area.
        eval = evaluate(pixels, background, noise, p, scratch, true);
    }
    let inverse = invert(&eval.normal);
    let (covariance, sensitivity) = match inverse {
        Some(c) => {
            let mut q = [0.0; 4];
            for (a, slot) in q.iter_mut().enumerate() {
                *slot = (0..4).map(|b| c[a][b] * eval.background[b]).sum();
            }
            (c, q)
        }
        None => {
            let mut c = [[0.0; 4]; 4];
            for (k, row) in c.iter_mut().enumerate() {
                row[k] = f64::INFINITY;
            }
            (c, [0.0; 4])
        }
    };
    let area = if eval.profile_square > 0.0 {
        eval.profile_sum * eval.profile_sum / eval.profile_square
    } else {
        f64::INFINITY
    };
    Fitted {
        parameters: p,
        covariance,
        background_sensitivity: sensitivity,
        equivalent_area: area,
        converged: converged && !failed && inverse.is_some(),
    }
}

fn quadratic(a: &[[f64; 4]; 4], v: &[f64; 4]) -> f64 {
    let mut s = 0.0;
    for i in 0..4 {
        for j in 0..4 {
            s += v[i] * a[i][j] * v[j];
        }
    }
    s
}

/// `gᵀA⁻¹g`, the Gauss-Newton decrement, if A is positive definite.
fn decrement(a: &[[f64; 4]; 4], g: &[f64; 4]) -> Option<f64> {
    let x = solve(a, g)?;
    Some((0..4).map(|k| x[k] * g[k]).sum())
}

/// The Cholesky factor of a symmetric 4 × 4, if positive definite (a pivot above the rounding of
/// its computation, 16ε of the diagonal).
fn cholesky(a: &[[f64; 4]; 4]) -> Option<[[f64; 4]; 4]> {
    let mut l = [[0.0; 4]; 4];
    for i in 0..4 {
        for j in 0..=i {
            let mut s = a[i][j];
            for k in 0..j {
                s -= l[i][k] * l[j][k];
            }
            if i == j {
                if !s.is_finite() || s <= 16.0 * f64::EPSILON * a[i][i].abs() {
                    return None;
                }
                l[i][i] = s.sqrt();
            } else {
                l[i][j] = s / l[j][j];
            }
        }
    }
    Some(l)
}

fn solve(a: &[[f64; 4]; 4], b: &[f64; 4]) -> Option<[f64; 4]> {
    let l = cholesky(a)?;
    let mut y = [0.0; 4];
    for i in 0..4 {
        let mut s = b[i];
        for k in 0..i {
            s -= l[i][k] * y[k];
        }
        y[i] = s / l[i][i];
    }
    let mut x = [0.0; 4];
    for i in (0..4).rev() {
        let mut s = y[i];
        for k in i + 1..4 {
            s -= l[k][i] * x[k];
        }
        x[i] = s / l[i][i];
    }
    Some(x)
}

fn invert(a: &[[f64; 4]; 4]) -> Option<[[f64; 4]; 4]> {
    let mut inv = [[0.0; 4]; 4];
    for k in 0..4 {
        let mut e = [0.0; 4];
        e[k] = 1.0;
        let column = solve(a, &e)?;
        for i in 0..4 {
            inv[i][k] = column[i];
        }
    }
    // Symmetric to the last bit: the mean of the two triangles.
    for i in 0..4 {
        for j in 0..i {
            let m = 0.5 * (inv[i][j] + inv[j][i]);
            inv[i][j] = m;
            inv[j][i] = m;
        }
    }
    Some(inv)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The derivatives of the pixel integrals against central differences.
    #[test]
    fn axis_derivatives() {
        let n = 9;
        let mut edges = vec![0.0; n + 1];
        let (mut a, mut plus, mut minus) = (Axis::new(n), Axis::new(n), Axis::new(n));
        for &(c, sigma) in &[(4.3, 0.4), (5.0, 1.0), (3.7, 2.5)] {
            axis(c, sigma, n, &mut edges, &mut a, true);
            let h = 1e-6;
            axis(c + h, sigma, n, &mut edges, &mut plus, false);
            axis(c - h, sigma, n, &mut edges, &mut minus, false);
            for p in 0..n {
                let fd = (plus.value[p] - minus.value[p]) / (2.0 * h);
                assert!(
                    (fd - a.centre[p]).abs() < 1e-8,
                    "∂/∂c at {p}: {fd} {}",
                    a.centre[p]
                );
            }
            axis(c, sigma * h.exp(), n, &mut edges, &mut plus, false);
            axis(c, sigma * (-h).exp(), n, &mut edges, &mut minus, false);
            for p in 0..n {
                let fd = (plus.value[p] - minus.value[p]) / (2.0 * h);
                assert!(
                    (fd - a.scale[p]).abs() < 1e-8,
                    "σ∂/∂σ at {p}: {fd} {}",
                    a.scale[p]
                );
            }
            // The integrals of a centred star sum to the fraction inside, at most one.
            let total: f64 = a.value.iter().sum();
            assert!(total <= 1.0 + 1e-15 && total > 0.0);
        }
    }

    #[test]
    fn linear_algebra() {
        let a = [
            [4.0, 1.0, 0.5, 0.2],
            [1.0, 3.0, 0.1, 0.3],
            [0.5, 0.1, 2.0, 0.4],
            [0.2, 0.3, 0.4, 1.5],
        ];
        let inv = invert(&a).unwrap();
        for i in 0..4 {
            for j in 0..4 {
                let s: f64 = (0..4).map(|k| a[i][k] * inv[k][j]).sum();
                let expected = if i == j { 1.0 } else { 0.0 };
                assert!((s - expected).abs() < 1e-14);
            }
        }
        let mut singular = a;
        singular[3] = singular[2];
        for row in singular.iter_mut() {
            row[3] = row[2];
        }
        assert!(cholesky(&singular).is_none());
        assert!(invert(&[[0.0; 4]; 4]).is_none());
    }
}
