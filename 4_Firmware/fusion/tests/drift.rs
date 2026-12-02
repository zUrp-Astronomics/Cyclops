// SOURCE: cyclops — 4_Firmware/fusion/tests/drift.rs, the fusion of a bias that drifts
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! The fusion proper: its time constant (a step and a ramp, without noise, against the closed form
//! of a first-order filter), a relative alone, and a bias that drifts as a random walk, tracked
//! within its covariance over many seeds.

mod common;

use common::{ARCSEC, Sky, add, add_cov, assert_chi2_2, config, cov, nees, sub};
use cyclops_fusion::{Absolute, Config, Fusion, Measure, Source, Verdict};

/// A noise-free pair at `date`: the aim `aim`, the bias `b`, covariances of 1″ (so that the
/// disagreements of these tests, below 1″, stay inside the gate).
fn exact_pair(date: f64, aim: [f64; 2], b: [f64; 2]) -> (Measure, Absolute) {
    let c = cov(ARCSEC, 1.0, 1.0, 0.0);
    (
        Measure {
            date,
            position: sub(&aim, &b),
            covariance: c,
        },
        Absolute {
            measure: Measure {
                date,
                position: aim,
                covariance: c,
            },
            latency: 0.0,
        },
    )
}

/// A step of b of 0.5″ at t₀ decays as `e^(−(t − t₀)/T_b)`, the pairs at irregular dates: the
/// gain is the time, not the count of pairs. Without noise, the closed form holds to the rounding:
/// b̂ is of the order of 10⁻⁴ rad, its rounding 10⁻²⁰ rad per operation, a few hundred operations,
/// far below the tolerance of 10⁻⁹ of the step.
#[test]
fn a_step_of_the_bias_decays_with_its_time_constant_at_irregular_dates() {
    let config = config();
    let mut fusion = Fusion::new(config).unwrap();
    let b0 = [100.0 * ARCSEC, -40.0 * ARCSEC];
    let step = [0.5 * ARCSEC, -0.3 * ARCSEC];
    let (r, a) = exact_pair(0.0, [0.0, 0.0], b0);
    assert_eq!(
        fusion.frame(Some(&r), Some(&a)).unwrap().verdict,
        Verdict::Anchored
    );
    let b1 = add(&b0, &step);
    let gaps = [0.7, 1.3, 2.0, 0.4, 3.1, 1.0, 5.5, 0.9];
    let mut date = 0.0;
    for i in 0..200 {
        date += gaps[i % gaps.len()];
        let aim = [ARCSEC * (i as f64), -ARCSEC * 0.5 * (i as f64)];
        let (r, a) = exact_pair(date, aim, b1);
        let out = fusion.frame(Some(&r), Some(&a)).unwrap();
        assert!(matches!(out.verdict, Verdict::Agreed { .. }));
        let b = fusion.bias().unwrap().position;
        let decay = (-date / config.time_constant).exp();
        for axis in 0..2 {
            let expected = step[axis] * decay;
            let error = b1[axis] - b[axis];
            assert!(
                (error - expected).abs() <= 1e-9 * step[axis].abs(),
                "pair {i}, axis {axis}: b − b̂ = {error:e}, expected {expected:e}"
            );
        }
    }
}

/// A ramp of b, `v` = 0.01″/s, pairs every Δt = 1 s: in the steady state b̂ lags by
/// `v·Δt/(e^(Δt/T_b) − 1)` (≈ v·(T_b − Δt/2)), the lag of a first-order filter of time constant
/// T_b sampled at Δt: `L = (1 − α)(L + vΔt)` with `1 − α = e^(−Δt/T_b)`. After 40·T_b the
/// transient is e⁻⁴⁰ of the lag, and the closed form holds within 10⁻⁹ of it.
#[test]
fn a_ramp_of_the_bias_is_followed_with_the_lag_of_its_time_constant() {
    let config = config();
    let mut fusion = Fusion::new(config).unwrap();
    let v = [0.01 * ARCSEC, -0.006 * ARCSEC];
    let b0 = [10.0 * ARCSEC, 20.0 * ARCSEC];
    let dt = 1.0;
    let mut lag = [0.0; 2];
    for i in 0..2400 {
        let date = i as f64 * dt;
        let b = [b0[0] + v[0] * date, b0[1] + v[1] * date];
        let (r, a) = exact_pair(date, [0.0, 0.0], b);
        fusion.frame(Some(&r), Some(&a)).unwrap();
        lag = sub(&b, &fusion.bias().unwrap().position);
    }
    let factor = dt / (dt / config.time_constant).exp_m1();
    for axis in 0..2 {
        let expected = v[axis] * factor;
        println!(
            "axis {axis}: lag {:.6}″, expected {:.6}″",
            lag[axis] / ARCSEC,
            expected / ARCSEC
        );
        assert!(
            (lag[axis] - expected).abs() <= 1e-9 * expected.abs(),
            "axis {axis}: lag {:e}, expected {expected:e}",
            lag[axis]
        );
    }
}

/// A relative alone returns `r + b̂` of covariance `Σ_r + P + q·(t − t_b)·I`, and does not touch
/// b̂.
#[test]
fn a_relative_alone_carries_the_bias_without_updating_it() {
    let config = config();
    let mut fusion = Fusion::new(config).unwrap();
    let mut sky = Sky::new(7);
    let first = sky.next();
    fusion
        .frame(Some(&first.relative), first.absolute.as_ref())
        .unwrap();
    let bias = fusion.bias().unwrap();
    for _ in 0..9 {
        let s = sky.next();
        assert!(s.absolute.is_none());
        let out = fusion.frame(Some(&s.relative), None).unwrap();
        assert_eq!(fusion.bias(), Some(bias));
        assert_eq!(out.verdict, Verdict::Relative);
        assert_eq!(out.source, Source::Fused);
        assert_eq!(out.date, s.date);
        assert_eq!(out.position, add(&s.relative.position, &bias.position));
        let grown = config.drift_density * (s.date - bias.date);
        let p = add_cov(&bias.covariance, &[[grown, 0.0], [0.0, grown]]);
        assert_eq!(out.covariance, add_cov(&s.relative.covariance, &p));
    }
}

/// The run of one seed: 300 s at 10 Hz, an absolute at 1 Hz, the bias a random walk. Returns, at
/// the last frame (a pair): the NEES of b̂ against the true b, the NIS of the pair (its distance
/// squared), the NEES of the fused aim, and that of the fused aim of the frame before (a relative
/// alone).
fn one_seed(seed: u64, config: Config) -> [f64; 4] {
    let mut fusion = Fusion::new(config).unwrap();
    let mut sky = Sky::new(seed);
    let mut before = f64::NAN;
    for frame in 0..=3000 {
        let s = sky.next();
        let out = fusion
            .frame(Some(&s.relative), s.absolute.as_ref())
            .unwrap();
        let aim = nees(&sub(&out.position, &s.aim), &out.covariance);
        if frame == 2999 {
            assert_eq!(out.verdict, Verdict::Relative);
            before = aim;
        }
        if frame == 3000 {
            let Verdict::Agreed { distance } = out.verdict else {
                panic!("seed {seed}: the last pair is {:?}", out.verdict);
            };
            let b = fusion.bias().unwrap();
            assert_eq!(b.date, s.date);
            let bias = nees(&sub(&b.position, &s.bias), &b.covariance);
            return [bias, distance * distance, aim, before];
        }
    }
    unreachable!()
}

/// A bias that drifts slowly (a random walk of 0.3″ per minute, the model the fusion declares), the
/// mount moving, σ_r ≈ 0.2″ and σ_a ≈ 2″ correlated: over 1 000 seeds, b̂ is followed within its
/// covariance, and the normalized errors — of b̂, of the pair, of the fused aims with and without
/// an absolute — follow their χ²(2).
#[test]
fn a_drifting_bias_is_tracked_within_its_covariance_over_many_seeds() {
    let seeds = 1000;
    let config = config();
    let runs: Vec<[f64; 4]> = (0..seeds).map(|seed| one_seed(seed, config)).collect();
    let column = |i: usize| runs.iter().map(|r| r[i]).collect::<Vec<_>>();
    assert_chi2_2("b̂ against b", &column(0));
    assert_chi2_2("the pair's distance squared", &column(1));
    assert_chi2_2("the fused aim of a pair", &column(2));
    assert_chi2_2("the fused aim of a relative alone", &column(3));
}

/// The same test is not blind: a fusion that declares no drift (q = 0) while b drifts is too
/// optimistic, and the law rejects it.
#[test]
fn the_law_rejects_a_fusion_that_ignores_the_drift() {
    let seeds = 1000;
    let blind = Config {
        drift_density: 0.0,
        ..config()
    };
    let runs: Vec<f64> = (0..seeds).map(|seed| one_seed(seed, blind)[0]).collect();
    let mean = runs.iter().sum::<f64>() / seeds as f64;
    println!("b̂ against b, q = 0: mean NEES {mean:.3}");
    assert!(mean > 2.0 + 4.0 * 2.0 / (seeds as f64).sqrt());
}
