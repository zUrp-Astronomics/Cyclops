// SOURCE: cyclops — 4_Firmware/liaison/tests/degradation.rs, the situations of the degradation that the liaison holds
// AUTHOR: engineer
// DATE: 2026-10-17 (the relay's situations, 1c: 2026-10-17, #147; the rate offset, K4: 2026-10-18, #163; a line that pollutes every reply: 2026-10-18, #215; the guards put to their case, the fields read from the socket: 2026-10-19, #252; H1, 1.6.11 and 1.6.12: 2026-10-18, #205, carried onto main 2026-10-21, #305, S12's other version moved to 1.6.13; the mount type blocks nothing, H3 read and published: 2026-10-21, #201; the time published, the Pi's clock never set: 2026-10-21, #310)
// STATUS: active
//
// The situations of `7_Docs/degradation-sync-teenastro.md` that bear on the line, the board and the
// liaison itself, outside the pointing's sequences (#142, point 1b), and those of the relay of the
// hand controller and of the lane's stop line (#147, point 1c): each has its test here, against
// the fake mount, named as the degradation names it (`deg_sNN_…`) when the name does not suppose a
// sequence of the pointing, under a name of 1c's own otherwise; and the liaison's part of the
// rate offset's situations, S71 to S88, with R14 (#163, K4). The degradation's § 12 says, for each
// situation, who holds it.

mod common;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use common::*;
use cyclops_fake_mount::{Board, Config as BoardConfig, Direction, Gnss, GnssFix, Passing, Port};
use cyclops_liaison::frame::{Rate, WriteFrame, ra_readback};
use cyclops_liaison::{Config, Setting};
use cyclops_messages::Reason;
use cyclops_messages::liaison::{
    Check, MountType, RateOffset, RateOwner, Session, TimeOrigin, action, event, unverified,
};
use serde_json::json;

const S: fn(u64) -> Duration = Duration::from_secs;
const MS: fn(u64) -> Duration = Duration::from_millis;

/// The D5 sequence, as the liaison plays it: CT § 2.5, D5, steps 1 to 3.
const OPENING: [&str; 9] = [
    "#", ":GVP#", ":GVN#", ":GXrg#", ":GXrt#", ":GXEO#", ":GXAS#", ":Gtf#", ":Ggf#",
];

#[test]
fn the_liaison_opens_its_session_and_reads_the_mount() {
    let board = altaz_board();
    let mut bench = Bench::new(&board);
    bench.run_until_identified(S(5));
    assert_eq!(bench.frames()[..9], OPENING);
    bench.run(S(2));
    let state = bench.state();
    let versions = state.versions.unwrap();
    assert_eq!(
        (versions.product.as_str(), versions.version.as_str()),
        ("TeenAstro", "1.6.12")
    );
    assert_eq!(state.hypotheses.h1, Check::Holds);
    assert_eq!(state.hypotheses.h3, Check::Holds);
    assert_eq!(state.hypotheses.h4, Check::Holds);
    assert_eq!(state.hypotheses.h5, Check::Holds);
    assert_eq!(state.hypotheses.h6, Check::Holds);
    let mount = state.mount.unwrap();
    assert!(mount.status.at_home && mount.status.motors);
    assert_eq!(mount.status.mount_type, 3);
    assert_eq!(mount.status.mount_type_name, "alt_az");
    let mount_type = state.mount_type.unwrap();
    assert!(mount_type.alt_az && mount_type.unverified.is_empty());
    assert!(
        mount.age_ns < 300_000_000,
        "read every 250 ms: {}",
        mount.age_ns
    );
    let site = state.site.unwrap();
    assert_eq!(site.latitude, "+45*00:00");
    assert_eq!(site.latitude_deg, 45.0);
    assert!(state.reboot_state);
    assert_eq!(state.exchanges.failed, 0);
    bench.assert_only_readings();
}

// --- § 5.1 The line and the board -----------------------------------------------------------

/// S01, and S55 for the liaison: the mount off at the start. The liaison stays out of session,
/// opens again every `‹période de reprise›`, sends nothing but `#` and `:GVP#`, reads no time;
/// the board on, the session opens.
#[test]
fn deg_s01_muette_ouverture() {
    let board = altaz_board();
    board.power_off().unwrap();
    let mut bench = Bench::new(&board);
    let mut client = bench.subscriber();
    let id = client.request("mount.identify");
    bench.run(S(10));
    let state = bench.state();
    let Session::Searching { attempts } = state.session else {
        panic!("{:?}", state.session)
    };
    assert!(attempts >= 4, "an opening every second or so: {attempts}");
    for frame in bench.frames() {
        assert!(["#", ":GVP#", ":GVN#"].contains(&frame.as_str()), "{frame}");
    }
    assert_eq!(
        state.time.system_clock.offset_ms, None,
        "no time read (S55)"
    );
    assert_eq!(
        refused(&client.response(id).unwrap()),
        cyclops_messages::Reason::MountSearching
    );
    assert_eq!(
        client.events_of(event::OPENING_FAILED).len(),
        1,
        "said once"
    );

    board.power_on().unwrap();
    bench.run_until_identified(S(10));
    assert_eq!(client.events_of(event::SESSION_OPENED).len(), 1);
    bench.assert_only_readings();
}

/// S55, the liaison's part: the mount mute at the liaison's start, the time stays the Pi's own,
/// not established.
#[test]
fn deg_s55_monture_muette_au_demarrage_du_demon() {
    let board = altaz_board();
    board.power_off().unwrap();
    let mut bench = Bench::new(&board);
    bench.run(S(5));
    let state = bench.state();
    assert!(matches!(state.session, Session::Searching { .. }));
    assert_eq!(state.time.origin, TimeOrigin::NotEstablished);
    assert_eq!(state.time.board_utc, None);
    assert_eq!(state.time.system_clock.offset_ms, None);
    assert!(state.mount.is_none());
}

/// S02: the mount mute in session, outside any operation. `‹N échecs›` failed exchanges in a
/// row, `:GXAS#` of reconciliation included: the session is lost, the openings come back every
/// `‹période de reprise›`, nothing is written; the line back, the session opens again.
#[test]
fn deg_s02_muette_en_session() {
    let board = altaz_board();
    let mut bench = Bench::new(&board);
    bench.run_until_identified(S(5));
    let mut client = bench.subscriber();
    board.cut_line(Port::Shc, Direction::FromBoard, true);
    let cut = bench.mark();
    bench.run(S(1));
    let state = bench.state();
    assert!(
        matches!(state.session, Session::Mute { .. }),
        "{:?}",
        state.session
    );
    assert_eq!(state.exchanges.consecutive_failures, 3);
    assert_eq!(state.exchanges.session_losses, 1);
    let lost = client.events_of(event::SESSION_LOST);
    assert_eq!(lost.len(), 1);
    // The three failed exchanges are :GXAS#: the reading, then its reconciliations (D4).
    assert_eq!(bench.frames_since(cut)[..3], [":GXAS#", ":GXAS#", ":GXAS#"]);
    bench.run(S(5));
    for frame in bench.frames_since(cut).iter().skip(3) {
        assert!(["#", ":GVP#"].contains(&frame.as_str()), "{frame}");
    }
    board.cut_line(Port::Shc, Direction::FromBoard, false);
    bench.run_until_identified(S(5));
    assert_eq!(client.events_of(event::SESSION_OPENED).len(), 1);
    bench.assert_only_readings();
}

/// S03, the liaison's part: the mount falls mute during an operation. The operation is
/// answered — refused, never replayed — and the session is lost; the restoration of a target is
/// the pointing's (point 3).
#[test]
fn deg_s03_operation_interrompue_par_une_monture_muette() {
    let board = altaz_board();
    let mut bench = Bench::new(&board);
    bench.run_until_identified(S(5));
    let mut client = bench.client();
    client.hello();
    bench.run(MS(300));
    board.cut_line(Port::Shc, Direction::FromBoard, true);
    let cut = bench.mark();
    let id = client.request("mount.check");
    bench.run(S(2));
    let response = client
        .response(id)
        .expect("an operation always has its response");
    assert_eq!(refused(&response), cyclops_messages::Reason::ExchangeFailed);
    let after = bench.frames_since(cut);
    assert_eq!(
        after.iter().filter(|f| *f == ":GVP#").count(),
        1 + after.iter().filter(|f| *f == "#").count(),
        "the operation's :GVP# sent once, the others are the openings': {after:?}"
    );
    assert!(matches!(bench.state().session, Session::Mute { .. }));
}

/// S04: a reply late, the board's loop held by another client. The delay expires, D4: a
/// `:GXAS#`, whose reply the late one may spoil; the liaison reconciles until a valid one, and
/// stays in session when the failures stay under `‹N échecs›`.
#[test]
fn deg_s04_reponse_tardive_lecture() {
    let board = altaz_board();
    let mut bench = Bench::new(&board);
    bench.run_until_identified(S(5));
    bench.run(S(1));
    // The hold begins 15 ms before the next reading of the state is written, a ‹lecture de l'état›
    // after the last: its reply comes some 105 ms after it, past ‹délai(:GXAS#)›. Anchored on the
    // poll, not on the opening, whose length the reading of the commissioning changed (#363).
    let last = bench
        .writes_since(0)
        .iter()
        .rev()
        .find(|(_, f)| f == ":GXAS#")
        .expect("a reading of the state")
        .0;
    let hold_at = last + Config::default().poll - MS(15);
    bench.run(hold_at.saturating_sub(board.now()));
    let before = bench.state();
    board.hold_loop(MS(120)).unwrap();
    bench.run(S(2));
    let after = bench.state();
    assert!(matches!(after.session, Session::Identified { .. }));
    assert!(after.exchanges.timeouts > before.exchanges.timeouts);
    assert!(after.exchanges.reconciliations > before.exchanges.reconciliations);
    assert!(
        after.exchanges.unexpected_bytes > 0,
        "the late reply came after the delay"
    );
    assert_eq!(after.exchanges.consecutive_failures, 0);
    assert!(
        after.mount.unwrap().age_ns < 300_000_000,
        "read again since"
    );
    bench.assert_only_readings();
}

/// S06: bytes nobody asked for. Journaled, D4: the next exchange is a `:GXAS#`.
#[test]
fn deg_s06_octets_orphelins() {
    let board = altaz_board();
    let mut bench = Bench::new(&board);
    bench.run_until_identified(S(5));
    let mut client = bench.subscriber();
    // After the next `#` of a reply, three bytes more.
    let mut done = false;
    board.tamper(
        Port::Shc,
        Direction::FromBoard,
        Some(Box::new(move |p: &Passing| {
            if p.byte == b'#' && !done {
                done = true;
                b"#ZZZ".to_vec()
            } else {
                vec![p.byte]
            }
        })),
    );
    let before = bench.state().exchanges;
    bench.run(S(1));
    let after = bench.state();
    // The bytes come at the line's rate: some with the reply, the rest drained before the next
    // frame (D1).
    let unexpected: String = client
        .events_of(event::UNEXPECTED_BYTES)
        .iter()
        .map(|e| e.body["bytes"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(unexpected, "ZZZ");
    assert_eq!(after.exchanges.reconciliations, before.reconciliations + 1);
    assert!(matches!(after.session, Session::Identified { .. }));
}

/// S07: a `:GXAS#` whose checksum fails. An invalid reply: D4; the state published is never the
/// spoilt one.
#[test]
fn deg_s07_gxas_somme_fausse() {
    let board = altaz_board();
    let mut bench = Bench::new(&board);
    bench.run_until_identified(S(5));
    bench.run(S(1));
    let mut client = bench.subscriber();
    // The 10th character of the next reply, changed within the alphabet.
    let first = board.passed(Port::Shc, Direction::FromBoard);
    board.tamper(
        Port::Shc,
        Direction::FromBoard,
        Some(Box::new(move |p: &Passing| {
            if p.index == first + 9 {
                vec![if p.byte == b'A' { b'B' } else { b'A' }]
            } else {
                vec![p.byte]
            }
        })),
    );
    let reading = bench.state().mount.unwrap().reading;
    bench.run(S(1));
    let failed = client.events_of(event::EXCHANGE_FAILED);
    assert_eq!(failed.len(), 1);
    assert_eq!(failed[0].body["frame"], ":GXAS#");
    assert_eq!(failed[0].body["failure"], "invalid");
    let state = bench.state();
    assert_eq!(state.exchanges.invalid_replies, 1);
    assert!(state.mount.unwrap().reading > reading + 1);
    assert!(matches!(state.session, Session::Identified { .. }));
}

/// The residue of a frame cut by a power failure of the Pi, left in the board's buffer before
/// the liaison opens: the lone `#` runs it (CT § 2.6). Returns the event `residue`.
fn residue(board: &Board, start: &[u8]) -> (Bench, serde_json::Value) {
    use std::io::Write;
    board.link(Port::Shc).write_all(start).unwrap();
    board.advance(MS(100)).unwrap();
    let mut bench = Bench::new(board);
    let mut client = bench.client();
    client.hello();
    client.subscribe(false, true, Some(0));
    bench.run_until_identified(S(5));
    bench.run(MS(50));
    let events = client.events_of(event::RESIDUE);
    assert_eq!(events.len(), 1, "one residue");
    assert_eq!(bench.frames()[..9], OPENING);
    assert_eq!(
        bench.frames()[9],
        ":GXAn#",
        "the model's stars read too (S10)"
    );
    bench.assert_only_readings();
    (bench, events[0].body.clone())
}

/// S10: a `:CM` cut. The `#` runs a sync on the target of the moment; `N/A#`: a sync ran, the
/// position is unknown, a corrective sync is the pointing's to ask (point 3).
#[test]
fn deg_s10_residu_cm_rejoue() {
    let board = altaz_board();
    let (bench, residue) = residue(&board, b":CM");
    assert_eq!(residue["reply"], "N/A#");
    assert_eq!(residue["class"], "sync_ran");
    assert!(
        residue["tracking"].as_bool().unwrap(),
        "the sync started the tracking (F8)"
    );
    assert!(!bench.state().mount.unwrap().status.at_home);
}

/// S10: a `:SrL` cut in its digits. The truncated value is posed: `1`.
#[test]
fn deg_s10_residu_srl_tronque() {
    let board = altaz_board();
    let (bench, residue) = residue(&board, b":SrL12");
    assert_eq!(residue["reply"], "1");
    assert_eq!(residue["class"], "target_or_alignment_or_climb_refused");
    assert_eq!(residue["stars"], 0);
    let target = bench.state().mount.unwrap().status.target_ra_hours;
    assert!(
        (target * 15.0 - 12.0).abs() < 1e-9,
        "the truncated value: {target}"
    );
}

/// S10: a reading cut. The `#` makes it answer: nothing to do.
#[test]
fn deg_s10_residu_lecture() {
    let board = altaz_board();
    let (_, residue) = residue(&board, b":GVP");
    assert_eq!(residue["reply"], "TeenAstro#");
    assert_eq!(residue["class"], "truncated_reading");
}

/// S10: a `:MA` cut. A goto in alt-az towards the target of the moment, run late: at home after
/// the start that target is 0/0, inside the limits, and the goto leaves (`0`); the reading after
/// shows it under way. The liaison lets it go to its end, and says it.
#[test]
fn deg_s10_residu_ma_rejoue() {
    let board = altaz_board();
    let (bench, residue) = residue(&board, b":MA");
    assert_eq!(residue["reply"], "0");
    assert_eq!(residue["class"], "pose_refused_or_goto_launched");
    assert!(residue["slewing"].as_bool().unwrap(), "a goto launched");
    assert!(
        !bench
            .frames()
            .iter()
            .any(|f| f.starts_with(":Q") || f.starts_with(":M")),
        "nothing sent to stop it"
    );
}

/// S10: an alignment command cut: `:A0`, a classic session, run late; `1`, and the reading
/// shows the session (byte 100, `:GXAn#`).
#[test]
fn deg_s10_residu_alignement() {
    let board = altaz_board();
    let (_, residue) = residue(&board, b":A0");
    assert_eq!(residue["reply"], "1");
    assert_eq!(residue["class"], "target_or_alignment_or_climb_refused");
    assert_ne!(
        residue["alignment_phase"], 0,
        "the session shows in byte 100: {residue}"
    );
}

/// S11: the board restarts, the liaison outside any operation. The line falls silent: the
/// session is lost; the reopening finds the state of a restarted board where it read another
/// before: the restart is said, everything is read again.
#[test]
fn deg_s11_redemarrage_carte_hors_sequence() {
    let board = altaz_board();
    let mut bench = Bench::new(&board);
    bench.run_until_identified(S(5));
    usb(&board, b":Te#", b"1"); // tracking: the board leaves home (F7)
    bench.run(S(1));
    assert!(!bench.state().reboot_state);
    let mut client = bench.subscriber();
    board.restart(S(2)).unwrap();
    let cut = bench.mark();
    bench.run(S(10));
    assert_eq!(client.events_of(event::SESSION_LOST).len(), 1);
    assert_eq!(client.events_of(event::BOARD_RESTARTED).len(), 1);
    let state = bench.state();
    assert!(matches!(state.session, Session::Identified { .. }));
    assert!(state.reboot_state && state.board_restarted_at_ns.is_some());
    let after = bench.frames_since(cut);
    let opening = after.iter().position(|f| f == "#").unwrap();
    // The last opening, the one that succeeded, read everything again (D5).
    let last = after.iter().rposition(|f| f == "#").unwrap();
    assert!(last >= opening);
    assert_eq!(after[last..last + 9], OPENING);
    bench.assert_only_readings();
}

/// S12: the board announces another version. The opening stops after `:GVN#`; nothing but `#`,
/// `:GVP#`, `:GVN#`, every `‹période de reprise›`; an altered reply corrects itself.
#[test]
fn deg_s12_version_autre() {
    let board = altaz_board();
    rewrite_after(&board, b"1.6.1", Some(b'0'));
    let mut bench = Bench::new(&board);
    let mut client = bench.subscriber();
    bench.run(S(6));
    let state = bench.state();
    let Session::UnexpectedVersion {
        product, version, ..
    } = &state.session
    else {
        panic!("{:?}", state.session)
    };
    assert_eq!(
        (product.as_str(), version.as_str()),
        ("TeenAstro", "1.6.10")
    );
    assert!(matches!(state.hypotheses.h1, Check::Broken { .. }));
    for frame in bench.frames() {
        assert!(["#", ":GVP#", ":GVN#"].contains(&frame.as_str()), "{frame}");
    }
    assert!(bench.frames().iter().filter(|f| *f == "#").count() >= 2);
    assert_eq!(
        client.events_of(event::UNEXPECTED_VERSION).len(),
        1,
        "said once"
    );
    let id = client.request("mount.read_state");
    bench.run(MS(100));
    assert_eq!(
        refused(&client.response(id).unwrap()),
        cyclops_messages::Reason::MountUnexpectedVersion
    );
    board.tamper(Port::Shc, Direction::FromBoard, None);
    bench.run_until_identified(S(3));
    assert_eq!(bench.state().hypotheses.h1, Check::Holds);
}

/// H1: the liaison speaks to TeenAstro 1.6.11 and 1.6.12, and to no other version. The fake mount
/// compiles one firmware, 1.6.12 (`dbf2e36`); 1.6.11 and 1.6.13 are its reply to `:GVN#`, its
/// last digit rewritten on the line. Accepted, the session opens and H1 holds; refused, the
/// opening stops at `:GVN#` (S12).
#[test]
fn h1_accepte_1_6_11_et_1_6_12_seulement() {
    for (last_digit, version, accepted) in [
        (None, "1.6.12", true),
        (Some(b'1'), "1.6.11", true),
        (Some(b'3'), "1.6.13", false),
    ] {
        let board = altaz_board();
        if let Some(digit) = last_digit {
            rewrite_after(&board, b"1.6.1", Some(digit));
        }
        let mut bench = Bench::new(&board);
        bench.run(S(6));
        let state = bench.state();
        if accepted {
            assert!(
                matches!(state.session, Session::Identified { .. }),
                "{version}: {:?}",
                state.session
            );
            assert_eq!(state.versions.unwrap().version, version);
            assert_eq!(state.hypotheses.h1, Check::Holds, "{version}");
            assert_eq!(bench.frames()[..9], OPENING, "{version}");
        } else {
            let Session::UnexpectedVersion { version: seen, .. } = &state.session else {
                panic!("{version}: {:?}", state.session)
            };
            assert_eq!(seen, version);
            assert!(
                matches!(state.hypotheses.h1, Check::Broken { .. }),
                "{version}"
            );
            for frame in bench.frames() {
                assert!(["#", ":GVP#", ":GVN#"].contains(&frame.as_str()), "{frame}");
            }
        }
    }
}

/// S12: another product's name.
#[test]
fn deg_s12_nom_autre() {
    let board = altaz_board();
    rewrite_after(&board, b"TeenAstr", Some(b'O'));
    let mut bench = Bench::new(&board);
    bench.run(S(4));
    let state = bench.state();
    let Session::UnexpectedVersion { product, .. } = &state.session else {
        panic!("{:?}", state.session)
    };
    assert_eq!(product, "TeenAstrO");
    for frame in bench.frames() {
        assert!(["#", ":GVP#", ":GVN#"].contains(&frame.as_str()), "{frame}");
    }
}

/// S12: a version truncated on the line.
#[test]
fn deg_s12_version_tronquee() {
    let board = altaz_board();
    rewrite_after(&board, b"1.6.1", None);
    let mut bench = Bench::new(&board);
    bench.run(S(4));
    let state = bench.state();
    let Session::UnexpectedVersion { version, .. } = &state.session else {
        panic!("{:?}", state.session)
    };
    assert_eq!(version, "1.6.1");
    for frame in bench.frames() {
        assert!(["#", ":GVP#", ":GVN#"].contains(&frame.as_str()), "{frame}");
    }
}

/// S13: a noisy line. Replies spoilt now and then: each is an invalid reply or a delay, counted
/// and published; D4 every time; never a frame outside the readings.
#[test]
fn deg_s13_ligne_bruitee() {
    let board = altaz_board();
    let mut bench = Bench::new(&board);
    bench.run_until_identified(S(5));
    board.tamper(
        Port::Shc,
        Direction::FromBoard,
        Some(Box::new(|p: &Passing| {
            if p.index.is_multiple_of(997) {
                vec![b'~']
            } else {
                vec![p.byte]
            }
        })),
    );
    bench.run(S(30));
    let state = bench.state();
    assert!(state.exchanges.invalid_replies > 0, "{:?}", state.exchanges);
    assert!(state.exchanges.reconciliations > 0);
    assert!(state.exchanges.exchanges > 100);
    assert!(state.mount.unwrap().age_ns < 1_000_000_000);
    bench.assert_only_readings();
}

/// The line of #215's finding: every `#` the board sends is followed by a byte. Each exchange,
/// `:GXAS#` of reconciliation included, is polluted — by the byte after its `#`, or by the trail
/// the next silence drains, imputed to it [arbitrage de l'architecte, 2026-10-18] — and a polluted
/// exchange is a failure in a row (CT D4; DG § 3.1: « muets, invalides ou pollués »). The session
/// is lost after `‹N échecs›`, its reason says the pollution, no exchange is said failed, the run
/// comes back, and the liaison opens again (D5). Before #215 the reconciliation never ended:
/// `bench.run` did not come back, the board's clock past 200 s in one turn of the loop.
#[test]
fn ligne_qui_pollue_chaque_reponse_perd_la_session() {
    let board = altaz_board();
    let mut bench = Bench::new(&board);
    bench.run_until_identified(S(5));
    bench.run(S(1));
    let mut client = bench.subscriber();
    let before = bench.state().exchanges;
    board.tamper(
        Port::Shc,
        Direction::FromBoard,
        Some(Box::new(|p: &Passing| {
            if p.byte == b'#' {
                b"#X".to_vec()
            } else {
                vec![p.byte]
            }
        })),
    );
    let mark = bench.mark();
    let start = board.now();
    bench.run(S(2));
    // One turn of the loop may end past the run's end — an opening waits up to ‹délai max› (2 s)
    // after its `#` —, never by minutes.
    assert!(board.now() < start + S(6), "{:?}", board.now() - start);
    let state = bench.state();
    let lost = client.events_of(event::SESSION_LOST);
    assert!(!lost.is_empty(), "{:?}", state.exchanges);
    assert_eq!(lost[0].body["failures"], 3, "{}", lost[0].body);
    let why = lost[0].body["last"].as_str().unwrap();
    assert!(why.contains("polluted"), "{why}");
    assert!(state.exchanges.session_losses > before.session_losses);
    // A polluted exchange is said by `unexpected_bytes`, not `exchange_failed`.
    assert_eq!(
        state.exchanges.failed, before.failed,
        "{:?}",
        state.exchanges
    );
    assert!(client.events_of(event::EXCHANGE_FAILED).is_empty());
    assert!(state.exchanges.unexpected_bytes > before.unexpected_bytes);
    // D5: the openings again, the lone `#` first.
    assert!(state.exchanges.openings > before.openings);
    assert!(
        bench.frames_since(mark).iter().any(|f| f == "#"),
        "{:?}",
        bench.frames_since(mark)
    );
    bench.assert_only_readings();
}

// --- § 5.2 The hypotheses --------------------------------------------------------------------

/// S14, the mount type (H3): a German mount, read at the opening and at each `:GXAS#`, and
/// published on the socket — its type, its name, and what is verified in alt-az only (the rate
/// offset, OPM) — **blocks nothing**: H3 holds once the type is read, whatever it is, no
/// hypothesis is said broken, and a pose of the rate offset is not refused for it, it goes on the
/// line (what `:SXRd` answers there is S72's).
#[test]
fn deg_s14_monture_allemande_publiee_sans_refus() {
    let board = altaz_board();
    usb(&board, b":S!1#", b"1");
    board.advance(S(6)).unwrap();
    let mut bench = Bench::new(&board);
    let mut client = bench.subscriber();
    bench.run_until_identified(S(5));
    let state = bench.published(&mut client);
    for (name, check) in [
        ("H1", &state.hypotheses.h1),
        ("H3", &state.hypotheses.h3),
        ("H4", &state.hypotheses.h4),
        ("H5", &state.hypotheses.h5),
        ("H6", &state.hypotheses.h6),
    ] {
        assert_eq!(*check, Check::Holds, "{name}");
    }
    let status = state.mount.unwrap().status;
    assert_eq!(
        (status.mount_type, status.mount_type_name.as_str()),
        (1, "german")
    );
    let mount_type = state.mount_type.unwrap();
    assert_eq!(mount_type, MountType::of(1));
    assert!(!mount_type.alt_az);
    assert_eq!(
        mount_type.unverified,
        [unverified::RATE_OFFSET, unverified::OPM]
    );
    let broken: Vec<_> = client
        .events_of(event::HYPOTHESIS)
        .into_iter()
        .filter(|e| e.body["check"]["check"] == "broken")
        .collect();
    assert!(broken.is_empty(), "{broken:?}");
    let mark = bench.mark();
    let posed = pose(&mut bench, &mut client, 0.002, 2.0);
    assert!(posed.sent, "not refused: on the line");
    let [r, d] = pose_frames(0.002, 2.0);
    assert_eq!(sxr_since(&bench, mark)[..2], [r, d]);
    assert_closed_set(&bench);
}

/// S14: the motors off (H4). The fake mount's board, a VERSION 240 (a Teensy 3.2 without the
/// encoders' pins), refuses `:SXME,n#` (`Command_SX.cpp:531-547`, `HASEncoder`): the packet says
/// it instead — byte 5 bit 3 at 0 in every `:GXAS#` reply, re-encoded with its checksum.
#[test]
fn deg_s14_moteurs_coupes() {
    let board = altaz_board();
    assert_eq!(
        usb_any(&board, b":SXME,n#"),
        b"0",
        "no encoders' pins on this board"
    );
    rewrite_gxas(&board, |raw| raw[5] &= !0b1000);
    let mut bench = Bench::new(&board);
    bench.run_until_identified(S(5));
    let state = bench.state();
    assert!(
        matches!(state.hypotheses.h4, Check::Broken { .. }),
        "{:?}",
        state.hypotheses.h4
    );
    assert!(!state.mount.unwrap().status.motors);
    board.tamper(Port::Shc, Direction::FromBoard, None);
    bench.run(S(1));
    assert_eq!(bench.state().hypotheses.h4, Check::Holds);
}

/// S15: the firmware's refraction on at the opening (H5). Broken, and read again every
/// `‹période de reprise›` until it holds again.
#[test]
fn deg_s15_refraction_a_l_ouverture() {
    let board = altaz_board();
    usb(&board, b":SXrg,y#", b"1");
    let mut bench = Bench::new(&board);
    bench.run_until_identified(S(5));
    let mut client = bench.subscriber();
    assert!(matches!(bench.state().hypotheses.h5, Check::Broken { .. }));
    let mark = bench.mark();
    bench.run(S(3));
    let reread = bench
        .frames_since(mark)
        .iter()
        .filter(|f| *f == ":GXrg#")
        .count();
    assert!(
        (2..=4).contains(&reread),
        "read again every second: {reread}"
    );
    usb(&board, b":SXrg,n#", b"1");
    bench.run(S(2));
    assert_eq!(bench.state().hypotheses.h5, Check::Holds);
    let changes = client.events_of(event::HYPOTHESIS);
    assert_eq!(changes.len(), 1, "holds again: {changes:?}");
    let mark = bench.mark();
    bench.run(S(3));
    assert!(!bench.frames_since(mark).contains(&":GXrg#".to_string()));
}

/// S16, the liaison's part: the encoders on, their re-sync mode on, at the opening (H6). The
/// board of the fake mount has no encoders (`HASEncoder`, as for S14): byte 5 bit 0 is set in
/// the packet; `:SXEO,n#` is the firmware's own, encoders or not (`Command_SX.cpp:138-150`). Then
/// the push-to, byte 5 bit 2: H6 broken at any reading.
#[test]
fn deg_s16_mode_recalage_a_l_ouverture() {
    let board = altaz_board();
    assert_eq!(
        usb_any(&board, b":SXEE,y#"),
        b"0",
        "no encoders' pins on this board"
    );
    usb(&board, b":SXEO,1#", b"1");
    rewrite_gxas(&board, |raw| raw[5] |= 0b0001);
    let mut bench = Bench::new(&board);
    bench.run_until_identified(S(5));
    let state = bench.state();
    assert!(state.mount.unwrap().status.encoders);
    assert!(
        matches!(state.hypotheses.h6, Check::Broken { .. }),
        "{:?}",
        state.hypotheses.h6
    );
    usb(&board, b":SXEO,0#", b"1");
    bench.run(S(2));
    assert_eq!(
        bench.state().hypotheses.h6,
        Check::Holds,
        "read again every second"
    );
    rewrite_gxas(&board, |raw| raw[5] |= 0b0101);
    bench.run(MS(500));
    assert!(
        matches!(bench.state().hypotheses.h6, Check::Broken { .. }),
        "push-to"
    );
}

// --- § 5.3 Another client ----------------------------------------------------------------------

/// S31: another client restarts the board with another mount type. The reopening reads H3
/// again (F2), and publishes the new type; it blocks nothing.
#[test]
fn deg_s31_redemarrage_commande_change_le_type() {
    let board = altaz_board();
    let mut bench = Bench::new(&board);
    bench.run_until_identified(S(5));
    usb(&board, b":Te#", b"1");
    bench.run(S(1));
    let mut client = bench.subscriber();
    usb(&board, b":S!1#", b"1");
    bench.run(S(12));
    let state = bench.state();
    assert!(matches!(state.session, Session::Identified { .. }));
    assert_eq!(state.hypotheses.h3, Check::Holds);
    assert_eq!(state.mount.unwrap().status.mount_type, 1);
    assert_eq!(state.mount_type, Some(MountType::of(1)));
    assert_eq!(client.events_of(event::BOARD_RESTARTED).len(), 1);
    bench.assert_only_readings();
}

// --- § 5.4 Cyclops itself ----------------------------------------------------------------------

/// S33, the liaison's part: it never empties its sending buffer, neither when it opens the port
/// nor when it closes it — the bytes it gave the kernel go, even when the process dies right
/// after. The fake mount's line lives in the process and has no kernel buffer: this test plays the
/// serial port on a pseudo-terminal. A frame written, the liaison's line dropped (its process
/// gone) and the port opened again by the next run, set raw again: the other end reads the frame
/// whole. What a sequence of the pointing leaves when it is cut at each step (S33's own test,
/// `deg_s33_redemarrage_cyclops_a_chaque_etape`) is point 3's.
#[test]
fn deg_s33_tampon_d_emission_jamais_vide() {
    use std::io::Read;
    use std::path::PathBuf;

    use cyclops_liaison::{Endpoint, FdWire, Wire};
    use rustix::event::{PollFd, PollFlags, Timespec, poll};
    use rustix::pty::{OpenptFlags, grantpt, openpt, ptsname, unlockpt};

    let master = openpt(OpenptFlags::RDWR | OpenptFlags::NOCTTY).unwrap();
    grantpt(&master).unwrap();
    unlockpt(&master).unwrap();
    let path = PathBuf::from(ptsname(&master, Vec::new()).unwrap().to_str().unwrap());
    // Held open, as the cable stays plugged: the other end never reads a hang-up.
    let _cable = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(&path)
        .unwrap();
    let endpoint = Endpoint::Serial(path.clone());
    {
        let mut wire = FdWire::open(endpoint.clone()).unwrap();
        wire.write(b":GXAS#").unwrap();
    } // the liaison's line closed: its process is gone
    let _next_run = FdWire::open(endpoint).unwrap();
    let mut board = std::fs::File::from(master);
    let mut got = Vec::new();
    let mut buf = [0u8; 64];
    while got.len() < 6 {
        let mut fds = [PollFd::new(&board, PollFlags::IN)];
        let timeout = Timespec {
            tv_sec: 2,
            tv_nsec: 0,
        };
        assert_eq!(
            poll(&mut fds, Some(&timeout)).unwrap(),
            1,
            "the frame did not come: {got:?}"
        );
        let n = board.read(&mut buf).unwrap();
        got.extend_from_slice(&buf[..n]);
    }
    assert_eq!(got, b":GXAS#");
}

/// S32: the liaison restarts outside any operation. The new run opens (D5) and writes nothing but
/// readings; the target the board holds is left as it is.
#[test]
fn deg_s32_redemarrage_cyclops_hors_sequence() {
    let board = altaz_board();
    let dir = temp_dir("s32");
    let setup = || Setup {
        dir: Some(dir.clone()),
        ..Setup::default()
    };
    let mut first = Bench::with(&board, setup());
    first.run_until_identified(S(5));
    first.run(S(2));
    let target = first.state().mount.unwrap().status.target_ra_hours;
    drop(first); // the process ends
    let mut second = Bench::with(&board, setup());
    second.run_until_identified(S(5));
    assert_eq!(second.frames()[..9], OPENING);
    second.assert_only_readings();
    assert_eq!(second.state().mount.unwrap().status.target_ra_hours, target);
    drop(second);
    let _ = std::fs::remove_dir_all(&dir);
}

/// S34: the liaison frozen outside any operation. When the loop turns again, the freeze is said,
/// nothing read before it counts as current: the state is read again at once, and an operation
/// asked then is judged on a reading made after the freeze.
#[test]
fn deg_s34_gel_hors_sequence() {
    let board = altaz_board();
    let mut bench = Bench::new(&board);
    bench.run_until_identified(S(5));
    bench.run(S(1));
    let mut client = bench.subscriber();
    let before = bench.state().mount.unwrap();
    board.advance(S(30)).unwrap(); // the liaison's loop does not turn
    let id = client.request("mount.read_state");
    let thawed = board.now();
    bench.run(MS(200));
    let froze = client.events_of(event::LOOP_FROZE);
    assert_eq!(froze.len(), 1);
    assert!(froze[0].body["gap_ns"].as_u64().unwrap() >= 30_000_000_000);
    let response = client.response(id).unwrap();
    let judged = response.judged_on.unwrap();
    assert!(judged.at_ns >= thawed.as_nanos() as u64);
    assert!(judged.reading > before.reading);
    let reading = accepted(&response);
    assert!(reading["status"]["utc"]["second"].is_u64());
}

// --- § 5.10 The liaison ------------------------------------------------------------------------

/// S56, the liaison's part: after a loss of the session, the reopening reads everything again —
/// versions, hypotheses, state, site — and the time.
#[test]
fn deg_s56_reouverture_relit_tout() {
    let board = altaz_board();
    let mut bench = Bench::new(&board);
    bench.run_until_identified(S(5));
    board.cut_line(Port::Shc, Direction::ToBoard, true);
    bench.run(S(3));
    assert!(matches!(bench.state().session, Session::Mute { .. }));
    let read_at = bench.state().time.read_at_ns.unwrap();
    board.cut_line(Port::Shc, Direction::ToBoard, false);
    let mark = bench.mark();
    bench.run_until_identified(S(5));
    let frames = bench.frames_since(mark);
    let last = frames.iter().rposition(|f| f == "#").unwrap();
    assert_eq!(frames[last..last + 9], OPENING);
    assert!(bench.state().time.read_at_ns.unwrap() > read_at);
}

/// S57: the board's power cut while it tracked, away from home. The session is lost; the
/// reopening finds a restarted board: the restart is said, the origin of the time set by hand
/// is forgotten (CT H7), and its file with it.
#[test]
fn deg_s57_alimentation_coupee_carte_redemarree() {
    let board = altaz_board();
    let mut bench = Bench::new(&board);
    bench.run_until_identified(S(5));
    usb(&board, b":Te#", b"1");
    bench.liaison.relayed_time_setting(Setting::DateAndTime);
    bench.run(S(1));
    assert_eq!(bench.state().time.origin, TimeOrigin::Manual);
    let file = bench.paths.time_origin.clone().unwrap();
    assert!(file.exists(), "the established origin kept under /run");
    let mut client = bench.subscriber();
    board.restart(S(3)).unwrap();
    bench.run(S(12));
    assert_eq!(client.events_of(event::BOARD_RESTARTED).len(), 1);
    let state = bench.state();
    assert!(matches!(state.session, Session::Identified { .. }));
    assert!(state.reboot_state);
    assert_eq!(state.time.origin, TimeOrigin::NotEstablished);
    assert!(!state.time.manual.time && !state.time.manual.date);
    assert!(!file.exists());
    bench.assert_only_readings();
}

/// A fix at latitude +45°, longitude 0° (the site of `altaz_board`), its UTC `utc`.
fn fix_at(utc: Duration) -> Gnss {
    Gnss::Fix(GnssFix {
        utc,
        latitude: 45.0,
        longitude: 0.0,
        altitude: 0.0,
        hdop: 0.9,
    })
}

/// A board configured alt-az with a GNSS receiver without a fix, found at its start.
fn board_with_gnss_no_fix() -> Board {
    let board = Board::new(BoardConfig::default()).unwrap();
    board.set_gnss(Gnss::NoFix).unwrap();
    board.power_on().unwrap();
    altaz(board)
}

/// How far the Pi's clock is from the board's, in milliseconds: what the liaison publishes as
/// `offset_ms`, within the second the board's time is read to.
fn pi_minus_board_ms(bench: &Bench, board: &Board) -> i64 {
    ((bench.clock.now() - board.rtc().unwrap().as_secs_f64()) * 1000.0).round() as i64
}

/// The Pi's clock where the bench put it: `pi_off` from the board's default clock, plus the virtual
/// time — the liaison never set it (#310).
fn assert_pi_clock_untouched(bench: &Bench, pi_off: f64) {
    let expected = 1_792_011_600.0 + pi_off + bench.board.now().as_secs_f64();
    assert!(
        (bench.clock.now() - expected).abs() < 1e-6,
        "the Pi's clock moved: {} for {expected}",
        bench.clock.now()
    );
}

/// S63: a GNSS without a fix, at home. The time is not established, the board's time published
/// all the same, marked so, beside how far the Pi's clock is from it (proposition 2); the Pi's
/// clock, a day away, is left as it is: chrony owns it (#310).
#[test]
fn deg_s63_sans_fix_heure_non_etablie() {
    let board = board_with_gnss_no_fix();
    let mut bench = Bench::new(&board);
    bench.run_until_identified(S(5));
    bench.run(S(1));
    let state = bench.state();
    let status = state.mount.unwrap().status;
    assert!(status.at_home && status.gnss.present && !status.gnss.valid);
    assert_eq!(state.time.origin, TimeOrigin::NotEstablished);
    assert!(!state.time.established);
    let board_utc = board.rtc().unwrap().as_secs();
    let published = state.time.board_utc.expect("the board's time published");
    assert!((published - board_utc as i64).abs() <= 1);
    assert!(state.time.board_utc_text.is_some());
    let offset = state
        .time
        .system_clock
        .offset_ms
        .expect("the offset published");
    assert!(
        (offset - pi_minus_board_ms(&bench, &board)).abs() <= 1000,
        "{offset}"
    );
    assert!(offset < -86_000_000, "a day: {offset}");
    assert_pi_clock_untouched(&bench, Setup::default().pi_off);
    // No event says a setting of the Pi's clock: there is none.
    let mut replay = bench.client();
    replay.hello();
    replay.subscribe(false, true, Some(0));
    bench.run(MS(20));
    assert_eq!(
        replay.events_of(event::SESSION_OPENED).len(),
        1,
        "the history replayed"
    );
    assert!(replay.events_of("system_clock").is_empty());
}

/// S63: the fix comes, at home: the board sets its clock from it once, byte 3 bit 2 rises, the
/// origin is the GNSS; the board's new time is published, and how far the Pi's clock, left as it
/// is, is from it.
#[test]
fn deg_s63_fix_a_la_maison_heure_etablie() {
    let board = board_with_gnss_no_fix();
    let mut bench = Bench::new(&board);
    bench.run_until_identified(S(5));
    let mut client = bench.subscriber();
    let gnss_utc = board.rtc().unwrap() + S(3600);
    board.set_gnss(fix_at(gnss_utc)).unwrap();
    bench.run(S(4));
    let state = bench.state();
    assert_eq!(state.time.origin, TimeOrigin::Gnss);
    assert!(state.time.established);
    let origin = client.events_of(event::TIME_ORIGIN);
    assert_eq!(origin.len(), 1);
    assert_eq!(origin[0].body["established"], true, "marked established");
    assert_eq!(origin[0].body["origin"], "gnss");
    let offset = state.time.system_clock.offset_ms.unwrap();
    assert!(
        (offset - pi_minus_board_ms(&bench, &board)).abs() <= 1000,
        "the offset to the board's time, an hour later: {offset}"
    );
    assert_pi_clock_untouched(&bench, Setup::default().pi_off);
    assert!(bench.paths.time_origin.as_ref().unwrap().exists());
}

/// S63: the board leaves home without a fix (another client starts the tracking); a fix that
/// comes then is not read, the flags say nothing: the time stays not established. Back at home,
/// the board sets its clock: the GNSS.
#[test]
fn deg_s63_sortie_de_la_maison_sans_fix() {
    let board = board_with_gnss_no_fix();
    let mut bench = Bench::new(&board);
    bench.run_until_identified(S(5));
    usb(&board, b":Te#", b"1");
    bench.run(S(1));
    board
        .set_gnss(fix_at(board.rtc().unwrap() + S(600)))
        .unwrap();
    bench.run(S(5));
    let state = bench.state();
    let status = state.mount.unwrap().status;
    assert!(!status.at_home);
    assert!(
        status.gnss.present && !status.gnss.valid,
        "away, only the receiver found"
    );
    assert_eq!(state.time.origin, TimeOrigin::NotEstablished);
    usb(&board, b":hF#", b"1");
    bench.run(S(4));
    assert_eq!(bench.state().time.origin, TimeOrigin::Gnss);
}

/// S63 and proposition 2: the liaison restarts while the board is away from home. Its origin,
/// kept under /run, stays established when the board's time and the Pi's still agree, and the
/// board is not in the state of a restart; it does not when the Pi's clock moved, nor when the
/// file is gone (the Pi restarted). The Pi's clock agrees with the board's from the start, as
/// chrony keeps it: the liaison does not set it (#310).
#[test]
fn deg_s63_demon_redemarre_hors_de_la_maison() {
    let board = Board::new(BoardConfig::default()).unwrap();
    board
        .set_gnss(fix_at(Duration::from_secs(1_792_011_600)))
        .unwrap();
    board.power_on().unwrap();
    let board = altaz(board);
    let dir = temp_dir("s63");
    let mut first = Bench::with(
        &board,
        Setup {
            dir: Some(dir.clone()),
            pi_off: 0.0,
            ..Setup::default()
        },
    );
    first.run_until_identified(S(5));
    first.run(S(3));
    assert_eq!(first.state().time.origin, TimeOrigin::Gnss);
    usb(&board, b":Te#", b"1"); // away from home
    first.run(S(4));
    let clock = first.clock.clone();
    drop(first);

    let restart = |clock: &PiClock| {
        let mut bench = Bench::with(
            &board,
            Setup {
                dir: Some(dir.clone()),
                clock: Some(clock.clone()),
                ..Setup::default()
            },
        );
        bench.run_until_identified(S(5));
        let state = bench.state();
        assert!(!state.mount.as_ref().unwrap().status.at_home);
        state.time
    };
    let time = restart(&clock);
    assert_eq!(time.origin, TimeOrigin::Gnss);
    assert!(time.established && time.kept_across_restart);

    clock.shift(10.0);
    let time = restart(&clock);
    assert_eq!(
        time.origin,
        TimeOrigin::NotEstablished,
        "the clocks disagree"
    );

    clock.shift(-10.0);
    let time = restart(&clock);
    assert_eq!(
        time.origin,
        TimeOrigin::NotEstablished,
        "the file went with it"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// The entry point the relay (1c) will call (proposition 1): a time, then a date, relayed and
/// accepted; the origin is set by hand, and the board's new time published at the next reading,
/// the Pi's clock left as it is.
#[test]
fn entree_du_reglage_a_la_main_pour_1c() {
    let board = altaz_board();
    let mut bench = Bench::new(&board);
    bench.run_until_identified(S(5));
    bench.run(S(1));
    // What 1c will relay: `:SXT2,<unix>#` replied `1` sets the board to 2026-10-15T20:00:00Z.
    usb(&board, b":SXT2,1792094400#", b"1");
    bench.liaison.relayed_time_setting(Setting::Time);
    assert_eq!(
        bench.state().time.origin,
        TimeOrigin::NotEstablished,
        "a time alone"
    );
    bench.liaison.relayed_time_setting(Setting::Date);
    assert_eq!(bench.state().time.origin, TimeOrigin::Manual);
    bench.run(S(1));
    let time = bench.state().time;
    let published = time.board_utc.unwrap();
    assert!((published - board.rtc().unwrap().as_secs() as i64).abs() <= 1);
    assert!(published >= 1_792_094_400, "the board's new time");
    assert!(
        (time.system_clock.offset_ms.unwrap() - pi_minus_board_ms(&bench, &board)).abs() <= 1000
    );
    assert_pi_clock_untouched(&bench, Setup::default().pi_off);
}

// --- § 5.10 The relay of the hand controller and the lane's stop line (1c) ---------------------

/// `:SrL`, `:SdL`, as the hand controller writes them.
fn srl(ra_deg: f64) -> Vec<u8> {
    format!(":SrL{ra_deg:.9}#").into_bytes()
}

fn sdl(dec_deg: f64) -> Vec<u8> {
    format!(":SdL{dec_deg:+.9}#").into_bytes()
}

/// The hand controller syncs at hour angle `ha` and declination `dec`; the reply of `:CM#`.
fn handset_sync(bench: &mut Bench, h: &mut Handset, ha: f64, dec: f64) -> Vec<u8> {
    let lst = bench.state().mount.unwrap().status.lst_hours;
    let ra = ((lst - ha) * 15.0).rem_euclid(360.0);
    assert_eq!(bench.ask(h, &srl(ra), S(3)), b"1");
    assert_eq!(bench.ask(h, &sdl(dec), S(3)), b"1");
    bench.ask(h, b":CM#", S(3))
}

/// The identification readings of the hand controller (`TeenAstroMountStatus.cpp:197-210`).
const IDENTIFICATION: [&[u8]; 5] = [b":GVP#", b":GVN#", b":GVD#", b":GVB#", b":GVb#"];

/// S18, the relay's part (1c; S18's own tests suppose a sequence of the pointing, point 3): a
/// site relayed and accepted at home is read again at once, and published (CT § 0, garde
/// « réglages »).
#[test]
fn deg_s18_site_relaye_relu() {
    let board = altaz_board();
    let mut bench = Bench::new(&board);
    bench.run_until_identified(S(5));
    let mut h = bench.handset();
    assert_eq!(bench.ask(&mut h, b":St+46*30:00#", S(1)), b"1");
    let site = bench.state().site.unwrap();
    assert_eq!(site.latitude, "+46*30:00");
    assert_eq!(site.latitude_deg, 46.5);
}

/// S19, the relay's part (1c; S19's own tests suppose a sync of the pointing, point 3): a `:AA#`
/// relayed and accepted suspends the pointing's syncs, said; its two syncs, relayed, close it —
/// byte 99 back to 0, the model valid, read back — and the suspension ends, said.
#[test]
fn deg_s19_seance_aa_relayee_suspend_les_syncs() {
    let board = altaz_board();
    let mut bench = Bench::new(&board);
    bench.run_until_identified(S(5));
    let mut client = bench.subscriber();
    let mut h = bench.handset();
    assert_eq!(bench.ask(&mut h, b":AA#", S(1)), b"1");
    assert!(bench.state().handset.aa_session);
    assert_eq!(
        bodies(&mut client, event::SYNCS_SUSPENDED)[0]["cause"],
        "aa_session"
    );
    bench.ask(&mut h, b":Te#", S(1));
    assert_eq!(handset_sync(&mut bench, &mut h, -1.0, 30.0), b"N/A#");
    bench.run(MS(500));
    assert!(bench.state().handset.aa_session, "one star: still open");
    // The second star as the fake mount's own test takes it (tests/checklist.rs, point 8): a goto
    // to it, then the sync on it.
    let lst = bench.state().mount.unwrap().status.lst_hours;
    let ra = ((lst + 2.0) * 15.0).rem_euclid(360.0);
    assert_eq!(bench.ask(&mut h, &srl(ra), S(3)), b"1");
    assert_eq!(bench.ask(&mut h, &sdl(60.0), S(3)), b"1");
    assert_eq!(bench.ask(&mut h, b":MS#", S(3)), b"0");
    let end = board.now() + S(120);
    loop {
        bench.run(MS(500));
        client.drain();
        let st = bench.state().mount.unwrap().status;
        if !st.slewing && st.goto_state == 0 {
            break;
        }
        assert!(board.now() < end, "the goto did not end");
    }
    assert_eq!(bench.ask(&mut h, b":CM#", S(3)), b"N/A#");
    bench.run(MS(500));
    let state = bench.state();
    assert!(state.mount.unwrap().status.aligned);
    assert!(!state.handset.aa_session, "closed by its two syncs");
    let released = bodies(&mut client, event::SYNCS_RELEASED);
    assert_eq!(released.len(), 1);
    assert_eq!(released[0]["by"], "reading");
}

/// S55, the relay's part: the mount mute at the liaison's start; the relay passes the hand
/// controller's frames between two openings, without reply; the hand controller is not
/// identified.
#[test]
fn deg_s55_raquette_derriere_une_monture_muette() {
    let board = altaz_board();
    board.power_off().unwrap();
    let mut bench = Bench::new(&board);
    let mut h = bench.handset();
    for _ in 0..3 {
        assert_eq!(bench.ask(&mut h, b":GXAS#", S(3)), b"");
    }
    assert!(
        bench.frames().iter().any(|f| f == ":GXAS#"),
        "relayed: the liaison sends no :GXAS# out of session"
    );
    let state = bench.state();
    assert!(matches!(state.session, Session::Searching { .. }));
    assert!(state.handset.connected && !state.handset.identified);
    assert_eq!(state.relay.lost_replies, 3);
    assert!(state.relay.wait.max_wait_ns < 4_000_000_000);
}

/// S56, the relay's part: the mount falls mute in session; the hand controller's frames, without
/// reply, count among the failed exchanges that lose the session (D4).
#[test]
fn deg_s56_raquette_sans_reponse() {
    let board = altaz_board();
    let mut bench = Bench::new(&board);
    bench.run_until_identified(S(5));
    let mut client = bench.subscriber();
    let mut h = bench.handset();
    board.cut_line(Port::Shc, Direction::FromBoard, true);
    assert_eq!(bench.ask(&mut h, b":GXAS#", S(1)), b"");
    bench.run(S(1));
    assert!(matches!(bench.state().session, Session::Mute { .. }));
    let failed = client.events_of(event::EXCHANGE_FAILED);
    assert_eq!(failed[0].body["source"], "relay");
    assert_eq!(
        bench.ask(&mut h, b":GVP#", S(3)),
        b"",
        "still relayed, without reply"
    );
    board.cut_line(Port::Shc, Direction::FromBoard, false);
    bench.run_until_identified(S(5));
    assert_eq!(bench.ask(&mut h, b":GVP#", S(3)), b"TeenAstro#");
}

/// S57, the relay's part: a setting relayed that restarts the board (`:S!3#`). The liaison checks
/// `:GVP#`, which no longer answers: the session is lost at once, opened again when the board is
/// back, the restart seen (F4) and everything read again.
#[test]
fn deg_s57_reglage_relaye_redemarre_la_carte() {
    let board = altaz_board();
    let mut bench = Bench::new(&board);
    bench.run_until_identified(S(5));
    usb(&board, b":Te#", b"1");
    bench.run(S(1));
    let mut client = bench.subscriber();
    let mut h = bench.handset();
    let mark = bench.mark();
    assert_eq!(bench.ask(&mut h, b":S!3#", S(1)), b"1");
    let frames = bench.frames_since(mark);
    let at = frames.iter().position(|f| f == ":S!3#").unwrap();
    assert_eq!(frames[at + 1], ":GVP#", "checked at once: {frames:?}");
    let lost = client.events_of(event::SESSION_LOST);
    assert_eq!(lost.len(), 1);
    assert!(lost[0].body["last"].as_str().unwrap().contains(":S!3#"));
    let restart = bodies(&mut client, event::HANDSET_GESTURE)
        .into_iter()
        .find(|g| g["gesture"] == "restart")
        .expect("the gesture said");
    assert!(
        restart["detail"]
            .as_str()
            .unwrap()
            .starts_with("the board restarts")
    );
    bench.run(S(10));
    assert_eq!(client.events_of(event::BOARD_RESTARTED).len(), 1);
    let frames = bench.frames_since(mark);
    let last = frames.iter().rposition(|f| f == "#").unwrap();
    assert_eq!(frames[last..last + 9], OPENING);
    assert!(matches!(bench.state().session, Session::Identified { .. }));
}

/// S58: the hand controller behind a mute mount is not identified — its five identification
/// readings relayed, none answered.
#[test]
fn deg_s58_raquette_non_identifiee_monture_muette() {
    let board = altaz_board();
    board.power_off().unwrap();
    let mut bench = Bench::new(&board);
    let mut h = bench.handset();
    for frame in IDENTIFICATION {
        assert_eq!(bench.ask(&mut h, frame, S(3)), b"");
    }
    let state = bench.state();
    assert!(state.handset.connected && !state.handset.identified);
}

/// S58: the mount on, the hand controller's next try identifies it — all five answered,
/// `TeenAstro#` first; its connection gone, it is no longer.
#[test]
fn deg_s58_raquette_identifiee_apres_la_monture() {
    let board = altaz_board();
    board.power_off().unwrap();
    let mut bench = Bench::new(&board);
    let mut h = bench.handset();
    assert_eq!(bench.ask(&mut h, b":GVP#", S(3)), b"");
    board.power_on().unwrap();
    bench.run_until_identified(S(10));
    for frame in IDENTIFICATION {
        let reply = bench.ask(&mut h, frame, S(3));
        assert!(reply.ends_with(b"#"), "{}", String::from_utf8_lossy(&reply));
    }
    assert!(
        bench.state().handset.identified,
        "{:?}",
        bench.state().handset
    );
    bench.hang_up(h);
    bench.run(MS(50));
    assert!(!bench.state().handset.identified && !bench.state().handset.connected);
}

/// S59: the hand controller restarts in the middle of a frame. The frame dies with its
/// connection: nothing of it reaches the board (F10); the next connection is served.
#[test]
fn deg_s59_raquette_redemarre_trame_coupee() {
    let board = altaz_board();
    let mut bench = Bench::new(&board);
    bench.run_until_identified(S(5));
    let mut client = bench.subscriber();
    let target = bench.state().mount.unwrap().status.target_ra_hours;
    let mut h = bench.handset();
    h.send(b":SrL12");
    bench.run(MS(100));
    bench.hang_up(h);
    bench.run(S(1));
    assert!(!bench.frames().iter().any(|f| f.contains("SrL")));
    let gone = client.events_of(event::HANDSET_DISCONNECTED);
    assert_eq!(gone[0].body["partial"], ":SrL12");
    assert_eq!(
        bench.state().mount.unwrap().status.target_ra_hours,
        target,
        "the board's target untouched"
    );
    let mut h = bench.handset();
    assert_eq!(bench.ask(&mut h, b":GVP#", S(1)), b"TeenAstro#");
}

/// S59 and proposition 10: the hand controller cut in the middle of a move it started. The
/// liaison sends the `:Q<d>#` of that axis, by the lane's stop line, reads the guiding back at 0,
/// and says it; never `:Q#`.
#[test]
fn deg_s59_raquette_coupee_en_deplacement() {
    let board = altaz_board();
    let mut bench = Bench::new(&board);
    bench.run_until_identified(S(5));
    let mut client = bench.subscriber();
    let mut h = bench.handset();
    assert_eq!(bench.ask(&mut h, b":Me#", MS(100)), b"");
    bench.run(S(1));
    assert_eq!(bench.state().mount.unwrap().status.guiding.state, 3);
    let mark = bench.mark();
    bench.hang_up(h);
    bench.run(S(3));
    let frames = bench.frames_since(mark);
    assert_eq!(
        frames
            .iter()
            .filter(|f| f.starts_with(":Q"))
            .cloned()
            .collect::<Vec<_>>(),
        [":Qe#"]
    );
    let stop = client.events_of(event::MOVE_STOP);
    assert_eq!(stop.len(), 1);
    assert_eq!(stop[0].body["cause"], "handset_gone");
    assert_eq!(stop[0].body["outcome"], "stopped");
    assert_eq!(stop[0].body["readback"]["guiding"], 0);
    assert_eq!(bench.state().mount.unwrap().status.guiding.state, 0);
}

/// S59: the hand controller restarts with its `:AA#` session open on the board: the suspension of
/// the pointing's syncs lasts — it is the board's session, not the connection's.
#[test]
fn deg_s59_raquette_redemarre_seance_aa_ouverte() {
    let board = altaz_board();
    let mut bench = Bench::new(&board);
    bench.run_until_identified(S(5));
    let mut h = bench.handset();
    assert_eq!(bench.ask(&mut h, b":AA#", S(1)), b"1");
    bench.hang_up(h);
    bench.run(S(1));
    let mut h = bench.handset();
    bench.ask(&mut h, b":GVP#", S(1));
    assert!(bench.state().handset.aa_session);
    assert_eq!(
        bench.ask(&mut h, b":AB#", S(3)),
        b"1",
        "the hand controller may end it"
    );
    assert!(!bench.state().handset.aa_session);
}

/// S60, the relay's part: a frame of the hand controller that comes during an operation waits for
/// its end, then passes; its wait is measured and published as the operations' (CT § 0, garde
/// « sérialisation »).
#[test]
fn deg_s60_trame_raquette_attend_la_fin_de_la_sequence() {
    let board = altaz_board();
    let mut bench = Bench::new(&board);
    bench.run_until_identified(S(5));
    bench.run(MS(300));
    let mut client = bench.client();
    client.hello();
    let mut h = bench.handset();
    let mark = bench.mark();
    // The request and the frame read in the same turn of the loop: the operation first.
    let id = client.request("mount.check");
    h.send(b":GXAS#");
    bench.run(MS(300));
    assert!(client.response(id).is_some());
    let frames = bench.frames_since(mark);
    let check = [
        ":GVP#", ":GVN#", ":GXrg#", ":GXrt#", ":GXEO#", ":Gtf#", ":Ggf#",
    ];
    let first = frames.iter().position(|f| f == ":GVP#").unwrap();
    assert_eq!(
        frames[first..first + 7],
        check,
        "the operation whole: {frames:?}"
    );
    assert_eq!(frames[first + 7], ":GXAS#", "then the relayed frame");
    h.drain();
    assert_eq!(h.received.len(), 137);
    let wait = bench.state().relay.wait;
    assert!(wait.max_wait_ns > 30_000_000, "it waited: {wait:?}");
}

/// S61, the relay's part (1c; S61's own tests suppose a climb or a session of the pointing, point
/// 5), and proposition 3: a goto of the hand controller while a goto is under way — here one
/// another client launched on the USB port — is not sent; the hand controller gets `5`; the goto
/// under way goes on.
#[test]
fn deg_s61_goto_raquette_pendant_un_goto_repond_5() {
    let board = altaz_board();
    let mut bench = Bench::new(&board);
    bench.run_until_identified(S(5));
    let mut client = bench.subscriber();
    usb(&board, b":Te#", b"1");
    bench.run(MS(300));
    let lst = bench.state().mount.unwrap().status.lst_hours;
    let ra = ((lst + 2.0) * 15.0).rem_euclid(360.0);
    usb(&board, &srl(ra), b"1");
    usb(&board, &sdl(50.0), b"1");
    usb(&board, b":MS#", b"0");
    bench.run(MS(300));
    assert!(bench.state().mount.unwrap().status.slewing);
    let mut h = bench.handset();
    let mark = bench.mark();
    assert_eq!(bench.ask(&mut h, b":MS#", S(1)), b"5");
    let frames = bench.frames_since(mark);
    assert!(!frames.iter().any(|f| f == ":MS#"), "not sent: {frames:?}");
    assert!(
        frames.contains(&":GXAS#".to_string()),
        "the state read first"
    );
    let g = client.events_of(event::HANDSET_GESTURE);
    let g = &g.last().unwrap().body;
    assert_eq!(g["sent"], false);
    assert_eq!(g["proposition"], 3);
    let state = bench.state();
    assert_eq!(state.relay.answered_by_liaison, 1);
    let last = state.handset.last_goto.unwrap();
    assert!(!last.sent && last.reply == "5");
    bench.run(S(1));
    let status = bench.state().mount.unwrap().status;
    assert!(status.slewing, "the goto under way goes on");
    assert!((status.target_ra_hours * 15.0 - ra).abs() < 1e-6);
}

/// S62 and proposition 11: the liaison killed in the middle of a relayed move. The next run's
/// opening reads a guiding « buttons », reads it again a ‹période de reprise› later, and, neither
/// the relay nor the lane holding a move, stops it by the lane: `:Qn#`, `:Qs#`, `:Qe#`, `:Qw#`;
/// said.
#[test]
fn deg_s62_deplacement_orphelin_a_l_ouverture() {
    let board = altaz_board();
    let dir = temp_dir("s62");
    let setup = || Setup {
        dir: Some(dir.clone()),
        ..Setup::default()
    };
    let mut first = Bench::with(&board, setup());
    first.run_until_identified(S(5));
    let mut h = first.handset();
    assert_eq!(first.ask(&mut h, b":Mw#", MS(100)), b"");
    first.run(S(1));
    drop(h);
    drop(first); // the process dies: its stop line with it
    board.advance(S(2)).unwrap();
    let mut second = Bench::with(&board, setup());
    let mut client = second.client();
    client.hello();
    client.subscribe(false, true, Some(0));
    second.run_until_identified(S(5));
    assert_eq!(
        second.state().mount.unwrap().status.guiding.state,
        3,
        "the axis still moves"
    );
    second.run(S(3));
    let stops: Vec<String> = second
        .frames()
        .into_iter()
        .filter(|f| f.starts_with(":Q"))
        .collect();
    assert_eq!(stops, [":Qn#", ":Qs#", ":Qe#", ":Qw#"]);
    let stop = client.events_of(event::MOVE_STOP);
    assert_eq!(stop.len(), 1);
    assert_eq!(stop[0].body["cause"], "orphan_at_opening");
    assert_eq!(stop[0].body["outcome"], "stopped");
    assert_eq!(second.state().mount.unwrap().status.guiding.state, 0);
    drop(second);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Proposition 11, its condition: a guiding « buttons » at the opening that the relay holds — the
/// hand controller moving again — is not stopped.
#[test]
fn proposition_11_a_move_the_relay_holds_is_not_an_orphan() {
    let board = altaz_board();
    usb(&board, b":Mn#", b"");
    board.advance(MS(500)).unwrap();
    let mut bench = Bench::new(&board);
    let mut h = bench.handset();
    bench.run_until_identified(S(5));
    assert_eq!(bench.ask(&mut h, b":Mn#", MS(100)), b"");
    bench.run(S(3));
    assert!(!bench.frames().iter().any(|f| f.starts_with(":Q")));
    assert_eq!(bench.state().handset.moving, ["n"]);
    assert_eq!(bench.ask(&mut h, b":Qn#", MS(100)), b"");
}

/// S63, the relay's part: a time and a date set by hand through the relay (`:SL…#`, `:SC…#`, as
/// the hand controller's « Date / Heure » menu sends them, `Settings_TimeSite.cpp`), replied `1`,
/// establish the time as set by hand (proposition 1); the board's new time is published, the Pi's
/// clock left as it is.
#[test]
fn deg_s63_reglage_a_la_main_relaye() {
    let board = altaz_board();
    let mut bench = Bench::new(&board);
    bench.run_until_identified(S(5));
    bench.run(S(1));
    let mut client = bench.subscriber();
    let mut h = bench.handset();
    assert_eq!(bench.ask(&mut h, b":SL22:30:00#", S(1)), b"1");
    assert_eq!(
        bench.state().time.origin,
        TimeOrigin::NotEstablished,
        "a time alone"
    );
    assert_eq!(bench.ask(&mut h, b":SC10/15/26#", S(1)), b"1");
    let state = bench.state();
    assert_eq!(state.time.origin, TimeOrigin::Manual);
    assert!(state.time.manual.time && state.time.manual.date);
    bench.run(S(1));
    let time = bench.state().time;
    assert!((time.board_utc.unwrap() - board.rtc().unwrap().as_secs() as i64).abs() <= 1);
    assert!(
        (time.system_clock.offset_ms.unwrap() - pi_minus_board_ms(&bench, &board)).abs() <= 1000
    );
    assert_pi_clock_untouched(&bench, Setup::default().pi_off);
    let origin = client.events_of(event::TIME_ORIGIN);
    assert_eq!(origin.last().unwrap().body["origin"], "manual");
    assert_eq!(origin.last().unwrap().body["established"], true);
}

// --- § 5.11 The rate offset: the operation of the liaison (K4, #163) --------------------------
//
// The liaison's part of S71 to S88 (the degradation's § 12): what it sends, what it reads back,
// what it gives back, the mark, the signature, the lease. What the pointing does of it — the
// suspension, its reasons, the pose again — is K7's: the client of these tests plays it on the
// socket, as the existing tests do.

/// The mark « en vol » of the bench.
fn mark_path(bench: &Bench) -> std::path::PathBuf {
    bench.paths.rate_offset_mark.clone().expect("a mark path")
}

/// Asks `action` with `args`, and runs the liaison until its response, at most 3 s.
fn ask_op(
    bench: &mut Bench,
    client: &mut Client,
    action: &str,
    args: serde_json::Value,
) -> cyclops_messages::Response {
    let id = client.request_with(action, args);
    let end = bench.board.now() + S(3);
    loop {
        bench.run(MS(10));
        if let Some(r) = client.response(id) {
            return r;
        }
        assert!(bench.board.now() < end, "no response to {action}");
    }
}

/// `mount.set_rate_offset` with ρ and δ, accepted: its result.
fn pose(bench: &mut Bench, client: &mut Client, ra: f64, dec: f64) -> RateOffset {
    let r = ask_op(
        bench,
        client,
        action::SET_RATE_OFFSET,
        json!({ "ra_rate": ra, "dec_rate": dec }),
    );
    let result: RateOffset = serde_json::from_value(accepted(&r)).unwrap();
    assert_eq!(
        r.judged_on,
        Some(result.judged_on),
        "judged on its readback"
    );
    result
}

/// `mount.cancel_rate_offset`, accepted: its result.
fn cancel(bench: &mut Bench, client: &mut Client) -> RateOffset {
    let r = ask_op(bench, client, action::CANCEL_RATE_OFFSET, json!(null));
    serde_json::from_value(accepted(&r)).unwrap()
}

/// A client that said hello, subscribed to the events, and asks.
fn pointing(bench: &mut Bench) -> Client {
    bench.subscriber()
}

/// The frames `:SXR…` the liaison wrote since `mark`.
fn sxr_since(bench: &Bench, mark: usize) -> Vec<String> {
    bench
        .frames_since(mark)
        .into_iter()
        .filter(|f| f.starts_with(":SXR"))
        .collect()
}

/// The canonical frames of a pose of ρ and δ, as the liaison writes them (CT §§ 4.9, 4.10).
fn pose_frames(ra: f64, dec: f64) -> [String; 2] {
    [
        WriteFrame::RateRa(Rate::canonical(ra).unwrap()).text(),
        WriteFrame::RateDec(Rate::signed_dec(dec).unwrap()).text(),
    ]
}

const CANCEL_FRAMES: [&str; 2] = [":SXRr,0000000000000000#", ":SXRd,0000000000000000#"];

/// Every frame the liaison wrote is of the closed set: a reading, the lone `#`, or `:SXRr` and
/// `:SXRd` in canonical form — 16 hex digits, byte 0 at `ff` or the value zero (CT § 4.9).
fn assert_closed_set(bench: &Bench) {
    for frame in bench.frames_not_readings() {
        let ok = (frame.starts_with(":SXRr,") || frame.starts_with(":SXRd,"))
            && frame.len() == 23
            && frame.ends_with('#')
            && frame[6..22]
                .bytes()
                .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
            && (frame[6..8] == *"ff" || frame[6..22] == *"0000000000000000");
        assert!(ok, "the liaison wrote {frame:?}, outside the closed set");
    }
}

/// What the board reads back after `:SXRr` posed `ra` (CT § 4.9): fl(1 − fl(1 − ρ)).
fn ra_back(ra: f64) -> f64 {
    f64::from_bits(ra_readback(Rate::canonical(ra).unwrap()))
}

/// From the first frame starting with `start` that passes to the board on the hand-controller
/// port, the `occurrence`-th (from 1), keeps `keep` bytes and drops every byte after them: the Pi's
/// power cut in the middle of the frame (CT § 2.6). Nothing reaches the board after the cut.
fn cut_in(board: &Board, start: &'static [u8], occurrence: usize, keep: usize) {
    let mut window: Vec<u8> = Vec::new();
    let mut seen = 0;
    let mut kept: Option<usize> = None;
    board.tamper(
        Port::Shc,
        Direction::ToBoard,
        Some(Box::new(move |p: &Passing| {
            if let Some(k) = kept.as_mut() {
                if *k >= keep {
                    return Vec::new();
                }
                *k += 1;
                return vec![p.byte];
            }
            window.push(p.byte);
            if window.len() > start.len() {
                window.remove(0);
            }
            if window == start {
                seen += 1;
                if seen == occurrence {
                    // The bytes of `start` passed already; count them among those kept.
                    assert!(keep >= start.len(), "the cut comes after `start`");
                    kept = Some(start.len());
                }
            }
            vec![p.byte]
        })),
    );
}

/// A liaison on `board` keeping its files in `dir`: its runs share the mark, as two runs of the
/// liaison on one Pi share `/run`.
fn bench_in(board: &Board, dir: &std::path::Path) -> Bench {
    Bench::with(
        board,
        Setup {
            dir: Some(dir.to_path_buf()),
            ..Setup::default()
        },
    )
}

/// S71, the liaison's part: `:SXRr` and `:SXRd` answered `1`, the readback does not show what the
/// pose had to leave — here `:SXRd` altered on its way (S09), one hex digit changed: the board
/// posed another δ, and answered `1`. The liaison gives back what it read (`match` false, the owner
/// `other`, the mark removed); it decides nothing more. The client poses again, once — what the
/// pointing will do (K7) — and the second pose is run and read back right.
#[test]
fn deg_s71_relecture_differente_repose_une_fois() {
    let board = altaz_board();
    let mut bench = Bench::new(&board);
    bench.run_until_identified(S(5));
    let mut client = pointing(&mut bench);
    // The third hex digit of the next :SXRd, changed once.
    let mut window: Vec<u8> = Vec::new();
    let mut digit: Option<usize> = None;
    let mut done = false;
    board.tamper(
        Port::Shc,
        Direction::ToBoard,
        Some(Box::new(move |p: &Passing| {
            if done {
                return vec![p.byte];
            }
            if let Some(n) = digit.as_mut() {
                *n += 1;
                if *n == 3 {
                    done = true;
                    return vec![if p.byte == b'0' { b'1' } else { b'0' }];
                }
                return vec![p.byte];
            }
            window.push(p.byte);
            if window.ends_with(b":SXRd,") {
                digit = Some(0);
            }
            vec![p.byte]
        })),
    );
    let mark = bench.mark();
    let first = pose(&mut bench, &mut client, 0.002, 2.0);
    assert!(first.sent);
    assert_eq!(first.dec_reply.as_deref(), Some("1"));
    assert_eq!(first.matches, Some(false), "{first:?}");
    assert_eq!(first.ra_rate, ra_back(0.002), "ρ posed as asked");
    assert_ne!(
        first.dec_rate.to_bits(),
        Rate::canonical(2.0).unwrap().bits()
    );
    assert_eq!(first.owner, RateOwner::Other);
    assert!(
        !mark_path(&bench).exists(),
        "no offset of Cyclops read: no mark"
    );
    let second = pose(&mut bench, &mut client, 0.002, 2.0);
    assert_eq!(second.matches, Some(true), "{second:?}");
    assert_eq!(second.owner, RateOwner::Cyclops);
    assert_eq!(
        second.dec_rate.to_bits(),
        Rate::canonical(2.0).unwrap().bits()
    );
    assert!(mark_path(&bench).exists());
    let [r, d] = pose_frames(0.002, 2.0);
    assert_eq!(
        sxr_since(&bench, mark),
        [r.as_str(), d.as_str(), r.as_str(), d.as_str()],
        "two poses, nothing else"
    );
    // Each pose read back right after its frames, on the same line (D2).
    let frames = bench.frames_since(mark);
    let at = frames.iter().rposition(|f| *f == d).unwrap();
    assert_eq!(frames[at + 1], ":GXAS#");
    // Both poses found the owner not Cyclops's before them: both said.
    let set = bodies(&mut client, event::RATE_OFFSET_SET);
    assert_eq!(set.len(), 2);
    assert_eq!(set[0]["owner"], "other");
    assert_eq!(set[1]["owner"], "cyclops");
    assert_closed_set(&bench);
}

/// S72: `:SXRd` answers `0`. A German mount, compensated in RA alone — an equatorial's default
/// (`EEPROM.cpp:250-254`): the mount type blocks nothing (H3), the pose goes on the line, the board
/// answers `0` to `:SXRd`, and the liaison sets ρ back to zero at once, before its readback, and
/// gives the reply back (`dec_reply` `0`): nothing of Cyclops's is left (CT § 6.4, step 2).
#[test]
fn deg_s72_sxrd_refuse_sur_equatoriale() {
    let board = altaz_board();
    usb(&board, b":S!1#", b"1"); // German, equatorial: it restarts
    board.advance(S(6)).unwrap();
    let mut bench = Bench::new(&board);
    bench.run_until_identified(S(5));
    assert_eq!(bench.state().hypotheses.h3, Check::Holds);
    let status = bench.state().mount.unwrap().status;
    assert_eq!(status.mount_type, 1);
    assert_eq!(
        status.tracking_compensation, 1,
        "RA alone, an equatorial's default"
    );
    let mut client = pointing(&mut bench);
    let mark = bench.mark();
    let result = pose(&mut bench, &mut client, 0.002, 2.0);
    assert!(result.sent);
    assert_eq!(result.dec_reply.as_deref(), Some("0"));
    let [r, d] = pose_frames(0.002, 2.0);
    assert_eq!(
        sxr_since(&bench, mark),
        [r.as_str(), d.as_str(), CANCEL_FRAMES[0]],
        ":SXRr at zero again, at once"
    );
    let frames = bench.frames_since(mark);
    let at = frames.iter().position(|f| f == CANCEL_FRAMES[0]).unwrap();
    assert_eq!(frames[at + 1], ":GXAS#", "then the readback");
    assert_eq!((result.ra_rate, result.dec_rate), (0.0, 0.0));
    assert_eq!(result.matches, Some(false));
    assert_eq!(result.owner, RateOwner::None);
    assert!(
        !mark_path(&bench).exists(),
        "nothing of Cyclops's on the board"
    );
    assert_closed_set(&bench);
}

/// CT § 1, H3: **a pose on a German mount compensated on both axes is not refused**, and is read
/// back as on an alt-az mount. `:T2#` (`Command_T.cpp:99-110`, refused in alt-az only) puts the
/// compensation on both axes; the same pose, on this board and on an alt-az one: `:SXRd` answers
/// `1`, and the readback — ρ and δ to the bit, the judgement, the owner, the mark — is the same.
#[test]
fn pose_sur_allemande_compensee_sur_deux_axes_relue_comme_en_alt_az() {
    let altaz = {
        let board = altaz_board();
        let mut bench = Bench::new(&board);
        bench.run_until_identified(S(5));
        let mut client = pointing(&mut bench);
        pose(&mut bench, &mut client, 0.002, 2.0)
    };
    assert_eq!(altaz.matches, Some(true), "{altaz:?}");

    let board = altaz_board();
    usb(&board, b":S!1#", b"1"); // German: it restarts
    board.advance(S(6)).unwrap();
    usb(&board, b":T2#", b"1");
    let mut bench = Bench::new(&board);
    bench.run_until_identified(S(5));
    let status = bench.state().mount.unwrap().status;
    assert_eq!((status.mount_type, status.tracking_compensation), (1, 2));
    let mut client = pointing(&mut bench);
    let mark = bench.mark();
    let german = pose(&mut bench, &mut client, 0.002, 2.0);
    assert!(german.sent, "not refused");
    assert_eq!(german.dec_reply.as_deref(), Some("1"));
    assert_eq!(german.matches, Some(true), "{german:?}");
    assert_eq!(german.ra_rate.to_bits(), ra_back(0.002).to_bits());
    assert_eq!(
        german.dec_rate.to_bits(),
        Rate::canonical(2.0).unwrap().bits()
    );
    assert_eq!(
        (
            german.dec_reply.as_deref(),
            german.matches,
            german.ra_rate.to_bits(),
            german.dec_rate.to_bits(),
            german.owner,
        ),
        (
            altaz.dec_reply.as_deref(),
            altaz.matches,
            altaz.ra_rate.to_bits(),
            altaz.dec_rate.to_bits(),
            altaz.owner,
        ),
        "read back as in alt-az"
    );
    assert_eq!(german.owner, RateOwner::Cyclops);
    assert!(mark_path(&bench).exists());
    let [r, d] = pose_frames(0.002, 2.0);
    assert_eq!(sxr_since(&bench, mark), [r.as_str(), d.as_str()]);
    let frames = bench.frames_since(mark);
    let at = frames.iter().position(|f| *f == d).unwrap();
    assert_eq!(frames[at + 1], ":GXAS#", "then the readback");
    assert_eq!(
        german.judged_on.reading,
        bench
            .published(&mut client)
            .rate_offset
            .readback
            .unwrap()
            .reading
    );
    assert_closed_set(&bench);
}

/// CT § 6.1, the exception: **the cancellation of its own rate offset stays allowed under a broken
/// hypothesis** — the gesture that takes Cyclops's offset off a board that breaks H4 to H6. A pose
/// read back right, then H4 broken (the packet says the motors off): a new pose is refused
/// (`hypothesis_broken`, nothing sent), the cancellation is run — the canonical zeros, then
/// `:GXAS#` — and reads zero back.
#[test]
fn deg_s72_annulation_permise_sous_une_hypothese_rompue() {
    let board = altaz_board();
    let mut bench = Bench::new(&board);
    bench.run_until_identified(S(5));
    let mut client = pointing(&mut bench);
    assert_eq!(
        pose(&mut bench, &mut client, 0.002, 1.0).owner,
        RateOwner::Cyclops
    );
    rewrite_gxas(&board, |raw| raw[5] &= !0b1000);
    bench.run(MS(400));
    assert!(matches!(bench.state().hypotheses.h4, Check::Broken { .. }));
    let mark = bench.mark();
    let r = ask_op(
        &mut bench,
        &mut client,
        action::SET_RATE_OFFSET,
        json!({ "ra_rate": 0.002, "dec_rate": 1.0 }),
    );
    assert_eq!(refused(&r), Reason::HypothesisBroken);
    assert!(
        sxr_since(&bench, mark).is_empty(),
        "the pose: nothing on the line"
    );
    let cancelled = cancel(&mut bench, &mut client);
    assert!(cancelled.sent);
    assert_eq!(cancelled.matches, Some(true));
    assert_eq!((cancelled.ra_rate, cancelled.dec_rate), (0.0, 0.0));
    assert_eq!(sxr_since(&bench, mark), CANCEL_FRAMES);
    let frames = bench.frames_since(mark);
    let at = frames.iter().position(|f| f == CANCEL_FRAMES[1]).unwrap();
    assert_eq!(frames[at + 1], ":GXAS#", "then the readback");
    assert_eq!(
        cancelled.judged_on.reading,
        bench
            .published(&mut client)
            .rate_offset
            .readback
            .unwrap()
            .reading
    );
    assert!(!mark_path(&bench).exists());
    let causes = bodies(&mut client, event::RATE_OFFSET_CANCELLED);
    assert_eq!(causes.len(), 1);
    assert_eq!(causes[0]["cause"], "request");
    assert_closed_set(&bench);
}

/// S74: the mode read (byte 0 bits 2-3). The firmware puts it at 3, « target », after a pose, and
/// back at 0, sidereal, after the cancellation; the liaison gives it back. A mode read that does not
/// follow — here the packet says solar — changes nothing to the judgement on the values: the pose
/// still matches, the offset still Cyclops's (the degradation: journaled by the pointing, no
/// effect).
#[test]
fn deg_s74_mode_relu() {
    let board = altaz_board();
    usb(&board, b":Te#", b"1"); // tracking
    let mut bench = Bench::new(&board);
    bench.run_until_identified(S(5));
    let mut client = pointing(&mut bench);
    let posed = pose(&mut bench, &mut client, -0.001, 0.0);
    assert_eq!(posed.matches, Some(true));
    assert!(posed.tracking);
    assert_eq!(posed.mode, 3, "« target » after a pose");
    assert_eq!(
        posed.dec_rate.to_bits(),
        Rate::SIGNATURE.bits(),
        "δ = 0 posed signed"
    );
    let cancelled = cancel(&mut bench, &mut client);
    assert!(cancelled.sent);
    assert_eq!(cancelled.matches, Some(true));
    assert_eq!(cancelled.mode, 0, "sidereal again after the cancellation");
    rewrite_gxas(&board, |raw| raw[0] = (raw[0] & !0b1100) | (1 << 2));
    let posed = pose(&mut bench, &mut client, -0.001, 0.0);
    assert_eq!(posed.mode, 1, "the mode as read");
    assert_eq!(posed.matches, Some(true), "the values judge the pose");
    assert_eq!(posed.owner, RateOwner::Cyclops);
    assert_closed_set(&bench);
}

/// S78: a value not finite, or out of `‹borne›`. JSON has neither NaN nor infinity: a request that
/// writes them is not a message (`bad_request`, without its id); a number the decoding does not
/// give finite, a string, an argument missing or one too many: `bad_request`; |ρ| > 1 or
/// |δ| > 15: `out_of_range`. Nothing reaches the line, and no mark is written.
#[test]
fn deg_s78_nan_refuse_rien_ne_part() {
    let board = altaz_board();
    let mut bench = Bench::new(&board);
    bench.run_until_identified(S(5));
    let mut client = pointing(&mut bench);
    let mark = bench.mark();
    client.send_raw(
        br#"{"type":"request","id":90,"action":"mount.set_rate_offset","args":{"ra_rate":NaN,"dec_rate":0}}
"#,
    );
    client.send_raw(
        br#"{"type":"request","id":91,"action":"mount.set_rate_offset","args":{"ra_rate":1e400,"dec_rate":0}}
"#,
    );
    bench.run(MS(100));
    let anonymous: Vec<_> = client
        .responses()
        .into_iter()
        .filter(|r| r.id.is_none())
        .collect();
    assert_eq!(anonymous.len(), 2, "neither is a message: {anonymous:?}");
    for r in &anonymous {
        assert_eq!(refused(r), Reason::BadRequest);
    }
    for (args, reason) in [
        (
            json!({ "ra_rate": "NaN", "dec_rate": 0.0 }),
            Reason::BadRequest,
        ),
        (json!({ "ra_rate": 0.1 }), Reason::BadRequest),
        (
            json!({ "ra_rate": 0.1, "dec_rate": 0.0, "lease": 9 }),
            Reason::BadRequest,
        ),
        (json!([0.1, 0.0]), Reason::BadRequest),
        (
            json!({ "ra_rate": -1.5, "dec_rate": 0.0 }),
            Reason::OutOfRange,
        ),
        (
            json!({ "ra_rate": 0.0, "dec_rate": 15.01 }),
            Reason::OutOfRange,
        ),
    ] {
        let r = ask_op(
            &mut bench,
            &mut client,
            action::SET_RATE_OFFSET,
            args.clone(),
        );
        assert_eq!(refused(&r), reason, "{args}");
    }
    let r = ask_op(
        &mut bench,
        &mut client,
        action::CANCEL_RATE_OFFSET,
        json!({ "now": true }),
    );
    assert_eq!(refused(&r), Reason::BadRequest, "cancel takes no argument");
    assert!(sxr_since(&bench, mark).is_empty(), "nothing on the line");
    assert!(!mark_path(&bench).exists(), "no mark");
    assert!(bodies(&mut client, event::REFUSED).len() >= 7);
    // The bound itself is a pose.
    let at_bound = pose(&mut bench, &mut client, 1.0, -15.0);
    assert_eq!(at_bound.matches, Some(true));
    assert_closed_set(&bench);
}

/// S76, the liaison's part: another client replaces Cyclops's rate offset (here on the USB port,
/// in the legacy decimal form). The next reading shows its owner `other`: said
/// (`rate_offset_changed`), the mark removed. The liaison never cancels it — a cancellation asked
/// sends nothing (`sent` false), the lease's end sends nothing — and it does not refuse a pose over
/// it: the pointing does not ask for one, but on an action of the user (S76).
#[test]
fn deg_s76_decalage_d_un_autre_client() {
    let board = altaz_board();
    let mut bench = Bench::new(&board);
    bench.run_until_identified(S(5));
    let mut client = pointing(&mut bench);
    let ours = pose(&mut bench, &mut client, 0.002, 1.0);
    assert_eq!(ours.owner, RateOwner::Cyclops);
    assert!(mark_path(&bench).exists());
    usb(&board, b":SXRr,0.0005#", b"1");
    bench.run(MS(400));
    let changed = bodies(&mut client, event::RATE_OFFSET_CHANGED);
    assert_eq!(changed.len(), 1);
    assert_eq!(changed[0]["owner"], "other");
    let state = bench.published(&mut client).rate_offset;
    assert_eq!(state.owner, Some(RateOwner::Other));
    assert!(
        !state.mark && !mark_path(&bench).exists(),
        "the mark removed"
    );
    let mark = bench.mark();
    let nothing = cancel(&mut bench, &mut client);
    assert!(!nothing.sent);
    assert_eq!(nothing.owner, RateOwner::Other);
    assert_eq!(
        nothing.ra_rate,
        1.0 - (1.0 - 0.0005),
        "the other client's ρ, as read"
    );
    bench.run(S(6)); // past the lease of the pose
    assert!(
        sxr_since(&bench, mark).is_empty(),
        "never another client's offset"
    );
    let status = bench.state().mount.unwrap().status;
    assert_ne!(status.rate_ra, 0.0, "the other client's offset left");
    assert!(bodies(&mut client, event::RATE_OFFSET_CANCELLED).is_empty());
    // A pose over it is not refused.
    let over = pose(&mut bench, &mut client, 0.002, 1.0);
    assert_eq!(over.owner, RateOwner::Cyclops);
    assert_closed_set(&bench);
}

/// S79: a `:SXRr,` cut in its digits, left in the board's buffer by a power cut of the Pi; the
/// next liaison's `#` runs it: the fallback `strtod` reads a text that starts with `f`, zero (the
/// canonical form, CT § 4.9). The board held nothing before: zero read at the opening, the mark
/// removed, nothing sent. Then the same cut in a `:SXRd,` after its `:SXRr`: the board holds ρ,
/// δ back to zero; with the mark it is Cyclops's, cancelled (`mark`).
#[test]
fn deg_s79_residu_sxr_tronque() {
    for (start, ra_left) in [(&b":SXRr,"[..], false), (&b":SXRd,"[..], true)] {
        let board = altaz_board();
        let dir = temp_dir("s79");
        let mut first = bench_in(&board, &dir);
        first.run_until_identified(S(5));
        let mut client = pointing(&mut first);
        let start: &'static [u8] = if start == b":SXRr," {
            b":SXRr,"
        } else {
            b":SXRd,"
        };
        cut_in(&board, start, 1, start.len() + 7);
        let id = client.request_with(
            action::SET_RATE_OFFSET,
            json!({ "ra_rate": 0.002, "dec_rate": 1.0 }),
        );
        first.run(S(2));
        assert!(client.response(id).is_some());
        assert!(
            mark_path(&first).exists(),
            "the mark before the first frame"
        );
        drop(first); // the Pi's power cut
        board.tamper(Port::Shc, Direction::ToBoard, None);
        board.advance(MS(100)).unwrap();

        let mut second = bench_in(&board, &dir);
        let mut client = second.client();
        client.hello();
        client.subscribe(false, true, Some(0));
        let mark = second.mark();
        second.run_until_identified(S(5));
        second.run(MS(100));
        let residue = bodies(&mut client, event::RESIDUE);
        assert_eq!(residue.len(), 1);
        assert_eq!(residue[0]["reply"], "1");
        let cancelled = bodies(&mut client, event::RATE_OFFSET_CANCELLED);
        if ra_left {
            assert_eq!(cancelled.len(), 1);
            assert_eq!(cancelled[0]["cause"], "mark");
            assert_eq!(cancelled[0]["before"]["ra_rate"], ra_back(0.002));
            assert_eq!(cancelled[0]["before"]["dec_rate"], 0.0, "δ cut: zero");
            assert_eq!(sxr_since(&second, mark), CANCEL_FRAMES);
        } else {
            assert!(cancelled.is_empty(), "zero read: nothing to cancel");
            assert!(sxr_since(&second, mark).is_empty());
        }
        let status = second.state().mount.unwrap().status;
        assert_eq!((status.rate_ra, status.rate_dec), (0.0, 0.0));
        assert!(!mark_path(&second).exists(), "the mark removed");
        assert_closed_set(&second);
        drop(second);
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// The liaison's first run on `board`, in `dir`: a pose (ρ1, δ1) read back right, then a second
/// pose (ρ2, δ2) whose `:SXRr` is cut after `keep` bytes by the Pi's power cut. Returns the second
/// run of the liaison, opened on the residue, and a client subscribed since its start.
fn after_a_cut_pose(board: &Board, dir: &std::path::Path, keep: usize) -> (Bench, Client) {
    let mut first = bench_in(board, dir);
    first.run_until_identified(S(5));
    let mut client = pointing(&mut first);
    assert_eq!(
        pose(&mut first, &mut client, 0.002, 1.0).matches,
        Some(true)
    );
    first.run(MS(600)); // readings meanwhile, as between two poses
    cut_in(board, b":SXRr", 1, keep); // the second pose's
    let id = client.request_with(
        action::SET_RATE_OFFSET,
        json!({ "ra_rate": -0.003, "dec_rate": -2.0 }),
    );
    first.run(S(2));
    assert!(client.response(id).is_some());
    drop(first); // the Pi's power cut
    board.tamper(Port::Shc, Direction::ToBoard, None);
    board.advance(MS(100)).unwrap();
    let mut second = bench_in(board, dir);
    let mut client = second.client();
    client.hello();
    client.subscribe(false, true, Some(0));
    second.run_until_identified(S(5));
    second.run(MS(100));
    (second, client)
}

/// S80: a `:SXRr,` whole, without its `#`: the next liaison's `#` poses it, late. The board holds
/// the new ρ with the old δ; with the mark, it is Cyclops's, and cancelled — whatever the lease
/// (CT § 6.4, « À l'ouverture »).
#[test]
fn deg_s80_residu_sxr_complet() {
    let board = altaz_board();
    let dir = temp_dir("s80");
    let (second, mut client) = after_a_cut_pose(&board, &dir, 22);
    let residue = bodies(&mut client, event::RESIDUE);
    assert_eq!(residue[0]["reply"], "1");
    let cancelled = bodies(&mut client, event::RATE_OFFSET_CANCELLED);
    assert_eq!(cancelled.len(), 1);
    assert_eq!(cancelled[0]["cause"], "mark");
    assert_eq!(
        cancelled[0]["before"]["ra_rate"],
        ra_back(-0.003),
        "posed late"
    );
    assert_eq!(
        cancelled[0]["before"]["dec_hex"],
        Rate::canonical(1.0).unwrap().hex(),
        "the old δ"
    );
    assert_eq!(cancelled[0]["match"], true);
    let status = second.state().mount.unwrap().status;
    assert_eq!((status.rate_ra, status.rate_dec), (0.0, 0.0));
    assert!(!mark_path(&second).exists());
    assert_closed_set(&second);
    drop(second);
    let _ = std::fs::remove_dir_all(&dir);
}

/// S81: a `:SXRr` without its comma: the board reads its value at `command[5]`, past the end of the
/// frame, in what the previous command left there — an undetermined value (CT § 2.6). With the
/// mark, any rate offset read is Cyclops's, and cancelled.
#[test]
fn deg_s81_residu_sans_virgule_annule_a_l_ouverture() {
    let board = altaz_board();
    let dir = temp_dir("s81");
    let (second, mut client) = after_a_cut_pose(&board, &dir, 5);
    let residue = bodies(&mut client, event::RESIDUE);
    assert_eq!(residue[0]["reply"], "1", ":SXRr# run, answered");
    let cancelled = bodies(&mut client, event::RATE_OFFSET_CANCELLED);
    assert_eq!(cancelled.len(), 1);
    assert_eq!(cancelled[0]["cause"], "mark");
    let before_ra = cancelled[0]["before"]["ra_rate"].as_f64().unwrap();
    assert_ne!(before_ra, 0.0, "a value");
    assert_ne!(before_ra, ra_back(0.002), "not the first pose");
    assert_ne!(before_ra, ra_back(-0.003), "nor the second");
    let status = second.state().mount.unwrap().status;
    assert_eq!((status.rate_ra, status.rate_dec), (0.0, 0.0));
    assert!(!mark_path(&second).exists());
    assert_closed_set(&second);
    drop(second);
    let _ = std::fs::remove_dir_all(&dir);
}

/// S83: the pointing frozen or dead, a rate offset applied. Each pose renews the lease for
/// `‹bail décalage›`; without one for that long the liaison cancels its offset itself, reads it
/// back, removes its mark, and says it (`lease`).
#[test]
fn deg_s83_bail_expire_annule() {
    let board = altaz_board();
    let mut bench = Bench::new(&board);
    bench.run_until_identified(S(5));
    let mut client = pointing(&mut bench);
    let first = pose(&mut bench, &mut client, 0.002, 1.0);
    let lease = Config::default().lease;
    assert!(first.lease_ns.unwrap() > (lease - MS(200)).as_nanos() as u64);
    bench.run(S(4));
    let mark = bench.mark();
    pose(&mut bench, &mut client, 0.002, 1.0); // renewed
    let renewed = Duration::from_nanos(
        bench
            .published(&mut client)
            .rate_offset
            .last_pose
            .unwrap()
            .at_ns,
    );
    bench.run(S(4));
    assert!(
        bodies(&mut client, event::RATE_OFFSET_CANCELLED).is_empty(),
        "renewed: not yet"
    );
    assert!(bench.published(&mut client).rate_offset.lease_ns.unwrap() < S(1).as_nanos() as u64);
    bench.run(S(2));
    let cancelled = bodies(&mut client, event::RATE_OFFSET_CANCELLED);
    assert_eq!(cancelled.len(), 1);
    assert_eq!(cancelled[0]["cause"], "lease");
    assert_eq!(cancelled[0]["match"], true);
    // Two poses, the owner `cyclops` before the second: one `rate_offset_set` only, the holding's
    // beginning (the socket's contract § 4.5).
    let set = bodies(&mut client, event::RATE_OFFSET_SET);
    assert_eq!(set.len(), 1, "{set:?}");
    assert_eq!(set[0]["owner"], "cyclops");
    let at = cancelled[0]["readback"]["at_ns"].as_u64().unwrap();
    let after = Duration::from_nanos(at) - renewed;
    assert!(after >= lease && after < lease + MS(500), "{after:?}");
    let [r, d] = pose_frames(0.002, 1.0);
    assert_eq!(
        sxr_since(&bench, mark),
        [r.as_str(), d.as_str(), CANCEL_FRAMES[0], CANCEL_FRAMES[1]]
    );
    let state = bench.published(&mut client).rate_offset;
    assert_eq!(state.lease_ns, None);
    assert_eq!(state.owner, Some(RateOwner::None));
    assert!(!state.mark && !mark_path(&bench).exists());
    assert_closed_set(&bench);
}

/// S84: the pointing restarts before the lease ends. The lease is the board's offset's, not a
/// client's: the new client poses nothing, and the lease ends all the same.
#[test]
fn deg_s84_pointage_relance_ne_renouvelle_pas() {
    let board = altaz_board();
    let mut bench = Bench::new(&board);
    bench.run_until_identified(S(5));
    let mut old = pointing(&mut bench);
    pose(&mut bench, &mut old, 0.002, 1.0);
    let posed = board.now();
    drop(old); // the pointing dies
    bench.run(S(1));
    let mut new = pointing(&mut bench);
    let r = ask_op(&mut bench, &mut new, action::READ_STATE, json!(null));
    let reading: cyclops_messages::liaison::MountReading =
        serde_json::from_value(accepted(&r)).unwrap();
    assert_ne!(reading.status.rate_ra, 0.0, "the offset is there");
    assert_eq!(
        bench.published(&mut new).rate_offset.owner,
        Some(RateOwner::Cyclops)
    );
    bench.run(S(5));
    let cancelled = bodies(&mut new, event::RATE_OFFSET_CANCELLED);
    assert_eq!(cancelled.len(), 1);
    assert_eq!(cancelled[0]["cause"], "lease");
    let at = Duration::from_nanos(cancelled[0]["readback"]["at_ns"].as_u64().unwrap());
    assert!(at - posed < Config::default().lease + MS(500));
    assert!(!mark_path(&bench).exists());
}

/// S85: the liaison frozen or dead with a rate offset applied. The mark, written before the pose,
/// stays under `/run`; the next run of the liaison reads it at its opening: the offset read is
/// cancelled, read back, the mark removed, said (`mark`).
#[test]
fn deg_s85_liaison_relancee_annule_le_decalage_marque() {
    let board = altaz_board();
    let dir = temp_dir("s85");
    let mut first = bench_in(&board, &dir);
    first.run_until_identified(S(5));
    let mut client = pointing(&mut first);
    pose(&mut first, &mut client, 0.002, 0.0);
    assert!(mark_path(&first).exists());
    drop(first); // killed; the supervisor starts it again
    board.advance(S(2)).unwrap();
    let mut second = bench_in(&board, &dir);
    let mut client = second.client();
    client.hello();
    client.subscribe(true, true, Some(0));
    let mark = second.mark();
    second.run_until_identified(S(5));
    assert!(
        client.states()[0].1.rate_offset.mark,
        "the mark found at the start: the first state published, before the opening"
    );
    second.run(MS(100));
    let cancelled = bodies(&mut client, event::RATE_OFFSET_CANCELLED);
    assert_eq!(cancelled.len(), 1);
    assert_eq!(cancelled[0]["cause"], "mark");
    assert_eq!(cancelled[0]["before"]["ra_rate"], ra_back(0.002));
    assert_eq!(cancelled[0]["match"], true);
    let frames = second.frames_since(mark);
    let opened = frames.iter().position(|f| f == ":Ggf#").unwrap();
    assert_eq!(
        frames[opened + 1..opened + 4],
        [CANCEL_FRAMES[0], CANCEL_FRAMES[1], ":GXAS#"],
        "right after the opening"
    );
    let state = second.published(&mut client).rate_offset;
    assert!(!state.mark && !mark_path(&second).exists());
    assert_eq!(state.owner, Some(RateOwner::None));
    assert_closed_set(&second);
    drop(second);
    let _ = std::fs::remove_dir_all(&dir);
}

/// S86 and R12: the Pi restarted, `/run` lost with the mark. At the first opening of the new run,
/// a δ whose byte 0 is 0xff carries the signature: Cyclops's, cancelled and said (`signature`) —
/// its δ = 0 posed as the signature included. **The limit (R12)**: another client's δ that has, by
/// chance, its byte 0 at 0xff is taken for Cyclops's, and cancelled with its ρ.
#[test]
fn deg_s86_pi_redemarre_decalage_signe_annule() {
    let board = altaz_board();
    let mut first = Bench::new(&board);
    first.run_until_identified(S(5));
    let mut client = pointing(&mut first);
    pose(&mut first, &mut client, 0.002, 0.0);
    drop(first); // the Pi stops: its directory, /run, goes with it
    board.advance(S(20)).unwrap();
    let opened = |board: &Board| {
        let mut bench = Bench::new(board);
        let mut client = bench.client();
        client.hello();
        client.subscribe(true, true, Some(0));
        let mark = bench.mark();
        bench.run_until_identified(S(5));
        assert!(
            !client.states()[0].1.rate_offset.mark,
            "no mark: /run is new"
        );
        bench.run(MS(100));
        let cancelled = bodies(&mut client, event::RATE_OFFSET_CANCELLED);
        assert_eq!(cancelled.len(), 1);
        assert_eq!(cancelled[0]["cause"], "signature");
        assert_eq!(sxr_since(&bench, mark), CANCEL_FRAMES);
        let status = bench.state().mount.unwrap().status;
        assert_eq!((status.rate_ra, status.rate_dec), (0.0, 0.0));
        assert_closed_set(&bench);
        cancelled[0].clone()
    };
    let ours = opened(&board);
    assert_eq!(
        ours["before"]["dec_hex"], "ff00000000000000",
        "the signature"
    );

    // R12, the limit: another client's δ, byte 0 at 0xff by chance.
    usb(&board, b":SXRr,0.0005#", b"1");
    usb(&board, b":SXRd,ff00000000000040#", b"1"); // 2.0, its byte 0 at 0xff
    let theirs = opened(&board);
    assert_eq!(theirs["before"]["dec_hex"], "ff00000000000040");
    assert_ne!(theirs["before"]["ra_rate"], 0.0, "its ρ with it");
}

/// S86: the Pi restarted, another client's rate offset on the board, its δ without the signature:
/// left, and said (`rate_offset_found`); nothing sent.
#[test]
fn deg_s86_pi_redemarre_decalage_d_un_autre_laisse() {
    let board = altaz_board();
    usb(&board, b":SXRr,0.0005#", b"1");
    usb(&board, b":SXRd,0.5#", b"1");
    let mut bench = Bench::new(&board);
    let mut client = bench.client();
    client.hello();
    client.subscribe(false, true, Some(0));
    bench.run_until_identified(S(5));
    bench.run(S(2));
    let found = bodies(&mut client, event::RATE_OFFSET_FOUND);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0]["readback"]["dec_rate"], 0.5);
    assert!(bodies(&mut client, event::RATE_OFFSET_CANCELLED).is_empty());
    assert!(bench.frames_not_readings().is_empty(), "nothing sent");
    assert_eq!(
        bench.published(&mut client).rate_offset.owner,
        Some(RateOwner::Other)
    );
    let status = bench.state().mount.unwrap().status;
    assert_eq!(status.rate_dec, 0.5, "left");
}

/// S87: the board restarts during a holding. It loses the rate offset; the reopening reads zero:
/// the mark removed, nothing to cancel, the change said (the owner was Cyclops).
#[test]
fn deg_s87_marque_effacee_carte_redemarree() {
    let board = altaz_board();
    usb(&board, b":Te#", b"1");
    let mut bench = Bench::new(&board);
    bench.run_until_identified(S(5));
    let mut client = pointing(&mut bench);
    pose(&mut bench, &mut client, 0.002, 1.0);
    assert!(mark_path(&bench).exists());
    let mark = bench.mark();
    board.restart(S(3)).unwrap();
    bench.run(S(12));
    assert_eq!(client.events_of(event::BOARD_RESTARTED).len(), 1);
    let changed = bodies(&mut client, event::RATE_OFFSET_CHANGED);
    assert_eq!(changed.len(), 1);
    assert_eq!(changed[0]["owner"], "none");
    assert!(bodies(&mut client, event::RATE_OFFSET_CANCELLED).is_empty());
    assert!(sxr_since(&bench, mark).is_empty(), "nothing to cancel");
    let state = bench.published(&mut client).rate_offset;
    assert!(!state.mark && !mark_path(&bench).exists());
    assert_eq!(state.owner, Some(RateOwner::None));
    assert_eq!(state.lease_ns, None);
}

/// S88: the session lost during a holding (the mount mute, S56). The cancellation cannot go while
/// the session is lost; at the reopening, the mark there, the liaison cancels the offset —
/// **whether the lease has ended or not** [architect, 2026-10-18: the offset is not kept at a
/// reopening, even the last pose of this liaison, its lease running]; the pointing, alive, poses
/// again after.
#[test]
fn deg_s88_session_perdue_decalage_marque_annule_a_la_reouverture() {
    for outage in [S(2), S(8)] {
        let board = altaz_board();
        let mut bench = Bench::new(&board);
        bench.run_until_identified(S(5));
        let mut client = pointing(&mut bench);
        pose(&mut bench, &mut client, 0.002, 1.0);
        board.cut_line(Port::Shc, Direction::ToBoard, true);
        bench.run(outage);
        assert!(matches!(bench.state().session, Session::Mute { .. }));
        let lease = bench.published(&mut client).rate_offset.lease_ns.unwrap();
        assert_eq!(lease > 0, outage < Config::default().lease, "{outage:?}");
        board.cut_line(Port::Shc, Direction::ToBoard, false);
        let mark = bench.mark();
        bench.run_until_identified(S(5));
        bench.run(MS(100));
        let cancelled = bodies(&mut client, event::RATE_OFFSET_CANCELLED);
        assert_eq!(cancelled.len(), 1, "{outage:?}");
        assert_eq!(cancelled[0]["cause"], "mark");
        assert_eq!(
            cancelled[0]["before"]["ra_rate"],
            ra_back(0.002),
            "its last pose"
        );
        assert_eq!(sxr_since(&bench, mark), CANCEL_FRAMES);
        assert!(!mark_path(&bench).exists());
        assert_eq!(bench.published(&mut client).rate_offset.lease_ns, None);
        // The pointing poses again.
        let again = pose(&mut bench, &mut client, 0.002, 1.0);
        assert_eq!(again.matches, Some(true));
        assert_closed_set(&bench);
    }
}

/// R14, the limit: with the mark, every rate offset read at the opening is taken for Cyclops's —
/// on purpose, a residue's value being indistinguishable from another client's (S81). Another
/// client that poses its own while the session is down (S88, here; or while the liaison is dead,
/// S85) has it cancelled at the reopening.
#[test]
fn deg_r14_decalage_pose_pendant_la_coupure_annule() {
    let board = altaz_board();
    let mut bench = Bench::new(&board);
    bench.run_until_identified(S(5));
    let mut client = pointing(&mut bench);
    pose(&mut bench, &mut client, 0.002, 1.0);
    board.cut_line(Port::Shc, Direction::ToBoard, true);
    bench.run(S(2));
    assert!(matches!(bench.state().session, Session::Mute { .. }));
    // Another client on the USB port, during the cut.
    usb(&board, b":SXRr,0.0005#", b"1");
    usb(&board, b":SXRd,0.5#", b"1");
    board.cut_line(Port::Shc, Direction::ToBoard, false);
    bench.run_until_identified(S(5));
    bench.run(MS(100));
    let cancelled = bodies(&mut client, event::RATE_OFFSET_CANCELLED);
    assert_eq!(cancelled.len(), 1);
    assert_eq!(cancelled[0]["cause"], "mark");
    assert_eq!(
        cancelled[0]["before"]["dec_rate"], 0.5,
        "the other client's"
    );
    let status = bench.state().mount.unwrap().status;
    assert_eq!((status.rate_ra, status.rate_dec), (0.0, 0.0), "cancelled");
}

// --- The cancellation of the opening that stays due (#395) -------------------------------------
//
// A cancellation of the opening, by the mark or the signature, that ends without zero read stays
// due: the liaison tries it again at most once per `‹période de reprise›`, until zero is read or a
// pose of Cyclops replaces it; the mark carries it across a loss of the session and a restart of
// the liaison (CT § 6.4, « À l'ouverture » ; degradation S85, S86, S88).

/// How the cancellation's frames fail on their way — the frames `:SXR…` at zero only: the poses'
/// and the readings pass.
#[derive(Clone, Copy, Debug)]
enum CancelFault {
    /// `:SXRr` at zero run by the board, its reply changed into a byte not of its form
    /// (`Failure::Invalid`): ρ at 0, δ intact.
    RaInvalid,
    /// `:SXRr` at zero run by the board, its reply lost (`Failure::Timeout`): ρ at 0, δ intact.
    RaLost,
    /// `:SXRr` at zero lost on its way, whole: the board runs nothing, the opening's value stays.
    RaCut,
    /// `:SXRd` at zero cut on its way, nothing of it reaching the board (`Failure::Timeout`): ρ at
    /// 0, δ intact. A cut that left the board a part of it would be run with the next frame's
    /// bytes as its value, which reads zero (`strtod`): the cancellation done, nothing to try.
    DecCut,
}

/// Arms `fault` on the hand-controller port; it holds while the switch returned is on. Each frame
/// to the board is held until its `#`, then passes whole, or not at all.
fn fail_cancel(board: &Board, fault: CancelFault) -> Arc<AtomicBool> {
    let on = Arc::new(AtomicBool::new(true));
    let mangle = Arc::new(AtomicBool::new(false));
    let (armed, reply) = (Arc::clone(&on), Arc::clone(&mangle));
    let mut frame: Option<Vec<u8>> = None;
    board.tamper(
        Port::Shc,
        Direction::ToBoard,
        Some(Box::new(move |p: &Passing| {
            if p.byte == b':' {
                return frame.replace(vec![b':']).unwrap_or_default();
            }
            let Some(f) = frame.as_mut() else {
                return vec![p.byte];
            };
            f.push(p.byte);
            if p.byte != b'#' {
                return Vec::new();
            }
            let f = frame.take().unwrap();
            if armed.load(Ordering::SeqCst) {
                let ra = f == CANCEL_FRAMES[0].as_bytes();
                let dec = f == CANCEL_FRAMES[1].as_bytes();
                match fault {
                    CancelFault::RaInvalid | CancelFault::RaLost if ra => {
                        reply.store(true, Ordering::SeqCst)
                    }
                    CancelFault::RaCut if ra => return Vec::new(),
                    CancelFault::DecCut if dec => return Vec::new(),
                    _ => {}
                }
            }
            f
        })),
    );
    board.tamper(
        Port::Shc,
        Direction::FromBoard,
        Some(Box::new(move |p: &Passing| {
            if !mangle.swap(false, Ordering::SeqCst) {
                return vec![p.byte];
            }
            match fault {
                CancelFault::RaInvalid => vec![b'2'],
                _ => Vec::new(),
            }
        })),
    );
    on
}

/// The writes of `:SXRr` at zero since `mark` (a [`Bench::write_mark`]), and their instants.
fn cancel_writes(bench: &Bench, mark: usize) -> Vec<Duration> {
    bench
        .writes_since(mark)
        .into_iter()
        .filter(|(_, w)| w == CANCEL_FRAMES[0])
        .map(|(at, _)| at)
        .collect()
}

/// Runs until the cancellation of the opening has failed and is due, as published.
fn until_cancel_due(bench: &mut Bench) {
    bench.run_until(S(8), "a cancellation due", |s| {
        s.rate_offset.cancel_due.is_some()
    });
}

/// After a cancellation due, the line healthy again: the cancellation goes again within a
/// `‹période de reprise›` and a bit, without a new opening, and zero is read; the obligation and
/// the mark are gone.
fn assert_retried_to_zero(bench: &mut Bench, client: &mut Client, frames_mark: usize) {
    bench.run(MS(1500));
    let frames = bench.frames_since(frames_mark);
    assert!(
        !frames.iter().any(|f| f == "#" || f == ":GVP#"),
        "no new opening: {frames:?}"
    );
    let sxr = sxr_since(bench, frames_mark);
    let at = sxr
        .windows(2)
        .position(|w| w == CANCEL_FRAMES)
        .expect("the cancellation's two frames, whole");
    assert_eq!(&sxr[at..at + 2], CANCEL_FRAMES);
    let state = bench.published(client);
    let status = state.mount.unwrap().status;
    assert_eq!((status.rate_ra, status.rate_dec), (0.0, 0.0), "zero read");
    assert_eq!(state.rate_offset.cancel_due, None);
    assert_eq!(state.rate_offset.owner, Some(RateOwner::None));
    assert!(!state.rate_offset.mark && !mark_path(bench).exists());
    assert!(matches!(state.session, Session::Identified { .. }));
    assert_closed_set(bench);
}

/// The cancellation due, as published after a reading of the `poll` (those of the opening do not
/// judge the owner), and the event that said it: its cause.
fn assert_due(bench: &mut Bench, client: &mut Client, cause: &str) {
    bench.run(MS(400));
    let state = bench.published(client).rate_offset;
    let due = state.cancel_due.clone().expect("due");
    assert_eq!(serde_json::to_value(due.cause).unwrap(), cause);
    assert!(due.attempts >= 1 && !due.last_failure.is_empty());
    assert_eq!(
        state.owner,
        Some(RateOwner::Cyclops),
        "the rule of the opening: {state:?}"
    );
    let said = bodies(client, event::RATE_OFFSET_CANCEL_DUE);
    assert_eq!(said.len(), 1, "said once: {said:?}");
    assert_eq!(said[0]["cause"], cause);
    assert_ne!(said[0]["before"]["dec_rate"], 0.0);
}

/// Criterion 1, with the mark (S88): the session lost during a holding, the reopening cancels by
/// the mark — and its cancellation fails without losing the session, at its first exchange
/// (`:SXRr` run, its reply invalid or lost) or at its second (`:SXRd` cut). The line healthy
/// again, the cancellation goes again, without a new opening, and zero is read.
#[test]
fn deg_s88_l_annulation_ratee_a_l_ouverture_est_retentee() {
    for fault in [
        CancelFault::RaInvalid,
        CancelFault::RaLost,
        CancelFault::DecCut,
    ] {
        let board = altaz_board();
        let mut bench = Bench::new(&board);
        bench.run_until_identified(S(5));
        let mut client = pointing(&mut bench);
        pose(&mut bench, &mut client, 0.002, 1.0);
        board.cut_line(Port::Shc, Direction::ToBoard, true);
        bench.run(S(2));
        assert!(matches!(bench.state().session, Session::Mute { .. }));
        let failing = fail_cancel(&board, fault);
        board.cut_line(Port::Shc, Direction::ToBoard, false);
        bench.run_until_identified(S(5));
        until_cancel_due(&mut bench);
        assert_due(&mut bench, &mut client, "mark");
        let status = bench.state().mount.unwrap().status;
        assert_eq!(status.rate_ra, 0.0, "{fault:?}: ρ at 0");
        assert_eq!(
            status.rate_dec,
            Rate::canonical(1.0).unwrap().value(),
            "{fault:?}: δ intact"
        );
        assert!(mark_path(&bench).exists(), "{fault:?}");
        failing.store(false, Ordering::SeqCst);
        let frames = bench.mark();
        assert_retried_to_zero(&mut bench, &mut client, frames);
        untamper(&board);
    }
}

/// Criterion 1, with the signature (S86): the Pi restarted, `/run` lost; the first opening of the
/// new run cancels by the signature, and its cancellation fails without losing the session. The
/// line healthy again, the cancellation goes again, and zero is read.
#[test]
fn deg_s86_l_annulation_ratee_par_la_signature_est_retentee() {
    for fault in [
        CancelFault::RaInvalid,
        CancelFault::RaLost,
        CancelFault::DecCut,
    ] {
        let board = altaz_board();
        let mut first = Bench::new(&board);
        first.run_until_identified(S(5));
        let mut client = pointing(&mut first);
        pose(&mut first, &mut client, 0.002, 0.0);
        drop(first); // the Pi stops: /run goes with it
        board.advance(S(5)).unwrap();
        let failing = fail_cancel(&board, fault);
        let mut bench = Bench::new(&board);
        let mut client = bench.subscriber();
        bench.run_until_identified(S(5));
        until_cancel_due(&mut bench);
        assert_due(&mut bench, &mut client, "signature");
        assert!(
            mark_path(&bench).exists(),
            "{fault:?}: the obligation written in the mark"
        );
        failing.store(false, Ordering::SeqCst);
        let frames = bench.mark();
        assert_retried_to_zero(&mut bench, &mut client, frames);
        untamper(&board);
    }
}

/// The second run of the liaison in `dir` after a first one posed (0.002, 1.0) and was killed
/// (S85): its opening cancels by the mark, under `fault`. Returns it, a client subscribed since its
/// start, and the fault's switch, still on.
fn relaunched_with_a_failing_cancel(
    board: &Board,
    dir: &std::path::Path,
    fault: CancelFault,
) -> (Bench, Client, Arc<AtomicBool>) {
    let mut first = bench_in(board, dir);
    first.run_until_identified(S(5));
    let mut client = pointing(&mut first);
    pose(&mut first, &mut client, 0.002, 1.0);
    drop(first); // killed; the supervisor starts it again
    board.advance(S(2)).unwrap();
    let failing = fail_cancel(board, fault);
    let mut second = bench_in(board, dir);
    let client = second.subscriber();
    second.run_until_identified(S(5));
    until_cancel_due(&mut second);
    (second, client, failing)
}

/// Criterion 2: while the cancellation is due, the readings of the `poll` show an offset the
/// liaison's frames of this run cannot have left — ρ at 0 and δ intact, or the opening's value, a
/// relaunched liaison not knowing its last pose. The judgement of the owner does not end the
/// obligation, nor remove the mark: any non-zero offset is Cyclops's meanwhile; the cancellation
/// goes again at its cadence, and zero is read when the line lets it.
#[test]
fn deg_s85_le_jugement_du_proprietaire_ne_defait_pas_l_obligation() {
    for fault in [CancelFault::RaInvalid, CancelFault::RaCut] {
        let board = altaz_board();
        let dir = temp_dir("s85-due");
        let (mut bench, mut client, failing) =
            relaunched_with_a_failing_cancel(&board, &dir, fault);
        let frames = bench.write_mark();
        bench.run(MS(2500)); // readings meanwhile, and attempts
        let status = bench.state().mount.unwrap().status;
        let expected_ra = match fault {
            CancelFault::RaCut => ra_back(0.002),
            _ => 0.0,
        };
        assert_eq!(status.rate_ra, expected_ra, "{fault:?}");
        assert_eq!(status.rate_dec, Rate::canonical(1.0).unwrap().value());
        let state = bench.published(&mut client).rate_offset;
        assert_eq!(state.owner, Some(RateOwner::Cyclops), "{fault:?}");
        assert!(
            state.mark && mark_path(&bench).exists(),
            "{fault:?}: the mark stays"
        );
        assert!(state.cancel_due.unwrap().attempts >= 3, "{fault:?}");
        assert!(
            cancel_writes(&bench, frames).len() >= 2,
            "{fault:?}: again, at its cadence"
        );
        assert!(bodies(&mut client, event::RATE_OFFSET_CHANGED).is_empty());
        failing.store(false, Ordering::SeqCst);
        let frames = bench.mark();
        assert_retried_to_zero(&mut bench, &mut client, frames);
        untamper(&board);
        drop(bench);
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// Criterion 3, situation A, the mark: a relaunched liaison's cancellation by the mark is due and
/// the `poll` has judged the owner; then the session falls, and the line reopens. The reopening
/// cancels again, and zero is read.
#[test]
fn deg_s88_l_obligation_survit_a_la_perte_de_session_avec_la_marque() {
    let board = altaz_board();
    let dir = temp_dir("s88-due");
    let (mut bench, mut client, failing) =
        relaunched_with_a_failing_cancel(&board, &dir, CancelFault::RaInvalid);
    bench.run(MS(600)); // the poll judges
    assert_eq!(
        bench.published(&mut client).rate_offset.owner,
        Some(RateOwner::Cyclops)
    );
    board.cut_line(Port::Shc, Direction::ToBoard, true);
    bench.run(S(2));
    assert!(matches!(bench.state().session, Session::Mute { .. }));
    assert!(mark_path(&bench).exists(), "the mark carries it");
    failing.store(false, Ordering::SeqCst);
    let frames = bench.mark();
    board.cut_line(Port::Shc, Direction::ToBoard, false);
    bench.run_until_identified(S(5));
    bench.run(MS(100));
    let sxr = sxr_since(&bench, frames);
    assert_eq!(sxr, CANCEL_FRAMES, "at the reopening");
    let cancelled = bodies(&mut client, event::RATE_OFFSET_CANCELLED);
    let last = cancelled.last().unwrap();
    assert_eq!(
        (&last["cause"], &last["match"]),
        (&json!("mark"), &json!(true))
    );
    let state = bench.published(&mut client);
    let status = state.mount.unwrap().status;
    assert_eq!((status.rate_ra, status.rate_dec), (0.0, 0.0));
    assert_eq!(state.rate_offset.cancel_due, None);
    assert!(!mark_path(&bench).exists());
    untamper(&board);
    drop(bench);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Criterion 3, situation B, the signature: the obligation begins at the first opening of a run,
/// without the mark (`/run` lost, S86); it writes the mark. Then the session falls, and the line
/// reopens — an opening that is no longer the first of the run, where the signature does not
/// play. The reopening cancels again, and zero is read.
#[test]
fn deg_s86_l_obligation_survit_a_la_perte_de_session_par_la_signature() {
    let board = altaz_board();
    let mut first = Bench::new(&board);
    first.run_until_identified(S(5));
    let mut client = pointing(&mut first);
    pose(&mut first, &mut client, 0.002, 0.0);
    drop(first); // the Pi stops: /run goes with it
    board.advance(S(5)).unwrap();
    let failing = fail_cancel(&board, CancelFault::RaInvalid);
    let mut bench = Bench::new(&board);
    let mut client = bench.subscriber();
    bench.run_until_identified(S(5));
    until_cancel_due(&mut bench);
    bench.run(MS(600)); // the poll judges
    let state = bench.published(&mut client).rate_offset;
    assert!(
        state.mark && mark_path(&bench).exists(),
        "written: {state:?}"
    );
    board.cut_line(Port::Shc, Direction::ToBoard, true);
    bench.run(S(2));
    assert!(matches!(bench.state().session, Session::Mute { .. }));
    failing.store(false, Ordering::SeqCst);
    let frames = bench.mark();
    board.cut_line(Port::Shc, Direction::ToBoard, false);
    bench.run_until_identified(S(5));
    bench.run(MS(100));
    assert_eq!(sxr_since(&bench, frames), CANCEL_FRAMES, "at the reopening");
    let cancelled = bodies(&mut client, event::RATE_OFFSET_CANCELLED);
    let last = cancelled.last().unwrap();
    assert_eq!(last["cause"], "signature", "under the cause that opened it");
    assert_eq!(last["match"], true);
    let state = bench.published(&mut client);
    let status = state.mount.unwrap().status;
    assert_eq!((status.rate_ra, status.rate_dec), (0.0, 0.0));
    assert!(!state.rate_offset.mark && !mark_path(&bench).exists());
    untamper(&board);
}

/// Criterion 3, situation C, the restart (S85): a relaunched liaison's cancellation by the mark is
/// due and the `poll` has judged the owner; then that liaison is killed, and started again. The
/// mark carries the obligation: the new run finds it at its start and cancels by it, and zero is
/// read. (Cyclops's δ carries the signature: without the mark, the first opening would still
/// cancel it — by the signature, as after a restart of the Pi.)
#[test]
fn deg_s85_l_obligation_survit_a_la_relance_de_la_liaison() {
    let board = altaz_board();
    let dir = temp_dir("s85-due-restart");
    let (mut second, mut client, failing) =
        relaunched_with_a_failing_cancel(&board, &dir, CancelFault::RaInvalid);
    second.run(MS(600)); // the poll judges
    assert_eq!(
        second.published(&mut client).rate_offset.owner,
        Some(RateOwner::Cyclops)
    );
    drop(second); // killed again
    failing.store(false, Ordering::SeqCst);
    board.advance(S(2)).unwrap();
    let mut third = bench_in(&board, &dir);
    let mut client = third.client();
    client.hello();
    client.subscribe(true, true, Some(0));
    let frames = third.mark();
    third.run_until_identified(S(5));
    third.run(MS(100));
    assert!(
        client.states()[0].1.rate_offset.mark,
        "the mark found at the start"
    );
    assert_eq!(sxr_since(&third, frames), CANCEL_FRAMES);
    let cancelled = bodies(&mut client, event::RATE_OFFSET_CANCELLED);
    assert_eq!(cancelled.len(), 1);
    assert_eq!(cancelled[0]["cause"], "mark");
    assert_eq!(cancelled[0]["match"], true);
    let status = third.state().mount.unwrap().status;
    assert_eq!((status.rate_ra, status.rate_dec), (0.0, 0.0));
    assert!(!mark_path(&third).exists());
    untamper(&board);
    drop(third);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Criterion 4: a pose of Cyclops arrives while the cancellation is due — the loop sends none
/// before the cancellation read back (S88, « N'émet pas »); this is the liaison's conduct if one
/// comes all the same. Its new lease replaces the obligation: the liaison does not cancel the pose
/// it has just made.
#[test]
fn deg_s88_une_pose_met_fin_a_l_obligation() {
    let board = altaz_board();
    let mut bench = Bench::new(&board);
    bench.run_until_identified(S(5));
    let mut client = pointing(&mut bench);
    pose(&mut bench, &mut client, 0.002, 1.0);
    board.cut_line(Port::Shc, Direction::ToBoard, true);
    bench.run(S(2));
    let _failing = fail_cancel(&board, CancelFault::RaInvalid);
    board.cut_line(Port::Shc, Direction::ToBoard, false);
    bench.run_until_identified(S(5));
    until_cancel_due(&mut bench);
    let frames = bench.mark();
    let posed = pose(&mut bench, &mut client, 0.001, 0.5);
    assert_eq!(posed.matches, Some(true));
    assert!(posed.lease_ns.is_some(), "a new lease");
    let state = bench.published(&mut client).rate_offset;
    assert_eq!(state.cancel_due, None, "replaced");
    assert!(state.mark, "the pose's mark");
    bench.run(S(3)); // within the lease
    let [r, d] = pose_frames(0.001, 0.5);
    assert_eq!(
        sxr_since(&bench, frames),
        [r.as_str(), d.as_str()],
        "nothing cancelled"
    );
    let status = bench.state().mount.unwrap().status;
    assert_eq!(status.rate_ra, ra_back(0.001));
    assert_eq!(bench.published(&mut client).rate_offset.cancel_due, None);
    untamper(&board);
}

/// Criterion 5: the cancellation's frames alone fail, for several `‹période de reprise›`; the
/// readings of the `poll` succeed. The session stands, the cancellation stays due and is said, its
/// attempts at least `‹période de reprise›` apart and without a ceiling; when the line lets them
/// pass, zero is read.
#[test]
fn deg_s88_les_retentatives_ont_une_cadence_pas_de_plafond() {
    let board = altaz_board();
    let mut bench = Bench::new(&board);
    bench.run_until_identified(S(5));
    let mut client = pointing(&mut bench);
    pose(&mut bench, &mut client, 0.002, 1.0);
    board.cut_line(Port::Shc, Direction::ToBoard, true);
    bench.run(S(2));
    let failing = fail_cancel(&board, CancelFault::RaInvalid);
    let writes = bench.write_mark();
    board.cut_line(Port::Shc, Direction::ToBoard, false);
    bench.run_until_identified(S(5));
    let losses = bench.state().exchanges.session_losses;
    let readings = bench.state().mount.unwrap().reading;
    bench.run(S(6));
    let at = cancel_writes(&bench, writes);
    let retry = Config::default().retry;
    assert!(at.len() >= 5, "{} attempts in 6 s", at.len());
    for pair in at.windows(2) {
        assert!(pair[1] - pair[0] >= retry, "{:?} apart", pair[1] - pair[0]);
        assert!(
            pair[1] - pair[0] < retry + MS(500),
            "{:?} apart",
            pair[1] - pair[0]
        );
    }
    let state = bench.published(&mut client);
    assert_eq!(state.exchanges.session_losses, losses, "the session stands");
    assert!(matches!(state.session, Session::Identified { .. }));
    assert!(
        state.mount.unwrap().reading > readings + 10,
        "the poll reads"
    );
    let due = state.rate_offset.cancel_due.expect("still due");
    assert_eq!(due.attempts, at.len() as u64);
    assert!(due.last_failure.contains(":SXRr"), "{}", due.last_failure);
    assert!(due.next_attempt_ns > due.last_attempt_ns);
    assert_eq!(bodies(&mut client, event::RATE_OFFSET_CANCEL_DUE).len(), 1);
    failing.store(false, Ordering::SeqCst);
    let frames = bench.mark();
    assert_retried_to_zero(&mut bench, &mut client, frames);
    untamper(&board);
}

/// Criterion 7: the removal of the file of the time's origin that fails is said, as a failed
/// write: in `time.system_clock.last_error`. The first opening without an origin removes the file;
/// here a directory in its place, which `unlink` cannot take.
#[test]
fn le_retrait_rate_de_l_origine_du_temps_est_dit() {
    let board = altaz_board();
    let dir = temp_dir("time-origin-dir");
    let file = dir.join("run").join("liaison-time-origin.json");
    std::fs::create_dir_all(file.join("inside")).unwrap();
    let mut bench = bench_in(&board, &dir);
    let mut client = bench.subscriber();
    bench.run_until_identified(S(5));
    let time = bench.published(&mut client).time;
    assert_eq!(time.origin, TimeOrigin::NotEstablished);
    let error = time.system_clock.last_error.expect("said");
    assert!(error.starts_with(&file.display().to_string()), "{error}");
    drop(bench);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Criterion 7: the first opening without an origin removes the file whether it is there or not —
/// an absent file is not an error, nothing said.
#[test]
fn sans_fichier_de_l_origine_du_temps_aucune_erreur() {
    let board = altaz_board();
    let mut bench = Bench::new(&board);
    let mut client = bench.subscriber();
    bench.run_until_identified(S(5));
    let time = bench.published(&mut client).time;
    assert_eq!(time.origin, TimeOrigin::NotEstablished);
    assert!(!bench.paths.time_origin.as_ref().unwrap().exists());
    assert_eq!(time.system_clock.last_error, None);
}

// --- The guards put to their case, the fields read from the socket (#252) ----------------------
//
// Each test below holds a line of the liaison that no test looked at (`4_Firmware/mutants/
// CARTE.md`, `### liaison`): a guard put to the case it defends, a published field read back as a
// client of the socket reads it.

/// The events of `kind` a subscriber received, their bodies.
fn said(client: &mut Client, kind: &str) -> Vec<serde_json::Value> {
    bodies(client, kind)
}

/// S02: a mute board in session. Each failed exchange says why — « no reply » — the loss of the
/// session says the last, and `exchanges.failed` counts them, as the subscriber reads them.
#[test]
fn deg_s02_les_echanges_echoues_disent_pas_de_reponse() {
    let board = altaz_board();
    let mut bench = Bench::new(&board);
    bench.run_until_identified(S(5));
    let mut client = bench.subscriber();
    let before = bench.published(&mut client).exchanges.failed;
    board.cut_line(Port::Shc, Direction::FromBoard, true);
    bench.run_until(S(2), "the session lost", |s| {
        matches!(s.session, Session::Mute { .. })
    });
    let failed = said(&mut client, event::EXCHANGE_FAILED);
    assert_eq!(failed.len(), 3, "{failed:?}");
    for f in &failed {
        assert_eq!(f["failure"], "timeout");
        assert_eq!(f["detail"], "no reply");
        assert_eq!(f["bytes"], "");
    }
    let lost = said(&mut client, event::SESSION_LOST);
    assert_eq!(
        lost[0]["last"],
        "3 failed exchanges in a row, the last no reply"
    );
    assert_eq!(bench.published(&mut client).exchanges.failed, before + 3);
    board.cut_line(Port::Shc, Direction::FromBoard, false);
}

/// S04, a reply cut before its `#`: the delay expires on bytes, and the failure says « an
/// incomplete reply » with them — the journal keeps what the board sent.
#[test]
fn deg_s04_une_reponse_incomplete_est_dite_avec_ses_octets() {
    let board = altaz_board();
    let mut bench = Bench::new(&board);
    bench.run_until_identified(S(5));
    let mut client = bench.subscriber();
    rewrite_reply(&board, b":GXAS#", |mut reply| {
        reply.pop();
        reply
    });
    bench.run(S(1));
    let failed = said(&mut client, event::EXCHANGE_FAILED);
    assert!(!failed.is_empty());
    let bytes = failed[0]["bytes"].as_str().unwrap();
    assert_eq!(bytes.len(), 136, "the packet without its #");
    assert_eq!(failed[0]["failure"], "timeout");
    assert_eq!(
        failed[0]["detail"].as_str().unwrap(),
        format!("an incomplete reply {bytes}")
    );
    untamper(&board);
}

/// S07: the failure of a `:GXAS#` whose checksum is wrong says so (CT § 5.2), on the socket.
#[test]
fn deg_s07_la_somme_fausse_est_dite() {
    let board = altaz_board();
    let mut bench = Bench::new(&board);
    bench.run_until_identified(S(5));
    let mut client = bench.subscriber();
    rewrite_reply(&board, b":GXAS#", |mut reply| {
        reply[10] = if reply[10] == b'A' { b'B' } else { b'A' };
        reply
    });
    bench.run(MS(500));
    let failed = said(&mut client, event::EXCHANGE_FAILED);
    assert!(!failed.is_empty());
    assert_eq!(failed[0]["failure"], "invalid");
    assert_eq!(failed[0]["detail"], ":GXAS# checksum wrong");
    untamper(&board);
}

/// S34, the bound of the freeze: a loop that did not turn for exactly ‹gel› was not frozen; one
/// that did not turn for longer was, and says by how much.
#[test]
fn deg_s34_le_gel_commence_au_dela_du_seuil() {
    let board = altaz_board();
    let mut bench = Bench::new(&board);
    bench.run_until_identified(S(5));
    bench.run(S(1));
    let mut client = bench.subscriber();
    let freeze = Config::default().freeze;
    bench.freeze(freeze);
    bench.run(S(1));
    assert!(
        said(&mut client, event::LOOP_FROZE).is_empty(),
        "exactly ‹gel›"
    );
    bench.freeze(freeze + MS(1));
    bench.run(S(1));
    let froze = said(&mut client, event::LOOP_FROZE);
    assert_eq!(froze.len(), 1);
    assert_eq!(
        froze[0]["gap_ns"].as_u64(),
        Some((freeze + MS(1)).as_nanos() as u64)
    );
}

/// S01, the pacing of the openings: a failed opening is followed by the next a ‹période de
/// reprise› after it began, not at once. With a period longer than an opening (whose wait for the
/// residue is ‹délai max›, 2 s), five seconds: four in twenty seconds.
#[test]
fn deg_s01_les_ouvertures_sont_espacees() {
    let board = altaz_board();
    board.power_off().unwrap();
    let mut bench = Bench::with(
        &board,
        Setup {
            config: Config {
                retry: S(5),
                ..Config::default()
            },
            ..Setup::default()
        },
    );
    bench.run(S(20));
    let openings = bench.frames().iter().filter(|f| *f == "#").count();
    assert!((4..=5).contains(&openings), "{openings} openings");
}

/// S03, the queue out of session: the mount falls mute while requests wait; those the loss
/// finds in the queue are refused with the session's reason, « not run », never run.
#[test]
fn deg_s03_les_requetes_en_attente_sont_refusees_a_la_perte() {
    let board = altaz_board();
    let mut bench = Bench::new(&board);
    bench.run_until_identified(S(5));
    let mut client = bench.client();
    client.hello();
    bench.run(MS(300));
    board.cut_line(Port::Shc, Direction::FromBoard, true);
    // Each of the first three fails its first exchange, the third the session with it.
    let ids: Vec<u64> = (0..4).map(|_| client.request(action::CHECK)).collect();
    bench.run(S(2));
    let last = client.response(ids[3]).expect("answered");
    match &last.outcome {
        cyclops_messages::Outcome::Refused { reason, detail } => {
            assert_eq!(*reason, Reason::MountMute);
            assert_eq!(detail, "mount.check not run: no session on the line");
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(last.waited_ns, None, "never run");
    assert_eq!(last.ran_ns, None);
    board.cut_line(Port::Shc, Direction::FromBoard, false);
}

/// S56, D4, the line itself failing while the loop waits — a device gone — loses the session at
/// once, without an exchange said failed, and the next opening opens the line again.
#[test]
fn deg_s56_la_ligne_perdue_pendant_l_attente() {
    let board = altaz_board();
    let mut bench = Bench::with(
        &board,
        Setup {
            config: Config {
                poll: S(10),
                ..Config::default()
            },
            ..Setup::default()
        },
    );
    bench.run_until_identified(S(5));
    let mut client = bench.subscriber();
    bench.run(MS(500));
    bench.fail_reads("device gone");
    bench.run(MS(100));
    let lost = said(&mut client, event::SESSION_LOST);
    assert_eq!(lost.len(), 1);
    assert_eq!(lost[0]["last"], "the line: device gone");
    assert!(said(&mut client, event::EXCHANGE_FAILED).is_empty());
    assert_eq!(bench.reopens(), 0);
    bench.run_until_identified(S(5));
    assert_eq!(bench.reopens(), 1, "opened again before the next opening");
}

/// S13 and B3, « toute attente est bornée »: on a line that never falls silent, the silence
/// before a frame gives up past `max_drain`, not before, and the frame goes within a ‹silence›
/// after it.
#[test]
fn deg_s13_une_ligne_qui_ne_se_tait_jamais() {
    let board = altaz_board();
    let mut bench = Bench::new(&board);
    bench.run_until_identified(S(5));
    let cfg = Config::default();
    // The noise starts where no reading is under way: its first byte, read while the loop waits,
    // calls a reconciliation, whose silence begins at it.
    // Searched for a turn at a time, at most forty — bounded, as every wait of a test.
    let quiet = (0..40).any(|_| {
        bench.run(MS(30));
        let last = bench
            .writes_since(0)
            .into_iter()
            .rev()
            .find(|(_, f)| f == ":GXAS#")
            .unwrap()
            .0;
        last + cfg.poll > bench.board.now() + MS(40) && bench.board.now() > last + MS(40)
    });
    assert!(quiet, "no stretch between two readings");
    let start = bench.board.now() + MS(5);
    let mark = bench.write_mark();
    bench.noise(start, S(2), MS(5), b'~');
    bench.run(S(1));
    let (at, frame) = bench.writes_since(mark).remove(0);
    assert_eq!(frame, ":GXAS#");
    assert!(
        at > start + cfg.max_drain,
        "{:?} after the noise",
        at - start
    );
    assert!(
        at <= start + cfg.max_drain + cfg.silence,
        "{:?} after the noise",
        at - start
    );
}

/// D3, the reply's form: a reply of exactly its form's length plus its `#` is read up to its
/// `#` and judged on its form — not cut one byte early, its `#` left on the line.
#[test]
fn une_reponse_a_la_longueur_de_sa_forme_est_lue_jusqu_a_son_diese() {
    let board = altaz_board();
    let mut bench = Bench::new(&board);
    bench.run_until_identified(S(5));
    let mut client = bench.subscriber();
    rewrite_reply(&board, b":GXrg#", |_| b"yy#".to_vec());
    let id = client.request(action::READ_SETTINGS);
    bench.run(S(1));
    assert_eq!(
        refused(&client.response(id).unwrap()),
        Reason::ExchangeFailed
    );
    let failed = said(&mut client, event::EXCHANGE_FAILED);
    assert_eq!(failed.len(), 1, "{failed:?}");
    assert_eq!(failed[0]["frame"], ":GXrg#");
    assert_eq!(failed[0]["detail"], "not the form of :GXrg#: \"yy#\"");
    assert!(
        said(&mut client, event::UNEXPECTED_BYTES).is_empty(),
        "its # read with it"
    );
    untamper(&board);
}

/// S10, CT § 2.6, F6: the reply to the residue comes in two pieces more than ‹silence› apart,
/// within ‹délai max›: the opening gathers it whole until ‹délai max›, and nothing of it is left
/// to be read as unexpected bytes.
#[test]
fn deg_s10_le_residu_en_deux_morceaux_est_entier() {
    let board = altaz_board();
    let mut bench = Bench::new(&board);
    bench.inject_after(b"#", &[(MS(100), b"1.6."), (MS(300), b"11#")]);
    let mut client = bench.subscriber();
    bench.run_until_identified(S(5));
    bench.run(S(1));
    let residue = said(&mut client, event::RESIDUE);
    assert_eq!(residue.len(), 1);
    assert_eq!(residue[0]["reply"], "1.6.11#");
    assert!(said(&mut client, event::UNEXPECTED_BYTES).is_empty());
}

/// D5 and the serialisation: a request that comes while the opening runs is not refused — it
/// waits for the opening's end, and is served in the session it opened.
#[test]
fn une_requete_pendant_l_ouverture_attend_sa_fin() {
    use std::io::Write;
    let board = altaz_board();
    let mut bench = Bench::new(&board);
    let mut client = bench.client();
    client.hello();
    let mut stream = client.stream();
    let line = cyclops_messages::Message::Request(cyclops_messages::Request {
        id: 9,
        action: action::IDENTIFY.into(),
        args: serde_json::Value::Null,
    })
    .to_line();
    // In the opening's wait for the residue, after its lone `#`.
    bench.on_quiet_read(MS(100), MS(1500), move || stream.write_all(&line).unwrap());
    bench.run_until_identified(S(5));
    bench.run(MS(300));
    let r = client.response(9).expect("answered");
    assert_eq!(accepted(&r)["version"], "1.6.12");
    assert!(
        r.waited_ns.unwrap() > 1_000_000_000,
        "waited for the opening: {:?}",
        r.waited_ns
    );
}

/// CT H6, S16: the encoders' re-sync mode read at the opening is published as `:GXEO#` gave it.
#[test]
fn deg_s16_le_mode_de_recalage_lu_a_l_ouverture_est_publie() {
    let board = altaz_board();
    usb(&board, b":SXEO,2#", b"1");
    let mut bench = Bench::new(&board);
    bench.run_until_identified(S(5));
    let mut client = bench.subscriber();
    let settings = bench.published(&mut client).settings.unwrap();
    assert_eq!(settings.encoder_sync_mode, 2);
    assert_eq!(
        bench.published(&mut client).hypotheses.h6,
        Check::Holds,
        "encoders off"
    );
}

/// CT § 4.2: the board's longitude is west positive; the site is published east positive — at the
/// opening, and read again (`mount.read_site`).
#[test]
fn deg_s18_la_longitude_du_site_est_publiee_est_positive() {
    let board = altaz_board();
    usb(&board, b":Sg+002*30:00#", b"1");
    let mut bench = Bench::new(&board);
    bench.run_until_identified(S(5));
    let mut client = bench.subscriber();
    let site = bench.published(&mut client).site.unwrap();
    assert_eq!(site.longitude, "+002*30:00");
    assert_eq!(site.longitude_east_deg, -2.5);
    let id = client.request(action::READ_SITE);
    bench.run(MS(300));
    assert_eq!(
        accepted(&client.response(id).unwrap())["longitude_east_deg"],
        -2.5
    );
    assert_eq!(
        bench
            .published(&mut client)
            .site
            .unwrap()
            .longitude_east_deg,
        -2.5
    );
}

/// After the opening, its own cadences: the first `:GXAS#` comes a ‹lecture de l'état› after the
/// opening's reading, and a broken hypothesis (S15) is read again a ‹période de reprise› after it —
/// neither at once.
#[test]
fn apres_l_ouverture_la_lecture_et_la_relecture_attendent_leur_periode() {
    let board = altaz_board();
    usb(&board, b":SXrg,y#", b"1");
    let mut bench = Bench::new(&board);
    bench.run_until_identified(S(5));
    bench.run(S(2));
    let cfg = Config::default();
    let writes = bench.writes_since(0);
    let opened = writes
        .iter()
        .position(|(_, f)| f == ":Ggf#")
        .expect("the opening's site");
    let at = writes[opened].0;
    // The reading of the commissioning closes the opening (MeS § 3.3, #363).
    let commissioning: Vec<&str> = writes[opened + 1..opened + 4]
        .iter()
        .map(|(_, f)| f.as_str())
        .collect();
    assert_eq!(commissioning, [":GVb#", ":GVB#", ":GXCS#"]);
    let (next, frame) = &writes[opened + 4];
    assert_eq!(frame, ":GXAS#");
    assert!(*next >= at + cfg.poll, "{:?}", *next - at);
    let (reread, _) = writes[opened..]
        .iter()
        .find(|(_, f)| f == ":GXrg#")
        .expect("H5 read again");
    assert!(*reread >= at + cfg.retry, "{:?}", *reread - at);
}

/// H1 (A5, « pas de correction hors de la version validée »), in session: `mount.identify` that
/// reads another version breaks H1, as the subscriber reads it.
#[test]
fn deg_s12_une_autre_version_lue_en_session_rompt_h1() {
    let board = altaz_board();
    let mut bench = Bench::new(&board);
    bench.run_until_identified(S(5));
    let mut client = bench.subscriber();
    rewrite_reply(&board, b":GVN#", |_| b"1.6.13#".to_vec());
    let id = client.request(action::IDENTIFY);
    bench.run(MS(300));
    assert_eq!(accepted(&client.response(id).unwrap())["version"], "1.6.13");
    assert_eq!(
        bench.published(&mut client).hypotheses.h1,
        Check::Broken {
            detail: "TeenAstro#, 1.6.13#".into()
        }
    );
    untamper(&board);
}

// --- The rate offset's guards put to their case (#252) -----------------------------------------

/// No reading of the state but those the operations make.
fn quiet_bench(board: &Board) -> Bench {
    Bench::with(
        board,
        Setup {
            config: Config {
                poll: S(30),
                ..Config::default()
            },
            ..Setup::default()
        },
    )
}

/// CT § 6.4, « Annuler », step 1, and S76: the owner of a cancellation is judged on a reading
/// younger than ‹fraîcheur›. Older, it is read again: another client's offset posed since the
/// last reading is seen, and left (`sent` false). Younger, it is trusted, nothing read before the
/// cancellation's frames.
#[test]
fn deg_s76_l_annulation_juge_sur_une_lecture_fraiche() {
    let board = altaz_board();
    let mut bench = quiet_bench(&board);
    bench.run_until_identified(S(5));
    let mut client = pointing(&mut bench);
    pose(&mut bench, &mut client, 0.002, 1.0);
    usb(&board, b":SXRr,0.0005#", b"1");
    bench.run(MS(500)); // no reading: the last is the pose's, older than ‹fraîcheur›
    let mark = bench.mark();
    let left = cancel(&mut bench, &mut client);
    assert!(!left.sent, "another client's: left");
    assert_eq!(left.owner, RateOwner::Other);
    assert!(sxr_since(&bench, mark).is_empty());
    assert_eq!(bench.frames_since(mark)[0], ":GXAS#", "read again first");

    pose(&mut bench, &mut client, 0.002, 1.0);
    let mark = bench.mark();
    let cancelled = cancel(&mut bench, &mut client);
    assert!(cancelled.sent);
    assert_eq!(
        bench.frames_since(mark)[..2],
        CANCEL_FRAMES,
        "the pose's readback fresh: nothing read before"
    );
}

/// S87 without the mark (`--no-rate-offset-mark`): the board restarted after a pose of Cyclops,
/// the reopening reads zero. Nothing is said, nothing cancelled, and the lease runs to its end —
/// the mark alone tells a zero at the opening for the end of Cyclops's offset.
#[test]
fn deg_s87_sans_marque_la_carte_redemarree_laisse_le_bail_a_son_terme() {
    let board = altaz_board();
    usb(&board, b":Te#", b"1");
    let mut bench = Bench::with(
        &board,
        Setup {
            config: Config {
                lease: S(60),
                ..Config::default()
            },
            rate_offset_mark: false,
            ..Setup::default()
        },
    );
    bench.run_until_identified(S(5));
    let mut client = pointing(&mut bench);
    pose(&mut bench, &mut client, 0.002, 1.0);
    board.restart(S(3)).unwrap();
    bench.run(S(12));
    assert_eq!(bodies(&mut client, event::BOARD_RESTARTED).len(), 1);
    assert!(bodies(&mut client, event::RATE_OFFSET_CHANGED).is_empty());
    let state = bench.published(&mut client).rate_offset;
    assert!(!state.mark);
    assert!(state.lease_ns.is_some(), "the lease runs on: {state:?}");
}

/// S85 and S88, the cancellation by the mark at the opening whose frames fail — the line falls
/// mute at its `:SXRr`: the state's `rate_offset.readback` is the opening's reading, the last.
#[test]
fn deg_s85_l_annulation_a_l_ouverture_qui_echoue_publie_la_lecture_de_l_ouverture() {
    use cyclops_fake_mount::Action;
    let board = altaz_board();
    let dir = temp_dir("s85-mute");
    let mut first = bench_in(&board, &dir);
    first.run_until_identified(S(5));
    let mut client = pointing(&mut first);
    pose(&mut first, &mut client, 0.002, 1.0);
    drop(first);
    board.advance(S(2)).unwrap();
    board
        .on_passage(
            Port::Shc,
            b":SXRr,",
            1,
            Action::CutLine(Port::Shc, Direction::FromBoard),
        )
        .unwrap();
    let mut second = bench_in(&board, &dir);
    let mut client = second.subscriber();
    second.run(S(4));
    let state = second.published(&mut client);
    let readback = state.rate_offset.readback.expect("the opening's reading");
    assert_eq!(readback.reading, 1, "the opening's, the first of this run");
    assert_eq!(readback.ra_rate, ra_back(0.002));
    assert!(bodies(&mut client, event::RATE_OFFSET_CANCELLED).is_empty());
    board.cut_line(Port::Shc, Direction::FromBoard, false);
    drop(second);
    let _ = std::fs::remove_dir_all(&dir);
}

/// S87 and CT § 6.4: the board restarted holds no rate offset any more — what the liaison's frames
/// left is forgotten: another client posing, after the restart, the very values of Cyclops's last
/// pose is read `other`.
#[test]
fn deg_s87_apres_le_redemarrage_les_valeurs_de_cyclops_posees_par_un_autre_sont_d_un_autre() {
    let board = altaz_board();
    usb(&board, b":Te#", b"1");
    let mut bench = Bench::new(&board);
    bench.run_until_identified(S(5));
    let mut client = pointing(&mut bench);
    pose(&mut bench, &mut client, 0.002, 1.0);
    board.restart(S(3)).unwrap();
    bench.run(S(12));
    assert_eq!(bodies(&mut client, event::BOARD_RESTARTED).len(), 1);
    for frame in pose_frames(0.002, 1.0) {
        usb(&board, frame.as_bytes(), b"1");
    }
    bench.run(MS(600));
    let state = bench.published(&mut client);
    assert_eq!(state.rate_offset.readback.unwrap().ra_rate, ra_back(0.002));
    assert_eq!(state.rate_offset.owner, Some(RateOwner::Other));
}

/// CT § 6.4, Q5, the mark already gone — removed from under the liaison: the offset read zero,
/// nothing to remove, no error said.
#[test]
fn la_marque_deja_effacee_n_est_pas_une_erreur() {
    let board = altaz_board();
    let mut bench = Bench::new(&board);
    bench.run_until_identified(S(5));
    let mut client = pointing(&mut bench);
    pose(&mut bench, &mut client, 0.002, 1.0);
    std::fs::remove_file(mark_path(&bench)).unwrap();
    cancel(&mut bench, &mut client);
    let state = bench.published(&mut client).rate_offset;
    assert!(!state.mark);
    assert_eq!(state.mark_error, None);
}

/// CT § 6.4, Q5, the mark that cannot be removed — a directory in its place, which no
/// permission lets `unlink` take: said in `rate_offset.mark_error`.
#[test]
fn la_marque_qu_on_ne_peut_effacer_est_dite() {
    let board = altaz_board();
    let mut bench = Bench::new(&board);
    bench.run_until_identified(S(5));
    let mut client = pointing(&mut bench);
    pose(&mut bench, &mut client, 0.002, 1.0);
    let path = mark_path(&bench);
    std::fs::remove_file(&path).unwrap();
    std::fs::create_dir_all(path.join("inside")).unwrap();
    cancel(&mut bench, &mut client);
    let error = bench
        .published(&mut client)
        .rate_offset
        .mark_error
        .expect("said");
    assert!(error.starts_with(&path.display().to_string()), "{error}");
    let _ = std::fs::remove_dir_all(&path);
}

// --- The fields of `:GXAS#` the test packet leaves at zero (#252) ------------------------------

/// CT § 5.3 and degradation F4: `park`, `guide_rate` and `stored_rates` decoded from a packet that
/// sets them, as published; a board parked away from home, at rest, is in the reboot state of F4,
/// one neither at home nor parked is not.
#[test]
fn les_champs_du_paquet_parque_sont_publies() {
    let board = altaz_board();
    let mut bench = Bench::new(&board);
    bench.run_until_identified(S(5));
    let mut client = bench.subscriber();
    rewrite_gxas(&board, |raw| {
        raw[0] = raw[0] & !0b0111_0000 | 0b10 << 4; // parked, not at home
        raw[1] = raw[1] & !0b111 | 5; // guide rate 5
        raw[84..88].copy_from_slice(&123_456i32.to_le_bytes());
        raw[88..92].copy_from_slice(&(-7i32).to_le_bytes());
    });
    bench.run(MS(600));
    let state = bench.published(&mut client);
    let status = state.mount.unwrap().status;
    assert_eq!((status.park, status.at_home), (2, false));
    assert_eq!(status.guide_rate, 5);
    assert_eq!(status.stored_rates, [123_456, -7]);
    assert!(state.reboot_state, "parked, at rest: F4");
    rewrite_gxas(&board, |raw| raw[0] &= !0b0111_0000);
    bench.run(MS(600));
    let state = bench.published(&mut client);
    let status = state.mount.unwrap().status;
    assert_eq!((status.park, status.at_home), (0, false));
    assert!(!state.reboot_state, "neither at home nor parked");
    untamper(&board);
}
