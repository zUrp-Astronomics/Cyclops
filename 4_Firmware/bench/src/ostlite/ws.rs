//! A minimal client of OST's WebSocket protocol (RFC 6455, text frames, no extensions), the part
//! `5_App/ost/ost_client.py` speaks as OST's web front does: the full dump (`DU`, answered by
//! `{"d": {"m": {<module>: …}}}`) and a value set (`SV`). A thread reads the server, so the
//! connection never blocks it, and answers its pings; the dump it reads is parsed by
//! [`crate::phd2::json`].

use std::io::{self, Read, Write};
use std::net::TcpStream;
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::phd2::json::{self, Value};

/// The mask of the frames this client sends: RFC 6455 wants one, OST does not care which.
const MASK: [u8; 4] = [0x37, 0xfa, 0x21, 0x3d];

#[derive(Default)]
struct Shared {
    dumps: u64,
    modules: Vec<String>,
    /// In the order of the client's watched elements.
    values: Vec<Option<f64>>,
    closed: bool,
}

/// What a dump said: its modules, and the watched elements' values, as numbers.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Dump {
    pub modules: Vec<String>,
    pub values: Vec<Option<f64>>,
    /// From the request to the answer.
    pub ms: f64,
}

/// An element watched in every dump: `(module, property, element)`.
pub type Watch = (&'static str, &'static str, &'static str);

pub struct Client {
    writer: Arc<Mutex<TcpStream>>,
    shared: Arc<(Mutex<Shared>, Condvar)>,
    reader: Option<JoinHandle<()>>,
    stream: TcpStream,
}

fn element_number(dump: &Value, (module, property, element): Watch) -> Option<f64> {
    dump.get("d")?
        .get("m")?
        .get(module)?
        .get("p")?
        .get(property)?
        .get("e")?
        .get(element)?
        .get("value")?
        .as_f64()
}

/// A frame of the client's: FIN, text, masked by [`MASK`].
pub fn frame(payload: &[u8]) -> Vec<u8> {
    let mut out = vec![0x81];
    let n = payload.len();
    if n < 126 {
        out.push(0x80 | n as u8);
    } else if n < 65_536 {
        out.push(0x80 | 126);
        out.extend_from_slice(&(n as u16).to_be_bytes());
    } else {
        out.push(0x80 | 127);
        out.extend_from_slice(&(n as u64).to_be_bytes());
    }
    out.extend_from_slice(&MASK);
    out.extend(
        payload
            .iter()
            .enumerate()
            .map(|(i, b)| b ^ MASK[i % MASK.len()]),
    );
    out
}

/// The modules of a dump message (the keys of `d.m`), and the watched elements' values.
pub fn dump_of(text: &str, watch: &[Watch]) -> Option<(Vec<String>, Vec<Option<f64>>)> {
    let value = json::parse(text).ok()?;
    let Value::Object(modules) = value.get("d")?.get("m")? else {
        return None;
    };
    Some((
        modules.iter().map(|(name, _)| name.clone()).collect(),
        watch.iter().map(|w| element_number(&value, *w)).collect(),
    ))
}

fn handshake(stream: &mut TcpStream, port: u16) -> io::Result<Vec<u8>> {
    write!(
        stream,
        "GET / HTTP/1.1\r\nHost: localhost:{port}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\nSec-WebSocket-Version: 13\r\n\r\n"
    )?;
    let mut response = Vec::new();
    let mut byte = [0u8; 4096];
    loop {
        if let Some(at) = response.windows(4).position(|w| w == b"\r\n\r\n") {
            let head = String::from_utf8_lossy(&response[..at]).into_owned();
            if !head.lines().next().is_some_and(|l| l.contains(" 101 ")) {
                return Err(io::Error::other(format!("handshake refused: {head}")));
            }
            return Ok(response.split_off(at + 4));
        }
        let n = stream.read(&mut byte)?;
        if n == 0 {
            return Err(io::Error::other("closed during the handshake"));
        }
        response.extend_from_slice(&byte[..n]);
    }
}

/// One frame from the head of `buffer`, removed from it, once it is whole; else `None`. Masked
/// frames (the fake server of the tests) are unmasked.
fn take_frame(buffer: &mut Vec<u8>) -> Option<(u8, Vec<u8>)> {
    if buffer.len() < 2 {
        return None;
    }
    let (b0, b1) = (buffer[0], buffer[1]);
    let mut at = 2usize;
    let mut n = (b1 & 0x7f) as usize;
    if n == 126 {
        if buffer.len() < 4 {
            return None;
        }
        n = u16::from_be_bytes([buffer[2], buffer[3]]) as usize;
        at = 4;
    } else if n == 127 {
        if buffer.len() < 10 {
            return None;
        }
        n = u64::from_be_bytes(buffer[2..10].try_into().ok()?) as usize;
        at = 10;
    }
    let mask = if b1 & 0x80 != 0 {
        if buffer.len() < at + 4 {
            return None;
        }
        let m: [u8; 4] = buffer[at..at + 4].try_into().ok()?;
        at += 4;
        Some(m)
    } else {
        None
    };
    if buffer.len() < at + n {
        return None;
    }
    let mut payload = buffer[at..at + n].to_vec();
    if let Some(m) = mask {
        for (i, b) in payload.iter_mut().enumerate() {
            *b ^= m[i % 4];
        }
    }
    buffer.drain(..at + n);
    Some((b0, payload))
}

fn read_loop(
    mut stream: TcpStream,
    writer: Arc<Mutex<TcpStream>>,
    shared: Arc<(Mutex<Shared>, Condvar)>,
    mut buffer: Vec<u8>,
    watch: Vec<Watch>,
) {
    let mut chunk = [0u8; 65_536];
    let mut fragments: Vec<u8> = Vec::new();
    loop {
        while let Some((b0, payload)) = take_frame(&mut buffer) {
            match b0 & 0x0f {
                0x0..=0x2 => {
                    fragments.extend_from_slice(&payload);
                    if b0 & 0x80 != 0 {
                        let text = String::from_utf8_lossy(&fragments).into_owned();
                        fragments.clear();
                        if let Some((modules, values)) = dump_of(&text, &watch) {
                            let (lock, condvar) = &*shared;
                            if let Ok(mut s) = lock.lock() {
                                s.dumps += 1;
                                s.modules = modules;
                                s.values = values;
                                condvar.notify_all();
                            }
                        }
                    }
                }
                0x9 => {
                    let mut pong = vec![0x8a, 0x80 | payload.len() as u8];
                    pong.extend_from_slice(&MASK);
                    pong.extend(
                        payload
                            .iter()
                            .enumerate()
                            .map(|(i, b)| b ^ MASK[i % MASK.len()]),
                    );
                    if let Ok(mut w) = writer.lock() {
                        let _ = w.write_all(&pong);
                    }
                }
                0x8 => {
                    close(&shared);
                    return;
                }
                _ => {}
            }
        }
        match stream.read(&mut chunk) {
            Ok(0) => {
                close(&shared);
                return;
            }
            Ok(n) => buffer.extend_from_slice(&chunk[..n]),
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                ) => {}
            Err(_) => {
                close(&shared);
                return;
            }
        }
    }
}

fn close(shared: &Arc<(Mutex<Shared>, Condvar)>) {
    let (lock, condvar) = &**shared;
    if let Ok(mut s) = lock.lock() {
        s.closed = true;
        condvar.notify_all();
    }
}

impl Client {
    /// Connects to OST's WebSocket on `127.0.0.1:port`, or says why not, within `timeout`.
    /// `watch`: the elements every dump's answer reads.
    pub fn connect(port: u16, timeout: Duration, watch: &[Watch]) -> io::Result<Client> {
        let addr = std::net::SocketAddr::from(([127, 0, 0, 1], port));
        let mut stream = TcpStream::connect_timeout(&addr, timeout)?;
        stream.set_read_timeout(Some(timeout))?;
        stream.set_write_timeout(Some(Duration::from_secs(10)))?;
        let buffer = handshake(&mut stream, port)?;
        // The read timeout of the loop: long enough not to spin, short enough to notice the end.
        stream.set_read_timeout(Some(Duration::from_millis(500)))?;
        let writer = Arc::new(Mutex::new(stream.try_clone()?));
        let shared = Arc::new((Mutex::new(Shared::default()), Condvar::new()));
        let (reader_stream, reader_writer, reader_shared) = (
            stream.try_clone()?,
            Arc::clone(&writer),
            Arc::clone(&shared),
        );
        let watch = watch.to_vec();
        let reader = thread::spawn(move || {
            read_loop(reader_stream, reader_writer, reader_shared, buffer, watch);
        });
        Ok(Client {
            writer,
            shared,
            reader: Some(reader),
            stream,
        })
    }

    fn send(&self, message: &str) -> io::Result<()> {
        self.writer
            .lock()
            .map_err(|_| io::Error::other("the client's writer is poisoned"))?
            .write_all(&frame(message.as_bytes()))
    }

    /// Asks for the full dump and waits for its answer.
    pub fn dump(&self, timeout: Duration) -> Result<Dump, String> {
        let (lock, condvar) = &*self.shared;
        let seen = lock.lock().map_err(|_| "poisoned")?.dumps;
        let start = Instant::now();
        self.send(r#"{"DU":{"language":"en"}}"#)
            .map_err(|e| format!("cannot send DU: {e}"))?;
        let deadline = start + timeout;
        let mut guard = lock.lock().map_err(|_| "poisoned")?;
        loop {
            if guard.dumps > seen {
                return Ok(Dump {
                    modules: guard.modules.clone(),
                    values: guard.values.clone(),
                    ms: start.elapsed().as_secs_f64() * 1000.0,
                });
            }
            if guard.closed {
                return Err("the server closed the connection".to_owned());
            }
            let now = Instant::now();
            if now >= deadline {
                return Err(format!("no dump within {} s", timeout.as_secs()));
            }
            let wait = deadline - now;
            guard = condvar.wait_timeout(guard, wait).map_err(|_| "poisoned")?.0;
        }
    }

    /// Sets a boolean element of a module, as the front does.
    pub fn set_bool(
        &self,
        module: &str,
        property: &str,
        element: &str,
        value: bool,
    ) -> Result<(), String> {
        self.send(&format!(
            r#"{{"SV":{{"m":{{"{module}":{{"p":{{"{property}":{{"e":{{"{element}":{value}}}}}}}}}}}}}}}"#
        ))
        .map_err(|e| format!("cannot send SV: {e}"))
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        let _ = self.stream.shutdown(std::net::Shutdown::Both);
        if let Some(reader) = self.reader.take() {
            let _ = reader.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    fn fake_server(listener: TcpListener, dumps: usize) -> JoinHandle<Vec<String>> {
        thread::spawn(move || {
            let (mut s, _) = listener.accept().unwrap();
            let mut head = Vec::new();
            let mut byte = [0u8; 1];
            while !head.ends_with(b"\r\n\r\n") {
                s.read_exact(&mut byte).unwrap();
                head.push(byte[0]);
            }
            s.write_all(b"HTTP/1.1 101 Switching Protocols\r\n\r\n")
                .unwrap();
            let mut received = Vec::new();
            let mut buffer: Vec<u8> = Vec::new();
            let mut chunk = [0u8; 4096];
            while received.len() < dumps + 1 {
                while let Some((_, payload)) = take_frame(&mut buffer) {
                    let text = String::from_utf8(payload).unwrap();
                    if text.contains("\"DU\"") {
                        let body = br#"{"d":{"m":{"Navigator":{},"Focus":{}}}}"#;
                        let mut out = vec![0x81, body.len() as u8];
                        out.extend_from_slice(body);
                        s.write_all(&out).unwrap();
                    }
                    received.push(text);
                }
                let n = s.read(&mut chunk).unwrap();
                if n == 0 {
                    break;
                }
                buffer.extend_from_slice(&chunk[..n]);
            }
            received
        })
    }

    #[test]
    fn a_frame_is_masked_with_its_length() {
        assert_eq!(&frame(b"hi")[..2], &[0x81, 0x82]);
        let long = vec![b'a'; 300];
        assert_eq!(&frame(&long)[..4], &[0x81, 0xfe, 0x01, 0x2c]);
        let mut buffer = frame(b"hello");
        let (b0, payload) = take_frame(&mut buffer).unwrap();
        assert_eq!((b0 & 0x0f, payload.as_slice()), (1, &b"hello"[..]));
        assert!(buffer.is_empty());
    }

    #[test]
    fn dump_modules_are_the_keys_of_d_m() {
        assert_eq!(
            dump_of(
                r#"{"d":{"m":{"Focus":{"p":{"values":{"e":{"focpos":{"value":7}}}}}}}}"#,
                &[("Focus", "values", "focpos"), ("Focus", "values", "other")],
            ),
            Some((vec!["Focus".to_owned()], vec![Some(7.0), None]))
        );
        assert_eq!(dump_of(r#"{"sv":{"m":{}}}"#, &[]), None);
        assert_eq!(dump_of("not json", &[]), None);
    }

    #[test]
    fn a_dump_and_a_value_set_go_through_a_server() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = fake_server(listener, 1);
        let client = Client::connect(port, Duration::from_secs(5), &[]).unwrap();
        let dump = client.dump(Duration::from_secs(5)).unwrap();
        assert_eq!(
            dump.modules,
            vec!["Navigator".to_owned(), "Focus".to_owned()]
        );
        assert!(dump.ms >= 0.0);
        client.set_bool("Focus", "actions", "loop", true).unwrap();
        drop(client);
        let received = server.join().unwrap();
        assert_eq!(received[0], r#"{"DU":{"language":"en"}}"#);
        assert_eq!(
            received[1],
            r#"{"SV":{"m":{"Focus":{"p":{"actions":{"e":{"loop":true}}}}}}}"#
        );
    }
}
