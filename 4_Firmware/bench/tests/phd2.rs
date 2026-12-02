// SOURCE: cyclops — 4_Firmware/bench/tests/phd2.rs
// AUTHOR: engineer
// DATE: 2026-10-18 (#195)
// STATUS: active

//! `cyclops-phd2-bench` end to end, on a PC (#195): its scenarios played against a fake PHD2 — a
//! thread of this test that speaks PHD2's JSON-RPC protocol on the instance's port and makes the
//! events a simulator would — with shell scripts in place of Xvfb, PHD2's process and
//! cyclops-solve, and a fake `/sys`. What is proved here: the order of the calls, the cold start
//! of each scenario with its own HOME and the delivered profile, the phases of the samples, the
//! failures of a guiding that does not establish itself, the solver fed through its pipe one
//! frame a second and judged, the run kept on the card and its summary. What is not: PHD2 itself,
//! which the image build runs under qemu (ci/image-phd2.sh), and the card.

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use cyclops_bench::kv::Fields;
use cyclops_bench::phd2::json::{self, Value};

const BIN: &str = env!("CARGO_BIN_EXE_cyclops-phd2-bench");

fn script(path: &Path, body: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, format!("#!/bin/sh\n{body}")).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

/// How the fake PHD2 calibrates.
#[derive(Clone, Copy, PartialEq)]
enum Calibration {
    Works,
    Fails,
}

/// A fake PHD2's API: answers the calls the runner makes, and once asked to loop or guide, sends
/// the events of a simulator every 100 ms. `shutdown` creates `stop`, which ends the fake
/// process. Every request it read is kept.
fn fake_phd2(
    listener: TcpListener,
    stop: PathBuf,
    calibration: Calibration,
) -> Arc<Mutex<Vec<String>>> {
    let requests = Arc::new(Mutex::new(Vec::new()));
    let seen = Arc::clone(&requests);
    thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(stream) = stream else { continue };
            let out = Arc::new(Mutex::new(stream.try_clone().unwrap()));
            let send = |out: &Arc<Mutex<TcpStream>>, line: String| {
                let _ = out
                    .lock()
                    .unwrap()
                    .write_all(format!("{line}\r\n").as_bytes());
            };
            send(
                &out,
                r#"{"Event":"Version","Timestamp":1000.0,"PHDVersion":"2.6.14"}"#.into(),
            );
            let ticking = Arc::new(AtomicBool::new(false));
            let mut frame = 0u32;
            for line in BufReader::new(stream).lines() {
                let Ok(line) = line else { break };
                let request = json::parse(&line).unwrap();
                let method = request
                    .get("method")
                    .and_then(Value::as_str)
                    .unwrap()
                    .to_owned();
                let id = request.get("id").unwrap().clone();
                seen.lock().unwrap().push(line.clone());
                let result = match method.as_str() {
                    "get_profile" => r#"{"id":1,"name":"Cyclops simulator"}"#.to_owned(),
                    "get_current_equipment" => {
                        r#"{"camera":{"name":"Simulator","connected":false},"mount":{"name":"On Camera","connected":false}}"#.to_owned()
                    }
                    "get_camera_frame_size" => "[752,580]".into(),
                    "loop" | "guide" => {
                        let guiding = method == "guide";
                        let (out, ticking) = (Arc::clone(&out), Arc::clone(&ticking));
                        ticking.store(true, Ordering::Relaxed);
                        thread::spawn(move || {
                            let mut t = 2000.0;
                            if guiding {
                                for event in ["StartCalibration", "Calibrating"] {
                                    send(&out, format!(r#"{{"Event":"{event}","Timestamp":{t}}}"#));
                                }
                                thread::sleep(Duration::from_millis(1500));
                                if calibration == Calibration::Fails {
                                    send(&out, format!(r#"{{"Event":"CalibrationFailed","Timestamp":{t},"Reason":"RA Calibration Failed: star did not move enough"}}"#));
                                    return;
                                }
                                send(&out, format!(r#"{{"Event":"CalibrationComplete","Timestamp":{t},"Mount":"On Camera"}}"#));
                                send(&out, format!(r#"{{"Event":"StartGuiding","Timestamp":{t}}}"#));
                            }
                            while ticking.load(Ordering::Relaxed) {
                                frame += 1;
                                t += 0.1;
                                let line = if guiding {
                                    format!(r#"{{"Event":"GuideStep","Timestamp":{t:.3},"Frame":{frame},"dx":0.3,"dy":-0.4,"SNR":nan}}"#)
                                } else {
                                    format!(r#"{{"Event":"LoopingExposures","Timestamp":{t:.3},"Frame":{frame}}}"#)
                                };
                                send(&out, line);
                                // A tenth of a second of PHD2's clock (its `Timestamp`) every
                                // 10 ms of the wall: the scenarios' windows (2 s and 3 s) hold
                                // hundreds of steps where the test asks for 5 and 10, so that the
                                // count is not the machine's speed (the CI judges the code).
                                thread::sleep(Duration::from_millis(10));
                            }
                        });
                        "0".into()
                    }
                    "get_app_state" => {
                        if ticking.load(Ordering::Relaxed) { "\"Looping\"".into() } else { "\"Stopped\"".into() }
                    }
                    "stop_capture" => {
                        ticking.store(false, Ordering::Relaxed);
                        "0".into()
                    }
                    "shutdown" => {
                        fs::write(&stop, "").unwrap();
                        "0".into()
                    }
                    _ => "0".into(),
                };
                send(
                    &out,
                    format!(r#"{{"jsonrpc":"2.0","result":{result},"id":{id}}}"#),
                );
            }
            ticking.store(false, Ordering::Relaxed);
        }
    });
    requests
}

struct Bench {
    root: PathBuf,
    args: Vec<String>,
}

impl Bench {
    fn new(name: &str) -> (Bench, TcpListener) {
        let root =
            std::env::temp_dir().join(format!("cyclops-phd2-it-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("x11")).unwrap();
        // A port for the fake PHD2: the instance whose port it is (4400 + instance − 1).
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        assert!(port > 4400, "port {port}");
        let instance = port - 4399;
        let x11 = root.join("x11");
        // As Xvfb, it takes its socket away when it is asked to stop.
        script(
            &root.join("Xvfb"),
            &format!(
                "s='{}/X'\"${{1#:}}\"\ntouch \"$s\"\ntrap 'rm -f \"$s\"; exit 0' TERM\nsleep 600 &\nwait\n",
                x11.display()
            ),
        );
        script(
            &root.join("phd2"),
            &format!(
                "[ -s \"$HOME/.PHDGuidingV2\" ] || exit 7\nrm -f '{stop}'\necho \"args=$* display=$DISPLAY lang=$LANG\" > \"$HOME/seen\"\nwhile [ ! -e '{stop}' ]; do sleep 0.1; done\n",
                stop = root.join("stop").display()
            ),
        );
        // A solver that reads each frame from the pipe and answers the frame's pointing.
        script(
            &root.join("solve"),
            "echo \"database=$3 load_ms=5.0 stars=10 patterns=20 band_deg=16.0..19.6\"\nshift 5\nfor f in \"$@\"; do\n  n=$(wc -c < \"$f\")\n  echo \"frame=$f sensor_timestamp_ns=1 stars=$n extraction_ms=10.0 solve_ms=1.0 total_ms=11.0 result=solved ra_deg=83.80000 dec_deg=-1.20000 roll_deg=0.000 fov_deg=17.84 matched=50 mirrored=false\"\ndone\n",
        );
        fs::write(root.join("frame.cyraw"), vec![7u8; 4096]).unwrap();
        fs::write(root.join("db.t3db"), "db").unwrap();
        fs::write(
            root.join("frames.txt"),
            "image=imx296-orion sensor=imx296 size=1456x1088 format=R10_CSI2P frame=frame.cyraw db=db.t3db fov_deg=17.84 ra_deg=83.8 dec_deg=-1.2 roll_deg=0\n",
        )
        .unwrap();
        fs::write(root.join("profile"), "ConfigVersion=2001\n").unwrap();
        fs::write(root.join("build.txt"), "image: the test's\n").unwrap();
        fs::write(root.join("ssh.txt"), "ssh: off\n").unwrap();
        let s = |p: &str| root.join(p).display().to_string();
        let args = [
            ("--xvfb", s("Xvfb")),
            ("--phd2", s("phd2")),
            ("--solve", s("solve")),
            ("--x11-dir", s("x11")),
            ("--display", "87".into()),
            ("--instance", instance.to_string()),
            ("--profile", s("profile")),
            ("--frames", s("frames.txt")),
            ("--vcgencmd", "echo throttled=0x0".into()),
            ("--sys-root", s("sys")),
            ("--state", s("state")),
            ("--build-info", s("build.txt")),
            ("--ssh", s("ssh.txt")),
            ("--calm", "2".into()),
            ("--loop", "2".into()),
            ("--guide", "3".into()),
            ("--exposure-ms", "100".into()),
            ("--ready-timeout", "20".into()),
            ("--calibration-timeout", "10".into()),
            ("--governor", "keep".into()),
        ]
        .into_iter()
        .flat_map(|(k, v)| [k.to_owned(), v])
        .chain(["--no-drop-caches".to_owned()])
        .collect();
        (Bench { root, args }, listener)
    }

    fn run(&self, command: &[&str]) -> Output {
        let output = Command::new(BIN)
            .args(command)
            .args(&self.args)
            .output()
            .unwrap();
        eprintln!("{}", String::from_utf8_lossy(&output.stderr));
        output
    }

    fn read(&self, path: &str) -> String {
        fs::read_to_string(self.root.join(path)).unwrap_or_else(|e| panic!("{path}: {e}"))
    }
}

fn line_of(text: &str, prefix: &str) -> Fields {
    Fields::parse(
        text.lines()
            .find(|l| l.starts_with(prefix))
            .unwrap_or_else(|| panic!("no '{prefix}' in\n{text}")),
    )
}

#[test]
fn a_run_plays_its_scenarios_from_cold_starts_and_keeps_them() {
    let (bench, listener) = Bench::new("run");
    let requests = fake_phd2(listener, bench.root.join("stop"), Calibration::Works);
    let output = bench.run(&["run", "--scenarios", "loop,guide-solve"]);
    assert!(output.status.success());
    let run = "state/runs/1";
    assert_eq!(bench.read(&format!("{run}/status")), "complete\n");
    let plan = bench.read(&format!("{run}/plan.txt"));
    assert!(
        plan.starts_with("image: the test's\n") && plan.contains("plan scenarios=loop,guide-solve"),
        "{plan}"
    );
    let summary = bench.read(&format!("{run}/summary.txt"));
    assert!(summary.contains("scenario=loop outcome=ok"), "{summary}");
    assert!(
        summary.contains("scenario=guide-solve outcome=ok"),
        "{summary}"
    );

    // Each scenario: its own HOME with the profile, PHD2 on the display, the equipment checked.
    for scenario in ["loop", "guide-solve"] {
        let seen = bench.read(&format!("{run}/{scenario}/home/seen"));
        assert!(
            seen.starts_with("args=-i ") && seen.contains("display=:87 lang=C.UTF-8"),
            "{seen}"
        );
        let facts = bench.read(&format!("{run}/{scenario}/facts.txt"));
        assert!(
            facts.contains("camera=Simulator mount=\"On Camera\"")
                && facts.contains("equipment connected_s=")
                && facts.contains("camera frame=752x580"),
            "{facts}"
        );
    }

    // The loop: its phases, its cadence on PHD2's clock.
    let loop_summary = bench.read(&format!("{run}/loop/summary.txt"));
    let cadence = line_of(&loop_summary, "cadence event=LoopingExposures");
    assert!(cadence.number("steps").unwrap() >= 5.0, "{loop_summary}");
    assert!(
        (cadence.number("interval_s_mean").unwrap() - 0.1).abs() < 0.01,
        "{loop_summary}"
    );
    let phd2 = line_of(&loop_summary, "process=phd2 ");
    assert_eq!(phd2.get("present"), Some("yes"), "{loop_summary}");
    assert_eq!(
        line_of(&loop_summary, "process=solve ").get("present"),
        Some("no")
    );
    let samples = bench.read(&format!("{run}/loop/samples.txt"));
    let phases: Vec<String> = samples
        .lines()
        .map(|l| Fields::parse(l).get("phase").unwrap().to_owned())
        .collect();
    for phase in ["calm", "looping", "stop"] {
        assert!(
            phases.iter().any(|p| p == phase),
            "no {phase} in {phases:?}"
        );
    }
    assert_eq!(
        line_of(&loop_summary, "board ").get("throttled_or"),
        Some("0x0")
    );

    // Guiding with the solver: calibrated, guided, the solver fed and right.
    let guide = bench.read(&format!("{run}/guide-solve/summary.txt"));
    assert!(
        line_of(&guide, "cadence event=GuideStep")
            .number("steps")
            .unwrap()
            >= 10.0,
        "{guide}"
    );
    assert!(guide.contains("calibration calibration_s="), "{guide}");
    // Fed and judged right: one frame a second is the bench's own pace, on the wall clock (its
    // `solver.rs`); how many fit in the scenario's seconds is the machine's, not judged here.
    let solve = line_of(&guide, "solve ");
    assert!(solve.number("fed").unwrap() >= 1.0, "{guide}");
    assert!(solve.number("right").unwrap() >= 1.0, "{guide}");
    assert_eq!(
        line_of(&guide, "process=solve ").get("present"),
        Some("yes"),
        "{guide}"
    );
    let solve_txt = bench.read(&format!("{run}/guide-solve/solve.txt"));
    assert!(
        solve_txt.contains("verdict=right") && solve_txt.contains("stars=4096"),
        "{solve_txt}"
    );
    let phases = bench.read(&format!("{run}/guide-solve/samples.txt"));
    assert!(phases.contains("phase=calibrating") && phases.contains("phase=guiding"));

    // The calls, in order, one at a time; a guide that asks for a calibration.
    let requests = requests.lock().unwrap();
    let methods: Vec<String> = requests
        .iter()
        .map(|r| {
            json::parse(r)
                .unwrap()
                .get("method")
                .and_then(Value::as_str)
                .unwrap()
                .to_owned()
        })
        .collect();
    assert_eq!(
        methods,
        [
            "get_profile",
            "get_current_equipment",
            "set_connected",
            "set_exposure",
            "loop",
            "get_camera_frame_size",
            "stop_capture",
            "get_app_state",
            "shutdown",
            "get_profile",
            "get_current_equipment",
            "set_connected",
            "set_exposure",
            "guide",
            "get_camera_frame_size",
            "stop_capture",
            "get_app_state",
            "shutdown",
        ]
    );
    let guide_call =
        json::parse(requests.iter().find(|r| r.contains("\"guide\"")).unwrap()).unwrap();
    assert_eq!(
        guide_call.get("params").and_then(|p| p.get("recalibrate")),
        Some(&Value::Bool(true))
    );
    let exposure = json::parse(
        requests
            .iter()
            .find(|r| r.contains("set_exposure"))
            .unwrap(),
    )
    .unwrap();
    assert_eq!(
        exposure.get("params"),
        Some(&Value::Array(vec![Value::Number(100.0)]))
    );
    drop(requests);
    assert!(!bench.root.join("x11/X87").exists(), "Xvfb was not stopped");

    // Kept: a second run without --again does nothing.
    let again = bench.run(&["run", "--scenarios", "loop"]);
    assert!(again.status.success());
    assert!(!bench.root.join("state/runs/2").exists());
}

#[test]
fn a_calibration_that_fails_fails_the_scenario_with_its_reason() {
    let (bench, listener) = Bench::new("fail");
    let _requests = fake_phd2(listener, bench.root.join("stop"), Calibration::Fails);
    let dir = bench.root.join("play");
    let output = bench.run(&[
        "play",
        "--dir",
        &dir.display().to_string(),
        "--scenario",
        "guide",
    ]);
    assert!(!output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    let head = line_of(&stdout, "scenario=guide");
    let outcome = head.get("outcome").unwrap();
    assert!(
        outcome.starts_with(
            "failed: guiding not established: CalibrationFailed: RA Calibration Failed"
        ),
        "{stdout}"
    );
    // Stopped all the same: PHD2 asked to shut down, Xvfb gone, the summary written.
    assert!(bench.root.join("stop").exists());
    assert!(dir.join("summary.txt").exists());
}

#[test]
fn a_phd2_that_does_not_answer_fails_the_scenario() {
    let (mut bench, listener) = Bench::new("silent");
    drop(listener);
    let i = bench
        .args
        .iter()
        .position(|a| a == "--ready-timeout")
        .unwrap();
    bench.args[i + 1] = "2".into();
    let dir = bench.root.join("play");
    let output = bench.run(&[
        "play",
        "--dir",
        &dir.display().to_string(),
        "--scenario",
        "loop",
    ]);
    assert!(!output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("outcome=\"failed: PHD2's API on 127.0.0.1:"),
        "{stdout}"
    );
    // PHD2's process, which never answered, is stopped without waiting for a shutdown.
    assert!(stdout.contains("phd2 shutdown=terminated"), "{stdout}");
}
