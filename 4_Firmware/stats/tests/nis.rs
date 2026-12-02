// SOURCE: cyclops — 4_Firmware/stats/tests/nis.rs, the NIS test of a filter's consistency
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! The NIS on samples computed by hand; its rates under consistency, for every dimension and at the
//! two windows of the criterion; its power against a covariance off by a factor 2; its refusals.

mod common;

use common::{Rng, assert_rate};
use cyclops_stats::{ChiSquared, Consistency, Error, MAX_DOF, nis};

/// A covariance and an innovation drawn from it: `S = L·Lᵀ` for a random lower-triangular L
/// (its diagonal log-normal, from 0.4 to 2.7 at ±2σ, its other terms normal of σ 0.5), written
/// exactly symmetric; `ν = L·z`, z standard normal, so that `νᵀS⁻¹ν = |z|²` follows χ²(M).
// The triangular indices are the construction's.
#[allow(clippy::needless_range_loop)]
fn draw<const M: usize>(rng: &mut Rng) -> ([f64; M], [[f64; M]; M]) {
    let mut l = [[0.0; M]; M];
    for (i, row) in l.iter_mut().enumerate() {
        for (j, v) in row.iter_mut().enumerate().take(i + 1) {
            *v = if i == j {
                (0.5 * rng.normal()).exp()
            } else {
                0.5 * rng.normal()
            };
        }
    }
    let mut s = [[0.0; M]; M];
    for i in 0..M {
        for j in 0..=i {
            let v: f64 = (0..=j).map(|k| l[i][k] * l[j][k]).sum();
            s[i][j] = v;
            s[j][i] = v;
        }
    }
    let z: [f64; M] = std::array::from_fn(|_| rng.normal());
    let nu = std::array::from_fn(|i| (0..=i).map(|k| l[i][k] * z[k]).sum());
    (nu, s)
}

/// The identity matrix of dimension M.
fn unit<const M: usize>() -> [[f64; M]; M] {
    let mut s = [[0.0; M]; M];
    for (i, row) in s.iter_mut().enumerate() {
        row[i] = 1.0;
    }
    s
}

/// A window of `n` samples whose given covariance is the true one times `factor`.
fn window<const M: usize>(
    rng: &mut Rng,
    n: usize,
    factor: f64,
) -> (Vec<[f64; M]>, Vec<[[f64; M]; M]>) {
    (0..n)
        .map(|_| {
            let (nu, s) = draw::<M>(rng);
            (nu, s.map(|row| row.map(|v| v * factor)))
        })
        .unzip()
}

/// Over `draws` windows of `n` consistent samples of dimension M, at α = 0.05: each side of the
/// interval is crossed at the rate α/2, and the window is consistent at the rate 1 − α.
fn rates_under_consistency<const M: usize>(n: usize, draws: usize, seed: u64) {
    let alpha = 0.05;
    let mut rng = Rng::new(seed);
    let (mut optimistic, mut pessimistic) = (0, 0);
    for _ in 0..draws {
        let (innovations, covariances) = window::<M>(&mut rng, n, 1.0);
        let r = nis(&innovations, &covariances, alpha).unwrap();
        assert_eq!(r.dof, n * M);
        match r.verdict {
            Consistency::TooOptimistic => optimistic += 1,
            Consistency::TooPessimistic => pessimistic += 1,
            Consistency::Consistent => {}
        }
    }
    let what = format!("m {M}, N {n}");
    assert_rate(
        &format!("{what}, too optimistic"),
        optimistic,
        draws,
        alpha / 2.0,
    );
    assert_rate(
        &format!("{what}, too pessimistic"),
        pessimistic,
        draws,
        alpha / 2.0,
    );
    assert_rate(
        &format!("{what}, inconsistent"),
        optimistic + pessimistic,
        draws,
        alpha,
    );
}

/// Over 1 000 windows of 300 samples (the criterion's window at 1 Hz), whose given covariance is
/// the true one times `factor`, the share of the expected verdict, at α = 0.05.
fn share_of<const M: usize>(factor: f64, expected: Consistency, seed: u64) -> usize {
    let (draws, n) = (1000, 300);
    let mut rng = Rng::new(seed);
    let mut count = 0;
    for _ in 0..draws {
        let (innovations, covariances) = window::<M>(&mut rng, n, factor);
        if nis(&innovations, &covariances, 0.05).unwrap().verdict == expected {
            count += 1;
        }
    }
    println!("m {M}, N {n}, covariance × {factor}: {expected:?} in {count} of {draws}");
    count
}

/// Two samples of dimension 2:
/// - ν = (1, 2), S = diag(2, 4): ε = 1/2 + 4/4 = 1.5;
/// - ν = (2, 1), S = [[4, 2], [2, 3]]: det S = 8, S⁻¹ = [[3/8, −1/4], [−1/4, 1/2]],
///   ε = 4·3/8 − 2·2·1/4 + 1/2 = 1.
///
/// ε̄ = 1.25 over N·m = 4 degrees of freedom, inside [χ²₄⁻¹(0.025)/2, χ²₄⁻¹(0.975)/2] =
/// [0.24, 5.57].
#[test]
fn two_samples_of_dimension_two_by_hand() {
    let innovations = [[1.0, 2.0], [2.0, 1.0]];
    let covariances = [[[2.0, 0.0], [0.0, 4.0]], [[4.0, 2.0], [2.0, 3.0]]];
    let r = nis(&innovations, &covariances, 0.05).unwrap();
    assert!((r.mean - 1.25).abs() <= 1e-15, "mean {}", r.mean);
    assert_eq!(r.dof, 4);
    let chi2 = ChiSquared::new(4).unwrap();
    assert_eq!(r.lower, chi2.quantile(0.025).unwrap() / 2.0);
    assert_eq!(r.upper, chi2.quantile(1.0 - 0.05 / 2.0).unwrap() / 2.0);
    assert_eq!(r.verdict, Consistency::Consistent);
}

/// One sample of dimension 1, ν = 3, S = 4: ε = 9/4. One of dimension 4, ν = (1, 2, 3, 4),
/// S = diag(1, 4, 9, 16): ε = 4. A sample of dimension 1 with ε = 100, beyond χ²₁⁻¹(0.975) = 5.02:
/// too optimistic. One of ε = 10⁻⁶, below χ²₁⁻¹(0.025) = 9.8·10⁻⁴: too pessimistic.
#[test]
fn single_samples_by_hand() {
    let r = nis(&[[3.0]], &[[[4.0]]], 0.05).unwrap();
    assert_eq!(r.mean, 2.25);
    assert_eq!(r.verdict, Consistency::Consistent);

    let diagonal = [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 4.0, 0.0, 0.0],
        [0.0, 0.0, 9.0, 0.0],
        [0.0, 0.0, 0.0, 16.0],
    ];
    let r = nis(&[[1.0, 2.0, 3.0, 4.0]], &[diagonal], 0.05).unwrap();
    assert!((r.mean - 4.0).abs() <= 1e-15, "mean {}", r.mean);
    assert_eq!(r.dof, 4);

    let r = nis(&[[10.0]], &[[[1.0]]], 0.05).unwrap();
    assert_eq!(r.verdict, Consistency::TooOptimistic);
    let r = nis(&[[1e-3]], &[[[1.0]]], 0.05).unwrap();
    assert_eq!(r.verdict, Consistency::TooPessimistic);
}

#[test]
fn consistent_innovations_are_consistent_at_the_rate_one_minus_alpha() {
    // The criterion's window at 1 Hz, every dimension.
    rates_under_consistency::<1>(300, 2000, 101);
    rates_under_consistency::<2>(300, 2000, 102);
    rates_under_consistency::<3>(300, 2000, 103);
    rates_under_consistency::<4>(300, 2000, 104);
}

#[test]
fn consistent_innovations_at_ten_hertz_over_twelve_thousand_degrees() {
    // The criterion's window at 10 Hz, dimension 4: N·m = 12 000.
    rates_under_consistency::<4>(3000, 1000, 105);
}

/// A covariance under-estimated by a factor 2 (the given one is half the true one) makes ε̄ ≈ 2m,
/// against an upper bound m·(1 + 1.96·√(2/(N·m))) ≈ 1.11·m at m = 1, N = 300: too optimistic in at
/// least 99 % of the windows. Over-estimated by a factor 2, ε̄ ≈ m/2, below the lower bound
/// ≈ 0.89·m: too pessimistic.
#[test]
fn a_covariance_off_by_a_factor_two_is_detected() {
    let draws = 1000;
    for (factor, verdict) in [
        (0.5, Consistency::TooOptimistic),
        (2.0, Consistency::TooPessimistic),
    ] {
        let counts = [
            share_of::<1>(factor, verdict, 201),
            share_of::<2>(factor, verdict, 202),
            share_of::<3>(factor, verdict, 203),
            share_of::<4>(factor, verdict, 204),
        ];
        for (m, count) in counts.into_iter().enumerate() {
            assert!(
                count * 100 >= draws * 99,
                "m {}, × {factor}: {verdict:?} in {count} of {draws}",
                m + 1
            );
        }
    }
}

#[test]
fn invalid_inputs_are_refused() {
    let identity = unit::<2>();
    let empty_nu: [[f64; 2]; 0] = [];
    let empty_s: [[[f64; 2]; 2]; 0] = [];
    assert_eq!(nis(&empty_nu, &empty_s, 0.05), Err(Error::EmptyWindow));
    assert_eq!(
        nis(&[[1.0, 0.0], [0.0, 1.0]], &[identity], 0.05),
        Err(Error::LengthMismatch {
            innovations: 2,
            covariances: 1
        })
    );
    assert_eq!(
        nis::<0>(&[[]], &[[]], 0.05),
        Err(Error::DimensionOutOfDomain { dimension: 0 })
    );
    assert_eq!(
        nis(&[[1.0; 5]], &[unit::<5>()], 0.05),
        Err(Error::DimensionOutOfDomain { dimension: 5 })
    );
    for alpha in [0.0, 1e-11, 0.6, f64::NAN] {
        assert_eq!(
            nis(&[[1.0, 1.0]], &[identity], alpha),
            Err(Error::RiskOutOfDomain),
            "α {alpha}"
        );
    }

    let two = [[1.0, 1.0], [1.0, 1.0]];
    assert_eq!(
        nis(&[[1.0, 1.0], [f64::NAN, 1.0]], &[identity, identity], 0.05),
        Err(Error::NotFinite { index: 1 })
    );
    assert_eq!(
        nis(&two, &[identity, [[1.0, 0.0], [0.0, f64::INFINITY]]], 0.05),
        Err(Error::NotFinite { index: 1 })
    );
    assert_eq!(
        nis(&two, &[identity, [[1.0, 0.5], [0.500_000_1, 1.0]]], 0.05),
        Err(Error::NotSymmetric { index: 1 })
    );
    for not_positive in [
        [[0.0, 0.0], [0.0, 0.0]],
        [[-1.0, 0.0], [0.0, 1.0]],
        [[1.0, 0.0], [0.0, 0.0]],
        [[1.0, 2.0], [2.0, 1.0]],
    ] {
        assert_eq!(
            nis(&two, &[identity, not_positive], 0.05),
            Err(Error::NotPositiveDefinite { index: 1 }),
            "{not_positive:?}"
        );
    }

    // ε = 10⁴⁰⁰ overflows; two of 10³⁰⁸ each are finite, their sum is not.
    assert_eq!(
        nis(&[[1e200]], &[[[1.0]]], 0.05),
        Err(Error::Overflow { index: 0 })
    );
    assert_eq!(
        nis(&[[1e154], [1e154]], &[[[1.0]], [[1.0]]], 0.05),
        Err(Error::Overflow { index: 1 })
    );

    // N·m above the χ²'s domain: 25 001 samples of dimension 4. 25 000 are accepted.
    let identity4 = unit::<4>();
    let n = MAX_DOF / 4;
    assert!(nis(&vec![[0.5; 4]; n], &vec![identity4; n], 0.05).is_ok());
    assert_eq!(
        nis(&vec![[0.5; 4]; n + 1], &vec![identity4; n + 1], 0.05),
        Err(Error::DegreesOfFreedomOutOfDomain { dof: 4 * (n + 1) })
    );
}
