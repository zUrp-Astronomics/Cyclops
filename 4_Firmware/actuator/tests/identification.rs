// SOURCE: cyclops — 4_Firmware/actuator/tests/identification.rs, every parameter recovered within its uncertainty
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! The reference scenario (`common::Scenario::reference`): round trips on each column, a coupled
//! M, four springs that differ by column and by direction, a delay per column, a drift, noise of
//! a covariance of its own per measurement, irregular dates, lost measurements and a gap. Each
//! parameter is recovered within its uncertainty, and over many seeds the normalised errors
//! follow their law: the uncertainties the crate returns are the true ones.

mod common;

use common::{Scenario, chi2_quantile, truth_of, whiten, z};
use cyclops_actuator::{Estimate, Levels, Param, identify};

/// The two-sided normal quantile of 10⁻⁴: every statistical bound of this file is drawn at that
/// level, so that the dozens of them fail together by chance less than once in a hundred runs.
const Z4: f64 = 3.891;

#[test]
fn a_draw_returns_every_parameter_within_its_uncertainty() {
    let sc = Scenario::reference();
    let id = identify(
        &sc.commands,
        &sc.measure(1),
        &Scenario::domain(),
        &Levels::default(),
    )
    .expect("identified");
    for p in Param::ALL {
        let zp = z(&id, &sc.truth, p).unwrap_or_else(|| panic!("{p:?}: {:?}", id.estimate(p)));
        // |z| < 4: 6·10⁻⁵ each, 10⁻³ for the 16.
        assert!(zp.abs() < 4.0, "{p:?}: z = {zp}");
    }
    let f = &id.fit;
    // The response to the steps is not rejected at 1 % (its law under the model:
    // `tests/step_response.rs`).
    assert!(f.step_response.p_value > 0.01, "{f:?}");
    assert_eq!(f.dof, 2 * f.measurements - 18);
    let zc = (f.chi2 - f.dof as f64) / (2.0 * f.dof as f64).sqrt();
    assert!(zc.abs() < 4.0, "χ² = {} for {} degrees", f.chi2, f.dof);
}

/// What `SEEDS` draws of a scenario give.
struct Draws {
    /// The normalised errors, per parameter (in [`Param::ALL`]'s order).
    z: Vec<Vec<f64>>,
    /// Per draw, the error whitened by the joint covariance returned (`common::whiten`).
    white: Vec<Vec<f64>>,
    /// The normalised χ² of each fit.
    chi: Vec<f64>,
}

fn draws(sc: &Scenario, seeds: u64) -> Draws {
    let domain = Scenario::domain();
    let mut zs: Vec<Vec<f64>> = vec![Vec::new(); Param::ALL.len()];
    let (mut white, mut chi) = (Vec::new(), Vec::new());
    for seed in 1..=seeds {
        let id = identify(&sc.commands, &sc.measure(seed), &domain, &Levels::default())
            .expect("identified");
        let mut err = Vec::new();
        for (i, p) in Param::ALL.iter().enumerate() {
            let zp = z(&id, &sc.truth, *p)
                .unwrap_or_else(|| panic!("seed {seed}, {p:?}: {:?}", id.estimate(*p)));
            zs[i].push(zp);
            if let Estimate::Measured { value, .. } = id.estimate(*p) {
                err.push(value - truth_of(&sc.truth, *p));
            }
        }
        let cov: Vec<Vec<f64>> = Param::ALL
            .iter()
            .map(|a| {
                Param::ALL
                    .iter()
                    .map(|b| id.covariance(*a, *b).expect("measured"))
                    .collect()
            })
            .collect();
        white.push(whiten(&cov, &err));
        chi.push((id.fit.chi2 - id.fit.dof as f64) / (2.0 * id.fit.dof as f64).sqrt());
    }
    Draws { z: zs, white, chi }
}

const SEEDS: u64 = 100;

#[test]
fn over_many_draws_each_normalised_error_follows_its_law() {
    let Draws { z: zs, chi, .. } = draws(&Scenario::reference(), SEEDS);
    let s = SEEDS as f64;
    // Per parameter: the mean of S standard normal deviates is N(0, 1/S); (S − 1) times their
    // variance is a χ² of S − 1 degrees.
    let (v_lo, v_hi) = (
        chi2_quantile(s - 1.0, -Z4) / (s - 1.0),
        chi2_quantile(s - 1.0, Z4) / (s - 1.0),
    );
    for (p, z) in Param::ALL.iter().zip(&zs) {
        let mean = z.iter().sum::<f64>() / s;
        let var = z.iter().map(|v| (v - mean) * (v - mean)).sum::<f64>() / (s - 1.0);
        assert!(mean.abs() < Z4 / s.sqrt(), "{p:?}: mean of z {mean}");
        assert!(
            var > v_lo && var < v_hi,
            "{p:?}: variance of z {var}, not in [{v_lo}, {v_hi}]"
        );
    }
    // The normalised χ² of the fit, a standard deviate per draw.
    let mean_chi = chi.iter().sum::<f64>() / s;
    assert!(
        mean_chi.abs() < Z4 / s.sqrt(),
        "mean normalised χ²: {mean_chi}"
    );
}

/// The two-sided normal quantile of 10⁻⁵, for the 120 cross terms tested at once: 1.2·10⁻³ for
/// all of them.
const Z5: f64 = 4.417;

/// The joint covariance is the inverse of the Fisher information, a first-order statement: it holds
/// where the model is linear in the parameters over their spread. At the reference noise it does
/// not along one direction per column, the lasting offset a step leaves, L + κτ by direction: the
/// second order of the product κτ is of the order of that direction's width (README, « Limits »).
/// A tenth of the noise makes the second order a tenth of the width, and there the error whitened
/// by the covariance returned, w = L⁻¹e (L its Cholesky factor), is drawn of covariance I: the
/// mean of w wᵀ over the draws is the identity, its cross terms included.
///
/// The cross terms are what this test is for. A distance eᵀC⁻¹e alone would not see them: its
/// expectation, tr(C⁻¹ C_true), is 16 for the diagonal of C_true as for C_true itself. A
/// covariance reduced to its diagonal whitens e into the z of each parameter, whose mean products
/// are then the true correlations — κ, τ and L of a column correlate far beyond the bound.
#[test]
fn where_the_model_is_linear_over_the_spread_the_joint_law_holds() {
    let mut sc = Scenario::reference();
    sc.sigma /= 10.0;
    let white = draws(&sc, SEEDS).white;
    let s = SEEDS as f64;
    let n = Param::ALL.len();
    // The mean of S products of two independent standard deviates has a σ of 1/√S; S times the
    // mean of S squares is a χ² of S degrees (the mean is known, zero).
    let (v_lo, v_hi) = (chi2_quantile(s, -Z4) / s, chi2_quantile(s, Z4) / s);
    for a in 0..n {
        for b in 0..=a {
            let m = white.iter().map(|w| w[a] * w[b]).sum::<f64>() / s;
            if a == b {
                assert!(m > v_lo && m < v_hi, "{:?}: E[w²] = {m}", Param::ALL[a]);
            } else {
                assert!(
                    m.abs() < Z5 / s.sqrt(),
                    "{:?} × {:?}: E[w w] = {m}",
                    Param::ALL[a],
                    Param::ALL[b]
                );
            }
        }
    }
}

#[test]
fn the_same_input_gives_the_same_result_bit_for_bit() {
    let sc = Scenario::reference();
    let m = sc.measure(7);
    let a =
        identify(&sc.commands, &m, &Scenario::domain(), &Levels::default()).expect("identified");
    let b =
        identify(&sc.commands, &m, &Scenario::domain(), &Levels::default()).expect("identified");
    assert_eq!(format!("{a:?}"), format!("{b:?}"));
    for p in Param::ALL {
        if let (
            Estimate::Measured { value: x, sigma: s },
            Estimate::Measured { value: y, sigma: t },
        ) = (a.estimate(p), b.estimate(p))
        {
            assert_eq!(x.to_bits(), y.to_bits());
            assert_eq!(s.to_bits(), t.to_bits());
        }
    }
    assert_eq!(a.fit.chi2.to_bits(), b.fit.chi2.to_bits());
}
