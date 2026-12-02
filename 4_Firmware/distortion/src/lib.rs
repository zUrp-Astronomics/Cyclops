// SOURCE: cyclops — 4_Firmware/distortion/src/lib.rs, the distortion of an optic on its sensor
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! `cyclops-distortion`: the distortion of an optic on its sensor (#263), fitted on star pairs seen
//! from several pointings, and applied to a pixel before the solvers.
//!
//! **The frame.** The model lives in the sensor's frame, in pixels, independent of the pointing:
//! it is a property of an optic on a sensor, not of the sky. Its **direct** application,
//! [`Distortion::ideal`], takes an observed position with its 2×2 covariance and returns the
//! **ideal** one — where a pinhole camera without distortion would have imaged the star — with
//! its covariance and a flag of extrapolation; it takes no solution. Its **inverse**,
//! [`Distortion::observed`], goes the other way.
//!
//! **The model** is Brown-Conrady (radial `a1..a3`, tangential `b1, b2`) about the optical
//! centre — the caller's, or fitted when the criterion frees it — in coordinates normalized by a
//! radius ρ; it is tetra3's `RadialDistortion` ([`Distortion::brown_conrady`] gives its
//! `k1, k2, k3, p1, p2`).
//!
//! **The fit**, [`calibrate`], takes star pairs grouped by pointing — each an observed position
//! with its covariance and the catalogue's unit direction — with one initial attitude per
//! pointing and an initial focal length. It re-estimates each attitude (a nuisance) and the
//! common focal length with the model, weights each pair by its covariance, rejects the false
//! matches, and chooses the model's order by a written criterion (BIC, with ten stars per
//! parameter at least). The domain is the convex hull of the stars it kept. The README says why
//! each choice.
//!
//! A brick of the core, ring 0 (the workshop's `plans/anneaux-noyau.md`), at the sensor's edge:
//! pixels in and out, radians for the attitudes. Pure and deterministic (no clock, no I/O, no
//! thread, no global state, no randomness: the same inputs give the same bits), total (every
//! input gives a result or a typed error, never a panic). The fit allocates in proportion to its
//! input, once; the applications do not allocate.

mod fit;
mod linalg;
mod model;

use fit::{Active, CANDIDATES, PairData, Problem, REJECTION, STARS_PER_PARAMETER, State};
use linalg::{Mat3, cholesky, cholesky_inverse, cross, mat_vec, norm, symmetric_eigenvalues};
use std::fmt;

/// A position on the sensor, `[x, y]`, in px (x along the rows, y down the columns: any frame of
/// the caller's, as long as it is the same for every input and output).
pub type Point = [f64; 2];

/// A 2×2 covariance of a [`Point`], in px². It must be finite, exactly symmetric
/// (`c[0][1] == c[1][0]`: a caller that rounds it asymmetrically symmetrizes it, `(C + Cᵀ)/2`)
/// and positive definite (the pivots of its Cholesky factorization strictly positive).
pub type Covariance = [[f64; 2]; 2];

/// A direction, a unit vector of the catalogue's frame (dimensionless; `|‖v‖ − 1| ≤ 10⁻⁹`).
pub type Direction = [f64; 3];

/// A rotation matrix, from the catalogue's frame to the camera's: `q = R·v`, rows first. The
/// camera's axes are x along the sensor's x, y along its y, z along the line of sight.
pub type Rotation = [[f64; 3]; 3];

/// How far from 1 the norm of a [`Direction`] may be. A gnomonic projection does not depend on the
/// norm: the check is a guard against a wrong input (a vector not normalized at all, a mixed-up
/// field), not a precision; f64 normalization lands within 10⁻¹⁵.
pub const UNIT_TOLERANCE: f64 = 1e-9;

/// One star of a pointing: where it was observed, and which catalogue star it was matched to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pair {
    /// The observed position, px.
    pub observed: Point,
    /// Its covariance, px².
    pub covariance: Covariance,
    /// The catalogue's direction of the star it was matched to (apparent: aberration and
    /// refraction are the caller's), unit.
    pub catalogue: Direction,
}

/// The pairs of one pointing, with its initial attitude (a solution's centre and roll: only a
/// starting value, re-estimated by the fit).
#[derive(Clone, Copy, Debug)]
pub struct Pointing<'a> {
    /// The direction imaged at the optical centre, unit, catalogue frame.
    pub centre: Direction,
    /// The roll, rad: the angle from the image's up (−y) to the north (the projection of the
    /// catalogue's +z), counterclockwise on the image as displayed (x right, y down). Within
    /// 10⁻⁹ rad of a pole, the catalogue's +x stands for the north's reference
    /// (see [`initial_rotation`]).
    pub roll: f64,
    /// Its pairs, at least two.
    pub pairs: &'a [Pair],
}

/// The order of the model: how many radial coefficients (0 to 3: `a1`, then `a2`, then `a3`),
/// whether the two tangential ones (`b1`, `b2`) are fitted, and whether the optical centre is (or
/// stays where the caller put it).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Order {
    /// 0 to 3.
    pub radial: u8,
    /// `b1` and `b2`.
    pub tangential: bool,
    /// The optical centre, its two coordinates.
    pub centre: bool,
}

impl Order {
    /// The number of parameters of the model this order fits.
    pub fn parameters(self) -> usize {
        self.radial as usize + 2 * self.tangential as usize + 2 * self.centre as usize
    }
}

/// A position mapped by the model, with its covariance and whether it is outside the domain.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mapped {
    /// px.
    pub position: Point,
    /// px²: the input's covariance carried through the model, plus the model's own uncertainty.
    pub covariance: Covariance,
    /// The observed position (the input of [`Distortion::ideal`], the output of
    /// [`Distortion::observed`] and [`Calibration::project`]) is outside the domain: the model is
    /// extrapolated there, not valid.
    pub extrapolated: bool,
}

/// The model in tetra3's form (`RadialDistortion`, its `distort` being [`Distortion::observed`]):
/// in px from `centre`, `x_d = x·(1 + k1·r² + k2·r⁴ + k3·r⁶) + 2·p1·x·y + p2·(r² + 2x²)`, and
/// `y_d` likewise with `p1·(r² + 2y²) + 2·p2·x·y`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BrownConrady {
    /// The optical centre, px.
    pub centre: Point,
    /// px⁻².
    pub k1: f64,
    /// px⁻⁴.
    pub k2: f64,
    /// px⁻⁶.
    pub k3: f64,
    /// px⁻¹.
    pub p1: f64,
    /// px⁻¹.
    pub p2: f64,
}

/// The distortion of an optic on its sensor, as fitted by [`calibrate`].
#[derive(Clone, Debug, PartialEq)]
pub struct Distortion {
    centre: Point,
    rho: f64,
    coefficients: [f64; 5],
    order: Order,
    /// Over `[a1, a2, a3, b1, b2, c_x, c_y]`, px².
    covariance: [[f64; 7]; 7],
    domain: Vec<Point>,
}

/// Why an application is refused.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ApplyError {
    /// A position or a direction is NaN or infinite.
    NotFinite,
    /// The covariance is not finite.
    CovarianceNotFinite,
    /// The covariance's off-diagonal terms differ.
    CovarianceNotSymmetric,
    /// The covariance is not positive definite.
    CovarianceNotPositiveDefinite,
    /// The model is not invertible at this position: it folds there (its Jacobian is not
    /// positive), far outside its domain.
    NotInvertible,
    /// [`Calibration::project`]: no such pointing.
    UnknownPointing { pointing: usize },
    /// [`Calibration::project`]: the direction is not unit.
    NotUnit { norm: f64 },
    /// [`Calibration::project`]: the direction is behind the camera.
    BehindCamera,
}

/// Which input an [`Error`] is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Input {
    /// The optical centre given to [`calibrate`].
    OpticalCentre,
    /// The initial focal length.
    Focal,
    /// The centre of a pointing.
    Centre { pointing: usize },
    /// The roll of a pointing.
    Roll { pointing: usize },
    /// The observed position of a pair.
    Observed { pointing: usize, pair: usize },
    /// The covariance of a pair.
    Covariance { pointing: usize, pair: usize },
    /// The catalogue's direction of a pair.
    Catalogue { pointing: usize, pair: usize },
}

/// Why [`calibrate`] refuses its input.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Error {
    /// A value is NaN or infinite.
    NotFinite(Input),
    /// The initial focal length is not > 0.
    FocalNotPositive,
    /// A covariance's off-diagonal terms differ.
    CovarianceNotSymmetric { pointing: usize, pair: usize },
    /// A covariance is not positive definite.
    CovarianceNotPositiveDefinite { pointing: usize, pair: usize },
    /// A direction (a centre or a catalogue's) is not unit.
    NotUnit { input: Input, norm: f64 },
    /// No pointing.
    NoPointing,
    /// A pointing has fewer than two pairs: its attitude (3 parameters) is not determined.
    PointingTooFewPairs { pointing: usize, pairs: usize },
    /// Fewer pairs, all pointings together, than the parameters of the smallest model
    /// (`3·pointings + 1`).
    TooFewPairs { pairs: usize, parameters: usize },
    /// A catalogue's direction is behind the camera of its pointing's initial attitude.
    BehindCamera { pointing: usize, pair: usize },
    /// After the rejection of the false matches, a pointing has fewer than two pairs left.
    PointingTooFewInliers { pointing: usize, inliers: usize },
    /// After the rejection, fewer pairs than the parameters of the smallest model.
    TooFewInliers { inliers: usize, parameters: usize },
    /// No candidate's normal equations are invertible in f64 (not positive definite, or a
    /// condition number `≥ 1/ε`): the stars do not determine the attitudes and the focal length
    /// (all at the centre, all on a line…), or the values are too large to compute with.
    Singular,
}

/// What [`calibrate`] fitted: the distortion, and the nuisances it fitted with it.
#[derive(Clone, Debug, PartialEq)]
pub struct Calibration {
    distortion: Distortion,
    attitudes: Vec<Attitude>,
    focal: f64,
    focal_variance: f64,
    inliers: Vec<Vec<bool>>,
    chi_square: f64,
    degrees_of_freedom: usize,
    conditioning: f64,
    /// The optical centre the caller gave: the fit's state counts the centre's offset from it.
    origin: Point,
    state: State,
    covariance: Vec<f64>,
}

/// The attitude of one pointing, re-estimated by the fit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Attitude {
    /// From the catalogue's frame to the camera's.
    pub rotation: Rotation,
    /// The covariance, rad², of the small rotation `δ` (camera frame) such that the true rotation
    /// is `exp([δ]×)·rotation`.
    pub covariance: [[f64; 3]; 3],
}

impl fmt::Display for ApplyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ApplyError::NotFinite => write!(f, "a position or a direction is not finite"),
            ApplyError::CovarianceNotFinite => write!(f, "the covariance is not finite"),
            ApplyError::CovarianceNotSymmetric => write!(f, "the covariance is not symmetric"),
            ApplyError::CovarianceNotPositiveDefinite => {
                write!(f, "the covariance is not positive definite")
            }
            ApplyError::NotInvertible => write!(f, "the model is not invertible at this position"),
            ApplyError::UnknownPointing { pointing } => write!(f, "no pointing {pointing}"),
            ApplyError::NotUnit { norm } => write!(f, "the direction is not unit (norm {norm})"),
            ApplyError::BehindCamera => write!(f, "the direction is behind the camera"),
        }
    }
}

impl std::error::Error for ApplyError {}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::NotFinite(i) => write!(f, "{i:?} is not finite"),
            Error::FocalNotPositive => write!(f, "the initial focal length is not positive"),
            Error::CovarianceNotSymmetric { pointing, pair } => {
                write!(
                    f,
                    "the covariance of pair {pair} of pointing {pointing} is not symmetric"
                )
            }
            Error::CovarianceNotPositiveDefinite { pointing, pair } => {
                write!(
                    f,
                    "the covariance of pair {pair} of pointing {pointing} is not positive definite"
                )
            }
            Error::NotUnit { input, norm } => write!(f, "{input:?} is not unit (norm {norm})"),
            Error::NoPointing => write!(f, "no pointing"),
            Error::PointingTooFewPairs { pointing, pairs } => {
                write!(f, "pointing {pointing} has {pairs} pairs, fewer than 2")
            }
            Error::TooFewPairs { pairs, parameters } => {
                write!(f, "{pairs} pairs for {parameters} parameters")
            }
            Error::BehindCamera { pointing, pair } => {
                write!(f, "pair {pair} of pointing {pointing} is behind the camera")
            }
            Error::PointingTooFewInliers { pointing, inliers } => {
                write!(
                    f,
                    "pointing {pointing} keeps {inliers} pairs after the rejection, fewer than 2"
                )
            }
            Error::TooFewInliers {
                inliers,
                parameters,
            } => {
                write!(f, "{inliers} pairs kept for {parameters} parameters")
            }
            Error::Singular => write!(
                f,
                "the stars do not determine the attitudes and the focal length"
            ),
        }
    }
}

impl std::error::Error for Error {}

/// The checks of a covariance, in the order the errors are listed.
enum CovFault {
    Infinite,
    Asymmetric,
    Indefinite,
}

/// The lower Cholesky factor `[l00, l10, l11]` of a covariance, or why it is refused.
fn cov_factor(c: &Covariance) -> Result<[f64; 3], CovFault> {
    if !c.iter().flatten().all(|v| v.is_finite()) {
        return Err(CovFault::Infinite);
    }
    if c[0][1] != c[1][0] {
        return Err(CovFault::Asymmetric);
    }
    let a = c[0][0];
    if a <= 0.0 {
        return Err(CovFault::Indefinite);
    }
    let l00 = a.sqrt();
    let l10 = c[0][1] / l00;
    let d = c[1][1] - l10 * l10;
    // The second pivot must exceed the rounding of its own computation (a few ulps of c11): below
    // it, the matrix is singular to the precision it is given in, and its inverse is noise.
    if !(d > 4.0 * f64::EPSILON * c[1][1] && d.is_finite()) {
        return Err(CovFault::Indefinite);
    }
    Ok([l00, l10, d.sqrt()])
}

fn apply_cov_fault(f: CovFault) -> ApplyError {
    match f {
        CovFault::Infinite => ApplyError::CovarianceNotFinite,
        CovFault::Asymmetric => ApplyError::CovarianceNotSymmetric,
        CovFault::Indefinite => ApplyError::CovarianceNotPositiveDefinite,
    }
}

/// `A·C·Aᵀ` for a 2×2 `A`, exactly symmetric.
fn congruence(a: &[[f64; 2]; 2], c: &Covariance) -> Covariance {
    let ac = [
        [
            a[0][0] * c[0][0] + a[0][1] * c[1][0],
            a[0][0] * c[0][1] + a[0][1] * c[1][1],
        ],
        [
            a[1][0] * c[0][0] + a[1][1] * c[1][0],
            a[1][0] * c[0][1] + a[1][1] * c[1][1],
        ],
    ];
    let xx = ac[0][0] * a[0][0] + ac[0][1] * a[0][1];
    let xy = ac[0][0] * a[1][0] + ac[0][1] * a[1][1];
    let yy = ac[1][0] * a[1][0] + ac[1][1] * a[1][1];
    [[xx, xy], [xy, yy]]
}

/// `Σ_k Σ_l g_k·S_kl·g_lᵀ` for columns `g` (2-vectors) and the symmetric `S`, exactly symmetric.
fn spread(cols: &[[f64; 2]], s: impl Fn(usize, usize) -> f64) -> Covariance {
    let (mut xx, mut xy, mut yy) = (0.0, 0.0, 0.0);
    for (k, gk) in cols.iter().enumerate() {
        for (l, gl) in cols.iter().enumerate() {
            let skl = s(k, l);
            xx += gk[0] * skl * gl[0];
            xy += gk[0] * skl * gl[1];
            yy += gk[1] * skl * gl[1];
        }
    }
    [[xx, xy], [xy, yy]]
}

fn add(a: &Covariance, b: &Covariance) -> Covariance {
    let xy = a[0][1] + b[0][1];
    [[a[0][0] + b[0][0], xy], [xy, a[1][1] + b[1][1]]]
}

impl Distortion {
    /// The direct application: from an observed position (px) and its covariance (px²), the ideal
    /// one — the pinhole's, without distortion — with its covariance: the input's carried through
    /// the inverse model, `J⁻¹·C·J⁻ᵀ`, plus the model's, `G·Σ·Gᵀ` with `G = −J⁻¹·∂D/∂coefficients`;
    /// and whether the observed position is outside the domain. Newton's method inverts the model
    /// to `64·ε·(|observed − centre|∞ + ρ)` px (the README, « The round trip »).
    pub fn ideal(&self, observed: Point, covariance: Covariance) -> Result<Mapped, ApplyError> {
        if !(observed[0].is_finite() && observed[1].is_finite()) {
            return Err(ApplyError::NotFinite);
        }
        cov_factor(&covariance).map_err(apply_cov_fault)?;
        let y = [observed[0] - self.centre[0], observed[1] - self.centre[1]];
        let (s, e) =
            model::invert(&self.coefficients, self.rho, y).ok_or(ApplyError::NotInvertible)?;
        let det = e.j[0][0] * e.j[1][1] - e.j[0][1] * e.j[1][0];
        let inv = [
            [e.j[1][1] / det, -e.j[0][1] / det],
            [-e.j[1][0] / det, e.j[0][0] / det],
        ];
        // ideal = c + s with D(s) = observed − c: ∂/∂coefficient = −J⁻¹·∂D, ∂/∂c = I − J⁻¹.
        let mut g = [[0.0; 2]; 7];
        for (gk, dp) in g.iter_mut().zip(&e.dp) {
            *gk = [
                -(inv[0][0] * dp[0] + inv[0][1] * dp[1]),
                -(inv[1][0] * dp[0] + inv[1][1] * dp[1]),
            ];
        }
        g[5] = [1.0 - inv[0][0], -inv[1][0]];
        g[6] = [-inv[0][1], 1.0 - inv[1][1]];
        let cov = add(
            &congruence(&inv, &covariance),
            &spread(&g, |k, l| self.covariance[k][l]),
        );
        self.mapped(
            [self.centre[0] + s[0], self.centre[1] + s[1]],
            cov,
            observed,
        )
    }

    /// The inverse application: from an ideal position (px) and its covariance (px²), the observed
    /// one, `c + D(ideal − c)`, with its covariance `J·C·Jᵀ + G·Σ·Gᵀ` (`G`: `∂D` in the
    /// coefficients, `I − J` in the centre), and whether that observed position is outside the
    /// domain.
    pub fn observed(&self, ideal: Point, covariance: Covariance) -> Result<Mapped, ApplyError> {
        if !(ideal[0].is_finite() && ideal[1].is_finite()) {
            return Err(ApplyError::NotFinite);
        }
        cov_factor(&covariance).map_err(apply_cov_fault)?;
        let e = model::eval(
            &self.coefficients,
            self.rho,
            [ideal[0] - self.centre[0], ideal[1] - self.centre[1]],
        );
        let pos = [self.centre[0] + e.d[0], self.centre[1] + e.d[1]];
        if !(pos[0].is_finite() && pos[1].is_finite()) {
            return Err(ApplyError::NotFinite);
        }
        let mut g = [[0.0; 2]; 7];
        g[..5].copy_from_slice(&e.dp);
        g[5] = [1.0 - e.j[0][0], -e.j[1][0]];
        g[6] = [-e.j[0][1], 1.0 - e.j[1][1]];
        let cov = add(
            &congruence(&e.j, &covariance),
            &spread(&g, |k, l| self.covariance[k][l]),
        );
        self.mapped(pos, cov, pos)
    }

    fn mapped(
        &self,
        position: Point,
        covariance: Covariance,
        observed: Point,
    ) -> Result<Mapped, ApplyError> {
        if !(position[0].is_finite()
            && position[1].is_finite()
            && covariance.iter().flatten().all(|v| v.is_finite()))
        {
            return Err(ApplyError::NotFinite);
        }
        Ok(Mapped {
            position,
            covariance,
            extrapolated: !model::inside(&self.domain, observed),
        })
    }

    /// The order the criterion chose.
    pub fn order(&self) -> Order {
        self.order
    }

    /// The optical centre, px: the centre of the distortion and of the projection — where the
    /// caller of [`calibrate`] put it, or where the fit moved it when the order frees it. The
    /// ideal positions are a pinhole's of that principal point.
    pub fn centre(&self) -> Point {
        self.centre
    }

    /// Its covariance, px²; 0 when the order does not free it.
    pub fn centre_covariance(&self) -> Covariance {
        let c = &self.covariance;
        [[c[5][5], c[5][6]], [c[6][5], c[6][6]]]
    }

    /// ρ, px: the radius that normalizes the coordinates, the farthest observed star from the
    /// centre (all the pairs given to the fit).
    pub fn radius(&self) -> f64 {
        self.rho
    }

    /// `[a1, a2, a3, b1, b2]`, px: the radial and tangential displacements at `r = ρ`; those the
    /// order does not fit are 0.
    pub fn coefficients(&self) -> [f64; 5] {
        self.coefficients
    }

    /// Their covariance, px² (the marginal of the joint fit: the attitudes and the focal length
    /// fitted with them); the rows and columns of those not fitted are 0.
    pub fn coefficient_covariance(&self) -> [[f64; 5]; 5] {
        let mut c = [[0.0; 5]; 5];
        for (i, row) in c.iter_mut().enumerate() {
            row.copy_from_slice(&self.covariance[i][..5]);
        }
        c
    }

    /// The domain: the convex hull of the observed positions of the inliers, all pointings
    /// together, counterclockwise in (x, y), px.
    pub fn domain(&self) -> &[Point] {
        &self.domain
    }

    /// The same model in tetra3's form: `k_j = a_j/ρ^(2j+1)`, `p_1 = b1/ρ²`, `p_2 = b2/ρ²`.
    pub fn brown_conrady(&self) -> BrownConrady {
        let r2 = self.rho * self.rho;
        let [a1, a2, a3, b1, b2] = self.coefficients;
        BrownConrady {
            centre: self.centre,
            k1: a1 / (self.rho * r2),
            k2: a2 / (self.rho * r2 * r2),
            k3: a3 / (self.rho * r2 * r2 * r2),
            p1: b1 / r2,
            p2: b2 / r2,
        }
    }
}

impl Calibration {
    /// The distortion.
    pub fn distortion(&self) -> &Distortion {
        &self.distortion
    }

    /// The common focal length, px (pixels per radian at the optical centre).
    pub fn focal(&self) -> f64 {
        self.focal
    }

    /// Its variance, px².
    pub fn focal_variance(&self) -> f64 {
        self.focal_variance
    }

    /// The attitude of each pointing, in the order given.
    pub fn attitudes(&self) -> &[Attitude] {
        &self.attitudes
    }

    /// For each pointing, for each of its pairs in the order given, whether the fit kept it.
    pub fn inliers(&self) -> &[Vec<bool>] {
        &self.inliers
    }

    /// The χ² of the inliers under the model chosen: `Σ rᵀC⁻¹r`, dimensionless. Under the
    /// covariances given, it follows χ² of [`Calibration::degrees_of_freedom`] degrees.
    pub fn chi_square(&self) -> f64 {
        self.chi_square
    }

    /// `2·inliers − parameters`.
    pub fn degrees_of_freedom(&self) -> usize {
        self.degrees_of_freedom
    }

    /// The condition number of the normal equations of the model chosen, scaled to a unit
    /// diagonal (the correlation matrix of the parameters, inverted): the ratio of its largest to
    /// its smallest eigenvalue, dimensionless. A degenerate direction would make it infinite. A
    /// candidate is refused only when it is not invertible in f64 (`≥ 1/ε = 4.5·10¹⁵`); between
    /// that and the 10³–10⁴ of a sky of the tests, judging it is ring 2's.
    pub fn conditioning(&self) -> f64 {
        self.conditioning
    }

    /// Where the fit predicts the star of direction `catalogue` (unit) in the pointing `pointing`:
    /// the observed position (px), the covariance of that prediction from the parameters' alone
    /// (px²: attitude, focal length and coefficients, with their correlations — add the star's
    /// own to compare with an observation), and whether it is outside the domain.
    pub fn project(&self, pointing: usize, catalogue: Direction) -> Result<Mapped, ApplyError> {
        if pointing >= self.attitudes.len() {
            return Err(ApplyError::UnknownPointing { pointing });
        }
        if !catalogue.iter().all(|v| v.is_finite()) {
            return Err(ApplyError::NotFinite);
        }
        let n = norm(&catalogue);
        if (n - 1.0).abs() > UNIT_TOLERANCE {
            return Err(ApplyError::NotUnit { norm: n });
        }
        let act = Active::of(self.distortion.order);
        // The frame alone: `predict` reads no pair (an empty Vec does not allocate).
        let frame = Problem {
            centre: self.origin,
            rho: self.distortion.rho,
            groups: Vec::new(),
        };
        let pr = frame
            .predict(&self.state, pointing, &catalogue, &act)
            .ok_or(ApplyError::BehindCamera)?;
        let g = self.attitudes.len();
        let np = 3 * g + 1 + act.n;
        let global = |k: usize| match k {
            0..=2 => 3 * pointing + k,
            3 => 3 * g,
            _ => 3 * g + 1 + (k - 4),
        };
        let cov = spread(&pr.cols[..4 + act.n], |k, l| {
            self.covariance[global(k) * np + global(l)]
        });
        self.distortion.mapped(pr.pos, cov, pr.pos)
    }
}

/// The condition number of the normal matrix `a` (`n × n`) scaled to a unit diagonal: the ratio of
/// its extreme eigenvalues, infinite when the smallest is not positive.
fn conditioning(a: &[f64], n: usize) -> f64 {
    let mut scaled = vec![0.0; n * n];
    for i in 0..n {
        for j in 0..n {
            scaled[i * n + j] = a[i * n + j] / (a[i * n + i] * a[j * n + j]).sqrt();
        }
    }
    let eig = symmetric_eigenvalues(&scaled, n);
    let (lo, hi) = eig.iter().fold((f64::INFINITY, 0.0_f64), |(lo, hi), &e| {
        (lo.min(e), hi.max(e))
    });
    if lo > 0.0 && hi.is_finite() {
        hi / lo
    } else {
        f64::INFINITY
    }
}

/// The initial rotation of a pointing (catalogue → camera) from its centre `d` (unit) and its
/// roll (rad). East `e = ẑ × d / |ẑ × d|`, north `n = d × e`; at roll 0 the camera's x is −e (the
/// sky's west is to the right of an image with the north up) and its y is −n (the south down);
/// the roll turns them by ρ about the line of sight: `x = cos ρ·x₀ + sin ρ·y₀`,
/// `y = −sin ρ·x₀ + cos ρ·y₀`. Within 10⁻⁹ rad of a pole (`|ẑ × d| < 10⁻⁹`), x̂ stands for ẑ.
pub fn initial_rotation(d: &Direction, roll: f64) -> Rotation {
    let mut e = cross(&[0.0, 0.0, 1.0], d);
    if norm(&e) < 1e-9 {
        e = cross(&[1.0, 0.0, 0.0], d);
    }
    let ne = norm(&e);
    let e = [e[0] / ne, e[1] / ne, e[2] / ne];
    let n = cross(d, &e);
    let x0 = [-e[0], -e[1], -e[2]];
    let y0 = [-n[0], -n[1], -n[2]];
    let (s, c) = roll.sin_cos();
    let x = [
        c * x0[0] + s * y0[0],
        c * x0[1] + s * y0[1],
        c * x0[2] + s * y0[2],
    ];
    let y = [
        -s * x0[0] + c * y0[0],
        -s * x0[1] + c * y0[1],
        -s * x0[2] + c * y0[2],
    ];
    [x, y, *d]
}

/// Fits the distortion of an optic on its sensor.
///
/// - `optical_centre`, px: the centre of the distortion and of the projection (the sensor's
///   centre, unless the caller knows better), where it stays unless the criterion frees it: the
///   README, « The degeneracy, lifted »;
/// - `focal`, px: the initial focal length, common to every pointing (one solution's scale);
/// - `pointings`: the pairs, grouped by pointing, each group with its initial attitude.
///
/// The steps (the README says why each):
/// 1. the checks of every input;
/// 2. ρ, the farthest observed position from the centre;
/// 3. the robust fit of the richest model of a nested chain admissible for the number of pairs
///    (ten per parameter), from the initial values: reweighting under a Cauchy loss, then the
///    gate `d² ≤ −2·ln(10⁻⁴)·scale²`, refitted until the inliers are stable;
/// 4. every admissible candidate (ten inliers per parameter, normal equations invertible in
///    f64) fitted on those inliers, and the one of least `BIC = χ² + parameters·ln(2·inliers)`
///    kept (the fewer coefficients on a tie);
/// 5. its covariance, its conditioning, its domain.
pub fn calibrate(
    optical_centre: Point,
    focal: f64,
    pointings: &[Pointing<'_>],
) -> Result<Calibration, Error> {
    if !(optical_centre[0].is_finite() && optical_centre[1].is_finite()) {
        return Err(Error::NotFinite(Input::OpticalCentre));
    }
    if !focal.is_finite() {
        return Err(Error::NotFinite(Input::Focal));
    }
    if focal <= 0.0 {
        return Err(Error::FocalNotPositive);
    }
    if pointings.is_empty() {
        return Err(Error::NoPointing);
    }
    let unit = |v: &Direction, input: Input| -> Result<(), Error> {
        if !v.iter().all(|x| x.is_finite()) {
            return Err(Error::NotFinite(input));
        }
        let n = norm(v);
        if (n - 1.0).abs() > UNIT_TOLERANCE {
            return Err(Error::NotUnit { input, norm: n });
        }
        Ok(())
    };
    let mut groups = Vec::with_capacity(pointings.len());
    let mut rot: Vec<Mat3> = Vec::with_capacity(pointings.len());
    for (g, p) in pointings.iter().enumerate() {
        unit(&p.centre, Input::Centre { pointing: g })?;
        if !p.roll.is_finite() {
            return Err(Error::NotFinite(Input::Roll { pointing: g }));
        }
        if p.pairs.len() < 2 {
            return Err(Error::PointingTooFewPairs {
                pointing: g,
                pairs: p.pairs.len(),
            });
        }
        let r0 = initial_rotation(&p.centre, p.roll);
        let mut group = Vec::with_capacity(p.pairs.len());
        for (i, pair) in p.pairs.iter().enumerate() {
            if !(pair.observed[0].is_finite() && pair.observed[1].is_finite()) {
                return Err(Error::NotFinite(Input::Observed {
                    pointing: g,
                    pair: i,
                }));
            }
            let l = cov_factor(&pair.covariance).map_err(|f| match f {
                CovFault::Infinite => Error::NotFinite(Input::Covariance {
                    pointing: g,
                    pair: i,
                }),
                CovFault::Asymmetric => Error::CovarianceNotSymmetric {
                    pointing: g,
                    pair: i,
                },
                CovFault::Indefinite => Error::CovarianceNotPositiveDefinite {
                    pointing: g,
                    pair: i,
                },
            })?;
            unit(
                &pair.catalogue,
                Input::Catalogue {
                    pointing: g,
                    pair: i,
                },
            )?;
            if mat_vec(&r0, &pair.catalogue)[2] <= 0.0 {
                return Err(Error::BehindCamera {
                    pointing: g,
                    pair: i,
                });
            }
            group.push(PairData {
                o: pair.observed,
                l,
                v: pair.catalogue,
            });
        }
        groups.push(group);
        rot.push(r0);
    }
    let n: usize = groups.iter().map(Vec::len).sum();
    let base = 3 * pointings.len() + 1;
    if n < base {
        return Err(Error::TooFewPairs {
            pairs: n,
            parameters: base,
        });
    }
    let rho = groups
        .iter()
        .flatten()
        .map(|p| (p.o[0] - optical_centre[0]).hypot(p.o[1] - optical_centre[1]))
        .fold(0.0, f64::max);
    if !(rho > 0.0 && rho.is_finite()) {
        return Err(Error::Singular);
    }
    let problem = Problem {
        centre: optical_centre,
        rho,
        groups,
    };

    // 3. The robust fit of the richest admissible model.
    let admissible = |o: &Order, stars: usize| STARS_PER_PARAMETER * o.parameters() <= stars;
    let richest = REJECTION
        .iter()
        .copied()
        .rfind(|o| admissible(o, n))
        .unwrap_or(REJECTION[0]);
    let mut robust_state = State {
        rot,
        f: focal,
        coef: [0.0; 7],
    };
    let flat = fit::robust(&problem, &mut robust_state, &Active::of(richest));
    let mut inliers = Vec::with_capacity(problem.pointings());
    let mut k = 0;
    for (g, group) in problem.groups.iter().enumerate() {
        let kept: Vec<bool> = flat[k..k + group.len()].to_vec();
        k += group.len();
        let count = kept.iter().filter(|&&x| x).count();
        if count < 2 {
            return Err(Error::PointingTooFewInliers {
                pointing: g,
                inliers: count,
            });
        }
        inliers.push(kept);
    }
    let n_in = flat.iter().filter(|&&x| x).count();
    if n_in < base {
        return Err(Error::TooFewInliers {
            inliers: n_in,
            parameters: base,
        });
    }
    let w: Vec<f64> = flat.iter().map(|&x| if x { 1.0 } else { 0.0 }).collect();

    // 4. The criterion.
    let observations = 2 * n_in;
    let ln_n = (observations as f64).ln();
    let mut best: Option<(f64, Order, State, f64, Vec<f64>, f64)> = None;
    for order in CANDIDATES.iter().copied().filter(|o| admissible(o, n_in)) {
        let act = Active::of(order);
        let np = problem.parameters(&act);
        if np >= observations {
            continue;
        }
        let mut st = robust_state.clone();
        let keep = act.list();
        for (c, v) in st.coef.iter_mut().enumerate() {
            if !keep.contains(&c) {
                *v = 0.0;
            }
        }
        let chi = problem.lm(&mut st, &act, &w);
        let mut a = vec![0.0; np * np];
        let mut b = vec![0.0; np];
        if problem.normal(&st, &act, &w, &mut a, &mut b).is_none() {
            continue;
        }
        // Not invertible, in f64: refused as a candidate.
        let mut l = a.clone();
        let conditioning = conditioning(&a, np);
        if !cholesky(&mut l, np) || conditioning * f64::EPSILON >= 1.0 {
            continue;
        }
        let bic = chi + np as f64 * ln_n;
        if best.as_ref().is_none_or(|(b, ..)| bic < *b) {
            best = Some((bic, order, st, chi, l, conditioning));
        }
    }
    let Some((_, order, st, chi, l, conditioning)) = best else {
        return Err(Error::Singular);
    };

    // 5. The covariance, the domain.
    let act = Active::of(order);
    let np = problem.parameters(&act);
    let cov = cholesky_inverse(&l, np);

    let g = problem.pointings();
    let attitudes = (0..g)
        .map(|p| {
            let mut c = [[0.0; 3]; 3];
            for (i, row) in c.iter_mut().enumerate() {
                for (j, cij) in row.iter_mut().enumerate() {
                    *cij = cov[(3 * p + i) * np + 3 * p + j];
                }
            }
            Attitude {
                rotation: st.rot[p],
                covariance: c,
            }
        })
        .collect();
    let mut coef_cov = [[0.0; 7]; 7];
    let keep = act.list();
    for (i, &ci) in keep.iter().enumerate() {
        for (j, &cj) in keep.iter().enumerate() {
            coef_cov[ci][cj] = cov[(3 * g + 1 + i) * np + 3 * g + 1 + j];
        }
    }
    let kept: Vec<Point> = problem
        .groups
        .iter()
        .flatten()
        .zip(&flat)
        .filter(|(_, k)| **k)
        .map(|(p, _)| p.o)
        .collect();
    let distortion = Distortion {
        centre: [
            optical_centre[0] + st.coef[5],
            optical_centre[1] + st.coef[6],
        ],
        rho,
        coefficients: [st.coef[0], st.coef[1], st.coef[2], st.coef[3], st.coef[4]],
        order,
        covariance: coef_cov,
        domain: model::convex_hull(&kept),
    };
    Ok(Calibration {
        distortion,
        attitudes,
        focal: st.f,
        focal_variance: cov[(3 * g) * np + 3 * g],
        inliers,
        chi_square: chi,
        degrees_of_freedom: observations - np,
        conditioning,
        origin: optical_centre,
        state: st,
        covariance: cov,
    })
}
