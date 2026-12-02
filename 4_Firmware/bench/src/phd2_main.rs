// SOURCE: cyclops — 4_Firmware/bench/src/phd2_main.rs
// AUTHOR: engineer
// DATE: 2026-10-18 (#195)
// STATUS: active

//! `cyclops-phd2-bench`: the PHD2 measurement image's program (#195). See [`USAGE`]; the module is
//! [`cyclops_bench::phd2`], the procedure on the card `4_Firmware/image/README.md`, "The PHD2
//! measurement image".

use std::net::TcpListener;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Duration;

use cyclops_bench::phd2::scenario::{self, Kind, Outcome};
use cyclops_bench::phd2::site::{self, Places, Start};
use cyclops_bench::system::System;

const USAGE: &str = "\
usage:
  cyclops-phd2-bench serve [ADDRESS]      the page over http (default 0.0.0.0:80)
  cyclops-phd2-bench run [--again]        the scenarios, each from a cold start of PHD2, the results
                                          kept on the card; a complete run is kept unless --again
  cyclops-phd2-bench play --dir DIR --scenario NAME
                                          one scenario into DIR, its summary on stdout: exit 1 if
                                          it failed (the image build plays it under qemu)
  cyclops-phd2-bench help

Scenarios: loop (a loop of exposures), guide (a calibration, then guiding on the simulated mount),
guide-solve (guide, with cyclops-solve beside PHD2, one synthetic frame a second).

Options (defaults: the image's):
  --scenarios a,b,c          for run: which, in that order (default loop,guide,guide-solve)
  --settle S                 for run: seconds to wait before the first scenario (default 0)
  --calm S --loop S --guide S --exposure-ms MS
  --ready-timeout S --calibration-timeout S --connect-timeout S
  --no-drop-caches           do not drop the page cache before a scenario
  --governor NAME|keep       the cpufreq governor during the run (default performance)
  --xvfb 'CMD' --phd2 'CMD' --solve 'CMD'   commands, a wrapper first if any (split on spaces)
  --vcgencmd 'CMD'|none      the throttling bits' command (default /usr/bin/vcgencmd get_throttled)
  --display N --instance N --profile FILE --frames FILE --x11-dir DIR --lang LANG
  --state DIR --build-info FILE --ssh FILE --sys-root DIR --proc-root DIR
";

const DEFAULT_ADDRESS: &str = "0.0.0.0:80";

struct Options {
    positional: Vec<String>,
    again: bool,
    config: scenario::Config,
    places: Places,
    kinds: Vec<Kind>,
    governor: Option<String>,
    dir: Option<PathBuf>,
    scenario: Option<Kind>,
    settle: Duration,
}

fn words(value: &str) -> Vec<String> {
    value.split_whitespace().map(str::to_owned).collect()
}

fn parse(args: &[String]) -> Result<Options, String> {
    let mut o = Options {
        positional: Vec::new(),
        again: false,
        config: scenario::Config::card(),
        places: Places::card(),
        kinds: Kind::ALL.to_vec(),
        governor: Some("performance".into()),
        dir: None,
        scenario: None,
        settle: Duration::ZERO,
    };
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        if !arg.starts_with("--") {
            o.positional.push(arg.clone());
            continue;
        }
        match arg.as_str() {
            "--again" => {
                o.again = true;
                continue;
            }
            "--no-drop-caches" => {
                o.config.drop_caches = false;
                continue;
            }
            _ => {}
        }
        let value = args
            .next()
            .ok_or_else(|| format!("{arg} needs a value"))?
            .clone();
        let seconds = |v: &str| {
            v.parse::<u64>()
                .map(Duration::from_secs)
                .map_err(|_| format!("{arg} {v}: not a number of seconds"))
        };
        let number = |v: &str| {
            v.parse::<u32>()
                .map_err(|_| format!("{arg} {v}: not a number"))
        };
        let kind = |v: &str| {
            Kind::parse(v)
                .ok_or_else(|| format!("{arg}: no scenario '{v}' (loop, guide, guide-solve)"))
        };
        let c = &mut o.config;
        match arg.as_str() {
            "--scenarios" => o.kinds = value.split(',').map(kind).collect::<Result<_, _>>()?,
            "--scenario" => o.scenario = Some(kind(&value)?),
            "--dir" => o.dir = Some(value.into()),
            "--settle" => o.settle = seconds(&value)?,
            "--calm" => c.calm = seconds(&value)?,
            "--loop" => c.loop_time = seconds(&value)?,
            "--guide" => c.guide_time = seconds(&value)?,
            "--exposure-ms" => c.exposure_ms = number(&value)?,
            "--ready-timeout" => c.ready_timeout = seconds(&value)?,
            "--calibration-timeout" => c.calibration_timeout = seconds(&value)?,
            "--connect-timeout" => c.connect_timeout = seconds(&value)?,
            "--governor" => o.governor = (value != "keep").then_some(value),
            "--xvfb" => c.xvfb = words(&value),
            "--phd2" => c.phd2 = words(&value),
            "--solve" => c.solve = words(&value),
            "--vcgencmd" => {
                c.vcgencmd = if value == "none" {
                    Vec::new()
                } else {
                    words(&value)
                }
            }
            "--display" => c.display = number(&value)?,
            "--instance" => c.instance = number(&value)?.max(1),
            "--profile" => c.profile = value.into(),
            "--frames" => c.frames = value.into(),
            "--x11-dir" => c.x11_dir = value.into(),
            "--lang" => c.lang = value,
            "--state" => o.places.state = value.into(),
            "--build-info" => o.places.build_info = value.into(),
            "--ssh" => o.places.ssh = value.into(),
            "--sys-root" => {
                c.system = System::new(&value);
                o.places.system = System::new(&value);
            }
            "--proc-root" => c.proc_root = value.into(),
            _ => return Err(format!("unknown option {arg}")),
        }
    }
    if o.kinds.is_empty() {
        return Err("--scenarios names none".into());
    }
    if o.config.xvfb.is_empty() || o.config.phd2.is_empty() || o.config.solve.is_empty() {
        return Err("--xvfb, --phd2 and --solve need a command".into());
    }
    Ok(o)
}

fn serve(o: &Options) -> Result<(), String> {
    let address = match o.positional.as_slice() {
        [] => DEFAULT_ADDRESS,
        [a] => a.as_str(),
        _ => return Err("serve takes one address at most".into()),
    };
    let listener =
        TcpListener::bind(address).map_err(|e| format!("cannot listen on {address}: {e}"))?;
    eprintln!(
        "cyclops-phd2-bench: listening on {address} (commit {}, {}, {})",
        cyclops_bench::COMMIT,
        cyclops_bench::RUSTC,
        cyclops_bench::TARGET
    );
    site::serve(o.places.clone(), listener)
}

fn run(o: &Options) -> Result<(), String> {
    match site::start(&o.places, o.again).map_err(|e| e.to_string())? {
        Start::Kept(n) => {
            eprintln!(
                "cyclops-phd2-bench: run {n} is complete and kept; `cyclops-phd2-bench run --again` runs again"
            );
            Ok(())
        }
        Start::New(n, dir) => {
            eprintln!("cyclops-phd2-bench: run {n}, in {}", dir.display());
            std::thread::sleep(o.settle);
            let outcomes =
                site::measure(&o.config, &o.places, &o.kinds, &dir, o.governor.as_deref())
                    .map_err(|e| {
                        let _ = cyclops_bench::run::write_atomic(
                            &dir,
                            "status",
                            &format!("failed: {e}\n"),
                            true,
                        );
                        e.to_string()
                    })?;
            for (kind, outcome) in o.kinds.iter().zip(&outcomes) {
                eprintln!(
                    "cyclops-phd2-bench: run {n}, {}: {}",
                    kind.name(),
                    outcome.text()
                );
            }
            Ok(())
        }
    }
}

fn play(o: &Options) -> Result<bool, String> {
    let dir = o.dir.as_ref().ok_or("play needs --dir")?;
    let kind = o.scenario.ok_or("play needs --scenario")?;
    let (outcome, summary) = scenario::play(&o.config, kind, dir).map_err(|e| e.to_string())?;
    print!("{summary}");
    Ok(outcome == Outcome::Ok)
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some((command, rest)) = args.split_first() else {
        eprint!("{USAGE}");
        return ExitCode::from(2);
    };
    let options = match parse(rest) {
        Ok(o) => o,
        Err(e) => {
            eprintln!("cyclops-phd2-bench: {e}\n\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    let result = match command.as_str() {
        "serve" => serve(&options),
        "run" => run(&options),
        "play" => match play(&options) {
            Ok(true) => Ok(()),
            Ok(false) => return ExitCode::FAILURE,
            Err(e) => Err(e),
        },
        "help" | "--help" | "-h" => {
            print!("{USAGE}");
            Ok(())
        }
        other => Err(format!("unknown command {other}\n\n{USAGE}")),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("cyclops-phd2-bench: {e}");
            ExitCode::FAILURE
        }
    }
}
