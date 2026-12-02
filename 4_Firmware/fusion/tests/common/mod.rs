// SOURCE: cyclops — 4_Firmware/fusion/tests/common/mod.rs, the simulated sky of the fusion's tests
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! The seeded randomness of the tests (SplitMix64, Box-Muller), the simulated sky, and the checks
//! of a law.
//!
//! **The sky.** A frame every `dt` (0.1 s, 10 Hz), an absolute on one frame in `every` (10: 1 Hz),
//! as the matter has them (synthesis § 2). The mount moves (a sine of 30″ and a drift of 5″/min on
//! each axis): the fusion must not see it. The bias b is a random walk of density `q`, the model
//! the fusion declares. The relative is `r = aim − b + n_r`, the absolute `a = aim + n_a`, their
//! noises independent, Gaussian, of the covariances the inputs declare (correlated and anisotropic
//! on purpose: σ_r ≈ 0.2″, σ_a ≈ 2″, the matter's orders, annex B § 2.3).
//!
//! **A law.** Under a consistent fusion each normalized error `εᵀΣ⁻¹ε` of a 2-vector follows χ²(2),
//! of mean 2 and variance 4, `P(> x) = e^(−x/2)`. The tests take **one** value per seed, so that
//! the samples are independent; over M seeds the mean is accepted within 4 of its standard
//! deviations, `4·2/√M`, and the rate above the 95 % quantile `−2·ln 0.05` within 4 binomial
//! standard deviations, `4·√(0.05·0.95/M)`: a false failure of probability 6·10⁻⁵ per check
//! (normal approximation).

#![allow(dead_code)]

use cyclops_fusion::{Absolute, Config, Covariance, Measure, Vector};
use std::f64::consts::{PI, TAU};

/// One second of arc, in rad: the only conversion of the tests, at their edge.
pub const ARCSEC: f64 = PI / 648_000.0;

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

    /// A draw of `N(0, c)`, through the Cholesky factor of c.
    pub fn gaussian(&mut self, c: &Covariance) -> Vector {
        let l00 = c[0][0].sqrt();
        let l10 = c[0][1] / l00;
        let l11 = (c[1][1] - l10 * l10).sqrt();
        let (z0, z1) = (self.normal(), self.normal());
        [l00 * z0, l10 * z0 + l11 * z1]
    }
}

/// `s²·[[a, c], [c, b]]`, exactly symmetric.
pub fn cov(s: f64, a: f64, b: f64, c: f64) -> Covariance {
    [[s * s * a, s * s * c], [s * s * c, s * s * b]]
}

/// The relative's covariance of the sky: σ ≈ 0.2″, correlated.
pub fn relative_covariance() -> Covariance {
    cov(0.2 * ARCSEC, 1.0, 0.6, 0.3)
}

/// The absolute's covariance of the sky: σ ≈ 2″, correlated the other way.
pub fn absolute_covariance() -> Covariance {
    cov(2.0 * ARCSEC, 1.0, 1.5, -0.4)
}

/// The drift density of b: 0.3″ of random walk over 60 s.
pub fn drift_density() -> f64 {
    (0.3 * ARCSEC).powi(2) / 60.0
}

/// The tuning of the tests: T_b = 60 s, the drift of the sky, k = 5, N = 3.
pub fn config() -> Config {
    Config {
        time_constant: 60.0,
        drift_density: drift_density(),
        gate: 5.0,
        confirmations: 3,
    }
}

/// `εᵀC⁻¹ε`, by the inverse in closed form: the tests' own computation, not the crate's.
pub fn nees(e: &Vector, c: &Covariance) -> f64 {
    let det = c[0][0] * c[1][1] - c[0][1] * c[1][0];
    (c[1][1] * e[0] * e[0] - (c[0][1] + c[1][0]) * e[0] * e[1] + c[0][0] * e[1] * e[1]) / det
}

pub fn sub(x: &Vector, y: &Vector) -> Vector {
    [x[0] - y[0], x[1] - y[1]]
}

pub fn add(x: &Vector, y: &Vector) -> Vector {
    [x[0] + y[0], x[1] + y[1]]
}

pub fn add_cov(x: &Covariance, y: &Covariance) -> Covariance {
    [
        [x[0][0] + y[0][0], x[0][1] + y[0][1]],
        [x[1][0] + y[1][0], x[1][1] + y[1][1]],
    ]
}

/// The 95 % quantile of χ²(2), `−2·ln 0.05`, in closed form.
pub fn chi2_2_q95() -> f64 {
    -2.0 * 0.05f64.ln()
}

/// Asserts that independent samples follow χ²(2): their mean, and their rate above the 95 %
/// quantile (module doc).
pub fn assert_chi2_2(what: &str, samples: &[f64]) {
    let m = samples.len() as f64;
    let mean = samples.iter().sum::<f64>() / m;
    let mean_tol = 4.0 * 2.0 / m.sqrt();
    let above = samples.iter().filter(|&&x| x > chi2_2_q95()).count() as f64 / m;
    let rate_tol = 4.0 * (0.05 * 0.95 / m).sqrt();
    println!(
        "{what}: mean {mean:.3} (2 ± {mean_tol:.3}), above the 95 % quantile {above:.4} \
         (0.05 ± {rate_tol:.4}), over {m} seeds"
    );
    assert!(
        (mean - 2.0).abs() <= mean_tol,
        "{what}: mean {mean} outside 2 ± {mean_tol}"
    );
    assert!(
        (above - 0.05).abs() <= rate_tol,
        "{what}: rate {above} outside 0.05 ± {rate_tol}"
    );
}

/// One frame of the sky: the truth, and the inputs of the fusion.
#[derive(Clone, Copy, Debug)]
pub struct Sample {
    pub date: f64,
    /// The true aim, in the sky's tangent plane.
    pub aim: Vector,
    /// The true bias between the current relative reference and the sky.
    pub bias: Vector,
    pub relative: Measure,
    pub absolute: Option<Absolute>,
}

/// The simulated sky (module doc).
pub struct Sky {
    pub rng: Rng,
    pub dt: f64,
    pub every: u64,
    pub q: f64,
    pub frame: u64,
    pub date: f64,
    /// The true bias of the current reference.
    pub bias: Vector,
    pub relative_cov: Covariance,
    pub absolute_cov: Covariance,
    pub latency: f64,
}

impl Sky {
    pub fn new(seed: u64) -> Self {
        Sky {
            rng: Rng::new(seed),
            dt: 0.1,
            every: 10,
            q: drift_density(),
            frame: 0,
            date: 1000.0,
            bias: [400.0 * ARCSEC, -250.0 * ARCSEC],
            relative_cov: relative_covariance(),
            absolute_cov: absolute_covariance(),
            latency: 0.35,
        }
    }

    /// The mount's true aim at a date: it moves, and the fusion must not see it.
    pub fn aim(date: f64) -> Vector {
        [
            30.0 * ARCSEC * (TAU * date / 120.0).sin() + 5.0 * ARCSEC * date / 60.0,
            -20.0 * ARCSEC * (TAU * date / 90.0).cos() - 3.0 * ARCSEC * date / 60.0,
        ]
    }

    /// The next frame. Its first frame is frame 0, which carries an absolute.
    pub fn next(&mut self) -> Sample {
        if self.frame > 0 {
            self.date += self.dt;
            let walk = (self.q * self.dt).sqrt();
            self.bias[0] += walk * self.rng.normal();
            self.bias[1] += walk * self.rng.normal();
        }
        let date = self.date;
        let aim = Self::aim(date);
        let nr = self.rng.gaussian(&self.relative_cov);
        let relative = Measure {
            date,
            position: add(&sub(&aim, &self.bias), &nr),
            covariance: self.relative_cov,
        };
        let absolute = self.frame.is_multiple_of(self.every).then(|| {
            let na = self.rng.gaussian(&self.absolute_cov);
            Absolute {
                measure: Measure {
                    date,
                    position: add(&aim, &na),
                    covariance: self.absolute_cov,
                },
                latency: self.latency,
            }
        });
        self.frame += 1;
        Sample {
            date,
            aim,
            bias: self.bias,
            relative,
            absolute,
        }
    }

    /// The relative of the current frame, measured again against another reference of true bias
    /// `bias`, with an independent noise: the anchor of a change of reference.
    pub fn remeasure(&mut self, sample: &Sample, bias: &Vector) -> Measure {
        let n = self.rng.gaussian(&self.relative_cov);
        Measure {
            date: sample.date,
            position: add(&sub(&sample.aim, bias), &n),
            covariance: self.relative_cov,
        }
    }
}
