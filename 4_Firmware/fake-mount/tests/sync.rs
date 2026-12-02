// SOURCE: cyclops — 4_Firmware/fake-mount/tests/sync.rs, the firmware's facts the sync in the liaison rests on
// AUTHOR: engineer
// DATE: 2026-10-18
// STATUS: active
//
// The facts of the TeenAstro firmware that the study of the sync and the centring goto in the
// liaison (E12, its findings C1 to C4 and C6, § 8.2) reads in the code, each held here by a test
// on the firmware itself (#189):
// - C4: a `:MS#` in the first 200 ms of a spiral is accepted, and the spiral resumes after it;
// - C1: one byte turns `:SrL` into `:SU`, which stores the user position, or into `:Sn`, which
//   writes the site name, both answered `1`, as a target posed;
// - C2: one byte turns `:CM#` into `:CU#`, which poses the target on the user position and syncs
//   there, read as finding 26 of the contract says (`tests/liaison.rs`);
// - C3: one byte turns `:MS#` into `:Mn#`, a move without an end and without a reply;
// - C6: a goto does not read the shared target after its start.
// The byte changed on the line is a `tamper` of the hand-controller port: Cyclops writes its
// canonical frame (contract §§ 4.5 to 4.8), and the board receives the other one. The contract
// will mark each fact `[test name]` with the name of its test here (P3a). Where the firmware and
// a document disagree, the firmware is right.

mod common;

use std::time::Duration;

use common::*;
use cyclops_fake_mount::{Board, Direction, Link, Passing, Port};

/// An alt-az board, past the 10 s of grace that follow power-on (as in `findings.rs`).
fn quiet_board() -> (Board, Link, Link) {
    let board = altaz_board();
    board.advance(Duration::from_secs(15)).unwrap();
    let shc = board.link(Port::Shc);
    let usb = board.link(Port::Usb);
    (board, shc, usb)
}

/// Syncs Cyclops's way at hour angle `ha_hours` (east negative) and declination `dec`, which
/// starts tracking (contract § 4.7); returns the reading after it.
fn synced(shc: &mut Link, ha_hours: f64, dec: f64) -> Gxas {
    let lst = gxas(shc).lst_hours();
    assert_eq!(sync_at(shc, lst, ha_hours, dec).unwrap(), b"N/A#");
    let g = gxas(shc);
    assert!(g.tracking() && g.error() == 0);
    g
}

/// Changes, on the line towards the board, the byte at `offset` of the next frame written on the
/// hand-controller port into `value`; the other bytes pass.
fn change_next(board: &Board, offset: u64, value: u8) {
    let at = board.passed(Port::Shc, Direction::ToBoard) + offset;
    board.tamper(
        Port::Shc,
        Direction::ToBoard,
        Some(Box::new(move |p: &Passing| {
            vec![if p.index == at { value } else { p.byte }]
        })),
    );
}

fn untampered(board: &Board) {
    board.tamper(Port::Shc, Direction::ToBoard, None);
}

/// The offsets at which two EEPROM images differ.
fn changed(before: &[u8], after: &[u8]) -> Vec<usize> {
    (0..before.len())
        .filter(|&i| before[i] != after[i])
        .collect()
}

/// The user position in the EEPROM of mount 0: two little-endian `float`s at
/// `EE_Mounts + EE_RA` and `EE_Mounts + EE_DEC`, 114 and 118 (EEPROM_address.h:22-23, 37-38;
/// EEPROM.cpp:10-13).
const USER_RA: usize = 100 + 14;
const USER_DEC: usize = 100 + 18;

fn f32_at(eeprom: &[u8], offset: usize) -> f64 {
    f64::from(f32::from_le_bytes(
        eeprom[offset..offset + 4].try_into().unwrap(),
    ))
}

// --- C4: the spiral and `:MS#` ------------------------------------------------------------------

#[test]
fn ms_in_the_first_200_ms_of_a_spiral_is_accepted_and_the_spiral_resumes_after() {
    // `:M@V#` arms the spiral (Command_M.cpp:288-301). Its first turn only notes its starting
    // point; it moves an axis only once 200 ms have passed (MountQueriesTracking.cpp:498-507,
    // 522-524), and `goTo` refuses `7` only when a guiding axis is busy (MountGotoSync.cpp:406).
    // During the goto its moves are refused (MountMove.cpp:88-91), and it stays armed: after the
    // arrival it moves the axes again.
    let (board, mut shc, mut usb) = quiet_board();
    let g = synced(&mut shc, 1.0, 30.0);
    let ra = ((g.lst_hours() - 0.5) * 15.0).rem_euclid(360.0);
    assert_eq!(ask(&mut shc, &srl(ra), true, QUIET).unwrap(), b"1");
    assert_eq!(ask(&mut shc, &sdl(35.0), true, QUIET).unwrap(), b"1");

    // Another client starts a spiral of 30′; Cyclops's `:MS#` follows within 200 ms.
    let spiral_at = board.now();
    assert_eq!(
        usb.exchange(b":M@30#", Duration::from_millis(5)).unwrap(),
        b"1"
    );
    assert_eq!(
        ask(&mut shc, b":MS#", true, QUIET).unwrap(),
        b"0",
        "accepted"
    );
    assert!(board.now() - spiral_at < Duration::from_millis(200));
    let g = gxas(&mut shc);
    assert!(g.slewing() && g.spiral(), "the goto runs, the spiral armed");

    // The goto arrives on the target; then the spiral moves the axes again, at rate (guiding
    // state 4), and the tube leaves the target it was centred on.
    let arrived = wait_goto_end(&board, &mut shc, Duration::from_secs(60));
    assert!(arrived.spiral(), "still armed at the arrival");
    board.advance(Duration::from_secs(1)).unwrap();
    let g = gxas(&mut shc);
    assert_eq!(g.guiding_state(), 4, "the spiral moves the axes");
    let target = ra / 15.0;
    let at_arrival = ra_gap_arcsec(arrived.ra_hours(), target);
    board.advance(Duration::from_secs(10)).unwrap();
    let g = gxas(&mut shc);
    assert!(g.spiral() && g.guiding_state() == 4);
    let later = ra_gap_arcsec(g.ra_hours(), target);
    assert!(
        later > at_arrival + 300.0,
        "{at_arrival}″ at the arrival, {later}″ 11 s later"
    );

    // Past the first 200 ms, the spiral moves, and `:MS#` is refused `7` (a guiding axis busy).
    let (_board, mut shc, mut usb) = quiet_board();
    synced(&mut shc, 1.0, 30.0);
    assert_eq!(
        usb.exchange(b":M@30#", Duration::from_millis(5)).unwrap(),
        b"1"
    );
    usb.sleep(Duration::from_millis(400)).unwrap();
    assert_eq!(ask(&mut shc, b":MS#", true, QUIET).unwrap(), b"7");
}

// --- C1: `:SrL` changed into another `:S` --------------------------------------------------------

#[test]
fn one_byte_turns_srl_into_su_which_stores_the_user_position_and_answers_1() {
    // `:SU` stores the current position as the user position, in the EEPROM, without reading the
    // rest of the frame, and answers `1` (Command_S.cpp:320-330): the reply of a target posed.
    let (board, mut shc, _usb) = quiet_board();
    let g = synced(&mut shc, 1.0, 60.0);
    let before = board.eeprom().unwrap();

    change_next(&board, 2, b'U'); // `:SrL…#` → `:SUL…#`
    assert_eq!(
        ask(&mut shc, &srl(123.456_789_012), true, QUIET).unwrap(),
        b"1"
    );
    untampered(&board);

    // The effect: the user position, the right ascension in hours (finding 26), in the EEPROM;
    // nothing else written.
    let after = board.eeprom().unwrap();
    let written = changed(&before, &after);
    assert!(!written.is_empty());
    assert!(
        written
            .iter()
            .all(|&i| (USER_RA..USER_DEC + 4).contains(&i)),
        "{written:?}"
    );
    assert!(ra_gap_arcsec(f32_at(&after, USER_RA), g.ra_hours()) < 1.0);
    assert!((f32_at(&after, USER_DEC) - 60.0).abs() * 3600.0 < 1.0);

    // The target was not posed: it is still the sync's.
    let now = gxas(&mut shc);
    assert_eq!(now.target_ra_hours(), g.target_ra_hours());
    assert_eq!(now.target_dec_deg(), g.target_dec_deg());
}

#[test]
fn one_byte_turns_srl_into_sn_which_writes_the_site_name() {
    // `:Sn<name>#` writes the rest of the frame as the current site's name, in the EEPROM, and
    // answers `1` (Command_S.cpp:212-216; Site.hpp:96-102): `L123.456789012`, 14 characters,
    // passes the bound of 15 with its null (Site.hpp:8, 98).
    let (board, mut shc, mut usb) = quiet_board();
    let g = synced(&mut shc, 1.0, 60.0);
    let name_before = usb.exchange(b":Gn#", QUIET).unwrap();
    let before = board.eeprom().unwrap();

    change_next(&board, 2, b'n'); // `:SrL…#` → `:SnL…#`
    assert_eq!(
        ask(&mut shc, &srl(123.456_789_012), true, QUIET).unwrap(),
        b"1"
    );
    untampered(&board);

    // The effect: the site's name, in RAM and in the EEPROM, in the name field of a site
    // (EE_sites + i × SiteSize + EE_site_name: 21 + 27 i, EEPROM_address.h:11, 16; Site.hpp:9).
    assert_ne!(name_before, b"L123.456789012#");
    assert_eq!(usb.exchange(b":Gn#", QUIET).unwrap(), b"L123.456789012#");
    let after = board.eeprom().unwrap();
    let written = changed(&before, &after);
    assert!(!written.is_empty());
    let field = (0..3)
        .map(|i| 21 + 27 * i)
        .find(|&f| after[f..f + 15].starts_with(b"L123.456789012\0"))
        .expect("the name in a site's name field");
    assert!(
        written.iter().all(|&i| (field..field + 15).contains(&i)),
        "{written:?}"
    );

    // The target was not posed.
    assert_eq!(gxas(&mut shc).target_ra_hours(), g.target_ra_hours());
}

// --- C2: `:CM#` changed into `:CU#` -------------------------------------------------------------

#[test]
fn one_byte_turns_cm_into_cu_which_poses_the_target_and_syncs() {
    // `:CU#` reads the user position from the EEPROM, poses it as the target and syncs there,
    // answering `N/A#` as `:CM#` does (Command_C.cpp:60-70). The right ascension it poses is the
    // one `:SU#` saved in hours, read as degrees: finding 26
    // (`su_saves_the_right_ascension_in_hours_and_cu_mu_read_it_in_degrees`, tests/liaison.rs).
    let (board, mut shc, mut usb) = quiet_board();
    let saved = synced(&mut shc, 1.0, 60.0);
    assert_eq!(
        usb.exchange(b":SU#", QUIET).unwrap(),
        b"1",
        "another client saves it"
    );

    // Cyclops poses P, 1 h east at 40°, and syncs on it; its `M` arrives as `U`.
    let p_ra = ((saved.lst_hours() + 1.0) * 15.0).rem_euclid(360.0);
    assert_eq!(ask(&mut shc, &srl(p_ra), true, QUIET).unwrap(), b"1");
    assert_eq!(ask(&mut shc, &sdl(40.0), true, QUIET).unwrap(), b"1");
    change_next(&board, 2, b'U'); // `:CM#` → `:CU#`
    assert_eq!(ask(&mut shc, b":CM#", false, QUIET).unwrap(), b"N/A#");
    untampered(&board);

    // The target is no longer P: it is the user position, its hours read as degrees; and the
    // mount is synced there.
    let g = gxas(&mut shc);
    let read_back_hours = saved.ra_hours() / 15.0;
    assert!(ra_gap_arcsec(g.target_ra_hours(), read_back_hours) < 1.0);
    assert!((g.target_dec_deg() - 60.0).abs() * 3600.0 < 1.0);
    assert!(
        ra_gap_arcsec(g.target_ra_hours(), p_ra / 15.0) > 3600.0,
        "P is gone"
    );
    assert!(
        ra_gap_arcsec(g.ra_hours(), read_back_hours) < 60.0,
        "synced there"
    );
    assert!((g.dec_deg() - 60.0).abs() * 3600.0 < 60.0);
}

// --- C3: `:MS#` changed into `:Mn#` -------------------------------------------------------------

#[test]
fn one_byte_turns_ms_into_mn_a_move_without_end() {
    // `:Mn#` starts axis 2 at the current slew rate, as a hand-controller button would, without a
    // reply and without an end (Command_M.cpp:166-171; contract § 9, degradation F11): guiding
    // state 3, `GuidingRecenter` (MountTypes.h:47).
    let (board, mut shc, _usb) = quiet_board();
    let g = synced(&mut shc, 1.0, 30.0);
    let ra = ((g.lst_hours() - 0.5) * 15.0).rem_euclid(360.0);
    assert_eq!(ask(&mut shc, &srl(ra), true, QUIET).unwrap(), b"1");
    assert_eq!(ask(&mut shc, &sdl(35.0), true, QUIET).unwrap(), b"1");

    change_next(&board, 2, b'n'); // `:MS#` → `:Mn#`
    assert_eq!(ask(&mut shc, b":MS#", true, QUIET), None, "no reply");
    untampered(&board);

    // No goto; a move that a minute without any frame does not end.
    let start = gxas(&mut shc);
    assert!(!start.slewing() && start.goto_state() == 0);
    assert_eq!(start.guiding_state(), 3);
    let mut last = start.alt_deg();
    for _ in 0..6 {
        board.advance(Duration::from_secs(10)).unwrap();
        let g = gxas(&mut shc);
        assert_eq!(g.guiding_state(), 3, "still moving");
        assert!(g.alt_deg() > last + 1.0, "{} then {}", last, g.alt_deg());
        assert_eq!(g.error(), 0);
        last = g.alt_deg();
    }
    assert!(ra_gap_arcsec(gxas(&mut shc).target_ra_hours(), ra / 15.0) < 1.0);
}

// --- C6: the goto and the shared target ---------------------------------------------------------

#[test]
fn the_goto_does_not_read_the_shared_target_after_its_start() {
    // `:MS#` reads the shared target once, at its start (Command_M.cpp:210-224); during the goto
    // the axes run to their own targets (MountQueriesTracking.cpp:149-155; MountAxes.cpp:116-122).
    // A target posed during the goto changes what `:GXAS#` reads, not where the goto goes.
    let (board, mut shc, mut usb) = quiet_board();
    let g = synced(&mut shc, 1.0, 30.0);
    let goto_ra = ((g.lst_hours() - 2.0) * 15.0).rem_euclid(360.0);
    assert_eq!(ask(&mut shc, &srl(goto_ra), true, QUIET).unwrap(), b"1");
    assert_eq!(ask(&mut shc, &sdl(50.0), true, QUIET).unwrap(), b"1");
    assert_eq!(ask(&mut shc, b":MS#", true, QUIET).unwrap(), b"0");

    // Two seconds into the goto, another client poses another target.
    board.advance(Duration::from_secs(2)).unwrap();
    assert!(gxas(&mut shc).slewing());
    let other_ra = ((g.lst_hours() + 0.5) * 15.0).rem_euclid(360.0);
    assert_eq!(usb.exchange(&srl(other_ra), QUIET).unwrap(), b"1");
    assert_eq!(usb.exchange(&sdl(10.0), QUIET).unwrap(), b"1");

    let arrived = wait_goto_end(&board, &mut shc, Duration::from_secs(120));
    assert!(ra_gap_arcsec(arrived.ra_hours(), goto_ra / 15.0) < 60.0);
    assert!((arrived.dec_deg() - 50.0).abs() * 3600.0 < 60.0);
    // The shared target is the other client's, which the goto never went to.
    assert!(ra_gap_arcsec(arrived.target_ra_hours(), other_ra / 15.0) < 1.0);
    assert!((arrived.target_dec_deg() - 10.0).abs() < 1e-6);
}
