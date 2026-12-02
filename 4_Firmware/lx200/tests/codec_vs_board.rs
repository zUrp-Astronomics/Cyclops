// SOURCE: cyclops — 4_Firmware/lx200/tests/codec_vs_board.rs, the server's bytes against the board's
// AUTHOR: engineer
// DATE: 2026-10-17 (the fake mount at TeenAstro 1.6.12: 2026-10-18, #205)
// STATUS: active
//
// The same frames to the server and to the board — the TeenAstro 1.6.12 firmware itself, the fake
// mount (4_Firmware/fake-mount/) — and their replies compared, for every frame whose form must be
// TeenAstro's (#131, point 2): the reading of a position in both precisions, and the forms of a
// target that `:Sr`/`:Sd` accept or refuse. The deviations E8 § 4 wants are listed in
// DEVIATIONS below, each with its reason; every other reply must be the board's, byte for byte.
//
// How a position is compared. The board writes its position (`:GR#`, `:GD#`) and its target
// (`:Gr#`, `:Gd#`) with the same two functions of its codec (`MU/Command_G.cpp:20-28` and
// `:118-127, 203-213`: `doubleToHms`, `doubleToDms`); only its target can be set from outside to an
// exact value, by `:SrL`/`:SdL` (decimal degrees, read by strtod). So each value is posed on the
// board as its target and given to the server as its position, from the same decimal string (strtod
// and Rust's parser both round correctly: the same double), and the board's `:Gr#`/`:Gd#` are
// compared with the server's `:GR#`/`:GD#`. The server's connection shows itself as Stellarium (a
// lone `#`): J2000, the position served as given, no conversion.
//
// The type of mount (#267): the board set to each of its four types by `:S!n#` (it reboots), the
// ACK and the first byte of `:GW#` asked of both, the server serving the same type.

mod common;

use std::io::{ErrorKind, Read, Write};
use std::time::Duration;

use common::*;
use cyclops_fake_mount::{Board, Config, Link, Port};
use cyclops_lx200::astro::Equatorial;
use cyclops_lx200::mount::MountType;
use cyclops_lx200::server::ScReply;

/// The deviations E8 § 4 wants from the board's acceptance of a target: (frame, precision of the
/// connection when sent, why). The server answers `1` where the board answers `0`.
const DEVIATIONS: &[(&[u8], bool, &str)] = &[
    (
        b":Sr05:34.5#",
        true,
        "E8 § 2.3: :Sr reads the short form in high precision too (INDI follows the format it read)",
    ),
    (
        b":Sr05:34.x#",
        true,
        "the short form in high precision, with upstream's quirk on the tenth ('x' - '0' = 72)",
    ),
    (
        b":Sr05:34:32#",
        false,
        "E8 § 2.3: :Sr reads the long form in low precision too (Stellarium always sends it)",
    ),
    (
        b":Sr 05:34:32#",
        false,
        "the long form in low precision (the space dropped, as the board drops it)",
    ),
    (b":Sr23:59:59#", false, "the long form in low precision"),
    (b":Sr00:00:00#", false, "the long form in low precision"),
    (
        b":Sr05:xx:yy#",
        false,
        "the long form in low precision, with upstream's quirk (05:00:00)",
    ),
    (
        b":Sr+5:34:32#",
        false,
        "the long form in low precision, with upstream's quirk (strtol reads +5)",
    ),
    (
        b":Sr\t5:34:32#",
        false,
        "the long form in low precision, a tab before the hours (strtol skips it, as the board)",
    ),
    (
        b":Sr05:\x0b4:32#",
        false,
        "the long form in low precision, a VT before the minutes (strtol skips it, as the board)",
    ),
    (
        b":Sr05:\t\t:00#",
        false,
        "the long form in low precision, minutes of white space only (no digit: 0, as the board)",
    ),
    (
        b":Sd+22*00#",
        true,
        "E8 § 2.3: :Sd reads the short form in high precision too",
    ),
    (b":Sd-05*30#", true, "the short form in high precision"),
];

/// The forms of `:Sr` sent to both, in both precisions.
const SR_FORMS: &[&[u8]] = &[
    b":Sr05:34:32#",
    b":Sr05:34.5#",
    b":Sr 05:34:32#",
    b":Sr5:34:32#",
    b":Sr05:34:3#",
    b":Sr24:00:00#",
    b":Sr23:59:59#",
    b":Sr00:00:00#",
    b":Sr05:60:00#",
    b":Sr05:34:60#",
    b":Sr05-34-32#",
    b":Sr05:34:32.5#",
    b":Sr05:xx:yy#",
    b":Sr05:34.x#",
    b":SrAB:34:32#",
    b":Sr-1:34:32#",
    b":Sr+5:34:32#",
    // White space other than spaces, CR and LF reaches the codec: strtol skips it.
    b":Sr\t5:34:32#",
    b":Sr05:\x0b4:32#",
    b":Sr05:\t\t:00#",
    b":Sr#",
];

/// The forms of `:Sd` sent to both, in both precisions.
const SD_FORMS: &[&[u8]] = &[
    b":Sd+22*00:52#",
    b":Sd+22\xdf00:52#",
    b":Sd+22:00:52#",
    b":Sd+22*00'52#",
    b":Sd+22*00#",
    b":Sd-05*30:00#",
    b":Sd-05*30#",
    b":Sd+90*00:00#",
    b":Sd-90*00:00#",
    b":Sd+91*00:00#",
    b":Sd22*00:52#",
    b":Sd+22*60:00#",
    b":Sd+22*00:60#",
    b":Sd+22x00:52#",
    b":Sd+22*00x52#",
    b":Sd +22*00:52#",
    b":Sd+22*0:52#",
    b":Sd+22*00:5#",
    b":Sd+ 2*00:52#",
    b":Sd+22*00:52:#",
    b":Sd+22*\x0c0:52#",
    b":Sd+22*00:\t\t#",
    b":Sd#",
];

/// The board, booted, and its USB port (no line time: the comparison is of bytes, not delays).
fn board() -> (Board, Link) {
    let board = Board::start(Config::default()).expect("the board powers on");
    board.advance(Duration::from_secs(4)).unwrap();
    let link = board.link(Port::Usb);
    (board, link)
}

/// A frame to the board, and what it answers: up to `#`, or its one character, or nothing.
fn board_ask(link: &mut Link, frame: &[u8], one_char: bool) -> Vec<u8> {
    link.write_all(frame).unwrap();
    link.set_read_timeout(Duration::from_millis(50));
    let mut reply = Vec::new();
    let mut byte = [0u8; 1];
    loop {
        match link.read(&mut byte) {
            Ok(1) => {
                reply.push(byte[0]);
                if byte[0] == b'#' || one_char {
                    return reply;
                }
            }
            Ok(_) => return reply,
            Err(e) if e.kind() == ErrorKind::TimedOut => return reply,
            Err(e) => panic!("{e}"),
        }
    }
}

/// A frame to the server: what it answers, as for the board.
fn server_ask(c: &mut Client, frame: &[u8], one_char: bool) -> Vec<u8> {
    if one_char {
        c.send(frame);
        c.within(Duration::from_millis(100))
    } else {
        c.ask(frame)
    }
}

/// Both sides to the same precision: `:U#` to the board (global) and to the connection.
fn set_precision(link: &mut Link, c: &mut Client, high: &mut bool, want: bool) {
    if *high != want {
        assert_eq!(board_ask(link, b":U#", true), b"");
        c.tell(b"#:U#");
        *high = want;
    }
}

/// Pseudo-random positions, the same at every run.
fn positions() -> Vec<(String, String)> {
    let mut v: Vec<(f64, f64)> = vec![
        (0.0, 0.0),
        (0.000001, -0.000001),
        (83.633333333, 22.014444444),
        (179.999999999, 89.999999999),
        (359.999999999, -89.999999999),
        (359.99, -0.5),
        (15.0, 0.000138889),
        (14.999999999, -0.000138888),
        (7.5, 45.0),
        (7.502083333, 45.008333333),
        (293.123456789, -12.345678901),
    ];
    // Values one nanodegree around whole seconds of time and of arc: where the rounding turns.
    for k in [1.0, 59.0, 3599.0, 43_199.0] {
        let ra = k * 15.0 / 3600.0;
        let dec = k / 3600.0;
        v.push((ra - 1e-9, dec - 1e-9));
        v.push((ra + 1e-9, -dec + 1e-9));
    }
    let mut x: u64 = 0x2026_1017;
    let mut next = || {
        x = x
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (x >> 11) as f64 / (1u64 << 53) as f64
    };
    for _ in 0..300 {
        v.push((next() * 360.0, next() * 180.0 - 90.0));
    }
    v.into_iter()
        .map(|(ra, dec)| {
            (
                format!("{:.9}", ra.min(359.999_999_999)),
                format!("{dec:+.9}"),
            )
        })
        .collect()
}

#[test]
fn a_position_is_read_in_the_boards_bytes_in_both_precisions() {
    let (_board, mut link) = board();
    let stub = StubMount::new(None);
    let position = std::sync::Arc::clone(&stub.position);
    let run = start_with(Box::new(stub), TestClock::at(evening()), ScReply::One, 1);
    let mut c = run.client(0);
    c.tell(b"#");
    let mut high = true;
    let values = positions();
    let mut compared = 0;
    for want_high in [true, false] {
        set_precision(&mut link, &mut c, &mut high, want_high);
        for (ra, dec) in &values {
            assert_eq!(
                board_ask(&mut link, format!(":SrL{ra}#").as_bytes(), true),
                b"1",
                "{ra}"
            );
            assert_eq!(
                board_ask(&mut link, format!(":SdL{dec}#").as_bytes(), true),
                b"1",
                "{dec}"
            );
            *position.lock().unwrap() = Some(Equatorial {
                ra_deg: ra.parse().unwrap(),
                dec_deg: dec.parse().unwrap(),
            });
            let board_ra = board_ask(&mut link, b":Gr#", false);
            let board_dec = board_ask(&mut link, b":Gd#", false);
            assert_eq!(
                String::from_utf8_lossy(&c.ask(b"#:GR#")),
                String::from_utf8_lossy(&board_ra),
                "RA {ra}°, high precision {high}"
            );
            assert_eq!(
                String::from_utf8_lossy(&c.ask(b"#:GD#")),
                String::from_utf8_lossy(&board_dec),
                "Dec {dec}°, high precision {high}"
            );
            compared += 2;
        }
    }
    assert_eq!(compared, values.len() * 4);
}

#[test]
fn a_target_form_is_accepted_or_refused_as_the_board_does_but_for_the_listed_deviations() {
    let (_board, mut link) = board();
    let run = start_sim(std::time::Duration::ZERO, TestClock::at(evening()));
    let mut c = run.client(0);
    c.tell(b"#");
    let mut high = true;
    let mut deviations_seen = Vec::new();
    for want_high in [true, false] {
        set_precision(&mut link, &mut c, &mut high, want_high);
        for (forms, readback) in [(SR_FORMS, &b":Gr#"[..]), (SD_FORMS, b":Gd#")] {
            for &frame in forms {
                let board_reply = board_ask(&mut link, frame, true);
                let server_reply = server_ask(&mut c, &[b"#", frame].concat(), true);
                let deviation = DEVIATIONS
                    .iter()
                    .find(|(f, h, _)| *f == frame && *h == high);
                let shown = String::from_utf8_lossy(frame);
                match deviation {
                    Some((_, _, why)) => {
                        assert_eq!(
                            (&server_reply[..], &board_reply[..]),
                            (&b"1"[..], &b"0"[..]),
                            "{shown}, high {high}: listed deviation ({why})"
                        );
                        deviations_seen.push((frame, high));
                    }
                    None => assert_eq!(
                        String::from_utf8_lossy(&server_reply),
                        String::from_utf8_lossy(&board_reply),
                        "{shown}, high precision {high}"
                    ),
                }
                // Accepted by both: the target read back is the board's.
                if board_reply == b"1" && server_reply == b"1" {
                    assert_eq!(
                        String::from_utf8_lossy(&server_ask(
                            &mut c,
                            &[b"#", readback].concat(),
                            false
                        )),
                        String::from_utf8_lossy(&board_ask(&mut link, readback, false)),
                        "{shown} read back, high precision {high}"
                    );
                }
            }
        }
    }
    // Every listed deviation was met: the list says no more than the server does.
    assert_eq!(
        deviations_seen.len(),
        DEVIATIONS.len(),
        "{deviations_seen:?}"
    );
}

#[test]
fn the_ack_and_gw_give_the_board_s_letter_for_each_mount_type() {
    let (board, mut link) = board();
    // `:S!n#`, n in the board's order (`MountTypes.h:21`), its reply `1`, then its reboot.
    for (n, mount_type) in [
        (1, MountType::GermanEquatorial),
        (2, MountType::Fork),
        (3, MountType::AltAz),
        (4, MountType::ForkAltAz),
    ] {
        assert_eq!(
            board_ask(&mut link, format!(":S!{n}#").as_bytes(), true),
            b"1",
            "{mount_type:?}"
        );
        board.advance(Duration::from_secs(6)).unwrap();
        let mut stub = StubMount::new(Some(Equatorial::new(0.0, 0.0)));
        stub.mount_type = mount_type;
        let run = start_with(Box::new(stub), TestClock::at(evening()), ScReply::One, 1);
        let mut c = run.client(0);
        let board_ack = board_ask(&mut link, b"\x06", true);
        assert_eq!(board_ack.len(), 1, "{mount_type:?}: {board_ack:?}");
        assert_eq!(
            server_ask(&mut c, b"\x06", true),
            board_ack,
            "{mount_type:?}"
        );
        assert_eq!(board_ack, [mount_type.letter()], "{mount_type:?}");
        // `:GW#`'s first byte; the others are the board's tracking and alignment, not compared.
        let board_gw = board_ask(&mut link, b":GW#", false);
        let server_gw = c.ask(b":GW#");
        assert_eq!(server_gw[0], board_gw[0], "{mount_type:?}: {board_gw:?}");
    }
}
