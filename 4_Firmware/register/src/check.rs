// SOURCE: cyclops — 4_Firmware/register/src/check.rs, the refusal of the impossible inputs
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! The checks of an [`Input`], in a fixed order, the first failure returned: the lists' sizes, the
//! reference's stars, the frame's stars and their hints, the prediction, the held point. Nothing
//! else is refused: a negative flux, a semi-definite prediction's covariance, a hint pointing at a
//! far star, inputs of any finite magnitude pass.

use crate::linalg::{cholesky2, is_psd6};
use crate::{Error, Input, Source, Star};

pub fn input(input: &Input<'_>, max_reference: usize, max_frame: usize) -> Result<(), Error> {
    let (nr, nf) = (input.reference.len(), input.frame.len());
    if nr == 0 {
        return Err(Error::EmptyReference);
    }
    if nf == 0 {
        return Err(Error::EmptyFrame);
    }
    if nr > max_reference {
        return Err(Error::TooManyReferenceStars {
            len: nr,
            capacity: max_reference,
        });
    }
    if nf > max_frame {
        return Err(Error::TooManyFrameStars {
            len: nf,
            capacity: max_frame,
        });
    }
    for (i, s) in input.reference.iter().enumerate() {
        star(s, Source::Reference(i))?;
    }
    for (i, s) in input.frame.iter().enumerate() {
        star(&s.star, Source::Frame(i))?;
        if let Some(expected) = s.expected
            && expected >= nr
        {
            return Err(Error::ExpectedOutOfBounds {
                frame: i,
                expected,
                len: nr,
            });
        }
    }
    let p = &input.prediction;
    let finite = p.transform.linear.iter().flatten().all(|v| v.is_finite())
        && p.transform.translation.iter().all(|v| v.is_finite())
        && p.covariance.iter().flatten().all(|v| v.is_finite());
    if !finite {
        return Err(Error::PredictionNotFinite);
    }
    if !is_psd6(&p.covariance) {
        return Err(Error::PredictionCovarianceNotPositiveSemiDefinite);
    }
    if !input.held.iter().all(|v| v.is_finite()) {
        return Err(Error::HeldNotFinite);
    }
    Ok(())
}

fn star(s: &Star, source: Source) -> Result<(), Error> {
    let c = &s.covariance;
    let finite = s.position.iter().all(|v| v.is_finite())
        && [c.xx, c.xy, c.yy, s.flux, s.flux_sigma]
            .iter()
            .all(|v| v.is_finite());
    if !finite {
        return Err(Error::StarNotFinite(source));
    }
    // Positive definite: xx > 0, yy > 0 and a correlation below 1 — `(xy/xx)·(xy/yy) < 1`, which an
    // exactly singular matrix (xy² = xx·yy, as `[[a, a], [a, a]]`) does not pass where its rounded
    // Cholesky factor might — and as the computation will use it, its Cholesky factor in f64.
    let correlated = !(c.yy > 0.0) || !((c.xy / c.xx) * (c.xy / c.yy) < 1.0);
    if correlated || cholesky2(c).is_none() {
        return Err(Error::CentroidCovarianceNotPositiveDefinite(source));
    }
    if !(s.flux_sigma > 0.0) {
        return Err(Error::FluxSigmaNotPositive(source));
    }
    Ok(())
}
