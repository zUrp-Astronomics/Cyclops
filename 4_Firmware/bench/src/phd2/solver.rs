// SOURCE: cyclops — 4_Firmware/bench/src/phd2/solver.rs
// AUTHOR: engineer
// DATE: 2026-10-18 (#195)
// STATUS: active

//! cyclops-solve beside PHD2, one synthetic frame a second, without catching up.
//!
//! **One process, its database loaded once**, as a resident solver would: cyclops-solve is given
//! one path, a named pipe, [`MAX_FRAMES`] times (`solve --db … --fov … PIPE PIPE …`). It solves its
//! frames one after the other, reading each to its end (`fs::read`): each time it opens the pipe,
//! it waits for the next frame. The feeder writes one frame into the pipe at each whole second
//! from the start; a second that comes while cyclops-solve still solves the previous frame is
//! skipped, not made up later. cyclops-solve is not changed for this.
//!
//! The frames are those of the image's `frames.txt` (the IMX296's, 1456 × 1088, on the
//! `imx296-16mm` database: [`crate::manifest`]), taken in turn. Each line cyclops-solve prints for a
//! frame is judged against the pointing of the frame fed in that turn ([`crate::measure::judge`]: right
//! within 0.01°).
//!
//! `solve.txt`, one line per event: `t_s=… feed=<image> seq=n` (a frame written), `t_s=…
//! skipped=1` (a second skipped), `t_s=… seq=n image=<image> verdict=right|wrong [reason="…"]`
//! followed by cyclops-solve's own line for the frame (its `total_ms`, `result` …), and its other
//! lines (`database=…`, `params …`) as they come.

use std::fs::{self, File, OpenOptions};
use std::io::{self, BufRead, BufReader, Write as _};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::manifest::{self, Frame};
use crate::measure;

/// How many times the pipe is named: frames for more than three hours.
pub const MAX_FRAMES: usize = 12_000;

/// `O_NONBLOCK` (asm-generic, the same on aarch64 and x86_64): the pipe is opened without
/// waiting, so that a stop is never kept waiting for a reader.
const O_NONBLOCK: i32 = 0o4000;

pub struct Solver {
    child: Child,
    stop: Arc<AtomicBool>,
    feeder: Option<JoinHandle<()>>,
    reader: Option<JoinHandle<()>>,
}

impl Solver {
    pub fn pid(&self) -> u32 {
        self.child.id()
    }

    pub fn stop(mut self) {
        self.stop.store(true, Ordering::Relaxed);
        let _ = self.child.kill();
        let _ = self.child.wait();
        for handle in [self.feeder.take(), self.reader.take()]
            .into_iter()
            .flatten()
        {
            let _ = handle.join();
        }
    }
}

fn append(file: &Arc<Mutex<File>>, line: &str) {
    if let Ok(mut f) = file.lock() {
        let _ = writeln!(f, "{line}");
        let _ = f.flush();
    }
}

/// Writes `bytes` into the pipe at `path` once cyclops-solve reads it, unless `stop` comes first;
/// whether it was written.
pub(crate) fn feed(path: &Path, bytes: &[u8], stop: &AtomicBool) -> bool {
    let mut pipe = loop {
        if stop.load(Ordering::Relaxed) {
            return false;
        }
        match OpenOptions::new()
            .write(true)
            .custom_flags(O_NONBLOCK)
            .open(path)
        {
            Ok(pipe) => break pipe,
            // ENXIO: nobody reads the pipe yet (cyclops-solve is solving).
            Err(_) => thread::sleep(Duration::from_millis(5)),
        }
    };
    let mut at = 0;
    while at < bytes.len() {
        if stop.load(Ordering::Relaxed) {
            return false;
        }
        match pipe.write(&bytes[at..]) {
            Ok(n) => at += n,
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                thread::sleep(Duration::from_millis(2))
            }
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(_) => return false,
        }
    }
    true
}

/// Starts cyclops-solve (`solve`: the command, a wrapper first if any) on the frames of `frames`,
/// its pipe and `solve.txt` in `dir`, `started` the scenario's start.
pub fn start(
    solve: &[String],
    frames: &Path,
    dir: &Path,
    started: Instant,
) -> Result<Solver, String> {
    let list = manifest::read_frames(frames).map_err(|e| e.to_string())?;
    let first = list
        .first()
        .ok_or_else(|| format!("{} lists no frame", frames.display()))?;
    let (database, fov) = (first.database.clone(), first.fov_deg);
    let list: Vec<Frame> = list
        .into_iter()
        .filter(|f| f.database == database && f.fov_deg == fov)
        .collect();
    let bytes: Vec<Vec<u8>> = list
        .iter()
        .map(|f| fs::read(&f.frame).map_err(|e| format!("{}: {e}", f.frame.display())))
        .collect::<Result<_, _>>()?;
    let pipe: PathBuf = dir.join("solve.pipe");
    let _ = fs::remove_file(&pipe);
    let made = Command::new("mkfifo")
        .arg(&pipe)
        .status()
        .map_err(|e| format!("mkfifo: {e}"))?;
    if !made.success() {
        return Err(format!("mkfifo {} failed", pipe.display()));
    }
    let (program, wrapper_args) = solve.split_first().ok_or("no cyclops-solve command")?;
    let child = Command::new(program)
        .args(wrapper_args)
        .arg("solve")
        .arg("--db")
        .arg(&database)
        .arg("--fov")
        .arg(fov.to_string())
        .args(std::iter::repeat_n(&pipe, MAX_FRAMES))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(
            File::create(dir.join("solve.err"))
                .map(Stdio::from)
                .unwrap_or(Stdio::null()),
        )
        .spawn()
        .map_err(|e| format!("cyclops-solve: {e}"))?;
    let mut child = child;
    let stdout = child.stdout.take().ok_or("cyclops-solve's output")?;
    let file = Arc::new(Mutex::new(
        File::create(dir.join("solve.txt")).map_err(|e| e.to_string())?,
    ));
    let stop = Arc::new(AtomicBool::new(false));
    let fed: Arc<Mutex<Vec<usize>>> = Arc::new(Mutex::new(Vec::new()));
    let t = move |at: Instant| at.duration_since(started).as_secs_f64();

    let feeder = {
        let (file, stop, fed, list) = (
            Arc::clone(&file),
            Arc::clone(&stop),
            Arc::clone(&fed),
            list.clone(),
        );
        let pipe = pipe.clone();
        thread::spawn(move || {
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
                let index = seq % list.len();
                seq += 1;
                if let Ok(mut f) = fed.lock() {
                    f.push(index);
                }
                append(
                    &file,
                    &format!(
                        "t_s={:.3} feed={} seq={seq}",
                        t(Instant::now()),
                        list[index].name
                    ),
                );
                if !feed(&pipe, &bytes[index], &stop) {
                    break;
                }
                // The seconds that went by while cyclops-solve worked are skipped.
                let elapsed = begin.elapsed().as_secs();
                for _ in second + 1..=elapsed {
                    append(&file, &format!("t_s={:.3} skipped=1", t(Instant::now())));
                }
                second = second.max(elapsed) + 1;
            }
        })
    };
    let reader = {
        let (file, fed) = (Arc::clone(&file), Arc::clone(&fed));
        thread::spawn(move || {
            let mut answered = 0usize;
            for line in BufReader::new(stdout).lines() {
                let Ok(line) = line else { break };
                let at = t(Instant::now());
                if !line.starts_with("frame=") {
                    append(&file, &format!("t_s={at:.3} {line}"));
                    continue;
                }
                let index = fed.lock().ok().and_then(|f| f.get(answered).copied());
                answered += 1;
                let Some(index) = index else {
                    append(
                        &file,
                        &format!(
                            "t_s={at:.3} seq={answered} image=none verdict=wrong reason=\"no frame fed\" {line}"
                        ),
                    );
                    continue;
                };
                let frame = &list[index];
                let pass = measure::judge(&line, "", "0", &frame.expected, 0.0, None);
                let verdict = match &pass.verdict {
                    measure::Verdict::Right => "verdict=right".to_owned(),
                    measure::Verdict::Wrong(why) => {
                        format!("verdict=wrong reason={}", crate::kv::quote(why))
                    }
                };
                append(
                    &file,
                    &format!(
                        "t_s={at:.3} seq={answered} image={} {verdict} {line}",
                        frame.name
                    ),
                );
            }
        })
    };
    Ok(Solver {
        child,
        stop,
        feeder: Some(feeder),
        reader: Some(reader),
    })
}
