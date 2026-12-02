//! What `cam` says of its frames, read from its standard output and its standard error: the
//! metadata of each frame, the camera, the libcamera version. The frames' files carry only their
//! pixels; a saved frame's header takes the rest from here.
//!
//! `cam --metadata` prints, for each completed request, a line that starts with the buffer's
//! timestamp, in seconds, and names the frame's sequence — the number in its file's name — then one
//! line per control of the request's metadata, after a tab:
//!
//! ```text
//! Using camera /base/soc/i2c0mux/i2c@1/imx296@1a as cam0
//! 3493.125000 (1.00 fps) cam0-stream0 seq: 000012 bytesused: 1984512
//!         ExposureTime = 29994
//!         AnalogueGain = 3.548387
//!         SensorTimestamp = 3493125000000
//! ```
//!
//! Read as it comes, a line at a time, tolerantly: a line that is not of these shapes is skipped,
//! a value that does not read is absent. A frame whose lines were not read is saved all the same,
//! its header's applied settings then the requested ones, and its sidecar says so.

use std::collections::VecDeque;

/// The frames whose metadata is kept: a few seconds at one frame a second.
pub const KEPT: usize = 32;

/// What `cam --metadata` said of one frame.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct FrameMeta {
    pub sequence: u64,
    /// The buffer's timestamp, the start of its line, ns.
    pub buffer_timestamp_ns: Option<u64>,
    /// `SensorTimestamp`, ns.
    pub sensor_timestamp_ns: Option<u64>,
    /// `ExposureTime`, µs.
    pub exposure_us: Option<u32>,
    /// `AnalogueGain`.
    pub analogue_gain: Option<f32>,
}

impl FrameMeta {
    /// The sensor's date of the frame, ns, and where it comes from.
    pub fn timestamp_ns(&self) -> Option<(u64, &'static str)> {
        self.sensor_timestamp_ns
            .filter(|&t| t > 0)
            .map(|t| (t, "SensorTimestamp"))
            .or_else(|| {
                self.buffer_timestamp_ns
                    .filter(|&t| t > 0)
                    .map(|t| (t, "cam's buffer timestamp"))
            })
    }
}

/// What a run of `cam` said.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CamReport {
    /// The camera's id, from `Using camera <id> as cam0`.
    pub camera_id: Option<String>,
    /// The libcamera version, from its log line `libcamera v…`.
    pub libcamera_version: Option<String>,
    /// The last [`KEPT`] frames' metadata, oldest first.
    pub frames: VecDeque<FrameMeta>,
    /// cam refused `--metadata`: a line of its standard error names it.
    pub metadata_refused: bool,
}

/// The sequence of a frame line: the digits after ` seq: `.
fn sequence_of(line: &str) -> Option<u64> {
    let rest = &line[line.find(" seq: ")? + 6..];
    let digits: &str = &rest[..rest
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(rest.len())];
    digits.parse().ok()
}

/// The timestamp at the start of a frame line, `SECONDS.MICROS`, in ns.
fn line_timestamp_ns(line: &str) -> Option<u64> {
    let first = line.split_whitespace().next()?;
    let (seconds, micros) = first.split_once('.')?;
    if micros.len() != 6 {
        return None;
    }
    let seconds: u64 = seconds.parse().ok()?;
    let micros: u64 = micros.parse().ok()?;
    seconds
        .checked_mul(1_000_000_000)?
        .checked_add(micros * 1000)
}

impl CamReport {
    /// The metadata of the frame `sequence`, if `cam` said it.
    pub fn frame(&self, sequence: u64) -> Option<FrameMeta> {
        self.frames
            .iter()
            .rev()
            .find(|meta| meta.sequence == sequence)
            .copied()
    }

    /// The camera's model, as its device tree node names it (`…/imx296@1a` → `imx296`).
    pub fn camera_model(&self) -> Option<String> {
        let node = self.camera_id.as_deref()?.rsplit('/').next()?;
        let model = node.split('@').next()?;
        (!model.is_empty()).then(|| model.to_string())
    }

    /// Takes a line of `cam`'s standard output.
    pub fn stdout_line(&mut self, line: &str) {
        if let Some(rest) = line.strip_prefix("Using camera ") {
            let id = rest.rsplit_once(" as ").map_or(rest, |(id, _)| id).trim();
            if !id.is_empty() {
                self.camera_id = Some(id.to_string());
            }
            return;
        }
        if let Some(sequence) = sequence_of(line) {
            if self.frames.len() == KEPT {
                self.frames.pop_front();
            }
            self.frames.push_back(FrameMeta {
                sequence,
                buffer_timestamp_ns: line_timestamp_ns(line),
                ..FrameMeta::default()
            });
            return;
        }
        // A control of the last frame's metadata: indented, `Name = value`.
        if !line.starts_with(char::is_whitespace) {
            return;
        }
        let Some((name, value)) = line.trim().split_once(" = ") else {
            return;
        };
        let Some(meta) = self.frames.back_mut() else {
            return;
        };
        let value = value.trim();
        match name {
            "ExposureTime" => meta.exposure_us = value.parse().ok(),
            "AnalogueGain" => {
                meta.analogue_gain = value.parse().ok().filter(|g: &f32| g.is_finite())
            }
            "SensorTimestamp" => meta.sensor_timestamp_ns = value.parse().ok(),
            _ => {}
        }
    }

    /// Takes a line of `cam`'s standard error.
    pub fn stderr_line(&mut self, line: &str) {
        // cam's own refusal of an option (`Invalid option --metadata`), not its usage, which
        // lists every option.
        let lower = line.to_ascii_lowercase();
        if lower.contains("--metadata")
            && ["invalid", "unrecognized", "unknown"]
                .iter()
                .any(|word| lower.contains(word))
        {
            self.metadata_refused = true;
        }
        if self.libcamera_version.is_none()
            && let Some(at) = line.find("libcamera v")
        {
            let version = line[at + "libcamera ".len()..]
                .split_whitespace()
                .next()
                .unwrap_or("");
            if !version.is_empty() {
                self.libcamera_version = Some(version.to_string());
            }
        }
    }
}
