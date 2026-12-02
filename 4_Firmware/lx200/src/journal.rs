// SOURCE: cyclops — 4_Firmware/lx200/src/journal.rs, the journal of the server and of the spy
// AUTHOR: engineer
// DATE: 2026-10-17
// STATUS: active

//! The journal: one line per event, the same format for the server and the spy, so that one reader
//! ([`parse`], [`streams`]) turns either into the byte streams of each connection — a session
//! rewritten as an E8 sequence.
//!
//! ```text
//! 2026-10-17T21:03:04.123456Z +12.345678 4030 c3 rx "#:GR#"
//! 2026-10-17T21:03:04.123590Z +12.345812 4030 c3 tx "05:34:32#"
//! 2026-10-17T21:03:04.123601Z +12.345823 4030 c3 note client stellarium ...
//! ```
//!
//! - the instant on the system's clock, UTC, to the microsecond; then the seconds since the
//!   program started, on the monotonic clock (delays stay right when NTP moves the clock);
//! - the listening port (`-` for the program's own lines), the connection (`c<n>`, numbered from 1
//!   in order of acceptance, across ports; `c0` for the program's own lines);
//! - the kind: `open` (the peer's address), `close` (why), `rx` (bytes received from the client,
//!   as one read returned them), `tx` (bytes sent to the client, one write), `note` (what the
//!   program made of it);
//! - for `rx` and `tx`, the bytes between double quotes: printable ASCII as is, `\\` and `\"`
//!   escaped, any other byte `\xHH`. A read or a write longer than [`CHUNK`] bytes takes several
//!   lines, the next ones of kind `rx+` / `tx+`: syslog cuts long lines (BusyBox's syslogd reads
//!   256 bytes).
//!
//! A line may carry a prefix (syslog's date, host and tag): the reader looks for the instant.

use std::collections::BTreeMap;
use std::io::Write;
use std::sync::{Arc, Mutex};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use crate::astro;

/// The longest run of bytes on one `rx`/`tx` line.
pub const CHUNK: usize = 32;

/// Where the lines go, and the program's start.
#[derive(Clone)]
pub struct Journal {
    out: Arc<Mutex<Box<dyn Write + Send>>>,
    start: Instant,
}

/// The ISO 8601 form, to the microsecond, of a Unix time.
pub fn iso8601(unix_seconds: f64) -> String {
    let total = (unix_seconds * 1e6).round() as i64;
    let (days, micros) = (
        total.div_euclid(86_400_000_000),
        total.rem_euclid(86_400_000_000),
    );
    let c = astro::civil_from_unix((days * 86_400) as f64);
    let (h, rem) = (micros / 3_600_000_000, micros % 3_600_000_000);
    let (m, rem) = (rem / 60_000_000, rem % 60_000_000);
    let (s, us) = (rem / 1_000_000, rem % 1_000_000);
    format!(
        "{:04}-{:02}-{:02}T{h:02}:{m:02}:{s:02}.{us:06}Z",
        c.year, c.month, c.day
    )
}

/// The system's clock, as a Unix time.
pub fn system_unix_now() -> f64 {
    match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(d) => d.as_secs_f64(),
        Err(e) => -e.duration().as_secs_f64(),
    }
}

/// Bytes as the journal writes them, without the quotes.
pub fn escape(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(bytes.len());
    for &b in bytes {
        match b {
            b'\\' => s.push_str("\\\\"),
            b'"' => s.push_str("\\\""),
            0x20..=0x7e => s.push(b as char),
            _ => s.push_str(&format!("\\x{b:02x}")),
        }
    }
    s
}

/// The bytes of an escaped string (without its quotes); `None` if it is malformed.
pub fn unescape(s: &str) -> Option<Vec<u8>> {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] != b'\\' {
            out.push(b[i]);
            i += 1;
            continue;
        }
        match b.get(i + 1)? {
            b'\\' => out.push(b'\\'),
            b'"' => out.push(b'"'),
            b'x' => {
                let hex = s.get(i + 2..i + 4)?;
                out.push(u8::from_str_radix(hex, 16).ok()?);
                i += 2;
            }
            _ => return None,
        }
        i += 2;
    }
    Some(out)
}

impl Journal {
    /// A journal that writes its lines to `out`.
    pub fn new(out: Box<dyn Write + Send>) -> Journal {
        Journal {
            out: Arc::new(Mutex::new(out)),
            start: Instant::now(),
        }
    }

    /// A journal on the standard output.
    pub fn stdout() -> Journal {
        Journal::new(Box::new(std::io::stdout()))
    }

    fn line(&self, port: Option<u16>, conn: u64, kind: &str, rest: &str) {
        let wall = iso8601(system_unix_now());
        let mono = self.start.elapsed().as_secs_f64();
        let port = port.map_or_else(|| "-".to_string(), |p| p.to_string());
        let text = format!("{wall} +{mono:.6} {port} c{conn} {kind} {rest}\n");
        let mut out = self.out.lock().unwrap_or_else(|e| e.into_inner());
        // A journal that cannot be written must not stop the service.
        let _ = out.write_all(text.as_bytes());
        let _ = out.flush();
    }

    fn bytes(&self, port: u16, conn: u64, kind: &str, bytes: &[u8]) {
        for (i, chunk) in bytes.chunks(CHUNK).enumerate() {
            let kind = if i == 0 {
                kind.to_string()
            } else {
                format!("{kind}+")
            };
            self.line(Some(port), conn, &kind, &format!("\"{}\"", escape(chunk)));
        }
    }

    /// A connection accepted on `port`, from `peer`.
    pub fn open(&self, port: u16, conn: u64, peer: &str) {
        self.line(Some(port), conn, "open", peer);
    }

    /// A connection's end, and why.
    pub fn close(&self, port: u16, conn: u64, why: &str) {
        self.line(Some(port), conn, "close", why);
    }

    /// Bytes received from the client.
    pub fn rx(&self, port: u16, conn: u64, bytes: &[u8]) {
        self.bytes(port, conn, "rx", bytes);
    }

    /// Bytes sent to the client.
    pub fn tx(&self, port: u16, conn: u64, bytes: &[u8]) {
        self.bytes(port, conn, "tx", bytes);
    }

    /// What the program made of a connection's frames.
    pub fn note(&self, port: u16, conn: u64, text: &str) {
        self.line(Some(port), conn, "note", text);
    }

    /// A line of the program itself (start, configuration).
    pub fn program(&self, text: &str) {
        self.line(None, 0, "note", text);
    }
}

/// One line of the journal, read back.
#[derive(Debug, Clone, PartialEq)]
pub struct Record {
    pub wall: String,
    /// Seconds since the program started.
    pub mono: f64,
    pub port: Option<u16>,
    pub conn: u64,
    /// `open`, `close`, `rx`, `rx+`, `tx`, `tx+`, `note`.
    pub kind: String,
    /// The bytes of `rx`/`tx` lines; the text of the others, as bytes.
    pub data: Vec<u8>,
}

fn is_instant(token: &str) -> bool {
    let b = token.as_bytes();
    b.len() == 27 && b[4] == b'-' && b[7] == b'-' && b[10] == b'T' && b[19] == b'.' && b[26] == b'Z'
}

/// Reads one line of the journal, wherever it starts in `line`; `None` if it holds none.
pub fn parse(line: &str) -> Option<Record> {
    let start = line
        .match_indices(|c: char| c.is_ascii_digit())
        .map(|(i, _)| i)
        .find(|&i| line.get(i..i + 27).is_some_and(is_instant))?;
    let mut parts = line[start..].trim_end_matches(['\n', '\r']).splitn(6, ' ');
    let wall = parts.next()?.to_string();
    let mono = parts.next()?.strip_prefix('+')?.parse().ok()?;
    let port = match parts.next()? {
        "-" => None,
        p => Some(p.parse().ok()?),
    };
    let conn = parts.next()?.strip_prefix('c')?.parse().ok()?;
    let kind = parts.next()?.to_string();
    let rest = parts.next().unwrap_or("");
    let data = if kind.starts_with("rx") || kind.starts_with("tx") {
        unescape(rest.strip_prefix('"')?.strip_suffix('"')?)?
    } else {
        rest.as_bytes().to_vec()
    };
    Some(Record {
        wall,
        mono,
        port,
        conn,
        kind,
        data,
    })
}

/// Which way bytes went.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Way {
    /// From the client.
    Rx,
    /// To the client.
    Tx,
}

/// One read or one write of a connection.
#[derive(Debug, Clone, PartialEq)]
pub struct Exchange {
    pub mono: f64,
    pub way: Way,
    pub bytes: Vec<u8>,
}

/// The connections of a journal, each with its reads and writes in order, a read or a write cut
/// over several lines put together again. The key is (port, connection).
pub fn streams<'a>(
    records: impl IntoIterator<Item = &'a Record>,
) -> BTreeMap<(u16, u64), Vec<Exchange>> {
    let mut map: BTreeMap<(u16, u64), Vec<Exchange>> = BTreeMap::new();
    for r in records {
        let Some(port) = r.port else { continue };
        let (way, more) = match r.kind.as_str() {
            "rx" => (Way::Rx, false),
            "rx+" => (Way::Rx, true),
            "tx" => (Way::Tx, false),
            "tx+" => (Way::Tx, true),
            _ => continue,
        };
        let list = map.entry((port, r.conn)).or_default();
        match list.last_mut() {
            Some(last) if more && last.way == way => last.bytes.extend_from_slice(&r.data),
            _ => list.push(Exchange {
                mono: r.mono,
                way,
                bytes: r.data.clone(),
            }),
        }
    }
    map
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::{self, RecvTimeoutError};
    use std::time::Duration;

    /// Runs `check` on its own thread and fails, by name, if it has not returned within 10 s of
    /// real time (the checks take microseconds). The reader's loops walk an index: a fault that
    /// sends it back would hang the suite, unnamed, until the job's time limit — the bound turns
    /// the hang into a failure (B3 applied to the suite; CARTE.md, « How to read a row »).
    fn bounded(name: &str, check: impl FnOnce() + Send + 'static) {
        let bound = Duration::from_secs(10);
        let (done, finished) = mpsc::channel();
        let thread = std::thread::spawn(move || {
            check();
            let _ = done.send(());
        });
        match finished.recv_timeout(bound) {
            Ok(()) => thread.join().unwrap(),
            Err(RecvTimeoutError::Timeout) => {
                panic!(
                    "{name}: the journal's reader has not returned within {bound:?} of real time"
                )
            }
            Err(RecvTimeoutError::Disconnected) => {
                if let Err(panic) = thread.join() {
                    std::panic::resume_unwind(panic);
                }
            }
        }
    }

    #[test]
    fn every_byte_survives_the_escape() {
        bounded("every_byte_survives_the_escape", || {
            let all: Vec<u8> = (0..=255).collect();
            assert_eq!(unescape(&escape(&all)).unwrap(), all);
            assert_eq!(
                escape(b"\x06:Sd+22\xdf00:52#\"\\"),
                "\\x06:Sd+22\\xdf00:52#\\\"\\\\"
            );
        });
    }

    #[test]
    fn a_line_is_read_back_behind_a_syslog_prefix() {
        bounded("a_line_is_read_back_behind_a_syslog_prefix", || {
            let line = "Oct 17 21:03:04 cyclops-shc user.info cyclops-lx200: \
                        2026-10-17T21:03:04.123456Z +12.345678 4030 c3 rx \"#:GR# \\x06\"";
            let r = parse(line).unwrap();
            assert_eq!(r.wall, "2026-10-17T21:03:04.123456Z");
            assert_eq!((r.mono, r.port, r.conn), (12.345678, Some(4030), 3));
            assert_eq!(
                (r.kind.as_str(), r.data.as_slice()),
                ("rx", &b"#:GR# \x06"[..])
            );
            let r = parse("2026-10-17T21:03:04.123456Z +0.000001 - c0 note start").unwrap();
            assert_eq!(
                (r.port, r.kind.as_str(), r.data.as_slice()),
                (None, "note", &b"start"[..])
            );
            assert_eq!(parse("Oct 17 21:03:04 something else"), None);
        });
    }

    #[test]
    fn instants_are_written_to_the_microsecond() {
        let unix = (astro::days_from_civil(2026, 10, 17) * 86_400) as f64 + 3723.25;
        assert_eq!(iso8601(unix), "2026-10-17T01:02:03.250000Z");
    }

    /// Lines written to memory.
    #[derive(Clone, Default)]
    struct Sink(Arc<Mutex<Vec<u8>>>);

    impl Write for Sink {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(buf);
            Ok(buf.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    impl Sink {
        fn records(&self) -> Vec<Record> {
            String::from_utf8(self.0.lock().unwrap().clone())
                .unwrap()
                .lines()
                .map(|l| parse(l).unwrap_or_else(|| panic!("unreadable: {l}")))
                .collect()
        }
    }

    /// The Unix time of an instant as the journal writes it, `YYYY-MM-DDTHH:MM:SS.ffffffZ`.
    fn unix_of(wall: &str) -> f64 {
        let field = |a: usize, b: usize| wall[a..b].parse::<i64>().unwrap();
        let days = astro::days_from_civil(field(0, 4), field(5, 7) as u32, field(8, 10) as u32);
        (days * 86_400 + field(11, 13) * 3600 + field(14, 16) * 60 + field(17, 19)) as f64
            + field(20, 26) as f64 / 1e6
    }

    fn system_now() -> f64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs_f64()
    }

    #[test]
    fn a_line_s_instant_is_the_system_s_time() {
        bounded("a_line_s_instant_is_the_system_s_time", || {
            let before = system_now();
            let now = system_unix_now();
            let sink = Sink::default();
            Journal::new(Box::new(sink.clone())).program("start");
            let after = system_now();
            assert!(before <= now && now <= after, "{before} {now} {after}");
            // The instant is written to the microsecond, rounded: 1 ms either side is room enough.
            let wall = unix_of(&sink.records()[0].wall);
            assert!(
                before - 1e-3 <= wall && wall <= after + 1e-3,
                "{before} {wall} {after}"
            );
        });
    }

    #[test]
    fn a_near_instant_in_the_prefix_is_not_taken_for_the_line_s() {
        bounded(
            "a_near_instant_in_the_prefix_is_not_taken_for_the_line_s",
            || {
                // The prefix holds 27 bytes shaped like an instant but for its `T` (a space): every
                // other mark of the pattern is there, so each mark is needed to pass it by.
                let line = "2026-10-17 21:03:04.123456Z cyclops-shc cyclops-lx200: \
                        2026-10-17T21:03:05.000001Z +1.500000 4030 c3 tx \"1\"";
                let r = parse(line).unwrap();
                assert_eq!(r.wall, "2026-10-17T21:03:05.000001Z");
                assert_eq!(
                    (r.mono, r.kind.as_str(), r.data.as_slice()),
                    (1.5, "tx", &b"1"[..])
                );
            },
        );
    }

    #[test]
    fn a_read_cut_over_lines_is_one_exchange_and_two_reads_are_two() {
        bounded(
            "a_read_cut_over_lines_is_one_exchange_and_two_reads_are_two",
            || {
                let sink = Sink::default();
                let journal = Journal::new(Box::new(sink.clone()));
                let long: Vec<u8> = (0..40u8).map(|i| b'A' + i % 26).collect();
                journal.rx(4030, 1, &long);
                journal.rx(4030, 1, b":GR#");
                journal.tx(4030, 1, b"05:34:32#");
                journal.tx(4030, 1, b"1");
                let records = sink.records();
                let kinds: Vec<&str> = records.iter().map(|r| r.kind.as_str()).collect();
                assert_eq!(kinds, ["rx", "rx+", "rx", "tx", "tx"]);
                let got: Vec<(Way, Vec<u8>)> = streams(&records)[&(4030, 1)]
                    .iter()
                    .map(|e| (e.way, e.bytes.clone()))
                    .collect();
                assert_eq!(
                    got,
                    [
                        (Way::Rx, long),
                        (Way::Rx, b":GR#".to_vec()),
                        (Way::Tx, b"05:34:32#".to_vec()),
                        (Way::Tx, b"1".to_vec()),
                    ]
                );
            },
        );
    }
}
