// SOURCE: cyclops — 4_Firmware/stardb/tests/pins.rs
// AUTHOR: engineer
// DATE: 2026-10-11
// STATUS: active

//! The tetra3 version written in every record is the one the build actually uses.

use std::fs;
use std::path::Path;

use cyclops_stardb::TETRA3_VERSION;

fn read(relative: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(relative);
    fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

#[test]
fn cargo_toml_pins_tetra3_exactly_at_the_recorded_version() {
    let manifest = read("Cargo.toml");
    let pin = format!("tetra3 = {{ version = \"={TETRA3_VERSION}\"");
    assert!(manifest.contains(&pin), "Cargo.toml does not pin {pin}");
}

#[test]
fn cargo_lock_resolves_tetra3_at_the_recorded_version() {
    let lock = read("../Cargo.lock");
    let versions: Vec<&str> = lock
        .split("[[package]]")
        .filter_map(|package| {
            let mut lines = package.trim().lines();
            (lines.next() == Some("name = \"tetra3\"")).then(|| lines.next().unwrap_or_default())
        })
        .collect();
    assert_eq!(versions, [format!("version = \"{TETRA3_VERSION}\"")]);
}
