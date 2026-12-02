// SOURCE: cyclops — 4_Firmware/capture/src/frame_file.rs
// AUTHOR: engineer
// DATE: 2026-10-11
// STATUS: active

//! The file a captured frame is written to: a text header, then the raw bytes as libcamera
//! delivered them. The format is described in `4_Firmware/capture/FORMAT.md`; this module is its
//! only writer and its reference reader.
//!
//! The reader is strict: an unknown key, a missing key, a duplicate or a payload of the wrong
//! length is an error, never a default. A file that reads back is a file whose every field was
//! written by this program.

use std::collections::HashMap;
use std::fmt;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use crate::settings::{
    AppliedMode, Binning, Crop, FrameMetadata, ModeRequest, Requested, SensorMode,
};

/// First line of every frame file: the format and its version.
pub const MAGIC: &str = "CYCLOPS-RAW 1";

/// Extension of a frame file.
pub const EXTENSION: &str = "cyraw";

/// The longest header the reader accepts, in bytes. A header is a few hundred bytes; the bound
/// keeps the reader from scanning a whole raw frame for the end of a header that is not there.
pub const MAX_HEADER_BYTES: usize = 4096;

/// Everything known about one frame, except its pixels.
#[derive(Debug, Clone, PartialEq)]
pub struct FrameHeader {
    /// libcamera's `properties::Model` of the camera (`imx477` for the HQ camera, `imx296` for
    /// InnoMaker's monochrome IMX296).
    pub camera_model: String,
    /// libcamera's camera id: the sensor's path in the device tree.
    pub camera_id: String,
    /// Version of the libcamera library the program ran against, as it reports itself.
    pub libcamera_version: String,
    /// Rank of the frame in this run of the program, from 0.
    pub frame_index: u32,
    /// libcamera's frame sequence number: consecutive frames have consecutive numbers, so a gap
    /// means the sensor produced frames that were not delivered.
    pub frame_sequence: u32,
    /// libcamera's pixel format name of the data (`SRGGB12_CSI2P` on the IMX477, `R10_CSI2P` on
    /// the monochrome IMX296).
    pub pixel_format: String,
    pub width: u32,
    pub height: u32,
    /// Bytes from the start of one line of the data to the start of the next.
    pub stride: u32,
    /// Length of the data that follows the header.
    pub data_bytes: u64,
    pub requested: Requested,
    pub metadata: FrameMetadata,
    pub applied_mode: AppliedMode,
}

/// Why a frame file cannot be written or read.
#[derive(Debug)]
pub enum FormatError {
    Io {
        path: PathBuf,
        error: io::Error,
    },
    /// The target file exists already: a capture never overwrites one.
    Exists(PathBuf),
    /// No empty line ends the header within [`MAX_HEADER_BYTES`].
    NoHeaderEnd,
    NotUtf8,
    BadMagic(String),
    BadLine(String),
    UnknownKey(String),
    DuplicateKey(String),
    MissingKey(&'static str),
    BadValue {
        key: &'static str,
        value: String,
        reason: String,
    },
    /// A text value would break the line structure of the header.
    Unwritable {
        key: &'static str,
    },
    /// The payload is not the length the header declares.
    DataLength {
        declared: u64,
        actual: u64,
    },
    /// The header declares less data than its own geometry needs.
    ShortFrame {
        data_bytes: u64,
        needed: u64,
    },
}

impl fmt::Display for FormatError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FormatError::Io { path, error } => write!(f, "{}: {error}", path.display()),
            FormatError::Exists(path) => write!(f, "{} exists already", path.display()),
            FormatError::NoHeaderEnd => {
                write!(
                    f,
                    "no end of header within the first {MAX_HEADER_BYTES} bytes"
                )
            }
            FormatError::NotUtf8 => write!(f, "the header is not UTF-8 text"),
            FormatError::BadMagic(line) => write!(f, "first line is `{line}`, not `{MAGIC}`"),
            FormatError::BadLine(line) => write!(f, "header line `{line}` is not key=value"),
            FormatError::UnknownKey(key) => write!(f, "unknown header key `{key}`"),
            FormatError::DuplicateKey(key) => write!(f, "header key `{key}` appears twice"),
            FormatError::MissingKey(key) => write!(f, "header key `{key}` is missing"),
            FormatError::BadValue { key, value, reason } => {
                write!(f, "header key `{key}` = `{value}`: {reason}")
            }
            FormatError::Unwritable { key } => {
                write!(f, "value of `{key}` holds a line break or is empty")
            }
            FormatError::DataLength { declared, actual } => {
                write!(
                    f,
                    "header declares {declared} bytes of data, the file holds {actual}"
                )
            }
            FormatError::ShortFrame { data_bytes, needed } => write!(
                f,
                "{data_bytes} bytes of data cannot hold stride × height = {needed} bytes"
            ),
        }
    }
}

impl std::error::Error for FormatError {}

/// Every key of the header, in the order the writer emits them.
const KEYS: [&str; 20] = [
    "camera_model",
    "camera_id",
    "libcamera_version",
    "frame_index",
    "frame_sequence",
    "sensor_timestamp_ns",
    "pixel_format",
    "width",
    "height",
    "stride",
    "data_bytes",
    "requested_mode",
    "requested_binning",
    "requested_exposure_us",
    "requested_analogue_gain",
    "applied_mode",
    "applied_analog_crop",
    "applied_binning",
    "applied_exposure_us",
    "applied_analogue_gain",
];

/// Written for a binning that is not known.
const NO_BINNING: &str = "none";

impl FrameHeader {
    /// The header as text, empty line included.
    pub fn encode(&self) -> Result<String, FormatError> {
        check_geometry(self.stride, self.height, self.data_bytes)?;
        for (key, value) in [
            ("camera_model", &self.camera_model),
            ("camera_id", &self.camera_id),
            ("libcamera_version", &self.libcamera_version),
            ("pixel_format", &self.pixel_format),
        ] {
            if value.is_empty() || value.contains(['\n', '\r']) {
                return Err(FormatError::Unwritable { key });
            }
        }
        for (key, gain) in [
            ("requested_analogue_gain", self.requested.analogue_gain),
            ("applied_analogue_gain", self.metadata.analogue_gain),
        ] {
            if !gain.is_finite() {
                return Err(FormatError::BadValue {
                    key,
                    value: gain.to_string(),
                    reason: "not a finite number".into(),
                });
            }
        }

        // Rust prints an f32 with the fewest digits that read back to the same f32: the gains
        // survive the round trip exactly.
        let values: [String; KEYS.len()] = [
            self.camera_model.clone(),
            self.camera_id.clone(),
            self.libcamera_version.clone(),
            self.frame_index.to_string(),
            self.frame_sequence.to_string(),
            self.metadata.sensor_timestamp_ns.to_string(),
            self.pixel_format.clone(),
            self.width.to_string(),
            self.height.to_string(),
            self.stride.to_string(),
            self.data_bytes.to_string(),
            self.requested.mode.mode.to_string(),
            binning_text(self.requested.mode.expected_binning),
            self.requested.exposure_us.to_string(),
            self.requested.analogue_gain.to_string(),
            self.applied_mode.mode.to_string(),
            self.applied_mode.analog_crop.to_string(),
            binning_text(self.applied_mode.binning),
            self.metadata.exposure_us.to_string(),
            self.metadata.analogue_gain.to_string(),
        ];

        let mut text = String::with_capacity(512);
        text.push_str(MAGIC);
        text.push('\n');
        for (key, value) in KEYS.iter().zip(values.iter()) {
            text.push_str(key);
            text.push('=');
            text.push_str(value);
            text.push('\n');
        }
        text.push('\n');
        Ok(text)
    }

    /// The file name of this frame: mode, rank in the run, sensor timestamp.
    pub fn file_name(&self) -> String {
        let mode = self.applied_mode.mode;
        format!(
            "{}x{}-{}bit-f{:03}-t{}.{EXTENSION}",
            mode.width,
            mode.height,
            mode.bit_depth,
            self.frame_index,
            self.metadata.sensor_timestamp_ns
        )
    }
}

fn binning_text(binning: Option<Binning>) -> String {
    binning.map_or_else(|| NO_BINNING.to_string(), |b| b.to_string())
}

fn check_geometry(stride: u32, height: u32, data_bytes: u64) -> Result<(), FormatError> {
    let needed = u64::from(stride) * u64::from(height);
    if data_bytes < needed {
        return Err(FormatError::ShortFrame { data_bytes, needed });
    }
    Ok(())
}

/// The header as bytes, once checked against the data it introduces.
fn encode_for(header: &FrameHeader, data: &[u8]) -> Result<String, FormatError> {
    let text = header.encode()?;
    let actual = data.len() as u64;
    if actual != header.data_bytes {
        return Err(FormatError::DataLength {
            declared: header.data_bytes,
            actual,
        });
    }
    Ok(text)
}

/// Saves a frame in `dir`, under [`FrameHeader::file_name`], and returns its path.
///
/// The frame is written to a `.part` file, flushed to the card, then renamed: a power cut leaves
/// either no file or a complete one, never a truncated frame under a final name. An existing file
/// is never overwritten.
pub fn save(dir: &Path, header: &FrameHeader, data: &[u8]) -> Result<PathBuf, FormatError> {
    let text = encode_for(header, data)?;
    let path = dir.join(header.file_name());
    if path.exists() {
        return Err(FormatError::Exists(path));
    }
    let part = dir.join(format!("{}.part", header.file_name()));

    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&part)
        .map_err(|error| io_at(&part, error))?;
    file.write_all(text.as_bytes())
        .and_then(|()| file.write_all(data))
        .and_then(|()| file.sync_all())
        .map_err(|error| io_at(&part, error))?;
    drop(file);
    fs::rename(&part, &path).map_err(|error| io_at(&path, error))?;
    Ok(path)
}

fn io_at(path: &Path, error: io::Error) -> FormatError {
    FormatError::Io {
        path: path.to_path_buf(),
        error,
    }
}

/// Reads a frame file whole: its header, and its data.
pub fn read_file(path: &Path) -> Result<(FrameHeader, Vec<u8>), FormatError> {
    let bytes = fs::read(path).map_err(|error| io_at(path, error))?;
    let (header, data) = parse(&bytes)?;
    let data = data.to_vec();
    Ok((header, data))
}

/// Parses a frame held in memory: its header, and a view of its data.
pub fn parse(bytes: &[u8]) -> Result<(FrameHeader, &[u8]), FormatError> {
    let window = &bytes[..bytes.len().min(MAX_HEADER_BYTES)];
    let end = window
        .windows(2)
        .position(|pair| pair == b"\n\n")
        .ok_or(FormatError::NoHeaderEnd)?;
    let text = std::str::from_utf8(&bytes[..end]).map_err(|_| FormatError::NotUtf8)?;
    let data = &bytes[end + 2..];

    let mut lines = text.split('\n');
    let magic = lines.next().unwrap_or_default();
    if magic != MAGIC {
        return Err(FormatError::BadMagic(magic.to_string()));
    }
    let mut fields: HashMap<&'static str, &str> = HashMap::with_capacity(KEYS.len());
    for line in lines {
        let (key, value) = line
            .split_once('=')
            .ok_or_else(|| FormatError::BadLine(line.to_string()))?;
        let known = KEYS
            .iter()
            .find(|k| **k == key)
            .ok_or_else(|| FormatError::UnknownKey(key.to_string()))?;
        if fields.insert(*known, value).is_some() {
            return Err(FormatError::DuplicateKey(key.to_string()));
        }
    }
    let fields = Fields(fields);

    let header = FrameHeader {
        camera_model: fields.text("camera_model")?,
        camera_id: fields.text("camera_id")?,
        libcamera_version: fields.text("libcamera_version")?,
        frame_index: fields.number("frame_index")?,
        frame_sequence: fields.number("frame_sequence")?,
        pixel_format: fields.text("pixel_format")?,
        width: fields.number("width")?,
        height: fields.number("height")?,
        stride: fields.number("stride")?,
        data_bytes: fields.number("data_bytes")?,
        requested: Requested {
            mode: ModeRequest {
                mode: fields.with("requested_mode", SensorMode::parse)?,
                expected_binning: fields.with("requested_binning", parse_binning)?,
            },
            exposure_us: fields.number("requested_exposure_us")?,
            analogue_gain: fields.gain("requested_analogue_gain")?,
        },
        metadata: FrameMetadata {
            sensor_timestamp_ns: fields.number("sensor_timestamp_ns")?,
            exposure_us: fields.number("applied_exposure_us")?,
            analogue_gain: fields.gain("applied_analogue_gain")?,
        },
        applied_mode: AppliedMode {
            mode: fields.with("applied_mode", SensorMode::parse)?,
            analog_crop: fields.with("applied_analog_crop", Crop::parse)?,
            binning: fields.with("applied_binning", parse_binning)?,
        },
    };

    check_geometry(header.stride, header.height, header.data_bytes)?;
    let actual = data.len() as u64;
    if actual != header.data_bytes {
        return Err(FormatError::DataLength {
            declared: header.data_bytes,
            actual,
        });
    }
    Ok((header, data))
}

fn parse_binning(text: &str) -> Result<Option<Binning>, String> {
    if text == NO_BINNING {
        Ok(None)
    } else {
        Binning::parse(text).map(Some)
    }
}

struct Fields<'a>(HashMap<&'static str, &'a str>);

impl Fields<'_> {
    fn raw(&self, key: &'static str) -> Result<&str, FormatError> {
        self.0.get(key).copied().ok_or(FormatError::MissingKey(key))
    }

    fn with<T>(
        &self,
        key: &'static str,
        parse: impl Fn(&str) -> Result<T, String>,
    ) -> Result<T, FormatError> {
        let value = self.raw(key)?;
        parse(value).map_err(|reason| FormatError::BadValue {
            key,
            value: value.to_string(),
            reason,
        })
    }

    fn text(&self, key: &'static str) -> Result<String, FormatError> {
        self.with(key, |value| {
            if value.is_empty() {
                Err("empty".to_string())
            } else {
                Ok(value.to_string())
            }
        })
    }

    fn number<T: std::str::FromStr>(&self, key: &'static str) -> Result<T, FormatError> {
        self.with(key, |value| {
            value
                .parse()
                .map_err(|_| "not a non-negative integer of the expected size".to_string())
        })
    }

    fn gain(&self, key: &'static str) -> Result<f32, FormatError> {
        self.with(key, |value| match value.parse::<f32>() {
            Ok(gain) if gain.is_finite() => Ok(gain),
            _ => Err("not a finite number".to_string()),
        })
    }
}
