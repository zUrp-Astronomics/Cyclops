// SOURCE: cyclops — 4_Firmware/supervisor/src/bin/cyclops-supervisor.rs, the supervisor process
// AUTHOR: engineer
// DATE: 2026-10-21
// STATUS: active

//! `cyclops-supervisor CONFIG`: supervises the processes of its configuration, and feeds the
//! hardware watchdog it names, until SIGTERM (or SIGINT, at a console), then stops them all,
//! disarms the watchdog and exits 0. See the README of the crate.
//!
//! Its diagnostics go to standard error by [`say`], which never panics: in the image standard error
//! is a FIFO read by `logger`, and a write to it once `logger` is dead fails — the status stays
//! the contract's (2 or 1), not a panic's 101.

use std::io::Write;
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use cyclops_supervisor::{Config, Supervisor};
use signal_hook::consts::{SIGINT, SIGTERM};

const USAGE: &str = "usage: cyclops-supervisor CONFIG

  CONFIG  the configuration, a JSON file (4_Firmware/supervisor/README.md, « The configuration »)";

/// One line to standard error. A write that fails is not reported: there is nowhere else to say
/// it, and the exit status says what the line would have.
fn say(text: &str) {
    let _ = writeln!(std::io::stderr(), "{text}");
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [path] = args.as_slice() else {
        say(USAGE);
        return ExitCode::from(2);
    };
    let cfg = match Config::read(path.as_ref()) {
        Ok(cfg) => cfg,
        Err(e) => {
            say(&format!("cyclops-supervisor: configuration refused: {e}"));
            return ExitCode::from(2);
        }
    };
    // Registered before any process is started: a SIGTERM from then on stops them all.
    let stop = Arc::new(AtomicBool::new(false));
    for signal in [SIGTERM, SIGINT] {
        if let Err(e) = signal_hook::flag::register(signal, Arc::clone(&stop)) {
            say(&format!(
                "cyclops-supervisor: cannot catch signal {signal}: {e}"
            ));
            return ExitCode::FAILURE;
        }
    }
    // Its socket that cannot be bound, its watchdog that cannot be armed (journaled too): no
    // process is started.
    let supervisor = match Supervisor::new(cfg) {
        Ok(s) => s,
        Err(e) => {
            say(&format!("cyclops-supervisor: {e}"));
            return ExitCode::FAILURE;
        }
    };
    // A watchdog that could not be disarmed, or a process that survived the stop (the watchdog
    // then left armed): the board restarts, said by the status too.
    if supervisor.run(&stop) {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
