// SOURCE: cyclops — 4_Firmware/fake-mount/tests/rate_offset.rs, what the rate offset does to the axes, on the firmware
// AUTHOR: engineer
// DATE: 2026-10-18 (the debug reads, now in the closed set: 2026-10-23, #202)
// STATUS: active
//
// The facts of `7_Docs/contrat-teenastro.md` §§ 4.9, 4.10 and § 10, points 18 to 20, on what a
// rate offset (`:SXRr`, `:SXRd`) does to the axes of an alt-az mount: the axis rates changed in
// the loop turn that reads the frame, recomputed once a sidereal second and constant between, the
// pointing moved with the sign and the scale the contract gives, clipped at ±16 times sidereal in
// silence, the backlash traversal and what follows it, the offset during a hand move, across a
// goto, and with tracking stopped. The contract marks each of them `[test name]` with the name of
// its test here. Where the firmware and the contract disagree, the firmware is right, and the
// contract is what changes (`tests/findings.rs`).
//
// **The debug reads.** `:GXDR<n>#` (axis rates), `:GXDP<n>#` (axis positions and targets) and
// `:GXDB<n>#` (backlash) are debug reads of the firmware (`Command_GX.cpp:453-510`). Since #202,
// `:GXDR1#` to `:GXDR6#`, `:GXDP0#` to `:GXDP5#` and `:GXDB0#` to `:GXDB3#` are in the closed set
// of the contract (§ 3.1), and the liaison will send them with the operations that use them;
// `:GXDP6#`, `:GXDP7#` are not. These tests send them on the USB port, as another client would,
// to see the axes at the instant without taking Cyclops's line. Cyclops's frames (`:SXR…`,
// `:GXAS#`, the sync, the goto) go on the hand-controller port.

mod common;

use std::time::Duration;

use common::*;
use cyclops_fake_mount::{Board, Link, Port};

/// An alt-az board, past the 10 s of grace that follow power-on (as in `findings.rs`).
fn quiet_board() -> (Board, Link, Link) {
    let board = altaz_board();
    board.advance(Duration::from_secs(15)).unwrap();
    let shc = board.link(Port::Shc);
    let usb = board.link(Port::Usb);
    (board, shc, usb)
}

/// One sidereal second, on the board: 100 ticks of the sidereal timer, whose period on the
/// Teensy 3.2 is 9972.6875 µs (`README.md`, « Time »).
const SIDEREAL_SECOND: Duration = Duration::from_nanos(997_268_750);

/// The value Cyclops's canonical form carries (contract § 4.9): byte 0 at 0xff if non-zero.
fn canonical(v: f64) -> f64 {
    if v == 0.0 {
        0.0
    } else {
        f64::from_bits(v.to_bits() | 0xff)
    }
}

/// `:SXRr,<hex16>#` or `:SXRd,<hex16>#` in canonical form; returns its one-character reply.
fn sxr(shc: &mut Link, axis: char, v: f64) -> Option<u8> {
    let hex: String = canonical(v)
        .to_le_bytes()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    ask(shc, format!(":SXR{axis},{hex}#").as_bytes(), true, QUIET).map(|r| r[0])
}

/// Poses ρ and δ, as the liaison does (contract § 6.4, step 2), each answered `1`.
fn pose(shc: &mut Link, rho: f64, delta: f64) {
    assert_eq!(sxr(shc, 'r', rho), Some(b'1'), ":SXRr");
    assert_eq!(
        sxr(shc, 'd', delta),
        Some(b'1'),
        ":SXRd, on an alt-az mount"
    );
}

/// A debug read on the USB port (see the head of this file), as a number.
fn debug(usb: &mut Link, frame: &str) -> f64 {
    let reply = ask(usb, frame.as_bytes(), false, QUIET).unwrap_or_else(|| panic!("{frame}"));
    let text = String::from_utf8(reply).unwrap();
    text.trim_end_matches('#')
        .parse()
        .unwrap_or_else(|e| panic!("{frame} {text}: {e}"))
}

/// The requested rates of axes 1 and 2 (`:GXDR1#`, `:GXDR2#`), multiples of sidereal.
fn requested(usb: &mut Link) -> (f64, f64) {
    (debug(usb, ":GXDR1#"), debug(usb, ":GXDR2#"))
}

/// The rates the axes run at (`:GXDR3#`, `:GXDR4#`), and their tracking steps per tick
/// (`:GXDR5#`, `:GXDR6#`).
fn current(usb: &mut Link) -> (f64, f64) {
    (debug(usb, ":GXDR3#"), debug(usb, ":GXDR4#"))
}
fn fstep(usb: &mut Link) -> (f64, f64) {
    (debug(usb, ":GXDR5#"), debug(usb, ":GXDR6#"))
}

/// The counted position (`:GXDP0#`, `:GXDP1#`) and the target, the consigne (`:GXDP2#`,
/// `:GXDP3#`), of axis `axis` (0 or 1), in steps.
fn pos(usb: &mut Link, axis: usize) -> i64 {
    debug(usb, &format!(":GXDP{axis}#")) as i64
}
fn consigne(usb: &mut Link, axis: usize) -> i64 {
    debug(usb, &format!(":GXDP{}#", axis + 2)) as i64
}

/// Whether axis `axis` is traversing its backlash (`:GXDB0#`, `:GXDB1#`), and how many of its
/// backlash steps are taken up (`:GXDB2#`, `:GXDB3#`).
fn traversing(usb: &mut Link, axis: usize) -> bool {
    debug(usb, &format!(":GXDB{axis}#")) != 0.0
}
fn backlash_steps(usb: &mut Link, axis: usize) -> i64 {
    debug(usb, &format!(":GXDB{}#", axis + 2)) as i64
}

/// Syncs on hour angle `ha_hours` (east negative) and declination `dec`, which starts tracking
/// (contract § 4.7).
fn track_at(shc: &mut Link, ha_hours: f64, dec: f64) {
    let lst = gxas(shc).lst_hours();
    assert_eq!(sync_at(shc, lst, ha_hours, dec).unwrap(), b"N/A#");
    assert!(gxas(shc).tracking());
}

/// `a` within `rel` of `b`, relatively.
fn near(a: f64, b: f64, rel: f64) -> bool {
    (a - b).abs() <= rel * b.abs()
}

// --- § 4.9, § 4.10, § 10 point 18: the effect at once ------------------------------------------

#[test]
fn sxr_changes_the_axis_rates_in_the_loop_turn_that_reads_it() {
    // `:SXRr` and `:SXRd` call computeTrackingRate(true) themselves (Command_SX.cpp:290-292,
    // 314-316), which applies the rates (MountQueriesTracking.cpp:191-192; MountAxes.cpp:23-31).
    // The periodic recomputation runs once a sidereal second (MountQueriesTracking.cpp:363-364).
    // The frames below fall at instants spread over the sidereal second (1.2 s apart), and the
    // rates are read within 2 ms of each reply: had the frame waited for the periodic recomputation, nearly every read
    // would show the rates before it. Every read shows the new ones.
    let (board, mut shc, mut usb) = quiet_board();
    track_at(&mut shc, 1.0, 30.0);
    board.advance(Duration::from_secs(2)).unwrap();
    let base = requested(&mut usb);
    let base_step = fstep(&mut usb);

    for (k, rho) in [0.5, 0.25, 0.5, 0.75, 0.25, 0.5, 0.75, 0.5, 0.25, 0.5]
        .into_iter()
        .enumerate()
    {
        board.advance(Duration::from_millis(97)).unwrap();
        assert_eq!(sxr(&mut shc, 'r', rho), Some(b'1'));
        let sent = board.now(); // the reply has come: the frame was read in the turn before
        let (r1, r2) = requested(&mut usb);
        let (c1, c2) = current(&mut usb);
        assert!(board.now() - sent < Duration::from_millis(2));
        assert_eq!((c1, c2), (r1, r2), "applied at once: the axes run at them");
        // On an alt-az mount the axis rates scale with the rate in hour angle, 1 − ρ, to the
        // second order of the finite difference (MountQueriesTracking.cpp:146, 163-167).
        let scale = 1.0 - rho;
        let (f1, f2) = fstep(&mut usb);
        assert!(
            near(f1, base_step.0 * scale, 0.01),
            "{k}: the tracking step of axis 1"
        );
        assert!(
            near(f2, base_step.1 * scale, 0.01),
            "{k}: the tracking step of axis 2"
        );
        assert!(
            near(r1, base.0 * scale, 0.01),
            "{k}: ρ {rho}: {r1}, from {}",
            base.0
        );
        assert!(
            near(r2, base.1 * scale, 0.01),
            "{k}: ρ {rho}: {r2}, from {}",
            base.1
        );
        // And it is the rate the next periodic recomputation keeps.
        board.advance(Duration::from_millis(1100)).unwrap();
        let (n1, _) = requested(&mut usb);
        assert!((n1 - r1).abs() < 2e-3, "{k}: {r1} then {n1}");
    }

    // `:SXRd` answers `1` on an alt-az mount (TC_BOTH, EEPROM.cpp:246-249), and acts the same way.
    let before = requested(&mut usb);
    for (k, delta) in [10.0, -10.0, 10.0, -10.0, 5.0].into_iter().enumerate() {
        board.advance(Duration::from_millis(211)).unwrap();
        let prev = requested(&mut usb);
        assert_eq!(sxr(&mut shc, 'd', delta), Some(b'1'));
        let sent = board.now();
        let (r1, r2) = requested(&mut usb);
        assert!(board.now() - sent < Duration::from_millis(2));
        assert_eq!(current(&mut usb), (r1, r2));
        assert!(
            (r1 - prev.0).abs() + (r2 - prev.1).abs() > 0.1,
            "{k}: δ {delta}: {prev:?} → {r1} {r2}"
        );
    }
    assert_ne!(requested(&mut usb), before);
}

#[test]
fn the_offset_moves_the_pointing_with_the_sign_and_the_scale_of_the_contract() {
    // Contract § 4.9: ρ in seconds of RA per sidereal second, ρ > 0 towards growing RA; § 4.10: δ
    // in arc seconds per sidereal second, δ > 0 towards growing Dec. Over 100 s, the pointing
    // `:GXAS#` reports moves at ρ and δ to 0.1 %: tight enough to tell the sidereal second from
    // the second of time, 0.27 % apart.
    let (board, mut shc, _usb) = quiet_board();
    track_at(&mut shc, 1.0, 30.0);
    board.advance(Duration::from_secs(2)).unwrap();
    for (rho, delta) in [(0.5, 0.0), (-0.5, 0.0), (0.0, 10.0), (0.0, -10.0)] {
        pose(&mut shc, rho, delta);
        let a = gxas(&mut shc);
        let t0 = board.now();
        board.advance(Duration::from_secs(100)).unwrap();
        let b = gxas(&mut shc);
        let sidereal_s = (board.now() - t0).as_secs_f64() / SIDEREAL_SECOND.as_secs_f64();
        let ra_rate = (b.ra_hours() - a.ra_hours()) * 3600.0 / sidereal_s;
        let dec_rate = (b.dec_deg() - a.dec_deg()) * 3600.0 / sidereal_s;
        if rho != 0.0 {
            assert!(
                near(ra_rate, rho, 1e-3),
                "ρ {rho}: {ra_rate} s of RA per sidereal s"
            );
            assert!(dec_rate.abs() < 0.01, "ρ {rho}: Dec {dec_rate}″/s");
        } else {
            assert!(
                near(dec_rate, delta, 1e-3),
                "δ {delta}: {dec_rate}″ per sidereal s"
            );
            assert!(ra_rate.abs() < 1e-3, "δ {delta}: RA {ra_rate} s/s");
        }
        pose(&mut shc, 0.0, 0.0);
    }
}

// --- § 4.9: once a sidereal second, constant between --------------------------------------------

#[test]
fn the_axis_rates_are_recomputed_once_a_sidereal_second_and_constant_between() {
    // MountQueriesTracking.cpp:363-364: computeTrackingRate(true) at phase 0 of the sidereal
    // clock, modulo SIDEREAL_PHASE_MOD = 100 ticks (Application.cpp:39, 221). On an alt-az mount
    // the rates change with the position: each recomputation changes them, and nothing else does.
    let (board, mut shc, mut usb) = quiet_board();
    track_at(&mut shc, 1.0, 30.0);
    pose(&mut shc, 0.25, 3.0);
    board.advance(Duration::from_millis(300)).unwrap();

    let step = Duration::from_millis(2);
    let mut last = (current(&mut usb), fstep(&mut usb));
    let mut changes = Vec::new();
    let end = board.now() + Duration::from_millis(6500);
    while board.now() < end {
        board.advance(step).unwrap();
        let now = (current(&mut usb), fstep(&mut usb));
        assert_eq!(
            requested(&mut usb),
            now.0,
            "the requested rates are the applied ones"
        );
        if now != last {
            assert!(
                now.0.0 != last.0.0 || now.0.1 != last.0.1,
                "the tracking step changes with the rate, never alone"
            );
            changes.push(board.now());
            last = now;
        }
    }
    assert!(changes.len() >= 6, "{} recomputations", changes.len());
    for pair in changes.windows(2) {
        let gap = pair[1] - pair[0];
        assert!(
            gap.abs_diff(SIDEREAL_SECOND) <= 2 * step,
            "the rates held {gap:?} between two changes"
        );
    }
    let mean = (changes[changes.len() - 1] - changes[0]) / (changes.len() as u32 - 1);
    assert!(
        mean.abs_diff(SIDEREAL_SECOND) < Duration::from_micros(1500),
        "a sidereal second, not a second: {mean:?}"
    );
}

// --- § 4.9, § 10 point 19: the clipping --------------------------------------------------------

#[test]
fn near_the_zenith_an_axis_rate_is_clipped_at_16_in_silence() {
    // MountQueriesTracking.cpp:166-167. Half a degree from the zenith, the azimuth rate the
    // finite difference gives is far beyond 16 times sidereal: the axis runs at 16 exactly, while
    // the altitude rate, inside the bounds, goes on changing. Nothing says it: no error, tracking
    // on, and `:GXAS#` reads ρ and δ as posed (§ 4.9, « Relecture »; § 4.10).
    let (board, mut shc, mut usb) = quiet_board();
    track_at(&mut shc, -0.01, 44.5);
    let (rho, delta) = (0.1, 2.0);
    pose(&mut shc, rho, delta);
    let mut altitude_rates = Vec::new();
    for _ in 0..6 {
        board.advance(Duration::from_secs(10)).unwrap();
        let (r1, r2) = requested(&mut usb);
        assert_eq!(r1.abs(), 16.0, "azimuth clipped");
        assert_eq!(current(&mut usb).0, r1, "and the axis runs at it");
        assert!(r2.abs() < 16.0);
        altitude_rates.push(r2);
        let g = gxas(&mut shc);
        assert!(g.alt_deg() > 89.0, "{}", g.alt_deg());
        assert_eq!(g.error(), 0, "no error");
        assert!(g.tracking());
        assert_eq!(g.tracking_mode(), 3);
        let rho_c = canonical(rho);
        assert_eq!(
            g.rho().to_bits(),
            (1.0 - (1.0 - rho_c)).to_bits(),
            "ρ as posed"
        );
        assert_eq!(
            g.delta().to_bits(),
            canonical(delta).to_bits(),
            "δ as posed"
        );
    }
    assert!(altitude_rates.windows(2).all(|w| w[0] != w[1]));
}

// --- § 10 point 20: the backlash --------------------------------------------------------------

/// A board tracking at hour angle 1 h, Dec 30°, whose two axes have 300″ of backlash configured
/// (`:SXMBR,300#`, `:SXMBD,300#`, Command_SX.cpp:551-564), past the traversal that starting
/// tracking may cause. Returns the backlash of each axis in steps.
fn backlash_board() -> (Board, Link, Link, [i64; 2]) {
    let (board, mut shc, mut usb) = quiet_board();
    for frame in [":SXMBR,300#", ":SXMBD,300#"] {
        assert_eq!(
            ask(&mut usb, frame.as_bytes(), true, QUIET),
            Some(b"1".to_vec())
        );
    }
    track_at(&mut shc, 1.0, 30.0);
    board.advance(Duration::from_secs(4)).unwrap();
    assert!(!traversing(&mut usb, 0) && !traversing(&mut usb, 1));
    // Axis 1 runs positive, its backlash taken up; axis 2 negative, none taken up (Axis.hpp:181-211).
    let (r1, r2) = requested(&mut usb);
    assert!(r1 > 0.0 && r2 < 0.0);
    let steps = [backlash_steps(&mut usb, 0), backlash_steps(&mut usb, 1)];
    assert!(steps[0] > 1000 && steps[1] == 0, "{steps:?}");
    // The two axes have the same steps per second at sidereal rate (`:GXDP6#`, `:GXDP7#`), so the
    // same steps per arc second: 300″ is the same count of steps on both.
    assert_eq!(debug(&mut usb, ":GXDP6#"), debug(&mut usb, ":GXDP7#"));
    (board, shc, usb, [steps[0], steps[0]])
}

#[test]
fn during_a_backlash_traversal_the_axis_and_its_consigne_stand_still() {
    // A rate offset that reverses both axes: ρ = 2 puts the rate in hour angle at −1 (outside
    // Cyclops's bound, § 4.9; the board takes it). Each axis first takes up its backlash, in steps
    // that do not change its counted position (Axis.hpp:181-211), while its consigne, the
    // tracking target, does not move (MountQueriesTracking.cpp:352-355). Sampled every 20 ms.
    let (board, mut shc, mut usb, backlash) = backlash_board();
    assert_eq!(sxr(&mut shc, 'r', 2.0), Some(b'1'));
    let (r1, r2) = requested(&mut usb);
    assert!(r1 < 0.0 && r2 > 0.0, "both axes reverse");

    for axis in 0..2 {
        board.advance(Duration::from_millis(30)).unwrap();
        assert!(
            traversing(&mut usb, axis),
            "axis {axis} traverses its backlash"
        );
    }
    let frozen = [
        (pos(&mut usb, 0), consigne(&mut usb, 0)),
        (pos(&mut usb, 1), consigne(&mut usb, 1)),
    ];
    let mut taken = [backlash_steps(&mut usb, 0), backlash_steps(&mut usb, 1)];
    let mut done = [false; 2];
    let limit = board.now() + Duration::from_secs(5);
    while !(done[0] && done[1]) {
        assert!(board.now() < limit, "the traversals end");
        board.advance(Duration::from_millis(20)).unwrap();
        for axis in 0..2 {
            if done[axis] {
                continue;
            }
            if !traversing(&mut usb, axis) {
                done[axis] = true;
                continue;
            }
            let steps = backlash_steps(&mut usb, axis);
            assert_eq!(
                (pos(&mut usb, axis), consigne(&mut usb, axis)),
                frozen[axis],
                "axis {axis}: neither the counted position nor the consigne moves"
            );
            // Axis 1 gives its backlash back, axis 2 takes it up.
            if axis == 0 {
                assert!(steps < taken[0]);
            } else {
                assert!(steps > taken[1]);
            }
            taken[axis] = steps;
        }
    }
    assert_eq!(
        backlash_steps(&mut usb, 0),
        0,
        "axis 1: all of it given back"
    );
    assert_eq!(
        backlash_steps(&mut usb, 1),
        backlash[1],
        "axis 2: all of it taken up"
    );
    // Then the axes move again, the way the offset says.
    let moved = (pos(&mut usb, 0), pos(&mut usb, 1));
    board.advance(Duration::from_secs(1)).unwrap();
    assert!(pos(&mut usb, 0) < moved.0 && pos(&mut usb, 1) > moved.1);
}

#[test]
fn after_a_backlash_traversal_the_axis_catches_up_its_consigne_at_8_times_sidereal() {
    // Timer.cpp:207-225: tracking on and no goto, once the traversal is over, an axis that is not
    // at its consigne steps towards it at `takeupInterval`, the sidereal step interval over 8
    // (Axis.hpp:89-90). It catches up its consigne, nothing more: the consigne, frozen during
    // the traversal, has lost the path of the sky for that time, and nothing gives it back.
    //
    // In steady tracking there is little to catch up: the consigne froze with the axis.
    let (board, mut shc, mut usb, _) = backlash_board();
    assert_eq!(sxr(&mut shc, 'r', 2.0), Some(b'1'));
    board.advance(Duration::from_millis(30)).unwrap();
    while traversing(&mut usb, 0) {
        board.advance(Duration::from_millis(2)).unwrap();
    }
    // A few steps: what the consigne moves in a tick or two (`:GXDR5#`, 1.5 steps here).
    let gap = consigne(&mut usb, 0) - pos(&mut usb, 0);
    assert!(
        gap.abs() <= 4,
        "axis 1 at its consigne already: {gap} steps"
    );

    // The consigne moves ahead of the axis when the loop is held over the reversal (the 500 ms of
    // a focuser command, contract § 2.2): the frame is read, then the loop is held 3 s, and the
    // first turn after moves the consigne by 3 s of tracking at once
    // (MountQueriesTracking.cpp:353, `fstep × elapsed`), before the traversal starts.
    let (board, mut shc, mut usb, _) = backlash_board();
    let sidereal_step = debug(&mut usb, ":GXDP6#"); // µs between two steps at sidereal rate
    assert_eq!(sxr(&mut shc, 'r', 2.0), Some(b'1'));
    board.hold_loop(Duration::from_secs(3)).unwrap();
    board.advance(Duration::from_millis(3030)).unwrap();
    assert!(traversing(&mut usb, 0));
    while traversing(&mut usb, 0) {
        board.advance(Duration::from_millis(2)).unwrap();
    }
    let gap = consigne(&mut usb, 0) - pos(&mut usb, 0);
    assert!(gap < -300, "the consigne is {gap} steps ahead");

    // The catch-up: 8 times the sidereal step rate, measured while the gap is wide.
    let (t0, p0) = (board.now(), pos(&mut usb, 0));
    let (mut t1, mut p1) = (t0, p0);
    loop {
        board.advance(Duration::from_millis(20)).unwrap();
        let (t, p) = (board.now(), pos(&mut usb, 0));
        if (consigne(&mut usb, 0) - p).abs() < 50 {
            break;
        }
        (t1, p1) = (t, p);
    }
    let rate = (p0 - p1) as f64 / (t1 - t0).as_secs_f64(); // steps per second
    let expected = 8.0 * 1e6 / sidereal_step;
    assert!(near(rate, expected, 0.03), "{rate} steps/s for {expected}");
    // Then it is at its consigne, and follows it at the tracking rate.
    board.advance(Duration::from_secs(1)).unwrap();
    for _ in 0..10 {
        board.advance(Duration::from_millis(100)).unwrap();
        let gap = consigne(&mut usb, 0) - pos(&mut usb, 0);
        assert!(gap.abs() <= 4, "{gap}");
    }
}

// --- § 4.9: a hand move -----------------------------------------------------------------------

#[test]
fn a_hand_move_keeps_tracking_and_the_offset_on_the_moved_axis() {
    // `:Me#`, `:Mw#`, `:Mn#`, `:Ms#` move an axis in GuidingRecenter (Command_M.cpp:161-179;
    // MountMove.cpp:65-69); tracking steps are suspended only in GuidingAtRate
    // (MountQueriesTracking.cpp:349-355). Three boards, the same frames at the same instants:
    // tracking stopped, tracking with ρ = 0, tracking with ρ = 0.5. What tracking adds to the
    // moved axis's consigne during the move is the difference with the first board: its tracking
    // steps, and half as many with ρ = 0.5.
    for (axis, start, stop) in [
        (0, ":Me#", ":Qe#"),
        (0, ":Mw#", ":Qw#"),
        (1, ":Mn#", ":Qn#"),
        (1, ":Ms#", ":Qs#"),
    ] {
        let mut moved = Vec::new();
        let mut steps = Vec::new();
        for rho in [None, Some(0.0), Some(0.5)] {
            let (board, mut shc, mut usb) = quiet_board();
            track_at(&mut shc, 1.0, 30.0);
            board.advance(Duration::from_secs(2)).unwrap();
            // The same frames, of the same lengths, on every board: the move starts at the same
            // instant on all three.
            assert_eq!(sxr(&mut shc, 'r', rho.unwrap_or(0.0)), Some(b'1'));
            let tracking = if rho.is_some() { ":Te#" } else { ":Td#" };
            assert_eq!(
                ask(&mut shc, tracking.as_bytes(), true, QUIET),
                Some(b"1".to_vec())
            );
            let t0 = board.now();
            let c0 = consigne(&mut usb, axis);
            let f = if axis == 0 {
                fstep(&mut usb).0
            } else {
                fstep(&mut usb).1
            };
            assert_eq!(
                ask(&mut shc, start.as_bytes(), true, QUIET),
                None,
                "{start}"
            );
            board.advance(Duration::from_millis(500)).unwrap();
            let g = gxas(&mut shc);
            assert_eq!(g.guiding_state(), 3, "{start}: GuidingRecenter");
            assert_eq!(g.tracking(), rho.is_some());
            board.advance(Duration::from_millis(9500)).unwrap();
            assert_eq!(ask(&mut shc, stop.as_bytes(), true, QUIET), None, "{stop}");
            board.advance(Duration::from_secs(3)).unwrap();
            assert_eq!(gxas(&mut shc).guiding_state(), 0);
            let ticks = (board.now() - t0).as_secs_f64() / (SIDEREAL_SECOND.as_secs_f64() / 100.0);
            moved.push((consigne(&mut usb, axis) - c0) as f64);
            steps.push(f * ticks);
        }
        assert!(
            moved[0].abs() > 10_000.0,
            "{start} moves axis {axis}: {moved:?}"
        );
        // The moves differ by a few steps from board to board (how the guide's steps fall on
        // the ticks): within 2 % and 6 steps.
        let close = |a: f64, b: f64| (a - b).abs() <= 0.02 * b.abs() + 6.0;
        let tracked = moved[1] - moved[0];
        let tracked_half = moved[2] - moved[0];
        assert!(
            close(tracked, steps[1]),
            "{start}: tracking {tracked} for {}",
            steps[1]
        );
        assert!(
            close(tracked_half, steps[2]),
            "{start}: {tracked_half} for {}",
            steps[2]
        );
        assert!(
            close(tracked_half, tracked / 2.0),
            "{start}: the offset applies"
        );
    }
}

// --- § 4.9: across a goto ---------------------------------------------------------------------

#[test]
fn the_offset_crosses_a_goto_and_applies_during_it_on_the_target() {
    // No code of the goto writes the rates in hour angle or Dec; during a goto the rates are
    // computed on the target (MountQueriesTracking.cpp:149-155).
    let (board, mut shc, mut usb) = quiet_board();
    track_at(&mut shc, 1.0, 30.0);
    let (rho, delta) = (0.5, 0.0);
    pose(&mut shc, rho, delta);
    board.advance(Duration::from_millis(100)).unwrap();
    let at_start = requested(&mut usb);
    let lst = gxas(&mut shc).lst_hours();
    assert_eq!(
        ask(
            &mut shc,
            &srl(((lst + 1.0) * 15.0).rem_euclid(360.0)),
            true,
            QUIET
        ),
        Some(b"1".to_vec())
    );
    assert_eq!(ask(&mut shc, &sdl(50.0), true, QUIET), Some(b"1".to_vec()));
    assert_eq!(ask(&mut shc, b":MS#", true, QUIET), Some(b"0".to_vec()));
    board.advance(Duration::from_millis(1500)).unwrap();
    let g = gxas(&mut shc);
    assert!(g.slewing());
    assert_eq!(g.tracking_mode(), 3);
    let during = requested(&mut usb);
    assert!(
        (during.0 - at_start.0).abs() > 1.0,
        "not the rates where the mount is: {during:?}"
    );

    let g = wait_goto_end(&board, &mut shc, Duration::from_secs(300));
    assert!(g.tracking());
    assert_eq!(g.tracking_mode(), 3, "the offset crossed the goto");
    assert_eq!(g.rho().to_bits(), (1.0 - (1.0 - canonical(rho))).to_bits());
    assert_eq!(g.delta().to_bits(), canonical(delta).to_bits());
    let arrived = requested(&mut usb);
    assert!(
        (during.0 - arrived.0).abs() < 0.05,
        "the target's: {during:?} {arrived:?}"
    );
    assert!(
        (during.1 - arrived.1).abs() < 0.05,
        "the target's: {during:?} {arrived:?}"
    );
    // And they carried the offset: without it, they are twice as large.
    pose(&mut shc, 0.0, 0.0);
    let without = requested(&mut usb);
    assert!(
        near(arrived.0, without.0 / 2.0, 0.01),
        "{arrived:?} {without:?}"
    );
    assert!(
        near(arrived.1, without.1 / 2.0, 0.01),
        "{arrived:?} {without:?}"
    );
}

// --- § 4.9: tracking stopped -------------------------------------------------------------------

#[test]
fn with_tracking_stopped_the_offset_does_nothing_is_kept_and_applies_at_restart() {
    // MountQueriesTracking.cpp:140-145: tracking stopped, the axis rates are 0;
    // startSideralTracking (:452-461) does not touch the offset.
    let (board, mut shc, mut usb) = quiet_board();
    track_at(&mut shc, 1.0, 30.0);
    let (rho, delta) = (0.5, 5.0);
    pose(&mut shc, rho, delta);
    assert_eq!(ask(&mut shc, b":Td#", true, QUIET), Some(b"1".to_vec()));
    board.advance(Duration::from_millis(1500)).unwrap();
    assert_eq!(requested(&mut usb), (0.0, 0.0));
    assert_eq!(current(&mut usb), (0.0, 0.0));
    assert_eq!(fstep(&mut usb), (0.0, 0.0));
    let still = (pos(&mut usb, 0), pos(&mut usb, 1));
    board.advance(Duration::from_secs(3)).unwrap();
    assert_eq!(
        (pos(&mut usb, 0), pos(&mut usb, 1)),
        still,
        "the axes stand still"
    );
    let g = gxas(&mut shc);
    assert!(!g.tracking());
    assert_eq!(g.tracking_mode(), 3);
    assert_eq!(
        g.rho().to_bits(),
        (1.0 - (1.0 - canonical(rho))).to_bits(),
        "kept"
    );
    assert_eq!(g.delta().to_bits(), canonical(delta).to_bits(), "kept");

    assert_eq!(ask(&mut shc, b":Te#", true, QUIET), Some(b"1".to_vec()));
    let restarted = requested(&mut usb);
    assert_ne!(restarted, (0.0, 0.0));
    // It is the offset that applies: posed again, the same rates; posed at zero, others.
    pose(&mut shc, rho, delta);
    let again = requested(&mut usb);
    assert!((again.0 - restarted.0).abs() < 1e-4 && (again.1 - restarted.1).abs() < 1e-4);
    pose(&mut shc, 0.0, 0.0);
    let zero = requested(&mut usb);
    assert!((zero.0 - restarted.0).abs() > 0.1, "{zero:?} {restarted:?}");
}
