// SOURCE: cyclops — 4_Firmware/camview-bench/src/http.rs
// AUTHOR: engineer
// DATE: 2026-10-17 (#151)
// STATUS: active — bench tool, throwaway

//! The page's server: one thread per connection, the request head read within bounds, the
//! connection closed after its answer (the measurement image's server's way, `bench/src/http.rs`).
//! No authentication: a bench tool on the local network.
//!
//! | Request | Answer |
//! |---|---|
//! | `GET /` | the page ([`PAGE`]) |
//! | `GET /status.json` | the last frame's sequence and age, the settings, the sharpness, the message |
//! | `GET /full.bmp`, `GET /centre.bmp` | the last frame's views (503 before the first) |
//! | `POST /settings?exposure_us=N&gain=G` | new settings, applied at once, until the service restarts |
//! | `POST /best/reset` | the best sharpness forgotten |
//! | `POST /time?unix_ms=N` | the browser's time: the Pi's clock kept, set, or the time kept beside it ([`crate::clock`]) |
//! | `POST /site?lat=L&lon=G` | the site, degrees, north and east positive: kept on the card |
//! | `POST /save?frame=ID` | the frame `ID` saved (the newest without `frame`): its file's name, or why not ([`crate::save`]) |
//! | `POST /continuous?on=1` (or `0`) | the continuous mode on (or off) |
//!
//! The status's resolution is the last one ([`crate::solving`]), of a frame that may be older than
//! the one shown: it names its frame and its age. Its alt-az is computed at the frame's UTC time,
//! from the site ([`crate::sky`]), or names what it lacks.

use std::fmt::Write as _;
use std::io::{self, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use crate::capture::Settings;
use crate::clock;
use crate::hub::Hub;
use crate::save;
use crate::sky::{self, Site};

/// The page.
pub const PAGE: &str = include_str!("page.html");
/// The longest request head read.
pub const MAX_REQUEST_HEAD: usize = 8 * 1024;
/// How long a client may take to send its request, or to take the answer.
pub const TIMEOUT: Duration = Duration::from_secs(10);

/// An answer: its status, its type, its body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answer {
    pub code: u16,
    pub content_type: &'static str,
    pub body: Arc<[u8]>,
}

fn text(code: u16, body: &str) -> Answer {
    Answer {
        code,
        content_type: "text/plain; charset=utf-8",
        body: Arc::from(body.as_bytes()),
    }
}

fn json(body: String) -> Answer {
    Answer {
        code: 200,
        content_type: "application/json",
        body: Arc::from(body.into_bytes()),
    }
}

/// `value` as a JSON string.
fn quoted(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('"');
    for c in value.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn number(value: Option<f64>) -> String {
    match value {
        Some(value) if value.is_finite() => format!("{value:.3}"),
        _ => "null".to_string(),
    }
}

fn precise(value: Option<f64>) -> String {
    match value {
        Some(value) if value.is_finite() => format!("{value:.5}"),
        _ => "null".to_string(),
    }
}

/// The status, as JSON: one flat object.
pub fn status(hub: &Hub, now: Instant) -> String {
    let free = hub.save.free().ok();
    let state = hub.lock();
    let latest = state.latest.as_ref();
    let mut out = String::from("{");
    let _ = write!(
        out,
        "\"frame\":{},\"frame_id\":{},\"age_s\":{},\"exposure_us\":{},\"gain\":{},\"frame_exposure_us\":{},\"frame_gain\":{},\"brenner\":{},\"brenner_best\":{},\"stretch_full\":{},\"stretch_centre\":{},\"running\":{},\"message\":{}",
        latest.map_or("null".to_string(), |l| l.sequence.to_string()),
        latest.map_or("null".to_string(), |l| l.id.to_string()),
        number(latest.map(|l| now.saturating_duration_since(l.at).as_secs_f64())),
        state.settings.exposure_us,
        state.settings.gain,
        latest.map_or("null".to_string(), |l| l.settings.exposure_us.to_string()),
        latest.map_or("null".to_string(), |l| l.settings.gain.to_string()),
        number(latest.map(|l| l.analysis.brenner)),
        number(state.best),
        latest.map_or("null".to_string(), |l| format!(
            "[{},{}]",
            l.analysis.full_stretch.0, l.analysis.full_stretch.1
        )),
        latest.map_or("null".to_string(), |l| format!(
            "[{},{}]",
            l.analysis.centre_stretch.0, l.analysis.centre_stretch.1
        )),
        state.running,
        quoted(&state.message),
    );

    // The resolution: the last one, its frame, its age.
    let solved = state.solve.last.as_deref();
    let solution = solved.and_then(|s| s.outcome.result.as_ref().ok());
    let _ = write!(
        out,
        ",\"solve_message\":{},\"solve_busy\":{},\"solve_count\":{},\"solve_frame\":{},\"solve_frame_id\":{},\"solve_age_s\":{},\"solve_ms\":{},\"solve_stars\":{},\"solve_result\":{},\"solve_reason\":{},\"ra_deg\":{},\"dec_deg\":{},\"roll_deg\":{},\"fov_deg\":{},\"matched\":{}",
        quoted(&state.solve.message),
        state.solve.busy,
        state.solve.count,
        solved.map_or("null".to_string(), |s| s.sequence.to_string()),
        solved.map_or("null".to_string(), |s| s.frame_id.to_string()),
        number(solved.map(|s| now.saturating_duration_since(s.frame_at).as_secs_f64())),
        number(solved.map(|s| s.total().as_secs_f64() * 1000.0)),
        solved.map_or("null".to_string(), |s| s
            .outcome
            .stars_extracted
            .to_string()),
        solved.map_or("null".to_string(), |s| quoted(
            s.outcome
                .result
                .as_ref()
                .map_or_else(|f| f.kind(), |_| "solved")
        )),
        solved
            .and_then(|s| s.outcome.result.as_ref().err())
            .map_or("null".to_string(), |f| quoted(&f.to_string())),
        precise(solution.map(|s| s.ra_deg)),
        precise(solution.map(|s| s.dec_deg)),
        number(solution.map(|s| s.roll_deg)),
        number(solution.map(|s| s.field_deg)),
        solution.map_or("null".to_string(), |s| s.matched_stars.to_string()),
    );

    // The time, the site, the alt-az.
    let utc_now = state.clock.now_ms();
    let altaz = match (solution, solved, state.site) {
        (Some(solution), Some(solved), Some(site)) => state
            .clock
            .at_ms(solved.frame_at)
            .map(|at| sky::alt_az(solution.ra_deg, solution.dec_deg, at, site)),
        _ => None,
    };
    let _ = write!(
        out,
        ",\"utc\":{},\"utc_from\":{},\"lat_deg\":{},\"lon_deg\":{},\"az_deg\":{},\"alt_deg\":{},\"alt_geometric_deg\":{},\"altaz_missing\":{}",
        utc_now.map_or("null".to_string(), |ms| quoted(&sky::utc_text(ms))),
        state
            .clock
            .source
            .map_or("null".to_string(), |s| quoted(s.name())),
        state
            .site
            .map_or("null".to_string(), |s| s.lat_deg.to_string()),
        state
            .site
            .map_or("null".to_string(), |s| s.lon_deg.to_string()),
        number(altaz.map(|a| a.az_deg)),
        number(altaz.map(|a| a.alt_deg)),
        number(altaz.map(|a| a.alt_geometric_deg)),
        save::altaz_missing(utc_now.is_some(), state.site).map_or("null".to_string(), quoted),
    );

    // The saving.
    let _ = write!(
        out,
        ",\"save_dir\":{},\"continuous\":{},\"saved\":{},\"continuous_saved\":{},\"missed\":{},\"last_saved\":{},\"save_message\":{},\"low_space\":{},\"free_mb\":{},\"floor_mb\":{}",
        quoted(&hub.save.dir.display().to_string()),
        state.save.continuous,
        state.save.saved,
        state.save.continuous_saved,
        state.save.missed,
        state
            .save
            .last
            .as_deref()
            .map_or("null".to_string(), quoted),
        quoted(&state.save.message),
        state.save.low,
        number(free.map(|f| f as f64 / 1e6)),
        number(Some(hub.save.floor_bytes as f64 / 1e6)),
    );
    out.push('}');
    out
}

/// The value of `key` in a query string.
fn query_value<'a>(query: &'a str, key: &str) -> Option<&'a str> {
    query
        .split('&')
        .find_map(|pair| pair.strip_prefix(key)?.strip_prefix('='))
}

fn settings(hub: &Hub, query: &str) -> Answer {
    let exposure = query_value(query, "exposure_us").and_then(|v| v.parse::<u32>().ok());
    let gain = query_value(query, "gain").and_then(|v| v.parse::<f64>().ok());
    let (Some(exposure), Some(gain)) = (exposure, gain) else {
        return text(400, "exposure_us and gain, as numbers\n");
    };
    match Settings::new(exposure, gain) {
        Ok(settings) => {
            hub.lock().pending = Some(settings);
            text(
                200,
                &format!(
                    "exposure {} µs, gain {}: applied now, until the service restarts\n",
                    settings.exposure_us, settings.gain
                ),
            )
        }
        Err(error) => text(400, &format!("{error}\n")),
    }
}

/// The browser's time.
fn time(hub: &Hub, query: &str) -> Answer {
    let Some(browser_ms) = query_value(query, "unix_ms").and_then(|v| v.parse::<i64>().ok()) else {
        return text(400, "unix_ms, the browser's time in ms since 1970\n");
    };
    let mut clock = hub.lock().clock;
    let message = clock.take_browser_time(
        browser_ms,
        clock::system_ms(),
        hub.set_clock,
        clock::set_system_clock,
    );
    hub.lock().clock = clock;
    eprintln!("time: {message}");
    text(200, &format!("{message}\n"))
}

/// The site, kept on the card.
fn site(hub: &Hub, query: &str) -> Answer {
    let lat = query_value(query, "lat").and_then(|v| v.parse::<f64>().ok());
    let lon = query_value(query, "lon").and_then(|v| v.parse::<f64>().ok());
    let (Some(lat), Some(lon)) = (lat, lon) else {
        return text(400, "lat and lon, degrees, as numbers\n");
    };
    let site = match Site::new(lat, lon) {
        Ok(site) => site,
        Err(error) => return text(400, &format!("{error}\n")),
    };
    hub.lock().site = Some(site);
    match save::write_site(&hub.site_file, site) {
        Ok(()) => text(
            200,
            &format!(
                "site {lat}° N, {lon}° E: kept in {}\n",
                hub.site_file.display()
            ),
        ),
        Err(error) => text(
            200,
            &format!(
                "site {lat}° N, {lon}° E: taken, but not kept ({}: {error}); lost at the next restart\n",
                hub.site_file.display()
            ),
        ),
    }
}

fn save_frame(hub: &Hub, query: &str) -> Answer {
    let id = match query_value(query, "frame") {
        None => None,
        Some(v) => match v.parse::<u64>() {
            Ok(id) => Some(id),
            Err(_) => return text(400, "frame, the frame_id of the status\n"),
        },
    };
    let frame = match save::frame_to_save(hub, id) {
        Ok(frame) => frame,
        Err(error) => {
            hub.lock().save.message = format!("NOT SAVED: {error}");
            return text(409, &format!("{error}\n"));
        }
    };
    match save::save(hub, &frame, "button") {
        Ok(name) => text(200, &format!("saved {name}\n")),
        Err(error) => text(507, &format!("NOT SAVED: {error}\n")),
    }
}

fn continuous(hub: &Hub, query: &str) -> Answer {
    let on = match query_value(query, "on") {
        Some("1") => true,
        Some("0") => false,
        _ => return text(400, "on=1 or on=0\n"),
    };
    match save::set_continuous(hub, on) {
        Ok(message) => text(200, &format!("{message}\n")),
        Err(message) => text(507, &format!("{message}\n")),
    }
}

/// The paths served.
const PATHS: [&str; 10] = [
    "/",
    "/status.json",
    "/full.bmp",
    "/centre.bmp",
    "/settings",
    "/best/reset",
    "/time",
    "/site",
    "/save",
    "/continuous",
];

/// The answer to `method` on `target`.
pub fn route(hub: &Hub, method: &str, target: &str) -> Answer {
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    match (method, path) {
        ("GET", "/") => Answer {
            code: 200,
            content_type: "text/html; charset=utf-8",
            body: Arc::from(PAGE.as_bytes()),
        },
        ("GET", "/status.json") => json(status(hub, Instant::now())),
        ("GET", "/full.bmp" | "/centre.bmp") => match hub.lock().latest.as_ref() {
            Some(latest) => Answer {
                code: 200,
                content_type: "image/bmp",
                body: Arc::from(if path == "/full.bmp" {
                    latest.analysis.full.as_slice()
                } else {
                    latest.analysis.centre.as_slice()
                }),
            },
            None => text(503, "no image yet\n"),
        },
        ("POST", "/settings") => settings(hub, query),
        ("POST", "/best/reset") => {
            hub.lock().best = None;
            text(200, "best forgotten\n")
        }
        ("POST", "/time") => time(hub, query),
        ("POST", "/site") => site(hub, query),
        ("POST", "/save") => save_frame(hub, query),
        ("POST", "/continuous") => continuous(hub, query),
        (_, path) if PATHS.contains(&path) => text(405, "method not allowed\n"),
        _ => text(404, "no such page: see /\n"),
    }
}

fn reason(code: u16) -> &'static str {
    match code {
        200 => "OK",
        400 => "Bad Request",
        404 => "Not Found",
        405 => "Method Not Allowed",
        409 => "Conflict",
        431 => "Request Header Fields Too Large",
        503 => "Service Unavailable",
        507 => "Insufficient Storage",
        _ => "Internal Server Error",
    }
}

/// The complete answer to a request head.
pub fn respond(hub: &Hub, head: &[u8]) -> (Vec<u8>, Arc<[u8]>) {
    let answer = if !head.ends_with(b"\r\n\r\n") {
        if head.len() >= MAX_REQUEST_HEAD {
            text(431, "")
        } else {
            text(400, "")
        }
    } else {
        let line_end = head
            .windows(2)
            .position(|pair| pair == b"\r\n")
            .unwrap_or(0);
        match std::str::from_utf8(&head[..line_end]) {
            Ok(line) => {
                let mut parts = line.split(' ');
                match (parts.next(), parts.next(), parts.next(), parts.next()) {
                    (Some(method), Some(target), Some(version), None)
                        if target.starts_with('/') && version.starts_with("HTTP/1.") =>
                    {
                        route(hub, method, target)
                    }
                    _ => text(400, ""),
                }
            }
            Err(_) => text(400, ""),
        }
    };
    let head = format!(
        "HTTP/1.1 {} {}\r\n\
         Content-Type: {}\r\n\
         Content-Length: {}\r\n\
         Cache-Control: no-store\r\n\
         Connection: close\r\n\
         \r\n",
        answer.code,
        reason(answer.code),
        answer.content_type,
        answer.body.len()
    );
    (head.into_bytes(), answer.body)
}

/// Reads a request head: until its empty line, [`MAX_REQUEST_HEAD`] bytes, or the end of the
/// stream.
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
        if let Some(end) = head.windows(4).position(|four| four == b"\r\n\r\n") {
            head.truncate(end + 4);
        }
    }
    Ok(head)
}

/// Answers one connection, then closes it.
pub fn handle(hub: &Hub, mut stream: TcpStream) -> io::Result<()> {
    stream.set_read_timeout(Some(TIMEOUT))?;
    stream.set_write_timeout(Some(TIMEOUT))?;
    let head = read_head(&mut stream)?;
    let (head, body) = respond(hub, &head);
    stream.write_all(&head)?;
    stream.write_all(&body)?;
    stream.flush()
}

/// Accepts connections forever, each on its own thread.
pub fn serve(hub: Arc<Hub>, listener: TcpListener) -> ! {
    loop {
        match listener.accept() {
            Ok((stream, _)) => {
                let hub = Arc::clone(&hub);
                thread::spawn(move || {
                    // A client gone mid-answer is not news for the journal.
                    let _ = handle(&hub, stream);
                });
            }
            Err(error) => {
                eprintln!("accept: {error}");
                thread::sleep(Duration::from_millis(100));
            }
        }
    }
}
