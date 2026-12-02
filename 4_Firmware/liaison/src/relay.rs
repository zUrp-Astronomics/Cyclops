// SOURCE: cyclops — 4_Firmware/liaison/src/relay.rs, the relay's listening point for the hand controller
// AUTHOR: engineer
// DATE: 2026-10-17 (its unit tests that poll under a bound in real time: 2026-10-18, #213)
// STATUS: active

//! **The relay's listening point** (CT § 0, « le relais de la raquette portée » ;
//! `7_Docs/contrat-socket-liaison.md` § 10): a local TCP port, a parameter, which is neither 4030
//! nor 9999 (the apps' ports: architecture note, m2), on the loopback only — no frame of an app
//! reaches the board (CT § 0). The ported hand controller joins it with `--relay HOST:PORT`.
//!
//! **One connection at a time** [architect, 2026-10-17]: a second one is accepted, closed at once,
//! and said. Everything here is non-blocking and served from the liaison's main loop, as its socket
//! is: nothing waits.
//!
//! A frame is assembled as TeenAstro's relay and #82's read it (the INDI driver's,
//! `4_Firmware/indi_cyclops_teenastro/src/relay.cpp:128-171` at commit `8b1c9f1`, removed by #364):
//! bytes before `:` are ignored; in a frame, space, CR, LF and 0x06 are dropped (the board drops
//! them too, `CommandSerial.cpp`); 0x06 alone outside a frame is the ACK command; a frame ends at
//! `#`. **A frame goes to the liaison
//! only whole**: the bytes of a frame the client did not finish die with its connection and never
//! reach the board (CT § 0, garde « sérialisation » ; degradation F10). What the board does with a
//! frame, the guards and the reply are the liaison's ([`crate::engine`]).
//!
//! **What a pass does for the relay is bounded** (§ 10.1), whatever the client sends: at most
//! [`ACCEPTS_PER_PASS`] connections accepted — one at most becomes the connection, the others are
//! refused and said together, with their count —, at most [`READ_PER_PASS`] bytes read, and **as
//! many frames as the liaison's queue has room for, counted one by one** — an ACK is a frame —:
//! the bytes after the last frame given wait in the connection's [`READ_CHUNK`] read ahead, then
//! in the kernel. **So is its memory**: a frame kept at most [`KEEP_AT_MOST`] bytes, one read ahead,
//! and at most [`OUTBOX_MAX`] bytes of replies waiting for the hand controller, besides the
//! connection's [`SEND_BUFFER`] in the kernel; beyond it the hand controller does not read what it
//! asked for, and its connection is closed and said.

use std::io::{self, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream, ToSocketAddrs};

use crate::lx200::ACK;

/// A frame longer than this is kept no further: it is stopped anyway, at its `#` (more than 27
/// bytes), as #82's `KEEP_AT_MOST`.
pub const KEEP_AT_MOST: usize = 256;

/// The ports that are not the relay's: the LX200 server's, for the apps (architecture note, m2).
pub const APPS_PORTS: [u16; 2] = [4030, 9999];

/// Connections accepted at most in one pass.
pub const ACCEPTS_PER_PASS: usize = 4;
/// Bytes read at most from the connection in one pass: sixteen reads.
pub const READ_PER_PASS: usize = 8 * 1024;
/// One read of the connection: what it keeps read ahead and not yet assembled, at most.
pub const READ_CHUNK: usize = 512;
/// The replies waiting for the hand controller, at most, in bytes: sixteen of the longest reply
/// the relay reads (1 024 bytes, `engine/handset.rs`), twice the frames the queue takes ahead.
/// A hand controller waits for each reply; one that leaves this much unread does not read.
pub const OUTBOX_MAX: usize = 16 * 1024;
/// The connection's send buffer in the kernel, asked for (Linux doubles it): what the kernel keeps
/// of the replies a hand controller has not read, besides [`OUTBOX_MAX`]. Left to itself, a
/// loopback connection takes megabytes from a peer that does not read.
pub const SEND_BUFFER: usize = 4 * 1024;

/// Assembles a client's bytes into frames.
#[derive(Debug, Default)]
pub struct Assembler {
    frame: Vec<u8>,
    in_frame: bool,
}

impl Assembler {
    /// The frames completed by `bytes`.
    pub fn push(&mut self, bytes: &[u8]) -> Vec<Vec<u8>> {
        bytes.iter().filter_map(|&c| self.byte(c)).collect()
    }

    /// The frame completed by the byte `c`, if it completes one.
    pub fn byte(&mut self, c: u8) -> Option<Vec<u8>> {
        if !self.in_frame {
            if c == b':' {
                self.in_frame = true;
                self.frame = vec![b':'];
            } else if c == ACK {
                return Some(vec![ACK]);
            }
            return None;
        }
        if matches!(c, b' ' | b'\r' | b'\n' | ACK) {
            return None;
        }
        if self.frame.len() < KEEP_AT_MOST {
            self.frame.push(c);
        }
        if c == b'#' {
            self.in_frame = false;
            return Some(std::mem::take(&mut self.frame));
        }
        None
    }

    /// The bytes of a frame begun and not finished.
    pub fn partial(&self) -> &[u8] {
        if self.in_frame { &self.frame } else { &[] }
    }
}

/// Why the connection is gone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cause {
    /// Closed by the hand controller, or its connection failed.
    Closed,
    /// Closed by the liaison: the replies waiting for it went past [`OUTBOX_MAX`].
    NotReading,
}

impl Cause {
    /// As the event `handset_disconnected` says it.
    pub fn name(self) -> &'static str {
        match self {
            Cause::Closed => "closed",
            Cause::NotReading => "not_reading",
        }
    }
}

/// What the listening point saw, for the liaison to decide.
#[derive(Debug)]
pub enum RelayEvent {
    /// `nodelay_error`: why `TCP_NODELAY` could not be set on it, if it could not.
    Connected {
        connection: u64,
        peer: String,
        nodelay_error: Option<String>,
    },
    /// Connections refused in this pass, `count` of them, the last one from `peer`.
    Refused {
        peer: String,
        count: u64,
    },
    Frame {
        connection: u64,
        frame: Vec<u8>,
    },
    Gone {
        connection: u64,
        partial: Vec<u8>,
        cause: Cause,
    },
}

struct Connection {
    id: u64,
    stream: TcpStream,
    assembler: Assembler,
    /// Bytes read and not yet assembled: at most one [`READ_CHUNK`].
    inbox: Vec<u8>,
    outbox: Vec<u8>,
    /// Its replies went past [`OUTBOX_MAX`]: closed at the next pass.
    not_reading: bool,
}

/// The listening point and its one connection.
pub struct Relay {
    listener: TcpListener,
    address: SocketAddr,
    connection: Option<Connection>,
    next_id: u64,
    /// The most bytes of replies waiting at once, this run.
    outbox_peak: usize,
}

/// Checks a relay address: a loopback address, a port that is not the apps'.
pub fn check_address(address: &str) -> Result<SocketAddr, String> {
    let addr = address
        .to_socket_addrs()
        .map_err(|e| format!("the relay's address {address:?}: {e}"))?
        .next()
        .ok_or_else(|| format!("the relay's address {address:?}: none"))?;
    if !addr.ip().is_loopback() {
        return Err(format!(
            "the relay's address {addr}: the relay is local (CT § 0: no app's frame reaches the board), a loopback address is needed"
        ));
    }
    if APPS_PORTS.contains(&addr.port()) {
        return Err(format!(
            "the relay's port {}: 4030 and 9999 are the apps' (the LX200 server's)",
            addr.port()
        ));
    }
    Ok(addr)
}

impl Relay {
    /// Listens at `address` (see [`check_address`]); port 0: a port the system chooses.
    pub fn bind(address: &str) -> io::Result<Relay> {
        let addr = check_address(address).map_err(io::Error::other)?;
        let listener = TcpListener::bind(addr)?;
        listener.set_nonblocking(true)?;
        let address = listener.local_addr()?;
        Ok(Relay {
            listener,
            address,
            connection: None,
            next_id: 1,
            outbox_peak: 0,
        })
    }

    /// Where it listens.
    pub fn address(&self) -> SocketAddr {
        self.address
    }

    /// The connection now, if any.
    pub fn connection(&self) -> Option<u64> {
        self.connection.as_ref().map(|c| c.id)
    }

    /// The most bytes of replies that waited for the hand controller at once.
    pub fn outbox_peak(&self) -> usize {
        self.outbox_peak
    }

    /// Reads and writes the connection — at most `room` frames given, the room the liaison's
    /// queue has —, then accepts: a connection closed is seen before the next one is accepted (a
    /// hand controller that restarts closes, then connects again at once). A connection accepted is
    /// read from the next pass. Never waits.
    pub fn poll(&mut self, room: usize) -> Vec<RelayEvent> {
        let mut events = Vec::new();
        self.read_connection(room, &mut events);
        let mut refused = 0;
        let mut last = String::new();
        for _ in 0..ACCEPTS_PER_PASS {
            match self.listener.accept() {
                Ok((stream, peer)) => {
                    if self.connection.is_some() {
                        // One connection at a time: closed at once.
                        drop(stream);
                        refused += 1;
                        last = peer.to_string();
                        continue;
                    }
                    if stream.set_nonblocking(true).is_err() {
                        continue;
                    }
                    // A frame after one without reply must not wait for a delayed acknowledgement
                    // (#82's finding: the INDI driver's README, « The wire », at commit 8b1c9f1):
                    // a failure is said, with the connection.
                    let nodelay_error = stream.set_nodelay(true).err().map(|e| e.to_string());
                    if let Err(e) =
                        rustix::net::sockopt::set_socket_send_buffer_size(&stream, SEND_BUFFER)
                    {
                        // The bound of the outbox holds all the same; the kernel keeps more.
                        crate::journal::line(format!(
                            "liaison: the relay's connection from {peer}: its send buffer left as \
                             the kernel sets it ({e})"
                        ));
                    }
                    let id = self.next_id;
                    self.next_id += 1;
                    self.connection = Some(Connection {
                        id,
                        stream,
                        assembler: Assembler::default(),
                        inbox: Vec::new(),
                        outbox: Vec::new(),
                        not_reading: false,
                    });
                    events.push(RelayEvent::Connected {
                        connection: id,
                        peer: peer.to_string(),
                        nodelay_error,
                    });
                }
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                Err(_) => break,
            }
        }
        if refused > 0 {
            events.push(RelayEvent::Refused {
                peer: last,
                count: refused,
            });
        }
        events
    }

    fn read_connection(&mut self, room: usize, events: &mut Vec<RelayEvent>) {
        let Some(c) = &mut self.connection else {
            return;
        };
        let mut gone = if c.not_reading {
            Some(Cause::NotReading)
        } else if c.flush().is_err() {
            Some(Cause::Closed)
        } else {
            None
        };
        let mut budget = READ_PER_PASS;
        let mut frames = 0;
        let mut buf = [0u8; READ_CHUNK];
        while gone.is_none() && frames < room {
            if c.inbox.is_empty() {
                if budget == 0 {
                    break;
                }
                match c.stream.read(&mut buf[..READ_CHUNK.min(budget)]) {
                    Ok(0) => gone = Some(Cause::Closed),
                    Ok(n) => {
                        budget -= n;
                        c.inbox.extend_from_slice(&buf[..n]);
                    }
                    Err(e) if e.kind() == io::ErrorKind::WouldBlock => break,
                    Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                    Err(_) => gone = Some(Cause::Closed),
                }
                continue;
            }
            // The bytes read ahead, one by one, up to the next frame: one frame at a time.
            let mut used = 0;
            let mut frame = None;
            for &b in &c.inbox {
                used += 1;
                frame = c.assembler.byte(b);
                if frame.is_some() {
                    break;
                }
            }
            c.inbox.drain(..used);
            if let Some(frame) = frame {
                frames += 1;
                events.push(RelayEvent::Frame {
                    connection: c.id,
                    frame,
                });
            }
        }
        if let Some(cause) = gone
            && let Some(c) = self.connection.take()
        {
            events.push(RelayEvent::Gone {
                connection: c.id,
                partial: c.assembler.partial().to_vec(),
                cause,
            });
        }
    }

    /// Sends a reply to `connection`, if it is still the one connected. Beyond [`OUTBOX_MAX`]
    /// waiting, the reply is not kept, and the connection is closed at the next pass.
    pub fn reply(&mut self, connection: u64, bytes: &[u8]) {
        if let Some(c) = &mut self.connection
            && c.id == connection
            && !c.not_reading
        {
            // What its socket takes first; a write that fails is seen as the connection gone at
            // the next poll.
            let _ = c.flush();
            if c.outbox.len() + bytes.len() > OUTBOX_MAX {
                c.not_reading = true;
                return;
            }
            c.outbox.extend_from_slice(bytes);
            self.outbox_peak = self.outbox_peak.max(c.outbox.len());
            let _ = c.flush();
        }
    }
}

impl Connection {
    fn flush(&mut self) -> io::Result<()> {
        while !self.outbox.is_empty() {
            match self.stream.write(&self.outbox) {
                Ok(0) => return Err(io::ErrorKind::WriteZero.into()),
                Ok(n) => {
                    self.outbox.drain(..n);
                }
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => return Ok(()),
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(e) => return Err(e),
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_are_assembled_as_teenastros_relay_reads_them() {
        let mut a = Assembler::default();
        assert_eq!(a.push(b"xx:GV"), Vec::<Vec<u8>>::new());
        assert_eq!(a.partial(), b":GV");
        assert_eq!(
            a.push(b"P#\r\n:G X\nAS#"),
            vec![b":GVP#".to_vec(), b":GXAS#".to_vec()]
        );
        assert_eq!(a.partial(), b"");
        assert_eq!(
            a.push(&[ACK, b':', b'U', ACK, b'#']),
            vec![vec![ACK], b":U#".to_vec()]
        );
        let long = [b":".as_slice(), &[b'A'; 300], b"#"].concat();
        let frames = a.push(&long);
        assert_eq!(frames.len(), 1);
        assert_eq!(
            frames[0].len(),
            KEEP_AT_MOST,
            "kept no further than its first 256 bytes"
        );
    }

    /// Connected, as the hand controller is, the connection seen by `relay`.
    fn connected(relay: &mut Relay) -> TcpStream {
        let stream = TcpStream::connect(relay.address()).unwrap();
        for _ in 0..100 {
            if relay
                .poll(0)
                .iter()
                .any(|e| matches!(e, RelayEvent::Connected { .. }))
            {
                return stream;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        panic!("not connected");
    }

    /// The frames of a pass are counted one by one, an ACK being one: no more than the room
    /// given, the rest kept for the next passes, none lost.
    #[test]
    fn a_pass_gives_no_more_frames_than_its_room() {
        crate::real_time::bounded(|| {
            let mut relay = Relay::bind("127.0.0.1:0").unwrap();
            let mut h = connected(&mut relay);
            h.write_all(&[ACK; 512]).unwrap();
            h.write_all(b":GVP#").unwrap();
            std::thread::sleep(std::time::Duration::from_millis(50));
            let frames = |events: &[RelayEvent]| {
                events
                    .iter()
                    .filter(|e| matches!(e, RelayEvent::Frame { .. }))
                    .count()
            };
            assert_eq!(frames(&relay.poll(8)), 8);
            assert_eq!(frames(&relay.poll(0)), 0);
            let mut all = 8;
            let mut last = Vec::new();
            for _ in 0..200 {
                let events = relay.poll(8);
                assert!(frames(&events) <= 8);
                all += frames(&events);
                last.extend(events);
                if all == 513 {
                    break;
                }
            }
            assert_eq!(all, 513);
            assert!(
                matches!(last.last(), Some(RelayEvent::Frame { frame, .. }) if frame == b":GVP#")
            );
        });
    }

    /// Bytes that make no frame: a pass reads [`READ_PER_PASS`] of them at most, the rest left in
    /// the kernel for the next passes.
    #[test]
    fn a_pass_reads_no_more_than_its_bound() {
        crate::real_time::bounded(|| {
            let mut relay = Relay::bind("127.0.0.1:0").unwrap();
            let mut h = connected(&mut relay);
            h.write_all(&vec![b'x'; 4 * READ_PER_PASS]).unwrap();
            let waiting = |relay: &Relay| {
                rustix::io::ioctl_fionread(&relay.connection.as_ref().unwrap().stream).unwrap()
                    as usize
            };
            for _ in 0..100 {
                if waiting(&relay) == 4 * READ_PER_PASS {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            for pass in 1..=4 {
                relay.poll(8);
                assert_eq!(waiting(&relay), (4 - pass) * READ_PER_PASS, "pass {pass}");
            }
        });
    }

    /// One pass accepts [`ACCEPTS_PER_PASS`] connections at most; those refused are one event,
    /// with their count.
    #[test]
    fn a_pass_accepts_no_more_than_its_bound_and_says_its_refusals_together() {
        crate::real_time::bounded(|| {
            let mut relay = Relay::bind("127.0.0.1:0").unwrap();
            let _h = connected(&mut relay);
            let _others: Vec<TcpStream> = (0..10)
                .map(|_| TcpStream::connect(relay.address()).unwrap())
                .collect();
            std::thread::sleep(std::time::Duration::from_millis(50));
            let mut counts = Vec::new();
            for _ in 0..5 {
                for e in relay.poll(8) {
                    if let RelayEvent::Refused { count, .. } = e {
                        counts.push(count);
                    }
                }
            }
            assert_eq!(counts, [4, 4, 2]);
        });
    }

    /// Replies a hand controller does not read: beyond [`OUTBOX_MAX`] waiting, none is kept, and
    /// the connection is closed at the next pass, `not_reading`.
    #[test]
    fn replies_not_read_beyond_the_bound_close_the_connection() {
        crate::real_time::bounded(|| {
            let mut relay = Relay::bind("127.0.0.1:0").unwrap();
            let h = connected(&mut relay);
            rustix::net::sockopt::set_socket_recv_buffer_size(&h, 2048).unwrap();
            let id = relay.connection().unwrap();
            let reply = [b'r'; 1000];
            let mut sent = 0;
            while relay.connection.as_ref().is_some_and(|c| !c.not_reading) {
                relay.reply(id, &reply);
                sent += 1;
                assert!(sent < 10_000, "never past its bound");
            }
            assert!(relay.outbox_peak() <= OUTBOX_MAX);
            assert!(relay.outbox_peak() > OUTBOX_MAX - reply.len());
            let events = relay.poll(8);
            assert!(
                matches!(
                    &events[..],
                    [RelayEvent::Gone {
                        cause: Cause::NotReading,
                        ..
                    }]
                ),
                "{events:?}"
            );
            assert_eq!(relay.connection(), None);
        });
    }

    #[test]
    fn the_relay_is_local_and_not_on_the_apps_ports() {
        assert!(check_address("127.0.0.1:4031").is_ok());
        assert!(check_address("127.0.0.1:0").is_ok());
        assert!(check_address("127.0.0.1:4030").is_err());
        assert!(check_address("127.0.0.1:9999").is_err());
        assert!(check_address("0.0.0.0:4031").is_err());
    }

    // The tests that call `Relay::poll` run under a bound in real time (`real_time.rs`, B3): its
    // accept and its reads loop inside it, and a loop that no longer ends fails the test by name.
    #[test]
    fn a_connection_closed_is_seen_before_the_next_is_accepted() {
        crate::real_time::bounded(|| {
            let mut relay = Relay::bind("127.0.0.1:0").unwrap();
            let first = TcpStream::connect(relay.address()).unwrap();
            let mut events = Vec::new();
            for _ in 0..100 {
                events.extend(relay.poll(8));
                if !events.is_empty() {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            // Closed, then connected again before the relay looks: a restart of the hand controller.
            drop(first);
            let _second = TcpStream::connect(relay.address()).unwrap();
            std::thread::sleep(std::time::Duration::from_millis(50));
            let events = relay.poll(8);
            assert!(
                matches!(
                    events[..],
                    [
                        RelayEvent::Gone { connection: 1, .. },
                        RelayEvent::Connected { connection: 2, .. }
                    ]
                ),
                "{events:?}"
            );
        });
    }

    #[test]
    fn one_connection_at_a_time() {
        crate::real_time::bounded(|| {
            let mut relay = Relay::bind("127.0.0.1:0").unwrap();
            let mut first = TcpStream::connect(relay.address()).unwrap();
            let mut events = Vec::new();
            for _ in 0..100 {
                events.extend(relay.poll(8));
                if !events.is_empty() {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            assert!(matches!(
                events[0],
                RelayEvent::Connected { connection: 1, .. }
            ));
            let mut second = TcpStream::connect(relay.address()).unwrap();
            first.write_all(b":GVP#:GV").unwrap();
            let mut seen = Vec::new();
            for _ in 0..100 {
                seen.extend(relay.poll(8));
                if seen.len() >= 2 {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            assert!(
                seen.iter()
                    .any(|e| matches!(e, RelayEvent::Refused { count: 1, .. })),
                "{seen:?}"
            );
            assert!(seen.iter().any(
                |e| matches!(e, RelayEvent::Frame { connection: 1, frame } if frame == b":GVP#")
            ));
            let mut buf = [0u8; 8];
            second
                .set_read_timeout(Some(std::time::Duration::from_secs(2)))
                .unwrap();
            assert_eq!(second.read(&mut buf).unwrap(), 0, "the second one closed");
            relay.reply(1, b"TeenAstro#");
            first
                .set_read_timeout(Some(std::time::Duration::from_secs(2)))
                .unwrap();
            let mut got = [0u8; 10];
            first.read_exact(&mut got).unwrap();
            assert_eq!(&got, b"TeenAstro#");
            drop(first);
            let mut gone = Vec::new();
            for _ in 0..100 {
                gone.extend(relay.poll(8));
                if !gone.is_empty() {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            assert!(
                matches!(&gone[0], RelayEvent::Gone { connection: 1, partial, cause: Cause::Closed } if partial == b":GV"),
                "{gone:?}"
            );
            assert_eq!(relay.connection(), None);
        });
    }
}
