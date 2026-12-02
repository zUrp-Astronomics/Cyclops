// SOURCE: cyclops — 4_Firmware/capture/src/args.rs
// AUTHOR: engineer
// DATE: 2026-10-11
// STATUS: active

//! The command line of `cyclops-capture`.
//!
//! Hand-written rather than taken from a crate: three options and two commands do not justify a
//! dependency that would run on the Pi.

use std::fmt;
use std::path::PathBuf;

use crate::settings::{self, ModeArg, Requested, Sensor};

/// The help text.
pub const USAGE: &str = "\
usage:
  cyclops-capture capture --mode <MODE> --exposure-us <US> --gain <GAIN> [--frames <N>] [--out <DIR>]
  cyclops-capture modes
  cyclops-capture help

capture   captures raw frames and writes one .cyraw file per frame
          --mode         full, bin2x2, or WIDTHxHEIGHT:BITS for any sensor mode; full and
                         bin2x2 follow the sensor libcamera reports:
                           imx477  full 4056x3040, 12 bits; bin2x2 2028x1520, 12 bits
                           imx296  full 1456x1088, 10 bits, its only mode; no bin2x2
                           other   WIDTHxHEIGHT:BITS only
          --exposure-us  exposure time, in microseconds
          --gain         analogue gain, 1.0 or more
          --frames       number of frames, 1 to 100 (default 3)
          --out          directory the frames are written to (default: current directory)
modes     lists the raw formats and sizes libcamera offers for the camera
help      prints this text

exit status: 0 every frame matches the request, 1 error, 2 bad command line,
             3 frames written but at least one does not match the request
";

/// The most frames one run captures. A full-resolution frame weighs about 18 MB: the bound keeps
/// a mistyped count from filling the card, and keeps the capture loop bounded.
pub const MAX_FRAMES: u32 = 100;

/// Frames captured when `--frames` is not given: more than one, to see whether the settings hold
/// from one frame to the next.
pub const DEFAULT_FRAMES: u32 = 3;

/// What the command line asks for.
#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    Help,
    ListModes,
    Capture(CaptureArgs),
}

/// The arguments of `capture`.
#[derive(Debug, Clone, PartialEq)]
pub struct CaptureArgs {
    /// The mode as named: `full` and `bin2x2` are resolved once the sensor is known
    /// ([`CaptureArgs::requested`]).
    pub mode: ModeArg,
    pub exposure_us: u32,
    pub analogue_gain: f32,
    pub frames: u32,
    pub out_dir: PathBuf,
}

impl CaptureArgs {
    /// What is asked of `sensor`: the mode resolved for it ([`ModeArg::resolve`]), the exposure
    /// and the gain. Refused, with the reason, when the sensor has no such mode.
    pub fn requested(&self, sensor: Sensor) -> Result<Requested, String> {
        Ok(Requested {
            mode: self.mode.resolve(sensor)?,
            exposure_us: self.exposure_us,
            analogue_gain: self.analogue_gain,
        })
    }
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
            ArgsError::Unexpected(a) => write!(f, "unexpected argument `{a}`"),
        }
    }
}

impl std::error::Error for ArgsError {}

const OPTIONS: [&str; 5] = ["--mode", "--exposure-us", "--gain", "--frames", "--out"];

/// Parses the arguments that follow the program name.
pub fn parse<S: AsRef<str>>(args: &[S]) -> Result<Command, ArgsError> {
    let mut args = args.iter().map(|arg| arg.as_ref());
    let command = match args.next() {
        None => return Err(ArgsError::NoCommand),
        Some("capture") => return parse_capture(args).map(Command::Capture),
        Some("modes") => Command::ListModes,
        Some("help" | "--help" | "-h") => Command::Help,
        Some(other) => return Err(ArgsError::UnknownCommand(other.to_string())),
    };
    match args.next() {
        None => Ok(command),
        Some(extra) => Err(ArgsError::Unexpected(extra.to_string())),
    }
}

fn parse_capture<'a>(mut args: impl Iterator<Item = &'a str>) -> Result<CaptureArgs, ArgsError> {
    let mut values: [Option<&str>; OPTIONS.len()] = [None; OPTIONS.len()];
    while let Some(arg) = args.next() {
        let slot = OPTIONS.iter().position(|o| *o == arg).ok_or_else(|| {
            if arg.starts_with('-') {
                ArgsError::UnknownOption(arg.to_string())
            } else {
                ArgsError::Unexpected(arg.to_string())
            }
        })?;
        let option = OPTIONS[slot];
        let value = args.next().ok_or(ArgsError::MissingValue(option))?;
        if values[slot].replace(value).is_some() {
            return Err(ArgsError::Duplicate(option));
        }
    }
    let [mode, exposure, gain, frames, out] = values;

    let mode = required("--mode", mode)?;
    let mode = settings::parse_mode(mode).map_err(|reason| bad("--mode", mode, reason))?;

    let exposure = required("--exposure-us", exposure)?;
    // libcamera carries the exposure time as an i32 count of microseconds.
    let exposure_us = match exposure.parse::<u32>() {
        Ok(us) if us > 0 && i32::try_from(us).is_ok() => us,
        _ => {
            return Err(bad(
                "--exposure-us",
                exposure,
                format!("not an integer from 1 to {}", i32::MAX),
            ));
        }
    };

    let gain = required("--gain", gain)?;
    // libcamera: the analogue gain "cannot be lower than 1.0".
    let analogue_gain = match gain.parse::<f32>() {
        Ok(g) if g.is_finite() && g >= 1.0 => g,
        _ => {
            return Err(bad(
                "--gain",
                gain,
                "not a number of 1.0 or more".to_string(),
            ));
        }
    };

    let frames = match frames {
        None => DEFAULT_FRAMES,
        Some(text) => match text.parse::<u32>() {
            Ok(n) if (1..=MAX_FRAMES).contains(&n) => n,
            _ => {
                return Err(bad(
                    "--frames",
                    text,
                    format!("not an integer from 1 to {MAX_FRAMES}"),
                ));
            }
        },
    };

    let out_dir = match out {
        None => PathBuf::from("."),
        Some("") => return Err(bad("--out", "", "empty directory name".to_string())),
        Some(dir) => PathBuf::from(dir),
    };

    Ok(CaptureArgs {
        mode,
        exposure_us,
        analogue_gain,
        frames,
        out_dir,
    })
}

fn required<'a>(option: &'static str, value: Option<&'a str>) -> Result<&'a str, ArgsError> {
    value.ok_or(ArgsError::MissingOption(option))
}

fn bad(option: &'static str, value: &str, reason: String) -> ArgsError {
    ArgsError::BadValue {
        option,
        value: value.to_string(),
        reason,
    }
}
