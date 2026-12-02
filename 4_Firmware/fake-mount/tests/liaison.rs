// SOURCE: cyclops — 4_Firmware/fake-mount/tests/liaison.rs, the contract's facts for the daemon's liaison, on the firmware
// AUTHOR: engineer
// DATE: 2026-10-17
// STATUS: active
//
// The four facts that the revision of `7_Docs/contrat-teenastro.md` for the daemon's liaison (#127)
// read in the firmware and that no test held (degradation § 11, point 5): the safety that erases
// the saved home or park (H10, « La règle générale » ; finding 25), `:SU#` in hours read back in
// degrees by `:MU#` and `:CU#` (finding 26), the `:Q#` during the arrival wait that leaves a stop
// pending (finding 27 ; degradation F12), and `:MF#` without a reply on an alt-az mount (finding
// 28). The contract marks each `[test name]` with the name of its test here. Where the firmware and
// the contract disagree, the firmware is right, and the contract is what changes.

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

/// The reply of a command that answers with one character, or `None`.
fn one(link: &mut Link, frame: &str) -> Option<u8> {
    ask(link, frame.as_bytes(), true, QUIET).map(|r| r[0])
}

/// Climbs from home to altitude `alt` at azimuth `az` by `:Sz`, `:Sa` and `:MA#` (contract § 4.11,
/// § 4.12), and waits for the end of the goto. `:MA#` does not start tracking (finding 24): the
/// mount stays where it arrived.
fn climb(board: &Board, shc: &mut Link, alt: u32, az: u32) -> Gxas {
    assert_eq!(one(shc, &format!(":Sz{az:03}*00:00#")), Some(b'1'));
    assert_eq!(one(shc, &format!(":Sa+{alt:02}*00:00#")), Some(b'1'));
    assert_eq!(one(shc, ":MA#"), Some(b'0'), ":MA# accepted");
    let g = wait_goto_end(board, shc, Duration::from_secs(120));
    assert!(
        (g.alt_deg() - f64::from(alt)).abs() < 0.1,
        "{}",
        g.alt_deg()
    );
    assert!(!g.tracking() && !g.at_home() && g.error() == 0);
    g
}

// --- Finding 25: the safety erases the saved home or park (contract H10, « La règle générale ») --

#[test]
fn h10_the_safety_erases_a_saved_home_that_carries_an_error() {
    // At home with an error, the safety erases the saved home from the EEPROM (`unsetHome`), which
    // brings back the default home, and resyncs the mount on it (MountQueriesTracking.cpp:327-331 ;
    // MountParkHomeController.cpp:245-249, 309-334).
    let (board, mut shc, mut usb) = quiet_board();
    climb(&board, &mut shc, 20, 90);
    assert_eq!(one(&mut usb, ":hB#"), Some(b'1'), "home saved here");
    assert_eq!(one(&mut usb, ":hF#"), Some(b'1'), "reset at the saved home");
    let g = gxas(&mut shc);
    assert!(g.at_home() && (g.alt_deg() - 20.0).abs() < 0.1);

    // The saved home survives a restart while nothing is wrong.
    board.restart(Duration::from_secs(1)).unwrap();
    board.advance(Duration::from_secs(15)).unwrap();
    let g = gxas(&mut shc);
    assert!(g.at_home() && (g.alt_deg() - 20.0).abs() < 0.1, "home kept");

    // An error at home: a minimum altitude above it. Within a hundredth of a sidereal second the
    // altitude check raises it, and the safety erases the home and resyncs on the default one.
    assert_eq!(one(&mut usb, ":Sh+25#"), Some(b'1'));
    board.advance(Duration::from_millis(50)).unwrap();
    let g = gxas(&mut shc);
    assert!(g.at_home(), "still at home, on the default home");
    assert!(
        g.alt_deg().abs() < 0.1,
        "the default alt-az home, 0° high: {}",
        g.alt_deg()
    );

    // Erased from the EEPROM: with the limit lifted, a reset at home and a restart both bring the
    // default home back.
    assert_eq!(one(&mut usb, ":Sh-10#"), Some(b'1'));
    assert_eq!(one(&mut usb, ":hF#"), Some(b'1'));
    assert!(gxas(&mut shc).alt_deg().abs() < 0.1);
    board.restart(Duration::from_secs(1)).unwrap();
    board.advance(Duration::from_secs(15)).unwrap();
    let g = gxas(&mut shc);
    assert!(
        g.at_home() && g.alt_deg().abs() < 0.1,
        "the saved home is gone"
    );
}

#[test]
fn h10_the_safety_erases_a_saved_park_that_carries_an_error() {
    // Parked with an error, the safety erases the saved park (`unsetPark`,
    // MountParkHomeController.cpp:52-59) and resyncs the mount on the home
    // (MountQueriesTracking.cpp:332-336): it believes itself at home, the tube at the park.
    let (board, mut shc, mut usb) = quiet_board();
    climb(&board, &mut shc, 20, 90);
    assert_eq!(one(&mut usb, ":hQ#"), Some(b'1'), "park saved here");
    assert_eq!(one(&mut usb, ":hP#"), Some(b'1'), "park");
    wait_goto_end(&board, &mut shc, Duration::from_secs(60));
    board.advance(Duration::from_secs(1)).unwrap();
    assert_eq!(gxas(&mut shc).park(), 2, "parked");
    assert_eq!(one(&mut usb, ":hS#"), Some(b'1'), "park saved");

    assert_eq!(one(&mut usb, ":Sh+25#"), Some(b'1'));
    board.advance(Duration::from_millis(50)).unwrap();
    let g = gxas(&mut shc);
    assert_eq!(g.park(), 0, "unparked");
    assert!(
        g.at_home() && g.alt_deg().abs() < 0.1,
        "resynced on the home"
    );
    assert_eq!(
        one(&mut usb, ":hS#"),
        Some(b'0'),
        "the saved park is erased"
    );
}

#[test]
fn h10_a_park_under_the_minimum_altitude_is_lost_when_the_grace_of_power_on_ends() {
    // Contract H10, marked [I]: a park under the minimum altitude is lost 10 s after power-on,
    // when the grace of the start ends (Mount.cpp:75 ; Application.cpp:206-213). The board powers
    // on parked; the minimum altitude is raised above the park during the grace; nothing happens
    // until the grace ends, then the park is erased.
    let (board, mut shc, mut usb) = quiet_board();
    climb(&board, &mut shc, 20, 90);
    assert_eq!(one(&mut usb, ":hQ#"), Some(b'1'));
    assert_eq!(one(&mut usb, ":hP#"), Some(b'1'));
    board.advance(Duration::from_secs(5)).unwrap();
    assert_eq!(gxas(&mut shc).park(), 2);

    board.restart(Duration::from_secs(1)).unwrap();
    board.advance(BOOT).unwrap(); // 4 s after power-on
    let g = gxas(&mut shc);
    assert_eq!(g.park(), 2, "parked at power-on");
    assert_eq!(one(&mut usb, ":Sh+25#"), Some(b'1'));
    board.advance(Duration::from_secs(5)).unwrap(); // 9 s after power-on
    assert_eq!(gxas(&mut shc).park(), 2, "inside the grace");
    assert_eq!(one(&mut usb, ":hS#"), Some(b'1'));
    board.advance(Duration::from_secs(2)).unwrap(); // 11 s after power-on
    let g = gxas(&mut shc);
    assert_eq!(g.park(), 0);
    assert!(g.at_home());
    assert_eq!(one(&mut usb, ":hS#"), Some(b'0'), "the park is erased");
}

// --- Finding 26: `:SU#` in hours, `:MU#` and `:CU#` in degrees ----------------------------------

#[test]
fn su_saves_the_right_ascension_in_hours_and_cu_mu_read_it_in_degrees() {
    // `:SU#` writes `Ra(…) × RAD_TO_HOUR` (Command_S.cpp:320-329) ; `:CU#` and `:MU#` pose that
    // number as the target's RA, in degrees (Command_C.cpp:63-65 ; Command_M.cpp:229-232).
    let (board, mut shc, _usb) = quiet_board();
    let g = gxas(&mut shc);
    // Declination 60° at latitude 45°: above the horizon at any hour angle.
    assert_eq!(
        sync_at(&mut shc, g.lst_hours(), 1.0, 60.0).unwrap(),
        b"N/A#"
    );
    let saved = gxas(&mut shc);
    let ra_hours = saved.ra_hours();
    assert_eq!(one(&mut shc, ":SU#"), Some(b'1'));

    // `:CU#`: the target becomes the saved number read as degrees, and the mount is synced there.
    assert_eq!(ask(&mut shc, b":CU#", false, QUIET).unwrap(), b"N/A#");
    let g = gxas(&mut shc);
    let read_back_hours = ra_hours / 15.0; // the number of hours, taken for degrees
    assert!(
        ra_gap_arcsec(g.target_ra_hours(), read_back_hours) < 1.0,
        "target {} h, the saved {} h read as degrees",
        g.target_ra_hours(),
        ra_hours
    );
    assert!((g.target_dec_deg() - 60.0).abs() < 1e-3);
    assert!(
        ra_gap_arcsec(g.ra_hours(), read_back_hours) < 60.0,
        "synced there"
    );
    assert!(
        ra_gap_arcsec(g.ra_hours(), ra_hours) > 3600.0,
        "not on the saved position"
    );

    // Back on the saved position, then `:MU#`: the goto aims at the same wrong RA.
    let g = gxas(&mut shc);
    let ha = g.lst_hours() - ra_hours;
    assert_eq!(sync_at(&mut shc, g.lst_hours(), ha, 60.0).unwrap(), b"N/A#");
    assert!(ra_gap_arcsec(gxas(&mut shc).ra_hours(), ra_hours) < 60.0);
    assert_eq!(one(&mut shc, ":MU#"), Some(b'0'), ":MU# accepted");
    let g = gxas(&mut shc);
    assert!(ra_gap_arcsec(g.target_ra_hours(), read_back_hours) < 1.0);
    let g = wait_goto_end(&board, &mut shc, Duration::from_secs(300));
    assert!(
        ra_gap_arcsec(g.ra_hours(), read_back_hours) < 120.0,
        "{}",
        g.ra_hours()
    );
}

// --- Finding 27: a `:Q#` during the arrival wait leaves a stop pending (degradation F12) ----------

/// Syncs at hour angle 1 h, declination 30°, then starts a goto 2 h further east at declination
/// 50°; returns the target's RA, in hours.
fn sync_then_goto(shc: &mut Link) -> f64 {
    let g = gxas(shc);
    assert_eq!(sync_at(shc, g.lst_hours(), 1.0, 30.0).unwrap(), b"N/A#");
    let g = gxas(shc);
    let ra = ((g.lst_hours() + 1.0) * 15.0).rem_euclid(360.0);
    assert_eq!(ask(shc, &srl(ra), true, QUIET), Some(b"1".to_vec()));
    assert_eq!(ask(shc, &sdl(50.0), true, QUIET), Some(b"1".to_vec()));
    assert_eq!(one(shc, ":MS#"), Some(b'0'));
    ra / 15.0
}

/// Waits, reading `:GXAS#` every 100 ms, until the mount stands on the target (its RA and
/// declination still within half an arc second between two reads, tracking), then one second
/// more: the goto state is still set, the mount is in the arrival wait of 5 s
/// (MountMoveTo.cpp:36-48, 159-164), clear of the last steps of the approach.
fn wait_for_the_arrival_wait(board: &Board, shc: &mut Link, ra_hours: f64) {
    let end = board.now() + Duration::from_secs(120);
    let mut last = gxas(shc);
    loop {
        assert!(board.now() < end, "no arrival");
        board.advance(Duration::from_millis(100)).unwrap();
        let g = gxas(shc);
        assert!(
            g.slewing(),
            "the goto ended before the arrival wait was seen"
        );
        let still = ra_gap_arcsec(g.ra_hours(), last.ra_hours()) < 0.5
            && (g.dec_deg() - last.dec_deg()).abs() * 3600.0 < 0.5;
        if still && ra_gap_arcsec(g.ra_hours(), ra_hours) < 60.0 {
            break;
        }
        last = g;
    }
    board.advance(Duration::from_secs(1)).unwrap();
    let g = gxas(shc);
    assert!(g.slewing(), "in the arrival wait");
    assert!(
        ra_gap_arcsec(g.ra_hours(), ra_hours) < 60.0,
        "on the target"
    );
}

#[test]
fn a_q_during_the_arrival_wait_leaves_a_stop_that_stops_the_next_goto() {
    // `:Q#` during the arrival wait sets `abortSlew` (Command_Q.cpp:12-13 ;
    // MountQueriesTracking.cpp:101), which `moveTo()` does not look at while it waits
    // (MountMoveTo.cpp:36-48) and no longer runs once the goto state is back to none
    // (MountQueriesTracking.cpp:358-359). The next goto handles it at its first turn
    // (MountMoveTo.cpp:98-122) and stops at once, as after a refusal `5` (contract § 4.8).
    let (board, mut shc, mut usb) = quiet_board();
    assert_eq!(one(&mut usb, ":SXOS,5#"), Some(b'1'), "a 5 s arrival wait");

    // Without `:Q#`: the second goto reaches its target.
    let ra = sync_then_goto(&mut shc);
    wait_for_the_arrival_wait(&board, &mut shc, ra);
    wait_goto_end(&board, &mut shc, Duration::from_secs(10));
    let ra = sync_then_goto(&mut shc);
    wait_goto_end(&board, &mut shc, Duration::from_secs(300));
    let g = gxas(&mut shc);
    assert!(
        ra_gap_arcsec(g.ra_hours(), ra) < 60.0,
        "the control goto arrives"
    );

    // With `:Q#` during the arrival wait: the wait ends as it would, the goto state goes back to
    // none, and the next goto stops at once, far from its target.
    let ra = sync_then_goto(&mut shc);
    wait_for_the_arrival_wait(&board, &mut shc, ra);
    assert_eq!(
        ask(&mut shc, b":Q#", true, QUIET),
        None,
        ":Q# answers nothing"
    );
    board.advance(Duration::from_millis(500)).unwrap();
    assert!(
        gxas(&mut shc).slewing(),
        "still in the arrival wait: the stop is not handled"
    );
    let g = wait_goto_end(&board, &mut shc, Duration::from_secs(10));
    assert_eq!(g.goto_state(), 0);
    board.advance(Duration::from_secs(2)).unwrap();
    let ra = sync_then_goto(&mut shc);
    let g = wait_goto_end(&board, &mut shc, Duration::from_secs(10));
    assert!(
        ra_gap_arcsec(g.ra_hours(), ra) > 3600.0,
        "stopped far from the target"
    );
}

// --- Finding 28: `:MF#` answers nothing on an alt-az mount --------------------------------------

#[test]
fn mf_answers_nothing_on_an_altaz_mount() {
    // The flip is done for a German mount only (Command_M.cpp:78-89): on an alt-az mount the
    // frame leaves the reply empty, and nothing moves.
    let (board, mut shc, _usb) = quiet_board();
    let g = gxas(&mut shc);
    assert_eq!(
        sync_at(&mut shc, g.lst_hours(), 1.0, 30.0).unwrap(),
        b"N/A#"
    );
    let before = gxas(&mut shc);
    assert_eq!(before.mount_type(), 3, "alt-az");
    assert_eq!(
        ask(&mut shc, b":MF#", false, Duration::from_millis(500)),
        None
    );
    board.advance(Duration::from_secs(1)).unwrap();
    let after = gxas(&mut shc);
    assert!(!after.slewing() && after.goto_state() == 0);
    assert!((after.dec_deg() - before.dec_deg()).abs() < 1e-3);
}
