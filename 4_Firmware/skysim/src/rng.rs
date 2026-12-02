// SOURCE: cyclops — 4_Firmware/skysim/src/rng.rs, the seeded generator and its normal deviates
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! A seeded generator: xoshiro256** (Blackman & Vigna, 2018, « Scrambled linear pseudorandom
//! number generators », public domain reference code), seeded by SplitMix64 (Steele, Lea & Flood,
//! 2014). Normal deviates by Box-Muller. Each source of noise has its own stream, so that turning
//! one source off leaves the others' draws as they were.

const GOLDEN: u64 = 0x9E37_79B9_7F4A_7C15;

fn splitmix64(state: &mut u64) -> u64 {
    *state = state.wrapping_add(GOLDEN);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Rng {
    s: [u64; 4],
    /// Box-Muller gives deviates by pairs: the second waits here.
    spare: Option<f64>,
}

impl Rng {
    /// The generator of stream `stream` for the simulation's `seed`.
    pub(crate) fn new(seed: u64, stream: u64) -> Self {
        let mut sm = seed ^ stream.wrapping_mul(0xD1B5_4A32_D192_ED03);
        let mut s = [0; 4];
        for x in &mut s {
            *x = splitmix64(&mut sm);
        }
        // xoshiro's only forbidden state; SplitMix64 is a bijection of its counter, so four zeros
        // in a row do not occur, but the guard costs nothing.
        if s == [0; 4] {
            s[0] = GOLDEN;
        }
        Rng { s, spare: None }
    }

    fn next_u64(&mut self) -> u64 {
        let result = self.s[1].wrapping_mul(5).rotate_left(7).wrapping_mul(9);
        let t = self.s[1] << 17;
        self.s[2] ^= self.s[0];
        self.s[3] ^= self.s[1];
        self.s[1] ^= self.s[2];
        self.s[0] ^= self.s[3];
        self.s[2] ^= t;
        self.s[3] = self.s[3].rotate_left(45);
        result
    }

    /// Uniform on [0, 1), 53 bits.
    pub(crate) fn uniform(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 * (1.0 / (1u64 << 53) as f64)
    }

    /// Standard normal.
    pub(crate) fn normal(&mut self) -> f64 {
        if let Some(x) = self.spare.take() {
            return x;
        }
        // 1 − u is in (0, 1]: its logarithm is finite.
        let r = (-2.0 * (1.0 - self.uniform()).ln()).sqrt();
        let (s, c) = (std::f64::consts::TAU * self.uniform()).sin_cos();
        self.spare = Some(r * s);
        r * c
    }
}
