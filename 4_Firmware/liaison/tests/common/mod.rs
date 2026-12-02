// SOURCE: cyclops — 4_Firmware/liaison/tests/common/mod.rs, the bench of the liaison's tests
// AUTHOR: engineer
// DATE: 2026-10-17 (the relay's hand controller, 1c: 2026-10-17, #147; the read at a deadline, freeze_after: 2026-10-18, #159; rewrite_gxas lets one-character replies by, the rate offset's mark: 2026-10-18, #163; each bench under a watchdog in real time: 2026-10-18, #213; the writes timed, bytes injected on the line, a line that fails, a bench without the mark, the state as published, any reply rewritten: 2026-10-19, #252; the Pi's clock read, never set: 2026-10-21, #310)
// STATUS: active
//
// The liaison runs here against the fake mount (4_Firmware/fake-mount/): the TeenAstro board's own
// firmware, on a virtual clock. Its line is a `Link` of the board's hand-controller port, and its
// clock is the board's: the liaison's waits, its cadences and its ages run on virtual time, and a
// test of a minute of the board takes a fraction of a second. The test drives the liaison by
// running its loop for a while (`Bench::run`), and talks to its socket between two runs, as a
// client would. Every byte the liaison writes on the line is recorded, so that each test can hold
// it to the closed set of the contract.
//
// Every bench runs under a watchdog in **real time** ([`Watchdog`], B3 applied to the suite): the
// waits of the helpers below are bounded on the board's virtual clock, which a liaison that no
// longer advances it stops, and some loops of the liaison call nothing of the test at all. It
// bounds each stretch of a test without progress, not its length.
#![allow(dead_code)]

use std::collections::VecDeque;
use std::io::{self, Read, Write};
use std::os::unix::net::{UnixDatagram, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use cyclops_fake_mount::{Board, Config as BoardConfig, Direction, Link, Passing, Port};
use cyclops_liaison::frame::Frame;
use cyclops_liaison::lx200::ReplyForm;
use cyclops_liaison::{Config, Liaison, Paths, SystemClock, Wire};
use cyclops_messages::framing::{Line, LineDecoder};
use cyclops_messages::liaison::{LiaisonState, Session};
use cyclops_messages::{
    Event, Heartbeat, Hello, Message, Outcome, PROTOCOL, Request, Response, Subscribe, Version,
};
use serde_json::Value;

/// How long "another client" waits for silence after a frame.
pub const QUIET: Duration = Duration::from_millis(50);
/// Long enough for the board's setup (about 3.5 s) to end.
pub const BOOT: Duration = Duration::from_secs(4);

/// A board as a user would leave it for Cyclops: alt-az (`:S!3#`, which reboots it), at latitude
/// +45° and longitude 0°. Configured through the USB port, as the fake mount's own tests do.
pub fn altaz_board() -> Board {
    altaz(Board::start(BoardConfig::default()).expect("power on"))
}

/// `board`, just powered on, configured as [`altaz_board`] does.
pub fn altaz(board: Board) -> Board {
    board.advance(BOOT).unwrap();
    usb(&board, b":S!3#", b"1");
    board.advance(Duration::from_secs(5)).unwrap();
    usb(&board, b":St+45*00:00#", b"1");
    usb(&board, b":Sg+000*00:00#", b"1");
    board
}

/// Sends `frame` on the board's USB port, as another client, and checks its reply.
pub fn usb(board: &Board, frame: &[u8], reply: &[u8]) {
    let got = board.link(Port::Usb).exchange(frame, QUIET).unwrap();
    assert_eq!(
        got,
        reply,
        "{} answered {:?}",
        String::from_utf8_lossy(frame),
        String::from_utf8_lossy(&got)
    );
}

/// Sends `frame` on the USB port and returns its reply, whatever it is.
pub fn usb_any(board: &Board, frame: &[u8]) -> Vec<u8> {
    board.link(Port::Usb).exchange(frame, QUIET).unwrap()
}

// --- the line --------------------------------------------------------------------------------

/// A frame whose write freezes the next read, and for how long.
type FreezeAfter = Arc<Mutex<Option<(Vec<u8>, Duration)>>>;

/// Something a test does from inside the liaison's loop, at the first read of the line made
/// between two delays after the liaison's last write: while the line is quiet, the loop waiting.
type OnQuiet = Arc<Mutex<Option<(Duration, Duration, Box<dyn FnOnce() + Send>)>>>;

/// The liaison's writes, each with its instant on the board's clock.
type Writes = Arc<Mutex<Vec<(Duration, Vec<u8>)>>>;

/// Bytes that come on the line at an instant of the board's clock, besides the board's.
type Injected = Arc<Mutex<VecDeque<(Duration, Vec<u8>)>>>;

/// A frame whose write schedules bytes on the line, each piece at its delay after the write.
type InjectAfter = Arc<Mutex<Option<(Vec<u8>, Vec<(Duration, Vec<u8>)>)>>>;

/// The liaison's line: the board's hand-controller port, on the board's clock, every byte the
/// liaison writes recorded, with the instant of its write.
pub struct BoardWire {
    link: Link,
    written: Arc<Mutex<Vec<u8>>>,
    /// Each write, and when.
    writes: Writes,
    /// When set, the next read blocks this long and returns nothing: a frozen loop.
    freeze: Arc<Mutex<Option<Duration>>>,
    /// When set, the write of these bytes sets `freeze`: the read of their reply is the one held.
    freeze_after: FreezeAfter,
    /// Bytes that come on the line as if the board had sent them, in the order of their instants:
    /// a reply in pieces, a line that never falls silent.
    injected: Injected,
    inject_after: InjectAfter,
    /// When set, every read fails with this error — the device gone (S56) — until the liaison
    /// opens the line again (`reopen`), which clears it.
    fail_reads: Arc<Mutex<Option<String>>>,
    reopens: Arc<AtomicU64>,
    on_quiet: OnQuiet,
}

impl Wire for BoardWire {
    fn now(&self) -> Duration {
        self.link.now()
    }

    fn write(&mut self, bytes: &[u8]) -> io::Result<()> {
        let now = self.link.now();
        self.written.lock().unwrap().extend_from_slice(bytes);
        self.writes.lock().unwrap().push((now, bytes.to_vec()));
        let mut after = self.freeze_after.lock().unwrap();
        if after.as_ref().is_some_and(|(frame, _)| frame == bytes) {
            let (_, d) = after.take().unwrap();
            *self.freeze.lock().unwrap() = Some(d);
        }
        let mut inject = self.inject_after.lock().unwrap();
        if inject.as_ref().is_some_and(|(frame, _)| frame == bytes) {
            let (_, pieces) = inject.take().unwrap();
            let mut queue = self.injected.lock().unwrap();
            for (d, piece) in pieces {
                queue.push_back((now + d, piece));
            }
            queue.make_contiguous().sort_by_key(|(at, _)| *at);
        }
        self.link.write_all(bytes)
    }

    fn read(&mut self, until: Duration) -> io::Result<Vec<u8>> {
        let last_write = self.writes.lock().unwrap().last().map(|(at, _)| *at);
        let mut hook = self.on_quiet.lock().unwrap();
        if let (Some((from, to, _)), Some(at)) = (hook.as_ref(), last_write)
            && self.link.now() >= at + *from
            && self.link.now() < at + *to
        {
            let (_, _, action) = hook.take().unwrap();
            drop(hook);
            action();
        } else {
            drop(hook);
        }
        if let Some(why) = self.fail_reads.lock().unwrap().clone() {
            return Err(io::Error::other(why));
        }
        if let Some(freeze) = self.freeze.lock().unwrap().take() {
            self.link.sleep(freeze)?;
            return Ok(Vec::new());
        }
        let now = self.link.now();
        let next = self.injected.lock().unwrap().front().map(|(at, _)| *at);
        if let Some(at) = next
            && at <= until.max(now)
        {
            // The board's bytes before the injected ones, as they come; then those, at their
            // instant, with what the board sent meanwhile.
            if at > now {
                self.link.set_read_timeout(at - now);
                let mut buf = [0u8; 256];
                match self.link.read(&mut buf) {
                    Ok(n) if n > 0 => return Ok(buf[..n].to_vec()),
                    Ok(_) => {}
                    Err(e) if e.kind() == io::ErrorKind::TimedOut => {}
                    Err(e) => return Err(e),
                }
            }
            let (_, mut bytes) = self.injected.lock().unwrap().pop_front().unwrap();
            bytes.extend(self.link.read_now());
            return Ok(bytes);
        }
        if until <= now {
            // A deadline already past: what is there, without waiting (as FdWire's poll at 0).
            return Ok(self.link.read_now());
        }
        self.link.set_read_timeout(until - now);
        let mut buf = [0u8; 256];
        match self.link.read(&mut buf) {
            Ok(n) => Ok(buf[..n].to_vec()),
            Err(e) if e.kind() == io::ErrorKind::TimedOut => Ok(Vec::new()),
            Err(e) => Err(e),
        }
    }

    fn sleep_until(&mut self, until: Duration) {
        let now = self.link.now();
        let _ = self.link.sleep(until.saturating_sub(now));
    }

    fn reopen(&mut self) -> io::Result<()> {
        self.reopens.fetch_add(1, Ordering::SeqCst);
        *self.fail_reads.lock().unwrap() = None;
        Ok(())
    }

    fn describe(&self) -> String {
        "fake mount".into()
    }
}

// --- the system's clock ----------------------------------------------------------------------

/// The Pi's real-time clock, on the board's virtual clock: `utc = start + offset + now`. The
/// liaison only reads it (#310): the test moves it, as chrony would.
#[derive(Clone)]
pub struct PiClock {
    board: Board,
    /// Its UTC at virtual time 0, seconds.
    start: f64,
    offset: Arc<Mutex<f64>>,
}

impl PiClock {
    /// A Pi clock `off` seconds away from the fake mount's default clock (2026-10-14T21:00:00Z at
    /// virtual time 0).
    pub fn new(board: &Board, off: f64) -> PiClock {
        PiClock {
            board: board.clone(),
            start: 1_792_011_600.0 + off,
            offset: Arc::new(Mutex::new(0.0)),
        }
    }

    /// Moves it by `secs`, as chrony would.
    pub fn shift(&self, secs: f64) {
        *self.offset.lock().unwrap() += secs;
    }

    /// Its UTC now.
    pub fn now(&self) -> f64 {
        SystemClock::utc(self)
    }
}

impl SystemClock for PiClock {
    fn utc(&self) -> f64 {
        self.start + *self.offset.lock().unwrap() + self.board.now().as_secs_f64()
    }
}

// --- the watchdog ----------------------------------------------------------------------------

/// How long a bench may go without progress, in real time. A test makes progress each time a
/// [`Bench::run`] gives the hand back with the board's clock moved on; between two, the longest
/// stretch of the suite is one `run` of 30 s of the board (about 0.4 s alone on the pod's machine).
/// Ten seconds leave room for the load of the mutation tool's four copies of the suite (a whole
/// test, not a stretch, went past ten seconds there: `a_slow_subscriber_never_blocks_the_liaison`,
/// two minutes of the board, 1.5 s alone), and stay under the delay the tool gives a mutant's whole
/// test command (22 s on the runner, run 2163), the test binaries played before this one included.
pub const REAL_TIME_BOUND: Duration = Duration::from_secs(10);

/// A test's bound in **real time**, B3 applied to the suite: a hang becomes a named failure, never a
/// time limit that kills the suite unnamed (`4_Firmware/mutants/CARTE.md`, « How to read a row »: a
/// timeout is not a detection [arbitrage de l'architecte, 2026-10-18]).
///
/// **What it bounds is a stretch without progress, not the test's length**: a test is slow under
/// load and still right, a hang makes no progress at all. Progress is a `run` of the liaison that
/// comes back with the board's clock moved on ([`Watchdog::progress`]): a loop of the liaison that
/// no longer gives the hand back, an accept loop of the socket or the relay, a wait of the test that
/// never ends, a helper that turns on a virtual clock the liaison no longer moves — none makes any.
///
/// The test's thread is the one that hangs, and some of those loops call nothing of the test: the
/// bound acts from another thread, and the only way it has to end the test is to end its binary.
/// Past [`REAL_TIME_BOUND`] without progress it writes the test's name and the bound on the
/// standard error (unbuffered, and not captured by the harness), and exits with the status of a
/// failed test, 101. Dropped, it ends quietly. A bench holds one from its first line to its drop.
pub struct Watchdog {
    _stop: mpsc::Sender<()>,
    start: std::time::Instant,
    /// Milliseconds from `start` to the last progress.
    last: Arc<AtomicU64>,
}

impl Watchdog {
    pub fn start() -> Watchdog {
        let test = std::thread::current()
            .name()
            .unwrap_or("a test of the liaison")
            .to_string();
        let (stop, stopped) = mpsc::channel::<()>();
        let start = std::time::Instant::now();
        let last = Arc::new(AtomicU64::new(0));
        let seen = Arc::clone(&last);
        std::thread::spawn(move || {
            while let Err(RecvTimeoutError::Timeout) =
                stopped.recv_timeout(Duration::from_millis(100))
            {
                let since = start
                    .elapsed()
                    .saturating_sub(Duration::from_millis(seen.load(Ordering::SeqCst)));
                if since > REAL_TIME_BOUND {
                    let _ = writeln!(
                        io::stderr(),
                        "\n{test}: no progress for {REAL_TIME_BOUND:?} of real time (B3): the \
                         liaison or the test hangs; the test binary stops here, failed\n"
                    );
                    std::process::exit(101);
                }
            }
        });
        Watchdog {
            _stop: stop,
            start,
            last,
        }
    }

    /// The test made progress: its bound starts again.
    pub fn progress(&self) {
        let ms = u64::try_from(self.start.elapsed().as_millis()).unwrap_or(u64::MAX);
        self.last.store(ms, Ordering::SeqCst);
    }
}

// --- the bench -------------------------------------------------------------------------------

/// A temporary directory of the test.
pub fn temp_dir(name: &str) -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let dir = std::env::temp_dir().join(format!(
        "cyclops-liaison-{name}-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// The liaison, on a board, with its socket in a temporary directory.
pub struct Bench {
    pub board: Board,
    pub liaison: Liaison<BoardWire, PiClock>,
    pub clock: PiClock,
    pub dir: PathBuf,
    pub paths: Paths,
    /// The directory was made for this bench, and goes with it.
    owns_dir: bool,
    written: Arc<Mutex<Vec<u8>>>,
    writes: Writes,
    freeze: Arc<Mutex<Option<Duration>>>,
    freeze_after: FreezeAfter,
    injected: Injected,
    inject_after: InjectAfter,
    fail_reads: Arc<Mutex<Option<String>>>,
    reopens: Arc<AtomicU64>,
    on_quiet: OnQuiet,
    /// Last, so that it is dropped last.
    watchdog: Watchdog,
}

/// How a bench is built.
pub struct Setup {
    pub config: Config,
    /// The Pi clock's distance to the board's at virtual time 0, seconds.
    pub pi_off: f64,
    pub clock: Option<PiClock>,
    pub dir: Option<PathBuf>,
    pub supervisor: bool,
    /// The rate offset's mark « en vol » (CT § 6.4): false, none (`--no-rate-offset-mark`).
    pub rate_offset_mark: bool,
}

impl Default for Setup {
    fn default() -> Self {
        Setup {
            config: Config::default(),
            pi_off: -86_400.0,
            clock: None,
            dir: None,
            supervisor: false,
            rate_offset_mark: true,
        }
    }
}

impl Bench {
    /// The liaison on `board`, not running yet.
    pub fn new(board: &Board) -> Bench {
        Bench::with(board, Setup::default())
    }

    pub fn with(board: &Board, setup: Setup) -> Bench {
        let watchdog = Watchdog::start();
        let owns_dir = setup.dir.is_none();
        let dir = setup.dir.unwrap_or_else(|| temp_dir("bench"));
        let paths = Paths {
            socket: dir.join("liaison.sock"),
            supervisor: setup.supervisor.then(|| dir.join("supervisor.sock")),
            time_origin: Some(dir.join("run").join("liaison-time-origin.json")),
            relay: Some("127.0.0.1:0".into()),
            rate_offset_mark: setup
                .rate_offset_mark
                .then(|| dir.join("run").join("liaison-rate-offset.json")),
        };
        let written = Arc::new(Mutex::new(Vec::new()));
        let writes = Arc::new(Mutex::new(Vec::new()));
        let freeze = Arc::new(Mutex::new(None));
        let freeze_after = Arc::new(Mutex::new(None));
        let injected = Arc::new(Mutex::new(VecDeque::new()));
        let inject_after = Arc::new(Mutex::new(None));
        let fail_reads = Arc::new(Mutex::new(None));
        let reopens = Arc::new(AtomicU64::new(0));
        let on_quiet: OnQuiet = Arc::new(Mutex::new(None));
        let wire = BoardWire {
            link: board.link(Port::Shc),
            written: Arc::clone(&written),
            writes: Arc::clone(&writes),
            freeze: Arc::clone(&freeze),
            freeze_after: Arc::clone(&freeze_after),
            injected: Arc::clone(&injected),
            inject_after: Arc::clone(&inject_after),
            fail_reads: Arc::clone(&fail_reads),
            reopens: Arc::clone(&reopens),
            on_quiet: Arc::clone(&on_quiet),
        };
        let clock = setup
            .clock
            .unwrap_or_else(|| PiClock::new(board, setup.pi_off));
        let liaison = Liaison::new(setup.config, wire, clock.clone(), &paths).unwrap();
        Bench {
            board: board.clone(),
            liaison,
            clock,
            dir,
            paths,
            owns_dir,
            written,
            writes,
            freeze,
            freeze_after,
            injected,
            inject_after,
            fail_reads,
            reopens,
            on_quiet,
            watchdog,
        }
    }

    /// Runs the liaison's loop for `d` of the board's time: progress for the watchdog, if the
    /// board's clock moved on.
    pub fn run(&mut self, d: Duration) {
        let before = self.board.now();
        self.liaison.run_for(d);
        if self.board.now() > before {
            self.watchdog.progress();
        }
    }

    /// Runs until the session is open, at most `limit`.
    pub fn run_until_identified(&mut self, limit: Duration) {
        let end = self.board.now() + limit;
        while !matches!(self.state().session, Session::Identified { .. }) {
            assert!(
                self.board.now() < end,
                "no session after {limit:?}: {:?}",
                self.state().session
            );
            self.run(Duration::from_millis(100));
        }
    }

    pub fn state(&self) -> LiaisonState {
        self.liaison.state()
    }

    /// The next read of the line blocks `d`: the loop freezes.
    pub fn freeze(&self, d: Duration) {
        *self.freeze.lock().unwrap() = Some(d);
    }

    /// The next write of `frame` is followed by a read that blocks `d` and returns nothing: the
    /// liaison does not look at the line while its reply comes, and comes back after `d`.
    pub fn freeze_after(&self, frame: &[u8], d: Duration) {
        *self.freeze_after.lock().unwrap() = Some((frame.to_vec(), d));
    }

    /// Bytes on the line at `at` of the board's clock, as if the board had sent them.
    pub fn inject(&self, at: Duration, bytes: &[u8]) {
        let mut queue = self.injected.lock().unwrap();
        queue.push_back((at, bytes.to_vec()));
        queue.make_contiguous().sort_by_key(|(at, _)| *at);
    }

    /// `byte` on the line every `period`, from `from` for `length` of the board's clock: a line
    /// that never falls silent (S13).
    pub fn noise(&self, from: Duration, length: Duration, period: Duration, byte: u8) {
        let mut at = from;
        while at < from + length {
            self.inject(at, &[byte]);
            at += period;
        }
    }

    /// The next write of `frame` schedules `pieces` on the line, each at its delay after it.
    pub fn inject_after(&self, frame: &[u8], pieces: &[(Duration, &[u8])]) {
        *self.inject_after.lock().unwrap() = Some((
            frame.to_vec(),
            pieces.iter().map(|(d, b)| (*d, b.to_vec())).collect(),
        ));
    }

    /// From now on every read of the line fails with `why` — the device gone (S56) — until the
    /// liaison opens it again.
    pub fn fail_reads(&self, why: &str) {
        *self.fail_reads.lock().unwrap() = Some(why.to_string());
    }

    /// `action` runs inside the liaison's loop at its first read of the line made between `from`
    /// and `to` after its last write: the loop is waiting — between two exchanges, or in the
    /// opening's wait for the residue — and what `action` writes to its socket arrives in the
    /// middle of that wait. A window, not a threshold: the first read of an exchange that comes
    /// long after the last one is not a wait.
    pub fn on_quiet_read(
        &self,
        from: Duration,
        to: Duration,
        action: impl FnOnce() + Send + 'static,
    ) {
        *self.on_quiet.lock().unwrap() = Some((from, to, Box::new(action)));
    }

    /// How many times the liaison opened the line again.
    pub fn reopens(&self) -> u64 {
        self.reopens.load(Ordering::SeqCst)
    }

    /// Each write of the liaison since `mark` (an index of [`Bench::write_mark`]), and its instant.
    pub fn writes_since(&self, mark: usize) -> Vec<(Duration, String)> {
        self.writes.lock().unwrap()[mark..]
            .iter()
            .map(|(at, b)| (*at, String::from_utf8_lossy(b).into_owned()))
            .collect()
    }

    /// How many writes the liaison has made so far: a mark for [`Bench::writes_since`].
    pub fn write_mark(&self) -> usize {
        self.writes.lock().unwrap().len()
    }

    /// The state as a client of the socket reads it now (`7_Docs/contrat-socket-liaison.md`
    /// § 3.1): `client` subscribes again, which has the liaison publish at its next turn; that
    /// state. What the contract promises is what the socket carries, not
    /// [`Liaison::state`].
    pub fn published(&mut self, client: &mut Client) -> LiaisonState {
        client.subscribe(true, true, None);
        let real = std::time::Instant::now();
        let seq = client.states().last().map_or(0, |(seq, _)| *seq);
        loop {
            self.run(Duration::from_millis(1));
            // The first state after the subscription: the one published in the turn that read it
            // (a turn may go on, an opening of two seconds, publishing more after it).
            if let Some((_, state)) = client.states().into_iter().find(|(s, _)| *s > seq) {
                return state;
            }
            assert!(
                real.elapsed() < Duration::from_secs(5),
                "no state published within 5 s of real time"
            );
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    /// Everything the liaison wrote on the line, cut into frames: `:…#`, or the lone `#`.
    pub fn frames(&self) -> Vec<String> {
        frames(&self.written.lock().unwrap())
    }

    /// How many bytes the liaison has written so far: a mark for [`Bench::frames_since`].
    pub fn mark(&self) -> usize {
        self.written.lock().unwrap().len()
    }

    /// The frames written since `mark`.
    pub fn frames_since(&self, mark: usize) -> Vec<String> {
        frames(&self.written.lock().unwrap()[mark..])
    }

    /// Every frame the liaison wrote is a reading of the closed set (CT § 3), or the lone `#`
    /// of the opening (D5).
    pub fn assert_only_readings(&self) {
        let allowed: Vec<&str> = Frame::ALL.iter().map(|f| f.text()).collect();
        for frame in self.frames() {
            assert!(
                frame == "#" || allowed.contains(&frame.as_str()),
                "the liaison wrote {frame:?}, which is not a reading of the closed set"
            );
        }
    }

    pub fn client(&self) -> Client {
        Client::connect(&self.paths.socket)
    }

    /// A hand controller connected to the relay, the connection seen by the liaison.
    pub fn handset(&mut self) -> Handset {
        let h = Handset::connect(self.liaison.relay_address().expect("a relay"));
        self.run_until_real("the hand controller's connection seen", |s| {
            s.handset.connected
        });
        h
    }

    /// The hand controller hangs up; returns once the liaison has seen its connection closed.
    pub fn hang_up(&mut self, h: Handset) {
        drop(h);
        self.run_until_real("the hand controller's connection closed", |s| {
            !s.handset.connected
        });
    }

    /// Runs the liaison by small steps until `pred` holds on its state, giving the kernel real
    /// time between them: the liaison runs on the board's virtual clock, and a loaded host may
    /// deliver a socket's bytes, or its close, after much virtual time has passed. Five seconds
    /// of real time at most.
    pub fn run_until_real(&mut self, what: &str, pred: impl Fn(&LiaisonState) -> bool) {
        let real = std::time::Instant::now();
        while !pred(&self.state()) {
            assert!(
                real.elapsed() < Duration::from_secs(5),
                "{what}: not within 5 s of real time"
            );
            self.run(Duration::from_millis(5));
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    /// Sends `frame` as the hand controller would, runs the liaison until its reply came (a
    /// reply of its form: one character, or up to `#`), at most `limit`; returns the reply.
    pub fn ask(&mut self, h: &mut Handset, frame: &[u8], limit: Duration) -> Vec<u8> {
        h.send(frame);
        let form = cyclops_liaison::lx200::reply_form(frame);
        let end = self.board.now() + limit;
        // A reply not come within `limit` of virtual time is not one only when real time has
        // passed too: a loaded host may deliver the socket's bytes late.
        let real = std::time::Instant::now();
        loop {
            self.run(Duration::from_millis(5));
            h.drain();
            let done = match form {
                ReplyForm::Short | ReplyForm::ShortBool => !h.received.is_empty(),
                ReplyForm::Long => h.received.contains(&b'#'),
                _ => false,
            };
            if done || (self.board.now() >= end && real.elapsed() >= Duration::from_millis(200)) {
                return std::mem::take(&mut h.received);
            }
            if self.board.now() >= end {
                std::thread::sleep(Duration::from_millis(1));
            }
        }
    }

    /// Runs the liaison until the predicate holds on its state, at most `limit`.
    pub fn run_until(&mut self, limit: Duration, what: &str, pred: impl Fn(&LiaisonState) -> bool) {
        let end = self.board.now() + limit;
        while !pred(&self.state()) {
            assert!(self.board.now() < end, "{what}: not within {limit:?}");
            self.run(Duration::from_millis(10));
        }
    }

    /// The frames the liaison wrote that are not readings of the closed set nor the lone `#`.
    pub fn frames_not_readings(&self) -> Vec<String> {
        let allowed: Vec<&str> = Frame::ALL.iter().map(|f| f.text()).collect();
        self.frames()
            .into_iter()
            .filter(|f| f != "#" && !allowed.contains(&f.as_str()))
            .collect()
    }

    /// A client that said hello and subscribed to the states and the events.
    pub fn subscriber(&mut self) -> Client {
        let mut c = self.client();
        c.hello();
        c.subscribe(true, true, None);
        self.run(Duration::from_millis(20));
        c.drain();
        c
    }

    /// The supervisor's socket, bound: the heartbeats the liaison sends reach it.
    pub fn supervisor(&self) -> UnixDatagram {
        let path = self.paths.supervisor.as_ref().expect("a supervisor path");
        let _ = std::fs::remove_file(path);
        let s = UnixDatagram::bind(path).unwrap();
        s.set_nonblocking(true).unwrap();
        s
    }
}

impl Drop for Bench {
    fn drop(&mut self) {
        if self.owns_dir {
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }
}

/// Bytes written on the line, cut into frames.
pub fn frames(bytes: &[u8]) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = Vec::new();
    for &b in bytes {
        current.push(b);
        if b == b'#' {
            out.push(String::from_utf8_lossy(&current).into_owned());
            current.clear();
        }
    }
    if !current.is_empty() {
        out.push(String::from_utf8_lossy(&current).into_owned());
    }
    out
}

/// The heartbeats a supervisor socket received.
pub fn heartbeats(supervisor: &UnixDatagram) -> Vec<Heartbeat> {
    let mut out = Vec::new();
    let mut buf = [0u8; 1024];
    while let Ok(n) = supervisor.recv(&mut buf) {
        match Message::parse(&buf[..n - 1]) {
            Ok(Message::Heartbeat(h)) => out.push(h),
            other => panic!("not a heartbeat: {other:?}"),
        }
    }
    out
}

// --- a tamper of the board's replies ---------------------------------------------------------

/// Rewrites, in the replies of the hand-controller port, the byte that follows `after`: into
/// `with` (none: dropped). Every time the bytes `after` pass.
pub fn rewrite_after(board: &Board, after: &'static [u8], with: Option<u8>) {
    let mut window: Vec<u8> = Vec::new();
    board.tamper(
        Port::Shc,
        Direction::FromBoard,
        Some(Box::new(move |p: &Passing| {
            let hit = window.ends_with(after);
            window.push(p.byte);
            if window.len() > 32 {
                window.remove(0);
            }
            if hit {
                window.clear();
                with.map(|b| vec![b]).unwrap_or_default()
            } else {
                vec![p.byte]
            }
        })),
    );
}

/// Rewrites every `:GXAS#` reply of the hand-controller port: `change` edits its 102 bytes, and
/// the packet goes on re-encoded, its checksum recomputed (CT § 5.2). The other replies pass as
/// they are, at once: the frames sent to the board are watched, and only the reply of a `:GXAS#`
/// is held until its `#` (a one-character reply has none). For what the board of the fake mount
/// cannot show: a board without the encoders' pins cannot turn its motors off nor its encoders on.
pub fn rewrite_gxas(board: &Board, mut change: impl FnMut(&mut [u8; 102]) + Send + 'static) {
    let gxas = Arc::new(Mutex::new(false));
    let asked = Arc::clone(&gxas);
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
                *asked.lock().unwrap() = frame == b":GXAS#";
            }
            vec![p.byte]
        })),
    );
    let mut pending: Vec<u8> = Vec::new();
    board.tamper(
        Port::Shc,
        Direction::FromBoard,
        Some(Box::new(move |p: &Passing| {
            if !*gxas.lock().unwrap() {
                return vec![p.byte];
            }
            pending.push(p.byte);
            if p.byte != b'#' {
                return Vec::new();
            }
            *gxas.lock().unwrap() = false;
            let reply = std::mem::take(&mut pending);
            let Ok(packet) = cyclops_liaison::gxas::Gxas::parse(&reply) else {
                return reply;
            };
            let mut raw = packet.raw;
            change(&mut raw);
            encode_gxas(raw)
        })),
    );
}

/// A `:GXAS#` reply as the board encodes it (CT § 5.2): the checksum, base64, `#`.
pub fn encode_gxas(mut raw: [u8; 102]) -> Vec<u8> {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    raw[101] = raw[..101].iter().fold(0, |x, b| x ^ b);
    let mut out = Vec::new();
    for chunk in raw.chunks(3) {
        let bits = u32::from(chunk[0]) << 16 | u32::from(chunk[1]) << 8 | u32::from(chunk[2]);
        for shift in [18, 12, 6, 0] {
            out.push(ALPHABET[(bits >> shift & 63) as usize]);
        }
    }
    out.push(b'#');
    out
}

/// Rewrites the replies of the hand-controller port to `frame` (a frame whose reply ends with `#`):
/// each reply is held until its `#`, then `change` gives what goes on in its place. The other
/// replies pass as they are, at once.
pub fn rewrite_reply(
    board: &Board,
    frame: &'static [u8],
    mut change: impl FnMut(Vec<u8>) -> Vec<u8> + Send + 'static,
) {
    let asked = Arc::new(Mutex::new(false));
    let seen = Arc::clone(&asked);
    let mut sent: Vec<u8> = Vec::new();
    board.tamper(
        Port::Shc,
        Direction::ToBoard,
        Some(Box::new(move |p: &Passing| {
            if p.byte == b':' {
                sent.clear();
            }
            sent.push(p.byte);
            if p.byte == b'#' {
                *seen.lock().unwrap() = sent == frame;
            }
            vec![p.byte]
        })),
    );
    let mut pending: Vec<u8> = Vec::new();
    board.tamper(
        Port::Shc,
        Direction::FromBoard,
        Some(Box::new(move |p: &Passing| {
            if !*asked.lock().unwrap() {
                return vec![p.byte];
            }
            pending.push(p.byte);
            if p.byte != b'#' {
                return Vec::new();
            }
            *asked.lock().unwrap() = false;
            change(std::mem::take(&mut pending))
        })),
    );
}

/// Removes the tampers of the hand-controller port, both ways.
pub fn untamper(board: &Board) {
    board.tamper(Port::Shc, Direction::ToBoard, None);
    board.tamper(Port::Shc, Direction::FromBoard, None);
}

// --- a hand controller on the relay ----------------------------------------------------------

/// A client of the relay, as the hand controller is: a TCP connection, read without waiting.
pub struct Handset {
    pub stream: std::net::TcpStream,
    pub received: Vec<u8>,
    pub closed: bool,
}

impl Handset {
    pub fn connect(address: std::net::SocketAddr) -> Handset {
        let stream = std::net::TcpStream::connect(address).unwrap();
        stream.set_nodelay(true).unwrap();
        stream.set_nonblocking(true).unwrap();
        Handset {
            stream,
            received: Vec::new(),
            closed: false,
        }
    }

    pub fn send(&mut self, bytes: &[u8]) {
        self.stream.set_nonblocking(false).unwrap();
        self.stream.write_all(bytes).unwrap();
        self.stream.set_nonblocking(true).unwrap();
    }

    pub fn drain(&mut self) {
        let mut buf = [0u8; 4096];
        loop {
            match self.stream.read(&mut buf) {
                Ok(0) => {
                    self.closed = true;
                    return;
                }
                Ok(n) => self.received.extend_from_slice(&buf[..n]),
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => return,
                Err(e) if e.kind() == io::ErrorKind::ConnectionReset => {
                    self.closed = true;
                    return;
                }
                Err(e) => panic!("{e}"),
            }
        }
    }
}

/// The body of each event of `kind`, from a subscriber.
pub fn bodies(client: &mut Client, kind: &str) -> Vec<Value> {
    client.events_of(kind).into_iter().map(|e| e.body).collect()
}

// --- a client of the socket ------------------------------------------------------------------

/// A client of the liaison's socket, read without waiting: the liaison runs on the test's
/// thread, and has written what it had to when the test reads.
pub struct Client {
    stream: UnixStream,
    decoder: LineDecoder,
    pub received: Vec<Message>,
    next_id: u64,
    pub closed: bool,
}

impl Client {
    pub fn connect(path: &Path) -> Client {
        let stream = UnixStream::connect(path).unwrap();
        stream.set_nonblocking(true).unwrap();
        Client {
            stream,
            decoder: LineDecoder::default(),
            received: Vec::new(),
            next_id: 1,
            closed: false,
        }
    }

    pub fn send(&mut self, message: &Message) {
        self.stream.set_nonblocking(false).unwrap();
        self.stream.write_all(&message.to_line()).unwrap();
        self.stream.set_nonblocking(true).unwrap();
    }

    /// Another handle on its connection: for a test that writes on it from elsewhere.
    pub fn stream(&self) -> UnixStream {
        self.stream.try_clone().unwrap()
    }

    pub fn send_raw(&mut self, line: &[u8]) {
        self.stream.set_nonblocking(false).unwrap();
        self.stream.write_all(line).unwrap();
        self.stream.set_nonblocking(true).unwrap();
    }

    pub fn hello_as(&mut self, protocol: Version) {
        self.send(&Message::Hello(Hello {
            protocol,
            peer: "test".into(),
            software: "0".into(),
            instance: None,
            actions: Vec::new(),
        }));
    }

    pub fn hello(&mut self) {
        self.hello_as(PROTOCOL);
    }

    pub fn subscribe(&mut self, states: bool, events: bool, since: Option<u64>) {
        self.send(&Message::Subscribe(Subscribe {
            states,
            events,
            since,
        }));
    }

    /// Sends a request; returns its id.
    pub fn request(&mut self, action: &str) -> u64 {
        self.request_with(action, Value::Null)
    }

    pub fn request_with(&mut self, action: &str, args: Value) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        self.send(&Message::Request(Request {
            id,
            action: action.into(),
            args,
        }));
        id
    }

    /// Reads what arrived, without waiting.
    pub fn drain(&mut self) {
        let mut buf = [0u8; 65536];
        loop {
            match self.stream.read(&mut buf) {
                Ok(0) => {
                    self.closed = true;
                    return;
                }
                Ok(n) => {
                    for line in self.decoder.push(&buf[..n]) {
                        let Line::Whole(line) = line else {
                            panic!("a line too long")
                        };
                        self.received.push(Message::parse(&line).unwrap());
                    }
                }
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => return,
                Err(e) => panic!("{e}"),
            }
        }
    }

    /// The response to the request `id`, if it came.
    pub fn response(&mut self, id: u64) -> Option<Response> {
        self.drain();
        self.received.iter().find_map(|m| match m {
            Message::Response(r) if r.id == Some(id) => Some(r.clone()),
            _ => None,
        })
    }

    pub fn responses(&mut self) -> Vec<Response> {
        self.drain();
        self.received
            .iter()
            .filter_map(|m| match m {
                Message::Response(r) => Some(r.clone()),
                _ => None,
            })
            .collect()
    }

    pub fn events(&mut self) -> Vec<Event> {
        self.drain();
        self.received
            .iter()
            .filter_map(|m| match m {
                Message::Event(e) => Some(e.clone()),
                _ => None,
            })
            .collect()
    }

    pub fn events_of(&mut self, kind: &str) -> Vec<Event> {
        self.events()
            .into_iter()
            .filter(|e| e.kind == kind)
            .collect()
    }

    pub fn states(&mut self) -> Vec<(u64, LiaisonState)> {
        self.drain();
        self.received
            .iter()
            .filter_map(|m| match m {
                Message::State(s) => Some((s.seq, serde_json::from_value(s.body.clone()).unwrap())),
                _ => None,
            })
            .collect()
    }

    pub fn hello_received(&mut self) -> Option<Hello> {
        self.drain();
        self.received.iter().find_map(|m| match m {
            Message::Hello(h) => Some(h.clone()),
            _ => None,
        })
    }
}

/// The result of an accepted response.
pub fn accepted(response: &Response) -> Value {
    match &response.outcome {
        Outcome::Accepted { result } => result.clone(),
        other => panic!("refused: {other:?}"),
    }
}

/// The reason of a refused response.
pub fn refused(response: &Response) -> cyclops_messages::Reason {
    match &response.outcome {
        Outcome::Refused { reason, .. } => *reason,
        other => panic!("accepted: {other:?}"),
    }
}
