// SOURCE: cyclops — 4_Firmware/register/tests/ladder.rs, the ladder of the models
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! The ladder: the affine, then the similarity, then the translation, then no solution — each
//! model retained when the stars determine it, the refusals above it given with their reason; and
//! what the translation does not know.

// The matrices are indexed together: a range reads plainer than zips.
#![allow(clippy::needless_range_loop)]

mod common;

use common::{
    ARCMIN, HELD, Recipe, Rng, Scene, centroid_covariance, exact_identity, frame_star, iso,
    similarity, star,
};
use cyclops_register::{
    FrameStar, Input, MIN_SPREAD, Model, ModelRefusal, Register, Registration, Rejection, Star,
    Status, Why,
};

fn register<'a>(
    reg: &'a mut Register,
    reference: &[Star],
    frame: &[FrameStar],
    prediction: cyclops_register::Prediction,
    model: Model,
) -> Registration<'a> {
    reg.register(&Input {
        reference,
        frame,
        prediction,
        held: HELD,
        model,
    })
    .expect("a valid input")
}

/// 30 stars along `y = 0.6·x + 100`, the frame their image by the similarity (θ, 1) moved by
/// (4, −3) px; the reference measured exactly on the line (`noisy` false) or with its noise.
fn aligned(seed: u64, theta: f64, noisy: bool) -> (Vec<Star>, Vec<FrameStar>) {
    let mut rng = Rng::new(seed);
    let a = similarity(theta, 1.0);
    let (mut reference, mut frame) = (Vec::new(), Vec::new());
    for k in 0..30 {
        let x = 50.0 + 45.0 * k as f64;
        let s = [x, 0.6 * x + 100.0];
        let cr = centroid_covariance(&mut rng);
        let nr = if noisy { rng.draw(&cr) } else { [0.0; 2] };
        reference.push(star([s[0] + nr[0], s[1] + nr[1]], cr));
        let cf = centroid_covariance(&mut rng);
        let nf = rng.draw(&cf);
        let image = common::apply(&a, [4.0, -3.0], s);
        frame.push(FrameStar {
            expected: Some(k),
            ..frame_star([image[0] + nf[0], image[1] + nf[1]], cf)
        });
    }
    (reference, frame)
}

/// Aligned stars, under an affine asked for, give a similarity: the affine refused as aligned
/// (exactly on the line, or within the reference's noise: μ about 0 and about 1, under
/// `MIN_SPREAD`), a linear part that is a similarity exactly, and no rotation invented — on a
/// field that does not turn, the fitted rotation `b = a₁₀` is within 4σ of 0 and the scale `a₀₀`
/// within 4σ of 1, over 50 seeds; on a field turned by 5′, the rotation found within 4σ.
#[test]
fn aligned_stars_under_an_affine_give_a_similarity() {
    let mut reg = Register::new(30, 30);
    for seed in 0..50 {
        for noisy in [false, true] {
            for theta in [0.0, 5.0 * ARCMIN] {
                let (reference, frame) = aligned(seed, theta, noisy);
                let mut prediction = exact_identity();
                prediction.covariance = common::TYPICAL.covariance();
                let out = register(&mut reg, &reference, &frame, prediction, Model::Affine);
                let sol = out.solution.unwrap();
                assert_eq!(sol.model, Model::Similarity);
                match out.refused {
                    [
                        Some(ModelRefusal {
                            model: Model::Affine,
                            why: Why::Aligned { spread },
                        }),
                        None,
                        None,
                    ] => {
                        assert!(spread < MIN_SPREAD);
                        assert!(spread < if noisy { 5.0 } else { 1e-6 }, "μ = {spread}");
                    }
                    other => panic!("{other:?}"),
                }
                let a = sol.transform.linear;
                assert_eq!(a[0][0], a[1][1]);
                assert_eq!(a[0][1], -a[1][0]);
                let (b, sb) = (a[1][0], sol.covariance[2][2].sqrt());
                let (s, ss) = (a[0][0], sol.covariance[0][0].sqrt());
                assert!(
                    (b - theta.sin()).abs() <= 4.0 * sb,
                    "seed {seed}: b = {b:e} ± {sb:e} for {:e}",
                    theta.sin()
                );
                assert!(
                    (s - theta.cos()).abs() <= 4.0 * ss,
                    "seed {seed}: a = {s} ± {ss:e}"
                );
            }
        }
    }
}

/// One star gives the translation: the affine and the similarity refused for too few stars, the
/// displacement `x − X` with the covariance `C_frame + C_reference`, and the rotation flagged
/// unmodelled with its lever arm `p₀ − X`.
#[test]
fn one_star_gives_the_translation() {
    let reference = [star([700.0, 500.0], iso(0.1))];
    let frame = [frame_star([703.5, 498.25], iso(0.2))];
    let mut prediction = exact_identity();
    prediction.covariance = common::TYPICAL.covariance();
    let mut reg = Register::new(1, 1);
    let out = register(&mut reg, &reference, &frame, prediction, Model::Affine);
    assert_eq!(
        out.refused,
        [
            Some(ModelRefusal {
                model: Model::Affine,
                why: Why::TooFewStars { stars: 1 }
            }),
            Some(ModelRefusal {
                model: Model::Similarity,
                why: Why::TooFewStars { stars: 1 }
            }),
            None
        ]
    );
    let sol = out.solution.unwrap();
    assert_eq!(sol.model, Model::Translation);
    assert!((sol.held.delta[0] - 3.5).abs() < 1e-12);
    assert!((sol.held.delta[1] + 1.75).abs() < 1e-12);
    let c = sol.held.covariance;
    assert!((c.xx - 0.05).abs() < 1e-15 && c.xy.abs() < 1e-15 && (c.yy - 0.05).abs() < 1e-15);
    assert_eq!(
        sol.unmodelled_rotation,
        Some([HELD[0] - 700.0, HELD[1] - 500.0])
    );
    assert_eq!(sol.residual.dof, 0);
}

/// Two stars give a similarity (the affine refused for too few), determined exactly: no degree of
/// freedom left, a null χ².
#[test]
fn two_stars_give_a_similarity() {
    let reference = [
        star([200.0, 300.0], iso(0.1)),
        star([900.0, 700.0], iso(0.1)),
    ];
    let a = similarity(5.0 * ARCMIN, 1.0 + 1e-4);
    let frame: Vec<_> = reference
        .iter()
        .map(|s| frame_star(common::apply(&a, [2.0, 1.0], s.position), iso(0.1)))
        .collect();
    let mut prediction = exact_identity();
    prediction.covariance = common::TYPICAL.covariance();
    let mut reg = Register::new(2, 2);
    let out = register(&mut reg, &reference, &frame, prediction, Model::Affine);
    assert_eq!(
        out.refused[0],
        Some(ModelRefusal {
            model: Model::Affine,
            why: Why::TooFewStars { stars: 2 }
        })
    );
    let sol = out.solution.unwrap();
    assert_eq!(sol.model, Model::Similarity);
    assert_eq!(sol.residual.dof, 0);
    assert!(sol.residual.chi2 < 1e-12, "χ² = {}", sol.residual.chi2);
    for i in 0..2 {
        for j in 0..2 {
            assert!((sol.transform.linear[i][j] - a[i][j]).abs() < 1e-12);
        }
    }
}

/// Positions confounded within their noise give the translation: three reference stars within
/// 0.01 px of one another, σ 0.1 px (hinted, so that each frame star has its own) — the affine
/// refused as aligned, the similarity as confounded (`tr S / tr M` about 10⁻³), and exactly one
/// position likewise.
#[test]
fn confounded_positions_give_the_translation() {
    for offsets in [[0.0, 0.01, -0.007], [0.0, 0.0, 0.0]] {
        let reference: Vec<_> = offsets
            .iter()
            .map(|&d| star([500.0 + d, 400.0 - d], iso(0.1)))
            .collect();
        let frame: Vec<_> = reference
            .iter()
            .enumerate()
            .map(|(k, s)| FrameStar {
                expected: Some(k),
                ..frame_star([s.position[0] + 1.0, s.position[1] - 2.0], iso(0.1))
            })
            .collect();
        let mut prediction = exact_identity();
        prediction.covariance = common::TYPICAL.covariance();
        let mut reg = Register::new(3, 3);
        let out = register(&mut reg, &reference, &frame, prediction, Model::Affine);
        assert_eq!(out.indicators.matched, 3);
        assert!(matches!(
            out.refused,
            [
                Some(ModelRefusal {
                    model: Model::Affine,
                    why: Why::Aligned { .. }
                }),
                Some(ModelRefusal {
                    model: Model::Similarity,
                    why: Why::Confounded { spread }
                }),
                None
            ] if spread < 1e-2
        ));
        let sol = out.solution.unwrap();
        assert_eq!(sol.model, Model::Translation);
        assert!((sol.held.delta[0] - 1.0).abs() < 1e-9 && (sol.held.delta[1] + 2.0).abs() < 1e-9);
    }
}

/// A translation asked for on a turning field: the rotation flagged unmodelled, and the held
/// point's error — the truth minus the fitted displacement — is `θ·J·(p₀ − c)` as the returned
/// lever arm predicts.
///
/// 60 stars, anisotropic covariances (the generalised point), a field turned by 5′: the error is
/// about 3 px, 100 times the fit's σ.
/// - Without noise, the remainder is the second order: `(R − I − θ·J)` is `(cos θ − 1)·I +
///   (sin θ − θ)·J`, and what is left is a matrix-weighted mean of it applied to `p₀ − Xᵢ`,
///   bounded by `(θ²/2 + θ³/6)·max|p₀ − Xᵢ|` times 9 (each weight's eigenvalues within a ratio of
///   9: axes within 3); about 0.02 px.
/// - With noise, the remainder is within the fit's covariance plus that bound, at e² < 30
///   (P(χ²₂ > 30) = 3·10⁻⁷), over 50 seeds.
/// - Under equal isotropic covariances, c is the plain barycentre of the stars.
#[test]
fn a_translation_on_a_turning_field_flags_the_rotation_and_its_lever_arm() {
    let theta = 5.0 * ARCMIN;
    let j_times = |v: [f64; 2]| [-theta * v[1], theta * v[0]];
    let mut reg = Register::new(60, 60);
    for seed in 0..50 {
        for noisy in [true, false] {
            let recipe = Recipe {
                linear: similarity(theta, 1.0),
                noise: if noisy { 1.0 } else { 0.0 },
                ..Recipe::clean(60)
            };
            let scene = Scene::new(500 + seed, &recipe);
            let out = register(
                &mut reg,
                &scene.reference,
                &scene.frame,
                scene.prediction,
                Model::Translation,
            );
            assert_eq!(out.refused, [None; 3]);
            let sol = out.solution.unwrap();
            assert_eq!(sol.model, Model::Translation);
            let lever = sol.unmodelled_rotation.expect("the rotation flagged");
            let truth = scene.true_delta(HELD);
            let predicted = j_times(lever);
            let error = [truth[0] - sol.held.delta[0], truth[1] - sol.held.delta[1]];
            assert!(
                (error[0].powi(2) + error[1].powi(2)).sqrt() > 2.5,
                "the error {error:?}"
            );
            let rest = [error[0] - predicted[0], error[1] - predicted[1]];
            let far = scene
                .reference
                .iter()
                .map(|s| {
                    ((HELD[0] - s.position[0]).powi(2) + (HELD[1] - s.position[1]).powi(2)).sqrt()
                })
                .fold(0.0, f64::max);
            let second = 9.0 * (theta * theta / 2.0 + theta.powi(3) / 6.0) * far;
            let norm = (rest[0].powi(2) + rest[1].powi(2)).sqrt();
            if noisy {
                // Shorten the remainder by the second order's bound, then judge it by the fit's σ.
                let k = ((norm - second).max(0.0)) / norm.max(f64::MIN_POSITIVE);
                let e2 = common::normalised_error(
                    [rest[0] * k, rest[1] * k],
                    [0.0, 0.0],
                    &sol.held.covariance,
                );
                assert!(e2 < 30.0, "seed {seed}: e² = {e2}, the remainder {rest:?}");
            } else {
                assert!(
                    norm <= second,
                    "seed {seed}: the remainder {norm} > {second}"
                );
            }
        }
    }

    // Equal isotropic covariances: c is the barycentre.
    let reference: Vec<_> = [
        [100.0, 200.0],
        [1300.0, 250.0],
        [700.0, 1000.0],
        [400.0, 640.0],
    ]
    .iter()
    .map(|&p| star(p, iso(0.1)))
    .collect();
    let frame: Vec<_> = reference
        .iter()
        .map(|s| frame_star(s.position, iso(0.1)))
        .collect();
    let out = register(
        &mut reg,
        &reference,
        &frame,
        exact_identity(),
        Model::Translation,
    );
    let lever = out.solution.unwrap().unmodelled_rotation.unwrap();
    let c = [2500.0 / 4.0, 2090.0 / 4.0];
    assert!((lever[0] - (HELD[0] - c[0])).abs() < 1e-9);
    assert!((lever[1] - (HELD[1] - c[1])).abs() < 1e-9);
}

/// No model represented in f64: reference positions of 10²⁰⁰ px overflow the similarity's
/// scatter (refused `NotRepresentable`) but not the translation; centroid covariances of 10⁻³⁰⁷
/// px², twenty of them, overflow the translation's normal matrix: no solution, each matched star
/// rejected for it.
#[test]
fn what_f64_cannot_represent_is_refused_down_the_ladder() {
    let reference: Vec<_> = [[1e200, 0.0], [0.0, 1e200], [-1e200, 3e199]]
        .iter()
        .map(|&p| star(p, iso(0.1)))
        .collect();
    let frame: Vec<_> = reference
        .iter()
        .map(|s| frame_star(s.position, iso(0.1)))
        .collect();
    let mut reg = Register::new(20, 20);
    let out = register(
        &mut reg,
        &reference,
        &frame,
        exact_identity(),
        Model::Similarity,
    );
    assert_eq!(
        out.refused[0],
        Some(ModelRefusal {
            model: Model::Similarity,
            why: Why::NotRepresentable
        })
    );
    assert_eq!(out.solution.unwrap().model, Model::Translation);

    let tiny = cyclops_register::Covariance2 {
        xx: 1e-307,
        xy: 0.0,
        yy: 1e-307,
    };
    let reference: Vec<_> = (0..20)
        .map(|k| star([30.0 * k as f64, 7.0 * k as f64], tiny))
        .collect();
    let frame: Vec<_> = reference
        .iter()
        .map(|s| frame_star(s.position, tiny))
        .collect();
    let out = register(
        &mut reg,
        &reference,
        &frame,
        exact_identity(),
        Model::Translation,
    );
    assert_eq!(out.solution, None);
    assert_eq!(
        out.refused,
        [
            Some(ModelRefusal {
                model: Model::Translation,
                why: Why::NotRepresentable
            }),
            None,
            None
        ]
    );
    assert_eq!(out.indicators.matched, 20);
    for (k, s) in out.stars.iter().enumerate() {
        assert_eq!(*s, Status::Rejected(Rejection::NoSolution { reference: k }));
    }
}
