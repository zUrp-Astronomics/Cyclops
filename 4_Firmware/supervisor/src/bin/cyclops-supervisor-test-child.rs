// SOURCE: cyclops — 4_Firmware/supervisor/src/bin/cyclops-supervisor-test-child.rs, the process the tests supervise
// AUTHOR: engineer
// DATE: 2026-10-21
// STATUS: active

//! **Not a program of the product**: the process `tests/supervisor.rs` gives the supervisor to
//! watch. It beats as a process of Cyclops beats — `HeartbeatSender`, from its loop — and, on
//! command, stops beating while staying alive, exits, ignores SIGTERM, or announces another
//! period than the one it is given. `--unless PATH`: no exit if PATH exists when it starts — a
//! process that dies young until the test lets it live; `--exit-if PATH`: it exits as soon as PATH
//! exists — one that lived until the test kills it young again.
//!
//! For the fallback's order, two instants on the system's clock (nanoseconds since the epoch, one
//! line appended to the file): `--mark-start PATH`, when it starts; `--linger-ms N --mark-death
//! PATH`, SIGTERM caught: it lives N ms more, then writes the instant and exits, status 0 — the
//! last thing it does.
//!
//! ```text
//! cyclops-supervisor-test-child --name NAME [--beats N] [--exit-after-ms N [--unless PATH]]
//!                               [--exit-if PATH] [--ignore-term]
//!                               [--mark-start PATH] [--linger-ms N --mark-death PATH]
//!                               [--announce-ms N] [--quiet]
//!                               [--supervisor PATH --heartbeat-ms N]   (the supervisor's)
//! ```
//!
//! It exits with status 3 when the supervisor's two arguments are not what its mode expects:
//! both, to beat; neither, with `--quiet`.

use std::io::Write;
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant, SystemTime};

use cyclops_messages::heartbeat::HeartbeatSender;

#[derive(Default)]
struct Args {
    name: String,
    beats: Option<u64>,
    exit_after: Option<Duration>,
    unless: Option<String>,
    exit_if: Option<String>,
    ignore_term: bool,
    mark_start: Option<String>,
    linger: Option<Duration>,
    mark_death: Option<String>,
    announce_ms: Option<u64>,
    quiet: bool,
    supervisor: Option<String>,
    heartbeat_ms: Option<u64>,
}

fn parse() -> Result<Args, String> {
    let mut args = Args::default();
    let mut it = std::env::args().skip(1);
    while let Some(arg) = it.next() {
        let mut value = || it.next().ok_or_else(|| format!("{arg}: no value"));
        let number = |v: String| v.parse::<u64>().map_err(|e| format!("{v}: {e}"));
        match arg.as_str() {
            "--name" => args.name = value()?,
            "--beats" => args.beats = Some(number(value()?)?),
            "--exit-after-ms" => {
                args.exit_after = Some(Duration::from_millis(number(value()?)?));
            }
            "--unless" => args.unless = Some(value()?),
            "--exit-if" => args.exit_if = Some(value()?),
            "--ignore-term" => args.ignore_term = true,
            "--mark-start" => args.mark_start = Some(value()?),
            "--linger-ms" => args.linger = Some(Duration::from_millis(number(value()?)?)),
            "--mark-death" => args.mark_death = Some(value()?),
            "--announce-ms" => args.announce_ms = Some(number(value()?)?),
            "--quiet" => args.quiet = true,
            "--supervisor" => args.supervisor = Some(value()?),
            "--heartbeat-ms" => args.heartbeat_ms = Some(number(value()?)?),
            other => return Err(format!("{other}: unknown")),
        }
    }
    Ok(args)
}

/// Appends the system clock's instant to `path`, nanoseconds since the epoch, one line.
fn mark(path: &str) -> std::io::Result<()> {
    let ns = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_err(std::io::Error::other)?
        .as_nanos();
    let mut f = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)?;
    writeln!(f, "{ns}")
}

fn main() -> ExitCode {
    let args = match parse() {
        Ok(a) => a,
        Err(e) => {
            eprintln!("test-child: {e}");
            return ExitCode::from(2);
        }
    };
    let mut args = args;
    if args
        .unless
        .as_ref()
        .is_some_and(|p| std::path::Path::new(p).exists())
    {
        args.exit_after = None;
    }
    if let Some(path) = &args.mark_start
        && mark(path).is_err()
    {
        return ExitCode::from(4);
    }
    // SIGTERM caught: ignored, or the linger before its death.
    let term = Arc::new(AtomicBool::new(false));
    if (args.ignore_term || args.linger.is_some())
        && signal_hook::flag::register(signal_hook::consts::SIGTERM, Arc::clone(&term)).is_err()
    {
        return ExitCode::from(4);
    }
    let started = Instant::now();
    let mut sender = None;
    let mut period = Duration::ZERO;
    match (&args.supervisor, args.heartbeat_ms, args.quiet) {
        (None, None, true) => {}
        (Some(path), Some(ms), false) => {
            period = Duration::from_millis(ms);
            let announced = args.announce_ms.unwrap_or(ms) * 1_000_000;
            match HeartbeatSender::new(path.as_ref(), &args.name, announced) {
                Ok(s) => sender = Some(s),
                Err(_) => return ExitCode::from(4),
            }
        }
        _ => {
            eprintln!(
                "test-child {}: the supervisor's arguments are not those of my mode",
                args.name
            );
            return ExitCode::from(3);
        }
    }
    let mut beats = 0u64;
    let mut next_beat = started;
    loop {
        let now = Instant::now();
        if args.exit_after.is_some_and(|limit| now - started >= limit)
            || args
                .exit_if
                .as_ref()
                .is_some_and(|p| std::path::Path::new(p).exists())
        {
            return ExitCode::from(1);
        }
        if let Some(linger) = args.linger
            && term.load(Ordering::Relaxed)
        {
            std::thread::sleep(linger);
            if let Some(path) = &args.mark_death
                && mark(path).is_err()
            {
                return ExitCode::from(4);
            }
            return ExitCode::SUCCESS;
        }
        if let Some(sender) = &mut sender
            && now >= next_beat
            && args.beats.is_none_or(|n| beats < n)
        {
            beats += 1;
            next_beat += period;
            sender.beat(u64::try_from((now - started).as_nanos()).unwrap_or(u64::MAX));
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}
