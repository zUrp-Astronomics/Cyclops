// SOURCE: cyclops — 4_Firmware/centroid/src/background.rs, the local background, on the window's frame
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! The local background: the sigma-clipped mean of the window's **frame**, its outer ring of
//! pixels — the idea of PHD2's `Star::Find` (an annulus around the star, sigma-clipped), which this
//! brief takes; the clipping is this crate's own, for the reason below. PHD2's notice is kept in
//! the README, § PHD2.
//!
//! PHD2 clips at 2σ around the mean, σ the sample's standard deviation, and stops when the mean
//! moves by less than 0.5 ADU. On a frame of a few dozen pixels, a neighbour of a few bright
//! pixels inflates that σ itself (three pixels at 100 σ in 32 give a sample σ of about 30 σ), and
//! the clipping keeps what it should reject. Here:
//! - the start is the **median** of the frame, which a minority of bright pixels does not move;
//! - the width is **3 σ of the noise model** at the current level (`Noise::variance`), known from
//!   the sensor, not measured on the contaminated sample: a clean frame keeps 99.7 % of its pixels;
//! - the mean of the kept pixels is the new level; it repeats until the level no longer changes
//!   (bit for bit), at most 9 times (PHD2's bound).
//!
//! When fewer than half of the frame are kept, something other than the sky covers it (a crowded
//! field, a gradient): the star is flagged `neighbour`.

use crate::{Noise, Pixels};

pub(crate) struct Background {
    /// ADU per pixel, above the black level.
    pub(crate) level: f64,
    /// The pixels the level is the mean of (≥ 1).
    pub(crate) kept: usize,
    /// Fewer than half of the frame kept.
    pub(crate) crowded: bool,
}

const CLIP: f64 = 3.0;
const ITERATIONS: usize = 9;

/// The frame's pixels into `scratch` (whose length is at least `2·(width + height)`), then the
/// clipped mean.
pub(crate) fn estimate(pixels: &Pixels<'_>, noise: &Noise, scratch: &mut [f64]) -> Background {
    let (w, h) = (pixels.width, pixels.height);
    let mut n = 0;
    for i in 0..w {
        scratch[n] = pixels.at(i, 0);
        scratch[n + 1] = pixels.at(i, h - 1);
        n += 2;
    }
    for j in 1..h - 1 {
        scratch[n] = pixels.at(0, j);
        scratch[n + 1] = pixels.at(w - 1, j);
        n += 2;
    }
    let frame = &mut scratch[..n];
    frame.sort_unstable_by(f64::total_cmp);
    let mut level = if n % 2 == 1 {
        frame[n / 2]
    } else {
        0.5 * (frame[n / 2 - 1] + frame[n / 2])
    };
    let mut kept = n;
    for _ in 0..ITERATIONS {
        let width = CLIP * noise.variance(level).sqrt();
        let (mut sum, mut count) = (0.0, 0usize);
        for &v in frame.iter() {
            if (v - level).abs() <= width {
                sum += v;
                count += 1;
            }
        }
        if count == 0 {
            // Nothing within 3 σ of the median: no sky to speak of. The median stands.
            kept = n;
            return Background {
                level,
                kept,
                crowded: true,
            };
        }
        let next = sum / count as f64;
        kept = count;
        if next == level {
            break;
        }
        level = next;
    }
    Background {
        level,
        kept,
        crowded: 2 * kept < n,
    }
}
