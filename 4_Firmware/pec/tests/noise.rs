// SOURCE: cyclops — 4_Firmware/pec/tests/noise.rs, no line beyond the false-alarm rate in noise
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! On samples without lines, a search finds one at most as often as the false-alarm level
//! announces: the level is an upper bound of the probability of a false line (`README.md`,
//! « Significance »). Counted as a false detection: any significant line, reported or not
//! (`too_long`, `folded`).

mod common;

use common::*;
use cyclops_pec::{Band, Lines, search};

const SEEDS: u64 = 400;

fn detections(runs: &[Lines]) -> usize {
    runs.iter()
        .filter(|r| !r.lines.is_empty() || r.too_long > 0 || r.folded > 0)
        .count()
}

/// The binomial's mean plus 4 of its standard deviations: the most false detections `seeds`
/// draws may give at the rate `level` but for a chance of 3e-5.
fn bound(level: f64, seeds: u64) -> f64 {
    let n = seeds as f64;
    level * n + 4.0 * (level * (1.0 - level) * n).sqrt()
}

fn run(drift: [f64; 3], level: f64, first_seed: u64) -> Vec<Lines> {
    let (phi, pattern) = sampling(2000, 6.0);
    per_seed(first_seed..first_seed + SEEDS, |seed| {
        let samples = axis(&phi, &pattern, &[], drift, 3.0 * ARCSEC, seed);
        search(
            &samples,
            Band {
                min: 0.001,
                max: 100.0,
            },
            level,
        )
        .expect("a valid search")
    })
}

/// Pure white noise: at the level 0.1, and at 0.01 on other seeds.
#[test]
fn pure_noise_gives_no_line_beyond_the_false_alarm_rate() {
    for (level, first_seed) in [(0.1, 10_000), (0.01, 20_000)] {
        let runs = run([0.0; 3], level, first_seed);
        let found = detections(&runs);
        assert!(
            found as f64 <= bound(level, SEEDS),
            "level {level}: {found} false detections over {SEEDS} seeds"
        );
    }
}

/// White noise under a strong quadratic drift (1000″ of offset, 300″ of slope and 100″ of
/// curvature over the span): fitted with the lines, it makes no low line.
#[test]
fn a_drift_makes_no_line() {
    let level = 0.1;
    let (phi, _) = sampling(2000, 6.0);
    let half = 0.5
        * (phi.iter().fold(f64::NEG_INFINITY, |a, &b| a.max(b))
            - phi.iter().fold(f64::INFINITY, |a, &b| a.min(b)));
    let drift = [
        1000.0 * ARCSEC,
        300.0 * ARCSEC / half,
        100.0 * ARCSEC / (half * half),
    ];
    let runs = run(drift, level, 30_000);
    let found = detections(&runs);
    assert!(
        found as f64 <= bound(level, SEEDS),
        "{found} false detections over {SEEDS} seeds"
    );
}

/// The σ given are half the truth: the search measures their scale (`sigma_scale` ≈ 2, within 4
/// standard deviations of √(χ²/ν), 2/√(2ν) with ν ≈ 2000) and its significance rests on the
/// residuals, not on the σ given: still no line beyond the rate.
#[test]
fn understated_sigma_are_measured_and_make_no_line() {
    let level = 0.1;
    let (phi, pattern) = sampling(2000, 6.0);
    let runs = per_seed(40_000..40_000 + SEEDS, |seed| {
        let mut samples = axis(&phi, &pattern, &[], [0.0; 3], 3.0 * ARCSEC, seed);
        for s in samples.iter_mut() {
            s.sigma *= 0.5;
        }
        search(
            &samples,
            Band {
                min: 0.001,
                max: 100.0,
            },
            level,
        )
        .expect("a valid search")
    });
    for r in &runs {
        assert!((r.sigma_scale - 2.0).abs() < 4.0 * 2.0 / (2.0f64 * 2000.0).sqrt());
    }
    let found = detections(&runs);
    assert!(
        found as f64 <= bound(level, SEEDS),
        "{found} false detections over {SEEDS} seeds"
    );
}
