// SOURCE: cyclops — 4_Firmware/pec/tests/common/mod.rs, the synthetic axes of the tests
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! Synthetic axes whose truth is known by construction: an irregular sampling of φ (speed that
//! varies, a stop, a reversal, gaps), a residual made of known lines, a quadratic drift and white
//! noise of known σ. The randomness is seeded (SplitMix64, Box-Muller): a seed gives the same
//! samples on every run.

#![allow(dead_code)]

use cyclops_pec::Sample;
use std::f64::consts::PI;

/// One arcsecond, in radians: the amplitudes of the tests are written in arcseconds, the crate
/// works in radians.
pub const ARCSEC: f64 = PI / (180.0 * 3600.0);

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
        (-2.0 * u1.ln()).sqrt() * (2.0 * PI * u2).cos()
    }
}

/// A line of the truth: `amplitude·sin(k·φ + phase)`, φ the absolute angle of the counter.
#[derive(Clone, Copy, Debug)]
pub struct TrueLine {
    pub k: f64,
    pub amplitude: f64,
    pub phase: f64,
}

/// The irregular sampling of an axis: `n` samples (taken at a fixed rate, 5 Hz), φ spanning
/// `turns` motor turns from a counter far from 0. The speed varies by ±40 %; the motor stops for
/// 3 % of the samples and runs backwards for 3 %; two gaps (5 % and 3 % of the time) have no
/// samples while φ runs on at three times the speed. Returns φ (rad) and σ's pattern (relative,
/// 1 to 1.6), in the samples' order of time.
pub fn sampling(n: usize, turns: f64) -> (Vec<f64>, Vec<f64>) {
    let mut phi = Vec::with_capacity(n);
    let mut sigma = Vec::with_capacity(n);
    let mut p = 0.0;
    let mut i = 0usize;
    let total = n + n / 12;
    for t in 0..total {
        let f = t as f64 / total as f64;
        let speed = 1.0 + 0.4 * (2.0 * PI * 3.7 * f + 0.3).sin();
        let in_gap = (0.15..0.20).contains(&f) || (0.70..0.73).contains(&f);
        let step = if (0.30..0.33).contains(&f) {
            0.0
        } else if (0.55..0.58).contains(&f) {
            -0.8 * speed
        } else if in_gap {
            3.0 * speed
        } else {
            speed
        };
        p += step;
        if !in_gap && i < n {
            phi.push(p);
            sigma.push(1.0 + 0.6 * (0.5 + 0.5 * (2.0 * PI * 1.3 * f).sin()));
            i += 1;
        }
    }
    let (lo, hi) = phi
        .iter()
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), &v| {
            (a.min(v), b.max(v))
        });
    let scale = turns * 2.0 * PI / (hi - lo);
    let origin = 1234.5;
    for v in phi.iter_mut() {
        *v = origin + (*v - lo) * scale;
    }
    (phi, sigma)
}

/// The samples of an axis: on `phi`, the `lines`, a quadratic drift (`drift[0] + drift[1]·x +
/// drift[2]·x²`, x = φ minus its mid-span, rad) and white noise of σ = `noise·pattern` (rad).
pub fn axis(
    phi: &[f64],
    pattern: &[f64],
    lines: &[TrueLine],
    drift: [f64; 3],
    noise: f64,
    seed: u64,
) -> Vec<Sample> {
    let mut rng = Rng::new(seed);
    let (lo, hi) = phi
        .iter()
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), &v| {
            (a.min(v), b.max(v))
        });
    let mid = 0.5 * (lo + hi);
    phi.iter()
        .zip(pattern)
        .map(|(&phi, &p)| {
            let x = phi - mid;
            let mut y = drift[0] + drift[1] * x + drift[2] * x * x;
            for l in lines {
                y += l.amplitude * (l.k * phi + l.phase).sin();
            }
            let sigma = noise * p;
            Sample {
                phi,
                y: y + sigma * rng.normal(),
                sigma,
            }
        })
        .collect()
}

/// The difference of two angles, in (−π, π].
pub fn angle_diff(a: f64, b: f64) -> f64 {
    let d = (a - b).rem_euclid(2.0 * PI);
    if d > PI { d - 2.0 * PI } else { d }
}

/// The weighted mean of the samples' φ (weights 1/σ²): the `phi_ref` the search reports, which
/// the truth's phases are carried to.
pub fn weighted_mean_phi(samples: &[Sample]) -> f64 {
    let (num, den) = samples.iter().fold((0.0, 0.0), |(n, d), s| {
        let w = 1.0 / (s.sigma * s.sigma);
        (n + w * s.phi, d + w)
    });
    num / den
}

/// `f` for every seed, on four threads; the results in the seeds' order (each seed's result
/// depends on its seed alone, so the threads change nothing but the time).
pub fn per_seed<T: Send>(seeds: std::ops::Range<u64>, f: impl Fn(u64) -> T + Sync) -> Vec<T> {
    let seeds: Vec<u64> = seeds.collect();
    let chunk = seeds.len().div_ceil(4).max(1);
    let f = &f;
    std::thread::scope(|scope| {
        let handles: Vec<_> = seeds
            .chunks(chunk)
            .map(|c| scope.spawn(move || c.iter().map(|&s| f(s)).collect::<Vec<T>>()))
            .collect();
        handles
            .into_iter()
            .flat_map(|h| h.join().expect("a seed's thread panicked"))
            .collect()
    })
}

/// Asserts that `d` is a sample of the standard normal law, each statistic within 4 of its own
/// standard deviations for a sample of this size: the mean (σ = 1/√n), the variance
/// (σ = √(2/(n−1))), the fraction inside ±1 (p = 0.6827, σ = √(p(1−p)/n)). For one check the
/// chance of a false failure is 6e-5.
pub fn assert_standard_normal(name: &str, d: &[f64]) {
    let n = d.len() as f64;
    let mean = d.iter().sum::<f64>() / n;
    let var = d.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / (n - 1.0);
    let inside = d.iter().filter(|x| x.abs() < 1.0).count() as f64 / n;
    let p = 0.682_689_492;
    assert!(
        mean.abs() <= 4.0 / n.sqrt(),
        "{name}: mean {mean} over {n} draws"
    );
    assert!(
        (var - 1.0).abs() <= 4.0 * (2.0 / (n - 1.0)).sqrt(),
        "{name}: variance {var} over {n} draws"
    );
    assert!(
        (inside - p).abs() <= 4.0 * (p * (1.0 - p) / n).sqrt(),
        "{name}: {inside} inside ±1 over {n} draws"
    );
}
