// SOURCE: cyclops — 4_Firmware/skysim/src/linalg.rs, the 3-vectors and 3×3 rotations
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! The few vector operations the geometry needs, on `[f64; 3]`. The local frame is **NWU**,
//! right-handed: x towards the north point of the horizon, y towards the west point, z towards the
//! zenith.

pub(crate) type V3 = [f64; 3];
/// Row-major: `m[i][j]` is row i, column j.
pub(crate) type M3 = [[f64; 3]; 3];

pub(crate) fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub(crate) fn cross(a: V3, b: V3) -> V3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

pub(crate) fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

pub(crate) fn scale(a: V3, k: f64) -> V3 {
    [a[0] * k, a[1] * k, a[2] * k]
}

pub(crate) fn norm(a: V3) -> f64 {
    dot(a, a).sqrt()
}

/// `a` over its norm, or `None` when the norm is zero (the direction is undefined).
pub(crate) fn unit(a: V3) -> Option<V3> {
    let n = norm(a);
    (n > 0.0 && n.is_finite()).then(|| scale(a, 1.0 / n))
}

pub(crate) fn mul_mv(m: &M3, v: V3) -> V3 {
    [dot(m[0], v), dot(m[1], v), dot(m[2], v)]
}

pub(crate) fn mul_mm(a: &M3, b: &M3) -> M3 {
    let mut r = [[0.0; 3]; 3];
    for (i, row) in r.iter_mut().enumerate() {
        for (j, x) in row.iter_mut().enumerate() {
            *x = a[i][0] * b[0][j] + a[i][1] * b[1][j] + a[i][2] * b[2][j];
        }
    }
    r
}

/// The rotation by `angle` (rad) about the unit vector `axis`, right-hand rule (Rodrigues).
pub(crate) fn rotation(axis: V3, angle: f64) -> M3 {
    let (s, c) = angle.sin_cos();
    let t = 1.0 - c;
    let [x, y, z] = axis;
    [
        [t * x * x + c, t * x * y - s * z, t * x * z + s * y],
        [t * x * y + s * z, t * y * y + c, t * y * z - s * x],
        [t * x * z - s * y, t * y * z + s * x, t * z * z + c],
    ]
}

pub(crate) fn rot_x(angle: f64) -> M3 {
    rotation([1.0, 0.0, 0.0], angle)
}

pub(crate) fn rot_y(angle: f64) -> M3 {
    rotation([0.0, 1.0, 0.0], angle)
}

pub(crate) fn rot_z(angle: f64) -> M3 {
    rotation([0.0, 0.0, 1.0], angle)
}

/// `angle` wrapped into (−π, π].
pub(crate) fn wrap_pi(angle: f64) -> f64 {
    let tau = std::f64::consts::TAU;
    let w = angle - tau * (angle / tau).round();
    if w <= -std::f64::consts::PI {
        w + tau
    } else {
        w
    }
}

/// `angle` wrapped into [0, 2π).
pub(crate) fn wrap_tau(angle: f64) -> f64 {
    let w = angle.rem_euclid(std::f64::consts::TAU);
    // rem_euclid can round up to exactly 2π for a tiny negative angle.
    if w >= std::f64::consts::TAU { 0.0 } else { w }
}
