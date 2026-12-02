// SOURCE: cyclops — 4_Firmware/register/tests/determinism.rs, bit for bit, and bounded
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! Deterministic: two identical runs give identical results, bit for bit, the order of the
//! rejected stars included — in a fresh register, in a reused one, in a clone. Bounded: a
//! registration allocates nothing (its buffers, allocated by `Register::new`, keep their address
//! over frames of every size up to the capacity).

mod common;

use common::{HELD, Recipe, Scene, Truth};
use cyclops_register::{
    CLIP, GATE, Input, MEDIAN_CHI2_2, Model, Register, Registration, Rejection, Status,
};

/// A scene through every path: 300 stars, missing, intruders, spurious; a third of the stars
/// hinted, one hint wrong (far), two frame stars on one reference.
fn busy(seed: u64) -> Scene {
    let mut scene = Scene::new(seed, &Recipe::rough(300));
    for (k, (f, t)) in scene.frame.iter_mut().zip(&scene.truth).enumerate() {
        if let Truth::Star(j) = t
            && k % 3 == 0
        {
            f.expected = Some(*j);
        }
    }
    scene.frame[1].expected = Some(0);
    let twin = scene.frame[2];
    scene.frame.push(twin);
    scene.truth.push(Truth::Spurious);
    scene
}

/// The result as text: Rust's `Debug` of an f64 is its shortest round-trip, one string per bit
/// pattern (but NaN's payloads, which never occur here).
fn text(r: &Registration<'_>) -> String {
    format!("{r:?}")
}

fn input(scene: &Scene, model: Model) -> Input<'_> {
    Input {
        reference: &scene.reference,
        frame: &scene.frame,
        prediction: scene.prediction,
        held: HELD,
        model,
    }
}

#[test]
fn two_identical_runs_are_identical_bit_for_bit() {
    let (a, b) = (busy(1), busy(2));
    for model in [Model::Translation, Model::Similarity, Model::Affine] {
        let mut fresh = Register::new(300, 400);
        let first = text(&fresh.register(&input(&a, model)).unwrap());
        assert!(first.contains("LostToNearer") && first.contains("Outlier"));
        assert!(first.contains("OutsideGate") && first.contains("NoReferenceInGate"));

        let mut reused = Register::new(300, 400);
        reused.register(&input(&b, Model::Affine)).unwrap();
        let _ = reused.register(&input(&a, model)).map(|r| r.solution);
        let mut clone = reused.clone();
        reused.register(&input(&b, Model::Translation)).unwrap();
        assert_eq!(text(&reused.register(&input(&a, model)).unwrap()), first);
        assert_eq!(text(&clone.register(&input(&a, model)).unwrap()), first);
        assert_eq!(
            text(&Register::new(301, 999).register(&input(&a, model)).unwrap()),
            first
        );
    }
}

/// The rejected stars, in the frame's order, with their reasons: the same list twice.
#[test]
fn the_rejected_stars_are_in_the_frames_order() {
    let a = busy(3);
    let mut reg = Register::new(300, 400);
    let list = |reg: &mut Register| -> Vec<(usize, Rejection)> {
        reg.register(&input(&a, Model::Similarity))
            .unwrap()
            .stars
            .iter()
            .enumerate()
            .filter_map(|(i, s)| match s {
                Status::Rejected(r) => Some((i, *r)),
                Status::Retained { .. } => None,
            })
            .collect()
    };
    let first = list(&mut reg);
    assert!(first.len() > 30);
    assert!(first.windows(2).all(|w| w[0].0 < w[1].0));
    let again: Vec<_> = list(&mut reg);
    assert_eq!(format!("{first:?}"), format!("{again:?}"));
}

/// The buffers keep their address over frames of 1 to 400 stars: nothing is reallocated, and the
/// per-frame path allocates nothing it would have to keep.
#[test]
fn the_buffers_are_never_reallocated() {
    let mut reg = Register::new(300, 400);
    let scene = busy(4);
    let at = reg
        .register(&input(&scene, Model::Affine))
        .unwrap()
        .stars
        .as_ptr();
    for n in [1, 7, 150, 301, 400] {
        let frame = &scene.frame[..n.min(scene.frame.len())];
        let out = reg
            .register(&Input {
                frame,
                ..input(&scene, Model::Affine)
            })
            .unwrap();
        assert_eq!(out.stars.as_ptr(), at);
        assert_eq!(out.stars.len(), frame.len());
    }
}

/// The constants are the quantiles they say: `−2·ln p` for χ² with 2 degrees of freedom.
#[test]
fn the_constants_are_their_quantiles() {
    let close = |a: f64, b: f64| (a - b).abs() <= 4.0 * f64::EPSILON * b;
    assert!(close(GATE, -2.0 * 1e-4f64.ln()));
    assert!(close(CLIP, -2.0 * 0.0027f64.ln()));
    assert!(close(MEDIAN_CHI2_2, 2.0 * 2.0f64.ln()));
}
