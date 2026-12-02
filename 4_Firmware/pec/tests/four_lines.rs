// SOURCE: cyclops — 4_Firmware/pec/tests/four_lines.rs, four known lines found within their uncertainties
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! Four lines of a 200-step motor's axis — the full step (k = 200), the electrical period
//! (k = 50), a stage at a non-integer ratio (k = 23.37) and a stage after the motor (k = 0.45) —
//! with a quadratic drift and white noise of varying σ, on an irregular sampling (speed varying by
//! ±40 %, a stop, a reversal, gaps), over 8 motor turns. Each seed is a new draw of the noise.

mod common;

use common::*;
use cyclops_pec::{Band, Lines, search};
use std::f64::consts::PI;

const SEEDS: u64 = 100;
const FALSE_ALARM: f64 = 0.01;
const TURNS: f64 = 8.0;

fn truth() -> [TrueLine; 4] {
    [
        TrueLine {
            k: 0.45,
            amplitude: 30.0 * ARCSEC,
            phase: 0.7,
        },
        TrueLine {
            k: 23.37,
            amplitude: 5.0 * ARCSEC,
            phase: -2.1,
        },
        TrueLine {
            k: 50.0,
            amplitude: 8.0 * ARCSEC,
            phase: 1.9,
        },
        TrueLine {
            k: 200.0,
            amplitude: 20.0 * ARCSEC,
            phase: -0.4,
        },
    ]
}

/// Every k is found closer than the resolution, the amplitudes and phases (and the k) deviate from
/// the truth as their announced uncertainties say — the normalised deviations over all seeds are
/// standard normal, within the tolerance their number gives — and no line is added beyond the
/// false-alarm rate. The drift (200″ over the span) makes no line: it is the trend's.
#[test]
fn four_lines_are_found_within_their_uncertainties() {
    let (phi, pattern) = sampling(4000, TURNS);
    let truth = truth();
    let drift = [100.0 * ARCSEC, 4.0 * ARCSEC, 0.2 * ARCSEC];
    let runs: Vec<(Lines, f64)> = per_seed(0..SEEDS, |seed| {
        let samples = axis(&phi, &pattern, &truth, drift, 3.0 * ARCSEC, seed);
        let lines = search(
            &samples,
            Band {
                min: 0.001,
                max: 250.0,
            },
            FALSE_ALARM,
        )
        .expect("a valid search");
        (lines, weighted_mean_phi(&samples))
    });

    let (mut dk, mut da, mut dpsi) = (Vec::new(), Vec::new(), Vec::new());
    let mut per_line = vec![Vec::new(); truth.len()];
    let mut extra = 0;
    for (seed, (found, phi_ref)) in runs.iter().enumerate() {
        let resolution = 2.0 * PI / (TURNS * 2.0 * PI);
        assert!((found.resolution - resolution).abs() < 1e-9 * resolution);
        assert!((found.phi_ref - phi_ref).abs() < 1e-9 * phi_ref.abs());
        assert!(!found.capped && found.too_long == 0 && found.folded == 0);
        for (i, t) in truth.iter().enumerate() {
            let matching: Vec<_> = found
                .lines
                .iter()
                .filter(|l| (l.k - t.k).abs() < found.resolution)
                .collect();
            assert_eq!(matching.len(), 1, "seed {seed}, k = {}: {matching:?}", t.k);
            let l = matching[0];
            // A line marked unresolved is a second line seen next to it: a false detection,
            // counted with the extra lines.
            extra += usize::from(l.unresolved);
            assert!(l.false_alarm <= FALSE_ALARM);
            // The truth's phase carried to phi_ref: A·sin(kφ + ψ) = A·sin(k(φ − φ_ref) + ψ + kφ_ref).
            let phase = t.phase + t.k * phi_ref;
            let d = [
                (l.k - t.k) / l.k_sigma,
                (l.amplitude - t.amplitude) / l.amplitude_sigma,
                angle_diff(l.phase, phase) / l.phase_sigma,
            ];
            dk.push(d[0]);
            da.push(d[1]);
            dpsi.push(d[2]);
            per_line[i].extend_from_slice(&d);
        }
        extra += found.lines.len() - truth.len();
    }
    assert_standard_normal("k", &dk);
    assert_standard_normal("amplitude", &da);
    assert_standard_normal("phase", &dpsi);
    for (t, d) in truth.iter().zip(&per_line) {
        assert_standard_normal(&format!("line k = {}", t.k), d);
    }
    // Extra lines in the noise, and lines marked unresolved (a second line found next to one of
    // the truth's): at most FALSE_ALARM per seed on average; the bound is the mean of the
    // binomial plus 4 of its standard deviations.
    let n = SEEDS as f64;
    let bound = FALSE_ALARM * n + 4.0 * (FALSE_ALARM * (1.0 - FALSE_ALARM) * n).sqrt();
    assert!(
        extra as f64 <= bound,
        "{extra} extra or unresolved lines over {SEEDS} seeds"
    );
    // The σ given are the truth: their measured scale is 1, within the dispersion of a χ² of
    // ν ≈ 4000 degrees of freedom (σ of √(χ²/ν) ≈ 1/√(2ν) = 0.011), 4 of them.
    for (found, _) in &runs {
        assert!(
            (found.sigma_scale - 1.0).abs() < 0.045,
            "{}",
            found.sigma_scale
        );
    }
}
