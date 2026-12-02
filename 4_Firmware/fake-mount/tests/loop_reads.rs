// SOURCE: cyclops — 4_Firmware/fake-mount/tests/loop_reads.rs, the reads of the loop and of the commissioning, on the firmware
// AUTHOR: engineer
// DATE: 2026-10-23
// STATUS: active
//
// The facts on which `7_Docs/contrat-teenastro.md` § 3.1 admits into the closed set the reads of
// the closed loop and of the commissioning (#202): the motor angle and the consigne (`:GXDP0#` to
// `:GXDP5#`, `:GXDB0#` to `:GXDB3#`), the axis rates (`:GXDR1#` to `:GXDR6#`), the board's time
// (`:GSL#`, `:Gf#`, `:GXDW1#`, `:GXDW3#`), the motor configuration (`:GXCS#`, `:GXM{M,G,S,B,b}{R,D}#`),
// the hardware (`:GVb#`, `:GVB#`), the model (`:GXA0#` to `:GXA8#`, `:GXAc#`, `:GXAp#`, `:GXAi#`,
// `:GXAo,<n>#`) and the stored drift (`:GXRe#`, `:GXRf#`). The contract marks each fact
// `[test name]` with the name of its test here. As in `rate_offset.rs`, each test asserts the
// effect observed, not a reply only.
//
// Now that they are in the closed set, Cyclops's reads go on the hand-controller port, as the
// liaison will send them. The reads that only observe the board for the test — at the same
// instant, the USB line taking no time — go on the USB port, as another client's would.
//
// Where the firmware does something the inventory of these reads (the analysis of the 1.6.11
// firmware the brief of #202 started from) does not say, the firmware is right: the test takes the
// name of the fact found, and the contract writes it (§ 9, § 12), as `tests/findings.rs` does.
//
// The clipping of the axis rates at ±16, readable in `:GXDR1#` and `:GXDR2#` and only there, is
// K3's test `near_the_zenith_an_axis_rate_is_clipped_at_16_in_silence` (`rate_offset.rs`): it is
// not played again here.

mod common;

use std::time::Duration;

use common::*;
use cyclops_fake_mount::{Axis, Board, Link, Port};

const AXES: [Axis; 2] = [Axis::One, Axis::Two];

/// The sidereal tick of the fake mount, in µs: a whole number of the Teensy 3.2's bus cycles,
/// where the firmware asks 9972.695625 (README.md, « Time »).
const FAKE_TICK_US: f64 = 9_972.687_5;

/// An alt-az board, past the 10 s of grace that follow power-on (as in `rate_offset.rs`).
fn quiet_board() -> (Board, Link, Link) {
    let board = altaz_board();
    board.advance(Duration::from_secs(15)).unwrap();
    let shc = board.link(Port::Shc);
    let usb = board.link(Port::Usb);
    (board, shc, usb)
}

/// The reply of `frame`, `#` included; panics if nothing comes.
fn text(link: &mut Link, frame: &str) -> String {
    let reply = ask(link, frame.as_bytes(), false, QUIET).unwrap_or_else(|| panic!("{frame}"));
    String::from_utf8(reply).unwrap()
}

/// The reply of `frame`, as a number.
fn num(link: &mut Link, frame: &str) -> f64 {
    let t = text(link, frame);
    t.trim_end_matches('#')
        .parse()
        .unwrap_or_else(|e| panic!("{frame} {t}: {e}"))
}

/// The reply of `frame`, as an integer.
fn int(link: &mut Link, frame: &str) -> i64 {
    let t = text(link, frame);
    t.trim_end_matches('#')
        .parse()
        .unwrap_or_else(|e| panic!("{frame} {t}: {e}"))
}

/// A frame answered with one character.
fn set(link: &mut Link, frame: &str) -> u8 {
    ask(link, frame.as_bytes(), true, QUIET).unwrap_or_else(|| panic!("{frame}"))[0]
}

/// Syncs on hour angle `ha_hours` (east negative) and declination `dec`, which starts tracking.
fn track_at(shc: &mut Link, ha_hours: f64, dec: f64) {
    let lst = gxas(shc).lst_hours();
    assert_eq!(sync_at(shc, lst, ha_hours, dec).unwrap(), b"N/A#");
    assert!(gxas(shc).tracking());
}

/// What an axis is, at one instant, read on `link`: its counted position `pos` (`:GXDP0#`,
/// `:GXDP1#`), its position in the backlash (`:GXDB2#`, `:GXDB3#`), its consigne (`:GXDP2#`,
/// `:GXDP3#`), and the count of the steps its motor took ([`Board::steps`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Shaft {
    pos: i64,
    in_backlash: i64,
    consigne: i64,
    count: i64,
}

impl Shaft {
    fn read(board: &Board, link: &mut Link, axis: Axis) -> Shaft {
        let k = if axis == Axis::One { 0 } else { 1 };
        Shaft {
            pos: int(link, &format!(":GXDP{k}#")),
            in_backlash: int(link, &format!(":GXDB{}#", k + 2)),
            consigne: int(link, &format!(":GXDP{}#", k + 2)),
            count: board.steps(axis).unwrap().count,
        }
    }

    /// The motor angle the contract reads (§ 3.2): `pos` plus the position in the backlash.
    fn angle(&self) -> i64 {
        self.pos + self.in_backlash
    }

    /// How far the motor's count is from that angle: constant while the angle follows the shaft.
    fn gap(&self) -> i64 {
        self.count - self.angle()
    }
}

// --- The forms ---------------------------------------------------------------------------------

/// The form of a reply, as the contract writes it (§ 3.1).
#[derive(Clone, Copy, Debug)]
enum Form {
    /// `%ld#`, `%d#`: an optional `-`, digits.
    Int,
    /// `%u#`, `%lu#`: digits.
    Uint,
    /// `0#` or `1#`.
    Bit,
    /// `%f#`: an optional `-`, digits, `.`, six digits.
    F6,
    /// `%+08.6f#`: `+`, digits, `.`, six digits; from 0 to 24.
    Lst,
    /// 120 characters of the base64 alphabet, `#`; 90 bytes, the last the XOR of the others.
    Gxcs,
    /// `%0.8f,%0.8f,%0.8f,%0.8f#`, or `#` alone.
    Star,
}

fn digits(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
}

/// `-?d+.dddddd` with `places` decimals.
fn fixed(s: &str, places: usize) -> bool {
    let s = s.strip_prefix('-').unwrap_or(s);
    match s.split_once('.') {
        Some((i, f)) => digits(i) && f.len() == places && digits(f),
        None => false,
    }
}

/// Decodes a base64 text without padding, as the firmware writes it (`gxasB64Encode`).
fn base64(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    for chunk in text.as_bytes().chunks(4) {
        let mut bits = 0u32;
        for &c in chunk {
            let v = match c {
                b'A'..=b'Z' => c - b'A',
                b'a'..=b'z' => c - b'a' + 26,
                b'0'..=b'9' => c - b'0' + 52,
                b'+' => 62,
                b'/' => 63,
                _ => return None,
            };
            bits = bits << 6 | u32::from(v);
        }
        if chunk.len() != 4 {
            return None;
        }
        out.extend_from_slice(&bits.to_be_bytes()[1..]);
    }
    Some(out)
}

/// The 90 bytes of a `:GXCS#` reply, validated.
fn gxcs_bytes(reply: &str) -> Vec<u8> {
    assert_eq!(reply.len(), 121, ":GXCS# {reply}");
    let body = reply.strip_suffix('#').expect("ends with #");
    let raw = base64(body).expect("base64");
    assert_eq!(raw.len(), 90);
    assert_eq!(
        raw[..89].iter().fold(0, |x, b| x ^ b),
        raw[89],
        "byte 89 is the XOR of bytes 0 to 88"
    );
    raw
}

/// Whether `reply` has `form`.
fn has_form(form: Form, reply: &str) -> bool {
    let Some(v) = reply.strip_suffix('#') else {
        return false;
    };
    match form {
        Form::Int => digits(v.strip_prefix('-').unwrap_or(v)),
        Form::Uint => digits(v),
        Form::Bit => v == "0" || v == "1",
        Form::F6 => fixed(v, 6),
        Form::Lst => {
            v.strip_prefix('+').is_some_and(|f| fixed(f, 6))
                && (0.0..=24.0).contains(&v.parse::<f64>().unwrap())
        }
        Form::Gxcs => {
            gxcs_bytes(reply);
            true
        }
        Form::Star => {
            v.is_empty() || {
                let parts: Vec<&str> = v.split(',').collect();
                parts.len() == 4 && parts.iter().all(|p| fixed(p, 8))
            }
        }
    }
}

/// The reads of § 3.1, each with its form. `:GXAo,<n>#` is played with n = 1, a star that a board
/// without a model has not: `#` alone (the session is in `the_model_reads_…`).
const READS: [(&str, Form); 49] = [
    (":GXDP0#", Form::Int),
    (":GXDP1#", Form::Int),
    (":GXDP2#", Form::Int),
    (":GXDP3#", Form::Int),
    (":GXDP4#", Form::Int),
    (":GXDP5#", Form::Int),
    (":GXDB0#", Form::Bit),
    (":GXDB1#", Form::Bit),
    (":GXDB2#", Form::Int),
    (":GXDB3#", Form::Int),
    (":GXDR1#", Form::F6),
    (":GXDR2#", Form::F6),
    (":GXDR3#", Form::F6),
    (":GXDR4#", Form::F6),
    (":GXDR5#", Form::F6),
    (":GXDR6#", Form::F6),
    (":GSL#", Form::Lst),
    (":Gf#", Form::Uint),
    (":GXDW1#", Form::Int),
    (":GXDW3#", Form::Int),
    (":GXCS#", Form::Gxcs),
    (":GXMMR#", Form::Uint),
    (":GXMMD#", Form::Uint),
    (":GXMGR#", Form::Uint),
    (":GXMGD#", Form::Uint),
    (":GXMSR#", Form::Uint),
    (":GXMSD#", Form::Uint),
    (":GXMBR#", Form::Int),
    (":GXMBD#", Form::Int),
    (":GXMbR#", Form::Int),
    (":GXMbD#", Form::Int),
    (":GVb#", Form::Int),
    (":GVB#", Form::Int),
    (":GXA0#", Form::F6),
    (":GXA1#", Form::F6),
    (":GXA2#", Form::F6),
    (":GXA3#", Form::F6),
    (":GXA4#", Form::F6),
    (":GXA5#", Form::F6),
    (":GXA6#", Form::F6),
    (":GXA7#", Form::F6),
    (":GXA8#", Form::F6),
    (":GXAc#", Form::F6),
    (":GXAp#", Form::F6),
    (":GXAi#", Form::F6),
    (":GXAo,1#", Form::Star),
    (":GXRe#", Form::Int),
    (":GXRf#", Form::Int),
    // Longest frame of the set: 8 bytes, under the 27-byte cap (§ 2.1).
    (":GXAo,9#", Form::Star),
];

/// A board as the test of « changes nothing » plays it twice: alt-az, past the grace, its two axes
/// with 300″ of backlash (`:SXMBR,300#`, `:SXMBD,300#`, on the USB port as the configuration tool
/// would), synced and tracking at hour angle 1 h, Dec 30°, then 2 s.
fn twin() -> (Board, Link, Link) {
    let (board, mut shc, mut usb) = quiet_board();
    assert_eq!(set(&mut usb, ":SXMBR,300#"), b'1');
    assert_eq!(set(&mut usb, ":SXMBD,300#"), b'1');
    track_at(&mut shc, 1.0, 30.0);
    board.advance(Duration::from_secs(2)).unwrap();
    (board, shc, usb)
}

#[test]
fn each_read_answers_its_form_and_changes_nothing_on_the_board() {
    // Two boards built by the same calls: the firmware is deterministic, they read the same bytes
    // at the same instants (`tests/wire.rs`). Board A takes every read of § 3.1 on the
    // hand-controller port, ten rounds a second for 4 s, through a reversal of both axes that
    // makes them traverse their backlash; board B takes none, and lets the same time pass. Then,
    // at the same instant: the same EEPROM, the same steps of each motor at the same instants, the
    // same `:GXAS#` and the same replies to every read. `:GXDP4#` and `:GXDP5#` rewrite
    // `deltaTarget` (Command_GX.cpp:500-505), which the step interrupt rewrites before each step
    // (Timer.cpp:326, 365): no effect shows.
    let (a, mut a_shc, mut a_usb) = twin();
    let (b, _b_shc, mut b_usb) = twin();
    assert_eq!(a.now(), b.now());

    let mut traversed = [false; 2];
    for round in 0..40 {
        if round == 10 {
            // ρ = 2 on both boards at the same instant, on the USB port: both axes reverse.
            b.advance(a.now() - b.now()).unwrap();
            for usb in [&mut a_usb, &mut b_usb] {
                assert_eq!(set(usb, ":SXRr,0000000000000040#"), b'1');
            }
        }
        for (frame, form) in READS {
            let reply = text(&mut a_shc, frame);
            assert!(has_form(form, &reply), "{frame}: {reply:?}");
            if let Some(k) = [":GXDB0#", ":GXDB1#"].iter().position(|f| *f == frame) {
                traversed[k] |= reply == "1#";
            }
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
    for (frame, _) in READS {
        assert_eq!(text(&mut a_usb, frame), text(&mut b_usb, frame), "{frame}");
    }
}

// --- The motor angle ---------------------------------------------------------------------------

/// A board tracking at hour angle 1 h, Dec 30°, whose two axes have 300″ of backlash, past the
/// traversal that starting tracking causes: axis 1 runs positive, its backlash taken up; axis 2
/// negative, none taken up (as `rate_offset.rs`'s `backlash_board`). Returns the backlash of an
/// axis in steps.
fn backlash_board() -> (Board, Link, Link, i64) {
    let (board, mut shc, mut usb) = quiet_board();
    assert_eq!(set(&mut usb, ":SXMBR,300#"), b'1');
    assert_eq!(set(&mut usb, ":SXMBD,300#"), b'1');
    track_at(&mut shc, 1.0, 30.0);
    board.advance(Duration::from_secs(4)).unwrap();
    let one = Shaft::read(&board, &mut usb, Axis::One);
    let two = Shaft::read(&board, &mut usb, Axis::Two);
    assert!(
        one.in_backlash > 1000 && two.in_backlash == 0,
        "{one:?} {two:?}"
    );
    (board, shc, usb, one.in_backlash)
}

#[test]
fn the_motor_shaft_turns_as_pos_plus_the_position_in_the_backlash() {
    // Axis.hpp:181-211: a step of the motor moves `pos` or the position in the backlash
    // (`backlash_movedSteps`), one or the other, by one, the way the step goes. Through a
    // reversal of both axes (ρ = 2, as in `rate_offset.rs`), sampled every 5 ms on the USB port:
    // while each axis traverses its backlash, `pos` stands still and the motor turns by the whole
    // backlash; all along, the motor's count stays at a constant distance from `pos` plus the
    // position in the backlash: at rest exactly, and while the axis moves within the step under
    // way, either way (the pulse rises half a step interval after `move`, Timer.cpp:342-351).
    let (board, mut shc, mut usb, backlash) = backlash_board();
    assert_eq!(
        backlash, 1333,
        "300″ at 16 microsteps: ⌊300 × 5 760 000 / 1 296 000⌋"
    );
    let first = AXES.map(|axis| Shaft::read(&board, &mut usb, axis));
    assert_eq!(set(&mut shc, ":SXRr,0000000000000040#"), b'1');

    let mut gaps = first.map(|s| (s.gap(), s.gap()));
    let mut traversal: [Option<(Shaft, Shaft)>; 2] = [None, None];
    for _ in 0..600 {
        board.advance(Duration::from_millis(5)).unwrap();
        for (k, axis) in AXES.into_iter().enumerate() {
            let s = Shaft::read(&board, &mut usb, axis);
            gaps[k] = (gaps[k].0.min(s.gap()), gaps[k].1.max(s.gap()));
            if int(&mut usb, &format!(":GXDB{k}#")) == 1 {
                let t = traversal[k].get_or_insert((s, s));
                t.1 = s;
            }
        }
    }
    for (k, axis) in AXES.into_iter().enumerate() {
        let (from, to) = traversal[k].expect("each axis traverses its backlash");
        assert_eq!(
            from.pos, to.pos,
            "{axis:?}: pos stands still in the backlash"
        );
        assert!(
            (to.count - from.count).abs() >= backlash - 20,
            "{axis:?}: the motor turns by the backlash: {from:?} {to:?}"
        );
    }
    // Axis 1 gave its backlash back, axis 2 took it up, and both moved on.
    let last = AXES.map(|axis| Shaft::read(&board, &mut usb, axis));
    assert_eq!((last[0].in_backlash, last[1].in_backlash), (0, backlash));
    assert!(last[0].pos < first[0].pos && last[1].pos > first[1].pos);

    // At rest, exactly.
    assert_eq!(set(&mut usb, ":Td#"), b'1');
    board.advance(Duration::from_secs(1)).unwrap();
    for (k, axis) in AXES.into_iter().enumerate() {
        let rest = Shaft::read(&board, &mut usb, axis).gap();
        assert_eq!(
            Shaft::read(&board, &mut usb, axis).gap(),
            rest,
            "{axis:?} at rest"
        );
        assert!(
            rest - gaps[k].0 <= 1 && gaps[k].1 - rest <= 1,
            "{axis:?}: count − (pos + backlash) within a step of {rest}: {:?}",
            gaps[k]
        );
    }
}

#[test]
fn a_backlash_write_or_a_reversing_guide_pulse_moves_the_backlash_position_without_a_step() {
    // Two rewrites of the position in the backlash that no step makes, beside those of `pos`:
    // - a guide pulse (`:Mg…#`, or ST4) moves its axis with the backlash compensation off,
    //   `move(!isGuidingStar())` (Timer.cpp:342, 382; MountGuiding.cpp:13): an axis it reverses
    //   puts its backlash position at the other end at once, without traversing it
    //   (Axis.hpp:181-211), and traverses it again when tracking resumes the old way;
    // - `:SXMB{R,D},<″>#` sets the position in the backlash to 0 (Axis.hpp:212-217;
    //   Command_SX.cpp:549-569), as `updateRatios` does (MountQueriesTracking.cpp:419-420, 430-431).
    // Each time, `pos` plus the position in the backlash leaves the motor's count by the backlash
    // position it dropped. Both frames are another client's (§ 8): Cyclops sees them only by this
    // jump.
    let (board, _shc, mut usb, backlash) = backlash_board();
    assert_eq!(set(&mut usb, ":Td#"), b'1');
    board.advance(Duration::from_millis(500)).unwrap();
    let rest = Shaft::read(&board, &mut usb, Axis::One);
    assert_eq!(
        rest.in_backlash, backlash,
        "axis 1 rests against its positive side"
    );

    // A pulse east: axis 1 backwards (Command_M.cpp:99-109), 2 s at the guide rate.
    assert_eq!(
        ask(&mut usb, b":Mge2000#", false, QUIET),
        None,
        ":Mg answers nothing"
    );
    board.advance(Duration::from_millis(50)).unwrap();
    let pulsed = Shaft::read(&board, &mut usb, Axis::One);
    assert_eq!(pulsed.in_backlash, 0, "the other end at once");
    assert!(pulsed.pos < rest.pos, "pos moves at the first step");
    board.advance(Duration::from_secs(3)).unwrap();
    let after = Shaft::read(&board, &mut usb, Axis::One);
    assert_eq!(gxas(&mut usb).guiding_state(), 0, "the pulse is over");
    assert_eq!(
        after.count - rest.count,
        after.pos - rest.pos,
        "the motor turned by what pos moved, not one step into the backlash"
    );
    assert_eq!(
        after.gap() - rest.gap(),
        backlash,
        "the angle lost the backlash"
    );

    // Tracking resumes the positive way: the backlash is traversed again, pos still.
    assert_eq!(set(&mut usb, ":Te#"), b'1');
    board.advance(Duration::from_millis(500)).unwrap();
    let again = Shaft::read(&board, &mut usb, Axis::One);
    assert_eq!(again.pos, after.pos);
    assert!(again.in_backlash > 400);
    assert!(
        (again.gap() - after.gap()).abs() <= 1,
        "the angle follows the shaft again"
    );
    board.advance(Duration::from_secs(2)).unwrap();
    let taken = Shaft::read(&board, &mut usb, Axis::One);
    assert_eq!(taken.in_backlash, backlash);

    // `:SXMBR,200#` while tracking: the position in the backlash is 0, the motor has not moved.
    let before = Shaft::read(&board, &mut usb, Axis::One);
    assert_eq!(set(&mut usb, ":SXMBR,200#"), b'1');
    let written = Shaft::read(&board, &mut usb, Axis::One);
    assert_eq!(written.in_backlash, 0);
    assert!((written.count - before.count).abs() <= 1, "no step");
    assert!((written.gap() - before.gap() - backlash).abs() <= 1);
    // And the new backlash, ⌊200 × 4.444…⌋ steps, is traversed again.
    board.advance(Duration::from_secs(2)).unwrap();
    assert_eq!(Shaft::read(&board, &mut usb, Axis::One).in_backlash, 888);
}

#[test]
fn a_sync_rewrites_pos_and_the_consigne_without_a_step() {
    // A sync puts the axes at the angles of the synced position (MountAxes.cpp:82-104 through
    // Command_C.cpp:9-57); a sync at home (`syncAtHome`, MountParkHomeController.cpp:281-307) at
    // home's. `pos` and the consigne jump; the motor does not turn. Three of them: `:CM#`, sent by
    // Cyclops on the hand-controller port; `:hF#` (Command_h.cpp:12-17), another client's on the
    // USB port; and `:A0,r4#`, of Cyclops's closed set, which syncs at home itself
    // (Command_A.cpp:165). Read just before and just after, on the USB port: the jump of `pos`
    // plus the position in the backlash is the jump of `pos`, and no step explains it.
    let (board, mut shc, mut usb) = quiet_board();
    track_at(&mut shc, 1.0, 30.0);
    board.advance(Duration::from_secs(2)).unwrap();

    let snap = |board: &Board, usb: &mut Link| AXES.map(|axis| Shaft::read(board, usb, axis));
    let check = |what: &str, before: [Shaft; 2], after: [Shaft; 2], steps_bound: i64| {
        for k in 0..2 {
            let (b, a) = (before[k], after[k]);
            let turned = a.count - b.count;
            assert!(
                turned.abs() <= steps_bound,
                "{what}, axis {k}: {turned} steps"
            );
            assert!(
                (a.angle() - b.angle() - turned).abs() > 10_000 || a.pos == b.pos,
                "{what}, axis {k}: {b:?} → {a:?}"
            );
            assert!(
                ((a.consigne - b.consigne) - (a.pos - b.pos)).abs() <= steps_bound + 2,
                "{what}, axis {k}: the consigne jumps with pos: {b:?} → {a:?}"
            );
        }
        assert!(
            (0..2).any(|k| (after[k].pos - before[k].pos).abs() > 10_000),
            "{what}: pos jumps"
        );
    };

    // `:CM#` on another position: the frames of § 6.2 take some 15 ms of line, a step or two of
    // tracking.
    let before = snap(&board, &mut usb);
    let lst = gxas(&mut shc).lst_hours();
    let before_gxas = board.now();
    assert_eq!(sync_at(&mut shc, lst, -2.0, 50.0).unwrap(), b"N/A#");
    assert!(board.now() - before_gxas < Duration::from_millis(100));
    let after = snap(&board, &mut usb);
    check(":CM#", before, after, 8);

    // `:hF#`: at home, tracking stopped, at once.
    board.advance(Duration::from_secs(1)).unwrap();
    let before = snap(&board, &mut usb);
    assert_eq!(set(&mut usb, ":hF#"), b'1');
    let home = snap(&board, &mut usb);
    check(":hF#", before, home, 1);
    assert!(!gxas(&mut usb).tracking());

    // `:A0,r4#`, away from home again.
    track_at(&mut shc, 1.0, 30.0);
    board.advance(Duration::from_secs(1)).unwrap();
    let before = snap(&board, &mut usb);
    assert_eq!(set(&mut shc, ":A0,r4#"), b'1');
    let after = snap(&board, &mut usb);
    check(":A0,r4#", before, after, 2);
    for k in 0..2 {
        assert!(
            (after[k].pos - home[k].pos).abs() <= 2,
            "axis {k}: home's pos again"
        );
    }
}

// --- The board's time --------------------------------------------------------------------------

/// The instant `:GSL#` changes next, to within a loop turn, and its value then.
fn next_lst_change(board: &Board, usb: &mut Link) -> (Duration, f64) {
    let from = num(usb, ":GSL#");
    loop {
        board.advance(Duration::from_micros(20)).unwrap();
        let v = num(usb, ":GSL#");
        if v != from {
            return (board.now(), v);
        }
    }
}

#[test]
fn gsl_advances_one_tick_at_a_time_and_gf_gives_the_period_of_the_tick() {
    // `:GSL#` prints the board's sidereal time in hours to 1e-6 (Command_G.cpp:218-222), from
    // `m_lst`, a count of hundredths of a sidereal second that the sidereal interrupt advances
    // (TelTimer.hpp:9, 125-132; Timer.cpp:261-263): a tick is 1/360 000 h, 2.78e-6 h, which the
    // reading resolves. `:Gf#` prints the period the board asks of that timer for a sidereal
    // second, in µs, rounded (Command_G.cpp:134-142; Timer.cpp:5, 36-41): 997 270 for the nominal
    // 997 269.5625 (Mount.cpp:66). The fake mount's timer runs at a whole number of bus cycles,
    // 9972.6875 µs where 9972.695625 is asked (README.md, « Time »): the tick measured over
    // 1000 s is that one, within the loop turn that serves the reads.
    let (board, _shc, mut usb) = quiet_board();
    let gf = int(&mut usb, ":Gf#");
    assert_eq!(gf, 997_270);
    let tick_h = 1.0 / 360_000.0;

    // Tick by tick, half a second: each change is one tick.
    let (mut at, mut v) = next_lst_change(&board, &mut usb);
    for _ in 0..50 {
        let (t, w) = next_lst_change(&board, &mut usb);
        let ticks = (w - v) / tick_h;
        assert!((0.5..1.5).contains(&ticks), "{v} → {w}: {ticks} ticks");
        let gap = (t - at).as_secs_f64() * 1e6;
        assert!((9_772.0..10_173.0).contains(&gap), "{gap} µs");
        (at, v) = (t, w);
    }

    // Over 1000 s: the period, against `:Gf#` and against the fake mount's timer.
    let (t0, v0) = next_lst_change(&board, &mut usb);
    board.advance(Duration::from_secs(1000)).unwrap();
    let (t1, v1) = next_lst_change(&board, &mut usb);
    let n = ((v1 - v0).rem_euclid(24.0) / tick_h).round();
    assert!(n > 100_000.0, "{n} ticks");
    let period_us = (t1 - t0).as_secs_f64() * 1e6 / n;
    let asked_us = gf as f64 * 0.01;
    assert!(
        ((period_us - asked_us) / asked_us).abs() < 2e-6,
        "{period_us} µs per tick, :Gf# says {asked_us}"
    );
    assert!(
        ((period_us - FAKE_TICK_US) / FAKE_TICK_US).abs() < 3e-7,
        "{period_us} µs per tick"
    );
}

#[test]
fn gxdw1_and_gxdw3_count_the_missed_ticks_and_reading_them_resets_nothing() {
    // TelTimer.hpp:135-154: at each loop turn, the ticks elapsed since the turn before; beyond
    // one, the others are missed (`m_missedTicks`, `:GXDW1#`), and the largest count seen is kept
    // (`m_peakGap`, `:GXDW3#`), Command_GX.cpp:520-532. A loop held 3 s (a focuser command holds
    // it 500 ms, contract § 2.2) misses some 300 ticks at once. Reading them
    // twice gives the same values: only `:GXDW2#` and `:GXDW4#` reset them, and `:GXDW#` the
    // worst loop time (Command_GX.cpp:512-541), none of which is in the set.
    let (board, mut shc, _usb) = quiet_board();
    let (missed, peak) = (int(&mut shc, ":GXDW1#"), int(&mut shc, ":GXDW3#"));
    assert!(missed > 0, "the board's setup missed ticks: {missed}");
    board.advance(Duration::from_secs(1)).unwrap();
    assert_eq!(
        (int(&mut shc, ":GXDW1#"), int(&mut shc, ":GXDW3#")),
        (missed, peak),
        "a free loop misses none, and reading resets nothing"
    );

    board.hold_loop(Duration::from_secs(3)).unwrap();
    board.advance(Duration::from_millis(3100)).unwrap();
    let ticks = 3.0e6 / FAKE_TICK_US; // the ticks of the 3 s held
    let (m1, p1) = (int(&mut shc, ":GXDW1#"), int(&mut shc, ":GXDW3#"));
    assert!(
        ((m1 - missed) as f64 - (ticks - 1.0)).abs() <= 1.5,
        "{missed} → {m1}"
    );
    assert!(
        (p1 as f64 - ticks).abs() <= 1.5 && p1 > peak,
        "{peak} → {p1}"
    );
    assert_eq!(
        (int(&mut shc, ":GXDW1#"), int(&mut shc, ":GXDW3#")),
        (m1, p1)
    );
}

// --- The hardware and the configuration --------------------------------------------------------

#[test]
fn gvb_answers_axisdriver_3_and_gvb_the_board_240_the_fake_mount_is_built_with() {
    // `:GVb#` prints `AxisDriver`, `:GVB#` `VERSION` (Command_G.cpp:259-260): compile-time
    // constants. The fake mount compiles the firmware as it comes, VERSION 240 (FirmwareDef.h:6-7)
    // and `AxisDriver` left to its default for that board, 3 (Pins.TeenAstro.h:96-100): the
    // TMC5160 in the driver enum (libraries/TeenAstroStepper/TeenAstroStepper.h:8-11). Both
    // answer the same on either port, and the same after a restart.
    let (board, mut shc, mut usb) = quiet_board();
    for link in [&mut shc, &mut usb] {
        assert_eq!(text(link, ":GVb#"), "3#");
        assert_eq!(text(link, ":GVB#"), "240#");
    }
    board.restart(Duration::from_secs(1)).unwrap();
    board.advance(Duration::from_secs(6)).unwrap();
    let _ = shc.read_now();
    assert_eq!(text(&mut shc, ":GVb#"), "3#");
    assert_eq!(text(&mut shc, ":GVB#"), "240#");
}

fn u16_at(raw: &[u8], at: usize) -> i64 {
    i64::from(u16::from_le_bytes([raw[at], raw[at + 1]]))
}

fn u32_at(raw: &[u8], at: usize) -> i64 {
    i64::from(u32::from_le_bytes(raw[at..at + 4].try_into().unwrap()))
}

#[test]
fn gxcs_carries_the_backlash_in_arc_seconds_and_its_rate_in_times_sidereal_not_in_steps() {
    // `:GXCS#` packs each motor's gear, steps per rotation, backlash, backlash rate and microstep
    // exponent (Command_GX.cpp:946-960, 961-973), the same fields the single reads give
    // (`:GXM{G,S,B,b,M}{R,D}#`, Command_GX.cpp:756-794). The firmware's own comment says the
    // backlash in steps and its rate in steps a second (Command_GX.cpp:883-884): the code packs
    // `backlashAmount`, in arc seconds of the axis (0 to 999, EEPROM.cpp:549-560), and
    // `backlashRate`, in times sidereal (16 to 64, Command_SX.cpp:576): the backlash in steps is
    // ⌊arc seconds × steps per arc second⌋ (Axis.hpp:212-217), and it is traversed at the rate
    // times the sidereal step rate (Axis.hpp:218-221).
    let (board, mut shc, mut usb) = quiet_board();
    assert_eq!(set(&mut usb, ":SXMBR,300#"), b'1');
    assert_eq!(set(&mut usb, ":SXMbR,32#"), b'1');
    let raw = gxcs_bytes(&text(&mut shc, ":GXCS#"));
    for (base, axis) in [(0, 'R'), (16, 'D')] {
        assert_eq!(
            u32_at(&raw, base),
            int(&mut shc, &format!(":GXMG{axis}#")),
            "gear"
        );
        assert_eq!(
            u16_at(&raw, base + 4),
            int(&mut shc, &format!(":GXMS{axis}#"))
        );
        assert_eq!(
            u16_at(&raw, base + 6),
            int(&mut shc, &format!(":GXMB{axis}#"))
        );
        assert_eq!(
            u16_at(&raw, base + 8),
            int(&mut shc, &format!(":GXMb{axis}#"))
        );
        assert_eq!(
            i64::from(raw[base + 14]),
            int(&mut shc, &format!(":GXMM{axis}#"))
        );
    }
    assert_eq!((u16_at(&raw, 6), u16_at(&raw, 8)), (300, 32));
    assert_eq!(
        (u16_at(&raw, 22), u16_at(&raw, 24)),
        (0, 16),
        "axis 2 as it came"
    );

    // The steps per rotation the configuration gives: gear / 1000 × steps × 2^micro.
    let steps_per_rot = u32_at(&raw, 0) as f64 / 1000.0
        * u16_at(&raw, 4) as f64
        * f64::powi(2.0, i32::from(raw[14]));
    assert_eq!(steps_per_rot, 5_760_000.0, "the defaults: 1800, 200, 2^4");
    let backlash = (300.0 * steps_per_rot / 1_296_000.0).floor() as i64;

    // Tracking starts axis 1 the positive way: it takes its backlash up, from 0, pos still.
    track_at(&mut shc, 1.0, 30.0);
    let sidereal_rate = 1e6 / num(&mut usb, ":GXDP6#"); // steps a second at sidereal rate
    let mut samples = Vec::new();
    while samples.len() < 2 {
        board.advance(Duration::from_millis(50)).unwrap();
        let s = Shaft::read(&board, &mut usb, Axis::One);
        if (200..=1000).contains(&s.in_backlash) {
            samples.push((board.now(), s.in_backlash));
        }
    }
    let rate = (samples[1].1 - samples[0].1) as f64 / (samples[1].0 - samples[0].0).as_secs_f64();
    assert!(
        (rate / (32.0 * sidereal_rate) - 1.0).abs() < 0.03,
        "{rate} steps/s for 32 × {sidereal_rate}"
    );
    board.advance(Duration::from_secs(2)).unwrap();
    assert_eq!(
        Shaft::read(&board, &mut usb, Axis::One).in_backlash,
        backlash
    );
    assert_eq!(backlash, 1333);
}

#[test]
fn gxre_and_gxrf_read_back_the_stored_drift_and_change_no_rate() {
    // `:GXRe#`, `:GXRf#` print the drift rates `:SXRe`, `:SXRf` store (Command_GX.cpp:638-643;
    // Command_SX.cpp:324-341), in 1e-4, which `:TT#` applies (Command_T.cpp:53-58). Reading them
    // changes no axis rate.
    let (board, mut shc, mut usb) = quiet_board();
    assert_eq!(
        (text(&mut shc, ":GXRe#"), text(&mut shc, ":GXRf#")),
        ("0#".into(), "0#".into())
    );
    track_at(&mut shc, 1.0, 30.0);
    board.advance(Duration::from_secs(2)).unwrap();
    assert_eq!(set(&mut usb, ":SXRe,1234#"), b'1');
    assert_eq!(set(&mut usb, ":SXRf,-567#"), b'1');
    let rates = (num(&mut usb, ":GXDR1#"), num(&mut usb, ":GXDR2#"));
    assert_eq!(text(&mut shc, ":GXRe#"), "1234#");
    assert_eq!(text(&mut shc, ":GXRf#"), "-567#");
    assert_eq!((num(&mut usb, ":GXDR1#"), num(&mut usb, ":GXDR2#")), rates);
}

// --- The model ---------------------------------------------------------------------------------

/// `:Sz`/`:Sa` in the canonical form of contract § 4.11, then `:MA#`, as `opm.rs` does.
fn ma(shc: &mut Link, alt: f64, az: f64) -> u8 {
    let dm = |v: f64| {
        let m = (v * 60.0).round() as u32;
        (m / 60, m % 60)
    };
    let (d, m) = dm(az);
    assert_eq!(set(shc, &format!(":Sz{d:03}*{m:02}:00#")), b'1');
    let (d, m) = dm(alt);
    assert_eq!(set(shc, &format!(":Sa+{d:02}*{m:02}:00#")), b'1');
    set(shc, ":MA#")
}

/// Poses the target, as § 6.2 does.
fn pose(shc: &mut Link, ra_deg: f64, dec_deg: f64) {
    assert_eq!(
        ask(shc, &srl(ra_deg.rem_euclid(360.0)), true, QUIET),
        Some(b"1".to_vec())
    );
    assert_eq!(ask(shc, &sdl(dec_deg), true, QUIET), Some(b"1".to_vec()));
}

/// The points of the session (alt, az), and the error of each resolution, as `opm.rs`'s.
const POINTS: [(f64, f64, f64); 4] = [
    (45.0, 100.0, 0.0),
    (60.0, 190.0, 0.05),
    (35.0, 280.0, -0.03),
    (55.0, 10.0, 0.04),
];

#[test]
fn the_model_reads_give_t_to_six_decimals_the_head_and_each_retained_star() {
    // A closed `:A0,r4#` session, as OPM builds it (`opm.rs`, contract § 6.6). Then:
    // - `:GXA0#` to `:GXA8#`, T row by row through a `float`, printed to six decimals
    //   (Command_GX.cpp:266-279): a rotation, its rows orthonormal to that resolution;
    // - `:GXAc#`, `:GXAp#`, `:GXAi#`, the head in arc seconds (Command_GX.cpp:284-297);
    // - `:GXAo,<n>#` for each star the fit kept (Command_GX.cpp:306-322): four numbers in degrees,
    //   the second the height of the star, near the point it was taken at; `#` alone for a star
    //   not kept, and for a form other than `,<1-9>`.
    let (board, mut shc, _usb) = quiet_board();
    let (alt, az, _) = POINTS[0];
    assert_eq!(ma(&mut shc, alt, az), b'0');
    let g = wait_goto_end(&board, &mut shc, Duration::from_secs(300));
    let ha_h = g.lst_hours() - g.ra_hours();
    let dec = g.dec_deg();
    assert_eq!(set(&mut shc, ":A0,r4#"), b'1');
    let lst = gxas(&mut shc).lst_hours();
    pose(&mut shc, (lst - ha_h) * 15.0, dec);
    assert_eq!(set(&mut shc, ":A1#"), b'1');
    for (k, &(alt, az, err)) in POINTS.iter().enumerate().skip(1) {
        assert_eq!(ma(&mut shc, alt, az), b'0');
        let g = wait_goto_end(&board, &mut shc, Duration::from_secs(300));
        pose(&mut shc, g.ra_hours() * 15.0 + err, g.dec_deg() - 0.7 * err);
        assert_eq!(set(&mut shc, &format!(":A{}#", k + 1)), b'1');
    }
    let g = gxas(&mut shc);
    assert!(g.aligned() && g.align_phase() == 0);
    assert_eq!(text(&mut shc, ":GXAn#"), "4#");

    let t: Vec<f64> = (0..9)
        .map(|i| {
            let r = text(&mut shc, &format!(":GXA{i}#"));
            assert!(has_form(Form::F6, &r), "{r}");
            num(&mut shc, &format!(":GXA{i}#"))
        })
        .collect();
    assert!(
        t.iter().any(|&v| v != 0.0 && v.abs() != 1.0),
        "T is not the identity: {t:?}"
    );
    for i in 0..3 {
        for j in 0..3 {
            let dot: f64 = (0..3).map(|c| t[3 * i + c] * t[3 * j + c]).sum();
            let want = if i == j { 1.0 } else { 0.0 };
            assert!((dot - want).abs() < 1e-5, "rows {i}·{j} = {dot}");
        }
    }
    for f in [":GXAc#", ":GXAp#", ":GXAi#"] {
        let r = text(&mut shc, f);
        assert!(has_form(Form::F6, &r), "{f} {r}");
        assert!(r.trim_end_matches('#').parse::<f64>().unwrap().abs() <= 5.0 * 3600.0);
    }
    for (k, &(alt, _, _)) in POINTS.iter().enumerate() {
        let r = text(&mut shc, &format!(":GXAo,{}#", k + 1));
        assert!(has_form(Form::Star, &r) && r != "#", "star {}: {r}", k + 1);
        let v: Vec<f64> = r
            .trim_end_matches('#')
            .split(',')
            .map(|p| p.parse().unwrap())
            .collect();
        assert!(
            (v[1] - alt).abs() < 1.0,
            "star {}: height {} for {alt}",
            k + 1,
            v[1]
        );
    }
    for f in [":GXAo,5#", ":GXAo,9#", ":GXAo,0#", ":GXAo1#", ":GXAo,12#"] {
        assert_eq!(text(&mut shc, f), "#", "{f}");
    }
}
