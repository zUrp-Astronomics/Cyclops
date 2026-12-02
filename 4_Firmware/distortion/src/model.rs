// SOURCE: cyclops — 4_Firmware/distortion/src/model.rs, the distortion model and its inversion
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! The Brown-Conrady model, in coordinates normalized by the radius ρ, and its inversion by
//! Newton's method; and the convex hull that is the domain.
//!
//! With `s` the ideal position relative to the optical centre (px), `t = s/ρ`, `r² = |t|²`:
//!
//! ```text
//! g    = a1·r² + a2·r⁴ + a3·r⁶
//! D(s) = s + [ t_x·g + 2·b1·t_x·t_y + b2·(r² + 2·t_x²) ,
//!              t_y·g + b1·(r² + 2·t_y²) + 2·b2·t_x·t_y ]
//! ```
//!
//! the coefficients `[a1, a2, a3, b1, b2]` in px: `a1 + a2 + a3` is the radial displacement at
//! `r = ρ`. It is tetra3's `RadialDistortion` with `k_j = a_j/ρ^(2j+1)`, `p_j = b_j/ρ²`.

use crate::Point;

/// One evaluation of the model at `s`: `D(s)`, its Jacobian `∂D/∂s` (symmetric), and the
/// derivatives of `D(s)` in each of the five coefficients.
pub(crate) struct Eval {
    pub d: [f64; 2],
    pub j: [[f64; 2]; 2],
    pub dp: [[f64; 2]; 5],
}

pub(crate) fn eval(c: &[f64; 5], rho: f64, s: [f64; 2]) -> Eval {
    let tx = s[0] / rho;
    let ty = s[1] / rho;
    let r2 = tx * tx + ty * ty;
    let r4 = r2 * r2;
    let r6 = r4 * r2;
    let [a1, a2, a3, b1, b2] = *c;
    let g = a1 * r2 + a2 * r4 + a3 * r6;
    let gp = a1 + 2.0 * a2 * r2 + 3.0 * a3 * r4;
    let dx = tx * g + 2.0 * b1 * tx * ty + b2 * (r2 + 2.0 * tx * tx);
    let dy = ty * g + b1 * (r2 + 2.0 * ty * ty) + 2.0 * b2 * tx * ty;
    let jxx = g + 2.0 * tx * tx * gp + 2.0 * b1 * ty + 6.0 * b2 * tx;
    let jxy = 2.0 * tx * ty * gp + 2.0 * b1 * tx + 2.0 * b2 * ty;
    let jyy = g + 2.0 * ty * ty * gp + 6.0 * b1 * ty + 2.0 * b2 * tx;
    Eval {
        d: [s[0] + dx, s[1] + dy],
        j: [[1.0 + jxx / rho, jxy / rho], [jxy / rho, 1.0 + jyy / rho]],
        dp: [
            [tx * r2, ty * r2],
            [tx * r4, ty * r4],
            [tx * r6, ty * r6],
            [2.0 * tx * ty, r2 + 2.0 * ty * ty],
            [r2 + 2.0 * tx * tx, 2.0 * tx * ty],
        ],
    }
}

/// The most iterations Newton's method takes; it converges quadratically, in 3 to 6 where the
/// model is invertible.
const NEWTON_ITERATIONS: usize = 50;

/// The tolerance on `|D(s) − y|∞` at which the inversion stops, in px: 64 ulps of the coordinates
/// involved, `64·ε·(|y|∞ + ρ)` — about 3·10⁻¹¹ px for a sensor of 2000 px. Far above the
/// rounding of one evaluation (a few ulps), far below any centroid uncertainty (≥ 10⁻³ px).
pub(crate) fn tolerance(y: [f64; 2], rho: f64) -> f64 {
    64.0 * f64::EPSILON * (y[0].abs().max(y[1].abs()) + rho)
}

/// Solves `D(s) = y` for `s` by Newton's method from `s = y`. `None` when the model is not
/// invertible there: a Jacobian not positive (the model folds), a value not finite, or no
/// convergence.
pub(crate) fn invert(c: &[f64; 5], rho: f64, y: [f64; 2]) -> Option<([f64; 2], Eval)> {
    let tol = tolerance(y, rho);
    let mut s = y;
    for _ in 0..NEWTON_ITERATIONS {
        let e = eval(c, rho, s);
        let r = [e.d[0] - y[0], e.d[1] - y[1]];
        if !(r[0].is_finite() && r[1].is_finite()) {
            return None;
        }
        let det = e.j[0][0] * e.j[1][1] - e.j[0][1] * e.j[1][0];
        if !(det > 0.0 && det.is_finite() && e.j[0][0] > 0.0) {
            return None;
        }
        if r[0].abs().max(r[1].abs()) <= tol {
            return Some((s, e));
        }
        s = [
            s[0] - (e.j[1][1] * r[0] - e.j[0][1] * r[1]) / det,
            s[1] - (-e.j[1][0] * r[0] + e.j[0][0] * r[1]) / det,
        ];
    }
    None
}

/// The convex hull of `points`, counterclockwise in (x, y), without collinear vertices (Andrew's
/// monotone chain; the points sorted by `total_cmp`, so the order of the input does not matter).
pub(crate) fn convex_hull(points: &[Point]) -> Vec<Point> {
    let mut p: Vec<Point> = points.to_vec();
    p.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
    p.dedup();
    if p.len() < 3 {
        return p;
    }
    let turn = |o: Point, a: Point, b: Point| {
        (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])
    };
    let mut hull: Vec<Point> = Vec::with_capacity(2 * p.len());
    for &q in &p {
        while hull.len() >= 2 && turn(hull[hull.len() - 2], hull[hull.len() - 1], q) <= 0.0 {
            hull.pop();
        }
        hull.push(q);
    }
    let lower = hull.len() + 1;
    for &q in p.iter().rev().skip(1) {
        while hull.len() >= lower && turn(hull[hull.len() - 2], hull[hull.len() - 1], q) <= 0.0 {
            hull.pop();
        }
        hull.push(q);
    }
    hull.pop();
    hull
}

/// Whether `q` is inside the counterclockwise convex polygon `hull` or on its edges. A hull of
/// fewer than three vertices (stars all on a line) has no inside: everything is outside.
pub(crate) fn inside(hull: &[Point], q: Point) -> bool {
    if hull.len() < 3 {
        return false;
    }
    (0..hull.len()).all(|i| {
        let a = hull[i];
        let b = hull[(i + 1) % hull.len()];
        (b[0] - a[0]) * (q[1] - a[1]) - (b[1] - a[1]) * (q[0] - a[0]) >= 0.0
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_jacobian_is_the_derivative() {
        // Central differences against the closed form, at an off-axis point, every term active.
        let c = [-3.0, 0.7, -0.2, 0.4, -0.3];
        let rho = 900.0;
        let s = [512.0, -301.0];
        let e = eval(&c, rho, s);
        let h = 1e-3;
        for k in 0..2 {
            let mut sp = s;
            let mut sm = s;
            sp[k] += h;
            sm[k] -= h;
            let (dp, dm) = (eval(&c, rho, sp).d, eval(&c, rho, sm).d);
            for i in 0..2 {
                let fd = (dp[i] - dm[i]) / (2.0 * h);
                assert!(
                    (fd - e.j[i][k]).abs() < 1e-8,
                    "∂D{i}/∂s{k}: {fd} vs {}",
                    e.j[i][k]
                );
            }
        }
        // And the coefficient derivatives (D is linear in them: exact differences).
        for k in 0..5 {
            let mut cp = c;
            cp[k] += 1.0;
            let d1 = eval(&cp, rho, s).d;
            for ((x1, x0), dx) in d1.iter().zip(&e.d).zip(&e.dp[k]) {
                assert!((x1 - x0 - dx).abs() < 1e-9);
            }
        }
    }

    #[test]
    fn the_hull_of_a_square_and_its_inside() {
        let pts = [
            [0.0, 0.0],
            [2.0, 0.0],
            [2.0, 2.0],
            [0.0, 2.0],
            [1.0, 1.0],
            [1.0, 0.0],
        ];
        let h = convex_hull(&pts);
        assert_eq!(h, vec![[0.0, 0.0], [2.0, 0.0], [2.0, 2.0], [0.0, 2.0]]);
        assert!(inside(&h, [1.0, 1.0]));
        assert!(inside(&h, [2.0, 1.0]), "an edge is inside");
        assert!(!inside(&h, [2.0 + 1e-9, 1.0]));
        assert!(!inside(
            &convex_hull(&[[0.0, 0.0], [1.0, 1.0], [2.0, 2.0]]),
            [1.0, 1.0]
        ));
    }
}
