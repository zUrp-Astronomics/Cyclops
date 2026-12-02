// SOURCE: cyclops — 4_Firmware/capture/src/camera.rs
// AUTHOR: engineer
// DATE: 2026-10-11
// STATUS: active

//! The only code that talks to libcamera, through libcamera-rs.
//!
//! How the three facts the trial is about are obtained (libcamera-rs 0.7.0, libcamera 0.7.2+rpt):
//! - **raw frames**: a `StreamRole::Raw` stream, the data straight from the sensor (Bayer on the
//!   IMX477, monochrome on InnoMaker's IMX296);
//! - **the sensor**: the camera's `properties::Model` (`imx477`, `imx296`), which resolves the
//!   `full` and `bin2x2` modes and chooses the tolerances (`settings::Sensor`);
//! - **the sensor mode**: a `SensorConfiguration` (output size and bit depth). The Raspberry Pi
//!   pipeline refuses the configuration (`Invalid`) unless a sensor mode matches it exactly, so a
//!   mode is never silently replaced by a neighbour. What was applied is then read back: the raw
//!   stream's size and pixel format after configuration, and the `ScalerCropMaximum` property,
//!   which the pipeline sets to the sensor's analogue crop for the configured mode;
//! - **the metadata**: `SensorTimestamp`, `ExposureTime` and `AnalogueGain` of each completed
//!   request, as the IPA reports them for that frame.

use std::fmt;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::Duration;

use cyclops_capture::args::CaptureArgs;
use cyclops_capture::frame_file::{self, FormatError, FrameHeader};
use cyclops_capture::settings::{
    self, AppliedMode, Crop, ReportedMetadata, Sensor, SensorMode, Tolerances,
};
use libcamera::camera::{ActiveCamera, Camera, CameraConfigurationStatus, SensorConfiguration};
use libcamera::camera_manager::CameraManager;
use libcamera::control::ControlList;
use libcamera::controls;
use libcamera::framebuffer::{AsFrameBuffer, FrameMetadataStatus};
use libcamera::framebuffer_allocator::{FrameBuffer, FrameBufferAllocator};
use libcamera::framebuffer_map::MemoryMappedFrameBuffer;
use libcamera::geometry::Size;
use libcamera::properties;
use libcamera::request::{Request, RequestStatus, ReuseFlag};
use libcamera::stream::{Stream, StreamRole};

type MappedBuffer = MemoryMappedFrameBuffer<FrameBuffer>;

/// Why a capture stopped.
#[derive(Debug)]
pub enum CaptureError {
    Libcamera {
        action: &'static str,
        error: io::Error,
    },
    NoCamera,
    NoRawStream,
    /// The mode named on the command line does not exist on this camera's sensor.
    ModeUnavailable {
        model: String,
        reason: String,
    },
    ModeRejected(SensorMode),
    Inconsistent(String),
    Frame {
        index: u32,
        detail: String,
    },
    Timeout {
        index: u32,
        waited: Duration,
    },
    File(FormatError),
}

impl fmt::Display for CaptureError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CaptureError::Libcamera { action, error } => {
                write!(f, "libcamera could not {action}: {error}")
            }
            CaptureError::NoCamera => write!(f, "libcamera sees no camera"),
            CaptureError::NoRawStream => {
                write!(f, "libcamera offers no raw stream for this camera")
            }
            CaptureError::ModeUnavailable { model, reason } => {
                write!(f, "camera {model}: {reason}")
            }
            CaptureError::ModeRejected(mode) => write!(
                f,
                "libcamera refuses sensor mode {mode}: no sensor mode has exactly this size and bit \
                 depth (`cyclops-capture modes` lists them)"
            ),
            CaptureError::Inconsistent(detail) => {
                write!(f, "libcamera's report is inconsistent: {detail}")
            }
            CaptureError::Frame { index, detail } => write!(f, "frame {index}: {detail}"),
            CaptureError::Timeout { index, waited } => write!(
                f,
                "frame {index}: nothing from the camera after {} s",
                waited.as_secs()
            ),
            CaptureError::File(error) => write!(f, "frame file: {error}"),
        }
    }
}

impl From<FormatError> for CaptureError {
    fn from(error: FormatError) -> Self {
        CaptureError::File(error)
    }
}

fn libcamera_failed(action: &'static str) -> impl FnOnce(io::Error) -> CaptureError {
    move |error| CaptureError::Libcamera { action, error }
}

/// How a capture ended.
#[derive(Debug, Default)]
pub struct Summary {
    pub frames: u32,
    pub mismatched: u32,
}

/// Lists the raw pixel formats and sizes libcamera offers for the first camera: its sensor modes.
pub fn list_modes() -> Result<(), CaptureError> {
    let manager = CameraManager::new().map_err(libcamera_failed("start its camera manager"))?;
    let cameras = manager.cameras();
    let camera = cameras.get(0).ok_or(CaptureError::NoCamera)?;
    println!("libcamera {}", manager.version());
    println!("camera {} ({})", model(&camera), camera.id());

    let config = camera
        .generate_configuration(&[StreamRole::Raw])
        .ok_or(CaptureError::NoRawStream)?;
    let stream = config.get(0).ok_or(CaptureError::NoRawStream)?;
    let formats = stream.formats();
    let pixel_formats = formats.pixel_formats();
    for pixel_format in &*pixel_formats {
        let sizes: Vec<String> = formats
            .sizes(pixel_format)
            .iter()
            .map(|size| format!("{}x{}", size.width, size.height))
            .collect();
        println!("  {pixel_format}: {}", sizes.join(" "));
    }
    Ok(())
}

/// Captures the frames `args` asks for, writes each one, and reads each one back.
pub fn capture(args: &CaptureArgs) -> Result<Summary, CaptureError> {
    let manager = CameraManager::new().map_err(libcamera_failed("start its camera manager"))?;
    let libcamera_version = manager.version().to_string();
    let cameras = manager.cameras();
    let camera = cameras.get(0).ok_or(CaptureError::NoCamera)?;
    let camera_model = model(&camera);
    let camera_id = camera.id().to_string();

    // The sensor resolves the mode's alias and gives the tolerances, before the camera is taken.
    let sensor = Sensor::from_model(&camera_model);
    let tolerances = sensor.tolerances();
    let requested = args
        .requested(sensor)
        .map_err(|reason| CaptureError::ModeUnavailable {
            model: camera_model.clone(),
            reason,
        })?;
    let wanted = requested.mode.mode;
    let mut active = camera
        .acquire()
        .map_err(libcamera_failed("acquire the camera"))?;

    // The mode is asked for explicitly, and the raw stream sized to it.
    let mut config = active
        .generate_configuration(&[StreamRole::Raw])
        .ok_or(CaptureError::NoRawStream)?;
    let mut sensor_config = SensorConfiguration::new();
    sensor_config.set_bit_depth(wanted.bit_depth);
    sensor_config.set_output_size(wanted.width, wanted.height);
    config.set_sensor_configuration(sensor_config);
    config
        .get_mut(0)
        .ok_or(CaptureError::NoRawStream)?
        .set_size(Size {
            width: wanted.width,
            height: wanted.height,
        });
    match config.validate() {
        CameraConfigurationStatus::Invalid => return Err(CaptureError::ModeRejected(wanted)),
        CameraConfigurationStatus::Valid | CameraConfigurationStatus::Adjusted => {}
    }
    active
        .configure(&mut config)
        .map_err(libcamera_failed("configure the camera"))?;

    // What was applied, as libcamera reports it once configured.
    let stream_config = config.get(0).ok_or(CaptureError::NoRawStream)?;
    let pixel_format = stream_config.get_pixel_format();
    let size = stream_config.get_size();
    let stride = stream_config.get_stride();
    let format_info = pixel_format.info().ok_or_else(|| {
        CaptureError::Inconsistent(format!("no description of pixel format {pixel_format}"))
    })?;
    let stream = stream_config.stream().ok_or(CaptureError::NoRawStream)?;
    let crop = active
        .properties()
        .get::<properties::ScalerCropMaximum>()
        .map_err(|error| CaptureError::Inconsistent(format!("no ScalerCropMaximum: {error}")))?
        .0;
    let applied_mode = AppliedMode::new(
        SensorMode {
            width: size.width,
            height: size.height,
            bit_depth: format_info.bits_per_pixel,
        },
        Crop {
            x: crop.x,
            y: crop.y,
            width: crop.width,
            height: crop.height,
        },
    );
    let frame_template = FrameHeader {
        camera_model,
        camera_id,
        libcamera_version,
        frame_index: 0,
        frame_sequence: 0,
        pixel_format: pixel_format.to_string(),
        width: size.width,
        height: size.height,
        stride,
        data_bytes: 0,
        requested,
        metadata: settings::FrameMetadata {
            sensor_timestamp_ns: 0,
            exposure_us: 0,
            analogue_gain: 0.0,
        },
        applied_mode,
    };
    println!(
        "libcamera {}, camera {} ({})",
        frame_template.libcamera_version, frame_template.camera_model, frame_template.camera_id
    );
    println!(
        "sensor {sensor}: mode {} asked as {}; tolerances exposure {} µs or {} %, gain {} %, \
         frame duration margin {} µs",
        wanted,
        args.mode,
        tolerances.exposure_us,
        tolerances.exposure_rel * 100.0,
        tolerances.gain_rel * 100.0,
        tolerances.frame_duration_margin_us,
    );
    println!(
        "configured: {} {}x{} stride {}, mode {}, crop {}, binning {}",
        frame_template.pixel_format,
        size.width,
        size.height,
        stride,
        applied_mode.mode,
        applied_mode.analog_crop,
        applied_mode
            .binning
            .map_or_else(|| "none".to_string(), |b| b.to_string())
    );

    let mut allocator = FrameBufferAllocator::new(&active);
    let buffers = allocator
        .alloc(&stream)
        .map_err(libcamera_failed("allocate frame buffers"))?;
    let completed = active.subscribe_request_completed();
    let mut requests = Vec::with_capacity(buffers.len());
    for (cookie, buffer) in (0u64..).zip(buffers) {
        let mapped = MappedBuffer::new(buffer).map_err(|error| {
            CaptureError::Inconsistent(format!("cannot map a frame buffer: {error}"))
        })?;
        let mut request = active.create_request(Some(cookie)).ok_or_else(|| {
            CaptureError::Inconsistent("libcamera did not create a request".to_string())
        })?;
        request
            .add_buffer(&stream, mapped)
            .map_err(libcamera_failed("attach a buffer to a request"))?;
        requests.push(request);
    }

    // Manual exposure and gain from the very first frame, and frame duration limits that let the
    // whole exposure happen (see `settings::frame_duration_limits_us`).
    let mut start_controls = ControlList::new();
    let exposure = i32::try_from(requested.exposure_us).map_err(|_| {
        CaptureError::Inconsistent(format!(
            "exposure {} µs exceeds libcamera's range",
            requested.exposure_us
        ))
    })?;
    let frame_durations = settings::frame_duration_limits_us(requested.exposure_us, &tolerances);
    let control_error =
        |error| CaptureError::Inconsistent(format!("cannot set a control: {error}"));
    start_controls
        .set(controls::ExposureTimeMode::Manual)
        .map_err(control_error)?;
    start_controls
        .set(controls::AnalogueGainMode::Manual)
        .map_err(control_error)?;
    start_controls
        .set(controls::ExposureTime(exposure))
        .map_err(control_error)?;
    start_controls
        .set(controls::AnalogueGain(requested.analogue_gain))
        .map_err(control_error)?;
    start_controls
        .set(controls::FrameDurationLimits(frame_durations))
        .map_err(control_error)?;

    active
        .start(Some(&*start_controls))
        .map_err(libcamera_failed("start the camera"))?;
    let outcome = run(
        &active,
        &completed,
        &stream,
        requests,
        args,
        &frame_template,
        &tolerances,
    );
    // Stopped whatever the outcome: no buffer is released while the camera may still write to it.
    let stopped = active.stop().map_err(libcamera_failed("stop the camera"));
    let summary = outcome?;
    stopped?;
    Ok(summary)
}

/// Queues the requests, then collects, writes and checks frames until `args.frames` are done.
fn run(
    active: &ActiveCamera<'_>,
    completed: &Receiver<Request>,
    stream: &Stream,
    requests: Vec<Request>,
    args: &CaptureArgs,
    template: &FrameHeader,
    tolerances: &Tolerances,
) -> Result<Summary, CaptureError> {
    let mut queued: u32 = 0;
    for request in requests {
        active
            .queue_request(request)
            .map_err(|(_, error)| CaptureError::Libcamera {
                action: "queue a request",
                error,
            })?;
        queued += 1;
    }

    let wait = settings::frame_wait_bound(template.requested.exposure_us);
    let mut summary = Summary::default();
    for index in 0..args.frames {
        let mut request = completed.recv_timeout(wait).map_err(|error| match error {
            RecvTimeoutError::Timeout => CaptureError::Timeout {
                index,
                waited: wait,
            },
            RecvTimeoutError::Disconnected => CaptureError::Frame {
                index,
                detail: "libcamera stopped delivering frames".to_string(),
            },
        })?;
        let (header, path) = record(&request, stream, index, args, template)?;

        let mismatches = settings::compare(
            &header.requested,
            &header.metadata,
            &header.applied_mode,
            tolerances,
        );
        println!(
            "frame {index}: sequence {} timestamp {} ns, exposure {} µs (asked {}), gain {} (asked {})",
            header.frame_sequence,
            header.metadata.sensor_timestamp_ns,
            header.metadata.exposure_us,
            header.requested.exposure_us,
            header.metadata.analogue_gain,
            header.requested.analogue_gain,
        );
        if mismatches.is_empty() {
            println!("  MATCH");
        } else {
            summary.mismatched += 1;
            for mismatch in &mismatches {
                println!("  MISMATCH {mismatch}");
            }
        }
        println!("  written {}", path.display());
        summary.frames += 1;

        if queued < args.frames {
            request.reuse(ReuseFlag::REUSE_BUFFERS);
            active
                .queue_request(request)
                .map_err(|(_, error)| CaptureError::Libcamera {
                    action: "queue a request again",
                    error,
                })?;
            queued += 1;
        }
    }
    Ok(summary)
}

/// Writes one completed request's frame to disk, checks the file reads back as written, and returns
/// the frame's header and the file's path.
fn record(
    request: &Request,
    stream: &Stream,
    index: u32,
    args: &CaptureArgs,
    template: &FrameHeader,
) -> Result<(FrameHeader, PathBuf), CaptureError> {
    let frame_error = |detail: String| CaptureError::Frame { index, detail };
    if request.status() != RequestStatus::Complete {
        return Err(frame_error(format!("request ended {:?}", request.status())));
    }

    let reported = ReportedMetadata {
        sensor_timestamp_ns: request
            .metadata()
            .get::<controls::SensorTimestamp>()
            .ok()
            .map(|v| v.0),
        exposure_us: request
            .metadata()
            .get::<controls::ExposureTime>()
            .ok()
            .map(|v| v.0),
        analogue_gain: request
            .metadata()
            .get::<controls::AnalogueGain>()
            .ok()
            .map(|v| v.0),
    };
    let metadata = reported
        .interpret()
        .map_err(|error| frame_error(error.to_string()))?;

    let buffer: &MappedBuffer = request
        .buffer(stream)
        .ok_or_else(|| frame_error("the request holds no buffer for the raw stream".to_string()))?;
    let buffer_metadata = buffer
        .metadata()
        .ok_or_else(|| frame_error("the buffer carries no metadata".to_string()))?;
    if buffer_metadata.status() != FrameMetadataStatus::Success {
        return Err(frame_error(format!(
            "buffer status {:?}",
            buffer_metadata.status()
        )));
    }
    let bytes_used = buffer_metadata
        .planes()
        .get(0)
        .ok_or_else(|| frame_error("the buffer has no plane".to_string()))?
        .bytes_used;
    let planes = buffer.data();
    let data = planes
        .first()
        .and_then(|plane| plane.get(..bytes_used as usize))
        .ok_or_else(|| {
            frame_error(format!(
                "plane 0 is shorter than its {bytes_used} bytes used"
            ))
        })?;

    let header = FrameHeader {
        frame_index: index,
        frame_sequence: buffer_metadata.sequence(),
        data_bytes: data.len() as u64,
        metadata,
        ..template.clone()
    };
    let path = frame_file::save(&args.out_dir, &header, data)?;
    check_read_back(&path, &header, data, index)?;
    Ok((header, path))
}

/// Reads a frame file back and checks it holds exactly what was written.
fn check_read_back(
    path: &Path,
    header: &FrameHeader,
    data: &[u8],
    index: u32,
) -> Result<(), CaptureError> {
    let (read_header, read_data) = frame_file::read_file(path)?;
    if read_header != *header || read_data != data {
        return Err(CaptureError::Frame {
            index,
            detail: format!("{} does not read back as written", path.display()),
        });
    }
    Ok(())
}

fn model(camera: &Camera<'_>) -> String {
    camera
        .properties()
        .get::<properties::Model>()
        .map_or_else(|_| "unknown".to_string(), |model| model.0)
}
