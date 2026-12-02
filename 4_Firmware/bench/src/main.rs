// SOURCE: cyclops — 4_Firmware/bench/src/main.rs
// AUTHOR: engineer
// DATE: 2026-10-15
// STATUS: active

//! `cyclops-bench`: the measurement image's program. See [`USAGE`]; the procedure is in
//! `4_Firmware/image/README.md`.

use std::fs;
use std::net::TcpListener;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Duration;

use cyclops_bench::http::{self, Site};
use cyclops_bench::manifest;
use cyclops_bench::measure::{self, Runner};
use cyclops_bench::report::{PassRecord, pass_line};
use cyclops_bench::run::{self, Config, Start};
use cyclops_bench::system::System;

const USAGE: &str = "\
usage:
  cyclops-bench serve [ADDRESS]          the page over http (default 0.0.0.0:80)
  cyclops-bench run [--again]            the measurement; a complete one is kept unless --again
  cyclops-bench verify --variants FILE --frames FILE --variant NAME [--wrapper 'CMD ARGS']
                                         one pass of a variant per frame, before the image:
                                         exit 1 if any is wrong
  cyclops-bench help

Places (defaults: the image's) for serve and run:
  --state DIR --runtime DIR --build-info FILE --ssh FILE --variants FILE --frames FILE
  --sys-root DIR --time FILE
The plan, for run: --settle S --min-rounds N --max-rounds N --budget S --estimate S --timeout S
";

const DEFAULT_ADDRESS: &str = "0.0.0.0:80";
const SSH_FILE: &str = "/etc/cyclops-bench/ssh.txt";

struct Options {
    positional: Vec<String>,
    again: bool,
    config: Config,
    ssh: PathBuf,
    variant: Option<String>,
    wrapper: Vec<String>,
}

fn parse(args: &[String]) -> Result<Options, String> {
    let mut options = Options {
        positional: Vec::new(),
        again: false,
        config: Config::card(),
        ssh: SSH_FILE.into(),
        variant: None,
        wrapper: Vec::new(),
    };
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        if !arg.starts_with("--") {
            options.positional.push(arg.clone());
            continue;
        }
        if arg == "--again" {
            options.again = true;
            continue;
        }
        let value = args
            .next()
            .ok_or_else(|| format!("{arg} needs a value"))?
            .clone();
        let seconds = |value: &str| {
            value
                .parse::<u64>()
                .map(Duration::from_secs)
                .map_err(|_| format!("{arg} {value}: not a number of seconds"))
        };
        let count = |value: &str| {
            value
                .parse::<usize>()
                .map_err(|_| format!("{arg} {value}: not a count"))
        };
        let c = &mut options.config;
        match arg.as_str() {
            "--state" => c.state = value.into(),
            "--runtime" => c.runtime = value.into(),
            "--build-info" => c.build_info = value.into(),
            "--ssh" => options.ssh = value.into(),
            "--variants" => c.variants = value.into(),
            "--frames" => c.frames = value.into(),
            "--sys-root" => c.system = System::new(value),
            "--time" => c.time = value.into(),
            "--settle" => c.settle = seconds(&value)?,
            "--min-rounds" => c.min_rounds = count(&value)?,
            "--max-rounds" => c.max_rounds = count(&value)?,
            "--budget" => c.budget = seconds(&value)?,
            "--estimate" => c.estimate_round = seconds(&value)?,
            "--timeout" => c.pass_timeout = seconds(&value)?,
            "--variant" => options.variant = Some(value),
            "--wrapper" => {
                options.wrapper = value.split_whitespace().map(str::to_owned).collect();
            }
            _ => return Err(format!("unknown option {arg}")),
        }
    }
    if options.config.min_rounds == 0 || options.config.max_rounds < options.config.min_rounds {
        return Err("rounds: 1 <= --min-rounds <= --max-rounds".into());
    }
    Ok(options)
}

fn serve(options: &Options) -> Result<(), String> {
    let address = match options.positional.as_slice() {
        [] => DEFAULT_ADDRESS,
        [address] => address.as_str(),
        _ => return Err("serve takes one address at most".into()),
    };
    let listener = TcpListener::bind(address)
        .map_err(|error| format!("cannot listen on {address}: {error}"))?;
    let config = &options.config;
    // When the page became reachable, for the results' header: the kernel's uptime now.
    if let Some(uptime) = config.system.uptime_s() {
        let written = fs::create_dir_all(&config.runtime)
            .and_then(|()| fs::write(config.runtime.join("http-ready"), format!("{uptime}\n")));
        if let Err(error) = written {
            eprintln!("cyclops-bench: cannot record when http was ready: {error}");
        }
    }
    eprintln!(
        "cyclops-bench: listening on {address} (commit {}, {}, {})",
        cyclops_bench::COMMIT,
        cyclops_bench::RUSTC,
        cyclops_bench::TARGET
    );
    http::serve(
        Site {
            state: config.state.clone(),
            build_info: config.build_info.clone(),
            ssh: options.ssh.clone(),
            system: config.system.clone(),
        },
        listener,
    )
}

fn measure(options: &Options) -> Result<(), String> {
    let config = &options.config;
    match run::start(config, options.again).map_err(|e| e.to_string())? {
        Start::Kept(n) => {
            eprintln!(
                "cyclops-bench: measurement {n} is complete and kept; `cyclops-bench run --again` measures again"
            );
            Ok(())
        }
        Start::New(n, dir) => {
            eprintln!("cyclops-bench: measurement {n}, in {}", dir.display());
            let m = run::measure(config, n, &dir).map_err(|e| e.to_string())?;
            eprintln!(
                "cyclops-bench: measurement {n} complete, {} rounds",
                m.rounds_done()
            );
            Ok(())
        }
    }
}

fn verify(options: &Options) -> Result<bool, String> {
    let name = options.variant.as_deref().ok_or("verify needs --variant")?;
    let variants = manifest::read_variants(&options.config.variants).map_err(|e| e.to_string())?;
    let frames = manifest::read_frames(&options.config.frames).map_err(|e| e.to_string())?;
    let variant = variants
        .iter()
        .find(|v| v.name == name)
        .ok_or_else(|| format!("no variant {name} in {}", options.config.variants.display()))?;
    let scratch = std::env::temp_dir();
    let runner = Runner {
        time: None,
        wrapper: options.wrapper.clone(),
        timeout: options.config.pass_timeout,
        scratch,
    };
    let mut right = true;
    for frame in &frames {
        let pass = measure::run_pass(&runner, &variant.binary, frame).map_err(|e| e.to_string())?;
        right &= pass.verdict.is_right();
        println!("cyclops-solve: {}", pass.line);
        println!(
            "{}",
            pass_line(&PassRecord {
                round: 0,
                variant: name.to_owned(),
                frame: frame.name.clone(),
                pass,
            })
        );
    }
    println!(
        "verify variant={name} wrapper=\"{}\" frames={} verdict={}",
        options.wrapper.join(" "),
        frames.len(),
        if right { "right" } else { "WRONG" }
    );
    Ok(right)
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some((command, rest)) = args.split_first() else {
        eprint!("{USAGE}");
        return ExitCode::from(2);
    };
    let options = match parse(rest) {
        Ok(options) => options,
        Err(error) => {
            eprintln!("cyclops-bench: {error}\n\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    let result = match command.as_str() {
        "serve" => serve(&options),
        "run" => measure(&options),
        "verify" => match verify(&options) {
            Ok(true) => Ok(()),
            Ok(false) => return ExitCode::FAILURE,
            Err(error) => Err(error),
        },
        "help" | "--help" | "-h" => {
            print!("{USAGE}");
            Ok(())
        }
        other => Err(format!("unknown command {other}\n\n{USAGE}")),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("cyclops-bench: {error}");
            ExitCode::FAILURE
        }
    }
}
