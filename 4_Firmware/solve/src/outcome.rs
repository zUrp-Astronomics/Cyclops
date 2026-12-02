// SOURCE: cyclops — 4_Firmware/solve/src/outcome.rs
// AUTHOR: engineer
// DATE: 2026-10-11
// STATUS: active

//! What the processing of one image returns: a valid solution or a typed failure, and in both
//! cases the extraction and solve times and the sensor timestamp of the image.

use std::fmt;
use std::time::Duration;

use crate::image::ImageError;
use crate::validity::Rejection;

/// Where the camera points, in ICRS (J2000) coordinates, as the solver found it.
#[derive(Debug, Clone, PartialEq)]
pub struct Solution {
    /// Right ascension of the image centre, degrees in [0, 360).
    pub ra_deg: f64,
    /// Declination of the image centre, degrees.
    pub dec_deg: f64,
    /// Orientation: the position angle of the image's up direction (towards the first line),
    /// at the image centre, from celestial North through East, degrees in [0, 360).
    pub roll_deg: f64,
    /// Horizontal field of view, degrees.
    pub field_deg: f64,
    /// The image is mirrored: the solver had to flip its x axis to find a rotation.
    pub mirrored: bool,
    /// Stars matched between the image and the catalogue.
    pub matched_stars: u32,
    pub quality: Quality,
}

/// The quality indicators of a solution, as the solver computed them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Quality {
    /// Bound on the probability that the match is a false one (lower is better): what the
    /// solver tests against its threshold.
    pub false_match_probability: f64,
    /// RMS angular residual of the matched stars, arcseconds.
    pub rmse_arcsec: f64,
    /// 90th percentile of the residuals, arcseconds.
    pub p90_arcsec: f64,
    /// Largest residual, arcseconds.
    pub max_arcsec: f64,
    /// 1σ uncertainty of the pointing (the image centre), arcseconds; infinite when the fit does
    /// not constrain it.
    pub pointing_sigma_arcsec: f64,
}

/// The stage of the processing a time bound stopped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    /// The raw frame's conversion and the star extraction.
    Extraction,
    /// The solver.
    Solve,
}

/// Why an image gives no valid solution.
#[derive(Debug, Clone, PartialEq)]
pub enum Failure {
    /// The frame or file cannot be made into an image.
    Image(ImageError),
    /// The expected field is outside the band of the database: the database was made for
    /// another lens, and nothing it would return could be trusted.
    FieldOutsideDatabase {
        expected_deg: f64,
        min_deg: f64,
        max_deg: f64,
    },
    /// The extraction refused the image.
    Extraction(String),
    /// The time bound of the processing was reached.
    Timeout {
        stage: Stage,
        elapsed: Duration,
        budget: Duration,
    },
    /// Fewer stars than a pattern and its verification need.
    TooFewStars { extracted: usize },
    /// The solver searched every pattern and accepted none.
    NoMatch,
    /// The solver refused its configuration.
    SolverConfig(String),
    /// The solver returned a solution that fails validity: the solution, and every condition it
    /// fails.
    Rejected {
        solution: Solution,
        reasons: Vec<Rejection>,
    },
}

impl Failure {
    /// A short name for the failure, one word, for a line of report.
    pub fn kind(&self) -> &'static str {
        match self {
            Failure::Image(_) => "image",
            Failure::FieldOutsideDatabase { .. } => "field-outside-database",
            Failure::Extraction(_) => "extraction",
            Failure::Timeout { .. } => "timeout",
            Failure::TooFewStars { .. } => "too-few-stars",
            Failure::NoMatch => "no-match",
            Failure::SolverConfig(_) => "solver-config",
            Failure::Rejected { .. } => "rejected",
        }
    }
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Failure::Image(error) => write!(f, "not readable as an image: {error}"),
            Failure::FieldOutsideDatabase {
                expected_deg,
                min_deg,
                max_deg,
            } => write!(
                f,
                "expected field {expected_deg}° is outside the database band {min_deg:.3}°–{max_deg:.3}°"
            ),
            Failure::Extraction(reason) => write!(f, "extraction refused the image: {reason}"),
            Failure::Timeout {
                stage,
                elapsed,
                budget,
            } => write!(
                f,
                "time bound reached during {}: {:.1} ms of {} ms",
                match stage {
                    Stage::Extraction => "extraction",
                    Stage::Solve => "solve",
                },
                elapsed.as_secs_f64() * 1000.0,
                budget.as_millis()
            ),
            Failure::TooFewStars { extracted } => {
                write!(f, "too few stars to solve ({extracted} extracted)")
            }
            Failure::NoMatch => write!(f, "no match"),
            Failure::SolverConfig(reason) => write!(f, "solver configuration refused: {reason}"),
            Failure::Rejected { reasons, .. } => {
                write!(f, "solution rejected: ")?;
                for (i, reason) in reasons.iter().enumerate() {
                    if i > 0 {
                        write!(f, "; ")?;
                    }
                    write!(f, "{reason}")?;
                }
                Ok(())
            }
        }
    }
}

/// The processing of one image.
#[derive(Debug, Clone, PartialEq)]
pub struct Outcome {
    /// The sensor timestamp of the image, when it has one: what dates the solution.
    pub sensor_timestamp_ns: Option<u64>,
    /// Time spent from the frame to the star list: conversion of a raw frame and extraction.
    pub extraction: Duration,
    /// Time spent in the solver; `None` when the solver did not run.
    pub solve: Option<Duration>,
    /// Stars extracted from the image.
    pub stars_extracted: usize,
    /// A valid solution, or why there is none.
    pub result: Result<Solution, Failure>,
}
