// SOURCE: cyclops — 4_Firmware/fake-mount/tests/wire.rs, the TeenAstro firmware driven end to end
// AUTHOR: engineer
// DATE: 2026-10-15
// STATUS: active
//
// The firmware of the board, driven through the client's interface (`Link`): a command of the
// contract's closed set and its reply, a `:GXAS#` packet checked as the contract says, a sync and
// its read-back, virtual time seen in what the board reports, a restart, and a second client that
// sees the shared state. Plus what makes the suite trustworthy: the same calls give the same bytes
// at the same instants, and the line runs at its rate.

mod common;

use std::io::Write;
use std::time::{Duration, Instant};

use common::*;
use cyclops_fake_mount::{Board, Config, Direction, Port};

/// One byte at 57 600 bauds, 10 bits: 173.6 µs, in whole nanoseconds.
const SHC_BYTE: Duration = Duration::from_nanos(173_611);

#[test]
fn a_command_of_the_closed_set_gets_its_reply_on_the_hand_controller_port() {
    let board = Board::start(Config::default()).unwrap();
    board.advance(BOOT).unwrap();
    let mut shc = board.link(Port::Shc);
    let sent = board.now();
    assert_eq!(
        ask(&mut shc, b":GVP#", false, QUIET).unwrap(),
        b"TeenAstro#"
    );
    // 5 bytes out, 10 back, each 173.6 µs on the line: the reply cannot come sooner.
    assert!(board.now() - sent >= SHC_BYTE * 15);
    assert_eq!(ask(&mut shc, b":GVN#", false, QUIET).unwrap(), b"1.6.12#");
    assert_eq!(ask(&mut shc, b":GXrg#", false, QUIET).unwrap(), b"n#");
}

#[test]
fn gxas_is_136_base64_characters_and_a_hash_with_its_checksum() {
    let board = altaz_board();
    let mut shc = board.link(Port::Shc);
    let reply = ask(&mut shc, b":GXAS#", false, QUIET).unwrap();
    // § 5.2, step 1: 136 characters of the standard alphabet, then `#`, nothing else.
    assert_eq!(reply.len(), 137);
    assert_eq!(reply[136], b'#');
    assert!(
        reply[..136]
            .iter()
            .all(|c| c.is_ascii_alphanumeric() || *c == b'+' || *c == b'/')
    );
    // Steps 2 and 3: 102 bytes whose byte 101 is the XOR of bytes 0 to 100.
    let g = Gxas::parse(&reply).unwrap();
    assert_eq!(g.raw[..101].iter().fold(0u8, |x, b| x ^ b), g.raw[101]);
    // § 5.3: what the board is. Alt-az (H3), motors on (H4), no encoders, no focuser; at home,
    // not tracking, no error, no goto.
    assert_eq!(g.mount_type(), 3);
    assert!(g.motors_on() && !g.encoders_on() && !g.focuser());
    assert!(g.at_home() && !g.tracking() && !g.slewing());
    assert_eq!((g.error(), g.goto_state(), g.park()), (0, 0, 0));
    // Its clock: the configured instant, 2026-10-14T21:00:00Z, a few seconds later.
    let [h, m, s, month, day, year] = g.utc();
    assert_eq!((h, m, month, day, year), (21, 0, 10, 14, 26));
    assert!(s < 20, "{s} s");
}

#[test]
fn a_sync_on_a_posed_target_reads_back_in_gxas() {
    let board = altaz_board();
    let mut shc = board.link(Port::Shc);
    let before = gxas(&mut shc);
    let ra = ((before.lst_hours() - 1.0) * 15.0).rem_euclid(360.0);
    let dec = 30.0;

    // § 6.2 steps 2 and 3: pose P, read it back as the target.
    assert_eq!(ask(&mut shc, &srl(ra), true, QUIET).unwrap(), b"1");
    assert_eq!(ask(&mut shc, &sdl(dec), true, QUIET).unwrap(), b"1");
    let posed = gxas(&mut shc);
    assert!((posed.target_ra_hours() * 15.0 - ra).abs() < 1e-9);
    assert!((posed.target_dec_deg() - dec).abs() < 1e-9);

    // Steps 4 and 5: the sync answers N/A#, and the position is P, to a step.
    assert_eq!(ask(&mut shc, b":CM#", false, QUIET).unwrap(), b"N/A#");
    let synced = gxas(&mut shc);
    assert!(
        ra_gap_arcsec(synced.ra_hours(), ra / 15.0) < 1.0,
        "{}",
        synced.ra_hours()
    );
    assert!(
        (synced.dec_deg() - dec).abs() * 3600.0 < 1.0,
        "{}",
        synced.dec_deg()
    );
    // The sync started the tracking, and the mount left home (§ 4.7).
    assert!(synced.tracking() && !synced.at_home());
    // The target is not touched by the sync.
    assert_eq!(synced.target_ra_hours(), posed.target_ra_hours());
    assert_eq!(synced.target_dec_deg(), posed.target_dec_deg());
}

#[test]
fn virtual_time_shows_in_the_clocks_the_board_reports() {
    let board = altaz_board();
    let mut shc = board.link(Port::Shc);
    let wall = Instant::now();
    let first = gxas(&mut shc);
    let t0 = board.now();
    board.advance(Duration::from_secs(3600)).unwrap();
    let second = gxas(&mut shc);
    let elapsed = (board.now() - t0).as_secs_f64();

    // UTC, to the second: one hour later.
    let seconds = |g: &Gxas| {
        let [h, m, s, ..] = g.utc();
        f64::from(h) * 3600.0 + f64::from(m) * 60.0 + f64::from(s)
    };
    assert!((seconds(&second) - seconds(&first) - elapsed).abs() <= 1.0);
    // Local sidereal time: one hour of solar time is 1.0027379 h sidereal; the board counts it in
    // hundredths of a sidereal second, from a timer of whole bus cycles.
    let lst_gain = (second.lst_hours() - first.lst_hours()) * 3600.0;
    assert!(
        (lst_gain - elapsed * 1.002_737_909_35).abs() < 0.05,
        "{lst_gain} sidereal s"
    );
    // An hour of the board took less than an hour of the wall: it was not waited. The property
    // itself, not a speed: how much less is the machine's.
    assert!(wall.elapsed() < Duration::from_secs(3600));
}

#[test]
fn a_restart_keeps_the_eeprom_and_comes_back_in_the_reboot_state() {
    let board = altaz_board();
    let mut shc = board.link(Port::Shc);
    let g = gxas(&mut shc);
    assert_eq!(
        sync_at(&mut shc, g.lst_hours(), 1.0, 30.0).unwrap(),
        b"N/A#"
    );
    assert!(gxas(&mut shc).tracking());

    // Off for two seconds: nothing answers, then the setup keeps Serial1 closed.
    board.restart(Duration::from_secs(2)).unwrap();
    assert!(ask(&mut shc, b":GVP#", false, Duration::from_secs(3)).is_none());
    board.advance(Duration::from_secs(1)).unwrap();
    assert_eq!(
        ask(&mut shc, b":GVP#", false, QUIET).unwrap(),
        b"TeenAstro#"
    );

    // F4: tracking stopped, target 0/0, at home; the mount type came back from the EEPROM.
    let g = gxas(&mut shc);
    assert!(!g.tracking() && g.at_home());
    assert_eq!((g.target_ra_hours(), g.target_dec_deg()), (0.0, 0.0));
    assert_eq!(g.mount_type(), 3);

    // The firmware's own reboot (`:$!#`, another client): the same, by itself.
    let mut usb = board.link(Port::Usb);
    assert_eq!(usb.exchange(b":$!#", QUIET).unwrap(), b"1");
    assert!(!board.is_on());
    assert_eq!(board.reboots(), 2);
    board.advance(BOOT + Duration::from_secs(1)).unwrap();
    assert!(board.is_on());
    assert_eq!(gxas(&mut shc).mount_type(), 3);

    // An erased EEPROM gives the factory settings back: a German mount.
    assert!(board.erase_eeprom().is_err(), "erasing needs the board off");
    board.power_off().unwrap();
    board.erase_eeprom().unwrap();
    assert_eq!(
        board.eeprom().unwrap(),
        vec![0xFF; cyclops_fake_mount::EEPROM_SIZE]
    );
    board.power_on().unwrap();
    board.advance(BOOT).unwrap();
    assert_eq!(gxas(&mut shc).mount_type(), 1);
}

#[test]
fn a_second_client_on_usb_shares_the_board_with_cyclops() {
    let board = altaz_board();
    let mut shc = board.link(Port::Shc);
    let mut usb = board.link(Port::Usb);

    // The other client poses a target and starts tracking; Cyclops sees both.
    assert_eq!(usb.exchange(&srl(123.25), QUIET).unwrap(), b"1");
    assert_eq!(usb.exchange(&sdl(-12.5), QUIET).unwrap(), b"1");
    assert!(usb.exchange(b":Te#", QUIET).unwrap().starts_with(b"1"));
    let seen = gxas(&mut shc);
    assert!((seen.target_ra_hours() * 15.0 - 123.25).abs() < 1e-9);
    assert!((seen.target_dec_deg() + 12.5).abs() < 1e-9);
    assert!(seen.tracking());

    // Cyclops poses its own; the other client reads it in its own `:GXAS#`.
    assert_eq!(ask(&mut shc, &srl(10.0), true, QUIET).unwrap(), b"1");
    let theirs = Gxas::parse(&usb.exchange(b":GXAS#", QUIET).unwrap()).unwrap();
    assert!((theirs.target_ra_hours() * 15.0 - 10.0).abs() < 1e-9);

    // The other client stops tracking; Cyclops sees it.
    usb.exchange(b":Td#", QUIET).unwrap();
    assert!(!gxas(&mut shc).tracking());
    // A reply goes to the port that asked, only (contract § 2.3).
    assert!(usb.read_now().is_empty());
}

/// Plays one exchange script on a fresh board; returns each byte Cyclops received with its instant.
fn script() -> Vec<(Duration, u8)> {
    let board = altaz_board();
    let mut shc = board.link(Port::Shc);
    let mut usb = board.link(Port::Usb);
    let mut seen = Vec::new();
    let mut record = |shc: &mut cyclops_fake_mount::Link, frame: &[u8]| {
        shc.write_all(frame).unwrap();
        let end = board.now() + Duration::from_millis(60);
        while board.now() < end {
            board.advance(Duration::from_micros(50)).unwrap();
            for b in shc.read_now() {
                seen.push((board.now(), b));
            }
        }
    };
    record(&mut shc, b":GXAS#");
    usb.exchange(b":Te#", QUIET).unwrap();
    record(&mut shc, &srl(200.0));
    record(&mut shc, &sdl(40.0));
    record(&mut shc, b":CM#");
    board.advance(Duration::from_secs(30)).unwrap();
    record(&mut shc, b":GXAS#");
    seen
}

#[test]
fn the_same_calls_give_the_same_bytes_at_the_same_instants() {
    let first = script();
    assert!(first.len() > 2 * 137);
    assert_eq!(first, script());
}

#[test]
fn the_hand_controller_line_carries_one_byte_every_173_6_microseconds() {
    let board = Board::start(Config::default()).unwrap();
    board.advance(BOOT).unwrap();
    let mut shc = board.link(Port::Shc);
    shc.write_all(b":GVP#").unwrap();
    let mut arrivals = Vec::new();
    let mut byte = [0u8; 1];
    use std::io::Read;
    while arrivals.len() < 10 {
        shc.read_exact(&mut byte).unwrap();
        arrivals.push(board.now());
    }
    for pair in arrivals.windows(2) {
        assert_eq!(pair[1] - pair[0], SHC_BYTE);
    }
    // A delay on the line shifts every byte, and keeps them in order.
    board.set_line_delay(Port::Shc, Direction::FromBoard, Duration::from_millis(30));
    let sent = board.now();
    assert_eq!(
        ask(&mut shc, b":GVP#", false, QUIET).unwrap(),
        b"TeenAstro#"
    );
    assert!(board.now() - sent >= Duration::from_millis(30) + SHC_BYTE * 15);
}
