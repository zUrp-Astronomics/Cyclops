// SOURCE: cyclops — 4_Firmware/bench/src/phd2/sampler.rs
// AUTHOR: engineer
// DATE: 2026-10-18 (#195)
// STATUS: active

//! The sampler: a thread that writes one line a second to `samples.txt`, on a fixed beat (the
//! k-th line at k seconds after the scenario's start, a late line not caught up), each line
//! `key=value` fields in a fixed order — what `cut`, `awk` or [`crate::kv::Fields`] read back:
//!
//! - `t_s` (seconds since the scenario started), `phase` (`calm`, `start`, `looping`,
//!   `calibrating`, `guiding`, `stop`);
//! - the system: `mem_available_kb`, `mem_free_kb`, `cpu_pct` (the share of the four cores that
//!   was busy since the previous line); `temp_c` (the SoC), `freq_khz` (the clock the firmware
//!   reads back), `undervoltage` (the firmware's alarm, 0 or 1), `throttled` (the bits of
//!   `vcgencmd get_throttled`, read every [`THROTTLED_EVERY`] lines, the last reading repeated
//!   between) — [`crate::system`] for the first three;
//! - per process ([`super::summary::PROCESSES`]: PHD2, Xvfb, cyclops-solve, and this program
//!   itself, the instrumentation): `<name>_cpu_pct` (% of one core since the previous line),
//!   `<name>_pss_kb`, `<name>_rss_kb`, `<name>_hwm_kb`.
//!
//! A value that cannot be read is `none`: a process not started yet or ended, a file the kernel
//! does not offer. indiserver is not among the processes: PHD2's profile has no INDI device, and
//! nothing starts it (`image/README.md`).

use std::fmt::Write as _;
use std::fs::File;
use std::io::Write as _;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use super::procfs::{self, Proc, ProcessReading};
use super::summary::PROCESSES;
use crate::system::System;

/// `vcgencmd get_throttled` is run every this many lines.
pub const THROTTLED_EVERY: u64 = 10;

/// The processes a sample follows (this program is always followed).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Watched {
    Phd2,
    Xvfb,
    Solve,
}

impl Watched {
    fn index(self) -> usize {
        match self {
            Watched::Phd2 => 0,
            Watched::Xvfb => 1,
            Watched::Solve => 2,
        }
    }
}

struct State {
    phase: String,
    pids: [Option<u32>; 4],
}

pub struct Sampler {
    state: Arc<Mutex<State>>,
    stop: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
}

/// The firmware's throttling bits from what `vcgencmd get_throttled` printed (`throttled=0x50005`).
pub fn parse_throttled(text: &str) -> Option<String> {
    let value = text.trim().strip_prefix("throttled=")?;
    let hex = value.strip_prefix("0x").unwrap_or(value);
    u64::from_str_radix(hex, 16)
        .ok()
        .map(|bits| format!("0x{bits:x}"))
}

fn throttled(command: &[String]) -> Option<String> {
    let (program, args) = command.split_first()?;
    let output = Command::new(program).args(args).output().ok()?;
    output
        .status
        .success()
        .then(|| parse_throttled(&String::from_utf8_lossy(&output.stdout)))
        .flatten()
}

fn opt<T: std::fmt::Display>(value: Option<T>) -> String {
    value.map_or_else(|| "none".into(), |v| v.to_string())
}

fn pct(value: Option<f64>) -> String {
    value.map_or_else(|| "none".into(), |v| format!("{v:.1}"))
}

impl Sampler {
    pub fn start(
        proc_root: PathBuf,
        system: System,
        vcgencmd: Vec<String>,
        every: Duration,
        mut file: File,
        started: Instant,
    ) -> Sampler {
        let state = Arc::new(Mutex::new(State {
            phase: "calm".into(),
            pids: [None, None, None, Some(std::process::id())],
        }));
        let stop = Arc::new(AtomicBool::new(false));
        let (shared, flag) = (Arc::clone(&state), Arc::clone(&stop));
        let handle = thread::spawn(move || {
            let proc = Proc::new(proc_root);
            let mut previous_system = proc.system();
            let mut previous: [Option<(u32, ProcessReading)>; 4] = [None; 4];
            let mut previous_at = Instant::now();
            let mut last_throttled: Option<String> = None;
            let mut k: u64 = 1;
            let mut written: u64 = 0;
            'beat: loop {
                let due = started + every.mul_f64(k as f64);
                loop {
                    if flag.load(Ordering::Relaxed) {
                        break 'beat;
                    }
                    let now = Instant::now();
                    if now >= due {
                        break;
                    }
                    // Short sleeps, so that a stop is not kept waiting for a whole beat.
                    thread::sleep((due - now).min(Duration::from_millis(200)));
                }
                // Late by more than a beat: the next beat is the current one, no catching up.
                let current = (Instant::now().duration_since(started).as_secs_f64()
                    / every.as_secs_f64()) as u64;
                k = k.max(current);
                let (phase, pids) = {
                    let s = shared.lock().unwrap_or_else(|p| p.into_inner());
                    (s.phase.clone(), s.pids)
                };
                let at = Instant::now();
                let seconds = at.duration_since(previous_at).as_secs_f64();
                let sys = proc.system();
                if written.is_multiple_of(THROTTLED_EVERY) && !vcgencmd.is_empty() {
                    last_throttled = throttled(&vcgencmd);
                }
                let mut line = format!(
                    "t_s={:.3} phase={phase} mem_available_kb={} mem_free_kb={} cpu_pct={} temp_c={} freq_khz={} undervoltage={} throttled={}",
                    at.duration_since(started).as_secs_f64(),
                    opt(sys.mem_available_kb),
                    opt(sys.mem_free_kb),
                    pct(procfs::system_cpu_pct(&previous_system, &sys)),
                    system
                        .temp_c()
                        .map_or_else(|| "none".into(), |t| format!("{t:.1}")),
                    opt(system.freq_khz()),
                    opt(system.undervoltage().map(u8::from)),
                    last_throttled.as_deref().unwrap_or("none"),
                );
                for (i, name) in PROCESSES.iter().enumerate() {
                    let reading = pids[i].map(|pid| (pid, proc.process(pid)));
                    let cpu = match (&previous[i], &reading) {
                        (Some((p0, r0)), Some((p1, r1))) if p0 == p1 => {
                            procfs::process_cpu_pct(r0, r1, seconds)
                        }
                        _ => None,
                    };
                    let r = reading.map(|(_, r)| r).unwrap_or_default();
                    let _ = write!(
                        line,
                        " {name}_cpu_pct={} {name}_pss_kb={} {name}_rss_kb={} {name}_hwm_kb={}",
                        pct(cpu),
                        opt(r.pss_kb),
                        opt(r.rss_kb),
                        opt(r.hwm_kb)
                    );
                    previous[i] = reading;
                }
                previous_system = sys;
                previous_at = at;
                let _ = writeln!(file, "{line}");
                let _ = file.flush();
                written += 1;
                k += 1;
            }
            let _ = file.sync_all();
        });
        Sampler {
            state,
            stop,
            handle: Some(handle),
        }
    }

    pub fn set_phase(&self, phase: &str) {
        if let Ok(mut s) = self.state.lock() {
            phase.clone_into(&mut s.phase);
        }
    }

    pub fn watch(&self, which: Watched, pid: u32) {
        if let Ok(mut s) = self.state.lock() {
            s.pids[which.index()] = Some(pid);
        }
    }

    pub fn finish(mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

impl Drop for Sampler {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kv::Fields;

    #[test]
    fn throttled_bits_are_read() {
        assert_eq!(
            parse_throttled("throttled=0x50005\n").as_deref(),
            Some("0x50005")
        );
        assert_eq!(parse_throttled("throttled=0x0").as_deref(), Some("0x0"));
        assert_eq!(parse_throttled("error=1 error_msg=\"x\""), None);
    }

    #[test]
    fn lines_come_one_a_beat_at_most_with_this_process_followed() {
        let path =
            std::env::temp_dir().join(format!("cyclops-phd2-samples-{}", std::process::id()));
        let file = File::create(&path).unwrap();
        let fake_vcgencmd = vec!["echo".to_owned(), "throttled=0x20000".to_owned()];
        let every = Duration::from_millis(100);
        let started = Instant::now();
        let sampler = Sampler::start(
            "/".into(),
            System::new("/nonexistent"),
            fake_vcgencmd,
            every,
            file,
            started,
        );
        // Waits until the file holds `n` lines, ten seconds at most: lines come, however slow the
        // machine; ten seconds without them is a sampler that no longer samples. How many come in
        // a given time is not judged (the CI judges the code, not the machine's speed).
        let wait_lines = |n: usize| {
            let since = Instant::now();
            loop {
                let text = std::fs::read_to_string(&path).unwrap_or_default();
                if text.lines().count() >= n {
                    return;
                }
                assert!(since.elapsed() < Duration::from_secs(10), "{text}");
                thread::sleep(Duration::from_millis(10));
            }
        };
        wait_lines(1);
        sampler.set_phase("guiding");
        let mut child = Command::new("sleep").arg("5").spawn().unwrap();
        sampler.watch(Watched::Phd2, child.id());
        // Two lines past the ones already written: two readings of the child, its CPU between them.
        let written = std::fs::read_to_string(&path).unwrap().lines().count();
        wait_lines(written + 2);
        sampler.finish();
        let elapsed = started.elapsed();
        let _ = child.kill();
        let _ = child.wait();
        let text = std::fs::read_to_string(&path).unwrap();
        let lines: Vec<Fields> = text.lines().map(Fields::parse).collect();
        // One line a beat at most, from the first beat: a bound of the code's pace, which a slower
        // machine keeps all the more (a late beat is not made up).
        assert!(
            lines.len() as u128 <= elapsed.as_millis() / every.as_millis(),
            "{} lines in {elapsed:?}: {text}",
            lines.len()
        );
        let first = &lines[0];
        assert_eq!(first.get("phase"), Some("calm"));
        assert_eq!(first.get("temp_c"), Some("none"));
        assert_eq!(first.get("throttled"), Some("0x20000"));
        assert_eq!(first.get("phd2_pss_kb"), Some("none"));
        assert!(first.number("bench_hwm_kb").is_some(), "{text}");
        assert!(first.number("mem_available_kb").is_some(), "{text}");
        let last = lines.last().unwrap();
        assert_eq!(last.get("phase"), Some("guiding"));
        assert!(last.number("phd2_rss_kb").is_some(), "{text}");
        assert!(last.number("phd2_cpu_pct").is_some(), "{text}");
        let t: Vec<f64> = lines.iter().map(|f| f.number("t_s").unwrap()).collect();
        assert!(t.windows(2).all(|w| w[1] > w[0]), "{t:?}");
        let _ = std::fs::remove_file(&path);
    }
}
