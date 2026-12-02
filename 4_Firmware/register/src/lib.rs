// SOURCE: cyclops — 4_Firmware/register/src/lib.rs, the relative registration of a frame's stars
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! `cyclops-register`: the relative registration of a frame's stars against a fixed reference
//! (#294).
//!
//! One call, [`Register::register`], takes the reference's stars, the frame's stars, the
//! transform predicted for this frame with its covariance, the held point and the model asked
//! for, and returns:
//! - which frame star is matched to which reference star, and why each other one is not
//!   ([`Status`]);
//! - the transform fitted on the matched stars, robust to intruders, its covariance, the model
//!   the stars allowed and why the ones above it were refused ([`Solution`], [`ModelRefusal`]);
//! - the displacement of the held point and its 2×2 covariance;
//! - the indicators of the frame's validity, without deciding it ([`Indicators`]).
//!
//! **The convention.** A transform maps a reference pixel to a frame pixel:
//! `x = A·X + t` ([`Transform`]). The displacement of the held point p₀ (in reference pixels) is
//! `T(p₀) − p₀`, in pixels. Its covariance and the transform's are in pixels² (the linear part's
//! entries are dimensionless).
//!
//! A brick of the core, ring 0, at the sensor's edge (the workshop's `plans/anneaux-noyau.md`):
//! pixels and fluxes (ADU, or any unit common to the two lists) in and out; the conversion to the
//! sky is ring 2's. Pure and deterministic (no clock, no I/O, no thread, no global state, no
//! randomness; only `+ − × ÷` and `sqrt`, correctly rounded by IEEE 754, which Rust does not
//! contract into FMAs; every sort is a total order on (value, index)), total (every input gives a
//! result or a typed [`Error`], never a panic), bounded (the buffers are allocated by
//! [`Register::new`] for a maximal number of stars; a registration allocates nothing).

// The matrices are small and indexed together across several arrays: a range reads plainer than
// zips. And `!(x > 0.0)` is meant: it is true for NaN as for x ≤ 0, which is the refusal wanted.
#![allow(clippy::needless_range_loop, clippy::neg_cmp_op_on_partial_ord)]

mod check;
mod fit;
mod linalg;
mod matching;

use std::fmt;

/// A point or a vector of the sensor, `[x, y]`, in pixels.
pub type Point = [f64; 2];

/// A 6×6 covariance of a [`Transform`], in the order `(a₀₀, a₀₁, a₁₀, a₁₁, t₀, t₁)` of its
/// entries (`A = [[a₀₀, a₀₁], [a₁₀, a₁₁]]`, `t = [t₀, t₁]`); dimensionless on the linear part,
/// pixels on the translation (so pixels on the cross terms, pixels² on the translation's block).
pub type Covariance6 = [[f64; 6]; 6];

/// A symmetric 2×2 covariance, in pixels²: `[[xx, xy], [xy, yy]]`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Covariance2 {
    pub xx: f64,
    pub xy: f64,
    pub yy: f64,
}

/// A star of a list: the output of the centroid, at the sensor's edge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Star {
    /// Its centroid, in pixels.
    pub position: Point,
    /// The covariance of its centroid, in pixels², positive definite.
    pub covariance: Covariance2,
    /// Its flux, in ADU (any unit, the same in the reference and the frame), finite: a negative
    /// flux (a faint star after the background's subtraction) is accepted.
    pub flux: f64,
    /// The standard deviation of its flux, in the flux's unit, finite and > 0.
    pub flux_sigma: f64,
}

/// A star of the frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FrameStar {
    pub star: Star,
    /// The index, in the reference list, of the star it is expected to be — a hint: it passes the
    /// same gate as any other, and outside it the star is rejected.
    pub expected: Option<usize>,
}

/// An affine map of the reference's pixels to the frame's: `x = linear·X + translation`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Transform {
    /// `A`, row-major, dimensionless.
    pub linear: [[f64; 2]; 2],
    /// `t`, in pixels.
    pub translation: Point,
}

/// The transform predicted for this frame (ring 2's T̂_k: the previous one moved by the
/// commanded rates), and its covariance. It is always given, and carries every star: each frame
/// star is looked for where the prediction puts its reference star.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Prediction {
    pub transform: Transform,
    /// Positive semi-definite and exactly symmetric (a scale held exact is a null variance);
    /// within [`PSD_TOLERANCE`] of the largest entry, a negative direction is rounding.
    pub covariance: Covariance6,
}

/// The model of the fit, from the fewest parameters to the most.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Model {
    /// `x = X + t`: 2 parameters. The rotation and the scale are not modelled.
    Translation,
    /// `x = s·R(θ)·X + t`: 4 parameters.
    Similarity,
    /// `x = A·X + t`: 6 parameters. Asking for it is asking for the best the stars allow.
    Affine,
}

/// One registration's inputs.
#[derive(Clone, Copy, Debug)]
pub struct Input<'a> {
    /// The reference, fixed: not empty, at most the capacity of the [`Register`].
    pub reference: &'a [Star],
    /// The frame's stars: not empty, at most the capacity of the [`Register`].
    pub frame: &'a [FrameStar],
    pub prediction: Prediction,
    /// The held point p₀ (the main instrument's axis), in the reference's pixels, finite.
    pub held: Point,
    /// The top of the ladder: the model fitted when the stars determine it, else the next below.
    pub model: Model,
}

/// The gate of the match, on the squared Mahalanobis distance of a frame star to the predicted
/// position of a reference star: `d² ≤ GATE`, `GATE = −2·ln(10⁻⁴)`, the quantile of χ² with 2
/// degrees of freedom that loses one true match in 10 000 when the covariances are honest.
pub const GATE: f64 = 18.420_680_743_952_364;

/// The rejection of the robust fit, on the squared normalised residual of a matched star:
/// `r² > CLIP·s²`, `CLIP = −2·ln(0.0027)`, the quantile of χ² with 2 degrees of freedom of the
/// one-dimensional 3σ (0.27 %); s² is the robust scale ([`MEDIAN_CHI2_2`]).
pub const CLIP: f64 = 11.829_007_011_943_707;

/// The median of χ² with 2 degrees of freedom, `2·ln 2`: the robust scale of an iteration is
/// `s² = max(1, median(r²)/MEDIAN_CHI2_2)`.
pub const MEDIAN_CHI2_2: f64 = 1.386_294_361_119_890_6;

/// The most fits of the robust loop, each on the stars the previous one kept.
pub const MAX_ITERATIONS: usize = 10;

/// The least spread of the layout, relative to its noise, for which a model is determined: the
/// smallest μ of `S·v = μ·M·v` for the affine, `tr S / tr M` for the similarity — S the scatter
/// of the kept reference positions, M the sum of their centroid covariances (the noise alone
/// scatters by about M). At 10, across its narrowest direction the layout is 9 parts truth to 1
/// part noise: a parameter fitted across it is diluted by at most 10 % (errors in the design,
/// `λ_true/(λ_true + noise)`).
pub const MIN_SPREAD: f64 = 10.0;

/// The tolerance of the semi-definiteness of the prediction's covariance, relative to its largest
/// entry: a pivot of its pivoted Cholesky factorisation ≤ this ends it, and what remains must be
/// within it of zero.
pub const PSD_TOLERANCE: f64 = 1e-12;

/// The registration of a frame: its scratch, allocated once for a maximal number of stars.
#[derive(Clone, Debug)]
pub struct Register {
    max_reference: usize,
    max_frame: usize,
    references: Vec<matching::Predicted>,
    order: Vec<usize>,
    claims: Vec<Option<(usize, f64)>>,
    pairs: Vec<fit::Pair>,
    kept: Vec<bool>,
    next: Vec<bool>,
    r2: Vec<f64>,
    median: Vec<f64>,
    stars: Vec<Status>,
}

/// What became of a frame star.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Status {
    /// Matched to `reference` and kept by the fit; `r2` is its squared normalised residual to the
    /// fitted transform.
    Retained {
        reference: usize,
        r2: f64,
    },
    Rejected(Rejection),
}

/// Why a frame star is not in the fit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Rejection {
    /// No hint, and no reference star's prediction has it within the gate.
    NoReferenceInGate,
    /// Its hint's reference star is predicted outside the gate: `d2` is its squared distance
    /// (+∞ when it does not compute).
    OutsideGate { reference: usize, d2: f64 },
    /// It aimed at `reference`, and `winner`, nearer in the gate's metric, has it: the match is
    /// one to one. `d2` is its own squared distance.
    LostToNearer {
        reference: usize,
        winner: usize,
        d2: f64,
    },
    /// Matched to `reference`, rejected by the robust fit: `r2` is its squared normalised residual
    /// to the fitted transform.
    Outlier { reference: usize, r2: f64 },
    /// Matched to `reference`, and no model could be fitted (see [`Registration::refused`]).
    NoSolution { reference: usize },
}

/// Why a model of the ladder was not retained.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Why {
    /// Fewer stars kept than the model's minimum (affine 3, similarity 2, translation 1).
    TooFewStars { stars: usize },
    /// The affine, over stars aligned within their noise: `spread` is the smallest μ of
    /// `S·v = μ·M·v`, below [`MIN_SPREAD`].
    Aligned { spread: f64 },
    /// The similarity, over stars at one position within their noise: `spread` is
    /// `tr S / tr M`, below [`MIN_SPREAD`].
    Confounded { spread: f64 },
    /// The computation overflows f64, or its normal matrix is not positive definite in f64 —
    /// inputs far outside any sensor's.
    NotRepresentable,
}

/// A model of the ladder refused, and why.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ModelRefusal {
    pub model: Model,
    pub why: Why,
}

/// The displacement of the held point.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Displacement {
    /// `T(p₀) − p₀`, in pixels.
    pub delta: Point,
    /// Its covariance, in pixels², from the stars' covariances alone (not scaled by the residual).
    pub covariance: Covariance2,
}

/// The weighted sum of the squared residuals of the kept stars.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Residual {
    /// χ², dimensionless: `Σ eᵢᵀ·Wᵢ·eᵢ` over the kept stars.
    pub chi2: f64,
    /// Its degrees of freedom, `2·kept − parameters` (0 for a minimal set). `chi2/dof` is the
    /// normalised residual: about 1 when the covariances are honest.
    pub dof: usize,
}

/// The fit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Solution {
    /// The model retained: the one asked for, or the first below it the stars determine.
    pub model: Model,
    pub transform: Transform,
    /// The transform's covariance, from the stars' covariances alone; singular for a similarity
    /// or a translation (their linear parts are constrained).
    pub covariance: Covariance6,
    pub held: Displacement,
    pub residual: Residual,
    /// For a translation only: the rotation is not modelled, and this is the lever arm `p₀ − c`, in
    /// pixels, c the weighted barycentre of the kept stars (the generalised point under
    /// anisotropic covariances). On a field turned by θ the held point's displacement is then off
    /// by `θ·J·(p₀ − c)`, J the rotation by +90°, which is not in its covariance.
    pub unmodelled_rotation: Option<Point>,
}

/// The mass of the matched stars: their flux in the frame against the same stars' in the
/// reference.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mass {
    /// `ratio = Σ F_frame / Σ F_reference` over the matched pairs, dimensionless; `sigma` its
    /// standard deviation from the fluxes' (independent stars, first order).
    Ratio { ratio: f64, sigma: f64 },
    /// The sum of the reference's fluxes over the matched pairs is ≤ 0 (no pair, or faint stars):
    /// the ratio is not defined.
    Undefined { reference_sum: f64 },
}

/// The indicators of the frame's validity. The brick decides nothing with them: the thresholds are
/// ring 2's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Indicators {
    /// The frame stars matched, one to one, within the gate.
    pub matched: usize,
    /// The matched stars the robust fit rejected.
    pub outliers: usize,
    pub mass: Mass,
}

impl Indicators {
    /// The fraction of the matched stars the robust fit rejected; `None` with no matched star.
    pub fn rejected_fraction(&self) -> Option<f64> {
        (self.matched > 0).then(|| self.outliers as f64 / self.matched as f64)
    }
}

/// One registration's result.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Registration<'a> {
    /// The fit; `None` when no model of the ladder could be fitted.
    pub solution: Option<Solution>,
    /// The models of the ladder refused, from the one asked for down, in order; the rest `None`.
    pub refused: [Option<ModelRefusal>; 3],
    /// One per frame star, in the frame's order.
    pub stars: &'a [Status],
    pub indicators: Indicators,
}

/// Which list a star is in, and its index there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Reference(usize),
    Frame(usize),
}

/// A refused input. Nothing else is refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    /// The reference list is empty.
    EmptyReference,
    /// The frame's list is empty.
    EmptyFrame,
    /// More reference stars than the capacity the [`Register`] was built for.
    TooManyReferenceStars { len: usize, capacity: usize },
    /// More frame stars than the capacity the [`Register`] was built for.
    TooManyFrameStars { len: usize, capacity: usize },
    /// A star's position, covariance, flux or flux uncertainty is NaN or infinite.
    StarNotFinite(Source),
    /// A star's centroid covariance is not positive definite.
    CentroidCovarianceNotPositiveDefinite(Source),
    /// A star's flux uncertainty is ≤ 0.
    FluxSigmaNotPositive(Source),
    /// A frame star's hint is not an index of the reference.
    ExpectedOutOfBounds {
        frame: usize,
        expected: usize,
        len: usize,
    },
    /// The predicted transform or its covariance is NaN or infinite.
    PredictionNotFinite,
    /// The prediction's covariance is not symmetric, or not positive semi-definite.
    PredictionCovarianceNotPositiveSemiDefinite,
    /// The held point is NaN or infinite.
    HeldNotFinite,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::EmptyReference => write!(f, "the reference list is empty"),
            Error::EmptyFrame => write!(f, "the frame's list is empty"),
            Error::TooManyReferenceStars { len, capacity } => write!(
                f,
                "{len} reference stars, more than the capacity of {capacity}"
            ),
            Error::TooManyFrameStars { len, capacity } => {
                write!(f, "{len} frame stars, more than the capacity of {capacity}")
            }
            Error::StarNotFinite(s) => write!(f, "{s}: a value is NaN or infinite"),
            Error::CentroidCovarianceNotPositiveDefinite(s) => {
                write!(f, "{s}: the centroid's covariance is not positive definite")
            }
            Error::FluxSigmaNotPositive(s) => {
                write!(f, "{s}: the flux's uncertainty is not > 0")
            }
            Error::ExpectedOutOfBounds {
                frame,
                expected,
                len,
            } => write!(
                f,
                "frame star {frame}: expected reference {expected}, beyond the {len} of the reference"
            ),
            Error::PredictionNotFinite => {
                write!(f, "the prediction or its covariance is NaN or infinite")
            }
            Error::PredictionCovarianceNotPositiveSemiDefinite => write!(
                f,
                "the prediction's covariance is not symmetric positive semi-definite"
            ),
            Error::HeldNotFinite => write!(f, "the held point is NaN or infinite"),
        }
    }
}

impl fmt::Display for Source {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Source::Reference(i) => write!(f, "reference star {i}"),
            Source::Frame(i) => write!(f, "frame star {i}"),
        }
    }
}

impl std::error::Error for Error {}

impl Register {
    /// A register for at most `max_reference` reference stars and `max_frame` frame stars: the
    /// only allocation, in proportion to them.
    pub fn new(max_reference: usize, max_frame: usize) -> Self {
        Register {
            max_reference,
            max_frame,
            references: vec![matching::Predicted::default(); max_reference],
            order: vec![0; max_reference],
            claims: vec![None; max_reference],
            pairs: vec![fit::Pair::default(); max_frame],
            kept: vec![false; max_frame],
            next: vec![false; max_frame],
            r2: vec![0.0; max_frame],
            median: vec![0.0; max_frame],
            stars: vec![Status::Rejected(Rejection::NoReferenceInGate); max_frame],
        }
    }

    /// Registers a frame against the reference. Allocates nothing; the result borrows the
    /// register's buffers until the next call.
    pub fn register(&mut self, input: &Input<'_>) -> Result<Registration<'_>, Error> {
        check::input(input, self.max_reference, self.max_frame)?;
        let (nr, nf) = (input.reference.len(), input.frame.len());

        let matching::Matched { matched, mass } = matching::run(
            input,
            &mut self.references[..nr],
            &mut self.order[..nr],
            &mut self.claims[..nr],
            &mut self.pairs[..nf],
            &mut self.stars[..nf],
        );

        let outcome = fit::robust(
            input.model,
            input.held,
            &self.pairs[..nf],
            &mut self.kept[..nf],
            &mut self.next[..nf],
            &mut self.r2[..nf],
            &mut self.median[..nf],
        );

        let mut outliers = 0;
        for i in 0..nf {
            let pair = &self.pairs[i];
            if !pair.matched {
                continue;
            }
            self.stars[i] = match outcome.solution {
                None => Status::Rejected(Rejection::NoSolution {
                    reference: pair.reference,
                }),
                Some(_) if self.kept[i] => Status::Retained {
                    reference: pair.reference,
                    r2: self.r2[i],
                },
                Some(_) => {
                    outliers += 1;
                    Status::Rejected(Rejection::Outlier {
                        reference: pair.reference,
                        r2: self.r2[i],
                    })
                }
            };
        }

        Ok(Registration {
            solution: outcome.solution,
            refused: outcome.refused,
            stars: &self.stars[..nf],
            indicators: Indicators {
                matched,
                outliers,
                mass,
            },
        })
    }
}
