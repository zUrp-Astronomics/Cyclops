//! The solver's process, `ostsolverhost`, proved apart from the states: OST launches it and takes
//! an answer of it, the report's reader sees it, OST's stop ends it.
//!
//! Since the series' L13.8 (#615), `ostsolverhost` is the only process of OST that links
//! StellarSolver: a module's worker starts it at a `findStars()` or a `solveField()`, from its own
//! executable's directory, and kills it after the answer. None of the states (a) to (e) calls
//! either — (e) measures focus's frames by their Laplacian — so none of them launches it, and this
//! check does not touch them: it starts its own OST, after them, with its log at the debug level,
//! and runs focus's loop measuring each frame by its stars (`usesharpness` off), each frame a
//! `findStars()`, each a fresh `ostsolverhost`.
//!
//! What says OST took an answer, read on OST's side, never on the solver's:
//!
//! - focus's `values.focpos`, which moves only on a frame measured by its stars, so on an answer
//!   `ok` with stars (`Focus::onLoopFrameMeasured()`);
//! - or, for a frame without stars (the simulator's camera has no catalogue in the image), the
//!   loop's warning `Focus loop - no stars found this frame`, which focus logs on every answer
//!   (`Focus::OnLoopSucessSEP()`) — but also after a request that failed without an answer: a
//!   crash, a timeout, a protocol mismatch. Every failure first logs, at the debug level,
//!   `solver request failed: <why>` (`IndiModule::findStars()`'s callback): the warning that follows
//!   one is that failure's, not an answer ([`answers`]).

use std::fs;
use std::path::Path;
use std::thread;
use std::time::{Duration, Instant};

use super::reading::{Process, Reader};
use super::states::{self, Config, Ost};
use super::ws::Client;
use crate::measure::descendants;

/// The process a module's worker starts for its stars and its solves.
pub const SOLVER_HOST: &str = "ostsolverhost";
/// Focus's loop, on a frame its answer gave no star.
pub const LOOP_ANSWER: &str = "Focus loop - no stars found this frame";
/// What every request of a module that came back without an answer logs first (debug).
pub const REQUEST_FAILED: &str = "solver request failed";
/// How long OST's stop has to end every `ostsolverhost`.
const STOP_GRACE: Duration = Duration::from_secs(30);
/// Between two dumps of the loop, which read `focpos`.
const DUMP_EVERY: Duration = Duration::from_secs(2);

/// What OST's log says of the solver's answers, in its order.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Answers {
    /// The loop's lines that followed an answer.
    pub answered: usize,
    /// The requests that failed without an answer.
    pub failed: usize,
    pub first_answer: Option<String>,
    pub first_failure: Option<String>,
}

/// Reads OST's log: a [`LOOP_ANSWER`] line is an answer, but the first after a [`REQUEST_FAILED`]
/// line, which is that failure's.
pub fn answers(log: &str) -> Answers {
    let mut out = Answers::default();
    let mut echo = false;
    for line in log.lines() {
        if line.contains(REQUEST_FAILED) {
            out.failed += 1;
            out.first_failure
                .get_or_insert_with(|| line.trim().to_owned());
            echo = true;
        } else if line.contains(LOOP_ANSWER) {
            if echo {
                echo = false;
            } else {
                out.answered += 1;
                out.first_answer
                    .get_or_insert_with(|| line.trim().to_owned());
            }
        }
    }
    out
}

/// What the check saw.
#[derive(Debug, Clone, PartialEq)]
pub struct SolverCheck {
    /// The `ostsolverhost` processes seen, every one a descendant of ostserver, by pid.
    pub launched: Vec<u32>,
    /// The first reading of one by the report's reader, named [`SOLVER_HOST`].
    pub seen: Process,
    /// What said OST took an answer.
    pub answer: String,
    pub log: Answers,
    /// The `ostsolverhost` processes alive when OST was stopped; none was left after.
    pub alive_at_stop: Vec<u32>,
}

impl SolverCheck {
    /// One line, for the build's record.
    pub fn line(&self) -> String {
        format!(
            "{SOLVER_HOST} launched by OST's focus {} times (descendants of ostserver), read as `{}` by the report's reader (PSS {} kB, RSS {} kB); OST took its answer: {}; {} request(s) failed without one; OST's stop ended it ({} alive at the stop, none after)",
            self.launched.len(),
            self.seen.name,
            self.seen
                .pss_kb
                .map_or_else(|| "?".to_owned(), |v| v.to_string()),
            self.seen
                .rss_kb
                .map_or_else(|| "?".to_owned(), |v| v.to_string()),
            self.answer,
            self.log.failed,
            self.alive_at_stop.len(),
        )
    }
}

/// The `ostsolverhost` processes under `ostserver`, read by `reader`.
fn hosts_under(reader: &Reader, proc_root: &Path, ostserver: u32) -> Vec<Process> {
    let under = descendants(&proc_root.join("proc"), ostserver);
    reader
        .processes()
        .into_iter()
        .filter(|p| p.name == SOLVER_HOST && under.contains(&p.pid))
        .collect()
}

/// The check, played in `dir` (`ostserver-solver.out`, `ost/ostserver-solver.log`): fails, saying
/// why, when OST does not launch `ostsolverhost`, takes no answer of it within
/// `config.ready_timeout`, or leaves one alive after its stop.
pub fn check(config: &Config, dir: &Path, say: &dyn Fn(&str)) -> Result<SolverCheck, String> {
    let mut config = config.clone();
    // A request that failed says so at the debug level only.
    config.log_level = 0;
    say("the solver's process: OST, focus's loop measuring each frame by its stars");
    let mut ost = states::start_ost(&config, dir, "solver")?;
    let log = dir.join("ost").join("ostserver-solver.log");
    let result = drive(&config, &mut ost, &log, say);
    let (launched, seen, answer, alive_at_stop) = match result {
        Ok(found) => found,
        Err(why) => {
            states::stop_ost(&mut ost);
            return Err(why);
        }
    };
    states::stop_ost(&mut ost);
    let reader = Reader::new(&config.proc_root);
    let left = states::wait(STOP_GRACE, || {
        let left: Vec<u32> = reader
            .processes()
            .into_iter()
            .filter(|p| p.name == SOLVER_HOST)
            .map(|p| p.pid)
            .collect();
        left.is_empty().then_some(())
    });
    if left.is_none() {
        return Err(format!(
            "{SOLVER_HOST} still lives {} s after OST's stop",
            STOP_GRACE.as_secs()
        ));
    }
    let text = fs::read(&log).unwrap_or_default();
    Ok(SolverCheck {
        launched,
        seen,
        answer,
        log: answers(&String::from_utf8_lossy(&text)),
        alive_at_stop,
    })
}

type Found = (Vec<u32>, Process, String, Vec<u32>);

fn drive(config: &Config, ost: &mut Ost, log: &Path, say: &dyn Fn(&str)) -> Result<Found, String> {
    let reader = Reader::new(&config.proc_root);
    states::wait(config.ready_timeout, || {
        if reader.listening(config.port) {
            return Some(Ok(()));
        }
        states::ended(ost).map(Err)
    })
    .unwrap_or_else(|| Err("OST's port does not listen".to_owned()))?;
    let client = states::connect_retry(config)?;
    let mut last = String::from("no dump");
    let before = states::wait(config.ready_timeout, || {
        if let Some(why) = states::ended(ost) {
            return Some(Err(why));
        }
        match client.dump(Duration::from_secs(20)) {
            Ok(dump) if states::all_modules(&dump.modules, &config.modules) => {
                Some(Ok(dump.values.first().copied().flatten()))
            }
            Ok(dump) => {
                last = format!("modules {:?}", dump.modules);
                None
            }
            Err(e) => {
                last = e;
                None
            }
        }
    })
    .unwrap_or_else(|| Err(format!("no DU with every module: {last}")))?;
    client.set_bool("Focus", "parameters", "usesharpness", false)?;
    client.set_bool("Focus", "actions", "loop", true)?;
    say("focus's loop started, its frames measured by their stars");
    let found = watch(config, ost, &reader, &client, log, before);
    let _ = client.set_bool("Focus", "actions", "abortfocus", true);
    found
}

/// Until an `ostsolverhost` was seen under ostserver and OST took an answer; then until one lives,
/// to stop OST on it.
fn watch(
    config: &Config,
    ost: &mut Ost,
    reader: &Reader,
    client: &Client,
    log: &Path,
    before: Option<f64>,
) -> Result<Found, String> {
    let pid = ost.child.id();
    let deadline = Instant::now() + config.ready_timeout;
    let mut launched: Vec<u32> = Vec::new();
    let mut seen: Option<Process> = None;
    let mut answer: Option<String> = None;
    let mut last_dump = Instant::now() - DUMP_EVERY;
    loop {
        if let Some(why) = states::ended(ost) {
            return Err(why);
        }
        let alive = hosts_under(reader, &config.proc_root, pid);
        for p in &alive {
            if !launched.contains(&p.pid) {
                launched.push(p.pid);
            }
        }
        if seen.is_none() {
            seen = alive.first().cloned();
        }
        if answer.is_none() {
            let text = fs::read(log).unwrap_or_default();
            let read = answers(&String::from_utf8_lossy(&text));
            answer = read.first_answer.map(|line| format!("its log: {line}"));
        }
        if answer.is_none() && last_dump.elapsed() >= DUMP_EVERY {
            last_dump = Instant::now();
            if let Ok(dump) = client.dump(Duration::from_secs(20))
                && let (Some(from), Some(now)) = (before, dump.values.first().copied().flatten())
                && now != from
            {
                answer = Some(format!(
                    "focus measured a frame by its stars (focpos {from} → {now})"
                ));
            }
        }
        if let (Some(seen), Some(answer)) = (&seen, &answer)
            && !alive.is_empty()
        {
            let at_stop = alive.iter().map(|p| p.pid).collect();
            return Ok((launched, seen.clone(), answer.clone(), at_stop));
        }
        if Instant::now() >= deadline {
            let text = fs::read(log).unwrap_or_default();
            let read = answers(&String::from_utf8_lossy(&text));
            return Err(format!(
                "within {} s: {SOLVER_HOST} {} under ostserver, {}; {} request(s) failed without an answer{}",
                config.ready_timeout.as_secs(),
                if launched.is_empty() {
                    "never seen"
                } else {
                    "seen"
                },
                if answer.is_some() {
                    "OST took an answer, but no live one to stop OST on"
                } else {
                    "OST took no answer of it"
                },
                read.failed,
                read.first_failure
                    .map(|l| format!(" (first: {l})"))
                    .unwrap_or_default()
            ));
        }
        thread::sleep(Duration::from_millis(100));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_loop_line_is_an_answer_but_after_a_failure() {
        let log = "\
[2026-11-23 10:00:00.000] [DEBUG] [Focus] solver request failed: solver process unresponsive
[2026-11-23 10:00:00.001] [WARNING] [Focus] Focus loop - no stars found this frame, skipping
[2026-11-23 10:00:03.000] [INFO] [Focus] something else
[2026-11-23 10:00:05.000] [WARNING] [Focus] Focus loop - no stars found this frame, skipping
[2026-11-23 10:00:07.000] [WARNING] [Focus] Focus loop - no stars found this frame, skipping
";
        let read = answers(log);
        assert_eq!(read.failed, 1);
        assert_eq!(read.answered, 2);
        assert!(
            read.first_answer
                .unwrap()
                .starts_with("[2026-11-23 10:00:05.000]")
        );
        assert!(read.first_failure.unwrap().contains("unresponsive"));
    }

    #[test]
    fn failures_alone_are_no_answer() {
        let log = "\
solver request failed: solver process crashed
Focus loop - no stars found this frame, skipping
solver request failed: solver protocol version mismatch
Focus loop - no stars found this frame, skipping
";
        let read = answers(log);
        assert_eq!((read.answered, read.failed), (0, 2));
        assert_eq!(read.first_answer, None);
        assert_eq!(answers(""), Answers::default());
    }
}
