// SOURCE: cyclops — 4_Firmware/actuator/tests/step_response.rs, the response to the steps under the model
// AUTHOR: engineer
// DATE: 2026-10-21
// STATUS: active

//! The test of the response to the steps, under its hypothesis: the reference scenario
//! (`common::Scenario::reference`), the model exact, the noise white and of the covariances given.
//! Its p is valid — it rejects at most at its level, to the binomial tolerance of the draws — and
//! conservative, leaning towards 1: the fit pulls the residual towards the model. Its law and its
//! power are written in README, « The residual »; this test holds the first.
//!
//! The two tests of whiteness that stood beside it failed this very property (#306: 2.35 to
//! 2.55 % of rejections at 1 %, 8.2 to 8.75 % at 5 %, 15.4 to 17.0 % at 10 %, over 2 000 draws)
//! and were removed (#312).

mod common;

use common::{Scenario, binomial_upper, per_seed};
use cyclops_actuator::{Levels, identify};

/// The draws, fixed before any was made. 1 000 is the least round number at which the excess #306
/// measured on the whiteness tests would fail the bound below at each of the three levels (it
/// needs more than 752 at 1 %, 642 at 5 %, 427 at 10 %): at this n the test tells a valid p from
/// one as anti-conservative as those were.
const DRAWS: u64 = 1000;

#[test]
fn under_the_model_the_response_to_the_steps_rejects_at_most_at_its_level() {
    let sc = Scenario::reference();
    let p: Vec<f64> = per_seed(DRAWS, |seed| {
        let id = identify(
            &sc.commands,
            &sc.measure(seed),
            &Scenario::domain(),
            &Levels::default(),
        )
        .unwrap_or_else(|e| panic!("seed {seed}: {e:?}"));
        // 20 ranks after a step, by column, two degrees each: every bin is filled here.
        assert_eq!(id.fit.step_response.dof, 80, "seed {seed}");
        id.fit.step_response.p_value
    });
    let n = p.len();
    for alpha in [0.01, 0.05, 0.10] {
        let rejected = p.iter().filter(|&&p| p <= alpha).count();
        // At most n·α plus 3.72 binomial σ (one-sided, 10⁻⁴ each).
        let bound = binomial_upper(n, alpha);
        eprintln!("α = {alpha}: {rejected} of {n} rejected, bound {bound:.1}");
        assert!(
            rejected as f64 <= bound,
            "α = {alpha}: {rejected} of {n} rejected, above {bound:.1}"
        );
    }
    // The law, for README: the share of p under each decile.
    let deciles: Vec<usize> = (1..10)
        .map(|d| p.iter().filter(|&&p| p <= d as f64 / 10.0).count())
        .collect();
    let mut sorted = p.clone();
    sorted.sort_by(f64::total_cmp);
    let m = n as f64;
    let ks = sorted
        .iter()
        .enumerate()
        .map(|(i, &v)| ((i + 1) as f64 / m - v).max(v - i as f64 / m))
        .fold(0.0, f64::max);
    eprintln!(
        "{} of {n} at {}; deciles {deciles:?}, mean {:.4}, Kolmogorov distance {ks:.4}",
        p.iter().filter(|&&p| p <= Levels::DEFAULT).count(),
        Levels::DEFAULT,
        p.iter().sum::<f64>() / m
    );
}
