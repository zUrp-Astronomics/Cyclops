// SOURCE: cyclops — 4_Firmware/distortion/src/linalg.rs, the linear algebra of the distortion fit
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! What the fit needs, and no more: a dense Cholesky factorization and its solves, the inverse of
//! a positive definite matrix, the eigenvalues of a symmetric one (cyclic Jacobi, for the
//! conditioning), and the 3-vectors and rotations of the attitudes. Matrices are `Vec<f64>`,
//! row-major, `n × n`. Every loop runs in a fixed order: the results do not depend on anything but
//! the inputs.

/// Factorizes the symmetric matrix `a` (`n × n`, row-major) in place into its lower Cholesky
/// factor L (`a = L·Lᵀ`; the upper triangle is left as it was). Refuses (`false`) a matrix whose
/// pivot is not strictly positive and finite: not positive definite in floating point.
pub(crate) fn cholesky(a: &mut [f64], n: usize) -> bool {
    for j in 0..n {
        let mut d = a[j * n + j];
        for k in 0..j {
            d -= a[j * n + k] * a[j * n + k];
        }
        if !(d > 0.0 && d.is_finite()) {
            return false;
        }
        let ljj = d.sqrt();
        a[j * n + j] = ljj;
        for i in (j + 1)..n {
            let mut s = a[i * n + j];
            for k in 0..j {
                s -= a[i * n + k] * a[j * n + k];
            }
            a[i * n + j] = s / ljj;
        }
    }
    true
}

/// Solves `L·Lᵀ·x = b` for the factor `l` returned by [`cholesky`]; `b` is overwritten by x.
pub(crate) fn cholesky_solve(l: &[f64], n: usize, b: &mut [f64]) {
    for i in 0..n {
        let mut s = b[i];
        for k in 0..i {
            s -= l[i * n + k] * b[k];
        }
        b[i] = s / l[i * n + i];
    }
    for i in (0..n).rev() {
        let mut s = b[i];
        for k in (i + 1)..n {
            s -= l[k * n + i] * b[k];
        }
        b[i] = s / l[i * n + i];
    }
}

/// The inverse of a positive definite matrix from its factor `l`, exactly symmetric (the upper
/// triangle computed, the lower mirrored).
pub(crate) fn cholesky_inverse(l: &[f64], n: usize) -> Vec<f64> {
    let mut inv = vec![0.0; n * n];
    let mut col = vec![0.0; n];
    for j in 0..n {
        col.iter_mut().for_each(|c| *c = 0.0);
        col[j] = 1.0;
        cholesky_solve(l, n, &mut col);
        for i in 0..=j {
            inv[i * n + j] = col[i];
        }
    }
    for i in 0..n {
        for j in 0..i {
            inv[i * n + j] = inv[j * n + i];
        }
    }
    inv
}

/// The eigenvalues of the symmetric matrix `a` (`n × n`), by cyclic Jacobi rotations, until the
/// off-diagonal part is below 10⁻¹⁵ of the whole (or 64 sweeps; the method converges
/// quadratically, in a few sweeps). Unsorted.
pub(crate) fn symmetric_eigenvalues(a: &[f64], n: usize) -> Vec<f64> {
    let mut m = a.to_vec();
    let total: f64 = m.iter().map(|v| v * v).sum();
    for _ in 0..64 {
        let mut off = 0.0;
        for i in 0..n {
            for j in 0..n {
                if i != j {
                    off += m[i * n + j] * m[i * n + j];
                }
            }
        }
        if off <= 1e-30 * total {
            break;
        }
        for p in 0..n {
            for q in (p + 1)..n {
                let apq = m[p * n + q];
                if apq == 0.0 {
                    continue;
                }
                // The classic rotation that zeroes m[p][q] (`signum(0.0)` is 1: a 45° turn).
                let theta = (m[q * n + q] - m[p * n + p]) / (2.0 * apq);
                let t = theta.signum() / (theta.abs() + (theta * theta + 1.0).sqrt());
                let c = 1.0 / (t * t + 1.0).sqrt();
                let s = t * c;
                for k in 0..n {
                    let mkp = m[k * n + p];
                    let mkq = m[k * n + q];
                    m[k * n + p] = c * mkp - s * mkq;
                    m[k * n + q] = s * mkp + c * mkq;
                }
                for k in 0..n {
                    let mpk = m[p * n + k];
                    let mqk = m[q * n + k];
                    m[p * n + k] = c * mpk - s * mqk;
                    m[q * n + k] = s * mpk + c * mqk;
                }
            }
        }
    }
    (0..n).map(|i| m[i * n + i]).collect()
}

/// A 3×3 matrix, rows first.
pub(crate) type Mat3 = [[f64; 3]; 3];

pub(crate) fn mat_vec(m: &Mat3, v: &[f64; 3]) -> [f64; 3] {
    [
        m[0][0] * v[0] + m[0][1] * v[1] + m[0][2] * v[2],
        m[1][0] * v[0] + m[1][1] * v[1] + m[1][2] * v[2],
        m[2][0] * v[0] + m[2][1] * v[1] + m[2][2] * v[2],
    ]
}

pub(crate) fn mat_mul(a: &Mat3, b: &Mat3) -> Mat3 {
    let mut c = [[0.0; 3]; 3];
    for (i, row) in c.iter_mut().enumerate() {
        for (j, cij) in row.iter_mut().enumerate() {
            *cij = a[i][0] * b[0][j] + a[i][1] * b[1][j] + a[i][2] * b[2][j];
        }
    }
    c
}

pub(crate) fn cross(a: &[f64; 3], b: &[f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

pub(crate) fn norm(a: &[f64; 3]) -> f64 {
    (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt()
}

/// `exp([w]×)`, the rotation of the rotation vector `w` (rad), by Rodrigues' formula; below
/// 10⁻⁸ rad, its second-order series, exact to the last bit there.
pub(crate) fn rotation_exp(w: &[f64; 3]) -> Mat3 {
    let theta = norm(w);
    let k = [[0.0, -w[2], w[1]], [w[2], 0.0, -w[0]], [-w[1], w[0], 0.0]];
    let k2 = mat_mul(&k, &k);
    let (a, b) = if theta < 1e-8 {
        (1.0, 0.5)
    } else {
        (theta.sin() / theta, (1.0 - theta.cos()) / (theta * theta))
    };
    let mut r = [[0.0; 3]; 3];
    for i in 0..3 {
        for j in 0..3 {
            r[i][j] = a * k[i][j] + b * k2[i][j] + if i == j { 1.0 } else { 0.0 };
        }
    }
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cholesky_inverse_of_a_known_matrix() {
        // [[4, 2], [2, 3]]⁻¹ = [[3, −2], [−2, 4]] / 8.
        let mut a = vec![4.0, 2.0, 2.0, 3.0];
        assert!(cholesky(&mut a, 2));
        let inv = cholesky_inverse(&a, 2);
        let want = [0.375, -0.25, -0.25, 0.5];
        for (x, w) in inv.iter().zip(want) {
            assert!((x - w).abs() < 1e-15, "{inv:?}");
        }
    }

    #[test]
    fn cholesky_refuses_an_indefinite_matrix() {
        let mut a = vec![1.0, 2.0, 2.0, 1.0];
        assert!(!cholesky(&mut a, 2));
        let mut z = vec![0.0; 4];
        assert!(!cholesky(&mut z, 2));
    }

    #[test]
    fn jacobi_eigenvalues_of_a_known_matrix() {
        // [[2, 1, 0], [1, 2, 0], [0, 0, 5]]: 1, 3, 5.
        let a = [2.0, 1.0, 0.0, 1.0, 2.0, 0.0, 0.0, 0.0, 5.0];
        let mut e = symmetric_eigenvalues(&a, 3);
        e.sort_by(f64::total_cmp);
        for (x, w) in e.iter().zip([1.0, 3.0, 5.0]) {
            assert!((x - w).abs() < 1e-13, "{e:?}");
        }
    }

    #[test]
    fn rotation_exp_is_a_rotation_about_its_axis() {
        // A quarter turn about z sends x to y.
        let r = rotation_exp(&[0.0, 0.0, std::f64::consts::FRAC_PI_2]);
        let y = mat_vec(&r, &[1.0, 0.0, 0.0]);
        assert!((y[0]).abs() < 1e-15 && (y[1] - 1.0).abs() < 1e-15 && y[2].abs() < 1e-15);
        // The series branch agrees with the first order.
        let s = rotation_exp(&[1e-9, -2e-9, 3e-9]);
        assert!((s[0][1] + 3e-9).abs() < 1e-17 && (s[1][0] - 3e-9).abs() < 1e-17);
    }
}
