// SOURCE: cyclops — 4_Firmware/pec/src/fft.rs, the discrete Fourier transform of the scan's mesh
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! A radix-2 FFT, in place, with the positive exponent: `F[m] = Σ_j x[j]·e^{+2πi·jm/n}`, not
//! normalised. It is the one transform the scan needs (`scan.rs`): the mesh's sums
//! `Σ g·e^{+i·k·u}` at the grid's wavenumbers.

use std::f64::consts::PI;

/// The transform of one length, its twiddles computed once, and its work buffer.
pub(crate) struct Fft {
    re: Vec<f64>,
    im: Vec<f64>,
    /// `e^{+2πi·j/n}` for `j < n/2`, each computed directly (no recurrence, no drift).
    twiddle: Vec<(f64, f64)>,
}

impl Fft {
    /// `n` is a power of two, at least 2 (the caller's mesh, `lib.rs`).
    pub(crate) fn new(n: usize) -> Self {
        debug_assert!(n.is_power_of_two() && n >= 2);
        let twiddle = (0..n / 2)
            .map(|j| {
                let (s, c) = (2.0 * PI * j as f64 / n as f64).sin_cos();
                (c, s)
            })
            .collect();
        Self {
            re: vec![0.0; n],
            im: vec![0.0; n],
            twiddle,
        }
    }

    pub(crate) fn len(&self) -> usize {
        self.re.len()
    }

    /// The real input, to be filled by the caller after it is cleared.
    pub(crate) fn clear(&mut self) -> &mut [f64] {
        self.re.fill(0.0);
        self.im.fill(0.0);
        &mut self.re
    }

    /// Transforms the buffer in place; `output(m)` is then `F[m]` as (real, imaginary).
    pub(crate) fn transform(&mut self) {
        let n = self.re.len();
        let bits = n.trailing_zeros();
        for i in 0..n {
            let j = i.reverse_bits() >> (usize::BITS - bits);
            if j > i {
                self.re.swap(i, j);
                self.im.swap(i, j);
            }
        }
        let mut len = 2;
        while len <= n {
            let half = len / 2;
            let step = n / len;
            for start in (0..n).step_by(len) {
                for j in 0..half {
                    let (wr, wi) = self.twiddle[j * step];
                    let (p, q) = (start + j, start + j + half);
                    let tr = wr * self.re[q] - wi * self.im[q];
                    let ti = wr * self.im[q] + wi * self.re[q];
                    self.re[q] = self.re[p] - tr;
                    self.im[q] = self.im[p] - ti;
                    self.re[p] += tr;
                    self.im[p] += ti;
                }
            }
            len *= 2;
        }
    }

    pub(crate) fn output(&self, m: usize) -> (f64, f64) {
        (self.re[m], self.im[m])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The FFT is the direct sum `Σ x_j e^{+2πi jm/n}`, on an input with no structure. The
    /// tolerance: the FFT's rounding error grows as `ε·log2(n)·Σ|x|` (each of the log2 n stages
    /// adds a relative error of a few ε); 1e-12·Σ|x| leaves three orders of margin at n = 256.
    #[test]
    fn matches_the_direct_sum() {
        let n = 256;
        let x: Vec<f64> = (0..n)
            .map(|j| ((j * 7919) % 101) as f64 / 13.0 - 3.0)
            .collect();
        let mut fft = Fft::new(n);
        fft.clear().copy_from_slice(&x);
        fft.transform();
        let total: f64 = x.iter().map(|v| v.abs()).sum();
        for m in 0..n {
            let (mut re, mut im) = (0.0, 0.0);
            for (j, v) in x.iter().enumerate() {
                let (s, c) = (2.0 * PI * ((j * m) % n) as f64 / n as f64).sin_cos();
                re += v * c;
                im += v * s;
            }
            let (fr, fi) = fft.output(m);
            assert!((fr - re).abs() < 1e-12 * total, "m = {m}: {fr} vs {re}");
            assert!((fi - im).abs() < 1e-12 * total, "m = {m}: {fi} vs {im}");
        }
    }
}
