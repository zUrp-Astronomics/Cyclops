// SOURCE: cyclops — 4_Firmware/stardb/tests/test_base.rs
// AUTHOR: engineer
// DATE: 2026-10-11
// STATUS: active

//! The committed test database (`bases/test-20-24.t3db`): it loads in tetra3, it matches its
//! record, its parameters are the documented ones, and a damaged copy is refused.
//!
//! Its regeneration from the catalogue, byte for byte, is not checked here (the catalogue is a
//! 15 MB download): the CI job `stardb` does it.

use std::fs;

use cyclops_stardb::params::Params;
use cyclops_stardb::record::{Mismatch, Record};
use cyclops_stardb::{TETRA3_VERSION, catalog, record_path, test_base_path};

fn record() -> Record {
    let path = record_path(&test_base_path());
    let text = fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    Record::parse(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn bytes() -> Vec<u8> {
    let path = test_base_path();
    fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

#[test]
fn test_base_loads_and_matches_its_record() {
    let database = record()
        .check(&bytes())
        .unwrap_or_else(|mismatch| panic!("test base: {mismatch}"));
    assert_eq!(database.props.num_patterns, record().patterns);
}

#[test]
fn test_base_parameters_are_the_documented_ones() {
    // The 16 mm lens band, every parameter at tetra3's default but the lattice oversampling,
    // lowered from 100 to 10 to keep the file near 1.5 MB (README.md, "The test database").
    let mut expected = Params::for_band(20.0, 24.0);
    expected.lattice_field_oversampling = 10;
    assert_eq!(record().params, expected);
}

#[test]
fn test_base_was_made_from_the_pinned_inputs() {
    let record = record();
    assert_eq!(record.tetra3, TETRA3_VERSION);
    assert_eq!(record.catalog_package, catalog::PACKAGE);
    assert_eq!(record.catalog_version, catalog::PACKAGE_VERSION);
    assert_eq!(record.catalog_sdist_sha256, catalog::SDIST_SHA256);
    assert_eq!(record.catalog_file, catalog::FILE_NAME);
    assert_eq!(record.catalog_file_sha256, catalog::FILE_SHA256);
}

#[test]
fn test_base_holds_the_70_hipparcos_stars() {
    // The catalogue's Hipparcos 2 stars carry a negative source_id. That the test base holds all
    // 70 is what DATA-LICENCES.md says of it: it is under the Hipparcos terms too.
    let database = record()
        .check(&bytes())
        .expect("test base matches its record");
    let hipparcos = database
        .star_catalog_ids
        .iter()
        .filter(|id| **id < 0)
        .count();
    assert_eq!(hipparcos, 70);
}

#[test]
fn a_changed_byte_is_refused() {
    let mut bytes = bytes();
    let last = bytes.len() - 1;
    bytes[last] ^= 1;
    assert!(matches!(
        record().check(&bytes),
        Err(Mismatch::Fingerprint { .. })
    ));
}

#[test]
fn a_truncated_copy_is_refused() {
    let bytes = bytes();
    assert!(matches!(
        record().check(&bytes[..bytes.len() - 1]),
        Err(Mismatch::Size { .. })
    ));
}

#[test]
fn a_record_with_other_parameters_is_refused() {
    let mut record = record();
    record.params.lattice_field_oversampling += 1;
    match record.check(&bytes()) {
        Err(Mismatch::Properties(diffs)) => {
            assert_eq!(diffs.len(), 1, "{diffs:?}");
            assert!(
                diffs[0].starts_with("lattice_field_oversampling"),
                "{diffs:?}"
            );
        }
        other => panic!("expected a properties mismatch, got {other:?}"),
    }
}

#[test]
fn a_record_from_another_tetra3_is_refused() {
    let mut record = record();
    record.tetra3 = "0.13.0".to_string();
    assert!(matches!(record.check(&bytes()), Err(Mismatch::Pins(_))));
}
