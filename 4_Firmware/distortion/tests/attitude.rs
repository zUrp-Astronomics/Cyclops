// SOURCE: cyclops — 4_Firmware/distortion/tests/attitude.rs
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! The convention of an initial attitude (`initial_rotation`): at roll 0 the north is up on the
//! image (−y) and the east to the left (−x), the sky seen from inside; a roll of +90° brings the
//! north to the left — counterclockwise on the displayed image (x right, y down); the rotation is
//! proper (orthonormal, determinant +1) and its third row is the centre; at a pole it is defined.

use cyclops_distortion::initial_rotation;

fn apply(r: &[[f64; 3]; 3], v: [f64; 3]) -> [f64; 3] {
    [0, 1, 2].map(|i| r[i][0] * v[0] + r[i][1] * v[1] + r[i][2] * v[2])
}

fn proper(r: &[[f64; 3]; 3]) {
    for i in 0..3 {
        for j in 0..3 {
            let dot: f64 = (0..3).map(|k| r[i][k] * r[j][k]).sum();
            assert!((dot - if i == j { 1.0 } else { 0.0 }).abs() < 1e-15);
        }
    }
    let det = r[0][0] * (r[1][1] * r[2][2] - r[1][2] * r[2][1])
        - r[0][1] * (r[1][0] * r[2][2] - r[1][2] * r[2][0])
        + r[0][2] * (r[1][0] * r[2][1] - r[1][1] * r[2][0]);
    assert!((det - 1.0).abs() < 1e-15);
}

#[test]
fn the_north_is_up_and_the_east_left_at_roll_zero() {
    let (ra, dec) = (30.0_f64.to_radians(), 20.0_f64.to_radians());
    let d = [dec.cos() * ra.cos(), dec.cos() * ra.sin(), dec.sin()];
    let r = initial_rotation(&d, 0.0);
    proper(&r);
    assert_eq!(r[2], d);
    let north = apply(&r, [0.0, 0.0, 1.0]);
    assert!(
        north[0].abs() < 1e-15 && north[1] < 0.0,
        "north up: {north:?}"
    );
    let east = [-ra.sin(), ra.cos(), 0.0];
    let e = apply(&r, east);
    assert!(e[0] < 0.0 && e[1].abs() < 1e-15, "east left: {e:?}");
    // A roll of +90°: the north to the left.
    let r = initial_rotation(&d, std::f64::consts::FRAC_PI_2);
    proper(&r);
    let north = apply(&r, [0.0, 0.0, 1.0]);
    assert!(
        north[0] < 0.0 && north[1].abs() < 1e-15,
        "north left: {north:?}"
    );
}

#[test]
fn a_pole_is_defined() {
    for d in [[0.0, 0.0, 1.0], [0.0, 0.0, -1.0]] {
        let r = initial_rotation(&d, 0.3);
        proper(&r);
        assert_eq!(r[2], d);
    }
}
