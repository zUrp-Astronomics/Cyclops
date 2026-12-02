// SOURCE: cyclops — 4_Firmware/collector/tests/common/mod.rs, the bench of the collector's tests
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! The bench: a liaison played by a test server that speaks the socket's contract with the types
//! of `cyclops-messages`, the collector's binary as a child process, and the reading of its files
//! by `cyclops_record::Reader`. Every wait is bounded in real time: a block is a named failure,
//! never a timeout of the job.

#![allow(dead_code)]

use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use cyclops_messages::message::ParseError;
use cyclops_messages::{Event, Gap, Hello, Message, PROTOCOL, State, Subscribe};
use cyclops_record::{End, Reader};
use serde_json::{Value, json};

/// The longest any wait of these tests lasts.
pub const DEADLINE: Duration = Duration::from_secs(10);

/// A directory of its own for a test, empty, removed at the end.
pub struct Scratch {
    pub root: PathBuf,
}

impl Scratch {
    pub fn new(name: &str) -> Scratch {
        let root =
            std::env::temp_dir().join(format!("cyclops-collector-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("records")).unwrap();
        Scratch { root }
    }

    /// Where the collector writes.
    pub fn records(&self) -> PathBuf {
        self.root.join("records")
    }

    /// The liaison's socket.
    pub fn socket(&self) -> PathBuf {
        self.root.join("liaison.sock")
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

/// The collector's binary, running.
pub struct Process {
    child: Child,
    stderr: Arc<Mutex<Vec<u8>>>,
    reader: Option<JoinHandle<()>>,
}

impl Process {
    /// `cyclops-collector --dir … --socket …` and `extra`.
    pub fn start(scratch: &Scratch, extra: &[&str]) -> Process {
        let mut command = Command::new(env!("CARGO_BIN_EXE_cyclops-collector"));
        command
            .arg("--dir")
            .arg(scratch.records())
            .arg("--socket")
            .arg(scratch.socket())
            .args(extra);
        Process::spawn(command)
    }

    /// Any command; its standard error is gathered by a thread (a pipe nobody reads would block
    /// the collector's `eprintln!`, a file would fall under the tests' file size limit).
    pub fn spawn(mut command: Command) -> Process {
        let mut child = command
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .expect("the collector starts");
        let mut pipe = child.stderr.take().unwrap();
        let stderr = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&stderr);
        let reader = std::thread::spawn(move || {
            let mut buf = [0u8; 4096];
            while let Ok(n) = pipe.read(&mut buf) {
                if n == 0 {
                    break;
                }
                sink.lock().unwrap().extend_from_slice(&buf[..n]);
            }
        });
        Process {
            child,
            stderr,
            reader: Some(reader),
        }
    }

    /// `cyclops-collector --dir … --socket …` and `extra`, its standard error `stderr` (a journal
    /// played by the test: a pipe whose reader is gone, or one that is full).
    pub fn start_with_stderr(scratch: &Scratch, extra: &[&str], stderr: Stdio) -> Process {
        let child = Command::new(env!("CARGO_BIN_EXE_cyclops-collector"))
            .arg("--dir")
            .arg(scratch.records())
            .arg("--socket")
            .arg(scratch.socket())
            .args(extra)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(stderr)
            .spawn()
            .expect("the collector starts");
        Process {
            child,
            stderr: Arc::new(Mutex::new(Vec::new())),
            reader: None,
        }
    }

    /// Whether it still runs.
    pub fn alive(&mut self) -> bool {
        self.child.try_wait().unwrap().is_none()
    }

    pub fn id(&self) -> u32 {
        self.child.id()
    }

    /// `SIGKILL`, and its end.
    pub fn kill(&mut self) {
        let _ = self.child.kill();
        self.wait_exit();
    }

    /// Its end, within [`DEADLINE`].
    pub fn wait_exit(&mut self) -> ExitStatus {
        let start = Instant::now();
        loop {
            if let Some(status) = self.child.try_wait().unwrap() {
                if let Some(reader) = self.reader.take() {
                    let _ = reader.join();
                }
                return status;
            }
            assert!(
                start.elapsed() < DEADLINE,
                "the collector did not end within {DEADLINE:?}; its stderr:\n{}",
                self.stderr()
            );
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    pub fn stderr(&self) -> String {
        String::from_utf8_lossy(&self.stderr.lock().unwrap()).into_owned()
    }
}

impl Drop for Process {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// The liaison, played: its socket.
pub struct Liaison {
    listener: UnixListener,
}

impl Liaison {
    pub fn bind(scratch: &Scratch) -> Liaison {
        let listener = UnixListener::bind(scratch.socket()).unwrap();
        listener.set_nonblocking(true).unwrap();
        Liaison { listener }
    }

    /// The socket bound again after a liaison of the test ended, its file left there.
    pub fn bind_again(scratch: &Scratch) -> Liaison {
        let _ = std::fs::remove_file(scratch.socket());
        Liaison::bind(scratch)
    }

    /// The collector's connection, within [`DEADLINE`].
    pub fn accept(&self) -> Client {
        let start = Instant::now();
        loop {
            match self.listener.accept() {
                Ok((stream, _)) => {
                    stream.set_nonblocking(false).unwrap();
                    stream.set_read_timeout(Some(DEADLINE)).unwrap();
                    stream.set_write_timeout(Some(DEADLINE)).unwrap();
                    let reader = BufReader::new(stream.try_clone().unwrap());
                    return Client { stream, reader };
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    assert!(
                        start.elapsed() < DEADLINE,
                        "the collector did not connect within {DEADLINE:?}"
                    );
                    std::thread::sleep(Duration::from_millis(5));
                }
                Err(e) => panic!("accept: {e}"),
            }
        }
    }
}

/// The next message the collector sends, skipping those of a type this version does not know;
/// `Ok(None)` at the end of the stream. The bench's own reader: the collector is the peer under
/// test, and every read is bounded by the stream's `DEADLINE`.
fn read_message(reader: &mut impl BufRead) -> std::io::Result<Option<Message>> {
    loop {
        let mut line = Vec::new();
        if reader.read_until(b'\n', &mut line)? == 0 {
            return Ok(None);
        }
        if line.last() == Some(&b'\n') {
            line.pop();
        }
        match Message::parse(&line) {
            Ok(message) => return Ok(Some(message)),
            Err(ParseError::UnknownType(_)) => continue,
            Err(ParseError::Malformed(e)) => {
                return Err(std::io::Error::new(std::io::ErrorKind::InvalidData, e));
            }
        }
    }
}

/// One connection of the collector, on the liaison's side.
pub struct Client {
    pub stream: UnixStream,
    reader: BufReader<UnixStream>,
}

impl Client {
    /// The liaison's `hello` of the run `instance`, then the collector's `hello` and its
    /// subscription, which is returned with the `hello` line sent.
    pub fn hello(&mut self, instance: u64) -> (Vec<u8>, Subscribe) {
        let line = self.send(&Message::Hello(Hello {
            protocol: PROTOCOL,
            peer: "liaison".into(),
            software: "test".into(),
            instance: Some(instance),
            actions: Vec::new(),
        }));
        match read_message(&mut self.reader) {
            Ok(Some(Message::Hello(hello))) => {
                assert_eq!(hello.peer, "collector");
                assert!(PROTOCOL.compatible(hello.protocol));
            }
            other => panic!("the collector's hello expected, got {other:?}"),
        }
        match read_message(&mut self.reader) {
            Ok(Some(Message::Subscribe(subscribe))) => (line, subscribe),
            other => panic!("the collector's subscription expected, got {other:?}"),
        }
    }

    /// Sends a message; returns its line, without its `\n`.
    pub fn send(&mut self, message: &Message) -> Vec<u8> {
        let mut line = message.to_line();
        self.stream.write_all(&line).expect("the collector reads");
        line.pop();
        line
    }

    /// Sends a line written by hand, with its `\n`.
    pub fn send_raw(&mut self, line: &[u8]) {
        let mut bytes = line.to_vec();
        bytes.push(b'\n');
        self.stream.write_all(&bytes).expect("the collector reads");
    }
}

pub fn state(seq: u64, at_ns: u64) -> Message {
    state_with(seq, at_ns, json!({"session": "identified", "n": seq}))
}

pub fn state_with(seq: u64, at_ns: u64, body: Value) -> Message {
    Message::State(State {
        publisher: "liaison".into(),
        seq,
        at_ns,
        body,
    })
}

pub fn event(seq: u64, at_ns: u64) -> Message {
    Message::Event(Event {
        publisher: "liaison".into(),
        seq,
        at_ns,
        kind: "hypothesis".into(),
        body: json!({"hypothesis": "H3", "n": seq}),
    })
}

pub fn gap(since: u64, first_kept: u64) -> Message {
    Message::Gap(Gap {
        publisher: "liaison".into(),
        since,
        first_kept,
    })
}

/// A record read back, owned.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rec {
    pub source: String,
    pub kind: String,
    pub time_ns: u64,
    pub seq: u64,
    pub payload: Vec<u8>,
}

impl Rec {
    /// The payload of one of the collector's records.
    pub fn body(&self) -> Value {
        serde_json::from_slice(&self.payload).expect("a JSON object")
    }
}

/// The session's files in `dir`, in the order of their names.
pub fn files(dir: &Path) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .and_then(cyclops_collector::files::parse_name)
                .is_some()
        })
        .collect();
    files.sort();
    files
}

/// Every record of `paths`, in the reader's order, and where each file ended.
pub fn read(paths: &[PathBuf]) -> (Vec<Rec>, Vec<End>) {
    let mut reader = Reader::open(paths).expect("the files open");
    let mut records = Vec::new();
    while let Some(record) = reader.next() {
        let r = record.expect("a sound record");
        records.push(Rec {
            source: r.source.as_str().to_string(),
            kind: r.kind.as_str().to_string(),
            time_ns: r.time_ns,
            seq: r.seq,
            payload: r.payload.to_vec(),
        });
    }
    (records, reader.ends().to_vec())
}

/// The records of `dir`'s files once `done` holds of them, within [`DEADLINE`].
pub fn wait_for(dir: &Path, what: &str, done: impl Fn(&[Rec]) -> bool) -> Vec<Rec> {
    wait_until(|| files(dir), what, done)
}

/// The records of the files `paths` gives once `done` holds of them, within [`DEADLINE`].
pub fn wait_until(
    paths: impl Fn() -> Vec<PathBuf>,
    what: &str,
    done: impl Fn(&[Rec]) -> bool,
) -> Vec<Rec> {
    let start = Instant::now();
    loop {
        let paths = paths();
        if !paths.is_empty() {
            let (records, _) = read(&paths);
            if done(&records) {
                return records;
            }
        }
        assert!(
            start.elapsed() < DEADLINE,
            "not in the record within {DEADLINE:?}: {what}"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// The records of `source`.
pub fn of<'a>(records: &'a [Rec], source: &str) -> Vec<&'a Rec> {
    records.iter().filter(|r| r.source == source).collect()
}

/// The collector's records of kind `kind`.
pub fn holes<'a>(records: &'a [Rec], kind: &str) -> Vec<&'a Rec> {
    records
        .iter()
        .filter(|r| r.source == cyclops_collector::SOURCE_COLLECTOR && r.kind == kind)
        .collect()
}

/// The date of a message's line.
pub fn date(message: &Message) -> (u64, u64) {
    match message {
        Message::State(s) => (s.at_ns, s.seq),
        Message::Event(e) => (e.at_ns, e.seq),
        other => panic!("no date: {other:?}"),
    }
}
