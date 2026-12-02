// SOURCE: cyclops — 4_Firmware/fake-mount/tests/findings.rs, where the firmware answers 7_Docs
// AUTHOR: engineer
// DATE: 2026-10-15
// STATUS: active
//
// What the firmware does where `7_Docs/` says otherwise, or leaves it open. The firmware is the
// oracle: these tests hold it to what it does. `7_Docs/` is not changed here; README.md
// ("Where the firmware disagrees with 7_Docs") lists each point for the revision of the documents.

mod common;

use std::time::Duration;

use common::*;
use cyclops_fake_mount::{Board, Link, Port};

/// An alt-az board, out of the 10 s that follow power-on (during which the safety holds back too,
/// Application.cpp:206-213 with `lastSetTrakingEnable` at 0, Mount.cpp:75).
fn quiet_board() -> (Board, Link, Link) {
    let board = altaz_board();
    board.advance(Duration::from_secs(15)).unwrap();
    let shc = board.link(Port::Shc);
    let usb = board.link(Port::Usb);
    (board, shc, usb)
}

/// At latitude +45°, on the meridian, declination −35° is 10° high: under a minimum of 20°.
const LOW_DEC: f64 = -35.0;

#[test]
fn f8_the_grace_opens_only_when_the_sync_starts_a_stopped_tracking() {
    // Degradation F8: « Un sync relance le suivi, et suspend la sécurité 10 s. » The firmware
    // opens the grace in startSideralTracking only, when tracking was stopped
    // (MountQueriesTracking.cpp:452-461). Tracking already on, a sync under the minimum altitude
    // gets no grace: the altitude check, run at each hundredth of a sidereal second on an altitude
    // refreshed every 0.2 sidereal second (MountQueriesTracking.cpp:361-362, 386-398), stops
    // tracking and raises the altitude error (2) within a quarter of a second.
    let (board, mut shc, mut usb) = quiet_board();
    let g = gxas(&mut shc);
    assert_eq!(
        sync_at(&mut shc, g.lst_hours(), 1.0, 30.0).unwrap(),
        b"N/A#"
    );
    board.advance(Duration::from_secs(12)).unwrap();
    assert_eq!(usb.exchange(b":Sh+20#", QUIET).unwrap(), b"1");
    let g = gxas(&mut shc);
    assert!(g.tracking() && g.error() == 0);

    assert_eq!(
        sync_at(&mut shc, g.lst_hours(), 0.0, LOW_DEC).unwrap(),
        b"N/A#"
    );
    board.advance(Duration::from_millis(300)).unwrap();
    let g = gxas(&mut shc);
    assert!(!g.tracking());
    assert_eq!(g.error(), 2);
}

#[test]
fn f8_from_a_stopped_tracking_the_altitude_check_waits_10_s() {
    // The case F8 describes, which the firmware does: tracking stopped by another client, the
    // sync restarts it, and the altitude check waits out the grace before stopping it.
    let (board, mut shc, mut usb) = quiet_board();
    let g = gxas(&mut shc);
    assert_eq!(
        sync_at(&mut shc, g.lst_hours(), 1.0, 30.0).unwrap(),
        b"N/A#"
    );
    board.advance(Duration::from_secs(12)).unwrap();
    usb.exchange(b":Td#", QUIET).unwrap();
    assert_eq!(usb.exchange(b":Sh+20#", QUIET).unwrap(), b"1");
    let g = gxas(&mut shc);
    assert!(!g.tracking() && g.error() == 0);

    assert_eq!(
        sync_at(&mut shc, g.lst_hours(), 0.0, LOW_DEC).unwrap(),
        b"N/A#"
    );
    board.advance(Duration::from_secs(9)).unwrap();
    let g = gxas(&mut shc);
    assert!(g.tracking() && g.error() == 0, "inside the grace");
    board.advance(Duration::from_secs(2)).unwrap();
    let g = gxas(&mut shc);
    assert!(!g.tracking());
    assert_eq!(g.error(), 2);
}

#[test]
fn s36_an_axis_limit_raises_its_error_even_during_the_grace() {
    // Degradation F8 and S36: during the 10 s of grace, the safety lets tracking run, and raises
    // its error afterwards. For an axis limit, the firmware raises the error at once; only the
    // stop of tracking waits (MountQueriesTracking.cpp:276-293: setError, then `if
    // (!forceTracking)`).
    let (board, mut shc, mut usb) = quiet_board();
    assert_eq!(usb.exchange(b":SXLD,600#", QUIET).unwrap(), b"1"); // axis 2 up to 60°
    let g = gxas(&mut shc);
    assert_eq!(
        sync_at(&mut shc, g.lst_hours(), 0.0, 40.0).unwrap(),
        b"N/A#"
    ); // 85° high
    let g = gxas(&mut shc);
    assert!(g.tracking());
    assert_eq!(g.error(), 5, "the axis-2 error, during the grace");
    board.advance(Duration::from_secs(9)).unwrap();
    let g = gxas(&mut shc);
    assert!(g.tracking());
    assert_eq!(g.error(), 5);
    board.advance(Duration::from_secs(2)).unwrap();
    let g = gxas(&mut shc);
    assert!(!g.tracking());
    assert_eq!(g.error(), 5);
}

#[test]
fn a_target_posed_at_home_below_the_minimum_altitude_is_wiped() {
    // Contract § 4.5: `:SrL` sets the target and « rien d'autre ne change ». At home, if home is
    // under the minimum altitude, the altitude check raises its error at each hundredth of a
    // sidereal second (MountQueriesTracking.cpp:386-398), and the safety check that follows in
    // the same loop turn syncs a mount at home with an error at home again
    // (MountQueriesTracking.cpp:327-331), which sets the target to 0/0
    // (MountParkHomeController.cpp:281-287). A target posed lasts 10 ms at most.
    let (board, mut shc, mut usb) = quiet_board();
    assert!(gxas(&mut shc).at_home()); // 0° high, the alt-az home
    assert_eq!(usb.exchange(b":Sh+20#", QUIET).unwrap(), b"1");
    assert_eq!(ask(&mut shc, &srl(100.0), true, QUIET).unwrap(), b"1");
    assert_eq!(ask(&mut shc, &sdl(20.0), true, QUIET).unwrap(), b"1");
    board.advance(Duration::from_millis(20)).unwrap();
    let g = gxas(&mut shc);
    assert_eq!((g.target_ra_hours(), g.target_dec_deg()), (0.0, 0.0));
    assert!(g.at_home());
}

#[test]
fn a_goto_after_a_goto_refused_with_5_stops_at_once() {
    // Contract § 4.8 and [carte 9], marked [I]: a `:MS#` refused with `5` leaves a request to stop
    // that brakes the next goto from its first turn. The firmware does: the next goto ends at once,
    // far from its target.
    let (board, mut shc, _usb) = quiet_board();
    let g = gxas(&mut shc);
    assert_eq!(
        sync_at(&mut shc, g.lst_hours(), 1.0, 30.0).unwrap(),
        b"N/A#"
    );
    let ra = ((g.lst_hours() - 2.0) * 15.0).rem_euclid(360.0);
    ask(&mut shc, &srl(ra), true, QUIET);
    ask(&mut shc, &sdl(50.0), true, QUIET);
    assert_eq!(ask(&mut shc, b":MS#", true, QUIET).unwrap(), b"0");
    assert!(gxas(&mut shc).slewing());
    assert_eq!(ask(&mut shc, b":MS#", true, QUIET).unwrap(), b"5");
    let g = gxas(&mut shc);
    assert!(
        !g.slewing() && g.goto_state() == 0,
        "a refusal drops the goto state"
    );

    board.advance(Duration::from_secs(5)).unwrap();
    assert_eq!(ask(&mut shc, b":MS#", true, QUIET).unwrap(), b"0");
    let g = wait_goto_end(&board, &mut shc, Duration::from_secs(2));
    assert!(
        ra_gap_arcsec(g.ra_hours(), ra / 15.0) > 3600.0,
        "stopped far from the target"
    );
}
