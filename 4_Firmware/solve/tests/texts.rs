// SOURCE: cyclops — 4_Firmware/solve/tests/texts.rs
// AUTHOR: engineer
// DATE: 2026-10-21
// STATUS: active

//! The words and texts the binary's line and its errors carry, frozen at their value, copied
//! literally (#321): a failure's kind (`result=`, the word the corpus compares with the known
//! failures of `corpus.txt`), the text of every failure (`reason="…"`), of an image refused, of a
//! condition of validity failed, of a database refused at loading, and the separator `; ` between
//! the reasons of a rejected solution. The rule is the messages' table of reasons [A 2026-10-18]:
//! a text that changes does so on purpose, and its test with it.

use std::io;
use std::path::PathBuf;
use std::time::Duration;

use cyclops_solve::image::ImageError;
use cyclops_solve::outcome::{Failure, Quality, Solution, Stage};
use cyclops_solve::solver::LoadError;
use cyclops_solve::validity::Rejection;
use cyclops_stardb::record::{Mismatch, RecordError};

fn solution() -> Solution {
    Solution {
        ra_deg: 83.8,
        dec_deg: -1.2,
        roll_deg: 0.0,
        field_deg: 24.0123,
        mirrored: false,
        matched_stars: 7,
        quality: Quality {
            false_match_probability: 2e-5,
            rmse_arcsec: 6.0,
            p90_arcsec: 9.0,
            max_arcsec: 15.0,
            pointing_sigma_arcsec: 1.0,
        },
    }
}

fn rejected(reasons: Vec<Rejection>) -> Failure {
    Failure::Rejected {
        solution: solution(),
        reasons,
    }
}

const THRESHOLD: Rejection = Rejection::SolverThreshold {
    probability: 2e-5,
    threshold: 1e-5,
};
const MATCHES: Rejection = Rejection::TooFewMatches {
    matched: 7,
    minimum: 10,
};
const GATE: Rejection = Rejection::FieldGate {
    solved_deg: 24.0123,
    expected_deg: 22.0,
    tolerance: 0.05,
};

/// Every failure, with its kind and its text.
fn failures() -> Vec<(Failure, &'static str, &'static str)> {
    vec![
        (
            Failure::Image(ImageError::Empty {
                width: 0,
                height: 5,
            }),
            "image",
            "not readable as an image: empty image (0×5)",
        ),
        (
            Failure::FieldOutsideDatabase {
                expected_deg: 19.5,
                min_deg: 20.0,
                max_deg: 24.0,
            },
            "field-outside-database",
            "expected field 19.5° is outside the database band 20.000°–24.000°",
        ),
        (
            Failure::Extraction("no pixel".into()),
            "extraction",
            "extraction refused the image: no pixel",
        ),
        (
            Failure::Timeout {
                stage: Stage::Extraction,
                elapsed: Duration::from_micros(5_000_250),
                budget: Duration::from_millis(5000),
            },
            "timeout",
            "time bound reached during extraction: 5000.2 ms of 5000 ms",
        ),
        (
            Failure::Timeout {
                stage: Stage::Solve,
                elapsed: Duration::from_micros(1_234_567),
                budget: Duration::from_millis(1200),
            },
            "timeout",
            "time bound reached during solve: 1234.6 ms of 1200 ms",
        ),
        (
            Failure::TooFewStars { extracted: 3 },
            "too-few-stars",
            "too few stars to solve (3 extracted)",
        ),
        (Failure::NoMatch, "no-match", "no match"),
        (
            Failure::SolverConfig("fov is zero".into()),
            "solver-config",
            "solver configuration refused: fov is zero",
        ),
        (
            rejected(vec![GATE]),
            "rejected",
            "solution rejected: field 24.012° outside the gate 22° ± 5%",
        ),
    ]
}

#[test]
fn each_failure_has_its_kind_and_its_text() {
    for (failure, kind, text) in failures() {
        assert_eq!(failure.kind(), kind, "{failure:?}");
        assert_eq!(failure.to_string(), text, "{failure:?}");
    }
}

#[test]
fn the_kinds_are_one_word_each_and_distinct() {
    // One word each, for a `key=value` line split at its spaces; distinct, but the two stages of
    // a timeout, one kind.
    let kinds: Vec<&str> = failures()
        .iter()
        .map(|(failure, ..)| failure.kind())
        .collect();
    assert!(
        kinds
            .iter()
            .all(|kind| !kind.is_empty() && !kind.contains(' '))
    );
    let distinct: std::collections::BTreeSet<&str> = kinds.iter().copied().collect();
    assert_eq!(distinct.len(), 8, "{kinds:?}");
}

#[test]
fn the_reasons_of_a_rejection_are_separated_by_a_semicolon() {
    // `; ` between two reasons, none before the first nor after the last.
    assert_eq!(rejected(Vec::new()).to_string(), "solution rejected: ");
    assert_eq!(
        rejected(vec![THRESHOLD, MATCHES]).to_string(),
        "solution rejected: false-match probability 2e-5 is not under the threshold 1e-5; \
         7 matched stars, 10 needed"
    );
    assert_eq!(
        rejected(vec![THRESHOLD, MATCHES, GATE]).to_string(),
        "solution rejected: false-match probability 2e-5 is not under the threshold 1e-5; \
         7 matched stars, 10 needed; field 24.012° outside the gate 22° ± 5%"
    );
}

#[test]
fn each_condition_failed_has_its_text() {
    assert_eq!(
        THRESHOLD.to_string(),
        "false-match probability 2e-5 is not under the threshold 1e-5"
    );
    assert_eq!(MATCHES.to_string(), "7 matched stars, 10 needed");
    assert_eq!(GATE.to_string(), "field 24.012° outside the gate 22° ± 5%");
    assert_eq!(
        Rejection::SolverThreshold {
            probability: f64::NAN,
            threshold: 1e-5
        }
        .to_string(),
        "false-match probability NaN is not under the threshold 1e-5"
    );
}

#[test]
fn each_image_refused_has_its_text() {
    let cases = [
        (
            ImageError::Empty {
                width: 0,
                height: 5,
            },
            "empty image (0×5)",
        ),
        (
            ImageError::TooLarge {
                width: 4057,
                height: 3040,
            },
            "4057×3040 is more than 12330240 pixels",
        ),
        (
            ImageError::Length {
                expected: 4,
                actual: 3,
            },
            "3 pixel values for an image of 4",
        ),
        (
            ImageError::NotFinite { index: 2 },
            "pixel 2 is not a finite number",
        ),
        (
            ImageError::PixelFormat("RGB888".into()),
            "pixel format `RGB888` is not read (expected one of SRGGB12_CSI2P, SGRBG12_CSI2P, \
             SGBRG12_CSI2P, SBGGR12_CSI2P, SRGGB10_CSI2P, SGRBG10_CSI2P, SGBRG10_CSI2P, \
             SBGGR10_CSI2P, R10_CSI2P, R12_CSI2P)",
        ),
        (
            ImageError::Stride {
                stride: 5,
                needed: 6,
            },
            "a line needs 6 bytes, the stride is 5",
        ),
        (
            ImageError::Data {
                data_bytes: 13,
                needed: 14,
            },
            "13 bytes of data, the lines need 14",
        ),
    ];
    for (error, text) in cases {
        assert_eq!(error.to_string(), text, "{error:?}");
    }
}

#[test]
fn each_database_refused_has_its_text() {
    // The path, then what is wrong; what the record's reader or its check says is stardb's text,
    // not frozen here.
    let record = PathBuf::from("/bases/test.record");
    let database = PathBuf::from("/bases/test.t3db");
    assert_eq!(
        LoadError::Io {
            path: database.clone(),
            error: io::Error::other("gone"),
        }
        .to_string(),
        "/bases/test.t3db: gone"
    );
    let error = RecordError::NoFinalNewline;
    let expected = format!("/bases/test.record: {error}");
    assert_eq!(
        LoadError::Record {
            path: record,
            error,
        }
        .to_string(),
        expected
    );
    let mismatch = Mismatch::Size {
        recorded: 10,
        found: 9,
    };
    let expected = format!("/bases/test.t3db: {mismatch}");
    assert_eq!(
        LoadError::Database {
            path: database,
            mismatch,
        }
        .to_string(),
        expected
    );
    assert_eq!(
        LoadError::Params("the time budget is zero".into()).to_string(),
        "parameters refused: the time budget is zero"
    );
    assert_eq!(
        LoadError::ThreadPool("no thread".into()).to_string(),
        "thread pool: no thread"
    );
}
