//! The runs kept on the card and what the card serves. As the other measurement images
//! ([`crate::run`]): one directory per run, `runs/<n>/`, `status` (`running pid=… boot=…`,
//! `complete`, `interrupted`, `failed: …`), `progress.txt`, then `report.txt` and `results.json`;
//! a complete run is kept, a boot plays nothing unless asked (`run --again`), nothing is deleted.
//!
//! **Port 80, the measurements**, plain text, `GET` and `HEAD`:
//!
//! | Path | Page |
//! |---|---|
//! | `/` | the last run: its progress while it runs, its report |
//! | `/results.json` | the last run's results, for a program |
//! | `/runs` | the runs kept on the card |
//! | `/runs/<n>` | run `n` |
//! | `/runs/<n>/<file>` | a file of run `n` (`report.txt`, `results.json`, `progress.txt`, `solve-*.txt`, `ostserver-*`) |
//!
//! **Port 8080, OST's web front**, the static files of `/var/www/ost`, and `/ostmedia/` its media:
//! nothing compressed, as nginx's default serves them, so that a stopwatch on a phone reads what
//! the Pi's network and CPU give.

use std::fmt::Write as _;
use std::fs::{self, File};
use std::io::{self, Write as _};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use crate::http::{READ_TIMEOUT, read_head};
use crate::run::{self, Status, write_atomic};
use crate::system::System;

/// Seconds after which a browser reloads the page of a run that runs.
pub const REFRESH_S: u32 = 30;

/// Where the program keeps and reads things.
#[derive(Debug, Clone)]
pub struct Places {
    pub state: PathBuf,
    pub build_info: PathBuf,
    pub ssh: PathBuf,
    pub system: System,
    pub www: PathBuf,
    pub media: PathBuf,
}

impl Places {
    pub fn card() -> Places {
        Places {
            state: "/var/lib/cyclops-ostlite".into(),
            build_info: "/etc/cyclops-ostlite/build.txt".into(),
            ssh: "/etc/cyclops-ostlite/ssh.txt".into(),
            system: System::new("/"),
            www: "/var/www/ost".into(),
            media: "/var/lib/cyclops-ostlite/current/ost/media".into(),
        }
    }
}

/// Whether a run said `running` is still running: written during this very boot, by a process
/// that is still a `cyclops-ostlite-bench run`.
pub fn live(system: &System, status: &Status) -> bool {
    let Status::Running { pid, boot } = status else {
        return false;
    };
    if system.boot_id().as_deref() != Some(boot.as_str()) {
        return false;
    }
    let Some(cmdline) = system.cmdline(*pid) else {
        return false;
    };
    cmdline
        .first()
        .is_some_and(|argv0| argv0.ends_with("cyclops-ostlite-bench"))
        && cmdline.get(1).map(String::as_str) == Some("run")
}

/// What [`start`] decided.
#[derive(Debug, PartialEq, Eq)]
pub enum Start {
    New(usize, PathBuf),
    Kept(usize),
}

/// Decides whether to run, and prepares the run's directory. `current` is a link to the run in
/// progress, where OST's media are (the front's `/ostmedia/`).
pub fn start(places: &Places, again: bool) -> io::Result<Start> {
    let runs = run::runs(&places.state);
    if let Some((n, dir)) = runs.last() {
        let status = run::status(dir);
        match status {
            Status::Running { pid, .. }
                if pid != std::process::id() && live(&places.system, &status) =>
            {
                return Err(io::Error::other(format!(
                    "run {n} is running (pid {pid}); wait for it, or stop it first"
                )));
            }
            Status::Running { .. } => write_atomic(dir, "status", "interrupted\n", true)?,
            Status::Complete if !again => return Ok(Start::Kept(*n)),
            _ => {}
        }
    }
    let n = runs.last().map_or(1, |(n, _)| n + 1);
    let dir = places.state.join("runs").join(n.to_string());
    fs::create_dir_all(&dir)?;
    let status = Status::Running {
        pid: std::process::id(),
        boot: places.system.boot_id().unwrap_or_else(|| "unknown".into()),
    };
    write_atomic(&dir, "status", &format!("{}\n", status.text()), true)?;
    let current = places.state.join("current");
    let _ = fs::remove_file(&current);
    let _ = std::os::unix::fs::symlink(&dir, &current);
    Ok(Start::New(n, dir))
}

/// A page.
#[derive(Debug, PartialEq, Eq)]
pub struct Page {
    pub code: u16,
    pub body: String,
    pub content_type: &'static str,
    pub refresh: bool,
}

const TEXT: &str = "text/plain; charset=utf-8";
const JSON: &str = "application/json";

fn banner(places: &Places) -> String {
    let ssh = fs::read_to_string(&places.ssh).unwrap_or_default();
    let host = fs::read_to_string("/etc/hostname").unwrap_or_default();
    let mut out = format!(
        "Cyclops, the OST-lite measurement image; OST's web front on port 8080: http://{}.local:8080/\n{ssh}",
        host.trim()
    );
    let build = fs::read_to_string(&places.build_info).unwrap_or_default();
    if !build.is_empty() {
        let _ = write!(out, "\n{build}");
    }
    out.push('\n');
    out
}

fn not_found(path: &str) -> Page {
    Page {
        code: 404,
        body: format!("{path}: no such page; see / and /runs\n"),
        content_type: TEXT,
        refresh: false,
    }
}

fn run_page(places: &Places, n: usize, dir: &Path) -> Page {
    let status = run::status(dir);
    let mut body = banner(places);
    let _ = writeln!(body, "run {n}: {}", status.text());
    let refresh = matches!(status, Status::Running { .. });
    let report = fs::read_to_string(dir.join("report.txt")).unwrap_or_default();
    if report.is_empty() {
        let progress = fs::read_to_string(dir.join("progress.txt")).unwrap_or_default();
        let _ = write!(body, "\n{progress}");
    } else {
        let _ = write!(body, "\n{report}");
    }
    Page {
        code: 200,
        body,
        content_type: TEXT,
        refresh,
    }
}

fn safe_file(name: &str) -> bool {
    !name.is_empty() && !name.contains('/') && !name.starts_with('.')
}

/// The page at `path`.
pub fn page(places: &Places, path: &str) -> Page {
    let path = path.split(['?', '#']).next().unwrap_or("/");
    let runs = run::runs(&places.state);
    if path == "/" {
        return match runs.last() {
            Some((n, dir)) => run_page(places, *n, dir),
            None => Page {
                code: 200,
                body: format!(
                    "{}no run on this card yet: the states start by themselves about a minute after boot.\n",
                    banner(places)
                ),
                content_type: TEXT,
                refresh: true,
            },
        };
    }
    if path == "/results.json" {
        return match runs.last() {
            Some((_, dir)) => file_page(&dir.join("results.json"), JSON),
            None => not_found(path),
        };
    }
    if path == "/runs" {
        let mut body = banner(places);
        if runs.is_empty() {
            body.push_str("no run on this card yet\n");
        }
        for (n, dir) in &runs {
            let _ = writeln!(body, "/runs/{n}: {}", run::status(dir).text());
        }
        return Page {
            code: 200,
            body,
            content_type: TEXT,
            refresh: false,
        };
    }
    let Some(rest) = path.strip_prefix("/runs/") else {
        return not_found(path);
    };
    let parts: Vec<&str> = rest.split('/').collect();
    let Some((n, dir)) = parts
        .first()
        .and_then(|p| p.parse::<usize>().ok())
        .and_then(|n| runs.iter().find(|(m, _)| *m == n).cloned())
    else {
        return not_found(path);
    };
    match parts.as_slice() {
        [_] => run_page(places, n, &dir),
        [_, file] if safe_file(file) => {
            let content_type = if file.ends_with(".json") { JSON } else { TEXT };
            file_page(&dir.join(file), content_type)
        }
        _ => not_found(path),
    }
}

fn file_page(path: &Path, content_type: &'static str) -> Page {
    match fs::read_to_string(path) {
        Ok(body) => Page {
            code: 200,
            body,
            content_type,
            refresh: false,
        },
        Err(e) => Page {
            code: 404,
            body: format!("{}: {e}\n", path.display()),
            content_type: TEXT,
            refresh: false,
        },
    }
}

fn head_line(code: u16, content_type: &str, length: u64, extra: &str) -> Vec<u8> {
    let reason = match code {
        200 => "OK",
        400 => "Bad Request",
        404 => "Not Found",
        405 => "Method Not Allowed",
        _ => "Internal Server Error",
    };
    format!(
        "HTTP/1.1 {code} {reason}\r\nContent-Type: {content_type}\r\nContent-Length: {length}\r\nCache-Control: no-store\r\n{extra}Connection: close\r\n\r\n"
    )
    .into_bytes()
}

/// The method and path of a request head, when it is a request of HTTP/1.x.
fn request(head: &[u8]) -> Option<(String, String)> {
    let line_end = head.windows(2).position(|p| p == b"\r\n")?;
    let line = std::str::from_utf8(&head[..line_end]).ok()?;
    let mut parts = line.split(' ');
    let (method, target, version) = (parts.next()?, parts.next()?, parts.next()?);
    (!target.is_empty() && version.starts_with("HTTP/1."))
        .then(|| (method.to_owned(), target.to_owned()))
}

/// The answer to a request head, on the measurements' port.
pub fn respond(places: &Places, head: &[u8]) -> Vec<u8> {
    let Some((method, target)) = request(head) else {
        let mut out = head_line(400, TEXT, 0, "");
        out.extend_from_slice(b"");
        return out;
    };
    match method.as_str() {
        "GET" | "HEAD" => {
            let p = page(places, &target);
            let extra = if p.refresh {
                format!("Refresh: {REFRESH_S}\r\n")
            } else {
                String::new()
            };
            let mut out = head_line(p.code, p.content_type, p.body.len() as u64, &extra);
            if method == "GET" {
                out.extend_from_slice(p.body.as_bytes());
            }
            out
        }
        _ => head_line(405, TEXT, 0, "Allow: GET, HEAD\r\n"),
    }
}

fn handle(places: &Places, mut stream: TcpStream) -> io::Result<()> {
    stream.set_read_timeout(Some(READ_TIMEOUT))?;
    stream.set_write_timeout(Some(Duration::from_secs(30)))?;
    let head = read_head(&mut stream)?;
    stream.write_all(&respond(places, &head))?;
    stream.flush()
}

fn accept_loop(listener: TcpListener, handler: impl Fn(TcpStream) + Send + Sync + 'static) -> ! {
    let handler = Arc::new(handler);
    loop {
        match listener.accept() {
            Ok((stream, _)) => {
                let h = Arc::clone(&handler);
                thread::spawn(move || h(stream));
            }
            Err(e) => {
                eprintln!("accept: {e}");
                thread::sleep(Duration::from_millis(200));
            }
        }
    }
}

/// Serves the measurements forever, each connection on its own thread.
pub fn serve_page(places: Places, listener: TcpListener) -> ! {
    let places = Arc::new(places);
    accept_loop(listener, move |stream| {
        if let Err(e) = handle(&places, stream) {
            eprintln!("http: {e}");
        }
    })
}

fn content_type(path: &Path) -> &'static str {
    match path.extension().and_then(|e| e.to_str()).unwrap_or("") {
        "html" => "text/html; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "json" => "application/json",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "svg" => "image/svg+xml",
        "ico" => "image/x-icon",
        "woff" => "font/woff",
        "woff2" => "font/woff2",
        "ttf" => "font/ttf",
        _ => "application/octet-stream",
    }
}

/// A path of the front's tree: `/`, `..` and leading dots refused.
pub fn front_file(root: &Path, media: &Path, target: &str) -> Option<PathBuf> {
    let path = target.split(['?', '#']).next()?;
    let (base, rest) = match path.strip_prefix("/ostmedia/") {
        Some(rest) => (media, rest),
        None => (root, path.trim_start_matches('/')),
    };
    let rest = if rest.is_empty() { "index.html" } else { rest };
    let mut out = base.to_path_buf();
    for segment in rest.split('/') {
        if segment.is_empty() || segment.starts_with('.') || segment.contains('\\') {
            return None;
        }
        out.push(percent_decoded(segment)?);
    }
    Some(out)
}

fn percent_decoded(segment: &str) -> Option<String> {
    let bytes = segment.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let hex = segment.get(i + 1..i + 3)?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    let text = String::from_utf8(out).ok()?;
    (!text.contains('/') && !text.starts_with('.')).then_some(text)
}

fn handle_front(places: &Places, mut stream: TcpStream) -> io::Result<()> {
    stream.set_read_timeout(Some(READ_TIMEOUT))?;
    stream.set_write_timeout(Some(Duration::from_secs(60)))?;
    let head = read_head(&mut stream)?;
    let Some((method, target)) = request(&head) else {
        return stream.write_all(&head_line(400, TEXT, 0, ""));
    };
    if method != "GET" && method != "HEAD" {
        return stream.write_all(&head_line(405, TEXT, 0, "Allow: GET, HEAD\r\n"));
    }
    let Some(path) = front_file(&places.www, &places.media, &target) else {
        return stream.write_all(&head_line(404, TEXT, 0, ""));
    };
    let path = if path.is_dir() {
        path.join("index.html")
    } else {
        path
    };
    let Ok(mut file) = File::open(&path) else {
        return stream.write_all(&head_line(404, TEXT, 0, ""));
    };
    let length = file.metadata()?.len();
    stream.write_all(&head_line(200, content_type(&path), length, ""))?;
    if method == "GET" {
        io::copy(&mut file, &mut stream)?;
    }
    stream.flush()
}

/// Serves OST's web front forever, each connection on its own thread.
pub fn serve_front(places: Places, listener: TcpListener) -> ! {
    let places = Arc::new(places);
    accept_loop(listener, move |stream| {
        if let Err(e) = handle_front(&places, stream) {
            eprintln!("front: {e}");
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "cyclops-ostlite-site-{name}-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn places(state: &Path) -> Places {
        Places {
            state: state.to_owned(),
            build_info: state.join("nothing"),
            ssh: state.join("nothing"),
            system: System::new("/"),
            www: state.join("www"),
            media: state.join("media"),
        }
    }

    #[test]
    fn a_run_is_started_once_then_kept_or_interrupted() {
        let dir = temp("start");
        let p = places(&dir);
        let first = start(&p, false).unwrap();
        let Start::New(1, run_dir) = &first else {
            panic!("{first:?}")
        };
        assert!(matches!(run::status(run_dir), Status::Running { .. }));
        // The same process asks again: its own run is not "live", it is marked interrupted.
        let again = start(&p, false).unwrap();
        assert_eq!(run::status(run_dir), Status::Interrupted);
        let Start::New(2, second) = again else {
            panic!("{again:?}")
        };
        write_atomic(&second, "status", "complete\n", true).unwrap();
        assert_eq!(start(&p, false).unwrap(), Start::Kept(2));
        assert!(matches!(start(&p, true).unwrap(), Start::New(3, _)));
    }

    #[test]
    fn the_page_serves_a_runs_report_and_its_json() {
        let dir = temp("page");
        let p = places(&dir);
        let run_dir = dir.join("runs/1");
        fs::create_dir_all(&run_dir).unwrap();
        fs::write(run_dir.join("status"), "complete\n").unwrap();
        fs::write(run_dir.join("report.txt"), "the report\n").unwrap();
        fs::write(run_dir.join("results.json"), "{\"ok\":true}").unwrap();
        let root = page(&p, "/");
        assert_eq!(root.code, 200);
        assert!(root.body.contains("the report"), "{}", root.body);
        assert!(root.body.contains("port 8080"), "{}", root.body);
        assert!(!root.refresh);
        let json = page(&p, "/results.json");
        assert_eq!((json.code, json.body.as_str()), (200, "{\"ok\":true}"));
        assert_eq!(json.content_type, JSON);
        assert_eq!(page(&p, "/runs/1/report.txt").body, "the report\n");
        assert_eq!(page(&p, "/runs/1/../etc").code, 404);
        assert_eq!(page(&p, "/runs/9").code, 404);
        assert!(page(&p, "/runs").body.contains("/runs/1: complete"));
    }

    #[test]
    fn the_front_serves_its_tree_and_nothing_else() {
        let dir = temp("front");
        let www = dir.join("www");
        fs::create_dir_all(www.join("js")).unwrap();
        let media = dir.join("media");
        assert_eq!(front_file(&www, &media, "/"), Some(www.join("index.html")));
        assert_eq!(
            front_file(&www, &media, "/js/a%20b.js?x=1"),
            Some(www.join("js").join("a b.js"))
        );
        assert_eq!(
            front_file(&www, &media, "/ostmedia/shot.jpg"),
            Some(media.join("shot.jpg"))
        );
        assert_eq!(front_file(&www, &media, "/../etc/passwd"), None);
        assert_eq!(front_file(&www, &media, "/js/%2e%2e/x"), None);
        assert_eq!(front_file(&www, &media, "/%2Fetc"), None);
        assert_eq!(
            content_type(Path::new("a.js")),
            "text/javascript; charset=utf-8"
        );
        assert_eq!(content_type(Path::new("a.bin")), "application/octet-stream");
    }

    #[test]
    fn a_request_head_is_answered_with_a_page_or_a_method_error() {
        let dir = temp("respond");
        let p = places(&dir);
        let ok = respond(&p, b"GET /runs HTTP/1.1\r\nHost: x\r\n\r\n");
        assert!(String::from_utf8_lossy(&ok).starts_with("HTTP/1.1 200 OK"));
        let head_only = respond(&p, b"HEAD / HTTP/1.1\r\n\r\n");
        let text = String::from_utf8_lossy(&head_only);
        assert!(text.ends_with("\r\n\r\n"), "no body: {text}");
        let bad = respond(&p, b"POST / HTTP/1.1\r\n\r\n");
        assert!(String::from_utf8_lossy(&bad).starts_with("HTTP/1.1 405"));
    }
}
