// SOURCE: cyclops — 4_Firmware/centroid/tests/common/mod.rs, the synthetic stars of the centroid's tests
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active
// REVISED: 2026-10-21, #313: five flags; a cell measured on every star whose only flag may be
// `neighbour`, with the kurtosis and the fitted FWHM's mean and spread; the Moffat's power by products

//! The physics of the tests, **written apart from the crate** (no « inverse crime »):
//!
//! - **The profiles**, each of unit flux over the plane, by their FWHM: a round Gaussian (the
//!   model's family) and Moffat profiles of β = 2.5 and 4 (Moffat 1969;
//!   `f(r) = (β − 1)/(π α²)·(1 + r²/α²)^(−β)`, `α = FWHM/(2√(2^(1/β) − 1))`), which the model does
//!   not suppose: heavier wings, another core.
//! - **The integration over a pixel**: composite Gauss-Legendre of 6 points, on sub-cells of the
//!   pixel (more of them near the core of a narrow star) — never the crate's erf. The Gaussian is
//!   separable, integrated on each axis; the Moffat in two dimensions. `tests/truth.rs` checks the
//!   integration converges.
//! - **The noise**: the electrons of the sky and the star are Poisson (Knuth's product under
//!   λ = 10, Hörmann's PTRS above, as numpy's), the read noise Gaussian, the ADC rounds to the
//!   nearest code and clips at the saturation.
//! - **The sensor of the tests**: 4 e⁻/ADU, 3 e⁻ of read noise, black at 100 ADU, a 16-bit ADC
//!   (saturation 65 535): SNR 500 at 1.5 px puts the peak near 20 000 ADU. The sky: 50 ADU per
//!   pixel above the black (200 e⁻).
//! - **The reference barycentre with threshold**, PHD2's (`Star::Find`, v2.6.14): the pixels at or
//!   above `background + 3σ`, weighted by their excess over the background — the background the
//!   mean of the frame, σ the noise model's at that level (what a noisy frame would show, for the
//!   noiseless images too).
//!
//! Every seed is fixed.

#![allow(dead_code)]

use cyclops_centroid::{Centroider, Config, Guess, Sensor, Star, Window};

pub const SENSOR: Sensor = Sensor {
    gain: 4.0,
    read_noise: 3.0,
    black: 100.0,
    saturation: 65535.0,
};

/// ADU per pixel above the black level.
pub const SKY: f64 = 50.0;

pub const FWHM_PER_SIGMA: f64 = 2.354_820_045_030_949_3;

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

    /// Poisson(λ): Knuth's product of uniforms under 10; Hörmann's transformed rejection (PTRS,
    /// « The transformed rejection method for generating Poisson random variables », 1993) above,
    /// with numpy's constants (`random_poisson_ptrs`).
    pub fn poisson(&mut self, lambda: f64) -> f64 {
        if lambda <= 0.0 {
            return 0.0;
        }
        if lambda < 10.0 {
            let limit = (-lambda).exp();
            let (mut k, mut p) = (0.0, self.uniform());
            while p > limit {
                k += 1.0;
                p *= self.uniform();
            }
            return k;
        }
        let slam = lambda.sqrt();
        let loglam = lambda.ln();
        let b = 0.931 + 2.53 * slam;
        let a = -0.059 + 0.02483 * b;
        let invalpha = 1.1239 + 1.1328 / (b - 3.4);
        let vr = 0.9277 - 3.6224 / (b - 2.0);
        loop {
            let u = self.uniform() - 0.5;
            let v = self.uniform();
            let us = 0.5 - u.abs();
            let k = ((2.0 * a / us + b) * u + lambda + 0.43).floor();
            if us >= 0.07 && v <= vr {
                return k;
            }
            if k < 0.0 || (us < 0.013 && v > us) {
                continue;
            }
            if v.ln() + invalpha.ln() - (a / (us * us) + b).ln()
                <= -lambda + k * loglam - ln_factorial(k)
            {
                return k;
            }
        }
    }
}

/// ln k!: summed under 32, Stirling's series of ln Γ(k + 1) above (error under 10⁻¹⁴).
pub fn ln_factorial(k: f64) -> f64 {
    if k < 32.0 {
        let mut s = 0.0;
        let mut i = 2.0;
        while i <= k {
            s += f64::ln(i);
            i += 1.0;
        }
        return s;
    }
    let z = k + 1.0;
    let z2 = z * z;
    (z - 0.5) * z.ln() - z + 0.5 * std::f64::consts::TAU.ln() + 1.0 / (12.0 * z)
        - 1.0 / (360.0 * z * z2)
        + 1.0 / (1260.0 * z * z2 * z2)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Profile {
    Gaussian,
    Moffat(f64),
}

impl Profile {
    pub fn name(&self) -> String {
        match self {
            Profile::Gaussian => "Gaussian".into(),
            Profile::Moffat(beta) => format!("Moffat β={beta}"),
        }
    }
}

/// The 6-point Gauss-Legendre nodes and weights on [−1, 1] (A&S table 25.4).
const GL_NODES: [f64; 6] = [
    -0.932_469_514_203_152,
    -0.661_209_386_466_264_5,
    -0.238_619_186_083_196_9,
    0.238_619_186_083_196_9,
    0.661_209_386_466_264_5,
    0.932_469_514_203_152,
];
const GL_WEIGHTS: [f64; 6] = [
    0.171_324_492_379_170_3,
    0.360_761_573_048_138_6,
    0.467_913_934_572_691,
    0.467_913_934_572_691,
    0.360_761_573_048_138_6,
    0.171_324_492_379_170_3,
];

/// One star: its centre in the window's coordinates (px), its flux (ADU), its profile and FWHM.
#[derive(Clone, Copy, Debug)]
pub struct Truth {
    pub x: f64,
    pub y: f64,
    pub flux: f64,
    pub fwhm: f64,
    pub profile: Profile,
}

impl Truth {
    /// The sub-cells per side of a pixel whose centre is at distance r: `refine` times more near
    /// the core of a narrow star.
    fn cells(&self, r: f64, refine: usize) -> usize {
        let base = if r < 3.0 * self.fwhm + 1.5 {
            (4.0 / self.fwhm).ceil().max(2.0) as usize
        } else {
            1
        };
        base * refine
    }

    /// The fraction of the flux on pixel (i, j) — its integral over `[i ± ½] × [j ± ½]`.
    pub fn pixel(&self, i: usize, j: usize, refine: usize) -> f64 {
        let (dx, dy) = (i as f64 - self.x, j as f64 - self.y);
        let m = self.cells((dx * dx + dy * dy).sqrt(), refine);
        match self.profile {
            Profile::Gaussian => {
                let sigma = self.fwhm / FWHM_PER_SIGMA;
                gauss_1d(dx, sigma, m) * gauss_1d(dy, sigma, m)
            }
            Profile::Moffat(beta) => {
                let alpha = self.fwhm / (2.0 * (2f64.powf(1.0 / beta) - 1.0).sqrt());
                let norm = (beta - 1.0) / (std::f64::consts::PI * alpha * alpha);
                let h = 1.0 / m as f64;
                let mut sum = 0.0;
                for cy in 0..m {
                    let y0 = dy - 0.5 + h * (cy as f64 + 0.5);
                    for (ny, wy) in GL_NODES.iter().zip(GL_WEIGHTS) {
                        let v = y0 + 0.5 * h * ny;
                        for cx in 0..m {
                            let x0 = dx - 0.5 + h * (cx as f64 + 0.5);
                            for (nx, wx) in GL_NODES.iter().zip(GL_WEIGHTS) {
                                let u = x0 + 0.5 * h * nx;
                                let q = 1.0 + (u * u + v * v) / (alpha * alpha);
                                sum += wx * wy * moffat_power(q, beta);
                            }
                        }
                    }
                }
                norm * sum * 0.25 * h * h
            }
        }
    }
}

/// `q^(−β)`: for the two β of the tests, by products and a square root (the same value, a few
/// times faster than `powf`, which the calibration's 270 000 stars feel); else `powf`.
fn moffat_power(q: f64, beta: f64) -> f64 {
    if beta == 2.5 {
        1.0 / (q * q * q.sqrt())
    } else if beta == 4.0 {
        let q2 = q * q;
        1.0 / (q2 * q2)
    } else {
        q.powf(-beta)
    }
}

/// `∫_{d−½}^{d+½} N(u; 0, σ²) du` by composite Gauss-Legendre on m cells.
fn gauss_1d(d: f64, sigma: f64, m: usize) -> f64 {
    let h = 1.0 / m as f64;
    let norm = 1.0 / (sigma * std::f64::consts::TAU.sqrt());
    let mut sum = 0.0;
    for c in 0..m {
        let u0 = d - 0.5 + h * (c as f64 + 0.5);
        for (n, w) in GL_NODES.iter().zip(GL_WEIGHTS) {
            let u = (u0 + 0.5 * h * n) / sigma;
            sum += w * (-0.5 * u * u).exp();
        }
    }
    norm * sum * 0.5 * h
}

/// A scene: stars on a flat sky in a window.
pub struct Scene {
    pub width: usize,
    pub height: usize,
    pub sky: f64,
    pub stars: Vec<Truth>,
}

impl Scene {
    /// The expected value of every pixel above the black level, ADU, row by row.
    pub fn expected(&self) -> Vec<f64> {
        let mut e = vec![self.sky; self.width * self.height];
        for star in &self.stars {
            for j in 0..self.height {
                for i in 0..self.width {
                    e[j * self.width + i] += star.flux * star.pixel(i, j, 1);
                }
            }
        }
        e
    }

    /// The raw pixels: with the noise when `rng` is given, else the expected value rounded.
    pub fn render(&self, rng: Option<&mut Rng>) -> Vec<u16> {
        let expected = self.expected();
        quantize(&expected, rng)
    }
}

/// From the expected values above the black, the raw codes (noisy when `rng` is given).
pub fn quantize(expected: &[f64], mut rng: Option<&mut Rng>) -> Vec<u16> {
    expected
        .iter()
        .map(|&e| {
            let adu = match rng.as_deref_mut() {
                Some(r) => {
                    let electrons = r.poisson(e.max(0.0) * SENSOR.gain);
                    (electrons + SENSOR.read_noise * r.normal()) / SENSOR.gain
                }
                None => e,
            };
            (SENSOR.black + adu).round().clamp(0.0, SENSOR.saturation) as u16
        })
        .collect()
}

/// How much wider than its true FWHM the fitted Gaussian of a profile can be (measured: a Moffat
/// of β = 2.5 fits up to 1.45 times wider at 1.2 px, `tests/measure.rs`).
pub fn widening(profile: Profile) -> f64 {
    match profile {
        Profile::Gaussian => 1.0,
        Profile::Moffat(_) => 1.5,
    }
}

/// The odd window side for a star of this FWHM and profile, its centre within half a pixel of
/// the window's centre: its support (`SUPPORT_FWHM` = 1.5 fitted FWHM) inside the frame, and one
/// pixel more on each side for the noise of the fitted FWHM at low SNR (else the edge flag would
/// select the stars by their fitted width). A Gaussian of 1.5 px gets 11 × 11.
pub fn side(fwhm: f64, profile: Profile) -> usize {
    let half = (2.0 + 1.5 * widening(profile) * fwhm + 0.5).ceil() as usize;
    2 * half + 1
}

/// The noise-equivalent area of a profile on the pixels, `(Σ p)²/Σ p²` (px), the star centred on
/// a pixel of a window of this side: the area the SNR of an optimal measurement counts.
pub fn equivalent_area(fwhm: f64, profile: Profile, side: usize) -> f64 {
    let mid = ((side - 1) / 2) as f64;
    let t = Truth {
        x: mid,
        y: mid,
        flux: 1.0,
        fwhm,
        profile,
    };
    let (mut s, mut s2) = (0.0, 0.0);
    for j in 0..side {
        for i in 0..side {
            let p = t.pixel(i, j, 1);
            s += p;
            s2 += p * p;
        }
    }
    s * s / s2
}

/// The flux (ADU) whose SNR is `snr` by Simonetti's formula on the test sky,
/// `S = F/√(F/g + n·V_bg·(1 + n/n_bg))`, n the profile's own noise-equivalent area on the pixels
/// (not the model's: a Moffat of the same FWHM spreads over twice the area), n_bg the frame.
pub fn flux_for_snr(snr: f64, fwhm: f64, profile: Profile, side: usize) -> f64 {
    let n = equivalent_area(fwhm, profile, side);
    let n_bg = (4 * side - 4) as f64;
    let read = SENSOR.read_noise / SENSOR.gain;
    let v = SKY / SENSOR.gain + read * read + 1.0 / 12.0;
    let k = n * v * (1.0 + n / n_bg);
    let s2 = snr * snr;
    let g = SENSOR.gain;
    0.5 * (s2 / g + (s2 * s2 / (g * g) + 4.0 * s2 * k).sqrt())
}

pub fn centroider(max_side: usize) -> Centroider {
    Centroider::new(Config::new(SENSOR, max_side, max_side)).expect("a valid configuration")
}

pub fn window(pixels: &[u16], side: usize) -> Window<'_> {
    Window {
        pixels,
        width: side,
        height: side,
        stride: side,
        origin: [0, 0],
    }
}

/// Measures the star of a square window, the guess its centre pixel.
pub fn measure(c: &mut Centroider, pixels: &[u16], side: usize, fwhm: Option<f64>) -> Star {
    let mid = ((side - 1) / 2) as f64;
    c.measure(
        &window(pixels, side),
        &Guess {
            position: [mid, mid],
            fwhm,
        },
    )
    .expect("a valid window")
}

/// The reference barycentre with threshold (PHD2's), in the window's coordinates.
pub fn threshold_barycentre(pixels: &[u16], side: usize) -> [f64; 2] {
    let at = |i: usize, j: usize| f64::from(pixels[j * side + i]) - SENSOR.black;
    let mut frame = 0.0;
    let mut n = 0.0;
    for k in 0..side {
        for &(i, j) in &[(k, 0), (k, side - 1)] {
            frame += at(i, j);
            n += 1.0;
        }
    }
    for k in 1..side - 1 {
        for &(i, j) in &[(0, k), (side - 1, k)] {
            frame += at(i, j);
            n += 1.0;
        }
    }
    let bg = frame / n;
    let read = SENSOR.read_noise / SENSOR.gain;
    let sigma = (bg.max(0.0) / SENSOR.gain + read * read + 1.0 / 12.0).sqrt();
    let threshold = bg + 3.0 * sigma;
    let (mut sx, mut sy, mut s) = (0.0, 0.0, 0.0);
    for j in 0..side {
        for i in 0..side {
            let v = at(i, j);
            if v >= threshold {
                let d = v - bg;
                sx += d * i as f64;
                sy += d * j as f64;
                s += d;
            }
        }
    }
    [sx / s, sy / s]
}

/// The whitened error `L⁻¹·(estimate − truth)`, C = L·Lᵀ the star's covariance.
pub fn whitened(star: &Star, truth: [f64; 2]) -> [f64; 2] {
    let c = star.covariance;
    let l11 = c[0][0].sqrt();
    let l21 = c[1][0] / l11;
    let l22 = (c[1][1] - l21 * l21).sqrt();
    let e = [star.position[0] - truth[0], star.position[1] - truth[1]];
    let z1 = e[0] / l11;
    [z1, (e[1] - l21 * z1) / l22]
}

/// The mean, the variance (n − 1) and the excess kurtosis of a sample.
pub fn moments(z: &[f64]) -> (f64, f64, f64) {
    let n = z.len() as f64;
    let mean = z.iter().sum::<f64>() / n;
    let m2 = z.iter().map(|v| (v - mean) * (v - mean)).sum::<f64>();
    let m4 = z.iter().map(|v| (v - mean).powi(4)).sum::<f64>();
    let var = m2 / (n - 1.0);
    let kurtosis = n * m4 / (m2 * m2) - 3.0;
    (mean, var, kurtosis)
}

/// The flags of a sample, counted: saturated, edge, faint, not converged, neighbour.
pub fn count_flags(counts: &mut [usize; 5], star: &Star) {
    let f = star.flags;
    for (k, raised) in [f.saturated, f.edge, f.faint, f.not_converged, f.neighbour]
        .into_iter()
        .enumerate()
    {
        counts[k] += usize::from(raised);
    }
}

/// No flag but, perhaps, `neighbour`: the star's numbers are those of a fit that converged inside
/// its window, unsaturated and bright enough; `neighbour` alone says « maybe in the way », and on
/// an isolated star it is a false alarm of the neighbour test, whose numbers stay the star's
/// (#313, the architect's decision 4).
pub fn measured(star: &Star) -> bool {
    let mut others = star.flags;
    others.neighbour = false;
    others.none()
}

/// What a cell of the calibration measures.
pub struct Calibration {
    pub drawn: usize,
    /// The stars without a flag other than `neighbour` (`measured`), which every number below is
    /// taken on.
    pub measured: usize,
    pub flags: [usize; 5],
    /// The whitened position errors, two per measured star: their mean, variance and excess
    /// kurtosis.
    pub mean: f64,
    pub variance: f64,
    pub kurtosis: f64,
    /// `(F̂ − F)/σ_F`.
    pub flux_mean: f64,
    pub flux_variance: f64,
    /// The mean of `F̂/F`.
    pub flux_ratio: f64,
    /// The fitted FWHM, px: its mean and its standard deviation.
    pub fwhm: f64,
    pub fwhm_sd: f64,
}

/// `n` stars of this profile, FWHM and SNR, each centred uniformly within half a pixel of its
/// window's centre, with its own noise; measured with no expected FWHM.
pub fn calibration(profile: Profile, fwhm: f64, snr: f64, n: usize, seed: u64) -> Calibration {
    let s = side(fwhm, profile);
    let mut c = centroider(s);
    let mut rng = Rng::new(seed);
    let flux = flux_for_snr(snr, fwhm, profile, s);
    let mid = ((s - 1) / 2) as f64;
    let (mut z, mut zf, mut ratio, mut fw) = (vec![], vec![], vec![], vec![]);
    let mut flags = [0; 5];
    for _ in 0..n {
        let t = Truth {
            x: mid + rng.range(-0.5, 0.5),
            y: mid + rng.range(-0.5, 0.5),
            flux,
            fwhm,
            profile,
        };
        let scene = Scene {
            width: s,
            height: s,
            sky: SKY,
            stars: vec![t],
        };
        let pixels = scene.render(Some(&mut rng));
        let star = measure(&mut c, &pixels, s, None);
        count_flags(&mut flags, &star);
        if !measured(&star) {
            continue;
        }
        let w = whitened(&star, [t.x, t.y]);
        z.extend(w);
        zf.push((star.flux - flux) / star.flux_sigma);
        ratio.push(star.flux / flux);
        fw.push(star.fwhm);
    }
    let (mean, variance, kurtosis) = moments(&z);
    let (flux_mean, flux_variance, _) = moments(&zf);
    let (fwhm_mean, fwhm_variance, _) = moments(&fw);
    Calibration {
        drawn: n,
        measured: zf.len(),
        flags,
        mean,
        variance,
        kurtosis,
        flux_mean,
        flux_variance,
        flux_ratio: ratio.iter().sum::<f64>() / ratio.len() as f64,
        fwhm: fwhm_mean,
        fwhm_sd: fwhm_variance.sqrt(),
    }
}

/// The phase bias of a profile on a grid of `grid × grid` phases of the centre within a pixel,
/// the flux of `snr`: with no noise (`draws == 0`, the expected values rounded to the ADC's codes)
/// or as the mean error of `draws` noisy images per phase. In x (y is the same by symmetry).
pub struct PhaseBias {
    /// RMS and largest |bias| over the phases, px.
    pub rms: f64,
    pub max: f64,
    /// The statistical σ of the position at that SNR: the crate's, of the noiseless image of each
    /// phase, RMS over the phases, px.
    pub sigma: f64,
    /// The same of the reference barycentre with threshold, on the same images.
    pub threshold_rms: f64,
    pub threshold_max: f64,
    /// With noise, the RMS is estimated without the noise of the mean (mean² − variance/k per
    /// phase); the noise of a phase's mean, σ/√k, is the floor under which a bias is not resolved.
    /// The largest |bias| is the largest |mean|, floor included.
    pub floor: f64,
    /// The images whose fit did not converge, left out.
    pub skipped: usize,
    /// With noise, the total RMS error (bias and noise) of the fit and of the reference over
    /// every image: where the noise turns the reference's bias into noise (annex B § 1.3), the
    /// comparison that remains.
    pub total: f64,
    pub threshold_total: f64,
}

pub fn phase_bias(profile: Profile, fwhm: f64, snr: f64, grid: usize, draws: usize) -> PhaseBias {
    let s = side(fwhm, profile);
    let mut c = centroider(s);
    let flux = flux_for_snr(snr, fwhm, profile, s);
    let mid = ((s - 1) / 2) as f64;
    let mut rng = Rng::new(0xB1A5 + grid as u64);
    let (mut b2, mut bmax, mut t2, mut tmax, mut var) = (0.0, 0.0f64, 0.0, 0.0f64, 0.0);
    let (mut skipped, mut used) = (0, 0.0);
    let (mut all2, mut all_t2, mut images) = (0.0, 0.0, 0.0);
    for a in 0..grid {
        for b in 0..grid {
            let px = (a as f64 + 0.5) / grid as f64 - 0.5;
            let py = (b as f64 + 0.5) / grid as f64 - 0.5;
            let t = Truth {
                x: mid + px,
                y: mid + py,
                flux,
                fwhm,
                profile,
            };
            let expected = Scene {
                width: s,
                height: s,
                sky: SKY,
                stars: vec![t],
            }
            .expected();
            // σ: the noiseless fit's at this phase — the information of the expected image.
            let clean = measure(&mut c, &quantize(&expected, None), s, None);
            var += clean.covariance[0][0];
            // Per phase: the mean error and, with noise, its unbiased square
            // (mean² − variance/k), for the fit and for the reference.
            let (mut e, mut e2, mut et, mut et2, mut k) = (0.0, 0.0, 0.0, 0.0, 0usize);
            for _ in 0..draws.max(1) {
                let pixels = quantize(&expected, (draws > 0).then_some(&mut rng));
                let star = measure(&mut c, &pixels, s, None);
                if star.flags.not_converged {
                    skipped += 1;
                    continue;
                }
                let d = star.position[0] - t.x;
                let dt = threshold_barycentre(&pixels, s)[0] - t.x;
                e += d;
                e2 += d * d;
                et += dt;
                et2 += dt * dt;
                k += 1;
            }
            if k == 0 {
                continue;
            }
            used += 1.0;
            let kf = k as f64;
            all2 += e2;
            all_t2 += et2;
            images += kf;
            let square = |sum: f64, sum2: f64| {
                let m = sum / kf;
                if k > 1 {
                    m * m - (sum2 / kf - m * m) / (kf - 1.0)
                } else {
                    m * m
                }
            };
            b2 += square(e, e2);
            bmax = bmax.max((e / kf).abs());
            t2 += square(et, et2);
            tmax = tmax.max((et / kf).abs());
        }
    }
    let n = used;
    let sigma = (var / (grid * grid) as f64).sqrt();
    PhaseBias {
        rms: (b2 / n).max(0.0).sqrt(),
        max: bmax,
        sigma,
        threshold_rms: (t2 / n).max(0.0).sqrt(),
        threshold_max: tmax,
        floor: if draws > 0 {
            (var / n).sqrt() / (draws as f64).sqrt()
        } else {
            0.0
        },
        skipped,
        total: (all2 / images).sqrt(),
        threshold_total: (all_t2 / images).sqrt(),
    }
}
