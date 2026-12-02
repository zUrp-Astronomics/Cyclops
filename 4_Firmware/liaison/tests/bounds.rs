// The bounds of the liaison's clients (`7_Docs/contrat-socket-liaison.md` §§ 2, 3.3, 10), against
// the fake mount: a local client, of the socket or of the relay, holds neither the loop nor its
// memory, whatever it sends and however many of them there are.
//
// **What a flood can show here, and what it cannot.** The liaison runs on the board's virtual
// clock, and the CPU a flood takes from it is real time: the heartbeat, the readings and the
// states keep their virtual cadence however long a pass of the loop lasts. What a flood shows is a
// pass that no longer ends — the loop held for good, which the bench's watchdog turns into a
// failure of the test by name (`common::Watchdog`) — and, while it lasts, a healthy client that
// still gets its states and its responses. The bounds themselves — the accepts and the bytes of a
// pass, the clients, the queue, the outboxes — are proved by the lengths the liaison publishes and
// by the unit tests of `src/server.rs` and `src/relay.rs`, which count a single pass.

mod common;

use std::io::{Read, Write};
use std::net::TcpStream;
use std::os::unix::net::UnixStream;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;
use std::time::Duration;

use common::*;
use cyclops_liaison::Config;
use cyclops_liaison::relay::OUTBOX_MAX;
use cyclops_messages::liaison::{Session, action, event};
use cyclops_messages::outbox::Limits;
use cyclops_messages::{Message, Reason};

const S: fn(u64) -> Duration = Duration::from_secs;
const MS: fn(u64) -> Duration = Duration::from_millis;

/// A flood from other threads. [`Flood::stop`] stops it, the liaison running meanwhile: a thread
/// may be blocked in a connect that only the liaison's accept ends. Dropped without it (a test that
/// failed), its threads are told to stop and left.
struct Flood {
    stop: Arc<AtomicBool>,
    threads: Vec<JoinHandle<()>>,
    /// Shut down when the flood stops: a writer blocked in its write comes back.
    shuts: Vec<Box<dyn Fn() + Send>>,
}

impl Flood {
    fn new() -> Flood {
        Flood {
            stop: Arc::new(AtomicBool::new(false)),
            threads: Vec::new(),
            shuts: Vec::new(),
        }
    }

    /// `n` threads that each run `each` until the flood stops.
    fn spawn(&mut self, n: usize, each: impl Fn() + Send + Sync + 'static) {
        let each = Arc::new(each);
        for _ in 0..n {
            let stop = Arc::clone(&self.stop);
            let each = Arc::clone(&each);
            self.threads.push(std::thread::spawn(move || {
                while !stop.load(Ordering::Relaxed) {
                    each();
                }
            }));
        }
    }

    /// One thread that writes, on `stream` set blocking, what `next` gives, again and again until
    /// the flood stops; the stream is shut down then.
    fn writer<T>(
        &mut self,
        stream: T,
        shut: impl Fn() + Send + 'static,
        next: impl Fn() -> Vec<u8> + Send + 'static,
    ) where
        T: Write + Send + 'static,
    {
        let stop = Arc::clone(&self.stop);
        let mut stream = stream;
        self.threads.push(std::thread::spawn(move || {
            while !stop.load(Ordering::Relaxed) {
                if stream.write_all(&next()).is_err() {
                    return;
                }
            }
        }));
        self.shuts.push(Box::new(shut));
    }

    /// Stops the flood, running the liaison until every thread has ended.
    fn stop(mut self, bench: &mut Bench) {
        self.stop.store(true, Ordering::Relaxed);
        for shut in &self.shuts {
            shut();
        }
        let real = std::time::Instant::now();
        while !self.threads.iter().all(JoinHandle::is_finished) {
            assert!(real.elapsed() < S(30), "the flood does not stop");
            bench.run(MS(10));
            std::thread::sleep(MS(1));
        }
        for t in self.threads.drain(..) {
            t.join().unwrap();
        }
    }
}

impl Drop for Flood {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        for shut in &self.shuts {
            shut();
        }
    }
}

/// Reads `stream` until its end, without keeping what comes; whether it ended within `limit` of
/// real time. A Unix socket closed by the liaison with bytes of ours unread ends with a reset.
fn ends(stream: &mut impl Read, limit: Duration) -> bool {
    let real = std::time::Instant::now();
    let mut buf = [0u8; 65536];
    while real.elapsed() < limit {
        match stream.read(&mut buf) {
            Ok(0) => return true,
            Ok(_) => {}
            Err(e) if e.kind() == std::io::ErrorKind::ConnectionReset => return true,
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => std::thread::sleep(MS(1)),
            Err(e) => panic!("{e}"),
        }
    }
    false
}

/// A bench with its session open, its heartbeat to a supervisor, `config`.
fn ready(config: Config) -> (Bench, std::os::unix::net::UnixDatagram) {
    let board = altaz_board();
    let mut bench = Bench::with(
        &board,
        Setup {
            config,
            supervisor: true,
            ..Setup::default()
        },
    );
    let supervisor = bench.supervisor();
    bench.run_until_identified(S(5));
    (bench, supervisor)
}

/// Runs the liaison for `seconds` of the board while something floods it, and holds it to what a
/// healthy client must see meanwhile: the heartbeat within its period, the readings of the line at
/// their cadence and none failed, the session kept, and `healthy`, which reads all along, every
/// state in order and a response to each request. `between` runs between two slices.
fn holds(
    bench: &mut Bench,
    supervisor: &std::os::unix::net::UnixDatagram,
    healthy: &mut Client,
    seconds: u64,
    mut between: impl FnMut(&mut Bench),
) {
    let _ = heartbeats(supervisor);
    healthy.drain();
    healthy.received.clear();
    let reading = bench.state().mount.expect("read").reading;
    let mut beats = Vec::new();
    let mut states = Vec::new();
    let mut ids = Vec::new();
    for slice in 0..seconds * 10 {
        if slice % 5 == 0 {
            ids.push(healthy.request(action::IDENTIFY));
        }
        bench.run(MS(100));
        between(bench);
        beats.extend(heartbeats(supervisor));
        states.extend(healthy.states().into_iter().map(|(seq, _)| seq));
        healthy
            .received
            .retain(|m| matches!(m, Message::Response(_) | Message::Event(_)));
    }
    bench.run(MS(300));
    let n = seconds as usize;
    assert!(beats.len() + 1 >= n, "heartbeats: {}", beats.len());
    assert!(
        beats
            .windows(2)
            .all(|w| w[1].seq == w[0].seq + 1 && w[1].at_ns - w[0].at_ns <= 1_010_000_000),
        "the heartbeat within its period"
    );
    assert!(states.len() + 2 >= n * 4, "states: {}", states.len());
    assert!(
        states.windows(2).all(|w| w[1] == w[0] + 1),
        "every state, in order: {states:?}"
    );
    for id in ids {
        let r = healthy.response(id).expect("every request answered");
        accepted(&r);
    }
    let s = bench.state();
    assert!(
        matches!(s.session, Session::Identified { .. }),
        "{:?}",
        s.session
    );
    let mount = s.mount.expect("read");
    assert!(
        mount.reading >= reading + 4 * seconds - 4,
        "the readings at their cadence: {} then {}",
        reading,
        mount.reading
    );
    assert!(mount.age_ns < 300_000_000, "{}", mount.age_ns);
    assert_eq!(s.exchanges.failed, 0, "no exchange failed");
    for kind in [event::EXCHANGE_FAILED, event::SESSION_LOST] {
        assert!(healthy.events_of(kind).is_empty(), "{kind}");
    }
}

// --- criterion 1: a client that floods does not hold the loop -------------------------------

/// Connections without end to the socket: each pass accepts a few; the others wait in the
/// listening socket's backlog, not in the loop.
#[test]
fn endless_connections_to_the_socket_hold_neither_the_loop_nor_the_others() {
    let (mut bench, supervisor) = ready(Config::default());
    let mut healthy = bench.subscriber();
    let path = bench.paths.socket.clone();
    let mut flood = Flood::new();
    flood.spawn(4, move || {
        let _ = UnixStream::connect(&path);
    });
    holds(&mut bench, &supervisor, &mut healthy, 3, |_| {});
    flood.stop(&mut bench);
    let s = bench.state().socket;
    assert!(
        s.peak_clients as usize <= Config::default().max_clients,
        "{s:?}"
    );
}

/// Connections without end to the relay, a hand controller connected: each pass accepts a few,
/// refused, said together; the hand controller is still answered.
#[test]
fn endless_connections_to_the_relay_hold_neither_the_loop_nor_the_others() {
    let (mut bench, supervisor) = ready(Config::default());
    let mut healthy = bench.subscriber();
    let mut h = bench.handset();
    let address = bench.liaison.relay_address().unwrap();
    let mut flood = Flood::new();
    // Each one waits for the liaison to close it first: the TIME_WAIT is the listening side's,
    // and the flood takes none of the ephemeral ports the other tests connect from.
    flood.spawn(4, move || {
        if let Ok(mut c) = TcpStream::connect(address) {
            c.set_read_timeout(Some(S(1))).unwrap();
            let _ = c.read(&mut [0u8; 1]);
        }
    });
    let mut answers = 0;
    holds(&mut bench, &supervisor, &mut healthy, 3, |bench| {
        if bench.ask(&mut h, b":GVP#", MS(500)) == b"TeenAstro#" {
            answers += 1;
        }
    });
    flood.stop(&mut bench);
    assert!(
        answers >= 25,
        "the hand controller answered {answers} times"
    );
    let refused = bench.state().relay.refused;
    assert!(refused > 0);
    bench.run(S(2));
    let said: u64 = bodies(&mut healthy, event::HANDSET_REFUSED)
        .iter()
        .map(|b| b["count"].as_u64().unwrap())
        .sum();
    assert_eq!(
        said,
        bench.state().relay.refused,
        "every refusal counted in an event"
    );
}

/// A client of the socket that writes without end: a pass reads a bounded part of it.
#[test]
fn endless_writes_of_a_client_hold_neither_the_loop_nor_the_others() {
    let (mut bench, supervisor) = ready(Config::default());
    let mut healthy = bench.subscriber();
    let mut writer = bench.client();
    writer.hello();
    bench.run(MS(20));
    let stream = writer.stream();
    stream.set_nonblocking(false).unwrap();
    let shut = stream.try_clone().unwrap();
    let line = br#"{"type":"subscribe","states":false,"events":false}"#;
    let bytes = [line.as_slice(), b"\n"].concat().repeat(1000);
    let mut flood = Flood::new();
    flood.writer(
        stream,
        move || {
            let _ = shut.shutdown(std::net::Shutdown::Both);
        },
        move || bytes.clone(),
    );
    holds(&mut bench, &supervisor, &mut healthy, 3, |_| {});
    flood.stop(&mut bench);
}

/// Bytes outside any frame, then a frame never finished, without end, at the relay: a pass reads
/// a bounded part of them; nothing reaches the board.
#[test]
fn bytes_outside_a_frame_then_a_frame_never_finished_hold_neither_the_loop_nor_the_others() {
    let (mut bench, supervisor) = ready(Config::default());
    let mut healthy = bench.subscriber();
    let h = bench.handset();
    let stream = h.stream.try_clone().unwrap();
    stream.set_nonblocking(false).unwrap();
    let shut = stream.try_clone().unwrap();
    let framed = Arc::new(AtomicBool::new(false));
    let begun = Arc::new(AtomicBool::new(false));
    let (f, b) = (Arc::clone(&framed), Arc::clone(&begun));
    let mut flood = Flood::new();
    flood.writer(
        stream,
        move || {
            let _ = shut.shutdown(std::net::Shutdown::Both);
        },
        move || {
            if !f.load(Ordering::Relaxed) {
                vec![b'x'; 65536]
            } else if !b.swap(true, Ordering::Relaxed) {
                [b":".as_slice(), &[b'A'; 65535]].concat()
            } else {
                vec![b'A'; 65536]
            }
        },
    );
    holds(&mut bench, &supervisor, &mut healthy, 2, |_| {});
    framed.store(true, Ordering::Relaxed);
    holds(&mut bench, &supervisor, &mut healthy, 2, |_| {});
    flood.stop(&mut bench);
    let s = bench.state();
    assert_eq!(s.relay.frames, 0, "nothing reached the board");
    assert_eq!(s.relay.wait.served, 0);
    drop(h);
}

/// A burst of ACKs at the relay, read in one read: each ACK is a frame, counted one by one —
/// never more of them in the queue than its bound —, and the loop holds meanwhile.
#[test]
fn a_burst_of_acks_holds_neither_the_loop_nor_the_queue() {
    let (mut bench, supervisor) = ready(Config::default());
    let bound = Config::default().relay_pending as u32;
    let mut healthy = bench.subscriber();
    let mut h = bench.handset();
    h.send(&[0x06; 512]);
    let mut queued = Vec::new();
    holds(&mut bench, &supervisor, &mut healthy, 3, |bench| {
        queued.push(bench.state().relay.wait.queued);
    });
    let mut watcher = bench.subscriber();
    bench.run_until(S(30), "every ACK served", |s| s.relay.wait.served == 512);
    let relay = bench.published(&mut watcher).relay;
    assert!(queued.iter().all(|q| *q <= bound), "{queued:?}");
    assert_eq!(relay.queued_peak, bound, "{relay:?}");
    assert_eq!(relay.frames, 512);
    h.drain();
}

/// The bound of the queue holds across connections: the frames of a hand controller gone are
/// still in the queue, to be served (proposition 10), and the next connection's wait behind them.
#[test]
fn the_frames_of_a_connection_gone_still_count_in_the_bound() {
    let (mut bench, _supervisor) = ready(Config::default());
    let bound = Config::default().relay_pending as u32;
    let mut watcher = bench.subscriber();
    let mut first = bench.handset();
    first.send(&b":GXAS#".repeat(bound as usize));
    std::thread::sleep(MS(20));
    // One pass reads the eight; one of them is being served.
    bench.run(MS(1));
    assert!(bench.state().relay.wait.queued >= bound - 1);
    drop(first);
    let mut second = Handset::connect(bench.liaison.relay_address().unwrap());
    second.send(&b":GXAS#".repeat(bound as usize));
    std::thread::sleep(MS(20));
    let mut queued = Vec::new();
    let real = std::time::Instant::now();
    while bench.state().relay.wait.served < 2 * u64::from(bound) {
        assert!(real.elapsed() < S(10), "{:?}", bench.state().relay);
        bench.run(MS(1));
        queued.push(bench.state().relay.wait.queued);
        std::thread::sleep(MS(1));
    }
    assert!(queued.iter().all(|q| *q <= bound), "{queued:?}");
    let relay = bench.published(&mut watcher).relay;
    assert_eq!(relay.queued_peak, bound, "{relay:?}");
    assert_eq!(relay.connections, 2);
    second.drain();
}

// --- criterion 2: the memory is bounded ----------------------------------------------------

/// The ceiling of clients: one more is answered `goodbye` (`over_limit`) and closed; the others
/// are told by `client_refused`, with the count, and the state counts them. A client gone frees
/// its place.
#[test]
fn a_connection_beyond_the_ceiling_is_closed_and_said() {
    let (mut bench, _supervisor) = ready(Config {
        max_clients: 3,
        ..Config::default()
    });
    let mut watcher = bench.subscriber();
    let others: Vec<Client> = (0..2).map(|_| bench.subscriber()).collect();
    let mut beyond: Vec<Client> = (0..6).map(|_| bench.client()).collect();
    bench.run(S(2));
    for c in &mut beyond {
        c.drain();
        assert!(c.closed, "closed");
        assert!(
            matches!(
                &c.received[..],
                [Message::Goodbye(g)] if g.reason == Reason::OverLimit
            ),
            "{:?}",
            c.received
        );
    }
    let said: Vec<_> = bodies(&mut watcher, event::CLIENT_REFUSED);
    assert!(!said.is_empty() && said.len() <= 3, "{said:?}");
    assert_eq!(
        said.iter()
            .map(|b| b["count"].as_u64().unwrap())
            .sum::<u64>(),
        6
    );
    assert_eq!(said[0]["max_clients"], 3);
    let s = bench.published(&mut watcher);
    assert_eq!(s.clients, 3);
    assert_eq!(s.socket.refused, 6);
    assert_eq!(s.socket.peak_clients, 3);
    assert_eq!(s.socket.max_clients, 3);
    drop(others);
    bench.run(MS(100));
    let mut admitted = bench.client();
    bench.run(MS(100));
    assert!(
        admitted.hello_received().is_some(),
        "a place freed is taken"
    );
}

/// A client that does not read the refusals of its lines: its outbox past its hard limit, it is
/// closed — no `goodbye`, its socket full — and said, to the others and in the state (§ 3.3,
/// the refusals of the server).
#[test]
fn a_client_that_does_not_read_its_refusals_is_closed_and_said() {
    not_read_closed(b"x\n".repeat(20_000), false);
}

/// The same, for the responses the liaison sends to its requests (§ 3.3, `send`).
#[test]
fn a_client_that_does_not_read_its_responses_is_closed_and_said() {
    let line = br#"{"type":"request","id":1,"action":"x","args":null}"#;
    not_read_closed([line.as_slice(), b"\n"].concat().repeat(5_000), true);
}

fn not_read_closed(lines: Vec<u8>, requests: bool) {
    let (mut bench, _supervisor) = ready(Config {
        outbox: Limits {
            soft: 8 * 1024,
            hard: 16 * 1024,
        },
        ..Config::default()
    });
    let mut watcher = bench.subscriber();
    let mut deaf = bench.client();
    deaf.hello();
    bench.run(MS(20));
    // Written from another thread: the liaison reads it as the test runs it.
    let mut stream = deaf.stream();
    stream.set_nonblocking(false).unwrap();
    let writer = std::thread::spawn(move || {
        let _ = stream.write_all(&lines);
    });
    let real = std::time::Instant::now();
    while bench.state().socket.closed_not_reading == 0 {
        assert!(
            real.elapsed() < S(30),
            "not closed: {:?}",
            bench.state().socket
        );
        bench.run(MS(5));
        watcher.drain();
        std::thread::sleep(MS(1));
    }
    bench.run(MS(100));
    writer.join().unwrap();
    let closed = bodies(&mut watcher, event::CLIENT_CLOSED);
    assert_eq!(closed.len(), 1, "{closed:?}");
    assert_eq!(closed[0]["reason"], "over_limit");
    assert_eq!(closed[0]["peer"], "test");
    assert_eq!(
        closed[0]["goodbye"], false,
        "its socket full, no goodbye fits"
    );
    if requests {
        assert!(!bodies(&mut watcher, event::ORPHANED).is_empty());
    }
    let s = bench.published(&mut watcher);
    assert_eq!(s.clients, 1, "the watcher alone");
    assert_eq!(s.socket.closed_not_reading, 1);
    // The deaf one, reading at last, finds what its socket held, then the end.
    let mut stream = deaf.stream();
    assert!(ends(&mut stream, S(10)), "closed");
}

/// A hand controller that never reads its replies: the replies waiting for it stay under the
/// relay's bound; beyond, its connection is closed — it has only the close, not speaking the
/// protocol — and said, `cause` `not_reading`, and counted.
#[test]
fn a_handset_that_never_reads_its_replies_is_closed_and_said() {
    let (mut bench, _supervisor) = ready(Config::default());
    let mut watcher = bench.subscriber();
    let h = bench.handset();
    // Small, so that its socket fills in seconds, but not smaller. Below 32 KB, on Linux 6.18, the
    // loopback connection stalls both ways once this buffer is full: its frames stop arriving, no
    // more replies come to fill the outbox, and the bound is never reached (2 KB: stalled at 88
    // frames; 16 KB: at 408, the outbox at 15 755 bytes). At 64 KB the bound is reached well before
    // the stall.
    rustix::net::sockopt::set_socket_recv_buffer_size(&h.stream, 65536).unwrap();
    let mut h = h;
    let real = std::time::Instant::now();
    while bench.state().relay.closed_not_reading == 0 {
        assert!(
            real.elapsed() < S(60),
            "not closed: {:?}",
            bench.state().relay
        );
        let _ = (&h.stream).write(&b":GXAS#".repeat(8));
        bench.run(MS(200));
    }
    bench.run(MS(100));
    let relay = bench.published(&mut watcher).relay;
    assert_eq!(relay.closed_not_reading, 1);
    assert!(relay.outbox_peak_bytes as usize <= OUTBOX_MAX, "{relay:?}");
    assert!(
        relay.outbox_peak_bytes as usize > OUTBOX_MAX - 200,
        "the bound was reached: {relay:?}"
    );
    let gone = bodies(&mut watcher, event::HANDSET_DISCONNECTED);
    assert_eq!(gone.len(), 1);
    assert_eq!(gone[0]["cause"], "not_reading");
    assert!(!bench.state().handset.connected);
    h.drain();
    let _ = &mut h;
}

// --- criterion 4: the refusals make no storm of events -------------------------------------

/// Connections refused in a burst, at the relay as at the socket: a bounded number of events, each
/// with the count it says, all of them counted.
#[test]
fn refusals_in_a_burst_make_a_bounded_number_of_events() {
    let (mut bench, _supervisor) = ready(Config {
        max_clients: 1,
        ..Config::default()
    });
    let mut watcher = bench.subscriber();
    let _h = bench.handset();
    let address = bench.liaison.relay_address().unwrap();
    let mut held = Vec::new();
    for _ in 0..50 {
        held.push((
            TcpStream::connect(address).unwrap(),
            UnixStream::connect(&bench.paths.socket).unwrap(),
        ));
        bench.run(MS(5));
    }
    bench.run(S(3));
    let s = bench.state();
    assert_eq!(s.relay.refused, 50);
    assert_eq!(s.socket.refused, 50);
    for kind in [event::HANDSET_REFUSED, event::CLIENT_REFUSED] {
        let said = bodies(&mut watcher, kind);
        assert!(!said.is_empty() && said.len() <= 2, "{kind}: {said:?}");
        let count: u64 = said.iter().map(|b| b["count"].as_u64().unwrap()).sum();
        assert_eq!(count, 50, "{kind}");
    }
}
