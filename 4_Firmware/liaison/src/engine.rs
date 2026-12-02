// SOURCE: cyclops — 4_Firmware/liaison/src/engine.rs, the liaison's main loop
// AUTHOR: engineer
// DATE: 2026-10-17 (the relay of the hand controller and the lane's stop line: 2026-10-17, #147; the read at the deadline: 2026-10-18, #159; the operation of the rate offset: 2026-10-18, #163; polluted exchanges counted, an exchange bounded: 2026-10-18, #215; a service turn's test: 2026-10-18, #213; H1, 1.6.11 or 1.6.12: 2026-10-18, #205, carried onto main 2026-10-21, #305; H3, the mount type read and published, blocks nothing: 2026-10-21, #201; the system clock only read, a request no longer carries its client's version: 2026-10-21, #310)
// STATUS: active

//! **The liaison**: the only writer on the board's line. One loop, which nothing blocks (Q7 of the
//! architecture note: the liaison chose no runtime — std, `poll` on the line), and **one thread
//! touches the line**: this loop's. The journal writes its lines from a thread of its own
//! ([`crate::journal`]), which never touches the line nor waits for the loop:
//!
//! - every wait on the line is cut into slices of `service` at most; between two slices the loop
//!   serves its socket (accepts, reads, queues the requests), publishes its state at its cadence,
//!   sends its heartbeat, and writes to its clients what their sockets take. Nothing of that waits;
//! - the line itself goes **one exchange at a time** (D1 to D4, [`Liaison::exchange`]), and an
//!   operation holds it from its first frame to its last (D2): a request that comes meanwhile
//!   waits in the queue, its wait measured and published (étude E10 § 6.3, A7);
//! - out of session, it opens (D5) every `‹période de reprise›`; in session, it runs the queued
//!   operations, reads `:GXAS#` every `poll`, and re-reads every `‹période de reprise›` what
//!   `:GXAS#` does not show of a broken hypothesis;
//! - **the relay of the hand controller** (1c, [`handset`]) puts its frames in **the same queue**
//!   as the operations, whole, their wait measured; they pass between two operations, in session
//!   or not (CT § 0), under the relay's guards; the lane's stop line runs from this loop too;
//! - **the rate offset** (#163, K4; [`rate`]): its two operations, the first that write, and what
//!   the liaison does of it by itself — the lease's end, the mark and the signature at the
//!   opening, the cancellation of the opening that stays due, tried again at its cadence;
//! - **the reading of the commissioning** (`7_Docs/contrat-mise-en-service.md` § 3;
//!   [`crate::commissioning`]): every point at the opening, the tracking compensation in each
//!   `:GXAS#`, `:GXCS#` again after a relayed frame that may change the microsteps or the
//!   configuration and every `‹relecture mise en service›` when the line is free, every point on
//!   demand; a point that changes is the event `commissioning_read`. The same `:GXCS#` gives the
//!   configuration of the motors, published as `configuration`; a value that changes is the event
//!   `configuration_changed`.
//!
//! The heartbeat goes from this loop, and only from it (Q8): a loop that freezes stops it.

use std::collections::VecDeque;
use std::io;
use std::path::PathBuf;
use std::time::Duration;

use crate::journal;
use cyclops_messages::events::EventLog;
use cyclops_messages::heartbeat::HeartbeatSender;
use cyclops_messages::liaison::{
    Check, ExchangeStats, Hypotheses, LiaisonState, MountReading, MountStatus, MountType,
    PUBLISHER, Serialization, Session, Settings, Site, Versions, event,
};
use cyclops_messages::{
    ActionInfo, Hello, Message, Outcome, PROTOCOL, Readback, Reason, Request, Response, State,
};
use serde_json::{Value, json};

use cyclops_messages::liaison::{Commissioning, HandsetState, ModelReading, ReadCause, RelayStats};

use crate::commissioning::{AxisChange, Change, Keeper as Commissioner, Reading};
use crate::config::Config;
use crate::frame::Frame;
use crate::gxas::{self, Gxas};
use crate::ops::{self, Args, OPERATIONS, Operation, Own, Reader, Refusal};
use crate::rate::RateKeeper;
use crate::relay::Relay;
use crate::residue;
use crate::server::{Inbound, Server};
use crate::time::{Setting, SystemClock, TimeKeeper};
use crate::wire::Wire;

#[cfg(test)]
mod bound;
mod handset;
mod rate;
#[cfg(test)]
mod turn;

use handset::{Release, StopLine};

/// The liaison's software version.
pub const SOFTWARE: &str = env!("CARGO_PKG_VERSION");

/// Connections refused in a burst, at the socket beyond its ceiling or at the relay beyond its one
/// connection, are said at most this often, each event with the count of those it says: a burst
/// of connections is not a burst of events (`7_Docs/contrat-socket-liaison.md` §§ 2, 10.5).
pub const REFUSALS_SAID_EVERY: Duration = Duration::from_secs(1);

/// The board the liaison speaks to (CT H1): `:GVP#` answers this name…
pub const BOARD_PRODUCT: &str = "TeenAstro";
/// …and `:GVN#` one of these versions, those the contract is written on (1.6.12, `dbf2e36`,
/// changes none of the frames the liaison sends: CT H1). Any other stops the opening.
pub const BOARD_VERSIONS: [&str; 2] = ["1.6.11", "1.6.12"];

/// H1: the board announces a product and a version the contract binds.
pub fn board_supported(versions: &Versions) -> bool {
    versions.product == BOARD_PRODUCT && BOARD_VERSIONS.contains(&versions.version.as_str())
}

/// Where the liaison's files are.
#[derive(Clone, Debug)]
pub struct Paths {
    /// Its socket.
    pub socket: PathBuf,
    /// The supervisor's datagram socket, for the heartbeat; none, no heartbeat.
    pub supervisor: Option<PathBuf>,
    /// The file that keeps the origin of the time across a restart of the liaison (proposition
    /// 2), under `/run`; none, nothing kept.
    pub time_origin: Option<PathBuf>,
    /// Where the relay of the hand controller listens: a loopback address, a port that is not 4030
    /// nor 9999 (`relay::check_address`); port 0, one the system chooses. None: no relay.
    pub relay: Option<String>,
    /// The mark « en vol » of the rate offset (CT § 6.4), under `/run`; none, no mark: an opening
    /// knows the liaison's offset by its signature alone.
    pub rate_offset_mark: Option<PathBuf>,
}

/// Why an exchange failed (D4).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Failure {
    /// No reply, or not all of it, within the delay.
    Timeout { got: Vec<u8> },
    /// A reply that is not of the frame's form.
    Invalid { reply: Vec<u8>, why: String },
    /// The line itself: a device gone, a connection closed.
    Line(String),
    /// The frame was not sent: the silence before it drained bytes after the previous exchange,
    /// its `‹N échecs›`-th failure in a row (polluted), and the session was lost on it (D4; the
    /// rules in [`Liaison::exchange_out`]). Never said by `exchange_failed`: the pollution is said
    /// by `unexpected_bytes`, the loss by `session_lost`.
    SessionLost(String),
}

impl Failure {
    fn name(&self) -> &'static str {
        match self {
            Failure::Timeout { .. } => "timeout",
            Failure::Invalid { .. } => "invalid",
            Failure::Line(_) => "line",
            // Never passed to `fail`: `exchange_failed` keeps its closed set.
            Failure::SessionLost(_) => "session_lost",
        }
    }

    fn describe(&self) -> String {
        match self {
            Failure::Timeout { got } if got.is_empty() => "no reply".into(),
            Failure::Timeout { got } => format!("an incomplete reply {}", escaped(got)),
            Failure::Invalid { why, .. } => why.clone(),
            Failure::Line(e) => format!("the line: {e}"),
            Failure::SessionLost(why) => why.clone(),
        }
    }
}

/// Bytes, as text for the journal: printable ASCII as is, the rest escaped.
pub fn escaped(bytes: &[u8]) -> String {
    bytes.escape_ascii().to_string()
}

struct Queued {
    client: u64,
    request: Request,
    op: &'static Operation,
    queued_at: Duration,
}

/// What waits for the line, in one queue (CT § 0, garde « sérialisation »).
enum Work {
    /// An operation a client asked for.
    Operation(Queued),
    /// A whole frame of the hand controller.
    Relayed {
        connection: u64,
        frame: Vec<u8>,
        queued_at: Duration,
    },
    /// The hand controller's connection closed, after the frames it had sent: its move, if any,
    /// is stopped (proposition 10).
    HandsetGone,
}

/// What the liaison waits for after a frame (D3).
#[derive(Clone, Copy, Debug)]
enum Expect {
    /// No reply.
    Nothing,
    /// One character.
    One,
    /// One character among these: anything else is an invalid reply (a writing frame of the
    /// closed set, CT § 3).
    OneOf(&'static [u8]),
    /// Up to `#`, at most `max` bytes, its form checked when a [`Frame`] is given.
    Hash { max: usize, check: Option<Frame> },
}

/// A frame to exchange, whatever its source: a [`Frame`] of the liaison, a frame of the lane, a
/// frame of the hand controller.
#[derive(Clone, Debug)]
struct Out {
    bytes: Vec<u8>,
    text: String,
    expect: Expect,
    delay: Duration,
    /// `liaison`, `relay`, `lane`: said in the event `exchange_failed`.
    source: &'static str,
    /// A `:GXAS#` of the liaison: its valid reply is a reading, and ends a reconciliation (D4).
    gxas: bool,
}

/// The liaison.
pub struct Liaison<W: Wire, C: SystemClock> {
    cfg: Config,
    wire: W,
    clock: C,
    server: Server,
    heartbeat: Option<HeartbeatSender>,
    events: EventLog,
    queue: VecDeque<Work>,
    instance: u64,
    line: String,
    // --- the line
    reconcile: bool,
    /// The last exchange had a valid reply with nothing after its `#`: its reset of the failures in
    /// a row waits for the next silence (rule 4 of [`Liaison::exchange_out`]). Its frame, for the
    /// reason of a loss.
    reset_pending: Option<String>,
    line_broken: bool,
    stats: ExchangeStats,
    // --- the session
    session: Session,
    in_session: bool,
    attempts: u64,
    first_opening: bool,
    /// An opening is under way: the requests that come meanwhile wait for its end.
    opening: bool,
    /// The last turn of the loop was an opening.
    just_opened: bool,
    last_opening_failure: Option<String>,
    next_open_at: Duration,
    next_poll_at: Duration,
    next_recheck_at: Duration,
    // --- what the liaison knows
    versions: Option<Versions>,
    settings: Option<Settings>,
    site: Option<Site>,
    mount: Option<(u64, Duration, MountStatus)>,
    readings: u64,
    hypotheses: Hypotheses,
    reboot_state: bool,
    board_restarted_at: Option<Duration>,
    before_loss: Option<MountStatus>,
    time: TimeKeeper,
    serialization: Serialization,
    model: Option<ModelReading>,
    // --- the relay of the hand controller, the lane's stop line (1c)
    relay: Option<Relay>,
    relay_stats: RelayStats,
    /// Refusals not said yet, of the relay (the last peer refused) and of the socket, and when
    /// each was last said: at most once per [`REFUSALS_SAID_EVERY`].
    relay_refused: Option<(String, u64)>,
    relay_refused_said: Option<Duration>,
    socket_refused: u64,
    socket_refused_said: Option<Duration>,
    handset: HandsetState,
    /// The identification readings answered in the hand controller's attempt under way, and its
    /// `:GVP#` was `TeenAstro#`.
    ident: [bool; 5],
    ident_product: bool,
    /// In a `:AA#` session, a reading has shown a reference taken (byte 99 at 1).
    aa_ref_seen: bool,
    stop_line: Option<StopLine>,
    release: Option<Release>,
    /// Proposition 11: the opening read a guiding « buttons »; read it again then.
    orphan_check: Option<Duration>,
    // --- the rate offset (K4)
    rate: RateKeeper,
    /// The frame of the hand controller being served, if any: a change of the rate offset read
    /// after it names it.
    relaying: Option<String>,
    /// An operation a client asked for is being served: a point of the commissioning its readings
    /// change is said with the cause `request`.
    operating: bool,
    // --- the commissioning, read (MeS § 3)
    commissioning: Commissioner,
    /// The next re-reading of `:GXCS#`, `‹relecture mise en service›` after the last.
    next_commissioning_at: Duration,
    // --- the loop
    last_service: Option<Duration>,
    next_publish_at: Duration,
    next_heartbeat_at: Duration,
    state_seq: u64,
}

fn ns(d: Duration) -> u64 {
    u64::try_from(d.as_nanos()).unwrap_or(u64::MAX)
}

/// The next instant of a fixed cadence: `period` after `previous`, or after `now` if the loop is
/// behind.
fn next_tick(previous: Duration, period: Duration, now: Duration) -> Duration {
    let next = previous + period;
    if next <= now { now + period } else { next }
}

impl<W: Wire, C: SystemClock> Liaison<W, C> {
    /// A liaison on `wire`, listening at `paths.socket`. It opens nothing on the line before it
    /// runs.
    pub fn new(cfg: Config, wire: W, clock: C, paths: &Paths) -> io::Result<Liaison<W, C>> {
        let now = wire.now();
        let instance = ns(now);
        let hello = Hello {
            protocol: PROTOCOL,
            peer: PUBLISHER.to_string(),
            software: SOFTWARE.to_string(),
            instance: Some(instance),
            actions: OPERATIONS
                .iter()
                .map(|op| ActionInfo {
                    name: op.name.to_string(),
                    judged: op.judged,
                })
                .collect(),
        };
        let server = Server::bind(&paths.socket, hello, cfg.outbox, cfg.max_clients)?;
        let heartbeat = match &paths.supervisor {
            Some(path) => Some(HeartbeatSender::new(path, PUBLISHER, ns(cfg.heartbeat))?),
            None => None,
        };
        let time = TimeKeeper::new(paths.time_origin.clone(), cfg.clock_tolerance);
        let rate = RateKeeper::new(paths.rate_offset_mark.clone());
        let line = wire.describe();
        let relay = match &paths.relay {
            Some(address) => Some(Relay::bind(address)?),
            None => None,
        };
        let relay_stats = RelayStats {
            listening: relay.as_ref().map(|r| r.address().to_string()),
            ..RelayStats::default()
        };
        Ok(Liaison {
            events: EventLog::new(PUBLISHER, cfg.events_kept),
            queue: VecDeque::new(),
            instance,
            line,
            reconcile: false,
            reset_pending: None,
            line_broken: false,
            stats: ExchangeStats::default(),
            session: Session::Searching { attempts: 0 },
            in_session: false,
            attempts: 0,
            first_opening: true,
            opening: false,
            just_opened: false,
            last_opening_failure: None,
            next_open_at: now,
            next_poll_at: now,
            next_recheck_at: now,
            versions: None,
            settings: None,
            site: None,
            mount: None,
            readings: 0,
            hypotheses: Hypotheses {
                h1: Check::Unknown,
                h3: Check::Unknown,
                h4: Check::Unknown,
                h5: Check::Unknown,
                h6: Check::Unknown,
            },
            reboot_state: false,
            board_restarted_at: None,
            before_loss: None,
            time,
            serialization: Serialization::default(),
            model: None,
            relay,
            relay_stats,
            relay_refused: None,
            relay_refused_said: None,
            socket_refused: 0,
            socket_refused_said: None,
            handset: HandsetState::default(),
            ident: [false; 5],
            ident_product: false,
            aa_ref_seen: false,
            stop_line: None,
            release: None,
            orphan_check: None,
            rate,
            relaying: None,
            operating: false,
            commissioning: Commissioner::new(),
            next_commissioning_at: now,
            last_service: None,
            next_publish_at: now,
            next_heartbeat_at: now,
            state_seq: 0,
            cfg,
            wire,
            clock,
            server,
            heartbeat,
        })
    }

    // --- running ------------------------------------------------------------------------------

    /// Runs the loop for `duration` on the line's clock.
    pub fn run_for(&mut self, duration: Duration) {
        let until = self.wire.now() + duration;
        self.run_until(until);
    }

    /// Runs the loop until `until` on the line's clock.
    pub fn run_until(&mut self, until: Duration) {
        while self.wire.now() < until {
            self.step(until);
        }
    }

    /// Runs the loop for ever.
    pub fn run(&mut self) -> ! {
        loop {
            let horizon = self.wire.now() + Duration::from_secs(3600);
            self.step(horizon);
        }
    }

    fn now(&self) -> Duration {
        self.wire.now()
    }

    /// One turn of the loop: serve, then one piece of work on the line, or a wait for the next.
    fn step(&mut self, horizon: Duration) {
        self.service();
        let now = self.now();
        // The liaison's own work when it is due — the opening, the reading of the state, the stop
        // line, the re-readings — then the queue: a hand controller that polls without a pause
        // never starves them, and waits at most one of them.
        if !self.in_session {
            self.refuse_queue();
            // An opening lasts longer than ‹période de reprise› on a mute line (its ‹délai max›):
            // the next is due as it ends. One frame of the hand controller passes between two.
            let after_opening = std::mem::take(&mut self.just_opened) && !self.queue.is_empty();
            if now >= self.next_open_at && !after_opening {
                self.open();
                self.just_opened = true;
                return;
            }
        } else {
            if self.reconcile || now >= self.next_poll_at {
                self.poll();
                return;
            }
            if let Some(at) = self.stop_line.as_ref().map(|l| l.deadline)
                && now >= at
            {
                self.advance_stop_line();
                return;
            }
            if let Some(at) = self.orphan_check
                && now >= at
            {
                self.check_orphan();
                return;
            }
            if let Some(at) = self.release.as_ref().map(|r| r.deadline)
                && now >= at
            {
                self.release_unread();
                return;
            }
            if let Some(at) = self.rate.lease_until()
                && now >= at
            {
                self.rate_lease_ended();
                return;
            }
            if let Some(at) = self.rate.cancel_due_at()
                && now >= at
            {
                self.rate_cancel_due();
                return;
            }
            if self.needs_recheck() && now >= self.next_recheck_at {
                self.recheck();
                return;
            }
            if now >= self.next_commissioning_at {
                self.reread_commissioning();
                return;
            }
        }
        // Then the queue, in session or not: the relay passes the hand controller's frames between
        // two openings too (CT § 0, « Une hypothèse fausse »).
        if let Some(work) = self.queue.pop_front() {
            self.run_work(work);
            return;
        }
        let next = if self.in_session {
            let mut next = self.next_poll_at.min(self.next_commissioning_at);
            if self.needs_recheck() {
                next = next.min(self.next_recheck_at);
            }
            for at in [
                self.stop_line.as_ref().map(|l| l.deadline),
                self.orphan_check,
                self.release.as_ref().map(|r| r.deadline),
                self.rate.lease_until(),
                self.rate.cancel_due_at(),
            ]
            .into_iter()
            .flatten()
            {
                next = next.min(at);
            }
            next
        } else {
            self.next_open_at
        };
        match self.wait(next.min(horizon), true) {
            Ok(bytes) if !bytes.is_empty() => {
                // Read while the loop waited, they would have been drained by the next silence:
                // the trail of the last exchange (rule 2 of `exchange_out`).
                self.trailing_bytes(&bytes);
            }
            Ok(_) => {}
            Err(e) => self.line_lost(&e.to_string()),
        }
    }

    /// Waits on the line until `until` or a byte, serving between the slices. `idle`: also stops
    /// when a request waits and the session can serve it.
    ///
    /// **At `until`, the line is read once more, without waiting** (#159): what is in the buffer
    /// then is returned — a reply already there at its deadline is received, not lost. The
    /// deadline is past when the loop comes back from serving its socket (`service`), or from a
    /// preemption, after it: the bytes may have come well within it, and only the liaison was late
    /// to look. The reasons:
    /// - `‹délai(c)›` bounds the board's answer (CT D3), not the liaison's turn: counting such a
    ///   reply lost would charge the board with the liaison's lateness, set off D4 (a `:GXAS#`
    ///   first, a failure counted toward `‹N échecs›`), and lose the session on a loaded Pi;
    /// - B1, « before each send, the reception buffer is emptied » (CT D1, point 1: `‹silence›`
    ///   without a byte, **then the buffer emptied**): without this read, a `‹silence›` ended by a
    ///   late turn would be taken for silence with bytes still in the buffer, and the next frame
    ///   written over them — they would be read as its reply;
    /// - B3, « every wait is bounded »: the read at `until` does not wait, so the wait ends at
    ///   `until`, plus one read of what is there. A caller that loops on the same `until` bounds
    ///   its loop itself (`read_reply` by the reply's length, `silence` by `max_drain`, the
    ///   opening's residue by leaving at `until`);
    /// - upstream's hand controller looks at the time before the buffer
    ///   (`LX200Client.cpp:85-92, 102-105`), but it turns without pause on a microcontroller nothing
    ///   preempts: its window is a few microseconds. The liaison's is a turn of its loop.
    ///
    /// A broken line is not read (it waits for its reopening).
    fn wait(&mut self, until: Duration, idle: bool) -> io::Result<Vec<u8>> {
        loop {
            let now = self.now();
            if now >= until {
                if self.line_broken {
                    return Ok(Vec::new());
                }
                return self.wire.read(now);
            }
            let slice = (now + self.cfg.service).min(until);
            if self.line_broken {
                self.wire.sleep_until(slice);
            } else {
                let bytes = self.wire.read(slice)?;
                if !bytes.is_empty() {
                    return Ok(bytes);
                }
            }
            self.service();
            if idle && !self.queue.is_empty() {
                return Ok(Vec::new());
            }
        }
    }

    /// Serves the socket, the publication and the heartbeat. Never waits.
    fn service(&mut self) {
        let now = self.now();
        if let Some(last) = self.last_service {
            let gap = now.saturating_sub(last);
            if gap > self.cfg.freeze {
                // Degradation S34: nothing read before the freeze is current any more.
                self.next_poll_at = now;
                self.emit(event::LOOP_FROZE, json!({ "gap_ns": ns(gap) }));
            }
        }
        self.last_service = Some(now);
        for inbound in self.server.poll() {
            self.inbound(inbound);
        }
        self.serve_relay();
        self.say_bounds(now);
        if now >= self.next_publish_at {
            self.publish();
            self.next_publish_at = next_tick(self.next_publish_at, self.cfg.publish, now);
        }
        if now >= self.next_heartbeat_at {
            if let Some(heartbeat) = &mut self.heartbeat {
                heartbeat.beat(ns(now));
            }
            self.next_heartbeat_at = next_tick(self.next_heartbeat_at, self.cfg.heartbeat, now);
        }
        self.server.flush();
    }

    // --- the socket ---------------------------------------------------------------------------

    fn inbound(&mut self, inbound: Inbound) {
        match inbound {
            Inbound::Subscribe { client, subscribe } => {
                self.server.subscribe(client, &subscribe);
                if let (true, Some(since)) = (subscribe.events, subscribe.since) {
                    let replay = self.events.since(since);
                    if let Some(gap) = replay.gap {
                        self.server.send(client, &Message::Gap(gap));
                    }
                    for e in replay.events {
                        self.server.send(client, &Message::Event(e));
                    }
                }
                if subscribe.states {
                    self.next_publish_at = self.now();
                }
            }
            Inbound::Request {
                client,
                request,
                protocol,
            } => {
                let Some(op) = ops::find(&request.action) else {
                    let detail = format!("the liaison has no action {:?}", request.action);
                    self.refuse(client, &request, Reason::UnknownAction, detail);
                    return;
                };
                if !ops::known_to(op, protocol) {
                    // An action newer than the client's protocol: it does not know it (§ 10.7).
                    let detail = format!(
                        "{} came with the protocol {}; the client said {protocol}",
                        op.name, op.since
                    );
                    self.refuse(client, &request, Reason::UnknownAction, detail);
                    return;
                }
                let args = match op.args {
                    Args::None if ops::no_arguments(&request.args) => Ok(()),
                    Args::None => Err(Refusal {
                        reason: Reason::BadRequest,
                        detail: format!("{} takes no arguments", op.name),
                    }),
                    Args::Rates => ops::rates(&request.args).map(|_| ()),
                };
                if let Err(Refusal { reason, detail }) = args {
                    self.refuse(client, &request, reason, detail);
                    return;
                }
                if !self.in_session && !self.opening {
                    let reason = self.session_reason();
                    let detail = format!("{} not run: no session on the line", op.name);
                    self.refuse(client, &request, reason, detail);
                    return;
                }
                let waiting = self.operations_queued();
                if waiting >= self.cfg.queue {
                    let detail = format!("{waiting} requests wait already");
                    self.refuse(client, &request, Reason::QueueFull, detail);
                    return;
                }
                let queued_at = self.now();
                self.queue.push_back(Work::Operation(Queued {
                    client,
                    request,
                    op,
                    queued_at,
                }));
                self.serialization.queued = self.operations_queued() as u32;
            }
        }
    }

    /// Says what went past the bounds of the clients: the clients of the socket closed for their
    /// outbox, each; the connections refused, at the socket and at the relay, together, at most
    /// once per [`REFUSALS_SAID_EVERY`].
    fn say_bounds(&mut self, now: Duration) {
        for closure in self.server.take_closures() {
            self.emit(
                event::CLIENT_CLOSED,
                json!({
                    "client": closure.client, "peer": closure.peer, "reason": Reason::OverLimit,
                    "detail": closure.detail, "goodbye": closure.goodbye,
                }),
            );
        }
        self.socket_refused += self.server.take_refused();
        let due = |said: Option<Duration>| said.is_none_or(|at| now >= at + REFUSALS_SAID_EVERY);
        if self.socket_refused > 0 && due(self.socket_refused_said) {
            let count = std::mem::take(&mut self.socket_refused);
            self.socket_refused_said = Some(now);
            self.emit(
                event::CLIENT_REFUSED,
                json!({
                    "count": count, "clients": self.server.clients(),
                    "max_clients": self.cfg.max_clients,
                }),
            );
        }
        if self.relay_refused.is_some() && due(self.relay_refused_said) {
            let (peer, count) = self.relay_refused.take().expect("refusals to say");
            self.relay_refused_said = Some(now);
            self.emit(
                event::HANDSET_REFUSED,
                json!({
                    "peer": peer, "count": count,
                    "why": "one connection at a time: a hand controller is connected",
                }),
            );
        }
    }

    fn refuse(&mut self, client: u64, request: &Request, reason: Reason, detail: String) {
        self.respond(
            client,
            request,
            Outcome::Refused {
                reason,
                detail: detail.clone(),
            },
            None,
            None,
            None,
        );
    }

    fn respond(
        &mut self,
        client: u64,
        request: &Request,
        outcome: Outcome,
        waited: Option<Duration>,
        ran: Option<Duration>,
        judged_on: Option<Readback>,
    ) {
        if let Outcome::Refused { reason, detail } = &outcome {
            self.emit(
                event::REFUSED,
                json!({ "action": request.action, "id": request.id, "reason": reason, "detail": detail }),
            );
        }
        let response = Message::Response(Response {
            id: Some(request.id),
            outcome,
            waited_ns: waited.map(ns),
            ran_ns: ran.map(ns),
            judged_on,
        });
        if !self.server.send(client, &response) {
            self.emit(
                event::ORPHANED,
                json!({ "action": request.action, "id": request.id }),
            );
        }
        self.server.flush();
    }

    /// The state, now.
    pub fn state(&self) -> LiaisonState {
        let now = self.now();
        LiaisonState {
            software: SOFTWARE.to_string(),
            line: self.line.clone(),
            session: self.session.clone(),
            hypotheses: self.hypotheses.clone(),
            versions: self.versions.clone(),
            mount: self
                .mount
                .as_ref()
                .map(|(reading, at, status)| MountReading {
                    reading: *reading,
                    read_at_ns: ns(*at),
                    age_ns: ns(now.saturating_sub(*at)),
                    status: status.clone(),
                }),
            site: self.site.clone(),
            settings: self.settings.clone(),
            reboot_state: self.reboot_state,
            board_restarted_at_ns: self.board_restarted_at.map(ns),
            time: self.time.state(),
            exchanges: self.stats.clone(),
            serialization: Serialization {
                queued: self.operations_queued() as u32,
                ..self.serialization.clone()
            },
            clients: self.server.clients(),
            model: self.model.clone(),
            handset: self.handset.clone(),
            relay: RelayStats {
                wait: Serialization {
                    queued: self.relayed_queued() as u32,
                    ..self.relay_stats.wait.clone()
                },
                outbox_peak_bytes: self
                    .relay
                    .as_ref()
                    .map_or(0, |r| u32::try_from(r.outbox_peak()).unwrap_or(u32::MAX)),
                ..self.relay_stats.clone()
            },
            socket: self.server.stats(),
            rate_offset: self.rate.state(now),
            mount_type: self
                .mount
                .as_ref()
                .map(|(_, _, status)| MountType::of(status.mount_type)),
            commissioning: self.commissioning.state().clone(),
            configuration: self.commissioning.configuration().cloned(),
        }
    }

    /// Operations waiting in the queue.
    fn operations_queued(&self) -> usize {
        self.queue
            .iter()
            .filter(|w| matches!(w, Work::Operation(_)))
            .count()
    }

    /// Frames of the hand controller waiting in the queue.
    fn relayed_queued(&self) -> usize {
        self.queue
            .iter()
            .filter(|w| matches!(w, Work::Relayed { .. }))
            .count()
    }

    /// Where the relay listens.
    pub fn relay_address(&self) -> Option<std::net::SocketAddr> {
        self.relay.as_ref().map(Relay::address)
    }

    fn publish(&mut self) {
        self.state_seq += 1;
        let body = serde_json::to_value(self.state()).expect("the state encodes");
        let message = Message::State(State {
            publisher: PUBLISHER.to_string(),
            seq: self.state_seq,
            at_ns: ns(self.now()),
            body,
        });
        self.server.publish_state(&message);
    }

    /// Records an event, journals it (`journal`: never waits, lost and counted
    /// when the journal does not take it), and publishes it.
    fn emit(&mut self, kind: &str, body: Value) {
        let event = self.events.push(ns(self.now()), kind, body);
        journal::line(format!(
            "liaison: event {} {} {}",
            event.seq, event.kind, event.body
        ));
        self.server.publish_event(&Message::Event(event));
        self.server.flush();
    }

    /// When this run of the liaison started, on its clock: its `instance`.
    pub fn instance(&self) -> u64 {
        self.instance
    }

    /// The number of the last event.
    pub fn last_event(&self) -> u64 {
        self.events.last()
    }

    // --- the time -----------------------------------------------------------------------------

    /// **The entry point of the setting by hand** (proposition 1), for the relay of the hand
    /// controller (1c): the liaison relayed a setting of the time, of the date, or of both, and the
    /// board accepted it. See [`TimeKeeper::manual`].
    pub fn relayed_time_setting(&mut self, setting: Setting) {
        for (kind, body) in self.time.manual(setting) {
            self.emit(kind, body);
        }
    }

    // --- the line -----------------------------------------------------------------------------

    /// One exchange of a [`Frame`] of the liaison, D1 to D4.
    fn exchange(&mut self, frame: Frame) -> Result<Vec<u8>, Failure> {
        let out = self.out_frame(frame);
        self.exchange_out(&out)
    }

    fn out_frame(&self, frame: Frame) -> Out {
        Out {
            bytes: frame.bytes().to_vec(),
            text: frame.text().to_string(),
            expect: Expect::Hash {
                max: frame.max_reply(),
                check: Some(frame),
            },
            delay: match frame.delay() {
                crate::frame::Delay::Command => self.cfg.delay,
                crate::frame::Delay::Gxas => self.cfg.delay_gxas,
            },
            source: "liaison",
            gxas: frame == Frame::Gxas,
        }
    }

    /// One exchange, D1 to D4: `‹silence›` then the bytes drained (unexpected: D4); in session,
    /// after an expired delay, an invalid reply or unexpected bytes, a `:GXAS#` first; the frame in
    /// one write; its reply read in its form, the delay starting again at each byte (D3).
    ///
    /// **To which exchange unexpected bytes belong, and how they count** [arbitrage de
    /// l'architecte, 2026-10-18] (CT D4: `‹N échecs›` failed exchanges in a row lose the session,
    /// polluted ones included; DG § 3.1):
    /// 1. bytes received after the `#` of a reply pollute the exchange of that reply;
    /// 2. bytes drained by the silence of an exchange pollute the exchange **before** it, whose
    ///    trail they are — not the one that starts: a `:GXAS#` whose silence drained bytes still
    ///    ends a reconciliation if its own reply is valid and clean. Bytes read while the loop
    ///    waits between two exchanges are the same trail, read earlier (`step`);
    /// 3. a polluted exchange is a failure in a row, counted toward `‹N échecs›`; an exchange
    ///    already counted failed (delay expired, invalid reply) is not counted twice for a trail;
    /// 4. the reset of the count is acquired only at the next silence: a valid reply with nothing
    ///    after its `#` resets it conditionally (`reset_pending`); if the next silence drains bytes
    ///    that exchange was polluted, the reset is cancelled and the failure counted; if it drains
    ///    nothing, the reset is acquired;
    /// 5. a polluted `:GXAS#` does not end a reconciliation: unexpected bytes set it again.
    ///
    /// A polluted exchange emits no `exchange_failed` and counts in `failed` no more: it counts in
    /// the failures in a row only. Its valid reply stays usable — it was checked by its form; the
    /// count changes, not the decoding: the frame's caller gets it, and a polluted `:GXAS#` of
    /// reconciliation is taken as a reading (its checksum held). When the session is lost on a
    /// pollution, `session_lost` says so; a frame not yet sent then is not sent (D5 comes next):
    /// [`Failure::SessionLost`].
    ///
    /// Bounded (B3): each turn of the loop is bounded (`silence` by `max_drain`, the read by the
    /// reply's form and its delay), and a turn after a reconciliation either ends the loop or adds
    /// a failure in a row: at most `‹N échecs›` reconciliations, then the frame (the test
    /// `engine::bound`).
    fn exchange_out(&mut self, out: &Out) -> Result<Vec<u8>, Failure> {
        loop {
            let drained = match self.silence() {
                Ok(drained) => drained,
                Err(failure) => {
                    self.fail(out, &failure);
                    return Err(failure);
                }
            };
            if drained.is_empty() {
                self.reset_acquired();
            } else if let Some(why) = self.trailing_bytes(&drained) {
                return Err(Failure::SessionLost(why));
            }
            let reconciling = self.in_session && self.reconcile;
            let gxas = self.out_frame(Frame::Gxas);
            let sent = if reconciling { &gxas } else { out };
            if reconciling {
                self.stats.reconciliations += 1;
            }
            self.stats.exchanges += 1;
            if let Err(e) = self.wire.write(&sent.bytes) {
                let failure = Failure::Line(e.to_string());
                self.fail(sent, &failure);
                return Err(failure);
            }
            match self.read_reply(sent) {
                Ok((reply, extra)) => {
                    let lost = if extra.is_empty() {
                        if sent.gxas {
                            self.reconcile = false;
                        }
                        self.reset_pending = Some(sent.text.clone());
                        None
                    } else {
                        self.unexpected_bytes(&extra);
                        self.polluted(&sent.text)
                    };
                    if reconciling {
                        self.take_reading(&reply);
                        if let Some(why) = lost {
                            return Err(Failure::SessionLost(why));
                        }
                        continue;
                    }
                    return Ok(reply);
                }
                Err(failure) => {
                    self.fail(sent, &failure);
                    return Err(failure);
                }
            }
        }
    }

    /// Rule 4 of [`Liaison::exchange_out`]: the silence after a valid, clean reply drained nothing;
    /// the reset of the failures in a row is acquired.
    fn reset_acquired(&mut self) {
        if self.reset_pending.take().is_some() {
            self.stats.consecutive_failures = 0;
        }
    }

    /// Rule 2 of [`Liaison::exchange_out`]: bytes after the last exchange, drained by a silence or
    /// read while the loop waited. Unexpected (D1, D4); if that exchange's reset was pending, they
    /// polluted it (rule 4). The reason, if the session was lost on it.
    fn trailing_bytes(&mut self, bytes: &[u8]) -> Option<String> {
        self.unexpected_bytes(bytes);
        let frame = self.reset_pending.take()?;
        self.polluted(&frame)
    }

    /// Rules 1 to 3 of [`Liaison::exchange_out`]: the exchange of `frame` was polluted, a failure
    /// in a row; no `exchange_failed`, nothing in `failed`. In session, at `‹N échecs›`, the session
    /// is lost: the reason.
    fn polluted(&mut self, frame: &str) -> Option<String> {
        self.stats.consecutive_failures += 1;
        if !self.in_session || self.stats.consecutive_failures < self.cfg.failures {
            return None;
        }
        let why = format!(
            "{} failed exchanges in a row, the last {frame} polluted: bytes came after its reply",
            self.stats.consecutive_failures
        );
        self.lose_session(&why);
        Some(why)
    }

    /// D1, point 1: `‹silence›` without a byte; what came meanwhile is returned. A line that never
    /// falls silent is given up after `max_drain`.
    fn silence(&mut self) -> Result<Vec<u8>, Failure> {
        let start = self.now();
        let mut drained = Vec::new();
        loop {
            let until = self.now() + self.cfg.silence;
            let bytes = self
                .wait(until, false)
                .map_err(|e| Failure::Line(e.to_string()))?;
            if bytes.is_empty() {
                return Ok(drained);
            }
            drained.extend(bytes);
            if self.now().saturating_sub(start) > self.cfg.max_drain {
                return Ok(drained);
            }
        }
    }

    /// The reply of `out`, in its form, and the bytes that came after it in the same read.
    fn read_reply(&mut self, out: &Out) -> Result<(Vec<u8>, Vec<u8>), Failure> {
        let (max, check) = match out.expect {
            Expect::Nothing => return Ok((Vec::new(), Vec::new())),
            Expect::One | Expect::OneOf(_) => (1, None),
            Expect::Hash { max, check } => (max, check),
        };
        let mut reply = Vec::new();
        let mut deadline = self.now() + out.delay;
        loop {
            let bytes = self
                .wait(deadline, false)
                .map_err(|e| Failure::Line(e.to_string()))?;
            if bytes.is_empty() {
                return Err(Failure::Timeout { got: reply });
            }
            if matches!(out.expect, Expect::One) {
                return Ok((bytes[..1].to_vec(), bytes[1..].to_vec()));
            }
            if let Expect::OneOf(allowed) = out.expect {
                if !allowed.contains(&bytes[0]) {
                    return Err(Failure::Invalid {
                        reply: bytes[..1].to_vec(),
                        why: format!(
                            "{} answers {}, not {:?}",
                            out.text,
                            escaped(allowed),
                            escaped(&bytes[..1])
                        ),
                    });
                }
                return Ok((bytes[..1].to_vec(), bytes[1..].to_vec()));
            }
            for (i, &b) in bytes.iter().enumerate() {
                reply.push(b);
                if b == b'#' {
                    if let Some(frame) = check {
                        frame.check(&reply).map_err(|why| Failure::Invalid {
                            reply: reply.clone(),
                            why,
                        })?;
                    }
                    return Ok((reply, bytes[i + 1..].to_vec()));
                }
                if reply.len() > max {
                    return Err(Failure::Invalid {
                        why: format!("a reply of {} longer than its form", out.text),
                        reply,
                    });
                }
            }
            deadline = self.now() + out.delay;
        }
    }

    /// D4: the failure counted; the next exchange is a `:GXAS#`; `‹N échecs›` in a row, or the
    /// line itself gone, and the session is lost.
    fn fail(&mut self, out: &Out, failure: &Failure) {
        debug_assert!(
            !matches!(failure, Failure::SessionLost(_)),
            "never a failed exchange"
        );
        self.stats.failed += 1;
        match failure {
            Failure::Timeout { .. } => self.stats.timeouts += 1,
            Failure::Invalid { .. } => self.stats.invalid_replies += 1,
            Failure::Line(_) => self.line_broken = true,
            Failure::SessionLost(_) => {}
        }
        // Counted here: a trail after it does not count it again (rule 3 of `exchange_out`).
        self.reset_pending = None;
        self.stats.consecutive_failures += 1;
        self.reconcile = true;
        let bytes = match failure {
            Failure::Timeout { got } => escaped(got),
            Failure::Invalid { reply, .. } => escaped(reply),
            Failure::Line(_) | Failure::SessionLost(_) => String::new(),
        };
        if !self.in_session {
            // Out of session the openings fail as expected: the event `opening_failed` says it once.
            return;
        }
        self.emit(
            event::EXCHANGE_FAILED,
            json!({ "frame": out.text, "source": out.source, "failure": failure.name(), "detail": failure.describe(), "bytes": bytes }),
        );
        if matches!(failure, Failure::Line(_)) {
            self.lose_session(&failure.describe());
        } else if self.stats.consecutive_failures >= self.cfg.failures {
            self.lose_session(&format!(
                "{} failed exchanges in a row, the last {}",
                self.stats.consecutive_failures,
                failure.describe()
            ));
        }
    }

    /// Bytes nobody asked for: journaled; in session, the next exchange is a `:GXAS#` (D1, D4).
    fn unexpected_bytes(&mut self, bytes: &[u8]) {
        self.stats.unexpected_bytes += bytes.len() as u64;
        if self.in_session {
            self.reconcile = true;
        }
        self.emit(
            event::UNEXPECTED_BYTES,
            json!({ "bytes": escaped(bytes), "count": bytes.len() }),
        );
    }

    /// The line itself failed while the loop waited.
    fn line_lost(&mut self, why: &str) {
        self.line_broken = true;
        if self.in_session {
            self.lose_session(&format!("the line: {why}"));
        }
    }

    fn lose_session(&mut self, why: &str) {
        let now = self.now();
        self.in_session = false;
        self.before_loss = self.mount.as_ref().map(|(_, _, s)| s.clone());
        self.session = Session::Mute {
            since_ns: ns(now),
            attempts: 0,
        };
        self.attempts = 0;
        self.last_opening_failure = None;
        self.stats.session_losses += 1;
        self.reconcile = false;
        self.reset_pending = None;
        self.next_open_at = now + self.cfg.retry;
        // MeS § 3.1: the board may restart, be flashed or reconfigured; the opening reads it all.
        self.commissioning.session_lost();
        self.emit(
            event::SESSION_LOST,
            json!({ "failures": self.stats.consecutive_failures, "last": why }),
        );
        self.session_lost_for_the_relay();
    }

    /// A valid `:GXAS#`: the liaison's last reading.
    fn take_reading(&mut self, reply: &[u8]) -> (Readback, MountStatus) {
        let status = Gxas::parse(reply)
            .expect("a reply checked against its form")
            .status();
        let now = self.now();
        self.readings += 1;
        self.reboot_state = gxas::reboot_state(&status);
        self.mount = Some((self.readings, now, status.clone()));
        self.hypotheses_from_reading(&status);
        if self.in_session {
            for (kind, body) in self.time.reading(now, &status, &self.clock) {
                self.emit(kind, body);
            }
        }
        let readback = Readback {
            reading: self.readings,
            at_ns: ns(now),
        };
        self.observe_for_the_relay(readback, &status);
        self.rate_reading(readback, &status);
        if self.in_session {
            // MeS § 2.3: the tracking compensation, in the reading itself. The reading of the
            // opening is given at the opening, once the session is open.
            let cause = if self.relaying.is_some() {
                ReadCause::Relay
            } else if self.operating {
                ReadCause::Request
            } else {
                ReadCause::Period
            };
            self.commissioning_reading(readback, &status, cause);
        }
        (readback, status)
    }

    // --- the commissioning, read (MeS § 3) -----------------------------------------------------

    /// The tracking compensation and the mount type of a `:GXAS#` of the session (MeS § 2.3).
    fn commissioning_reading(&mut self, readback: Readback, s: &MountStatus, cause: ReadCause) {
        let changes = self.commissioning.gxas(
            s.tracking_compensation,
            s.mount_type,
            readback.reading,
            readback.at_ns,
        );
        self.commissioning_changed(changes, cause);
    }

    /// The event `commissioning_read`, for each point whose status a reading changed (MeS
    /// §§ 3.3, 4.4): the point, before, after, the cause, and `done` after the reading.
    fn commissioning_changed(&mut self, changes: Vec<Change>, cause: ReadCause) {
        let done = self.commissioning.state().done;
        for c in changes {
            self.emit(
                event::COMMISSIONING_READ,
                json!({ "point": c.point, "before": c.before, "after": c.after, "cause": cause, "done": done }),
            );
        }
    }

    /// The event `configuration_changed`, for each axis whose configuration a reading of `:GXCS#`
    /// changed (`7_Docs/contrat-enregistrement.md` § 10, S2): the values before and after, the
    /// cause, and the date of the reading.
    fn configuration_changed(&mut self, changes: Vec<AxisChange>, cause: ReadCause) {
        let Some(read_at_ns) = self.commissioning.configuration().map(|c| c.read_at_ns) else {
            return;
        };
        for c in changes {
            self.emit(
                event::CONFIGURATION_CHANGED,
                json!({ "axis": c.axis, "changes": c.changes, "cause": cause, "read_at_ns": read_at_ns }),
            );
        }
    }

    /// Every `‹relecture mise en service›`, when the line is free: `:GXCS#`, the microsteps and the
    /// configuration (MeS § 3.3) — and `:GVb#`, `:GVB#` too while the hardware floor is unread,
    /// its reading at the opening having failed without losing the session.
    fn reread_commissioning(&mut self) {
        self.next_commissioning_at = self.now() + self.cfg.commissioning;
        let scope = if self.commissioning.state().points.hardware.status
            == cyclops_messages::liaison::PointStatus::Unread
        {
            ops::Scope::All
        } else {
            ops::Scope::Configuration
        };
        let _ = ops::commissioning(self, ReadCause::Period, scope);
    }

    // --- the hypotheses -----------------------------------------------------------------------

    fn set_hypothesis(&mut self, name: &str, check: Check) {
        let slot = match name {
            "h1" => &mut self.hypotheses.h1,
            "h3" => &mut self.hypotheses.h3,
            "h4" => &mut self.hypotheses.h4,
            "h5" => &mut self.hypotheses.h5,
            _ => &mut self.hypotheses.h6,
        };
        if *slot == check {
            return;
        }
        *slot = check.clone();
        self.emit(
            event::HYPOTHESIS,
            json!({ "hypothesis": name, "check": check }),
        );
    }

    fn hypotheses_from_reading(&mut self, s: &MountStatus) {
        // H3: the mount type, read and published — it blocks nothing, whatever it is (CT § 1,
        // H3). What is verified in alt-az only is said with it, in the state's `mount_type`.
        self.set_hypothesis("h3", Check::Holds);
        self.set_hypothesis(
            "h4",
            if s.motors {
                Check::Holds
            } else {
                Check::Broken {
                    detail: "motors off (byte 5 bit 3)".into(),
                }
            },
        );
        self.h6();
    }

    /// H6: encoders off; or push-to off and the re-sync mode off (CT H6).
    fn h6(&mut self) {
        let Some((_, _, s)) = &self.mount else {
            return;
        };
        let (encoders, push_to) = (s.encoders, s.push_to);
        let mode = self.settings.as_ref().map(|st| st.encoder_sync_mode);
        let check = if !encoders {
            Check::Holds
        } else if push_to {
            Check::Broken {
                detail: "push-to on (byte 5 bit 2), encoders on".into(),
            }
        } else {
            match mode {
                Some(0) => Check::Holds,
                Some(m) => Check::Broken {
                    detail: format!(":GXEO# {m}, encoders on"),
                },
                None => Check::Unknown,
            }
        };
        self.set_hypothesis("h6", check);
    }

    fn needs_recheck(&self) -> bool {
        matches!(self.hypotheses.h5, Check::Broken { .. })
            || matches!(self.hypotheses.h6, Check::Broken { .. })
    }

    /// Re-reads what `:GXAS#` does not show of a broken hypothesis (degradation S15, S16).
    fn recheck(&mut self) {
        self.next_recheck_at = self.now() + self.cfg.retry;
        let _ = ops::settings(self);
    }

    // --- the session --------------------------------------------------------------------------

    fn session_reason(&self) -> Reason {
        match self.session {
            Session::Searching { .. } => Reason::MountSearching,
            Session::Mute { .. } => Reason::MountMute,
            Session::UnexpectedVersion { .. } => Reason::MountUnexpectedVersion,
            Session::Identified { .. } => Reason::ExchangeFailed,
        }
    }

    /// Out of session, the requests are refused with the session's reason; the hand controller's
    /// frames stay, to pass between two openings.
    fn refuse_queue(&mut self) {
        let mut kept = VecDeque::new();
        while let Some(work) = self.queue.pop_front() {
            match work {
                Work::Operation(q) => {
                    let reason = self.session_reason();
                    let detail = format!("{} not run: no session on the line", q.op.name);
                    self.refuse(q.client, &q.request, reason, detail);
                }
                other => kept.push_back(other),
            }
        }
        self.queue = kept;
        self.serialization.queued = 0;
    }

    fn set_attempts(&mut self) {
        let attempts = self.attempts;
        match &mut self.session {
            Session::Searching { attempts: a }
            | Session::Mute { attempts: a, .. }
            | Session::UnexpectedVersion { attempts: a, .. } => *a = attempts,
            Session::Identified { .. } => {}
        }
    }

    fn opening_failed(&mut self, step: &str, why: String) {
        let key = format!("{step}: {why}");
        if self.last_opening_failure.as_ref() != Some(&key) {
            self.emit(
                event::OPENING_FAILED,
                json!({ "step": step, "why": why, "attempt": self.attempts }),
            );
            self.last_opening_failure = Some(key);
        }
    }

    fn opening_exchange(&mut self, frame: Frame, step: &str) -> Option<Vec<u8>> {
        match self.exchange(frame) {
            Ok(reply) => Some(reply),
            Err(failure) => {
                self.opening_failed(step, format!("{}: {}", frame.text(), failure.describe()));
                None
            }
        }
    }

    /// D5: the opening of the session.
    fn open(&mut self) {
        self.opening = true;
        self.try_open();
        self.opening = false;
    }

    fn try_open(&mut self) {
        self.attempts += 1;
        self.stats.openings += 1;
        self.next_open_at = self.now() + self.cfg.retry;
        self.set_attempts();
        if self.line_broken {
            if let Err(e) = self.wire.reopen() {
                self.opening_failed("line", e.to_string());
                return;
            }
            self.line_broken = false;
        }
        // 1. A lone `#`, ‹délai max›, ‹silence›, the buffer emptied: what came is the reply to the
        //    residue the `#` ran (CT § 2.6 ; F6).
        if let Err(e) = self.wire.write(b"#") {
            self.line_broken = true;
            self.opening_failed("line", e.to_string());
            return;
        }
        let mut residue = Vec::new();
        let until = self.now() + self.cfg.delay_max;
        loop {
            match self.wait(until, false) {
                Ok(bytes) if bytes.is_empty() => break,
                Ok(bytes) => {
                    residue.extend(bytes);
                    // Past `until`, each wait reads what is there (`wait`): a line that never
                    // falls silent would hold the opening here; `silence` drains the rest, bounded.
                    if self.now() >= until {
                        break;
                    }
                }
                Err(e) => {
                    self.line_broken = true;
                    self.opening_failed("line", e.to_string());
                    return;
                }
            }
        }
        match self.silence() {
            Ok(bytes) => residue.extend(bytes),
            Err(failure) => {
                self.opening_failed("residue", failure.describe());
                return;
            }
        }
        // 2. The versions (H1).
        let Some(product) = self.opening_exchange(Frame::Gvp, "versions") else {
            return;
        };
        let Some(version) = self.opening_exchange(Frame::Gvn, "versions") else {
            return;
        };
        let versions = Versions {
            product: String::from_utf8_lossy(&product[..product.len() - 1]).into_owned(),
            version: String::from_utf8_lossy(&version[..version.len() - 1]).into_owned(),
        };
        if !board_supported(&versions) {
            self.unexpected_version(versions);
            return;
        }
        // 3. What checks the hypotheses: refraction and encoders, the state, the site.
        let Some(rg) = self.opening_exchange(Frame::Gxrg, "hypotheses") else {
            return;
        };
        let Some(rt) = self.opening_exchange(Frame::Gxrt, "hypotheses") else {
            return;
        };
        let Some(eo) = self.opening_exchange(Frame::Gxeo, "hypotheses") else {
            return;
        };
        let Some(state) = self.opening_exchange(Frame::Gxas, "state") else {
            return;
        };
        let Some(latitude) = self.opening_exchange(Frame::Gtf, "site") else {
            return;
        };
        let Some(longitude) = self.opening_exchange(Frame::Ggf, "site") else {
            return;
        };
        // The reply to the residue, if any, is told apart by the model's stars too (S10).
        let stars = if residue.is_empty() {
            None
        } else {
            match self.opening_exchange(Frame::Gxan, "residue") {
                Some(reply) => Some(reply[0] - b'0'),
                None => return,
            }
        };

        // The session is open.
        let now = self.now();
        let first = self.first_opening;
        self.first_opening = false;
        self.learn_versions(versions.clone());
        self.learn_settings(Settings {
            refraction_goto: rg[0] == b'y',
            refraction_tracking: rt[0] == b'y',
            encoder_sync_mode: eo[0] - b'0',
            read_at_ns: ns(now),
        });
        let text = |reply: &[u8]| String::from_utf8_lossy(&reply[..reply.len() - 1]).into_owned();
        let (latitude, longitude) = (text(&latitude), text(&longitude));
        self.learn_site(Site {
            latitude_deg: crate::frame::dms_degrees(&latitude).unwrap_or(f64::NAN),
            longitude_east_deg: -crate::frame::dms_degrees(&longitude).unwrap_or(f64::NAN),
            latitude,
            longitude,
            read_at_ns: ns(now),
        });
        let (opening_readback, status) = self.take_reading(&state);
        let read_at = self.mount.as_ref().map_or(now, |(_, at, _)| *at);
        self.in_session = true;
        self.session = Session::Identified { since_ns: ns(now) };
        self.commissioning_reading(opening_readback, &status, ReadCause::Opening);
        self.reconcile = false;
        self.stats.consecutive_failures = 0;
        self.last_opening_failure = None;
        let attempt = self.attempts;
        self.attempts = 0;
        if let Some(before) = self.before_loss.take()
            && self.reboot_state
            && !gxas::reboot_state(&before)
        {
            self.board_restarted_at = Some(now);
            self.emit(
                event::BOARD_RESTARTED,
                json!({ "before": { "tracking": before.tracking, "at_home": before.at_home, "park": before.park } }),
            );
            self.board_restarted_for_the_relay();
            self.rate.board_restarted();
        }
        for (kind, body) in
            self.time
                .opening(read_at, &status, self.reboot_state, first, &self.clock)
        {
            self.emit(kind, body);
        }
        if !residue.is_empty() {
            let class = residue::classify(&residue);
            self.emit(
                event::RESIDUE,
                json!({
                    "reply": escaped(&residue),
                    "class": class,
                    "slewing": status.slewing || status.goto_state != 0,
                    "tracking": status.tracking,
                    "alignment_phase": status.alignment_phase,
                    "alignment_star": status.alignment_star,
                    "aligned": status.aligned,
                    "stars": stars,
                }),
            );
        }
        self.emit(
            event::SESSION_OPENED,
            json!({ "versions": versions, "attempt": attempt }),
        );
        // The rate offset read at the opening: the mark, the signature (CT § 6.4, « À
        // l'ouverture »).
        self.rate_at_opening(first, opening_readback, &status);
        self.next_poll_at = now + self.cfg.poll;
        self.next_recheck_at = now + self.cfg.retry;
        // Proposition 11: a guiding « buttons » at the opening is read again a ‹période de
        // reprise› later.
        self.orphan_check =
            (status.guiding.state == gxas::GUIDING_BUTTONS).then(|| read_at + self.cfg.retry);
        // MeS § 3.3: the commissioning read at each opening; then again every ‹relecture mise en
        // service›.
        if self.in_session {
            let _ = ops::commissioning(self, ReadCause::Opening, ops::Scope::All);
        }
        self.next_commissioning_at = self.now() + self.cfg.commissioning;
    }

    fn unexpected_version(&mut self, versions: Versions) {
        let detail = format!("{}#, {}#", versions.product, versions.version);
        self.set_hypothesis("h1", Check::Broken { detail });
        let changed = !matches!(
            &self.session,
            Session::UnexpectedVersion { product, version, .. }
                if *product == versions.product && *version == versions.version
        );
        self.session = Session::UnexpectedVersion {
            product: versions.product.clone(),
            version: versions.version.clone(),
            attempts: self.attempts,
        };
        self.versions = Some(versions.clone());
        if changed {
            self.emit(
                event::UNEXPECTED_VERSION,
                json!({ "product": versions.product, "version": versions.version }),
            );
        }
    }

    /// A `:GXAS#` every `poll`.
    fn poll(&mut self) {
        self.next_poll_at = self.now() + self.cfg.poll;
        if let Ok(reply) = self.exchange(Frame::Gxas) {
            self.take_reading(&reply);
        }
    }

    // --- the operations -----------------------------------------------------------------------

    fn run_work(&mut self, work: Work) {
        match work {
            Work::Operation(q) => self.run_operation(q),
            Work::Relayed {
                connection,
                frame,
                queued_at,
            } => {
                self.relaying = Some(escaped(&frame));
                self.run_relayed(connection, frame, queued_at);
                self.relaying = None;
            }
            Work::HandsetGone => self.handset_gone(),
        }
    }

    fn run_operation(&mut self, q: Queued) {
        let started = self.now();
        let waited = started.saturating_sub(q.queued_at);
        let s = &mut self.serialization;
        s.served += 1;
        s.last_wait_ns = Some(ns(waited));
        s.max_wait_ns = s.max_wait_ns.max(ns(waited));
        s.total_wait_ns += ns(waited);
        s.queued = 0;
        self.operating = true;
        let (result, judged_on) = match q.op.own {
            Some(own) => {
                let done = match own {
                    Own::SetRateOffset => self.set_rate_offset(&q.request),
                    Own::CancelRateOffset => self.cancel_rate_offset(&q.request),
                };
                match done {
                    Ok((value, readback)) => (Ok(value), Some(readback)),
                    Err(refusal) => (Err(refusal), None),
                }
            }
            None => {
                let result = (q.op.run)(self, &q.request.args);
                match (result, q.op.judge) {
                    (Ok(value), Some(judge)) => match Reader::read_state(self) {
                        Ok((readback, status)) => (judge(readback, &status, value), Some(readback)),
                        Err(refusal) => (Err(refusal), None),
                    },
                    (result, _) => (result, None),
                }
            }
        };
        self.operating = false;
        let outcome = match result {
            Ok(result) => Outcome::Accepted { result },
            Err(Refusal { reason, detail }) => Outcome::Refused { reason, detail },
        };
        let ran = self.now().saturating_sub(started);
        self.respond(
            q.client,
            &q.request,
            outcome,
            Some(waited),
            Some(ran),
            judged_on,
        );
    }

    fn refusal(&self, failure: &Failure) -> Refusal {
        if self.in_session {
            Refusal {
                reason: Reason::ExchangeFailed,
                detail: failure.describe(),
            }
        } else {
            Refusal {
                reason: self.session_reason(),
                detail: format!("the session was lost: {}", failure.describe()),
            }
        }
    }
}

impl<W: Wire, C: SystemClock> Reader for Liaison<W, C> {
    fn read(&mut self, frame: Frame) -> Result<Vec<u8>, Refusal> {
        if !self.in_session {
            return Err(Refusal {
                reason: self.session_reason(),
                detail: "no session on the line".into(),
            });
        }
        self.exchange(frame).map_err(|f| self.refusal(&f))
    }

    fn read_state(&mut self) -> Result<(Readback, MountStatus), Refusal> {
        let reply = Reader::read(self, Frame::Gxas)?;
        Ok(self.take_reading(&reply))
    }

    fn learn_versions(&mut self, versions: Versions) {
        let check = if board_supported(&versions) {
            Check::Holds
        } else {
            Check::Broken {
                detail: format!("{}#, {}#", versions.product, versions.version),
            }
        };
        self.set_hypothesis("h1", check);
        self.versions = Some(versions);
    }

    fn learn_settings(&mut self, settings: Settings) {
        let check = if settings.refraction_goto || settings.refraction_tracking {
            Check::Broken {
                detail: format!(
                    ":GXrg# {}, :GXrt# {}",
                    if settings.refraction_goto { "y" } else { "n" },
                    if settings.refraction_tracking {
                        "y"
                    } else {
                        "n"
                    }
                ),
            }
        } else {
            Check::Holds
        };
        self.settings = Some(settings);
        self.set_hypothesis("h5", check);
        self.h6();
    }

    fn learn_site(&mut self, site: Site) {
        self.site = Some(site);
    }

    fn learn_model(&mut self, model: cyclops_messages::liaison::Model) {
        self.model = Some(ModelReading {
            model,
            read_at_ns: ns(self.now()),
        });
    }

    fn learn_commissioning(&mut self, reading: Reading, cause: ReadCause) -> Commissioning {
        // A reading whose exchanges lost the session is not this session's: the loss has made
        // every point unread (MeS § 3.1).
        if self.in_session {
            let changes = self.commissioning.read(reading, cause, ns(self.now()));
            self.commissioning_changed(changes.points, cause);
            self.configuration_changed(changes.configuration, cause);
        }
        self.commissioning.state().clone()
    }

    fn hypotheses(&self) -> Hypotheses {
        self.hypotheses.clone()
    }

    fn now_ns(&self) -> u64 {
        ns(self.now())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn versions(product: &str, version: &str) -> Versions {
        Versions {
            product: product.into(),
            version: version.into(),
        }
    }

    /// H1: TeenAstro 1.6.11 and 1.6.12, and nothing else, not even a prefix or an extension.
    #[test]
    fn h1_binds_1_6_11_and_1_6_12_only() {
        assert!(board_supported(&versions("TeenAstro", "1.6.11")));
        assert!(board_supported(&versions("TeenAstro", "1.6.12")));
        for (product, version) in [
            ("TeenAstro", "1.6.10"),
            ("TeenAstro", "1.6.13"),
            ("TeenAstro", "1.6.1"),
            ("TeenAstro", "1.6.120"),
            ("TeenAstro", ""),
            ("TeenAstrO", "1.6.12"),
            ("OnStep", "1.6.11"),
        ] {
            assert!(
                !board_supported(&versions(product, version)),
                "{product} {version}"
            );
        }
    }
}
