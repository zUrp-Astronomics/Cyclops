// SOURCE: cyclops — 4_Firmware/corpus/src/check.rs
// AUTHOR: engineer
// DATE: 2026-10-12 (revised 2026-10-19, #268: the corpus decodes its JPEGs)
// STATUS: active

//! The run of the corpus: every image of the manifest, its fingerprint checked, solved by
//! `cyclops-solve` at its default parameters but the time bound, which it runs without
//! ([`params`]), with the database of its band (centred on its expected field), and judged
//! against its reference; then the report, and what the job asserts ([`assess`]): **no false
//! solution**, and **at least the floor** of images solved right. The time of each image is in
//! the report, as information: no verdict depends on it, nor on the machine's speed.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::fs;
use std::path::Path;
use std::time::{Duration, Instant};

use cyclops_solve::outcome::Outcome;
use cyclops_solve::solver::{NO_TIME_BOUND, Params, Solver};
use cyclops_stardb::DATABASE_EXTENSION;
use cyclops_stardb::catalog::sha256_hex;

use crate::jpeg;
use crate::judge::{Tolerance, Verdict, judge};
use crate::manifest::{Band, Entry, Floor, Known, Manifest};
use crate::reference::Reference;

/// What became of one image.
pub struct Row {
    pub entry: Entry,
    /// The band its database was generated for.
    pub band: Band,
    /// Its known failure, if the manifest lists it as one.
    pub known: Option<Known>,
    /// The reference, or why there is none.
    pub reference: Result<Reference, String>,
    /// What `cyclops-solve` returned, or why it could not run (an image not the pinned one or
    /// not decoded, a database that does not load).
    pub outcome: Result<Outcome, String>,
}

/// The status of an image in the report.
#[derive(Debug, Clone, PartialEq)]
pub enum Status {
    Judged(Verdict),
    /// The reference did not solve the image: it cannot be judged.
    NoReference,
    /// The image or its database could not be used.
    Error,
}

impl Row {
    pub fn status(&self) -> Status {
        match (&self.outcome, &self.reference) {
            (Err(_), _) => Status::Error,
            (Ok(_), Err(_)) => Status::NoReference,
            (Ok(outcome), Ok(reference)) => Status::Judged(judge(&outcome.result, reference)),
        }
    }
}

/// The parameters the corpus solves at: `cyclops-solve`'s defaults, every one, but the time
/// bound: none ([`NO_TIME_BOUND`]). Under the product's 5 s, an image whose search a loaded CI
/// machine slows past it would count as not right, and the count of images right could fall under
/// the floor on a code that is right: the corpus judges the solutions, not the machine's speed.
/// The other defaults are the product's, not tuned to pass the corpus.
pub fn params() -> Params {
    Params {
        time_budget: NO_TIME_BOUND,
        ..Params::default()
    }
}

/// Runs the whole corpus.
pub fn run(manifest: &Manifest, images: &Path, databases: &Path, references: &Path) -> Vec<Row> {
    let mut solvers: HashMap<String, Result<Solver, String>> = HashMap::new();
    manifest
        .images
        .iter()
        .map(|entry| {
            let stem = Path::new(&entry.file)
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or(&entry.file);
            let reference = Reference::read(references, stem);
            let band = manifest.band(entry);
            let solver = solvers.entry(band.name.clone()).or_insert_with(|| {
                let path = databases.join(format!("{}.{DATABASE_EXTENSION}", band.name));
                Solver::load(&path, params()).map_err(|e| e.to_string())
            });
            let outcome = match (solver, read_pinned(images, entry)) {
                (Ok(solver), Ok(bytes)) => solve_jpeg(solver, &bytes, entry.field_deg),
                (Err(error), _) => Err(error.clone()),
                (_, Err(error)) => Err(error),
            };
            Row {
                entry: entry.clone(),
                band,
                known: manifest.known(&entry.file).cloned(),
                reference,
                outcome,
            }
        })
        .collect()
}

/// A JPEG's bytes decoded ([`jpeg::luminance`]) and solved. The decoding counts in the
/// extraction time, as the conversion of a raw frame does in `cyclops-solve`.
fn solve_jpeg(solver: &mut Solver, bytes: &[u8], field_deg: f64) -> Result<Outcome, String> {
    let start = Instant::now();
    let image = jpeg::luminance(bytes).map_err(|error| error.to_string())?;
    let decoding = start.elapsed();
    let mut outcome = solver.process(&image, field_deg);
    outcome.extraction += decoding;
    Ok(outcome)
}

/// The bytes of an image, if they are the pinned ones.
fn read_pinned(images: &Path, entry: &Entry) -> Result<Vec<u8>, String> {
    let path = images.join(&entry.file);
    let bytes = fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let found = sha256_hex(&bytes);
    if found != entry.sha256 {
        return Err(format!(
            "{}: SHA-256 {found}, the manifest pins {}",
            path.display(),
            entry.sha256
        ));
    }
    Ok(bytes)
}

/// The counts of a run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Tally {
    pub images: usize,
    pub right: usize,
    pub false_: usize,
    pub missing: usize,
    /// No reference, or an error: not judged.
    pub unjudged: usize,
}

impl Tally {
    pub fn of<'a>(statuses: impl IntoIterator<Item = &'a Status>) -> Tally {
        let mut tally = Tally::default();
        for status in statuses {
            tally.images += 1;
            match status {
                Status::Judged(Verdict::Right(_)) => tally.right += 1,
                Status::Judged(Verdict::False(..)) => tally.false_ += 1,
                Status::Judged(Verdict::Missing(_)) => tally.missing += 1,
                Status::NoReference | Status::Error => tally.unjudged += 1,
            }
        }
        tally
    }
}

/// What the job asserts, and why it fails: empty when it passes. A false solution fails it
/// whatever the count; fewer images right than the floor fails it; so does a manifest whose floor
/// is not written yet (that run is the measurement). An image that is not right and not known
/// does not fail it on its own: the floor counts it.
pub fn assess(tally: &Tally, floor: Option<&Floor>) -> Vec<String> {
    let mut failures = Vec::new();
    if tally.false_ > 0 {
        failures.push(format!(
            "{} false solution(s): one is enough to fail the job",
            tally.false_
        ));
    }
    match floor {
        None => failures.push(
            "no floor in corpus.txt: this run is its measurement (corpus/README.md, Results)"
                .into(),
        ),
        Some(floor) if tally.right < floor.right => failures.push(format!(
            "{} image(s) right, under the floor of {} measured on {} at {}",
            tally.right, floor.right, floor.date, floor.commit
        )),
        Some(_) => {}
    }
    failures
}

/// The known failures and what became of them, then the images neither right nor known.
pub fn known_report(rows: &[Row]) -> String {
    let mut text = String::new();
    let known: Vec<&Row> = rows.iter().filter(|row| row.known.is_some()).collect();
    let _ = writeln!(text, "known failures (corpus.txt): {}", known.len());
    for row in known {
        let known = row.known.as_ref().expect("filtered");
        let now = match row.status() {
            Status::Judged(Verdict::Right(_)) => "now right: good news".to_string(),
            status => format!("still {}", status_word(&status)),
        };
        let _ = writeln!(
            text,
            "  {} was {} ({}): {now}",
            row.entry.file, known.output, known.reason
        );
    }
    let new: Vec<&Row> = rows
        .iter()
        .filter(|row| {
            row.known.is_none() && !matches!(row.status(), Status::Judged(Verdict::Right(_)))
        })
        .collect();
    let _ = writeln!(text, "not right and not known: {}", new.len());
    for row in new {
        let _ = writeln!(text, "  {} {}", row.entry.file, status_word(&row.status()));
    }
    text
}

fn status_word(status: &Status) -> &'static str {
    match status {
        Status::Judged(verdict) => verdict.word(),
        Status::NoReference => "NO-REFERENCE",
        Status::Error => "ERROR",
    }
}

fn millis(duration: Duration) -> String {
    format!("{:.1}", duration.as_secs_f64() * 1000.0)
}

/// One line per image, `key=value` fields separated by spaces: everything known about it.
pub fn detail_line(row: &Row) -> String {
    let entry = &row.entry;
    let status = row.status();
    let word = status_word(&status);
    let mut line = format!(
        "image={} band={} band_deg={}..{} fov_expected_deg={} verdict={word} known={}",
        entry.file,
        row.band.name,
        row.band.min_deg,
        row.band.max_deg,
        entry.field_deg,
        row.known.is_some(),
    );
    match &row.outcome {
        Err(error) => {
            let _ = write!(line, " error=\"{error}\"");
        }
        Ok(outcome) => {
            let _ = write!(
                line,
                " stars={} extraction_ms={} solve_ms={}",
                outcome.stars_extracted,
                millis(outcome.extraction),
                outcome.solve.map_or_else(|| "none".into(), millis),
            );
            match &outcome.result {
                Ok(s) => {
                    let _ = write!(
                        line,
                        " result=solved ra_deg={:.5} dec_deg={:.5} roll_deg={:.3} fov_deg={:.4} mirrored={} matched={} prob={:.3e} rmse_arcsec={:.1}",
                        s.ra_deg,
                        s.dec_deg,
                        s.roll_deg,
                        s.field_deg,
                        s.mirrored,
                        s.matched_stars,
                        s.quality.false_match_probability,
                        s.quality.rmse_arcsec,
                    );
                }
                Err(failure) => {
                    let _ = write!(line, " result={} reason=\"{failure}\"", failure.kind());
                }
            }
        }
    }
    match &row.reference {
        Err(error) => {
            let _ = write!(line, " reference_error=\"{error}\"");
        }
        Ok(r) => {
            let tolerance = Tolerance::for_reference(r);
            let _ = write!(
                line,
                " ref_ra_deg={:.5} ref_dec_deg={:.5} ref_roll_deg={:.3} ref_fov_deg={:.4} ref_mirrored={} ref_matched={} ref_rms_arcsec={:.1} centre_tol_arcsec={:.1}",
                r.ra_deg,
                r.dec_deg,
                r.roll_deg,
                r.field_deg,
                r.mirrored,
                r.matched_stars,
                r.residual_rms_arcsec,
                tolerance.centre_deg * 3600.0,
            );
        }
    }
    if let Status::Judged(verdict) = &status {
        if let Some(offsets) = verdict.offsets() {
            let _ = write!(
                line,
                " centre_off_arcsec={:.1} roll_off_deg={:.3} fov_off_pct={:.2}",
                offsets.centre_deg * 3600.0,
                offsets.roll_deg,
                offsets.field * 100.0,
            );
        }
        if let Verdict::False(_, misses) = verdict {
            let misses: Vec<String> = misses.iter().map(ToString::to_string).collect();
            let _ = write!(line, " misses={}", misses.join(","));
        }
    }
    line
}

/// The summary table: one aligned row per image, then the counts.
pub fn table(rows: &[Row]) -> String {
    let width = rows
        .iter()
        .map(|row| row.entry.file.len())
        .max()
        .unwrap_or(5)
        .max(5);
    let mut text = format!(
        "{:<18} {:<width$} {:>5} {:>17} {:>15} {:>7} {:>6} {:>7} {:>6} {:>9} {:>9}\n",
        "verdict",
        "image",
        "fov",
        "centre off (tol)",
        "result",
        "roll",
        "field",
        "matched",
        "stars",
        "extract",
        "solve",
    );
    for row in rows {
        let status = row.status();
        let word = match &row.known {
            Some(_) => format!("{} known", status_word(&status)),
            None => status_word(&status).to_string(),
        };
        let offsets = match &status {
            Status::Judged(verdict) => verdict.offsets().copied(),
            _ => None,
        };
        let tolerance = row.reference.as_ref().ok().map(Tolerance::for_reference);
        let centre = match (offsets, tolerance) {
            (Some(o), Some(t)) => format!(
                "{:.1}\" ({:.0}\")",
                o.centre_deg * 3600.0,
                t.centre_deg * 3600.0
            ),
            (None, Some(t)) => format!("- ({:.0}\")", t.centre_deg * 3600.0),
            _ => "-".into(),
        };
        let (roll, field) = offsets.map_or_else(
            || ("-".into(), "-".into()),
            |o| {
                (
                    format!("{:.2}°", o.roll_deg),
                    format!("{:.2}%", o.field * 100.0),
                )
            },
        );
        let (result, matched, stars, extract, solve) = match &row.outcome {
            Ok(outcome) => (
                match &outcome.result {
                    Ok(_) => "solved".to_string(),
                    Err(failure) => failure.kind().to_string(),
                },
                match &outcome.result {
                    Ok(s) => s.matched_stars.to_string(),
                    Err(_) => "-".into(),
                },
                outcome.stars_extracted.to_string(),
                format!("{} ms", millis(outcome.extraction)),
                outcome
                    .solve
                    .map_or_else(|| "-".into(), |d| format!("{} ms", millis(d))),
            ),
            Err(_) => (
                "error".into(),
                "-".into(),
                "-".into(),
                "-".into(),
                "-".into(),
            ),
        };
        let _ = writeln!(
            text,
            "{word:<18} {:<width$} {:>5} {centre:>17} {result:>15} {roll:>7} {field:>6} {matched:>7} {stars:>6} {extract:>9} {solve:>9}",
            row.entry.file, row.entry.field_deg,
        );
    }
    let tally = Tally::of(&rows.iter().map(Row::status).collect::<Vec<_>>());
    let _ = writeln!(
        text,
        "corpus images={} right={} false={} missing={} unjudged={} known={}",
        tally.images,
        tally.right,
        tally.false_,
        tally.missing,
        tally.unjudged,
        rows.iter().filter(|row| row.known.is_some()).count(),
    );
    text
}
