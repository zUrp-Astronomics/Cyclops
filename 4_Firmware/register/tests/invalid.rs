// SOURCE: cyclops — 4_Firmware/register/tests/invalid.rs, what is refused, and what is not
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! The refused inputs are the impossible ones, and only they: a centroid covariance not positive
//! definite, a prediction's covariance not positive semi-definite (or not symmetric), a NaN or an
//! infinity, a hint out of bounds, a flux uncertainty ≤ 0, an empty list — and, the bound of the
//! construction, more stars than the capacity. Accepted: a negative flux, a semi-definite
//! prediction's covariance, a null one.

// The matrices are indexed together: a range reads plainer than zips.
#![allow(clippy::needless_range_loop)]

mod common;

use common::{HELD, Rng, exact_identity, frame_star, iso, star};
use cyclops_register::{
    Covariance2, Covariance6, Error, FrameStar, Input, Model, PSD_TOLERANCE, Prediction, Register,
    Source, Star,
};

fn base() -> (Vec<Star>, Vec<FrameStar>) {
    let reference: Vec<_> = [[100.0, 100.0], [800.0, 600.0], [300.0, 900.0]]
        .iter()
        .map(|&p| star(p, iso(0.1)))
        .collect();
    let frame = reference
        .iter()
        .map(|s| frame_star(s.position, iso(0.1)))
        .collect();
    (reference, frame)
}

fn check(
    reference: &[Star],
    frame: &[FrameStar],
    prediction: Prediction,
    held: [f64; 2],
) -> Result<(), Error> {
    let mut reg = Register::new(3, 3);
    reg.register(&Input {
        reference,
        frame,
        prediction,
        held,
        model: Model::Affine,
    })
    .map(|_| ())
}

#[test]
fn empty_lists_and_lists_beyond_the_capacity_are_refused() {
    let (r, f) = base();
    assert_eq!(
        check(&[], &f, exact_identity(), HELD),
        Err(Error::EmptyReference)
    );
    assert_eq!(
        check(&r, &[], exact_identity(), HELD),
        Err(Error::EmptyFrame)
    );
    let r4: Vec<_> = r.iter().chain(&r[..1]).copied().collect();
    let f4: Vec<_> = f.iter().chain(&f[..1]).copied().collect();
    assert_eq!(
        check(&r4, &f, exact_identity(), HELD),
        Err(Error::TooManyReferenceStars {
            len: 4,
            capacity: 3
        })
    );
    assert_eq!(
        check(&r, &f4, exact_identity(), HELD),
        Err(Error::TooManyFrameStars {
            len: 4,
            capacity: 3
        })
    );
    assert_eq!(check(&r, &f, exact_identity(), HELD), Ok(()));
}

/// Every field of a star, NaN, +∞ or −∞, in either list: refused, the star named.
#[test]
fn a_star_not_finite_is_refused() {
    let edits: [fn(&mut Star, f64); 7] = [
        |s, v| s.position[0] = v,
        |s, v| s.position[1] = v,
        |s, v| s.covariance.xx = v,
        |s, v| s.covariance.xy = v,
        |s, v| s.covariance.yy = v,
        |s, v| s.flux = v,
        |s, v| s.flux_sigma = v,
    ];
    for edit in edits {
        for v in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            let (mut r, f) = base();
            edit(&mut r[1], v);
            assert_eq!(
                check(&r, &f, exact_identity(), HELD),
                Err(Error::StarNotFinite(Source::Reference(1)))
            );
            let (r, mut f) = base();
            edit(&mut f[2].star, v);
            assert_eq!(
                check(&r, &f, exact_identity(), HELD),
                Err(Error::StarNotFinite(Source::Frame(2)))
            );
        }
    }
}

/// A centroid covariance null, negative, singular or indefinite: refused, in either list; a thin
/// one (correlation 0.999 999) accepted.
#[test]
fn a_centroid_covariance_not_positive_definite_is_refused() {
    let bad = [
        Covariance2 {
            xx: 0.0,
            xy: 0.0,
            yy: 0.01,
        },
        Covariance2 {
            xx: 0.01,
            xy: 0.0,
            yy: 0.0,
        },
        Covariance2 {
            xx: -0.01,
            xy: 0.0,
            yy: 0.01,
        },
        Covariance2 {
            xx: 0.01,
            xy: 0.0,
            yy: -0.01,
        },
        Covariance2 {
            xx: 0.01,
            xy: 0.01,
            yy: 0.01,
        },
        Covariance2 {
            xx: 0.01,
            xy: -0.02,
            yy: 0.01,
        },
    ];
    for c in bad {
        let (mut r, f) = base();
        r[0].covariance = c;
        assert_eq!(
            check(&r, &f, exact_identity(), HELD),
            Err(Error::CentroidCovarianceNotPositiveDefinite(
                Source::Reference(0)
            ))
        );
        let (r, mut f) = base();
        f[1].star.covariance = c;
        assert_eq!(
            check(&r, &f, exact_identity(), HELD),
            Err(Error::CentroidCovarianceNotPositiveDefinite(Source::Frame(
                1
            )))
        );
    }
    let (r, mut f) = base();
    f[1].star.covariance = Covariance2 {
        xx: 0.01,
        xy: 0.009_999_99,
        yy: 0.01,
    };
    assert_eq!(check(&r, &f, exact_identity(), HELD), Ok(()));
}

#[test]
fn a_flux_uncertainty_not_positive_is_refused_a_negative_flux_is_not() {
    for v in [0.0, -0.0, -1.0] {
        let (mut r, f) = base();
        r[2].flux_sigma = v;
        assert_eq!(
            check(&r, &f, exact_identity(), HELD),
            Err(Error::FluxSigmaNotPositive(Source::Reference(2)))
        );
        let (r, mut f) = base();
        f[0].star.flux_sigma = v;
        assert_eq!(
            check(&r, &f, exact_identity(), HELD),
            Err(Error::FluxSigmaNotPositive(Source::Frame(0)))
        );
    }
    let (mut r, mut f) = base();
    r[0].flux = -5.0;
    f[0].star.flux = -1e6;
    f[1].star.flux_sigma = f64::MIN_POSITIVE;
    assert_eq!(check(&r, &f, exact_identity(), HELD), Ok(()));
}

/// A hint beyond the reference: refused; a hint at any star of it, however far: accepted (the gate
/// decides).
#[test]
fn a_hint_out_of_bounds_is_refused() {
    let (r, mut f) = base();
    f[1].expected = Some(3);
    assert_eq!(
        check(&r, &f, exact_identity(), HELD),
        Err(Error::ExpectedOutOfBounds {
            frame: 1,
            expected: 3,
            len: 3
        })
    );
    f[1].expected = Some(0);
    assert_eq!(check(&r, &f, exact_identity(), HELD), Ok(()));
}

/// The prediction or the held point, NaN or infinite anywhere: refused.
#[test]
fn a_prediction_or_held_point_not_finite_is_refused() {
    let (r, f) = base();
    for v in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        for i in 0..2 {
            for j in 0..2 {
                let mut p = exact_identity();
                p.transform.linear[i][j] = v;
                assert_eq!(check(&r, &f, p, HELD), Err(Error::PredictionNotFinite));
            }
            let mut p = exact_identity();
            p.transform.translation[i] = v;
            assert_eq!(check(&r, &f, p, HELD), Err(Error::PredictionNotFinite));
            let mut held = HELD;
            held[i] = v;
            assert_eq!(
                check(&r, &f, exact_identity(), held),
                Err(Error::HeldNotFinite)
            );
        }
        for i in 0..6 {
            for j in 0..6 {
                let mut p = exact_identity();
                p.covariance[i][j] = v;
                p.covariance[j][i] = v;
                assert_eq!(check(&r, &f, p, HELD), Err(Error::PredictionNotFinite));
            }
        }
    }
}

/// A random positive semi-definite 6×6 of rank k (1 to 5), as a caller computes it — `B·Bᵀ` in
/// f64, B 6×k with the scales of a transform (10⁻³ on the linear part, 2 px on the translation),
/// made exactly symmetric — and a unit vector of its null space (Gram-Schmidt against B's columns).
fn semidefinite(rng: &mut Rng, k: usize) -> (Covariance6, [f64; 6]) {
    let scale = [1e-3, 1e-3, 1e-3, 1e-3, 2.0, 2.0];
    let mut b = [[0.0; 6]; 5];
    for col in b.iter_mut().take(k) {
        for i in 0..6 {
            col[i] = scale[i] * rng.normal();
        }
    }
    let mut c = [[0.0; 6]; 6];
    for i in 0..6 {
        for j in 0..6 {
            for col in b.iter().take(k) {
                c[i][j] += col[i] * col[j];
            }
        }
    }
    for i in 0..6 {
        for j in 0..i {
            let v = 0.5 * (c[i][j] + c[j][i]);
            c[i][j] = v;
            c[j][i] = v;
        }
    }
    let dot = |a: &[f64; 6], b: &[f64; 6]| a.iter().zip(b).map(|(x, y)| x * y).sum::<f64>();
    let mut basis: Vec<[f64; 6]> = Vec::new();
    for col in b.iter().take(k) {
        let mut q = *col;
        for e in &basis {
            let d = dot(&q, e);
            for i in 0..6 {
                q[i] -= d * e[i];
            }
        }
        let n = dot(&q, &q).sqrt();
        basis.push(q.map(|x| x / n));
    }
    let mut v = [0.0; 6];
    for x in &mut v {
        *x = rng.normal();
    }
    for _ in 0..2 {
        for e in &basis {
            let d = dot(&v, e);
            for i in 0..6 {
                v[i] -= d * e[i];
            }
        }
    }
    let n = dot(&v, &v).sqrt();
    (c, v.map(|x| x / n))
}

/// `C − ε·max|C|·v·vᵀ`, exactly symmetric.
fn minus(c: &Covariance6, v: &[f64; 6], eps: f64) -> Covariance6 {
    let max = c.iter().flatten().fold(0.0f64, |m, x| m.max(x.abs()));
    let mut d = *c;
    for i in 0..6 {
        for j in 0..=i {
            let x = c[i][j] - eps * max * v[i] * v[j];
            d[i][j] = x;
            d[j][i] = x;
        }
    }
    d
}

/// Semi-definite covariances are accepted — null; of rank 1 to 5 as computed in f64 (500 of
/// them); and with a negative variance of 10⁻¹⁴ of the largest entry along their null space,
/// within [`PSD_TOLERANCE`] (rounding). A negative variance of 10⁻⁶ there, a negative diagonal,
/// an indefinite block of null diagonal, a 2×2 block of correlation 2, an asymmetric matrix:
/// refused.
#[test]
fn the_prediction_covariance_must_be_semidefinite() {
    let (r, f) = base();
    let with = |c: Covariance6| Prediction {
        covariance: c,
        ..exact_identity()
    };
    assert_eq!(check(&r, &f, with([[0.0; 6]; 6]), HELD), Ok(()));
    assert_eq!(
        check(&r, &f, with(common::TYPICAL.covariance()), HELD),
        Ok(())
    );
    let mut rng = Rng::new(31);
    const { assert!(1e-14 < PSD_TOLERANCE && PSD_TOLERANCE < 1e-6) };
    for n in 0..500 {
        let (c, v) = semidefinite(&mut rng, 1 + n % 5);
        assert_eq!(check(&r, &f, with(c), HELD), Ok(()), "draw {n}");
        assert_eq!(
            check(&r, &f, with(minus(&c, &v, 1e-14)), HELD),
            Ok(()),
            "draw {n}"
        );
        assert_eq!(
            check(&r, &f, with(minus(&c, &v, 1e-6)), HELD),
            Err(Error::PredictionCovarianceNotPositiveSemiDefinite),
            "draw {n}"
        );
    }

    let mut neg = common::TYPICAL.covariance();
    neg[2][2] = -1e-9;
    assert_eq!(
        check(&r, &f, with(neg), HELD),
        Err(Error::PredictionCovarianceNotPositiveSemiDefinite)
    );
    let mut indefinite = [[0.0; 6]; 6];
    indefinite[4][5] = 1.0;
    indefinite[5][4] = 1.0;
    assert_eq!(
        check(&r, &f, with(indefinite), HELD),
        Err(Error::PredictionCovarianceNotPositiveSemiDefinite)
    );
    let mut negative = common::TYPICAL.covariance();
    negative[4][4] = 1.0;
    negative[4][5] = 2.0;
    negative[5][4] = 2.0;
    assert_eq!(
        check(&r, &f, with(negative), HELD),
        Err(Error::PredictionCovarianceNotPositiveSemiDefinite)
    );
    let mut asymmetric = common::TYPICAL.covariance();
    asymmetric[4][5] = 1e-12;
    assert_eq!(
        check(&r, &f, with(asymmetric), HELD),
        Err(Error::PredictionCovarianceNotPositiveSemiDefinite)
    );
}

/// Every error says why, each its own words.
#[test]
fn every_error_says_why() {
    let errors = [
        Error::EmptyReference,
        Error::EmptyFrame,
        Error::TooManyReferenceStars {
            len: 4,
            capacity: 3,
        },
        Error::TooManyFrameStars {
            len: 4,
            capacity: 3,
        },
        Error::StarNotFinite(Source::Reference(1)),
        Error::StarNotFinite(Source::Frame(1)),
        Error::CentroidCovarianceNotPositiveDefinite(Source::Frame(0)),
        Error::FluxSigmaNotPositive(Source::Reference(2)),
        Error::ExpectedOutOfBounds {
            frame: 1,
            expected: 3,
            len: 3,
        },
        Error::PredictionNotFinite,
        Error::PredictionCovarianceNotPositiveSemiDefinite,
        Error::HeldNotFinite,
    ];
    let texts: Vec<String> = errors.iter().map(|e| e.to_string()).collect();
    for (i, t) in texts.iter().enumerate() {
        assert!(!t.is_empty());
        for u in &texts[..i] {
            assert_ne!(t, u);
        }
    }
}
