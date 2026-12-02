// SOURCE: cyclops — 4_Firmware/law/tests/anticipation.rs, the anticipation anticipates
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! With a periodic error in the loop, the anticipation at c = 1 reduces the periodic residual
//! against c = 0 by the factor the calculation gives — and the inverted sign of the term doubles
//! it instead, which the test does not let through.

// The two axes are indexed together across several arrays: a range reads plainer than zips.
#![allow(clippy::needless_range_loop)]

mod common;

use common::*;
use cyclops_law::Law;

/// The periodic error of the tests: two harmonics of a shaft of period 40 s (the demo's 16 to 80
/// s, synthesis § 4), 20″ and 8″ on ξ, 2″ on η, mostly on ξ as in EQ; v̂_PE off by +10 % in
/// amplitude and 0.1 rad in phase.
fn scenario() -> Scenario {
    let mut s = standard();
    s.lines = vec![
        Line {
            harmonic: 1.0,
            amplitude: [C::polar(20.0 * ARCSEC, 0.3), C::polar(2.0 * ARCSEC, -1.0)],
        },
        Line {
            harmonic: 2.0,
            amplitude: [C::polar(8.0 * ARCSEC, 1.0), C::ZERO],
        },
    ];
    s.estimate_error = (0.1, 0.1);
    s
}

/// One run at c (times the sign of the law's v̂_PE), started in its computed periodic steady
/// state: the demodulated amplitudes of e at each line, `X = (2/N)·Σ_k e_k·z^(−k)`, over N
/// samples from `start`, and the computed ones.
fn residuals(
    s: &Scenario,
    c: f64,
    start: usize,
    n: usize,
    seed: u64,
) -> (Vec<[C; 2]>, Vec<[C; 2]>) {
    let (state, u, amplitudes) = periodic_steady_state(s, c * s.periodic_sign);
    let mut law = Law::from_command(loose_bounds(s), u).unwrap();
    let trace = run(s, &mut law, state, start + n, seed, &|_| c);
    assert!(commands(&trace).iter().all(|x| !bound(x)), "a bound held");
    let measured = s
        .lines
        .iter()
        .map(|line| {
            let mut x = [C::ZERO; 2];
            for (k, sample) in trace.iter().enumerate().skip(start) {
                let w = C::polar(2.0 / n as f64, -s.omega(line) * s.h * k as f64);
                for i in 0..2 {
                    x[i] = x[i].add(w.scale(sample.deviation[i]));
                }
            }
            x
        })
        .collect();
    (measured, amplitudes.iter().map(|a| a[0]).collect())
}

/// Without noise, a run started in its computed steady state is that steady state, sample by
/// sample, within 10⁻¹⁵ rad (the rounding of terms of 10⁻⁵ rad at most, over a stable loop: a
/// few 10⁻²⁰ rad), at c = 0 and at c = 1: the calculation is the loop's.
#[test]
fn the_loop_is_its_computed_steady_state() {
    let mut s = scenario();
    s.sigma = 0.0;
    for c in [0.0, 1.0] {
        let (state, u, amplitudes) = periodic_steady_state(&s, c);
        let mut law = Law::from_command(loose_bounds(&s), u).unwrap();
        let trace = run(&s, &mut law, state, 8000, 1, &|_| c);
        for (k, x) in trace.iter().enumerate() {
            for i in 0..2 {
                let computed: f64 = amplitudes
                    .iter()
                    .zip(&s.lines)
                    .map(|(a, line)| {
                        a[0][i]
                            .mul(C::polar(1.0, s.omega(line) * s.h * k as f64))
                            .re
                    })
                    .sum();
                assert!(
                    (x.deviation[i] - computed).abs() <= 1e-15,
                    "c = {c}, t = {} s: e[{i}] = {:e}, computed {:e}",
                    x.t,
                    x.deviation[i],
                    computed
                );
            }
        }
    }
}

/// With the noise, the residual at each line and axis is demodulated over 1 000 s (an integer
/// number of periods of both lines, so that neither leaks into the other) after 160 s, and
/// compared with the computed one. The noise in a demodulated amplitude is complex Gaussian of
/// mean square `4·S_i(ω)/N`, S_i the computed density of e's noise at the line; it is accepted
/// within 4 times its root mean square (beyond it with a probability of e^(−16) = 10⁻⁷).
///
/// The factor is then `R₁/R₀`, R the norm of the residuals over the lines and axes, computed: the
/// feedback's rejection at the lines (c = 0) against what the error of v̂_PE leaves, (1 + a)·e^{iψ}
/// against 1, through the same loop (c = 1). Measured, `R₁/R₀` stays below `(R̂₁ + T)/(R̂₀ − T)`,
/// T the tolerances' norm. With the sign of the term inverted (the law given −v̂_PE, as it would
/// be with the other convention), the residual is the computed one for c = −1, above c = 0's:
/// the bound on R₁ is not met.
#[test]
fn the_anticipation_reduces_the_periodic_residual_by_the_computed_factor() {
    let s = scenario();
    let (start, n) = (1280, 8000);
    let tolerance: Vec<[f64; 2]> = s
        .lines
        .iter()
        .map(|line| {
            let density = noise_density(&s, C::polar(1.0, s.omega(line) * s.h), Some(0));
            density.map(|d| 4.0 * (4.0 * d / n as f64).sqrt())
        })
        .collect();
    let t = tolerance
        .iter()
        .flatten()
        .map(|x| x * x)
        .sum::<f64>()
        .sqrt();
    let norm = |x: &[[C; 2]]| x.iter().flatten().map(|a| a.norm2()).sum::<f64>().sqrt();

    let mut inverted = s.clone();
    inverted.periodic_sign = -1.0;
    let mut r = Vec::new();
    for (scenario, c, seed) in [(&s, 0.0, 10), (&s, 1.0, 11), (&inverted, 1.0, 12)] {
        let (measured, computed) = residuals(scenario, c, start, n, seed);
        for (l, (x, e)) in measured.iter().zip(&computed).enumerate() {
            for i in 0..2 {
                let gap = x[i].sub(e[i]).abs();
                assert!(
                    gap <= tolerance[l][i],
                    "c = {c}, sign {}, line {l}, axis {i}: {}″ from the computed, tolerance {}″",
                    scenario.periodic_sign,
                    gap / ARCSEC,
                    tolerance[l][i] / ARCSEC
                );
            }
        }
        r.push((norm(&measured), norm(&computed)));
    }
    let [
        (r0, computed0),
        (r1, computed1),
        (r_inverted, computed_inverted),
    ] = r[..]
    else {
        unreachable!()
    };
    let factor = computed1 / computed0;
    let bound = (computed1 + t) / (computed0 - t);
    assert!(
        factor < 0.2,
        "the computed factor is {factor}, 0.133 when written"
    );
    assert!(
        r1 / r0 <= bound,
        "the residual fell by {}, the bound {bound}",
        r1 / r0
    );
    assert!(
        computed_inverted - t > computed1 + t && r_inverted > r0,
        "the inverted sign is not caught: {}″ against {}″",
        r_inverted / ARCSEC,
        r1 / ARCSEC
    );
}
