// SOURCE: cyclops — 4_Firmware/pec/tests/limits.rs, what the data cannot tell, and the crate says
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! The limits of a search, each on a truth built to cross it: two lines closer than the
//! resolution, a line longer than the data, a line beyond the sampling's alias limit, more lines
//! than the search fits, a band the mesh cannot hold.

mod common;

use common::*;
use cyclops_pec::{Band, Error, Lines, MAX_LINES, MAX_MESH, search};
use std::f64::consts::PI;

const FALSE_ALARM: f64 = 0.01;

fn band(min: f64, max: f64) -> Band {
    Band { min, max }
}

fn found(lines: &[TrueLine], n: usize, turns: f64, band: Band, seed: u64) -> Lines {
    let (phi, pattern) = sampling(n, turns);
    let samples = axis(&phi, &pattern, lines, [0.0; 3], 3.0 * ARCSEC, seed);
    search(&samples, band, FALSE_ALARM).expect("a valid search")
}

/// Two lines of 20″, 0.3 resolution apart, on 8 seeds, in quadrature and in phase at phi_ref:
/// always reported as one line, between them, marked unresolved. The search finds the second line
/// next to the first in both cases. In phase, what one line misses is about 2×10² in χ²: the
/// envelope sags by 11 % at the ends of the span, a residual of about 0.9″ rms against σ of 3 to
/// 4.8″ over 4000 samples. The two lines are kept, though each alone looks insignificant by its
/// Wald statistic since they trade their coefficients (`finish` does not prune a line of a pair).
#[test]
fn two_lines_under_the_resolution_are_one_line() {
    let (phi, pattern) = sampling(4000, 8.0);
    let resolution = 1.0 / 8.0;
    let (k1, k2) = (30.0, 30.0 + 0.3 * resolution);
    for seed in 0..8u64 {
        for quadrature in [true, false] {
            // The relative phase at phi_ref is set from the samples' weighted mean of φ, which the
            // noise does not change.
            let probe = axis(&phi, &pattern, &[], [0.0; 3], 3.0 * ARCSEC, seed);
            let phi_ref = weighted_mean_phi(&probe);
            let psi1 = 0.4 * seed as f64;
            let relative = if quadrature { PI / 2.0 } else { 0.0 };
            let psi2 = psi1 + k1 * phi_ref - k2 * phi_ref + relative;
            let truth = [
                TrueLine {
                    k: k1,
                    amplitude: 20.0 * ARCSEC,
                    phase: psi1,
                },
                TrueLine {
                    k: k2,
                    amplitude: 20.0 * ARCSEC,
                    phase: psi2,
                },
            ];
            let samples = axis(&phi, &pattern, &truth, [0.0; 3], 3.0 * ARCSEC, seed);
            let r = search(&samples, band(0.001, 250.0), FALSE_ALARM).expect("a valid search");
            assert_eq!(r.lines.len(), 1, "seed {seed}: {:?}", r.lines);
            let l = r.lines[0];
            assert!((l.k - 0.5 * (k1 + k2)).abs() < r.resolution, "{l:?}");
            assert!(l.unresolved, "seed {seed}, quadrature {quadrature}: {l:?}");
        }
    }
}

/// Two lines two resolutions apart are resolved: both reported, neither marked.
#[test]
fn two_lines_two_resolutions_apart_are_two_lines() {
    let resolution = 1.0 / 8.0;
    let truth = [
        TrueLine {
            k: 30.0,
            amplitude: 20.0 * ARCSEC,
            phase: 0.3,
        },
        TrueLine {
            k: 30.0 + 2.0 * resolution,
            amplitude: 20.0 * ARCSEC,
            phase: 1.9,
        },
    ];
    for seed in 0..4 {
        let r = found(&truth, 4000, 8.0, band(0.001, 250.0), seed);
        assert_eq!(r.lines.len(), 2, "seed {seed}: {:?}", r.lines);
        for (l, t) in r.lines.iter().zip(&truth) {
            assert!(!l.unresolved);
            assert!((l.k - t.k).abs() < 5.0 * l.k_sigma, "{l:?}");
        }
    }
}

/// A line whose period exceeds the span of φ — 3.3, 2 and 1.25 spans, strong — is not reported:
/// the band reported starts at two cycles over the span, and what the trend does not absorb of the
/// long line is fitted below it and counted in `too_long`, so that it leaks into no line above.
/// Nothing of it is left in the residual: the σ's scale is 1, within 4 standard deviations of
/// √(χ²/ν) (1/√(2ν), ν ≈ 4000).
#[test]
fn a_line_longer_than_the_data_is_not_a_line() {
    let resolution = 1.0 / 8.0;
    for (cycles, amplitude) in [(0.5, 30.0), (0.8, 10.0), (0.3, 30.0)] {
        for seed in 0..3 {
            let truth = [TrueLine {
                k: cycles * resolution,
                amplitude: amplitude * ARCSEC,
                phase: 0.3 + seed as f64,
            }];
            let r = found(&truth, 4000, 8.0, band(0.001, 250.0), seed);
            assert!((r.reported.min - 2.0 * r.resolution).abs() < 1e-12);
            assert!((r.searched.min - r.resolution).abs() < 1e-12);
            assert!(
                r.lines.is_empty(),
                "{cycles} cycles, seed {seed}: {:?}",
                r.lines
            );
            assert!(
                (r.sigma_scale - 1.0).abs() < 4.0 / (2.0f64 * 4000.0).sqrt(),
                "{cycles} cycles, seed {seed}: {}",
                r.sigma_scale
            );
        }
    }
}

/// A strong line at k = 200 on a sampling that sees up to k ≈ 105 only: not reported, counted in
/// `folded`, and it leaves no alias in the band: the scan goes up to the band's top, finds it
/// there and fits it.
#[test]
fn a_line_beyond_the_alias_limit_is_not_reported() {
    let truth = [TrueLine {
        k: 200.0,
        amplitude: 20.0 * ARCSEC,
        phase: 0.3,
    }];
    for seed in 0..3 {
        let r = found(&truth, 1500, 8.0, band(0.001, 250.0), seed);
        assert!(r.alias_limit < 150.0, "{}", r.alias_limit);
        assert_eq!(r.reported.max, r.alias_limit);
        assert_eq!(r.searched.max, 250.0);
        assert!(r.lines.is_empty(), "seed {seed}: {:?}", r.lines);
        assert_eq!(r.folded, 1);
    }
}

/// More significant lines than the search fits: it stops at MAX_LINES, the strongest first, and
/// says so.
#[test]
fn the_search_stops_at_its_bound_and_says_so() {
    let truth: Vec<TrueLine> = (0..MAX_LINES + 2)
        .map(|i| TrueLine {
            k: 4.0 + 5.0 * i as f64,
            amplitude: (10.0 + i as f64) * ARCSEC,
            phase: 0.5 * i as f64,
        })
        .collect();
    let r = found(&truth, 2000, 6.0, band(0.001, 120.0), 1);
    assert!(r.capped);
    assert_eq!(r.lines.len(), MAX_LINES);
    // The two weakest (k = 4 and 9) are the ones left out.
    assert!(r.lines.iter().all(|l| l.k > 10.0), "{:?}", r.lines);
}

/// A band whose top, over this span of φ, would need a mesh beyond MAX_MESH is refused before
/// anything is allocated for it.
#[test]
fn the_mesh_is_bounded() {
    let (phi, pattern) = sampling(4000, 8.0);
    let samples = axis(&phi, &pattern, &[], [0.0; 3], 3.0 * ARCSEC, 0);
    let span = 8.0 * 2.0 * PI;
    let top = 1e6;
    match search(&samples, band(0.001, top), FALSE_ALARM) {
        Err(Error::MeshTooLarge { needed }) => {
            assert!(needed > MAX_MESH as f64);
            // needed = OVERSAMPLE · span · 4 · top / π (lib.rs, Geometry).
            assert!((needed - 4.0 * span * 4.0 * top / PI).abs() < 1e-6 * needed);
        }
        other => panic!("{other:?}"),
    }
}
