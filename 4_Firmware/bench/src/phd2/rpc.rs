// SOURCE: cyclops — 4_Firmware/bench/src/phd2/rpc.rs
// AUTHOR: engineer
// DATE: 2026-10-18 (#195)
// STATUS: active

//! The client of PHD2's JSON-RPC server (port `4400 + instance − 1`): one JSON value per line,
//! requests `{"method":…,"params":…,"id":n}` ended by `\r\n`, answers `{"jsonrpc":"2.0",
//! "result"|"error":…,"id":n}`, and events `{"Event":…,"Timestamp":…}` interleaved with them at any
//! time (PHD2 v2.6.14, `src/event_server.cpp`).
//!
//! As the workshop's note on driving PHD2 says (`reports/phd2-pilotage.md`, § 7), **one request at
//! a time**: [`Client::call`] sends one and reads until its answer; the events read meanwhile are
//! kept, in order, for [`Client::next_event`]. A request stays under PHD2's 1 024-byte input buffer
//! (`event_server.cpp:384`): a longer one is refused here, not sent. Every line read, answer or event,
//! is handed to the journal the client was given, with the time it was read.

use std::collections::VecDeque;
use std::io::{self, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::{Duration, Instant};

use super::json::{self, Value};

/// The longest request PHD2 reads.
pub const MAX_REQUEST: usize = 1023;

/// An event of PHD2: its name and the whole value.
#[derive(Debug, Clone, PartialEq)]
pub struct Event {
    pub name: String,
    pub value: Value,
    /// When the client read it.
    pub read_at: Instant,
}

impl Event {
    /// PHD2's own time of the event (`Timestamp`, seconds since the epoch, to the millisecond).
    pub fn timestamp(&self) -> Option<f64> {
        self.value.get("Timestamp").and_then(Value::as_f64)
    }

    pub fn number(&self, key: &str) -> Option<f64> {
        self.value.get(key).and_then(Value::as_f64)
    }

    pub fn text(&self, key: &str) -> Option<&str> {
        self.value.get(key).and_then(Value::as_str)
    }
}

/// What a call can end with.
#[derive(Debug)]
pub enum Error {
    Io(io::Error),
    /// No answer, or no line, before the deadline.
    Timeout(String),
    /// PHD2 answered with an error.
    Phd2 {
        code: f64,
        message: String,
    },
    /// Something read is not what the protocol says.
    Protocol(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Io(e) => write!(f, "{e}"),
            Error::Timeout(what) => write!(f, "timed out: {what}"),
            Error::Phd2 { code, message } => write!(f, "PHD2 error {code}: {message}"),
            Error::Protocol(what) => write!(f, "protocol: {what}"),
        }
    }
}

impl From<io::Error> for Error {
    fn from(e: io::Error) -> Error {
        Error::Io(e)
    }
}

/// Where the lines go: each line read (`'<'`) or written (`'>'`), with the time.
pub type Journal = Box<dyn FnMut(char, Instant, &str) + Send>;

pub struct Client {
    stream: TcpStream,
    buffer: Vec<u8>,
    pending: VecDeque<Event>,
    next_id: u64,
    journal: Journal,
}

impl Client {
    /// Connects to `address`, trying again until `patience` is spent (PHD2 opens its port some
    /// time after it starts).
    pub fn connect(
        address: SocketAddr,
        patience: Duration,
        journal: Journal,
    ) -> Result<Client, Error> {
        let deadline = Instant::now() + patience;
        loop {
            match TcpStream::connect_timeout(&address, Duration::from_secs(2)) {
                Ok(stream) => {
                    stream.set_nodelay(true)?;
                    return Ok(Client {
                        stream,
                        buffer: Vec::new(),
                        pending: VecDeque::new(),
                        next_id: 1,
                        journal,
                    });
                }
                Err(e) if Instant::now() >= deadline => {
                    return Err(Error::Timeout(format!("connecting to {address}: {e}")));
                }
                Err(_) => std::thread::sleep(Duration::from_millis(250)),
            }
        }
    }

    /// One line from the server, waiting until `deadline`; `None` when none came.
    fn read_line(&mut self, deadline: Instant) -> Result<Option<String>, Error> {
        loop {
            if let Some(end) = self.buffer.iter().position(|&b| b == b'\n') {
                let line: Vec<u8> = self.buffer.drain(..=end).collect();
                let text = String::from_utf8_lossy(&line).trim_end().to_owned();
                if text.is_empty() {
                    continue;
                }
                (self.journal)('<', Instant::now(), &text);
                return Ok(Some(text));
            }
            let now = Instant::now();
            if now >= deadline {
                return Ok(None);
            }
            self.stream
                .set_read_timeout(Some((deadline - now).max(Duration::from_millis(1))))?;
            let mut chunk = [0u8; 4096];
            match self.stream.read(&mut chunk) {
                Ok(0) => {
                    return Err(Error::Io(io::Error::new(
                        io::ErrorKind::UnexpectedEof,
                        "PHD2 closed the connection",
                    )));
                }
                Ok(n) => self.buffer.extend_from_slice(&chunk[..n]),
                Err(e)
                    if matches!(
                        e.kind(),
                        io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                    ) =>
                {
                    return Ok(None);
                }
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                Err(e) => return Err(Error::Io(e)),
            }
        }
    }

    /// Reads one line and sorts it: an event is queued, an answer returned.
    fn read_one(&mut self, deadline: Instant) -> Result<Option<Value>, Error> {
        let Some(line) = self.read_line(deadline)? else {
            return Ok(None);
        };
        let value = json::parse(&line).map_err(|e| Error::Protocol(format!("{e}: {line}")))?;
        if let Some(name) = value.get("Event").and_then(Value::as_str) {
            self.pending.push_back(Event {
                name: name.to_owned(),
                value: value.clone(),
                read_at: Instant::now(),
            });
            return Ok(Some(Value::Null));
        }
        Ok(Some(value))
    }

    /// Calls `method` with `params` (`Value::Null`: none) and waits for its answer until `timeout`.
    /// The answer's `result`, or PHD2's error.
    pub fn call(&mut self, method: &str, params: Value, timeout: Duration) -> Result<Value, Error> {
        let id = self.next_id;
        self.next_id += 1;
        let mut members = vec![("method", Value::from(method))];
        if params != Value::Null {
            members.push(("params", params));
        }
        members.push(("id", Value::from(id as i64)));
        let request = Value::object(members).to_string();
        if request.len() > MAX_REQUEST {
            return Err(Error::Protocol(format!(
                "{method}: a request of {} bytes, PHD2 reads {MAX_REQUEST} at most",
                request.len()
            )));
        }
        (self.journal)('>', Instant::now(), &request);
        self.stream.write_all(format!("{request}\r\n").as_bytes())?;
        let deadline = Instant::now() + timeout;
        loop {
            match self.read_one(deadline)? {
                None => {
                    return Err(Error::Timeout(format!(
                        "{method}: no answer in {timeout:?}"
                    )));
                }
                Some(Value::Null) => continue,
                Some(answer) => {
                    let answered = answer.get("id").and_then(Value::as_f64);
                    if answered != Some(id as f64) {
                        return Err(Error::Protocol(format!(
                            "{method}: an answer to id {answered:?}, not {id}: {answer}"
                        )));
                    }
                    if let Some(error) = answer.get("error") {
                        return Err(Error::Phd2 {
                            code: error
                                .get("code")
                                .and_then(Value::as_f64)
                                .unwrap_or(f64::NAN),
                            message: error
                                .get("message")
                                .and_then(Value::as_str)
                                .unwrap_or("")
                                .to_owned(),
                        });
                    }
                    return Ok(answer.get("result").cloned().unwrap_or(Value::Null));
                }
            }
        }
    }

    /// The next event, waiting until `deadline`; `None` when none came.
    pub fn next_event(&mut self, deadline: Instant) -> Result<Option<Event>, Error> {
        loop {
            if let Some(event) = self.pending.pop_front() {
                return Ok(Some(event));
            }
            match self.read_one(deadline)? {
                None => return Ok(None),
                Some(Value::Null) => continue,
                Some(other) => {
                    return Err(Error::Protocol(format!(
                        "an answer nobody asked for: {other}"
                    )));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader};
    use std::net::TcpListener;
    use std::sync::{Arc, Mutex};
    use std::thread;

    fn journal() -> (Journal, Arc<Mutex<Vec<String>>>) {
        let lines = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&lines);
        (
            Box::new(move |dir, _, line: &str| sink.lock().unwrap().push(format!("{dir} {line}"))),
            lines,
        )
    }

    #[test]
    fn an_answer_is_found_among_events_which_are_kept_in_order() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let server = thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            let mut out = stream.try_clone().unwrap();
            out.write_all(
                b"{\"Event\":\"Version\",\"Timestamp\":1.5,\"PHDVersion\":\"2.6.14\"}\r\n",
            )
            .unwrap();
            let mut reader = BufReader::new(stream);
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            let request = json::parse(&line).unwrap();
            assert_eq!(
                request.get("method").and_then(Value::as_str),
                Some("get_app_state")
            );
            assert!(request.get("params").is_none());
            // An event, then the answer cut in two writes.
            out.write_all(
                b"{\"Event\":\"AppState\",\"State\":\"Stopped\"}\r\n{\"jsonrpc\":\"2.0\",\"res",
            )
            .unwrap();
            out.flush().unwrap();
            thread::sleep(Duration::from_millis(50));
            out.write_all(b"ult\":\"Stopped\",\"id\":1}\r\n").unwrap();
            line.clear();
            reader.read_line(&mut line).unwrap();
            let request = json::parse(&line).unwrap();
            assert_eq!(
                request.get("params"),
                Some(&Value::Array(vec![Value::from(1000_i64)]))
            );
            out.write_all(b"{\"jsonrpc\":\"2.0\",\"error\":{\"code\":1,\"message\":\"bad exposure\"},\"id\":2}\r\n").unwrap();
            thread::sleep(Duration::from_millis(200));
        });
        let (journal, lines) = journal();
        let mut client = Client::connect(address, Duration::from_secs(5), journal).unwrap();
        let state = client
            .call("get_app_state", Value::Null, Duration::from_secs(5))
            .unwrap();
        assert_eq!(state, Value::from("Stopped"));
        let error = client
            .call(
                "set_exposure",
                Value::Array(vec![Value::from(1000_i64)]),
                Duration::from_secs(5),
            )
            .unwrap_err();
        assert!(
            matches!(&error, Error::Phd2 { message, .. } if message == "bad exposure"),
            "{error}"
        );
        let deadline = Instant::now() + Duration::from_millis(100);
        let first = client.next_event(deadline).unwrap().unwrap();
        assert_eq!(
            (first.name.as_str(), first.timestamp()),
            ("Version", Some(1.5))
        );
        assert_eq!(
            client.next_event(deadline).unwrap().unwrap().text("State"),
            Some("Stopped")
        );
        assert!(
            client
                .next_event(Instant::now() + Duration::from_millis(50))
                .unwrap()
                .is_none()
        );
        server.join().unwrap();
        let lines = lines.lock().unwrap();
        assert_eq!(lines.iter().filter(|l| l.starts_with('>')).count(), 2);
        assert_eq!(lines.iter().filter(|l| l.starts_with('<')).count(), 4);
    }

    #[test]
    fn no_answer_is_a_timeout_and_a_long_request_is_not_sent() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let server = thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            thread::sleep(Duration::from_millis(500));
            drop(stream);
        });
        let (journal, lines) = journal();
        let mut client = Client::connect(address, Duration::from_secs(5), journal).unwrap();
        let long = Value::from("x".repeat(MAX_REQUEST).as_str());
        assert!(matches!(
            client.call("find_star", long, Duration::from_secs(1)),
            Err(Error::Protocol(_))
        ));
        assert!(lines.lock().unwrap().is_empty());
        assert!(matches!(
            client.call("get_app_state", Value::Null, Duration::from_millis(100)),
            Err(Error::Timeout(_))
        ));
        server.join().unwrap();
    }

    #[test]
    fn a_server_that_is_not_there_yet_is_waited_for() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        drop(listener);
        let started = Instant::now();
        let (journal, _) = journal();
        assert!(matches!(
            Client::connect(address, Duration::from_millis(600), journal),
            Err(Error::Timeout(_))
        ));
        assert!(started.elapsed() >= Duration::from_millis(600));
    }
}
