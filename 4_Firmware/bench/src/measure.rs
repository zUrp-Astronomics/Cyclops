// SOURCE: cyclops — 4_Firmware/bench/src/measure.rs
// AUTHOR: engineer
// DATE: 2026-10-15
// STATUS: active

//! One pass: one variant of cyclops-solve on one frame, in its own process —
//! `cyclops-solve solve --db <DB> --fov <FIELD> <FRAME>` — and what it gives: the timings
//! cyclops-solve prints (`load_ms`, `extraction_ms`, `solve_ms`, `total_ms`), the wall-clock time
//! of the process, its peak resident memory (read by GNU time, `%M`, which is what `wait4`
//! reports), its result, and whether that result is right.
//!
//! **Right** means solved at the frame's pointing, within [`TOLERANCE_DEG`] on `ra_deg`,
//! `dec_deg` and `roll_deg` (the criterion of `4_Firmware/solve/README.md`, "Runs"), with the
//! process ending normally. Anything else — a failure, a solution elsewhere, a crash, a time-out —
//! is **wrong**, with the reason.

use std::ffi::OsString;
use std::fs;
use std::io;
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Output, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use crate::kv::Fields;
use crate::manifest::{Frame, Pointing};

/// How far from the frame's pointing a solution may be, on each of `ra_deg`, `dec_deg` and
/// `roll_deg`, in degrees.
pub const TOLERANCE_DEG: f64 = 0.01;

/// How a pass is run.
#[derive(Debug, Clone)]
pub struct Runner {
    /// GNU time, which reads the peak memory of the process; `None`: no memory reading (the
    /// build's checks under qemu, where it would be qemu's).
    pub time: Option<PathBuf>,
    /// A command that runs the binary (`qemu-aarch64 -cpu cortex-a53`); empty on the card.
    pub wrapper: Vec<String>,
    /// A pass that has not ended after this is killed, and wrong.
    pub timeout: Duration,
    /// Where GNU time writes what it reads.
    pub scratch: PathBuf,
}

/// Whether a pass is right.
#[derive(Debug, Clone, PartialEq)]
pub enum Verdict {
    Right,
    Wrong(String),
}

impl Verdict {
    pub fn is_right(&self) -> bool {
        *self == Verdict::Right
    }
}

/// What one pass gave.
#[derive(Debug, Clone, PartialEq)]
pub struct Pass {
    pub load_ms: Option<f64>,
    pub extraction_ms: Option<f64>,
    pub solve_ms: Option<f64>,
    pub total_ms: Option<f64>,
    /// From the start of the process to its end, as the bench measures it.
    pub wall_ms: f64,
    /// Peak resident memory of the process, kB.
    pub rss_kb: Option<u64>,
    /// `solved`, a failure of cyclops-solve (`no-match`, `timeout`, …), or what happened to the
    /// process (`crashed`, `killed`, `no-output`).
    pub result: String,
    /// How far the solution is from the frame's pointing, in absolute degrees.
    pub deviation: Option<Pointing>,
    pub verdict: Verdict,
    /// How the process ended: `0`, another code, `signal N`, or `killed after N s`.
    pub exit: String,
    /// cyclops-solve's line for the frame, as it printed it (empty when it printed none).
    pub line: String,
}

/// The smallest angle between two angles, in degrees (359.999 and 0 are 0.001 apart).
pub fn angle_diff(a: f64, b: f64) -> f64 {
    let d = (a - b).rem_euclid(360.0);
    d.min(360.0 - d)
}

/// Judges what cyclops-solve printed for one frame, the process having ended as `exit` says
/// (`"0"` for a normal end). `wall_ms` and `rss_kb` are the bench's.
pub fn judge(
    stdout: &str,
    stderr: &str,
    exit: &str,
    expected: &Pointing,
    wall_ms: f64,
    rss_kb: Option<u64>,
) -> Pass {
    let load = stdout
        .lines()
        .find(|line| line.starts_with("database="))
        .map(Fields::parse);
    let frame = stdout
        .lines()
        .find(|line| line.starts_with("frame="))
        .map(Fields::parse);
    let number = |fields: &Option<Fields>, key: &str| fields.as_ref().and_then(|f| f.number(key));
    let mut pass = Pass {
        load_ms: number(&load, "load_ms"),
        extraction_ms: number(&frame, "extraction_ms"),
        solve_ms: number(&frame, "solve_ms"),
        total_ms: number(&frame, "total_ms"),
        wall_ms,
        rss_kb,
        result: String::new(),
        deviation: None,
        verdict: Verdict::Right,
        exit: exit.to_owned(),
        line: stdout
            .lines()
            .find(|line| line.starts_with("frame="))
            .unwrap_or("")
            .to_owned(),
    };
    let last_error = stderr
        .lines()
        .rev()
        .find(|line| !line.trim().is_empty())
        .unwrap_or("")
        .trim()
        .to_owned();
    let Some(frame) = frame else {
        pass.result = if exit == "0" {
            "no-output".into()
        } else if exit.starts_with("killed") {
            "killed".into()
        } else {
            "crashed".into()
        };
        pass.verdict = Verdict::Wrong(format!(
            "no result line; exit {exit}{}",
            if last_error.is_empty() {
                String::new()
            } else {
                format!(": {last_error}")
            }
        ));
        return pass;
    };
    pass.result = frame.get("result").unwrap_or("none").to_owned();
    if pass.result == "solved" {
        let solved = (
            frame.number("ra_deg"),
            frame.number("dec_deg"),
            frame.number("roll_deg"),
        );
        if let (Some(ra), Some(dec), Some(roll)) = solved {
            pass.deviation = Some(Pointing {
                ra_deg: angle_diff(ra, expected.ra_deg),
                dec_deg: (dec - expected.dec_deg).abs(),
                roll_deg: angle_diff(roll, expected.roll_deg),
            });
        }
    }
    pass.verdict = if exit != "0" {
        Verdict::Wrong(format!("exit {exit}: {last_error}"))
    } else if pass.result != "solved" {
        Verdict::Wrong(format!(
            "{}: {}",
            pass.result,
            frame.get("reason").unwrap_or("no reason given")
        ))
    } else {
        match pass.deviation {
            None => Verdict::Wrong("solved, without a readable pointing".into()),
            Some(d)
                if d.ra_deg > TOLERANCE_DEG
                    || d.dec_deg > TOLERANCE_DEG
                    || d.roll_deg > TOLERANCE_DEG =>
            {
                Verdict::Wrong(format!(
                    "solved {:.4}° ra, {:.4}° dec, {:.4}° roll away from its pointing ({expected})",
                    d.ra_deg, d.dec_deg, d.roll_deg
                ))
            }
            Some(_) => Verdict::Right,
        }
    };
    pass
}

/// How a process ended, in words: its code, or the signal that ended it.
pub fn describe_exit(status: &ExitStatus) -> String {
    match (status.code(), status.signal()) {
        (Some(code), _) => code.to_string(),
        (None, Some(signal)) => format!("signal {signal}"),
        (None, None) => "unknown".into(),
    }
}

/// The processes whose parent is `pid`, and theirs, read from `proc` (`/proc`).
pub fn descendants(proc: &Path, pid: u32) -> Vec<u32> {
    let mut parents: Vec<(u32, u32)> = Vec::new();
    if let Ok(entries) = fs::read_dir(proc) {
        for entry in entries.flatten() {
            let Some(child) = entry
                .file_name()
                .to_str()
                .and_then(|n| n.parse::<u32>().ok())
            else {
                continue;
            };
            // /proc/<pid>/stat: "pid (comm) state ppid …", comm may hold spaces and parentheses.
            let Ok(stat) = fs::read_to_string(entry.path().join("stat")) else {
                continue;
            };
            let Some(after) = stat.rfind(')').map(|at| &stat[at + 1..]) else {
                continue;
            };
            if let Some(ppid) = after.split_whitespace().nth(1).and_then(|p| p.parse().ok()) {
                parents.push((child, ppid));
            }
        }
    }
    let mut found = Vec::new();
    let mut frontier = vec![pid];
    while let Some(parent) = frontier.pop() {
        for &(child, ppid) in &parents {
            if ppid == parent && !found.contains(&child) {
                found.push(child);
                frontier.push(child);
            }
        }
    }
    found
}

fn kill_tree(pid: u32) {
    let mut pids = descendants(Path::new("/proc"), pid);
    pids.push(pid);
    let _ = Command::new("kill")
        .arg("-KILL")
        .args(pids.iter().map(u32::to_string))
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}

/// Runs `binary` on `frame` once, as `runner` says, and judges it.
pub fn run_pass(runner: &Runner, binary: &Path, frame: &Frame) -> io::Result<Pass> {
    let time_out = runner.scratch.join("time.out");
    let _ = fs::remove_file(&time_out);
    let mut argv: Vec<OsString> = Vec::new();
    if let Some(time) = &runner.time {
        argv.push(time.into());
        argv.push("-f".into());
        argv.push("cyclops-bench rss_kb=%M".into());
        argv.push("-o".into());
        argv.push(time_out.clone().into());
    }
    argv.extend(runner.wrapper.iter().map(OsString::from));
    argv.push(binary.into());
    argv.push("solve".into());
    argv.push("--db".into());
    argv.push(frame.database.clone().into());
    argv.push("--fov".into());
    argv.push(frame.fov_deg.to_string().into());
    argv.push(frame.frame.clone().into());

    let start = Instant::now();
    let child = Command::new(&argv[0])
        .args(&argv[1..])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let pid = child.id();
    let (tx, rx) = mpsc::channel::<(io::Result<Output>, Instant)>();
    thread::spawn(move || {
        let output = child.wait_with_output();
        let _ = tx.send((output, Instant::now()));
    });
    let (output, end, killed) = match rx.recv_timeout(runner.timeout) {
        Ok((output, end)) => (output, end, false),
        Err(_) => {
            kill_tree(pid);
            let (output, end) = rx
                .recv()
                .map_err(|_| io::Error::other("the pass's waiting thread vanished"))?;
            (output, end, true)
        }
    };
    let output = output?;
    let wall_ms = end.duration_since(start).as_secs_f64() * 1000.0;

    let mut exit = describe_exit(&output.status);
    let mut rss_kb = None;
    if runner.time.is_some() {
        let report = fs::read_to_string(&time_out).unwrap_or_default();
        for line in report.lines() {
            if let Some(signal) = line.strip_prefix("Command terminated by signal ") {
                exit = format!("signal {}", signal.trim());
            }
            if let Some(kb) = Fields::parse(line).get("rss_kb") {
                rss_kb = kb.parse().ok();
            }
        }
        if rss_kb.is_none() && !killed {
            return Err(io::Error::other(format!(
                "{} wrote no peak memory in {}: is it GNU time?",
                argv[0].to_string_lossy(),
                time_out.display()
            )));
        }
    }
    if killed {
        exit = format!("killed after {} s", runner.timeout.as_secs());
    }
    Ok(judge(
        &String::from_utf8_lossy(&output.stdout),
        &String::from_utf8_lossy(&output.stderr),
        &exit,
        &frame.expected,
        wall_ms,
        rss_kb,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    const AT: Pointing = Pointing {
        ra_deg: 83.8,
        dec_deg: -1.2,
        roll_deg: 0.0,
    };
    const LOAD: &str = "database=db.t3db load_ms=7.137 stars=21421 patterns=177731 band_deg=16.060..19.620\nparams match_threshold=1e-5 fov_deg=17.84\n";

    fn solved(ra: &str, dec: &str, roll: &str) -> String {
        format!(
            "{LOAD}frame=f.cyraw sensor_timestamp_ns=1 stars=197 extraction_ms=11.780 solve_ms=0.603 total_ms=12.383 result=solved ra_deg={ra} dec_deg={dec} roll_deg={roll} fov_deg=17.8401 matched=135 mirrored=false\n"
        )
    }

    #[test]
    fn angles_wrap() {
        assert!((angle_diff(359.999, 0.0) - 0.001).abs() < 1e-9);
        assert!((angle_diff(0.0, 359.999) - 0.001).abs() < 1e-9);
        assert!((angle_diff(180.001, 180.0) - 0.001).abs() < 1e-9);
        assert!((angle_diff(10.0, 350.0) - 20.0).abs() < 1e-9);
    }

    #[test]
    fn a_solution_at_its_pointing_is_right_with_its_timings() {
        let pass = judge(
            &solved("83.80000", "-1.19999", "359.999"),
            "",
            "0",
            &AT,
            700.0,
            Some(31344),
        );
        assert_eq!(pass.verdict, Verdict::Right);
        assert_eq!(pass.load_ms, Some(7.137));
        assert_eq!(pass.extraction_ms, Some(11.78));
        assert_eq!(pass.solve_ms, Some(0.603));
        assert_eq!(pass.total_ms, Some(12.383));
        assert_eq!(pass.wall_ms, 700.0);
        assert_eq!(pass.rss_kb, Some(31344));
        assert_eq!(pass.result, "solved");
        let d = pass.deviation.unwrap();
        assert!(d.roll_deg < 0.0011 && d.dec_deg < 0.00002, "{d:?}");
    }

    #[test]
    fn a_solution_elsewhere_is_wrong() {
        for (ra, dec, roll) in [
            ("83.82000", "-1.2", "0"),
            ("83.8", "-1.22", "0"),
            ("83.8", "-1.2", "0.02"),
        ] {
            let pass = judge(&solved(ra, dec, roll), "", "0", &AT, 1.0, None);
            let Verdict::Wrong(reason) = &pass.verdict else {
                panic!("{ra} {dec} {roll} judged right");
            };
            assert!(reason.contains("away from its pointing"), "{reason}");
        }
    }

    #[test]
    fn a_failure_is_wrong_with_its_reason() {
        let out = format!(
            "{LOAD}frame=f.cyraw sensor_timestamp_ns=1 stars=0 extraction_ms=9.0 solve_ms=none total_ms=9.0 result=too-few-stars reason=\"too few stars to solve (0 extracted)\"\n"
        );
        let pass = judge(&out, "", "0", &AT, 1.0, None);
        assert_eq!(pass.result, "too-few-stars");
        assert_eq!(pass.solve_ms, None);
        assert_eq!(pass.total_ms, Some(9.0));
        assert_eq!(
            pass.verdict,
            Verdict::Wrong("too-few-stars: too few stars to solve (0 extracted)".into())
        );
    }

    #[test]
    fn a_crash_is_wrong() {
        let pass = judge(LOAD, "\nIllegal instruction\n", "signal 4", &AT, 1.0, None);
        assert_eq!(pass.result, "crashed");
        assert_eq!(pass.load_ms, Some(7.137));
        assert_eq!(
            pass.verdict,
            Verdict::Wrong("no result line; exit signal 4: Illegal instruction".into())
        );
        let killed = judge("", "", "killed after 180 s", &AT, 1.0, None);
        assert_eq!(killed.result, "killed");
        // A right line with a bad exit is still wrong.
        let late = judge(&solved("83.8", "-1.2", "0"), "boom", "1", &AT, 1.0, None);
        assert_eq!(late.verdict, Verdict::Wrong("exit 1: boom".into()));
    }

    #[test]
    fn descendants_are_read_from_proc() {
        let proc = std::env::temp_dir().join(format!("cyclops-bench-proc-{}", std::process::id()));
        let _ = fs::remove_dir_all(&proc);
        for (pid, stat) in [
            ("10", "10 (time) S 1 10"),
            ("11", "11 (cyclops solve)) R 10 10"),
            ("12", "12 (sh) S 11 10"),
            ("13", "13 (other) S 1 13"),
        ] {
            fs::create_dir_all(proc.join(pid)).unwrap();
            fs::write(proc.join(pid).join("stat"), stat).unwrap();
        }
        fs::create_dir_all(proc.join("self")).unwrap();
        let mut found = descendants(&proc, 10);
        found.sort_unstable();
        assert_eq!(found, vec![11, 12]);
        assert!(descendants(&proc, 13).is_empty());
    }
}
