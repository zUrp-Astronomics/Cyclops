// SOURCE: cyclops — 4_Firmware/lx200/tests/common/mod.rs, helpers of the server's and the spy's tests
// AUTHOR: engineer
// DATE: 2026-10-17
// STATUS: active
//
// What the tests share: a server on 127.0.0.1, on its own thread and its own current_thread
// runtime, as the daemon will run it, with a fixed clock and a journal kept in memory; a client
// that writes frames and reads replies with real sockets and real timeouts; a mount whose
// position a test sets; the oracle of the positions, the angle between two (`Separation`).
#![allow(dead_code)]

use std::io::{self, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use cyclops_lx200::astro::{self, Equatorial};
use cyclops_lx200::journal::{self, Journal, Record};
use cyclops_lx200::mount::{GotoRefusal, Motion, Mount, MountType, Now, Site, SyncReport};
use cyclops_lx200::server::{self, Clock, Config, ScReply, Server};
use cyclops_lx200::sim::SimMount;

/// The site of the tests: Paris, 48.85° N, 2.35° E.
pub const SITE: Site = Site {
    latitude_deg: 48.85,
    longitude_east_deg: 2.35,
};

/// The clock of the tests: 2026-10-17T21:00:00Z, unless a test moves it.
pub fn evening() -> f64 {
    (astro::days_from_civil(2026, 10, 17) * 86_400) as f64 + 21.0 * 3600.0
}

/// M1, the Crab nebula, J2000, on the second and the arcsecond: 05:34:32, +22°00'52".
pub fn m1() -> Equatorial {
    Equatorial::new(
        (5.0 + 34.0 / 60.0 + 32.0 / 3600.0) * 15.0,
        22.0 + 0.0 / 60.0 + 52.0 / 3600.0,
    )
}

/// The oracle of the tests: the angle between two positions, in arcseconds. Test code, not the
/// server's (#284: the server never computed it); proved on exact geometry by
/// `sequences::separations_of_exact_geometry` — without that proof, the tests' `< 1e-6` and
/// `< 1.0` would pass an oracle that answers 0.
pub trait Separation {
    fn separation_arcsec(self, other: Equatorial) -> f64;
}

impl Separation for Equatorial {
    fn separation_arcsec(self, other: Equatorial) -> f64 {
        let vector = |e: Equatorial| {
            let (ra, dec) = (e.ra_deg.to_radians(), e.dec_deg.to_radians());
            [dec.cos() * ra.cos(), dec.cos() * ra.sin(), dec.sin()]
        };
        let (a, b) = (vector(self), vector(other));
        let cross = [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ];
        let sin = (cross[0] * cross[0] + cross[1] * cross[1] + cross[2] * cross[2]).sqrt();
        let cos = a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        sin.atan2(cos).to_degrees() * 3600.0
    }
}

/// A clock a test holds.
pub struct TestClock(Mutex<f64>);

impl TestClock {
    pub fn at(unix: f64) -> Arc<TestClock> {
        Arc::new(TestClock(Mutex::new(unix)))
    }
    pub fn set(&self, unix: f64) {
        *self.0.lock().unwrap() = unix;
    }
}

impl Clock for TestClock {
    fn unix_now(&self) -> f64 {
        *self.0.lock().unwrap()
    }
}

/// A journal kept in memory.
#[derive(Clone, Default)]
pub struct Capture(Arc<Mutex<Vec<u8>>>);

impl Write for Capture {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(buf);
        Ok(buf.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Capture {
    pub fn text(&self) -> String {
        String::from_utf8(self.0.lock().unwrap().clone()).expect("the journal is UTF-8")
    }
    pub fn records(&self) -> Vec<Record> {
        self.text()
            .lines()
            .map(|l| {
                journal::parse(l).unwrap_or_else(|| panic!("a line the reader cannot read: {l}"))
            })
            .collect()
    }
    /// The notes of connection `conn`.
    pub fn notes(&self, conn: u64) -> Vec<String> {
        self.records()
            .into_iter()
            .filter(|r| r.conn == conn && r.kind == "note")
            .map(|r| String::from_utf8(r.data).unwrap())
            .collect()
    }
    /// Waits until the journal's text satisfies `done`.
    pub fn wait_until(&self, done: impl Fn(&str) -> bool) -> String {
        let t0 = Instant::now();
        loop {
            let text = self.text();
            if done(&text) {
                return text;
            }
            assert!(
                t0.elapsed() < Duration::from_secs(5),
                "the journal never got there:\n{text}"
            );
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// Waits until the journal holds `needle` (the server writes a reply's `tx` line after the
    /// write the client reads).
    pub fn wait_for(&self, needle: &str) -> String {
        let t0 = Instant::now();
        loop {
            let text = self.text();
            if text.contains(needle) {
                return text;
            }
            assert!(
                t0.elapsed() < Duration::from_secs(5),
                "the journal never says '{needle}':\n{text}"
            );
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

/// A server running on its own thread.
pub struct Running {
    pub server: Arc<Server>,
    pub addrs: Vec<SocketAddr>,
    pub journal: Capture,
}

impl Running {
    pub fn client(&self, which: usize) -> Client {
        Client::connect(self.addrs[which])
    }
}

/// Starts a server on `ports` listeners of 127.0.0.1, with `mount` and `clock`.
pub fn start_with(
    mount: Box<dyn Mount>,
    clock: Arc<dyn Clock>,
    sc_reply: ScReply,
    ports: usize,
) -> Running {
    let capture = Capture::default();
    let server = Server::new(
        mount,
        clock,
        Journal::new(Box::new(capture.clone())),
        Config { sc_reply },
    );
    let mut listeners = Vec::new();
    let mut addrs = Vec::new();
    for _ in 0..ports {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        l.set_nonblocking(true).unwrap();
        addrs.push(l.local_addr().unwrap());
        listeners.push(l);
    }
    let s = Arc::clone(&server);
    std::thread::spawn(move || {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        rt.block_on(async move {
            let listeners = listeners
                .into_iter()
                .map(|l| tokio::net::TcpListener::from_std(l).unwrap())
                .collect();
            server::serve(s, listeners).await
        })
    });
    Running {
        server,
        addrs,
        journal: capture,
    }
}

/// A server on the simulated position, at M1, two ports (as 4030 and 9999), gotos in `slew`.
pub fn start_sim(slew: Duration, clock: Arc<dyn Clock>) -> Running {
    start_with(
        Box::new(SimMount::new(m1(), SITE, slew, -10.0)),
        clock,
        ScReply::One,
        2,
    )
}

/// A client of the server, with real sockets.
pub struct Client {
    pub stream: TcpStream,
}

impl Client {
    pub fn connect(addr: SocketAddr) -> Client {
        let stream = TcpStream::connect(addr).unwrap();
        stream.set_nodelay(true).unwrap();
        Client { stream }
    }

    pub fn send(&mut self, bytes: &[u8]) {
        self.stream.write_all(bytes).unwrap();
    }

    /// Reads up to `#` included, 2 s at most for each byte.
    pub fn until_hash(&mut self) -> Vec<u8> {
        self.stream
            .set_read_timeout(Some(Duration::from_secs(2)))
            .unwrap();
        let mut out = Vec::new();
        let mut b = [0u8; 1];
        loop {
            match self.stream.read(&mut b) {
                Ok(1) => {
                    out.push(b[0]);
                    if b[0] == b'#' {
                        return out;
                    }
                }
                Ok(_) => panic!("connection closed after {out:?}"),
                // A read interrupted by a signal is read again, as `read_exact` does: the
                // relevance probe's container interrupts them (run 3090).
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                Err(e) => panic!("no '#' after {:?}: {e}", String::from_utf8_lossy(&out)),
            }
        }
    }

    /// Reads exactly `n` bytes, 2 s at most for each.
    pub fn exactly(&mut self, n: usize) -> Vec<u8> {
        self.stream
            .set_read_timeout(Some(Duration::from_secs(2)))
            .unwrap();
        let mut out = vec![0u8; n];
        self.stream.read_exact(&mut out).unwrap();
        out
    }

    /// Whatever arrives within `d`: nothing, for a frame without reply.
    pub fn within(&mut self, d: Duration) -> Vec<u8> {
        self.stream.set_read_timeout(Some(d)).unwrap();
        let mut out = Vec::new();
        let mut buf = [0u8; 256];
        loop {
            match self.stream.read(&mut buf) {
                Ok(0) => return out,
                Ok(n) => out.extend_from_slice(&buf[..n]),
                Err(e)
                    if matches!(
                        e.kind(),
                        io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                    ) =>
                {
                    return out;
                }
                // Interrupted by a signal: read again (run 3090, the relevance probe).
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                Err(e) => panic!("{e}"),
            }
        }
    }

    /// Writes a frame and reads its reply up to `#`.
    pub fn ask(&mut self, frame: &[u8]) -> Vec<u8> {
        self.send(frame);
        self.until_hash()
    }

    /// Writes a frame and reads its one-byte reply.
    pub fn ask1(&mut self, frame: &[u8]) -> Vec<u8> {
        self.send(frame);
        self.exactly(1)
    }

    /// Writes a frame that has no reply, and checks that none comes in 150 ms.
    pub fn tell(&mut self, frame: &[u8]) {
        self.send(frame);
        let extra = self.within(Duration::from_millis(150));
        assert!(
            extra.is_empty(),
            "{:?} got a reply: {:?}",
            String::from_utf8_lossy(frame),
            String::from_utf8_lossy(&extra)
        );
    }
}

/// A mount whose position a test sets, which refuses a goto with `refusal` when it has one; of
/// type `mount_type` (alt-azimuth unless a test sets it).
pub struct StubMount {
    pub mount_type: MountType,
    pub position: Arc<Mutex<Option<Equatorial>>>,
    pub refusal: Option<GotoRefusal>,
    pub gotos: Arc<Mutex<Vec<Equatorial>>>,
}

impl StubMount {
    pub fn new(position: Option<Equatorial>) -> StubMount {
        StubMount {
            mount_type: MountType::AltAz,
            position: Arc::new(Mutex::new(position)),
            refusal: None,
            gotos: Arc::new(Mutex::new(Vec::new())),
        }
    }
}

impl Mount for StubMount {
    fn mount_type(&self) -> MountType {
        self.mount_type
    }
    fn position(&mut self, _now: Now) -> Option<Equatorial> {
        *self.position.lock().unwrap()
    }
    fn slewing(&mut self, _now: Now) -> bool {
        false
    }
    fn goto(&mut self, target: Equatorial, _now: Now) -> Result<(), GotoRefusal> {
        if let Some(r) = &self.refusal {
            return Err(r.clone());
        }
        self.gotos.lock().unwrap().push(target);
        *self.position.lock().unwrap() = Some(target);
        Ok(())
    }
    fn abort(&mut self, _now: Now) -> bool {
        false
    }
    fn sync(&mut self, _target: Equatorial, _now: Now) -> SyncReport {
        SyncReport::Impossible("no resolution yet (stub)".into())
    }
    fn motion(&mut self, _motion: Motion, _now: Now) {}
    fn site(&self) -> Site {
        SITE
    }
    fn describe(&self) -> String {
        "stub mount of the tests".into()
    }
}
