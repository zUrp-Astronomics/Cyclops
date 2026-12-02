// SOURCE: cyclops — 4_Firmware/collector/src/bin/cyclops-collector.rs, the collector process
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! `cyclops-collector`: records what the liaison publishes into session record files. See the
//! README of the crate.

use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Duration;

use cyclops_collector::journal;
use cyclops_collector::{Collector, Config};

const USAGE: &str = "\
usage: cyclops-collector --dir PATH [--socket PATH] [--sync-ms N] [--max-file-bytes N]
                         [--floor-bytes N] [--boot-id PATH] [--supervisor PATH] [--heartbeat-ms N]

  --dir PATH           where the files of the session are written: an existing directory
  --socket PATH        the liaison's socket (/run/cyclops/liaison.sock)
  --sync-ms N          how often the records are made durable (1000); a power cut loses at most
                       what was appended since the last sync
  --max-file-bytes N   a new file before a record would take the current one past N bytes
                       (67108864, 64 MiB)
  --floor-bytes N      no write takes the free space of the directory's filesystem below N
                       bytes (67108864, 64 MiB): the collector records its stop and exits 3
  --boot-id PATH       the kernel's identity of this boot, written first in each file
                       (/proc/sys/kernel/random/boot_id)
  --supervisor PATH    the supervisor's datagram socket, for the heartbeat (none: no heartbeat)
  --heartbeat-ms N     the heartbeat's period (1000)";

fn parse(args: &[String]) -> Result<Config, String> {
    let mut dir = None;
    let mut cfg = Config {
        socket: PathBuf::from("/run/cyclops/liaison.sock"),
        dir: PathBuf::new(),
        sync: Duration::from_secs(1),
        max_file_bytes: 64 << 20,
        boot_id: PathBuf::from("/proc/sys/kernel/random/boot_id"),
        floor_bytes: 64 << 20,
        supervisor: None,
        heartbeat: Duration::from_secs(1),
    };
    let mut i = 0;
    while i < args.len() {
        let flag = args[i].as_str();
        let mut value = || {
            i += 1;
            args.get(i)
                .cloned()
                .ok_or_else(|| format!("{flag} needs a value"))
        };
        let number = |v: String| {
            v.parse::<u64>()
                .map_err(|_| format!("{flag}: a whole number expected, not {v:?}"))
        };
        match flag {
            "--dir" => dir = Some(PathBuf::from(value()?)),
            "--socket" => cfg.socket = PathBuf::from(value()?),
            "--sync-ms" => cfg.sync = Duration::from_millis(number(value()?)?),
            "--max-file-bytes" => cfg.max_file_bytes = number(value()?)?,
            "--floor-bytes" => cfg.floor_bytes = number(value()?)?,
            "--boot-id" => cfg.boot_id = PathBuf::from(value()?),
            "--supervisor" => cfg.supervisor = Some(PathBuf::from(value()?)),
            "--heartbeat-ms" => {
                let ms = number(value()?)?;
                if ms == 0 {
                    return Err("--heartbeat-ms: a period of 0 ms".into());
                }
                cfg.heartbeat = Duration::from_millis(ms);
            }
            "-h" | "--help" => return Err(String::new()),
            other => return Err(format!("unknown argument {other:?}")),
        }
        i += 1;
    }
    cfg.dir = dir.ok_or("--dir is needed")?;
    Ok(cfg)
}

/// Ends the process with `code`, its last journal lines given [`journal::EXIT_FLUSH`] at most:
/// a journal dead or held changes neither the status nor when it comes.
fn exit(code: ExitCode) -> ExitCode {
    let _ = journal::flush(journal::EXIT_FLUSH);
    code
}

fn main() -> ExitCode {
    // The journal first: every line below goes through it, and none can kill or hold the
    // collector (its journal: liaison/src/journal.rs).
    journal::start("cyclops-collector");
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cfg = match parse(&args) {
        Ok(cfg) => cfg,
        Err(e) => {
            if !e.is_empty() {
                journal::line(format!("cyclops-collector: {e}"));
            }
            journal::line(USAGE);
            return exit(ExitCode::from(2));
        }
    };
    let fatal = match Collector::new(cfg) {
        Ok(collector) => collector.run(),
        Err(fatal) => fatal,
    };
    journal::line(format!("cyclops-collector: {fatal}"));
    if fatal.at_floor {
        exit(ExitCode::from(3))
    } else {
        exit(ExitCode::FAILURE)
    }
}
