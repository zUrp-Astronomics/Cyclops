//! The liaison's journal, its standard error, played by the test as the images' `logger` can
//! leave it: a pipe whose reader is gone (the `logger` dead) and a pipe full that nobody reads (the
//! `logger` held). The binary, `cyclops-liaison`, on the fake mount behind a TCP bridge of the
//! test's (the board's clock on the wall clock, as `cyclops-fake-mount-bridge` runs it): neither
//! journal kills it nor holds its loop — it opens its session, serves the line, beats; its
//! journal's lines are lost (`liaison/src/journal.rs`). And its exit statuses stay those of
//! its README when no line of its journal can be written.

use std::io::{ErrorKind, PipeReader, PipeWriter, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::os::unix::net::UnixDatagram;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use cyclops_fake_mount::{Board, Config, Direction, Port};
use cyclops_messages::{Heartbeat, Message};
use rustix::fs::{OFlags, fcntl_getfl, fcntl_setfl};

/// The longest any wait of these tests lasts.
const DEADLINE: Duration = Duration::from_secs(20);

/// A directory of its own for a test, removed at the end.
struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Scratch {
        let root =
            std::env::temp_dir().join(format!("cyclops-liaison-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        Scratch(root)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The fake mount's hand-controller port as a TCP socket, in a thread of the test: booted
/// free-running, then served on the wall clock, one millisecond at a time.
struct Bridge {
    address: SocketAddr,
    /// Bytes the board received on its hand-controller port.
    received: Arc<AtomicU64>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Bridge {
    fn start() -> Bridge {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let address = listener.local_addr().unwrap();
        let board = Board::start(Config::default()).unwrap();
        board.advance(Duration::from_secs(4)).unwrap();
        let mut link = board.link(Port::Shc);
        let _ = link.read_now();
        let received = Arc::new(AtomicU64::new(0));
        let stop = Arc::new(AtomicBool::new(false));
        let (count, end) = (Arc::clone(&received), Arc::clone(&stop));
        let thread = std::thread::spawn(move || {
            let mut client: Option<TcpStream> = None;
            let v0 = board.now();
            let w0 = Instant::now();
            let mut buf = [0u8; 512];
            while !end.load(Ordering::SeqCst) {
                if let Ok((stream, _)) = listener.accept() {
                    stream.set_nonblocking(true).unwrap();
                    // A reply's bytes leave as they reach the line's end, as from the board.
                    stream.set_nodelay(true).unwrap();
                    let _ = link.read_now();
                    client = Some(stream);
                }
                if let Some(stream) = client.as_mut() {
                    loop {
                        match stream.read(&mut buf) {
                            Ok(0) => {
                                client = None;
                                break;
                            }
                            Ok(n) => link.write_all(&buf[..n]).unwrap(),
                            Err(e) if e.kind() == ErrorKind::WouldBlock => break,
                            Err(_) => {
                                client = None;
                                break;
                            }
                        }
                    }
                }
                let target = v0 + w0.elapsed();
                let now = board.now();
                if target > now {
                    board.advance(target - now).unwrap();
                }
                let bytes = link.read_now();
                if let Some(stream) = client.as_mut() {
                    stream.set_nonblocking(false).unwrap();
                    if stream.write_all(&bytes).is_err() {
                        client = None;
                    } else {
                        stream.set_nonblocking(true).unwrap();
                    }
                }
                count.store(
                    board.passed(Port::Shc, Direction::ToBoard),
                    Ordering::SeqCst,
                );
                std::thread::sleep(Duration::from_millis(1));
            }
        });
        Bridge {
            address,
            received,
            stop,
            thread: Some(thread),
        }
    }

    fn received(&self) -> u64 {
        self.received.load(Ordering::SeqCst)
    }
}

impl Drop for Bridge {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// The liaison's binary, killed when dropped.
struct Liaison(Child);

impl Liaison {
    fn start(args: &[&str], stderr: Stdio) -> Liaison {
        Liaison(
            Command::new(env!("CARGO_BIN_EXE_cyclops-liaison"))
                .args(args)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(stderr)
                .spawn()
                .expect("the liaison starts"),
        )
    }

    fn alive(&mut self) -> bool {
        self.0.try_wait().unwrap().is_none()
    }

    /// Its exit status, within [`DEADLINE`].
    fn status(&mut self) -> Option<i32> {
        let start = Instant::now();
        loop {
            if let Some(status) = self.0.try_wait().unwrap() {
                return status.code();
            }
            assert!(start.elapsed() < DEADLINE, "the liaison did not end");
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}

impl Drop for Liaison {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// A pipe whose reader is closed: every write to it fails (`EPIPE`).
fn dead_journal() -> PipeWriter {
    let (reader, writer) = std::io::pipe().unwrap();
    drop(reader);
    writer
}

/// A pipe filled to its last byte, its reader kept and never read: every write to it blocks.
fn full_journal() -> (PipeReader, PipeWriter) {
    let (reader, mut writer) = std::io::pipe().unwrap();
    let flags = fcntl_getfl(&writer).unwrap();
    fcntl_setfl(&writer, flags | OFlags::NONBLOCK).unwrap();
    let chunk = [b'.'; 4096];
    for size in [chunk.len(), 1] {
        loop {
            match writer.write(&chunk[..size]) {
                Ok(_) => {}
                Err(e) if e.kind() == ErrorKind::WouldBlock => break,
                Err(e) => panic!("filling the pipe: {e}"),
            }
        }
    }
    // Blocking again: the liaison's writes wait for a reader that never comes.
    fcntl_setfl(&writer, flags).unwrap();
    (reader, writer)
}

/// Reads `reader` until `fragment` has come, within [`DEADLINE`]; what came.
fn read_until(reader: &mut PipeReader, fragment: &str) -> String {
    let mut text = Vec::new();
    let mut buf = [0u8; 65536];
    let start = Instant::now();
    while !String::from_utf8_lossy(&text).contains(fragment) {
        assert!(start.elapsed() < DEADLINE, "never came: {fragment}");
        let n = reader.read(&mut buf).unwrap();
        assert!(n > 0, "the journal closed before {fragment}");
        text.extend_from_slice(&buf[..n]);
    }
    String::from_utf8_lossy(&text).into_owned()
}

/// The heartbeats that came, read as a supervisor reads them.
fn beats(supervisor: &UnixDatagram, into: &mut Vec<Heartbeat>) {
    let mut buf = [0u8; 1024];
    while let Ok(n) = supervisor.recv(&mut buf) {
        if let Ok(Message::Heartbeat(h)) = Message::parse(&buf[..n - 1]) {
            into.push(h);
        }
    }
}

/// The liaison on the fake mount, its journal `stderr`; `started` runs once it is started. Through
/// its opening and its session, every event of which goes to that journal, its loop goes on: it
/// beats, none of its beats missing (20 of them, consecutive), and serves the line — the board
/// receives its frames after its tenth beat still. A loop the journal held would stop both, for
/// good: the waits, [`DEADLINE`] at most, end only on a loop that no longer turns. How fast it
/// beats is not judged here (the CI judges the code, not the machine's speed): its period is
/// judged on the board's virtual clock (`tests/socket.rs`, `the_heartbeat_stops_when_the_loop_freezes`).
fn serves_and_beats(name: &str, stderr: Stdio, started: impl FnOnce()) -> Liaison {
    let scratch = Scratch::new(name);
    let bridge = Bridge::start();
    let path = scratch.0.join("supervisor.sock");
    let supervisor = UnixDatagram::bind(&path).unwrap();
    supervisor.set_nonblocking(true).unwrap();
    let socket = scratch.0.join("liaison.sock");
    let tcp = bridge.address.to_string();
    let mut liaison = Liaison::start(
        &[
            "--tcp",
            &tcp,
            "--socket",
            socket.to_str().unwrap(),
            "--supervisor",
            path.to_str().unwrap(),
            "--heartbeat-ms",
            "100",
            "--relay",
            "127.0.0.1:0",
            "--no-time-origin",
            "--no-rate-offset-mark",
        ],
        stderr,
    );
    started();
    let mut heard = Vec::new();
    let start = Instant::now();
    let mut received_at_10th = None;
    while heard.len() < 20 || received_at_10th.is_none_or(|at| bridge.received() <= at) {
        let seqs: Vec<u64> = heard.iter().map(|b: &Heartbeat| b.seq).collect();
        assert!(
            start.elapsed() < DEADLINE,
            "the loop no longer turns: beats {seqs:?}, {} bytes received by the board, {:?} after \
             the tenth beat",
            bridge.received(),
            received_at_10th
        );
        assert!(liaison.alive(), "the liaison died of its journal");
        std::thread::sleep(Duration::from_millis(20));
        beats(&supervisor, &mut heard);
        if received_at_10th.is_none() && heard.len() >= 10 {
            received_at_10th = Some(bridge.received());
        }
    }
    assert!(liaison.alive(), "the liaison died of its journal");
    let seqs: Vec<u64> = heard.iter().map(|b| b.seq).collect();
    assert!(
        heard.windows(2).all(|w| w[1].seq == w[0].seq + 1),
        "{seqs:?}"
    );
    liaison
}

/// The `logger` dead: read until the liaison's start-up lines are written, then closed. Every
/// line after — the events of its opening and of its session — fails with `EPIPE`, and the
/// liaison goes on.
#[test]
fn a_dead_journal_neither_kills_the_liaison_nor_stops_its_loop() {
    let (mut reader, writer) = std::io::pipe().unwrap();
    let _liaison = serves_and_beats("dead-journal", Stdio::from(writer), move || {
        read_until(&mut reader, "cyclops-liaison: relay listening at ");
        drop(reader);
    });
}

/// The `logger` held: the pipe is full before the liaison starts, and nobody reads it. Its loop
/// does not wait for it; once read again, the journal takes up its lines.
#[test]
fn a_held_journal_never_holds_the_liaison_s_loop() {
    let (mut reader, writer) = full_journal();
    let mut liaison = serves_and_beats("held-journal", Stdio::from(writer), || {});
    read_until(&mut reader, "cyclops-liaison: listening at ");
    assert!(liaison.alive());
}

/// Its exit statuses with a dead journal: 2 for a wrong usage, 1 when its relay cannot listen —
/// after the diagnostic of a line absent at the start — never the 101 of a panic on the write.
#[test]
fn a_dead_journal_keeps_the_exit_statuses() {
    let mut liaison = Liaison::start(&["--no-such-option"], Stdio::from(dead_journal()));
    assert_eq!(liaison.status(), Some(2));

    let scratch = Scratch::new("dead-journal-status");
    let socket = scratch.0.join("liaison.sock");
    // A port nobody listens on: the line is absent at the start, and said so.
    let nobody = TcpListener::bind("127.0.0.1:0").unwrap();
    let line = nobody.local_addr().unwrap().to_string();
    drop(nobody);
    // A port taken: the relay cannot listen there.
    let taken = TcpListener::bind("127.0.0.1:0").unwrap();
    let relay = taken.local_addr().unwrap().to_string();
    let mut liaison = Liaison::start(
        &[
            "--tcp",
            &line,
            "--socket",
            socket.to_str().unwrap(),
            "--relay",
            &relay,
            "--no-time-origin",
            "--no-rate-offset-mark",
        ],
        Stdio::from(dead_journal()),
    );
    assert_eq!(liaison.status(), Some(1));
}
