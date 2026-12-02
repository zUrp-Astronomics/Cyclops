// SOURCE: cyclops — 4_Firmware/supervisor/src/config.rs, the supervisor's configuration
// AUTHOR: engineer
// DATE: 2026-10-21
// STATUS: active

//! **The configuration**, a JSON object read once at start and validated as it is read: a field
//! unknown, a value out of its domain, two processes of the same name, a process given the
//! supervisor's own two arguments in its configuration, a fallback that names a process unknown or
//! replaces one by itself — each is refused with the reason, and the supervisor does not start
//! (`7_Docs/contrat-superviseur.md` § 2, § 7).

use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::Deserialize;

use crate::watchdog::{MAX_TIMEOUT, MIN_TIMEOUT, WatchdogConfig};

/// The supervisor's arguments to a process that beats (contract § 3).
pub const ARG_SUPERVISOR: &str = "--supervisor";
/// The period of its heartbeat, in milliseconds (contract § 3).
pub const ARG_HEARTBEAT_MS: &str = "--heartbeat-ms";

/// The configuration, validated.
#[derive(Clone, Debug, PartialEq)]
pub struct Config {
    /// The supervisor's datagram socket, where the heartbeats arrive.
    pub socket: PathBuf,
    /// The system journal's socket (BusyBox's syslogd: `/dev/log`).
    pub journal: PathBuf,
    /// The periods without a heartbeat after which a process is frozen.
    pub frozen_after_periods: u32,
    /// Between SIGTERM and SIGKILL.
    pub stop_grace: Duration,
    /// The first restart's delay; it doubles at each run shorter than `stable`.
    pub restart_first: Duration,
    /// The restart's delay at most.
    pub restart_max: Duration,
    /// A run at least this long resets the backoff.
    pub stable: Duration,
    /// This many runs in a row shorter than `stable`: the process does not hold.
    pub unstable_after: u32,
    /// The period of the counters' report, when they have changed.
    pub report: Duration,
    /// The processes, in the order of the file.
    pub processes: Vec<Process>,
    /// The hardware watchdog the loop feeds; none: no watchdog is opened (contract § 10).
    pub watchdog: Option<WatchdogConfig>,
}

/// One process.
#[derive(Clone, Debug, PartialEq)]
pub struct Process {
    /// Its name: the `publisher` its heartbeats announce.
    pub name: String,
    /// The program, a path.
    pub program: PathBuf,
    /// Its arguments, before the supervisor's.
    pub args: Vec<String>,
    /// The period of its heartbeat; none: it does not beat, and only its death is watched.
    pub heartbeat: Option<Duration>,
    /// What replaces it once it does not hold; none: it is started again for ever (contract § 7).
    pub fallback: Option<Fallback>,
    /// In reserve: a fallback's replacement, not started until that fallback is (contract § 7).
    pub reserve: bool,
}

/// A process's fallback (contract § 7): once it does not hold, it and `stop` are stopped for good,
/// then `start` is started, once every one of them is dead and reaped. Indices into
/// [`Config::processes`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fallback {
    /// Stopped for good with the process that declares it: not that one, which always is.
    pub stop: Vec<usize>,
    /// Started once the process and `stop` are reaped, each held in reserve until then.
    pub start: Vec<usize>,
}

impl Process {
    /// Its arguments, the supervisor's two appended if it beats.
    pub fn command_args(&self, socket: &Path) -> Vec<String> {
        let mut args = self.args.clone();
        if let Some(period) = self.heartbeat {
            args.push(ARG_SUPERVISOR.to_string());
            args.push(socket.display().to_string());
            args.push(ARG_HEARTBEAT_MS.to_string());
            args.push(period.as_millis().to_string());
        }
        args
    }

    /// How long without a heartbeat makes it frozen; none if it does not beat.
    pub fn frozen_after(&self, periods: u32) -> Option<Duration> {
        self.heartbeat.map(|period| period * periods)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    socket: PathBuf,
    #[serde(default = "default_journal")]
    journal: PathBuf,
    #[serde(default = "default_frozen_after_periods")]
    frozen_after_periods: u32,
    #[serde(default = "default_stop_grace_ms")]
    stop_grace_ms: u64,
    #[serde(default = "default_restart_first_ms")]
    restart_first_ms: u64,
    #[serde(default = "default_restart_max_ms")]
    restart_max_ms: u64,
    #[serde(default = "default_stable_ms")]
    stable_ms: u64,
    #[serde(default = "default_unstable_after")]
    unstable_after: u32,
    #[serde(default = "default_report_ms")]
    report_ms: u64,
    processes: Vec<ProcessFile>,
    #[serde(default)]
    watchdog: Option<WatchdogFile>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WatchdogFile {
    device: PathBuf,
    timeout_s: u64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ProcessFile {
    name: String,
    program: PathBuf,
    #[serde(default)]
    args: Vec<String>,
    heartbeat_ms: Option<u64>,
    #[serde(default)]
    fallback: Option<FallbackFile>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FallbackFile {
    #[serde(default)]
    stop: Vec<String>,
    start: Vec<String>,
}

fn default_journal() -> PathBuf {
    PathBuf::from("/dev/log")
}
fn default_frozen_after_periods() -> u32 {
    3
}
fn default_stop_grace_ms() -> u64 {
    2_000
}
fn default_restart_first_ms() -> u64 {
    1_000
}
fn default_restart_max_ms() -> u64 {
    60_000
}
fn default_stable_ms() -> u64 {
    60_000
}
fn default_unstable_after() -> u32 {
    5
}
fn default_report_ms() -> u64 {
    60_000
}

/// The longest duration a field takes: a day. Above it a value is a mistake, and the products of
/// the durations (a period by the periods, a delay doubled) stay far from any overflow.
const MAX_MS: u64 = 86_400_000;

impl Config {
    /// Reads the configuration at `path`.
    pub fn read(path: &Path) -> Result<Config, String> {
        let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
        Config::parse(&bytes).map_err(|e| format!("{}: {e}", path.display()))
    }

    /// Decodes and validates a configuration.
    pub fn parse(bytes: &[u8]) -> Result<Config, String> {
        let file: File = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
        let ms = |field: &str, value: u64| -> Result<Duration, String> {
            if value == 0 || value > MAX_MS {
                return Err(format!("{field}: {value} is not in 1..={MAX_MS} ms"));
            }
            Ok(Duration::from_millis(value))
        };
        if file.frozen_after_periods == 0 || file.frozen_after_periods > 100 {
            return Err(format!(
                "frozen_after_periods: {} is not in 1..=100",
                file.frozen_after_periods
            ));
        }
        if file.unstable_after == 0 {
            return Err("unstable_after: 0 is not at least 1".to_string());
        }
        let restart_first = ms("restart_first_ms", file.restart_first_ms)?;
        let restart_max = ms("restart_max_ms", file.restart_max_ms)?;
        if restart_max < restart_first {
            return Err(format!(
                "restart_max_ms: {} is shorter than restart_first_ms, {}",
                file.restart_max_ms, file.restart_first_ms
            ));
        }
        if file.processes.is_empty() {
            return Err("processes: none to supervise".to_string());
        }
        let mut processes: Vec<Process> = Vec::with_capacity(file.processes.len());
        let mut fallbacks: Vec<Option<FallbackFile>> = Vec::with_capacity(file.processes.len());
        for p in file.processes {
            if p.name.is_empty() {
                return Err("processes: a name is empty".to_string());
            }
            if processes.iter().any(|q| q.name == p.name) {
                return Err(format!(
                    "processes: two are named {:?}: a heartbeat would not say which",
                    p.name
                ));
            }
            if p.program.as_os_str().is_empty() {
                return Err(format!("processes {:?}: the program is empty", p.name));
            }
            let heartbeat = match p.heartbeat_ms {
                Some(v) => Some(ms(&format!("processes {:?}: heartbeat_ms", p.name), v)?),
                None => None,
            };
            if let Some(arg) = p
                .args
                .iter()
                .find(|a| *a == ARG_SUPERVISOR || *a == ARG_HEARTBEAT_MS)
            {
                return Err(format!(
                    "processes {:?}: {arg} is the supervisor's to give, not the configuration's",
                    p.name
                ));
            }
            processes.push(Process {
                name: p.name,
                program: p.program,
                args: p.args,
                heartbeat,
                fallback: None,
                reserve: false,
            });
            fallbacks.push(p.fallback);
        }
        resolve_fallbacks(&mut processes, fallbacks)?;
        let watchdog = match file.watchdog {
            None => None,
            Some(w) => {
                if w.device.as_os_str().is_empty() {
                    return Err("watchdog: the device is empty".to_string());
                }
                let (min, max) = (MIN_TIMEOUT.as_secs(), MAX_TIMEOUT.as_secs());
                if w.timeout_s < min || w.timeout_s > max {
                    return Err(format!(
                        "watchdog: timeout_s: {} is not in {min}..={max} s (at least 40 turns of the loop)",
                        w.timeout_s
                    ));
                }
                Some(WatchdogConfig {
                    device: w.device,
                    timeout: Duration::from_secs(w.timeout_s),
                })
            }
        };
        Ok(Config {
            socket: file.socket,
            journal: file.journal,
            frozen_after_periods: file.frozen_after_periods,
            stop_grace: ms("stop_grace_ms", file.stop_grace_ms)?,
            restart_first,
            restart_max,
            stable: ms("stable_ms", file.stable_ms)?,
            unstable_after: file.unstable_after,
            report: ms("report_ms", file.report_ms)?,
            processes,
            watchdog,
        })
    }

    /// The processes `i`'s fallback stops: `i` itself, then its `stop`; none if it declares none.
    pub fn replaced(&self, i: usize) -> Vec<usize> {
        match &self.processes[i].fallback {
            None => Vec::new(),
            Some(f) => std::iter::once(i).chain(f.stop.iter().copied()).collect(),
        }
    }

    /// The names of the processes `indices`, joined.
    pub fn names(&self, indices: &[usize]) -> String {
        indices
            .iter()
            .map(|&i| self.processes[i].name.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    }

    /// The delay before the restart that follows `failures` runs in a row shorter than `stable`
    /// (at least 1): `restart_first` doubled at each, `restart_max` at most.
    pub fn backoff(&self, failures: u32) -> Duration {
        let doublings = failures.saturating_sub(1).min(31);
        self.restart_first
            .saturating_mul(1u32 << doublings)
            .min(self.restart_max)
    }
}

/// Resolves each fallback's names into indices, and refuses the fallbacks the supervisor could not
/// keep to their word: a name unknown or repeated, a process replaced by itself, an empty `start`,
/// a replacement that two fallbacks start, that a fallback stops, or that declares one itself — a
/// reserve is started by one fallback, once, and never stopped but by the supervisor's own stop.
fn resolve_fallbacks(
    processes: &mut [Process],
    files: Vec<Option<FallbackFile>>,
) -> Result<(), String> {
    let index = |processes: &[Process], who: &str, list: &str, name: &str| {
        processes
            .iter()
            .position(|p| p.name == name)
            .ok_or_else(|| {
                format!("processes {who:?}: fallback: {list}: {name:?} is not a process of the configuration")
            })
    };
    let mut resolved: Vec<Option<Fallback>> = Vec::with_capacity(files.len());
    for (i, file) in files.into_iter().enumerate() {
        let Some(f) = file else {
            resolved.push(None);
            continue;
        };
        let who = processes[i].name.clone();
        if f.start.is_empty() {
            return Err(format!(
                "processes {who:?}: fallback: start: none — a fallback that starts nothing gives up, and the supervisor never does"
            ));
        }
        let mut stop = Vec::with_capacity(f.stop.len());
        for name in &f.stop {
            let j = index(processes, &who, "stop", name)?;
            if j == i {
                return Err(format!(
                    "processes {who:?}: fallback: stop: {name:?} is the process that declares it, always stopped"
                ));
            }
            if stop.contains(&j) {
                return Err(format!("processes {who:?}: fallback: stop: {name:?} twice"));
            }
            stop.push(j);
        }
        let mut start = Vec::with_capacity(f.start.len());
        for name in &f.start {
            let j = index(processes, &who, "start", name)?;
            if j == i || stop.contains(&j) {
                return Err(format!(
                    "processes {who:?}: fallback: start: {name:?} is one it stops: a process replaced by itself"
                ));
            }
            if start.contains(&j) {
                return Err(format!(
                    "processes {who:?}: fallback: start: {name:?} twice"
                ));
            }
            start.push(j);
        }
        resolved.push(Some(Fallback { stop, start }));
    }
    for (i, f) in resolved.iter().enumerate() {
        let Some(f) = f else { continue };
        for &j in &f.start {
            let name = &processes[j].name;
            if processes[j].reserve {
                return Err(format!(
                    "processes {name:?}: started by two fallbacks: a reserve is started once"
                ));
            }
            processes[j].reserve = true;
            if resolved[j].is_some() {
                return Err(format!(
                    "processes {name:?}: a fallback's replacement declares a fallback itself: the fallback is the last one"
                ));
            }
            if let Some(k) = (0..resolved.len())
                .find(|&k| resolved[k].as_ref().is_some_and(|g| g.stop.contains(&j)))
            {
                return Err(format!(
                    "processes {name:?}: the replacement of {:?}'s fallback is one {:?}'s fallback stops",
                    processes[i].name, processes[k].name
                ));
            }
        }
    }
    for (p, f) in processes.iter_mut().zip(resolved) {
        p.fallback = f;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(text: &str) -> Result<Config, String> {
        Config::parse(text.as_bytes())
    }

    const MINIMAL: &str = r#"{"socket": "/run/s.sock", "processes": [
        {"name": "liaison", "program": "/usr/bin/cyclops-liaison", "args": ["--serial", "/dev/ttyAMA0"],
         "heartbeat_ms": 1000},
        {"name": "lx200", "program": "/usr/bin/cyclops-lx200"}]}"#;

    #[test]
    fn the_defaults_are_those_of_the_contract() {
        let cfg = parse(MINIMAL).unwrap();
        assert_eq!(cfg.journal, PathBuf::from("/dev/log"));
        assert_eq!(cfg.frozen_after_periods, 3);
        assert_eq!(cfg.stop_grace, Duration::from_secs(2));
        assert_eq!(cfg.restart_first, Duration::from_secs(1));
        assert_eq!(cfg.restart_max, Duration::from_secs(60));
        assert_eq!(cfg.stable, Duration::from_secs(60));
        assert_eq!(cfg.unstable_after, 5);
        assert_eq!(cfg.report, Duration::from_secs(60));
        assert_eq!(cfg.processes.len(), 2);
        assert_eq!(cfg.processes[1].heartbeat, None);
        assert_eq!(cfg.watchdog, None, "no watchdog unless one is named");
    }

    #[test]
    fn a_watchdog_named_is_its_device_and_its_timeout() {
        let text = MINIMAL.replacen(
            r#"{"socket""#,
            r#"{"watchdog": {"device": "/dev/watchdog0", "timeout_s": 15}, "socket""#,
            1,
        );
        let cfg = parse(&text).unwrap();
        assert_eq!(
            cfg.watchdog,
            Some(WatchdogConfig {
                device: PathBuf::from("/dev/watchdog0"),
                timeout: Duration::from_secs(15)
            })
        );
        for (seconds, ok) in [(1, false), (2, true), (3600, true), (3601, false)] {
            let text = format!(
                r#"{{"socket": "/s", "watchdog": {{"device": "/w", "timeout_s": {seconds}}}, "processes": [{{"name": "a", "program": "/a"}}]}}"#
            );
            assert_eq!(parse(&text).is_ok(), ok, "{seconds} s");
        }
    }

    #[test]
    fn a_process_that_beats_is_given_the_two_arguments_after_its_own_and_one_that_does_not_none() {
        let cfg = parse(MINIMAL).unwrap();
        let socket = Path::new("/run/s.sock");
        assert_eq!(
            cfg.processes[0].command_args(socket),
            [
                "--serial",
                "/dev/ttyAMA0",
                "--supervisor",
                "/run/s.sock",
                "--heartbeat-ms",
                "1000"
            ]
        );
        assert!(cfg.processes[1].command_args(socket).is_empty());
        assert_eq!(
            cfg.processes[0].frozen_after(3),
            Some(Duration::from_secs(3))
        );
        assert_eq!(cfg.processes[1].frozen_after(3), None);
    }

    /// The product image's configuration, as the card's supervisor reads it at boot: refused, it
    /// would start nothing.
    #[test]
    fn the_product_images_configuration_is_accepted() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../image/br2-external/board/zero2w-ost/overlay/etc/cyclops/supervisor.json");
        let cfg = Config::read(&path).unwrap();
        assert_eq!(
            cfg.watchdog,
            Some(WatchdogConfig {
                device: PathBuf::from("/dev/watchdog0"),
                timeout: Duration::from_secs(15)
            })
        );
        let names: Vec<&str> = cfg.processes.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["liaison", "collector", "shc", "shc-serial"]);
        // The fallback: the liaison and the hand controller of the relay, then the hand
        // controller alone on the UART, in reserve until then.
        assert_eq!(cfg.names(&cfg.replaced(0)), "liaison, shc");
        assert_eq!(cfg.processes[0].fallback.as_ref().unwrap().start, [3]);
        let reserve: Vec<bool> = cfg.processes.iter().map(|p| p.reserve).collect();
        assert_eq!(reserve, [false, false, false, true]);
        assert!(
            cfg.processes[3]
                .args
                .windows(2)
                .any(|w| w == ["--serial", "/dev/ttyAMA0"])
        );
    }

    /// A fallback: its names resolved, its replacement held in reserve, the others not.
    #[test]
    fn a_fallback_names_what_it_stops_and_what_it_starts() {
        let cfg = parse(
            r#"{"socket": "/s", "processes": [
            {"name": "liaison", "program": "/l", "heartbeat_ms": 1000,
             "fallback": {"stop": ["shc"], "start": ["shc-serial"]}},
            {"name": "collector", "program": "/c"},
            {"name": "shc", "program": "/h"},
            {"name": "shc-serial", "program": "/h", "args": ["--serial", "/dev/ttyAMA0"]}]}"#,
        )
        .unwrap();
        assert_eq!(
            cfg.processes[0].fallback,
            Some(Fallback {
                stop: vec![2],
                start: vec![3]
            })
        );
        let reserve: Vec<bool> = cfg.processes.iter().map(|p| p.reserve).collect();
        assert_eq!(reserve, [false, false, false, true]);
        assert!(cfg.processes[1..].iter().all(|p| p.fallback.is_none()));
        assert_eq!(cfg.replaced(0), [0, 2]);
        assert_eq!(cfg.names(&cfg.replaced(0)), "liaison, shc");
        assert!(cfg.replaced(1).is_empty());
        // `stop` may be left out: the process that declares it is stopped alone.
        let cfg = parse(
            r#"{"socket": "/s", "processes": [{"name": "a", "program": "/a", "fallback": {"start": ["b"]}},
            {"name": "b", "program": "/b"}]}"#,
        )
        .unwrap();
        assert_eq!(cfg.replaced(0), [0]);
        assert!(cfg.processes[1].reserve);
    }

    #[test]
    fn the_backoff_doubles_from_the_first_delay_to_the_cap() {
        let cfg = parse(MINIMAL).unwrap();
        let secs: Vec<u64> = (1..=9).map(|k| cfg.backoff(k).as_secs()).collect();
        assert_eq!(secs, [1, 2, 4, 8, 16, 32, 60, 60, 60]);
        assert_eq!(cfg.backoff(u32::MAX), Duration::from_secs(60));
    }

    #[test]
    fn each_mistake_is_refused_with_its_reason() {
        let cases = [
            (r#"{"processes": []}"#, "socket"),
            (r#"{"socket": "/s", "processes": []}"#, "none to supervise"),
            (
                r#"{"socket": "/s", "colour": 1, "processes": []}"#,
                "unknown field `colour`",
            ),
            (
                r#"{"socket": "/s", "processes": [{"name": "a", "program": "/a", "beats": 1}]}"#,
                "unknown field `beats`",
            ),
            (
                r#"{"socket": "/s", "processes": [{"name": "", "program": "/a"}]}"#,
                "a name is empty",
            ),
            (
                r#"{"socket": "/s", "processes": [{"name": "a", "program": ""}]}"#,
                "the program is empty",
            ),
            (
                r#"{"socket": "/s", "processes": [{"name": "a", "program": "/a"}, {"name": "a", "program": "/b"}]}"#,
                "two are named \"a\"",
            ),
            (
                r#"{"socket": "/s", "processes": [{"name": "a", "program": "/a", "heartbeat_ms": 0}]}"#,
                "heartbeat_ms: 0 is not in",
            ),
            (
                r#"{"socket": "/s", "processes": [{"name": "a", "program": "/a", "heartbeat_ms": 100, "args": ["--supervisor", "/x"]}]}"#,
                "--supervisor is the supervisor's to give",
            ),
            (
                r#"{"socket": "/s", "processes": [{"name": "a", "program": "/a", "heartbeat_ms": 100, "args": ["--heartbeat-ms", "5"]}]}"#,
                "--heartbeat-ms is the supervisor's to give",
            ),
            (
                r#"{"socket": "/s", "processes": [{"name": "a", "program": "/a", "args": ["--supervisor", "/x"]}]}"#,
                "--supervisor is the supervisor's to give",
            ),
            (
                r#"{"socket": "/s", "frozen_after_periods": 0, "processes": [{"name": "a", "program": "/a"}]}"#,
                "frozen_after_periods: 0",
            ),
            (
                r#"{"socket": "/s", "frozen_after_periods": 101, "processes": [{"name": "a", "program": "/a"}]}"#,
                "frozen_after_periods: 101",
            ),
            (
                r#"{"socket": "/s", "unstable_after": 0, "processes": [{"name": "a", "program": "/a"}]}"#,
                "unstable_after: 0",
            ),
            (
                r#"{"socket": "/s", "stop_grace_ms": 0, "processes": [{"name": "a", "program": "/a"}]}"#,
                "stop_grace_ms: 0",
            ),
            (
                r#"{"socket": "/s", "report_ms": 86400001, "processes": [{"name": "a", "program": "/a"}]}"#,
                "report_ms: 86400001",
            ),
            (
                r#"{"socket": "/s", "restart_first_ms": 500, "restart_max_ms": 100, "processes": [{"name": "a", "program": "/a"}]}"#,
                "shorter than restart_first_ms",
            ),
            (
                r#"{"socket": "/s", "stable_ms": -1, "processes": [{"name": "a", "program": "/a"}]}"#,
                "invalid value",
            ),
            (
                r#"{"socket": "/s", "watchdog": {"device": "/dev/watchdog0"}, "processes": [{"name": "a", "program": "/a"}]}"#,
                "missing field `timeout_s`",
            ),
            (
                r#"{"socket": "/s", "watchdog": {"timeout_s": 15}, "processes": [{"name": "a", "program": "/a"}]}"#,
                "missing field `device`",
            ),
            (
                r#"{"socket": "/s", "watchdog": {"device": "/w", "timeout_s": 15, "nowayout": true}, "processes": [{"name": "a", "program": "/a"}]}"#,
                "unknown field `nowayout`",
            ),
            (
                r#"{"socket": "/s", "watchdog": {"device": "", "timeout_s": 15}, "processes": [{"name": "a", "program": "/a"}]}"#,
                "watchdog: the device is empty",
            ),
            (
                r#"{"socket": "/s", "watchdog": {"device": "/w", "timeout_s": 1}, "processes": [{"name": "a", "program": "/a"}]}"#,
                "watchdog: timeout_s: 1 is not in 2..=3600 s",
            ),
            (
                r#"{"socket": "/s", "watchdog": {"device": "/w", "timeout_s": 0}, "processes": [{"name": "a", "program": "/a"}]}"#,
                "watchdog: timeout_s: 0",
            ),
        ];
        let fallback = |fallback: &str| {
            format!(
                r#"{{"socket": "/s", "processes": [{{"name": "a", "program": "/a", "fallback": {fallback}}},
                {{"name": "b", "program": "/b"}}, {{"name": "c", "program": "/c"}}]}}"#
            )
        };
        let fallbacks = [
            (fallback(r#"{"stop": ["b"]}"#), "missing field `start`"),
            (
                fallback(r#"{"start": ["b"], "then": 1}"#),
                "unknown field `then`",
            ),
            (fallback(r#"{"start": []}"#), "fallback: start: none"),
            (
                fallback(r#"{"start": ["ghost"]}"#),
                "fallback: start: \"ghost\" is not a process of the configuration",
            ),
            (
                fallback(r#"{"stop": ["ghost"], "start": ["b"]}"#),
                "fallback: stop: \"ghost\" is not a process of the configuration",
            ),
            (
                fallback(r#"{"start": ["a"]}"#),
                "fallback: start: \"a\" is one it stops: a process replaced by itself",
            ),
            (
                fallback(r#"{"stop": ["b"], "start": ["b"]}"#),
                "fallback: start: \"b\" is one it stops: a process replaced by itself",
            ),
            (
                fallback(r#"{"stop": ["a"], "start": ["b"]}"#),
                "fallback: stop: \"a\" is the process that declares it",
            ),
            (
                fallback(r#"{"stop": ["c", "c"], "start": ["b"]}"#),
                "fallback: stop: \"c\" twice",
            ),
            (
                fallback(r#"{"start": ["b", "b"]}"#),
                "fallback: start: \"b\" twice",
            ),
            (
                r#"{"socket": "/s", "processes": [
                {"name": "a", "program": "/a", "fallback": {"start": ["c"]}},
                {"name": "b", "program": "/b", "fallback": {"start": ["c"]}},
                {"name": "c", "program": "/c"}]}"#
                    .to_string(),
                "processes \"c\": started by two fallbacks",
            ),
            (
                r#"{"socket": "/s", "processes": [
                {"name": "a", "program": "/a", "fallback": {"start": ["b"]}},
                {"name": "b", "program": "/b", "fallback": {"start": ["c"]}},
                {"name": "c", "program": "/c"}]}"#
                    .to_string(),
                "processes \"b\": a fallback's replacement declares a fallback itself",
            ),
            (
                r#"{"socket": "/s", "processes": [
                {"name": "a", "program": "/a", "fallback": {"start": ["c"]}},
                {"name": "b", "program": "/b", "fallback": {"stop": ["c"], "start": ["d"]}},
                {"name": "c", "program": "/c"}, {"name": "d", "program": "/d"}]}"#
                    .to_string(),
                "processes \"c\": the replacement of \"a\"'s fallback is one \"b\"'s fallback stops",
            ),
        ];
        let cases = cases
            .iter()
            .map(|(text, reason)| (text.to_string(), *reason))
            .chain(fallbacks);
        for (text, reason) in cases {
            let text = text.as_str();
            match parse(text) {
                Ok(cfg) => panic!("accepted: {text}: {cfg:?}"),
                Err(e) => assert!(e.contains(reason), "{text}: {e:?} does not say {reason:?}"),
            }
        }
    }
}
