// SOURCE: cyclops — 4_Firmware/capture/src/settings.rs
// AUTHOR: engineer
// DATE: 2026-10-11
// STATUS: active

//! What was asked of the camera, what libcamera reports it did, and the comparison between the two;
//! the sensors Cyclops knows, their modes and their tolerances.
//!
//! Nothing here touches libcamera: the camera code fills these types from libcamera's reports, and
//! everything that decides something about them is here, where a PC can test it.

use std::fmt;
use std::time::Duration;

/// A sensor mode as libcamera's raw path names it: the sensor's output size and its bit depth.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SensorMode {
    pub width: u32,
    pub height: u32,
    pub bit_depth: u32,
}

impl fmt::Display for SensorMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}x{}:{}", self.width, self.height, self.bit_depth)
    }
}

impl SensorMode {
    /// Parses `WIDTHxHEIGHT:BITS`, the form [`Display`](fmt::Display) writes.
    pub fn parse(text: &str) -> Result<Self, String> {
        let (size, bits) = text
            .split_once(':')
            .ok_or_else(|| format!("`{text}` is not WIDTHxHEIGHT:BITS"))?;
        let (width, height) = size
            .split_once('x')
            .ok_or_else(|| format!("`{size}` is not WIDTHxHEIGHT"))?;
        let mode = SensorMode {
            width: parse_positive(width, "width")?,
            height: parse_positive(height, "height")?,
            bit_depth: parse_positive(bits, "bit depth")?,
        };
        Ok(mode)
    }
}

/// How many sensor pixels, per axis, make one output pixel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Binning {
    pub x: u32,
    pub y: u32,
}

impl fmt::Display for Binning {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}x{}", self.x, self.y)
    }
}

impl Binning {
    /// Parses `XxY`, the form [`Display`](fmt::Display) writes.
    pub fn parse(text: &str) -> Result<Self, String> {
        let (x, y) = text
            .split_once('x')
            .ok_or_else(|| format!("`{text}` is not XxY"))?;
        Ok(Binning {
            x: parse_positive(x, "binning")?,
            y: parse_positive(y, "binning")?,
        })
    }
}

/// The part of the pixel array the sensor reads out (libcamera's "analogue crop"), in pixel-array
/// coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Crop {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

impl fmt::Display for Crop {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{},{},{}x{}", self.x, self.y, self.width, self.height)
    }
}

impl Crop {
    /// Parses `X,Y,WIDTHxHEIGHT`, the form [`Display`](fmt::Display) writes.
    pub fn parse(text: &str) -> Result<Self, String> {
        let mut parts = text.splitn(3, ',');
        let (Some(x), Some(y), Some(size)) = (parts.next(), parts.next(), parts.next()) else {
            return Err(format!("`{text}` is not X,Y,WIDTHxHEIGHT"));
        };
        let (width, height) = size
            .split_once('x')
            .ok_or_else(|| format!("`{size}` is not WIDTHxHEIGHT"))?;
        Ok(Crop {
            x: x.parse()
                .map_err(|_| format!("crop x `{x}` is not an integer"))?,
            y: y.parse()
                .map_err(|_| format!("crop y `{y}` is not an integer"))?,
            width: parse_positive(width, "crop width")?,
            height: parse_positive(height, "crop height")?,
        })
    }
}

/// The binning a mode applies, derived from what libcamera reports: the analogue crop divided by
/// the output size.
///
/// `None` when the division is not exact on both axes: such a mode crops or scales in a way that
/// is not a whole binning factor, and claiming one would be a guess.
pub fn derive_binning(crop: Crop, width: u32, height: u32) -> Option<Binning> {
    if width == 0 || height == 0 || crop.width < width || crop.height < height {
        return None;
    }
    if !crop.width.is_multiple_of(width) || !crop.height.is_multiple_of(height) {
        return None;
    }
    Some(Binning {
        x: crop.width / width,
        y: crop.height / height,
    })
}

/// A requested mode, and the binning it is expected to apply when that is known.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModeRequest {
    pub mode: SensorMode,
    pub expected_binning: Option<Binning>,
}

/// IMX477 full resolution, 12 bits.
///
/// Mode table of the IMX477 driver of the Raspberry Pi kernel (`drivers/media/i2c/imx477.c`,
/// `supported_modes[]`, branch `rpi-6.18.y`): 4056×3040 read from a 4056×3040 crop.
pub const IMX477_FULL: ModeRequest = ModeRequest {
    mode: SensorMode {
        width: 4056,
        height: 3040,
        bit_depth: 12,
    },
    expected_binning: Some(Binning { x: 1, y: 1 }),
};

/// IMX477 2×2 binned, 12 bits.
///
/// Same mode table: 2028×1520 read from the full 4056×3040 crop ("2x2 binned 40fps mode").
pub const IMX477_BIN2X2: ModeRequest = ModeRequest {
    mode: SensorMode {
        width: 2028,
        height: 1520,
        bit_depth: 12,
    },
    expected_binning: Some(Binning { x: 2, y: 2 }),
};

/// IMX296 full resolution, 10 bits: the sensor's only mode.
///
/// IMX296 driver of the Raspberry Pi kernel (`drivers/media/i2c/imx296.c`, branch `rpi-6.18.y`):
/// the pixel array is 1456×1088 (`IMX296_PIXEL_ARRAY_WIDTH`, `_HEIGHT`), the default crop is the
/// whole array (`imx296_init_state`), the bus format is 10 bits (`MEDIA_BUS_FMT_Y10_1X10` on the
/// monochrome sensor, `SRGGB10_1X10` and its kin on the colour one), and `imx296_enum_frame_size`
/// offers that one size: "Binning does not seem to work on either mono or colour sensor
/// variants".
pub const IMX296_FULL: ModeRequest = ModeRequest {
    mode: SensorMode {
        width: 1456,
        height: 1088,
        bit_depth: 10,
    },
    expected_binning: Some(Binning { x: 1, y: 1 }),
};

/// A camera sensor, as libcamera names it (`properties::Model`).
///
/// The monochrome and the colour variants of a sensor carry the same name: libcamera takes it from
/// the kernel driver's entity, which is `imx296` for both (only the tuning file the Raspberry Pi
/// pipeline loads gets a `_mono` suffix, `pipeline/rpi/common/pipeline_base.cpp`,
/// `CameraData::loadIPA`). What the bytes of a frame hold is said by its pixel format, not here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sensor {
    /// Sony IMX477, the Raspberry Pi HQ camera (colour).
    Imx477,
    /// Sony IMX296, InnoMaker's monochrome board or the Raspberry Pi Global Shutter camera.
    Imx296,
    /// Any other sensor: only an explicit `WIDTHxHEIGHT:BITS` mode is asked of it.
    Unknown,
}

impl Sensor {
    /// The sensor of a camera whose libcamera model is `model`.
    pub fn from_model(model: &str) -> Sensor {
        match model {
            "imx477" => Sensor::Imx477,
            "imx296" => Sensor::Imx296,
            _ => Sensor::Unknown,
        }
    }

    /// The tolerances a frame of this sensor is judged with, and the margin of its frame
    /// durations.
    ///
    /// An unknown sensor has none of its own: it is given the IMX477's, the widest of the two
    /// known sensors, which say nothing of how that sensor rounds.
    pub fn tolerances(self) -> Tolerances {
        match self {
            Sensor::Imx477 | Sensor::Unknown => IMX477_TOLERANCES,
            Sensor::Imx296 => IMX296_TOLERANCES,
        }
    }
}

impl fmt::Display for Sensor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Sensor::Imx477 => "imx477",
            Sensor::Imx296 => "imx296",
            Sensor::Unknown => "unknown",
        })
    }
}

/// A mode as the command line names it: an alias, resolved once the sensor is known, or an
/// explicit mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModeArg {
    /// The sensor's full resolution: [`IMX477_FULL`], [`IMX296_FULL`].
    Full,
    /// The sensor's 2×2 binned mode: [`IMX477_BIN2X2`]; the IMX296 has none.
    Bin2x2,
    /// `WIDTHxHEIGHT:BITS`, asked as it is of any sensor.
    Explicit(SensorMode),
}

impl fmt::Display for ModeArg {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ModeArg::Full => f.write_str("full"),
            ModeArg::Bin2x2 => f.write_str("bin2x2"),
            ModeArg::Explicit(mode) => mode.fmt(f),
        }
    }
}

/// Parses a mode argument: `full`, `bin2x2`, or an explicit `WIDTHxHEIGHT:BITS`.
pub fn parse_mode(text: &str) -> Result<ModeArg, String> {
    match text {
        "full" => Ok(ModeArg::Full),
        "bin2x2" => Ok(ModeArg::Bin2x2),
        other => SensorMode::parse(other)
            .map(ModeArg::Explicit)
            .map_err(|reason| format!("{reason} (expected full, bin2x2 or WIDTHxHEIGHT:BITS)")),
    }
}

impl ModeArg {
    /// The mode asked of `sensor`. An alias the sensor has no mode for is refused, with the
    /// reason: asking libcamera for a mode that does not exist would only be refused later, and
    /// less clearly.
    ///
    /// An explicit mode carries no binning expectation: the binning is then only reported.
    pub fn resolve(self, sensor: Sensor) -> Result<ModeRequest, String> {
        match (self, sensor) {
            (ModeArg::Explicit(mode), _) => Ok(ModeRequest {
                mode,
                expected_binning: None,
            }),
            (ModeArg::Full, Sensor::Imx477) => Ok(IMX477_FULL),
            (ModeArg::Bin2x2, Sensor::Imx477) => Ok(IMX477_BIN2X2),
            (ModeArg::Full, Sensor::Imx296) => Ok(IMX296_FULL),
            (ModeArg::Bin2x2, Sensor::Imx296) => Err(format!(
                "the IMX296 has no 2x2 binned mode: its driver offers one mode, {} \
                 (`--mode full`)",
                IMX296_FULL.mode
            )),
            (alias, Sensor::Unknown) => Err(format!(
                "`{alias}` names a mode of the IMX477 or the IMX296, and this camera is neither: \
                 ask its mode as WIDTHxHEIGHT:BITS (`cyclops-capture modes` lists them)"
            )),
        }
    }
}

/// What the program asks of the camera.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Requested {
    pub mode: ModeRequest,
    pub exposure_us: u32,
    pub analogue_gain: f32,
}

/// What a completed libcamera request reports in its metadata, as read: absent when libcamera did
/// not report it.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ReportedMetadata {
    pub sensor_timestamp_ns: Option<i64>,
    pub exposure_us: Option<i32>,
    pub analogue_gain: Option<f32>,
}

/// The metadata of one frame, once checked: every value present and meaningful.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FrameMetadata {
    pub sensor_timestamp_ns: u64,
    pub exposure_us: u32,
    pub analogue_gain: f32,
}

/// Why a frame's metadata cannot be used.
#[derive(Debug, Clone, PartialEq)]
pub enum MetadataError {
    /// libcamera did not report these controls for the frame.
    Missing(Vec<&'static str>),
    /// libcamera reported a value that cannot describe a real frame.
    Invalid {
        control: &'static str,
        value: String,
    },
}

impl fmt::Display for MetadataError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            MetadataError::Missing(controls) => {
                write!(f, "libcamera did not report {}", controls.join(", "))
            }
            MetadataError::Invalid { control, value } => {
                write!(
                    f,
                    "libcamera reported {control} = {value}, which no frame can have"
                )
            }
        }
    }
}

impl ReportedMetadata {
    /// Checks the reported metadata. A frame without a sensor timestamp, an exposure or a gain is
    /// rejected: those are the facts the trial exists to establish.
    pub fn interpret(&self) -> Result<FrameMetadata, MetadataError> {
        let mut missing = Vec::new();
        if self.sensor_timestamp_ns.is_none() {
            missing.push("SensorTimestamp");
        }
        if self.exposure_us.is_none() {
            missing.push("ExposureTime");
        }
        if self.analogue_gain.is_none() {
            missing.push("AnalogueGain");
        }
        let (Some(timestamp), Some(exposure), Some(gain)) = (
            self.sensor_timestamp_ns,
            self.exposure_us,
            self.analogue_gain,
        ) else {
            return Err(MetadataError::Missing(missing));
        };

        // libcamera's SensorTimestamp is the start of exposure of the first line, in nanoseconds
        // of CLOCK_BOOTTIME: zero or negative is not a time a frame can have been taken.
        let sensor_timestamp_ns = u64::try_from(timestamp)
            .ok()
            .filter(|&t| t > 0)
            .ok_or_else(|| invalid("SensorTimestamp", timestamp))?;
        let exposure_us = u32::try_from(exposure)
            .ok()
            .filter(|&e| e > 0)
            .ok_or_else(|| invalid("ExposureTime", exposure))?;
        if !gain.is_finite() || gain <= 0.0 {
            return Err(invalid("AnalogueGain", gain));
        }
        Ok(FrameMetadata {
            sensor_timestamp_ns,
            exposure_us,
            analogue_gain: gain,
        })
    }
}

fn invalid(control: &'static str, value: impl fmt::Display) -> MetadataError {
    MetadataError::Invalid {
        control,
        value: value.to_string(),
    }
}

/// The sensor mode in force, as libcamera reports it once the camera is configured.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AppliedMode {
    pub mode: SensorMode,
    pub analog_crop: Crop,
    pub binning: Option<Binning>,
}

impl AppliedMode {
    /// The applied mode, with its binning derived from the crop and the output size.
    pub fn new(mode: SensorMode, analog_crop: Crop) -> Self {
        AppliedMode {
            mode,
            analog_crop,
            binning: derive_binning(analog_crop, mode.width, mode.height),
        }
    }
}

/// How far what a sensor applied may be from what was asked, and the room its frames need beyond
/// their exposure. Each sensor has its own, derived from how libcamera's Raspberry Pi IPA drives
/// it (`src/ipa/rpi/cam_helper/cam_helper_<sensor>.cpp`, libcamera `v0.7.2+rpt20260817`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tolerances {
    /// Exposure tolerance, absolute part, in µs: the rounding of an exposure to whole lines.
    pub exposure_us: u32,
    /// Exposure tolerance, relative part, of the request. The tolerance is the larger of the two.
    pub exposure_rel: f64,
    /// Analogue gain tolerance, relative, of the request: the step of the sensor's gain code.
    pub gain_rel: f64,
    /// Room left between the shortest and the longest frame duration asked of libcamera, in µs
    /// (see [`frame_duration_limits_us`]).
    pub frame_duration_margin_us: u32,
}

/// The IMX477's tolerances.
///
/// - **Exposure, 100 µs or 1 %.** The sensor exposes a whole number of lines: the applied exposure
///   is the requested one rounded to a line. The IMX477 driver runs at 840 Mpixel/s
///   (`IMX477_PIXEL_RATE`) with lines of at most 0xfff0 pixels (`IMX477_LINE_LENGTH_MAX`), so one
///   line lasts at most 78 µs. 100 µs covers that rounding, and is far below any exposure used on
///   stars.
/// - **Gain, 2.5 %.** The sensor applies a gain code, not a real number. In
///   `cam_helper_imx477.cpp`, the gain is 1024 / (1024 − code) and the code is the request
///   truncated, so the applied gain can fall short by one code step, about gain/1024 of the gain:
///   2.2 % at the sensor's maximum (code 978, gain 22.26, `IMX477_ANA_GAIN_MAX` in the driver).
/// - **Frame duration margin, 10 ms.** The IPA makes a frame at least 22 lines longer than its
///   exposure (`frameIntegrationDiff`, `cam_helper_imx477.cpp`). 22 lines last at most 1.7 ms
///   (78 µs per line): 10 ms is ample.
pub const IMX477_TOLERANCES: Tolerances = Tolerances {
    exposure_us: 100,
    exposure_rel: 0.01,
    gain_rel: 0.025,
    frame_duration_margin_us: 10_000,
};

/// The IMX296's tolerances, from `cam_helper_imx296.cpp`.
///
/// - **Exposure, 20 µs or 1 %.** A line lasts `timePerLine` = 550 / 37.125 MHz = 14.8 µs (the
///   driver's line, `IMX296_HMAX` 1100 periods of 74.25 MHz, is the same). The IPA programs
///   (exposure − 14.26 µs) / `timePerLine` lines, truncated, and reports lines × `timePerLine` +
///   14.26 µs: the applied exposure falls short of the request by less than one line. 20 µs covers
///   it.
/// - **Gain, 1.5 %.** The gain code is 200 × log₁₀(gain), truncated, and the gain 10^(code / 200):
///   one code step is a factor 10^(1/200), so the applied gain falls short by at most 1.15 %. The
///   code stops at 239 (`maxGainCode`), a gain of 15.67: a request above it comes back as that.
/// - **Frame duration margin, 1 ms.** The IPA makes a frame at least 4 lines longer than its
///   exposure (`frameIntegrationDiff`), 59 µs: 1 ms is ample.
pub const IMX296_TOLERANCES: Tolerances = Tolerances {
    exposure_us: 20,
    exposure_rel: 0.01,
    gain_rel: 0.015,
    frame_duration_margin_us: 1_000,
};

/// One way in which what libcamera applied differs from what was asked.
#[derive(Debug, Clone, PartialEq)]
pub enum Mismatch {
    Mode {
        requested: SensorMode,
        applied: SensorMode,
    },
    Binning {
        expected: Binning,
        applied: Option<Binning>,
    },
    Exposure {
        requested_us: u32,
        applied_us: u32,
    },
    Gain {
        requested: f32,
        applied: f32,
    },
}

impl fmt::Display for Mismatch {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Mismatch::Mode { requested, applied } => {
                write!(f, "mode {applied} applied, {requested} requested")
            }
            Mismatch::Binning { expected, applied } => match applied {
                Some(applied) => write!(f, "binning {applied} applied, {expected} expected"),
                None => write!(f, "no whole binning applied, {expected} expected"),
            },
            Mismatch::Exposure {
                requested_us,
                applied_us,
            } => write!(
                f,
                "exposure {applied_us} µs applied, {requested_us} µs requested"
            ),
            Mismatch::Gain { requested, applied } => {
                write!(f, "analogue gain {applied} applied, {requested} requested")
            }
        }
    }
}

/// Compares what was applied to what was asked, within the sensor's `tolerances`. An empty list
/// means the frame matches the request.
pub fn compare(
    requested: &Requested,
    metadata: &FrameMetadata,
    applied: &AppliedMode,
    tolerances: &Tolerances,
) -> Vec<Mismatch> {
    let mut mismatches = Vec::new();

    if applied.mode != requested.mode.mode {
        mismatches.push(Mismatch::Mode {
            requested: requested.mode.mode,
            applied: applied.mode,
        });
    }
    if let Some(expected) = requested.mode.expected_binning
        && applied.binning != Some(expected)
    {
        mismatches.push(Mismatch::Binning {
            expected,
            applied: applied.binning,
        });
    }

    let exposure_allowed = f64::from(tolerances.exposure_us)
        .max(f64::from(requested.exposure_us) * tolerances.exposure_rel);
    let exposure_gap = f64::from(metadata.exposure_us.abs_diff(requested.exposure_us));
    if exposure_gap > exposure_allowed {
        mismatches.push(Mismatch::Exposure {
            requested_us: requested.exposure_us,
            applied_us: metadata.exposure_us,
        });
    }

    let gain_gap = (f64::from(metadata.analogue_gain) - f64::from(requested.analogue_gain)).abs();
    if gain_gap > f64::from(requested.analogue_gain) * tolerances.gain_rel {
        mismatches.push(Mismatch::Gain {
            requested: requested.analogue_gain,
            applied: metadata.analogue_gain,
        });
    }

    mismatches
}

/// The `FrameDurationLimits` asked of libcamera for an exposure, in µs: from the exposure itself
/// (the IPA raises it to the mode's shortest frame if needed) to the exposure plus the sensor's
/// [`Tolerances::frame_duration_margin_us`].
///
/// The Raspberry Pi IPA makes a frame some lines longer than its exposure (`frameIntegrationDiff`
/// of the sensor's cam helper), and shortens the exposure when the longest frame duration allowed
/// cannot hold both (`CamHelper::getBlanking`, `cam_helper.cpp`). Without room, every exposure
/// would come back those lines short. The margin does not lengthen the frame, which the IPA keeps
/// as short as the exposure allows.
pub fn frame_duration_limits_us(exposure_us: u32, tolerances: &Tolerances) -> [i64; 2] {
    let shortest = i64::from(exposure_us);
    [
        shortest,
        shortest + i64::from(tolerances.frame_duration_margin_us),
    ]
}

/// The longest the program waits for one frame before giving up.
///
/// A frame already in flight may still be exposing with the same settings when ours starts, so two
/// exposures, plus a fixed margin for the camera's start-up. Without a bound, an unplugged camera
/// would hang the program forever.
pub fn frame_wait_bound(exposure_us: u32) -> Duration {
    Duration::from_micros(u64::from(exposure_us) * 2) + Duration::from_secs(10)
}

fn parse_positive(text: &str, what: &str) -> Result<u32, String> {
    match text.parse::<u32>() {
        Ok(value) if value > 0 => Ok(value),
        _ => Err(format!("{what} `{text}` is not a positive integer")),
    }
}
