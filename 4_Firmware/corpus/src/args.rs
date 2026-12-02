// SOURCE: cyclops — 4_Firmware/corpus/src/args.rs
// AUTHOR: engineer
// DATE: 2026-10-12
// STATUS: active

//! The command line of `cyclops-corpus`. Hand-written, as the other tools of the workspace.

use std::fmt;
use std::path::PathBuf;

/// The help text.
pub const USAGE: &str = "\
usage:
  cyclops-corpus plan
  cyclops-corpus check --images <DIR> --databases <DIR> --reference <DIR>
  cyclops-corpus help

plan    prints what the corpus needs, one record per line: `band <NAME> <MIN> <MAX>` for each
        database to generate (degrees of horizontal field: one band per expected field, centred
        on it, the manifest's margin on either side), then `image <FILE> <SHA-256> <URL>` for
        each image to download
check   solves every image of the corpus with cyclops-solve, at its default parameters but the
        time bound, which it runs without, with the database of its band and the field gate
        centred on its expected field, and judges each solution against the reference solution
        astrometry.net found for it; prints the report, the time of each image as information
        --images      the downloaded images, under their file names; each must match its SHA-256
        --databases   one database per band, <NAME>.t3db with its record, made by cyclops-stardb
        --reference   what solve-field wrote for each image: <STEM>.wcs and <STEM>.corr
help    prints this text

exit status: 0 no false solution, and at least the manifest's floor of images right; 1 a false
solution, fewer images right than the floor, no floor in the manifest, or an error; 2 bad command
line
";

/// What the command line asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    Help,
    Plan,
    Check {
        images: PathBuf,
        databases: PathBuf,
        reference: PathBuf,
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
            ArgsError::Unexpected(a) => write!(f, "unexpected argument `{a}`"),
        }
    }
}

impl std::error::Error for ArgsError {}

const CHECK: [&str; 3] = ["--images", "--databases", "--reference"];

/// Parses the arguments that follow the program name.
pub fn parse<S: AsRef<str>>(args: &[S]) -> Result<Command, ArgsError> {
    let mut args = args.iter().map(|arg| arg.as_ref());
    let command = match args.next() {
        None => return Err(ArgsError::NoCommand),
        Some("help" | "--help" | "-h") => Command::Help,
        Some("plan") => Command::Plan,
        Some("check") => return parse_check(args),
        Some(other) => return Err(ArgsError::UnknownCommand(other.to_string())),
    };
    match args.next() {
        None => Ok(command),
        Some(extra) => Err(ArgsError::Unexpected(extra.to_string())),
    }
}

fn parse_check<'a>(mut args: impl Iterator<Item = &'a str>) -> Result<Command, ArgsError> {
    let mut values: [Option<&str>; 3] = [None; 3];
    while let Some(arg) = args.next() {
        let Some(slot) = CHECK.iter().position(|name| *name == arg) else {
            return Err(if arg.starts_with('-') {
                ArgsError::UnknownOption(arg.to_string())
            } else {
                ArgsError::Unexpected(arg.to_string())
            });
        };
        let value = args.next().ok_or(ArgsError::MissingValue(CHECK[slot]))?;
        if values[slot].replace(value).is_some() {
            return Err(ArgsError::Duplicate(CHECK[slot]));
        }
    }
    let path = |slot: usize| {
        values[slot]
            .map(PathBuf::from)
            .ok_or(ArgsError::MissingOption(CHECK[slot]))
    };
    Ok(Command::Check {
        images: path(0)?,
        databases: path(1)?,
        reference: path(2)?,
    })
}
