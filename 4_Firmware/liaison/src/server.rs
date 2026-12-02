// SOURCE: cyclops — 4_Firmware/liaison/src/server.rs, the liaison's local socket
// AUTHOR: engineer
// DATE: 2026-10-17 (the client's version kept, for the actions it may ask: 2026-10-18, #163; Server::connected removed, the bind's own error tested: 2026-10-19, #252; the client's version no longer kept, protocol 2.0: 2026-10-21, #310)
// STATUS: active

//! The liaison's socket: a Unix stream socket, every client non-blocking, served from the main
//! loop between two waits on the line (`7_Docs/contrat-socket-liaison.md`). Nothing here waits:
//! a client that does not read loses its states and events ([`cyclops_messages::outbox`]); a
//! client that does not even read its responses is closed, and said.
//!
//! The server keeps the protocol of the connection — the `hello`s, the version, the
//! subscriptions, the lines that are not messages — and hands the liaison what is its own to
//! decide: the requests, the subscriptions to replay.
//!
//! **What a pass of the loop does for the clients is bounded** (§§ 1, 2, 3.3), whatever their
//! number and whatever they send: at most [`ACCEPTS_PER_PASS`] connections accepted, and for each
//! client at most [`READ_PER_PASS`] bytes read and [`LINES_PER_PASS`] lines handled — the rest
//! waits in the kernel, and in the client's [`READ_CHUNK`] read ahead, for the next pass. **So is
//! the memory they hold**: at most `max_clients` clients, each with its line being assembled
//! ([`MAX_LINE`]), its read ahead and its outbox (its hard limit). Beyond a bound the client
//! pays, not the line: a connection beyond the ceiling is answered a `goodbye` (`over_limit`) and
//! closed; a client whose outbox cannot take an essential message is closed, with a `goodbye` if
//! its socket can still take one whole.

use std::io::{self, Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};

use cyclops_messages::framing::{Line, LineDecoder, MAX_LINE};
use cyclops_messages::liaison::SocketStats;
use cyclops_messages::message::ParseError;
use cyclops_messages::outbox::{Flushed, Limits, Outbox};
use cyclops_messages::{
    Goodbye, Hello, Message, Outcome, PROTOCOL, Reason, Request, Response, Subscribe, Version,
};

/// Connections accepted at most in one pass, admitted or refused: a client that connects without
/// end holds the pass no longer; the others wait in the listening socket's backlog.
pub const ACCEPTS_PER_PASS: usize = 4;
/// Bytes read at most from one client in one pass.
pub const READ_PER_PASS: usize = 16 * 1024;
/// Lines handled at most from one client in one pass: the requests of a pass are at most
/// `LINES_PER_PASS` per client.
pub const LINES_PER_PASS: usize = 64;
/// One read of a client's socket: what it keeps read ahead and not yet handled, at most.
pub const READ_CHUNK: usize = 4096;

/// What a client asked that the liaison decides.
#[derive(Debug)]
pub enum Inbound {
    /// A new subscription: the liaison replays the events asked for.
    Subscribe { client: u64, subscribe: Subscribe },
    /// A request, the client having said hello in a compatible version: `protocol`, the version
    /// it said. An action newer than it is unknown to it (`7_Docs/contrat-socket-liaison.md`
    /// § 10.7).
    Request {
        client: u64,
        request: Request,
        protocol: Version,
    },
}

/// A client the server closed because it does not read even what it asked for (§ 3.3): for the
/// liaison to say it.
#[derive(Debug)]
pub struct Closure {
    pub client: u64,
    /// What its `hello` announced, if it said one.
    pub peer: Option<String>,
    pub detail: String,
    /// The `goodbye` was written to its socket whole.
    pub goodbye: bool,
}

struct Client {
    id: u64,
    stream: UnixStream,
    decoder: LineDecoder,
    /// Bytes read and not yet given to the decoder: at most one [`READ_CHUNK`].
    inbox: Vec<u8>,
    outbox: Outbox,
    /// Its outbox's hard limit: an essential message beyond it closes the client.
    hard: usize,
    /// The version of its `hello`, a compatible one; none before it.
    protocol: Option<Version>,
    /// The peer its `hello` announced.
    peer: Option<String>,
    states: bool,
    events: bool,
    /// Said goodbye: closed once its outbox is written, or at the next turn.
    closing: bool,
    dead: bool,
    /// Closed for its outbox, not said yet.
    closure: Option<Closure>,
}

/// The listening socket and its clients.
pub struct Server {
    listener: UnixListener,
    path: PathBuf,
    hello: Hello,
    limits: Limits,
    max_clients: usize,
    clients: Vec<Client>,
    next_id: u64,
    stats: SocketStats,
    /// Connections refused beyond the ceiling, not said yet.
    refused_unsaid: u64,
    closures: Vec<Closure>,
}

impl Server {
    /// Listens at `path`, replacing a socket file a previous run left. `hello` is what each new
    /// client receives first; at most `max_clients` are connected at once.
    pub fn bind(
        path: &Path,
        hello: Hello,
        limits: Limits,
        max_clients: usize,
    ) -> io::Result<Server> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        match std::fs::remove_file(path) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
            _ => {}
        }
        let listener = UnixListener::bind(path)?;
        listener.set_nonblocking(true)?;
        Ok(Server {
            listener,
            path: path.to_path_buf(),
            hello,
            limits,
            max_clients,
            clients: Vec::new(),
            next_id: 1,
            stats: SocketStats {
                max_clients: u32::try_from(max_clients).unwrap_or(u32::MAX),
                ..SocketStats::default()
            },
            refused_unsaid: 0,
            closures: Vec::new(),
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Clients connected now.
    pub fn clients(&self) -> u32 {
        self.clients.iter().filter(|c| !c.dead).count() as u32
    }

    /// The bounds and what went past them, for the state.
    pub fn stats(&self) -> SocketStats {
        self.stats.clone()
    }

    /// Connections refused beyond the ceiling since the last call.
    pub fn take_refused(&mut self) -> u64 {
        std::mem::take(&mut self.refused_unsaid)
    }

    /// The clients closed for their outbox since the last call.
    pub fn take_closures(&mut self) -> Vec<Closure> {
        std::mem::take(&mut self.closures)
    }

    /// Accepts new clients and reads what every client sent, each within the bounds of a pass;
    /// returns what the liaison decides. Never waits.
    pub fn poll(&mut self) -> Vec<Inbound> {
        for _ in 0..ACCEPTS_PER_PASS {
            match self.listener.accept() {
                Ok((stream, _)) => self.admit(stream),
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                Err(_) => break,
            }
        }
        let mut inbound = Vec::new();
        for client in &mut self.clients {
            client.read(&mut inbound);
        }
        self.collect();
        inbound
    }

    /// A connection accepted: a client, or, beyond the ceiling, a `goodbye` and the close.
    fn admit(&mut self, stream: UnixStream) {
        if stream.set_nonblocking(true).is_err() {
            return;
        }
        let connected = self.clients();
        if connected as usize >= self.max_clients {
            self.stats.refused += 1;
            self.refused_unsaid += 1;
            let goodbye = Message::Goodbye(Goodbye {
                reason: Reason::OverLimit,
                detail: format!(
                    "{connected} clients are connected, the liaison's ceiling (--max-clients {})",
                    self.max_clients
                ),
            });
            // A socket just accepted takes a line whole; if not, the close alone says it.
            let _ = (&stream).write(&goodbye.to_line());
            return;
        }
        let mut client = Client {
            id: self.next_id,
            stream,
            decoder: LineDecoder::new(MAX_LINE),
            inbox: Vec::new(),
            outbox: Outbox::new(self.limits),
            hard: self.limits.hard,
            protocol: None,
            peer: None,
            states: false,
            events: false,
            closing: false,
            dead: false,
            closure: None,
        };
        self.next_id += 1;
        let _ = client
            .outbox
            .push_essential(Message::Hello(self.hello.clone()).to_line());
        self.clients.push(client);
        self.stats.peak_clients = self.stats.peak_clients.max(connected + 1);
    }

    /// Sends `message` to `client`, which must get it, and writes what its socket takes now;
    /// `false` if it is gone.
    pub fn send(&mut self, client: u64, message: &Message) -> bool {
        let Some(c) = self.clients.iter_mut().find(|c| c.id == client && !c.dead) else {
            return false;
        };
        let sent = c.essential(message.to_line());
        if sent && c.outbox.flush(&mut c.stream).is_err() {
            c.dead = true;
        }
        let alive = !c.dead;
        self.collect();
        alive
    }

    /// The state, to its subscribers, as a last value.
    pub fn publish_state(&mut self, message: &Message) {
        let line = message.to_line();
        for c in self.clients.iter_mut().filter(|c| c.states && !c.dead) {
            c.outbox.push_state(line.clone());
        }
    }

    /// An event, to its subscribers; dropped for those too slow.
    pub fn publish_event(&mut self, message: &Message) {
        let line = message.to_line();
        for c in self.clients.iter_mut().filter(|c| c.events && !c.dead) {
            c.outbox.push_event(line.clone());
        }
    }

    /// Sets what `client` receives from now on.
    pub fn subscribe(&mut self, client: u64, subscribe: &Subscribe) {
        if let Some(c) = self.clients.iter_mut().find(|c| c.id == client) {
            c.states = subscribe.states;
            c.events = subscribe.events;
        }
    }

    /// Writes what each client's socket takes now; forgets the clients gone.
    pub fn flush(&mut self) {
        for c in &mut self.clients {
            if c.dead {
                continue;
            }
            if c.outbox.flush(&mut c.stream).is_err() {
                c.dead = true;
            }
            if c.closing {
                c.dead = true;
            }
        }
        self.collect();
        self.clients.retain(|c| !c.dead);
    }

    /// Takes the closures of the clients, before they are forgotten.
    fn collect(&mut self) {
        for c in &mut self.clients {
            if let Some(closure) = c.closure.take() {
                self.stats.closed_not_reading += 1;
                self.closures.push(closure);
            }
        }
    }
}

impl Client {
    /// Reads and handles what it sent, within the bounds of a pass: [`READ_PER_PASS`] bytes,
    /// [`LINES_PER_PASS`] lines. A line is taken out of the read ahead one at a time, so that the
    /// bytes after the last line handled wait for the next pass. A client closed — gone, said
    /// goodbye, or closed for its outbox — is read no more.
    fn read(&mut self, inbound: &mut Vec<Inbound>) {
        let mut budget = READ_PER_PASS;
        let mut lines = 0;
        let mut buf = [0u8; READ_CHUNK];
        while lines < LINES_PER_PASS && !self.dead && !self.closing {
            if self.inbox.is_empty() {
                if budget == 0 {
                    return;
                }
                match self.stream.read(&mut buf[..READ_CHUNK.min(budget)]) {
                    Ok(0) => {
                        self.dead = true;
                        return;
                    }
                    Ok(n) => {
                        budget -= n;
                        self.inbox.extend_from_slice(&buf[..n]);
                    }
                    Err(e) if e.kind() == io::ErrorKind::WouldBlock => return,
                    Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                    Err(_) => {
                        self.dead = true;
                        return;
                    }
                }
                continue;
            }
            // Up to the next `\n`, or all of it: at most one line, whole or too long.
            let end = self
                .inbox
                .iter()
                .position(|b| *b == b'\n')
                .map_or(self.inbox.len(), |i| i + 1);
            let got = self.decoder.push(&self.inbox[..end]);
            self.inbox.drain(..end);
            for line in got {
                lines += 1;
                self.line(line, inbound);
            }
        }
    }

    /// Queues an essential message; `false`, and closed, if its outbox cannot take it.
    fn essential(&mut self, line: Vec<u8>) -> bool {
        let len = line.len();
        if self.outbox.push_essential(line).is_ok() {
            return true;
        }
        self.overflow(format!(
            "it does not read what it asked for: {} bytes wait in its outbox, a message of {len} \
             bytes it must get does not fit under {} (7_Docs/contrat-socket-liaison.md § 3.3)",
            self.outbox.bytes(),
            self.hard,
        ));
        false
    }

    /// Closed for its outbox: a `goodbye` if its socket can still take one whole — what it takes
    /// now empties its outbox — and said to the liaison.
    fn overflow(&mut self, detail: String) {
        let mut goodbye = false;
        if matches!(self.outbox.flush(&mut self.stream), Ok(Flushed::Empty)) {
            let line = Message::Goodbye(Goodbye {
                reason: Reason::OverLimit,
                detail: detail.clone(),
            })
            .to_line();
            goodbye = self.outbox.push_essential(line).is_ok()
                && matches!(self.outbox.flush(&mut self.stream), Ok(Flushed::Empty));
        }
        self.dead = true;
        self.closure = Some(Closure {
            client: self.id,
            peer: self.peer.clone(),
            detail,
            goodbye,
        });
    }

    fn refuse(&mut self, id: Option<u64>, reason: Reason, detail: String) {
        let response = Message::Response(Response {
            id,
            outcome: Outcome::Refused { reason, detail },
            waited_ns: None,
            ran_ns: None,
            judged_on: None,
        });
        self.essential(response.to_line());
    }

    fn line(&mut self, line: Line, inbound: &mut Vec<Inbound>) {
        if self.closing || self.dead {
            return;
        }
        let line = match line {
            Line::Whole(line) => line,
            Line::TooLong(_) => {
                self.refuse(None, Reason::BadRequest, "a line too long".into());
                return;
            }
        };
        let message = match Message::parse(&line) {
            Ok(message) => message,
            Err(ParseError::UnknownType(kind)) => {
                self.refuse(
                    None,
                    Reason::BadRequest,
                    format!("a message of type {kind:?} is not for the liaison"),
                );
                return;
            }
            Err(ParseError::Malformed(e)) => {
                self.refuse(None, Reason::BadRequest, format!("not a message: {e}"));
                return;
            }
        };
        match message {
            Message::Hello(hello) => {
                if PROTOCOL.compatible(hello.protocol) {
                    self.protocol = Some(hello.protocol);
                    self.peer = Some(hello.peer);
                } else {
                    let goodbye = Message::Goodbye(Goodbye {
                        reason: Reason::IncompatibleVersion,
                        detail: format!(
                            "the liaison speaks the protocol {PROTOCOL}, the client {}",
                            hello.protocol
                        ),
                    });
                    let _ = self.outbox.push_essential(goodbye.to_line());
                    self.closing = true;
                }
            }
            _ if self.protocol.is_none() => {
                let id = match &message {
                    Message::Request(r) => Some(r.id),
                    _ => None,
                };
                self.refuse(id, Reason::BadRequest, "a hello comes first".into());
            }
            Message::Subscribe(subscribe) => inbound.push(Inbound::Subscribe {
                client: self.id,
                subscribe,
            }),
            Message::Request(request) => inbound.push(Inbound::Request {
                client: self.id,
                request,
                protocol: self.protocol.unwrap_or(PROTOCOL),
            }),
            other => {
                let kind = match other {
                    Message::Response(_) => "response",
                    Message::State(_) => "state",
                    Message::Event(_) => "event",
                    Message::Gap(_) => "gap",
                    Message::Goodbye(_) => "goodbye",
                    Message::Heartbeat(_) => "heartbeat",
                    _ => "?",
                };
                self.refuse(
                    None,
                    Reason::BadRequest,
                    format!("a client does not send a {kind}"),
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cyclops_messages::framing::Line;

    fn hello() -> Hello {
        Hello {
            protocol: PROTOCOL,
            peer: "liaison".into(),
            software: "0".into(),
            instance: None,
            actions: Vec::new(),
        }
    }

    fn server(name: &str, limits: Limits, max_clients: usize) -> (Server, PathBuf) {
        let dir = std::env::temp_dir().join(format!(
            "cyclops-liaison-server-{name}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("liaison.sock");
        (
            Server::bind(&path, hello(), limits, max_clients).unwrap(),
            dir,
        )
    }

    fn line(message: &Message) -> Vec<u8> {
        message.to_line()
    }

    /// What a client received, as messages, until the end of its socket or nothing more comes.
    fn received(stream: &mut UnixStream) -> (Vec<Message>, bool) {
        stream
            .set_read_timeout(Some(std::time::Duration::from_millis(100)))
            .unwrap();
        let mut decoder = LineDecoder::default();
        let mut out = Vec::new();
        let mut buf = [0u8; 65536];
        loop {
            match stream.read(&mut buf) {
                Ok(0) => return (out, true),
                Ok(n) => {
                    for l in decoder.push(&buf[..n]) {
                        let Line::Whole(l) = l else {
                            panic!("too long")
                        };
                        out.push(Message::parse(&l).unwrap());
                    }
                }
                Err(_) => return (out, false),
            }
        }
    }

    /// One pass accepts at most [`ACCEPTS_PER_PASS`] connections, the others left in the
    /// listening socket's backlog for the next passes; beyond the ceiling, a `goodbye`
    /// (`over_limit`) and the close, counted.
    #[test]
    fn a_pass_accepts_no_more_than_its_bound_and_none_beyond_the_ceiling() {
        crate::real_time::bounded(|| {
            let (mut server, dir) = server("accepts", Limits::default(), 6);
            let mut streams: Vec<UnixStream> = (0..10)
                .map(|_| UnixStream::connect(server.path()).unwrap())
                .collect();
            server.poll();
            assert_eq!(server.clients() as usize, ACCEPTS_PER_PASS);
            server.poll();
            server.poll();
            server.flush();
            assert_eq!(server.clients(), 6);
            let stats = server.stats();
            assert_eq!(
                (stats.refused, stats.peak_clients, stats.max_clients),
                (4, 6, 6)
            );
            assert_eq!(server.take_refused(), 4);
            assert_eq!(server.take_refused(), 0, "said once");
            for (i, s) in streams.iter_mut().enumerate() {
                let (got, closed) = received(s);
                if i < 6 {
                    assert!(matches!(got[..], [Message::Hello(_)]), "{i}: {got:?}");
                    assert!(!closed, "{i}");
                } else {
                    assert!(
                        matches!(&got[..], [Message::Goodbye(g)] if g.reason == Reason::OverLimit),
                        "{i}: {got:?}"
                    );
                    assert!(closed, "{i}");
                }
            }
            let _ = std::fs::remove_dir_all(&dir);
        });
    }

    /// One pass reads at most [`READ_PER_PASS`] bytes of a client and handles at most
    /// [`LINES_PER_PASS`] of its lines; the rest waits, nothing is lost.
    #[test]
    fn a_pass_reads_and_handles_no_more_than_its_bounds() {
        crate::real_time::bounded(|| {
            let (mut server, dir) = server("reads", Limits::default(), 16);
            let mut client = UnixStream::connect(server.path()).unwrap();
            let subscribe = line(&Message::Subscribe(Subscribe {
                states: false,
                events: false,
                since: None,
            }));
            let mut hello = hello();
            hello.peer = "test".into();
            let mut bytes = line(&Message::Hello(hello));
            bytes.extend(subscribe.repeat(200));
            client.write_all(&bytes).unwrap();
            let mut counts = Vec::new();
            for _ in 0..10 {
                counts.push(server.poll().len());
            }
            assert_eq!(
                counts[0],
                LINES_PER_PASS - 1,
                "the hello, then the subscriptions"
            );
            assert!(counts.iter().all(|n| *n <= LINES_PER_PASS), "{counts:?}");
            assert_eq!(counts.iter().sum::<usize>(), 200, "{counts:?}");
            assert_eq!(server.clients[0].peer.as_deref(), Some("test"));

            // Bytes without an end of line: a pass takes `READ_PER_PASS` of them, no more.
            client.write_all(&vec![b'x'; 4 * READ_PER_PASS]).unwrap();
            server.poll();
            let c = &server.clients[0];
            assert_eq!(c.decoder.pending() + c.inbox.len(), READ_PER_PASS);
            server.poll();
            let c = &server.clients[0];
            assert_eq!(c.decoder.pending() + c.inbox.len(), 2 * READ_PER_PASS);
            let _ = std::fs::remove_dir_all(&dir);
        });
    }

    /// A client whose outbox cannot take a message it must get is closed, and the closure kept
    /// for the liaison to say; its `goodbye` written when its socket takes it whole — here the
    /// one refusal too long for its outbox, which an empty outbox and socket leave room for.
    #[test]
    fn a_client_closed_for_its_outbox_is_said_and_gets_a_goodbye_when_it_can_read_it() {
        crate::real_time::bounded(|| {
            let limits = Limits {
                soft: 500,
                hard: 1000,
            };
            let (mut server, dir) = server("outbox", limits, 16);
            let mut client = UnixStream::connect(server.path()).unwrap();
            let mut hello = hello();
            hello.peer = "test".into();
            client.write_all(&line(&Message::Hello(hello))).unwrap();
            // A message of a type unknown, whose name the refusal repeats: 2 000 bytes of it.
            let kind = "k".repeat(2000);
            client
                .write_all(format!("{{\"type\":\"{kind}\"}}\n").as_bytes())
                .unwrap();
            for _ in 0..3 {
                server.poll();
            }
            server.flush();
            assert_eq!(server.clients(), 0);
            let closures = server.take_closures();
            assert_eq!(closures.len(), 1, "{closures:?}");
            assert_eq!(closures[0].peer.as_deref(), Some("test"));
            assert!(closures[0].goodbye);
            assert_eq!(server.stats().closed_not_reading, 1);
            let (got, closed) = received(&mut client);
            assert!(closed);
            assert!(
                matches!(&got[..], [Message::Hello(_), Message::Goodbye(g)] if g.reason == Reason::OverLimit),
                "{got:?}"
            );
            let _ = std::fs::remove_dir_all(&dir);
        });
    }

    /// A socket file a previous run left is replaced; a path that cannot be removed — here a
    /// directory, which no permission lets `unlink` take — is reported by its own error, not as
    /// the bind's « address in use » that would follow it.
    #[test]
    fn a_path_that_cannot_be_taken_over_is_reported_as_it_is() {
        let dir = std::env::temp_dir().join(format!("cyclops-liaison-bind-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("liaison.sock");
        std::fs::create_dir_all(path.join("inside")).unwrap();
        let hello = Hello {
            protocol: PROTOCOL,
            peer: "liaison".into(),
            software: "0".into(),
            instance: None,
            actions: Vec::new(),
        };
        let Err(e) = Server::bind(&path, hello, Limits::default(), 16) else {
            panic!("bound over a directory");
        };
        assert_eq!(e.kind(), io::ErrorKind::IsADirectory, "{e}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
