// SOURCE: cyclops — 4_Firmware/pec/src/scan.rs, the periodogram of the residual over the band
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! The scan: the gain in χ² of a line at every wavenumber of a grid over the band, the trend
//! floating, computed for the whole grid in O(N + M·log M) instead of O(N·M) — the samples'
//! weighted sums `Σ g·e^{i·k·u}` are extirpolated onto a regular mesh in u and transformed by one
//! FFT (Press & Rybicki 1989, ApJ 338, 277, « Fast algorithm for spectral analysis of unevenly
//! sampled data »). The trend's projection is the generalised periodogram's « floating mean »
//! taken to degree 2 (Zechmeister & Kürster 2009, A&A 496, 577).
//!
//! The scan is approximate (the extirpolation, and the lines already found are not projected):
//! it only **locates** candidates. Their gain is then computed exactly (`fit::Basis::trial`), and
//! the statistics use the exact value only.

use crate::fft::Fft;
use crate::fit::{Data, TREND, cholesky, inverse, trend_basis};
use std::f64::consts::PI;

/// Lagrange points of the extirpolation of each sample onto the mesh.
const SPREAD: usize = 6;

/// The mesh's first node sits this many steps before u = 0, so that every sample's nodes are
/// centred on it (none clamped to the mesh's start); the transforms are rotated back by it.
const OFFSET: usize = SPREAD / 2 - 1;

/// The candidates of a scan whose gain is computed exactly: the highest local maxima.
pub(crate) const CANDIDATES: usize = 4;

/// The scan of one search: its grid, its mesh, and the residual-independent spectra.
pub(crate) struct Scan {
    fft: Fft,
    /// The mesh's step in u, rad.
    h: f64,
    /// The grid's step in k, cycles per turn.
    pub(crate) dk: f64,
    m_lo: usize,
    m_hi: usize,
    w_sum: f64,
    /// (TᵀWT)⁻¹ of the trend's basis.
    gram_inv: Vec<f64>,
    /// `Σ w·e^{iku}` at grid index m (0..=2·m_hi: index 2m is the 2k sum).
    s_w: Vec<(f64, f64)>,
    /// `Σ w·P1·e^{iku}`, `Σ w·P2·e^{iku}` (0..=m_hi).
    s_p1: Vec<(f64, f64)>,
    s_p2: Vec<(f64, f64)>,
    /// `Σ w·r·e^{iku}` of the current residual (0..=m_hi).
    s_r: Vec<(f64, f64)>,
    /// One value per sample, the input of the next transform.
    g: Vec<f64>,
}

impl Scan {
    /// The scan of `[k_lo, k_hi]` on a mesh of `mesh` points of step `h` (`lib.rs` sizes both so
    /// that `2·k_hi` is half the mesh's Nyquist and the grid oversamples the resolution at least
    /// four times). None if the trend's Gram matrix is singular.
    pub(crate) fn new(data: &Data, k_lo: f64, k_hi: f64, mesh: usize, h: f64) -> Option<Scan> {
        let dk = 2.0 * PI / (mesh as f64 * h);
        let m_hi = ((k_hi / dk).floor() as usize).min(mesh / 8);
        let m_lo = ((k_lo / dk).ceil() as usize).max(1);
        let mut gram = vec![0.0; TREND * TREND];
        for (s, w) in data.s.iter().zip(&data.w) {
            let t = trend_basis(*s);
            for i in 0..TREND {
                for j in 0..TREND {
                    gram[i * TREND + j] += w * t[i] * t[j];
                }
            }
        }
        if !cholesky(&mut gram, TREND) {
            return None;
        }
        let mut scan = Scan {
            fft: Fft::new(mesh),
            h,
            dk,
            m_lo,
            m_hi,
            w_sum: data.w.iter().sum(),
            gram_inv: inverse(&gram, TREND),
            s_w: Vec::with_capacity(2 * m_hi + 1),
            s_p1: Vec::with_capacity(m_hi + 1),
            s_p2: Vec::with_capacity(m_hi + 1),
            s_r: Vec::with_capacity(m_hi + 1),
            g: vec![0.0; data.len()],
        };
        scan.g.copy_from_slice(&data.w);
        scan.transform(&data.u);
        scan.s_w
            .extend((0..=2 * m_hi).map(|m| rotated(&scan.fft, m)));
        for (g, (w, s)) in scan.g.iter_mut().zip(data.w.iter().zip(&data.s)) {
            *g = w * s;
        }
        scan.transform(&data.u);
        scan.s_p1.extend((0..=m_hi).map(|m| rotated(&scan.fft, m)));
        for (g, (w, s)) in scan.g.iter_mut().zip(data.w.iter().zip(&data.s)) {
            *g = w * trend_basis(*s)[2];
        }
        scan.transform(&data.u);
        scan.s_p2.extend((0..=m_hi).map(|m| rotated(&scan.fft, m)));
        Some(scan)
    }

    /// The grid's wavenumber at index m.
    pub(crate) fn k(&self, m: usize) -> f64 {
        m as f64 * self.dk
    }

    /// Takes the residual `r` of the current fit.
    pub(crate) fn residual(&mut self, data: &Data, r: &[f64]) {
        for (g, (w, r)) in self.g.iter_mut().zip(data.w.iter().zip(r)) {
            *g = w * r;
        }
        self.transform(&data.u);
        self.s_r.clear();
        self.s_r
            .extend((0..=self.m_hi).map(|m| rotated(&self.fft, m)));
    }

    /// Extirpolates `self.g` at the abscissae `u` onto the mesh and transforms it.
    fn transform(&mut self, u: &[f64]) {
        let h = self.h;
        let mesh = self.fft.len();
        let buf = self.fft.clear();
        for (g, u) in self.g.iter().zip(u) {
            spread(buf, u / h + OFFSET as f64, *g, mesh);
        }
        self.fft.transform();
    }

    /// The approximate gain in χ² of a line at grid index m, the trend floating; 0 where the
    /// line is collinear with the trend to the precision of the sums.
    fn gain(&self, m: usize) -> f64 {
        let (c2, s2) = self.s_w[2 * m];
        let cc = 0.5 * (self.w_sum + c2);
        let ss = 0.5 * (self.w_sum - c2);
        let cs = 0.5 * s2;
        let tc = [self.s_w[m].0, self.s_p1[m].0, self.s_p2[m].0];
        let ts = [self.s_w[m].1, self.s_p1[m].1, self.s_p2[m].1];
        let gram_inv = self.gram_inv.as_chunks::<TREND>().0;
        let quad = |x: &[f64; TREND], y: &[f64; TREND]| {
            x.iter()
                .zip(gram_inv)
                .map(|(xi, row)| xi * row.iter().zip(y).map(|(g, yj)| g * yj).sum::<f64>())
                .sum::<f64>()
        };
        let (pc, ps, pcs) = (
            cc - quad(&tc, &tc),
            ss - quad(&ts, &ts),
            cs - quad(&tc, &ts),
        );
        let det = pc * ps - pcs * pcs;
        if !det.is_finite() || det <= 1e-12 * cc * ss {
            return 0.0;
        }
        let (cr, sr) = self.s_r[m];
        ((ps * cr * cr - 2.0 * pcs * cr * sr + pc * sr * sr) / det).max(0.0)
    }

    /// The grid indices of the [`CANDIDATES`] highest local maxima of the gain, highest first.
    /// A maximum at the band's edge is the slope of something outside, and is not one — but at
    /// the bottom edge when `low_edge`, where the band starts at the resolution: what lies below
    /// is longer than the data, and is fitted there (`lib.rs`).
    pub(crate) fn candidates(&self, low_edge: bool) -> Vec<usize> {
        let mut best: Vec<(f64, usize)> = Vec::with_capacity(CANDIDATES + 1);
        if self.m_hi < self.m_lo + 2 {
            return Vec::new();
        }
        let mut keep = |gain: f64, m: usize| {
            let at = best.partition_point(|(g, _)| *g >= gain);
            if at < CANDIDATES {
                best.insert(at, (gain, m));
                best.truncate(CANDIDATES);
            }
        };
        let (mut prev, mut cur) = (self.gain(self.m_lo), self.gain(self.m_lo + 1));
        if low_edge && prev > cur {
            keep(prev, self.m_lo);
        }
        for m in self.m_lo + 1..self.m_hi {
            let next = self.gain(m + 1);
            if cur > prev && cur >= next {
                keep(cur, m);
            }
            (prev, cur) = (cur, next);
        }
        best.into_iter().map(|(_, m)| m).collect()
    }
}

/// The transform at index m, rotated back by the mesh's [`OFFSET`]: `Σ g·e^{i·k_m·u}`.
fn rotated(fft: &Fft, m: usize) -> (f64, f64) {
    let mesh = fft.len();
    let turn = ((m * OFFSET) % mesh) as f64 / mesh as f64;
    let (s, c) = (-2.0 * PI * turn).sin_cos();
    let (re, im) = fft.output(m);
    (re * c - im * s, re * s + im * c)
}

/// Adds `g` to the mesh as the Lagrange interpolation weights of its [`SPREAD`] nearest nodes
/// around `x` (in mesh steps): the transpose of interpolating `e^{ikx}` from those nodes, so that
/// `Σ_j mesh[j]·e^{ik·j} ≈ g·e^{ik·x}`. The nodes are centred on x, clamped to the mesh (which
/// the [`OFFSET`] and the mesh's length, `lib.rs`, make never happen).
fn spread(mesh: &mut [f64], x: f64, g: f64, len: usize) {
    let first = (x.floor() as usize).saturating_sub(SPREAD / 2 - 1);
    let first = first.min(len - SPREAD);
    // d[j] = x − node j; the weight of node j is Π_{m≠j} d[m] / Π_{m≠j} (j − m).
    let mut d = [0.0; SPREAD];
    for (j, d) in d.iter_mut().enumerate() {
        *d = x - (first + j) as f64;
    }
    // Π_{m≠j} (j − m) for 6 nodes: −120, 24, −12, 12, −24, 120.
    const DENOM: [f64; SPREAD] = [-120.0, 24.0, -12.0, 12.0, -24.0, 120.0];
    let mut prefix = [1.0; SPREAD];
    for j in 1..SPREAD {
        prefix[j] = prefix[j - 1] * d[j - 1];
    }
    let mut suffix = 1.0;
    for j in (0..SPREAD).rev() {
        mesh[first + j] += g * prefix[j] * suffix / DENOM[j];
        suffix *= d[j];
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The extirpolated sums against the direct ones. The bound is the Lagrange remainder of
    /// interpolating `e^{iθx}` (θ = k·h, in mesh steps) from 6 nodes centred on x: per term,
    /// `|error| ≤ √2·θ⁶/6!·max|Π(x − x_j)|`, the product at most 2.5·1.5·0.5·0.5·1.5·2.5 = 3.52
    /// (x half-way between the two middle nodes). At the scan's highest k (θ = π/4, `lib.rs`) that
    /// is 1.62e-3 of `Σ|g|`, at its 2k (θ = π/2) 0.104.
    #[test]
    fn spreading_matches_the_direct_sums() {
        let mesh = 1024;
        let h = 0.01;
        let k_hi = PI / (4.0 * h);
        let n = 300;
        let u: Vec<f64> = (0..n)
            .map(|i| (i as f64 * 0.731).rem_euclid(1.0) * 2.0 + i as f64 * 0.007)
            .collect();
        let g: Vec<f64> = (0..n).map(|i| ((i * 37) % 11) as f64 - 5.0).collect();
        let total: f64 = g.iter().map(|v| v.abs()).sum();
        let mut fft = Fft::new(mesh);
        let buf = fft.clear();
        for (g, u) in g.iter().zip(&u) {
            spread(buf, u / h + OFFSET as f64, *g, mesh);
        }
        fft.transform();
        let dk = 2.0 * PI / (mesh as f64 * h);
        for m in (1..=mesh / 4).step_by(7) {
            let k = m as f64 * dk;
            let (mut re, mut im) = (0.0, 0.0);
            for (g, u) in g.iter().zip(&u) {
                let (s, c) = (k * u).sin_cos();
                re += g * c;
                im += g * s;
            }
            let theta = k * h;
            let bound = 2f64.sqrt() * theta.powi(6) / 720.0 * 3.52 * total;
            let (fr, fi) = rotated(&fft, m);
            let err = (fr - re).hypot(fi - im);
            assert!(err <= bound, "k = {k}: error {err} > bound {bound}");
            if k <= k_hi {
                assert!(err <= 1.62e-3 * total, "k = {k}: error {err}");
            }
        }
    }
}
