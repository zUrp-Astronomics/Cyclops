//! The saving of the frames: a frame on demand (the page's « save »), or every frame while the
//! continuous mode is on (« continuous », off at the start).
//!
//! **Where**: `--save-dir`, `/data/camview/` on the card. **What**: the frame, raw, as `cam` wrote
//! it, in the `.cyraw` file of `cyclops-capture` (`capture/FORMAT.md`), written by its own
//! `frame_file::save` (a `.part` file, flushed, renamed: never a truncated frame) — which
//! `cyclops-solve solve` reads as it is — and beside it, under the same name with `.txt`, what the
//! page knew of it: the applied and requested settings, the sensor's date, the UTC date, the site,
//! the resolution and the alt-az, and the header's fields `cam` does not report.
//!
//! **The floor**: a frame is saved only if the filesystem of the directory keeps `--floor-mb`
//! (100 MB) free once it is written. Below, the saving is refused, the continuous mode turned off,
//! and the page says it. So is any other failure of a saving.
//!
//! The header takes the applied exposure and gain, and the sensor's timestamp, from `cam
//! --metadata` ([`crate::camlog`]); the camera's model and id and the libcamera version from its
//! lines. What it does not say is written as asked (the exposure, the gain), the full frame (the
//! analogue crop: the IMX296's only mode is its whole array), `unknown` (the names), or 0 (the
//! timestamp), and listed in the sidecar's `assumed`.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use cyclops_capture::frame_file::{self, FrameHeader};
use cyclops_capture::settings::{
    AppliedMode, Crop, FrameMetadata, ModeRequest, Requested, SensorMode,
};
use cyclops_solve::outcome::Outcome;

use crate::camlog::CamReport;
use crate::clock::Clock;
use crate::hub::{Geometry, Hub, RawFrame};
use crate::sky::{self, Site};
use crate::solving::Solved;

/// Where the frames go on the card: the data partition's directory of the live view.
pub const DEFAULT_DIR: &str = "/data/camview";
/// The free space kept on the filesystem of the frames, MB (10⁶ bytes).
pub const DEFAULT_FLOOR_MB: u64 = 100;
/// The bytes of a sidecar and a header, at most: counted with the frame against the floor.
pub const SIDE_BYTES: u64 = 8192;

/// Where the frames go, and the floor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaveConfig {
    pub dir: PathBuf,
    /// Bytes kept free.
    pub floor_bytes: u64,
    /// For the tests only (`--free-bytes-from`): the free space read from this file, a number of
    /// bytes, instead of the filesystem's — a filesystem shared with other jobs moves under a
    /// floor set close to it.
    pub free_from: Option<PathBuf>,
}

impl SaveConfig {
    /// The free space of the frames' filesystem ([`free_bytes`]), or the tests' figure.
    pub fn free(&self) -> io::Result<u64> {
        match &self.free_from {
            None => free_bytes(&self.dir),
            Some(file) => fs::read_to_string(file)?.trim().parse().map_err(|e| {
                io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("{}: {e}", file.display()),
                )
            }),
        }
    }
}

/// The saving's state.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SaveState {
    /// The continuous mode is on.
    pub continuous: bool,
    /// The continuous mode saves the frames from this id on.
    pub continuous_next: u64,
    /// Frames saved since the program started.
    pub saved: u64,
    /// Frames saved since the continuous mode was last turned on.
    pub continuous_saved: u64,
    /// Frames the continuous mode could not take: gone from memory before it came to them.
    pub missed: u64,
    /// The last frame saved, its file's name.
    pub last: Option<String>,
    /// What the last saving, or the last refusal, did.
    pub message: String,
    /// The last saving was refused for the floor.
    pub low: bool,
}

/// The free space of the filesystem that holds `dir`, bytes, for a process that is not root
/// (`f_bavail`).
pub fn free_bytes(dir: &Path) -> io::Result<u64> {
    let stat = rustix::fs::statvfs(dir)?;
    Ok(stat.f_bavail.saturating_mul(stat.f_frsize))
}

/// MB, 10⁶ bytes, one decimal.
pub fn mb(bytes: u64) -> String {
    format!("{:.1} MB", bytes as f64 / 1e6)
}

/// Whether `needed` bytes can be written where `free` are, keeping `floor`.
pub fn check_floor(free: u64, needed: u64, floor: u64) -> Result<(), String> {
    if free < floor.saturating_add(needed) {
        return Err(format!(
            "{} free, under the floor of {} once the frame is written",
            mb(free),
            mb(floor)
        ));
    }
    Ok(())
}

/// The `.cyraw` header of `frame`, from what `report` says of it; and the header's fields that are
/// not from the camera.
pub fn header(
    geometry: &Geometry,
    frame: &RawFrame,
    report: &CamReport,
) -> (FrameHeader, Vec<&'static str>) {
    let mut assumed = Vec::new();
    let meta = report.frame(frame.sequence);
    let timestamp = meta.and_then(|m| m.timestamp_ns()).map_or_else(
        || {
            assumed.push("sensor_timestamp_ns");
            0
        },
        |(t, _)| t,
    );
    let exposure_us = meta
        .and_then(|m| m.exposure_us)
        .filter(|&e| e > 0)
        .unwrap_or_else(|| {
            assumed.push("applied_exposure_us");
            frame.settings.exposure_us
        });
    let analogue_gain = meta
        .and_then(|m| m.analogue_gain)
        .filter(|&g| g > 0.0)
        .unwrap_or_else(|| {
            assumed.push("applied_analogue_gain");
            frame.settings.gain as f32
        });
    let mut name = |value: Option<String>, key: &'static str| {
        value.unwrap_or_else(|| {
            assumed.push(key);
            "unknown".to_string()
        })
    };
    let camera_model = name(report.camera_model(), "camera_model");
    let camera_id = name(report.camera_id.clone(), "camera_id");
    let libcamera_version = name(report.libcamera_version.clone(), "libcamera_version");
    assumed.push("applied_analog_crop");
    let (width, height) = (geometry.width as u32, geometry.height as u32);
    let mode = SensorMode {
        width,
        height,
        bit_depth: geometry.bit_depth(),
    };
    let rank = u32::try_from(frame.sequence).unwrap_or(u32::MAX);
    let header = FrameHeader {
        camera_model,
        camera_id,
        libcamera_version,
        frame_index: rank,
        frame_sequence: rank,
        pixel_format: geometry.pixel_format.clone(),
        width,
        height,
        stride: (frame.bytes.len() / geometry.height.max(1)) as u32,
        data_bytes: frame.bytes.len() as u64,
        requested: Requested {
            mode: ModeRequest {
                mode,
                expected_binning: None,
            },
            exposure_us: frame.settings.exposure_us,
            analogue_gain: frame.settings.gain as f32,
        },
        metadata: FrameMetadata {
            sensor_timestamp_ns: timestamp,
            exposure_us,
            analogue_gain,
        },
        applied_mode: AppliedMode::new(
            mode,
            Crop {
                x: 0,
                y: 0,
                width,
                height,
            },
        ),
    };
    (header, assumed)
}

/// The lines of a resolution, for a sidecar: `prefix`ed keys.
pub fn solution_lines(outcome: &Outcome) -> Vec<(String, String)> {
    let mut lines = vec![
        ("stars".to_string(), outcome.stars_extracted.to_string()),
        (
            "extraction_ms".to_string(),
            format!("{:.1}", outcome.extraction.as_secs_f64() * 1000.0),
        ),
        (
            "solve_ms".to_string(),
            outcome.solve.map_or("none".to_string(), |d| {
                format!("{:.1}", d.as_secs_f64() * 1000.0)
            }),
        ),
    ];
    match &outcome.result {
        Ok(s) => lines.extend([
            ("result".to_string(), "solved".to_string()),
            ("ra_deg".to_string(), format!("{:.5}", s.ra_deg)),
            ("dec_deg".to_string(), format!("{:.5}", s.dec_deg)),
            ("roll_deg".to_string(), format!("{:.3}", s.roll_deg)),
            ("fov_deg".to_string(), format!("{:.4}", s.field_deg)),
            ("matched".to_string(), s.matched_stars.to_string()),
            ("mirrored".to_string(), s.mirrored.to_string()),
            (
                "rmse_arcsec".to_string(),
                format!("{:.1}", s.quality.rmse_arcsec),
            ),
        ]),
        Err(failure) => lines.extend([
            ("result".to_string(), failure.kind().to_string()),
            ("reason".to_string(), failure.to_string()),
        ]),
    }
    lines
}

/// What the alt-az needs and lacks: `None` if both the time and the site are known.
pub fn altaz_missing(utc_known: bool, site: Option<Site>) -> Option<&'static str> {
    match (utc_known, site.is_some()) {
        (true, true) => None,
        (false, true) => Some("the time"),
        (true, false) => Some("the site"),
        (false, false) => Some("the time and the site"),
    }
}

/// What the page knows beside a frame: the time, the site, the last resolution.
#[derive(Debug, Clone, Default)]
pub struct Known {
    pub clock: Clock,
    pub site: Option<Site>,
    pub solved: Option<std::sync::Arc<Solved>>,
}

/// The sidecar of a saved frame: `key=value` lines.
fn sidecar(
    file: &str,
    frame: &RawFrame,
    how: &str,
    header: &FrameHeader,
    report: &CamReport,
    assumed: &[&str],
    known: &Known,
) -> String {
    let (clock, site, solved) = (known.clock, known.site, known.solved.as_deref());
    let mut out =
        String::from("# camview-bench: what the live view knew of this frame when it was saved\n");
    let mut line = |key: &str, value: String| {
        out.push_str(key);
        out.push('=');
        out.push_str(&value.replace('\n', " "));
        out.push('\n');
    };
    let meta = report.frame(frame.sequence);
    line("frame", file.to_string());
    line("saved_by", how.to_string());
    line("frame_id", frame.id.to_string());
    line("sequence", frame.sequence.to_string());
    line("exposure_us", header.metadata.exposure_us.to_string());
    line("analogue_gain", header.metadata.analogue_gain.to_string());
    line(
        "applied_settings_from",
        if assumed.contains(&"applied_exposure_us") || assumed.contains(&"applied_analogue_gain") {
            "the request: cam's metadata of the frame was not read".to_string()
        } else {
            "cam --metadata".to_string()
        },
    );
    line(
        "requested_exposure_us",
        frame.settings.exposure_us.to_string(),
    );
    line("requested_analogue_gain", frame.settings.gain.to_string());
    line(
        "sensor_timestamp_ns",
        header.metadata.sensor_timestamp_ns.to_string(),
    );
    line(
        "sensor_timestamp_from",
        meta.and_then(|m| m.timestamp_ns())
            .map_or("unknown (0 in the header)", |(_, from)| from)
            .to_string(),
    );
    let utc = clock.at_ms(frame.at);
    line("utc", utc.map_or("unknown".to_string(), sky::utc_text));
    line(
        "utc_from",
        clock
            .source
            .map_or("unknown: no browser's time yet".to_string(), |s| {
                format!("{}; the instant the program read the frame", s.name())
            }),
    );
    match site {
        Some(site) => {
            line("site_lat_deg", site.lat_deg.to_string());
            line("site_lon_deg", site.lon_deg.to_string());
        }
        None => line("site", "unknown".to_string()),
    }
    match solved {
        None => line("solution", "none yet".to_string()),
        Some(solved) => {
            line(
                "solution_of",
                if solved.frame_id == frame.id {
                    "this frame".to_string()
                } else {
                    format!(
                        "frame_id {} (sequence {}), {:.1} s before this one: the newest solved",
                        solved.frame_id,
                        solved.sequence,
                        frame
                            .at
                            .saturating_duration_since(solved.frame_at)
                            .as_secs_f64()
                    )
                },
            );
            for (key, value) in solution_lines(&solved.outcome) {
                line(&format!("solution_{key}"), value);
            }
            if let Ok(solution) = &solved.outcome.result {
                match (clock.at_ms(solved.frame_at), site) {
                    (Some(at), Some(site)) => {
                        let altaz = sky::alt_az(solution.ra_deg, solution.dec_deg, at, site);
                        line("az_deg", format!("{:.3}", altaz.az_deg));
                        line("alt_deg", format!("{:.3}", altaz.alt_deg));
                        line(
                            "alt_geometric_deg",
                            format!("{:.3}", altaz.alt_geometric_deg),
                        );
                    }
                    (at, site) => line(
                        "altaz",
                        format!(
                            "unknown: {} missing",
                            altaz_missing(at.is_some(), site).unwrap_or("nothing")
                        ),
                    ),
                }
            }
        }
    }
    line("assumed", assumed.join(","));
    out
}

/// Writes `text` to `path`, through a `.part` file renamed.
fn write_whole(path: &Path, text: &str) -> io::Result<()> {
    let part = path.with_extension("part");
    fs::write(&part, text)?;
    fs::rename(&part, path)
}

/// Saves `frame` (`how`: `button` or `continuous`): its `.cyraw` and its sidecar. The name of the
/// frame's file, or why it is not saved; a refusal turns the continuous mode off.
pub fn save(hub: &Hub, frame: &RawFrame, how: &str) -> Result<String, String> {
    let result = write(hub, frame, how);
    let mut state = hub.lock();
    match &result {
        Ok((name, free)) => {
            state.save.saved += 1;
            if how == "continuous" {
                state.save.continuous_saved += 1;
            }
            state.save.last = Some(name.clone());
            state.save.low = false;
            state.save.message = format!("saved {name} ({} left)", mb(*free));
        }
        Err((message, low)) => {
            state.save.low = *low;
            let off = if state.save.continuous {
                state.save.continuous = false;
                "; continuous mode turned off"
            } else {
                ""
            };
            state.save.message = format!("NOT SAVED: {message}{off}");
            eprintln!("{}", state.save.message);
        }
    }
    result.map(|(name, _)| name).map_err(|(message, _)| message)
}

/// The writing of a saving: the name and the space left, or why not and whether for the floor.
fn write(hub: &Hub, frame: &RawFrame, how: &str) -> Result<(String, u64), (String, bool)> {
    let dir = &hub.save.dir;
    fs::create_dir_all(dir).map_err(|e| (format!("cannot make {}: {e}", dir.display()), false))?;
    let free = hub.save.free().map_err(|e| {
        (
            format!("cannot read the free space of {}: {e}", dir.display()),
            false,
        )
    })?;
    let needed = frame.bytes.len() as u64 + SIDE_BYTES;
    check_floor(free, needed, hub.save.floor_bytes)
        .map_err(|e| (format!("{e} on the filesystem of {}", dir.display()), true))?;
    let report = frame
        .report
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .clone();
    let (header, assumed) = header(&hub.geometry, frame, &report);
    let known = {
        let state = hub.lock();
        Known {
            clock: state.clock,
            site: state.site,
            solved: state.solve.last.clone(),
        }
    };
    let path = frame_file::save(dir, &header, &frame.bytes).map_err(|e| (e.to_string(), false))?;
    let name = path
        .file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    let text = sidecar(&name, frame, how, &header, &report, &assumed, &known);
    write_whole(&path.with_extension("txt"), &text)
        .map_err(|e| (format!("{name} saved, its sidecar not: {e}"), false))?;
    Ok((name, free.saturating_sub(needed)))
}

/// Turns the continuous mode on or off: on, it saves the frames that come next; it is refused
/// under the floor.
pub fn set_continuous(hub: &Hub, on: bool) -> Result<String, String> {
    if on {
        let dir = &hub.save.dir;
        fs::create_dir_all(dir).map_err(|e| format!("cannot make {}: {e}", dir.display()))?;
        let free = hub
            .save
            .free()
            .map_err(|e| format!("{}: {e}", dir.display()))?;
        if let Err(e) = check_floor(free, SIDE_BYTES, hub.save.floor_bytes) {
            let mut state = hub.lock();
            state.save.low = true;
            state.save.message = format!("continuous mode NOT turned on: {e}");
            return Err(state.save.message.clone());
        }
    }
    let mut state = hub.lock();
    if on && !state.save.continuous {
        state.save.continuous_next = state.next_id;
        state.save.continuous_saved = 0;
    }
    state.save.continuous = on;
    state.save.message = if on {
        format!(
            "continuous mode on: every frame to {}",
            hub.save.dir.display()
        )
    } else {
        "continuous mode off".to_string()
    };
    eprintln!("{}", state.save.message);
    Ok(state.save.message.clone())
}

/// The continuous mode's thread: while it is on, saves every new frame, in order, forever.
pub fn run_continuous(hub: &Hub) -> ! {
    loop {
        let frames: Vec<RawFrame> = {
            let mut state = hub.lock();
            loop {
                if state.save.continuous {
                    let next = state.save.continuous_next;
                    let newer: Vec<RawFrame> = state
                        .recent
                        .iter()
                        .filter(|f| f.id >= next)
                        .cloned()
                        .collect();
                    if let Some(first) = newer.first() {
                        state.save.missed += first.id - next;
                        state.save.continuous_next = newer.last().map_or(next, |f| f.id + 1);
                        break newer;
                    }
                }
                state = hub
                    .frame_ready
                    .wait_timeout(state, Duration::from_secs(1))
                    .unwrap_or_else(|p| p.into_inner())
                    .0;
            }
        };
        for frame in &frames {
            if !hub.lock().save.continuous || save(hub, frame, "continuous").is_err() {
                break;
            }
        }
    }
}

/// The newest frame, or the frame `id` if it is still in memory.
pub fn frame_to_save(hub: &Hub, id: Option<u64>) -> Result<RawFrame, String> {
    let state = hub.lock();
    let Some(newest) = state.recent.back() else {
        return Err("no frame yet".to_string());
    };
    match id {
        None => Ok(newest.clone()),
        Some(id) => state
            .recent
            .iter()
            .find(|f| f.id == id)
            .cloned()
            .ok_or_else(|| {
                format!(
                    "frame {id} is no longer in memory (the newest is {}): not saved",
                    newest.id
                )
            }),
    }
}

/// The site kept in `path`: `lat_deg=…` and `lon_deg=…` lines.
pub fn read_site(path: &Path) -> Option<Site> {
    let text = fs::read_to_string(path).ok()?;
    let value = |key: &str| -> Option<f64> {
        text.lines()
            .find_map(|l| l.trim().strip_prefix(key)?.strip_prefix('='))?
            .trim()
            .parse()
            .ok()
    };
    Site::new(value("lat_deg")?, value("lon_deg")?).ok()
}

/// Keeps `site` in `path`.
pub fn write_site(path: &Path, site: Site) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    write_whole(
        path,
        &format!(
            "# camview-bench: the site entered on the page (north and east positive)\nlat_deg={}\nlon_deg={}\n",
            site.lat_deg, site.lon_deg
        ),
    )
}

/// How long ago `at` was, seconds.
pub fn age_s(at: Instant) -> f64 {
    at.elapsed().as_secs_f64()
}
