// SOURCE: cyclops — 4_Firmware/fake-mount/tests/guiding.rs, where the board advances a guide's target (1.6.12)
// AUTHOR: engineer
// DATE: 2026-10-18 (the debug reads, now in the closed set: 2026-10-23, #202)
// STATUS: active
//
// TeenAstro 1.6.12 (`dbf2e36`, « fix for lost of ticks during recentering ») moved the advance of
// the axis target of the ST4 guiding, of the hand moves (`:Me#`, `:Mw#`, `:Mn#`, `:Ms#`,
// GuidingRecenter) and of the moves at a rate (`:M1…#`, `:M2…#`, GuidingAtRate) out of the main
// loop, where 1.6.11 made it once per sidereal tick the loop saw (`MountGuiding.cpp:123-157` and
// `TelTimer.hpp:155-166` at `efe66bd`: a tick the loop missed was lost), into the sidereal
// interrupt, every tick, motors on (`Timer.cpp:287-306` at `dbf2e36`). The contract,
// `7_Docs/contrat-teenastro.md`, cites this test where it says so.
//
// The debug reads `:GXDP<n>#` (the axes' targets, `Command_GX.cpp`), in the closed set since #202
// (contract § 3.1), go on the USB port, as in `rate_offset.rs`: to see the axes at the instant
// without taking Cyclops's line.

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

/// The target, the consigne, of axis `axis` (0 or 1), in steps (`:GXDP2#`, `:GXDP3#`).
fn consigne(usb: &mut Link, axis: usize) -> i64 {
    let frame = format!(":GXDP{}#", axis + 2);
    let reply = ask(usb, frame.as_bytes(), false, QUIET).unwrap_or_else(|| panic!("{frame}"));
    let text = String::from_utf8(reply).unwrap();
    text.trim_end_matches('#')
        .parse::<f64>()
        .unwrap_or_else(|e| panic!("{frame} {text}: {e}")) as i64
}

#[test]
fn a_hand_move_advances_its_target_in_the_interrupt_while_the_loop_is_held() {
    // Two boards, the same frames at the same instants, tracking stopped: a hand move of 3 s;
    // on the second, the main loop is held for those 3 s (`Board::hold_loop`, a focuser command
    // of another client, contract § 2.2, holds it 500 ms). The target moves as much on both:
    // the interrupt advances it, the loop does not have to see the ticks. On 1.6.11 the held
    // board's target stood still during the hold.
    const MOVE: Duration = Duration::from_secs(3);
    for (axis, start, stop) in [(0, ":Me#", ":Qe#"), (1, ":Mn#", ":Qn#")] {
        let mut moved = Vec::new();
        for held in [false, true] {
            let (board, mut shc, mut usb) = quiet_board();
            let lst = gxas(&mut shc).lst_hours();
            assert_eq!(sync_at(&mut shc, lst, 1.0, 30.0).unwrap(), b"N/A#");
            assert_eq!(ask(&mut shc, b":Td#", true, QUIET), Some(b"1".to_vec()));
            let c0 = consigne(&mut usb, axis);
            assert_eq!(
                ask(&mut shc, start.as_bytes(), true, QUIET),
                None,
                "{start}"
            );
            assert_eq!(
                gxas(&mut shc).guiding_state(),
                3,
                "{start}: GuidingRecenter"
            );
            if held {
                board.hold_loop(MOVE).unwrap();
            }
            board.advance(MOVE).unwrap();
            moved.push((consigne(&mut usb, axis) - c0) as f64);
            assert_eq!(ask(&mut shc, stop.as_bytes(), true, QUIET), None, "{stop}");
        }
        assert!(
            moved[0].abs() > 3_000.0,
            "{start} moves axis {axis}: {moved:?}"
        );
        // As in `rate_offset.rs`: how the guide's steps fall on the ticks, within 2 % and 6 steps.
        assert!(
            (moved[1] - moved[0]).abs() <= 0.02 * moved[0].abs() + 6.0,
            "{start}: the loop held, the target moved {} steps for {}",
            moved[1],
            moved[0]
        );
    }
}
