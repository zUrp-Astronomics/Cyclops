// SOURCE: cyclops — 4_Firmware/stardb/tests/catalog.rs
// AUTHOR: engineer
// DATE: 2026-10-11
// STATUS: active

//! The catalogue pin: any file but the pinned `gaia_merged.bin` is refused, before anything is
//! generated. The real catalogue is a 15 MB download and is not used here: the CI job `stardb`
//! generates from it.

use std::fs;
use std::path::PathBuf;

use cyclops_stardb::catalog::{self, CatalogError};
use cyclops_stardb::generate::{GenerateError, generate};
use cyclops_stardb::params::Params;

fn scratch(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("stardb-catalog");
    fs::create_dir_all(&dir).expect("scratch directory");
    dir.join(name)
}

#[test]
fn sha256_is_the_one_sha256sum_prints() {
    assert_eq!(
        catalog::sha256_hex(b""),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
    assert_eq!(
        catalog::sha256_hex(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
}

#[test]
fn pinned_size_is_header_plus_stars() {
    // gaia-catalog's format: a 16-byte header, then 36 bytes per star, 482 176 stars.
    assert_eq!(catalog::FILE_BYTES, 16 + 36 * 482_176);
}

#[test]
fn missing_file_is_refused() {
    let path = scratch("absent.bin");
    let _ = fs::remove_file(&path);
    assert!(matches!(
        catalog::check_file(&path),
        Err(CatalogError::Read { .. })
    ));
}

#[test]
fn file_of_another_size_is_refused() {
    let path = scratch("small.bin");
    fs::write(&path, b"GDR3").expect("write");
    assert!(matches!(
        catalog::check_file(&path),
        Err(CatalogError::Size { found: 4, .. })
    ));
}

#[test]
fn file_of_the_right_size_but_other_content_is_refused_and_nothing_is_generated() {
    let path = scratch("zeros.bin");
    let size = usize::try_from(catalog::FILE_BYTES).expect("fits");
    fs::write(&path, vec![0u8; size]).expect("write");
    match catalog::check_file(&path) {
        Err(CatalogError::Fingerprint { found, .. }) => assert_ne!(found, catalog::FILE_SHA256),
        other => panic!("expected a fingerprint mismatch, got {other:?}"),
    }
    assert!(matches!(
        generate(&path, &Params::for_band(20.0, 24.0)),
        Err(GenerateError::Catalog(CatalogError::Fingerprint { .. }))
    ));
}

#[test]
fn parameters_are_refused_before_the_catalogue_is_read() {
    let path = scratch("never-read.bin");
    let _ = fs::remove_file(&path);
    assert!(matches!(
        generate(&path, &Params::for_band(24.0, 20.0)),
        Err(GenerateError::Params(_))
    ));
}
