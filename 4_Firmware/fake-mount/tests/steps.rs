// SOURCE: cyclops — 4_Firmware/fake-mount/tests/steps.rs, the motors' steps the fake mount gives a test
// AUTHOR: engineer
// DATE: 2026-10-21
// STATUS: active
//
// The steps the firmware sends its motors, as `Board::steps` gives them (#239): the signed count
// of the pulses on each motor's STEP line, and its changes dated on the virtual clock
// (`board/shim/sim.h`). What each test holds:
// - a goto moves the count, and the count moves as the board's own position in steps
//   (`:GXDP0#`, `:GXDP1#`): exactly at rest, within the step under way while it moves;
// - tracking steps come at the sidereal cadence of the configured microstep, computed from the
//   configuration read on the wire, not from the firmware's own interval;
// - a sync, a change of microsteps and a reset at home rewrite `pos` without a step: the count
//   does not move;
// - a motor reversed by `:SXMR` counts against `pos`, as its shaft turns;
// - a history that overflows says so, in the board program and in the harness across a power
//   cut, and the count stays exact, inside a reboot's second as well.
// `:GXDP<n>#`, `:GXM…#`, `:SXM…#`, `:Te#`, `:Td#` and `:hF#` are configuration, debug and
// tracking frames of the firmware (`Command_GX.cpp`, `Command_SX.cpp`, `Command_T.cpp`,
// `Command_h.cpp`), sent on the USB port as the configuration tool would.

mod common;

use std::time::Duration;

use common::*;
use cyclops_fake_mount::{Axis, Board, Config, Link, Port, Steps};

const AXES: [Axis; 2] = [Axis::One, Axis::Two];

/// The mean sidereal day, in seconds (IERS Conventions 2010, § 1.2). The firmware's own is 86 400
/// of its sidereal seconds of 997 269.5625 µs (`Mount.cpp:66`), 6 × 10⁻⁹ away.
const SIDEREAL_DAY: f64 = 86_164.090_5;

/// The period of the bus clock that counts the interrupt timers of a Teensy 3.2, in seconds
/// (`board/shim/IntervalTimer.h`).
const BUS_CYCLE: f64 = 1.0 / 48e6;

/// A debug or configuration read on the USB port, as a number.
fn debug(usb: &mut Link, frame: &str) -> f64 {
    let reply = ask(usb, frame.as_bytes(), false, QUIET).unwrap_or_else(|| panic!("{frame}"));
    let text = String::from_utf8(reply).unwrap();
    text.trim_end_matches('#')
        .parse()
        .unwrap_or_else(|e| panic!("{frame} {text}: {e}"))
}

/// A frame answered with one character, on the USB port.
fn set(usb: &mut Link, frame: &str) -> u8 {
    ask(usb, frame.as_bytes(), true, QUIET).unwrap_or_else(|| panic!("{frame}"))[0]
}

/// The board's position of `axis` in steps, its `pos` (`:GXDP0#`, `:GXDP1#`). The reply is read
/// at the instant the loop turn wrote it (the USB line takes no time), at which a reading of the
/// steps is then taken.
fn pos(usb: &mut Link, axis: Axis) -> i64 {
    let n = if axis == Axis::One { 0 } else { 1 };
    debug(usb, &format!(":GXDP{n}#")) as i64
}

/// Reads the steps of `axis`; checks that nothing was lost, and that every change is one step
/// from the one before, the first from `from`, at increasing instants: the count never jumps.
fn whole(board: &Board, axis: Axis, from: i64) -> Steps {
    let s = board.steps(axis).unwrap();
    assert_eq!(s.lost, 0, "{axis:?}: nothing lost");
    continuous(from, &s);
    s
}

/// Every change of `s` one step from the one before, the first from `from`, at increasing
/// instants, and the count the last one's.
fn continuous(from: i64, s: &Steps) {
    let mut count = from;
    let mut at = Duration::ZERO;
    for c in &s.changes {
        assert_eq!((c.count - count).abs(), 1, "one step: {c:?} after {count}");
        assert!(c.at > at, "dated in order: {c:?}");
        (count, at) = (c.count, c.at);
    }
    assert_eq!(s.count, count, "the count is the last change's");
}

/// Syncs at hour angle `ha_hours` and declination `dec` (contract § 4.7), which starts tracking.
fn track_at(shc: &mut Link, ha_hours: f64, dec: f64) {
    let lst = gxas(shc).lst_hours();
    assert_eq!(sync_at(shc, lst, ha_hours, dec).unwrap(), b"N/A#");
}

/// Cyclops's alt-az board, past the 10 s of grace after power-on.
fn altaz_quiet() -> (Board, Link, Link) {
    let board = altaz_board();
    board.advance(Duration::from_secs(15)).unwrap();
    let shc = board.link(Port::Shc);
    let usb = board.link(Port::Usb);
    (board, shc, usb)
}

/// An equatorial board (fork, `:S!2#`) at latitude +45°, past the 10 s of grace after power-on,
/// tracking from its home (`:Te#`): axis 1 at the sidereal rate, axis 2 still.
fn eq_tracking(config: Config) -> (Board, Link) {
    let board = Board::start(config).unwrap();
    board.advance(BOOT).unwrap();
    let mut usb = board.link(Port::Usb);
    assert_eq!(set(&mut usb, ":S!2#"), b'1', "a fork mount");
    board.advance(Duration::from_secs(5)).unwrap();
    assert_eq!(set(&mut usb, ":St+45*00:00#"), b'1', "latitude");
    board.advance(Duration::from_secs(15)).unwrap();
    assert_eq!(set(&mut usb, ":Te#"), b'1', "tracking on");
    (board, usb)
}

// --- A goto ------------------------------------------------------------------------------------

#[test]
fn a_goto_moves_the_count_as_the_board_publishes_its_position_in_steps() {
    // Cyclops's alt-az board, synced, its tracking stopped (`:Td#`) so that it rests; then a goto
    // to two hours of hour angle and 20° of declination away, read every 200 ms until it ends;
    // then at rest again.
    let (board, mut shc, mut usb) = altaz_quiet();
    track_at(&mut shc, 1.0, 30.0);
    assert_eq!(set(&mut usb, ":Td#"), b'1');
    board.advance(Duration::from_secs(1)).unwrap();
    let mut pos0 = [0i64; 2];
    let mut count0 = [0i64; 2];
    for (k, axis) in AXES.into_iter().enumerate() {
        pos0[k] = pos(&mut usb, axis);
        count0[k] = board.steps(axis).unwrap().count;
    }

    let lst = gxas(&mut shc).lst_hours();
    let ra = ((lst + 1.0) * 15.0).rem_euclid(360.0); // hour angle −1 h
    assert_eq!(ask(&mut shc, &srl(ra), true, QUIET), Some(b"1".to_vec()));
    assert_eq!(ask(&mut shc, &sdl(50.0), true, QUIET), Some(b"1".to_vec()));
    assert_eq!(ask(&mut shc, b":MS#", true, QUIET), Some(b"0".to_vec()));

    let mut count = count0;
    let mut moving = [0u32; 2];
    let end = board.now() + Duration::from_secs(300);
    while gxas(&mut shc).slewing() {
        assert!(board.now() < end, "the goto ends");
        board.advance(Duration::from_millis(200)).unwrap();
        for (k, axis) in AXES.into_iter().enumerate() {
            let p = pos(&mut usb, axis);
            let s = whole(&board, axis, count[k]);
            // While the axis moves, its interrupt counts a step in `pos` at one call and raises
            // the STEP line at the next, half a step period later (`Timer.cpp:320-354`): the two
            // differ by the step under way, at most.
            let behind = (p - pos0[k]) - (s.count - count0[k]);
            assert!(
                behind.abs() <= 1,
                "{axis:?}: the count is {behind} steps from pos"
            );
            if !s.changes.is_empty() {
                moving[k] += 1;
            }
            count[k] = s.count;
        }
    }
    assert!(
        moving.iter().all(|&n| n >= 5),
        "both axes stepped through the goto: {moving:?} readings of 200 ms"
    );

    // At rest, the count and `pos` have moved by the same number of steps, to the step.
    assert_eq!(set(&mut usb, ":Td#"), b'1');
    board.advance(Duration::from_secs(1)).unwrap();
    for (k, axis) in AXES.into_iter().enumerate() {
        let p = pos(&mut usb, axis);
        let s = whole(&board, axis, count[k]);
        assert_eq!(s.count - count0[k], p - pos0[k], "{axis:?}");
    }
    let moved = [count[0] - count0[0], count[1] - count0[1]];
    assert!(
        moved[0].abs() > 1_000_000 && moved[1].abs() > 100_000,
        "a long goto: {moved:?} steps"
    );
}

// --- Tracking ----------------------------------------------------------------------------------

#[test]
fn tracking_steps_come_at_the_sidereal_cadence_of_the_configured_microstep() {
    // An equatorial mount tracks the sky on axis 1 alone, one turn of the axis per sidereal day.
    // A turn is `gear × steps per rotation × 2^micro` microsteps (`:GXMGR#` in thousandths,
    // `:GXMSR#`, `:GXMMR#`): the interval between two dated changes is the sidereal day over it.
    // Measured over a minute, at the default 16 microsteps, then at 64 (`:SXMMR,6#`).
    let (board, mut usb) = eq_tracking(Config::default());
    for micro in [4, 6] {
        if micro != 4 {
            assert_eq!(set(&mut usb, &format!(":SXMMR,{micro}#")), b'1');
            assert_eq!(set(&mut usb, ":Te#"), b'1', "tracking on");
        }
        assert_eq!(debug(&mut usb, ":GXMMR#"), f64::from(micro));
        let turn =
            debug(&mut usb, ":GXMGR#") / 1000.0 * debug(&mut usb, ":GXMSR#") * 2f64.powi(micro);
        let interval = SIDEREAL_DAY / turn;

        board.advance(Duration::from_secs(2)).unwrap();
        let from = [Axis::One, Axis::Two].map(|axis| board.steps(axis).unwrap().count);
        board.advance(Duration::from_secs(60)).unwrap();
        let one = whole(&board, Axis::One, from[0]);
        let two = whole(&board, Axis::Two, from[1]);
        assert!(two.changes.is_empty(), "axis 2 does not move");

        // Every step forward, a minute's worth, one interval apart. The tolerance: each step is
        // two calls of the step timer, whose period is a whole number of bus cycles, at most one
        // cycle short of the one asked (`IntervalTimer.h`); and each instant is rounded to the
        // nanosecond (`board.cpp`).
        assert!(one.changes.windows(2).all(|w| w[1].count == w[0].count + 1));
        let expected = (60.0 / interval).round() as i64;
        let n = one.count - from[0];
        assert!(
            (n - expected).abs() <= 1,
            "micro {micro}: {n} steps in a minute, {expected} expected"
        );
        let tolerance = 2.0 * BUS_CYCLE + 2e-9;
        for w in one.changes.windows(2) {
            let dt = (w[1].at - w[0].at).as_secs_f64();
            assert!(
                (dt - interval).abs() <= tolerance,
                "micro {micro}: {dt} s between two steps, {interval} expected"
            );
        }
    }
}

// --- What rewrites pos without a step ----------------------------------------------------------

#[test]
fn a_sync_a_change_of_microsteps_and_a_reset_at_home_rewrite_pos_and_not_the_count() {
    let (board, mut shc, mut usb) = altaz_quiet();
    let at_home = [pos(&mut usb, Axis::One), pos(&mut usb, Axis::Two)];
    let from = AXES.map(|axis| whole(&board, axis, 0).count);
    assert_eq!(from, [0, 0], "no step since power-on");

    // A sync: `pos` jumps to the synced position. The count moves only by the tracking steps the
    // sync starts, one at a time.
    track_at(&mut shc, 1.0, 30.0);
    let synced = [pos(&mut usb, Axis::One), pos(&mut usb, Axis::Two)];
    for (k, axis) in AXES.into_iter().enumerate() {
        let s = whole(&board, axis, from[k]);
        assert!(
            (synced[k] - at_home[k]).abs() > 100_000,
            "pos jumps: {synced:?}"
        );
        assert!(
            (s.count - from[k]).abs() <= 2,
            "{axis:?}: the count does not: {}",
            s.count
        );
    }

    // At rest (`:Td#`), a change of microsteps (16 to 64, `:SXMMR,6#`, `:SXMMD,6#`) multiplies
    // `pos` by 4 (`Command_SX.cpp:665-670`); a reset at home (`:hF#`) puts it back at home. Not
    // a step either time.
    assert_eq!(set(&mut usb, ":Td#"), b'1');
    board.advance(Duration::from_secs(1)).unwrap();
    let rest = AXES.map(|axis| board.steps(axis).unwrap().count);
    let before = [pos(&mut usb, Axis::One), pos(&mut usb, Axis::Two)];
    assert_eq!(set(&mut usb, ":SXMMR,6#"), b'1');
    assert_eq!(set(&mut usb, ":SXMMD,6#"), b'1');
    let scaled = [pos(&mut usb, Axis::One), pos(&mut usb, Axis::Two)];
    for k in 0..2 {
        assert!(
            (scaled[k] - 4 * before[k]).abs() <= 4,
            "pos × 4: {before:?} {scaled:?}"
        );
    }
    assert_eq!(set(&mut usb, ":hF#"), b'1', "reset at home");
    let home = [pos(&mut usb, Axis::One), pos(&mut usb, Axis::Two)];
    assert_ne!(home, scaled, "pos is rewritten");
    board.advance(Duration::from_secs(1)).unwrap();
    for (k, axis) in AXES.into_iter().enumerate() {
        let s = whole(&board, axis, rest[k]);
        assert!(s.changes.is_empty(), "{axis:?}: no step");
        assert_eq!(s.count, rest[k]);
    }
}

// --- The sign ----------------------------------------------------------------------------------

#[test]
fn a_reversed_motor_counts_against_pos_as_its_shaft_turns() {
    // `:SXMRR,1#` reverses motor 1 (`Command_SX.cpp:700-713`): the firmware's axis still moves
    // `pos` the same way, and drives its DIR line the other way (`Timer.cpp:331-339`). The count
    // follows the line.
    let (board, mut usb) = eq_tracking(Config::default());
    for (reversed, sign) in [(0, 1), (1, -1)] {
        assert_eq!(set(&mut usb, &format!(":SXMRR,{reversed}#")), b'1');
        board.advance(Duration::from_secs(1)).unwrap();
        let p0 = pos(&mut usb, Axis::One);
        let c0 = board.steps(Axis::One).unwrap().count;
        board.advance(Duration::from_secs(10)).unwrap();
        let p1 = pos(&mut usb, Axis::One);
        let s = whole(&board, Axis::One, c0);
        assert!(p1 - p0 > 600, "pos grows: {}", p1 - p0);
        let behind = (p1 - p0) - sign * (s.count - c0);
        assert!(
            behind.abs() <= 1,
            "reversed {reversed}: {behind} steps from ±pos"
        );
    }
}

// --- The memory --------------------------------------------------------------------------------

/// The board of [`eq_tracking`], keeping `history` changes per motor.
fn eq_keeping(history: usize) -> (Board, Link) {
    eq_tracking(Config {
        step_history: history,
        ..Config::default()
    })
}

#[test]
fn a_history_that_overflows_says_so_and_the_count_stays_exact() {
    // 100 changes kept, 67 steps a second.
    //
    // In the board program: 5 s of tracking without a reading. The reading gives the last 100,
    // says how many it lost, and the count is the count.
    let (board, _usb) = eq_keeping(100);
    board.advance(Duration::from_secs(1)).unwrap();
    let from = board.steps(Axis::One).unwrap().count;
    board.advance(Duration::from_secs(5)).unwrap();
    let s = board.steps(Axis::One).unwrap();
    assert_eq!(s.changes.len(), 100);
    assert!(s.lost > 200, "lost {}", s.lost);
    assert_eq!(
        s.count - from,
        s.lost as i64 + 100,
        "every step forward, counted"
    );
    assert_eq!(
        s.changes[0].count,
        from + s.lost as i64 + 1,
        "the newest are kept"
    );
    continuous(s.changes[0].count - 1, &s);
    assert_eq!(
        board.steps(Axis::One).unwrap().lost,
        0,
        "a loss is said once"
    );

    // In the harness: 1 s of tracking, taken from the board program at a power cut, then 1 s of
    // a new life, which starts at home without tracking (`:Te#` again). The count goes on from
    // where the motor stopped, and what does not fit in 100 is said.
    let at = board.steps(Axis::One).unwrap().count;
    board.advance(Duration::from_secs(1)).unwrap();
    board.restart(Duration::from_secs(1)).unwrap();
    board.advance(BOOT).unwrap();
    let mut usb = board.link(Port::Usb);
    assert_eq!(set(&mut usb, ":Te#"), b'1');
    board.advance(Duration::from_secs(1)).unwrap();
    let s = board.steps(Axis::One).unwrap();
    let total = s.count - at;
    assert!(total > 110, "two lives of tracking: {total} steps");
    assert_eq!(s.changes.len(), 100);
    assert_eq!(s.lost as i64, total - 100);
    continuous(s.changes[0].count - 1, &s);
}

#[test]
fn the_count_is_exact_inside_a_reboot_whatever_the_memory() {
    // A reboot in the middle of a goto (`:S!3#`, which reboots at once, `Command.cpp:123-124`):
    // during its second the loop is gone but the step interrupts run on towards the goto's last
    // target, 40 000 steps a second (`board.cpp`, `reboot`), and the board program runs that
    // second at once, ahead of the clock. Read every 50 ms through it, a board keeping 20 changes
    // gives the same count as the same board keeping the default, the runs being the same, bit
    // for bit (`tests/wire.rs`), but for the memory; and it says what it lost.
    let run = |history: usize| {
        let board = altaz(
            Board::start(Config {
                step_history: history,
                ..Config::default()
            })
            .unwrap(),
        );
        board.advance(Duration::from_secs(15)).unwrap();
        let mut shc = board.link(Port::Shc);
        let mut usb = board.link(Port::Usb);
        track_at(&mut shc, 1.0, 30.0);
        let lst = gxas(&mut shc).lst_hours();
        let ra = ((lst + 1.0) * 15.0).rem_euclid(360.0);
        assert_eq!(ask(&mut shc, &srl(ra), true, QUIET), Some(b"1".to_vec()));
        assert_eq!(ask(&mut shc, &sdl(50.0), true, QUIET), Some(b"1".to_vec()));
        assert_eq!(ask(&mut shc, b":MS#", true, QUIET), Some(b"0".to_vec()));
        board.advance(Duration::from_secs(3)).unwrap();
        assert_eq!(
            usb.exchange(b":S!3#", Duration::from_millis(1)).unwrap(),
            b"1"
        );
        assert!(!board.is_on(), "in its reboot");
        let mut readings = Vec::new();
        for _ in 0..30 {
            let s = board.steps(Axis::One).unwrap();
            assert!(s.changes.len() <= history);
            assert!(
                s.changes
                    .windows(2)
                    .all(|w| (w[1].count - w[0].count).abs() == 1)
            );
            assert!(s.changes.last().is_none_or(|c| c.count == s.count));
            readings.push((
                board.now(),
                board.is_on(),
                s.count,
                s.changes.len() as u64 + s.lost,
                s.lost,
            ));
            board.advance(Duration::from_millis(50)).unwrap();
        }
        readings
    };
    let small = run(20);
    let large = run(Config::default().step_history);
    let rebooting: Vec<_> = small.iter().filter(|r| !r.1).collect();
    assert!(rebooting.len() >= 15, "read through the reboot");
    let moved = rebooting.first().unwrap().2 - rebooting.last().unwrap().2;
    assert!(
        moved.abs() > 30_000,
        "the motor stepped in the reboot: {moved}"
    );
    assert!(
        rebooting.iter().all(|r| r.4 > 0),
        "the small board lost, and said so"
    );
    let same = |r: &(Duration, bool, i64, u64, u64)| (r.0, r.1, r.2, r.3);
    assert_eq!(
        small.iter().map(same).collect::<Vec<_>>(),
        large.iter().map(same).collect::<Vec<_>>(),
        "the same instants, the same counts, the same number of changes"
    );
}
