// SOURCE: cyclops — 4_Firmware/fake-mount/src/bin/cyclops-fake-mount-bridge.rs, the fake mount behind TCP
// AUTHOR: engineer
// DATE: 2026-10-16 (--gvn-reply, the other version a test needs: 2026-10-18, #205)
// STATUS: active

//! `cyclops-fake-mount-bridge`: the fake mount's ports as TCP sockets, for a client that is not a
//! Rust test — the liaison (`cyclops-liaison --tcp`) and the hand controller's suites
//! (`4_Firmware/shc_cyclops_teenastro/tests/`), which open a TCP connection where they would open a
//! serial port. One TCP connection is one cable plugged into the
//! port: the bytes it sends go on the board's line, the bytes the board writes come back on it.
//!
//! ```text
//! cyclops-fake-mount-bridge --shc 127.0.0.1:0 [--usb 127.0.0.1:0] [--speed 1]
//!                           [--setup FRAME]... [--settle SECONDS] [--gvn-reply VERSION]
//! ```
//!
//! `--gvn-reply VERSION`, a test option: the board's reply to `:GVN#` on the hand-controller port
//! becomes `VERSION#`. The fake mount compiles one firmware, one version (1.6.12); a client's test
//! of what it does with another (contract H1) needs another reply. Nothing else is touched.
//!
//! On its standard output it writes `shc <address>` (and `usb <address>`), the addresses it
//! listens on, then `ready`; it serves until it is killed.
//!
//! # Time
//!
//! The crate's clock is virtual: nothing moves unless someone moves it. The bridge moves it, by
//! one rule in two phases.
//!
//! - **Preparation, free-running.** Before any port accepts a connection, the bridge powers the
//!   board on, lets it boot, sends each `--setup` frame on the USB port as a user would configure
//!   the board (`:S!3#`, the site…), follows the reboots they cause, then lets `--settle` seconds
//!   pass. Nobody is plugged in yet: there is no one whose clock the board must keep, so the
//!   bridge runs it as fast as the host can, and a client finds a board already up.
//! - **Service, on the wall clock.** From `ready` on, virtual time follows the wall clock,
//!   multiplied by `--speed` (1 by default): `virtual = v0 + (wall − w0) × speed`. The client is a
//!   real program with real timeouts (30 ms for a reply on the hand-controller port); on any other
//!   clock its timeouts would mean nothing. Every millisecond of wall time the bridge puts on the
//!   line what the client sent, runs the board up to the instant the rule gives, and hands the
//!   client every byte that has reached its end of the line by then. A byte therefore reaches the
//!   client at most about a millisecond late, and a reply of `:GXAS#` trickles in at the line's
//!   rate, as from the board.
//! - **When the host stalls**, the next step catches up: virtual time never falls behind the rule,
//!   so the board's clock (its RTC, its sidereal time, its gotos) keeps the wall clock's. What
//!   the client sees is then a reply that came late, as from a board whose loop was held.
//!
//! `--speed` above 1 shortens what takes long on a mount (a goto) at the price of every delay the
//! client measures in wall time, which become that many times longer in the board's time.

use std::io::{self, ErrorKind, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use cyclops_fake_mount::{Board, Config, Direction, Link, Passing, Port};

/// Long enough for the board's setup (about 3.5 s) to end, as in the crate's tests.
const BOOT: Duration = Duration::from_secs(4);
/// How long a setup frame's reply is waited for, in virtual time.
const SETUP_QUIET: Duration = Duration::from_millis(100);
/// Long enough for a reboot the firmware commands (about 4.5 s) to end.
const REBOOT: Duration = Duration::from_secs(5);
/// The wall-clock step of the service phase.
const STEP: Duration = Duration::from_millis(1);

struct Options {
    shc: String,
    usb: Option<String>,
    speed: f64,
    setup: Vec<String>,
    settle: Duration,
    gvn_reply: Option<String>,
}

fn usage() -> String {
    "usage: cyclops-fake-mount-bridge --shc ADDR [--usb ADDR] [--speed X] [--setup FRAME]... [--settle SECONDS] [--gvn-reply VERSION]".to_string()
}

fn parse(args: &[String]) -> Result<Options, String> {
    let mut options = Options {
        shc: String::new(),
        usb: None,
        speed: 1.0,
        setup: Vec::new(),
        settle: Duration::ZERO,
        gvn_reply: None,
    };
    let mut i = 0;
    while i < args.len() {
        let value = args.get(i + 1).ok_or_else(usage)?;
        match args[i].as_str() {
            "--shc" => options.shc = value.clone(),
            "--usb" => options.usb = Some(value.clone()),
            "--speed" => {
                options.speed = value
                    .parse::<f64>()
                    .ok()
                    .filter(|s| s.is_finite() && *s > 0.0)
                    .ok_or_else(|| format!("--speed {value}: a positive number"))?;
            }
            "--setup" => options.setup.push(value.clone()),
            "--settle" => {
                let seconds = value
                    .parse::<f64>()
                    .ok()
                    .filter(|s| s.is_finite() && *s >= 0.0)
                    .ok_or_else(|| format!("--settle {value}: seconds, 0 or more"))?;
                options.settle = Duration::from_secs_f64(seconds);
            }
            "--gvn-reply" => {
                if value.is_empty() || value.bytes().any(|b| b == b'#' || !b.is_ascii_graphic()) {
                    return Err(format!("--gvn-reply {value}: printable, without '#'"));
                }
                options.gvn_reply = Some(value.clone());
            }
            _ => return Err(usage()),
        }
        i += 2;
    }
    if options.shc.is_empty() {
        return Err(usage());
    }
    Ok(options)
}

/// Powers the board on and configures it, free-running (module doc, « Time »).
fn prepare(board: &Board, options: &Options) -> io::Result<()> {
    board.advance(BOOT)?;
    let mut usb = board.link(Port::Usb);
    for frame in &options.setup {
        let reboots = board.reboots();
        let reply = usb.exchange(frame.as_bytes(), SETUP_QUIET)?;
        eprintln!(
            "bridge: setup {frame} -> {:?}",
            String::from_utf8_lossy(&reply)
        );
        if board.reboots() != reboots || !board.is_on() {
            board.advance(REBOOT)?;
            eprintln!("bridge: the board rebooted after {frame}");
        }
    }
    board.advance(options.settle)?;
    // What the board wrote on the hand-controller port meanwhile is nobody's: no cable yet.
    board.link(Port::Shc).read_now();
    Ok(())
}

/// `--gvn-reply`: the board's reply to `:GVN#` on the hand-controller port becomes `VERSION#`.
/// The frames towards the board are watched; after a `:GVN#`, the reply's bytes are held back up
/// to its `#`, which passes as `VERSION#`. Every other byte passes as it is.
fn rewrite_gvn(board: &Board, version: &str) {
    let asked = Arc::new(AtomicBool::new(false));
    let seen = Arc::clone(&asked);
    let mut frame: Vec<u8> = Vec::new();
    board.tamper(
        Port::Shc,
        Direction::ToBoard,
        Some(Box::new(move |p: &Passing| {
            if p.byte == b':' {
                frame.clear();
            }
            frame.push(p.byte);
            if p.byte == b'#' {
                seen.store(frame == b":GVN#", Ordering::SeqCst);
                frame.clear();
            }
            vec![p.byte]
        })),
    );
    let reply = format!("{version}#").into_bytes();
    board.tamper(
        Port::Shc,
        Direction::FromBoard,
        Some(Box::new(move |p: &Passing| {
            if !asked.load(Ordering::SeqCst) {
                vec![p.byte]
            } else if p.byte == b'#' {
                asked.store(false, Ordering::SeqCst);
                reply.clone()
            } else {
                Vec::new()
            }
        })),
    );
}

/// One port, one cable at a time.
struct Socket {
    port: Port,
    link: Link,
    listener: TcpListener,
    client: Option<TcpStream>,
}

impl Socket {
    fn new(board: &Board, port: Port, address: &str) -> io::Result<Socket> {
        let listener = TcpListener::bind(address)?;
        listener.set_nonblocking(true)?;
        Ok(Socket {
            port,
            link: board.link(port),
            listener,
            client: None,
        })
    }

    /// Takes a waiting connection if no cable is plugged; refuses the others.
    fn accept(&mut self) {
        loop {
            match self.listener.accept() {
                Ok((stream, peer)) => {
                    if self.client.is_some() {
                        eprintln!("bridge: {:?} busy, refused {peer}", self.port);
                        continue;
                    }
                    if stream.set_nonblocking(true).is_err() || stream.set_nodelay(true).is_err() {
                        continue;
                    }
                    eprintln!("bridge: {:?} plugged by {peer}", self.port);
                    // What reached the line's end while it was unplugged is lost, as on a cable.
                    self.link.read_now();
                    self.client = Some(stream);
                }
                Err(e) if e.kind() == ErrorKind::WouldBlock => return,
                Err(e) => {
                    eprintln!("bridge: accept on {:?}: {e}", self.port);
                    return;
                }
            }
        }
    }

    /// Puts on the line what the client sent.
    fn forward_to_board(&mut self) -> io::Result<()> {
        let Some(stream) = self.client.as_mut() else {
            return Ok(());
        };
        let mut buf = [0u8; 512];
        loop {
            match stream.read(&mut buf) {
                Ok(0) => {
                    eprintln!("bridge: {:?} unplugged", self.port);
                    self.client = None;
                    return Ok(());
                }
                Ok(n) => self.link.write_all(&buf[..n])?,
                Err(e) if e.kind() == ErrorKind::WouldBlock => return Ok(()),
                Err(e) if e.kind() == ErrorKind::Interrupted => {}
                Err(e) => {
                    eprintln!("bridge: {:?} read: {e}", self.port);
                    self.client = None;
                    return Ok(());
                }
            }
        }
    }

    /// Hands the client what reached its end of the line.
    fn forward_to_client(&mut self) {
        let bytes = self.link.read_now();
        if bytes.is_empty() {
            return;
        }
        let Some(stream) = self.client.as_mut() else {
            return;
        };
        let mut sent = 0;
        while sent < bytes.len() {
            match stream.write(&bytes[sent..]) {
                Ok(0) => break,
                Ok(n) => sent += n,
                Err(e) if e.kind() == ErrorKind::WouldBlock => {
                    std::thread::sleep(Duration::from_micros(100));
                }
                Err(e) if e.kind() == ErrorKind::Interrupted => {}
                Err(e) => {
                    eprintln!("bridge: {:?} write: {e}", self.port);
                    self.client = None;
                    return;
                }
            }
        }
    }
}

fn serve(board: &Board, sockets: &mut [Socket], speed: f64) -> io::Result<()> {
    let v0 = board.now();
    let w0 = Instant::now();
    loop {
        for socket in sockets.iter_mut() {
            socket.accept();
            socket.forward_to_board()?;
        }
        let target = v0 + w0.elapsed().mul_f64(speed);
        let now = board.now();
        if target > now {
            board.advance(target - now)?;
        }
        for socket in sockets.iter_mut() {
            socket.forward_to_client();
        }
        std::thread::sleep(STEP);
    }
}

fn run(options: &Options) -> io::Result<()> {
    let board = Board::start(Config::default())?;
    prepare(&board, options)?;
    if let Some(version) = &options.gvn_reply {
        rewrite_gvn(&board, version);
        eprintln!("bridge: :GVN# answers {version}#");
    }
    let mut sockets = vec![Socket::new(&board, Port::Shc, &options.shc)?];
    if let Some(usb) = &options.usb {
        sockets.push(Socket::new(&board, Port::Usb, usb)?);
    }
    let mut out = io::stdout().lock();
    for socket in &sockets {
        let name = match socket.port {
            Port::Shc => "shc",
            Port::Usb => "usb",
        };
        writeln!(out, "{name} {}", socket.listener.local_addr()?)?;
    }
    writeln!(out, "ready")?;
    out.flush()?;
    drop(out);
    serve(&board, &mut sockets, options.speed)
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let options = match parse(&args) {
        Ok(options) => options,
        Err(message) => {
            eprintln!("{message}");
            return ExitCode::from(2);
        }
    };
    match run(&options) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("bridge: {e}");
            ExitCode::FAILURE
        }
    }
}
