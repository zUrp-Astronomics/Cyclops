// The reading of the commissioning (`7_Docs/contrat-mise-en-service.md`, « MeS », § 3), against
// the fake mount: the tests of MeS § 7, « La lecture ». The fake mount is a 240 compiled for the
// TMC5160, without the patch 0006, its microsteps at 1/16 when blank; the other boards it does not
// play are made by rewriting a reply on the line, as the tests of H1 rewrite `:GVN#`. What another
// tool writes is written on its USB port, or relayed as the hand controller would.

mod common;

use std::time::Duration;

use common::*;
use cyclops_fake_mount::{Board, Direction, Port};
use cyclops_liaison::Config;
use cyclops_messages::liaison::{
    Commissioning, Done, PointStatus, ReadCause, Session, action, event, warning, why,
};
use cyclops_messages::{Reason, Version};
use serde_json::Value;

const S: fn(u64) -> Duration = Duration::from_secs;
const MS: fn(u64) -> Duration = Duration::from_millis;

/// The three readings of the commissioning, in their order (MeS § 3.3, « à l'ouverture »): `:GXCS#`
/// carries the microsteps, and the configuration the liaison publishes with them.
const ALL: [&str; 3] = [":GVb#", ":GVB#", ":GXCS#"];

/// A German mount (`:S!1#`, which restarts the board): equatorial, compensated in RA alone, an
/// equatorial's default (MeS § 2.3).
fn german_board() -> Board {
    let board = altaz_board();
    usb(&board, b":S!1#", b"1");
    board.advance(S(6)).unwrap();
    board
}

/// The microsteps of both axes at 1/256, written on the USB port as TeenAstro's tools do.
fn microsteps_at_256(board: &Board) {
    usb(board, b":SXMMR,8#", b"1");
    usb(board, b":SXMMD,8#", b"1");
}

/// The liaison on `board`, its session open, and a subscriber.
fn opened(board: &Board) -> (Bench, Client) {
    let mut bench = Bench::new(board);
    let client = bench.subscriber();
    bench.run_until_identified(S(5));
    (bench, client)
}

/// The commissioning as a client of the socket reads it now.
fn read(bench: &mut Bench, client: &mut Client) -> Commissioning {
    bench.published(client).commissioning
}

/// The events `commissioning_read` of `point`.
fn changes(client: &mut Client, point: &str) -> Vec<Value> {
    bodies(client, event::COMMISSIONING_READ)
        .into_iter()
        .filter(|b| b["point"] == point)
        .collect()
}

fn status(name: &str) -> Value {
    Value::String(name.into())
}

// --- each point read, done or not (MeS § 7, « La lecture ») -------------------------------------

/// The hardware floor of the fake mount: `:GVb#` `3#`, the TMC5160, on a 240 (CT § 3.1, fact 6):
/// done, nothing impossible, no warning.
#[test]
fn mes_plancher_tmc5160_lu_fait() {
    let board = altaz_board();
    let (mut bench, mut client) = opened(&board);
    let c = read(&mut bench, &mut client);
    let hw = c.points.hardware;
    assert_eq!(hw.status, PointStatus::Done);
    let r = hw.read.expect("read");
    assert_eq!(
        (r.driver, r.driver_name.as_str(), r.board),
        (3, "tmc5160", 240)
    );
    assert!(hw.read_at_ns.is_some());
    assert_eq!((hw.why, hw.warning), (None, None));
    assert!(!c.impossible);
    bench.assert_only_readings();
}

/// `:GVb#` rewritten to `0#` on the line, STEP/DIR (MeS § 2.1): the floor falls — `impossible`,
/// not « to do » — and `done` is false, whatever the other points.
#[test]
fn mes_plancher_step_dir_lu_impossible() {
    let board = altaz_board();
    microsteps_at_256(&board);
    rewrite_reply(&board, b":GVb#", |_| b"0#".to_vec());
    let (mut bench, mut client) = opened(&board);
    let c = read(&mut bench, &mut client);
    let hw = &c.points.hardware;
    assert_eq!(hw.status, PointStatus::Impossible);
    assert_eq!(hw.why.as_deref(), Some(why::NOT_TMC_SPI));
    assert_eq!(hw.read.as_ref().unwrap().driver_name, "step_dir");
    assert!(c.impossible);
    assert_eq!(c.points.microsteps.status, PointStatus::Done);
    assert_eq!(c.done, Done::No);
    untamper(&board);
    bench.assert_only_readings();
}

/// B-22 (MeS § 2.1; CT constat 31): a 240 compiled for a « TMC2160 » answers `4#`, as a TMC2660.
/// Done, and said: `tmc2160_reads_as_2660`.
#[test]
fn mes_plancher_2160_de_la_240_signale() {
    let board = altaz_board();
    rewrite_reply(&board, b":GVb#", |_| b"4#".to_vec());
    let (mut bench, mut client) = opened(&board);
    let hw = read(&mut bench, &mut client).points.hardware;
    assert_eq!(hw.status, PointStatus::Done);
    assert_eq!(hw.read.unwrap().driver_name, "tmc2660");
    assert_eq!(hw.warning.as_deref(), Some(warning::TMC2160_READS_AS_2660));
    untamper(&board);
}

/// The blank board: 4 on both axes, 1/16 (`EEPROM.cpp:598-603`): not done, both values published;
/// `done` false.
#[test]
fn mes_micropas_a_1_16_lus_pas_faits() {
    let board = altaz_board();
    let (mut bench, mut client) = opened(&board);
    let c = read(&mut bench, &mut client);
    let m = c.points.microsteps;
    assert_eq!(m.status, PointStatus::NotDone);
    let r = m.read.unwrap();
    assert_eq!((r.axis1, r.axis2), (4, 4));
    assert_eq!(c.done, Done::No);
}

/// Both axes at 1/256 on an alt-az mount: the microsteps done, the tracking compensation and the
/// GNSS time not applicable — `done` true (MeS § 3.2).
#[test]
fn mes_micropas_a_1_256_lus_faits() {
    let board = altaz_board();
    microsteps_at_256(&board);
    let (mut bench, mut client) = opened(&board);
    let c = read(&mut bench, &mut client);
    assert_eq!(c.points.microsteps.status, PointStatus::Done);
    let r = c.points.microsteps.read.unwrap();
    assert_eq!((r.axis1, r.axis2), (8, 8));
    assert_eq!(c.done, Done::Yes);
    assert!(!c.impossible);
}

/// Axis 1 at 1/256, axis 2 left at 1/16: not done.
#[test]
fn mes_un_seul_axe_a_1_256_lu_pas_fait() {
    let board = altaz_board();
    usb(&board, b":SXMMR,8#", b"1");
    let (mut bench, mut client) = opened(&board);
    let c = read(&mut bench, &mut client);
    let r = c.points.microsteps.read.unwrap();
    assert_eq!((r.axis1, r.axis2), (8, 4));
    assert_eq!(c.points.microsteps.status, PointStatus::NotDone);
    assert_eq!(c.done, Done::No);
}

/// A German mount, compensated in RA alone (TC_RA, byte 2 bits 4-5 at 1): not done, from the
/// `:GXAS#` that gave it.
#[test]
fn mes_suivi_compense_ad_seule_lu_pas_fait() {
    let board = german_board();
    microsteps_at_256(&board);
    let (mut bench, mut client) = opened(&board);
    let state = bench.published(&mut client);
    let t = &state.commissioning.points.tracking_compensation;
    assert_eq!(t.status, PointStatus::NotDone);
    let r = t.read.as_ref().unwrap();
    assert_eq!((r.value, r.mount_type), (1, 1));
    assert!(r.reading >= 1 && r.reading <= state.mount.unwrap().reading);
    assert_eq!(state.commissioning.done, Done::No);
}

/// A German mount after `:T2#`: both axes, done; with the microsteps at 1/256, `done` true.
#[test]
fn mes_suivi_compense_deux_axes_lu_fait() {
    let board = german_board();
    microsteps_at_256(&board);
    usb(&board, b":T2#", b"1");
    let (mut bench, mut client) = opened(&board);
    let c = read(&mut bench, &mut client);
    assert_eq!(c.points.tracking_compensation.status, PointStatus::Done);
    assert_eq!(c.points.tracking_compensation.read.unwrap().value, 2);
    assert_eq!(c.done, Done::Yes);
}

/// In alt-az (type 3), the board forces both axes and refuses `:T1#`, `:T2#`: the point does not
/// apply (MeS § 2.3).
#[test]
fn mes_suivi_compense_ne_s_applique_pas_en_alt_az() {
    let board = altaz_board();
    let (mut bench, mut client) = opened(&board);
    let t = read(&mut bench, &mut client).points.tracking_compensation;
    assert_eq!(t.status, PointStatus::NotApplicable);
    assert_eq!(t.why.as_deref(), Some(why::ALT_AZ));
    assert_eq!(t.read.unwrap().mount_type, 3);
}

/// The GNSS time without the patch 0006 in the contract (MeS § 2.4; § 9, É3): not applicable —
/// `pps_patch_not_in_contract` on the fake mount's 240, `board` on a 250 — and neither `:GXTP#`
/// nor `:SXTP` passes on the line: at the opening, at the periodic re-reading, on demand.
#[test]
fn mes_heure_gnss_ne_s_applique_pas_sans_0006_au_contrat() {
    let board = altaz_board();
    let (mut bench, mut client) = opened(&board);
    let id = client.request(action::READ_COMMISSIONING);
    bench.run(S(12));
    assert!(client.response(id).is_some());
    let g = read(&mut bench, &mut client).points.gnss_time;
    assert_eq!(g.status, PointStatus::NotApplicable);
    assert_eq!(g.why.as_deref(), Some(why::PPS_PATCH_NOT_IN_CONTRACT));
    assert_eq!(g.read.unwrap().board, 240);
    assert!(
        !bench
            .frames()
            .iter()
            .any(|f| f.starts_with(":GXTP") || f.starts_with(":SXTP")),
        "{:?}",
        bench.frames()
    );
    bench.assert_only_readings();

    let board = altaz_board();
    rewrite_reply(&board, b":GVB#", |_| b"250#".to_vec());
    let (mut bench, mut client) = opened(&board);
    let g = read(&mut bench, &mut client).points.gnss_time;
    assert_eq!(g.status, PointStatus::NotApplicable);
    assert_eq!(g.why.as_deref(), Some(why::BOARD));
    untamper(&board);
}

// --- configured by another tool (MeS § 7; E4) --------------------------------------------------

/// A German mount configured on the USB port by another tool, the liaison running, without any
/// operation of it nor a restart: `done` goes true at the periodic re-reading — the microsteps at
/// `‹relecture mise en service›`, the tracking compensation at the reading of the state — and
/// `commissioning_read` says each point, cause `period`. Then axis 2 set back to 1/16 and the
/// reading asked for: false at once, cause `request`.
#[test]
fn mes_carte_configuree_par_un_autre_outil_lue_faite() {
    let board = german_board();
    let (mut bench, mut client) = opened(&board);
    assert_eq!(read(&mut bench, &mut client).done, Done::No);
    client.drain();
    client.received.clear();
    let mark = bench.mark();
    microsteps_at_256(&board);
    usb(&board, b":T2#", b"1");
    bench.run_until(S(11), "done read true", |s| {
        s.commissioning.done == Done::Yes
    });
    let c = read(&mut bench, &mut client);
    assert_eq!(c.cause, Some(ReadCause::Period));
    for point in ["microsteps", "tracking_compensation"] {
        let e = changes(&mut client, point);
        assert_eq!(e.len(), 1, "{point}: {e:?}");
        assert_eq!(
            (&e[0]["before"], &e[0]["after"], &e[0]["cause"]),
            (&status("not_done"), &status("done"), &status("period")),
            "{point}"
        );
    }
    let last = bodies(&mut client, event::COMMISSIONING_READ);
    assert_eq!(last.last().unwrap()["done"], Value::Bool(true));
    // The periodic re-reading reads `:GXCS#` alone, and writes nothing.
    let frames = bench.frames_since(mark);
    assert!(frames.contains(&":GXCS#".to_string()));
    assert!(!frames.iter().any(|f| f == ":GVb#" || f == ":GVB#"));
    bench.assert_only_readings();

    usb(&board, b":SXMMD,4#", b"1");
    client.received.clear();
    let id = client.request(action::READ_COMMISSIONING);
    bench.run(MS(200));
    let result: Commissioning =
        serde_json::from_value(accepted(&client.response(id).unwrap())).unwrap();
    assert_eq!(result.done, Done::No);
    assert_eq!(result.cause, Some(ReadCause::Request));
    let e = changes(&mut client, "microsteps");
    assert_eq!(
        (&e[0]["before"], &e[0]["after"], &e[0]["cause"]),
        (&status("done"), &status("not_done"), &status("request"))
    );
}

/// The same by the hand controller, through the relay: after a relayed `:SXMM…#` the liaison
/// reads `:GXCS#` again at once (MeS § 3.3), before the next publication — not 10 s later.
#[test]
fn mes_trame_relayee_relit_les_micropas() {
    let board = altaz_board();
    let (mut bench, mut client) = opened(&board);
    let mut h = bench.handset();
    client.drain();
    client.received.clear();
    let mark = bench.mark();
    assert_eq!(bench.ask(&mut h, b":SXMMR,8#", S(1)), b"1");
    let frames = bench.frames_since(mark);
    let at = frames.iter().position(|f| f == ":SXMMR,8#").unwrap();
    let after: Vec<&str> = frames[at + 1..].iter().map(String::as_str).collect();
    assert!(after.contains(&":GXCS#"), "{after:?}");
    let m = bench.state().commissioning.points.microsteps;
    let r = m.read.unwrap();
    assert_eq!((r.axis1, r.axis2, m.status), (8, 4, PointStatus::NotDone));
    assert_eq!(bench.ask(&mut h, b":SXMMD,8#", S(1)), b"1");
    let c = bench.state().commissioning;
    assert_eq!((c.done, c.cause), (Done::Yes, Some(ReadCause::Relay)));
    let e = changes(&mut client, "microsteps");
    assert_eq!(e.len(), 1, "{e:?}");
    assert_eq!(
        (&e[0]["after"], &e[0]["cause"], &e[0]["done"]),
        (&status("done"), &status("relay"), &Value::Bool(true))
    );
    assert!(
        bench.state().relay.wait.max_wait_ns < 1_000_000_000,
        "the hand controller served"
    );
}

// --- the session -------------------------------------------------------------------------------

/// `done` is `"unknown"` before the opening, every point unread; read at the opening; unknown again
/// at the loss of the session, every point unread (MeS § 3.1); read again at the reopening.
#[test]
fn mes_done_inconnu_avant_l_ouverture_et_apres_une_perte_de_session() {
    let board = altaz_board();
    microsteps_at_256(&board);
    let mut bench = Bench::new(&board);
    let before = bench.state().commissioning;
    assert_eq!(before, Commissioning::default());
    // The first state a subscriber reads, published while the opening waits for its residue.
    let mut client = bench.subscriber();
    let (_, state) = client.states().into_iter().next().expect("a state");
    assert!(!matches!(state.session, Session::Identified { .. }));
    let c = state.commissioning;
    assert_eq!(c.done, Done::Unknown);
    assert_eq!(c.points.statuses(), [PointStatus::Unread; 4]);
    assert_eq!(c.points.hardware.why.as_deref(), Some(why::NOT_READ));
    bench.run_until_identified(S(5));
    let c = read(&mut bench, &mut client);
    assert_eq!((c.done, c.cause), (Done::Yes, Some(ReadCause::Opening)));

    board.cut_line(Port::Shc, Direction::FromBoard, true);
    bench.run_until(S(5), "the session lost", |s| {
        matches!(s.session, Session::Mute { .. })
    });
    let c = read(&mut bench, &mut client);
    assert_eq!(c.done, Done::Unknown);
    assert_eq!(c.points.statuses(), [PointStatus::Unread; 4]);
    assert_eq!((c.read_at_ns, c.cause), (None, None));

    board.cut_line(Port::Shc, Direction::FromBoard, false);
    bench.run_until_identified(S(10));
    let c = read(&mut bench, &mut client);
    assert_eq!((c.done, c.cause), (Done::Yes, Some(ReadCause::Opening)));
}

/// A reading of the floor that fails at the opening — `:GVb#` answered out of its form once, an
/// exchange failed (D4), the session kept — leaves its points unread (`read_failed`), `done`
/// unknown; the next periodic re-reading reads `:GVb#` and `:GVB#` again with `:GXCS#`, and the
/// floor is read.
#[test]
fn mes_plancher_rate_a_l_ouverture_relu_a_la_periode() {
    let board = altaz_board();
    microsteps_at_256(&board);
    let mut once = true;
    rewrite_reply(&board, b":GVb#", move |reply| {
        if std::mem::take(&mut once) {
            b"x#".to_vec()
        } else {
            reply
        }
    });
    let (mut bench, mut client) = opened(&board);
    let c = read(&mut bench, &mut client);
    assert!(matches!(bench.state().session, Session::Identified { .. }));
    assert_eq!(c.points.hardware.status, PointStatus::Unread);
    assert_eq!(c.points.hardware.why.as_deref(), Some(why::READ_FAILED));
    assert_eq!(c.done, Done::Unknown);
    let mark = bench.mark();
    bench.run_until(S(11), "the floor read again", |s| {
        s.commissioning.done == Done::Yes
    });
    let frames = bench.frames_since(mark);
    let at = frames
        .iter()
        .position(|f| f == ":GVb#")
        .expect("read again");
    assert_eq!(frames[at..at + 3], ALL);
    assert_eq!(read(&mut bench, &mut client).cause, Some(ReadCause::Period));
    untamper(&board);
}

/// The reading changes nothing on the board (as CT § 3.1, fact 1): through an opening, three
/// periodic re-readings and a reading asked for, the EEPROM is as it was, and `:GXAS#` read on the
/// USB port shows what it showed; only readings of the closed set went on the line.
#[test]
fn mes_lecture_ne_change_rien_sur_la_carte() {
    let board = german_board();
    let eeprom = board.eeprom().unwrap();
    let gxas = |board: &Board| {
        let reply = usb_any(board, b":GXAS#");
        let s = cyclops_liaison::gxas::Gxas::parse(&reply).unwrap().status();
        (
            s.tracking_compensation,
            s.mount_type,
            s.tracking,
            s.aligned,
            s.park,
            s.at_home,
            s.guiding.state,
            s.rate_ra.to_bits(),
            s.rate_dec.to_bits(),
        )
    };
    let before = gxas(&board);
    let (mut bench, mut client) = opened(&board);
    let id = client.request(action::READ_COMMISSIONING);
    bench.run(S(31));
    assert!(client.response(id).is_some());
    assert!(
        bench.frames().iter().filter(|f| *f == ":GXCS#").count() >= 5,
        "the opening, the request, three periodic re-readings"
    );
    bench.assert_only_readings();
    assert_eq!(board.eeprom().unwrap(), eeprom, "the EEPROM unchanged");
    assert_eq!(gxas(&board), before);
    assert_eq!(usb_any(&board, b":GXMMR#"), b"4#");
}

// --- the action, its version, its cost on the line (MeS §§ 3.4, 4.7; SOCK §§ 4.9, 10.7) ---------

/// `mount.read_commissioning`, from a client without any right (SOCK § 4.8, not coded): accepted;
/// its frames the three readings, no `:GXAS#` among them (the tracking compensation is the last
/// reading's); its result the published commissioning, without `operation`, cause `request`.
#[test]
fn mes_lecture_sur_demande_de_tout_client() {
    let board = altaz_board();
    let (mut bench, mut client) = opened(&board);
    bench.run(MS(300));
    let mut asker = bench.client();
    asker.hello();
    let mark = bench.mark();
    let id = asker.request(action::READ_COMMISSIONING);
    bench.run(MS(100));
    let response = asker.response(id).expect("answered");
    assert!(response.judged_on.is_none(), "judged on its replies");
    let result = accepted(&response);
    assert!(result.get("operation").is_none(), "{result}");
    let result: Commissioning = serde_json::from_value(result).unwrap();
    assert_eq!(result.cause, Some(ReadCause::Request));
    let frames: Vec<String> = bench
        .frames_since(mark)
        .into_iter()
        .filter(|f| f != ":GXAS#")
        .collect();
    assert_eq!(frames, ALL);
    assert_eq!(read(&mut bench, &mut client), result);
}

/// `mount.read_commissioning` came with `2.1`, the first action added in a minor of `2.x` (SOCK
/// § 10.7): a client of `2.0` is answered `unknown_action`, and nothing reaches the line; what
/// `2.0` knows is served to it.
#[test]
fn a_client_of_2_0_does_not_know_the_reading_of_the_commissioning() {
    let board = altaz_board();
    let (mut bench, _client) = opened(&board);
    let mut old = bench.client();
    old.hello_as(Version { major: 2, minor: 0 });
    let mark = bench.mark();
    let read = old.request(action::READ_COMMISSIONING);
    let identify = old.request(action::IDENTIFY);
    bench.run(MS(500));
    assert_eq!(
        refused(&old.response(read).expect("answered")),
        Reason::UnknownAction
    );
    assert_eq!(
        accepted(&old.response(identify).expect("answered"))["product"],
        "TeenAstro"
    );
    let frames = bench.frames_since(mark);
    assert!(
        !frames.iter().any(|f| ALL.contains(&f.as_str())),
        "nothing on the line: {frames:?}"
    );
}

/// MeS § 3.4: the opening adds the three readings and nothing else — 16 bytes sent, 129 received
/// at most (CT § 3.3: `:GVb#`, `:GVB#` 4 each, `:GXCS#` 121), 145 on the line, and on the fake
/// mount's replies 127 —; each periodic re-reading `:GXCS#` alone, 6 bytes sent, every
/// `‹relecture mise en service›`, when the line is free. `:GXMMR#` and `:GXMMD#` are never sent.
#[test]
fn mes_cout_sur_le_fil_a_l_ouverture_et_a_chaque_relecture() {
    let board = altaz_board();
    let mut bench = Bench::new(&board);
    bench.run_until_identified(S(5));
    let writes = bench.writes_since(0);
    let opened = writes.iter().position(|(_, f)| f == ":Ggf#").unwrap();
    let frames: Vec<&str> = writes[opened + 1..]
        .iter()
        .map(|(_, f)| f.as_str())
        .take_while(|f| *f != ":GXAS#")
        .collect();
    assert_eq!(frames, ALL, "the opening's readings of the commissioning");
    let sent: usize = frames.iter().map(|f| f.len()).sum();
    assert_eq!(sent, 16);
    let at_most: usize = ALL.iter().map(|f| f.len()).sum::<usize>() + 4 + 4 + 121;
    assert_eq!(at_most, 145);
    let replies: Vec<Vec<u8>> = ALL.iter().map(|f| usb_any(&board, f.as_bytes())).collect();
    assert_eq!(
        (&replies[0][..], &replies[1][..]),
        (&b"3#"[..], &b"240#"[..])
    );
    assert_eq!(replies[2].len(), 121);
    assert_eq!(replies.iter().map(Vec::len).sum::<usize>(), 127);

    let mark = bench.write_mark();
    let period = Config::default().commissioning;
    bench.run(period * 3 + MS(500));
    let after = bench.writes_since(mark);
    let rereads: Vec<Duration> = after
        .iter()
        .filter(|(_, f)| f == ":GXCS#")
        .map(|(at, _)| *at)
        .collect();
    assert_eq!(rereads.len(), 3, "{rereads:?}");
    for w in rereads.windows(2) {
        let gap = w[1] - w[0];
        assert!(gap >= period && gap < period + MS(300), "{gap:?}");
    }
    let commissioning: Vec<&str> = after
        .iter()
        .map(|(_, f)| f.as_str())
        .filter(|f| ALL.contains(f) || f.starts_with(":GXM"))
        .collect();
    assert_eq!(commissioning, [":GXCS#"].repeat(3), "`:GXCS#` alone, again");
    assert!(
        !bench.frames().iter().any(|f| f.starts_with(":GXMM")),
        "{:?}",
        bench.frames()
    );
}
