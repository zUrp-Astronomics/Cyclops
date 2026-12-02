// SOURCE: cyclops — 4_Firmware/camview-bench/src/capture.rs
// AUTHOR: engineer
// DATE: 2026-10-17 (#151)
// STATUS: active — bench tool, throwaway

//! The capture: `cam` (Raspberry Pi's libcamera's own tool), run as a child process, and the loop
//! that reads its frames.
//!
//! **The frame rate is bounded at the sensor**, not by dropping frames: the capture script
//! ([`script`]) sets `FrameDurationLimits` to one second, both bounds, with the auto-exposure off
//! and the exposure and gain given. Unbounded, the IMX296 runs at about 15 frames a second, and the
//! Pi Zero 2 W fell over writing them (the architect's trial by hand, before #151). A guard stays
//! behind it: a run of `cam` whose sequence numbers say more than [`MAX_RATE`] frames a second is
//! stopped, and started again [`RATE_PAUSE`] later.
//!
//! `cam` is started again whenever it ends (no camera, a camera in error, another process holding
//! it), after a pause that grows from 5 s to [`MAX_PAUSE`]; and when it gives no frame for
//! [`SILENCE`]. A change of the exposure or the gain starts it again at once, with a new script.
//!
//! The camera serves one process at a time: when this program starts, it kills any `cam` left by
//! an earlier run of its own (a `cam` writing into its frames directory), which would hold the
//! camera; the init script's `stop` kills it too.
//!
//! `cam` runs with `--metadata` (#403): its standard output says, frame by frame, the exposure, the
//! gain and the sensor's timestamp the frame was taken with ([`crate::camlog`]), which a saved
//! frame's header carries. A `cam` that refuses the option, and gives no frame, is started again
//! without it (`--no-cam-metadata` asks it from the start).
//!
//! Each frame read is kept, raw, among the few recent ones ([`crate::hub`]), and announced to the
//! solver and the saver, which take it from there: neither holds this loop.

use std::collections::VecDeque;
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use crate::camlog::CamReport;
use crate::clock::Clock;
use crate::frames::{self, Reader};
use crate::hub::{self, Hub, RawFrame};
use crate::raw::{self, Analysis, Frame};
use crate::save::SaveState;
use crate::sky::Site;
use crate::solving::SolveState;

/// The sensor's frame duration, both bounds of `FrameDurationLimits`: one frame a second.
pub const FRAME_DURATION_US: u32 = 1_000_000;
/// Above this rate, measured on the sensor's sequence numbers, `cam` is stopped.
pub const MAX_RATE: f64 = 3.0;
/// The rate is measured from this long after `cam` starts (the first requests may run before the
/// script's controls apply) …
pub const RATE_SETTLE: Duration = Duration::from_secs(2);
/// … over windows of this length.
pub const RATE_WINDOW: Duration = Duration::from_secs(4);
/// The pause after a run stopped for its rate.
pub const RATE_PAUSE: Duration = Duration::from_secs(60);
/// The longest pause before `cam` is started again after it ended.
pub const MAX_PAUSE: Duration = Duration::from_secs(60);
/// No frame for this long while `cam` runs: it is started again.
pub const SILENCE: Duration = Duration::from_secs(20);
/// How often the frames directory is looked at.
pub const POLL: Duration = Duration::from_millis(200);
/// The lines of `cam`'s standard error written to the journal per run (the first run, and the
/// first after a frame; then only the last line, at its end).
pub const CAM_LINES: usize = 40;

/// The exposure and the gain.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Settings {
    pub exposure_us: u32,
    pub gain: f64,
}

impl Settings {
    /// The defaults: 30 000 µs and 3.55, indoors by day (the architect's trial by hand).
    pub const DEFAULT: Settings = Settings {
        exposure_us: 30_000,
        gain: 3.55,
    };

    /// Checks the bounds: the exposure within the frame's second, the gain at least 1.
    pub fn new(exposure_us: u32, gain: f64) -> Result<Settings, String> {
        if !(1..=FRAME_DURATION_US).contains(&exposure_us) {
            return Err(format!(
                "exposure {exposure_us} µs: 1 to {FRAME_DURATION_US}"
            ));
        }
        if !(gain.is_finite() && (1.0..=64.0).contains(&gain)) {
            return Err(format!("gain {gain}: 1 to 64"));
        }
        Ok(Settings { exposure_us, gain })
    }
}

/// The capture script given to `cam --script`: the controls of the first request, which stay.
pub fn script(settings: Settings) -> String {
    format!(
        "# Written by camview-bench (#151) for cam --script: the auto-exposure off, the exposure and\n\
         # the gain fixed, the sensor bounded to one frame a second.\n\
         frames:\n  \
           - 0:\n      \
               AeEnable: false\n      \
               ExposureTimeMode: 1\n      \
               AnalogueGainMode: 1\n      \
               ExposureTime: {}\n      \
               AnalogueGain: {}\n      \
               FrameDurationLimits: [{FRAME_DURATION_US}, {FRAME_DURATION_US}]\n",
        settings.exposure_us, settings.gain
    )
}

/// What runs the capture.
#[derive(Debug, Clone)]
pub struct Config {
    /// `cam`.
    pub cam: PathBuf,
    /// The camera, as `cam --camera` takes it (its index from 1, or its name).
    pub camera: String,
    /// The stream, as `cam --stream` takes it: it names the frame's `width=` and `height=`.
    pub stream: String,
    pub width: usize,
    pub height: usize,
    /// Where `cam` writes its frames and its script: in RAM.
    pub frames_dir: PathBuf,
    /// `cam --metadata`: the frames' applied settings and timestamps on its standard output.
    pub metadata: bool,
}

impl Config {
    /// The pixel format named by a stream's `pixelformat=`, if it names one.
    pub fn pixel_format_of(stream: &str) -> Option<String> {
        stream
            .split(',')
            .find_map(|part| part.trim().strip_prefix("pixelformat="))
            .filter(|format| !format.is_empty())
            .map(str::to_string)
    }

    /// The width and height named by a stream's `width=` and `height=`.
    pub fn size_of(stream: &str) -> Result<(usize, usize), String> {
        let key = |name: &str| -> Result<usize, String> {
            stream
                .split(',')
                .find_map(|part| part.trim().strip_prefix(name))
                .ok_or_else(|| format!("the stream '{stream}' names no {name}"))?
                .parse::<usize>()
                .map_err(|_| format!("the stream '{stream}': a bad {name}"))
        };
        let (width, height) = (key("width=")?, key("height=")?);
        if width == 0 || height == 0 {
            return Err(format!(
                "the stream '{stream}': a frame of {width} x {height}"
            ));
        }
        Ok((width, height))
    }

    pub fn script_path(&self) -> PathBuf {
        self.frames_dir.join("script.yaml")
    }

    /// The `--file` argument: the frames' pattern in the frames directory.
    pub fn file_arg(&self) -> String {
        format!("--file={}/{}", self.frames_dir.display(), frames::PATTERN)
    }

    /// `cam`'s arguments: capture until stopped, the metadata of each frame (with
    /// [`Config::metadata`]), the stream, the script, one file per frame.
    pub fn cam_args(&self) -> Vec<String> {
        let mut args = vec![format!("--camera={}", self.camera), "--capture".to_string()];
        if self.metadata {
            args.push("--metadata".to_string());
        }
        args.extend([
            format!("--stream={}", self.stream),
            format!("--script={}", self.script_path().display()),
            self.file_arg(),
        ]);
        args
    }
}

/// The last frame read.
#[derive(Debug, Clone)]
pub struct Latest {
    /// Its rank among the frames this program read ([`RawFrame::id`]).
    pub id: u64,
    pub sequence: u64,
    pub at: Instant,
    pub analysis: Arc<Analysis>,
    pub settings: Settings,
}

/// What the capture shares with the page.
#[derive(Debug)]
pub struct Shared {
    /// The settings `cam` runs with.
    pub settings: Settings,
    /// Settings asked for by the page, not applied yet.
    pub pending: Option<Settings>,
    pub latest: Option<Latest>,
    /// The best sharpness since the start, or since the settings last changed (a sharpness at
    /// another exposure or gain does not compare), or since the page reset it.
    pub best: Option<f64>,
    /// `cam` runs.
    pub running: bool,
    /// What the capture is doing, or why there is no frame.
    pub message: String,
    /// The last frames read, raw, the newest last ([`hub::RECENT`]).
    pub recent: VecDeque<RawFrame>,
    /// The id the next frame read will take.
    pub next_id: u64,
    /// The resolution: the solver's state and its last result.
    pub solve: SolveState,
    /// The UTC time, from the browser.
    pub clock: Clock,
    /// The site, entered on the page.
    pub site: Option<Site>,
    /// The saving of the frames.
    pub save: SaveState,
}

impl Shared {
    pub fn new(settings: Settings) -> Shared {
        Shared {
            settings,
            pending: None,
            latest: None,
            best: None,
            running: false,
            message: "starting".to_string(),
            recent: VecDeque::new(),
            next_id: 1,
            solve: SolveState::default(),
            clock: Clock::default(),
            site: None,
            save: SaveState::default(),
        }
    }
}

/// Locks `shared`, a poisoned lock included (a thread that panicked leaves a usable state).
pub fn lock(shared: &Mutex<Shared>) -> std::sync::MutexGuard<'_, Shared> {
    shared
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// The processes of this machine whose arguments hold `arg`, and their pid: read in `/proc`.
pub fn processes_with_arg(arg: &str) -> Vec<u32> {
    let Ok(entries) = fs::read_dir("/proc") else {
        return Vec::new();
    };
    let me = std::process::id();
    entries
        .filter_map(|entry| entry.ok()?.file_name().to_str()?.parse::<u32>().ok())
        .filter(|&pid| pid != me)
        .filter(|pid| {
            fs::read(format!("/proc/{pid}/cmdline")).is_ok_and(|cmdline| {
                cmdline
                    .split(|&byte| byte == 0)
                    .any(|word| word == arg.as_bytes())
            })
        })
        .collect()
}

/// Kills the `cam` an earlier run of this program left writing into its frames directory, and
/// waits for it to be gone (5 s at most): the camera serves one process at a time.
pub fn kill_stale(config: &Config) {
    let arg = config.file_arg();
    for pid in processes_with_arg(&arg) {
        eprintln!("killing an earlier cam (pid {pid}), which holds the camera");
        let _ = Command::new("kill")
            .args(["-KILL", &pid.to_string()])
            .status();
    }
    let start = Instant::now();
    while !processes_with_arg(&arg).is_empty() && start.elapsed() < Duration::from_secs(5) {
        thread::sleep(Duration::from_millis(100));
    }
}

/// A run of `cam`.
struct Run {
    child: Child,
    started: Instant,
    last_line: Arc<Mutex<String>>,
    /// What it says of its frames, its camera, its libcamera.
    report: Arc<Mutex<CamReport>>,
    /// The frames it gave.
    frames: u64,
    /// (when, newest sequence then): the start of the window the rate is measured on.
    window: Option<(Instant, u64)>,
    /// When the last frame came, or the run started.
    last_frame: Instant,
}

impl Run {
    fn stop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// The pause before the `n`-th start in a row that gave no frame: 5 s, doubled, at most
/// [`MAX_PAUSE`].
pub fn pause(failures: u32) -> Duration {
    let seconds = 5u64 << failures.saturating_sub(1).min(4);
    Duration::from_secs(seconds).min(MAX_PAUSE)
}

fn set_message(hub: &Hub, message: String) {
    hub.lock().message = message;
}

fn lock_report(report: &Mutex<CamReport>) -> std::sync::MutexGuard<'_, CamReport> {
    report.lock().unwrap_or_else(|p| p.into_inner())
}

fn start(config: &Config, settings: Settings, verbose: bool) -> Result<Run, String> {
    fs::create_dir_all(&config.frames_dir)
        .map_err(|error| format!("cannot make {}: {error}", config.frames_dir.display()))?;
    frames::clear(&config.frames_dir)
        .map_err(|error| format!("cannot clear {}: {error}", config.frames_dir.display()))?;
    fs::write(config.script_path(), script(settings))
        .map_err(|error| format!("cannot write {}: {error}", config.script_path().display()))?;
    let args = config.cam_args();
    eprintln!(
        "starting {} {} (exposure {} µs, gain {})",
        config.cam.display(),
        args.join(" "),
        settings.exposure_us,
        settings.gain
    );
    let mut child = Command::new(&config.cam)
        .args(&args)
        .stdin(Stdio::null())
        // A line per frame, and its metadata: read, not for the journal.
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| format!("cannot start {}: {error}", config.cam.display()))?;
    let last_line = Arc::new(Mutex::new(String::new()));
    let report = Arc::new(Mutex::new(CamReport::default()));
    if let Some(stdout) = child.stdout.take() {
        let report = Arc::clone(&report);
        thread::spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                lock_report(&report).stdout_line(&line);
            }
        });
    }
    if let Some(stderr) = child.stderr.take() {
        let last_line = Arc::clone(&last_line);
        let report = Arc::clone(&report);
        thread::spawn(move || {
            for (n, line) in BufReader::new(stderr)
                .lines()
                .map_while(Result::ok)
                .enumerate()
            {
                if verbose && n < CAM_LINES {
                    eprintln!("cam: {line}");
                } else if verbose && n == CAM_LINES {
                    eprintln!("cam: (further lines not journalled)");
                }
                lock_report(&report).stderr_line(&line);
                if !line.trim().is_empty() {
                    *last_line.lock().unwrap_or_else(|p| p.into_inner()) = line;
                }
            }
        });
    }
    let now = Instant::now();
    Ok(Run {
        child,
        started: now,
        last_line,
        report,
        frames: 0,
        window: None,
        last_frame: now,
    })
}

/// Reads the frames of `cam` forever, starting it and starting it again; what it reads goes to
/// `hub`, each frame announced on [`Hub::frame_ready`].
pub fn run(config: &Config, hub: &Hub) -> ! {
    let mut config = config.clone();
    let config = &mut config;
    kill_stale(config);
    let mut reader = Reader::default();
    let mut cam: Option<Run> = None;
    let mut next_start = Instant::now();
    let mut failures: u32 = 0;
    // The journal takes cam's lines on the first run and the first after a frame.
    let mut verbose = true;
    let mut got_frame = false;
    loop {
        let now = Instant::now();
        // New settings: cam again, at once.
        let pending = hub.lock().pending.take();
        if let Some(settings) = pending {
            if let Some(mut run) = cam.take() {
                run.stop();
            }
            {
                let mut state = hub.lock();
                state.settings = settings;
                state.best = None;
                state.running = false;
            }
            eprintln!(
                "settings: exposure {} µs, gain {}",
                settings.exposure_us, settings.gain
            );
            next_start = now;
            failures = 0;
        }

        // cam ended?
        if let Some(run) = cam.as_mut()
            && let Ok(Some(status)) = run.child.try_wait()
        {
            // Let the reader of its standard error take its last line.
            thread::sleep(Duration::from_millis(50));
            let line = run
                .last_line
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .clone();
            failures += 1;
            let mut wait = pause(failures);
            let mut without = String::new();
            if config.metadata && run.frames == 0 && lock_report(&run.report).metadata_refused {
                config.metadata = false;
                wait = Duration::ZERO;
                without = "; it refuses --metadata: started again without it (a saved frame's \
                           applied settings are then the requested ones)"
                    .to_string();
            }
            let message = format!(
                "cam ended ({status}){}{without}; started again in {} s",
                if line.is_empty() {
                    String::new()
                } else {
                    format!(": {line}")
                },
                wait.as_secs()
            );
            eprintln!("{message}");
            cam = None;
            next_start = now + wait;
            verbose = false;
            let mut state = hub.lock();
            state.running = false;
            state.message = message;
        }

        // Start cam.
        if cam.is_none() && now >= next_start {
            reader.restart();
            let settings = hub.lock().settings;
            match start(config, settings, verbose) {
                Ok(run) => {
                    cam = Some(run);
                    let mut state = hub.lock();
                    state.running = true;
                    state.message = "cam started, waiting for its frames".to_string();
                }
                Err(message) => {
                    failures += 1;
                    let wait = pause(failures);
                    let message = format!("{message}; tried again in {} s", wait.as_secs());
                    eprintln!("{message}");
                    next_start = now + wait;
                    set_message(hub, message);
                }
            }
        }

        // The frames, while cam runs.
        let read = if cam.is_some() {
            reader.next(&config.frames_dir)
        } else {
            Ok(None)
        };
        match read {
            Ok(Some((sequence, bytes))) => match Frame::new(config.width, config.height, bytes) {
                Ok(frame) => {
                    let analysis = Arc::new(raw::analyse(&frame));
                    let bytes = Arc::new(frame.data);
                    if !got_frame {
                        eprintln!(
                            "first frame: {} x {}, stride {} bytes, sequence {sequence}",
                            frame.width, frame.height, frame.stride
                        );
                        got_frame = true;
                    }
                    verbose = true;
                    failures = 0;
                    let report = match cam.as_mut() {
                        Some(run) => {
                            run.last_frame = Instant::now();
                            run.frames += 1;
                            Arc::clone(&run.report)
                        }
                        None => Arc::default(),
                    };
                    let at = Instant::now();
                    let mut state = hub.lock();
                    let settings = state.settings;
                    let id = state.next_id;
                    state.next_id += 1;
                    hub::keep(
                        &mut state.recent,
                        RawFrame {
                            id,
                            sequence,
                            at,
                            settings,
                            bytes,
                            report,
                        },
                    );
                    state.best = Some(
                        state
                            .best
                            .map_or(analysis.brenner, |best| best.max(analysis.brenner)),
                    );
                    state.latest = Some(Latest {
                        id,
                        sequence,
                        at,
                        analysis,
                        settings,
                    });
                    state.message = "cam runs".to_string();
                    drop(state);
                    hub.frame_ready.notify_all();
                }
                Err(error) => {
                    let message = format!("a frame that does not fit: {error}");
                    eprintln!("{message}");
                    set_message(hub, message);
                }
            },
            Ok(None) => {}
            Err(error) => set_message(
                hub,
                format!("cannot read {}: {error}", config.frames_dir.display()),
            ),
        }

        // The guards: the rate, the silence.
        let mut stop_for = None;
        if let Some(run) = cam.as_mut() {
            let elapsed = run.started.elapsed();
            if elapsed >= RATE_SETTLE {
                let newest = reader.newest_seen.unwrap_or(0);
                match run.window {
                    None => run.window = Some((Instant::now(), newest)),
                    Some((since, first)) if since.elapsed() >= RATE_WINDOW => {
                        let rate =
                            newest.saturating_sub(first) as f64 / since.elapsed().as_secs_f64();
                        if rate > MAX_RATE {
                            stop_for = Some((
                                format!(
                                    "the sensor gives {rate:.1} frames a second, not 1: the frame rate is not bounded (FrameDurationLimits not applied?); cam stopped, started again in {} s",
                                    RATE_PAUSE.as_secs()
                                ),
                                RATE_PAUSE,
                            ));
                        } else {
                            run.window = Some((Instant::now(), newest));
                        }
                    }
                    Some(_) => {}
                }
            }
            if stop_for.is_none() && run.last_frame.elapsed() >= SILENCE {
                failures += 1;
                let wait = pause(failures);
                stop_for = Some((
                    format!(
                        "no frame from cam for {} s: cam stopped, started again in {} s",
                        SILENCE.as_secs(),
                        wait.as_secs()
                    ),
                    wait,
                ));
            }
        }
        if let Some((message, wait)) = stop_for {
            if let Some(mut run) = cam.take() {
                run.stop();
            }
            verbose = false;
            eprintln!("{message}");
            next_start = Instant::now() + wait;
            let mut state = hub.lock();
            state.running = false;
            state.message = message;
        }

        thread::sleep(POLL);
    }
}

/// The frames directory is in RAM, under `/dev/shm`, by default.
pub fn default_frames_dir() -> &'static Path {
    Path::new("/dev/shm/camview-bench")
}
