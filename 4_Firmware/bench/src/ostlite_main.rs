//! `cyclops-ostlite-bench`: the OST-lite measurement image's program (#499). See [`USAGE`]; the
//! module is [`cyclops_bench::ostlite`], the procedure on the card `4_Firmware/image/README.md`,
//! "The OST-lite measurement image".

use std::fs;
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::thread;
use std::time::Duration;

use cyclops_bench::ostlite::report;
use cyclops_bench::ostlite::site::{self, Places, Start};
use cyclops_bench::ostlite::solver;
use cyclops_bench::ostlite::states::{self, Config, SourceChoice};
use cyclops_bench::run::write_atomic;

const USAGE: &str = "\
usage:
  cyclops-ostlite-bench serve [PAGE-ADDRESS [FRONT-ADDRESS]]
        the page and the JSON (default 0.0.0.0:80), OST's web front (default 0.0.0.0:8080)
  cyclops-ostlite-bench run [--again] [--settle S] [options]
        the states, the results kept on the card; a complete run is kept unless --again
  cyclops-ostlite-bench play --dir DIR [options]
        the states into DIR, the report on stdout: exit 1 if OST did not answer
  cyclops-ostlite-bench solver --dir DIR [options]
        apart from the states, into DIR: OST launches ostsolverhost (focus's loop measuring by
        stars) and takes its answer, the reader sees it, OST's stop ends it; one line on stdout,
        exit 1 if not
  cyclops-ostlite-bench help

Options (defaults: the image's):
  --source auto|camera|synthetic   the frames of the state (d) (default auto: the sensor if it answers)
  --state-settle S  --window S  --reference S   the wait before each window, its length, the reference
  --ready-timeout S                 how long ostserver has to answer
  --no-drop-caches                  leave the page cache alone
  --ostserver 'CMD' --solve 'CMD' --capture 'CMD'|none   commands, a wrapper first if any (split on spaces)
  --frames FILE --ost-db FILE --ost-lib DIR --configuration NAME --modules A,B --port N --proc-root DIR
  --ost-env KEY=VALUE               added to ostserver's environment (several allowed)
  --state DIR --build-info FILE --ssh FILE --www DIR
";

struct Options {
    positional: Vec<String>,
    again: bool,
    settle: Duration,
    config: Config,
    places: Places,
    dir: Option<PathBuf>,
}

fn words(value: &str) -> Vec<String> {
    value.split_whitespace().map(str::to_owned).collect()
}

fn parse(args: &[String]) -> Result<Options, String> {
    let mut o = Options {
        positional: Vec::new(),
        again: false,
        settle: Duration::ZERO,
        config: Config::card(),
        places: Places::card(),
        dir: None,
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
        let c = &mut o.config;
        match arg.as_str() {
            "--settle" => o.settle = seconds(&value)?,
            "--state-settle" => c.settle = seconds(&value)?,
            "--window" => c.window = seconds(&value)?,
            "--reference" => c.reference = seconds(&value)?,
            "--ready-timeout" => c.ready_timeout = seconds(&value)?,
            "--source" => {
                c.source = match value.as_str() {
                    "auto" => SourceChoice::Auto,
                    "camera" => SourceChoice::Camera,
                    "synthetic" => SourceChoice::Synthetic,
                    _ => return Err(format!("{arg}: auto, camera or synthetic, not {value}")),
                }
            }
            "--ostserver" => c.ostserver = words(&value),
            "--solve" => c.solve = words(&value),
            "--capture" => {
                c.capture = if value == "none" {
                    Vec::new()
                } else {
                    words(&value)
                }
            }
            "--frames" => c.frames = value.into(),
            "--ost-db" => c.ost_db = value.into(),
            "--ost-lib" => c.ost_lib = value.into(),
            "--configuration" => c.configuration = value,
            "--modules" => c.modules = value.split(',').map(str::to_owned).collect(),
            "--port" => c.port = value.parse().map_err(|_| format!("{arg}: not a port"))?,
            "--proc-root" => c.proc_root = value.into(),
            "--ost-env" => {
                let (key, val) = value
                    .split_once('=')
                    .ok_or_else(|| format!("{arg}: KEY=VALUE, not {value}"))?;
                c.ost_env.push((key.to_owned(), val.to_owned()));
            }
            "--dir" => o.dir = Some(value.into()),
            "--state" => o.places.state = value.into(),
            "--build-info" => o.places.build_info = value.into(),
            "--ssh" => o.places.ssh = value.into(),
            "--www" => o.places.www = value.into(),
            _ => return Err(format!("unknown option {arg}")),
        }
    }
    Ok(o)
}

/// Says `line` on stderr and appends it to `progress`.
fn say_into(progress: &Path, line: &str) {
    eprintln!("ostlite-bench: {line}");
    let _ = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(progress)
        .and_then(|mut f| std::io::Write::write_all(&mut f, format!("{line}\n").as_bytes()));
}

/// The states in `dir`: progress lines, `report.txt`, `results.json`, the summary on stdout.
fn play(config: &Config, dir: &Path, build: &str) -> Result<String, String> {
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let progress = dir.join("progress.txt");
    let say = |line: &str| say_into(&progress, line);
    let report = states::measure(config, dir, &say)?;
    let text = report::text(&report);
    write_atomic(dir, "report.txt", &text, true).map_err(|e| e.to_string())?;
    write_atomic(dir, "results.json", &report::json(&report, build), true)
        .map_err(|e| e.to_string())?;
    Ok(text)
}

fn serve(options: &Options) -> ExitCode {
    let page = options
        .positional
        .get(1)
        .map_or("0.0.0.0:80", String::as_str)
        .to_owned();
    let front = options
        .positional
        .get(2)
        .map_or("0.0.0.0:8080", String::as_str)
        .to_owned();
    let (page_listener, front_listener) =
        match (TcpListener::bind(&page), TcpListener::bind(&front)) {
            (Ok(a), Ok(b)) => (a, b),
            (a, b) => {
                eprintln!(
                    "cannot listen on {page} or {front}: {:?} {:?}",
                    a.err(),
                    b.err()
                );
                return ExitCode::FAILURE;
            }
        };
    let front_places = options.places.clone();
    thread::spawn(move || site::serve_front(front_places, front_listener));
    site::serve_page(options.places.clone(), page_listener)
}

fn run_states(options: &Options) -> ExitCode {
    thread::sleep(options.settle);
    let build = fs::read_to_string(&options.places.build_info).unwrap_or_default();
    let (n, dir) = match site::start(&options.places, options.again) {
        Ok(Start::New(n, dir)) => (n, dir),
        Ok(Start::Kept(n)) => {
            eprintln!("run {n} is complete; kept (--again to measure again)");
            return ExitCode::SUCCESS;
        }
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::FAILURE;
        }
    };
    let result = play(&options.config, &dir, &build);
    let (text, code) = match &result {
        Ok(_) => ("complete\n".to_owned(), ExitCode::SUCCESS),
        Err(why) => {
            eprintln!("run {n} failed: {why}");
            (format!("failed: {why}\n"), ExitCode::FAILURE)
        }
    };
    if let Err(e) = write_atomic(&dir, "status", &text, true) {
        eprintln!("{e}");
    }
    code
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let options = match parse(&args) {
        Ok(options) => options,
        Err(why) => {
            eprintln!("{why}\n\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    match options.positional.first().map(String::as_str) {
        Some("serve") => serve(&options),
        Some("run") => run_states(&options),
        Some("solver") => {
            let Some(dir) = &options.dir else {
                eprintln!("solver needs --dir DIR\n\n{USAGE}");
                return ExitCode::from(2);
            };
            let progress = dir.join("progress.txt");
            let outcome = fs::create_dir_all(dir)
                .map_err(|e| e.to_string())
                .and_then(|()| {
                    solver::check(&options.config, dir, &|line| say_into(&progress, line))
                });
            match outcome {
                Ok(check) => {
                    println!("{}", check.line());
                    ExitCode::SUCCESS
                }
                Err(why) => {
                    eprintln!("solver failed: {why}");
                    ExitCode::FAILURE
                }
            }
        }
        Some("play") => {
            let Some(dir) = &options.dir else {
                eprintln!("play needs --dir DIR\n\n{USAGE}");
                return ExitCode::from(2);
            };
            match play(&options.config, dir, "") {
                Ok(text) => {
                    print!("{text}");
                    ExitCode::SUCCESS
                }
                Err(why) => {
                    eprintln!("play failed: {why}");
                    ExitCode::FAILURE
                }
            }
        }
        _ => {
            print!("{USAGE}");
            ExitCode::SUCCESS
        }
    }
}
