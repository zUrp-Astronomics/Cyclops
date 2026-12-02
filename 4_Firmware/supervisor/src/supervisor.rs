// SOURCE: cyclops — 4_Firmware/supervisor/src/supervisor.rs, the supervisor's loop
// AUTHOR: engineer
// DATE: 2026-10-21
// STATUS: active

//! **The supervisor's loop** (`7_Docs/contrat-superviseur.md`). One thread. Each turn it takes the
//! heartbeats that arrived (64 datagrams at most, so a flood never starves the rest), looks at
//! each process — started when its delay is over, reaped when it died, stopped when it no longer
//! beats, killed when it ignores SIGTERM —, and reports its counters when they changed. Between
//! two turns it waits for a datagram, [`TICK`] at most: nothing in the loop waits longer.
//!
//! A process that declares a fallback is replaced once it does not hold: it and the processes its
//! fallback stops are stopped for good, and the replacements, held in reserve until then, are
//! started only once every one of them is dead and reaped — never two of them alive at once
//! ([`Supervisor::complete_fallbacks`]). Nothing replaced is started again.
//!
//! A process is taken for stopped once it is reaped, never once a signal is asked for: a SIGTERM
//! or a SIGKILL the kernel refuses is journaled (`err`), counted, and sent again every
//! [`SIGNAL_RETRY`] while the process lives — never started again, nor replaced, until then. The
//! signals go through [`Signals`], [`Kernel`] in the product, a substitute in the tests.
//!
//! Each turn also feeds the hardware watchdog, if the configuration names one ([`crate::watchdog`]):
//! the turn is its only feeder, and the clean stop at the end of [`Supervisor::run`] its only
//! disarm. The supervisor's stop ends [`STOP_AFTER_KILL`] after `stop_grace` at the latest: a
//! process still alive then is said to have survived, and the watchdog is left armed.
//!
//! Its memory is the configuration's: one slot per process, a receive buffer of
//! [`RECEIVE_BUFFER`] bytes, fixed counters. Nothing grows with its lifetime.

use std::io;
use std::os::unix::net::UnixDatagram;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use cyclops_messages::{Heartbeat, Message};
use rustix::event::{PollFd, PollFlags, Timespec, poll};
use rustix::process::{Pid, Signal};

use crate::config::Config;
use crate::journal::{Journal, Severity};
use crate::signals::{self, Kernel, Signals};
use crate::watchdog::{self, Watchdog};

/// Where the drivers publish the watchdog's timeout (`crate::watchdog::read_back`).
const SYS: &str = "/sys";

/// The longest wait of the loop: the resolution of every deadline (a start, a frozen process, a
/// SIGKILL) and of the stop the supervisor is asked for.
pub const TICK: Duration = Duration::from_millis(50);

/// The receive buffer. A heartbeat is about 120 bytes and its publisher's name; a datagram that
/// fills the buffer is taken as too long, ignored and counted.
pub const RECEIVE_BUFFER: usize = 1024;

/// The datagrams one turn takes at most.
const DATAGRAMS_PER_TURN: usize = 64;

/// The pace at which a signal the kernel refused is sent again, as long as its process lives: one
/// system call a second for a process that cannot be stopped, a refusal that passes (a capability
/// given back, a process that changed its uid) seen within the second.
pub const SIGNAL_RETRY: Duration = Duration::from_secs(1);

/// How long the supervisor's stop waits, after `stop_grace`, for the SIGKILLs to be taken and
/// their processes reaped: three more sends of a refused SIGKILL. Then whoever is alive survived,
/// and the stop ends all the same — below the 10 s the image's init gives it (`S41cyclops`).
pub const STOP_AFTER_KILL: Duration = Duration::from_secs(3);

/// The datagrams the supervisor ignored, and the journal's lost lines.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Counters {
    malformed: u64,
    unknown: u64,
    period_differs: u64,
    journal_lost: u64,
    signals_refused: u64,
}

/// One run of a process.
#[derive(Debug)]
struct Run {
    child: Child,
    started: Instant,
    last_beat: Instant,
    beaten: bool,
    period_logged: bool,
    stable: bool,
}

/// The stop sequence of one run: SIGTERM, then SIGKILL at `stop_grace`; each signal sent until the
/// kernel takes it.
#[derive(Debug)]
struct Stop {
    run: Run,
    /// The first SIGTERM asked for: the grace counts from it.
    term_at: Instant,
    why: Why,
    /// SIGTERM, then SIGKILL once the grace is over.
    signal: Signal,
    /// The kernel took `signal`.
    sent: bool,
    /// The sends of `signal` the kernel refused, in a row.
    refused: u32,
    /// When a refused `signal` is sent again.
    retry_at: Instant,
}

/// Why a process is being stopped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Why {
    Frozen,
    Shutdown,
    /// Stopped for good by a fallback.
    Replaced,
}

#[derive(Debug)]
enum State {
    /// Not running; started again at `until`.
    Waiting {
        until: Instant,
    },
    Running(Run),
    /// Its stop sequence under way: alive, or dead and not reaped yet.
    Stopping(Stop),
    /// A fallback's replacement, not started until that fallback is.
    Reserve,
    /// Stopped for good: the supervisor is stopping, or a fallback replaced it.
    Done,
}

#[derive(Debug)]
struct Slot {
    state: State,
    /// Runs in a row shorter than `stable`, failed starts included.
    failures: u32,
    unstable: bool,
    runs: u64,
    /// Its fallback is under way: what it stops is not all reaped yet, its replacements wait.
    replacing: bool,
}

/// The supervisor; its signals sent by `S`, the kernel's in the product.
#[derive(Debug)]
pub struct Supervisor<S: Signals = Kernel> {
    cfg: Config,
    socket: UnixDatagram,
    journal: Journal,
    slots: Vec<Slot>,
    counters: Counters,
    reported: Counters,
    next_report: Instant,
    stopping: bool,
    /// While it stops: when the stop ends, whoever survived.
    stop_ends: Instant,
    buf: [u8; RECEIVE_BUFFER],
    watchdog: Option<Watchdog>,
    signals: S,
}

fn ms(d: Duration) -> u128 {
    d.as_millis()
}

impl Supervisor<Kernel> {
    /// The product's supervisor, its signals the kernel's: [`Supervisor::with_signals`].
    pub fn new(cfg: Config) -> io::Result<Supervisor<Kernel>> {
        Supervisor::with_signals(cfg, Kernel)
    }
}

impl<S: Signals> Supervisor<S> {
    /// Binds the heartbeat socket (a file left at its path is removed first), arms the hardware
    /// watchdog if the configuration names one, and makes ready to start every process at the
    /// first turn; its signals sent by `signals`. A watchdog named that cannot be armed is an
    /// error, journaled: no process is started.
    pub fn with_signals(cfg: Config, signals: S) -> io::Result<Supervisor<S>> {
        let bound =
            |e: io::Error| io::Error::new(e.kind(), format!("{}: {e}", cfg.socket.display()));
        match std::fs::remove_file(&cfg.socket) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(bound(e)),
            _ => {}
        }
        let socket = UnixDatagram::bind(&cfg.socket).map_err(bound)?;
        socket.set_nonblocking(true).map_err(bound)?;
        let mut journal = Journal::new(&cfg.journal);
        let watchdog = match &cfg.watchdog {
            None => None,
            Some(w) => match watchdog::arm(w, std::path::Path::new(SYS)) {
                Ok((w, line)) => {
                    journal.line(Severity::Info, &line);
                    Some(w)
                }
                Err(e) => {
                    let text = format!(
                        "not started: the watchdog {} is configured and cannot be armed: {e}",
                        w.device.display()
                    );
                    journal.line(Severity::Error, &text);
                    return Err(io::Error::other(text));
                }
            },
        };
        let now = Instant::now();
        let names: Vec<&str> = cfg.processes.iter().map(|p| p.name.as_str()).collect();
        let reserves: Vec<String> = cfg
            .processes
            .iter()
            .filter_map(|p| p.fallback.as_ref())
            .flat_map(|f| f.start.iter())
            .map(|&j| cfg.processes[j].name.clone())
            .collect();
        let fallbacks: Vec<String> = (0..cfg.processes.len())
            .filter_map(|i| {
                let f = cfg.processes[i].fallback.as_ref()?;
                Some(format!(
                    "{} replaced by {} (stopping {})",
                    cfg.processes[i].name,
                    cfg.names(&f.start),
                    cfg.names(&cfg.replaced(i))
                ))
            })
            .collect();
        let fallbacks = if fallbacks.is_empty() {
            String::new()
        } else {
            format!(
                "; in reserve: {}; fallbacks: {}",
                reserves.join(", "),
                fallbacks.join("; ")
            )
        };
        journal.line(
            Severity::Info,
            &format!(
                "supervising {} processes ({}), heartbeats on {}{fallbacks}",
                names.len(),
                names.join(", "),
                cfg.socket.display()
            ),
        );
        let slots = cfg
            .processes
            .iter()
            .map(|p| Slot {
                state: if p.reserve {
                    State::Reserve
                } else {
                    State::Waiting { until: now }
                },
                failures: 0,
                unstable: false,
                runs: 0,
                replacing: false,
            })
            .collect();
        Ok(Supervisor {
            next_report: now + cfg.report,
            cfg,
            socket,
            journal,
            slots,
            counters: Counters::default(),
            reported: Counters::default(),
            stopping: false,
            stop_ends: now,
            buf: [0; RECEIVE_BUFFER],
            watchdog,
            signals,
        })
    }

    /// Runs until `stop` is set and every process has stopped, then disarms the hardware watchdog
    /// (the magic close): the clean stop is the only one that does. Returns false if the disarm
    /// failed — the board then restarts at the watchdog's timeout —, or if a process survived the
    /// stop: the watchdog is then left armed, closed without its magic close, so that the board
    /// restarts rather than a process lives on unsupervised.
    pub fn run(mut self, stop: &AtomicBool) -> bool {
        while !self.turn(stop.load(Ordering::Relaxed)) {
            self.wait();
        }
        if self
            .slots
            .iter()
            .any(|s| matches!(s.state, State::Stopping(_)))
        {
            if let (Some(_), Some(w)) = (&self.watchdog, &self.cfg.watchdog) {
                let text = format!(
                    "watchdog left armed: {} not disarmed, a process survived the stop; the board restarts at its timeout",
                    w.device.display()
                );
                self.journal.line(Severity::Error, &text);
            }
            return false;
        }
        match self.watchdog.take() {
            None => true,
            Some(w) => {
                let (ok, line) = w.disarm();
                let severity = if ok { Severity::Info } else { Severity::Error };
                self.journal.line(severity, &line);
                ok
            }
        }
    }

    /// One turn; `stop`: the supervisor is asked to stop. Returns true once it has stopped every
    /// process, or once its stop is over with some alive ([`STOP_AFTER_KILL`]). Never waits. It
    /// feeds the hardware watchdog first: one write per turn, from this loop alone. Its instant is
    /// the wall clock's, read after the feed.
    pub fn turn(&mut self, stop: bool) -> bool {
        self.feed();
        self.turn_on(stop, Instant::now())
    }

    /// The same turn at the instant `now`, which judges every duration of it: a start's delay, a
    /// run's length against `stable`, a silence, a grace. The product turns on the wall clock
    /// ([`Supervisor::turn`], [`Supervisor::run`]); the tests give their own clock, so that what
    /// they prove of these durations does not depend on the machine's speed. `now` never goes
    /// back from one turn to the next, nor before the supervisor was made.
    pub fn turn_at(&mut self, stop: bool, now: Instant) -> bool {
        self.feed();
        self.turn_on(stop, now)
    }

    fn feed(&mut self) {
        if let Some(line) = self.watchdog.as_mut().and_then(Watchdog::feed) {
            self.journal.line(Severity::Error, &line);
        }
    }

    fn turn_on(&mut self, stop: bool, now: Instant) -> bool {
        if stop && !self.stopping {
            self.begin_stop(now);
        }
        self.receive(now);
        for i in 0..self.slots.len() {
            self.step(i, now);
        }
        self.complete_fallbacks(now);
        self.report(now);
        if !self.stopping {
            return false;
        }
        if self.slots.iter().all(|s| matches!(s.state, State::Done)) {
            self.journal
                .line(Severity::Info, "stopped: every process stopped");
            return true;
        }
        if now < self.stop_ends {
            return false;
        }
        self.survived(now);
        true
    }

    /// The stop is over and some processes are alive still: each said, by its pid and the signal
    /// it was last sent or refused. They are left as they are.
    fn survived(&mut self, now: Instant) {
        let mut names = Vec::new();
        for i in 0..self.slots.len() {
            let State::Stopping(stop) = &self.slots[i].state else {
                continue;
            };
            let name = &self.cfg.processes[i].name;
            let signal = signals::name(stop.signal);
            let how = if stop.sent {
                format!("{signal} sent, not reaped")
            } else {
                format!("{signal} refused {} times", stop.refused)
            };
            let text = format!(
                "{name} survived the stop: pid {}, alive {} ms after SIGTERM, {how}; left running",
                stop.run.child.id(),
                ms(now.duration_since(stop.term_at))
            );
            self.journal.line(Severity::Error, &text);
            names.push(name.clone());
        }
        let text = format!(
            "stopped, {} not: {} alive {} ms after the SIGTERM received",
            names.len(),
            names.join(", "),
            ms(self.cfg.stop_grace + STOP_AFTER_KILL)
        );
        self.journal.line(Severity::Error, &text);
    }

    /// Waits for a datagram, or a signal, [`TICK`] at most.
    pub fn wait(&self) {
        let mut fds = [PollFd::new(&self.socket, PollFlags::IN)];
        let timeout = Timespec {
            tv_sec: 0,
            tv_nsec: i64::try_from(TICK.as_nanos()).unwrap_or(0),
        };
        // An error (EINTR: a signal) is a wake-up like another.
        let _ = poll(&mut fds, Some(&timeout));
    }

    fn line(&mut self, severity: Severity, text: &str) {
        self.journal.line(severity, text);
    }

    fn begin_stop(&mut self, now: Instant) {
        self.stopping = true;
        self.stop_ends = now + self.cfg.stop_grace + STOP_AFTER_KILL;
        let running = self
            .slots
            .iter()
            .filter(|s| matches!(s.state, State::Running(_) | State::Stopping(_)))
            .count();
        let grace = ms(self.cfg.stop_grace);
        self.line(
            Severity::Info,
            &format!(
                "stopping: SIGTERM received; SIGTERM to {running} processes, SIGKILL after {grace} ms"
            ),
        );
        for i in 0..self.slots.len() {
            let state = std::mem::replace(&mut self.slots[i].state, State::Done);
            self.slots[i].state = match state {
                State::Running(run) => {
                    let pid = run.child.id();
                    let name = self.cfg.processes[i].name.clone();
                    self.line(Severity::Info, &format!("{name}: SIGTERM to pid {pid}"));
                    self.terminate(i, run, Why::Shutdown, now)
                }
                State::Stopping(stop) => State::Stopping(Stop {
                    why: Why::Shutdown,
                    ..stop
                }),
                State::Waiting { .. } | State::Reserve | State::Done => State::Done,
            };
        }
    }

    fn receive(&mut self, now: Instant) {
        for _ in 0..DATAGRAMS_PER_TURN {
            let n = match self.socket.recv(&mut self.buf) {
                Ok(n) => n,
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(_) => break,
            };
            if n >= RECEIVE_BUFFER {
                self.malformed(&format!("{RECEIVE_BUFFER} bytes or more"));
                continue;
            }
            let line = self.buf[..n].strip_suffix(b"\n").unwrap_or(&self.buf[..n]);
            match Message::parse(line) {
                Ok(Message::Heartbeat(h)) => self.beat(h, now),
                Ok(_) => self.malformed("a message, not a heartbeat"),
                Err(e) => self.malformed(&format!("{e:?}")),
            }
        }
    }

    fn malformed(&mut self, detail: &str) {
        self.counters.malformed = self.counters.malformed.saturating_add(1);
        if self.counters.malformed == 1 {
            let every = ms(self.cfg.report);
            self.line(
                Severity::Warning,
                &format!(
                    "ignored: a datagram that is not a heartbeat ({detail}); the next ones are counted, reported every {every} ms"
                ),
            );
        }
    }

    fn beat(&mut self, h: Heartbeat, now: Instant) {
        let configured = self
            .cfg
            .processes
            .iter()
            .position(|p| p.name == h.publisher);
        let Some(i) = configured else {
            return self.unknown(&h);
        };
        let period = self.cfg.processes[i].heartbeat;
        // What this beat has to journal: its run's first beat, its first period announced
        // otherwise. A beat that has nothing to journal allocates nothing here.
        let (first, differs_first) = match &mut self.slots[i].state {
            State::Running(run) if run.child.id() == h.pid => {
                run.last_beat = now;
                let first = !run.beaten;
                run.beaten = true;
                let differs = period.is_some_and(|p| u128::from(h.period_ns) != p.as_nanos());
                let differs_first = differs && !run.period_logged;
                if differs {
                    run.period_logged = true;
                    self.counters.period_differs = self.counters.period_differs.saturating_add(1);
                }
                (first, differs_first)
            }
            // Its own, late: it is being stopped already.
            State::Stopping(stop) if stop.run.child.id() == h.pid => return,
            _ => return self.unknown(&h),
        };
        let announced = h.period_ns as f64 / 1e6;
        if first {
            let text = format!(
                "{} beats: pid {}, period announced {announced} ms",
                self.cfg.processes[i].name, h.pid
            );
            self.line(Severity::Info, &text);
        }
        if differs_first {
            let text = format!(
                "{} announces a period of {announced} ms, configured {} ms: the configured one judges it",
                self.cfg.processes[i].name,
                ms(period.unwrap_or_default())
            );
            self.line(Severity::Warning, &text);
        }
    }

    fn unknown(&mut self, h: &Heartbeat) {
        self.counters.unknown = self.counters.unknown.saturating_add(1);
        if self.counters.unknown == 1 {
            let every = ms(self.cfg.report);
            self.line(
                Severity::Warning,
                &format!(
                    "ignored: a heartbeat of an unknown, publisher {:?} pid {}; the next ones are counted, reported every {every} ms",
                    h.publisher, h.pid
                ),
            );
        }
    }

    fn step(&mut self, i: usize, now: Instant) {
        let state = std::mem::replace(&mut self.slots[i].state, State::Done);
        self.slots[i].state = match state {
            State::Waiting { .. } | State::Reserve if self.stopping => State::Done,
            State::Waiting { until } if now >= until => self.start(i, now),
            State::Running(run) => self.watch(i, run, now),
            State::Stopping(stop) => self.stop(i, stop, now),
            other => other,
        };
    }

    fn start(&mut self, i: usize, now: Instant) -> State {
        let p = &self.cfg.processes[i];
        let spawned = Command::new(&p.program)
            .args(p.command_args(&self.cfg.socket))
            .stdin(Stdio::null())
            .spawn();
        let name = p.name.clone();
        let frozen_after = p.frozen_after(self.cfg.frozen_after_periods);
        match spawned {
            Ok(child) => {
                self.slots[i].runs = self.slots[i].runs.saturating_add(1);
                let watch = match frozen_after {
                    Some(limit) => format!(
                        "heartbeat every {} ms, frozen after {} ms without",
                        ms(p.heartbeat.unwrap_or_default()),
                        ms(limit)
                    ),
                    None => "no heartbeat, its death watched".to_string(),
                };
                let text = format!(
                    "{name} started: pid {}, run {}; {watch}",
                    child.id(),
                    self.slots[i].runs
                );
                self.line(Severity::Info, &text);
                State::Running(Run {
                    child,
                    started: now,
                    last_beat: now,
                    beaten: false,
                    period_logged: false,
                    stable: false,
                })
            }
            Err(e) => {
                let (next, then) = self.short_run(i, now, "next attempt in");
                let program = self.cfg.processes[i].program.display().to_string();
                self.line(
                    Severity::Error,
                    &format!("{name} cannot start: {program}: {e}; {then}"),
                );
                self.mark(i, now);
                next
            }
        }
    }

    fn watch(&mut self, i: usize, mut run: Run, now: Instant) -> State {
        if !run.stable && now.duration_since(run.started) >= self.cfg.stable {
            run.stable = true;
            self.slots[i].failures = 0;
            if self.slots[i].unstable {
                self.slots[i].unstable = false;
                let text = format!(
                    "{} holds again: running for {} ms",
                    self.cfg.processes[i].name,
                    ms(self.cfg.stable)
                );
                self.journal.line(Severity::Info, &text);
            }
        }
        if let Some(how) = ended(&mut run.child) {
            let (next, then) = self.short_run(i, now, "restart in");
            let text = format!(
                "{} exited: {how}, after {} ms; {then}",
                self.cfg.processes[i].name,
                ms(now.duration_since(run.started)),
            );
            self.journal.line(Severity::Warning, &text);
            self.mark(i, now);
            return next;
        }
        let p = &self.cfg.processes[i];
        if let Some(limit) = p.frozen_after(self.cfg.frozen_after_periods) {
            let silent = now.duration_since(run.last_beat);
            if silent >= limit {
                let text = format!(
                    "{} frozen: no heartbeat for {} ms ({} periods of {} ms); SIGTERM to pid {}",
                    p.name,
                    ms(silent),
                    self.cfg.frozen_after_periods,
                    ms(p.heartbeat.unwrap_or_default()),
                    run.child.id()
                );
                self.journal.line(Severity::Warning, &text);
                return self.terminate(i, run, Why::Frozen, now);
            }
        }
        State::Running(run)
    }

    /// Begins the stop sequence of `i`'s run: SIGTERM, now.
    fn terminate(&mut self, i: usize, run: Run, why: Why, now: Instant) -> State {
        let mut stop = Stop {
            run,
            term_at: now,
            why,
            signal: Signal::TERM,
            sent: false,
            refused: 0,
            retry_at: now,
        };
        self.send(i, &mut stop, now);
        State::Stopping(stop)
    }

    /// Sends `stop`'s signal, which the kernel has not taken yet. A refusal is counted, the first
    /// of a row journaled, and the signal sent again at [`SIGNAL_RETRY`]; a signal taken after
    /// refusals says how many.
    fn send(&mut self, i: usize, stop: &mut Stop, now: Instant) {
        let pid = stop.run.child.id();
        let signal = signals::name(stop.signal);
        match self
            .signals
            .send(Pid::from_child(&stop.run.child), stop.signal)
        {
            Ok(()) => {
                stop.sent = true;
                if stop.refused > 0 {
                    let text = format!(
                        "{}: {signal} to pid {pid} taken, after {} refused",
                        self.cfg.processes[i].name, stop.refused
                    );
                    self.journal.line(Severity::Warning, &text);
                }
            }
            Err(e) => {
                stop.refused = stop.refused.saturating_add(1);
                stop.retry_at = now + SIGNAL_RETRY;
                self.counters.signals_refused = self.counters.signals_refused.saturating_add(1);
                if stop.refused == 1 {
                    let text = format!(
                        "{}: {signal} to pid {pid} refused: {e}; not taken for stopped, sent again every {} ms while it lives, the next refusals counted",
                        self.cfg.processes[i].name,
                        ms(SIGNAL_RETRY)
                    );
                    self.journal.line(Severity::Error, &text);
                }
            }
        }
    }

    fn stop(&mut self, i: usize, mut stop: Stop, now: Instant) -> State {
        let after = ms(now.duration_since(stop.term_at));
        if let Some(how) = ended(&mut stop.run.child) {
            let name = &self.cfg.processes[i].name;
            let text = format!("{name} stopped: {how}, {after} ms after SIGTERM");
            match stop.why {
                Why::Shutdown => {
                    self.journal.line(Severity::Info, &text);
                    return State::Done;
                }
                Why::Replaced => {
                    let text = format!("{text}; replaced, not started again");
                    self.journal.line(Severity::Warning, &text);
                    return State::Done;
                }
                Why::Frozen => {}
            }
            let (next, then) = self.short_run(i, now, "restart in");
            let text = format!("{text}; {then}");
            self.journal.line(Severity::Warning, &text);
            self.mark(i, now);
            return next;
        }
        if stop.signal == Signal::TERM && now.duration_since(stop.term_at) >= self.cfg.stop_grace {
            let name = &self.cfg.processes[i].name;
            let pid = stop.run.child.id();
            let text = if stop.sent {
                format!("{name} ignored SIGTERM for {after} ms: SIGKILL to pid {pid}")
            } else {
                format!(
                    "{name} alive {after} ms after its SIGTERM, refused {} times: SIGKILL to pid {pid}",
                    stop.refused
                )
            };
            self.journal.line(Severity::Warning, &text);
            stop.signal = Signal::KILL;
            stop.sent = false;
            stop.refused = 0;
            self.send(i, &mut stop, now);
        } else if !stop.sent && now >= stop.retry_at {
            self.send(i, &mut stop, now);
        }
        State::Stopping(stop)
    }

    /// One more run shorter than `stable` (a run that reached it reset the count): the delay
    /// before the next start.
    fn failed(&mut self, i: usize) -> Duration {
        let slot = &mut self.slots[i];
        slot.failures = slot.failures.saturating_add(1);
        self.cfg.backoff(slot.failures)
    }

    /// One more short run of `i`, which is not running (being stepped, its slot holds `Done` for
    /// now): its next state, and what its line says of it — `restart` and the delay, or, if this
    /// run is the one that makes it not hold and it declares a fallback, that it is replaced.
    fn short_run(&mut self, i: usize, now: Instant, restart: &str) -> (State, String) {
        let delay = self.failed(i);
        if self.falls_back(i) {
            let by = self.fallback_names(i).1;
            return (
                State::Done,
                format!("not started again: replaced by {by}, its fallback"),
            );
        }
        (
            State::Waiting { until: now + delay },
            format!("{restart} {} ms", ms(delay)),
        )
    }

    /// `i` does not hold from now and declares a fallback: it is to be replaced.
    fn falls_back(&self, i: usize) -> bool {
        let slot = &self.slots[i];
        self.cfg.processes[i].fallback.is_some()
            && !slot.unstable
            && slot.failures >= self.cfg.unstable_after
    }

    /// The names of what `i`'s fallback stops, and of what it starts.
    fn fallback_names(&self, i: usize) -> (String, String) {
        let start = self.cfg.processes[i]
            .fallback
            .as_ref()
            .map_or(String::new(), |f| self.cfg.names(&f.start));
        (self.cfg.names(&self.cfg.replaced(i)), start)
    }

    /// Marks the process that does not hold, once, when its failures in a row reach the bound; and
    /// if it declares a fallback, sets it off (contract § 7): what it stops is stopped for good —
    /// `i` itself by its caller, which leaves it `Done` —, and its replacements start once all of
    /// them are reaped ([`Self::complete_fallbacks`]).
    fn mark(&mut self, i: usize, now: Instant) {
        let falls_back = self.falls_back(i);
        let slot = &mut self.slots[i];
        if slot.unstable || slot.failures < self.cfg.unstable_after {
            return;
        }
        slot.unstable = true;
        let failures = slot.failures;
        let name = self.cfg.processes[i].name.clone();
        let (stable, max) = (ms(self.cfg.stable), ms(self.cfg.restart_max));
        if !falls_back {
            self.line(
                Severity::Error,
                &format!(
                    "{name} does not hold: {failures} runs in a row shorter than {stable} ms; started again every {max} ms at most"
                ),
            );
            return;
        }
        let (stopped, started) = self.fallback_names(i);
        self.line(
            Severity::Error,
            &format!(
                "{name} does not hold: {failures} runs in a row shorter than {stable} ms; its fallback: {stopped} stopped for good, then {started} started once every one is reaped"
            ),
        );
        self.slots[i].replacing = true;
        for j in self.cfg.replaced(i) {
            self.replace(j, i, now);
        }
    }

    /// Stops `j` for good, by `by`'s fallback: not started again if it waits, SIGTERM if it runs
    /// (the sequence of § 7), its stop taken over if it is being stopped. `by` itself, being
    /// stepped, is its caller's.
    fn replace(&mut self, j: usize, by: usize, now: Instant) {
        let state = std::mem::replace(&mut self.slots[j].state, State::Done);
        let name = self.cfg.processes[j].name.clone();
        let by = self.cfg.processes[by].name.clone();
        self.slots[j].state = match state {
            State::Waiting { .. } => {
                self.line(
                    Severity::Warning,
                    &format!("{name} replaced by {by}'s fallback: not running, not started again"),
                );
                State::Done
            }
            State::Running(run) => {
                let pid = run.child.id();
                self.line(
                    Severity::Warning,
                    &format!("{name} replaced by {by}'s fallback: SIGTERM to pid {pid}"),
                );
                self.terminate(j, run, Why::Replaced, now)
            }
            State::Stopping(stop) => State::Stopping(Stop {
                why: if stop.why == Why::Shutdown {
                    stop.why
                } else {
                    Why::Replaced
                },
                ..stop
            }),
            other @ (State::Reserve | State::Done) => other,
        };
    }

    /// Starts the replacements of each fallback under way whose stopped processes are all `Done`
    /// — each dead and reaped (`try_wait` returned its status), or never running since it was
    /// replaced: no instant when one of them and a replacement are both alive. Not while the
    /// supervisor stops.
    fn complete_fallbacks(&mut self, now: Instant) {
        if self.stopping {
            return;
        }
        for i in 0..self.slots.len() {
            if !self.slots[i].replacing {
                continue;
            }
            let replaced = self.cfg.replaced(i);
            if !replaced
                .iter()
                .all(|&j| matches!(self.slots[j].state, State::Done))
            {
                continue;
            }
            self.slots[i].replacing = false;
            let Some(f) = &self.cfg.processes[i].fallback else {
                continue;
            };
            for &j in &f.start {
                if matches!(self.slots[j].state, State::Reserve) {
                    self.slots[j].state = State::Waiting { until: now };
                }
            }
            let (stopped, started) = self.fallback_names(i);
            let name = self.cfg.processes[i].name.clone();
            self.line(
                Severity::Warning,
                &format!("{name}'s fallback: {stopped} dead and reaped; starting {started}"),
            );
        }
    }

    fn report(&mut self, now: Instant) {
        if now < self.next_report {
            return;
        }
        self.next_report = now + self.cfg.report;
        let mut current = self.counters;
        current.journal_lost = self.journal.lost();
        if current == self.reported {
            return;
        }
        let c = current;
        self.line(
            Severity::Info,
            &format!(
                "counters: malformed {}, unknown {}, period announced differently {}, signals refused {}, journal lines lost {}",
                c.malformed, c.unknown, c.period_differs, c.signals_refused, c.journal_lost
            ),
        );
        current.journal_lost = self.journal.lost();
        self.reported = current;
    }
}

/// How a child ended, if it did. A state that cannot be read (ECHILD: reaped by someone else) is
/// taken as an end: the process is started again, at the pace of the backoff.
fn ended(child: &mut Child) -> Option<String> {
    match child.try_wait() {
        Ok(None) => None,
        Ok(Some(status)) => Some(status.to_string()),
        Err(e) => Some(format!("its state unreadable ({e})")),
    }
}
