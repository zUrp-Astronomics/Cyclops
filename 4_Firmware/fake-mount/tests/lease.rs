// SOURCE: cyclops — 4_Firmware/fake-mount/tests/lease.rs, the board's lease of the rate offset (TeenAstro's patch 0004), on the firmware
// AUTHOR: engineer
// DATE: 2026-10-23
// STATUS: active
//
// The facts on which `7_Docs/contrat-teenastro.md` § 3.4 admits into the closed set the lease the
// board holds on the rate offsets, `:SXRL,<ms>#` and `:GXRL#` (#329). They come with TeenAstro's
// patch 0004 (`patches/0004-tracking-offset-lease.patch`, its PR #68): `MountTrackingLease.cpp`,
// `Command_SX.cpp:327-343`, `Command_GX.cpp:674-691`, and the cancels in `Command_S.cpp:314` and
// `MountQueriesTracking.cpp:112-113`. Its contract is `TeenAstroMainUnit/Commands.md:270, 445-473` as
// the patch writes it. The contract marks each fact `[test name]` with the name of its test here;
// each test asserts the effect observed — the rates and the mode read back in `:GXAS#`, tracking
// on or off, the axis rates — not a reply only.
//
// Cyclops's frames (the lease, the rate offsets, the sync) go on the hand-controller port, as the
// liaison will send them; another client's, and the reads that only observe the board, on the USB
// port, which takes no time.

mod common;

use std::time::Duration;

use common::*;
use cyclops_fake_mount::{Board, Link, Port};

/// An alt-az board, past the 10 s of grace that follow power-on (as in `rate_offset.rs`).
fn quiet_board() -> (Board, Link, Link) {
    let board = altaz_board();
    board.advance(Duration::from_secs(15)).unwrap();
    let shc = board.link(Port::Shc);
    let usb = board.link(Port::Usb);
    (board, shc, usb)
}

/// An alt-az board, synced and tracking at hour angle 1 h, Dec 30°.
fn tracking_board() -> (Board, Link, Link) {
    let (board, mut shc, usb) = quiet_board();
    let lst = gxas(&mut shc).lst_hours();
    assert_eq!(sync_at(&mut shc, lst, 1.0, 30.0).unwrap(), b"N/A#");
    board.advance(Duration::from_secs(2)).unwrap();
    assert!(gxas(&mut shc).tracking());
    (board, shc, usb)
}

/// An equatorial board (fork, `:S!2#`, as in `steps.rs`) at latitude +45°, past the grace,
/// tracking from its home (`:Te#`), its compensation on both axes (`:T2#`).
fn eq_board() -> (Board, Link, Link) {
    let board = Board::start(Default::default()).unwrap();
    board.advance(BOOT).unwrap();
    let mut usb = board.link(Port::Usb);
    assert_eq!(set(&mut usb, ":S!2#"), b'1', "a fork mount");
    board.advance(Duration::from_secs(5)).unwrap();
    assert_eq!(set(&mut usb, ":St+45*00:00#"), b'1', "latitude");
    board.advance(Duration::from_secs(15)).unwrap();
    assert_eq!(set(&mut usb, ":Te#"), b'1', "tracking on");
    assert_eq!(set(&mut usb, ":T2#"), b'1', "compensation on both axes");
    let shc = board.link(Port::Shc);
    (board, shc, usb)
}

/// A frame answered with one character.
fn set(link: &mut Link, frame: &str) -> u8 {
    ask(link, frame.as_bytes(), true, QUIET).unwrap_or_else(|| panic!("{frame}"))[0]
}

/// A frame of another client that answers nothing or one character: whatever comes.
fn send(link: &mut Link, frame: &str) -> Vec<u8> {
    link.exchange(frame.as_bytes(), QUIET).unwrap()
}

/// The reply of `frame`, `#` included.
fn text(link: &mut Link, frame: &str) -> String {
    let reply = ask(link, frame.as_bytes(), false, QUIET).unwrap_or_else(|| panic!("{frame}"));
    String::from_utf8(reply).unwrap()
}

/// `:SXRr,<hex16>#`, `:SXRd,<hex16>#` in Cyclops's canonical form (contract § 4.9).
fn sxr(link: &mut Link, axis: char, v: f64) -> u8 {
    let v = if v == 0.0 {
        0.0
    } else {
        f64::from_bits(v.to_bits() | 0xff)
    };
    let hex: String = v.to_le_bytes().iter().map(|b| format!("{b:02x}")).collect();
    set(link, &format!(":SXR{axis},{hex}#"))
}

/// Poses ρ and δ on `link`, each answered `1`.
fn pose(link: &mut Link, rho: f64, delta: f64) {
    assert_eq!(sxr(link, 'r', rho), b'1', ":SXRr");
    assert_eq!(sxr(link, 'd', delta), b'1', ":SXRd");
}

/// What `:GXAS#` shows of the rates: the bytes of ρ and δ (68 to 83, contract § 5.3), the
/// tracking mode (byte 0 bits 2-3), tracking on or off. Read on the USB port.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Rates {
    rho_delta: [u8; 16],
    mode: u8,
    tracking: bool,
}

fn rates(usb: &mut Link) -> Rates {
    let g = gxas(usb);
    Rates {
        rho_delta: g.raw[68..84].try_into().unwrap(),
        mode: g.tracking_mode(),
        tracking: g.tracking(),
    }
}

/// `:GXRL#`, the lease's status: armed, the ms left, the port, the last lease expired.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Lease {
    armed: bool,
    left_ms: u32,
    port: char,
    expired: bool,
}

/// Reads `:GXRL#` on `link` and checks its form: `A,MMMMM,P,E#`, twelve bytes, each field at its
/// width.
fn lease(link: &mut Link) -> Lease {
    let t = text(link, ":GXRL#");
    let b = t.as_bytes();
    assert_eq!(b.len(), 12, ":GXRL# {t:?}: 11 characters and #");
    assert!(
        matches!(b[0], b'0' | b'1')
            && b[1] == b','
            && b[2..7].iter().all(u8::is_ascii_digit)
            && b[7] == b','
            && matches!(b[8], b'U' | b'S' | b'-')
            && b[9] == b','
            && matches!(b[10], b'0' | b'1')
            && b[11] == b'#',
        ":GXRL# {t:?}"
    );
    Lease {
        armed: b[0] == b'1',
        left_ms: t[2..7].parse().unwrap(),
        port: char::from(b[8]),
        expired: b[10] == b'1',
    }
}

/// A lease not armed, that `port` armed last, `expired` or not.
fn ended(port: char, expired: bool) -> Lease {
    Lease {
        armed: false,
        left_ms: 0,
        port,
        expired,
    }
}

/// The requested rates of axes 1 and 2 (`:GXDR1#`, `:GXDR2#`), multiples of sidereal, on the USB
/// port.
fn axis_rates(usb: &mut Link) -> (f64, f64) {
    let read =
        |usb: &mut Link, f: &str| -> f64 { text(usb, f).trim_end_matches('#').parse().unwrap() };
    (read(usb, ":GXDR1#"), read(usb, ":GXDR2#"))
}

// --- Arming, its bounds -----------------------------------------------------------------------

#[test]
fn sxrl_arms_from_500_to_60000_ms_refuses_the_rest_and_sxrl_0_disarms_restoring_nothing() {
    // Command_SX.cpp:327-343: decimal digits only, from command[5]; MountTrackingLease.cpp:11-13,
    // 500 to 60000. `0` disarms (MountTrackingLease.cpp:30-33) and answers `1`.
    let (board, mut shc, mut usb) = tracking_board();
    let eeprom = board.eeprom().unwrap();
    assert_eq!(lease(&mut shc), ended('-', false), "none since power-on");

    for (frame, reply) in [
        (":SXRL,499#", b'0'),
        (":SXRL,60001#", b'0'),
        (":SXRL,#", b'0'),
        (":SXRL,-500#", b'0'),
        (":SXRL,+500#", b'0'),
        (":SXRL,500x#", b'0'),
        (":SXRL,1e3#", b'0'),
        (":SXRL,4294967796#", b'0'),
    ] {
        assert_eq!(set(&mut shc, frame), reply, "{frame}");
        assert_eq!(lease(&mut usb), ended('-', false), "{frame} arms nothing");
    }

    for (frame, ms) in [
        (":SXRL,500#", 500),
        (":SXRL,60000#", 60000),
        (":SXRL,0500#", 500),
    ] {
        assert_eq!(set(&mut shc, frame), b'1', "{frame}");
        let l = lease(&mut usb);
        assert!(l.armed && l.port == 'S' && !l.expired, "{frame}: {l:?}");
        assert!(ms - l.left_ms <= 1, "{frame}: {l:?}");
        // A refused frame, from either port, leaves an armed lease as it is: its port, and the
        // countdown, which goes on.
        let t = board.now();
        assert_eq!(set(&mut usb, ":SXRL,70000#"), b'0');
        assert_eq!(set(&mut shc, ":SXRL,abc#"), b'0');
        let after = lease(&mut usb);
        let spent = (board.now() - t).as_millis() as u32;
        assert!(after.armed && after.port == 'S', "{after:?}");
        assert!(
            l.left_ms - after.left_ms <= spent + 1,
            "{l:?} {after:?} {spent} ms"
        );
        assert_eq!(set(&mut shc, ":SXRL,0#"), b'1', "disarms");
        assert_eq!(lease(&mut usb), ended('S', false));
    }

    // Disarmed, nothing is restored: an offset posed under the lease stays past its timeout.
    let before = rates(&mut usb);
    assert_eq!(set(&mut shc, ":SXRL,500#"), b'1');
    pose(&mut shc, 0.5, 5.0);
    let posed = rates(&mut usb);
    assert_ne!(posed, before);
    assert_eq!(set(&mut shc, ":SXRL,0#"), b'1');
    board.advance(Duration::from_secs(2)).unwrap();
    assert_eq!(rates(&mut usb), posed, "nothing restored");
    assert_eq!(lease(&mut usb), ended('S', false));
    // `:SXRL,00#` is 0 as well.
    assert_eq!(set(&mut shc, ":SXRL,500#"), b'1');
    assert_eq!(set(&mut shc, ":SXRL,00#"), b'1');
    assert_eq!(lease(&mut usb), ended('S', false));

    assert_eq!(
        board.eeprom().unwrap(),
        eeprom,
        "the lease writes no EEPROM"
    );
}

// --- The expiry ---------------------------------------------------------------------------------

/// Arms the lease for `ms` on the hand-controller port, poses ρ 0.5 and δ 5″/s there, and lets
/// it expire: returns the rates read just before the deadline and just after it. The deadline is
/// counted from the last `:SXRd`, read in the loop turn before its reply came.
fn expire(board: &Board, shc: &mut Link, usb: &mut Link, ms: u64) -> (Rates, Rates) {
    assert_eq!(set(shc, &format!(":SXRL,{ms}#")), b'1');
    pose(shc, 0.5, 5.0);
    let refreshed = board.now();
    board
        .advance(Duration::from_millis(ms - 3) - (board.now() - refreshed))
        .unwrap();
    let l = lease(usb);
    assert!(l.armed && l.left_ms <= 3, "{l:?}");
    let before = rates(usb);
    board.advance(Duration::from_millis(5)).unwrap();
    let after = rates(usb);
    assert_eq!(lease(usb), ended('S', true));
    (before, after)
}

#[test]
fn at_expiry_the_rates_and_the_mode_frozen_at_arming_come_back_and_tracking_is_left_as_it_is() {
    // MountTrackingLease.cpp:46-57: at the deadline, from the main loop (Application.cpp:218),
    // the snapshot's HA rate, Dec rate and mode, applied by computeTrackingRate(true) as the rate
    // commands apply them; tracking on or off is not touched.

    // Sidereal, tracking: back to sidereal, ρ and δ zero, mode 0, still tracking; the axis rates
    // with them, at once.
    let (board, mut shc, mut usb) = tracking_board();
    let at_arming = rates(&mut usb);
    let axes0 = axis_rates(&mut usb);
    assert_eq!((at_arming.rho_delta, at_arming.mode), ([0; 16], 0));
    let (before, after) = expire(&board, &mut shc, &mut usb, 1000);
    assert_eq!(before.mode, 3, "the offset in force up to the deadline");
    assert_eq!(
        after, at_arming,
        "the rates, the mode and tracking of the arming"
    );
    let axes1 = axis_rates(&mut usb);
    assert!(
        (axes1.0 - axes0.0).abs() < 1e-3 && (axes1.1 - axes0.1).abs() < 1e-3,
        "the axis rates of the arming, at once: {axes0:?} {axes1:?}"
    );

    // An offset of Cyclops in force at arming (mode 3, target): it comes back, to the bit.
    let (board, mut shc, mut usb) = tracking_board();
    pose(&mut shc, 0.25, 3.0);
    let at_arming = rates(&mut usb);
    assert_eq!(at_arming.mode, 3);
    let (_, after) = expire(&board, &mut shc, &mut usb, 1000);
    assert_eq!(after, at_arming);

    // The solar rate of another client (`:TS#`, mode 1): it comes back, as solar.
    let (board, mut shc, mut usb) = tracking_board();
    assert_eq!(send(&mut usb, ":TS#"), b"");
    let at_arming = rates(&mut usb);
    assert_eq!(at_arming.mode, 1);
    let (before, after) = expire(&board, &mut shc, &mut usb, 2000);
    assert_eq!(before.mode, 3);
    assert_eq!(after, at_arming, "solar again");

    // Tracking stopped at arming: the expiry does not start it.
    let (board, mut shc, mut usb) = tracking_board();
    assert_eq!(set(&mut usb, ":Td#"), b'1');
    let at_arming = rates(&mut usb);
    assert!(!at_arming.tracking);
    let (_, after) = expire(&board, &mut shc, &mut usb, 1000);
    assert_eq!(after, at_arming, "restored, and still not tracking");

    // Tracking stopped under the lease, after arming: the expiry restores the rates and does not
    // start it again.
    let (board, mut shc, mut usb) = tracking_board();
    let at_arming = rates(&mut usb);
    assert_eq!(set(&mut shc, ":SXRL,1000#"), b'1');
    pose(&mut shc, 0.5, 5.0);
    assert_eq!(set(&mut usb, ":Td#"), b'1');
    board.advance(Duration::from_millis(1100)).unwrap();
    assert_eq!(lease(&mut usb), ended('S', true));
    let after = rates(&mut usb);
    assert_eq!(
        (after.rho_delta, after.mode),
        (at_arming.rho_delta, at_arming.mode)
    );
    assert!(!after.tracking, "the expiry does not start tracking");
}

// --- The refresh -------------------------------------------------------------------------------

#[test]
fn an_accepted_sxrr_sxrh_or_sxrd_from_either_port_refreshes_the_lease_a_refused_sxrd_does_not() {
    // Command_SX.cpp:293, 302, 319: `trackingLease.refresh()` after each accepted write, whatever
    // the port; MountTrackingLease.cpp:35-39.
    let (board, mut shc, mut usb) = tracking_board();
    let at_arming = rates(&mut usb);
    assert_eq!(set(&mut shc, ":SXRL,1000#"), b'1');
    for (port, frame) in [
        (Port::Usb, ":SXRr"),
        (Port::Shc, ":SXRh,9000#"),
        (Port::Usb, ":SXRd"),
        (Port::Shc, ":SXRr"),
    ] {
        board.advance(Duration::from_millis(800)).unwrap();
        let l = lease(&mut usb);
        assert!(l.armed && l.left_ms <= 200, "{frame}: {l:?}");
        let link = if port == Port::Usb {
            &mut usb
        } else {
            &mut shc
        };
        match frame {
            ":SXRr" => assert_eq!(sxr(link, 'r', 0.25), b'1'),
            ":SXRd" => assert_eq!(sxr(link, 'd', 2.0), b'1'),
            _ => assert_eq!(set(link, frame), b'1'),
        }
        let l = lease(&mut usb);
        assert!(l.armed && l.left_ms >= 999, "{frame} refreshes: {l:?}");
        assert_eq!(l.port, 'S', "{frame}: a refresh does not change the port");
    }
    board.advance(Duration::from_millis(1100)).unwrap();
    assert_eq!(lease(&mut usb), ended('S', true));
    assert_eq!(rates(&mut usb), at_arming);

    // An equatorial board, its compensation on RA only (`:T1#`): `:SXRd` is refused, `0`
    // (Command_SX.cpp:305-325), and the countdown goes on.
    let (board, mut shc, mut usb) = eq_board();
    pose(&mut shc, 0.25, 3.0);
    let at_arming = rates(&mut usb);
    assert_eq!(set(&mut shc, ":SXRL,1000#"), b'1');
    assert_eq!(sxr(&mut shc, 'r', 0.5), b'1');
    let refreshed = board.now();
    assert_eq!(
        set(&mut usb, ":T1#"),
        b'1',
        "RA only, on an equatorial mount"
    );
    board.advance(Duration::from_millis(500)).unwrap();
    let l = lease(&mut usb);
    assert_eq!(sxr(&mut shc, 'd', 5.0), b'0', ":SXRd refused");
    let r = lease(&mut usb);
    assert!(
        r.armed && r.left_ms < l.left_ms,
        "not refreshed: {l:?} {r:?}"
    );
    board
        .advance(Duration::from_millis(1003) - (board.now() - refreshed))
        .unwrap();
    assert_eq!(
        lease(&mut usb),
        ended('S', true),
        "expired, counted from :SXRr"
    );
    assert_eq!(rates(&mut usb), at_arming);
}

// --- Arming again ------------------------------------------------------------------------------

#[test]
fn arming_again_keeps_the_first_snapshot_and_disarming_first_takes_a_new_one() {
    // MountTrackingLease.cpp:11-28: the snapshot only when not armed; the timeout, the port and
    // the countdown each time.
    let (board, mut shc, mut usb) = tracking_board();
    let first = rates(&mut usb);
    assert_eq!(set(&mut shc, ":SXRL,1000#"), b'1');
    pose(&mut shc, 0.5, 5.0);
    let posed = rates(&mut usb);
    board.advance(Duration::from_millis(600)).unwrap();
    assert_eq!(
        set(&mut usb, ":SXRL,3000#"),
        b'1',
        "again, from the USB port"
    );
    let l = lease(&mut usb);
    assert!(
        l.armed && l.left_ms >= 2999 && l.port == 'U' && !l.expired,
        "{l:?}"
    );
    pose(&mut shc, 0.25, 2.0);
    board.advance(Duration::from_millis(2500)).unwrap();
    assert!(
        lease(&mut usb).armed,
        "the new timeout, from the last refresh"
    );
    board.advance(Duration::from_millis(600)).unwrap();
    assert_eq!(lease(&mut usb), ended('U', true));
    assert_eq!(
        rates(&mut usb),
        first,
        "the first snapshot, not the offset in force at re-arming"
    );
    assert_ne!(first, posed);

    // Disarmed first, arming again takes the rates in force.
    pose(&mut shc, 0.5, 5.0);
    assert_eq!(set(&mut shc, ":SXRL,1000#"), b'1');
    pose(&mut shc, 0.25, 2.0);
    assert_eq!(set(&mut shc, ":SXRL,0#"), b'1');
    pose(&mut shc, 0.5, 5.0);
    let snapshot = rates(&mut usb);
    assert_eq!(set(&mut shc, ":SXRL,1000#"), b'1');
    pose(&mut shc, 0.25, 2.0);
    board.advance(Duration::from_millis(1100)).unwrap();
    assert_eq!(lease(&mut usb), ended('S', true));
    assert_eq!(rates(&mut usb), snapshot);
}

// --- The cancels -------------------------------------------------------------------------------

/// A tracking alt-az board with an offset of Cyclops in force (ρ 0.25, δ 3″/s, the snapshot),
/// the lease armed for 1 s, and another offset posed under it (ρ 0.5, δ 5″/s). Returns the
/// rates of the snapshot.
fn under_lease() -> (Board, Link, Link, Rates) {
    let (board, mut shc, mut usb) = tracking_board();
    pose(&mut shc, 0.25, 3.0);
    let snapshot = rates(&mut usb);
    assert_eq!(set(&mut shc, ":SXRL,1000#"), b'1');
    pose(&mut shc, 0.5, 5.0);
    (board, shc, usb, snapshot)
}

#[test]
fn what_changes_the_requested_rates_or_the_mode_cancels_the_lease_restoring_nothing() {
    // MountQueriesTracking.cpp:112-113: `setTrackingRate` cancels: `:T+#`, `:T-#` (through
    // updateSideral, MountQueriesTracking.cpp:263-269), `:TS#`, `:TL#`, `:TQ#`, `:TR#`, `:TT#`
    // (Command_T.cpp:14-58), and the reset to the default rate when the ratios are reloaded,
    // updateRatios → updateSideral (MountQueriesTracking.cpp:414-451): `:SXMG`, `:SXMS`, `:SXMM`
    // (Command_SX.cpp:629-708), `:$X#` (Command_dollar.cpp:22-26; EEPROM.cpp:449).
    // Command_S.cpp:314: `:ST` with a rate. Each is another client's, on the USB port; the
    // configuration writes write the value the board already has.
    for frame in [
        ":T+#",
        ":T-#",
        ":TS#",
        ":TL#",
        ":TQ#",
        ":TR#",
        ":TT#",
        ":ST60.0#",
        ":SXMGR,1800000#",
        ":SXMSD,200#",
        ":SXMMR,4#",
        ":$X#",
    ] {
        let (board, _shc, mut usb, snapshot) = under_lease();
        let reply = send(&mut usb, frame);
        assert!(reply.is_empty() || reply == b"1", "{frame}: {reply:?}");
        assert_eq!(lease(&mut usb), ended('S', false), "{frame} cancels");
        let left = rates(&mut usb);
        board.advance(Duration::from_secs(2)).unwrap();
        assert_eq!(lease(&mut usb), ended('S', false), "{frame}: no expiry");
        let later = rates(&mut usb);
        assert_ne!(
            later.rho_delta, snapshot.rho_delta,
            "{frame}: nothing restored"
        );
        // The rates it left. Its mode may not stay: `:TT#` with no stored drift poses mode 3 on
        // rates 1 and 0, which the next recomputation reads as sidereal, mode 0
        // (MountQueriesTracking.cpp:174-175).
        assert_eq!(
            later.rho_delta, left.rho_delta,
            "{frame}: the rates it left"
        );
    }
}

#[test]
fn tracking_on_or_off_the_compensation_and_the_periodic_recomputation_do_not_cancel_it() {
    // None of them changes the requested rates or the mode: `:Te#`, `:Td#`, `:ST0#`
    // (Command_T.cpp:59-80; Command_S.cpp:309-311), the recomputation once a sidereal second
    // (MountQueriesTracking.cpp:363-364, computeTrackingRate), and, on an equatorial mount, `:T1#`
    // and `:T2#` (Command_T.cpp:81-108). After each, the lease runs to its expiry and restores.
    for frames in [&[":Td#"][..], &[":Td#", ":Te#"], &[":ST0#"]] {
        let (board, _shc, mut usb, snapshot) = under_lease();
        for frame in frames {
            assert_eq!(send(&mut usb, frame), b"1", "{frame}");
            let l = lease(&mut usb);
            assert!(l.armed, "{frame} does not cancel: {l:?}");
        }
        let tracking = rates(&mut usb).tracking;
        board.advance(Duration::from_millis(1100)).unwrap();
        assert_eq!(lease(&mut usb), ended('S', true), "{frames:?}");
        let after = rates(&mut usb);
        assert_eq!(after.rho_delta, snapshot.rho_delta, "{frames:?}");
        assert_eq!(after.mode, snapshot.mode);
        assert_eq!(
            after.tracking, tracking,
            "{frames:?}: tracking left as it is"
        );
    }

    // Across five periodic recomputations, refreshed every 800 ms.
    let (board, mut shc, mut usb, snapshot) = under_lease();
    for _ in 0..7 {
        board.advance(Duration::from_millis(800)).unwrap();
        assert!(lease(&mut usb).armed);
        assert_eq!(sxr(&mut shc, 'r', 0.5), b'1');
    }
    board.advance(Duration::from_millis(1100)).unwrap();
    assert_eq!(lease(&mut usb), ended('S', true));
    assert_eq!(rates(&mut usb).rho_delta, snapshot.rho_delta);

    // `:SXEP` cancels only with the motors off (Command_SX.cpp:167-170). The board the fake mount
    // compiles, 240, has no encoders (Pins.TeenAstro.h:96-138, 252): its motors are always on
    // (EEPROM.cpp:463-466), and `:SXEP` does not cancel there.
    let (board, _shc, mut usb, snapshot) = under_lease();
    assert_eq!(send(&mut usb, ":SXEPR,36000#"), b"1");
    assert!(lease(&mut usb).armed, ":SXEP with the motors on");
    board.advance(Duration::from_millis(1100)).unwrap();
    assert_eq!(lease(&mut usb), ended('S', true));
    assert_eq!(rates(&mut usb).rho_delta, snapshot.rho_delta);

    // `:T1#`, `:T2#` on an equatorial mount.
    for frame in [":T1#", ":T2#"] {
        let (board, mut shc, mut usb) = eq_board();
        pose(&mut shc, 0.25, 3.0);
        let snapshot = rates(&mut usb);
        assert_eq!(set(&mut shc, ":SXRL,1000#"), b'1');
        assert_eq!(sxr(&mut shc, 'r', 0.5), b'1');
        assert_eq!(set(&mut usb, frame), b'1', "{frame}");
        assert!(lease(&mut usb).armed, "{frame} does not cancel");
        board.advance(Duration::from_millis(1100)).unwrap();
        assert_eq!(lease(&mut usb), ended('S', true), "{frame}");
        assert_eq!(rates(&mut usb), snapshot, "{frame}");
    }
}

// --- The status --------------------------------------------------------------------------------

#[test]
fn gxrl_answers_four_fixed_width_fields_on_both_ports_and_a_restart_disarms() {
    // Command_GX.cpp:674-691: `%d,%05lu,%c,%d#`; the port `U` USB, `S` hand controller, `-` none
    // since power-on (`W` is the emulator's only, under EMU_MAINUNIT). Volatile: no EEPROM, a
    // reboot disarms (MountTrackingLease.h:42-50).
    let (board, mut shc, mut usb) = tracking_board();
    for link in [&mut shc, &mut usb] {
        assert_eq!(text(link, ":GXRL#"), "0,00000,-,0#");
    }
    assert_eq!(set(&mut usb, ":SXRL,60000#"), b'1');
    assert_eq!(text(&mut usb, ":GXRL#"), "1,60000,U,0#");
    assert_eq!(set(&mut shc, ":SXRL,60000#"), b'1');
    let l = lease(&mut shc);
    assert!(l.armed && l.port == 'S' && l.left_ms >= 59_990, "{l:?}");
    // The ms left count down with the board's clock.
    board.advance(Duration::from_millis(10_000)).unwrap();
    let a = lease(&mut usb);
    board.advance(Duration::from_millis(40_000)).unwrap();
    let b = lease(&mut usb);
    assert_eq!(a.left_ms - b.left_ms, 40_000, "{a:?} {b:?}");
    assert!(b.left_ms <= 10_000 && b.left_ms >= 9_980, "{b:?}");
    assert_eq!(text(&mut usb, ":GXRL#"), format!("1,{:05},S,0#", b.left_ms));
    board.advance(Duration::from_millis(10_100)).unwrap();
    assert_eq!(text(&mut usb, ":GXRL#"), "0,00000,S,1#");
    // `:SXRL,0#` with no lease armed changes nothing: the last one expired.
    assert_eq!(set(&mut shc, ":SXRL,0#"), b'1');
    assert_eq!(text(&mut usb, ":GXRL#"), "0,00000,S,1#");
    // Armed again, then disarmed: not expired.
    assert_eq!(set(&mut shc, ":SXRL,800#"), b'1');
    assert_eq!(text(&mut usb, ":GXRL#"), "1,00800,S,0#");
    assert_eq!(set(&mut shc, ":SXRL,0#"), b'1');
    assert_eq!(text(&mut usb, ":GXRL#"), "0,00000,S,0#");
    // What follows `:GXRL` is not read (Command_GX.cpp:639-641, 674): `:GXRLx#` is `:GXRL#`.
    assert_eq!(text(&mut usb, ":GXRLx#"), "0,00000,S,0#");

    // A reboot (`:$!#`) and a power cut disarm, and forget the port.
    assert_eq!(set(&mut shc, ":SXRL,60000#"), b'1');
    assert_eq!(set(&mut usb, ":$!#"), b'1');
    board.advance(Duration::from_secs(6)).unwrap();
    assert_eq!(text(&mut usb, ":GXRL#"), "0,00000,-,0#");
    assert_eq!(set(&mut shc, ":SXRL,60000#"), b'1');
    board.restart(Duration::from_secs(2)).unwrap();
    board.advance(BOOT).unwrap();
    assert_eq!(text(&mut usb, ":GXRL#"), "0,00000,-,0#");
}
