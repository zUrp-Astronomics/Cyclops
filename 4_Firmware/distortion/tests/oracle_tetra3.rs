// SOURCE: cyclops — 4_Firmware/distortion/tests/oracle_tetra3.rs
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! tetra3 as an oracle: the model is tetra3 0.14.0's `RadialDistortion` (Brown-Conrady,
//! `src/distortion/radial.rs`), and `Distortion::brown_conrady` gives its coefficients. On a fitted
//! model of all five terms, over a grid of the domain:
//! - the inverse application (`observed`) is tetra3's `distort`, within 10⁻⁹ px (both are the same
//!   polynomial, evaluated in another order: a few ulps of 10³ px, 10⁻¹³ px);
//! - the direct application (`ideal`) is tetra3's `undistort`, within 10⁻⁸ px (tetra3's Newton
//!   stops when its squared residual is under 10⁻²⁰ px² or its step under 10⁻¹² px: its answer is
//!   good to ~10⁻¹⁰ px, ours to 3·10⁻¹¹).
//!
//! tetra3 works about the image's centre; the crate in the sensor's pixels: the test subtracts
//! the optical centre, here fitted (the sky's is 23 px from the one given). tetra3 is a dependency
//! of this crate's tests only.

mod common;
use common::*;
use tetra3::RadialDistortion;

#[test]
fn the_model_is_tetra3s_brown_conrady() {
    let full = Truth::full();
    let mut world = World::new(full, 2);
    world.principal = [20.0, -12.0];
    let cal = fit(&sky(&world));
    let d = cal.distortion();
    assert_eq!(
        d.order().parameters(),
        7,
        "every term is compared, the centre fitted"
    );
    let bc = d.brown_conrady();
    assert_eq!(bc.centre, d.centre());
    let c = bc.centre;
    let t3 = RadialDistortion::with_tangential(bc.k1, bc.k2, bc.k3, bc.p1, bc.p2);
    let mut compared = 0;
    for i in 0..=(WIDTH as usize / 32) {
        for j in 0..=(HEIGHT as usize / 32) {
            let p = [32.0 * i as f64, 32.0 * j as f64];
            let seen = d.observed(p, TINY).unwrap();
            let (x, y) = t3.distort(p[0] - c[0], p[1] - c[1]);
            let e = (seen.position[0] - c[0] - x)
                .abs()
                .max((seen.position[1] - c[1] - y).abs());
            assert!(e <= 1e-9, "distort at {p:?}: {e} px");
            let ideal = d.ideal(p, TINY).unwrap();
            if ideal.extrapolated {
                continue;
            }
            let (x, y) = t3.undistort(p[0] - c[0], p[1] - c[1]);
            let e = (ideal.position[0] - c[0] - x)
                .abs()
                .max((ideal.position[1] - c[1] - y).abs());
            assert!(e <= 1e-8, "undistort at {p:?}: {e} px");
            compared += 1;
        }
    }
    assert!(compared > 400, "{compared} points compared");
}
