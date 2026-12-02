// SOURCE: cyclops — 4_Firmware/bench/src/phd2/site.rs
// AUTHOR: engineer
// DATE: 2026-10-18 (#195)
// STATUS: active

//! The runs on the card, and the http page that serves them.
//!
//! **On the card**, under [`Places::state`] (`/var/lib/cyclops-phd2`), as the measurement image
//! keeps its own ([`crate::run`]): one directory per run, `runs/<n>/`, with `status` (`running
//! pid=… boot=…`, `complete`, `interrupted`, `failed: …`), `plan.txt` (the build's record and the
//! plan), `progress.txt`, `summary.txt` (every scenario's summary, appended as each ends) and one
//! directory per scenario ([`super::scenario`]). A run that finds the last one `running` while
//! its process is gone (the board was switched off) marks it `interrupted` and keeps it; a complete
//! run is kept, and nothing runs again unless asked (`run --again`). Nothing is deleted.
//!
//! **The page**, plain text, `GET` and `HEAD`:
//!
//! | Path | Page |
//! |---|---|
//! | `/` | the last run: its plan, its progress while it runs, its summaries |
//! | `/runs` | the runs kept on the card |
//! | `/runs/<n>` | run `n` |
//! | `/runs/<n>/<file>` | `plan.txt`, `summary.txt`, `progress.txt` of run `n` |
//! | `/runs/<n>/<scenario>/<file>` | `samples.txt`, `events.txt`, `solve.txt`, `summary.txt`, `facts.txt`, `phd2.log`, `xvfb.log`, `solve.err` |
//!
//! The files are what a script reads back: `curl http://cyclops-phd2.local/runs/1/guide/samples.txt`.

use std::fmt::Write as _;
use std::fs;
use std::io::{self, Write as _};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use super::scenario::{self, Kind, Outcome};
use crate::http::{MAX_REQUEST_HEAD, READ_TIMEOUT, read_head};
use crate::run::{self, Status, write_atomic};
use crate::system::System;

/// The files of a run the page serves.
pub const RUN_FILES: [&str; 3] = ["plan.txt", "summary.txt", "progress.txt"];
/// The files of a scenario the page serves.
pub const SCENARIO_FILES: [&str; 8] = [
    "samples.txt",
    "events.txt",
    "solve.txt",
    "summary.txt",
    "facts.txt",
    "phd2.log",
    "xvfb.log",
    "solve.err",
];
/// Seconds after which a browser reloads a page of a run that runs.
pub const REFRESH_S: u32 = 30;

/// Where the program keeps and reads things.
#[derive(Debug, Clone)]
pub struct Places {
    pub state: PathBuf,
    pub build_info: PathBuf,
    pub ssh: PathBuf,
    pub system: System,
}

impl Places {
    pub fn card() -> Places {
        Places {
            state: "/var/lib/cyclops-phd2".into(),
            build_info: "/etc/cyclops-phd2/build.txt".into(),
            ssh: "/etc/cyclops-phd2/ssh.txt".into(),
            system: System::new("/"),
        }
    }
}

/// Whether a run said `running` is still running: written during this very boot, by a process
/// that is still a `cyclops-phd2-bench run`.
pub fn live(system: &System, status: &Status) -> bool {
    let Status::Running { pid, boot } = status else {
        return false;
    };
    if system.boot_id().as_deref() != Some(boot.as_str()) {
        return false;
    }
    let Some(cmdline) = system.cmdline(*pid) else {
        return false;
    };
    cmdline
        .first()
        .is_some_and(|argv0| argv0.ends_with("cyclops-phd2-bench"))
        && cmdline.get(1).map(String::as_str) == Some("run")
}

/// What [`start`] decided.
#[derive(Debug, PartialEq, Eq)]
pub enum Start {
    New(usize, PathBuf),
    Kept(usize),
}

/// Decides whether to run, and prepares the run's directory.
pub fn start(places: &Places, again: bool) -> io::Result<Start> {
    let runs = run::runs(&places.state);
    if let Some((n, dir)) = runs.last() {
        let status = run::status(dir);
        match status {
            Status::Running { pid, .. }
                if pid != std::process::id() && live(&places.system, &status) =>
            {
                return Err(io::Error::other(format!(
                    "run {n} is running (pid {pid}); wait for it, or stop it first"
                )));
            }
            Status::Running { .. } => write_atomic(dir, "status", "interrupted\n", true)?,
            Status::Complete if !again => return Ok(Start::Kept(*n)),
            _ => {}
        }
    }
    let n = runs.last().map_or(1, |(n, _)| n + 1);
    let dir = places.state.join("runs").join(n.to_string());
    fs::create_dir_all(&dir)?;
    let status = Status::Running {
        pid: std::process::id(),
        boot: places.system.boot_id().unwrap_or_else(|| "unknown".into()),
    };
    write_atomic(&dir, "status", &format!("{}\n", status.text()), true)?;
    Ok(Start::New(n, dir))
}

/// The plan of a run, as `plan.txt` says it.
pub fn plan(config: &scenario::Config, kinds: &[Kind], governor: &str) -> String {
    let mut out = String::new();
    let _ = writeln!(
        out,
        "plan scenarios={} calm_s={} loop_s={} guide_s={} exposure_ms={} ready_timeout_s={} calibration_timeout_s={} drop_caches={} governor={governor}",
        kinds.iter().map(|k| k.name()).collect::<Vec<_>>().join(","),
        config.calm.as_secs(),
        config.loop_time.as_secs(),
        config.guide_time.as_secs(),
        config.exposure_ms,
        config.ready_timeout.as_secs(),
        config.calibration_timeout.as_secs(),
        if config.drop_caches { "yes" } else { "no" },
    );
    let _ = writeln!(
        out,
        "commands xvfb=\"{}\" phd2=\"{}\" solve=\"{}\" frames={} profile={} display=:{} port={}",
        config.xvfb.join(" "),
        config.phd2.join(" "),
        config.solve.join(" "),
        config.frames.display(),
        config.profile.display(),
        config.display,
        config.port(),
    );
    out
}

/// Plays `kinds` in the run's directory `dir` (numbered `n`), keeping everything there.
pub fn measure(
    config: &scenario::Config,
    places: &Places,
    kinds: &[Kind],
    dir: &Path,
    governor: Option<&str>,
) -> io::Result<Vec<Outcome>> {
    let system = &places.system;
    let previous = system.governor();
    let governor_line = match governor {
        Some(g) if system.governors().iter().any(|o| o == g) => match system.set_governor(g) {
            Ok(_) => format!(
                "{g} (was {})",
                previous.clone().unwrap_or_else(|| "unknown".into())
            ),
            Err(e) => format!("unchanged: {e}"),
        },
        Some(g) => format!("unchanged: {g} not offered"),
        None => "unchanged".into(),
    };
    let mut head =
        fs::read_to_string(&places.build_info).unwrap_or_else(|_| "build: unknown\n".into());
    if !head.ends_with('\n') {
        head.push('\n');
    }
    head.push_str(&format!(
        "program: cyclops-phd2-bench (commit {}, {}, {})\n",
        crate::COMMIT,
        crate::RUSTC,
        crate::TARGET
    ));
    for (key, value) in [
        ("kernel", system.kernel()),
        ("cpu", system.cpu()),
        ("memory", system.memory()),
    ] {
        head.push_str(&format!(
            "{key}: {}\n",
            value.unwrap_or_else(|| "unknown".into())
        ));
    }
    head.push_str(&plan(config, kinds, &governor_line.replace(' ', "_")));
    write_atomic(dir, "plan.txt", &head, true)?;
    let _ = fs::remove_file(dir.join("summary.txt"));
    let mut outcomes = Vec::new();
    for (i, kind) in kinds.iter().enumerate() {
        write_atomic(
            dir,
            "progress.txt",
            &format!(
                "scenario {}/{}: {} (from a cold start of PHD2), playing\n",
                i + 1,
                kinds.len(),
                kind.name()
            ),
            false,
        )?;
        let (outcome, text) = scenario::play(config, *kind, &scenario::dir(dir, *kind))?;
        let mut file = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(dir.join("summary.txt"))?;
        file.write_all(text.as_bytes())?;
        file.write_all(b"\n")?;
        file.sync_all()?;
        outcomes.push(outcome);
    }
    if let (Some(_), Some(previous)) = (governor, previous) {
        let _ = system.set_governor(&previous);
    }
    let failed: Vec<String> = kinds
        .iter()
        .zip(&outcomes)
        .filter(|(_, o)| matches!(o, Outcome::Failed(_)))
        .map(|(k, o)| format!("{}: {}", k.name(), o.text()))
        .collect();
    write_atomic(
        dir,
        "progress.txt",
        &format!(
            "done: {} scenarios, {} failed{}\n",
            kinds.len(),
            failed.len(),
            if failed.is_empty() {
                String::new()
            } else {
                format!(" ({})", failed.join("; "))
            }
        ),
        true,
    )?;
    write_atomic(dir, "status", "complete\n", true)?;
    Ok(outcomes)
}

/// A page: status, body, whether the browser reloads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Page {
    pub code: u16,
    pub body: String,
    pub refresh: bool,
}

fn banner(places: &Places) -> String {
    let mut out = format!(
        "cyclops-phd2-bench (commit {}, {}, {}) — PHD2 on the Pi Zero 2 W, alone and beside cyclops-solve\n",
        crate::COMMIT,
        crate::RUSTC,
        crate::TARGET
    );
    out.push_str(&fs::read_to_string(&places.ssh).unwrap_or_else(|_| "ssh: unknown\n".into()));
    if !out.ends_with('\n') {
        out.push('\n');
    }
    out.push('\n');
    out
}

fn run_page(places: &Places, n: usize, dir: &Path) -> Page {
    let status = run::status(dir);
    let running = live(&places.system, &status);
    let mut body = banner(places);
    let state = match &status {
        Status::Running { .. } if !running => "STOPPED: its process is gone (killed, or the board rebooted); the next run keeps it as interrupted".to_owned(),
        other => other.text(),
    };
    let _ = writeln!(body, "run {n}: {state}");
    for file in ["progress.txt", "plan.txt", "summary.txt"] {
        if let Ok(text) = fs::read_to_string(dir.join(file)) {
            let _ = writeln!(body, "\n== {file}\n{text}");
        }
    }
    if running {
        // The last sample of the scenario that plays.
        for kind in Kind::ALL {
            let samples = scenario::dir(dir, kind).join("samples.txt");
            let summarized = scenario::dir(dir, kind).join("summary.txt").exists();
            if let (false, Ok(text)) = (summarized, fs::read_to_string(&samples))
                && let Some(last) = text.lines().last()
            {
                let _ = writeln!(body, "== {}: the last sample\n{last}", kind.name());
            }
        }
    }
    let _ = writeln!(
        body,
        "\nfiles: /runs/{n}/<plan.txt|summary.txt|progress.txt>, /runs/{n}/<scenario>/<{}>",
        SCENARIO_FILES.join("|")
    );
    Page {
        code: 200,
        body,
        refresh: running,
    }
}

fn file_page(path: &Path) -> Page {
    match fs::read_to_string(path) {
        Ok(body) => Page {
            code: 200,
            body,
            refresh: false,
        },
        Err(_) => Page {
            code: 404,
            body: format!("{}: not on this card\n", path.display()),
            refresh: false,
        },
    }
}

fn not_found(path: &str) -> Page {
    Page {
        code: 404,
        body: format!("{path}: no such page; see / and /runs\n"),
        refresh: false,
    }
}

/// The page at `path`.
pub fn page(places: &Places, path: &str) -> Page {
    let path = path.split(['?', '#']).next().unwrap_or("/");
    let runs = run::runs(&places.state);
    if path == "/" {
        return match runs.last() {
            Some((n, dir)) => run_page(places, *n, dir),
            None => {
                let build = fs::read_to_string(&places.build_info).unwrap_or_default();
                Page {
                    code: 200,
                    body: format!(
                        "{}no run on this card yet: the scenarios start by themselves about a minute after boot (or: cyclops-phd2-bench run).\n\n{build}",
                        banner(places)
                    ),
                    refresh: true,
                }
            }
        };
    }
    if path == "/runs" {
        let mut body = banner(places);
        if runs.is_empty() {
            body.push_str("no run on this card yet\n");
        }
        for (n, dir) in &runs {
            let _ = writeln!(body, "/runs/{n}: {}", run::status(dir).text());
        }
        return Page {
            code: 200,
            body,
            refresh: false,
        };
    }
    let Some(rest) = path.strip_prefix("/runs/") else {
        return not_found(path);
    };
    let parts: Vec<&str> = rest.split('/').collect();
    let Some((n, dir)) = parts
        .first()
        .and_then(|p| p.parse::<usize>().ok())
        .and_then(|n| runs.iter().find(|(m, _)| *m == n).cloned())
    else {
        return not_found(path);
    };
    match parts.as_slice() {
        [_] => run_page(places, n, &dir),
        [_, file] if RUN_FILES.contains(file) => file_page(&dir.join(file)),
        [_, scenario, file] if Kind::parse(scenario).is_some() && SCENARIO_FILES.contains(file) => {
            file_page(&dir.join(scenario).join(file))
        }
        _ => not_found(path),
    }
}

fn answer(code: u16, body: &str, with_body: bool, refresh: bool) -> Vec<u8> {
    let reason = match code {
        200 => "OK",
        400 => "Bad Request",
        404 => "Not Found",
        405 => "Method Not Allowed",
        431 => "Request Header Fields Too Large",
        _ => "Internal Server Error",
    };
    let mut out = format!(
        "HTTP/1.1 {code} {reason}\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\n{}{}Connection: close\r\n\r\n",
        body.len(),
        if code == 405 { "Allow: GET, HEAD\r\n" } else { "" },
        if refresh { format!("Refresh: {REFRESH_S}\r\n") } else { String::new() },
    )
    .into_bytes();
    if with_body {
        out.extend_from_slice(body.as_bytes());
    }
    out
}

/// The answer to a request head.
pub fn respond(places: &Places, head: &[u8]) -> Vec<u8> {
    if !head.ends_with(b"\r\n\r\n") {
        return answer(
            if head.len() >= MAX_REQUEST_HEAD {
                431
            } else {
                400
            },
            "",
            true,
            false,
        );
    }
    let line_end = head.windows(2).position(|p| p == b"\r\n").unwrap_or(0);
    let Ok(line) = std::str::from_utf8(&head[..line_end]) else {
        return answer(400, "", true, false);
    };
    let mut parts = line.split(' ');
    let (Some(method), Some(target), Some(version), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return answer(400, "", true, false);
    };
    if target.is_empty() || !version.starts_with("HTTP/1.") {
        return answer(400, "", true, false);
    }
    match method {
        "GET" | "HEAD" => {
            let p = page(places, target);
            answer(p.code, &p.body, method == "GET", p.refresh)
        }
        _ => answer(405, "", true, false),
    }
}

fn handle(places: &Places, mut stream: TcpStream) -> io::Result<()> {
    stream.set_read_timeout(Some(READ_TIMEOUT))?;
    stream.set_write_timeout(Some(Duration::from_secs(30)))?;
    let head = read_head(&mut stream)?;
    stream.write_all(&respond(places, &head))?;
    stream.flush()
}

/// Accepts connections forever, each on its own thread.
pub fn serve(places: Places, listener: TcpListener) -> ! {
    let places = Arc::new(places);
    loop {
        match listener.accept() {
            Ok((stream, peer)) => {
                let places = Arc::clone(&places);
                thread::spawn(move || {
                    if let Err(e) = handle(&places, stream) {
                        eprintln!("cyclops-phd2-bench: {peer}: {e}");
                    }
                });
            }
            Err(e) => eprintln!("cyclops-phd2-bench: accept: {e}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn places(name: &str) -> Places {
        let root =
            std::env::temp_dir().join(format!("cyclops-phd2-site-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        fs::write(root.join("build.txt"), "image: test\n").unwrap();
        fs::write(root.join("ssh.txt"), "ssh: off\n").unwrap();
        Places {
            state: root.join("state"),
            build_info: root.join("build.txt"),
            ssh: root.join("ssh.txt"),
            system: System::new(root.join("sys")),
        }
    }

    fn get(places: &Places, path: &str) -> (u16, String) {
        let answer = String::from_utf8(respond(
            places,
            format!("GET {path} HTTP/1.1\r\nHost: x\r\n\r\n").as_bytes(),
        ))
        .unwrap();
        let code = answer[9..12].parse().unwrap();
        (code, answer)
    }

    #[test]
    fn runs_are_numbered_kept_and_interrupted() {
        let p = places("start");
        let Start::New(1, dir) = start(&p, false).unwrap() else {
            panic!()
        };
        // The status says this very process runs, but the boot id is unknown: not live, so the
        // next start marks it interrupted.
        assert!(matches!(run::status(&dir), Status::Running { .. }));
        let Start::New(2, dir2) = start(&p, false).unwrap() else {
            panic!()
        };
        assert_eq!(run::status(&dir), Status::Interrupted);
        write_atomic(&dir2, "status", "complete\n", true).unwrap();
        assert_eq!(start(&p, false).unwrap(), Start::Kept(2));
        assert!(matches!(start(&p, true).unwrap(), Start::New(3, _)));
    }

    #[test]
    fn the_pages_serve_the_runs_and_their_files_only() {
        let p = places("pages");
        let (code, body) = get(&p, "/");
        assert_eq!(code, 200);
        assert!(
            body.contains("no run on this card yet")
                && body.contains("ssh: off")
                && body.contains("image: test"),
            "{body}"
        );
        let Start::New(1, dir) = start(&p, false).unwrap() else {
            panic!()
        };
        fs::write(dir.join("plan.txt"), "plan scenarios=loop\n").unwrap();
        fs::write(dir.join("summary.txt"), "scenario=loop outcome=ok\n").unwrap();
        fs::create_dir_all(dir.join("loop")).unwrap();
        fs::write(dir.join("loop/samples.txt"), "t_s=1.000 phase=calm\n").unwrap();
        fs::write(dir.join("loop/secret"), "no").unwrap();
        write_atomic(&dir, "status", "complete\n", true).unwrap();
        let (_, body) = get(&p, "/");
        assert!(
            body.contains("run 1: complete")
                && body.contains("scenario=loop outcome=ok")
                && body.contains("plan scenarios=loop"),
            "{body}"
        );
        assert!(!body.contains("Refresh:"));
        assert!(get(&p, "/runs").1.contains("/runs/1: complete"));
        assert_eq!(get(&p, "/runs/1").0, 200);
        let (code, body) = get(&p, "/runs/1/loop/samples.txt");
        assert_eq!(code, 200);
        assert!(body.ends_with("t_s=1.000 phase=calm\n"));
        assert_eq!(get(&p, "/runs/1/plan.txt").0, 200);
        assert_eq!(get(&p, "/runs/1/loop/secret").0, 404);
        assert_eq!(get(&p, "/runs/1/../../build.txt").0, 404);
        assert_eq!(get(&p, "/runs/1/guide/samples.txt").0, 404);
        assert_eq!(get(&p, "/runs/2").0, 404);
        assert_eq!(get(&p, "/elsewhere").0, 404);
        let post = String::from_utf8(respond(&p, b"POST / HTTP/1.1\r\n\r\n")).unwrap();
        assert!(post.starts_with("HTTP/1.1 405") && post.contains("Allow: GET, HEAD"));
        assert!(
            String::from_utf8(respond(&p, b"GET / HTTP/1.1\r\n"))
                .unwrap()
                .starts_with("HTTP/1.1 400")
        );
    }

    #[test]
    fn the_plan_says_what_is_played() {
        let config = scenario::Config::card();
        let text = plan(&config, &Kind::ALL, "performance");
        assert!(text.starts_with("plan scenarios=loop,guide,guide-solve calm_s=60 loop_s=900 guide_s=1200 exposure_ms=1000"), "{text}");
        assert!(
            text.contains("phd2=\"/usr/bin/phd2\"") && text.contains("port=4400"),
            "{text}"
        );
    }
}
