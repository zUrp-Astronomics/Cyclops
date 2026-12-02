//! cyclops-solve in a loop, resident, its database loaded once, as in the PHD2 measurement image
//! ([`crate::phd2::solver`]): one process given a named pipe many times (`solve --db … --fov …
//! PIPE PIPE …`), one frame fed each whole second, a second that comes while it still solves the
//! previous one is skipped, not made up. What it solves:
//!
//! - **synthetic**: the frames of the image's `frames.txt`, taken in turn, each judged against
//!   its pointing;
//! - **camera**: cyclops-capture runs beside it, 100 frames at a time, into a directory of its own;
//!   the frame fed is the oldest one the sensor has finished (the newest may still be being
//!   written), read and deleted. A real frame on a desk has no stars: its solve ends `too-few-stars`
//!   or `no-match`, which is said as it is.
//!
//! `solve-<label>.txt`, one line per event: `t_s=… feed=<image> seq=n`, `t_s=… skipped=1`, `t_s=… seq=n
//! image=… verdict=right|wrong|answered [reason="…"]` followed by cyclops-solve's own line.

use std::fs::{self, File};
use std::io::{BufRead, BufReader, Write as _};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::kv::Fields;
use crate::manifest::{self, Frame};
use crate::measure;
use crate::phd2::solver::feed;

/// How many times the pipe is named: frames for more than three hours.
const MAX_FRAMES: usize = 12_000;
/// The frames one cyclops-capture is asked for, before the next is started.
const CAPTURE_FRAMES: u32 = 100;

/// Where the frames come from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    Synthetic,
    Camera,
}

impl Source {
    pub fn name(self) -> &'static str {
        match self {
            Source::Synthetic => "synthetic",
            Source::Camera => "camera",
        }
    }
}

/// What the loop saw between two moments.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Stats {
    pub fed: u64,
    pub skipped: u64,
    /// `verdict=right`, or `result=solved` on a sensor's frame.
    pub solved: u64,
    pub wrong: u64,
    /// A sensor's frame not solved (no stars, no match).
    pub unsolved: u64,
    /// `total_ms` of every answered frame.
    pub times_ms: Vec<f64>,
}

/// A window of [`Stats`] in numbers.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Summary {
    pub source: String,
    pub fed: u64,
    pub skipped: u64,
    pub solved: u64,
    pub wrong: u64,
    pub unsolved: u64,
    pub answered: usize,
    pub median_ms: Option<f64>,
    pub mean_ms: Option<f64>,
    pub max_ms: Option<f64>,
}

impl Stats {
    /// What happened since `before` (a snapshot of this very loop, earlier), in numbers.
    pub fn summary_since(&self, before: &Stats, source: Source) -> Summary {
        let times = &self.times_ms[before.times_ms.len()..];
        let mut sorted = times.to_vec();
        sorted.sort_by(f64::total_cmp);
        let n = sorted.len();
        let mean = (n > 0).then(|| sorted.iter().sum::<f64>() / n as f64);
        let median = match n {
            0 => None,
            n if n.is_multiple_of(2) => Some((sorted[n / 2 - 1] + sorted[n / 2]) / 2.0),
            n => Some(sorted[n / 2]),
        };
        Summary {
            source: source.name().to_owned(),
            fed: self.fed - before.fed,
            skipped: self.skipped - before.skipped,
            solved: self.solved - before.solved,
            wrong: self.wrong - before.wrong,
            unsolved: self.unsolved - before.unsolved,
            answered: n,
            median_ms: median,
            mean_ms: mean,
            max_ms: sorted.last().copied(),
        }
    }
}

/// What the loop needs.
#[derive(Debug, Clone)]
pub struct Options {
    /// cyclops-solve, a wrapper first if any.
    pub solve: Vec<String>,
    /// `frames.txt`: the frames and the database.
    pub frames: PathBuf,
    /// cyclops-capture, a wrapper first if any; empty: no camera.
    pub capture: Vec<String>,
    pub source: Source,
    /// Where the loop's files go.
    pub dir: PathBuf,
    /// In the names of its files: `reference`, `with-ost`.
    pub label: String,
}

pub struct SolveLoop {
    child: Child,
    stop: Arc<AtomicBool>,
    stats: Arc<Mutex<Stats>>,
    source: Source,
    threads: Vec<JoinHandle<()>>,
}

fn append(file: &Arc<Mutex<File>>, line: &str) {
    if let Ok(mut f) = file.lock() {
        let _ = writeln!(f, "{line}");
        let _ = f.flush();
    }
}

fn update(stats: &Arc<Mutex<Stats>>, change: impl FnOnce(&mut Stats)) {
    if let Ok(mut s) = stats.lock() {
        change(&mut s);
    }
}

/// Keeps one `cyclops-capture` running in `dir`, restarted when it ends, until `stop`.
fn capture_loop(command: Vec<String>, dir: PathBuf, stop: Arc<AtomicBool>, log: Arc<Mutex<File>>) {
    let Some((program, wrapper)) = command.split_first() else {
        return;
    };
    while !stop.load(Ordering::Relaxed) {
        let frames = CAPTURE_FRAMES.to_string();
        let started = Command::new(program)
            .args(wrapper)
            .args([
                "capture",
                "--mode",
                "full",
                "--exposure-us",
                "1000000",
                "--gain",
                "8",
                "--frames",
                &frames,
                "--out",
            ])
            .arg(&dir)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
        let mut child = match started {
            Ok(child) => child,
            Err(e) => {
                append(&log, &format!("capture failed to start: {e}"));
                return;
            }
        };
        append(&log, &format!("capture started pid={}", child.id()));
        loop {
            if stop.load(Ordering::Relaxed) {
                let _ = child.kill();
                let _ = child.wait();
                return;
            }
            match child.try_wait() {
                Ok(Some(status)) => {
                    append(&log, &format!("capture ended: {status}"));
                    break;
                }
                Ok(None) => thread::sleep(Duration::from_millis(100)),
                Err(_) => return,
            }
        }
    }
}

/// The oldest frame the sensor has finished: every one but the newest, the newest being possibly
/// still written. Sorted by modification time.
fn oldest_finished(dir: &Path) -> Option<PathBuf> {
    let mut files: Vec<(std::time::SystemTime, PathBuf)> = fs::read_dir(dir)
        .ok()?
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "cyraw"))
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .collect();
    if files.len() < 2 {
        return None;
    }
    files.sort();
    Some(files.swap_remove(0).1)
}

/// What the feeder thread works with.
struct Feeder {
    list: Vec<Frame>,
    bytes: Vec<Vec<u8>>,
    pipe: PathBuf,
    capture_dir: PathBuf,
    source: Source,
    stop: Arc<AtomicBool>,
    log: Arc<Mutex<File>>,
    stats: Arc<Mutex<Stats>>,
    fed: Arc<Mutex<Vec<String>>>,
    start: Instant,
}

fn feeder(f: Feeder) {
    let Feeder {
        list,
        bytes,
        pipe,
        capture_dir,
        source,
        stop,
        log,
        stats,
        fed,
        start,
    } = f;
    let begin = Instant::now();
    let mut second: u64 = 1;
    let mut seq = 0usize;
    while !stop.load(Ordering::Relaxed) {
        let due = begin + Duration::from_secs(second);
        let now = Instant::now();
        if now < due {
            thread::sleep((due - now).min(Duration::from_millis(200)));
            continue;
        }
        let at = |d: Instant| d.duration_since(start).as_secs_f64();
        let (name, data) = match source {
            Source::Synthetic => {
                let index = seq % list.len();
                (list[index].name.clone(), bytes[index].clone())
            }
            Source::Camera => match oldest_finished(&capture_dir) {
                Some(path) => {
                    let data = fs::read(&path).unwrap_or_default();
                    let _ = fs::remove_file(&path);
                    let name = path
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_default();
                    (name, data)
                }
                None => {
                    // The sensor has not finished a frame yet.
                    append(&log, &format!("t_s={:.3} skipped=1", at(Instant::now())));
                    update(&stats, |s| s.skipped += 1);
                    second = second.max(begin.elapsed().as_secs()) + 1;
                    continue;
                }
            },
        };
        seq += 1;
        if let Ok(mut f) = fed.lock() {
            f.push(name.clone());
        }
        update(&stats, |s| s.fed += 1);
        append(
            &log,
            &format!("t_s={:.3} feed={name} seq={seq}", at(Instant::now())),
        );
        if !feed(&pipe, &data, &stop) {
            break;
        }
        // The seconds that went by while cyclops-solve worked are skipped.
        let elapsed = begin.elapsed().as_secs();
        for _ in second + 1..=elapsed {
            append(&log, &format!("t_s={:.3} skipped=1", at(Instant::now())));
            update(&stats, |s| s.skipped += 1);
        }
        second = second.max(elapsed) + 1;
    }
}

fn reader(
    stdout: std::process::ChildStdout,
    list: Vec<Frame>,
    source: Source,
    log: Arc<Mutex<File>>,
    stats: Arc<Mutex<Stats>>,
    fed: Arc<Mutex<Vec<String>>>,
    start: Instant,
) {
    let mut answered = 0usize;
    for line in BufReader::new(stdout).lines() {
        let Ok(line) = line else { break };
        let at = start.elapsed().as_secs_f64();
        if !line.starts_with("frame=") {
            append(&log, &format!("t_s={at:.3} {line}"));
            continue;
        }
        let name = fed
            .lock()
            .ok()
            .and_then(|f| f.get(answered).cloned())
            .unwrap_or_else(|| "none".to_owned());
        answered += 1;
        let fields = Fields::parse(&line);
        let verdict = match source {
            Source::Synthetic => match list.iter().find(|f| f.name == name) {
                Some(frame) => {
                    let pass = measure::judge(&line, "", "0", &frame.expected, 0.0, None);
                    match pass.verdict {
                        measure::Verdict::Right => "verdict=right".to_owned(),
                        measure::Verdict::Wrong(why) => {
                            format!("verdict=wrong reason={}", crate::kv::quote(&why))
                        }
                    }
                }
                None => "verdict=wrong reason=\"no frame fed\"".to_owned(),
            },
            Source::Camera => "verdict=answered".to_owned(),
        };
        update(&stats, |s| {
            if verdict.starts_with("verdict=right") {
                s.solved += 1;
            } else if verdict.starts_with("verdict=wrong") {
                s.wrong += 1;
            } else if fields.get("result") == Some("solved") {
                s.solved += 1;
            } else {
                s.unsolved += 1;
            }
            if let Some(ms) = fields.number("total_ms") {
                s.times_ms.push(ms);
            }
        });
        append(
            &log,
            &format!("t_s={at:.3} seq={answered} image={name} {verdict} {line}"),
        );
    }
}

impl SolveLoop {
    /// Starts cyclops-solve and its source. `started` is the time zero of `solve-<label>.txt`.
    pub fn start(options: &Options, started: Instant) -> Result<SolveLoop, String> {
        let list = manifest::read_frames(&options.frames).map_err(|e| e.to_string())?;
        let first = list
            .first()
            .ok_or_else(|| format!("{} lists no frame", options.frames.display()))?
            .clone();
        let list: Vec<Frame> = list
            .into_iter()
            .filter(|f| f.database == first.database && f.fov_deg == first.fov_deg)
            .collect();
        let bytes: Vec<Vec<u8>> = list
            .iter()
            .map(|f| fs::read(&f.frame).map_err(|e| format!("{}: {e}", f.frame.display())))
            .collect::<Result<_, _>>()?;
        let pipe = options.dir.join(format!("solve-{}.pipe", options.label));
        let _ = fs::remove_file(&pipe);
        let made = Command::new("mkfifo")
            .arg(&pipe)
            .status()
            .map_err(|e| format!("mkfifo: {e}"))?;
        if !made.success() {
            return Err(format!("mkfifo {} failed", pipe.display()));
        }
        let (program, wrapper) = options
            .solve
            .split_first()
            .ok_or("no cyclops-solve command")?;
        let mut child = Command::new(program)
            .args(wrapper)
            .arg("solve")
            .arg("--db")
            .arg(&first.database)
            .arg("--fov")
            .arg(first.fov_deg.to_string())
            .args(std::iter::repeat_n(&pipe, MAX_FRAMES))
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(
                File::create(options.dir.join(format!("solve-{}.err", options.label)))
                    .map(Stdio::from)
                    .unwrap_or(Stdio::null()),
            )
            .spawn()
            .map_err(|e| format!("cyclops-solve: {e}"))?;
        let stdout = child.stdout.take().ok_or("cyclops-solve's output")?;
        let log = Arc::new(Mutex::new(
            File::create(options.dir.join(format!("solve-{}.txt", options.label)))
                .map_err(|e| e.to_string())?,
        ));
        let stop = Arc::new(AtomicBool::new(false));
        let stats = Arc::new(Mutex::new(Stats::default()));
        let fed = Arc::new(Mutex::new(Vec::new()));
        let capture_dir = options.dir.join(format!("capture-{}", options.label));
        let mut threads = Vec::new();
        if options.source == Source::Camera {
            fs::create_dir_all(&capture_dir).map_err(|e| e.to_string())?;
            let (command, dir, flag, file) = (
                options.capture.clone(),
                capture_dir.clone(),
                Arc::clone(&stop),
                Arc::clone(&log),
            );
            threads.push(thread::spawn(move || {
                capture_loop(command, dir, flag, file)
            }));
        }
        {
            let (list, flag, file, stats, fed, source, capture_dir) = (
                list.clone(),
                Arc::clone(&stop),
                Arc::clone(&log),
                Arc::clone(&stats),
                Arc::clone(&fed),
                options.source,
                capture_dir,
            );
            let pipe = pipe.clone();
            threads.push(thread::spawn(move || {
                feeder(Feeder {
                    list,
                    bytes,
                    pipe,
                    capture_dir,
                    source,
                    stop: flag,
                    log: file,
                    stats,
                    fed,
                    start: started,
                });
            }));
        }
        {
            let (log, stats, source) = (Arc::clone(&log), Arc::clone(&stats), options.source);
            threads.push(thread::spawn(move || {
                reader(stdout, list, source, log, stats, fed, started);
            }));
        }
        Ok(SolveLoop {
            child,
            stop,
            stats,
            source: options.source,
            threads,
        })
    }

    pub fn source(&self) -> Source {
        self.source
    }

    /// What the loop has seen so far.
    pub fn stats(&self) -> Stats {
        self.stats.lock().map(|s| s.clone()).unwrap_or_default()
    }

    pub fn stop(mut self) -> Stats {
        self.stop.store(true, Ordering::Relaxed);
        let _ = self.child.kill();
        let _ = self.child.wait();
        for handle in self.threads.drain(..) {
            let _ = handle.join();
        }
        self.stats()
    }
}

/// Whether the camera answers: one frame captured within `timeout`, into `dir`.
pub fn camera_answers(capture: &[String], dir: &Path, timeout: Duration) -> Result<(), String> {
    let (program, wrapper) = capture.split_first().ok_or("no cyclops-capture command")?;
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let mut child = Command::new(program)
        .args(wrapper)
        .args([
            "capture",
            "--mode",
            "full",
            "--exposure-us",
            "100000",
            "--gain",
            "8",
            "--frames",
            "1",
            "--out",
        ])
        .arg(dir)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("cannot start it: {e}"))?;
    let deadline = Instant::now() + timeout;
    let status = loop {
        match child.try_wait().map_err(|e| e.to_string())? {
            Some(status) => break status,
            None if Instant::now() >= deadline => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!("no frame within {} s", timeout.as_secs()));
            }
            None => thread::sleep(Duration::from_millis(100)),
        }
    };
    if !status.success() {
        return Err(format!("it exited with {status}"));
    }
    let frames = fs::read_dir(dir)
        .map_err(|e| e.to_string())?
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "cyraw"))
        .count();
    if frames == 0 {
        return Err("it wrote no frame".to_owned());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_summary_counts_since_a_snapshot_and_takes_the_median() {
        let before = Stats {
            fed: 2,
            skipped: 1,
            solved: 2,
            wrong: 0,
            unsolved: 0,
            times_ms: vec![1000.0, 1000.0],
        };
        let now = Stats {
            fed: 6,
            skipped: 2,
            solved: 5,
            wrong: 1,
            unsolved: 0,
            times_ms: vec![1000.0, 1000.0, 100.0, 300.0, 200.0, 400.0],
        };
        let summary = now.summary_since(&before, Source::Synthetic);
        assert_eq!(summary.source, "synthetic");
        assert_eq!(
            (summary.fed, summary.skipped, summary.solved, summary.wrong),
            (4, 1, 3, 1)
        );
        assert_eq!(summary.answered, 4);
        assert_eq!(summary.median_ms, Some(250.0));
        assert_eq!(summary.mean_ms, Some(250.0));
        assert_eq!(summary.max_ms, Some(400.0));
    }

    #[test]
    fn the_oldest_finished_frame_leaves_the_newest_alone() {
        let dir =
            std::env::temp_dir().join(format!("cyclops-ostlite-frames-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        assert_eq!(oldest_finished(&dir), None);
        fs::write(dir.join("a.cyraw"), "a").unwrap();
        assert_eq!(
            oldest_finished(&dir),
            None,
            "the only frame may still be written"
        );
        thread::sleep(Duration::from_millis(30));
        fs::write(dir.join("b.cyraw"), "b").unwrap();
        fs::write(dir.join("c.txt"), "not a frame").unwrap();
        assert_eq!(oldest_finished(&dir), Some(dir.join("a.cyraw")));
    }
}
