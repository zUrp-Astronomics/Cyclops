// SOURCE: cyclops — 4_Firmware/stardb/src/lib.rs
// AUTHOR: engineer
// DATE: 2026-10-11
// STATUS: active

//! The plate-solving databases of Cyclops: tetra3 databases generated from one pinned star
//! catalogue, each written with a record of how it was made.
//!
//! - [`catalog`] — the catalogue (`gaia_merged.bin` of the PyPI package `gaia-catalog` 0.1.2),
//!   pinned by fingerprint: any other file is refused.
//! - [`params`] — the generation parameters: a field-of-view band, the rest tetra3's defaults
//!   unless a value is written.
//! - [`record`] — the `.record` file written next to each database, and the check of a database
//!   against it.
//! - [`generate`] — the generation itself, through tetra3's own generator.
//! - [`args`] — the command line of the `cyclops-stardb` tool.
//!
//! The databases and their data licences are described in `4_Firmware/stardb/README.md` and
//! `4_Firmware/stardb/DATA-LICENCES.md`.

use std::path::{Path, PathBuf};

pub mod args;
pub mod catalog;
pub mod generate;
pub mod params;
pub mod record;

/// The version of tetra3 this crate is built against, pinned exactly in `Cargo.toml`. It is
/// written in every record: another version may generate other bytes from the same inputs.
pub const TETRA3_VERSION: &str = "0.14.0";

/// File extension of a database.
pub const DATABASE_EXTENSION: &str = "t3db";

/// File extension of the record written next to a database.
pub const RECORD_EXTENSION: &str = "record";

/// The record of a database: the same path, with the `.record` extension.
pub fn record_path(database: &Path) -> PathBuf {
    database.with_extension(RECORD_EXTENSION)
}

/// The test database committed with this crate: the 16 mm lens band (20° to 24°), at a reduced
/// pattern density so that it stays small. Its parameters are in its record and in
/// `4_Firmware/stardb/README.md`.
pub fn test_base_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("bases/test-20-24.t3db")
}
