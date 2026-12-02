// SOURCE: cyclops — 4_Firmware/liaison/tests/socket.rs, the liaison's socket, against the fake mount
// AUTHOR: engineer
// DATE: 2026-10-17 (the actions of the rate offset in the hello: 2026-10-18, #163; the paths that are not the nominal one, the queue, the cadences, the binary's loop: 2026-10-19, #252; protocol 2.0, a client of 1.x closed at its hello: 2026-10-21, #310)
// STATUS: active
//
// What `7_Docs/contrat-socket-liaison.md` promises, held: the `hello` and its version, an action
// always answered, an unknown one refused, the operations of #142, their serialisation and the
// wait measured, a client gone in the middle, the events since n and the gap, publishing that never
// waits for a slow subscriber, the heartbeat from the main loop that stops when the loop freezes.

mod common;

use std::time::Duration;

use common::*;
use cyclops_liaison::Config;
use cyclops_messages::liaison::{
    CheckResult, Model, MountReading, Session, Site, Versions, action, event,
};
use cyclops_messages::outbox::Limits;
use cyclops_messages::{Judged, Message, PROTOCOL, Reason, Version};
use serde_json::json;

const S: fn(u64) -> Duration = Duration::from_secs;
const MS: fn(u64) -> Duration = Duration::from_millis;

/// A bench whose liaison has its session open.
fn identified() -> Bench {
    let board = altaz_board();
    let mut bench = Bench::new(&board);
    bench.run_until_identified(S(5));
    bench
}

#[test]
fn the_liaison_says_hello_first_and_refuses_another_major_version() {
    let mut bench = identified();
    let mut client = bench.client();
    bench.run(MS(20));
    let hello = client.hello_received().expect("the liaison speaks first");
    assert_eq!(hello.protocol, PROTOCOL);
    assert_eq!(hello.peer, "liaison");
    assert_eq!(hello.instance, Some(bench.liaison.instance()));
    let names: Vec<&str> = hello.actions.iter().map(|a| a.name.as_str()).collect();
    assert_eq!(
        names,
        [
            action::IDENTIFY,
            action::READ_STATE,
            action::READ_SITE,
            action::READ_SETTINGS,
            action::CHECK,
            action::READ_MODEL,
            action::SET_RATE_OFFSET,
            action::CANCEL_RATE_OFFSET,
            action::READ_COMMISSIONING
        ]
    );
    assert_eq!(
        hello.actions[1].judged,
        Judged::Readback,
        "read_state is judged on its reading"
    );
    assert_eq!(
        hello.actions[8].judged,
        Judged::Reply,
        "the reading of the commissioning is judged on its replies (§ 4.9)"
    );
    for i in [6, 7] {
        assert_eq!(
            hello.actions[i].judged,
            Judged::Readback,
            "the rate offset is judged on its readback (§ 4.5)"
        );
    }

    // A newer minor talks; another major, older or newer, is told why, and closed.
    client.hello_as(Version {
        major: PROTOCOL.major,
        minor: PROTOCOL.minor + 9,
    });
    let id = client.request(action::IDENTIFY);
    bench.run(MS(200));
    assert!(client.response(id).is_some());

    for major in [PROTOCOL.major - 1, PROTOCOL.major + 1] {
        let mut other = bench.client();
        other.hello_as(Version { major, minor: 0 });
        bench.run(MS(50));
        other.drain();
        assert!(
            other.received.iter().any(|m| matches!(
                m,
                Message::Goodbye(g) if g.reason == Reason::IncompatibleVersion
            )),
            "{major}"
        );
        assert!(other.closed, "closed after its goodbye");
    }
}

#[test]
fn every_request_has_its_response_an_unknown_action_is_refused_by_name() {
    let mut bench = identified();
    let mut client = bench.client();
    // Before the hello: refused.
    let early = client.request(action::IDENTIFY);
    bench.run(MS(20));
    assert_eq!(
        refused(&client.response(early).unwrap()),
        Reason::BadRequest
    );
    client.hello();
    let unknown = client.request("mount.teleport");
    let args = client.request_with(action::IDENTIFY, json!({ "ra": 1 }));
    client.send_raw(b"this is not json\n");
    let mark = bench.mark();
    bench.run(MS(300));
    assert_eq!(
        refused(&client.response(unknown).unwrap()),
        Reason::UnknownAction
    );
    assert_eq!(refused(&client.response(args).unwrap()), Reason::BadRequest);
    assert!(
        client
            .responses()
            .iter()
            .any(|r| r.id.is_none() && refused(r) == Reason::BadRequest),
        "a line that is not a message is answered too"
    );
    assert!(
        !bench.frames_since(mark).iter().any(|f| f != ":GXAS#"),
        "nothing but the readings of the state went on the line"
    );
    // The connection is still good.
    let id = client.request(action::IDENTIFY);
    bench.run(MS(200));
    let versions: Versions =
        serde_json::from_value(accepted(&client.response(id).unwrap())).unwrap();
    assert_eq!(versions.version, "1.6.12");
}

#[test]
fn the_operations_of_142_read_the_closed_set() {
    let mut bench = identified();
    let mut client = bench.client();
    client.hello();
    let ids: Vec<u64> = [
        action::IDENTIFY,
        action::READ_STATE,
        action::READ_SITE,
        action::READ_SETTINGS,
        action::CHECK,
        action::READ_MODEL,
    ]
    .iter()
    .map(|a| client.request(a))
    .collect();
    let mark = bench.mark();
    bench.run(S(2));
    let r: Vec<_> = ids.iter().map(|id| client.response(*id).unwrap()).collect();

    let versions: Versions = serde_json::from_value(accepted(&r[0])).unwrap();
    assert_eq!(versions.product, "TeenAstro");
    let reading: MountReading = serde_json::from_value(accepted(&r[1])).unwrap();
    let judged = r[1].judged_on.unwrap();
    assert_eq!(reading.reading, judged.reading);
    assert_eq!(reading.read_at_ns, judged.at_ns);
    assert!(reading.status.at_home);
    let site: Site = serde_json::from_value(accepted(&r[2])).unwrap();
    assert_eq!(
        (site.latitude.as_str(), site.longitude.as_str()),
        ("+45*00:00", "+000*00:00")
    );
    let settings: cyclops_messages::liaison::Settings =
        serde_json::from_value(accepted(&r[3])).unwrap();
    assert!(!settings.refraction_goto && settings.encoder_sync_mode == 0);
    let check: CheckResult = serde_json::from_value(accepted(&r[4])).unwrap();
    assert_eq!(check.site.latitude_deg, 45.0);
    let model: Model = serde_json::from_value(accepted(&r[5])).unwrap();
    assert_eq!(model.stars, 0);
    assert_eq!(model.terms.len(), 3);

    // Each operation ran whole, one after the other, in the order asked (D2): its frames
    // together, between the readings of the state.
    let frames: Vec<String> = bench
        .frames_since(mark)
        .into_iter()
        .filter(|f| f != ":GXAS#")
        .collect();
    assert_eq!(
        frames,
        [
            ":GVP#", ":GVN#", ":Gtf#", ":Ggf#", ":GXrg#", ":GXrt#", ":GXEO#", ":GVP#", ":GVN#",
            ":GXrg#", ":GXrt#", ":GXEO#", ":Gtf#", ":Ggf#", ":GXAn#", ":GXAr#", ":GXAf#"
        ]
    );
    bench.assert_only_readings();
}

#[test]
fn a_request_out_of_session_is_refused_with_the_sessions_reason() {
    let board = altaz_board();
    let mut bench = Bench::new(&board);
    let mut client = bench.client();
    client.hello();
    board.power_off().unwrap();
    let searching = client.request(action::READ_STATE);
    bench.run(S(3));
    assert_eq!(
        refused(&client.response(searching).unwrap()),
        Reason::MountSearching
    );
    board.power_on().unwrap();
    bench.run_until_identified(S(10));
    board.cut_line(
        cyclops_fake_mount::Port::Shc,
        cyclops_fake_mount::Direction::FromBoard,
        true,
    );
    bench.run(S(2));
    assert!(matches!(bench.state().session, Session::Mute { .. }));
    let mute = client.request(action::READ_STATE);
    bench.run(S(3));
    assert_eq!(refused(&client.response(mute).unwrap()), Reason::MountMute);
}

/// Étude E10 § 6.3, A7: the wait of a request behind the work already on the line, measured and
/// published.
#[test]
fn the_wait_behind_the_line_is_measured_and_published() {
    let mut bench = identified();
    let mut client = bench.subscriber();
    let ids: Vec<u64> = (0..3).map(|_| client.request(action::CHECK)).collect();
    bench.run(S(2));
    let waits: Vec<u64> = ids
        .iter()
        .map(|id| client.response(*id).unwrap().waited_ns.unwrap())
        .collect();
    let ran = client.response(ids[0]).unwrap().ran_ns.unwrap();
    assert!(
        ran > 70_000_000,
        "seven exchanges, each after its ‹silence›: {ran}"
    );
    assert!(
        waits[1] >= ran,
        "the second waited for the first: {waits:?}"
    );
    assert!(waits[2] >= waits[1] + ran - 1_000_000, "{waits:?}");
    let (_, state) = client.states().pop().unwrap();
    assert_eq!(state.serialization.served, 3);
    assert_eq!(state.serialization.max_wait_ns, waits[2]);
    assert_eq!(state.serialization.last_wait_ns, Some(waits[2]));
    assert_eq!(
        state.serialization.total_wait_ns,
        waits.iter().sum::<u64>(),
        "the waits summed"
    );
}

/// Q2: events numbered; a subscriber that comes back asks « since n » and gets what it missed,
/// within the N kept, or is told of the gap.
#[test]
fn a_subscriber_that_comes_back_asks_since_n() {
    let board = altaz_board();
    let mut bench = Bench::with(
        &board,
        Setup {
            config: Config {
                events_kept: 4,
                ..Config::default()
            },
            ..Setup::default()
        },
    );
    let mut first = bench.client();
    first.hello();
    first.subscribe(false, true, None);
    bench.run_until_identified(S(5));
    bench.run(MS(100));
    let seen = first.events();
    assert!(seen.len() >= 6, "the opening says a few things: {seen:?}");
    assert!(seen.windows(2).all(|w| w[1].seq == w[0].seq + 1));
    drop(first);

    let last = bench.liaison.last_event();
    let mut back = bench.client();
    back.hello();
    back.subscribe(false, true, Some(last - 2));
    bench.run(MS(20));
    let replayed: Vec<u64> = back.events().iter().map(|e| e.seq).collect();
    assert_eq!(replayed, [last - 1, last]);

    let mut late = bench.client();
    late.hello();
    late.subscribe(false, true, Some(0));
    bench.run(MS(20));
    late.drain();
    let gap = late.received.iter().find_map(|m| match m {
        Message::Gap(g) => Some(g.clone()),
        _ => None,
    });
    let gap = gap.expect("told of the gap");
    assert_eq!((gap.since, gap.first_kept), (0, last - 3));
    assert_eq!(late.events().len(), 4);
}

/// § 9: a `since` past the last number — `u64::MAX` included — is the client's mistake, not a loss
/// of the liaison's: no event, no `gap`, and the liaison goes on serving it.
#[test]
fn a_since_past_the_last_number_gets_no_event_and_no_gap() {
    let board = altaz_board();
    let mut bench = Bench::with(
        &board,
        Setup {
            config: Config {
                events_kept: 4,
                ..Config::default()
            },
            ..Setup::default()
        },
    );
    bench.run_until_identified(S(5));
    bench.run(MS(100));
    let last = bench.liaison.last_event();
    assert!(last > 4, "events dropped already, a gap to fake: {last}");

    let mut clients = Vec::new();
    for since in [last + 1_000, u64::MAX] {
        let mut client = bench.client();
        client.hello();
        client.subscribe(false, true, Some(since));
        clients.push(client);
    }
    bench.run(MS(20));
    for client in &mut clients {
        client.drain();
        assert!(
            !client.received.iter().any(|m| matches!(m, Message::Gap(_))),
            "no gap: {:?}",
            client.received
        );
        assert!(client.events().is_empty(), "nothing replayed");
    }

    // The liaison still serves them: a request answered, its event published to both.
    let id = clients[1].request("no.such.action");
    bench.run(MS(20));
    let response = clients[1].response(id).expect("answered");
    assert_eq!(refused(&response), Reason::UnknownAction);
    for client in &mut clients {
        let refused: Vec<u64> = client
            .events()
            .iter()
            .filter(|e| e.kind == event::REFUSED)
            .map(|e| e.seq)
            .collect();
        assert!(
            refused.len() == 1 && refused[0] > last,
            "the refusal, live, numbered after {last}: {refused:?}"
        );
    }
}

/// « Publier n'attend jamais » : a subscriber that never reads loses messages, and neither the
/// liaison nor its other subscribers wait for it.
#[test]
fn a_slow_subscriber_never_blocks_the_liaison() {
    let board = altaz_board();
    let mut bench = Bench::with(
        &board,
        Setup {
            config: Config {
                // The soft limit holds one state (some 4 KiB since 2.4), not two.
                outbox: Limits {
                    soft: 8192,
                    hard: 65536,
                },
                ..Config::default()
            },
            supervisor: true,
            ..Setup::default()
        },
    );
    let supervisor = bench.supervisor();
    bench.run_until_identified(S(5));
    let mut slow = bench.client();
    slow.hello();
    slow.subscribe(true, true, None);
    let mut fast = bench.subscriber();
    let mut fast_states = Vec::new();
    let mut beats = Vec::new();
    for _ in 0..120 {
        bench.run(S(1));
        fast_states.extend(fast.states().into_iter().map(|(seq, _)| seq));
        fast.received.clear();
        beats.extend(heartbeats(&supervisor));
    }
    // Two minutes of the board, a state every 250 ms: the slow one's socket is long full.
    assert!(fast_states.len() >= 470, "{}", fast_states.len());
    assert!(
        fast_states.windows(2).all(|w| w[1] == w[0] + 1),
        "the fast subscriber lost nothing"
    );
    assert!(beats.len() >= 119, "{}", beats.len());
    assert!(beats.windows(2).all(|w| w[1].seq == w[0].seq + 1));
    assert!(
        beats
            .windows(2)
            .all(|w| w[1].at_ns - w[0].at_ns <= 1_010_000_000)
    );
    assert!(bench.state().mount.unwrap().age_ns < 300_000_000);
    // The slow one, reading at last, finds the latest states and the holes.
    for _ in 0..5 {
        slow.drain();
        bench.run(MS(300));
    }
    slow.drain();
    let states: Vec<u64> = slow.states().iter().map(|(seq, _)| *seq).collect();
    assert!(states.len() < fast_states.len());
    assert!(
        states.windows(2).any(|w| w[1] > w[0] + 1),
        "states were replaced"
    );
}

/// Q8: the heartbeat goes from the main loop; a loop that freezes stops it, and it comes back with
/// the loop.
#[test]
fn the_heartbeat_stops_when_the_loop_freezes() {
    let board = altaz_board();
    let mut bench = Bench::with(
        &board,
        Setup {
            supervisor: true,
            ..Setup::default()
        },
    );
    let supervisor = bench.supervisor();
    bench.run_until_identified(S(5));
    bench.run(S(5));
    let before = heartbeats(&supervisor);
    assert!(before.len() >= 5);
    assert!(before.windows(2).all(|w| w[1].seq == w[0].seq + 1));
    assert!(
        before
            .windows(2)
            .all(|w| w[1].at_ns - w[0].at_ns <= 1_010_000_000)
    );

    let frozen_at = board.now();
    bench.freeze(S(8)); // a read of the line that blocks 8 s
    let mut after = Vec::new();
    for _ in 0..12 {
        bench.run(S(1));
        after.extend(heartbeats(&supervisor));
    }
    let all: Vec<_> = before.iter().chain(after.iter()).collect();
    let gap = all
        .windows(2)
        .map(|w| w[1].at_ns - w[0].at_ns)
        .max()
        .unwrap();
    assert!(gap >= 8_000_000_000, "no heartbeat while frozen: {gap}");
    assert!(
        all.windows(2).all(|w| w[1].seq == w[0].seq + 1),
        "none lost: none sent"
    );
    let last = after.last().unwrap().at_ns;
    assert!(
        last >= (frozen_at + S(10)).as_nanos() as u64,
        "back with the loop"
    );
    let mut watcher = bench.subscriber();
    bench.run(S(1));
    assert!(
        watcher.events_of(event::LOOP_FROZE).is_empty(),
        "turning again"
    );
}

/// The major is `2` since the setting of the system's clock left the liaison (`2.0`, #310, § 10.7):
/// a client of `1.x` — here `1.2`, the last, which knew the rate offset — is closed at its
/// `hello`, and what it asks behind it reaches neither the liaison's operations nor the line.
#[test]
fn a_client_of_protocol_1_is_closed_at_its_hello() {
    let mut bench = identified();
    let mut old = bench.client();
    old.hello_as(Version { major: 1, minor: 2 });
    let mark = bench.mark();
    let set = old.request_with(
        action::SET_RATE_OFFSET,
        json!({ "ra_rate": 0.002, "dec_rate": 1.0 }),
    );
    bench.run(MS(500));
    old.drain();
    assert!(old.closed, "closed at its hello");
    let goodbye = old.received.iter().find_map(|m| match m {
        Message::Goodbye(g) => Some(g.clone()),
        _ => None,
    });
    let goodbye = goodbye.expect("told why");
    assert_eq!(goodbye.reason, Reason::IncompatibleVersion);
    assert!(
        goodbye.detail.contains(&PROTOCOL.to_string()),
        "{}",
        goodbye.detail
    );
    assert!(old.response(set).is_none(), "nothing answered behind it");
    assert!(
        !bench
            .frames_since(mark)
            .iter()
            .any(|f| f.starts_with(":SXR")),
        "nothing on the line"
    );

    // A client of 2.x is served the same action.
    let mut new = bench.client();
    new.hello();
    let set = new.request_with(
        action::SET_RATE_OFFSET,
        json!({ "ra_rate": 0.002, "dec_rate": 1.0 }),
    );
    bench.run(MS(500));
    accepted(&new.response(set).expect("answered"));
    assert!(
        bench
            .frames_since(mark)
            .iter()
            .any(|f| f.starts_with(":SXRr,"))
    );
}

// --- the paths that are not the nominal one (#252) ---------------------------------------------

/// The state's `clients` (§ 3.1, « les clients connectés »): the clients connected now, read as a
/// client reads it; one gone, one fewer.
#[test]
fn the_state_counts_the_clients_connected() {
    let mut bench = identified();
    let mut watcher = bench.subscriber();
    let mut a = bench.client();
    a.hello();
    let mut b = bench.client();
    b.hello();
    assert_eq!(bench.published(&mut watcher).clients, 3);
    drop(a);
    // A close reaches the liaison once no other process holds the descriptor: a board spawned by
    // a test beside this one holds a copy between its fork and its exec. Five seconds of real time.
    let real = std::time::Instant::now();
    while bench.published(&mut watcher).clients != 2 {
        assert!(real.elapsed() < S(5), "the client gone not seen");
        std::thread::sleep(MS(5));
    }
    b.drain();
}

/// § 2, the subscription: a client gets the states if it asked for them, the events if it asked
/// for them, nothing else.
#[test]
fn a_client_gets_only_what_it_subscribed_to() {
    let mut bench = identified();
    let mut events_only = bench.client();
    events_only.hello();
    events_only.subscribe(false, true, None);
    let mut states_only = bench.client();
    states_only.hello();
    states_only.subscribe(true, false, None);
    bench.run(MS(20));
    // An event: a request refused.
    let id = events_only.request("mount.nothing");
    bench.run(S(1));
    assert!(events_only.response(id).is_some());
    assert!(
        !events_only.events_of(event::REFUSED).is_empty(),
        "the refusal said to who asked for the events"
    );
    assert!(events_only.states().is_empty(), "no state unasked for");
    assert!(states_only.states().len() >= 3, "the states every 250 ms");
    assert!(states_only.events().is_empty(), "no event unasked for");
}

/// § 2: after an incompatible `hello` the liaison says goodbye and closes; a line that came in
/// the same write behind it is not read — the goodbye is all that comes back.
#[test]
fn an_incompatible_hello_closes_before_the_line_behind_it() {
    let mut bench = identified();
    let mut old = bench.client();
    let hello = Message::Hello(cyclops_messages::Hello {
        protocol: Version { major: 1, minor: 2 },
        peer: "test".into(),
        software: "0".into(),
        instance: None,
        actions: Vec::new(),
    });
    let request = Message::Request(cyclops_messages::Request {
        id: 7,
        action: action::IDENTIFY.into(),
        args: serde_json::Value::Null,
    });
    old.send_raw(&[hello.to_line(), request.to_line()].concat());
    bench.run(MS(200));
    old.drain();
    assert!(old.closed);
    assert!(
        old.received
            .iter()
            .any(|m| matches!(m, Message::Goodbye(_)))
    );
    assert!(
        !old.received
            .iter()
            .any(|m| matches!(m, Message::Response(_))),
        "{:?}",
        old.received
    );
}

/// What a client may not send is refused `bad_request`, the detail naming its kind.
#[test]
fn a_message_a_client_does_not_send_is_refused_by_its_kind() {
    use cyclops_messages::{Event, Gap, Goodbye, Heartbeat, Outcome, Response, State};
    let mut bench = identified();
    let mut client = bench.client();
    client.hello();
    let messages = [
        (
            "response",
            Message::Response(Response {
                id: Some(1),
                outcome: Outcome::Accepted {
                    result: serde_json::Value::Null,
                },
                waited_ns: None,
                ran_ns: None,
                judged_on: None,
            }),
        ),
        (
            "state",
            Message::State(State {
                publisher: "test".into(),
                seq: 1,
                at_ns: 0,
                body: json!({}),
            }),
        ),
        (
            "event",
            Message::Event(Event {
                publisher: "test".into(),
                seq: 1,
                at_ns: 0,
                kind: "x".into(),
                body: json!({}),
            }),
        ),
        (
            "gap",
            Message::Gap(Gap {
                publisher: "test".into(),
                since: 0,
                first_kept: 1,
            }),
        ),
        (
            "goodbye",
            Message::Goodbye(Goodbye {
                reason: Reason::BadRequest,
                detail: String::new(),
            }),
        ),
        (
            "heartbeat",
            Message::Heartbeat(Heartbeat {
                publisher: "test".into(),
                pid: 1,
                seq: 1,
                at_ns: 0,
                period_ns: 1,
            }),
        ),
    ];
    for (kind, message) in messages {
        client.received.clear();
        client.send(&message);
        bench.run(MS(50));
        let responses = client.responses();
        assert_eq!(responses.len(), 1, "{kind}: {responses:?}");
        match &responses[0].outcome {
            cyclops_messages::Outcome::Refused { reason, detail } => {
                assert_eq!(*reason, Reason::BadRequest);
                assert_eq!(detail, &format!("a client does not send a {kind}"));
            }
            other => panic!("{kind}: {other:?}"),
        }
    }
}

// --- the loop, the queue and the cadences (#252) -----------------------------------------------

/// A request line, as a client writes it.
fn request_line(id: u64, action: &str) -> Vec<u8> {
    Message::Request(cyclops_messages::Request {
        id,
        action: action.into(),
        args: serde_json::Value::Null,
    })
    .to_line()
}

/// E3, bounded resources (§ 4.3, « 32 requêtes attendent déjà »): ‹queue› requests may wait for
/// the line; the next is refused `queue_full`, at once. And `serialization.queued` is the number
/// waiting, as the subscriber reads it while they are served one after the other.
#[test]
fn the_queue_is_bounded_and_its_length_published() {
    let mut bench = identified();
    let mut watcher = bench.subscriber();
    let mut client = bench.client();
    client.hello();
    bench.run(MS(20));
    let queue = Config::default().queue;
    // All in the socket before the liaison's next turn, which reads them at once; the watcher's
    // subscription has it publish in that same turn.
    watcher.subscribe(true, true, None);
    let ids: Vec<u64> = (0..queue as u64 + 2)
        .map(|_| client.request(action::READ_STATE))
        .collect();
    let mut seen = Vec::new();
    for _ in 0..60 {
        bench.run(MS(50));
        seen.extend(
            watcher
                .states()
                .into_iter()
                .map(|(_, s)| s.serialization.queued),
        );
        watcher.received.clear();
    }
    let full: Vec<u64> = ids
        .iter()
        .copied()
        .filter(|id| {
            let r = client.response(*id).expect("every request answered");
            matches!(&r.outcome, cyclops_messages::Outcome::Refused { reason: Reason::QueueFull, detail } if *detail == format!("{queue} requests wait already"))
        })
        .collect();
    assert_eq!(full, ids[queue..], "the two beyond the bound");
    for id in &ids[..queue] {
        accepted(&client.response(*id).unwrap());
    }
    assert_eq!(seen.iter().max().copied(), Some(queue as u32), "{seen:?}");
    assert!(
        seen.iter().any(|q| *q > 0 && *q < queue as u32 - 1),
        "the length as they are served: {seen:?}"
    );
    assert_eq!(seen.last(), Some(&0));
}

/// The socket contract § 6, « publication 250 ms »: a fixed cadence, not one that slides by the
/// lateness of each turn. A loop that serves its socket every 40 ms, a state every 100 ms: each
/// publication is late by up to 40 ms, and the next is still due 100 ms after the last was due —
/// a hundred in ten seconds, not one per 100 ms plus the lateness.
#[test]
fn the_publication_keeps_its_cadence() {
    let board = altaz_board();
    let mut bench = Bench::with(
        &board,
        Setup {
            config: Config {
                service: MS(40),
                publish: MS(100),
                ..Config::default()
            },
            ..Setup::default()
        },
    );
    bench.run_until_identified(S(5));
    let mut watcher = bench.subscriber();
    let first = watcher.states().last().map(|(seq, _)| *seq).unwrap_or(0);
    for _ in 0..20 {
        bench.run(MS(500));
        watcher.drain();
    }
    let last = watcher.states().last().unwrap().0;
    let published = last - first;
    assert!(
        (98..=102).contains(&published),
        "ten seconds at 100 ms: {published} publications"
    );
}

/// `Liaison::run`, the binary's loop, on a clock young as the Pi's just after boot (the board's
/// virtual clock here, a few seconds): it runs, opens the session, publishes it. The test stops
/// it by making its line's clock panic.
#[test]
fn the_binarys_loop_runs_on_a_young_clock() {
    use cyclops_fake_mount::{Link, Port};
    use cyclops_liaison::{Liaison, Paths, Wire};
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};

    struct Stoppable {
        link: Link,
        stop: Arc<AtomicBool>,
    }
    impl Wire for Stoppable {
        fn now(&self) -> Duration {
            assert!(!self.stop.load(Ordering::SeqCst), "stopped by the test");
            self.link.now()
        }
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<()> {
            std::io::Write::write_all(&mut self.link, bytes)
        }
        fn read(&mut self, until: Duration) -> std::io::Result<Vec<u8>> {
            let now = self.link.now();
            if until <= now {
                return Ok(self.link.read_now());
            }
            self.link.set_read_timeout(until - now);
            let mut buf = [0u8; 256];
            match std::io::Read::read(&mut self.link, &mut buf) {
                Ok(n) => Ok(buf[..n].to_vec()),
                Err(e) if e.kind() == std::io::ErrorKind::TimedOut => Ok(Vec::new()),
                Err(e) => Err(e),
            }
        }
        fn sleep_until(&mut self, until: Duration) {
            let now = self.link.now();
            let _ = self.link.sleep(until.saturating_sub(now));
        }
        fn describe(&self) -> String {
            "fake mount, stoppable".into()
        }
    }

    let board = altaz_board();
    assert!(board.now() < S(3600), "a clock under an hour");
    let dir = temp_dir("run");
    let paths = Paths {
        socket: dir.join("liaison.sock"),
        supervisor: None,
        time_origin: None,
        relay: None,
        rate_offset_mark: None,
    };
    let stop = Arc::new(AtomicBool::new(false));
    let wire = Stoppable {
        link: board.link(Port::Shc),
        stop: Arc::clone(&stop),
    };
    let mut liaison =
        Liaison::new(Config::default(), wire, PiClock::new(&board, 0.0), &paths).unwrap();
    let mut client = Client::connect(&paths.socket);
    client.hello();
    client.subscribe(true, false, None);
    let looping = std::thread::spawn(move || liaison.run());
    let real = std::time::Instant::now();
    loop {
        assert!(
            !looping.is_finished(),
            "the loop ended: {:?}",
            looping
                .join()
                .err()
                .and_then(|p| p.downcast_ref::<String>().cloned())
        );
        if client
            .states()
            .iter()
            .any(|(_, s)| matches!(s.session, Session::Identified { .. }))
        {
            break;
        }
        assert!(
            real.elapsed() < S(10),
            "no session published within 10 s of real time"
        );
        std::thread::sleep(MS(5));
    }
    stop.store(true, Ordering::SeqCst);
    let (done, ended) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = done.send(looping.join().is_err());
    });
    assert_eq!(
        ended.recv_timeout(S(10)),
        Ok(true),
        "the loop stopped by its clock"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// Étude E10 § 6.3, A7, with the contract's ‹tranche de service› (§ 6): a request that comes while
/// the loop waits, the line quiet, starts within a slice — it does not wait for the next reading
/// of the state. It is written to the socket from inside the loop's wait, 60 to 150 ms after the
/// last reading, 100 ms or more before the next.
#[test]
fn a_request_to_an_idle_loop_starts_within_a_slice() {
    use std::io::Write;
    let mut bench = identified();
    let mut client = bench.client();
    client.hello();
    bench.run(S(1));
    let mut stream = client.stream();
    bench.on_quiet_read(MS(60), MS(150), move || {
        stream
            .write_all(&request_line(41, action::IDENTIFY))
            .unwrap();
    });
    bench.run(S(1));
    let r = client.response(41).expect("answered");
    accepted(&r);
    let waited = r.waited_ns.unwrap();
    assert!(
        waited <= Config::default().service.as_nanos() as u64,
        "waited {waited} ns"
    );
}

/// The settings and the site read again say when (CT § 0, garde « réglages »: read again, and
/// when), as the subscriber reads them.
#[test]
fn the_settings_and_the_site_read_again_say_when() {
    let mut bench = identified();
    let mut client = bench.subscriber();
    let opening = bench.published(&mut client);
    let (settings_at, site_at) = (
        opening.settings.unwrap().read_at_ns,
        opening.site.unwrap().read_at_ns,
    );
    bench.run(S(2));
    let asked = bench.board.now().as_nanos() as u64;
    let a = client.request(action::READ_SETTINGS);
    let b = client.request(action::READ_SITE);
    bench.run(MS(500));
    accepted(&client.response(a).unwrap());
    accepted(&client.response(b).unwrap());
    let state = bench.published(&mut client);
    let (settings, site) = (state.settings.unwrap(), state.site.unwrap());
    for at in [settings.read_at_ns, site.read_at_ns] {
        assert!(
            at > settings_at.max(site_at) && at >= asked,
            "{at} vs {asked}"
        );
        assert!(at < asked + 500_000_000, "{at} vs {asked}");
    }
}
