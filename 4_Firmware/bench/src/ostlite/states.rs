//! The states of the OST-lite measurement image, played at boot, in this order:
//!
//! - (a) the system alone;
//! - a reference pass of the solver, without OST (the frames of the state (d));
//! - a cold start of OST, the page cache dropped, timed to its answer to a `DU` with both modules
//!   — the time the protocol takes from the launch, read once, because a client would change the
//!   state (b); then OST stopped, the page cache dropped again;
//! - (b) OST and its two modules, no client: its port listening, a worker per module, then settled;
//! - (c) the same, with a WebSocket client that did a `DU`;
//! - (d) the same, with the camera and the solver in a loop;
//! - (e) the same, with exposures of the simulator's camera in the module focus.
//!
//! Each state ends with a window: the system's CPU and each process's, memory read at its end.
//! The peak memory (`VmHWM`) of every process is read after (e), before anything stops.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use super::reading::{self, Process, Reader, WindowProcess};
use super::solveloop::{self, Options, SolveLoop, Source, Stats, Summary};
use super::ws::{Client, Watch};
use crate::measure::descendants;

/// The WebSocket port of ostserver.
pub const OST_PORT: u16 = 9624;
/// The focus module's frame counter: it grows with each exposure of its loop.
const FOCUS_INDEX: Watch = ("Focus", "values", "focpos");

/// What to play, and the commands to play it with (a wrapper first when the commands run under
/// qemu).
#[derive(Debug, Clone)]
pub struct Config {
    pub ostserver: Vec<String>,
    /// `--libpath`, and where the database is copied from.
    pub ost_lib: PathBuf,
    pub ost_db: PathBuf,
    pub configuration: String,
    pub modules: Vec<String>,
    pub port: u16,
    /// Environment of ostserver.
    pub ost_env: Vec<(String, String)>,
    /// ostserver's `--loglevel` (0 debug … 4 critical).
    pub log_level: u8,
    pub solve: Vec<String>,
    pub capture: Vec<String>,
    pub frames: PathBuf,
    pub proc_root: PathBuf,
    pub source: SourceChoice,
    pub drop_caches: bool,
    /// The wait before a state's window, and its length.
    pub settle: Duration,
    pub window: Duration,
    /// How long ostserver has to answer, at each wait.
    pub ready_timeout: Duration,
    /// The reference pass of the solver, without OST.
    pub reference: Duration,
}

/// What the camera does in the state (d).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceChoice {
    /// The sensor if it answers a frame, else the synthetic frames.
    Auto,
    Camera,
    Synthetic,
}

impl Config {
    /// The card's commands and the plan of `image/README.md`.
    pub fn card() -> Config {
        Config {
            ostserver: vec!["/usr/bin/ostserver".into()],
            ost_lib: "/usr/lib".into(),
            ost_db: "/usr/share/cyclops-ostlite/ost.db".into(),
            configuration: "ostlite".into(),
            modules: vec!["Navigator".into(), "Focus".into()],
            port: OST_PORT,
            ost_env: vec![("QT_QPA_PLATFORM".into(), "offscreen".into())],
            log_level: 1,
            solve: vec!["/usr/bin/cyclops-solve".into()],
            capture: vec!["/usr/bin/cyclops-capture".into()],
            frames: "/usr/share/cyclops-ostlite/frames.txt".into(),
            proc_root: "/".into(),
            source: SourceChoice::Auto,
            drop_caches: true,
            settle: Duration::from_secs(30),
            window: Duration::from_secs(60),
            ready_timeout: Duration::from_secs(600),
            reference: Duration::from_secs(60),
        }
    }
}

/// One state: its name, what the system read before and after its window, and the processes.
#[derive(Debug, Clone, PartialEq)]
pub struct StateResult {
    pub name: String,
    pub title: String,
    /// Seconds since the boot, at the end of the window.
    pub system: reading::System,
    pub window_s: f64,
    /// Every process over the window, largest PSS first.
    pub processes: Vec<WindowProcess>,
    /// The round trip of a `DU` in this state, ms; none without a client.
    pub du_ms: Option<f64>,
    /// The solver's window, in the states that run it.
    pub solve: Option<Summary>,
    /// Exposures counted by the module focus during the window.
    pub poses: Option<f64>,
}

/// A run's results.
#[derive(Debug, Clone, PartialEq)]
pub struct Report {
    /// `camera` or `synthetic`, and what decided it.
    pub source: Source,
    pub camera_note: String,
    pub states: Vec<StateResult>,
    /// From the launch to the port listening, ms (the state (b)'s launch).
    pub listen_ms: Option<f64>,
    /// From the cold launch to the answer of a `DU` with both modules, ms.
    pub cold_du_ms: Option<f64>,
    pub reference_solve: Summary,
    pub with_ost_solve: Summary,
    /// Peak resident memory of every process, read after the state (e).
    pub peak: Vec<Process>,
}

type Say<'a> = &'a dyn Fn(&str);

pub(super) struct Ost {
    pub(super) child: Child,
    launched: Instant,
}

pub(super) fn wait<T>(timeout: Duration, mut step: impl FnMut() -> Option<T>) -> Option<T> {
    let deadline = Instant::now() + timeout;
    loop {
        if let Some(value) = step() {
            return Some(value);
        }
        if Instant::now() >= deadline {
            return None;
        }
        thread::sleep(Duration::from_millis(100));
    }
}

fn signal(pids: &[u32], name: &str) {
    if pids.is_empty() {
        return;
    }
    let _ = Command::new("kill")
        .arg(format!("-{name}"))
        .args(pids.iter().map(u32::to_string))
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}

fn drop_caches(config: &Config) {
    if !config.drop_caches {
        return;
    }
    let _ = Command::new("sync").status();
    let path = config.proc_root.join("proc/sys/vm/drop_caches");
    let _ = fs::write(path, "3\n");
}

/// ostserver launched in `dir`, its files named by `label`: `ostserver-<label>.out`, and its log
/// `ost/ostserver-<label>.log`.
pub(super) fn start_ost(config: &Config, dir: &Path, label: &str) -> Result<Ost, String> {
    let ost_dir = dir.join("ost");
    fs::create_dir_all(ost_dir.join("media")).map_err(|e| e.to_string())?;
    let db = ost_dir.join("ost.db");
    if !db.exists() {
        fs::copy(&config.ost_db, &db).map_err(|e| format!("{}: {e}", config.ost_db.display()))?;
    }
    let (program, wrapper) = config
        .ostserver
        .split_first()
        .ok_or("no ostserver command")?;
    let out =
        fs::File::create(dir.join(format!("ostserver-{label}.out"))).map_err(|e| e.to_string())?;
    let child = Command::new(program)
        .args(wrapper)
        .arg(format!("--dbpath={}/", ost_dir.display()))
        .arg(format!("--webroot={}/media", ost_dir.display()))
        .arg(format!("--libpath={}", config.ost_lib.display()))
        .arg(format!("--configuration={}", config.configuration))
        .args(["--indiserver=Y", "--grant=0", "--lng=en"])
        .arg(format!("--loglevel={}", config.log_level))
        .arg(format!(
            "--logfile={}/ostserver-{label}.log",
            ost_dir.display()
        ))
        .current_dir(&ost_dir)
        .envs(config.ost_env.iter().map(|(k, v)| (k, v)))
        .stdin(Stdio::null())
        .stdout(out.try_clone().map_err(|e| e.to_string())?)
        .stderr(out)
        .spawn()
        .map_err(|e| format!("ostserver: {e}"))?;
    Ok(Ost {
        child,
        launched: Instant::now(),
    })
}

/// ostserver, its workers, indiserver and its drivers, a worker's `ostsolverhost` if one lives:
/// asked to stop, then killed.
pub(super) fn stop_ost(ost: &mut Ost) {
    let pid = ost.child.id();
    let mut all = descendants(Path::new("/proc"), pid);
    all.push(pid);
    signal(&all, "TERM");
    let ended = wait(Duration::from_secs(10), || {
        ost.child.try_wait().ok().flatten().map(|_| ())
    });
    if ended.is_none() {
        let _ = ost.child.kill();
    }
    let _ = ost.child.wait();
    thread::sleep(Duration::from_millis(500));
    signal(&all, "KILL");
}

/// Why `ost` has ended, or `None` while it runs.
pub(super) fn ended(ost: &mut Ost) -> Option<String> {
    ost.child
        .try_wait()
        .ok()
        .flatten()
        .map(|status| format!("ostserver ended: {status}"))
}

pub(super) fn all_modules(have: &[String], want: &[String]) -> bool {
    want.iter().all(|m| have.contains(m))
}

/// A launch timed to the port and to its first `DU` with every module; then stopped. The cold
/// figure of the protocol.
fn cold_start(config: &Config, dir: &Path, say: Say) -> Result<f64, String> {
    drop_caches(config);
    say("a cold start of OST, timed to its answer to DU");
    let mut ost = start_ost(config, dir, "cold")?;
    let result = (|| {
        let reader = Reader::new(&config.proc_root);
        let listening = wait(config.ready_timeout, || {
            if reader.listening(config.port) {
                return Some(Ok(()));
            }
            ended(&mut ost).map(Err)
        })
        .unwrap_or_else(|| Err("no listening within the timeout".into()));
        listening?;
        let client = connect_retry(config)?;
        let mut last = String::from("no dump");
        wait(config.ready_timeout, || {
            if let Some(why) = ended(&mut ost) {
                return Some(Err(why));
            }
            match client.dump(Duration::from_secs(20)) {
                Ok(dump) if all_modules(&dump.modules, &config.modules) => {
                    Some(Ok(ost.launched.elapsed().as_secs_f64() * 1000.0))
                }
                Ok(dump) => {
                    last = format!("modules {:?}", dump.modules);
                    None
                }
                Err(e) => {
                    last = e;
                    None
                }
            }
        })
        .unwrap_or_else(|| {
            Err(format!(
                "no DU with every module within the timeout: {last}"
            ))
        })
    })();
    stop_ost(&mut ost);
    result
}

pub(super) fn connect_retry(config: &Config) -> Result<Client, String> {
    let mut last = String::new();
    wait(config.ready_timeout, || {
        match Client::connect(config.port, Duration::from_secs(5), &[FOCUS_INDEX]) {
            Ok(client) => Some(client),
            Err(e) => {
                last = e.to_string();
                None
            }
        }
    })
    .ok_or_else(|| format!("cannot connect to OST's WebSocket: {last}"))
}

/// The window of a state: the CPU of the system and of each process over it, memory at its end.
fn window(
    config: &Config,
    name: &str,
    title: &str,
    du_ms: Option<f64>,
    solve: Option<Summary>,
    poses: Option<f64>,
    say: Say,
) -> StateResult {
    say(&format!(
        "state ({name}) {title}: {} s to settle, {} s of window",
        config.settle.as_secs(),
        config.window.as_secs()
    ));
    let reader = Reader::new(&config.proc_root);
    thread::sleep(config.settle);
    let before = reader.processes();
    thread::sleep(config.window);
    let after = reader.processes();
    let seconds = config.window.as_secs_f64();
    let mut processes = reading::over_window(&before, &after, seconds);
    processes.sort_by(|a, b| {
        b.process
            .pss_kb
            .unwrap_or(0)
            .cmp(&a.process.pss_kb.unwrap_or(0))
    });
    StateResult {
        name: name.to_owned(),
        title: title.to_owned(),
        system: reader.system(),
        window_s: seconds,
        processes,
        du_ms,
        solve,
        poses,
    }
}

/// The states, played in `dir` (their files: `ostserver-*`, `solve-*`). Fails when OST does not
/// start or does not answer: the measurement would not be OST's.
pub fn measure(config: &Config, dir: &Path, say: Say) -> Result<Report, String> {
    let reader = Reader::new(&config.proc_root);
    let mut states = Vec::new();
    states.push(window(
        config,
        "a",
        "the system alone",
        None,
        None,
        None,
        say,
    ));

    let (source, camera_note) = decide_source(config, dir, say);
    say(&format!(
        "the frames of the solver: {} ({camera_note})",
        source.name()
    ));
    let solve_options = |label: &str| Options {
        solve: config.solve.clone(),
        frames: config.frames.clone(),
        capture: config.capture.clone(),
        source,
        dir: dir.to_owned(),
        label: label.to_owned(),
    };
    say("the solver without OST");
    let begin = Instant::now();
    let reference_loop = SolveLoop::start(&solve_options("reference"), begin)?;
    thread::sleep(config.reference);
    let reference_stats = reference_loop.stop();
    let reference_solve = reference_stats.summary_since(&Stats::default(), source);

    let cold_du_ms = cold_start(config, dir, say)?;
    say(&format!(
        "OST's cold start answered a DU after {cold_du_ms:.0} ms"
    ));
    drop_caches(config);
    thread::sleep(Duration::from_secs(5));

    let mut ost = start_ost(config, dir, "states")?;
    let outcome = play_states(config, dir, &mut ost, &reader, &mut states, source, say);
    stop_ost(&mut ost);
    let (peak, with_ost_solve, listen_ms) = outcome?;
    Ok(Report {
        source,
        camera_note,
        states,
        listen_ms: Some(listen_ms),
        cold_du_ms: Some(cold_du_ms),
        reference_solve,
        with_ost_solve,
        peak,
    })
}

fn decide_source(config: &Config, dir: &Path, say: Say) -> (Source, String) {
    if config.source == SourceChoice::Synthetic || config.capture.is_empty() {
        return (Source::Synthetic, "chosen, or no camera program".into());
    }
    say("asking the camera for a frame");
    let probe = dir.join("camera-probe");
    match solveloop::camera_answers(&config.capture, &probe, Duration::from_secs(30)) {
        Ok(()) => (Source::Camera, "the sensor answered a frame".into()),
        Err(why) if config.source == SourceChoice::Camera => (
            Source::Camera,
            format!("forced, but the sensor did not answer: {why}"),
        ),
        Err(why) => (
            Source::Synthetic,
            format!("the sensor did not answer: {why}"),
        ),
    }
}

fn play_states(
    config: &Config,
    dir: &Path,
    ost: &mut Ost,
    reader: &Reader,
    states: &mut Vec<StateResult>,
    source: Source,
    say: Say,
) -> Result<(Vec<Process>, Summary, f64), String> {
    let listen_ms = wait(config.ready_timeout, || {
        if reader.listening(config.port) {
            return Some(Ok(ost.launched.elapsed().as_secs_f64() * 1000.0));
        }
        ended(ost).map(Err)
    })
    .unwrap_or_else(|| Err("OST's port does not listen".to_owned()))?;
    wait(config.ready_timeout, || {
        if let Some(why) = ended(ost) {
            return Some(Err(why));
        }
        config
            .modules
            .iter()
            .all(|m| !reader.workers(m).is_empty())
            .then_some(Ok(()))
    })
    .unwrap_or_else(|| Err("a module has no worker process".to_owned()))?;
    states.push(window(
        config,
        "b",
        "OST and its two modules, no client",
        None,
        None,
        None,
        say,
    ));

    let client = connect_retry(config)?;
    let first = client.dump(config.ready_timeout)?;
    if !all_modules(&first.modules, &config.modules) {
        return Err(format!(
            "the dump does not hold {:?}: it holds {:?}",
            config.modules, first.modules
        ));
    }
    states.push(window(
        config,
        "c",
        "OST, a WebSocket client that did a DU",
        Some(first.ms),
        None,
        None,
        say,
    ));

    let frames_options = Options {
        solve: config.solve.clone(),
        frames: config.frames.clone(),
        capture: config.capture.clone(),
        source,
        dir: dir.to_owned(),
        label: "with-ost".to_owned(),
    };
    let begin = Instant::now();
    let solve_loop = SolveLoop::start(&frames_options, begin)?;
    let before_d = solve_loop.stats();
    let du_d = client.dump(config.ready_timeout)?.ms;
    let mut state_d = window(
        config,
        "d",
        match source {
            Source::Camera => "the same, the IMX296 and the solver in a loop",
            Source::Synthetic => "the same, the synthetic frames and the solver in a loop",
        },
        Some(du_d),
        None,
        None,
        say,
    );
    let during_d = solve_loop.stats();
    let with_ost_solve = during_d.summary_since(&before_d, source);
    state_d.solve = Some(with_ost_solve.clone());
    states.push(state_d);

    client.set_bool("Focus", "parameters", "usesharpness", true)?;
    client.set_bool("Focus", "actions", "loop", true)?;
    thread::sleep(Duration::from_secs(1));
    let du_e = client.dump(config.ready_timeout)?;
    let index_before = du_e.values.first().copied().flatten().unwrap_or(0.0);
    let mut state_e = window(
        config,
        "e",
        "the same, exposures of the simulator's camera in focus",
        Some(du_e.ms),
        None,
        None,
        say,
    );
    let after_e = client.dump(config.ready_timeout)?;
    state_e.poses = after_e
        .values
        .first()
        .copied()
        .flatten()
        .map(|v| v - index_before);
    state_e.solve = Some(solve_loop.stats().summary_since(&during_d, source));
    states.push(state_e);
    let _ = client.set_bool("Focus", "actions", "abortfocus", true);

    say("the peak memory of every process");
    let mut peak = reader.processes();
    peak.sort_by_key(|p| std::cmp::Reverse(p.hwm_kb.unwrap_or(0)));
    solve_loop.stop();
    Ok((peak, with_ost_solve, listen_ms))
}

/// Where a run's files are named, for the page.
pub fn state_files(dir: &Path) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = fs::read_dir(dir)
        .map(|entries| {
            entries
                .flatten()
                .map(|e| e.path())
                .filter(|p| p.is_file())
                .collect()
        })
        .unwrap_or_default();
    files.sort();
    files
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_modules_are_all_there_or_not() {
        let want = vec!["Navigator".to_owned(), "Focus".to_owned()];
        assert!(all_modules(
            &["Focus".into(), "Navigator".into(), "Global".into()],
            &want
        ));
        assert!(!all_modules(&["Focus".into()], &want));
    }

    #[test]
    fn wait_gives_up_after_its_timeout() {
        assert_eq!(wait(Duration::from_millis(50), || None::<u32>), None);
        assert_eq!(wait(Duration::from_secs(5), || Some(3)), Some(3));
    }
}
