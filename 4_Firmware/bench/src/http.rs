// SOURCE: cyclops — 4_Firmware/bench/src/http.rs
// AUTHOR: engineer
// DATE: 2026-10-15
// STATUS: active

//! The image's http server: plain text, `GET` and `HEAD`, one thread per connection, a bounded
//! read — at most [`MAX_REQUEST_HEAD`] bytes of a request, for at most [`READ_TIMEOUT`] — and the
//! connection closed after its answer. (It is `cyclops-hello`'s, the image's former server, with
//! pages chosen by path.)
//!
//! The pages ([`page`]), read from the card at each request:
//!
//! | Path | Page |
//! |---|---|
//! | `/` | the last measurement: its results when it is complete, its progress while it runs |
//! | `/passes` | every pass and block of the last measurement, as recorded |
//! | `/runs` | the measurements kept on the card |
//! | `/runs/<n>`, `/runs/<n>/passes` | the same, for measurement `n` |
//!
//! While a measurement runs, the answer carries `Refresh: 15`: a browser reloads it by itself.

use std::fmt::Write as _;
use std::fs;
use std::io::{self, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use crate::run::{self, Status};
use crate::system::System;

/// The longest request head read; a longer one is answered 431.
pub const MAX_REQUEST_HEAD: usize = 8 * 1024;
/// How long a client may take to send its request head.
pub const READ_TIMEOUT: Duration = Duration::from_secs(5);
/// Seconds after which a browser reloads a page of a measurement that runs.
pub const REFRESH_S: u32 = 15;

/// What the server serves from.
#[derive(Debug, Clone)]
pub struct Site {
    /// The measurements (`Config::state`).
    pub state: PathBuf,
    /// The build's record (`Config::build_info`).
    pub build_info: PathBuf,
    /// Whether ssh is on, and with which keys: shown at the head of every page.
    pub ssh: PathBuf,
    /// The board, to tell a measurement that runs from one whose process is gone.
    pub system: System,
}

/// A page: its status, its body, and whether the browser should reload it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Page {
    pub code: u16,
    pub body: String,
    pub refresh: bool,
}

fn found(body: String, refresh: bool) -> Page {
    Page {
        code: 200,
        body,
        refresh,
    }
}

fn not_found(path: &str) -> Page {
    Page {
        code: 404,
        body: format!("{path}: no such page; see / , /passes , /runs\n"),
        refresh: false,
    }
}

fn banner(site: &Site) -> String {
    let mut out = format!(
        "cyclops-bench {} (commit {}, {}, {})\n",
        env!("CARGO_PKG_VERSION"),
        crate::COMMIT,
        crate::RUSTC,
        crate::TARGET
    );
    match fs::read_to_string(&site.ssh) {
        Ok(text) => out.push_str(&text),
        Err(_) => out.push_str("ssh: unknown\n"),
    }
    if !out.ends_with('\n') {
        out.push('\n');
    }
    out.push('\n');
    out
}

fn run_page(site: &Site, n: usize, dir: &Path, passes: bool) -> Page {
    let status = run::status(dir);
    let running = run::live(&site.system, &status);
    if passes {
        let text = fs::read_to_string(dir.join("passes.txt")).unwrap_or_default();
        return found(
            format!(
                "{}run {n}: {}; every pass and block, as recorded\n\n{text}",
                banner(site),
                status.text()
            ),
            running,
        );
    }
    let file = if status == Status::Complete {
        "results.txt"
    } else {
        "progress.txt"
    };
    let mut body = banner(site);
    match status {
        Status::Interrupted => {
            let _ = writeln!(
                body,
                "run {n} was INTERRUPTED (the board was switched off or rebooted during it): what it had measured is below, and at /runs/{n}/passes\n"
            );
        }
        Status::Failed(ref why) => {
            let _ = writeln!(body, "run {n} FAILED: {why}\n");
        }
        Status::Running { .. } if !running => {
            let _ = writeln!(
                body,
                "run {n} STOPPED: its process is gone (killed, or the board rebooted); the next boot keeps it as interrupted and measures again\n"
            );
        }
        _ => {}
    }
    body.push_str(
        &fs::read_to_string(dir.join(file))
            .unwrap_or_else(|_| format!("run {n}: {}; nothing written yet\n", status.text())),
    );
    found(body, running)
}

/// The page at `path`.
pub fn page(site: &Site, path: &str) -> Page {
    let path = path.split(['?', '#']).next().unwrap_or("/");
    let runs = run::runs(&site.state);
    match path {
        "/" | "/passes" => match runs.last() {
            Some((n, dir)) => run_page(site, *n, dir, path == "/passes"),
            None => {
                let build = fs::read_to_string(&site.build_info).unwrap_or_default();
                found(
                    format!(
                        "{}no measurement on this card yet: it starts by itself about 30 s after boot.\n\n{build}",
                        banner(site)
                    ),
                    true,
                )
            }
        },
        "/runs" => {
            let mut body = banner(site);
            if runs.is_empty() {
                body.push_str("no measurement on this card yet\n");
            }
            for (n, dir) in &runs {
                let _ = writeln!(body, "/runs/{n}: {}", run::status(dir).text());
            }
            found(body, false)
        }
        _ => {
            let rest = path.strip_prefix("/runs/").unwrap_or("");
            let (number, passes) = match rest.strip_suffix("/passes") {
                Some(number) => (number, true),
                None => (rest, false),
            };
            match number.parse::<usize>().ok().and_then(|n| {
                runs.iter()
                    .find(|(m, _)| *m == n)
                    .map(|(m, dir)| (*m, dir.clone()))
            }) {
                Some((n, dir)) => run_page(site, n, &dir, passes),
                None => not_found(path),
            }
        }
    }
}

/// The complete answer, status line to body, to a request head (`head` holds what was read of
/// the request, up to and including its empty line when there was one).
pub fn respond(site: &Site, head: &[u8]) -> Vec<u8> {
    if !head.ends_with(b"\r\n\r\n") {
        // No empty line: the head was cut at its bound, or the client stopped sending.
        return if head.len() >= MAX_REQUEST_HEAD {
            answer(431, "", true, false)
        } else {
            answer(400, "", true, false)
        };
    }
    // The head ends with an empty line, so it holds at least one CRLF.
    let line_end = head
        .windows(2)
        .position(|pair| pair == b"\r\n")
        .unwrap_or(0);
    let Ok(request_line) = std::str::from_utf8(&head[..line_end]) else {
        return answer(400, "", true, false);
    };
    let mut parts = request_line.split(' ');
    let (Some(method), Some(target), Some(version), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return answer(400, "", true, false);
    };
    if target.is_empty() || !version.starts_with("HTTP/1.") {
        return answer(400, "", true, false);
    }
    match method {
        "GET" | "HEAD" => {
            let page = page(site, target);
            answer(page.code, &page.body, method == "GET", page.refresh)
        }
        _ => answer(405, "", true, false),
    }
}

fn reason(code: u16) -> &'static str {
    match code {
        200 => "OK",
        400 => "Bad Request",
        404 => "Not Found",
        405 => "Method Not Allowed",
        431 => "Request Header Fields Too Large",
        _ => "Internal Server Error",
    }
}

fn answer(code: u16, body: &str, with_body: bool, refresh: bool) -> Vec<u8> {
    let allow = if code == 405 {
        "Allow: GET, HEAD\r\n"
    } else {
        ""
    };
    let refresh = if refresh {
        format!("Refresh: {REFRESH_S}\r\n")
    } else {
        String::new()
    };
    let mut out = format!(
        "HTTP/1.1 {code} {}\r\n\
         Content-Type: text/plain; charset=utf-8\r\n\
         Content-Length: {}\r\n\
         Cache-Control: no-store\r\n\
         {allow}{refresh}\
         Connection: close\r\n\
         \r\n",
        reason(code),
        body.len()
    )
    .into_bytes();
    if with_body {
        out.extend_from_slice(body.as_bytes());
    }
    out
}

/// Reads a request head: until its empty line, [`MAX_REQUEST_HEAD`] bytes, or the end of the
/// stream, whichever comes first.
pub fn read_head(stream: &mut impl Read) -> io::Result<Vec<u8>> {
    let mut head = Vec::with_capacity(1024);
    let mut chunk = [0u8; 1024];
    while head.len() < MAX_REQUEST_HEAD && !head.ends_with(b"\r\n\r\n") {
        let want = chunk.len().min(MAX_REQUEST_HEAD - head.len());
        let read = stream.read(&mut chunk[..want])?;
        if read == 0 {
            break;
        }
        head.extend_from_slice(&chunk[..read]);
        // The empty line may sit before the end of what was read (a client that sends a body):
        // what follows it is not looked at.
        if let Some(end) = head.windows(4).position(|four| four == b"\r\n\r\n") {
            head.truncate(end + 4);
        }
    }
    Ok(head)
}

/// Answers one connection, then closes it.
pub fn handle(site: &Site, mut stream: TcpStream) -> io::Result<()> {
    stream.set_read_timeout(Some(READ_TIMEOUT))?;
    stream.set_write_timeout(Some(READ_TIMEOUT))?;
    let head = read_head(&mut stream)?;
    stream.write_all(&respond(site, &head))?;
    stream.flush()
}

/// Accepts connections forever, each answered on its own thread. An error on one connection is
/// written to stderr and does not stop the server.
pub fn serve(site: Site, listener: TcpListener) -> ! {
    let site = Arc::new(site);
    loop {
        match listener.accept() {
            Ok((stream, peer)) => {
                let site = Arc::clone(&site);
                thread::spawn(move || {
                    if let Err(error) = handle(&site, stream) {
                        eprintln!("cyclops-bench: {peer}: {error}");
                    }
                });
            }
            Err(error) => eprintln!("cyclops-bench: accept: {error}"),
        }
    }
}
