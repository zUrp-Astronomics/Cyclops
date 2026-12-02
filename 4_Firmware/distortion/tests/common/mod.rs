// SOURCE: cyclops — 4_Firmware/distortion/tests/common/mod.rs, the synthetic skies of the distortion's tests
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! The seeded randomness (SplitMix64, Box-Muller), the synthetic camera and its skies, and the
//! checks of a law.
//!
//! **The camera** is the finder of the matter: an IMX296 (1456 × 1088 px of 3.45 µm) behind a
//! 16 mm lens, `f = 16 / 0.00345 = 4637.7 px`, a field of 18° × 13.4°; the optical centre at the
//! sensor's centre `(727.5, 543.5)` (pixel centres at integers) — the one every fit is given —
//! unless a test puts the true one elsewhere (`World::principal`: the lens decentred on its
//! board, the centre of the projection and of the distortion together).
//!
//! **The physics is written here, apart from the crate** (no « inverse crime »): a star of
//! direction v is seen by a pointing of rotation R at the ideal position `c + f·(q_x, q_y)/q_z`,
//! `q = R·v`, then moved by the true distortion, in the form the test chooses:
//! - `Truth::BrownConrady`: tetra3's form, in px (`k1` px⁻², …), not the crate's normalized one;
//! - `Truth::Equidistant`: an equidistant lens, `r_observed = f·atan(r_ideal/f)` — the radius
//!   proportional to the angle, a barrel of every odd order: **outside the model's hypotheses**,
//!   which stop at r⁷;
//! - `Truth::None`.
//!
//! **A sky** of a pointing draws ideal positions uniformly over the sensor and a margin, moves them
//! by the truth, keeps those that land on the sensor (or in a disk, when the test restricts it),
//! and computes their directions by the inverse projection. Each observed position gets its own
//! covariance — σ of 0.03 to 0.15 px on its major axis, an anisotropy of 1 to 2, a random angle,
//! scaled by the test — and a Gaussian noise of that covariance. The initial attitudes are wrong:
//! the centre off by a rotation of σ = 3 mrad per axis (0.17°, 14 px), the roll by σ = 10 mrad;
//! the initial focal length 2 % long. A false match pairs an observed star with the direction of
//! another star of the same sky.
//!
//! **A law.** Under a fit consistent with its covariances, a normalized residual `rᵀS⁻¹r` of a
//! 2-vector follows χ²(2), of mean 2 and variance 4, `P(> x) = e^(−x/2)`; a parameter's error over
//! its σ follows N(0, 1), beyond 4 with the probability 6.3·10⁻⁵.

#![allow(dead_code)]

use cyclops_distortion::{
    Covariance, Direction, Pair, Point, Pointing, Rotation, initial_rotation,
};

pub const WIDTH: f64 = 1456.0;
pub const HEIGHT: f64 = 1088.0;
pub const CENTRE: Point = [727.5, 543.5];
pub const FOCAL: f64 = 16.0 / 0.00345;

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

    /// N(0, 1), Box-Muller.
    pub fn normal(&mut self) -> f64 {
        let (u1, u2) = (self.uniform(), self.uniform());
        (-2.0 * u1.ln()).sqrt() * (std::f64::consts::TAU * u2).cos()
    }
}

/// The true distortion, from the ideal position to the observed one, both relative to the
/// optical centre, px.
#[derive(Clone, Copy, Debug)]
pub enum Truth {
    None,
    /// tetra3's `RadialDistortion` form, in px.
    BrownConrady {
        k1: f64,
        k2: f64,
        k3: f64,
        p1: f64,
        p2: f64,
    },
    /// `r_observed = f·atan(r_ideal/f)`.
    Equidistant,
}

/// Displacements at the corner of the sensor, `r_c = |(727.5, 543.5)| = 908.2 px`: the truths
/// of the tests are written by what they do there.
pub const CORNER: f64 = 908.150_317_623_352_5;

impl Truth {
    /// A barrel of −8 px at the corner by its r³ term, its r⁵ term +1.5 px.
    pub fn barrel() -> Truth {
        Truth::BrownConrady {
            k1: -8.0 / CORNER.powi(3),
            k2: 1.5 / CORNER.powi(5),
            k3: 0.0,
            p1: 0.0,
            p2: 0.0,
        }
    }

    /// A pincushion of +6 px at the corner, r³ only.
    pub fn pincushion() -> Truth {
        Truth::BrownConrady {
            k1: 6.0 / CORNER.powi(3),
            k2: 0.0,
            k3: 0.0,
            p1: 0.0,
            p2: 0.0,
        }
    }

    /// A decentred lens: −3 px of barrel at the corner, and tangential terms of 1.5 and −1 px there.
    pub fn tangential() -> Truth {
        Truth::BrownConrady {
            k1: -3.0 / CORNER.powi(3),
            k2: 0.0,
            k3: 0.0,
            p1: 1.5 / CORNER.powi(2),
            p2: -1.0 / CORNER.powi(2),
        }
    }

    /// Every term at once: −8, +3 and −1.5 px radial at the corner, 1.5 and −1 px tangential.
    pub fn full() -> Truth {
        Truth::BrownConrady {
            k1: -8.0 / CORNER.powi(3),
            k2: 3.0 / CORNER.powi(5),
            k3: -1.5 / CORNER.powi(7),
            p1: 1.5 / CORNER.powi(2),
            p2: -1.0 / CORNER.powi(2),
        }
    }

    pub fn apply(&self, s: Point) -> Point {
        match *self {
            Truth::None => s,
            Truth::BrownConrady { k1, k2, k3, p1, p2 } => {
                let (x, y) = (s[0], s[1]);
                let r2 = x * x + y * y;
                let radial = 1.0 + k1 * r2 + k2 * r2 * r2 + k3 * r2 * r2 * r2;
                [
                    x * radial + 2.0 * p1 * x * y + p2 * (r2 + 2.0 * x * x),
                    y * radial + p1 * (r2 + 2.0 * y * y) + 2.0 * p2 * x * y,
                ]
            }
            Truth::Equidistant => {
                let r = s[0].hypot(s[1]);
                if r == 0.0 {
                    return s;
                }
                let k = FOCAL * (r / FOCAL).atan() / r;
                [s[0] * k, s[1] * k]
            }
        }
    }

    /// The crate's coefficients `[a1, a2, a3, b1, b2]` of this truth at the radius ρ
    /// (`a_j = k_j·ρ^(2j+1)`, `b_j = p_j·ρ²`); `None` outside the model.
    pub fn coefficients(&self, rho: f64) -> Option<[f64; 5]> {
        match *self {
            Truth::None => Some([0.0; 5]),
            Truth::BrownConrady { k1, k2, k3, p1, p2 } => Some([
                k1 * rho.powi(3),
                k2 * rho.powi(5),
                k3 * rho.powi(7),
                p1 * rho * rho,
                p2 * rho * rho,
            ]),
            Truth::Equidistant => None,
        }
    }
}

/// What a sky is made of.
#[derive(Clone, Copy, Debug)]
pub struct World {
    pub truth: Truth,
    pub pointings: usize,
    pub stars: usize,
    pub held_out: usize,
    pub noise: f64,
    pub false_fraction: f64,
    /// When set, the observed stars are kept in a disk of this radius about the centre, px.
    pub disk: Option<f64>,
    /// Where the true optical centre is, from the one the fit is given (`CENTRE`), px.
    pub principal: Point,
    pub seed: u64,
}

impl World {
    pub fn new(truth: Truth, seed: u64) -> World {
        World {
            truth,
            pointings: 5,
            stars: 150,
            held_out: 0,
            noise: 1.0,
            false_fraction: 0.0,
            disk: None,
            principal: [0.0, 0.0],
            seed,
        }
    }
}

pub struct Sky {
    pub pairs: Vec<Vec<Pair>>,
    pub held_out: Vec<Vec<Pair>>,
    pub initial: Vec<(Direction, f64)>,
    pub truth: Vec<Rotation>,
    /// Which pairs are false matches.
    pub false_match: Vec<Vec<bool>>,
}

impl Sky {
    pub fn pointings(&self) -> Vec<Pointing<'_>> {
        self.pairs
            .iter()
            .zip(&self.initial)
            .map(|(pairs, &(centre, roll))| Pointing {
                centre,
                roll,
                pairs,
            })
            .collect()
    }

    pub fn initial_focal(&self) -> f64 {
        FOCAL * 1.02
    }
}

fn normalize(v: [f64; 3]) -> [f64; 3] {
    let n = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    [v[0] / n, v[1] / n, v[2] / n]
}

pub fn transpose_mul(r: &Rotation, q: [f64; 3]) -> [f64; 3] {
    [
        r[0][0] * q[0] + r[1][0] * q[1] + r[2][0] * q[2],
        r[0][1] * q[0] + r[1][1] * q[1] + r[2][1] * q[2],
        r[0][2] * q[0] + r[1][2] * q[1] + r[2][2] * q[2],
    ]
}

/// A covariance of the tests' family, scaled by `scale`.
pub fn covariance(rng: &mut Rng, scale: f64) -> Covariance {
    let major = rng.range(0.03, 0.15) * scale;
    let minor = major / rng.range(1.0, 2.0);
    let a = rng.range(0.0, std::f64::consts::PI);
    let (s, c) = a.sin_cos();
    let xx = c * c * major * major + s * s * minor * minor;
    let yy = s * s * major * major + c * c * minor * minor;
    let xy = c * s * (major * major - minor * minor);
    [[xx, xy], [xy, yy]]
}

/// A Gaussian draw of covariance `c`.
pub fn draw(rng: &mut Rng, c: &Covariance) -> Point {
    let l00 = c[0][0].sqrt();
    let l10 = c[0][1] / l00;
    let l11 = (c[1][1] - l10 * l10).sqrt();
    let (z0, z1) = (rng.normal(), rng.normal());
    [l00 * z0, l10 * z0 + l11 * z1]
}

/// One star of a pointing of rotation `r`: `None` when the truth moves it off the sensor.
fn star(world: &World, rng: &mut Rng, r: &Rotation) -> Option<(Point, Direction)> {
    let margin = 40.0;
    let ideal = [
        rng.range(-CENTRE[0] - margin, CENTRE[0] + margin),
        rng.range(-CENTRE[1] - margin, CENTRE[1] + margin),
    ];
    let seen = world.truth.apply(ideal);
    let observed = [
        CENTRE[0] + world.principal[0] + seen[0],
        CENTRE[1] + world.principal[1] + seen[1],
    ];
    let on_sensor = observed[0] >= 0.0
        && observed[0] <= WIDTH - 1.0
        && observed[1] >= 0.0
        && observed[1] <= HEIGHT - 1.0;
    let in_disk = world.disk.is_none_or(|d| seen[0].hypot(seen[1]) <= d);
    if !(on_sensor && in_disk) {
        return None;
    }
    let q = normalize([ideal[0] / FOCAL, ideal[1] / FOCAL, 1.0]);
    Some((observed, transpose_mul(r, q)))
}

/// `count` stars of `world` in the pointing of rotation `r`.
pub fn stars(world: &World, rng: &mut Rng, r: &Rotation, count: usize) -> Vec<Pair> {
    let mut out = Vec::with_capacity(count);
    while out.len() < count {
        if let Some((observed, catalogue)) = star(world, rng, r) {
            let c = covariance(rng, world.noise);
            let n = draw(rng, &c);
            out.push(Pair {
                observed: [observed[0] + n[0], observed[1] + n[1]],
                covariance: c,
                catalogue,
            });
        }
    }
    out
}

/// The sky of `world`: its pointings spread over the sky, 20° apart in right ascension, at
/// declinations from −40° to +60°, each with its own roll.
pub fn sky(world: &World) -> Sky {
    let mut rng = Rng::new(world.seed);
    let mut sky = Sky {
        pairs: vec![],
        held_out: vec![],
        initial: vec![],
        truth: vec![],
        false_match: vec![],
    };
    for g in 0..world.pointings {
        let ra = (20.0 * g as f64 + rng.range(0.0, 10.0)).to_radians();
        let dec = rng.range(-40.0, 60.0_f64).to_radians();
        let roll = rng.range(-3.0, 3.0);
        let centre = [dec.cos() * ra.cos(), dec.cos() * ra.sin(), dec.sin()];
        let r = initial_rotation(&centre, roll);
        let mut pairs = stars(world, &mut rng, &r, world.stars);
        let held = stars(world, &mut rng, &r, world.held_out);
        let mut false_match = vec![false; pairs.len()];
        let n_false = (world.false_fraction * pairs.len() as f64).round() as usize;
        let directions: Vec<Direction> = pairs.iter().map(|p| p.catalogue).collect();
        let mut chosen = 0;
        while chosen < n_false {
            let i = (rng.next_u64() % pairs.len() as u64) as usize;
            let j = (rng.next_u64() % pairs.len() as u64) as usize;
            if i == j || false_match[i] {
                continue;
            }
            // The direction of another star: an observed star matched to the wrong one.
            pairs[i].catalogue = directions[j];
            false_match[i] = true;
            chosen += 1;
        }
        // The initial attitude: the centre turned by a small rotation, the roll off.
        let tilt = [0.003 * rng.normal(), 0.003 * rng.normal(), 0.0];
        let c0 = normalize(transpose_mul(&r, normalize([tilt[0], tilt[1], 1.0])));
        let roll0 = roll + 0.01 * rng.normal();
        sky.pairs.push(pairs);
        sky.held_out.push(held);
        sky.initial.push((c0, roll0));
        sky.truth.push(r);
        sky.false_match.push(false_match);
    }
    sky
}

/// The rotation vector δ such that `truth = exp([δ]×)·fitted`, for small angles: the vector of
/// the antisymmetric part of `truth·fittedᵀ`.
pub fn rotation_error(truth: &Rotation, fitted: &Rotation) -> [f64; 3] {
    let mut m = [[0.0; 3]; 3];
    for (i, row) in m.iter_mut().enumerate() {
        for (j, mij) in row.iter_mut().enumerate() {
            *mij = (0..3).map(|k| truth[i][k] * fitted[j][k]).sum();
        }
    }
    [
        0.5 * (m[2][1] - m[1][2]),
        0.5 * (m[0][2] - m[2][0]),
        0.5 * (m[1][0] - m[0][1]),
    ]
}

/// `rᵀ·S⁻¹·r` for a 2×2 symmetric positive definite S.
pub fn mahalanobis2(r: Point, s: &Covariance) -> f64 {
    let det = s[0][0] * s[1][1] - s[0][1] * s[1][0];
    (s[1][1] * r[0] * r[0] - 2.0 * s[0][1] * r[0] * r[1] + s[0][0] * r[1] * r[1]) / det
}

pub fn add(a: &Covariance, b: &Covariance) -> Covariance {
    [
        [a[0][0] + b[0][0], a[0][1] + b[0][1]],
        [a[1][0] + b[1][0], a[1][1] + b[1][1]],
    ]
}

/// A covariance small enough to read the model's own uncertainty through an application.
pub const TINY: Covariance = [[1e-12, 0.0], [0.0, 1e-12]];

/// The fit of a sky, from its initial values.
pub fn fit(sky: &Sky) -> cyclops_distortion::Calibration {
    cyclops_distortion::calibrate(CENTRE, sky.initial_focal(), &sky.pointings())
        .expect("the sky fits")
}

/// The z-score of each fitted coefficient against `truth`, for those the order fits.
pub fn coefficient_z(cal: &cyclops_distortion::Calibration, truth: &Truth) -> Vec<f64> {
    let d = cal.distortion();
    let t = truth
        .coefficients(d.radius())
        .expect("a truth of the model");
    let c = d.coefficients();
    let cov = d.coefficient_covariance();
    (0..5)
        .filter(|&k| cov[k][k] > 0.0)
        .map(|k| (c[k] - t[k]) / cov[k][k].sqrt())
        .collect()
}
