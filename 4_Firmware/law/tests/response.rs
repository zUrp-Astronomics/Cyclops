// SOURCE: cyclops — 4_Firmware/law/tests/response.rs, the response M̂: conditioning, refusal
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! An ill-conditioned M̂ is legitimate (near the pole in EQ) and accepted, its conditioning
//! returned; only a M̂ whose inverse is not finite is refused.

// The two axes are indexed together across several arrays: a range reads plainer than zips.
#![allow(clippy::needless_range_loop)]

mod common;

use common::*;
use cyclops_law::{Bounds, Error, Field, Input, Law, Matrix, Outcome};

fn input(response: Matrix) -> Input {
    Input {
        date: 0.0,
        deviation: [1.0 * ARCSEC, 1.0 * ARCSEC],
        drift: [0.0, 0.0],
        periodic: [0.0, 0.0],
        confidence: 1.0,
        response,
        time_constant: 2.0,
        dead_zone: 0.0,
    }
}

fn law() -> Law {
    Law::new(Bounds {
        value: VALUE,
        step: VALUE.map(|v| 2.0 * v),
        period: 1.0,
    })
    .unwrap()
}

fn step(response: Matrix) -> Result<cyclops_law::Command, Error> {
    law().step(&input(response)).map(|o| match o {
        Outcome::Command(c) => c,
        Outcome::Wait { .. } => unreachable!(),
    })
}

/// Near the pole in EQ (cos δ = 10⁻³): no error. The demand on column 1, 0.5″/s of ξ over
/// 10⁻³, 500″/s, is held at the sidereal rate by the bound of value, flagged; column 2 is free
/// (0.5″/s); the conditioning is 10³, within 10⁻¹². The same, turned on both sides by rotations
/// (the singular values do not change): 10³ within 10⁻⁹.
#[test]
fn a_nearly_singular_response_is_accepted_and_held_by_the_bound_of_value() {
    let near_pole = [[1e-3, 0.0], [0.0, 1.0]];
    let c = step(near_pole).unwrap();
    assert_eq!(c.command[0], VALUE[0]);
    assert_eq!(c.value_bound, [true, false]);
    assert!((c.command[1] - 0.5 * ARCSEC).abs() <= 1e-15 * ARCSEC);
    assert!((c.condition - 1e3).abs() <= 1e-12 * 1e3);
    let turned = matmul(&rotation(0.7), &matmul(&near_pole, &rotation(-1.9)));
    let c = step(turned).unwrap();
    assert!((c.condition - 1e3).abs() <= 1e-9 * 1e3, "{}", c.condition);
}

/// The conditioning is σ_max/σ_min: on 1 000 matrices `R(θ₁)·diag(s₁, s₂)·R(θ₂)` of known
/// singular values (ratios up to 10⁶, scales from 10⁻⁶ to 10⁶, either sign of determinant),
/// within 10⁻⁹ of `s₁/s₂` relative (the rounding of the products, amplified by the ratio at most).
#[test]
fn the_conditioning_is_the_ratio_of_the_singular_values() {
    let mut rng = Rng::new(60);
    for _ in 0..1000 {
        let scale = 10f64.powf(12.0 * rng.uniform() - 6.0);
        let ratio = 10f64.powf(6.0 * rng.uniform());
        let flip = if rng.uniform() < 0.5 { -1.0 } else { 1.0 };
        let m = matmul(
            &rotation(std::f64::consts::TAU * rng.uniform()),
            &matmul(
                &[[scale * ratio, 0.0], [0.0, flip * scale]],
                &rotation(std::f64::consts::TAU * rng.uniform()),
            ),
        );
        let c = step(m).unwrap();
        assert!(
            (c.condition - ratio).abs() <= 1e-9 * ratio,
            "{} against {ratio}",
            c.condition
        );
    }
    assert!((step([[2.0, 0.0], [0.0, 2.0]]).unwrap().condition - 1.0).abs() <= 1e-15);
}

/// Refused, `NotInvertible`: the null matrix, rank 1, and a M̂ whose inverse overflows
/// (entries 10⁻³¹⁰, inverse 10³¹⁰); refused, `NotFinite`: a NaN or an infinite entry. Accepted, its
/// inverse finite: entries of 10⁻³⁰⁰ (whose determinant 10⁻⁶⁰⁰ underflows: the scaling keeps it),
/// of 10³⁰⁰ (whose determinant overflows), and a matrix singular to 2⁻⁵² (conditioning about
/// 2⁵⁴ = 1.8·10¹⁶, returned).
#[test]
fn only_a_response_without_a_finite_inverse_is_refused() {
    for m in [
        [[0.0, 0.0], [0.0, 0.0]],
        [[1.0, 2.0], [2.0, 4.0]],
        [[1e-310, 0.0], [0.0, 1e-310]],
    ] {
        assert_eq!(step(m), Err(Error::NotInvertible), "{m:?}");
    }
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        for (i, j) in [(0, 0), (0, 1), (1, 0), (1, 1)] {
            let mut m = [[1.0, 0.0], [0.0, 1.0]];
            m[i][j] = bad;
            assert_eq!(
                step(m),
                Err(Error::NotFinite {
                    field: Field::Response
                })
            );
        }
    }
    for tiny in [1e-300, 1e300] {
        let c = step([[tiny, 0.0], [0.0, tiny]]).unwrap();
        assert!((c.condition - 1.0).abs() <= 1e-15);
    }
    let c = step([[1.0, 1.0], [1.0, 1.0 + f64::EPSILON]]).unwrap();
    assert!(c.condition > 1e16 && c.condition.is_finite());
}
