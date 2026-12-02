// SOURCE: cyclops — 4_Firmware/liaison/src/bin/cyclops-liaison.rs, the liaison process
// AUTHOR: engineer
// DATE: 2026-10-17 (the relay, --relay: 2026-10-17, #147; the rate offset's mark and lease: 2026-10-18, #163; --set-system-clock, --baud and --unix removed: 2026-10-21, #310)
// STATUS: active

//! `cyclops-liaison`: the only writer on the TeenAstro board's hand-controller line. See the
//! README of the crate.

use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Duration;

use cyclops_liaison::journal;
use cyclops_liaison::{Config, Endpoint, FdWire, Liaison, Paths, Realtime};

const USAGE: &str = "\
usage: cyclops-liaison (--serial PATH | --tcp HOST:PORT)
                       [--socket PATH] [--supervisor PATH] [--relay HOST:PORT]
                       [--time-origin PATH | --no-time-origin]
                       [--rate-offset-mark PATH | --no-rate-offset-mark]
                       [--silence-ms N] [--delay-ms N] [--delay-gxas-ms N] [--delay-max-ms N]
                       [--failures N] [--retry-ms N] [--poll-ms N] [--publish-ms N]
                       [--heartbeat-ms N] [--brake-ms N] [--stops N]
                       [--lease-ms N] [--freshness-ms N] [--commissioning-ms N]
                       [--max-clients N]

  --serial PATH        the board's hand-controller port, a serial device (the Pi: /dev/ttyAMA0),
                       set raw at 57600 bauds, 8N1
  --tcp HOST:PORT      or a TCP connection (the fake mount's bridge, cyclops-fake-mount-bridge)
  --socket PATH        the liaison's socket (/run/cyclops/liaison.sock)
  --supervisor PATH    the supervisor's datagram socket, for the heartbeat (none: no heartbeat)
  --relay HOST:PORT    where the relay of the hand controller listens (127.0.0.1:4031): a loopback
                       address, a port that is not 4030 nor 9999 (the apps'); port 0: one the
                       system chooses, said on stderr (`relay listening at …`)
  --time-origin PATH   where the origin of the time survives a restart of the liaison, under /run
                       (/run/cyclops/liaison-time-origin.json); --no-time-origin: nowhere.
                       The liaison never sets the system's clock: it publishes how far it is
  --rate-offset-mark PATH
                       the mark « en vol » of the rate offset, under /run
                       (/run/cyclops/liaison-rate-offset.json); --no-rate-offset-mark: none, the
                       signature of δ alone says the liaison's offset at an opening
  --lease-ms N         ‹bail décalage›, the lease of the rate offset (5000)
  --freshness-ms N     ‹fraîcheur›, the oldest reading a cancellation takes its owner from (150)
  --commissioning-ms N ‹relecture mise en service›, between two re-readings of the microsteps,
                       when the line is free (10000)
  --max-clients N      the ceiling of the socket's clients connected at once (16): one more is
                       answered a goodbye (over_limit) and closed
  the delays and periods: the parameters of 7_Docs/degradation-sync-teenastro.md § 3.2";

/// The relay's default listening point: local, next to the apps' 4030, which it is not.
const DEFAULT_RELAY: &str = "127.0.0.1:4031";

fn parse(args: &[String]) -> Result<(Config, Endpoint, Paths), String> {
    let mut cfg = Config::default();
    let mut endpoint = None;
    let mut paths = Paths {
        socket: PathBuf::from("/run/cyclops/liaison.sock"),
        supervisor: None,
        time_origin: Some(PathBuf::from("/run/cyclops/liaison-time-origin.json")),
        relay: Some(DEFAULT_RELAY.to_string()),
        rate_offset_mark: Some(PathBuf::from("/run/cyclops/liaison-rate-offset.json")),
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
        let ms = |v: String| {
            v.parse::<u64>()
                .map(Duration::from_millis)
                .map_err(|_| format!("{flag}: milliseconds expected, not {v:?}"))
        };
        match flag {
            "--serial" => endpoint = Some(Endpoint::Serial(PathBuf::from(value()?))),
            "--tcp" => endpoint = Some(Endpoint::Tcp(value()?)),
            "--socket" => paths.socket = PathBuf::from(value()?),
            "--supervisor" => paths.supervisor = Some(PathBuf::from(value()?)),
            "--relay" => {
                let v = value()?;
                cyclops_liaison::relay::check_address(&v)?;
                paths.relay = Some(v);
            }
            "--time-origin" => paths.time_origin = Some(PathBuf::from(value()?)),
            "--no-time-origin" => paths.time_origin = None,
            "--rate-offset-mark" => paths.rate_offset_mark = Some(PathBuf::from(value()?)),
            "--no-rate-offset-mark" => paths.rate_offset_mark = None,
            "--lease-ms" => cfg.lease = ms(value()?)?,
            "--freshness-ms" => cfg.freshness = ms(value()?)?,
            "--commissioning-ms" => cfg.commissioning = ms(value()?)?,
            "--silence-ms" => cfg.silence = ms(value()?)?,
            "--delay-ms" => cfg.delay = ms(value()?)?,
            "--delay-gxas-ms" => cfg.delay_gxas = ms(value()?)?,
            "--delay-max-ms" => cfg.delay_max = ms(value()?)?,
            "--retry-ms" => cfg.retry = ms(value()?)?,
            "--poll-ms" => cfg.poll = ms(value()?)?,
            "--publish-ms" => cfg.publish = ms(value()?)?,
            "--heartbeat-ms" => cfg.heartbeat = ms(value()?)?,
            "--brake-ms" => cfg.brake = ms(value()?)?,
            "--stops" => {
                let v = value()?;
                cfg.stops = v.parse().map_err(|_| format!("--stops: {v:?}"))?;
            }
            "--max-clients" => {
                let v = value()?;
                cfg.max_clients = match v.parse() {
                    Ok(n) if n > 0 => n,
                    _ => return Err(format!("--max-clients: a number above 0, not {v:?}")),
                };
            }
            "--failures" => {
                let v = value()?;
                cfg.failures = v.parse().map_err(|_| format!("--failures: {v:?}"))?;
            }
            "-h" | "--help" => return Err(String::new()),
            other => return Err(format!("unknown argument {other:?}")),
        }
        i += 1;
    }
    let endpoint = endpoint.ok_or("one of --serial, --tcp is needed")?;
    Ok((cfg, endpoint, paths))
}

/// Ends the process with `code`, its last journal lines given [`journal::EXIT_FLUSH`] at most:
/// a journal dead or held changes neither the status nor when it comes.
fn exit(code: ExitCode) -> ExitCode {
    let _ = journal::flush(journal::EXIT_FLUSH);
    code
}

fn main() -> ExitCode {
    // The journal first: every line below goes through it, and none can kill or hold the liaison
    // (its journal: liaison/src/journal.rs).
    journal::start("cyclops-liaison");
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (cfg, endpoint, paths) = match parse(&args) {
        Ok(parsed) => parsed,
        Err(e) => {
            if !e.is_empty() {
                journal::line(format!("cyclops-liaison: {e}"));
            }
            journal::line(USAGE);
            return exit(ExitCode::from(2));
        }
    };
    // A line absent at the start is not an end: the liaison opens it again at each opening.
    let wire = match FdWire::open(endpoint.clone()) {
        Ok(wire) => wire,
        Err(e) => {
            journal::line(format!(
                "cyclops-liaison: the line {endpoint:?}: {e}; opened again at each opening"
            ));
            FdWire::closed(endpoint)
        }
    };
    let mut liaison = match Liaison::new(cfg, wire, Realtime, &paths) {
        Ok(liaison) => liaison,
        Err(e) => {
            journal::line(format!(
                "cyclops-liaison: the socket {} or the relay {:?}: {e}",
                paths.socket.display(),
                paths.relay
            ));
            return exit(ExitCode::FAILURE);
        }
    };
    journal::line(format!(
        "cyclops-liaison: listening at {}, protocol {}",
        paths.socket.display(),
        cyclops_messages::PROTOCOL
    ));
    if let Some(relay) = liaison.relay_address() {
        journal::line(format!("cyclops-liaison: relay listening at {relay}"));
    }
    liaison.run()
}
