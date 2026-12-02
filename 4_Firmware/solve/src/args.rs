// SOURCE: cyclops — 4_Firmware/solve/src/args.rs
// AUTHOR: engineer
// DATE: 2026-10-11 (revised 2026-10-19, #228: `--threads`; #260: `synth --stars`;
// #268: frames only, no JPEG)
// STATUS: active

//! The command line of `cyclops-solve`.
//!
//! Hand-written, as in `cyclops-capture` and `cyclops-stardb`: a handful of options do not
//! justify a dependency.

use std::ffi::OsStr;
use std::fmt;
use std::path::{Path, PathBuf};
use std::time::Duration;

use cyclops_capture::settings::{self, ModeArg, Sensor, SensorMode};
use cyclops_stardb::DATABASE_EXTENSION;

use crate::solver::{DEFAULT_THREADS, DEFAULT_TIME_BUDGET, NO_TIME_BOUND, check_threads};

/// The help text.
pub const USAGE: &str = "\
usage:
  cyclops-solve solve --db <FILE.t3db> --fov <DEG> [--threads <N>] [--time-bound none]
                      [--list <FILE>] <FRAME.cyraw>...
  cyclops-solve synth --db <FILE.t3db> --fov <DEG> --ra <DEG> --dec <DEG> --roll <DEG>
                      --out-dir <DIR> [--sensor imx477|imx296] [--mode full|bin2x2]
                      [--stars <N>] [--list <FILE>]
  cyclops-solve help

solve   solves each frame, one after the other, and prints one line per frame: its sensor
        timestamp, the extraction and solve times, and the solution or the reason of the failure
        --db    the database, checked against its record (same path, extension .record)
        --fov   the horizontal field of view the frames are expected to have, in degrees: the
                centre of the field gate; it must be inside the database's band
        --threads  the threads of the extraction and of the database's check, from 1 to the
                machine's cores; 1 by default
        --time-bound none  no time bound: every search ends on its own, however slow the
                machine (for the tests); without it, the default bound, 5 s an image
        --list  writes to FILE the stars the extraction finds in the frame, the list the
                solve starts from (README.md, \"Star lists\"); one frame only
        validity is at its default values (README.md)
synth   writes a synthetic frame: the stars of the database seen at the given pointing, as a
        raw frame of the given sensor and mode
        --sensor     imx477 (default): a 12-bit Bayer mosaic, SRGGB12_CSI2P;
                     imx296: a 10-bit monochrome frame, R10_CSI2P (InnoMaker's IMX296)
        --mode       imx477: bin2x2 (default, 2028x1520) or full (4056x3040);
                     imx296: full (default, 1456x1088), its only mode;
                     or WIDTHxHEIGHT:BITS, at the sensor's bit depth
        --stars      only the N brightest stars of the field (fewer if it holds fewer), each
                     bright enough to be extracted: the brightness is scaled to the database's
                     magnitude limit (README.md); without it, every star of the database in the
                     field, at the default brightness
        --ra --dec   the image centre, degrees (ICRS)
        --roll       the position angle of the image's up direction, East of North, degrees
        --out-dir    where the frame is written, under the name the camera program would give it
        --list       writes to FILE the stars rendered in the frame, its truth (README.md,
                     \"Star lists\")
help    prints this text

exit status: 0 success (solve: every frame was processed, solved or not), 1 error, 2 bad
command line
";

/// What the command line asks for.
#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    Help,
    Solve {
        database: PathBuf,
        field_deg: f64,
        /// The solver's thread count (`Params::threads`).
        threads: usize,
        /// The time bound of an image (`Params::time_budget`): the default, or
        /// [`NO_TIME_BOUND`] with `--time-bound none`.
        time_budget: Duration,
        /// `Some(file)`: the extraction of the one frame is written to `file` (`star_list`).
        list: Option<PathBuf>,
        frames: Vec<PathBuf>,
    },
    Synth {
        database: PathBuf,
        field_deg: f64,
        ra_deg: f64,
        dec_deg: f64,
        roll_deg: f64,
        /// The sensor whose frame is written: Bayer for the IMX477, monochrome for the IMX296.
        sensor: Sensor,
        mode: SensorMode,
        out_dir: PathBuf,
        /// `Some(n)`: only the `n` brightest stars of the field, at the brightness scaled to the
        /// database's limit (`synthetic::Rendering::for_limit_magnitude`).
        stars: Option<usize>,
        /// `Some(file)`: the truth of the frame is written to `file` (`star_list`).
        list: Option<PathBuf>,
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
    NoFrame,
    /// `solve --list` with more than one frame: a list is the stars of one frame.
    ListOfManyFrames(usize),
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
            ArgsError::NoFrame => write!(f, "no frame to solve"),
            ArgsError::ListOfManyFrames(count) => {
                write!(f, "`--list` takes one frame, {count} are given")
            }
            ArgsError::Unexpected(a) => write!(f, "unexpected argument `{a}`"),
        }
    }
}

impl std::error::Error for ArgsError {}

const SOLVE: [&str; 5] = ["--db", "--fov", "--threads", "--time-bound", "--list"];

const SYNTH: [&str; 10] = [
    "--db",
    "--fov",
    "--ra",
    "--dec",
    "--roll",
    "--out-dir",
    "--mode",
    "--sensor",
    "--stars",
    "--list",
];

/// Parses the arguments that follow the program name.
pub fn parse<S: AsRef<str>>(args: &[S]) -> Result<Command, ArgsError> {
    let mut args = args.iter().map(|arg| arg.as_ref());
    match args.next() {
        None => Err(ArgsError::NoCommand),
        Some("solve") => parse_solve(args),
        Some("synth") => parse_synth(args),
        Some("help" | "--help" | "-h") => match args.next() {
            None => Ok(Command::Help),
            Some(extra) => Err(ArgsError::Unexpected(extra.to_string())),
        },
        Some(other) => Err(ArgsError::UnknownCommand(other.to_string())),
    }
}

fn parse_solve<'a>(args: impl Iterator<Item = &'a str>) -> Result<Command, ArgsError> {
    let ([database, field, threads, time_bound, list], frames) = options(SOLVE, args, true)?;
    if frames.is_empty() {
        return Err(ArgsError::NoFrame);
    }
    if list.is_some() && frames.len() > 1 {
        return Err(ArgsError::ListOfManyFrames(frames.len()));
    }
    Ok(Command::Solve {
        database: database_path(required("--db", database)?)?,
        field_deg: field_of_view(required("--fov", field)?)?,
        threads: threads.map_or(Ok(DEFAULT_THREADS), thread_count)?,
        time_budget: time_bound.map_or(Ok(DEFAULT_TIME_BUDGET), time_budget)?,
        list: list.map(PathBuf::from),
        frames: frames.into_iter().map(PathBuf::from).collect(),
    })
}

/// The value of `--time-bound`: `none`, the only one — the default bound is the absence of the
/// option.
fn time_budget(value: &str) -> Result<Duration, ArgsError> {
    match value {
        "none" => Ok(NO_TIME_BOUND),
        _ => Err(bad(
            "--time-bound",
            value,
            "the only value is `none`; without the option, the default bound",
        )),
    }
}

fn parse_synth<'a>(args: impl Iterator<Item = &'a str>) -> Result<Command, ArgsError> {
    let (
        [
            database,
            field,
            ra,
            dec,
            roll,
            out_dir,
            mode,
            sensor,
            stars,
            list,
        ],
        _,
    ) = options(SYNTH, args, false)?;
    let ra_deg = degrees("--ra", required("--ra", ra)?)?;
    if !(0.0..360.0).contains(&ra_deg) {
        return Err(bad("--ra", &ra_deg.to_string(), "must be in [0, 360)"));
    }
    let dec_deg = degrees("--dec", required("--dec", dec)?)?;
    if !(-90.0..=90.0).contains(&dec_deg) {
        return Err(bad("--dec", &dec_deg.to_string(), "must be in [-90, 90]"));
    }
    let sensor = synth_sensor(sensor.unwrap_or("imx477"))?;
    let default_mode = match sensor {
        Sensor::Imx296 => "full",
        _ => "bin2x2",
    };
    Ok(Command::Synth {
        database: database_path(required("--db", database)?)?,
        field_deg: field_of_view(required("--fov", field)?)?,
        ra_deg,
        dec_deg,
        roll_deg: degrees("--roll", required("--roll", roll)?)?,
        sensor,
        mode: synth_mode(mode.unwrap_or(default_mode), sensor)?,
        out_dir: PathBuf::from(required("--out-dir", out_dir)?),
        stars: stars.map(star_count).transpose()?,
        list: list.map(PathBuf::from),
    })
}

/// A count of stars to render: a whole number, 1 or more.
fn star_count(value: &str) -> Result<usize, ArgsError> {
    match value.parse::<usize>() {
        Ok(count) if count >= 1 => Ok(count),
        _ => Err(bad(
            "--stars",
            value,
            "not a whole number of stars, 1 or more",
        )),
    }
}

/// Collects `--option value` pairs, each option at most once, in the order of `names`; with
/// `positional`, the other arguments are returned in order.
fn options<'a, const N: usize>(
    names: [&'static str; N],
    mut args: impl Iterator<Item = &'a str>,
    positional: bool,
) -> Result<([Option<&'a str>; N], Vec<&'a str>), ArgsError> {
    let mut values = [None; N];
    let mut rest = Vec::new();
    while let Some(arg) = args.next() {
        let Some(slot) = names.iter().position(|name| *name == arg) else {
            if arg.starts_with('-') {
                return Err(ArgsError::UnknownOption(arg.to_string()));
            }
            if !positional {
                return Err(ArgsError::Unexpected(arg.to_string()));
            }
            rest.push(arg);
            continue;
        };
        let option = names[slot];
        let value = args.next().ok_or(ArgsError::MissingValue(option))?;
        if values[slot].replace(value).is_some() {
            return Err(ArgsError::Duplicate(option));
        }
    }
    Ok((values, rest))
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

fn degrees(option: &'static str, value: &str) -> Result<f64, ArgsError> {
    match value.parse::<f64>() {
        Ok(number) if number.is_finite() => Ok(number),
        _ => Err(bad(option, value, "not a number of degrees")),
    }
}

fn field_of_view(value: &str) -> Result<f64, ArgsError> {
    let field = degrees("--fov", value)?;
    if !(field > 0.0 && field < 180.0) {
        return Err(bad("--fov", value, "must be in (0, 180)"));
    }
    Ok(field)
}

/// A thread count: a whole number from 1 to the machine's cores (`solver::check_threads`).
fn thread_count(value: &str) -> Result<usize, ArgsError> {
    let threads = value
        .parse::<usize>()
        .map_err(|_| bad("--threads", value, "not a whole number of threads"))?;
    check_threads(threads).map_err(|reason| bad("--threads", value, &reason))?;
    Ok(threads)
}

/// A database path must end in `.t3db`, as `cyclops-stardb` writes them: its record is the same
/// path with `.record`.
fn database_path(value: &str) -> Result<PathBuf, ArgsError> {
    if Path::new(value).extension() != Some(OsStr::new(DATABASE_EXTENSION)) {
        return Err(bad("--db", value, "a database file must end in .t3db"));
    }
    Ok(PathBuf::from(value))
}

/// The sensors a synthetic frame is written for: those whose `full` and `bin2x2` are known.
fn synth_sensor(value: &str) -> Result<Sensor, ArgsError> {
    match Sensor::from_model(value) {
        Sensor::Unknown => Err(bad("--sensor", value, "expected imx477 or imx296")),
        sensor => Ok(sensor),
    }
}

/// A synthetic frame's mode is one of its sensor's (`full`, `bin2x2`, resolved as the capture
/// resolves them) or `WIDTHxHEIGHT:BITS`, and its image must fit the solver. An IMX477 frame is
/// 12 bits, of even size (a whole number of Bayer cells); an IMX296 frame is 10 bits.
fn synth_mode(value: &str, sensor: Sensor) -> Result<SensorMode, ArgsError> {
    let mode = settings::parse_mode(value)
        .and_then(|mode: ModeArg| mode.resolve(sensor))
        .map_err(|reason| bad("--mode", value, &reason))?
        .mode;
    let bits = match sensor {
        Sensor::Imx296 => 10,
        _ => 12,
    };
    if mode.bit_depth != bits {
        return Err(bad(
            "--mode",
            value,
            &format!("a synthetic {sensor} frame is {bits} bits"),
        ));
    }
    if mode.width < 4 || mode.height < 4 {
        return Err(bad("--mode", value, "width and height must be 4 or more"));
    }
    if sensor == Sensor::Imx477 && (mode.width % 2 != 0 || mode.height % 2 != 0) {
        return Err(bad(
            "--mode",
            value,
            "an IMX477 frame's width and height must be even",
        ));
    }
    if u64::from(mode.width) * u64::from(mode.height) > crate::image::MAX_PIXELS {
        return Err(bad("--mode", value, "larger than the IMX477 frame"));
    }
    Ok(mode)
}
