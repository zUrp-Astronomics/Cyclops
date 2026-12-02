// SOURCE: cyclops — 4_Firmware/actuator/src/linalg.rs, the dense algebra of at most 18 unknowns
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! The few dense operations the identification needs, on fixed arrays (no allocation): the
//! Cholesky factor of a symmetric submatrix, the solution of a system through it, and the inverse.
//! A submatrix is named by the list of the indices it keeps, in their order.

/// The number of internal unknowns (`crate::fit` lays them out).
pub(crate) const N: usize = 18;

pub(crate) type Mat = [[f64; N]; N];
pub(crate) type Vect = [f64; N];

/// The lower Cholesky factor of `a[idx][idx]` (row `i` of the result is `idx[i]`), or `None` when
/// that submatrix is not positive definite to the precision of the computation.
pub(crate) fn cholesky(a: &Mat, idx: &[usize]) -> Option<Mat> {
    let mut l = [[0.0; N]; N];
    for i in 0..idx.len() {
        for j in 0..=i {
            let mut s = a[idx[i]][idx[j]];
            for (x, y) in l[i][..j].iter().zip(&l[j][..j]) {
                s -= x * y;
            }
            if i == j {
                if !(s > 0.0 && s.is_finite()) {
                    return None;
                }
                l[i][i] = s.sqrt();
            } else {
                l[i][j] = s / l[j][j];
            }
        }
    }
    Some(l)
}

/// Solves `L Lᵀ x = b` for the first `n` entries, `l` being a factor from [`cholesky`] and `b` in
/// the same compressed order.
pub(crate) fn solve(l: &Mat, n: usize, b: &Vect) -> Vect {
    let mut x = *b;
    for i in 0..n {
        let mut s = x[i];
        for k in 0..i {
            s -= l[i][k] * x[k];
        }
        x[i] = s / l[i][i];
    }
    for i in (0..n).rev() {
        let mut s = x[i];
        for k in i + 1..n {
            s -= l[k][i] * x[k];
        }
        x[i] = s / l[i][i];
    }
    x
}

/// The inverse of `L Lᵀ`, in the compressed order of the factor.
pub(crate) fn inverse(l: &Mat, n: usize) -> Mat {
    let mut inv = [[0.0; N]; N];
    for c in 0..n {
        let mut e = [0.0; N];
        e[c] = 1.0;
        let col = solve(l, n, &e);
        for r in 0..n {
            inv[r][c] = col[r];
        }
    }
    inv
}

/// The indices of `order` whose information is not null: a normalised Cholesky factorisation
/// (the matrix scaled to a unit diagonal) taken in that order, which drops an index whose pivot —
/// the share of its information that the indices kept before it do not already carry — is below
/// `min_pivot`. What is kept is positive definite, and so is every subset of it.
pub(crate) fn informative(a: &Mat, order: &[usize], min_pivot: f64) -> ([usize; N], usize) {
    let mut kept = [0usize; N];
    let mut n = 0;
    let mut l = [[0.0; N]; N];
    for &p in order {
        let dp = a[p][p];
        if !(dp > 0.0 && dp.is_finite()) {
            continue;
        }
        let mut row = [0.0; N];
        for j in 0..n {
            let q = kept[j];
            let mut s = a[p][q] / (dp * a[q][q]).sqrt();
            for k in 0..j {
                s -= row[k] * l[j][k];
            }
            row[j] = s / l[j][j];
        }
        let mut pivot = 1.0;
        for v in row.iter().take(n) {
            pivot -= v * v;
        }
        if pivot >= min_pivot {
            row[n] = pivot.sqrt();
            l[n] = row;
            kept[n] = p;
            n += 1;
        }
    }
    (kept, n)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spd() -> Mat {
        let mut a = [[0.0; N]; N];
        let v = [[4.0, 2.0, 0.6], [2.0, 5.0, 1.0], [0.6, 1.0, 3.0]];
        for r in 0..3 {
            for c in 0..3 {
                a[r + 2][c + 2] = v[r][c];
            }
        }
        a
    }

    #[test]
    fn solve_and_inverse_on_a_submatrix() {
        let a = spd();
        let idx = [2, 3, 4];
        let l = cholesky(&a, &idx).expect("positive definite");
        let mut b = [0.0; N];
        b[..3].copy_from_slice(&[1.0, -2.0, 0.5]);
        let x = solve(&l, 3, &b);
        for r in 0..3 {
            let ax: f64 = (0..3).map(|c| a[idx[r]][idx[c]] * x[c]).sum();
            assert!((ax - b[r]).abs() < 1e-12);
        }
        let inv = inverse(&l, 3);
        for (r, &ir) in idx.iter().enumerate() {
            for c in 0..3 {
                let p: f64 = idx
                    .iter()
                    .zip(&inv)
                    .map(|(&ik, row)| a[ir][ik] * row[c])
                    .sum();
                assert!((p - if r == c { 1.0 } else { 0.0 }).abs() < 1e-12);
            }
        }
    }

    #[test]
    fn a_collinear_index_is_dropped() {
        // Index 5 is twice index 2: its information is the other's, nothing of its own.
        let mut a = spd();
        let row2 = a[2];
        for (k, v) in row2.iter().enumerate() {
            a[5][k] = 2.0 * v;
            a[k][5] = 2.0 * v;
        }
        a[5][5] = 4.0 * a[2][2];
        assert!(cholesky(&a, &[2, 3, 4, 5]).is_none());
        let (kept, n) = informative(&a, &[2, 3, 4, 5], 1e-10);
        assert_eq!(&kept[..n], &[2, 3, 4]);
        let (kept, n) = informative(&a, &[5, 3, 2, 4], 1e-10);
        assert_eq!(&kept[..n], &[5, 3, 4]);
    }
}
