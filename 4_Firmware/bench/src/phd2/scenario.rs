// SOURCE: cyclops — 4_Firmware/bench/src/phd2/scenario.rs
// AUTHOR: engineer
// DATE: 2026-10-18 (#195)
// STATUS: active

//! One scenario on the card, from a cold start of PHD2 to its stop, sampled every second.
//!
//! 1. **Calm** ([`Config::calm`]): the page cache dropped (`sync`, `drop_caches`, when
//!    [`Config::drop_caches`]), then nothing but the sampler, phase `calm` — the baseline.
//! 2. **Start**: Xvfb on display `:N`, waited for until its socket is there; PHD2 started cold,
//!    with a HOME of its own in the scenario's directory, holding a fresh copy of the profile the
//!    image delivers (its logs are written there too). The client connects to its API; the time
//!    it took is `ready_s`. The profile's equipment is checked — `get_current_equipment` must name
//!    the camera `Simulator` and the mount `On Camera` (the profile's `On-camera`) — then connected (`set_connected`), the frame
//!    size read, the exposure set.
//! 3. **Measured**: [`Kind::Loop`], `loop`, phase `looping`, for [`Config::loop_time`];
//!    [`Kind::Guide`], `guide` with a calibration asked for (`recalibrate`): phase `calibrating`
//!    until `StartGuiding`, then `guiding` for [`Config::guide_time`]; [`Kind::GuideSolve`], the
//!    same with cyclops-solve beside PHD2, from before the calibration to the end, one synthetic
//!    frame a second ([`solver`]).
//! 4. **Stop**: `stop_capture`, `shutdown`, PHD2 waited for then killed if it stays; the solver and
//!    Xvfb stopped.
//!
//! A guiding that does not establish itself fails the scenario, with its reason: `CalibrationFailed`,
//! no `StartGuiding` before [`Config::calibration_timeout`], `GuidingStopped` or the loop's stop
//! while guiding, no `GuideStep` at all. A failed scenario is still stopped, summarized, and the
//! next one played.
//!
//! In the scenario's directory: `samples.txt` (one line a second, [`sampler`]), `events.txt` (every
//! line exchanged with PHD2: `t_s=… out|in <json>`), `solve.txt` ([`solver`]), `facts.txt`,
//! `summary.txt` ([`super::summary`]), `xvfb.log`, `phd2.log` (their output), `home/` (PHD2's HOME:
//! its profile as it left it, its `PHD2/` logs).

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write as _};
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use super::json::Value;
use super::rpc::{self, Client, Event};
use super::sampler::{Sampler, Watched};
use super::solver::{self, Solver};
use super::summary;
use crate::system::System;

/// A scenario.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A loop of exposures, no guiding.
    Loop,
    /// A calibration, then guiding on the simulated mount.
    Guide,
    /// [`Kind::Guide`] with cyclops-solve beside PHD2, one frame a second.
    GuideSolve,
}

impl Kind {
    pub const ALL: [Kind; 3] = [Kind::Loop, Kind::Guide, Kind::GuideSolve];

    pub fn name(self) -> &'static str {
        match self {
            Kind::Loop => "loop",
            Kind::Guide => "guide",
            Kind::GuideSolve => "guide-solve",
        }
    }

    pub fn parse(name: &str) -> Option<Kind> {
        Kind::ALL.into_iter().find(|k| k.name() == name)
    }
}

/// Where everything is, and the plan's numbers.
#[derive(Debug, Clone)]
pub struct Config {
    /// The command that runs Xvfb (`/usr/bin/Xvfb`), its arguments added by the runner.
    pub xvfb: Vec<String>,
    /// The command that runs PHD2 (`/usr/bin/phd2`), its arguments added by the runner.
    pub phd2: Vec<String>,
    /// The display number Xvfb serves.
    pub display: u32,
    /// Where X servers put their sockets (`/tmp/.X11-unix`).
    pub x11_dir: PathBuf,
    /// PHD2's instance (`-i`), its API on port 4400 + instance − 1.
    pub instance: u32,
    /// The PHD2 profile the image delivers, copied into each scenario's HOME.
    pub profile: PathBuf,
    /// cyclops-solve, and the frames it solves beside PHD2 (`frames.txt`).
    pub solve: Vec<String>,
    pub frames: PathBuf,
    /// The command that prints the firmware's throttling bits (`vcgencmd get_throttled`); empty:
    /// none.
    pub vcgencmd: Vec<String>,
    pub system: System,
    /// The root `/proc` is read under.
    pub proc_root: PathBuf,
    pub drop_caches: bool,
    pub calm: Duration,
    pub loop_time: Duration,
    pub guide_time: Duration,
    pub exposure_ms: u32,
    /// From PHD2's start until its API answers.
    pub ready_timeout: Duration,
    /// From the `guide` call until `StartGuiding`.
    pub calibration_timeout: Duration,
    /// For `set_connected`, which PHD2 answers once the equipment is connected.
    pub connect_timeout: Duration,
    pub sample_every: Duration,
    /// The locale PHD2 runs in.
    pub lang: String,
}

impl Config {
    /// The image's places, and the plan of `image/README.md`.
    pub fn card() -> Config {
        Config {
            xvfb: vec!["/usr/bin/Xvfb".into()],
            phd2: vec!["/usr/bin/phd2".into()],
            display: 99,
            x11_dir: "/tmp/.X11-unix".into(),
            instance: 1,
            profile: "/etc/cyclops-phd2/PHDGuidingV2".into(),
            solve: vec!["/usr/bin/cyclops-solve".into()],
            frames: "/usr/share/cyclops-phd2/frames.txt".into(),
            vcgencmd: vec!["/usr/bin/vcgencmd".into(), "get_throttled".into()],
            system: System::new("/"),
            proc_root: "/".into(),
            drop_caches: true,
            calm: Duration::from_secs(60),
            loop_time: Duration::from_secs(15 * 60),
            guide_time: Duration::from_secs(20 * 60),
            exposure_ms: 1000,
            ready_timeout: Duration::from_secs(300),
            calibration_timeout: Duration::from_secs(600),
            connect_timeout: Duration::from_secs(120),
            sample_every: Duration::from_secs(1),
            lang: "C.UTF-8".into(),
        }
    }

    pub fn port(&self) -> u16 {
        (4400 + self.instance - 1) as u16
    }
}

/// How a scenario ended.
#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    Ok,
    Failed(String),
}

impl Outcome {
    pub fn text(&self) -> String {
        match self {
            Outcome::Ok => "ok".into(),
            Outcome::Failed(why) => format!("failed: {why}"),
        }
    }
}

type Shared<T> = Arc<Mutex<T>>;

/// What [`Run::pump`] hands each event to: `Some` ends the wait with it.
type OnEvent<'f> = dyn FnMut(&Event, &mut Run<'_>) -> Option<Result<(), String>> + 'f;

fn append(file: &Shared<File>, line: &str) {
    if let Ok(mut f) = file.lock() {
        let _ = writeln!(f, "{line}");
    }
}

/// Sends `signal` (`TERM`, `KILL`) to `pid` with kill(1): std has no other way without unsafe.
fn signal(pid: u32, signal: &str) {
    let _ = Command::new("kill")
        .arg(format!("-{signal}"))
        .arg(pid.to_string())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}

/// Waits for `child` to end until `patience` is spent; whether it ended.
fn wait_for(child: &mut Child, patience: Duration) -> bool {
    let deadline = Instant::now() + patience;
    loop {
        if let Ok(Some(_)) = child.try_wait() {
            return true;
        }
        if Instant::now() >= deadline {
            return false;
        }
        thread::sleep(Duration::from_millis(100));
    }
}

/// Stops `child`: TERM, then KILL after `patience`.
fn stop(child: &mut Child, patience: Duration) {
    if let Ok(Some(_)) = child.try_wait() {
        return;
    }
    signal(child.id(), "TERM");
    if !wait_for(child, patience) {
        let _ = child.kill();
        let _ = child.wait();
    }
}

fn command(argv: &[String]) -> io::Result<Command> {
    let (program, args) = argv
        .split_first()
        .ok_or_else(|| io::Error::other("an empty command"))?;
    let mut c = Command::new(program);
    c.args(args);
    Ok(c)
}

fn log_file(path: &Path) -> io::Result<(Stdio, Stdio)> {
    let file = File::create(path)?;
    Ok((Stdio::from(file.try_clone()?), Stdio::from(file)))
}

/// What the scenario carries while it runs.
struct Run<'a> {
    config: &'a Config,
    kind: Kind,
    dir: &'a Path,
    started: Instant,
    sampler: Sampler,
    facts: Vec<String>,
    xvfb: Option<Child>,
    phd2: Option<Child>,
    client: Option<Client>,
    solver: Option<Solver>,
    events_file: Shared<File>,
}

impl Run<'_> {
    fn phase(&self, phase: &str) {
        self.sampler.set_phase(phase);
    }

    fn fact(&mut self, fact: String) {
        self.facts.push(fact);
    }

    fn client(&mut self) -> Result<&mut Client, String> {
        self.client
            .as_mut()
            .ok_or_else(|| "no connection to PHD2".to_owned())
    }

    fn call(&mut self, method: &str, params: Value, timeout: Duration) -> Result<Value, String> {
        self.client()?
            .call(method, params, timeout)
            .map_err(|e| format!("{method}: {e}"))
    }

    /// Reads events until `until`, handing each to `on`; `on` returning `Some` ends the wait
    /// with it. A broken connection ends it with an error.
    fn pump(&mut self, until: Instant, on: &mut OnEvent<'_>) -> Option<Result<(), String>> {
        loop {
            let now = Instant::now();
            if now >= until {
                return None;
            }
            let step = until.min(now + Duration::from_millis(500));
            let event = match self.client() {
                Ok(c) => c.next_event(step),
                Err(e) => return Some(Err(e)),
            };
            match event {
                Ok(Some(event)) => {
                    if let Some(end) = on(&event, self) {
                        return Some(end);
                    }
                }
                Ok(None) => {}
                Err(e) => return Some(Err(format!("PHD2's connection: {e}"))),
            }
            if let Some(Ok(Some(status))) = self.phd2.as_mut().map(Child::try_wait) {
                return Some(Err(format!("PHD2 ended by itself ({status})")));
            }
        }
    }

    fn start_xvfb(&mut self) -> Result<(), String> {
        let socket = self
            .config
            .x11_dir
            .join(format!("X{}", self.config.display));
        if socket.exists() {
            return Err(format!(
                "{} exists: display :{} is taken (another X server, or one left behind)",
                socket.display(),
                self.config.display
            ));
        }
        let (out, err) = log_file(&self.dir.join("xvfb.log")).map_err(|e| e.to_string())?;
        let mut c = command(&self.config.xvfb).map_err(|e| e.to_string())?;
        c.arg(format!(":{}", self.config.display))
            .args([
                "-screen",
                "0",
                "1024x768x24",
                "-nolisten",
                "tcp",
                "-noreset",
            ])
            .stdin(Stdio::null())
            .stdout(out)
            .stderr(err);
        let child = c.spawn().map_err(|e| format!("Xvfb: {e}"))?;
        self.sampler.watch(Watched::Xvfb, child.id());
        self.xvfb = Some(child);
        let deadline = Instant::now() + self.config.ready_timeout;
        while !socket.exists() {
            if let Some(Ok(Some(status))) = self.xvfb.as_mut().map(Child::try_wait) {
                return Err(format!("Xvfb ended at start ({status}): see xvfb.log"));
            }
            if Instant::now() >= deadline {
                return Err(format!(
                    "Xvfb did not open {} in {:?}",
                    socket.display(),
                    self.config.ready_timeout
                ));
            }
            thread::sleep(Duration::from_millis(100));
        }
        self.fact(format!(
            "xvfb ready_s={:.1} display=:{}",
            self.started.elapsed().as_secs_f64(),
            self.config.display
        ));
        Ok(())
    }

    fn start_phd2(&mut self) -> Result<(), String> {
        let home = self.dir.join("home");
        fs::create_dir_all(&home).map_err(|e| e.to_string())?;
        fs::copy(&self.config.profile, home.join(".PHDGuidingV2"))
            .map_err(|e| format!("the profile {}: {e}", self.config.profile.display()))?;
        let (out, err) = log_file(&self.dir.join("phd2.log")).map_err(|e| e.to_string())?;
        let mut c = command(&self.config.phd2).map_err(|e| e.to_string())?;
        c.arg("-i")
            .arg(self.config.instance.to_string())
            .env("HOME", &home)
            .env("DISPLAY", format!(":{}", self.config.display))
            .env("GDK_BACKEND", "x11")
            .env("NO_AT_BRIDGE", "1")
            .env("LANG", &self.config.lang)
            .env_remove("LC_ALL")
            .stdin(Stdio::null())
            .stdout(out)
            .stderr(err);
        let start = Instant::now();
        let child = c.spawn().map_err(|e| format!("PHD2: {e}"))?;
        self.sampler.watch(Watched::Phd2, child.id());
        self.phd2 = Some(child);
        let address = SocketAddr::from(([127, 0, 0, 1], self.config.port()));
        let started = self.started;
        let file = Arc::clone(&self.events_file);
        let journal: rpc::Journal = Box::new(move |direction, at, line| {
            let way = if direction == '>' { "out" } else { "in" };
            append(
                &file,
                &format!(
                    "t_s={:.3} {way} {line}",
                    at.duration_since(started).as_secs_f64()
                ),
            );
        });
        let client = Client::connect(address, self.config.ready_timeout, journal)
            .map_err(|e| format!("PHD2's API on {address}: {e}"))?;
        self.client = Some(client);
        self.fact(format!(
            "phd2 ready_s={:.1} port={}",
            start.elapsed().as_secs_f64(),
            self.config.port()
        ));
        Ok(())
    }

    /// The profile's equipment, connected, and the exposure set.
    fn equipment(&mut self) -> Result<(), String> {
        let t = Duration::from_secs(30);
        let profile = self.call("get_profile", Value::Null, t)?;
        let equipment = self.call("get_current_equipment", Value::Null, t)?;
        let name = |what: &str| {
            equipment
                .get(what)
                .and_then(|d| d.get("name"))
                .and_then(Value::as_str)
                .unwrap_or("none")
                .to_owned()
        };
        let (camera, mount) = (name("camera"), name("mount"));
        self.fact(format!(
            "profile name={} camera={} mount={}",
            crate::kv::quote(
                profile
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or("none")
            ),
            crate::kv::quote(&camera),
            crate::kv::quote(&mount)
        ));
        // The names the API gives (PHD2's own Name()), not the profile's menu choices:
        // "Simulator" (gear_simulator.cpp), "On Camera" (scope_oncamera.cpp:42) for the
        // "On-camera" of the profile.
        if camera != "Simulator" || mount != "On Camera" {
            return Err(format!(
                "the profile's equipment is camera '{camera}', mount '{mount}', not Simulator and On Camera"
            ));
        }
        let connect = Instant::now();
        self.call(
            "set_connected",
            Value::Array(vec![Value::from(true)]),
            self.config.connect_timeout,
        )?;
        self.call(
            "set_exposure",
            Value::Array(vec![Value::from(i64::from(self.config.exposure_ms))]),
            t,
        )?;
        self.fact(format!(
            "equipment connected_s={:.1} exposure_ms={}",
            connect.elapsed().as_secs_f64(),
            self.config.exposure_ms
        ));
        Ok(())
    }

    /// The frame's size, as PHD2 says it once frames come (before the first, it says 0x0).
    fn frame_size(&mut self) {
        let size = self
            .call(
                "get_camera_frame_size",
                Value::Null,
                Duration::from_secs(30),
            )
            .ok()
            .and_then(|size| {
                size.as_array().map(|s| {
                    s.iter()
                        .map(|v| format!("{}", v.as_f64().unwrap_or(f64::NAN)))
                        .collect::<Vec<_>>()
                        .join("x")
                })
            })
            .unwrap_or_else(|| "none".into());
        self.fact(format!("camera frame={size}"));
    }

    fn looping(&mut self) -> Result<(), String> {
        self.call("loop", Value::Null, Duration::from_secs(30))?;
        self.phase("looping");
        let until = Instant::now() + self.config.loop_time;
        let mut frames = 0usize;
        let end = self.pump(until, &mut |event, _| {
            match event.name.as_str() {
                "LoopingExposures" => frames += 1,
                "LoopingExposuresStopped" => return Some(Err("the loop stopped by itself".into())),
                _ => {}
            }
            None
        });
        self.fact(format!("looping frames={frames}"));
        self.frame_size();
        if let Some(Err(e)) = end {
            return Err(e);
        }
        if frames == 0 {
            return Err("no LoopingExposures while looping".into());
        }
        Ok(())
    }

    fn guiding(&mut self) -> Result<(), String> {
        let settle = Value::object([
            ("pixels", Value::from(1.5)),
            ("time", Value::from(10_i64)),
            ("timeout", Value::from(120_i64)),
        ]);
        let calibrating = Instant::now();
        self.phase("calibrating");
        self.call(
            "guide",
            Value::object([("settle", settle), ("recalibrate", Value::from(true))]),
            Duration::from_secs(30),
        )?;
        let mut calibrated = None;
        let started = self.pump(
            Instant::now() + self.config.calibration_timeout,
            &mut |event, run| {
                match event.name.as_str() {
                    "CalibrationComplete" => calibrated = Some(calibrating.elapsed().as_secs_f64()),
                    "CalibrationFailed" => {
                        return Some(Err(format!(
                            "CalibrationFailed: {}",
                            event.text("Reason").unwrap_or("no reason")
                        )));
                    }
                    "StartGuiding" => {
                        run.phase("guiding");
                        return Some(Ok(()));
                    }
                    _ => {}
                }
                None
            },
        );
        match started {
            Some(Ok(())) => {}
            Some(Err(e)) => return Err(format!("guiding not established: {e}")),
            None => {
                return Err(format!(
                    "guiding not established: no StartGuiding in {:?}",
                    self.config.calibration_timeout
                ));
            }
        }
        self.fact(format!(
            "calibration calibration_s={} start_guiding_s={:.1}",
            calibrated.map_or("none".into(), |s| format!("{s:.1}")),
            calibrating.elapsed().as_secs_f64()
        ));
        let until = Instant::now() + self.config.guide_time;
        let (mut steps, mut lost, mut settled) = (0usize, 0usize, String::from("none"));
        let end = self.pump(until, &mut |event, _| {
            match event.name.as_str() {
                "GuideStep" => steps += 1,
                "StarLost" => lost += 1,
                "SettleDone" => {
                    settled = match event.number("Status") {
                        Some(0.0) => "ok".into(),
                        _ => crate::kv::quote(event.text("Error").unwrap_or("failed")),
                    };
                }
                "GuidingStopped" | "LoopingExposuresStopped" => {
                    return Some(Err(format!("{} while guiding", event.name)));
                }
                _ => {}
            }
            None
        });
        self.fact(format!(
            "guiding guide_steps={steps} star_lost={lost} settle={settled}"
        ));
        self.frame_size();
        if let Some(Err(e)) = end {
            return Err(e);
        }
        if steps == 0 {
            return Err("guiding not established: no GuideStep".into());
        }
        Ok(())
    }

    fn body(&mut self) -> Result<(), String> {
        self.phase("start");
        self.start_xvfb()?;
        self.start_phd2()?;
        self.equipment()?;
        match self.kind {
            Kind::Loop => self.looping(),
            Kind::Guide => self.guiding(),
            Kind::GuideSolve => {
                let solver = solver::start(
                    &self.config.solve,
                    &self.config.frames,
                    self.dir,
                    self.started,
                )?;
                self.sampler.watch(Watched::Solve, solver.pid());
                self.solver = Some(solver);
                self.guiding()
            }
        }
    }

    /// Stops everything, whatever state it is in.
    fn stop(&mut self) {
        self.phase("stop");
        // PHD2 is given 30 s to end once it accepted `shutdown`; otherwise TERM, then KILL.
        let mut asked = false;
        if self.client.is_some() {
            if self
                .call("stop_capture", Value::Null, Duration::from_secs(10))
                .is_ok()
            {
                // The capture stops after the exposure under way: PHD2 is not asked to quit
                // while it captures (the profile also says not to confirm it).
                let until = Instant::now() + Duration::from_secs(60);
                while Instant::now() < until {
                    match self.call("get_app_state", Value::Null, Duration::from_secs(10)) {
                        Ok(state) if state.as_str() == Some("Stopped") => break,
                        Ok(_) => thread::sleep(Duration::from_millis(500)),
                        Err(_) => break,
                    }
                }
            }
            asked = self
                .call("shutdown", Value::Null, Duration::from_secs(10))
                .is_ok();
        }
        self.client = None;
        if let Some(mut phd2) = self.phd2.take() {
            let ended = asked && wait_for(&mut phd2, Duration::from_secs(30));
            if !ended {
                self.facts.push(format!(
                    "phd2 shutdown={}",
                    if asked { "killed" } else { "terminated" }
                ));
                stop(&mut phd2, Duration::from_secs(10));
            }
        }
        if let Some(solver) = self.solver.take() {
            solver.stop();
        }
        if let Some(mut xvfb) = self.xvfb.take() {
            stop(&mut xvfb, Duration::from_secs(10));
        }
    }
}

/// Drops the page cache, as the protocol does before each scenario; whether it could.
fn drop_caches(proc_root: &Path) -> bool {
    let _ = Command::new("sync").status();
    fs::write(proc_root.join("proc/sys/vm/drop_caches"), "3\n").is_ok()
}

/// Plays `kind` in `dir` (created), and writes its summary there; its outcome and summary.
pub fn play(config: &Config, kind: Kind, dir: &Path) -> io::Result<(Outcome, String)> {
    fs::create_dir_all(dir)?;
    let started = Instant::now();
    let samples = File::create(dir.join("samples.txt"))?;
    let events_file = Arc::new(Mutex::new(File::create(dir.join("events.txt"))?));
    let sampler = Sampler::start(
        config.proc_root.clone(),
        config.system.clone(),
        config.vcgencmd.clone(),
        config.sample_every,
        samples,
        started,
    );
    let mut facts = vec![format!(
        "plan kind={} exposure_ms={}",
        kind.name(),
        config.exposure_ms
    )];
    if config.drop_caches {
        facts.push(format!(
            "calm drop_caches={}",
            if drop_caches(&config.proc_root) {
                "yes"
            } else {
                "refused"
            }
        ));
    }
    sampler.set_phase("calm");
    thread::sleep(config.calm);
    let mut run = Run {
        config,
        kind,
        dir,
        started,
        sampler,
        facts,
        xvfb: None,
        phd2: None,
        client: None,
        solver: None,
        events_file,
    };
    let outcome = match run.body() {
        Ok(()) => Outcome::Ok,
        Err(why) => Outcome::Failed(why),
    };
    run.stop();
    // A few samples after the stop: what PHD2 gives back.
    thread::sleep(config.sample_every * 3);
    let Run { sampler, facts, .. } = run;
    sampler.finish();
    let mut facts = facts;
    facts.push(format!(
        "duration duration_s={:.0}",
        started.elapsed().as_secs_f64()
    ));
    fs::write(dir.join("facts.txt"), facts.join("\n") + "\n")?;
    let read = |name: &str| fs::read_to_string(dir.join(name)).unwrap_or_default();
    let text = summary::summarize(&summary::Recorded {
        scenario: kind.name(),
        outcome: &outcome.text(),
        samples: &read("samples.txt"),
        events: &read("events.txt"),
        solve: &read("solve.txt"),
        exposure_s: f64::from(config.exposure_ms) / 1000.0,
        facts: &facts,
    });
    let mut file = OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(true)
        .open(dir.join("summary.txt"))?;
    file.write_all(text.as_bytes())?;
    file.sync_all()?;
    Ok((outcome, text))
}

/// The directory of a scenario under a run's.
pub fn dir(run: &Path, kind: Kind) -> PathBuf {
    run.join(kind.name())
}
