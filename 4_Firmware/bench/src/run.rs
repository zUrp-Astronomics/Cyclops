// SOURCE: cyclops — 4_Firmware/bench/src/run.rs
// AUTHOR: engineer
// DATE: 2026-10-15
// STATUS: active

//! The measurement on the card: every variant on every frame, round after round, interleaved, with
//! the board's temperature and frequency around each variant, the results kept on the card.
//!
//! **The plan.**
//!
//! 1. The binaries are checked against the SHA-256 the build recorded (`sha256sum`): one that
//!    differs is not measured.
//! 2. The `performance` governor is set, when the kernel offers it (the previous one is put back
//!    at the end), so that the frequency does not follow the load.
//! 3. The boot settles ([`Config::settle`]): wifi, DHCP and mDNS are done before the first pass.
//! 4. A **warm-up round**, not counted: every variant on every frame once, which puts the files in
//!    the page cache and gives the pace. Its passes are judged like the others.
//! 5. **Measured rounds**: in each, every variant runs every frame once, a variant's frames in a
//!    row (a **block**, around which the temperature and frequency are read, and sampled during
//!    it). The order of the variants, and of the frames, is rotated by one each round, so that no
//!    variant always runs first, or last, or after the same one. At least
//!    [`Config::min_rounds`]; then more while the next round fits in [`Config::budget`], up to
//!    [`Config::max_rounds`].
//!
//! **On the card**, under [`Config::state`]: one directory per measurement, `runs/<n>/`, with
//! `status` (`running pid=…`, `complete`, `interrupted`, `failed: …`), `progress.txt`, `passes.txt`
//! (every pass and block, appended and synced as they come) and, at the end, `results.txt` (synced
//! before `status` says `complete`). A boot that finds the last measurement complete keeps it and
//! measures nothing; one that finds it `running` (its process is gone: the board was switched off
//! or rebooted during it) marks it `interrupted`, keeps it, and starts a new one. Nothing is ever
//! deleted.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::manifest::{self, Frame, Variant};
use crate::measure::{self, Runner, Verdict};
use crate::report::{
    BlockRecord, Measurement, PassRecord, Phase, Plan, RoundRecord, VariantState, block_line,
    pass_line,
};
use crate::system::System;

/// Where everything is, and the plan's numbers.
#[derive(Debug, Clone)]
pub struct Config {
    /// `variants.txt`, the variants and their binaries.
    pub variants: PathBuf,
    /// `frames.txt`, the frames and their databases.
    pub frames: PathBuf,
    /// The build's own record, copied at the head of the results.
    pub build_info: PathBuf,
    /// Where the measurements are kept.
    pub state: PathBuf,
    /// Where the http server writes when it was ready (`http-ready`), per boot.
    pub runtime: PathBuf,
    pub system: System,
    /// GNU time.
    pub time: PathBuf,
    /// The command that prints a file's SHA-256 (`sha256sum`).
    pub sha256sum: String,
    pub settle: Duration,
    pub min_rounds: usize,
    pub max_rounds: usize,
    /// For the measured rounds, warm-up excluded.
    pub budget: Duration,
    /// The estimated length of a round, before any measurement on a Pi: the page says when the
    /// card is much slower.
    pub estimate_round: Duration,
    pub pass_timeout: Duration,
    /// The governor set for the measurement, if the kernel offers it.
    pub governor: Option<String>,
    pub sample_every: Duration,
}

impl Config {
    /// The image's places and the plan of `image/README.md`.
    pub fn card() -> Config {
        Config {
            variants: "/usr/lib/cyclops-bench/variants.txt".into(),
            frames: "/usr/share/cyclops-bench/frames.txt".into(),
            build_info: "/etc/cyclops-bench/build.txt".into(),
            state: "/var/lib/cyclops-bench".into(),
            runtime: "/run/cyclops-bench".into(),
            system: System::new("/"),
            time: "/usr/bin/time".into(),
            sha256sum: "sha256sum".into(),
            settle: Duration::from_secs(30),
            min_rounds: 3,
            max_rounds: 12,
            budget: Duration::from_secs(25 * 60),
            estimate_round: Duration::from_secs(40),
            pass_timeout: Duration::from_secs(180),
            governor: Some("performance".into()),
            sample_every: Duration::from_millis(500),
        }
    }
}

/// The state of a measurement on the card.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Status {
    /// Measuring, by process `pid`, during the boot whose kernel boot id is `boot`.
    Running {
        pid: u32,
        boot: String,
    },
    Complete,
    Interrupted,
    Failed(String),
    Unknown(String),
}

impl Status {
    pub fn parse(text: &str) -> Status {
        let text = text.trim();
        if text.starts_with("running ") {
            let fields = crate::kv::Fields::parse(text);
            match fields.get("pid").and_then(|p| p.parse().ok()) {
                Some(pid) => Status::Running {
                    pid,
                    boot: fields.get("boot").unwrap_or("unknown").to_owned(),
                },
                None => Status::Unknown(text.to_owned()),
            }
        } else if text == "complete" {
            Status::Complete
        } else if text == "interrupted" {
            Status::Interrupted
        } else if let Some(why) = text.strip_prefix("failed: ") {
            Status::Failed(why.to_owned())
        } else {
            Status::Unknown(text.to_owned())
        }
    }

    pub fn text(&self) -> String {
        match self {
            Status::Running { pid, boot } => format!("running pid={pid} boot={boot}"),
            Status::Complete => "complete".into(),
            Status::Interrupted => "interrupted".into(),
            Status::Failed(why) => format!("failed: {why}"),
            Status::Unknown(text) => text.clone(),
        }
    }
}

/// The measurements kept under `state`, oldest first: `(number, directory)`.
pub fn runs(state: &Path) -> Vec<(usize, PathBuf)> {
    let mut runs: Vec<(usize, PathBuf)> = fs::read_dir(state.join("runs"))
        .map(|entries| {
            entries
                .flatten()
                .filter_map(|e| {
                    let n = e.file_name().to_str()?.parse().ok()?;
                    Some((n, e.path()))
                })
                .collect()
        })
        .unwrap_or_default();
    runs.sort();
    runs
}

/// The status of a measurement directory.
pub fn status(dir: &Path) -> Status {
    fs::read_to_string(dir.join("status"))
        .map(|text| Status::parse(&text))
        .unwrap_or_else(|_| Status::Unknown("no status".into()))
}

/// Whether a measurement said `running` is still running: written during this very boot (the
/// kernel's boot id: after a reboot, its pid may be anything else's — the http server's, say), by
/// a process that is still a `cyclops-bench run`.
pub fn live(system: &System, status: &Status) -> bool {
    let Status::Running { pid, boot } = status else {
        return false;
    };
    if system.boot_id().as_deref() != Some(boot.as_str()) {
        return false;
    }
    let Some(cmdline) = system.cmdline(*pid) else {
        return false;
    };
    cmdline
        .first()
        .is_some_and(|argv0| argv0.ends_with("cyclops-bench"))
        && cmdline.get(1).map(String::as_str) == Some("run")
}

/// Writes `text` to `dir/name` through a temporary file and a rename, so that a reader never
/// sees half of it; `sync`: and makes it durable before returning.
pub fn write_atomic(dir: &Path, name: &str, text: &str, sync: bool) -> io::Result<()> {
    let tmp = dir.join(format!(".{name}.tmp"));
    let mut file = File::create(&tmp)?;
    file.write_all(text.as_bytes())?;
    if sync {
        file.sync_all()?;
    }
    drop(file);
    fs::rename(&tmp, dir.join(name))?;
    if sync {
        File::open(dir)?.sync_all()?;
    }
    Ok(())
}

/// What `start` decided.
#[derive(Debug, PartialEq, Eq)]
pub enum Start {
    /// A new measurement, in this directory, numbered so.
    New(usize, PathBuf),
    /// The last measurement is complete and kept; nothing to do.
    Kept(usize),
}

/// Decides whether to measure, and prepares the directory: see the module's documentation.
/// `again`: measure even if the last measurement is complete.
pub fn start(config: &Config, again: bool) -> io::Result<Start> {
    let runs = runs(&config.state);
    if let Some((n, dir)) = runs.last() {
        match status(dir) {
            Status::Running { pid, .. }
                if pid != std::process::id() && live(&config.system, &status(dir)) =>
            {
                return Err(io::Error::other(format!(
                    "measurement {n} is running (pid {pid}); wait for it, or stop it first"
                )));
            }
            Status::Running { .. } => {
                write_atomic(dir, "status", "interrupted\n", true)?;
            }
            Status::Complete if !again => return Ok(Start::Kept(*n)),
            _ => {}
        }
    }
    let n = runs.last().map_or(1, |(n, _)| n + 1);
    let dir = config.state.join("runs").join(n.to_string());
    fs::create_dir_all(&dir)?;
    write_atomic(
        &dir,
        "status",
        &format!(
            "{}\n",
            Status::Running {
                pid: std::process::id(),
                boot: config.system.boot_id().unwrap_or_else(|| "unknown".into()),
            }
            .text()
        ),
        true,
    )?;
    Ok(Start::New(n, dir))
}

struct Sampler {
    stop: Arc<AtomicBool>,
    handle: JoinHandle<(Option<f64>, Option<u64>, bool)>,
}

impl Sampler {
    fn start(system: &System, every: Duration) -> Sampler {
        let stop = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&stop);
        let system = system.clone();
        let handle = thread::spawn(move || {
            let mut max_temp: Option<f64> = None;
            let mut min_freq: Option<u64> = None;
            let mut undervoltage = false;
            loop {
                let s = system.snapshot();
                if let Some(t) = s.temp_c {
                    max_temp = Some(max_temp.map_or(t, |m| m.max(t)));
                }
                if let Some(f) = s.freq_khz {
                    min_freq = Some(min_freq.map_or(f, |m| m.min(f)));
                }
                undervoltage |= s.undervoltage == Some(true);
                if flag.load(Ordering::Relaxed) {
                    return (max_temp, min_freq, undervoltage);
                }
                thread::sleep(every);
            }
        });
        Sampler { stop, handle }
    }

    fn finish(self) -> (Option<f64>, Option<u64>, bool) {
        self.stop.store(true, Ordering::Relaxed);
        self.handle.join().unwrap_or((None, None, false))
    }
}

/// `items` rotated left by `by`.
pub fn rotated<T: Clone>(items: &[T], by: usize) -> Vec<T> {
    if items.is_empty() {
        return Vec::new();
    }
    let by = by % items.len();
    items[by..].iter().chain(&items[..by]).cloned().collect()
}

/// Whether another round is run after `done` measured rounds, which took `spent` in all.
pub fn another_round(config: &Config, done: usize, spent: Duration) -> bool {
    if done < config.min_rounds {
        return true;
    }
    if done >= config.max_rounds {
        return false;
    }
    let mean = spent.as_secs_f64() / done.max(1) as f64;
    spent.as_secs_f64() + mean <= config.budget.as_secs_f64()
}

fn sha256(command: &str, path: &Path) -> Option<String> {
    let output = Command::new(command).arg(path).output().ok()?;
    if !output.status.success() {
        return None;
    }
    String::from_utf8_lossy(&output.stdout)
        .split_whitespace()
        .next()
        .map(str::to_owned)
}

/// The header of the results: the build, the board, the plan.
fn header(config: &Config, governor_line: &str) -> String {
    let mut out = String::new();
    out.push_str("== the build and the board\n");
    match fs::read_to_string(&config.build_info) {
        Ok(text) => out.push_str(&text),
        Err(error) => {
            out.push_str(&format!(
                "build: {} unreadable: {error}\n",
                config.build_info.display()
            ));
        }
    }
    if !out.ends_with('\n') {
        out.push('\n');
    }
    let sys = &config.system;
    out.push_str(&format!(
        "measured by: cyclops-bench {} ({}, commit {}, {})\n",
        env!("CARGO_PKG_VERSION"),
        crate::TARGET,
        crate::COMMIT,
        crate::RUSTC
    ));
    out.push_str(&format!(
        "kernel: {}\n",
        sys.kernel().unwrap_or_else(|| "unknown".into())
    ));
    out.push_str(&format!(
        "cpu: {}\n",
        sys.cpu().unwrap_or_else(|| "unknown".into())
    ));
    out.push_str(&format!(
        "memory: {}\n",
        sys.memory().unwrap_or_else(|| "unknown".into())
    ));
    let ready = fs::read_to_string(config.runtime.join("http-ready"))
        .ok()
        .and_then(|t| t.trim().parse::<f64>().ok());
    out.push_str(&format!(
        "boot to http ready: {} (the kernel's uptime when the http server listened; the firmware's boot before the kernel is not counted)\n",
        ready.map_or_else(|| "unknown".to_owned(), |s| format!("{s:.2} s"))
    ));
    out.push_str(&format!(
        "image: .img {} (the end of the last partition of mmcblk0, as written on the card); .img.xz: in the artifact's BUILD-INFO.txt (an image cannot hold the size of its own compression)\n",
        sys.image_extent_bytes("mmcblk0")
            .map_or_else(|| "unknown".to_owned(), |b| format!("{b} bytes"))
    ));
    out.push_str(governor_line);
    out.push_str(&format!(
        "plan: settle {} s after boot; a warm-up round, not counted; then {} to {} rounds within {} s, the order rotated each round; a pass killed after {} s\n",
        config.settle.as_secs(),
        config.min_rounds,
        config.max_rounds,
        config.budget.as_secs(),
        config.pass_timeout.as_secs()
    ));
    out
}

fn fail(dir: &Path, why: &str) -> io::Error {
    let _ = write_atomic(
        dir,
        "progress.txt",
        &format!("measurement failed: {why}\n"),
        true,
    );
    let _ = write_atomic(dir, "status", &format!("failed: {why}\n"), true);
    io::Error::other(why.to_owned())
}

/// Appends lines to `passes.txt`, synced: what is there survives a power cut.
struct Log(File);

impl Log {
    fn line(&mut self, line: &str) -> io::Result<()> {
        writeln!(self.0, "{line}")?;
        self.0.sync_data()
    }
}

/// Measures, into `dir` (from [`start`]), numbered `run`.
pub fn measure(config: &Config, run: usize, dir: &Path) -> io::Result<Measurement> {
    let variants: Vec<Variant> =
        manifest::read_variants(&config.variants).map_err(|e| fail(dir, &e.to_string()))?;
    let frames: Vec<Frame> =
        manifest::read_frames(&config.frames).map_err(|e| fail(dir, &e.to_string()))?;
    let scratch = config.runtime.join(format!("run-{run}"));
    fs::create_dir_all(&scratch).map_err(|e| fail(dir, &format!("{}: {e}", scratch.display())))?;
    let runner = Runner {
        time: Some(config.time.clone()),
        wrapper: Vec::new(),
        timeout: config.pass_timeout,
        scratch,
    };

    let sys = &config.system;
    let previous_governor = sys.governor();
    let mut performance = previous_governor.as_deref() == Some("performance");
    let mut governor_line = format!(
        "governor: {} at boot",
        previous_governor.as_deref().unwrap_or("unknown")
    );
    if let Some(wanted) = &config.governor
        && previous_governor.as_deref() != Some(wanted.as_str())
    {
        if sys.governors().iter().any(|g| g == wanted) {
            match sys.set_governor(wanted) {
                Ok(policies) => {
                    performance = wanted == "performance";
                    governor_line.push_str(&format!(
                        "; {wanted} set for the measurement ({}), the previous one put back at the end",
                        policies.join(", ")
                    ));
                }
                Err(why) => governor_line.push_str(&format!("; {wanted} NOT set: {why}")),
            }
        } else {
            governor_line.push_str(&format!("; {wanted} NOT offered by the kernel"));
        }
    }
    governor_line.push_str(&format!(
        "; CPU frequency {}..{} kHz\n",
        sys.min_freq_khz()
            .map_or_else(|| "?".to_owned(), |f| f.to_string()),
        sys.max_freq_khz()
            .map_or_else(|| "?".to_owned(), |f| f.to_string())
    ));

    let card_sha256: Vec<Option<String>> = variants
        .iter()
        .map(|v| sha256(&config.sha256sum, &v.binary))
        .collect();
    let states: Vec<VariantState> = variants
        .iter()
        .zip(&card_sha256)
        .map(|(v, sha)| match sha {
            Some(sha) if *sha == v.sha256 => VariantState::Ok,
            Some(sha) => VariantState::Corrupt(format!(
                "its binary's SHA-256 on the card is {sha}, the build's {}",
                v.sha256
            )),
            None => VariantState::Corrupt(format!("cannot read {}", v.binary.display())),
        })
        .collect();

    let mut m = Measurement {
        run,
        header: header(config, &governor_line),
        plan: Plan {
            min_rounds: config.min_rounds,
            max_rounds: config.max_rounds,
            budget_s: config.budget.as_secs(),
            estimate_round_s: config.estimate_round.as_secs(),
            settle_s: config.settle.as_secs(),
            pass_timeout_s: config.pass_timeout.as_secs(),
        },
        variants,
        frames,
        states,
        card_sha256,
        passes: Vec::new(),
        blocks: Vec::new(),
        rounds: Vec::new(),
        warmup_s: None,
        performance,
        max_freq_khz: sys.max_freq_khz(),
        phase: Phase::Settling {
            left_s: config.settle.as_secs(),
        },
        elapsed_s: 0.0,
    };
    let mut log = Log(OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join("passes.txt"))?);

    // The boot settles; the page counts down.
    let settle_end = Instant::now() + config.settle;
    loop {
        let left = settle_end.saturating_duration_since(Instant::now());
        m.phase = Phase::Settling {
            left_s: left.as_secs(),
        };
        write_atomic(dir, "progress.txt", &m.progress(), false)?;
        if left.is_zero() {
            break;
        }
        thread::sleep(left.min(Duration::from_secs(5)));
    }

    let measured: Vec<usize> = (0..m.variants.len())
        .filter(|&i| !matches!(m.states[i], VariantState::Corrupt(_)))
        .collect();
    let per_round = measured.len() * m.frames.len();
    let first_pass = Instant::now();
    let mut round = 0;
    let mut measured_time = Duration::ZERO;
    loop {
        let round_start = Instant::now();
        let order = rotated(&measured, round);
        let frame_order: Vec<usize> = rotated(&(0..m.frames.len()).collect::<Vec<_>>(), round);
        let mut index = 0;
        for &v in &order {
            let before = sys.snapshot();
            let sampler = Sampler::start(sys, config.sample_every);
            let block_start = Instant::now();
            for &f in &frame_order {
                index += 1;
                let variant = m.variants[v].clone();
                let frame = m.frames[f].clone();
                m.phase = Phase::Pass {
                    round,
                    index,
                    of: per_round,
                    variant: variant.name.clone(),
                    frame: frame.name.clone(),
                };
                m.elapsed_s = first_pass.elapsed().as_secs_f64();
                write_atomic(dir, "progress.txt", &m.progress(), false)?;
                let pass = measure::run_pass(&runner, &variant.binary, &frame)
                    .map_err(|e| fail(dir, &format!("variant {}: {e}", variant.name)))?;
                if let Verdict::Wrong(why) = &pass.verdict
                    && m.states[v] == VariantState::Ok
                {
                    m.states[v] = VariantState::Wrong(format!("{}: {why}", frame.name));
                }
                let record = PassRecord {
                    round,
                    variant: variant.name.clone(),
                    frame: frame.name.clone(),
                    pass,
                };
                log.line(&pass_line(&record))?;
                m.passes.push(record);
            }
            let seconds = block_start.elapsed().as_secs_f64();
            let (max_temp_c, min_freq_khz, undervoltage) = sampler.finish();
            let block = BlockRecord {
                round,
                variant: m.variants[v].name.clone(),
                seconds,
                before,
                after: sys.snapshot(),
                max_temp_c,
                min_freq_khz,
                undervoltage,
            };
            log.line(&block_line(&block, &m.throttling(&block)))?;
            m.blocks.push(block);
        }
        let seconds = round_start.elapsed();
        if round == 0 {
            m.warmup_s = Some(seconds.as_secs_f64());
        } else {
            measured_time += seconds;
            m.rounds.push(RoundRecord {
                round,
                seconds: seconds.as_secs_f64(),
                order: order.iter().map(|&v| m.variants[v].name.clone()).collect(),
            });
            if !another_round(config, round, measured_time) {
                break;
            }
        }
        round += 1;
    }
    m.elapsed_s = first_pass.elapsed().as_secs_f64();
    m.phase = Phase::Done;
    if performance
        && let Some(previous) = previous_governor
        && previous != "performance"
    {
        let _ = sys.set_governor(&previous);
    }
    write_atomic(dir, "results.txt", &m.results(), true)?;
    write_atomic(dir, "progress.txt", &m.progress(), false)?;
    write_atomic(dir, "status", "complete\n", true)?;
    Ok(m)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rotation() {
        assert_eq!(rotated(&[1, 2, 3], 0), vec![1, 2, 3]);
        assert_eq!(rotated(&[1, 2, 3], 1), vec![2, 3, 1]);
        assert_eq!(rotated(&[1, 2, 3], 4), vec![2, 3, 1]);
        assert!(rotated::<u8>(&[], 2).is_empty());
    }

    #[test]
    fn status_round_trips() {
        for status in [
            Status::Running {
                pid: 42,
                boot: "8a5c1f2e-0d1b-4c39-9f52-0b7e1e6f3a11".into(),
            },
            Status::Complete,
            Status::Interrupted,
            Status::Failed("no frames".into()),
        ] {
            assert_eq!(Status::parse(&format!("{}\n", status.text())), status);
        }
        assert_eq!(Status::parse("what"), Status::Unknown("what".into()));
    }

    #[test]
    fn a_measurement_is_live_only_in_its_own_boot_and_process() {
        let root = std::env::temp_dir().join(format!("cyclops-bench-live-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        for (path, bytes) in [
            ("proc/sys/kernel/random/boot_id", &b"boot-2\n"[..]),
            ("proc/10/cmdline", b"/usr/bin/cyclops-bench\0run\0--again\0"),
            ("proc/11/cmdline", b"/usr/bin/cyclops-bench\0serve\0"),
        ] {
            fs::create_dir_all(root.join(path).parent().unwrap()).unwrap();
            fs::write(root.join(path), bytes).unwrap();
        }
        let system = System::new(&root);
        let running = |pid: u32, boot: &str| Status::Running {
            pid,
            boot: boot.into(),
        };
        assert!(live(&system, &running(10, "boot-2")));
        // The pid of another boot, the http server's, a process gone, a status that is not running.
        assert!(!live(&system, &running(10, "boot-1")));
        assert!(!live(&system, &running(11, "boot-2")));
        assert!(!live(&system, &running(12, "boot-2")));
        assert!(!live(&system, &Status::Complete));
    }

    #[test]
    fn rounds_fit_the_budget_between_the_minimum_and_the_maximum() {
        let mut config = Config::card();
        config.min_rounds = 3;
        config.max_rounds = 12;
        config.budget = Duration::from_secs(25 * 60);
        let secs = Duration::from_secs;
        // The minimum, whatever the pace.
        assert!(another_round(&config, 2, secs(3000)));
        assert!(!another_round(&config, 3, secs(3000)));
        // Fast: up to the maximum.
        assert!(another_round(&config, 11, secs(11 * 40)));
        assert!(!another_round(&config, 12, secs(12 * 40)));
        // In between: as long as one more round fits.
        assert!(another_round(&config, 5, secs(5 * 200)));
        assert!(!another_round(&config, 7, secs(7 * 200)));
    }
}
