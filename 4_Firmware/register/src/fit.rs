// SOURCE: cyclops — 4_Firmware/register/src/fit.rs, the robust weighted fit and its ladder
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! The fit of the matched pairs `(Xᵢ, xᵢ, Wᵢ)`: `xᵢ = T(Xᵢ) + nᵢ`, `nᵢ` of covariance `Wᵢ⁻¹`.
//!
//! **The parametrisation.** About an origin o, the weighted centroid of the kept reference
//! positions (`o = (ΣWᵢ)⁻¹·ΣWᵢ·Xᵢ`, computed from the first kept star so that identical positions
//! give exactly null offsets), with `uᵢ = Xᵢ − o`, `T(o + u) = D(u)·θ + offset(u)`:
//! - affine, θ = `(a₀₀, a₀₁, a₁₀, a₁₁, T(o))`: `D(u) = [[u₀, u₁, 0, 0, 1, 0], [0, 0, u₀, u₁, 0, 1]]`;
//! - similarity, θ = `(a, b, T(o))`, `A = [[a, −b], [b, a]]`: `D(u) = [[u₀, −u₁, 1, 0], [u₁, u₀, 0, 1]]`;
//! - translation, θ = `T(o)`, `A = I`: `D(u) = I`, `offset(u) = u`.
//!
//! The weighted least squares `N·θ = b`, `N = Σ Dᵢᵀ·Wᵢ·Dᵢ`, `b = Σ Dᵢᵀ·Wᵢ·(xᵢ − offset(uᵢ))`, give
//! θ and its covariance `N⁻¹`. The transform `x = A·X + t` has `t = T(0) = D(−o)·θ + offset(−o)`;
//! the held point's displacement is `D(d)·θ + offset(d) − p₀`, `d = p₀ − o`, of covariance
//! `D(d)·N⁻¹·D(d)ᵀ`.
//!
//! **The ladder.** From the model asked for down: a model is fitted when the kept stars determine
//! it, and its computation stays finite and its normal matrix positive definite in f64. The
//! layout's scatter `S = Σ(Xᵢ − X̄)(Xᵢ − X̄)ᵀ` is weighed against the noise of the positions it is
//! made of, `M = Σ Cⱼ` (the reference centroids' covariances; the noise alone scatters by
//! `(n − 1)/n·M` on average):
//! - the affine: at least 3 stars, and the smallest μ of `S·v = μ·M·v` at least `MIN_SPREAD` —
//!   across its narrowest direction the layout is not its noise;
//! - the similarity: at least 2 stars, and `tr S / tr M ≥ MIN_SPREAD` — the stars are not at one
//!   position within their noise;
//! - the translation: one star.
//!
//! **The robust loop.** Fit on the kept pairs; the squared normalised residual of every matched
//! pair, `rᵢ² = eᵢᵀ·Wᵢ·eᵢ`; the scale `s² = max(1, median(r²)/MEDIAN_CHI2_2)`; keep the pairs of
//! `r² ≤ CLIP·s²`. Again until the kept set does not change, at most `MAX_ITERATIONS` fits; the
//! result is the last fit, and its kept set the one it was fitted on.

use crate::linalg::{ZERO2, add2, cholesky2, inverse_spd, inverse2};
use crate::{
    CLIP, Covariance2, Covariance6, Displacement, MAX_ITERATIONS, MEDIAN_CHI2_2, MIN_SPREAD, Model,
    ModelRefusal, Point, Residual, Solution, Transform, Why,
};

/// A frame star's candidate pair, and whether it won its reference.
#[derive(Clone, Copy, Debug)]
pub struct Pair {
    pub candidate: bool,
    pub matched: bool,
    pub reference: usize,
    /// Its squared distance in the gate.
    pub d2: f64,
    /// The frame star's position, in pixels.
    pub x: Point,
    /// The reference star's position, in pixels.
    pub big_x: Point,
    /// The reference star's centroid covariance, in pixels².
    pub big_c: Covariance2,
    /// The weight, `(Cᵢ + Â·Cⱼ·Âᵀ)⁻¹`, in pixels⁻².
    pub w: Covariance2,
}

impl Default for Pair {
    fn default() -> Self {
        Pair {
            candidate: false,
            matched: false,
            reference: 0,
            d2: 0.0,
            x: [0.0; 2],
            big_x: [0.0; 2],
            big_c: ZERO2,
            w: ZERO2,
        }
    }
}

pub struct Outcome {
    pub solution: Option<Solution>,
    pub refused: [Option<ModelRefusal>; 3],
}

/// A fit, and what its residuals need.
struct Fitted {
    solution: Solution,
    model: Model,
    theta: [f64; 6],
    /// The first kept reference position, and the origin's offset from it.
    first: Point,
    centre: Point,
}

/// `rᵢ² = eᵢᵀ·Wᵢ·eᵢ`, `eᵢ = xᵢ − T(Xᵢ)`; +∞ when it does not compute.
fn residual2(m: Model, theta: &[f64; 6], first: Point, centre: Point, p: &Pair) -> f64 {
    let u = [
        (p.big_x[0] - first[0]) - centre[0],
        (p.big_x[1] - first[1]) - centre[1],
    ];
    let t = eval(m, u, theta);
    let e = [p.x[0] - t[0], p.x[1] - t[1]];
    let q = quad(&p.w, e);
    if q.is_nan() { f64::INFINITY } else { q }
}

impl Fitted {
    fn r2(&self, p: &Pair) -> f64 {
        residual2(self.model, &self.theta, self.first, self.centre, p)
    }
}

fn params(m: Model) -> usize {
    match m {
        Model::Translation => 2,
        Model::Similarity => 4,
        Model::Affine => 6,
    }
}

fn min_stars(m: Model) -> usize {
    match m {
        Model::Translation => 1,
        Model::Similarity => 2,
        Model::Affine => 3,
    }
}

fn design(m: Model, u: Point) -> [[f64; 6]; 2] {
    match m {
        Model::Affine => [
            [u[0], u[1], 0.0, 0.0, 1.0, 0.0],
            [0.0, 0.0, u[0], u[1], 0.0, 1.0],
        ],
        Model::Similarity => [
            [u[0], -u[1], 1.0, 0.0, 0.0, 0.0],
            [u[1], u[0], 0.0, 1.0, 0.0, 0.0],
        ],
        Model::Translation => [
            [1.0, 0.0, 0.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0, 0.0, 0.0],
        ],
    }
}

fn offset(m: Model, u: Point) -> Point {
    match m {
        Model::Translation => u,
        _ => [0.0; 2],
    }
}

/// `T(o + u) = D(u)·θ + offset(u)`.
fn eval(m: Model, u: Point, theta: &[f64; 6]) -> Point {
    let d = design(m, u);
    let o = offset(m, u);
    let p = params(m);
    let mut out = o;
    for (r, row) in d.iter().enumerate() {
        let mut acc = 0.0;
        for k in 0..p {
            acc += row[k] * theta[k];
        }
        out[r] += acc;
    }
    out
}

/// The canonical linear part `A` from θ.
fn linear(m: Model, t: &[f64; 6]) -> [[f64; 2]; 2] {
    match m {
        Model::Affine => [[t[0], t[1]], [t[2], t[3]]],
        Model::Similarity => [[t[0], -t[1]], [t[1], t[0]]],
        Model::Translation => [[1.0, 0.0], [0.0, 1.0]],
    }
}

/// The rows of `∂(a₀₀, a₀₁, a₁₀, a₁₁)/∂θ`.
fn linear_rows(m: Model) -> [[f64; 6]; 4] {
    let mut r = [[0.0; 6]; 4];
    match m {
        Model::Affine => {
            for (k, row) in r.iter_mut().enumerate() {
                row[k] = 1.0;
            }
        }
        Model::Similarity => {
            r[0][0] = 1.0;
            r[1][1] = -1.0;
            r[2][1] = 1.0;
            r[3][0] = 1.0;
        }
        Model::Translation => {}
    }
    r
}

/// The smallest μ of `S·v = μ·M·v`, S = `[[a, b], [b, c]]` symmetric and M positive definite:
/// the smallest eigenvalue of `L⁻¹·S·L⁻ᵀ`, `M = L·Lᵀ`, ≥ 0; NaN when M's factor does not compute.
fn smallest_generalised_eigenvalue(a: f64, b: f64, c: f64, m: &Covariance2) -> f64 {
    let Some((l11, l21, l22)) = cholesky2(m) else {
        return f64::NAN;
    };
    let (m11, m22) = (1.0 / l11, 1.0 / l22);
    let m21 = -l21 * m11 * m22;
    // P = L⁻¹·S, K = P·L⁻ᵀ.
    let (p00, p01) = (m11 * a, m11 * b);
    let (p10, p11) = (m21 * a + m22 * b, m21 * b + m22 * c);
    let k11 = p00 * m11;
    let k12 = p00 * m21 + p01 * m22;
    let k22 = p10 * m21 + p11 * m22;
    let half = 0.5 * (k11 - k22);
    (0.5 * (k11 + k22) - (half * half + k12 * k12).sqrt()).max(0.0)
}

/// `eᵀ·W·e`.
fn quad(w: &Covariance2, e: Point) -> f64 {
    e[0] * (w.xx * e[0] + w.xy * e[1]) + e[1] * (w.xy * e[0] + w.yy * e[1])
}

/// `M·v` for a symmetric 2×2.
fn mul2(w: &Covariance2, v: Point) -> Point {
    [w.xx * v[0] + w.xy * v[1], w.xy * v[0] + w.yy * v[1]]
}

/// `R·C·Rᵀ` for R (q×p, rows given) and C (p×p).
fn congruence<const Q: usize>(rows: &[[f64; 6]; Q], c: &[[f64; 6]; 6], p: usize) -> [[f64; Q]; Q] {
    let mut rc = [[0.0; 6]; Q];
    for i in 0..Q {
        for k in 0..p {
            let mut acc = 0.0;
            for m in 0..p {
                acc += rows[i][m] * c[m][k];
            }
            rc[i][k] = acc;
        }
    }
    let mut out = [[0.0; Q]; Q];
    for i in 0..Q {
        for j in 0..Q {
            let mut acc = 0.0;
            for k in 0..p {
                acc += rc[i][k] * rows[j][k];
            }
            out[i][j] = acc;
        }
    }
    out
}

fn fit(m: Model, held: Point, pairs: &[Pair], kept: &[bool]) -> Result<Fitted, Why> {
    let n = kept.iter().filter(|&&k| k).count();
    if n < min_stars(m) {
        return Err(Why::TooFewStars { stars: n });
    }
    let used = || pairs.iter().zip(kept).filter(|(_, k)| **k).map(|(p, _)| p);
    let first = used().next().map(|p| p.big_x).unwrap_or([0.0; 2]);
    let rel = |p: &Pair| [p.big_x[0] - first[0], p.big_x[1] - first[1]];

    // The geometry: is the model determined by where the stars are, beyond the noise of where the
    // reference measured them?
    if m != Model::Translation {
        let mut mean = [0.0; 2];
        for p in used() {
            let v = rel(p);
            mean[0] += v[0];
            mean[1] += v[1];
        }
        mean = [mean[0] / n as f64, mean[1] / n as f64];
        let (mut a, mut b, mut c, mut noise) = (0.0, 0.0, 0.0, ZERO2);
        for p in used() {
            let v = rel(p);
            let (x, y) = (v[0] - mean[0], v[1] - mean[1]);
            a += x * x;
            b += x * y;
            c += y * y;
            noise = add2(&noise, &p.big_c);
        }
        let spread = match m {
            Model::Similarity => (a + c) / (noise.xx + noise.yy),
            _ => smallest_generalised_eigenvalue(a, b, c, &noise),
        };
        if !spread.is_finite() || !(a + c).is_finite() || !b.is_finite() {
            return Err(Why::NotRepresentable);
        }
        if spread < MIN_SPREAD {
            return Err(match m {
                Model::Similarity => Why::Confounded { spread },
                _ => Why::Aligned { spread },
            });
        }
    }

    // The weighted origin, and the lever arm's generalised point.
    let (mut sw, mut swu, mut swju) = (ZERO2, [0.0; 2], [0.0; 2]);
    for p in used() {
        let v = rel(p);
        sw = add2(&sw, &p.w);
        let wu = mul2(&p.w, v);
        let wju = mul2(&p.w, [-v[1], v[0]]);
        swu = [swu[0] + wu[0], swu[1] + wu[1]];
        swju = [swju[0] + wju[0], swju[1] + wju[1]];
    }
    let Some(swi) = inverse2(&sw) else {
        return Err(Why::NotRepresentable);
    };
    let centre = mul2(&swi, swu);
    let origin = [first[0] + centre[0], first[1] + centre[1]];

    // The normal equations.
    let np = params(m);
    let (mut nm, mut bv) = ([[0.0; 6]; 6], [0.0; 6]);
    for p in used() {
        let v = rel(p);
        let u = [v[0] - centre[0], v[1] - centre[1]];
        let d = design(m, u);
        let off = offset(m, u);
        let y = [p.x[0] - off[0], p.x[1] - off[1]];
        let wy = mul2(&p.w, y);
        // Wᵢ·Dᵢ, column by column.
        let mut wd = [[0.0; 6]; 2];
        for k in 0..np {
            let col = mul2(&p.w, [d[0][k], d[1][k]]);
            wd[0][k] = col[0];
            wd[1][k] = col[1];
        }
        for i in 0..np {
            for j in 0..np {
                nm[i][j] += d[0][i] * wd[0][j] + d[1][i] * wd[1][j];
            }
            bv[i] += d[0][i] * wy[0] + d[1][i] * wy[1];
        }
    }
    let Some(cov) = inverse_spd(&nm, np) else {
        return Err(Why::NotRepresentable);
    };
    let mut theta = [0.0; 6];
    for i in 0..np {
        let mut acc = 0.0;
        for k in 0..np {
            acc += cov[i][k] * bv[k];
        }
        theta[i] = acc;
    }

    let mut chi2 = 0.0;
    for p in used() {
        chi2 += residual2(m, &theta, first, centre, p);
    }

    // The transform, x = A·X + t, t = T(0), and its covariance.
    let minus_o = [-origin[0], -origin[1]];
    let t = eval(m, minus_o, &theta);
    let lin = linear_rows(m);
    let dt = design(m, minus_o);
    let rows: [[f64; 6]; 6] = [lin[0], lin[1], lin[2], lin[3], dt[0], dt[1]];
    let covariance: Covariance6 = congruence(&rows, &cov, np);

    // The held point.
    let dh = [held[0] - origin[0], held[1] - origin[1]];
    let image = eval(m, dh, &theta);
    let delta = [image[0] - held[0], image[1] - held[1]];
    let ch = congruence(&design(m, dh), &cov, np);
    let held_cov = Covariance2 {
        xx: ch[0][0],
        xy: ch[0][1],
        yy: ch[1][1],
    };

    // The lever arm of a translation: c = X₁ + J⁻¹·(ΣW)⁻¹·ΣWᵢ·J·(Xᵢ − X₁), J⁻¹·v = (v₁, −v₀).
    let unmodelled_rotation = (m == Model::Translation).then(|| {
        let g = mul2(&swi, swju);
        let c = [first[0] + g[1], first[1] - g[0]];
        [held[0] - c[0], held[1] - c[1]]
    });

    let solution = Solution {
        model: m,
        transform: Transform {
            linear: linear(m, &theta),
            translation: t,
        },
        covariance,
        held: Displacement {
            delta,
            covariance: held_cov,
        },
        residual: Residual {
            chi2,
            dof: 2 * n - np,
        },
        unmodelled_rotation,
    };
    let finite = solution
        .transform
        .linear
        .iter()
        .flatten()
        .all(|v| v.is_finite())
        && t.iter().all(|v| v.is_finite())
        && covariance.iter().flatten().all(|v| v.is_finite())
        && delta.iter().all(|v| v.is_finite())
        && [held_cov.xx, held_cov.xy, held_cov.yy, chi2]
            .iter()
            .all(|v| v.is_finite())
        && unmodelled_rotation.is_none_or(|l| l.iter().all(|v| v.is_finite()));
    if !finite {
        return Err(Why::NotRepresentable);
    }
    Ok(Fitted {
        solution,
        model: m,
        theta,
        first,
        centre,
    })
}

const LADDER: [Model; 3] = [Model::Affine, Model::Similarity, Model::Translation];

fn ladder(
    model: Model,
    held: Point,
    pairs: &[Pair],
    kept: &[bool],
) -> (Option<Fitted>, [Option<ModelRefusal>; 3]) {
    let mut refused = [None; 3];
    let mut k = 0;
    for m in LADDER.into_iter().filter(|&m| m <= model) {
        match fit(m, held, pairs, kept) {
            Ok(f) => return (Some(f), refused),
            Err(why) => {
                refused[k] = Some(ModelRefusal { model: m, why });
                k += 1;
            }
        }
    }
    (None, refused)
}

pub fn robust(
    model: Model,
    held: Point,
    pairs: &[Pair],
    kept: &mut [bool],
    next: &mut [bool],
    r2: &mut [f64],
    median: &mut [f64],
) -> Outcome {
    for (k, p) in kept.iter_mut().zip(pairs) {
        *k = p.matched;
    }
    let mut fits = 0;
    loop {
        let (fitted, refused) = ladder(model, held, pairs, kept);
        let Some(f) = fitted else {
            return Outcome {
                solution: None,
                refused,
            };
        };
        fits += 1;
        let mut n = 0;
        for (i, p) in pairs.iter().enumerate() {
            if p.matched {
                r2[i] = f.r2(p);
                median[n] = r2[i];
                n += 1;
            }
        }
        // n ≥ 1: a fit needs a kept pair, and a kept pair is matched. The lower median.
        let mid = n.saturating_sub(1) / 2;
        let s2 = match median[..n].get(mid) {
            Some(_) => {
                median[..n].select_nth_unstable_by(mid, f64::total_cmp);
                (median[mid] / MEDIAN_CHI2_2).max(1.0)
            }
            None => 1.0,
        };
        let mut same = true;
        for (i, p) in pairs.iter().enumerate() {
            next[i] = p.matched && r2[i] <= CLIP * s2;
            same &= next[i] == kept[i];
        }
        if same || fits == MAX_ITERATIONS {
            return Outcome {
                solution: Some(f.solution),
                refused,
            };
        }
        kept.copy_from_slice(next);
    }
}
