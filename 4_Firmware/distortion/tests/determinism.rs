// SOURCE: cyclops — 4_Firmware/distortion/tests/determinism.rs
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! Two identical runs are identical, bit for bit: the fit (everything it returns, compared through
//! `Debug`, which writes every f64 exactly, -0.0 included), its applications and its predictions.
//! Nothing in the crate reads a clock, a thread count or a hash order.

mod common;
use common::*;

#[test]
fn two_runs_are_identical_bit_for_bit() {
    let mut world = World::new(Truth::tangential(), 11);
    world.false_fraction = 0.1;
    let sky = sky(&world);
    let a = fit(&sky);
    let b = fit(&sky);
    assert_eq!(format!("{a:?}"), format!("{b:?}"));
    let p = [101.25, 977.5];
    let c = [[0.01, 0.002], [0.002, 0.02]];
    let (da, db) = (
        a.distortion().ideal(p, c).unwrap(),
        b.distortion().ideal(p, c).unwrap(),
    );
    assert_eq!(format!("{da:?}"), format!("{db:?}"));
    let (oa, ob) = (
        a.distortion().observed(p, c).unwrap(),
        b.distortion().observed(p, c).unwrap(),
    );
    assert_eq!(format!("{oa:?}"), format!("{ob:?}"));
    let v = sky.pairs[2][17].catalogue;
    assert_eq!(
        format!("{:?}", a.project(2, v)),
        format!("{:?}", b.project(2, v))
    );
}
