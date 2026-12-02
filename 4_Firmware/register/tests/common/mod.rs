// SOURCE: cyclops — 4_Firmware/register/tests/common/mod.rs, the synthetic fields of the tests
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! The synthetic fields the tests register, written independently of the crate.
//!
//! **The sky** ([`Scene::new`]): n true positions `Sⱼ`, uniform on the IMX296's 1456 × 1088
//! pixels. The reference measures them, `Xⱼ = Sⱼ + nⱼ`; the frame measures their image by the true
//! transform, `x = A·S + t + n`. Each centroid's covariance is drawn anisotropic — a major σ in
//! [0.05, 0.2] px, a minor one 1 to 3 times smaller, at a random angle — and its noise drawn from
//! it (Cholesky). Fluxes from 500 to 50 000 ADU, σ_F = √F + 10.
//!
//! **What goes wrong**, each a fraction of the field: stars missing from the frame; intruders (a
//! frame star whose centroid is off by 2 to 5 px, in a random direction: a blend, a cosmic, a
//! hot pixel on the star); spurious detections, uniform on the sensor.
//!
//! **The prediction** ([`Prediction`]): the true transform moved by an error drawn from its own
//! covariance, rank 4 — a rotation `δθ` about the sensor's origin (σ_θ), a scale `δs` (σ_s), and
//! a translation (σ_t on each axis): `Â = A + δθ·J + δs·I`, `t̂ = t + δt`. The covariance given
//! to the crate is exactly that distribution's, semi-definite.
//!
//! The generator is SplitMix64 and Box-Muller, seeded: every test is reproducible.

#![allow(dead_code)]
#![allow(clippy::needless_range_loop)]

use cyclops_register::{Covariance2, Covariance6, FrameStar, Prediction, Star, Transform};

/// The IMX296's sensor, in pixels.
pub const WIDTH: f64 = 1456.0;
pub const HEIGHT: f64 = 1088.0;

/// The held point of the tests: the main instrument's axis, off the guide camera's field.
pub const HELD: [f64; 2] = [2400.0, -600.0];

/// One minute of arc, in rad.
pub const ARCMIN: f64 = std::f64::consts::PI / 10_800.0;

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

    pub fn range(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * self.uniform()
    }

    /// Standard normal (Box-Muller, one of the pair).
    pub fn normal(&mut self) -> f64 {
        let (u, v) = (self.uniform(), self.uniform());
        (-2.0 * u.ln()).sqrt() * (std::f64::consts::TAU * v).cos()
    }

    /// A draw of N(0, C).
    pub fn draw(&mut self, c: &Covariance2) -> [f64; 2] {
        let l11 = c.xx.sqrt();
        let l21 = c.xy / l11;
        let l22 = (c.yy - l21 * l21).max(0.0).sqrt();
        let (z1, z2) = (self.normal(), self.normal());
        [l11 * z1, l21 * z1 + l22 * z2]
    }
}

/// A rotation by θ, scaled by s.
pub fn similarity(theta: f64, s: f64) -> [[f64; 2]; 2] {
    let (sn, cs) = theta.sin_cos();
    [[s * cs, -s * sn], [s * sn, s * cs]]
}

pub fn apply(a: &[[f64; 2]; 2], t: [f64; 2], x: [f64; 2]) -> [f64; 2] {
    [
        a[0][0] * x[0] + a[0][1] * x[1] + t[0],
        a[1][0] * x[0] + a[1][1] * x[1] + t[1],
    ]
}

/// `A·C·Aᵀ`.
pub fn carry(a: &[[f64; 2]; 2], c: &Covariance2) -> Covariance2 {
    let m = [[c.xx, c.xy], [c.xy, c.yy]];
    let mut out = [[0.0; 2]; 2];
    for i in 0..2 {
        for j in 0..2 {
            for k in 0..2 {
                for l in 0..2 {
                    out[i][j] += a[i][k] * m[k][l] * a[j][l];
                }
            }
        }
    }
    Covariance2 {
        xx: out[0][0],
        xy: out[0][1],
        yy: out[1][1],
    }
}

/// `dᵀ·C⁻¹·d`.
pub fn mahalanobis(d: [f64; 2], c: &Covariance2) -> f64 {
    let det = c.xx * c.yy - c.xy * c.xy;
    (c.yy * d[0] * d[0] - 2.0 * c.xy * d[0] * d[1] + c.xx * d[1] * d[1]) / det
}

/// A centroid covariance: major σ in [0.05, 0.2] px, minor 1 to 3 times smaller, random angle.
pub fn centroid_covariance(rng: &mut Rng) -> Covariance2 {
    let major = rng.range(0.05, 0.2);
    let minor = major / rng.range(1.0, 3.0);
    let phi = rng.range(0.0, std::f64::consts::PI);
    let (s, c) = phi.sin_cos();
    let (a, b) = (major * major, minor * minor);
    Covariance2 {
        xx: a * c * c + b * s * s,
        xy: (a - b) * s * c,
        yy: a * s * s + b * c * c,
    }
}

/// The prediction's error model: σ of the rotation (rad), of the scale, of the translation (px).
#[derive(Clone, Copy, Debug)]
pub struct PredictionError {
    pub sigma_theta: f64,
    pub sigma_scale: f64,
    pub sigma_shift: f64,
}

/// A prediction error of about 1 to 1.5 px over the field (annex B § 2.1), 2 px on the translation.
pub const TYPICAL: PredictionError = PredictionError {
    sigma_theta: 1e-3,
    sigma_scale: 3e-4,
    sigma_shift: 1.5,
};

impl PredictionError {
    /// The covariance of `(a₀₀, a₀₁, a₁₀, a₁₁, t₀, t₁)`: `σ_θ²·v_θ·v_θᵀ + σ_s²·v_s·v_sᵀ + σ_t²` on
    /// the translation, `v_θ = (0, −1, 1, 0, 0, 0)`, `v_s = (1, 0, 0, 1, 0, 0)`. Rank 4.
    pub fn covariance(&self) -> Covariance6 {
        let mut c = [[0.0; 6]; 6];
        let vt = [0.0, -1.0, 1.0, 0.0, 0.0, 0.0];
        let vs = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];
        for i in 0..6 {
            for j in 0..6 {
                c[i][j] = self.sigma_theta * self.sigma_theta * vt[i] * vt[j]
                    + self.sigma_scale * self.sigma_scale * vs[i] * vs[j];
            }
        }
        c[4][4] = self.sigma_shift * self.sigma_shift;
        c[5][5] = self.sigma_shift * self.sigma_shift;
        c
    }

    /// The truth moved by `(δθ, δs, δt)`.
    pub fn apply(&self, a: &[[f64; 2]; 2], t: [f64; 2], d: [f64; 4]) -> Prediction {
        let (dth, ds) = (d[0], d[1]);
        Prediction {
            transform: Transform {
                linear: [[a[0][0] + ds, a[0][1] - dth], [a[1][0] + dth, a[1][1] + ds]],
                translation: [t[0] + d[2], t[1] + d[3]],
            },
            covariance: self.covariance(),
        }
    }

    /// The truth moved by an error drawn from the model.
    pub fn draw(&self, rng: &mut Rng, a: &[[f64; 2]; 2], t: [f64; 2]) -> Prediction {
        let d = [
            self.sigma_theta * rng.normal(),
            self.sigma_scale * rng.normal(),
            self.sigma_shift * rng.normal(),
            self.sigma_shift * rng.normal(),
        ];
        self.apply(a, t, d)
    }
}

/// What a scene is made of.
#[derive(Clone, Copy, Debug)]
pub struct Recipe {
    pub stars: usize,
    /// The true transform.
    pub linear: [[f64; 2]; 2],
    pub translation: [f64; 2],
    /// Fractions of the reference: missing from the frame; intruders among the frame's.
    pub missing: f64,
    pub intruders: f64,
    /// Spurious detections, as a fraction of the reference's count.
    pub spurious: f64,
    /// The factor of the centroids' noise: 1 measures, 0 places every position exactly (the
    /// covariances kept, for the weights).
    pub noise: f64,
    pub prediction: PredictionError,
}

impl Recipe {
    /// A field turned by 5′ (a minute of an alt-az's field rotation), scaled by 1 + 10⁻⁴, moved by
    /// (12.3, −7.8) px; nothing wrong; the typical prediction.
    pub fn clean(stars: usize) -> Recipe {
        Recipe {
            stars,
            linear: similarity(5.0 * ARCMIN, 1.0 + 1e-4),
            translation: [12.3, -7.8],
            missing: 0.0,
            intruders: 0.0,
            spurious: 0.0,
            noise: 1.0,
            prediction: TYPICAL,
        }
    }

    /// The same with 10 % missing, 10 % intruders, 5 % spurious.
    pub fn rough(stars: usize) -> Recipe {
        Recipe {
            missing: 0.1,
            intruders: 0.1,
            spurious: 0.05,
            ..Recipe::clean(stars)
        }
    }
}

/// What a frame star truly is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Truth {
    /// The image of reference star j, measured right.
    Star(usize),
    /// The image of reference star j, its centroid off by 2 to 5 px.
    Intruder(usize),
    /// Not a reference star.
    Spurious,
}

pub struct Scene {
    pub reference: Vec<Star>,
    pub frame: Vec<FrameStar>,
    pub truth: Vec<Truth>,
    pub linear: [[f64; 2]; 2],
    pub translation: [f64; 2],
    pub prediction: Prediction,
}

impl Scene {
    pub fn new(seed: u64, r: &Recipe) -> Scene {
        let mut rng = Rng::new(seed);
        let mut reference = Vec::with_capacity(r.stars);
        let mut frame = Vec::new();
        let mut truth = Vec::new();
        for j in 0..r.stars {
            let s = [rng.range(0.0, WIDTH), rng.range(0.0, HEIGHT)];
            let flux = rng.range(500.0, 50_000.0);
            let cr = centroid_covariance(&mut rng);
            let nr = rng.draw(&cr).map(|v| v * r.noise);
            reference.push(Star {
                position: [s[0] + nr[0], s[1] + nr[1]],
                covariance: cr,
                flux,
                flux_sigma: flux.sqrt() + 10.0,
            });
            if rng.uniform() < r.missing {
                continue;
            }
            let cf = centroid_covariance(&mut rng);
            let nf = rng.draw(&cf).map(|v| v * r.noise);
            let image = apply(&r.linear, r.translation, s);
            let mut x = [image[0] + nf[0], image[1] + nf[1]];
            let what = if rng.uniform() < r.intruders {
                let (off, phi) = (rng.range(2.0, 5.0), rng.range(0.0, std::f64::consts::TAU));
                x = [x[0] + off * phi.cos(), x[1] + off * phi.sin()];
                Truth::Intruder(j)
            } else {
                Truth::Star(j)
            };
            let sigma = flux.sqrt() + 10.0;
            frame.push(FrameStar {
                star: Star {
                    position: x,
                    covariance: cf,
                    flux: flux + sigma * rng.normal(),
                    flux_sigma: sigma,
                },
                expected: None,
            });
            truth.push(what);
        }
        let spurious = (r.spurious * r.stars as f64).round() as usize;
        for _ in 0..spurious {
            let flux = rng.range(500.0, 5_000.0);
            frame.push(FrameStar {
                star: Star {
                    position: [rng.range(0.0, WIDTH), rng.range(0.0, HEIGHT)],
                    covariance: centroid_covariance(&mut rng),
                    flux,
                    flux_sigma: flux.sqrt() + 10.0,
                },
                expected: None,
            });
            truth.push(Truth::Spurious);
        }
        // The spurious detections among the stars, not after them: a detector lists by position.
        let mut idx: Vec<usize> = (0..frame.len()).collect();
        for i in (1..idx.len()).rev() {
            let k = (rng.next_u64() % (i as u64 + 1)) as usize;
            idx.swap(i, k);
        }
        let frame = idx.iter().map(|&i| frame[i]).collect();
        let truth = idx.iter().map(|&i| truth[i]).collect();
        let prediction = r.prediction.draw(&mut rng, &r.linear, r.translation);
        Scene {
            reference,
            frame,
            truth,
            linear: r.linear,
            translation: r.translation,
            prediction,
        }
    }

    /// The true displacement of the held point, `A·p₀ + t − p₀`.
    pub fn true_delta(&self, held: [f64; 2]) -> [f64; 2] {
        let image = apply(&self.linear, self.translation, held);
        [image[0] - held[0], image[1] - held[1]]
    }
}

/// The squared normalised error of a displacement against the truth, `eᵀ·C⁻¹·e`.
pub fn normalised_error(delta: [f64; 2], truth: [f64; 2], c: &Covariance2) -> f64 {
    mahalanobis([delta[0] - truth[0], delta[1] - truth[1]], c)
}

/// A frame star at x, of covariance c, flux 1 000 ± 40.
pub fn frame_star(x: [f64; 2], c: Covariance2) -> FrameStar {
    FrameStar {
        star: star(x, c),
        expected: None,
    }
}

/// A star at x, of covariance c, flux 1 000 ± 40.
pub fn star(x: [f64; 2], c: Covariance2) -> Star {
    Star {
        position: x,
        covariance: c,
        flux: 1000.0,
        flux_sigma: 40.0,
    }
}

/// An isotropic covariance of σ px.
pub fn iso(sigma: f64) -> Covariance2 {
    Covariance2 {
        xx: sigma * sigma,
        xy: 0.0,
        yy: sigma * sigma,
    }
}

/// The identity transform, exact (a null covariance).
pub fn exact_identity() -> Prediction {
    Prediction {
        transform: Transform {
            linear: [[1.0, 0.0], [0.0, 1.0]],
            translation: [0.0, 0.0],
        },
        covariance: [[0.0; 6]; 6],
    }
}
