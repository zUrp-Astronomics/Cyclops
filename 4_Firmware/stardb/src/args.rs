// SOURCE: cyclops — 4_Firmware/stardb/src/args.rs
// AUTHOR: engineer
// DATE: 2026-10-11 (no --patterns-per-lattice-field, nothing passed it: 2026-10-19, #273)
// STATUS: active

//! The command line of `cyclops-stardb`.
//!
//! Hand-written, as in `cyclops-capture`: a handful of options do not justify a dependency.

use std::ffi::OsStr;
use std::fmt;
use std::path::{Path, PathBuf};

use crate::DATABASE_EXTENSION;
use crate::params::Params;

/// The help text.
pub const USAGE: &str = "\
usage:
  cyclops-stardb generate --catalog <FILE> --min-fov <DEG> --max-fov <DEG> --out <FILE.t3db>
                          [--lattice-field-oversampling <N>]
  cyclops-stardb regenerate --catalog <FILE> --record <FILE.record> --out <FILE.t3db>
  cyclops-stardb check <FILE.t3db>
  cyclops-stardb catalog
  cyclops-stardb help

generate    generates the tetra3 database of a field-of-view band and writes it with its record
            (the same path, extension .record)
            --catalog   the pinned gaia_merged.bin (see `catalog`); any other file is refused
            --min-fov   smallest horizontal field of view solved, in degrees
            --max-fov   largest horizontal field of view solved, in degrees
            --out       the database file, extension .t3db
            --lattice-field-oversampling  the pattern density, if given (the test base's: 10)
            every other generation parameter is tetra3's default, written in the record
regenerate  generates again with every parameter of an existing record
check       checks a database against its record: pinned inputs, size, SHA-256, properties
catalog     prints the pinned catalogue: where to download it and its fingerprints
help        prints this text

exit status: 0 success, 1 error, 2 bad command line
";

/// What the command line asks for.
#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    Help,
    Catalog,
    Check {
        database: PathBuf,
    },
    Generate {
        catalog: PathBuf,
        params: Params,
        out: PathBuf,
    },
    Regenerate {
        catalog: PathBuf,
        record: PathBuf,
        out: PathBuf,
    },
}

/// Why a command line is refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArgsError {
    NoCommand,
    UnknownCommand(String),
    UnknownOption(String),
    MissingValue(&'static str),
    MissingOption(&'static str),
    Duplicate(&'static str),
    BadValue {
        option: &'static str,
        value: String,
        reason: String,
    },
    Params(String),
    Unexpected(String),
}

impl fmt::Display for ArgsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ArgsError::NoCommand => write!(f, "no command given"),
            ArgsError::UnknownCommand(c) => write!(f, "unknown command `{c}`"),
            ArgsError::UnknownOption(o) => write!(f, "unknown option `{o}`"),
            ArgsError::MissingValue(o) => write!(f, "option `{o}` needs a value"),
            ArgsError::MissingOption(o) => write!(f, "option `{o}` is required"),
            ArgsError::Duplicate(o) => write!(f, "option `{o}` is given twice"),
            ArgsError::BadValue {
                option,
                value,
                reason,
            } => write!(f, "`{option} {value}`: {reason}"),
            ArgsError::Params(reason) => write!(f, "parameters refused: {reason}"),
            ArgsError::Unexpected(a) => write!(f, "unexpected argument `{a}`"),
        }
    }
}

impl std::error::Error for ArgsError {}

const GENERATE: [&str; 5] = [
    "--catalog",
    "--min-fov",
    "--max-fov",
    "--out",
    "--lattice-field-oversampling",
];

const REGENERATE: [&str; 3] = ["--catalog", "--record", "--out"];

/// Parses the arguments that follow the program name.
pub fn parse<S: AsRef<str>>(args: &[S]) -> Result<Command, ArgsError> {
    let mut args = args.iter().map(|arg| arg.as_ref());
    let command = match args.next() {
        None => return Err(ArgsError::NoCommand),
        Some("generate") => return parse_generate(args),
        Some("regenerate") => return parse_regenerate(args),
        Some("check") => {
            let database = args.next().ok_or(ArgsError::MissingValue("check"))?;
            Command::Check {
                database: database_path("check", database)?,
            }
        }
        Some("catalog") => Command::Catalog,
        Some("help" | "--help" | "-h") => Command::Help,
        Some(other) => return Err(ArgsError::UnknownCommand(other.to_string())),
    };
    match args.next() {
        None => Ok(command),
        Some(extra) => Err(ArgsError::Unexpected(extra.to_string())),
    }
}

fn parse_generate<'a>(args: impl Iterator<Item = &'a str>) -> Result<Command, ArgsError> {
    let [catalog, min_fov, max_fov, out, oversampling] = options(GENERATE, args)?;
    let mut params = Params::for_band(
        degrees("--min-fov", required("--min-fov", min_fov)?)?,
        degrees("--max-fov", required("--max-fov", max_fov)?)?,
    );
    if let Some(value) = oversampling {
        params.lattice_field_oversampling = count("--lattice-field-oversampling", value)?;
    }
    params.validate().map_err(ArgsError::Params)?;
    Ok(Command::Generate {
        catalog: PathBuf::from(required("--catalog", catalog)?),
        params,
        out: database_path("--out", required("--out", out)?)?,
    })
}

fn parse_regenerate<'a>(args: impl Iterator<Item = &'a str>) -> Result<Command, ArgsError> {
    let [catalog, record, out] = options(REGENERATE, args)?;
    Ok(Command::Regenerate {
        catalog: PathBuf::from(required("--catalog", catalog)?),
        record: PathBuf::from(required("--record", record)?),
        out: database_path("--out", required("--out", out)?)?,
    })
}

/// Collects `--option value` pairs, each option at most once, in the order of `names`.
fn options<'a, const N: usize>(
    names: [&'static str; N],
    mut args: impl Iterator<Item = &'a str>,
) -> Result<[Option<&'a str>; N], ArgsError> {
    let mut values = [None; N];
    while let Some(arg) = args.next() {
        let slot = names.iter().position(|name| *name == arg).ok_or_else(|| {
            if arg.starts_with('-') {
                ArgsError::UnknownOption(arg.to_string())
            } else {
                ArgsError::Unexpected(arg.to_string())
            }
        })?;
        let option = names[slot];
        let value = args.next().ok_or(ArgsError::MissingValue(option))?;
        if values[slot].replace(value).is_some() {
            return Err(ArgsError::Duplicate(option));
        }
    }
    Ok(values)
}

fn required<'a>(option: &'static str, value: Option<&'a str>) -> Result<&'a str, ArgsError> {
    value.ok_or(ArgsError::MissingOption(option))
}

fn bad(option: &'static str, value: &str, reason: &str) -> ArgsError {
    ArgsError::BadValue {
        option,
        value: value.to_string(),
        reason: reason.to_string(),
    }
}

fn degrees(option: &'static str, value: &str) -> Result<f32, ArgsError> {
    match value.parse::<f32>() {
        Ok(number) if number.is_finite() => Ok(number),
        _ => Err(bad(option, value, "not a number of degrees")),
    }
}

fn count(option: &'static str, value: &str) -> Result<u32, ArgsError> {
    value
        .parse()
        .map_err(|_| bad(option, value, "not a whole number"))
}

/// A database path must end in `.t3db`: its record is the same path with `.record`, and any
/// other extension could make the two the same file.
fn database_path(option: &'static str, value: &str) -> Result<PathBuf, ArgsError> {
    let path = PathBuf::from(value);
    if Path::new(value).extension() != Some(OsStr::new(DATABASE_EXTENSION)) {
        return Err(bad(option, value, "a database file must end in .t3db"));
    }
    Ok(path)
}
