// SOURCE: cyclops — 4_Firmware/collector/src/collector.rs, the collector's loop
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! The collector's loop: one [`Collector::turn`] at a time, nothing else running. Each turn sends
//! the heartbeat when it is due, makes the records durable when the cadence says, connects to the
//! liaison when it is not connected, and reads what the liaison sent, waiting at most until the
//! next of those deadlines.
//!
//! What it writes, and the rule of each source: `README.md` beside this crate.

use std::io::{self, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::time::Duration;

use crate::journal;
use cyclops_messages::framing::{Line, LineDecoder, MAX_LINE};
use cyclops_messages::heartbeat::HeartbeatSender;
use cyclops_messages::message::ParseError;
use cyclops_messages::{Hello, Message, PROTOCOL, Subscribe};
use cyclops_record::AppendError;
use serde_json::{Value, json};

use crate::clock::boottime_ns;
use crate::files::{Entry, Failure, Fatal, IoLoss, Options, Sink, Space, Statvfs, read_boot_id};

/// The liaison's states: dated `at_ns`, numbered `seq`.
pub const SOURCE_STATE: &str = "liaison.state";
/// The liaison's events: dated `at_ns`, numbered `seq`.
pub const SOURCE_EVENT: &str = "liaison.event";
/// The liaison's lines that carry neither a date nor a number of their own (`hello`, `gap`,
/// `goodbye`, `response`, a type this version does not know, a line that is not a message):
/// dated at their reception, numbered by the collector.
pub const SOURCE_LIAISON: &str = "liaison";
/// The collector's own records: the boot each file is written in, and the holes it saw.
pub const SOURCE_COLLECTOR: &str = "collector";
/// The first record of every file, of the source `collector`: the kernel's `boot_id` of the boot
/// it is written in (`{"boot_id": …}`). Not a hole.
pub const BOOT: &str = "boot";

/// The kinds of the collector's records, each a hole it saw.
pub mod hole {
    /// A jump in the event numbers on a connection: `first`, `last`, the numbers missing.
    pub const EVENT_GAP: &str = "event_gap";
    /// The liaison's `gap`, the answer to `since`: `first`, `last`, the numbers it no longer keeps.
    pub const GAP: &str = "gap";
    /// The connection to the liaison lost.
    pub const DISCONNECTED: &str = "disconnected";
    /// Connected again to the same run of the liaison, events asked `since` the last one.
    pub const RECONNECTED: &str = "reconnected";
    /// Another run of the liaison: a new file starts with it.
    pub const NEW_INSTANCE: &str = "new_instance";
    /// A message the writer refused (its date went back, or its number did not go forward, for
    /// its source): the line is in the record's payload.
    pub const REFUSED: &str = "refused";
    /// A line longer than the framing's limit, skipped.
    pub const LINE_TOO_LONG: &str = "line_too_long";
    /// An I/O error poisoned a file; the record goes on in a new one.
    pub const IO_ERROR: &str = "io_error";
    /// The liaison speaks another major version: the collector does not subscribe, and nothing
    /// of that run of the liaison is recorded but its `hello`.
    pub const INCOMPATIBLE: &str = "incompatible";
    /// The free-space floor reached: written in place of the record that would have gone below
    /// it, made durable; the collector stops, and nothing after it is recorded by this run.
    pub const FLOOR: &str = "floor";
}

/// How long the collector waits before connecting again to a liaison it could not reach.
pub const RETRY: Duration = Duration::from_millis(250);
/// The longest the collector waits for the liaison to take its `hello` and its subscription,
/// a few hundred bytes the liaison reads within its next slice (5 ms).
const WRITE_TIMEOUT: Duration = Duration::from_secs(1);
/// What one read of the socket takes at most.
const READ_BUFFER: usize = 64 * 1024;

/// What the collector is told.
#[derive(Clone, Debug)]
pub struct Config {
    /// The liaison's socket.
    pub socket: PathBuf,
    /// Where the files are written; it must exist.
    pub dir: PathBuf,
    /// How often the records appended are made durable.
    pub sync: Duration,
    /// A new file is opened before a record would take the current one past this size.
    pub max_file_bytes: u64,
    /// Where the kernel's `boot_id` of this boot is read (`/proc/sys/kernel/random/boot_id`).
    pub boot_id: PathBuf,
    /// The free space no write takes the directory's filesystem below, in bytes.
    pub floor_bytes: u64,
    /// The supervisor's datagram socket, for the heartbeat; none: no heartbeat.
    pub supervisor: Option<PathBuf>,
    /// The heartbeat's period.
    pub heartbeat: Duration,
}

/// The connection to the liaison.
struct Conn {
    stream: UnixStream,
    decoder: LineDecoder,
    /// Its `hello` received.
    hello: bool,
}

/// The collector: its files, its connection, its deadlines.
pub struct Collector {
    cfg: Config,
    sink: Sink,
    conn: Option<Conn>,
    /// A `hello` was received in this run of the collector: `instance` is the liaison's run the
    /// files record now.
    known: bool,
    instance: Option<u64>,
    /// The next event number expected from that run.
    next_event: u64,
    /// When the last connection that said hello was lost: the next `hello` ends that cut.
    lost_at_ns: Option<u64>,
    next_connect_ns: u64,
    next_sync_ns: u64,
    next_beat_ns: u64,
    heartbeat: Option<HeartbeatSender>,
    /// The numbers of the source `liaison` (those of `collector` are the sink's).
    liaison_seq: u64,
    /// Messages the writer refused, in this run.
    refused: u64,
    /// The last error of a connection attempt, said once.
    connect_error: Option<String>,
    buf: Vec<u8>,
}

impl Collector {
    /// Opens the first file of a new session in `cfg.dir`, its free space read by the
    /// filesystem (`fstatvfs`), and the heartbeat's socket.
    pub fn new(cfg: Config) -> Result<Collector, Fatal> {
        let space = Statvfs::open(&cfg.dir).map_err(|e| {
            Fatal::new(format!(
                "cannot open the directory {}: {e}",
                cfg.dir.display()
            ))
        })?;
        Collector::with_space(cfg, Box::new(space))
    }

    /// The same, the free space read from `space`.
    pub fn with_space(cfg: Config, space: Box<dyn Space>) -> Result<Collector, Fatal> {
        let boot_id = read_boot_id(&cfg.boot_id)?;
        let sink = Sink::open(
            &cfg.dir,
            Options {
                max_bytes: cfg.max_file_bytes,
                boot_id: boot_id.clone(),
                floor: cfg.floor_bytes,
                space,
            },
        )?;
        let heartbeat = match &cfg.supervisor {
            Some(path) => Some(
                HeartbeatSender::new(path, "collector", duration_ns(cfg.heartbeat))
                    .map_err(|e| Fatal::new(format!("the heartbeat's socket: {e}")))?,
            ),
            None => None,
        };
        journal::line(format!(
            "cyclops-collector: writing {} (boot {boot_id}, floor {} bytes)",
            sink.path().display(),
            cfg.floor_bytes
        ));
        let now = boottime_ns();
        Ok(Collector {
            next_sync_ns: now.saturating_add(duration_ns(cfg.sync)),
            cfg,
            sink,
            conn: None,
            known: false,
            instance: None,
            next_event: 1,
            lost_at_ns: None,
            next_connect_ns: now,
            next_beat_ns: now,
            heartbeat,
            liaison_seq: 0,
            refused: 0,
            connect_error: None,
            buf: vec![0; READ_BUFFER],
        })
    }

    /// Turns until the collector cannot go on.
    pub fn run(mut self) -> Fatal {
        loop {
            if let Err(fatal) = self.turn() {
                return fatal;
            }
        }
    }

    /// One turn of the loop: the heartbeat if due, the `sync` if due, a connection if none, then
    /// what the liaison sent, waiting at most until the next deadline.
    pub fn turn(&mut self) -> Result<(), Fatal> {
        let now = boottime_ns();
        if now >= self.next_beat_ns {
            if let Some(heartbeat) = &mut self.heartbeat {
                heartbeat.beat(now);
            }
            self.next_beat_ns = next_tick(self.next_beat_ns, self.cfg.heartbeat, now);
        }
        if now >= self.next_sync_ns {
            self.sync()?;
            self.next_sync_ns = next_tick(self.next_sync_ns, self.cfg.sync, now);
        }
        if self.conn.is_none() && now >= self.next_connect_ns {
            self.connect(now);
        }
        let mut until = self.next_sync_ns;
        if self.heartbeat.is_some() {
            until = until.min(self.next_beat_ns);
        }
        if self.conn.is_none() {
            until = until.min(self.next_connect_ns);
        }
        let wait = Duration::from_nanos(until.saturating_sub(boottime_ns()).max(1_000_000));
        if self.conn.is_some() {
            self.read(wait)
        } else {
            std::thread::sleep(wait);
            Ok(())
        }
    }

    fn connect(&mut self, now: u64) {
        match UnixStream::connect(&self.cfg.socket) {
            Ok(stream) => {
                journal::line(format!(
                    "cyclops-collector: connected to {}",
                    self.cfg.socket.display()
                ));
                self.connect_error = None;
                self.conn = Some(Conn {
                    stream,
                    decoder: LineDecoder::new(MAX_LINE),
                    hello: false,
                });
            }
            Err(e) => {
                let error = e.to_string();
                if self.connect_error.as_ref() != Some(&error) {
                    journal::line(format!(
                        "cyclops-collector: cannot reach the liaison at {}: {error}; again every {} ms",
                        self.cfg.socket.display(),
                        RETRY.as_millis()
                    ));
                    self.connect_error = Some(error);
                }
                self.next_connect_ns = now.saturating_add(duration_ns(RETRY));
            }
        }
    }

    /// Reads what the liaison sent, waiting at most `wait`, and writes it.
    fn read(&mut self, wait: Duration) -> Result<(), Fatal> {
        let Some(conn) = self.conn.as_mut() else {
            return Ok(());
        };
        let read = conn
            .stream
            .set_read_timeout(Some(wait))
            .and_then(|()| conn.stream.read(&mut self.buf));
        let lines = match read {
            Ok(0) => return self.lost("the liaison closed the connection"),
            Ok(n) => conn.decoder.push(&self.buf[..n]),
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::WouldBlock
                        | io::ErrorKind::TimedOut
                        | io::ErrorKind::Interrupted
                ) =>
            {
                return Ok(());
            }
            Err(e) => return self.lost(&format!("reading the socket: {e}")),
        };
        for line in lines {
            match line {
                Line::Whole(line) => self.line(&line)?,
                Line::TooLong(head) => self.hole(
                    hole::LINE_TOO_LONG,
                    json!({
                        "head": String::from_utf8_lossy(&head),
                        "limit": MAX_LINE,
                    }),
                )?,
            }
        }
        Ok(())
    }

    /// One whole line from the liaison, without its `\n`.
    fn line(&mut self, line: &[u8]) -> Result<(), Fatal> {
        let now = boottime_ns();
        match Message::parse(line) {
            Ok(Message::State(state)) => {
                self.write(SOURCE_STATE, "state", state.at_ns, state.seq, line)
            }
            Ok(Message::Event(event)) => {
                if event.seq > self.next_event {
                    self.hole(
                        hole::EVENT_GAP,
                        json!({
                            "instance": self.instance,
                            "first": self.next_event,
                            "last": event.seq - 1,
                        }),
                    )?;
                }
                self.next_event = self.next_event.max(event.seq.saturating_add(1));
                self.write(SOURCE_EVENT, "event", event.at_ns, event.seq, line)
            }
            Ok(Message::Hello(hello)) => self.hello(&hello, line, now),
            Ok(Message::Gap(gap)) => {
                self.liaison_line("gap", now, line)?;
                if gap.first_kept > gap.since.saturating_add(1) {
                    self.hole(
                        hole::GAP,
                        json!({
                            "instance": self.instance,
                            "first": gap.since + 1,
                            "last": gap.first_kept - 1,
                        }),
                    )?;
                }
                self.next_event = self.next_event.max(gap.first_kept);
                Ok(())
            }
            Ok(other) => self.liaison_line(type_name(&other), now, line),
            Err(ParseError::UnknownType(_)) => self.liaison_line("unknown", now, line),
            Err(ParseError::Malformed(_)) => self.liaison_line("malformed", now, line),
        }
    }

    /// The liaison's `hello`: the same run as before, or another one, which a new file records.
    fn hello(&mut self, hello: &Hello, line: &[u8], now: u64) -> Result<(), Fatal> {
        if let Some(conn) = &mut self.conn {
            conn.hello = true;
        }
        let same =
            self.known && matches!((self.instance, hello.instance), (Some(a), Some(b)) if a == b);
        let since = if same {
            Some(self.next_event - 1)
        } else {
            None
        };
        if self.known && !same {
            self.next_file()?;
        }
        self.liaison_line("hello", now, line)?;
        if same {
            if let Some(lost_at_ns) = self.lost_at_ns {
                self.hole(
                    hole::RECONNECTED,
                    json!({
                        "instance": self.instance,
                        "since": since,
                        "lost_at_ns": lost_at_ns,
                    }),
                )?;
            }
        } else {
            if self.known {
                self.hole(
                    hole::NEW_INSTANCE,
                    json!({
                        "previous": self.instance,
                        "last_event": self.next_event - 1,
                        "instance": hello.instance,
                    }),
                )?;
            }
            self.known = true;
            self.instance = hello.instance;
            self.next_event = 1;
        }
        self.lost_at_ns = None;
        if !PROTOCOL.compatible(hello.protocol) {
            // The liaison would answer the collector's `hello` with a `goodbye` and close, at each
            // attempt: connected without a subscription, the collector waits for its next run.
            return self.hole(
                hole::INCOMPATIBLE,
                json!({
                    "instance": hello.instance,
                    "liaison": hello.protocol.to_string(),
                    "collector": PROTOCOL.to_string(),
                }),
            );
        }
        self.subscribe(since)
    }

    /// The collector's `hello` and its subscription to the states and the events.
    fn subscribe(&mut self, since: Option<u64>) -> Result<(), Fatal> {
        let Some(conn) = &mut self.conn else {
            return Ok(());
        };
        let mut out = Message::Hello(Hello {
            protocol: PROTOCOL,
            peer: "collector".into(),
            software: env!("CARGO_PKG_VERSION").into(),
            instance: None,
            actions: Vec::new(),
        })
        .to_line();
        out.extend(
            Message::Subscribe(Subscribe {
                states: true,
                events: true,
                since,
            })
            .to_line(),
        );
        let written = conn
            .stream
            .set_write_timeout(Some(WRITE_TIMEOUT))
            .and_then(|()| conn.stream.write_all(&out));
        match written {
            Ok(()) => Ok(()),
            Err(e) => self.lost(&format!("subscribing: {e}")),
        }
    }

    /// The connection is gone: said in the record if it had said hello; connected again later.
    fn lost(&mut self, why: &str) -> Result<(), Fatal> {
        let Some(conn) = self.conn.take() else {
            return Ok(());
        };
        let now = boottime_ns();
        self.next_connect_ns = now.saturating_add(duration_ns(RETRY));
        journal::line(format!("cyclops-collector: {why}"));
        if !conn.hello {
            return Ok(());
        }
        self.lost_at_ns = Some(now);
        self.hole(
            hole::DISCONNECTED,
            json!({
                "instance": self.instance,
                "last_event": self.next_event - 1,
                "partial_bytes": conn.decoder.pending(),
                "why": why,
            }),
        )
    }

    /// A line of the liaison that has no date nor number of its own.
    fn liaison_line(&mut self, kind: &str, now: u64, line: &[u8]) -> Result<(), Fatal> {
        self.liaison_seq += 1;
        self.write(SOURCE_LIAISON, kind, now, self.liaison_seq, line)
    }

    /// Writes a record of the liaison; one the writer refuses is written as a hole.
    fn write(
        &mut self,
        source: &str,
        kind: &str,
        time_ns: u64,
        seq: u64,
        payload: &[u8],
    ) -> Result<(), Fatal> {
        let entry = Entry::Line {
            source,
            kind,
            time_ns,
            seq,
            payload,
        };
        let Some(error) = self.put(entry)? else {
            return Ok(());
        };
        self.refused += 1;
        self.hole(
            hole::REFUSED,
            json!({
                "source": source,
                "kind": kind,
                "at_ns": time_ns,
                "seq": seq,
                "error": error.to_string(),
                "refused": self.refused,
                "line": String::from_utf8_lossy(payload),
            }),
        )
    }

    /// A record of the collector's own, dated when written.
    fn hole(&mut self, kind: &str, body: Value) -> Result<(), Fatal> {
        journal::line(format!("cyclops-collector: {kind} {body}"));
        let payload = body.to_string().into_bytes();
        if let Some(error) = self.put(Entry::Own {
            kind,
            payload: &payload,
        })? {
            journal::line(format!(
                "cyclops-collector: the record of a {kind} refused: {error}"
            ));
        }
        Ok(())
    }

    /// Appends a record; after an I/O error, writes the loss in the new file and the record again.
    /// `Some`: the writer refused it.
    fn put(&mut self, entry: Entry<'_>) -> Result<Option<AppendError>, Fatal> {
        match self.sink.put(entry) {
            Ok(()) => Ok(None),
            Err(Failure::Refused(e)) => Ok(Some(e)),
            Err(Failure::Fatal(fatal)) => Err(fatal),
            Err(Failure::Io(loss)) => {
                self.loss(&loss)?;
                match self.sink.put(entry) {
                    Ok(()) => Ok(None),
                    Err(Failure::Refused(e)) => Ok(Some(e)),
                    Err(Failure::Fatal(fatal)) => Err(fatal),
                    Err(Failure::Io(again)) => Err(twice(&loss, &again)),
                }
            }
        }
    }

    /// An I/O error hit a file: the first record of the new one says what may be lost of it.
    fn loss(&mut self, loss: &IoLoss) -> Result<(), Fatal> {
        let body = json!({
            "file": loss.file,
            "error": loss.error,
            "records": loss.records,
            "synced": loss.synced,
        });
        journal::line(format!(
            "cyclops-collector: {} {body}; now writing {}",
            hole::IO_ERROR,
            self.sink.path().display()
        ));
        let payload = body.to_string().into_bytes();
        match self.sink.put(Entry::Own {
            kind: hole::IO_ERROR,
            payload: &payload,
        }) {
            Ok(()) | Err(Failure::Refused(_)) => Ok(()),
            Err(Failure::Fatal(fatal)) => Err(fatal),
            Err(Failure::Io(again)) => Err(twice(loss, &again)),
        }
    }

    /// Makes the records durable.
    fn sync(&mut self) -> Result<(), Fatal> {
        match self.sink.sync() {
            Ok(()) | Err(Failure::Refused(_)) => Ok(()),
            Err(Failure::Fatal(fatal)) => Err(fatal),
            Err(Failure::Io(loss)) => self.loss(&loss),
        }
    }

    /// Closes the current file, durable, for a new one.
    fn next_file(&mut self) -> Result<(), Fatal> {
        let result = match self.sink.next_file() {
            Ok(()) | Err(Failure::Refused(_)) => Ok(()),
            Err(Failure::Fatal(fatal)) => return Err(fatal),
            Err(Failure::Io(loss)) => self.loss(&loss),
        };
        journal::line(format!(
            "cyclops-collector: writing {}",
            self.sink.path().display()
        ));
        result
    }
}

/// The `type` of a message, the kind of its record.
fn type_name(message: &Message) -> &'static str {
    match message {
        Message::Hello(_) => "hello",
        Message::Subscribe(_) => "subscribe",
        Message::Request(_) => "request",
        Message::Response(_) => "response",
        Message::State(_) => "state",
        Message::Event(_) => "event",
        Message::Gap(_) => "gap",
        Message::Goodbye(_) => "goodbye",
        Message::Heartbeat(_) => "heartbeat",
    }
}

/// An I/O error on the new file too: the collector stops rather than open file after file.
fn twice(first: &IoLoss, again: &IoLoss) -> Fatal {
    Fatal::new(format!(
        "i/o errors on two files in a row: {} ({}), then {} ({})",
        first.file, first.error, again.file, again.error
    ))
}

fn duration_ns(d: Duration) -> u64 {
    u64::try_from(d.as_nanos()).unwrap_or(u64::MAX)
}

/// The deadline after `last`, a `period` later; or a period from `now` if that is already past.
fn next_tick(last: u64, period: Duration, now: u64) -> u64 {
    let next = last.saturating_add(duration_ns(period));
    if next > now {
        next
    } else {
        now.saturating_add(duration_ns(period))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cyclops_record::Name;

    /// Every source and every kind the collector writes is a name the record takes (16 bytes of
    /// printable ASCII at most): a hole whose kind it refused would be lost.
    #[test]
    fn every_source_and_kind_is_a_name_of_the_record() {
        let names = [
            SOURCE_STATE,
            SOURCE_EVENT,
            SOURCE_LIAISON,
            SOURCE_COLLECTOR,
            BOOT,
            // the kinds of the liaison's lines: `type_name`'s, and two of the collector's
            "hello",
            "subscribe",
            "request",
            "response",
            "state",
            "event",
            "gap",
            "goodbye",
            "heartbeat",
            "unknown",
            "malformed",
            hole::EVENT_GAP,
            hole::GAP,
            hole::DISCONNECTED,
            hole::RECONNECTED,
            hole::NEW_INSTANCE,
            hole::REFUSED,
            hole::LINE_TOO_LONG,
            hole::IO_ERROR,
            hole::INCOMPATIBLE,
            hole::FLOOR,
        ];
        for name in names {
            assert!(Name::new(name).is_ok(), "{name}");
        }
    }
}
