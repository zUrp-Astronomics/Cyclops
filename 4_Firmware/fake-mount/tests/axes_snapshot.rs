// SOURCE: cyclops — 4_Firmware/fake-mount/tests/axes_snapshot.rs, the snapshot of both axes (TeenAstro's patch 0005), on the firmware
// AUTHOR: engineer
// DATE: 2026-10-23
// STATUS: active
//
// The facts on which `7_Docs/contrat-teenastro.md` § 3.1 admits into the closed set `:GXDS#`, the
// snapshot of both axes and of the board's `micros()` (#329). It comes with TeenAstro's patch 0005
// (`patches/0005-axes-snapshot.patch`, its PR #63): `Command_GX.cpp:512-541`; its contract is
// `TeenAstroMainUnit/Commands.md:223, 230-249` as the patch writes it. The contract marks each fact
// `[test name]` with the name of its test here.
//
// **The lock.** On the board the fields are read under one `cli()`/`sei()`, `micros()` last. On the
// host `cli()` and `sei()` do nothing (`board/shim/arduino.h`): the interrupts are events of the
// virtual clock, which run between the firmware's steps, never inside a command — every command is
// atomic. That the board's lock holds is TeenAstro's own test (its suite `test_axes_snapshot`, not
// copied here); what this file proves is the reply: its form, its fields against the reads of
// § 3.1, its `micros()` against the virtual clock, `pos + backlash_movedSteps` against the motor's
// own count (`Board::steps`, #239), and that it changes nothing.
//
// Cyclops's reads go on the hand-controller port, as the liaison will send them; the reads that
// only observe the board, on the USB port, which takes no time.

mod common;

use std::time::Duration;

use common::*;
use cyclops_fake_mount::{Axis, Board, Link, Port, StepChange};

const AXES: [Axis; 2] = [Axis::One, Axis::Two];

/// An alt-az board, past the 10 s of grace that follow power-on (as in `rate_offset.rs`).
fn quiet_board() -> (Board, Link, Link) {
    let board = altaz_board();
    board.advance(Duration::from_secs(15)).unwrap();
    let shc = board.link(Port::Shc);
    let usb = board.link(Port::Usb);
    (board, shc, usb)
}

/// A frame answered with one character.
fn set(link: &mut Link, frame: &str) -> u8 {
    ask(link, frame.as_bytes(), true, QUIET).unwrap_or_else(|| panic!("{frame}"))[0]
}

/// The reply of `frame`, `#` included.
fn text(link: &mut Link, frame: &str) -> String {
    let reply = ask(link, frame.as_bytes(), false, QUIET).unwrap_or_else(|| panic!("{frame}"));
    String::from_utf8(reply).unwrap()
}

/// The reply of `frame`, as an integer.
fn int(link: &mut Link, frame: &str) -> i64 {
    let t = text(link, frame);
    t.trim_end_matches('#')
        .parse()
        .unwrap_or_else(|e| panic!("{frame} {t}: {e}"))
}

/// Syncs on hour angle `ha_hours` (east negative) and declination `dec`, which starts tracking.
fn track_at(shc: &mut Link, ha_hours: f64, dec: f64) {
    let lst = gxas(shc).lst_hours();
    assert_eq!(sync_at(shc, lst, ha_hours, dec).unwrap(), b"N/A#");
    assert!(gxas(shc).tracking());
}

/// One axis in a snapshot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct AxisSnap {
    pos: i32,
    in_backlash: i32,
    target: i32,
}

impl AxisSnap {
    /// The motor angle, `pos + backlash_movedSteps`.
    fn angle(&self) -> i64 {
        i64::from(self.pos) + i64::from(self.in_backlash)
    }
}

/// A `:GXDS#` reply, decoded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Snap {
    micros: u32,
    axes: [AxisSnap; 2],
}

/// Decodes a `:GXDS#` reply: 56 lowercase hexadecimal digits, then `#`; seven fields of eight,
/// most significant first, the signed ones in two's complement.
fn decode(reply: &str) -> Snap {
    let b = reply.as_bytes();
    assert_eq!(b.len(), 57, ":GXDS# {reply:?}");
    assert_eq!(b[56], b'#', ":GXDS# {reply:?}");
    assert!(
        b[..56]
            .iter()
            .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(c)),
        ":GXDS# {reply:?}: lowercase hexadecimal"
    );
    let field = |k: usize| u32::from_str_radix(&reply[8 * k..8 * k + 8], 16).unwrap();
    let axis = |k: usize| AxisSnap {
        pos: field(k) as i32,
        in_backlash: field(k + 1) as i32,
        target: field(k + 2) as i32,
    };
    Snap {
        micros: field(0),
        axes: [axis(1), axis(4)],
    }
}

fn snap(link: &mut Link) -> Snap {
    decode(&text(link, ":GXDS#"))
}

/// The same fields, read one by one by the reads of § 3.1 (`:GXDP0#` to `:GXDP3#`, `:GXDB2#`,
/// `:GXDB3#`).
fn one_by_one(usb: &mut Link) -> [AxisSnap; 2] {
    [0, 1].map(|k| AxisSnap {
        pos: int(usb, &format!(":GXDP{k}#")) as i32,
        in_backlash: int(usb, &format!(":GXDB{}#", k + 2)) as i32,
        target: int(usb, &format!(":GXDP{}#", k + 2)) as i32,
    })
}

// --- The form, the fields ----------------------------------------------------------------------

#[test]
fn gxds_answers_56_hex_digits_the_axes_and_micros_on_both_ports() {
    // Command_GX.cpp:512-541: `%08lx` seven times, then `#`; micros(), then pos,
    // backlash_movedSteps and (long)target of axis 1, the same of axis 2. Any byte after `:GXDS`
    // is the reply « unknown », `#` alone (Command_GX.cpp:518-522; Command.cpp:146-148).
    let (board, mut shc, mut usb) = quiet_board();
    assert_eq!(set(&mut usb, ":SXMBR,300#"), b'1');
    assert_eq!(set(&mut usb, ":SXMBD,300#"), b'1');
    let mut negative = false;
    for ha in [1.0, -2.0] {
        track_at(&mut shc, ha, 30.0);
        board.advance(Duration::from_secs(4)).unwrap();
        assert_eq!(set(&mut usb, ":Td#"), b'1');
        board.advance(Duration::from_millis(200)).unwrap();
        // At rest, the snapshot is the reads one by one, on either port.
        for port in [Port::Shc, Port::Usb] {
            let s = if port == Port::Shc {
                snap(&mut shc)
            } else {
                snap(&mut usb)
            };
            assert_eq!(s.axes, one_by_one(&mut usb), "HA {ha}, {port:?}");
            negative |= s.axes.iter().any(|a| a.pos < 0 || a.target < 0);
        }
        let s = snap(&mut usb);
        assert!(
            s.axes[0].in_backlash > 0 || s.axes[1].in_backlash > 0,
            "{s:?}"
        );
        assert_eq!(set(&mut usb, ":Te#"), b'1');
    }
    assert!(negative, "a negative field read in two's complement");

    for frame in [":GXDSx#", ":GXDS0#", ":GXDS,#"] {
        assert_eq!(text(&mut shc, frame), "#", "{frame}");
    }

    // `micros()` is the board's clock since power-on, in µs, at the loop turn that reads the
    // frame: two snapshots on the USB port read the time between them, to within the loop's
    // period (100 µs, README.md « Time »).
    let near = |got: u32, want: u64| (i64::from(got) - want as i64).abs() <= 100;
    let a = snap(&mut usb);
    board.advance(Duration::from_micros(123_457)).unwrap();
    let b = snap(&mut usb);
    let d = b.micros.wrapping_sub(a.micros);
    assert!(near(d, 123_457), "{d}");
    // And it wraps at 2³² µs, 71.6 minutes: between two snapshots less than 2³¹ µs apart, the
    // difference taken as a u32 is still the time.
    let (mut last, mut wrapped) = (b, false);
    for secs in [2_000, 2_000, 300] {
        board.advance(Duration::from_secs(secs)).unwrap();
        let c = snap(&mut usb);
        wrapped |= c.micros < last.micros;
        let d = c.micros.wrapping_sub(last.micros);
        assert!(near(d, secs * 1_000_000), "{secs} s: {d}");
        last = c;
    }
    assert!(wrapped, "micros() wrapped");
}

// --- The motor angle ---------------------------------------------------------------------------

/// The count of a motor at virtual time `at`, from its changes (oldest first) and its count
/// before the first.
fn count_at(start: i64, changes: &[StepChange], at: Duration) -> i64 {
    changes
        .iter()
        .take_while(|c| c.at <= at)
        .last()
        .map_or(start, |c| c.count)
}

/// The count after the first step later than `at`: the end of the step under way.
fn count_after(start: i64, changes: &[StepChange], at: Duration) -> i64 {
    changes
        .iter()
        .find(|c| c.at > at)
        .map_or_else(|| count_at(start, changes, at), |c| c.count)
}

#[test]
fn pos_plus_the_backlash_position_in_the_snapshot_is_the_motor_count_through_the_backlash() {
    // The motor shaft angle is `pos + backlash_movedSteps` (§ 3.1, fact 2): a step moves one or
    // the other (Axis.hpp:181-211), and its pulse rises on the STEP line half a step interval
    // later (Timer.cpp:342-351). In a snapshot both are of the same instant, its `micros()`. A
    // board whose two axes have 300″ of backlash, tracking, then reversed (ρ = 2, as in
    // `loop_reads.rs`): both axes traverse their backlash, `pos` still, the motor turning.
    // `:GXDS#` on the hand-controller port, back to back for 3 s; then at rest. For each
    // snapshot, its angle plus one constant per axis is the motor's count (`Board::steps`) at its
    // `micros()`, or the count at the end of the step under way — during the traversal as well;
    // at rest, exactly the count. The board time of a `micros()` is the life's start plus it,
    // the start read once on the USB port, to within the 100 µs of a loop turn.
    let (board, mut shc, mut usb) = quiet_board();
    assert_eq!(set(&mut usb, ":SXMBR,300#"), b'1');
    assert_eq!(set(&mut usb, ":SXMBD,300#"), b'1');
    track_at(&mut shc, 1.0, 30.0);
    board.advance(Duration::from_secs(4)).unwrap();
    let start: [i64; 2] = AXES.map(|axis| board.steps(axis).unwrap().count);
    assert_eq!(set(&mut usb, ":Td#"), b'1');
    board.advance(Duration::from_millis(500)).unwrap();
    let rest = snap(&mut usb);
    let life = board.now() - Duration::from_micros(u64::from(rest.micros));
    let instant = |s: &Snap| life + Duration::from_micros(u64::from(s.micros));
    assert_eq!(set(&mut usb, ":Te#"), b'1');

    let mut snaps = Vec::new();
    let reversed = board.now();
    assert_eq!(set(&mut shc, ":SXRr,0000000000000040#"), b'1', "ρ = 2");
    while board.now() - reversed < Duration::from_secs(3) {
        snaps.push(snap(&mut shc));
    }
    assert_eq!(set(&mut usb, ":Td#"), b'1');
    board.advance(Duration::from_millis(500)).unwrap();
    let rests = [snap(&mut shc), snap(&mut usb)];
    let steps = AXES.map(|axis| board.steps(axis).unwrap());

    let slack = Duration::from_micros(100);
    for (k, axis) in AXES.into_iter().enumerate() {
        let changes = &steps[k].changes;
        assert_eq!(steps[k].lost, 0);
        let gap = count_at(start[k], changes, instant(&rest)) - rest.axes[k].angle();
        let mut traversing = 0;
        for s in &snaps {
            let at = instant(s);
            let from = count_at(start[k], changes, at.saturating_sub(slack));
            let to = count_after(start[k], changes, at + slack);
            let angle = s.axes[k].angle() + gap;
            assert!(
                angle >= from.min(to) && angle <= from.max(to),
                "{axis:?} at {at:?}: {s:?} + {gap}, the count from {from} to {to}"
            );
            let b = s.axes[k].in_backlash;
            if b > 0 && b < 1333 {
                traversing += 1;
            }
        }
        assert!(snaps.len() > 200, "{} snapshots", snaps.len());
        assert!(
            traversing >= 20,
            "{axis:?}: {traversing} snapshots in the backlash"
        );
        let (first, last) = (snaps[0].axes[k], snaps[snaps.len() - 1].axes[k]);
        assert_ne!(
            first.in_backlash, last.in_backlash,
            "{axis:?} traversed its backlash"
        );
        for s in &rests {
            assert_eq!(
                s.axes[k].angle() + gap,
                count_at(start[k], changes, instant(s)),
                "{axis:?} at rest: {s:?}"
            );
        }
    }
}

// --- Read only ---------------------------------------------------------------------------------

/// A board as the test of « changes nothing » plays it twice (as `loop_reads.rs`'s `twin`).
fn twin() -> (Board, Link, Link) {
    let (board, mut shc, mut usb) = quiet_board();
    assert_eq!(set(&mut usb, ":SXMBR,300#"), b'1');
    assert_eq!(set(&mut usb, ":SXMBD,300#"), b'1');
    track_at(&mut shc, 1.0, 30.0);
    board.advance(Duration::from_secs(2)).unwrap();
    (board, shc, usb)
}

#[test]
fn gxds_changes_nothing_on_the_board() {
    // As § 3.1's fact 1: board A takes `:GXDS#` on the hand-controller port ten times a second
    // for 4 s, through a reversal of both axes and the traversal of their backlash; board B
    // takes none. Then, at the same instant: the same EEPROM, the same steps of each motor at the
    // same instants, the same `:GXAS#`, the same `:GXDS#`.
    let (a, mut a_shc, mut a_usb) = twin();
    let (b, _b_shc, mut b_usb) = twin();
    assert_eq!(a.now(), b.now());
    let mut traversed = [false; 2];
    for round in 0..40 {
        if round == 10 {
            b.advance(a.now() - b.now()).unwrap();
            for usb in [&mut a_usb, &mut b_usb] {
                assert_eq!(set(usb, ":SXRr,0000000000000040#"), b'1');
            }
        }
        let s = snap(&mut a_shc);
        for (seen, axis) in traversed.iter_mut().zip(s.axes) {
            *seen |= axis.in_backlash > 0 && axis.in_backlash < 1333;
        }
        a.advance(Duration::from_millis(100)).unwrap();
    }
    assert_eq!(traversed, [true, true], "read during a backlash traversal");

    b.advance(a.now() - b.now()).unwrap();
    assert_eq!(a.now(), b.now());
    assert_eq!(a.eeprom().unwrap(), b.eeprom().unwrap(), "the EEPROM");
    for axis in AXES {
        let (sa, sb) = (a.steps(axis).unwrap(), b.steps(axis).unwrap());
        assert_eq!(sa.lost, 0);
        assert!(sa.changes.len() > 1000, "{axis:?} stepped");
        assert_eq!(sa, sb, "{axis:?}: the same steps at the same instants");
    }
    assert_eq!(gxas(&mut a_usb).raw, gxas(&mut b_usb).raw, ":GXAS#");
    assert_eq!(text(&mut a_usb, ":GXDS#"), text(&mut b_usb, ":GXDS#"));
}
