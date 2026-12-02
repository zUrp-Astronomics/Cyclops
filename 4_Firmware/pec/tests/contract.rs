// SOURCE: cyclops — 4_Firmware/pec/tests/contract.rs, the refusals, the determinism, the totality
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! The search's contract with its caller (ring 0 of the workshop's `plans/anneaux-noyau.md`):
//! every invalid input is refused by its typed error; the same input gives the same result, bit
//! for bit; extreme inputs give a result or an error, never a panic.

mod common;

use common::*;
use cyclops_pec::{Band, Error, Field, Sample, search};

const BAND: Band = Band {
    min: 0.001,
    max: 250.0,
};

fn samples(n: usize) -> Vec<Sample> {
    let (phi, pattern) = sampling(n, 8.0);
    axis(&phi, &pattern, &[], [0.0; 3], 3.0 * ARCSEC, 0)
}

#[test]
fn fewer_samples_than_parameters_are_refused() {
    // The trend's 3 parameters and one line's 3, plus one degree of freedom.
    let s = samples(4000);
    assert_eq!(
        search(&s[..6], BAND, 0.01),
        Err(Error::TooFewSamples { got: 6, needed: 7 })
    );
    assert_eq!(
        search(&[], BAND, 0.01),
        Err(Error::TooFewSamples { got: 0, needed: 7 })
    );
}

#[test]
fn a_constant_phi_is_refused() {
    let mut s = samples(100);
    for x in s.iter_mut() {
        x.phi = 12.0;
    }
    assert_eq!(
        search(&s, BAND, 0.01),
        Err(Error::TooFewDistinctPhi { got: 1, needed: 3 })
    );
    // Two distinct values do not hold a quadratic trend either.
    for (i, x) in s.iter_mut().enumerate() {
        x.phi = (i % 2) as f64;
    }
    assert_eq!(
        search(&s, BAND, 0.01),
        Err(Error::TooFewDistinctPhi { got: 2, needed: 3 })
    );
}

#[test]
fn non_finite_values_are_refused_with_their_place() {
    let base = samples(100);
    for (bad, field) in [
        (f64::NAN, Field::Phi),
        (f64::INFINITY, Field::Y),
        (f64::NEG_INFINITY, Field::Sigma),
        (f64::NAN, Field::Sigma),
    ] {
        let mut s = base.clone();
        match field {
            Field::Phi => s[37].phi = bad,
            Field::Y => s[37].y = bad,
            Field::Sigma => s[37].sigma = bad,
        }
        assert_eq!(
            search(&s, BAND, 0.01),
            Err(Error::NonFinite { index: 37, field })
        );
    }
}

#[test]
fn a_sigma_not_above_zero_is_refused() {
    for bad in [0.0, -0.0, -1e-6] {
        let mut s = samples(100);
        s[5].sigma = bad;
        assert_eq!(
            search(&s, BAND, 0.01),
            Err(Error::NonPositiveSigma { index: 5 })
        );
    }
}

#[test]
fn an_empty_or_invalid_band_is_refused() {
    let s = samples(100);
    for (min, max) in [
        (10.0, 10.0),
        (20.0, 10.0),
        (0.0, 10.0),
        (-1.0, 10.0),
        (f64::NAN, 10.0),
        (1.0, f64::NAN),
        (1.0, f64::INFINITY),
    ] {
        match search(&s, Band { min, max }, 0.01) {
            Err(Error::InvalidBand { .. }) => {}
            other => panic!("[{min}, {max}]: {other:?}"),
        }
    }
}

#[test]
fn a_false_alarm_level_outside_zero_one_is_refused() {
    let s = samples(100);
    for level in [0.0, 1.0, -0.1, 1.5, f64::NAN] {
        match search(&s, BAND, level) {
            Err(Error::InvalidFalseAlarm { .. }) => {}
            other => panic!("{level}: {other:?}"),
        }
    }
}

/// A band entirely below two cycles over the span, or entirely above the alias limit, reports
/// nothing: refused, with the two limits.
#[test]
fn a_band_outside_what_the_data_see_is_refused() {
    let s = samples(4000);
    let resolution = 1.0 / 8.0;
    for band in [
        Band {
            min: 0.001,
            max: 1.9 * resolution,
        },
        Band {
            min: 400.0,
            max: 500.0,
        },
    ] {
        match search(&s, band, 0.01) {
            Err(Error::BandNotObservable {
                resolution: r,
                alias_limit,
            }) => {
                assert!((r - resolution).abs() < 1e-9);
                assert!(alias_limit > 250.0 && alias_limit < 400.0, "{alias_limit}");
            }
            other => panic!("{band:?}: {other:?}"),
        }
    }
}

/// The same samples give the same result, bit for bit, every time (the result's `PartialEq` over
/// its floats, and their bits).
#[test]
fn the_same_input_gives_the_same_result() {
    let (phi, pattern) = sampling(2000, 6.0);
    let truth = [TrueLine {
        k: 23.37,
        amplitude: 5.0 * ARCSEC,
        phase: 0.2,
    }];
    let s = axis(&phi, &pattern, &truth, [0.0; 3], 3.0 * ARCSEC, 3);
    let band = Band {
        min: 0.001,
        max: 100.0,
    };
    let first = search(&s, band, 0.01).expect("a valid search");
    assert_eq!(first.lines.len(), 1);
    for _ in 0..3 {
        let again = search(&s, band, 0.01).expect("a valid search");
        assert_eq!(again, first);
        assert_eq!(again.lines[0].k.to_bits(), first.lines[0].k.to_bits());
        assert_eq!(
            again.lines[0].phase.to_bits(),
            first.lines[0].phase.to_bits()
        );
    }
}

/// Extreme but valid inputs: a residual of zeros, a residual near f64's top, σ spanning 300
/// orders of magnitude, a counter far from 0. Each gives a result whose numbers are finite, or a
/// typed error; none panics.
#[test]
fn extreme_inputs_give_a_result_or_an_error() {
    let base = samples(500);
    let band = Band {
        min: 0.001,
        max: 30.0,
    };
    let mut cases: Vec<Vec<Sample>> = Vec::new();
    cases.push(base.iter().map(|s| Sample { y: 0.0, ..*s }).collect());
    cases.push(
        base.iter()
            .map(|s| Sample {
                y: s.y * 1e300,
                ..*s
            })
            .collect(),
    );
    cases.push(
        base.iter()
            .enumerate()
            .map(|(i, s)| Sample {
                sigma: if i % 2 == 0 { 1e-150 } else { 1e150 },
                ..*s
            })
            .collect(),
    );
    cases.push(
        base.iter()
            .map(|s| Sample {
                phi: s.phi + 1e9,
                ..*s
            })
            .collect(),
    );
    for (i, s) in cases.iter().enumerate() {
        match search(s, band, 0.01) {
            Ok(r) => {
                assert!(
                    r.sigma_scale.is_finite() && r.phi_ref.is_finite(),
                    "case {i}"
                );
                for l in &r.lines {
                    for v in [l.k, l.amplitude, l.phase, l.false_alarm] {
                        assert!(v.is_finite(), "case {i}: {l:?}");
                    }
                }
            }
            Err(e) => {
                let _ = e.to_string();
            }
        }
    }
    // The residual of zeros has no line, and its scale is 0.
    let zeros = search(&cases[0], band, 0.01).expect("a valid search");
    assert!(zeros.lines.is_empty());
}

/// Small random inputs — 7 to 60 samples, φ with repeats, reversals and jumps, residuals and σ
/// over many orders of magnitude, random bands (up to 50 cycles per turn, so that the meshes stay
/// small: the bound of the mesh is `the_mesh_is_bounded`'s) and levels — 500 of them: each gives
/// a result or a typed error, and never panics.
#[test]
fn random_inputs_never_panic() {
    let mut rng = Rng::new(99);
    for case in 0..500 {
        let n = 7 + (rng.next_u64() % 54) as usize;
        let mut phi = 0.0;
        let s: Vec<Sample> = (0..n)
            .map(|_| {
                phi += match rng.next_u64() % 4 {
                    0 => 0.0,
                    1 => -rng.uniform(),
                    2 => rng.uniform() * 10.0,
                    _ => rng.uniform() * 0.01,
                };
                Sample {
                    phi,
                    y: rng.normal() * 10f64.powf(rng.uniform() * 20.0 - 10.0),
                    sigma: 10f64.powf(rng.uniform() * 20.0 - 10.0),
                }
            })
            .collect();
        let min = 10f64.powf(rng.uniform() * 3.0 - 3.0);
        let band = Band {
            min,
            max: min * (1.0 + rng.uniform() * 50.0),
        };
        let level = rng.uniform();
        if let Ok(r) = search(&s, band, level) {
            assert!(r.lines.len() <= cyclops_pec::MAX_LINES, "case {case}");
            assert!(r.lines.iter().all(|l| l.k.is_finite()), "case {case}");
        }
    }
}
