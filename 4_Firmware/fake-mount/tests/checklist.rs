// SOURCE: cyclops — 4_Firmware/fake-mount/tests/checklist.rs, what the fake mount must simulate
// AUTHOR: engineer
// DATE: 2026-10-15
// STATUS: active
//
// `7_Docs/degradation-sync-teenastro.md` § 7 lists what the fake mount must know how to simulate
// for the tests of the degradations. One test per point, named after it, shows the harness allows
// it, on the firmware itself. The points the firmware does not reproduce here, and why, are in
// README.md ("Checklist of § 7"). Points 12 and 13, the GNSS and the clock through a power cut,
// came with the daemon's liaison (#132; degradation § 11, points 1 and 2). Point 14, an action at
// the passage of a frame, came with the sync in the liaison (#189; study E12, § 8).

mod common;

use std::io::{self, Read, Write};
use std::time::Duration;

use common::*;
use cyclops_fake_mount::{
    Action, Board, Config, Direction, Gnss, GnssFix, Link, Passing, Port, RtcAfterPowerCut,
};

const SHC_BYTE: Duration = Duration::from_nanos(173_611);
const LOOP: Duration = Duration::from_micros(100);

/// Reads one byte, waiting for it; returns it with the instant it arrived.
fn next_byte(link: &mut Link, board: &Board) -> (u8, Duration) {
    let mut b = [0u8; 1];
    link.set_read_timeout(Duration::from_secs(1));
    link.read_exact(&mut b).unwrap();
    (b[0], board.now())
}

/// Makes the next `len` bytes the board sends on `port` arrive as `replacement` instead.
fn rewrite_next_reply(board: &Board, port: Port, len: u64, replacement: &'static [u8]) {
    let first = board.passed(port, Direction::FromBoard);
    board.tamper(
        port,
        Direction::FromBoard,
        Some(Box::new(move |p: &Passing| {
            if p.index == first {
                replacement.to_vec()
            } else if p.index > first && p.index < first + len {
                Vec::new()
            } else {
                vec![p.byte]
            }
        })),
    );
}

// --- 1. The frame buffer and its order ---------------------------------------------------------

#[test]
fn point_01_one_frame_per_loop_turn_the_hand_controller_first() {
    let board = Board::start(Config::default()).unwrap();
    board.advance(BOOT).unwrap();
    let mut shc = board.link(Port::Shc);
    let mut usb = board.link(Port::Usb);
    // Both frames are complete while the loop is held; the next turn takes Serial1's, the one
    // after takes the USB's.
    board.hold_loop(Duration::from_millis(10)).unwrap();
    shc.write_all(b":GVP#").unwrap();
    usb.write_all(b":GVN#").unwrap();
    let (first_usb, usb_at) = next_byte(&mut usb, &board);
    let (first_shc, shc_at) = next_byte(&mut shc, &board);
    assert_eq!((first_usb, first_shc), (b'1', b'T'));
    // USB bytes take no line time: its reply was written when it arrived. Serial1's first byte
    // arrived one byte time after it was written. The USB reply comes one turn later: a loop
    // period after the end of the turn that served Serial1, a turn that includes the firmware's
    // own short waits (the ST4 debounce, MountST4.cpp:42).
    let shc_written = shc_at - SHC_BYTE;
    assert!(usb_at > shc_written);
    let gap = usb_at - shc_written;
    assert!(
        gap >= LOOP && gap <= LOOP + Duration::from_micros(20),
        "{gap:?} between the two replies"
    );
}

#[test]
fn point_01_a_ready_frame_holds_its_channel_and_frames_run_in_order() {
    let board = Board::start(Config::default()).unwrap();
    board.advance(BOOT).unwrap();
    let mut shc = board.link(Port::Shc);
    // Two frames sent at once while the loop is held: the first is ready, the second waits in
    // the receive buffer; both run, in order, one per turn.
    board.hold_loop(Duration::from_millis(20)).unwrap();
    shc.write_all(b":SrL10#:SdL20#").unwrap();
    board.advance(Duration::from_millis(30)).unwrap();
    assert_eq!(shc.read_now(), b"11");
    let g = gxas(&mut shc);
    assert_eq!(
        (g.target_ra_hours() * 15.0, g.target_dec_deg()),
        (10.0, 20.0)
    );
}

#[test]
fn point_01_a_frame_start_waits_for_the_next_hash_however_long() {
    let board = Board::start(Config::default()).unwrap();
    board.advance(BOOT).unwrap();
    let mut shc = board.link(Port::Shc);
    shc.write_all(b":SrL12").unwrap();
    board.advance(Duration::from_secs(600)).unwrap();
    assert!(shc.read_now().is_empty());
    assert_eq!(ask(&mut shc, b".5#", true, QUIET).unwrap(), b"1");
    assert_eq!(gxas(&mut shc).target_ra_hours() * 15.0, 12.5);
}

// --- 2. The lone `#` ---------------------------------------------------------------------------

#[test]
fn point_02_a_lone_hash_runs_the_residue_and_answers_on_its_channel() {
    let board = Board::start(Config::default()).unwrap();
    board.advance(BOOT).unwrap();
    let mut shc = board.link(Port::Shc);
    let mut usb = board.link(Port::Usb);
    shc.write_all(b":GVP").unwrap();
    board.advance(Duration::from_secs(1)).unwrap();
    assert_eq!(ask(&mut shc, b"#", false, QUIET).unwrap(), b"TeenAstro#");
    assert!(usb.read_now().is_empty());
    // On an empty buffer, a lone `#` does nothing.
    assert!(ask(&mut shc, b"#", false, Duration::from_millis(200)).is_none());
}

// --- 3. The blocked loop -----------------------------------------------------------------------

#[test]
fn point_03_a_held_loop_delays_the_reply_past_the_clients_timeout() {
    let board = Board::start(Config::default()).unwrap();
    board.advance(BOOT).unwrap();
    let mut shc = board.link(Port::Shc);
    for hold in [Duration::from_millis(20), Duration::from_millis(500)] {
        board.hold_loop(hold).unwrap();
        let sent = board.now();
        shc.write_all(b":GVP#").unwrap();
        // The client gives up first…
        shc.set_read_timeout(Duration::from_millis(10));
        let mut buf = [0u8; 16];
        assert_eq!(
            shc.read(&mut buf).unwrap_err().kind(),
            io::ErrorKind::TimedOut
        );
        // …and the reply comes late, when the loop turns again.
        let (b, at) = next_byte(&mut shc, &board);
        assert_eq!(b, b'T');
        assert!(at - sent >= hold, "{:?}", at - sent);
        assert!(at - sent <= hold + LOOP + SHC_BYTE);
        board.advance(QUIET).unwrap();
        assert_eq!(shc.read_now(), b"eenAstro#");
    }
}

// --- 4. Damage on the line, both ways ----------------------------------------------------------

#[test]
fn point_04_a_byte_lost_changed_or_added_towards_the_board() {
    let board = Board::start(Config::default()).unwrap();
    board.advance(BOOT).unwrap();
    let mut shc = board.link(Port::Shc);
    let at = |offset: u64| board.passed(Port::Shc, Direction::ToBoard) + offset;

    // Lost: the `:` of `:GVP#`. The frame does not start with `:`: rejected, no reply.
    let colon = at(0);
    board.tamper(
        Port::Shc,
        Direction::ToBoard,
        Some(Box::new(move |p: &Passing| {
            if p.index == colon {
                vec![]
            } else {
                vec![p.byte]
            }
        })),
    );
    assert!(ask(&mut shc, b":GVP#", false, Duration::from_millis(200)).is_none());

    // Changed: `P` becomes `N`: the board answers `:GVN#`.
    let p_index = at(3);
    board.tamper(
        Port::Shc,
        Direction::ToBoard,
        Some(Box::new(move |p: &Passing| {
            if p.index == p_index {
                vec![b'N']
            } else {
                vec![p.byte]
            }
        })),
    );
    assert_eq!(ask(&mut shc, b":GVP#", false, QUIET).unwrap(), b"1.6.12#");

    // Added: a stray byte after `P`; the parser does not check the end of the frame.
    let p_index = at(3);
    board.tamper(
        Port::Shc,
        Direction::ToBoard,
        Some(Box::new(move |p: &Passing| {
            if p.index == p_index {
                vec![p.byte, b'Z']
            } else {
                vec![p.byte]
            }
        })),
    );
    assert_eq!(
        ask(&mut shc, b":GVP#", false, QUIET).unwrap(),
        b"TeenAstro#"
    );
}

#[test]
fn point_04_a_byte_lost_changed_or_added_towards_cyclops() {
    let board = altaz_board();
    let mut shc = board.link(Port::Shc);
    let damage = |what: &'static str| {
        let target = board.passed(Port::Shc, Direction::FromBoard) + 40;
        board.tamper(
            Port::Shc,
            Direction::FromBoard,
            Some(Box::new(move |p: &Passing| {
                if p.index != target {
                    return vec![p.byte];
                }
                match what {
                    "lost" => vec![],
                    "changed" => vec![if p.byte == b'A' { b'B' } else { b'A' }],
                    _ => vec![p.byte, p.byte],
                }
            })),
        );
    };
    let reply = |shc: &mut Link| ask(shc, b":GXAS#", false, QUIET).unwrap();

    damage("changed");
    assert_eq!(
        Gxas::parse(&reply(&mut shc)).unwrap_err(),
        GxasError::Checksum
    );
    damage("lost");
    assert_eq!(Gxas::parse(&reply(&mut shc)).unwrap_err(), GxasError::Shape);
    damage("added");
    assert_eq!(Gxas::parse(&reply(&mut shc)).unwrap_err(), GxasError::Shape);
    board.tamper(Port::Shc, Direction::FromBoard, None);
    assert!(Gxas::parse(&reply(&mut shc)).is_ok());
}

#[test]
fn point_04_a_cut_line_loses_what_enters_it() {
    let board = Board::start(Config::default()).unwrap();
    board.advance(BOOT).unwrap();
    let mut shc = board.link(Port::Shc);
    board.cut_line(Port::Shc, Direction::FromBoard, true);
    assert!(ask(&mut shc, b":GVP#", false, Duration::from_millis(200)).is_none());
    board.cut_line(Port::Shc, Direction::FromBoard, false);
    board.cut_line(Port::Shc, Direction::ToBoard, true);
    assert!(ask(&mut shc, b":GVP#", false, Duration::from_millis(200)).is_none());
    board.cut_line(Port::Shc, Direction::ToBoard, false);
    assert_eq!(
        ask(&mut shc, b":GVP#", false, QUIET).unwrap(),
        b"TeenAstro#"
    );
}

// --- 5. The restart ----------------------------------------------------------------------------

/// Silent line during an outage of `off` and the setup after it; returns how long it was silent.
fn silence_through_restart(board: &Board, shc: &mut Link, off: Duration) -> Duration {
    let start = board.now();
    board.restart(off).unwrap();
    loop {
        if ask(shc, b":GVP#", false, Duration::from_millis(100)) == Some(b"TeenAstro#".to_vec()) {
            return board.now() - start;
        }
        assert!(
            board.now() - start < off + Duration::from_secs(10),
            "no answer after the restart"
        );
    }
}

#[test]
fn point_05_a_restart_silences_the_line_then_returns_the_reboot_state() {
    let board = altaz_board();
    let mut shc = board.link(Port::Shc);

    // Without a saved model: the line is silent for the outage and the 3.46 s of setup.
    let silent = silence_through_restart(&board, &mut shc, Duration::from_secs(5));
    assert!(silent >= Duration::from_millis(8_460), "{silent:?}");
    let g = gxas(&mut shc);
    assert!(g.at_home() && !g.tracking() && !g.aligned());

    // With a model saved by `:AW#`: an `:AA#` session closed by two syncs, a goto between.
    let mut usb = board.link(Port::Usb);
    assert_eq!(usb.exchange(b":AA#", QUIET).unwrap(), b"1");
    usb.exchange(b":Te#", QUIET).unwrap();
    let g = gxas(&mut shc);
    assert_eq!(
        sync_at(&mut shc, g.lst_hours(), -1.0, 30.0).unwrap(),
        b"N/A#"
    );
    let g = gxas(&mut shc);
    let ra = ((g.lst_hours() + 2.0) * 15.0).rem_euclid(360.0);
    ask(&mut shc, &srl(ra), true, QUIET);
    ask(&mut shc, &sdl(60.0), true, QUIET);
    assert_eq!(ask(&mut shc, b":MS#", true, QUIET).unwrap(), b"0");
    wait_goto_end(&board, &mut shc, Duration::from_secs(120));
    assert_eq!(ask(&mut shc, b":CM#", false, QUIET).unwrap(), b"N/A#");
    assert!(gxas(&mut shc).aligned());
    assert_eq!(usb.exchange(b":AW#", QUIET).unwrap(), b"1");
    let silent = silence_through_restart(&board, &mut shc, Duration::from_secs(1));
    assert!(silent >= Duration::from_millis(4_460), "{silent:?}");
    let g = gxas(&mut shc);
    assert!(
        g.at_home() && !g.tracking() && g.aligned(),
        "the model comes back from the EEPROM"
    );
}

// --- 6. Any announced version, any name --------------------------------------------------------

#[test]
fn point_06_the_line_can_announce_another_version_and_name() {
    let board = Board::start(Config::default()).unwrap();
    board.advance(BOOT).unwrap();
    let mut shc = board.link(Port::Shc);
    rewrite_next_reply(&board, Port::Shc, 7, b"1.6.10#");
    assert_eq!(ask(&mut shc, b":GVN#", false, QUIET).unwrap(), b"1.6.10#");
    rewrite_next_reply(&board, Port::Shc, 10, b"OnStep#");
    assert_eq!(ask(&mut shc, b":GVP#", false, QUIET).unwrap(), b"OnStep#");
    board.tamper(Port::Shc, Direction::FromBoard, None);
    assert_eq!(ask(&mut shc, b":GVN#", false, QUIET).unwrap(), b"1.6.12#");
}

// --- 7. Another client, between two frames of Cyclops ------------------------------------------

#[test]
fn point_07_another_client_acts_between_two_frames_of_cyclops() {
    let board = altaz_board();
    let mut shc = board.link(Port::Shc);
    let mut usb = board.link(Port::Usb);
    let g = gxas(&mut shc);
    let lst = g.lst_hours();
    let p_ra = ((lst + 1.0) * 15.0).rem_euclid(360.0);

    // Window: after Cyclops's `:SdL`, before its `:CM#`. The other client poses its own target;
    // Cyclops's sync lands on it.
    assert_eq!(ask(&mut shc, &srl(p_ra), true, QUIET).unwrap(), b"1");
    assert_eq!(ask(&mut shc, &sdl(30.0), true, QUIET).unwrap(), b"1");
    let other_ra = ((lst - 1.0) * 15.0).rem_euclid(360.0);
    assert_eq!(usb.exchange(&srl(other_ra), QUIET).unwrap(), b"1");
    assert_eq!(usb.exchange(&sdl(50.0), QUIET).unwrap(), b"1");
    assert_eq!(ask(&mut shc, b":CM#", false, QUIET).unwrap(), b"N/A#");
    let g = gxas(&mut shc);
    assert!(ra_gap_arcsec(g.ra_hours(), other_ra / 15.0) < 1.0);
    assert!((g.dec_deg() - 50.0).abs() * 3600.0 < 1.0);

    // Window: right after Cyclops's `:CM#`. The other client stops tracking; Cyclops's next read
    // sees it.
    assert_eq!(sync_at(&mut shc, lst, 1.0, 30.0).unwrap(), b"N/A#");
    usb.exchange(b":Td#", QUIET).unwrap();
    assert!(!gxas(&mut shc).tracking());

    // Window: while Cyclops's frame is still on the line. The other client's frame, complete
    // first, is served before Cyclops's is even whole (contract § 2.5, D2).
    let sent = board.now();
    shc.write_all(b":GVP#").unwrap();
    usb.write_all(b":GVN#").unwrap();
    let (b, usb_at) = next_byte(&mut usb, &board);
    assert_eq!(b, b'1');
    assert!(usb_at < sent + SHC_BYTE * 5, "{:?}", usb_at - sent);
    assert_eq!(next_byte(&mut shc, &board).0, b'T');
}

// --- 8. The effects of those actions on the shared state ---------------------------------------

#[test]
fn point_08_home_reset_clears_target_and_tracking_and_is_refused_while_moving() {
    let board = altaz_board();
    let mut shc = board.link(Port::Shc);
    let mut usb = board.link(Port::Usb);
    let g = gxas(&mut shc);
    assert_eq!(
        sync_at(&mut shc, g.lst_hours(), 1.0, 30.0).unwrap(),
        b"N/A#"
    );
    // A goto runs: `:hF#` is refused.
    let ra = ((g.lst_hours() - 2.0) * 15.0).rem_euclid(360.0);
    ask(&mut shc, &srl(ra), true, QUIET);
    ask(&mut shc, &sdl(50.0), true, QUIET);
    assert_eq!(ask(&mut shc, b":MS#", true, QUIET).unwrap(), b"0");
    assert_eq!(usb.exchange(b":hF#", QUIET).unwrap(), b"0");
    wait_goto_end(&board, &mut shc, Duration::from_secs(120));
    // Still: target 0/0, tracking stopped, at home.
    assert_eq!(usb.exchange(b":hF#", QUIET).unwrap(), b"1");
    let g = gxas(&mut shc);
    assert!(g.at_home() && !g.tracking());
    assert_eq!((g.target_ra_hours(), g.target_dec_deg()), (0.0, 0.0));
}

#[test]
fn point_08_an_open_aa_session_absorbs_the_next_two_syncs() {
    let board = altaz_board();
    let mut shc = board.link(Port::Shc);
    let mut usb = board.link(Port::Usb);
    assert_eq!(usb.exchange(b":AA#", QUIET).unwrap(), b"1");
    usb.exchange(b":Te#", QUIET).unwrap();
    let g = gxas(&mut shc);
    assert_eq!((g.align_refs(), g.aligned()), (0, false));
    // First sync: synchronises and adds a reference (byte 99).
    assert_eq!(
        sync_at(&mut shc, g.lst_hours(), -1.0, 30.0).unwrap(),
        b"N/A#"
    );
    let g = gxas(&mut shc);
    assert_eq!((g.align_refs(), g.aligned()), (1, false));
    // Second, elsewhere: byte 99 back to 0, the model valid (degradation § 9, point 2).
    let ra = ((g.lst_hours() + 2.0) * 15.0).rem_euclid(360.0);
    ask(&mut shc, &srl(ra), true, QUIET);
    ask(&mut shc, &sdl(60.0), true, QUIET);
    assert_eq!(ask(&mut shc, b":MS#", true, QUIET).unwrap(), b"0");
    wait_goto_end(&board, &mut shc, Duration::from_secs(120));
    assert_eq!(ask(&mut shc, b":CM#", false, QUIET).unwrap(), b"N/A#");
    let g = gxas(&mut shc);
    assert_eq!((g.align_refs(), g.aligned()), (0, true));
}

#[test]
fn point_08_a_star_session_shows_its_phase_and_star_in_byte_100() {
    let board = altaz_board();
    let mut shc = board.link(Port::Shc);
    let mut usb = board.link(Port::Usb);
    assert_eq!(usb.exchange(b":A0#", QUIET).unwrap(), b"1");
    let g = gxas(&mut shc);
    assert_eq!((g.align_phase(), g.align_star()), (1, 1));
    assert_eq!(usb.exchange(b":AB#", QUIET).unwrap(), b"1");
    let g = gxas(&mut shc);
    assert_eq!((g.align_phase(), g.align_star()), (0, 0));
}

#[test]
fn point_08_a_side_request_is_invisible_then_consumed_by_cyclops_sync() {
    let board = altaz_board();
    let mut shc = board.link(Port::Shc);
    let mut usb = board.link(Port::Usb);
    let g = gxas(&mut shc);
    assert_eq!(
        sync_at(&mut shc, g.lst_hours(), 1.0, 30.0).unwrap(),
        b"N/A#"
    );
    let before = gxas(&mut shc);
    assert_eq!(usb.exchange(b":SmW#", QUIET).unwrap(), b"1");
    let pending = gxas(&mut shc);
    assert_eq!(
        pending.raw[..6],
        before.raw[..6],
        "the request is not in the packet"
    );
    assert!(!pending.pier_side());
    assert_eq!(
        sync_at(&mut shc, g.lst_hours(), 1.0, 30.0).unwrap(),
        b"N/A#"
    );
    assert!(
        gxas(&mut shc).pier_side(),
        "Cyclops's sync took the requested side"
    );
}

#[test]
fn point_08_the_spiral_flag_and_home_cleared_by_tracking() {
    let board = altaz_board();
    let mut shc = board.link(Port::Shc);
    let mut usb = board.link(Port::Usb);
    assert!(gxas(&mut shc).at_home());
    // « À la maison » is cleared as soon as tracking runs (F7).
    usb.exchange(b":Te#", QUIET).unwrap();
    let g = gxas(&mut shc);
    assert!(g.tracking() && !g.at_home());
    // The spiral: its flag, and no guiding state on its first turn.
    assert_eq!(usb.exchange(b":M@#", QUIET).unwrap(), b"1");
    let g = gxas(&mut shc);
    assert!(g.spiral());
    assert_eq!(g.guiding_state(), 0);
    usb.exchange(b":Q#", QUIET).unwrap();
    assert!(!gxas(&mut shc).spiral());
}

// --- 9. The sync that restarts tracking, the grace, the safety ---------------------------------

#[test]
fn point_09_limits_are_set_and_the_safety_acts_after_the_grace() {
    let board = altaz_board();
    let mut shc = board.link(Port::Shc);
    let mut usb = board.link(Port::Usb);
    board.advance(Duration::from_secs(15)).unwrap(); // past the 10 s that follow power-on
    // Adjustable limits: a maximum on axis 2, a minimum altitude (read back by their commands).
    assert_eq!(usb.exchange(b":SXLD,600#", QUIET).unwrap(), b"1");
    assert_eq!(usb.exchange(b":GXLD#", QUIET).unwrap(), b"600#");
    assert_eq!(usb.exchange(b":Sh-05#", QUIET).unwrap(), b"1");
    assert_eq!(usb.exchange(b":GXLH#", QUIET).unwrap(), b"-5*#");
    // A sync beyond the axis-2 limit, tracking stopped: the sync restarts it…
    let g = gxas(&mut shc);
    assert_eq!(
        sync_at(&mut shc, g.lst_hours(), 0.0, 40.0).unwrap(),
        b"N/A#"
    );
    assert!(gxas(&mut shc).tracking());
    // …and once the grace is over, the safety stops it, with its error (axis 2: 5).
    board.advance(Duration::from_secs(11)).unwrap();
    let g = gxas(&mut shc);
    assert!(!g.tracking());
    assert_eq!(g.error(), 5);
}

// --- 10. The board's clock ---------------------------------------------------------------------

#[test]
fn point_10_sidereal_time_in_hundredths_drives_the_reported_ra_and_can_jump() {
    let board = altaz_board();
    let mut shc = board.link(Port::Shc);
    let mut usb = board.link(Port::Usb);
    // The sidereal time is a count of hundredths of a sidereal second.
    let g = gxas(&mut shc);
    let hundredths = g.lst_hours() * 360_000.0;
    assert!(
        (hundredths - hundredths.round()).abs() < 1e-6,
        "{hundredths}"
    );
    // Tracking stopped: the axes stand still, the reported RA follows the sidereal time.
    board.advance(Duration::from_secs(600)).unwrap();
    let later = gxas(&mut shc);
    assert_eq!((later.alt_deg(), later.az_deg()), (g.alt_deg(), g.az_deg()));
    let lst_step = later.lst_hours() - g.lst_hours();
    assert!(((later.ra_hours() - g.ra_hours()) - lst_step).abs() < 1e-9);
    // A jump of the clock on demand (another client, `:SXT2`): one hour forward. The RA jumps by
    // an hour of sidereal time, altitude and azimuth do not move.
    let [h, ..] = later.utc();
    let in_an_hour = board.rtc().unwrap().as_secs() + 3600;
    let frame = format!(":SXT2,{in_an_hour}#");
    assert_eq!(usb.exchange(frame.as_bytes(), QUIET).unwrap(), b"1");
    let jumped = gxas(&mut shc);
    assert_eq!(jumped.utc()[0], h + 1);
    let jump = jumped.ra_hours() - later.ra_hours();
    assert!((jump - 1.002_737_9).abs() < 0.001, "{jump} h");
    assert_eq!(
        (jumped.alt_deg(), jumped.az_deg()),
        (later.alt_deg(), later.az_deg())
    );
}

// --- 11. The invisible flags -------------------------------------------------------------------

#[test]
fn point_11_refraction_encoder_mode_and_altitude_limits_are_not_in_gxas() {
    let board = altaz_board();
    let mut shc = board.link(Port::Shc);
    let mut usb = board.link(Port::Usb);
    let flags = |g: &Gxas| {
        [
            g.raw[0], g.raw[1], g.raw[2], g.raw[3], g.raw[4], g.raw[5], g.raw[98], g.raw[99],
            g.raw[100],
        ]
    };
    let before = gxas(&mut shc);
    for (set, get, value) in [
        (&b":SXrg,y#"[..], &b":GXrg#"[..], &b"y#"[..]),
        (b":SXrt,y#", b":GXrt#", b"y#"),
        (b":SXEO,1#", b":GXEO#", b"1#"),
        (b":Sh-05#", b":GXLH#", b"-5*#"),
        (b":So80#", b":GXLO#", b"+80*#"),
    ] {
        assert_eq!(
            usb.exchange(set, QUIET).unwrap(),
            b"1",
            "{}",
            String::from_utf8_lossy(set)
        );
        assert_eq!(
            usb.exchange(get, QUIET).unwrap(),
            value,
            "{}",
            String::from_utf8_lossy(get)
        );
    }
    let after = gxas(&mut shc);
    assert_eq!(flags(&after), flags(&before));
}

// --- 12. A GNSS, without then with a fix ---------------------------------------------------------

/// A fix at latitude +45°, longitude 0°, altitude 0 m (the site of `altaz_board`, whose elevation
/// is 0), HDOP 0.9, its UTC `utc`.
fn fix_at(utc: Duration) -> Gnss {
    Gnss::Fix(GnssFix {
        utc,
        latitude: 45.0,
        longitude: 0.0,
        altitude: 0.0,
        hdop: 0.9,
    })
}

/// How far apart two instants are, in seconds.
fn apart(a: Duration, b: Duration) -> f64 {
    (a.as_secs_f64() - b.as_secs_f64()).abs()
}

#[test]
fn point_12_a_gnss_fix_sets_the_clock_once_at_home_and_its_flags_fall_away_from_home() {
    // A receiver without a fix at power-on: the setup's probe sees it talk (Application.cpp:125-130),
    // byte 3 bit 0 only (Command_GX.cpp:133-143).
    let board = Board::new(Config::default()).unwrap();
    board.set_gnss(Gnss::NoFix).unwrap();
    board.power_on().unwrap();
    let board = altaz(board);
    let mut shc = board.link(Port::Shc);
    board.advance(Duration::from_secs(3)).unwrap();
    let g = gxas(&mut shc);
    assert!(g.at_home());
    assert_eq!(g.gnss_flags(), 0b00001, "present, no fix");

    // A fix whose UTC is an hour ahead of the board's clock. At home, once after its start, the
    // board sets its clock to the GNSS's (Command_GNSS.cpp:40-55): present, valid, time and place
    // synchronised, HDOP small.
    let gnss_at = board.now();
    let gnss_utc = board.rtc().unwrap() + Duration::from_secs(3600);
    board.set_gnss(fix_at(gnss_utc)).unwrap();
    board.advance(Duration::from_secs(3)).unwrap();
    let g = gxas(&mut shc);
    assert_eq!(g.gnss_flags(), 0b11111);
    let gnss_now = gnss_utc + (board.now() - gnss_at);
    assert!(
        apart(board.rtc().unwrap(), gnss_now) < 1.0,
        "the board's clock is the GNSS's"
    );
    assert_eq!(g.utc()[0], 22, "an hour later than 21:00");

    // Once only: the receiver's UTC jumps 10 minutes; the board keeps its clock, and its flag of
    // time synchronised falls within the 2 s of its comparison (Command_GNSS.cpp:88-104).
    let clock = board.rtc().unwrap();
    let jumped_at = board.now();
    board
        .set_gnss(fix_at(gnss_now + Duration::from_secs(600)))
        .unwrap();
    board.advance(Duration::from_secs(5)).unwrap();
    let g = gxas(&mut shc);
    assert_eq!(g.gnss_flags() & 0b00111, 0b00011, "valid, not synchronised");
    assert!(
        apart(board.rtc().unwrap(), clock + (board.now() - jumped_at)) < 0.01,
        "not set again"
    );

    // Away from home (a sync), the board stops reading the GNSS (Command_GNSS.cpp:33): its last
    // fix ages past 2 s, and every flag falls but « present ».
    let g = gxas(&mut shc);
    assert_eq!(
        sync_at(&mut shc, g.lst_hours(), 1.0, 30.0).unwrap(),
        b"N/A#"
    );
    assert!(!gxas(&mut shc).at_home());
    board.advance(Duration::from_secs(3)).unwrap();
    assert_eq!(gxas(&mut shc).gnss_flags(), 0b00001, "away from home");

    // Back at home (`:hF#`), the board reads it again: the fix comes back, the clock is not set.
    let mut usb = board.link(Port::Usb);
    assert_eq!(usb.exchange(b":hF#", QUIET).unwrap(), b"1");
    board.advance(Duration::from_secs(3)).unwrap();
    let g = gxas(&mut shc);
    assert!(g.at_home());
    assert_eq!(
        g.gnss_flags() & 0b00111,
        0b00011,
        "valid again, still not synchronised"
    );

    // A restart is a new start: at home with the fix, the board sets its clock again.
    board.restart(Duration::from_secs(1)).unwrap();
    board.advance(Duration::from_secs(7)).unwrap();
    let g = gxas(&mut shc);
    assert_eq!(g.gnss_flags() & 0b00111, 0b00111);
    let gnss_now = gnss_now + Duration::from_secs(600) + (board.now() - jumped_at);
    assert!(apart(board.rtc().unwrap(), gnss_now) < 1.0);
}

#[test]
fn point_12_a_receiver_that_appears_after_the_start_is_not_read_until_the_next_start() {
    // The firmware looks for the receiver once, at the end of its setup (Application.cpp:125-130):
    // a receiver plugged in later is not read (Command_GNSS.cpp:33), its flags stay at 0, the
    // clock is not set; a restart finds it.
    let board = altaz_board();
    let mut shc = board.link(Port::Shc);
    let rtc = board.rtc().unwrap();
    board
        .set_gnss(fix_at(rtc + Duration::from_secs(3600)))
        .unwrap();
    board.advance(Duration::from_secs(5)).unwrap();
    assert_eq!(gxas(&mut shc).gnss_flags(), 0);
    assert!(apart(board.rtc().unwrap(), rtc + Duration::from_secs(5)) < 0.1);

    board.restart(Duration::from_secs(1)).unwrap();
    board.advance(Duration::from_secs(7)).unwrap();
    assert_eq!(gxas(&mut shc).gnss_flags(), 0b11111);
    assert_eq!(gxas(&mut shc).utc()[0], 22);
}

#[test]
fn point_12_a_board_that_left_home_without_a_fix_sets_its_clock_once_back_home() {
    // Degradation S63: « Une carte qui quitte la maison sans fix ne se mettra plus à l'heure du
    // GNSS avant d'y revenir ». The once-after-start setting waits for a valid fix at home
    // (Command_GNSS.cpp:40-55): a fix that comes while the mount is away is not read; back at
    // home, the board reads it and sets its clock.
    let board = Board::new(Config::default()).unwrap();
    board.set_gnss(Gnss::NoFix).unwrap();
    board.power_on().unwrap();
    let board = altaz(board);
    let mut shc = board.link(Port::Shc);
    let mut usb = board.link(Port::Usb);
    let g = gxas(&mut shc);
    assert_eq!(
        sync_at(&mut shc, g.lst_hours(), 1.0, 30.0).unwrap(),
        b"N/A#"
    );
    let rtc = board.rtc().unwrap();
    let gnss_at = board.now();
    let gnss_utc = rtc + Duration::from_secs(3600);
    board.set_gnss(fix_at(gnss_utc)).unwrap();
    board.advance(Duration::from_secs(5)).unwrap();
    let g = gxas(&mut shc);
    assert!(!g.at_home());
    assert_eq!(
        g.gnss_flags(),
        0b00001,
        "away from home, the fix is not read"
    );
    assert!(apart(board.rtc().unwrap(), rtc + Duration::from_secs(5)) < 0.1);

    assert_eq!(usb.exchange(b":hF#", QUIET).unwrap(), b"1");
    board.advance(Duration::from_secs(3)).unwrap();
    let g = gxas(&mut shc);
    assert_eq!(
        g.gnss_flags() & 0b00111,
        0b00111,
        "back at home: read, and the clock set"
    );
    assert!(apart(board.rtc().unwrap(), gnss_utc + (board.now() - gnss_at)) < 1.0);
}

// --- 13. The board's clock through a power cut ------------------------------------------------

#[test]
fn point_13_the_clock_after_a_power_cut_is_kept_or_lost_as_the_test_sets_it() {
    let board = altaz_board();
    let mut shc = board.link(Port::Shc);
    let mut usb = board.link(Port::Usb);
    // The time set by hand (`:SXT2`, as a user would) to 2026-10-15T20:00:00Z.
    let set = Duration::from_secs(1_792_094_400);
    assert_eq!(usb.exchange(b":SXT2,1792094400#", QUIET).unwrap(), b"1");
    let set_at = board.now();

    // Kept, the default: the clock ran through a cut of a minute.
    board.restart(Duration::from_secs(60)).unwrap();
    board.advance(BOOT).unwrap();
    let elapsed = board.now() - set_at;
    assert!(apart(board.rtc().unwrap(), set + elapsed) < 1.0);
    assert_eq!(gxas(&mut shc).utc()[..2], [20, 1], "20:01");

    // Lost: at power-on, the clock reads what the test chose, here 2026-01-01T00:00:00Z, and runs
    // from there.
    let lost = Duration::from_secs(1_767_225_600);
    board.set_rtc_after_power_cut(RtcAfterPowerCut::Lost(lost));
    board.restart(Duration::from_secs(60)).unwrap();
    let on_at = board.now();
    board.advance(BOOT).unwrap();
    assert!(apart(board.rtc().unwrap(), lost + (board.now() - on_at)) < 1.0);
    let g = gxas(&mut shc);
    assert_eq!(g.utc(), [0, 0, 4, 1, 1, 26], "00:00:04 on 01/01/26");

    // The firmware's own reboot (`:$!#`) is not a power cut: the clock goes on.
    let before = board.rtc().unwrap();
    let before_at = board.now();
    usb.exchange(b":$!#", QUIET).unwrap();
    board.advance(Duration::from_secs(6)).unwrap();
    assert_eq!(board.reboots(), 2, "the firmware rebooted");
    assert!(apart(board.rtc().unwrap(), before + (board.now() - before_at)) < 1.0);

    // Lost, with a GNSS fix at home: the board, started on the wrong date, sets its clock to the
    // GNSS's after its start (degradation S63).
    let gnss_utc = set + (board.now() - set_at);
    let gnss_at = board.now();
    board.set_gnss(fix_at(gnss_utc)).unwrap();
    board.restart(Duration::from_secs(60)).unwrap();
    board.advance(Duration::from_secs(7)).unwrap();
    let g = gxas(&mut shc);
    assert_eq!(g.gnss_flags() & 0b00111, 0b00111);
    assert!(apart(board.rtc().unwrap(), gnss_utc + (board.now() - gnss_at)) < 1.0);
}

// --- 14. An action at the passage of a frame ---------------------------------------------------

/// Reads `link` until `count` replies have come, each ending at `#` or being the one character of
/// the commands that answer with one (`one_char`, in order); stops at the first silence of
/// `QUIET`.
fn replies(link: &mut Link, one_char: &[bool]) -> Vec<Vec<u8>> {
    let mut out = Vec::new();
    for &one in one_char {
        let mut reply = Vec::new();
        let mut byte = [0u8; 1];
        link.set_read_timeout(QUIET);
        loop {
            match link.read(&mut byte) {
                Ok(_) => {
                    reply.push(byte[0]);
                    if one || byte[0] == b'#' {
                        break;
                    }
                }
                Err(e) if e.kind() == io::ErrorKind::TimedOut => break,
                Err(e) => panic!("{e}"),
            }
        }
        out.push(reply);
    }
    out
}

/// Cyclops poses P with `:SrL`, then sends `:SdL` and `:CM#` in one block on the hand-controller
/// port; with `trigger`, another client's `:SrL` of `other_ra` is written on the USB port at the
/// passage of that `:SdL`. Returns what the board answered on each port, the reading after the
/// sync, the instant the block was written and the instant the trigger fired.
struct Passage {
    shc: Vec<Vec<u8>>,
    usb: Vec<u8>,
    after: Gxas,
    sent: Duration,
    fired: Option<Duration>,
    p_ra: f64,
    other_ra: f64,
}

fn sync_with_a_frame_between(trigger: bool) -> Passage {
    let board = altaz_board();
    let mut shc = board.link(Port::Shc);
    let mut usb = board.link(Port::Usb);
    let lst = gxas(&mut shc).lst_hours();
    let p_ra = ((lst + 1.0) * 15.0).rem_euclid(360.0);
    let other_ra = ((lst - 1.0) * 15.0).rem_euclid(360.0);
    assert_eq!(ask(&mut shc, &srl(p_ra), true, QUIET).unwrap(), b"1");

    let sdl_frame = sdl(30.0);
    let armed = trigger.then(|| {
        board
            .on_passage(
                Port::Shc,
                &sdl_frame,
                1,
                Action::Write(Port::Usb, srl(other_ra)),
            )
            .unwrap()
    });
    let sent = board.now();
    shc.write_all(&[sdl_frame.as_slice(), b":CM#"].concat())
        .unwrap();
    let shc_replies = replies(&mut shc, &[true, false]);
    let usb_reply = usb.read_now();
    Passage {
        shc: shc_replies,
        usb: usb_reply,
        after: gxas(&mut shc),
        sent,
        fired: armed.and_then(|t| board.fired(t)),
        p_ra,
        other_ra,
    }
}

#[test]
fn point_14_an_action_at_the_passage_of_a_frame() {
    // Without a trigger, the block lands as Cyclops wrote it: the sync is on P.
    let alone = sync_with_a_frame_between(false);
    assert_eq!(alone.shc, [b"1".to_vec(), b"N/A#".to_vec()]);
    assert!(alone.usb.is_empty());
    assert_eq!(alone.fired, None);
    assert!(ra_gap_arcsec(alone.after.ra_hours(), alone.p_ra / 15.0) < 1.0);
    assert!(ra_gap_arcsec(alone.after.target_ra_hours(), alone.p_ra / 15.0) < 1.0);

    // With it, the other client's `:SrL` reaches the board between Cyclops's `:SdL` and `:CM#`,
    // though Cyclops wrote them in one block: its sync lands on the other client's right
    // ascension, with Cyclops's declination.
    let between = sync_with_a_frame_between(true);
    assert_eq!(between.shc, [b"1".to_vec(), b"N/A#".to_vec()]);
    assert_eq!(between.usb, b"1", "the other client's `:SrL` was answered");
    assert!(ra_gap_arcsec(between.after.ra_hours(), between.other_ra / 15.0) < 1.0);
    assert!(ra_gap_arcsec(between.after.target_ra_hours(), between.other_ra / 15.0) < 1.0);
    assert!((between.after.dec_deg() - 30.0).abs() * 3600.0 < 1.0);

    // Aimed at the frame: the action ran when the last byte of `:SdL…#` (18 bytes) had passed
    // the line, before the `:CM#` that follows it on the same line (4 bytes more).
    let fired = between.fired.expect("the trigger fired");
    assert_eq!(fired, between.sent + SHC_BYTE * 18);

    // Deterministic, as the rest: the same calls give the same instants and the same state.
    let again = sync_with_a_frame_between(true);
    assert_eq!(again.fired, between.fired);
    assert_eq!(again.after.raw, between.after.raw);
    let control = sync_with_a_frame_between(false);
    assert_eq!(control.after.raw, alone.after.raw);
}

#[test]
fn point_14_the_kth_occurrence_holds_the_loop_cuts_a_line_or_restarts_the_board() {
    let board = altaz_board();
    let mut shc = board.link(Port::Shc);

    // The 2nd `:GVP#` holds the loop 500 ms: the first is answered at once, the second late.
    let hold = board
        .on_passage(
            Port::Shc,
            b":GVP#",
            2,
            Action::HoldLoop(Duration::from_millis(500)),
        )
        .unwrap();
    assert_eq!(
        ask(&mut shc, b":GVP#", false, QUIET).unwrap(),
        b"TeenAstro#"
    );
    assert_eq!(board.fired(hold), None, "not at the first occurrence");
    let sent = board.now();
    assert_eq!(
        ask(&mut shc, b":GVP#", false, Duration::from_millis(30)),
        None
    );
    let at = board.fired(hold).expect("fired at the second");
    assert_eq!(at, sent + SHC_BYTE * 5);
    assert_eq!(
        ask(&mut shc, b"", false, Duration::from_secs(1)).unwrap(),
        b"TeenAstro#"
    );
    assert!(board.now() >= at + Duration::from_millis(500));

    // A cut of the line from the board, at the passage of `:GVN#`: its reply is lost; the test
    // restores the line.
    let cut = board
        .on_passage(
            Port::Shc,
            b":GVN#",
            1,
            Action::CutLine(Port::Shc, Direction::FromBoard),
        )
        .unwrap();
    assert_eq!(ask(&mut shc, b":GVN#", false, QUIET), None);
    assert!(board.fired(cut).is_some());
    board.cut_line(Port::Shc, Direction::FromBoard, false);
    assert_eq!(ask(&mut shc, b":GVN#", false, QUIET).unwrap(), b"1.6.12#");

    // A power cut of a second at the passage of `:CM#`: no reply, the board off at once, then
    // silent until its setup ends (3.46 s), in its power-on state; not one of its own reboots.
    let reboots = board.reboots();
    let restart = board
        .on_passage(
            Port::Shc,
            b":CM#",
            1,
            Action::Restart(Duration::from_secs(1)),
        )
        .unwrap();
    let lst = gxas(&mut shc).lst_hours();
    assert_eq!(sync_at(&mut shc, lst, 1.0, 30.0), None);
    let at = board.fired(restart).expect("fired");
    assert!(
        !board.is_on(),
        "off, {:?} after the passage",
        board.now() - at
    );
    board
        .advance(at + Duration::from_millis(1_000 + 3_400) - board.now())
        .unwrap();
    assert!(board.is_on());
    assert_eq!(ask(&mut shc, b":GVP#", false, QUIET), None, "in its setup");
    board
        .advance(at + Duration::from_secs(5) - board.now())
        .unwrap();
    assert_eq!(board.reboots(), reboots);
    let g = gxas(&mut shc);
    assert!(!g.tracking() && g.at_home(), "the power-on state");

    // A trigger that has not fired can be disarmed; one that fired, not twice.
    let disarmed = board
        .on_passage(
            Port::Shc,
            b":GVP#",
            1,
            Action::HoldLoop(Duration::from_secs(5)),
        )
        .unwrap();
    assert!(board.disarm(disarmed));
    assert!(!board.disarm(hold));
    assert_eq!(
        ask(&mut shc, b":GVP#", false, QUIET).unwrap(),
        b"TeenAstro#"
    );
    assert_eq!(board.fired(disarmed), None);
}
