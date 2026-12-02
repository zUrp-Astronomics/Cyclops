// SOURCE: cyclops — 4_Firmware/liaison/tests/relay.rs, the relay of the hand controller and the lane's stop line
// AUTHOR: engineer
// DATE: 2026-10-17 (the change of the rate offset after a relayed frame: 2026-10-18, #163; the relay's guards and fields put to their case: 2026-10-19, #252)
// STATUS: active
//
// The relay of the hand controller (#147, point 1c), against the fake mount: a test client plays
// the hand controller on the relay's TCP port, as the ported one does with `--relay`; the liaison
// runs on the test's thread, on the board's virtual clock. What each test holds is the contract's:
// the relay's guards (CT § 0), the gestures and what the reading after them established (CT
// § 13.2), the propositions of CT § 13.3 that act on the line, and the stop line of the user's lane
// (CT § 13.1). The situations of the degradation that 1c holds are in `degradation.rs`, under their
// names.

mod common;

use std::time::Duration;

use common::*;
use cyclops_fake_mount::{Board, Direction, Port};
use cyclops_liaison::Config;
use cyclops_messages::liaison::{LiaisonState, Session, event};
use serde_json::Value;

const S: fn(u64) -> Duration = Duration::from_secs;
const MS: fn(u64) -> Duration = Duration::from_millis;

/// `:SrL` and `:SdL` as the hand controller writes them (`LX200Client.cpp:659-682`: degrees).
fn srl(ra_deg: f64) -> Vec<u8> {
    format!(":SrL{ra_deg:.9}#").into_bytes()
}

fn sdl(dec_deg: f64) -> Vec<u8> {
    format!(":SdL{dec_deg:+.9}#").into_bytes()
}

/// A bench in session, a subscriber, a hand controller on the relay.
fn ready() -> (Board, Bench, Client, Handset) {
    let board = altaz_board();
    let mut bench = Bench::new(&board);
    bench.run_until_identified(S(5));
    bench.run(MS(300));
    let client = bench.subscriber();
    let handset = bench.handset();
    (board, bench, client, handset)
}

fn status(bench: &Bench) -> cyclops_messages::liaison::MountStatus {
    bench.state().mount.unwrap().status
}

/// The hand controller poses a target at hour angle `ha` (hours) and declination `dec`.
fn pose(bench: &mut Bench, h: &mut Handset, ha: f64, dec: f64) -> f64 {
    let lst = status(bench).lst_hours;
    let ra = ((lst - ha) * 15.0).rem_euclid(360.0);
    assert_eq!(bench.ask(h, &srl(ra), S(3)), b"1");
    assert_eq!(bench.ask(h, &sdl(dec), S(3)), b"1");
    ra / 15.0
}

/// The last gesture event of `name`.
fn gesture(client: &mut Client, name: &str) -> Value {
    bodies(client, event::HANDSET_GESTURE)
        .into_iter()
        .rev()
        .find(|b| b["gesture"] == name)
        .unwrap_or_else(|| panic!("no gesture {name}"))
}

fn goto_ended(s: &LiaisonState) -> bool {
    let st = &s.mount.as_ref().unwrap().status;
    !st.slewing && st.goto_state == 0
}

/// Runs until the goto's end, the subscriber reading as it goes (a subscriber that does not
/// read loses events: contract of the socket, § 3.3).
fn wait_goto_end(bench: &mut Bench, client: &mut Client) {
    let end = bench.board.now() + S(300);
    while !goto_ended(&bench.state()) {
        assert!(bench.board.now() < end, "the goto did not end");
        bench.run(MS(500));
        client.drain();
    }
}

// --- the relay ---------------------------------------------------------------------------------

/// The relay passes a frame whole and gives its reply back, in the form of TeenAstro's table;
/// bytes before `:`, spaces and line ends are dropped as the board drops them; a frame sent in
/// pieces goes to the board once whole.
#[test]
fn the_relay_passes_whole_frames_and_their_replies() {
    let (_board, mut bench, _client, mut h) = ready();
    assert!(bench.state().handset.connected);
    assert_eq!(bench.ask(&mut h, b":GVP#", S(3)), b"TeenAstro#");
    assert_eq!(bench.ask(&mut h, b"xx:GV N#\r\n", S(3)), b"1.6.12#");
    let gxas = bench.ask(&mut h, b":GXAS#", S(3));
    assert_eq!(gxas.len(), 137);
    let mark = bench.mark();
    h.send(b":GV");
    bench.run(MS(200));
    assert!(
        bench
            .frames_since(mark)
            .iter()
            .all(|f| !f.starts_with(":GV"))
    );
    assert_eq!(bench.ask(&mut h, b"P#", S(3)), b"TeenAstro#");
    let state = bench.state();
    assert_eq!(state.relay.frames, 4);
    assert_eq!(state.relay.wait.served, 4);
    assert!(state.relay.listening.unwrap().starts_with("127.0.0.1:"));
    assert_eq!(state.relay.lost_replies, 0);
}

/// CT § 0, garde « trames arrêtées »: `:SB…#` answered `0`, `:U#` and a frame of more than 27
/// bytes without reply; none reaches the board; each said and counted.
#[test]
fn the_relay_stops_sb_u_and_frames_longer_than_27_bytes() {
    let (_board, mut bench, mut client, mut h) = ready();
    let mark = bench.mark();
    assert_eq!(bench.ask(&mut h, b":SB2#", S(1)), b"0");
    assert_eq!(bench.ask(&mut h, b":U#", MS(300)), b"");
    let long = b":SXrg,yyyyyyyyyyyyyyyyyyyyyyy#";
    assert!(long.len() > 27);
    assert_eq!(bench.ask(&mut h, long, MS(300)), b"");
    for f in bench.frames_since(mark) {
        assert!(
            !f.starts_with(":SB") && f != ":U#" && !f.starts_with(":SXrg"),
            "{f} reached the board"
        );
    }
    let stopped = bodies(&mut client, event::RELAY_STOPPED);
    assert_eq!(stopped.len(), 3);
    assert_eq!(stopped[0]["reply"], "0");
    assert_eq!(bench.state().relay.stopped, 3);
}

/// CT § 0, garde « réponse perdue »: `:MF#` gets no reply in alt-az (constat 28); the hand
/// controller gets nothing, and the liaison's next exchange is a `:GXAS#` of reconciliation (D4).
#[test]
fn a_lost_reply_makes_the_next_exchange_a_gxas() {
    let (_board, mut bench, mut client, mut h) = ready();
    let before = bench.state().exchanges.reconciliations;
    let mark = bench.mark();
    assert_eq!(bench.ask(&mut h, b":MF#", MS(500)), b"");
    let frames = bench.frames_since(mark);
    let at = frames.iter().position(|f| f == ":MF#").unwrap();
    assert_eq!(frames[at + 1], ":GXAS#", "{frames:?}");
    let state = bench.state();
    assert_eq!(state.relay.lost_replies, 1);
    assert!(state.exchanges.reconciliations > before);
    assert!(matches!(state.session, Session::Identified { .. }));
    let failed = bodies(&mut client, event::EXCHANGE_FAILED);
    assert_eq!(failed[0]["source"], "relay");
    assert_eq!(failed[0]["frame"], ":MF#");
}

/// **A reply in the buffer at its deadline is received** (#159, `Liaison::wait`): after the
/// frame, the liaison does not look at the line for 200 ms — away serving its socket, or preempted
/// — while `‹délai›` is 60 ms (a relayed `:G…#`, the doubled `‹délai(c)›`), and the board answers
/// within it. Back after the deadline, the liaison reads what is there: the reply, given to the hand
/// controller; no lost reply, no failed exchange, no unexpected byte, no reconciliation. The same
/// holds for the liaison's own frames, `:GXAS#` here (80 ms). Before #159 the deadline was tested
/// before the line was read again: both were counted lost, and their bytes drained as unexpected.
#[test]
fn a_reply_in_the_buffer_at_its_deadline_is_received() {
    let (_board, mut bench, mut client, mut h) = ready();
    let before = bench.state();
    bench.freeze_after(b":GVP#", MS(200));
    assert_eq!(bench.ask(&mut h, b":GVP#", S(1)), b"TeenAstro#");
    let readings = bench.state().mount.unwrap().reading;
    bench.freeze_after(b":GXAS#", MS(200));
    bench.run(MS(600));
    let after = bench.state();
    assert!(
        after.mount.unwrap().reading > readings,
        "the :GXAS# held is read"
    );
    assert_eq!(after.relay.lost_replies, before.relay.lost_replies);
    assert_eq!(after.exchanges.timeouts, before.exchanges.timeouts);
    assert_eq!(after.exchanges.failed, before.exchanges.failed);
    assert_eq!(
        after.exchanges.unexpected_bytes,
        before.exchanges.unexpected_bytes
    );
    assert_eq!(
        after.exchanges.reconciliations,
        before.exchanges.reconciliations
    );
    assert!(bodies(&mut client, event::EXCHANGE_FAILED).is_empty());
    assert!(bodies(&mut client, event::UNEXPECTED_BYTES).is_empty());
    assert!(
        bodies(&mut client, event::LOOP_FROZE).is_empty(),
        "200 ms is not a freeze (S34)"
    );
}

/// CT § 0, garde « réglages »: after a relayed setting, the settings, the site and the model are
/// read again before the next publication.
#[test]
fn a_relayed_setting_is_read_again_before_the_next_publication() {
    let (_board, mut bench, _client, mut h) = ready();
    assert!(bench.state().model.is_none());
    let mark = bench.mark();
    assert_eq!(bench.ask(&mut h, b":SXrg,y#", S(1)), b"1");
    let next_publication = bench.state();
    let frames = bench.frames_since(mark);
    let at = frames.iter().position(|f| f == ":SXrg,y#").unwrap();
    assert_eq!(
        frames[at + 1..at + 10],
        [
            ":GXAS#", ":GXrg#", ":GXrt#", ":GXEO#", ":Gtf#", ":Ggf#", ":GXAn#", ":GXAr#", ":GXAf#"
        ],
        "the gesture read back, then the settings, the site, the model"
    );
    assert!(matches!(
        next_publication.hypotheses.h5,
        cyclops_messages::liaison::Check::Broken { .. }
    ));
    assert_eq!(next_publication.model.unwrap().model.stars, 0);
    bench.ask(&mut h, b":SXrg,n#", S(1));
}

/// One connection at a time [architect, 2026-10-17]: a second one is closed, and said.
#[test]
fn one_connection_at_a_time() {
    let (_board, mut bench, mut client, mut h) = ready();
    let mut second = Handset::connect(bench.liaison.relay_address().unwrap());
    let real = std::time::Instant::now();
    while !second.closed {
        assert!(
            real.elapsed() < Duration::from_secs(5),
            "the second connection is not closed"
        );
        bench.run(MS(5));
        std::thread::sleep(MS(1));
        second.drain();
    }
    assert_eq!(bodies(&mut client, event::HANDSET_REFUSED).len(), 1);
    assert_eq!(bench.state().relay.refused, 1);
    assert_eq!(
        bench.ask(&mut h, b":GVP#", S(1)),
        b"TeenAstro#",
        "the first one serves"
    );
    bench.hang_up(h);
    bench.run(MS(50));
    assert!(!bench.state().handset.connected);
    let mut third = bench.handset();
    assert_eq!(bench.ask(&mut third, b":GVP#", S(1)), b"TeenAstro#");
    assert_eq!(bench.state().relay.connections, 2);
}

// --- the gestures (CT § 13.2) -------------------------------------------------------------------

/// A goto in RA/Dec of the hand controller, accepted: the target read back is published as the
/// target of Cyclops, and as the hand controller's last goto.
#[test]
fn a_goto_of_the_handset_is_a_target_read_back() {
    let (_board, mut bench, mut client, mut h) = ready();
    assert_eq!(bench.ask(&mut h, b":Te#", S(1)), b"1");
    let ra = pose(&mut bench, &mut h, 1.0, 40.0);
    assert_eq!(bench.ask(&mut h, b":MS#", S(1)), b"0");
    let g = gesture(&mut client, "goto_radec");
    assert_eq!(g["class"], "target");
    assert_eq!(g["accepted"], true);
    assert_eq!(g["readback"]["goto"], true);
    let target = g["readback"]["target_ra_hours"].as_f64().unwrap();
    assert!((target - ra).abs() < 1e-6, "{target} {ra}");
    let last = bench.state().handset.last_goto.unwrap();
    assert!(last.accepted && last.sent && last.frame == ":MS#");
}

/// A goto in alt-az accepted: Cyclops lets go of its target; home accepted, the same.
#[test]
fn a_goto_in_alt_az_and_home_let_go() {
    let (_board, mut bench, mut client, mut h) = ready();
    assert_eq!(bench.ask(&mut h, b":Sz120*00:00#", S(1)), b"1");
    assert_eq!(bench.ask(&mut h, b":Sa+40*00:00#", S(1)), b"1");
    assert_eq!(bench.ask(&mut h, b":MA#", S(1)), b"0");
    assert_eq!(gesture(&mut client, "goto_altaz")["class"], "drop");
    wait_goto_end(&mut bench, &mut client);
    assert_eq!(bench.ask(&mut h, b":hC#", S(1)), b"1");
    let g = gesture(&mut client, "home");
    assert_eq!(g["class"], "drop");
    assert_eq!(g["accepted"], true);
}

/// A move by hand: started, nothing for the target; released, the guiding read back at 0 later,
/// a reframe with the position then (CT § 13.2).
#[test]
fn a_move_released_is_a_reframe_once_the_guiding_is_read_at_zero() {
    let (_board, mut bench, mut client, mut h) = ready();
    assert_eq!(bench.ask(&mut h, b":Mn#", MS(100)), b"");
    let start = gesture(&mut client, "move");
    assert_eq!(start["phase"], "start");
    assert_eq!(start["class"], "nothing");
    assert_eq!(start["readback"]["guiding"], 3);
    assert_eq!(bench.state().handset.moving, ["n"]);
    bench.run(S(1));
    assert_eq!(bench.ask(&mut h, b":Qn#", MS(100)), b"");
    assert!(bench.state().handset.moving.is_empty());
    bench.run(S(3));
    let release = gesture(&mut client, "move");
    assert_eq!(release["phase"], "release");
    assert_eq!(release["class"], "reframe");
    assert_eq!(release["readback"]["guiding"], 0);
    assert!(release["readback"]["alt_deg"].as_f64().unwrap() > 0.0);
}

/// Proposition 7: a `:Q#` of the hand controller during a goto stops it; Cyclops lets go, and
/// sends nothing.
#[test]
fn proposition_07_a_q_during_a_goto_lets_go() {
    let (_board, mut bench, mut client, mut h) = ready();
    bench.ask(&mut h, b":Te#", S(1));
    pose(&mut bench, &mut h, -2.0, 50.0);
    assert_eq!(bench.ask(&mut h, b":MS#", S(1)), b"0");
    bench.run(S(1));
    let mark = bench.mark();
    bench.ask(&mut h, b":Q#", MS(100));
    let g = gesture(&mut client, "goto_stop");
    assert_eq!(g["class"], "drop");
    assert_eq!(g["proposition"], 7);
    assert_eq!(g["goto_before"], true);
    let frames = bench.frames_since(mark);
    assert_eq!(
        frames.iter().filter(|f| f.starts_with(":Q")).count(),
        1,
        "{frames:?}"
    );
}

/// Proposition 8: the spiral accepted lets go.
#[test]
fn proposition_08_the_spiral_lets_go() {
    let (_board, mut bench, mut client, mut h) = ready();
    assert_eq!(bench.ask(&mut h, b":M@30#", S(1)), b"1");
    let g = gesture(&mut client, "spiral");
    assert_eq!(g["class"], "drop");
    assert_eq!(g["proposition"], 8);
    bench.ask(&mut h, b":Q#", MS(100));
}

/// Proposition 9: a pier side asked for, invisible in `:GXAS#`, suspends the pointing's syncs
/// until a relayed sync consumes it, or `:SmN#` cancels it.
#[test]
fn proposition_09_a_pier_side_request_suspends_the_syncs() {
    let (_board, mut bench, mut client, mut h) = ready();
    assert_eq!(bench.ask(&mut h, b":SmW#", S(1)), b"1");
    assert_eq!(
        bench.state().handset.pier_side_request.as_deref(),
        Some("W")
    );
    assert_eq!(bench.ask(&mut h, b":SmN#", S(1)), b"1");
    assert_eq!(bench.state().handset.pier_side_request, None);
    assert_eq!(bench.ask(&mut h, b":SmE#", S(1)), b"1");
    bench.ask(&mut h, b":Te#", S(1));
    pose(&mut bench, &mut h, 1.0, 30.0);
    assert_eq!(bench.ask(&mut h, b":CM#", S(1)), b"N/A#");
    assert_eq!(bench.state().handset.pier_side_request, None);
    let suspended = bodies(&mut client, event::SYNCS_SUSPENDED);
    let released = bodies(&mut client, event::SYNCS_RELEASED);
    assert_eq!(suspended.len(), 2);
    assert!(suspended.iter().all(|b| b["cause"] == "pier_side"));
    assert_eq!(released.len(), 2);
    assert_eq!(released[1]["by"], ":CM#");
    assert_eq!(gesture(&mut client, "sync_radec")["class"], "relayed");
}

/// Proposition 6: an alignment session of the hand controller opened lets go; a goto of the hand
/// controller in it is not a target.
#[test]
fn proposition_06_a_handset_alignment_session_lets_go_and_its_gotos_are_not_targets() {
    let (_board, mut bench, mut client, mut h) = ready();
    assert_eq!(bench.ask(&mut h, b":AA#", S(1)), b"1");
    assert_eq!(gesture(&mut client, "aa_session")["class"], "drop");
    assert!(bench.state().handset.aa_session);
    bench.ask(&mut h, b":Te#", S(1));
    pose(&mut bench, &mut h, 1.0, 40.0);
    assert_eq!(bench.ask(&mut h, b":MS#", S(1)), b"0");
    let g = gesture(&mut client, "goto_radec");
    assert_eq!(g["class"], "relayed");
    assert_eq!(g["proposition"], 3);
    assert!(g["detail"].as_str().unwrap().contains("proposition 6"));
    wait_goto_end(&mut bench, &mut client);
    assert_eq!(bench.ask(&mut h, b":AB#", S(3)), b"1");
    assert!(!bench.state().handset.aa_session);
}

// --- the stop line (CT § 13.1) ------------------------------------------------------------------

/// The guiding stuck at « buttons » in every `:GXAS#` the liaison reads, and a goto shown or not:
/// the board's answers rewritten on the line, as a move the board would not stop.
fn stuck_guiding(board: &Board, goto: bool) {
    if goto {
        rewrite_gxas(board, |raw| {
            raw[3] = raw[3] & 0x1f | 3 << 5;
            raw[0] |= 0b10;
        });
    } else {
        rewrite_gxas(board, |raw| raw[3] = raw[3] & 0x1f | 3 << 5);
    }
}

/// The stop line after the hand controller left in the middle of a move, the guiding never read
/// back at 0: `:Q<d>#` sent ‹N arrêts› times in all, ‹délai freinage› apart; then, **a goto read,
/// never `:Q#`** (CT § 13.1 ; constat 27); « not stopped » is said.
#[test]
fn the_stop_line_never_sends_q_on_a_goto_read() {
    let (board, mut bench, mut client, mut h) = ready();
    bench.ask(&mut h, b":Me#", MS(100));
    stuck_guiding(&board, true);
    let mark = bench.mark();
    bench.hang_up(h);
    bench.run(S(8));
    let frames = bench.frames_since(mark);
    assert_eq!(
        frames.iter().filter(|f| *f == ":Qe#").count(),
        2,
        "‹N arrêts›: {frames:?}"
    );
    assert!(
        !frames.iter().any(|f| f == ":Q#"),
        "never :Q# on a goto read: {frames:?}"
    );
    let stop = bodies(&mut client, event::MOVE_STOP);
    assert_eq!(stop.len(), 1);
    assert_eq!(stop[0]["cause"], "handset_gone");
    assert_eq!(stop[0]["outcome"], "not_stopped");
    assert_eq!(stop[0]["goto_read"], true);
    assert_eq!(stop[0]["stop_all"], false);
    board.tamper(Port::Shc, Direction::FromBoard, None);
}

/// The same, no goto read: after the ‹N arrêts› `:Q<d>#`, one `:Q#`, then « not stopped ».
#[test]
fn the_stop_line_ends_with_q_when_no_goto_is_read() {
    let (board, mut bench, mut client, mut h) = ready();
    bench.ask(&mut h, b":Me#", MS(100));
    stuck_guiding(&board, false);
    let mark = bench.mark();
    bench.hang_up(h);
    bench.run(S(10));
    let frames = bench.frames_since(mark);
    let qe: Vec<usize> = frames
        .iter()
        .enumerate()
        .filter(|(_, f)| *f == ":Qe#")
        .map(|(i, _)| i)
        .collect();
    let q = frames.iter().position(|f| f == ":Q#").expect(":Q# sent");
    assert_eq!(qe.len(), 2);
    assert!(q > qe[1]);
    assert_eq!(frames.iter().filter(|f| *f == ":Q#").count(), 1);
    let stop = bodies(&mut client, event::MOVE_STOP);
    assert_eq!(stop[0]["outcome"], "not_stopped");
    assert_eq!(stop[0]["stop_all"], true);
    assert_eq!(stop[0]["goto_read"], false);
    board.tamper(Port::Shc, Direction::FromBoard, None);
}

// --- the wait (contract of the socket § 4.3 ; [carte 17]) --------------------------------------

/// The longest wait of a frame of the hand controller behind the traffic of **this** liaison: a
/// hand controller polls `:GXAS#` as the ported one does, while the liaison runs read operations,
/// reads again after relayed settings, opens its session again after a mute line (the lone `#`
/// and its ‹délai max›), and runs the stop line of proposition 10. Published (`relay.wait`), and
/// under the ported hand controller's delays, 4 000 ms (shc_cyclops_teenastro/Makefile). The
/// sequences of the pointing will lengthen it ([carte 17]).
#[test]
fn the_wait_of_the_handsets_frames_behind_the_liaison_is_measured() {
    let (board, mut bench, _client, mut h) = ready();
    let mut ops = bench.client();
    ops.hello();
    // The hand controller polls for `d`; the longest wait of its frames meanwhile, as the liaison
    // published it for each (`relay.wait.last_wait_ns`).
    let poll_for = |bench: &mut Bench, h: &mut Handset, d: Duration| -> u64 {
        let end = board.now() + d;
        let mut worst = 0;
        while board.now() < end {
            bench.ask(h, b":GXAS#", S(5));
            worst = worst.max(bench.state().relay.wait.last_wait_ns.unwrap_or(0));
        }
        worst
    };
    let mut worst: Vec<(&str, u64)> = Vec::new();
    worst.push(("polling", poll_for(&mut bench, &mut h, S(2))));
    let mut w = 0;
    for _ in 0..5 {
        ops.request("mount.check");
        ops.request("mount.read_model");
        w = w.max(poll_for(&mut bench, &mut h, MS(500)));
    }
    worst.push(("read operations (mount.check, mount.read_model)", w));
    // The setting's next frame sent with it: on the Pi, the hand controller's next frame comes a
    // millisecond after its reply, while the liaison reads again.
    let mut w = 0;
    for _ in 0..3 {
        h.send(b":SXrg,n#");
        let reply = bench.ask(&mut h, b":GXAS#", S(5));
        assert_eq!(reply.len(), 1 + 137);
        w = w.max(bench.state().relay.wait.last_wait_ns.unwrap());
        w = w.max(poll_for(&mut bench, &mut h, MS(300)));
    }
    worst.push(("the settings, the site, the model read again", w));
    board.cut_line(Port::Shc, Direction::FromBoard, true);
    let mut w = poll_for(&mut bench, &mut h, S(4));
    board.cut_line(Port::Shc, Direction::FromBoard, false);
    w = w.max(poll_for(&mut bench, &mut h, S(6)));
    assert!(
        matches!(bench.state().session, Session::Identified { .. }),
        "{:?}",
        bench.state().session
    );
    worst.push(("a mute line, then the opening (D5)", w));
    bench.ask(&mut h, b":Mw#", MS(100));
    bench.hang_up(h);
    bench.run(MS(5));
    let mut h = bench.handset();
    worst.push((
        "the stop line of proposition 10",
        poll_for(&mut bench, &mut h, S(5)),
    ));
    for (name, w) in &worst {
        eprintln!("relay wait, {name}: {} ms at most", w / 1_000_000);
    }
    let longest = worst.iter().map(|(_, w)| *w).max().unwrap();
    assert!(
        longest > 2_000_000_000,
        "the opening's ‹délai max› was met: {worst:?}"
    );
    assert!(
        longest < 4_000_000_000,
        "under the hand controller's delays: {worst:?}"
    );
}

/// The rate offset (#163, K4; the socket's contract § 4.5, `rate_offset_changed`): Cyclops's
/// offset cleared by a frame of the hand controller — here `:TQ#`, the sidereal rate, which clears
/// both rates (CT § 4.9) — is said with the frame relayed that did it, read back right after it.
#[test]
fn the_change_of_the_rate_offset_names_the_relayed_frame() {
    let (_board, mut bench, mut client, mut h) = ready();
    let id = client.request_with(
        cyclops_messages::liaison::action::SET_RATE_OFFSET,
        serde_json::json!({ "ra_rate": 0.002, "dec_rate": 1.0 }),
    );
    bench.run(MS(300));
    assert!(client.response(id).is_some());
    assert_eq!(
        bench.published(&mut client).rate_offset.owner,
        Some(cyclops_messages::liaison::RateOwner::Cyclops)
    );
    assert_eq!(bench.ask(&mut h, b":TQ#", S(1)), b"");
    bench.run(MS(50));
    let changed = bodies(&mut client, event::RATE_OFFSET_CHANGED);
    assert_eq!(changed.len(), 1, "{changed:?}");
    assert_eq!(changed[0]["owner"], "none");
    assert_eq!(changed[0]["handset_gesture"], ":TQ#");
    assert!(!bench.published(&mut client).rate_offset.mark);
}

// --- the relay's guards put to their case, its fields read from the socket (#252) ---------------

/// A bench in session on a board whose state the liaison reads every `poll`, a subscriber, a hand
/// controller on the relay.
fn ready_with(config: Config) -> (Board, Bench, Client, Handset) {
    let board = altaz_board();
    let mut bench = Bench::with(
        &board,
        Setup {
            config,
            ..Setup::default()
        },
    );
    bench.run_until_identified(S(5));
    bench.run(MS(300));
    let client = bench.subscriber();
    let handset = bench.handset();
    (board, bench, client, handset)
}

/// No reading of the state but those the tests make: the line carries the relayed frames alone.
fn quiet() -> Config {
    Config {
        poll: S(30),
        ..Config::default()
    }
}

/// The relay's delays (CT D3, TeenAstro's relay and #82's): ‹délai(c)› for a command, doubled for
/// a reading `:G…#`, ‹délai(:GXAS#)› — or the doubled ‹délai(c)›, if longer — for `:GXAS#`. Each
/// reply comes late on the line by a latency between the delay of its frame and another's: within
/// its own, it is relayed; past it, lost.
#[test]
fn each_relayed_frame_has_its_delay() {
    let (board, mut bench, _client, mut h) = ready_with(quiet());
    let late = |by: u64| board.set_line_delay(Port::Shc, Direction::FromBoard, MS(by));
    late(45);
    assert_eq!(
        bench.ask(&mut h, b":GVP#", S(1)),
        b"TeenAstro#",
        "a reading: 60 ms"
    );
    late(70);
    assert_eq!(
        bench.ask(&mut h, b":GXAS#", S(1)).len(),
        137,
        ":GXAS#: 80 ms"
    );
    late(50);
    assert_eq!(bench.ask(&mut h, b":Te#", MS(300)), b"", "a command: 30 ms");
    assert_eq!(bench.state().relay.lost_replies, 1);
    late(0);
    bench.run(S(1));
}

/// The same with ‹délai(c)› at 50 ms: a relayed `:GXAS#` gets the doubled delay, 100 ms, longer
/// than ‹délai(:GXAS#)›.
#[test]
fn a_relayed_gxas_gets_the_longer_of_its_two_delays() {
    let (board, mut bench, _client, mut h) = ready_with(Config {
        delay: MS(50),
        ..quiet()
    });
    board.set_line_delay(Port::Shc, Direction::FromBoard, MS(90));
    assert_eq!(bench.ask(&mut h, b":GXAS#", S(1)).len(), 137);
    assert_eq!(bench.state().relay.lost_replies, 0);
    board.set_line_delay(Port::Shc, Direction::FromBoard, MS(0));
}

/// CT § 2.1, garde « trames arrêtées », its bound: a frame of exactly 27 bytes reaches the board.
#[test]
fn a_frame_of_27_bytes_passes() {
    let (_board, mut bench, mut client, mut h) = ready();
    let frame = b":SrL123.456789012345678901#";
    assert_eq!(frame.len(), 27);
    let mark = bench.mark();
    bench.ask(&mut h, frame, S(1));
    assert!(
        bench
            .frames_since(mark)
            .contains(&String::from_utf8_lossy(frame).into_owned())
    );
    assert_eq!(bench.published(&mut client).relay.stopped, 0);
}

/// Proposition 3, when the state cannot be read before a relayed goto: the goto is not sent, and
/// that is said and counted.
#[test]
fn proposition_03_a_goto_is_not_sent_when_the_state_cannot_be_read() {
    let (board, mut bench, mut client, mut h) = ready();
    board.cut_line(Port::Shc, Direction::FromBoard, true);
    let mark = bench.mark();
    assert_eq!(bench.ask(&mut h, b":MS#", MS(500)), b"");
    assert!(!bench.frames_since(mark).iter().any(|f| f == ":MS#"));
    let stopped = bodies(&mut client, event::RELAY_STOPPED);
    assert_eq!(stopped.len(), 1);
    assert_eq!(stopped[0]["frame"], ":MS#");
    assert!(
        stopped[0]["why"]
            .as_str()
            .unwrap()
            .contains("could not be read")
    );
    board.cut_line(Port::Shc, Direction::FromBoard, false);
    bench.run_until_identified(S(5));
    assert_eq!(bench.published(&mut client).relay.stopped, 1);
}

/// S58, the identification: `:GVP#` answered `TeenAstro#` alone does not identify the hand
/// controller; its five readings answered do.
#[test]
fn deg_s58_gvp_seul_n_identifie_pas() {
    let (_board, mut bench, mut client, mut h) = ready();
    assert_eq!(bench.ask(&mut h, b":GVP#", S(1)), b"TeenAstro#");
    assert!(!bench.published(&mut client).handset.identified);
    for frame in [&b":GVN#"[..], b":GVD#", b":GVB#", b":GVb#"] {
        assert!(bench.ask(&mut h, frame, S(1)).ends_with(b"#"));
    }
    assert!(bench.published(&mut client).handset.identified);
}

/// CT § 0, garde « redémarrage de la carte »: a frame that would restart the board, which the
/// board refuses (`:S!9#`, no such mount type: `0`), leaves the session as it is — `:GVP#` still
/// answers — and is the gesture « restart », relayed, refused.
#[test]
fn deg_s57_une_trame_de_redemarrage_refusee_garde_la_session() {
    let (_board, mut bench, mut client, mut h) = ready();
    assert_eq!(bench.ask(&mut h, b":S!9#", S(1)), b"0");
    bench.run(MS(300));
    assert!(matches!(
        bench.published(&mut client).session,
        Session::Identified { .. }
    ));
    assert!(bodies(&mut client, event::SESSION_LOST).is_empty());
    let g = gesture(&mut client, "restart");
    assert_eq!(g["class"], "relayed");
    assert_eq!(g["accepted"], false);
    assert!(g.get("detail").is_none(), "{g}");
}

/// CT § 0, garde « réglages », and nothing more: a relayed reading adds nothing on the line; a
/// relayed setting that is not the model's has the settings and the site read again, not the
/// model.
#[test]
fn a_relayed_frame_has_read_again_only_what_it_changes() {
    let (_board, mut bench, _client, mut h) = ready_with(quiet());
    let mark = bench.mark();
    bench.ask(&mut h, b":GVP#", S(1));
    bench.run(MS(200));
    assert_eq!(bench.frames_since(mark), [":GVP#"]);
    let mark = bench.mark();
    assert_eq!(bench.ask(&mut h, b":Te#", S(1)), b"1");
    bench.run(MS(300));
    let frames = bench.frames_since(mark);
    assert!(frames.contains(&":GXrg#".to_string()), "{frames:?}");
    assert!(frames.contains(&":Ggf#".to_string()), "{frames:?}");
    assert!(
        !frames
            .iter()
            .any(|f| f.starts_with(":GXA") && f != ":GXAS#"),
        "the model not read again: {frames:?}"
    );
}

/// The guiding forced to « buttons » in the next `n` readings the liaison makes, from when the
/// test sets it; the board's own guiding after them.
fn guiding_held(board: &Board) -> std::sync::Arc<std::sync::atomic::AtomicU32> {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicU32, Ordering};
    let left = Arc::new(AtomicU32::new(0));
    let held = Arc::clone(&left);
    rewrite_gxas(board, move |raw| {
        if held.load(Ordering::SeqCst) > 0 {
            held.fetch_sub(1, Ordering::SeqCst);
            raw[3] = raw[3] & 0x1f | 3 << 5;
        }
    });
    left
}

/// CT § 13.2: `:Q#` of the hand controller during its move is a release too — the guiding still
/// up at the reading right after it, then read back at 0 within ‹délai freinage›: a reframe.
#[test]
fn a_q_during_a_move_by_hand_is_a_release_then_a_reframe() {
    use std::sync::atomic::Ordering;
    let (board, mut bench, mut client, mut h) = ready();
    assert_eq!(bench.ask(&mut h, b":Mn#", MS(100)), b"");
    bench.run(S(1));
    let held = guiding_held(&board);
    held.store(1, Ordering::SeqCst);
    bench.ask(&mut h, b":Q#", MS(100));
    bench.run(S(3));
    let release = gesture(&mut client, "move");
    assert_eq!(release["phase"], "release");
    assert_eq!(release["class"], "reframe", "{release}");
    assert_eq!(release["frame"], ":Q#");
    assert_eq!(release["directions"], serde_json::json!(["n"]));
    untamper(&board);
}

/// CT § 13.2: a goto of the hand controller the board refuses — below the horizon — is relayed:
/// Cyclops keeps its target.
#[test]
fn a_goto_the_board_refuses_is_relayed() {
    let (_board, mut bench, mut client, mut h) = ready();
    bench.ask(&mut h, b":Te#", S(1));
    pose(&mut bench, &mut h, 0.0, -80.0);
    let reply = bench.ask(&mut h, b":MS#", S(1));
    assert_ne!(reply, b"0", "refused");
    let g = gesture(&mut client, "goto_radec");
    assert_eq!(g["class"], "relayed");
    assert_eq!(g["accepted"], false);
    assert!(g["detail"].as_str().unwrap().starts_with("refused"));
}

/// CT § 13.2, `accepted` of the gestures that leave the target: a short reply other than `0`,
/// a long reply `N/A#` — and a reply lost, no answer: `null`.
#[test]
fn a_relayed_gesture_says_whether_it_was_accepted() {
    let (board, mut bench, mut client, mut h) = ready();
    assert_eq!(bench.ask(&mut h, b":Te#", S(1)), b"1");
    assert_eq!(gesture(&mut client, "tracking")["accepted"], true);
    pose(&mut bench, &mut h, 1.0, 30.0);
    assert_eq!(bench.ask(&mut h, b":CM#", S(1)), b"N/A#");
    assert_eq!(gesture(&mut client, "sync_radec")["accepted"], true);
    board.cut_line(Port::Shc, Direction::FromBoard, true);
    assert_eq!(bench.ask(&mut h, b":Td#", MS(300)), b"");
    assert_eq!(gesture(&mut client, "tracking")["accepted"], Value::Null);
    board.cut_line(Port::Shc, Direction::FromBoard, false);
}

/// Proposition 10, two axes and a reversal: the moves under way are one per axis, the last
/// direction of each (`:Mn#`, `:Me#`, then `:Ms#` on the axis of `n`); `:Qe#` of the hand
/// controller ends the axis of `e` alone; the hand controller gone, the stop line stops the axis
/// still moving, `s`, and says its direction.
#[test]
fn proposition_10_a_move_per_axis_and_the_stop_line_of_the_one_left() {
    let (board, mut bench, mut client, mut h) = ready();
    for frame in [&b":Mn#"[..], b":Me#", b":Ms#"] {
        bench.ask(&mut h, frame, MS(100));
    }
    assert_eq!(bench.published(&mut client).handset.moving, ["e", "s"]);
    assert_eq!(gesture(&mut client, "move")["direction"], "s");
    bench.ask(&mut h, b":Qe#", MS(100));
    assert_eq!(bench.published(&mut client).handset.moving, ["s"]);
    stuck_guiding(&board, false);
    let mark = bench.mark();
    bench.hang_up(h);
    bench.run(MS(500));
    let frames = bench.frames_since(mark);
    assert_eq!(
        frames
            .iter()
            .filter(|f| f.starts_with(":Q"))
            .cloned()
            .collect::<Vec<_>>(),
        [":Qs#"]
    );
    bench.run(S(10));
    let stop = bodies(&mut client, event::MOVE_STOP);
    assert_eq!(stop[0]["directions"], serde_json::json!(["s"]));
    untamper(&board);
}

/// CT § 0, garde « séance :AA# », on a board already aligned: the session stays suspended until
/// its two syncs, not closed by the first reading that shows the model valid.
#[test]
fn deg_s19_une_seance_aa_sur_une_carte_deja_alignee_attend_ses_syncs() {
    let (board, mut bench, mut client, mut h) = ready();
    rewrite_gxas(&board, |raw| raw[1] |= 0b1000);
    bench.run(MS(500));
    assert!(bench.published(&mut client).mount.unwrap().status.aligned);
    assert_eq!(bench.ask(&mut h, b":AA#", S(1)), b"1");
    bench.run(S(2));
    assert!(bench.published(&mut client).handset.aa_session);
    assert!(bodies(&mut client, event::SYNCS_RELEASED).is_empty());
    untamper(&board);
}

/// CT § 13.2, the release whose guiding is not read back at 0 within ‹délai freinage›: said —
/// no position to reframe on (socket contract § 10.5).
#[test]
fn a_release_whose_guiding_stays_up_is_said() {
    let (board, mut bench, mut client, mut h) = ready();
    bench.ask(&mut h, b":Mn#", MS(100));
    stuck_guiding(&board, false);
    bench.ask(&mut h, b":Qn#", MS(100));
    bench.run(S(3));
    let release = gesture(&mut client, "move");
    assert_eq!(release["phase"], "release");
    assert_eq!(release["class"], "nothing");
    assert_eq!(release["stopped"], false);
    assert_eq!(release["frame"], ":Qn#");
    untamper(&board);
}

/// S56 during the stop line: the session lost, the stop line under way is finished,
/// « interrupted », at once.
#[test]
fn deg_s56_la_ligne_d_arret_est_interrompue_par_la_perte() {
    let (board, mut bench, mut client, mut h) = ready();
    bench.ask(&mut h, b":Me#", MS(100));
    stuck_guiding(&board, false);
    bench.hang_up(h);
    bench.run(MS(100));
    board.cut_line(Port::Shc, Direction::FromBoard, true);
    bench.run_until(S(2), "the session lost", |s| {
        matches!(s.session, Session::Mute { .. })
    });
    bench.run(MS(10));
    let stop = bodies(&mut client, event::MOVE_STOP);
    assert_eq!(stop.len(), 1, "{stop:?}");
    assert_eq!(stop[0]["outcome"], "interrupted");
    board.cut_line(Port::Shc, Direction::FromBoard, false);
    untamper(&board);
}

/// S57 with the pointing's syncs suspended by the hand controller — an `:AA#` session, a pier side
/// asked for: the board restarted, both are gone with it, and the suspensions end, said.
#[test]
fn deg_s57_la_carte_redemarree_leve_les_suspensions_de_la_raquette() {
    let (board, mut bench, mut client, mut h) = ready();
    assert_eq!(bench.ask(&mut h, b":AA#", S(1)), b"1");
    assert_eq!(bench.ask(&mut h, b":SmE#", S(1)), b"1");
    assert_eq!(bench.ask(&mut h, b":Te#", S(1)), b"1");
    bench.run(MS(500));
    board.restart(S(3)).unwrap();
    bench.run(S(12));
    assert_eq!(bodies(&mut client, event::BOARD_RESTARTED).len(), 1);
    let released: Vec<(String, String)> = bodies(&mut client, event::SYNCS_RELEASED)
        .iter()
        .map(|b| {
            (
                b["cause"].as_str().unwrap().into(),
                b["by"].as_str().unwrap().into(),
            )
        })
        .collect();
    assert_eq!(
        released,
        [
            ("aa_session".to_string(), "board_restarted".to_string()),
            ("pier_side".to_string(), "board_restarted".to_string())
        ]
    );
    let handset = bench.published(&mut client).handset;
    assert!(!handset.aa_session && handset.pier_side_request.is_none());
}

/// CT § 13.1, the stop line whose reading fails (D4): it reads again a ‹lecture de l'état›
/// later — not at once, sending its next round meanwhile.
#[test]
fn the_stop_line_whose_reading_fails_reads_again_a_period_later() {
    let (board, mut bench, _client, mut h) = ready_with(quiet());
    bench.ask(&mut h, b":Me#", MS(100));
    stuck_guiding(&board, false);
    let mark = bench.mark();
    bench.hang_up(h);
    bench.run(MS(100));
    assert_eq!(
        bench
            .frames_since(mark)
            .iter()
            .filter(|f| *f == ":Qe#")
            .count(),
        1
    );
    // The stop line's reading, ‹délai freinage› after its `:Qe#`: its reply spoilt once.
    bench.inject_after(b":GXAS#", &[(MS(1), b"~")]);
    bench.run(S(2));
    let frames = bench.frames_since(mark);
    assert!(
        frames.iter().filter(|f| *f == ":GXAS#").count() >= 2,
        "read, failed, reconciled: {frames:?}"
    );
    assert_eq!(
        frames.iter().filter(|f| *f == ":Qe#").count(),
        1,
        "no round sent at once: {frames:?}"
    );
    untamper(&board);
}

/// CT § 13.1: after the stop line's `:Q#`, ‹délai freinage› is waited — the guiding still up at
/// the two readings after it (a reading of the state may come first), read back at 0 within the
/// delay: « stopped ».
#[test]
fn the_stop_line_waits_its_delay_after_q() {
    use std::sync::{Arc, Mutex};
    let (board, mut bench, mut client, mut h) = ready();
    bench.ask(&mut h, b":Me#", MS(100));
    // The guiding stuck at « buttons » in every reading until the line's `:Q#`, and in the two
    // readings after it; the board's own after that. (`gxas`: the frame sent was `:GXAS#`;
    // `after_q`: the readings left to hold once `:Q#` went.)
    let watch = Arc::new(Mutex::new((false, None::<u32>)));
    let sent = Arc::clone(&watch);
    let mut frame: Vec<u8> = Vec::new();
    board.tamper(
        Port::Shc,
        Direction::ToBoard,
        Some(Box::new(move |p: &cyclops_fake_mount::Passing| {
            if p.byte == b':' {
                frame.clear();
            }
            frame.push(p.byte);
            if p.byte == b'#' {
                let mut w = sent.lock().unwrap();
                w.0 = frame == b":GXAS#";
                if frame == b":Q#" {
                    w.1 = Some(2);
                }
            }
            vec![p.byte]
        })),
    );
    let mut pending: Vec<u8> = Vec::new();
    board.tamper(
        Port::Shc,
        Direction::FromBoard,
        Some(Box::new(move |p: &cyclops_fake_mount::Passing| {
            let mut w = watch.lock().unwrap();
            if !w.0 {
                return vec![p.byte];
            }
            pending.push(p.byte);
            if p.byte != b'#' {
                return Vec::new();
            }
            w.0 = false;
            let reply = std::mem::take(&mut pending);
            let Ok(packet) = cyclops_liaison::gxas::Gxas::parse(&reply) else {
                return reply;
            };
            let hold = match w.1.as_mut() {
                None => true,
                Some(0) => false,
                Some(n) => {
                    *n -= 1;
                    true
                }
            };
            if !hold {
                return reply;
            }
            let mut raw = packet.raw;
            raw[3] = raw[3] & 0x1f | 3 << 5;
            encode_gxas(raw)
        })),
    );
    let mark = bench.mark();
    bench.hang_up(h);
    bench.run(S(8));
    assert!(bench.frames_since(mark).contains(&":Q#".to_string()));
    let stop = bodies(&mut client, event::MOVE_STOP);
    assert_eq!(stop.len(), 1);
    assert_eq!(stop[0]["stop_all"], true);
    assert_eq!(stop[0]["outcome"], "stopped", "{}", stop[0]);
    untamper(&board);
}

/// The relay's bound on frames read ahead (`relay_pending`): a hand controller that sends frames
/// without waiting for its replies has at most ‹relay_pending› of them in the liaison's queue, the
/// rest left in the kernel until those are served — as the subscriber reads the queue.
#[test]
fn a_handset_that_does_not_wait_fills_the_queue_no_further_than_its_bound() {
    let (_board, mut bench, mut client, mut h) = ready();
    let pending = Config::default().relay_pending;
    // Twelve frames of 512 bytes, one per read of the relay: stopped (longer than 27 bytes), they
    // take no time on the line.
    let frame = [b":".as_slice(), &[b'A'; 510], b"#"].concat();
    h.send(&frame.repeat(12));
    std::thread::sleep(MS(20));
    let first = bench.published(&mut client).relay.wait.queued;
    assert_eq!(first as usize, pending);
    bench.run(S(1));
    assert_eq!(bench.published(&mut client).relay.stopped, 12);
}

/// The hand controller's frames waiting in the queue are published (`relay.wait.queued`), and
/// their waits summed (`relay.wait.total_wait_ns`).
#[test]
fn the_handsets_frames_waiting_are_published() {
    let (_board, mut bench, mut client, mut h) = ready();
    h.send(&b":GVP#".repeat(8));
    std::thread::sleep(MS(20));
    let mut queued = vec![bench.published(&mut client).relay.wait.queued];
    for _ in 0..20 {
        bench.run(MS(10));
        queued.push(bench.published(&mut client).relay.wait.queued);
    }
    assert_eq!(queued[0], 8, "{queued:?}");
    assert!(queued.iter().any(|q| *q > 0 && *q < 7), "{queued:?}");
    let wait = bench.published(&mut client).relay.wait;
    assert_eq!(wait.served, 8);
    assert!(wait.max_wait_ns > 0);
    assert!(
        wait.total_wait_ns > wait.max_wait_ns,
        "every wait summed: {wait:?}"
    );
    h.drain();
}
