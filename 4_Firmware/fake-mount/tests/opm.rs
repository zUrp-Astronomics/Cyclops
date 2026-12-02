// SOURCE: cyclops — 4_Firmware/fake-mount/tests/opm.rs, the OPM facts of the contract, on the firmware
// AUTHOR: engineer
// DATE: 2026-10-15
// STATUS: active
//
// The facts of `7_Docs/contrat-teenastro.md` that OPM rests on and that a reading of the firmware
// could not settle: the alignment session that closes, the one that does not, what erases the saved
// model and what brings it back, the quality reads, the alt-az goto of the climb and the recalage
// of a stopped mount. The oracle is what the contract says; the contract marks each of them
// `[test name]` with the name of its test here. Where the firmware and the contract disagree, the
// firmware is right, and the contract is what changes.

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
fn one(shc: &mut Link, frame: &str) -> Option<u8> {
    ask(shc, frame.as_bytes(), true, QUIET).map(|r| r[0])
}

/// The reply of a command that answers up to `#`, as text.
fn text(shc: &mut Link, frame: &str) -> String {
    let reply =
        ask(shc, frame.as_bytes(), false, QUIET).unwrap_or_else(|| panic!("{frame} answers"));
    String::from_utf8(reply).unwrap()
}

/// `:GXAn#`, `:GXAr#`, `:GXAf#` (contract § 4.17).
fn stars(shc: &mut Link) -> u32 {
    text(shc, ":GXAn#").trim_end_matches('#').parse().unwrap()
}
fn rms(shc: &mut Link) -> f64 {
    text(shc, ":GXAr#").trim_end_matches('#').parse().unwrap()
}
fn terms(shc: &mut Link) -> String {
    text(shc, ":GXAf#")
}

/// Degrees and minutes of `v` ≥ 0, rounded to the minute, the carry on the degrees.
fn deg_min(v: f64) -> (u32, u32) {
    let minutes = (v * 60.0).round() as u32;
    (minutes / 60, minutes % 60)
}

/// `:Sz` in Cyclops's canonical form, `DDD*MM:00` (contract § 4.11).
fn sz(az: f64) -> String {
    let (d, m) = deg_min(az.rem_euclid(360.0));
    format!(":Sz{:03}*{:02}:00#", d % 360, m)
}

/// `:Sa` in Cyclops's canonical form, `sDD*MM:00` (contract § 4.11).
fn sa(alt: f64) -> String {
    let (d, m) = deg_min(alt.abs());
    format!(
        ":Sa{}{:02}*{:02}:00#",
        if alt < 0.0 { '-' } else { '+' },
        d,
        m
    )
}

/// The value the canonical form carries, to the minute.
fn to_minute(v: f64) -> f64 {
    (v * 60.0).round() / 60.0
}

/// Poses the alt-az target in canonical form and starts `:MA#`; returns its reply.
fn ma(shc: &mut Link, alt: f64, az: f64) -> Option<u8> {
    assert_eq!(one(shc, &sz(az)), Some(b'1'), ":Sz accepted");
    assert_eq!(one(shc, &sa(alt)), Some(b'1'), ":Sa accepted");
    one(shc, ":MA#")
}

/// Poses the target (RA in degrees), and checks it reads back (contract § 6.2, step 3).
fn pose(shc: &mut Link, ra_deg: f64, dec_deg: f64) {
    let ra_deg = ra_deg.rem_euclid(360.0);
    assert_eq!(ask(shc, &srl(ra_deg), true, QUIET), Some(b"1".to_vec()));
    assert_eq!(ask(shc, &sdl(dec_deg), true, QUIET), Some(b"1".to_vec()));
    let g = gxas(shc);
    assert!(ra_gap_arcsec(g.target_ra_hours(), ra_deg / 15.0) < 1e-3);
    assert!((g.target_dec_deg() - dec_deg).abs() < 1e-6);
}

/// The arc between two directions, in arc seconds.
fn arc_arcsec(ra1_h: f64, dec1: f64, ra2_h: f64, dec2: f64) -> f64 {
    let (a1, d1, a2, d2) = (
        (ra1_h * 15.0).to_radians(),
        dec1.to_radians(),
        (ra2_h * 15.0).to_radians(),
        dec2.to_radians(),
    );
    let c = d1.sin() * d2.sin() + d1.cos() * d2.cos() * (a1 - a2).cos();
    c.clamp(-1.0, 1.0).acos().to_degrees() * 3600.0
}

/// The points of the sessions: alt-az, spread in azimuth and in height, and the error a real
/// resolution would carry against the synthetic model (degrees, on RA and Dec).
const POINTS: [(f64, f64, f64); 5] = [
    (45.0, 100.0, 0.0),
    (60.0, 190.0, 0.05),
    (35.0, 280.0, -0.03),
    (55.0, 10.0, 0.04),
    (65.0, 330.0, -0.02),
];

/// Climbs to point 0 (tracking stopped), then opens the session with `open` and records star 1 at
/// the tube's position, the way OPM does (contract § 6.6): after `:A0`, the mount believes it is at
/// home, so the star is the climb's position, carried to the sidereal time of the board.
fn open_and_first_star(board: &Board, shc: &mut Link, open: &str) {
    let (alt, az, _) = POINTS[0];
    assert_eq!(ma(shc, alt, az), Some(b'0'));
    let g = wait_goto_end(board, shc, Duration::from_secs(300));
    assert!(!g.tracking());
    let ha_h = g.lst_hours() - g.ra_hours();
    let dec = g.dec_deg();
    assert_eq!(one(shc, open), Some(b'1'), "{open}");
    if open.starts_with(":A0") {
        let lst = gxas(shc).lst_hours();
        pose(shc, (lst - ha_h) * 15.0, dec);
        assert_eq!(one(shc, ":A1#"), Some(b'1'));
    }
}

/// Goes to point k (alt-az goto), and records it as star k with its error.
fn next_star(board: &Board, shc: &mut Link, k: usize) {
    let (alt, az, err) = POINTS[k - 1];
    assert_eq!(ma(shc, alt, az), Some(b'0'));
    let g = wait_goto_end(board, shc, Duration::from_secs(300));
    pose(shc, g.ra_hours() * 15.0 + err, g.dec_deg() - 0.7 * err);
    assert_eq!(one(shc, &format!(":A{k}#")), Some(b'1'), ":A{k}#");
}

/// A whole `:A0,r4#` session, closed.
fn build(board: &Board, shc: &mut Link) {
    open_and_first_star(board, shc, ":A0,r4#");
    for k in 2..=4 {
        next_star(board, shc, k);
    }
    let g = gxas(shc);
    assert!(g.aligned() && g.align_phase() == 0 && g.align_star() == 0);
}

/// Restarts the board and waits until it answers again.
fn restart(board: &Board, shc: &mut Link) {
    board.restart(Duration::from_secs(1)).unwrap();
    board.advance(Duration::from_secs(6)).unwrap();
    let _ = shc.read_now();
    assert_eq!(text(shc, ":GVP#"), "TeenAstro#");
}

/// The saved model, as the EEPROM holds it: the flag « valid » and the nine floats of the matrix
/// (`EEPROM_address.h:116-126`: `EE_T11` at 160 and `EE_Tvalid` at 196 of the mount's block;
/// `EEPROM.cpp:10-13`: the block of mount `midx` at 100 + 200 × `midx`, `midx` at byte 4).
fn saved(board: &Board) -> (u8, Vec<u8>) {
    let e = board.eeprom().unwrap();
    let block = 100 + 200 * usize::from(e[4]);
    (e[block + 196], e[block + 160..block + 196].to_vec())
}

// --- The session that closes (contract §§ 4.13, 4.14, 4.17) ------------------------------------

#[test]
fn the_a0_session_closes_on_a_valid_model() {
    let (board, mut shc, _usb) = quiet_board();
    // Another client's target, which the opening wipes.
    pose(&mut shc, 100.0, 20.0);
    let (alt, az, _) = POINTS[0];
    assert_eq!(ma(&mut shc, alt, az), Some(b'0'));
    let g = wait_goto_end(&board, &mut shc, Duration::from_secs(300));
    let (ha_h, dec) = (g.lst_hours() - g.ra_hours(), g.dec_deg());

    assert_eq!(one(&mut shc, ":A0,r4#"), Some(b'1'));
    let g = gxas(&mut shc);
    assert_eq!((g.align_phase(), g.align_star()), (1, 1));
    assert!(!g.aligned());
    assert_eq!(g.align_refs(), 0);
    assert_eq!((g.target_ra_hours(), g.target_dec_deg()), (0.0, 0.0));
    assert!(g.tracking(), "the opening starts tracking");
    assert!(
        (g.alt_deg() - alt).abs() > 10.0,
        "the reported position is home's"
    );
    assert_eq!(stars(&mut shc), 0);

    // Star 1: the mount is synced on it; home never reaches the model.
    let lst = gxas(&mut shc).lst_hours();
    let ra1 = (lst - ha_h) * 15.0;
    pose(&mut shc, ra1, dec);
    assert_eq!(one(&mut shc, ":A1#"), Some(b'1'));
    let g = gxas(&mut shc);
    assert!(arc_arcsec(g.ra_hours(), g.dec_deg(), ra1 / 15.0, dec) < 5.0);
    assert_eq!((g.align_phase(), g.align_star()), (1, 2));
    assert_eq!(stars(&mut shc), 1);

    for k in 2..=4 {
        next_star(&board, &mut shc, k);
        let g = gxas(&mut shc);
        assert_eq!(stars(&mut shc), k as u32);
        if k < 4 {
            assert_eq!((g.align_phase(), g.align_star()), (1, k as u8 + 1));
        }
    }

    // The acceptance of § 4.17.
    let g = gxas(&mut shc);
    assert_eq!((g.align_phase(), g.align_star()), (0, 0), "closed");
    assert!(g.aligned(), "valid");
    assert_eq!(stars(&mut shc), 4);
    let r = text(&mut shc, ":GXAr#");
    assert!(r.len() <= 14, "{r}");
    let r: f64 = r.trim_end_matches('#').parse().unwrap();
    assert!(r.is_finite() && r > 0.0 && r <= 648_000.0, "{r}");
    assert_eq!(terms(&mut shc), "-PI#");
}

#[test]
fn the_model_reads_valid_from_the_second_star_of_an_open_session() {
    let (board, mut shc, _usb) = quiet_board();
    open_and_first_star(&board, &mut shc, ":A0,r4#");
    let g = gxas(&mut shc);
    assert!(!g.aligned());
    next_star(&board, &mut shc, 2);
    let g = gxas(&mut shc);
    assert_eq!(
        (g.align_phase(), g.align_star()),
        (1, 3),
        "the session is open"
    );
    assert!(g.aligned(), "and byte 1 bit 3 reads 1 already");
    assert_eq!(stars(&mut shc), 2);
}

#[test]
fn a_star_session_opened_at_target_never_closes() {
    // Contract § 8: `:A*,r<n>#` seeds its first star into the two-star model only; a seed too many
    // at the third star puts the model back to « not ready », and the closure never comes.
    let (board, mut shc, _usb) = quiet_board();
    let g = gxas(&mut shc);
    pose(&mut shc, (g.lst_hours() - 1.0) * 15.0, 30.0);
    open_and_first_star(&board, &mut shc, ":A*,r4#");
    for k in 2..=5 {
        next_star(&board, &mut shc, k);
        let g = gxas(&mut shc);
        assert_eq!(
            (g.align_phase(), g.align_star()),
            (1, k as u8 + 1),
            "after :A{k}#, the board asks for another star"
        );
        assert_eq!(stars(&mut shc), k as u32 - 1, ":GXAn# is k − 1 there");
    }
    assert!(!gxas(&mut shc).aligned());
}

#[test]
fn a_stray_star_after_closure_changes_the_model() {
    let (board, mut shc, _usb) = quiet_board();
    build(&board, &mut shc);
    let before = rms(&mut shc);
    // A stray `:A2#`, after the closure, on the current target.
    let g = gxas(&mut shc);
    pose(&mut shc, g.ra_hours() * 15.0 + 0.1, g.dec_deg());
    assert_eq!(one(&mut shc, ":A2#"), Some(b'1'), "accepted");
    let g = gxas(&mut shc);
    assert_eq!(stars(&mut shc), 5, "a star added");
    assert!((rms(&mut shc) - before).abs() > 1.0, "the model refitted");
    assert_eq!(
        (g.align_phase(), g.align_star()),
        (1, 3),
        "a session shows again"
    );
    assert!(g.aligned());
}

#[test]
fn a3_outside_a_star_session_is_refused_in_silence() {
    let (board, mut shc, _usb) = quiet_board();
    assert_eq!(one(&mut shc, ":A3#"), None, "fresh board");
    build(&board, &mut shc);
    assert_eq!(one(&mut shc, ":AB#"), Some(b'1'));
    assert_eq!(one(&mut shc, ":A3#"), None, "after an abandon");
    assert_eq!(stars(&mut shc), 0);
}

#[test]
fn a0_with_n_outside_3_to_9_is_refused_in_silence() {
    let (_board, mut shc, _usb) = quiet_board();
    for frame in [":A0,r2#", ":A0,r10#", ":A0,r#", ":A0,r4x#"] {
        assert_eq!(one(&mut shc, frame), None, "{frame}");
    }
    let g = gxas(&mut shc);
    assert_eq!((g.align_phase(), g.align_star()), (0, 0));
}

#[test]
fn a0_during_a_goto_opens_a_session_without_its_sync_at_home() {
    let (board, mut shc, _usb) = quiet_board();
    assert_eq!(ma(&mut shc, 60.0, 100.0), Some(b'0'));
    board.advance(Duration::from_secs(2)).unwrap();
    assert!(gxas(&mut shc).slewing());
    assert_eq!(one(&mut shc, ":A0,r4#"), Some(b'1'), "no guard");
    let g = wait_goto_end(&board, &mut shc, Duration::from_secs(300));
    assert!(
        (g.alt_deg() - 60.0).abs() < 0.5,
        "no sync at home: the goto went on to its point"
    );
    assert_eq!(g.align_star(), 1, "the session is open");
    assert!(g.tracking());
}

// --- What the saved model becomes (contract §§ 4.13, 4.15, 4.16) --------------------------------

#[test]
fn the_accepted_model_comes_back_valid_after_a_restart() {
    let (board, mut shc, _usb) = quiet_board();
    build(&board, &mut shc);
    assert_eq!(one(&mut shc, ":AW#"), Some(b'1'));
    restart(&board, &mut shc);
    let g = gxas(&mut shc);
    assert!(g.aligned(), "the model comes back");
    assert!(g.at_home() && !g.tracking());
    assert_eq!(stars(&mut shc), 0, "not its stars");
    assert_eq!(rms(&mut shc), 0.0, "nor its RMS");
    assert_eq!(terms(&mut shc), "---#", "nor its solved terms");
}

#[test]
fn a0_and_ab_erase_the_saved_model() {
    let (board, mut shc, _usb) = quiet_board();
    // `:A0,r<n>#`.
    build(&board, &mut shc);
    assert_eq!(one(&mut shc, ":AW#"), Some(b'1'));
    restart(&board, &mut shc);
    assert!(gxas(&mut shc).aligned());
    assert_eq!(one(&mut shc, ":A0,r4#"), Some(b'1'));
    let (valid, matrix) = saved(&board);
    assert_eq!(valid, 0, "the opening writes « not valid »");
    assert!(
        matrix.iter().any(|&b| b != 0),
        "and leaves the matrix, unread"
    );
    restart(&board, &mut shc);
    assert!(!gxas(&mut shc).aligned(), "no model after the restart");

    // `:AB#`: the same, without a sync.
    build(&board, &mut shc);
    assert_eq!(one(&mut shc, ":AW#"), Some(b'1'));
    restart(&board, &mut shc);
    assert!(gxas(&mut shc).aligned());
    pose(&mut shc, 123.0, 45.0);
    assert_eq!(one(&mut shc, ":AB#"), Some(b'1'));
    let g = gxas(&mut shc);
    assert!(!g.aligned());
    assert_eq!((g.align_phase(), g.align_star()), (0, 0));
    assert!(
        ra_gap_arcsec(g.target_ra_hours(), 123.0 / 15.0) < 1e-3,
        "no sync at home"
    );
    assert_eq!(saved(&board).0, 0);
    restart(&board, &mut shc);
    assert!(!gxas(&mut shc).aligned(), "no model after the restart");
}

#[test]
fn aw_on_a_model_not_valid_saves_no_model() {
    let (board, mut shc, _usb) = quiet_board();
    build(&board, &mut shc);
    assert_eq!(one(&mut shc, ":AW#"), Some(b'1'));
    restart(&board, &mut shc);
    // An opening: « not valid » written, the matrix left.
    open_and_first_star(&board, &mut shc, ":A0,r4#");
    assert!(!gxas(&mut shc).aligned(), "one star: not valid");
    let (valid, matrix) = saved(&board);
    assert_eq!(valid, 0);
    assert!(matrix.iter().any(|&b| b != 0));
    // `:AW#` now writes the RAM as it is: no model, its matrix zeroed.
    assert_eq!(one(&mut shc, ":AW#"), Some(b'1'), "still answers 1");
    let (valid, matrix) = saved(&board);
    assert_eq!(valid, 0);
    assert!(matrix.iter().all(|&b| b == 0), "the matrix erased");
    restart(&board, &mut shc);
    assert!(!gxas(&mut shc).aligned());
}

// --- The climb (contract §§ 4.11, 4.12, H10) ----------------------------------------------------

#[test]
fn sz_sa_canonical_form_reads_the_same_in_both_precisions() {
    let (board, mut shc, mut usb) = quiet_board();
    // High precision, the default: the canonical form, and the seconds when there are some.
    assert_eq!(ma(&mut shc, 30.75, 200.25), Some(b'0'));
    let g = wait_goto_end(&board, &mut shc, Duration::from_secs(300));
    assert!((g.alt_deg() - 30.75).abs() < 1e-3 && (g.az_deg() - 200.25).abs() < 1e-3);
    assert_eq!(
        one(&mut shc, ":Sa+30*45#"),
        Some(b'0'),
        "the short form is refused"
    );
    assert_eq!(one(&mut shc, ":Sa+40*45:36#"), Some(b'1'));
    assert_eq!(one(&mut shc, ":MA#"), Some(b'0'));
    let g = wait_goto_end(&board, &mut shc, Duration::from_secs(300));
    assert!(
        (g.alt_deg() - 40.76).abs() < 1e-3,
        "seconds read: {}",
        g.alt_deg()
    );

    // Low precision, toggled by another client.
    assert_eq!(usb.exchange(b":U#", QUIET).unwrap(), b"");
    assert_eq!(ma(&mut shc, 50.5, 120.75), Some(b'0'));
    let g = wait_goto_end(&board, &mut shc, Duration::from_secs(300));
    assert!(
        (g.alt_deg() - 50.5).abs() < 1e-3 && (g.az_deg() - 120.75).abs() < 1e-3,
        "the canonical form reads the same"
    );
    assert_eq!(one(&mut shc, ":Sa+40*45:36#"), Some(b'1'));
    assert_eq!(one(&mut shc, ":MA#"), Some(b'0'));
    let g = wait_goto_end(&board, &mut shc, Duration::from_secs(300));
    assert!(
        (g.alt_deg() - 40.75).abs() < 1e-3,
        "seconds ignored: {}",
        g.alt_deg()
    );
}

/// `:GXP2#`, the raw angle of axis 2, `sDDD*MM:SS#` in high precision.
fn raw_axis2_deg(shc: &mut Link) -> f64 {
    let t = text(shc, ":GXP2#");
    let sign = if t.starts_with('-') { -1.0 } else { 1.0 };
    let d: f64 = t[1..4].parse().unwrap();
    let m: f64 = t[5..7].parse().unwrap();
    let s: f64 = t[8..10].parse().unwrap();
    sign * (d + m / 60.0 + s / 3600.0)
}

#[test]
fn ma_aims_in_the_frame_of_the_current_model() {
    let (board, mut shc, _usb) = quiet_board();
    // Without a valid model: the synthetic model, a rotation about the vertical.
    let g = gxas(&mut shc);
    assert!(g.at_home() && !g.tracking());
    assert_eq!(ma(&mut shc, g.alt_deg() + 45.0, g.az_deg()), Some(b'0'));
    let g = wait_goto_end(&board, &mut shc, Duration::from_secs(300));
    assert!((g.alt_deg() - 45.0).abs() < 1e-3);
    assert!(!g.tracking(), ":MA# does not start tracking");
    assert!(!g.at_home(), "it leaves home");
    assert!((raw_axis2_deg(&mut shc) - 45.0).abs() < 2.0 / 3600.0);

    // With a valid model, back from a restart: the alt-az of the model, not the axes.
    build(&board, &mut shc);
    assert_eq!(one(&mut shc, ":AW#"), Some(b'1'));
    restart(&board, &mut shc);
    let g = gxas(&mut shc);
    assert!(g.aligned() && g.at_home());
    let (alt, az) = (to_minute(g.alt_deg() + 45.0), to_minute(g.az_deg()));
    assert_eq!(ma(&mut shc, alt, az), Some(b'0'));
    let g = wait_goto_end(&board, &mut shc, Duration::from_secs(300));
    assert!(!g.tracking());
    assert!(
        (g.alt_deg() - alt).abs() < 2.0 / 3600.0 && (g.az_deg() - az).abs() < 2.0 / 3600.0,
        "the reported alt-az is the one aimed at: {} {}",
        g.alt_deg(),
        g.az_deg()
    );
    let axis2 = raw_axis2_deg(&mut shc);
    assert!(
        (axis2 - alt).abs() > 10.0 / 3600.0,
        "the axis is not: {axis2} for {alt}"
    );
}

#[test]
fn h10_a_climb_from_a_home_below_the_minimum_altitude_is_refused() {
    let (board, mut shc, mut usb) = quiet_board();
    // Contract H10: at home below the minimum altitude, the safety syncs the mount at home again at
    // each altitude check, which sets the alt-az target to 0/0 as well. A `:MA#` sent once the
    // check has run (here 20 ms after the pose) aims at 0/0, below the horizon.
    assert_eq!(usb.exchange(b":Sh+05#", QUIET).unwrap(), b"1");
    board.advance(Duration::from_secs(1)).unwrap();
    assert!(gxas(&mut shc).at_home());
    assert_eq!(one(&mut shc, &sz(123.5)), Some(b'1'));
    assert_eq!(
        one(&mut shc, &sa(45.0)),
        Some(b'1'),
        "accepted, and then wiped"
    );
    board.advance(Duration::from_millis(20)).unwrap();
    assert_eq!(one(&mut shc, ":MA#"), Some(b'1'), "below the horizon");
    board.advance(Duration::from_secs(1)).unwrap();
    let g = gxas(&mut shc);
    assert!(g.at_home() && !g.slewing());
    assert!(g.alt_deg().abs() < 1e-6, "the tube has not climbed");
}

// --- The recalage of a stopped mount (contract §§ 4.7, 6.8) -------------------------------------

#[test]
fn cm_on_a_stopped_mount_starts_tracking_and_leaves_home() {
    // At home, as the board starts: the sync itself leaves home and starts tracking.
    let (board, mut shc, _usb) = quiet_board();
    let g = gxas(&mut shc);
    assert!(g.at_home() && !g.tracking());
    assert_eq!(
        sync_at(&mut shc, g.lst_hours(), 1.0, 30.0).unwrap(),
        b"N/A#"
    );
    let g = gxas(&mut shc);
    assert!(g.tracking() && !g.at_home());
    assert!(!g.aligned(), "the model does not change");

    // After the climb, as OPM does it, with a saved model: tracking stopped, home left already.
    restart(&board, &mut shc);
    build(&board, &mut shc);
    assert_eq!(one(&mut shc, ":AW#"), Some(b'1'));
    restart(&board, &mut shc);
    let g = gxas(&mut shc);
    assert_eq!(ma(&mut shc, g.alt_deg() + 45.0, g.az_deg()), Some(b'0'));
    let g = wait_goto_end(&board, &mut shc, Duration::from_secs(300));
    assert!(!g.tracking() && !g.at_home() && g.aligned());
    let p = (g.ra_hours() + 0.01, g.dec_deg() + 0.1);
    pose(&mut shc, p.0 * 15.0, p.1);
    assert_eq!(text(&mut shc, ":CM#"), "N/A#");
    let g = gxas(&mut shc);
    assert!(g.tracking(), "the sync starts tracking");
    assert!(arc_arcsec(g.ra_hours(), g.dec_deg(), p.0, p.1) < 5.0);
    assert!(g.aligned() && g.align_refs() == 0 && g.align_phase() == 0);
    assert_eq!(stars(&mut shc), 0, "the model is untouched");
}
