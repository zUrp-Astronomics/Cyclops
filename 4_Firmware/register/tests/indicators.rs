// SOURCE: cyclops — 4_Firmware/register/tests/indicators.rs, the indicators of the frame's validity
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! The indicators of the frame's validity, returned with each registration and deciding nothing:
//! the stars matched, the fraction the robust fit rejected, the mass.
//!
//! The mass is `R = ΣF_frame / ΣF_reference` over the matched pairs, `σ_R = √(σ_F² + R²·σ_G²)/G`
//! (`σ_F² = Σσ_fᵢ²`, `σ_G² = Σσ_gᵢ²`, G the reference's sum). Halving a flux is exact in binary,
//! and so is halving a sum: a frame whose fluxes are exactly half the reference's gives exactly
//! 0.5, bit for bit, whatever stars are missing.

mod common;

use common::{HELD, Recipe, Rng, Scene, Truth, exact_identity, frame_star, iso, star};
use cyclops_register::{FrameStar, Input, Mass, Model, Register, Registration, Status};

fn run<'a>(reg: &'a mut Register, scene: &Scene) -> Registration<'a> {
    reg.register(&Input {
        reference: &scene.reference,
        frame: &scene.frame,
        prediction: scene.prediction,
        held: HELD,
        model: Model::Similarity,
    })
    .unwrap()
}

fn hinted(seed: u64, recipe: &Recipe) -> Scene {
    let mut scene = Scene::new(seed, recipe);
    for (f, t) in scene.frame.iter_mut().zip(&scene.truth) {
        if let Truth::Star(j) | Truth::Intruder(j) = t {
            f.expected = Some(*j);
        }
    }
    scene
}

/// A fall of 50 % of every flux (a cloud) gives a ratio of 0.5 within its uncertainty — within
/// 4σ_R on each of 20 fields of 300 stars, 10 % of them missing — and every star stays matched:
/// the same stars as with the fluxes untouched.
#[test]
fn a_fall_of_half_the_flux_gives_half_within_its_uncertainty() {
    let recipe = Recipe {
        missing: 0.1,
        ..Recipe::clean(300)
    };
    let mut reg = Register::new(300, 300);
    for seed in 0..20 {
        let mut scene = hinted(300 + seed, &recipe);
        let before = run(&mut reg, &scene).indicators.matched;
        let mut rng = Rng::new(9_000 + seed);
        for (f, t) in scene.frame.iter_mut().zip(&scene.truth) {
            let Truth::Star(j) = t else { unreachable!() };
            let half = 0.5 * scene.reference[*j].flux;
            let sigma = half.sqrt() + 10.0;
            f.star.flux = half + sigma * rng.normal();
            f.star.flux_sigma = sigma;
        }
        let out = run(&mut reg, &scene);
        assert_eq!(out.indicators.matched, before);
        assert_eq!(out.indicators.matched, scene.frame.len(), "seed {seed}");
        match out.indicators.mass {
            Mass::Ratio { ratio, sigma } => {
                assert!(
                    (ratio - 0.5).abs() <= 4.0 * sigma,
                    "seed {seed}: {ratio} ± {sigma}"
                );
                // About 1/√ΣF of relative precision: a few 10⁻⁴ here, not a vacuous bound.
                assert!(sigma < 1e-3, "σ_R = {sigma}");
            }
            other => panic!("{other:?}"),
        }
    }
}

/// An unchanged frame gives 1, exactly: the same fluxes summed in the same order. Its σ is
/// `√2·√(Σσ²)/ΣF`.
#[test]
fn an_unchanged_frame_gives_one() {
    let scene = Scene::new(11, &Recipe::clean(100));
    let frame: Vec<_> = scene
        .reference
        .iter()
        .enumerate()
        .map(|(j, s)| FrameStar {
            star: *s,
            expected: Some(j),
        })
        .collect();
    let mut reg = Register::new(100, 100);
    let out = reg
        .register(&Input {
            reference: &scene.reference,
            frame: &frame,
            prediction: exact_identity(),
            held: HELD,
            model: Model::Similarity,
        })
        .unwrap();
    assert_eq!(out.indicators.matched, 100);
    let g: f64 = scene.reference.iter().map(|s| s.flux).sum();
    let v: f64 = scene.reference.iter().map(|s| s.flux_sigma.powi(2)).sum();
    match out.indicators.mass {
        Mass::Ratio { ratio, sigma } => {
            assert_eq!(ratio, 1.0);
            assert!((sigma - (2.0 * v).sqrt() / g).abs() < 1e-15);
        }
        other => panic!("{other:?}"),
    }
}

/// Stars missing do not move the ratio: their fluxes leave both sums. Fluxes exactly halved, 30 %
/// of the stars taken out (and the rest shuffled by the scene's order): exactly 0.5.
#[test]
fn missing_stars_do_not_move_the_ratio() {
    let recipe = Recipe {
        missing: 0.3,
        ..Recipe::clean(200)
    };
    let mut scene = hinted(12, &recipe);
    for (f, t) in scene.frame.iter_mut().zip(&scene.truth) {
        let Truth::Star(j) = t else { unreachable!() };
        f.star.flux = 0.5 * scene.reference[*j].flux;
    }
    let mut reg = Register::new(200, 200);
    let out = run(&mut reg, &scene);
    assert!(out.indicators.matched < 160);
    assert!(matches!(out.indicators.mass, Mass::Ratio { ratio, .. } if ratio == 0.5));
}

/// A star of negative flux (a faint one after the background's subtraction) is accepted, matched,
/// and counted in the sums.
#[test]
fn a_negative_flux_is_accepted() {
    let mut reference = vec![
        star([100.0, 100.0], iso(0.1)),
        star([800.0, 600.0], iso(0.1)),
    ];
    reference[0].flux = -30.0;
    let mut frame: Vec<_> = reference
        .iter()
        .map(|s| frame_star(s.position, iso(0.1)))
        .collect();
    frame[0].star.flux = -12.0;
    let mut reg = Register::new(2, 2);
    let out = reg
        .register(&Input {
            reference: &reference,
            frame: &frame,
            prediction: exact_identity(),
            held: HELD,
            model: Model::Similarity,
        })
        .unwrap();
    assert!(matches!(
        out.stars[0],
        Status::Retained { reference: 0, .. }
    ));
    assert_eq!(out.indicators.matched, 2);
    assert!(matches!(out.indicators.mass, Mass::Ratio { ratio, .. } if ratio == 988.0 / 970.0));
}

/// A reference sum ≤ 0 over the matched pairs leaves the ratio undefined, with that sum; the frame
/// is not refused, and its fit is there. No matched star at all: the same, with a null sum.
#[test]
fn a_reference_sum_not_positive_leaves_the_ratio_undefined() {
    let mut reference: Vec<_> = [[100.0, 100.0], [800.0, 600.0], [300.0, 900.0]]
        .iter()
        .map(|&p| star(p, iso(0.1)))
        .collect();
    reference[0].flux = -10.0;
    reference[1].flux = 4.0;
    reference[2].flux = 5.0;
    let frame: Vec<_> = reference
        .iter()
        .map(|s| frame_star(s.position, iso(0.1)))
        .collect();
    let mut reg = Register::new(3, 3);
    let input = Input {
        reference: &reference,
        frame: &frame,
        prediction: exact_identity(),
        held: HELD,
        model: Model::Similarity,
    };
    let out = reg.register(&input).unwrap();
    assert_eq!(
        out.indicators.mass,
        Mass::Undefined {
            reference_sum: -1.0
        }
    );
    assert!(out.solution.is_some());

    let far: Vec<_> = frame
        .iter()
        .map(|f| frame_star([f.star.position[0] + 50.0, f.star.position[1]], iso(0.1)))
        .collect();
    let out = reg
        .register(&Input {
            frame: &far,
            ..input
        })
        .unwrap();
    assert_eq!(out.indicators.matched, 0);
    assert_eq!(out.indicators.mass, Mass::Undefined { reference_sum: 0.0 });
    assert_eq!(out.indicators.rejected_fraction(), None);
    assert_eq!(out.solution, None);
}

/// The fraction rejected by the robust fit counts the intruders: on 20 fields of 300 stars with
/// 10 % of intruders (centroids off by 2 to 5 px, beyond 6.7σ), every matched intruder is
/// rejected as an outlier, and the true stars rejected are within the honest cut's 0.27 % (over
/// about 4 900, at `n·p + 4√(n·p) + 1`); the fraction is `outliers / matched`.
#[test]
fn the_rejected_fraction_counts_the_intruders() {
    let recipe = Recipe {
        intruders: 0.1,
        ..Recipe::clean(300)
    };
    let mut reg = Register::new(300, 300);
    let (mut honest, mut honest_out) = (0usize, 0usize);
    for seed in 0..20 {
        let scene = hinted(400 + seed, &recipe);
        let out = run(&mut reg, &scene);
        let mut intruders = 0;
        for (s, t) in out.stars.iter().zip(&scene.truth) {
            match (t, s) {
                (
                    Truth::Intruder(_),
                    Status::Rejected(cyclops_register::Rejection::Outlier { .. }),
                ) => intruders += 1,
                (Truth::Intruder(_), Status::Retained { .. }) => {
                    panic!("seed {seed}: an intruder kept")
                }
                (Truth::Star(_), Status::Retained { .. }) => honest += 1,
                (Truth::Star(_), Status::Rejected(cyclops_register::Rejection::Outlier { .. })) => {
                    honest += 1;
                    honest_out += 1;
                }
                _ => {}
            }
        }
        let i = out.indicators;
        assert!(i.outliers >= intruders);
        assert!(intruders > 15, "seed {seed}: {intruders} intruders matched");
        assert_eq!(
            i.rejected_fraction(),
            Some(i.outliers as f64 / i.matched as f64)
        );
    }
    let m = honest as f64 * 0.0027;
    assert!(
        honest_out as f64 <= m + 4.0 * m.sqrt() + 1.0,
        "{honest_out} true stars rejected of {honest}"
    );
}
