// SOURCE: cyclops — 4_Firmware/centroid/src/neighbour.rs, a neighbour in the way, by light rising outwards
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active
// REVISED: 2026-10-21, #313: the measured false alarms of the new calibration

//! A neighbour is seen as **light rising outwards**, whatever the profile: around the fitted
//! centre, the pixels inside the frame are grouped by sector (8 of 45°) and by ring (1 px wide);
//! in a sector, the mean excess of an outer ring may not exceed the mean excess of a ring at least
//! three rings further in by more than 5 times the standard deviation of their difference.
//!
//! Why it holds for any star whose profile does not increase with the radius (a Gaussian, a
//! Moffat, an elongated or defocused star — not a neighbour): every point of a pixel is within
//! `√2/2` of its centre, so a pixel whose centre is at r carries at least `f(r + 0.71)` and at most
//! `f(r − 0.71)`. Two rings three apart hold centres more than 2 px apart: the outer pixel's light
//! is at most the inner one's, with 0.29 px to spare for the error of the fitted centre.
//!
//! The variance of a ring's mean is the noise model at each pixel's value, summed over the ring
//! and divided by its count squared; the background's error is common to both rings and cancels.
//! At 5σ a comparison fails once in 3.5·10⁶; R rings make `8·(R − 3)·(R − 2)/2` of them — 1224
//! for the 20 rings of a 15 × 15 window, a false alarm in 2900 stars at most if they were
//! independent (they are not, which lowers it). Measured: 1 in the 270 000 isolated stars of the
//! calibration (`tests/calibration.rs` bounds the count of each cell by that rate, #313). A star
//! flagged so keeps its numbers: the flag says « maybe in the way », not « wrong ».

use crate::{Noise, Pixels};

const SECTORS: usize = 8;
const GAP: usize = 3;
const SIGNIFICANCE: f64 = 5.0;

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Cell {
    sum: f64,
    variance: f64,
    count: u32,
}

/// The rings of a window: from its centre to the farthest corner of its inside, plus one.
fn rings(width: usize, height: usize) -> usize {
    let (nx, ny) = ((width - 2) as f64, (height - 2) as f64);
    (nx * nx + ny * ny).sqrt().ceil() as usize + 1
}

/// The cells a `Centroider` needs for its largest window.
pub(crate) fn cells(width: usize, height: usize) -> usize {
    SECTORS * rings(width, height)
}

/// True when light rises outwards around `centre`.
pub(crate) fn rises(
    pixels: &Pixels<'_>,
    background: f64,
    noise: &Noise,
    centre: [f64; 2],
    cells: &mut [Cell],
) -> bool {
    if !centre[0].is_finite() || !centre[1].is_finite() {
        return false;
    }
    let (w, h) = (pixels.width, pixels.height);
    let n = rings(w, h);
    let cells = &mut cells[..SECTORS * n];
    cells.fill(Cell::default());
    for j in 1..h - 1 {
        for i in 1..w - 1 {
            let (dx, dy) = (i as f64 - centre[0], j as f64 - centre[1]);
            let r = (dx * dx + dy * dy).sqrt();
            let ring = (r as usize).min(n - 1);
            let turn = (dy.atan2(dx) + std::f64::consts::PI) / std::f64::consts::TAU;
            let sector = ((turn * SECTORS as f64) as usize).min(SECTORS - 1);
            let d = pixels.at(i, j);
            let cell = &mut cells[sector * n + ring];
            cell.sum += d - background;
            cell.variance += noise.variance(d);
            cell.count += 1;
        }
    }
    for sector in cells.chunks_exact(n) {
        for outer in GAP..n {
            let o = sector[outer];
            if o.count == 0 {
                continue;
            }
            let no = f64::from(o.count);
            let (mean_o, var_o) = (o.sum / no, o.variance / (no * no));
            for inner in sector[..=outer - GAP].iter().filter(|c| c.count > 0) {
                let ni = f64::from(inner.count);
                let (mean_i, var_i) = (inner.sum / ni, inner.variance / (ni * ni));
                if mean_o - mean_i > SIGNIFICANCE * (var_o + var_i).sqrt() {
                    return true;
                }
            }
        }
    }
    false
}
