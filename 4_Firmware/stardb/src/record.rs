// SOURCE: cyclops — 4_Firmware/stardb/src/record.rs
// AUTHOR: engineer
// DATE: 2026-10-11
// STATUS: active

//! The record of a database: the `.record` text file written next to each `.t3db`.
//!
//! It holds what the database was generated from — the tetra3 version, the catalogue and its
//! fingerprints, every generation parameter — what came out — star and pattern counts, the
//! magnitude limit applied — and the database's own size and SHA-256. Generating again from the
//! same record gives the same database, byte for byte: that is what the CI job `stardb` checks.
//!
//! Layout: the first line `CYCLOPS-STARDB-RECORD 1`, then one `key=value` line per key, every key
//! exactly once, in the order of [`KEYS`], each line ending in `\n`. Numbers are written in their
//! shortest exact decimal form; a record written otherwise is refused, so that a record has one
//! spelling only.

use std::fmt::{self, Display, Write};

use tetra3::SolverDatabase;

use crate::TETRA3_VERSION;
use crate::catalog;
use crate::params::Params;

/// First line of a record: the format and its version.
pub const FIRST_LINE: &str = "CYCLOPS-STARDB-RECORD 1";

/// The keys, in their order in the file.
pub const KEYS: [&str; 22] = [
    "tetra3",
    "catalog_package",
    "catalog_version",
    "catalog_sdist_sha256",
    "catalog_file",
    "catalog_file_sha256",
    "min_fov_deg",
    "max_fov_deg",
    "star_max_magnitude",
    "pattern_max_error",
    "lattice_field_oversampling",
    "patterns_per_lattice_field",
    "verification_stars_per_fov",
    "multiscale_step",
    "epoch_proper_motion_year",
    "catalog_nside",
    "stars",
    "patterns",
    "star_max_magnitude_applied",
    "database_bytes",
    "database_sha256",
    "end",
];

/// Value of `star_max_magnitude` when tetra3 computes the limit itself.
pub const AUTO: &str = "auto";
/// Value of `epoch_proper_motion_year` when proper motions are not applied.
pub const NONE: &str = "none";
/// Value of the last key, `end`: a record cut short loses it and is refused.
pub const END: &str = "ok";

/// The content of a record.
#[derive(Debug, Clone, PartialEq)]
pub struct Record {
    pub tetra3: String,
    pub catalog_package: String,
    pub catalog_version: String,
    pub catalog_sdist_sha256: String,
    pub catalog_file: String,
    pub catalog_file_sha256: String,
    pub params: Params,
    /// Stars kept in the database.
    pub stars: u64,
    /// Patterns stored in the database.
    pub patterns: u32,
    /// The faintest magnitude kept: the parameter if given, else the one tetra3 computed.
    pub star_max_magnitude_applied: f32,
    pub database_bytes: u64,
    pub database_sha256: String,
}

/// Why a record's text is refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RecordError {
    FirstLine(String),
    NoFinalNewline,
    MissingKey(&'static str),
    WrongKey {
        expected: &'static str,
        found: String,
    },
    BadValue {
        key: &'static str,
        value: String,
        reason: String,
    },
    Trailing(String),
    NotCanonical,
}

impl Display for RecordError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RecordError::FirstLine(line) => {
                write!(f, "first line is `{line}`, not `{FIRST_LINE}`")
            }
            RecordError::NoFinalNewline => write!(f, "the last line does not end in a newline"),
            RecordError::MissingKey(key) => write!(f, "key `{key}` is missing"),
            RecordError::WrongKey { expected, found } => {
                write!(f, "expected key `{expected}`, found `{found}`")
            }
            RecordError::BadValue { key, value, reason } => {
                write!(f, "`{key}={value}`: {reason}")
            }
            RecordError::Trailing(line) => {
                write!(f, "unexpected line after the last key: `{line}`")
            }
            RecordError::NotCanonical => write!(
                f,
                "a value is not written in its canonical form (shortest exact decimal)"
            ),
        }
    }
}

impl std::error::Error for RecordError {}

/// Why a database does not match its record.
#[derive(Debug, Clone, PartialEq)]
pub enum Mismatch {
    /// The record names another tetra3 version or another catalogue than the pinned ones.
    Pins(Vec<String>),
    Size {
        recorded: u64,
        found: u64,
    },
    Fingerprint {
        recorded: String,
        found: String,
    },
    /// tetra3 cannot load the database.
    Decode(String),
    /// The properties stored in the database differ from the record.
    Properties(Vec<String>),
}

impl Display for Mismatch {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Mismatch::Pins(diffs) => write!(
                f,
                "record not made with the pinned inputs: {}",
                diffs.join("; ")
            ),
            Mismatch::Size { recorded, found } => {
                write!(f, "database is {found} bytes, its record says {recorded}")
            }
            Mismatch::Fingerprint { recorded, found } => {
                write!(
                    f,
                    "database has SHA-256 {found}, its record says {recorded}"
                )
            }
            Mismatch::Decode(error) => write!(f, "tetra3 cannot load the database: {error}"),
            Mismatch::Properties(diffs) => {
                write!(
                    f,
                    "database properties differ from the record: {}",
                    diffs.join("; ")
                )
            }
        }
    }
}

impl std::error::Error for Mismatch {}

impl Record {
    /// The record of `database`, generated with `params` from the pinned catalogue, serialized as
    /// `bytes`.
    pub fn describe(params: &Params, database: &SolverDatabase, bytes: &[u8]) -> Record {
        Record {
            tetra3: TETRA3_VERSION.to_string(),
            catalog_package: catalog::PACKAGE.to_string(),
            catalog_version: catalog::PACKAGE_VERSION.to_string(),
            catalog_sdist_sha256: catalog::SDIST_SHA256.to_string(),
            catalog_file: catalog::FILE_NAME.to_string(),
            catalog_file_sha256: catalog::FILE_SHA256.to_string(),
            params: params.clone(),
            stars: database.star_catalog_ids.len() as u64,
            patterns: database.props.num_patterns,
            star_max_magnitude_applied: database.props.star_max_magnitude,
            database_bytes: bytes.len() as u64,
            database_sha256: catalog::sha256_hex(bytes),
        }
    }

    /// The record's text.
    pub fn render(&self) -> String {
        let p = &self.params;
        let values: [String; KEYS.len()] = [
            self.tetra3.clone(),
            self.catalog_package.clone(),
            self.catalog_version.clone(),
            self.catalog_sdist_sha256.clone(),
            self.catalog_file.clone(),
            self.catalog_file_sha256.clone(),
            p.min_fov_deg.to_string(),
            p.max_fov_deg.to_string(),
            p.star_max_magnitude
                .map_or_else(|| AUTO.to_string(), |m| m.to_string()),
            p.pattern_max_error.to_string(),
            p.lattice_field_oversampling.to_string(),
            p.patterns_per_lattice_field.to_string(),
            p.verification_stars_per_fov.to_string(),
            p.multiscale_step.to_string(),
            p.epoch_proper_motion_year
                .map_or_else(|| NONE.to_string(), |y| y.to_string()),
            p.catalog_nside.to_string(),
            self.stars.to_string(),
            self.patterns.to_string(),
            self.star_max_magnitude_applied.to_string(),
            self.database_bytes.to_string(),
            self.database_sha256.clone(),
            END.to_string(),
        ];
        let mut text = String::new();
        writeln!(text, "{FIRST_LINE}").expect("writing to a String does not fail");
        for (key, value) in KEYS.iter().zip(values) {
            writeln!(text, "{key}={value}").expect("writing to a String does not fail");
        }
        text
    }

    /// Reads a record's text. Only the exact layout [`Record::render`] writes is accepted.
    pub fn parse(text: &str) -> Result<Record, RecordError> {
        let body = text.strip_suffix('\n').ok_or(RecordError::NoFinalNewline)?;
        let mut lines = body.split('\n');
        let first = lines.next().unwrap_or_default();
        if first != FIRST_LINE {
            return Err(RecordError::FirstLine(first.to_string()));
        }
        let mut values = [""; KEYS.len()];
        for (slot, key) in KEYS.iter().enumerate() {
            let line = lines.next().ok_or(RecordError::MissingKey(key))?;
            let (found, value) = line.split_once('=').unwrap_or((line, ""));
            if found != *key {
                return Err(RecordError::WrongKey {
                    expected: key,
                    found: found.to_string(),
                });
            }
            values[slot] = value;
        }
        if let Some(extra) = lines.next() {
            return Err(RecordError::Trailing(extra.to_string()));
        }
        let [
            tetra3,
            catalog_package,
            catalog_version,
            catalog_sdist_sha256,
            catalog_file,
            catalog_file_sha256,
            min_fov_deg,
            max_fov_deg,
            star_max_magnitude,
            pattern_max_error,
            lattice_field_oversampling,
            patterns_per_lattice_field,
            verification_stars_per_fov,
            multiscale_step,
            epoch_proper_motion_year,
            catalog_nside,
            stars,
            patterns,
            star_max_magnitude_applied,
            database_bytes,
            database_sha256,
            end,
        ] = values;

        if end != END {
            return Err(bad("end", end, format!("must be `{END}`")));
        }
        let params = Params {
            min_fov_deg: float("min_fov_deg", min_fov_deg)?,
            max_fov_deg: float("max_fov_deg", max_fov_deg)?,
            star_max_magnitude: if star_max_magnitude == AUTO {
                None
            } else {
                Some(float("star_max_magnitude", star_max_magnitude)?)
            },
            pattern_max_error: float("pattern_max_error", pattern_max_error)?,
            lattice_field_oversampling: integer(
                "lattice_field_oversampling",
                lattice_field_oversampling,
            )?,
            patterns_per_lattice_field: integer(
                "patterns_per_lattice_field",
                patterns_per_lattice_field,
            )?,
            verification_stars_per_fov: integer(
                "verification_stars_per_fov",
                verification_stars_per_fov,
            )?,
            multiscale_step: float("multiscale_step", multiscale_step)?,
            epoch_proper_motion_year: if epoch_proper_motion_year == NONE {
                None
            } else {
                Some(float("epoch_proper_motion_year", epoch_proper_motion_year)?)
            },
            catalog_nside: integer("catalog_nside", catalog_nside)?,
        };
        let record = Record {
            tetra3: word("tetra3", tetra3)?,
            catalog_package: word("catalog_package", catalog_package)?,
            catalog_version: word("catalog_version", catalog_version)?,
            catalog_sdist_sha256: sha256("catalog_sdist_sha256", catalog_sdist_sha256)?,
            catalog_file: word("catalog_file", catalog_file)?,
            catalog_file_sha256: sha256("catalog_file_sha256", catalog_file_sha256)?,
            params,
            stars: integer("stars", stars)?,
            patterns: integer("patterns", patterns)?,
            star_max_magnitude_applied: float(
                "star_max_magnitude_applied",
                star_max_magnitude_applied,
            )?,
            database_bytes: integer("database_bytes", database_bytes)?,
            database_sha256: sha256("database_sha256", database_sha256)?,
        };
        if record.render() != text {
            return Err(RecordError::NotCanonical);
        }
        Ok(record)
    }

    /// Checks `bytes` against this record, and returns the database tetra3 loads from them.
    ///
    /// In order: the record names the pinned tetra3 and catalogue; the size and SHA-256 match;
    /// tetra3 loads the bytes; the properties stored in the database match the record.
    pub fn check(&self, bytes: &[u8]) -> Result<SolverDatabase, Mismatch> {
        let pins = self.pin_differences();
        if !pins.is_empty() {
            return Err(Mismatch::Pins(pins));
        }
        let found = bytes.len() as u64;
        if found != self.database_bytes {
            return Err(Mismatch::Size {
                recorded: self.database_bytes,
                found,
            });
        }
        let found = catalog::sha256_hex(bytes);
        if found != self.database_sha256 {
            return Err(Mismatch::Fingerprint {
                recorded: self.database_sha256.clone(),
                found,
            });
        }
        let database = SolverDatabase::from_bytes(bytes)
            .map_err(|error| Mismatch::Decode(error.to_string()))?;
        let diffs = self.property_differences(&database);
        if !diffs.is_empty() {
            return Err(Mismatch::Properties(diffs));
        }
        Ok(database)
    }

    fn pin_differences(&self) -> Vec<String> {
        let mut diffs = Vec::new();
        let pins = [
            ("tetra3", &self.tetra3, TETRA3_VERSION),
            ("catalog_package", &self.catalog_package, catalog::PACKAGE),
            (
                "catalog_version",
                &self.catalog_version,
                catalog::PACKAGE_VERSION,
            ),
            (
                "catalog_sdist_sha256",
                &self.catalog_sdist_sha256,
                catalog::SDIST_SHA256,
            ),
            ("catalog_file", &self.catalog_file, catalog::FILE_NAME),
            (
                "catalog_file_sha256",
                &self.catalog_file_sha256,
                catalog::FILE_SHA256,
            ),
        ];
        for (key, recorded, pinned) in pins {
            if recorded != pinned {
                diffs.push(format!("{key} is {recorded}, the pinned one is {pinned}"));
            }
        }
        diffs
    }

    fn property_differences(&self, database: &SolverDatabase) -> Vec<String> {
        let p = &self.params;
        let props = &database.props;
        let mut diffs = Vec::new();
        differ(
            &mut diffs,
            "min_fov (rad)",
            p.min_fov_deg.to_radians(),
            props.min_fov_rad,
        );
        differ(
            &mut diffs,
            "max_fov (rad)",
            p.max_fov_deg.to_radians(),
            props.max_fov_rad,
        );
        differ(
            &mut diffs,
            "pattern_max_error",
            p.pattern_max_error,
            props.pattern_max_error,
        );
        differ(
            &mut diffs,
            "lattice_field_oversampling",
            p.lattice_field_oversampling,
            props.lattice_field_oversampling,
        );
        differ(
            &mut diffs,
            "patterns_per_lattice_field",
            p.patterns_per_lattice_field,
            props.patterns_per_lattice_field,
        );
        differ(
            &mut diffs,
            "verification_stars_per_fov",
            p.verification_stars_per_fov,
            props.verification_stars_per_fov,
        );
        if let Some(year) = p.epoch_proper_motion_year {
            differ(
                &mut diffs,
                "epoch_proper_motion_year",
                year as f32,
                props.epoch_proper_motion_year,
            );
        }
        if let Some(magnitude) = p.star_max_magnitude {
            differ(
                &mut diffs,
                "star_max_magnitude",
                magnitude,
                self.star_max_magnitude_applied,
            );
        }
        differ(
            &mut diffs,
            "star_max_magnitude_applied",
            self.star_max_magnitude_applied,
            props.star_max_magnitude,
        );
        differ(&mut diffs, "patterns", self.patterns, props.num_patterns);
        differ(
            &mut diffs,
            "stars",
            self.stars,
            database.star_catalog_ids.len() as u64,
        );
        diffs
    }
}

/// Records a difference between what the record says and what the database holds. Floats are
/// compared exactly: the database is the record's own output, not an approximation of it.
fn differ<T: PartialEq + Display>(diffs: &mut Vec<String>, name: &str, recorded: T, found: T) {
    if recorded != found {
        diffs.push(format!("{name}: record {recorded}, database {found}"));
    }
}

fn bad(key: &'static str, value: &str, reason: impl Into<String>) -> RecordError {
    RecordError::BadValue {
        key,
        value: value.to_string(),
        reason: reason.into(),
    }
}

fn word(key: &'static str, value: &str) -> Result<String, RecordError> {
    if value.is_empty() || value.chars().any(char::is_whitespace) {
        return Err(bad(key, value, "must be one word"));
    }
    Ok(value.to_string())
}

fn sha256(key: &'static str, value: &str) -> Result<String, RecordError> {
    if value.len() != 64
        || !value
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
    {
        return Err(bad(key, value, "must be 64 lower-case hexadecimal digits"));
    }
    Ok(value.to_string())
}

fn integer<T: std::str::FromStr>(key: &'static str, value: &str) -> Result<T, RecordError> {
    value
        .parse()
        .map_err(|_| bad(key, value, "must be a whole number"))
}

/// A finite decimal number. Infinities and NaN, which `str::parse` accepts, are refused.
fn float<T: std::str::FromStr + Finite>(key: &'static str, value: &str) -> Result<T, RecordError> {
    match value.parse::<T>() {
        Ok(number) if number.finite() => Ok(number),
        _ => Err(bad(key, value, "must be a finite decimal number")),
    }
}

trait Finite {
    fn finite(&self) -> bool;
}

impl Finite for f32 {
    fn finite(&self) -> bool {
        self.is_finite()
    }
}

impl Finite for f64 {
    fn finite(&self) -> bool {
        self.is_finite()
    }
}
