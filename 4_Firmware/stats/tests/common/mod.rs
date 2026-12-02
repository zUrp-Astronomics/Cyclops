// SOURCE: cyclops — 4_Firmware/stats/tests/common/mod.rs, the seeded randomness of the tests
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! The randomness of the tests is seeded (SplitMix64, Box-Muller): a seed gives the same draws on
//! every run. And the tolerance of a rate: a rate measured over M draws of probability α is
//! binomial, of standard deviation `√(α(1−α)/M)`; the tests accept it within 4 of them, a false
//! failure of probability 6·10⁻⁵ per check (normal approximation of the binomial).

#![allow(dead_code)]

use std::f64::consts::TAU;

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

    /// `n` samples of white Gaussian noise of unit variance.
    pub fn white(&mut self, n: usize) -> Vec<f64> {
        (0..n).map(|_| self.normal()).collect()
    }
}

/// The half-width a rate of probability `alpha` measured over `draws` draws is accepted within:
/// 4 binomial standard deviations.
pub fn tolerance(alpha: f64, draws: usize) -> f64 {
    4.0 * (alpha * (1.0 - alpha) / draws as f64).sqrt()
}

/// Asserts that `count` events over `draws` draws are a rate of `alpha`, within [`tolerance`].
pub fn assert_rate(what: &str, count: usize, draws: usize, alpha: f64) {
    let rate = count as f64 / draws as f64;
    let tol = tolerance(alpha, draws);
    println!("{what}: {count} of {draws} = {rate:.4}, expected {alpha} ± {tol:.4}");
    assert!(
        (rate - alpha).abs() <= tol,
        "{what}: rate {rate:.4} over {draws} draws, expected {alpha} ± {tol:.4}"
    );
}
