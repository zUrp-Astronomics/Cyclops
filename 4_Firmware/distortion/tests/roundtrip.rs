// SOURCE: cyclops — 4_Firmware/distortion/tests/roundtrip.rs
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! The round trip, and the domain.
//!
//! **The round trip**: over a grid of the sensor (every 16 px), every point inside the domain goes
//! through the direct application then the inverse, and the other way, and comes back within
//! 10⁻⁹ px. The tolerance: Newton's method stops at `|D(s) − y|∞ ≤ 64·ε·(|y|∞ + ρ)`, 3·10⁻¹¹ px
//! here; the error on s is that residual through `J⁻¹`, whose norm is within a few % of 1 in the
//! domain (distortions of a few px over 900); one more evaluation adds a few ulps (10⁻¹³ px).
//! 10⁻⁹ px is thirty times that, and 10⁻⁷ of the smallest centroid uncertainty (0.01 px).
//!
//! **The domain**: stars in a disk of 300 px about the centre; the corners are outside, marked as
//! an extrapolation by both applications; the centre is inside, not marked.

mod common;
use common::*;
use cyclops_distortion::ApplyError;

const TOLERANCE: f64 = 1e-9;

fn round_trip(truth: Truth) {
    let cal = fit(&sky(&World::new(truth, 5)));
    let d = cal.distortion();
    let mut inside = 0;
    let mut total = 0;
    for i in 0..=(WIDTH as usize / 16) {
        for j in 0..=(HEIGHT as usize / 16) {
            let p = [16.0 * i as f64, 16.0 * j as f64];
            total += 1;
            let ideal = d.ideal(p, TINY).expect("invertible in the domain");
            if ideal.extrapolated {
                continue;
            }
            inside += 1;
            let back = d.observed(ideal.position, TINY).unwrap();
            assert!(!back.extrapolated);
            let e = (back.position[0] - p[0])
                .abs()
                .max((back.position[1] - p[1]).abs());
            assert!(e <= TOLERANCE, "direct then inverse at {p:?}: {e} px");
            let seen = d.observed(p, TINY).unwrap();
            let again = d.ideal(seen.position, TINY).unwrap();
            let e = (again.position[0] - p[0])
                .abs()
                .max((again.position[1] - p[1]).abs());
            assert!(e <= TOLERANCE, "inverse then direct at {p:?}: {e} px");
        }
    }
    assert!(
        inside * 10 >= total * 8,
        "{inside} of {total} grid points in the domain"
    );
}

#[test]
fn the_round_trip_of_a_barrel() {
    round_trip(Truth::barrel());
}

#[test]
fn the_round_trip_of_a_decentred_lens() {
    round_trip(Truth::tangential());
}

#[test]
fn the_round_trip_of_an_equidistant_lens() {
    round_trip(Truth::Equidistant);
}

#[test]
fn an_extrapolation_is_marked() {
    let mut world = World::new(Truth::barrel(), 6);
    world.disk = Some(300.0);
    let cal = fit(&sky(&world));
    let d = cal.distortion();
    assert!(
        d.domain()
            .iter()
            .all(|p| (p[0] - CENTRE[0]).hypot(p[1] - CENTRE[1]) <= 301.0)
    );
    assert!(!d.ideal(CENTRE, TINY).unwrap().extrapolated);
    assert!(!d.observed(CENTRE, TINY).unwrap().extrapolated);
    for corner in [
        [0.0, 0.0],
        [WIDTH - 1.0, 0.0],
        [0.0, HEIGHT - 1.0],
        [WIDTH - 1.0, HEIGHT - 1.0],
    ] {
        assert!(
            d.ideal(corner, TINY).unwrap().extrapolated,
            "direct at {corner:?}"
        );
        assert!(
            d.observed(corner, TINY).unwrap().extrapolated,
            "inverse at {corner:?}"
        );
    }
    // A prediction outside the domain is marked too: the direction the fit images near a corner.
    let r = cal.attitudes()[0].rotation;
    let toward = |p: [f64; 2]| {
        let q = [
            (p[0] - CENTRE[0]) / cal.focal(),
            (p[1] - CENTRE[1]) / cal.focal(),
            1.0,
        ];
        let n = (q[0] * q[0] + q[1] * q[1] + 1.0).sqrt();
        transpose_mul(&r, [q[0] / n, q[1] / n, q[2] / n])
    };
    assert!(cal.project(0, toward([20.0, 20.0])).unwrap().extrapolated);
    assert!(!cal.project(0, toward(CENTRE)).unwrap().extrapolated);
    // Each stored star is inside its own domain (the hull's vertices and edges are inside).
    for p in d.domain() {
        assert!(!d.ideal(*p, TINY).unwrap().extrapolated);
    }
}

/// Where the model has no inverse, the direct application says so: a barrel of r³ alone folds
/// beyond `r = ρ·√(ρ/(3·|a1|))` (5 600 px here) and has no observed position beyond two thirds of
/// that radius; NaN is refused.
#[test]
fn where_the_model_has_no_inverse_it_is_refused() {
    let world = World::new(
        Truth::BrownConrady {
            k1: -8.0 / CORNER.powi(3),
            k2: 0.0,
            k3: 0.0,
            p1: 0.0,
            p2: 0.0,
        },
        8,
    );
    let cal = fit(&sky(&world));
    let d = cal.distortion();
    assert_eq!(d.order().radial, 1);
    assert_eq!(d.ideal([1e5, 1e5], TINY), Err(ApplyError::NotInvertible));
    assert_eq!(d.ideal([f64::NAN, 0.0], TINY), Err(ApplyError::NotFinite));
    assert_eq!(
        d.observed([0.0, f64::INFINITY], TINY),
        Err(ApplyError::NotFinite)
    );
    assert_eq!(
        d.ideal([0.0, 0.0], [[1.0, 0.5], [0.4, 1.0]]),
        Err(ApplyError::CovarianceNotSymmetric)
    );
    assert_eq!(
        d.ideal([0.0, 0.0], [[1.0, 2.0], [2.0, 1.0]]),
        Err(ApplyError::CovarianceNotPositiveDefinite)
    );
    assert_eq!(
        d.observed([0.0, 0.0], [[f64::NAN, 0.0], [0.0, 1.0]]),
        Err(ApplyError::CovarianceNotFinite)
    );
}
