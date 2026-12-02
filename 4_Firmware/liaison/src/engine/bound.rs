// SOURCE: cyclops — 4_Firmware/liaison/src/engine/bound.rs, B3: one exchange is bounded on the line's clock
// AUTHOR: engineer
// DATE: 2026-10-18 (#215; under a bound in real time: 2026-10-18, #213; its system clock only read: 2026-10-21, #310)
// STATUS: active
//
// B3 (`/home/projects.workshop/cyclops/invariants.md`): « Aucune lecture, aucune attente de
// réponse, aucune boucle n'est sans borne de temps ou de nombre. » These tests call
// `Liaison::exchange` — one call of `exchange_out` — against the fake mount, on its virtual clock
// (the line's), and hold its duration under a bound computed from the configuration and the
// replies' forms, on two lines: the line of #215's finding, where every `#` the board sends is
// followed by a byte (`#X`: every exchange polluted), and a mute board.
//
// **The bound**, from the code of `exchange_out` (rules 1-5 of its comment):
// - one turn of its loop for a frame `out` is `‹silence›` then the frame then its reply:
//   - `silence` waits `‹silence›` at a time and gives up past `max_drain`: its last wait starts
//     at most `max_drain` after its start and lasts at most `‹silence›` — `max_drain + silence`;
//   - `read_reply` waits at most `‹délai(out)›` for each read, the delay starting again at each
//     byte (D3, `read_reply`), and stops past the length of the reply's form (`reply.len() > max`,
//     an invalid reply): at most `max + 1` reads that bring a byte, then — had fewer come — one
//     that brings none (the delay expired): `(max + 1) × délai(out)` (one read for a one-character
//     reply, none for a frame without reply);
//   - the write takes no time on the line's clock (the bytes go out at the line's rate after it).
//   So `turn(out) = max_drain + silence + (max(out) + 1) × délai(out)`.
// - the loop turns again only after a `:GXAS#` of reconciliation with a valid reply, and such a
//   turn either ends the reconciliation (its reply clean, its next silence clean: the count is
//   reset, the reconciliation over, the frame sent, the loop ends) or adds a failure in a row (its
//   reply polluted, or its next silence drained bytes: rule 4); the count never goes down
//   otherwise inside the loop, and at `‹N échecs›` the session is lost and the loop ends. So at most
//   `‹N échecs›` turns of reconciliation, then the frame's own:
//   `bound(out) = failures × turn(:GXAS#) + turn(out)`.
// With the default configuration (`config.rs`): `turn(:GXAS#) = 500 + 10 + 138 × 80 = 11 550 ms`,
// and `bound(:GXAS#) = 4 × 11 550 = 46 200 ms`. Loose, and finite: before #215, on the line of the
// finding, one call never came back (the board's clock went from 11 s to 217 s in one `step`, and
// a watchdog stopped it); the wire below panics past the bound instead of hanging.
//
// The wire's watchdog is on the line's clock, and a loop that no longer moves that clock (a wait
// that returns at once without reading) never reaches it: each test also runs under a bound in real
// time (`real_time.rs`, #213), which turns that hang into a named failure. It adds nothing to what
// they assert.

use std::io;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use cyclops_fake_mount::{Board, Config as BoardConfig, Direction, Link, Passing, Port};

use super::{Expect, Failure, Liaison, Out, Paths};
use crate::config::Config;
use crate::frame::Frame;
use crate::time::SystemClock;
use crate::wire::Wire;

/// No watchdog.
const NONE: u64 = u64::MAX;

/// The board's hand-controller port, on its clock, with a watchdog: a read past `limit` (ns of
/// the line's clock) panics — an unbounded exchange fails its test instead of hanging it.
struct WatchedWire {
    link: Link,
    limit: Arc<AtomicU64>,
}

impl WatchedWire {
    fn watch(&self, now: Duration) {
        let limit = self.limit.load(Ordering::SeqCst);
        assert!(
            super::ns(now) <= limit,
            "the exchange is still on the line at {now:?}, past its bound ({limit} ns)"
        );
    }
}

impl Wire for WatchedWire {
    fn now(&self) -> Duration {
        self.link.now()
    }

    fn write(&mut self, bytes: &[u8]) -> io::Result<()> {
        io::Write::write_all(&mut self.link, bytes)
    }

    fn read(&mut self, until: Duration) -> io::Result<Vec<u8>> {
        let now = self.link.now();
        self.watch(now);
        if until <= now {
            return Ok(self.link.read_now());
        }
        self.link.set_read_timeout(until - now);
        let mut buf = [0u8; 256];
        let got = match io::Read::read(&mut self.link, &mut buf) {
            Ok(n) => Ok(buf[..n].to_vec()),
            Err(e) if e.kind() == io::ErrorKind::TimedOut => Ok(Vec::new()),
            Err(e) => Err(e),
        };
        self.watch(self.link.now());
        got
    }

    fn sleep_until(&mut self, until: Duration) {
        let now = self.link.now();
        let _ = self.link.sleep(until.saturating_sub(now));
        self.watch(self.link.now());
    }

    fn describe(&self) -> String {
        "fake mount, watched".into()
    }
}

/// A system clock that stands still.
struct Still;

impl SystemClock for Still {
    fn utc(&self) -> f64 {
        1_800_000_000.0
    }
}

/// One turn of `exchange_out`'s loop for `out` (the module's comment).
fn turn(cfg: &Config, out: &Out) -> Duration {
    let reads = match out.expect {
        Expect::Nothing => 0,
        Expect::One | Expect::OneOf(_) => 1,
        Expect::Hash { max, .. } => max as u32 + 1,
    };
    cfg.max_drain + cfg.silence + out.delay * reads
}

/// One call of `exchange_out` for `out`, at most (the module's comment).
fn bound(liaison: &Liaison<WatchedWire, Still>, out: &Out) -> Duration {
    let cfg = &liaison.cfg;
    let gxas = liaison.out_frame(Frame::Gxas);
    turn(cfg, &gxas) * cfg.failures + turn(cfg, out)
}

/// Sends `frame` on the board's USB port, as another client, and checks its reply.
fn usb(board: &Board, frame: &[u8], reply: &[u8]) {
    let got = board
        .link(Port::Usb)
        .exchange(frame, Duration::from_millis(50))
        .unwrap();
    assert_eq!(got, reply, "{}", String::from_utf8_lossy(frame));
}

/// An alt-az board at +45°, 0°, and the liaison in session on it, its watchdog off.
fn in_session(name: &str) -> (Board, Liaison<WatchedWire, Still>, Arc<AtomicU64>) {
    let board = Board::start(BoardConfig::default()).expect("power on");
    board.advance(Duration::from_secs(4)).unwrap();
    usb(&board, b":S!3#", b"1");
    board.advance(Duration::from_secs(5)).unwrap();
    usb(&board, b":St+45*00:00#", b"1");
    usb(&board, b":Sg+000*00:00#", b"1");
    let dir = std::env::temp_dir().join(format!(
        "cyclops-liaison-bound-{}-{name}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let paths = Paths {
        socket: dir.join("liaison.sock"),
        supervisor: None,
        time_origin: None,
        relay: None,
        rate_offset_mark: None,
    };
    let limit = Arc::new(AtomicU64::new(NONE));
    let wire = WatchedWire {
        link: board.link(Port::Shc),
        limit: Arc::clone(&limit),
    };
    let mut liaison = Liaison::new(Config::default(), wire, Still, &paths).unwrap();
    let end = board.now() + Duration::from_secs(10);
    while !liaison.in_session {
        assert!(board.now() < end, "no session: {:?}", liaison.session);
        liaison.run_for(Duration::from_millis(100));
    }
    liaison.run_for(Duration::from_secs(1));
    assert!(liaison.in_session);
    (board, liaison, limit)
}

/// Calls `exchange(:GXAS#)` until the session is lost, each call watched and held under its
/// bound; the results, in order.
fn exchanges_until_lost(
    liaison: &mut Liaison<WatchedWire, Still>,
    limit: &AtomicU64,
) -> Vec<Result<Vec<u8>, Failure>> {
    let out = liaison.out_frame(Frame::Gxas);
    let bound = bound(liaison, &out);
    assert_eq!(bound, Duration::from_millis(46_200), "the defaults' bound");
    let mut results = Vec::new();
    // Each call adds a failure in a row or loses the session: `‹N échecs›` + 1 calls at most.
    for _ in 0..=liaison.cfg.failures {
        let start = liaison.now();
        limit.store(super::ns(start + bound), Ordering::SeqCst);
        let result = liaison.exchange(Frame::Gxas);
        let took = liaison.now() - start;
        limit.store(NONE, Ordering::SeqCst);
        assert!(took <= bound, "{took:?} > {bound:?}");
        results.push(result);
        if !liaison.in_session {
            return results;
        }
    }
    panic!("still in session after {results:?}");
}

/// The line of #215's finding: every `#` the board sends followed by an `X`. Every exchange,
/// `:GXAS#` of reconciliation included, is polluted (by the byte after its `#`, or by the trail
/// the next silence drains); each call comes back within its bound, and the session is lost on
/// the pollution after `‹N échecs›`.
#[test]
fn an_exchange_is_bounded_on_a_line_that_pollutes_every_reply() {
    crate::real_time::bounded(|| {
        let (board, mut liaison, limit) = in_session("polluted");
        board.tamper(
            Port::Shc,
            Direction::FromBoard,
            Some(Box::new(|p: &Passing| {
                if p.byte == b'#' {
                    b"#X".to_vec()
                } else {
                    vec![p.byte]
                }
            })),
        );
        let failed = liaison.stats.failed;
        let results = exchanges_until_lost(&mut liaison, &limit);
        assert_eq!(liaison.stats.session_losses, 1);
        assert_eq!(liaison.stats.consecutive_failures, liaison.cfg.failures);
        assert_eq!(
            liaison.stats.failed, failed,
            "a polluted exchange is not a failed one"
        );
        assert!(
            liaison.stats.reconciliations > 0,
            "the reconciliation ran: {:?}",
            liaison.stats
        );
        // The valid reply of a polluted exchange stays usable (point 2 of #215).
        assert!(
            matches!(results[0], Ok(ref reply) if reply.ends_with(b"#")),
            "{results:?}"
        );
    });
}

/// A mute board: each call is one turn — `‹silence›`, then the delay of `:GXAS#` expires — within
/// its bound; the session is lost after `‹N échecs›`, on delays expired.
#[test]
fn an_exchange_is_bounded_on_a_mute_board() {
    crate::real_time::bounded(|| {
        let (board, mut liaison, limit) = in_session("mute");
        board.cut_line(Port::Shc, Direction::FromBoard, true);
        let results = exchanges_until_lost(&mut liaison, &limit);
        assert_eq!(results.len() as u32, liaison.cfg.failures);
        assert!(
            results
                .iter()
                .all(|r| matches!(r, Err(Failure::Timeout { got }) if got.is_empty())),
            "{results:?}"
        );
        assert_eq!(liaison.stats.session_losses, 1);
    });
}
