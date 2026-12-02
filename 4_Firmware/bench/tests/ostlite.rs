//! `cyclops-ostlite-bench` end to end, on a PC (#499): its states played against a fake OST — a
//! thread of this test that speaks OST's WebSocket protocol on a port of its own and answers `DU`
//! with both modules, its exposure counter growing — with a shell script in place of cyclops-solve
//! and of ostserver's workers; and the check of the solver's process, against a shell script in
//! place of ostserver that starts an `ostsolverhost` (bash, named so by `exec -a`) and writes OST's
//! log. What is proved here: the order of the states, what each writes, the
//! reference pass and the solver's frames judged, the JSON and the page. What is not: OST itself
//! and the measures on the Pi, which the image build plays under qemu and the card plays at boot.

use std::fs;
use std::net::TcpListener;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;
use std::time::Duration;

use cyclops_bench::ostlite::report;
use cyclops_bench::ostlite::solver;
use cyclops_bench::ostlite::states::{self, Config, SourceChoice};
use cyclops_bench::phd2::json::{self, Value};

/// A fake OST's WebSocket: every `DU` answered with both modules; once the focus loop is asked for
/// (`"loop":true`), `focpos` grows by one at each `DU` — but when its frames are measured by their
/// stars (`"usesharpness":false`): the simulator's frames have none.
fn fake_ost(listener: TcpListener) -> Arc<AtomicU64> {
    let exposures = Arc::new(AtomicU64::new(0));
    let looping = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let by_stars = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let du = Arc::clone(&exposures);
    thread::spawn(move || {
        use std::io::{Read, Write};
        for stream in listener.incoming() {
            let Ok(mut s) = stream else { continue };
            let du = Arc::clone(&du);
            let looping = Arc::clone(&looping);
            let by_stars = Arc::clone(&by_stars);
            thread::spawn(move || {
                let mut head = Vec::new();
                let mut byte = [0u8; 1];
                while !head.ends_with(b"\r\n\r\n") {
                    if s.read_exact(&mut byte).is_err() {
                        return;
                    }
                    head.push(byte[0]);
                }
                if s.write_all(b"HTTP/1.1 101 Switching Protocols\r\n\r\n")
                    .is_err()
                {
                    return;
                }
                let mut buffer = Vec::new();
                let mut chunk = [0u8; 4096];
                loop {
                    while let Some(text) = client_frame(&mut buffer) {
                        if text.contains("\"loop\":true") {
                            looping.store(true, Ordering::SeqCst);
                        }
                        if text.contains("\"usesharpness\":false") {
                            by_stars.store(true, Ordering::SeqCst);
                        }
                        if text.contains("\"DU\"") {
                            let n = if looping.load(Ordering::SeqCst)
                                && !by_stars.load(Ordering::SeqCst)
                            {
                                du.fetch_add(1, Ordering::SeqCst)
                            } else {
                                du.load(Ordering::SeqCst)
                            };
                            let body = format!(
                                "{{\"d\":{{\"m\":{{\"Navigator\":{{}},\"Lonely\":{{}},\"Focus\":{{\"p\":{{\"values\":{{\"e\":{{\"focpos\":{{\"value\":{n}}}}}}}}}}}}}}}}}"
                            );
                            let mut out = vec![0x81, 126];
                            out.extend_from_slice(&(body.len() as u16).to_be_bytes());
                            out.extend_from_slice(body.as_bytes());
                            if s.write_all(&out).is_err() {
                                return;
                            }
                        }
                    }
                    match s.read(&mut chunk) {
                        Ok(0) | Err(_) => return,
                        Ok(n) => buffer.extend_from_slice(&chunk[..n]),
                    }
                }
            });
        }
    });
    exposures
}

/// A masked client frame from the head of `buffer`, its text; `None` until it is whole.
fn client_frame(buffer: &mut Vec<u8>) -> Option<String> {
    if buffer.len() < 2 {
        return None;
    }
    let mut at = 2;
    let mut n = (buffer[1] & 0x7f) as usize;
    if n == 126 {
        if buffer.len() < 4 {
            return None;
        }
        n = u16::from_be_bytes([buffer[2], buffer[3]]) as usize;
        at = 4;
    }
    if buffer.len() < at + 4 + n {
        return None;
    }
    let mask: [u8; 4] = buffer[at..at + 4].try_into().unwrap();
    let payload: Vec<u8> = buffer[at + 4..at + 4 + n]
        .iter()
        .enumerate()
        .map(|(i, b)| b ^ mask[i % 4])
        .collect();
    buffer.drain(..at + 4 + n);
    Some(String::from_utf8(payload).unwrap())
}

fn script(path: &Path, body: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, format!("#!/bin/sh\n{body}")).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

struct Fixture {
    dir: PathBuf,
    config: Config,
    workers: Vec<Child>,
}

fn fixture(name: &str, worker_modules: &[&str]) -> Fixture {
    let dir = std::env::temp_dir().join(format!("cyclops-ostlite-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    // The fake cyclops-solve: `solve --db D --fov F PIPE...`, one line per frame read from the pipe.
    let solve = dir.join("fake-solve");
    script(
        &solve,
        r#"
shift 5
for pipe in "$@"; do
    { while IFS= read -r _ ; do :; done; } < "$pipe" || exit 1
    echo "frame=$pipe sensor_timestamp_ns=0 stars=40 extraction_ms=11 solve_ms=1 total_ms=12 result=solved ra_deg=83.8 dec_deg=-1.2 roll_deg=0 fov_deg=17.84 matched=12 mirrored=false prob=0.1 rmse_arcsec=3 pointing_sigma_arcsec=1"
done
"#,
    );
    // ostserver: a process that lives on; the workers: two more, named by their argument.
    let ostserver = dir.join("fake-ostserver");
    script(&ostserver, "exec sleep 600\n");
    let mut workers = Vec::new();
    for module in worker_modules {
        workers.push(
            Command::new("sh")
                .args([
                    "-c",
                    "sleep 600; :",
                    &format!("--module-worker-name={module}"),
                ])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .unwrap(),
        );
    }
    fs::write(dir.join("ost.db"), "seed").unwrap();
    fs::create_dir_all(dir.join("frames")).unwrap();
    fs::write(dir.join("frames/imx296-orion.cyraw"), "a frame").unwrap();
    fs::write(
        dir.join("frames.txt"),
        "image=imx296-orion sensor=imx296 size=1456x1088 format=R10_CSI2P frame=frames/imx296-orion.cyraw db=db.t3db fov_deg=17.84 ra_deg=83.8 dec_deg=-1.2 roll_deg=0\n",
    )
    .unwrap();
    fs::write(dir.join("db.t3db"), "x").unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    fake_ost(listener);
    let config = Config {
        ostserver: vec![ostserver.display().to_string()],
        ost_lib: dir.clone(),
        ost_db: dir.join("ost.db"),
        configuration: "ostlite".into(),
        modules: vec!["Navigator".into(), "Focus".into()],
        port,
        ost_env: Vec::new(),
        log_level: 1,
        solve: vec![solve.display().to_string()],
        capture: Vec::new(),
        frames: dir.join("frames.txt"),
        proc_root: "/".into(),
        source: SourceChoice::Auto,
        drop_caches: false,
        settle: Duration::ZERO,
        window: Duration::from_millis(1100),
        ready_timeout: Duration::from_secs(10),
        reference: Duration::from_millis(2500),
    };
    Fixture {
        dir,
        config,
        workers,
    }
}

#[test]
fn the_states_are_played_in_their_order_and_written() {
    let fixture = fixture("states", &["Navigator", "Focus"]);
    let run_dir = fixture.dir.join("run");
    fs::create_dir_all(&run_dir).unwrap();
    let lines = std::sync::Mutex::new(Vec::<String>::new());
    let say = |line: &str| lines.lock().unwrap().push(line.to_owned());
    let result = states::measure(&fixture.config, &run_dir, &say);
    for mut worker in fixture.workers {
        let _ = worker.kill();
        let _ = worker.wait();
    }
    let report = result.unwrap();
    let names: Vec<&str> = report.states.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["a", "b", "c", "d", "e"]);
    let progress = lines.into_inner().unwrap();
    for wanted in [
        "state (a)",
        "the solver without OST",
        "cold start",
        "state (e)",
    ] {
        assert!(
            progress.iter().any(|l| l.contains(wanted)),
            "{wanted}: {progress:?}"
        );
    }
    assert_eq!(report.source.name(), "synthetic");
    assert!(
        report.camera_note.contains("no camera program"),
        "{}",
        report.camera_note
    );
    assert!(report.cold_du_ms.is_some());
    // The fake answers each frame 12 ms, one frame a second.
    assert!(
        report.reference_solve.answered >= 1,
        "{:?}",
        report.reference_solve
    );
    assert_eq!(report.reference_solve.median_ms, Some(12.0));
    assert_eq!(
        report.reference_solve.wrong, 0,
        "{:?}",
        report.reference_solve
    );
    let state_d = report.states.iter().find(|s| s.name == "d").unwrap();
    assert!(
        state_d.solve.is_some() && state_d.du_ms.is_some(),
        "{state_d:?}"
    );
    assert!(state_d.system.mem_total_kb.is_some(), "{state_d:?}");
    // The focus counter grows between the two dumps of the state (e).
    let state_e = report.states.iter().find(|s| s.name == "e").unwrap();
    assert!(state_e.poses.unwrap() >= 1.0, "{state_e:?}");
    // Each state reads the processes; a fake worker is named by its module.
    let state_b = &report.states[1];
    assert!(
        state_b
            .processes
            .iter()
            .any(|p| p.process.name == "ost-worker:Focus"),
        "{:?}",
        state_b.processes
    );
    assert!(!report.peak.is_empty());

    let text = report::text(&report);
    for wanted in [
        "(a) the system alone",
        "(e) the same",
        "without OST",
        "state (d)",
        "peak memory",
    ] {
        assert!(text.contains(wanted), "{wanted}: {text}");
    }
    let value = json::parse(&report::json(&report, "build lines")).unwrap();
    assert_eq!(
        value.get("build").and_then(Value::as_str),
        Some("build lines")
    );
    assert_eq!(
        value.get("source").and_then(Value::as_str),
        Some("synthetic")
    );
    let states = value.get("states").and_then(Value::as_array).unwrap();
    assert_eq!(states.len(), 5);
    assert!(
        states[0]
            .get("mem_available_kb")
            .and_then(Value::as_f64)
            .is_some()
    );
    assert!(states[2].get("du_ms").and_then(Value::as_f64).is_some());
    let processes = states[1]
        .get("processes")
        .and_then(Value::as_array)
        .unwrap();
    assert!(
        processes
            .iter()
            .any(|p| p.get("name").and_then(Value::as_str) == Some("ost-worker:Focus"))
    );
    assert!(value.get("solve_without_ost").is_some() && value.get("solve_with_ost").is_some());
    assert!(
        !value
            .get("peak")
            .and_then(Value::as_array)
            .unwrap()
            .is_empty()
    );
    let _ = fs::remove_dir_all(&fixture.dir);
}

#[test]
fn a_server_that_never_listens_fails_the_run() {
    let mut fixture = fixture("silent", &["Navigator", "Focus"]);
    fixture.config.port = 1; // nothing listens there
    fixture.config.ready_timeout = Duration::from_secs(1);
    fixture.config.window = Duration::from_millis(10);
    fixture.config.reference = Duration::from_millis(10);
    let run_dir = fixture.dir.join("run");
    fs::create_dir_all(&run_dir).unwrap();
    let say = |_: &str| {};
    let result = states::measure(&fixture.config, &run_dir, &say);
    for mut worker in fixture.workers {
        let _ = worker.kill();
        let _ = worker.wait();
    }
    let error = result.unwrap_err();
    assert!(
        error.contains("listening") || error.contains("listen"),
        "{error}"
    );
    let _ = fs::remove_dir_all(&fixture.dir);
}

#[test]
fn a_module_without_its_worker_fails_the_run() {
    // ostserver answers a DU with both modules, but one has no worker process. Its name is the
    // test's own: /proc is shared with the tests running beside it.
    let mut fixture = fixture("noworker", &["Navigator"]);
    fixture.config.modules = vec!["Navigator".into(), "Lonely".into()];
    fixture.config.ready_timeout = Duration::from_secs(1);
    fixture.config.window = Duration::from_millis(10);
    fixture.config.reference = Duration::from_millis(10);
    let run_dir = fixture.dir.join("run");
    fs::create_dir_all(&run_dir).unwrap();
    let say = |_: &str| {};
    let result = states::measure(&fixture.config, &run_dir, &say);
    for mut worker in fixture.workers {
        let _ = worker.kill();
        let _ = worker.wait();
    }
    let error = result.unwrap_err();
    assert!(error.contains("worker"), "{error}");
    let _ = fs::remove_dir_all(&fixture.dir);
}

/// The fixture's ostserver made a script that, in a loop, starts `ostsolverhost` for `host_s`
/// seconds and writes `lines` to its `--logfile=`. The host is bash, its `argv[0]` the path of an
/// `ostsolverhost` (`exec -a`, so that `/proc` names it so; a copy of a program would not do where
/// coreutils is one program that reads its `argv[0]`), kept alive by a command after its `sleep`.
fn solver_fixture(name: &str, host_s: &str, lines: &str) -> Fixture {
    let mut fixture = fixture(name, &["Navigator", "Focus"]);
    let host = fixture.dir.join("bin/ostsolverhost");
    let ostserver = fixture.dir.join("solver-ostserver");
    script(
        &ostserver,
        &format!(
            r#"
for arg in "$@"; do case "$arg" in --logfile=*) log="${{arg#--logfile=}}" ;; esac; done
while :; do
    bash -c 'exec -a "$0" bash -c "sleep $1; :"' "{host}" {host_s} &
    sleep 0.3
    printf '%s\n' {lines} >> "$log"
    wait
done
"#,
            host = host.display()
        ),
    );
    fixture.config.ostserver = vec![ostserver.display().to_string()];
    fixture.config.ready_timeout = Duration::from_secs(5);
    fixture
}

fn end(fixture: Fixture) {
    for mut worker in fixture.workers {
        let _ = worker.kill();
        let _ = worker.wait();
    }
    let _ = fs::remove_dir_all(&fixture.dir);
}

#[test]
fn the_solver_check_sees_ostsolverhost_answer_and_end_with_ost() {
    let fixture = solver_fixture(
        "solver",
        "1",
        "'[2026-11-23 10:00:00.000] [WARNING] [Focus] Focus loop - no stars found this frame, skipping'",
    );
    let run_dir = fixture.dir.join("run");
    let say = |_: &str| {};
    let result = solver::check(&fixture.config, &run_dir, &say);
    let config_log = run_dir.join("ost/ostserver-solver.log");
    let log_exists = config_log.exists();
    let out = fs::read_to_string(run_dir.join("ostserver-solver.out")).unwrap_or_default();
    end(fixture);
    let check = result.unwrap();
    assert!(log_exists, "OST's log of the check: {out}");
    assert!(!check.launched.is_empty(), "{check:?}");
    assert_eq!(check.seen.name, "ostsolverhost");
    assert!(
        check.answer.contains("no stars found this frame"),
        "{check:?}"
    );
    assert!(!check.alive_at_stop.is_empty(), "{check:?}");
    assert!(
        check.log.answered >= 1 && check.log.failed == 0,
        "{check:?}"
    );
    let line = check.line();
    assert!(
        line.starts_with("ostsolverhost launched by OST's focus"),
        "{line}"
    );
}

#[test]
fn a_solver_that_only_fails_is_no_answer() {
    let fixture = solver_fixture(
        "solverfails",
        "1",
        "'[DEBUG] [Focus] solver request failed: solver process crashed' '[WARNING] [Focus] Focus loop - no stars found this frame, skipping'",
    );
    let run_dir = fixture.dir.join("run");
    let say = |_: &str| {};
    let result = solver::check(&fixture.config, &run_dir, &say);
    end(fixture);
    let error = result.unwrap_err();
    assert!(error.contains("OST took no answer"), "{error}");
    assert!(error.contains("solver process crashed"), "{error}");
    assert!(error.contains("ostsolverhost seen"), "{error}");
}
