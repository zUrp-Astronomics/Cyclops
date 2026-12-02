// SOURCE: cyclops — 4_Firmware/register/tests/matching.rs, the match through the prediction
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! The match: through the prediction and its covariance, geometric only, one to one; a hint is a
//! hint.

mod common;

use common::{HELD, PredictionError, Recipe, Scene, Truth, exact_identity, frame_star, iso, star};
use cyclops_register::{GATE, Input, Model, Register, Rejection, Status};

/// The prediction's error, a few pixels: σ of 3 px on each axis of the translation, 10⁻³ rad of
/// rotation about the sensor's origin (1.8 px at its far corner), 3·10⁻⁴ of scale.
const FEW_PIXELS: PredictionError = PredictionError {
    sigma_theta: 1e-3,
    sigma_scale: 3e-4,
    sigma_shift: 3.0,
};

/// A fixed error of `(δθ, δs, δt₀, δt₁)`: 1σ, 1σ, 1σ and 0.83σ of [`FEW_PIXELS`], 3.9 px at the
/// sensor's origin. Its squared Mahalanobis norm in the prediction's covariance is
/// `λ = 1 + 1 + 1 + 0.694 = 3.694`, the most a star's predicted position can be off in its gate
/// (a projection does not lengthen a Mahalanobis norm).
const WRONG: [f64; 4] = [1e-3, 3e-4, 3.0, -2.5];
const WRONG_LAMBDA: f64 = 3.694_444_444_444_444;

/// `P(d² > g)` for d² a non-central χ² with 2 degrees of freedom and non-centrality λ: the
/// Poisson mixture `Σⱼ e^{−λ/2}(λ/2)ʲ/j! · P(χ²_{2+2j} > g)`, `P(χ²_{2m} > g) = e^{−g/2}·Σ_{i<m}
/// (g/2)ⁱ/i!` (Johnson, Kotz & Balakrishnan, *Continuous Univariate Distributions* 2, § 29.4).
fn noncentral_tail(lambda: f64, g: f64) -> f64 {
    let mut total = 0.0;
    let mut weight = (-lambda / 2.0).exp();
    let mut term = (-g / 2.0).exp();
    let mut cumulative = term;
    for j in 0..200 {
        total += weight * cumulative;
        weight *= lambda / 2.0 / (j + 1) as f64;
        term *= g / 2.0 / (j + 1) as f64;
        cumulative += term;
    }
    total
}

struct Count {
    true_stars: usize,
    lost: usize,
}

/// Registers 20 fields of 300 stars (10 % missing, 10 % intruders, 5 % spurious) under the
/// prediction `predict` gives, and checks that no frame star is retained as a reference star it
/// is not the image of, and the held point found.
fn count(predict: impl Fn(&mut Scene, &Recipe, u64)) -> Count {
    let recipe = Recipe {
        prediction: FEW_PIXELS,
        ..Recipe::rough(300)
    };
    let mut reg = Register::new(300, 600);
    let mut c = Count {
        true_stars: 0,
        lost: 0,
    };
    for seed in 0..20 {
        let mut scene = Scene::new(100 + seed, &recipe);
        predict(&mut scene, &recipe, seed);
        let out = reg
            .register(&Input {
                reference: &scene.reference,
                frame: &scene.frame,
                prediction: scene.prediction,
                held: HELD,
                model: Model::Similarity,
            })
            .unwrap();
        for (status, truth) in out.stars.iter().zip(&scene.truth) {
            if let Status::Retained { reference, .. } = status {
                assert!(
                    matches!(truth, Truth::Star(j) if j == reference),
                    "seed {seed}: {truth:?} retained as reference {reference}"
                );
            }
            if let Truth::Star(_) = truth {
                c.true_stars += 1;
                if !matches!(status, Status::Retained { .. }) {
                    c.lost += 1;
                }
            }
        }
        let sol = out.solution.unwrap();
        let e =
            common::normalised_error(sol.held.delta, scene.true_delta(HELD), &sol.held.covariance);
        // χ²₂ beyond 30 has probability 3·10⁻⁷.
        assert!(e < 30.0, "seed {seed}: the held point off by e² = {e}");
    }
    c
}

/// The loss per true star that does not depend on the prediction's error: the robust fit's cut of
/// honest residuals, `P(χ²₂ > CLIP) = 0.27 %`; a spurious detection nearer the prediction than the
/// true star, 15 per field of 1.58·10⁶ px² over about 25 px² of the gate's ellipse at a true
/// star's d² (`π·√det G·d²`, √det G ≈ 4 px², d² ≈ 2): 2.4·10⁻⁴.
const BASE_LOSS: f64 = 0.0027 + 2.4e-4;

/// The loss per true star of close pairs under an error δ common to the stars: the frame star of
/// k is nearer the prediction of m than its own when S_m lies in a disc of radius |δ| (centred
/// at S_k − δ), which another reference star occupies with probability `1 − e^{−π·ρ·|δ|²}`, ρ the
/// reference's density; each such swap loses at most 2 stars (k as an outlier, m's to the nearer,
/// or k to the nearer). The metric of the gate is close to Euclidean here: the prediction's σ
/// dominates the centroids'.
fn swap_loss(mean_square_error: f64) -> f64 {
    let rho = 300.0 / (common::WIDTH * common::HEIGHT);
    2.0 * (1.0 - (-std::f64::consts::PI * rho * mean_square_error).exp())
}

/// The bound of a count of independent losses of rate p over n: `n·p + 4·√(n·p) + 1`.
fn bound(n: usize, p: f64) -> f64 {
    let m = n as f64 * p;
    m + 4.0 * m.sqrt() + 1.0
}

/// With its honest covariance, a prediction wrong by a few pixels still matches: no frame star
/// is retained as a star it is not the image of, over about 4 900 true stars, and the held point is
/// found. Its error drawn from its covariance, each star's d² is a central χ²₂ and the gate loses
/// 10⁻⁴ of them; the close pairs lose [`swap_loss`] at the error's mean square at a star,
/// `2σ_t² + (σ_θ² + σ_s²)·E|X|²`, `E|X|² = (W² + H²)/3` over the sensor: 19.2 px², 2.3 %
/// (measured, when written: 1.9 % lost in all).
#[test]
fn a_prediction_wrong_by_pixels_with_its_covariance_still_matches() {
    let c = count(|scene, recipe, seed| {
        let mut rng = common::Rng::new(7_000 + seed);
        scene.prediction = FEW_PIXELS.draw(&mut rng, &recipe.linear, recipe.translation);
    });
    let f = FEW_PIXELS;
    let mean_x2 = (common::WIDTH.powi(2) + common::HEIGHT.powi(2)) / 3.0;
    let ms =
        2.0 * f.sigma_shift.powi(2) + (f.sigma_theta.powi(2) + f.sigma_scale.powi(2)) * mean_x2;
    let p = 1e-4 + swap_loss(ms) + BASE_LOSS;
    assert!(
        (c.lost as f64) <= bound(c.true_stars, p),
        "{} true stars lost of {}, the bound {:.1}",
        c.lost,
        c.true_stars,
        bound(c.true_stars, p)
    );
}

/// The same with the fixed error [`WRONG`], 3.9 px: each star's d² is then a non-central χ²₂ of
/// non-centrality at most [`WRONG_LAMBDA`], whose tail beyond the gate is at most 1.4 %; with the
/// close pairs' loss at |δ|² ≤ 15.25 + 1.1 px² (the translation's, and the linear part's at the
/// far corner), the true stars lost stay within the bound.
#[test]
fn a_fixed_error_of_pixels_loses_no_more_than_its_noncentral_tail() {
    let p = noncentral_tail(WRONG_LAMBDA, GATE);
    assert!((noncentral_tail(0.0, GATE) - 1e-4).abs() < 1e-15);
    let c = count(|scene, recipe, _| {
        scene.prediction = FEW_PIXELS.apply(&recipe.linear, recipe.translation, WRONG);
    });
    let corner = common::WIDTH.powi(2) + common::HEIGHT.powi(2);
    let ms = WRONG[2].powi(2) + WRONG[3].powi(2) + (WRONG[0].powi(2) + WRONG[1].powi(2)) * corner;
    let p = p + swap_loss(ms) + BASE_LOSS;
    assert!(
        (c.lost as f64) <= bound(c.true_stars, p),
        "{} true stars lost of {}, the bound {:.1}",
        c.lost,
        c.true_stars,
        bound(c.true_stars, p)
    );
}

fn wrong_scene(seed: u64, error: &PredictionError) -> Scene {
    let recipe = Recipe::rough(300);
    let mut scene = Scene::new(seed, &recipe);
    scene.prediction = error.apply(&recipe.linear, recipe.translation, WRONG);
    scene
}

/// The gate combines the prediction's covariance with the centroids': the same wrong prediction
/// given as exact (a null covariance, accepted) leaves its true stars out of a gate of the
/// centroids alone — 3 px for a σ of 0.3 px at most is d² ≥ 50 — and matches almost none.
#[test]
fn the_gate_carries_the_prediction_covariance() {
    let exact = PredictionError {
        sigma_theta: 0.0,
        sigma_scale: 0.0,
        sigma_shift: 0.0,
    };
    let scene = wrong_scene(100, &exact);
    let mut reg = Register::new(300, 600);
    let out = reg
        .register(&Input {
            reference: &scene.reference,
            frame: &scene.frame,
            prediction: scene.prediction,
            held: HELD,
            model: Model::Similarity,
        })
        .unwrap();
    assert!(
        out.indicators.matched < scene.frame.len() / 20,
        "{} matched of {}",
        out.indicators.matched,
        scene.frame.len()
    );
}

fn hinted(seed: u64) -> Scene {
    let mut scene = Scene::new(seed, &Recipe::clean(50));
    for (f, t) in scene.frame.iter_mut().zip(&scene.truth) {
        if let Truth::Star(j) = t {
            f.expected = Some(*j);
        }
    }
    scene
}

/// A hint is only a hint: a wrong one, at a far reference star, is outside the gate, and the star
/// is rejected with that star named and its distance; the right ones are retained to their hint.
#[test]
fn a_wrong_hint_is_rejected_by_the_gate() {
    let mut scene = hinted(7);
    let Truth::Star(j0) = scene.truth[0] else {
        unreachable!("a clean scene")
    };
    // The reference star farthest from the true one.
    let far = (0..scene.reference.len())
        .max_by(|&a, &b| {
            let d = |k: usize| {
                let (p, q) = (scene.reference[k].position, scene.reference[j0].position);
                (p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2)
            };
            d(a).total_cmp(&d(b))
        })
        .unwrap();
    scene.frame[0].expected = Some(far);
    let mut reg = Register::new(50, 50);
    let out = reg
        .register(&Input {
            reference: &scene.reference,
            frame: &scene.frame,
            prediction: scene.prediction,
            held: HELD,
            model: Model::Similarity,
        })
        .unwrap();
    match out.stars[0] {
        Status::Rejected(Rejection::OutsideGate { reference, d2 }) => {
            assert_eq!(reference, far);
            assert!(d2 > GATE, "d² = {d2}");
        }
        other => panic!("{other:?}"),
    }
    for (i, (status, f)) in out.stars.iter().zip(&scene.frame).enumerate().skip(1) {
        match status {
            Status::Retained { reference, .. } => assert_eq!(Some(*reference), f.expected),
            other => panic!("frame star {i}: {other:?}"),
        }
    }
}

/// A frame star near no prediction is in no gate.
#[test]
fn a_star_near_no_prediction_is_in_no_gate() {
    let mut scene = Scene::new(8, &Recipe::clean(50));
    scene.frame[0].star.position = [-500.0, -500.0];
    let mut reg = Register::new(50, 50);
    let out = reg
        .register(&Input {
            reference: &scene.reference,
            frame: &scene.frame,
            prediction: scene.prediction,
            held: HELD,
            model: Model::Similarity,
        })
        .unwrap();
    assert_eq!(out.stars[0], Status::Rejected(Rejection::NoReferenceInGate));
}

/// The reference of the one-to-one tests: four stars, the identity predicted exactly; the
/// centroids' σ 0.1 px each, so a gate of d² ≤ 18.4 is 0.61 px around a prediction.
fn four() -> Vec<cyclops_register::Star> {
    [
        [100.0, 100.0],
        [600.0, 400.0],
        [900.0, 800.0],
        [200.0, 900.0],
    ]
    .iter()
    .map(|&p| star(p, iso(0.1)))
    .collect()
}

fn run_four(frame: &[cyclops_register::FrameStar]) -> (Vec<Status>, usize) {
    let reference = four();
    let mut reg = Register::new(4, 8);
    let out = reg
        .register(&Input {
            reference: &reference,
            frame,
            prediction: exact_identity(),
            held: HELD,
            model: Model::Similarity,
        })
        .unwrap();
    (out.stars.to_vec(), out.indicators.matched)
}

/// One to one: two frame stars aiming at the same reference star are not both matched. The nearer
/// in the gate's metric has it, the other is rejected naming the winner — with or without hints,
/// whichever comes first in the frame. At equal distance, the first in the frame.
#[test]
fn two_stars_aiming_at_one_reference_are_not_both_matched() {
    let others = [
        frame_star([600.0, 400.0], iso(0.1)),
        frame_star([900.0, 800.0], iso(0.1)),
    ];
    let far = frame_star([100.3, 100.0], iso(0.1));
    let near = frame_star([100.0, 100.1], iso(0.1));
    for hint in [None, Some(0)] {
        for (a, b, winner) in [(far, near, 1), (near, far, 0)] {
            let mut frame = vec![a, b];
            frame[0].expected = hint;
            frame[1].expected = hint;
            frame.extend_from_slice(&others);
            let (stars, matched) = run_four(&frame);
            assert_eq!(matched, 3);
            let loser = 1 - winner;
            assert!(matches!(
                stars[winner],
                Status::Retained { reference: 0, .. }
            ));
            match stars[loser] {
                Status::Rejected(Rejection::LostToNearer {
                    reference: 0,
                    winner: w,
                    d2,
                }) => {
                    assert_eq!(w, winner);
                    // (0.3 px)² over 2 × (0.1 px)²: the far one's d².
                    assert!((d2 - 4.5).abs() < 1e-9, "d² = {d2}");
                }
                other => panic!("{other:?}"),
            }
        }
    }
    // A tie: the first in the frame.
    let mut frame = vec![
        frame_star([100.2, 100.0], iso(0.1)),
        frame_star([99.8, 100.0], iso(0.1)),
    ];
    frame.extend_from_slice(&others);
    let (stars, _) = run_four(&frame);
    assert!(matches!(stars[0], Status::Retained { reference: 0, .. }));
    assert!(matches!(
        stars[1],
        Status::Rejected(Rejection::LostToNearer { winner: 0, .. })
    ));
}

/// Geometric only: a star whose flux fell by 99 %, or rose 100-fold, is matched as any other.
#[test]
fn the_match_ignores_the_flux() {
    let mut frame: Vec<_> = four()
        .iter()
        .map(|s| frame_star(s.position, iso(0.1)))
        .collect();
    frame[0].star.flux = 10.0;
    frame[1].star.flux = 100_000.0;
    let (stars, matched) = run_four(&frame);
    assert_eq!(matched, 4);
    assert!(stars.iter().all(|s| matches!(s, Status::Retained { .. })));
}
