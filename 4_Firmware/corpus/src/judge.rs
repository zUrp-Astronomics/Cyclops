// SOURCE: cyclops — 4_Firmware/corpus/src/judge.rs
// AUTHOR: engineer
// DATE: 2026-10-12
// STATUS: active

//! When a solution of `cyclops-solve` is right: within the written tolerance of the reference
//! solution (`reference.rs`), on its centre, its roll, its field and its parity.
//!
//! **The tolerances** (their reasons in `4_Firmware/corpus/README.md`, "When a solution is
//! right"):
//! - **centre**: [`CENTRE_PIXELS`] pixels of the image, plus the reference's own precision, the
//!   RMS of its residuals over the stars it matched, added whole;
//! - **roll**: [`ROLL_TOLERANCE_DEG`];
//! - **field**: [`FIELD_TOLERANCE`], relative;
//! - **parity**: the solution is mirrored exactly when the reference is.
//!
//! They tell a right solution from a false one, which lands degrees away, at another scale or
//! another orientation. They are not the measure of the solver's precision: that is the
//! measurement campaign's.

use std::fmt;

use cyclops_solve::outcome::{Failure, Solution};

use crate::reference::Reference;

/// The allowance on the centre, in pixels of the image, before the reference's own precision is
/// added: two independent fits of the same stars agree to a fraction of a pixel; the rest covers
/// the difference of their distortion models at the centre.
pub const CENTRE_PIXELS: f64 = 2.0;

/// The allowance on the roll, degrees: at the corner of a 1024 × 768 image, 5.6 pixels.
pub const ROLL_TOLERANCE_DEG: f64 = 0.5;

/// The allowance on the horizontal field, relative: 5 pixels at the edges of a 1024-pixel image.
/// tetra3 takes the field from the pattern it matched, which a lens's distortion shifts; the
/// reference measures it edge to edge.
pub const FIELD_TOLERANCE: f64 = 0.01;

/// Angular distance between two directions, degrees (haversine: exact at small angles).
pub fn separation_deg(ra1: f64, dec1: f64, ra2: f64, dec2: f64) -> f64 {
    let (ra1, dec1, ra2, dec2) = (
        ra1.to_radians(),
        dec1.to_radians(),
        ra2.to_radians(),
        dec2.to_radians(),
    );
    let a = ((dec2 - dec1) / 2.0).sin().powi(2)
        + dec1.cos() * dec2.cos() * ((ra2 - ra1) / 2.0).sin().powi(2);
    (2.0 * a.sqrt().min(1.0).asin()).to_degrees()
}

/// Difference of two angles, degrees in [0, 180].
pub fn angle_difference_deg(a: f64, b: f64) -> f64 {
    let d = (a - b).rem_euclid(360.0);
    d.min(360.0 - d)
}

/// The tolerances for one image.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tolerance {
    pub centre_deg: f64,
    pub roll_deg: f64,
    /// Relative.
    pub field: f64,
}

impl Tolerance {
    pub fn for_reference(reference: &Reference) -> Tolerance {
        let pixel_deg = reference.field_deg / f64::from(reference.width);
        Tolerance {
            centre_deg: CENTRE_PIXELS * pixel_deg + reference.residual_rms_arcsec / 3600.0,
            roll_deg: ROLL_TOLERANCE_DEG,
            field: FIELD_TOLERANCE,
        }
    }
}

/// How far a solution is from the reference.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Offsets {
    pub centre_deg: f64,
    pub roll_deg: f64,
    /// Relative: |solution − reference| / reference.
    pub field: f64,
    pub mirrored: bool,
}

impl Offsets {
    pub fn of(solution: &Solution, reference: &Reference) -> Offsets {
        Offsets {
            centre_deg: separation_deg(
                solution.ra_deg,
                solution.dec_deg,
                reference.ra_deg,
                reference.dec_deg,
            ),
            roll_deg: angle_difference_deg(solution.roll_deg, reference.roll_deg),
            field: (solution.field_deg - reference.field_deg).abs() / reference.field_deg,
            mirrored: solution.mirrored,
        }
    }
}

/// What a solution gets wrong.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Miss {
    Centre,
    Roll,
    Field,
    Parity,
}

impl fmt::Display for Miss {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Miss::Centre => "centre",
            Miss::Roll => "roll",
            Miss::Field => "field",
            Miss::Parity => "parity",
        })
    }
}

/// The verdict on one image.
#[derive(Debug, Clone, PartialEq)]
pub enum Verdict {
    /// A valid solution, within every tolerance.
    Right(Offsets),
    /// A valid solution outside a tolerance: a false solution accepted.
    False(Offsets, Vec<Miss>),
    /// No valid solution where the reference has one. A solution the validity conditions
    /// turned down is reported with its offsets, for the record.
    Missing(Option<Offsets>),
}

impl Verdict {
    pub fn word(&self) -> &'static str {
        match self {
            Verdict::Right(_) => "right",
            Verdict::False(..) => "FALSE",
            Verdict::Missing(_) => "MISSING",
        }
    }

    pub fn offsets(&self) -> Option<&Offsets> {
        match self {
            Verdict::Right(offsets) | Verdict::False(offsets, _) => Some(offsets),
            Verdict::Missing(offsets) => offsets.as_ref(),
        }
    }
}

/// What a set of offsets misses, under a tolerance.
pub fn misses(offsets: &Offsets, tolerance: &Tolerance, reference: &Reference) -> Vec<Miss> {
    let mut misses = Vec::new();
    if offsets.centre_deg > tolerance.centre_deg {
        misses.push(Miss::Centre);
    }
    if offsets.roll_deg > tolerance.roll_deg {
        misses.push(Miss::Roll);
    }
    if offsets.field > tolerance.field {
        misses.push(Miss::Field);
    }
    if offsets.mirrored != reference.mirrored {
        misses.push(Miss::Parity);
    }
    misses
}

/// The verdict on what `cyclops-solve` returned for an image the reference solved.
pub fn judge(result: &Result<Solution, Failure>, reference: &Reference) -> Verdict {
    let tolerance = Tolerance::for_reference(reference);
    match result {
        Ok(solution) => {
            let offsets = Offsets::of(solution, reference);
            let misses = misses(&offsets, &tolerance, reference);
            if misses.is_empty() {
                Verdict::Right(offsets)
            } else {
                Verdict::False(offsets, misses)
            }
        }
        Err(Failure::Rejected { solution, .. }) => {
            Verdict::Missing(Some(Offsets::of(solution, reference)))
        }
        Err(_) => Verdict::Missing(None),
    }
}
