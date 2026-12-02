// SOURCE: cyclops — 4_Firmware/stardb/tests/record.rs
// AUTHOR: engineer
// DATE: 2026-10-11 (a record's own patterns_per_lattice_field, read back: 2026-10-19, #273)
// STATUS: active

//! The record format: one spelling only, every key once and in order, and what is refused.

use std::fs;

use cyclops_stardb::record::{FIRST_LINE, KEYS, Record, RecordError};
use cyclops_stardb::{record_path, test_base_path};

fn text() -> String {
    fs::read_to_string(record_path(&test_base_path())).expect("the test base's record")
}

fn replace_line(text: &str, key: &str, line: &str) -> String {
    text.lines()
        .map(|l| {
            if l.split_once('=').map(|(k, _)| k) == Some(key) {
                line.to_string()
            } else {
                l.to_string()
            }
        })
        .map(|l| l + "\n")
        .collect()
}

#[test]
fn render_gives_back_the_parsed_text() {
    let text = text();
    assert_eq!(Record::parse(&text).expect("parses").render(), text);
}

#[test]
fn record_lists_every_key_in_order() {
    let text = text();
    let mut lines = text.lines();
    assert_eq!(lines.next(), Some(FIRST_LINE));
    let keys: Vec<&str> = lines
        .map(|l| l.split_once('=').expect("key=value").0)
        .collect();
    assert_eq!(keys, KEYS);
}

#[test]
fn wrong_first_line_is_refused() {
    let text = text().replacen(FIRST_LINE, "CYCLOPS-STARDB-RECORD 2", 1);
    assert!(matches!(
        Record::parse(&text),
        Err(RecordError::FirstLine(_))
    ));
}

#[test]
fn missing_final_newline_is_refused() {
    let text = text();
    assert_eq!(
        Record::parse(text.trim_end_matches('\n')),
        Err(RecordError::NoFinalNewline)
    );
}

#[test]
fn record_cut_short_is_refused() {
    let text: String = text().lines().take(10).map(|l| format!("{l}\n")).collect();
    assert_eq!(Record::parse(&text), Err(RecordError::MissingKey(KEYS[9])));
}

#[test]
fn keys_out_of_order_are_refused() {
    let text = text();
    let mut lines: Vec<&str> = text.lines().collect();
    lines.swap(7, 8);
    let swapped: String = lines.iter().map(|l| format!("{l}\n")).collect();
    assert!(matches!(
        Record::parse(&swapped),
        Err(RecordError::WrongKey {
            expected: "min_fov_deg",
            ..
        })
    ));
}

#[test]
fn trailing_line_is_refused() {
    let text = text() + "extra=1\n";
    assert!(matches!(
        Record::parse(&text),
        Err(RecordError::Trailing(_))
    ));
}

#[test]
fn second_spelling_of_a_number_is_refused() {
    let text = replace_line(&text(), "min_fov_deg", "min_fov_deg=20.0");
    assert_eq!(Record::parse(&text), Err(RecordError::NotCanonical));
}

#[test]
fn non_finite_number_is_refused() {
    let text = replace_line(&text(), "max_fov_deg", "max_fov_deg=NaN");
    assert!(matches!(
        Record::parse(&text),
        Err(RecordError::BadValue {
            key: "max_fov_deg",
            ..
        })
    ));
}

#[test]
fn malformed_fingerprint_is_refused() {
    let text = replace_line(&text(), "database_sha256", "database_sha256=ABC");
    assert!(matches!(
        Record::parse(&text),
        Err(RecordError::BadValue {
            key: "database_sha256",
            ..
        })
    ));
}

/// `regenerate` generates with the parameters its record parses to: the command line no longer
/// sets `patterns_per_lattice_field` (#273), but a database made with another value than 50 is
/// still read back, and regenerated, with its own.
#[test]
fn record_keeps_its_own_patterns_per_lattice_field() {
    let text = replace_line(
        &text(),
        "patterns_per_lattice_field",
        "patterns_per_lattice_field=20",
    );
    let record = Record::parse(&text).expect("parses");
    assert_eq!(record.params.patterns_per_lattice_field, 20);
    assert_eq!(record.render(), text);
}

#[test]
fn auto_magnitude_and_no_epoch_are_written_as_words() {
    let mut record = Record::parse(&text()).expect("parses");
    record.params.star_max_magnitude = None;
    record.params.epoch_proper_motion_year = None;
    let rendered = record.render();
    assert!(rendered.contains("\nstar_max_magnitude=auto\n"));
    assert!(rendered.contains("\nepoch_proper_motion_year=none\n"));
    assert_eq!(Record::parse(&rendered), Ok(record.clone()));

    record.params.star_max_magnitude = Some(7.5);
    record.params.epoch_proper_motion_year = Some(2030.5);
    let rendered = record.render();
    assert!(rendered.contains("\nstar_max_magnitude=7.5\n"));
    assert!(rendered.contains("\nepoch_proper_motion_year=2030.5\n"));
    assert_eq!(Record::parse(&rendered), Ok(record));
}
