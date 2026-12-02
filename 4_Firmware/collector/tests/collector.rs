// SOURCE: cyclops — 4_Firmware/collector/tests/collector.rs, the collector against a liaison played
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! The collector's binary against a test server that speaks the liaison's socket contract
//! (`7_Docs/contrat-socket-liaison.md`) with the types of `cyclops-messages`, its files read back
//! by `cyclops_record::Reader`. A played liaison, not the real one against the fake mount: the
//! cases to prove — event numbers skipped, states replaced, a `gap`, a new run, a line the writer
//! refuses — are scripted here byte for byte, where the real liaison makes them only under load
//! or at a restart, at moments a test does not choose.

mod common;

use std::io::Write;
use std::os::unix::net::UnixDatagram;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use common::*;
use cyclops_collector::files::file_name;
use cyclops_collector::{
    BOOT, Collector, Config, Fatal, Free, SOURCE_COLLECTOR, SOURCE_EVENT, SOURCE_LIAISON,
    SOURCE_STATE, Space, boottime_ns, hole,
};
use cyclops_messages::{Heartbeat, Hello, Message, PROTOCOL, Subscribe, Version};
use cyclops_record::End;
use serde_json::json;

/// The records of a source, as (payload, date, number).
fn lines(records: &[Rec], source: &str) -> Vec<(Vec<u8>, u64, u64)> {
    of(records, source)
        .into_iter()
        .map(|r| (r.payload.clone(), r.time_ns, r.seq))
        .collect()
}

/// What a message's record must be: its line, its date, its number.
fn expected(line: Vec<u8>, message: &Message) -> (Vec<u8>, u64, u64) {
    let (at_ns, seq) = date(message);
    (line, at_ns, seq)
}

/// Sends `message`, and returns what its record must be.
fn sent(client: &mut Client, message: Message) -> (Vec<u8>, u64, u64) {
    let line = client.send(&message);
    expected(line, &message)
}

/// The kinds of the collector's holes: its records but the `boot` each file starts with.
fn kinds(records: &[Rec]) -> Vec<String> {
    of(records, SOURCE_COLLECTOR)
        .iter()
        .filter(|r| r.kind != BOOT)
        .map(|r| r.kind.clone())
        .collect()
}

/// A session played and read back: every line at the byte, without its `\n`, with its date and
/// its number; the lines without either in the collector's numbering; no hole but the cut.
#[test]
fn a_scripted_session_is_read_back_line_for_line() {
    let scratch = Scratch::new("roundtrip");
    let liaison = Liaison::bind(&scratch);
    let mut collector = Process::start(&scratch, &[]);
    let mut client = liaison.accept();
    let (hello, subscribe) = client.hello(boottime_ns());
    assert_eq!(
        subscribe,
        Subscribe {
            states: true,
            events: true,
            since: None
        },
        "a first connection asks no `since`"
    );

    let t = boottime_ns();
    let mut states = vec![sent(&mut client, state(1, t))];
    let mut events = vec![sent(&mut client, event(1, t + 1))];
    // Written by hand: spaces, escapes, a letter outside ASCII, a number serde would write
    // otherwise (1.50) — kept as they came, never encoded again.
    let odd = format!(
        "{{ \"type\" : \"state\",\"publisher\":\"liaison\", \"seq\":2,\"at_ns\":{},\
         \"body\":{{\"note\":\"é \\u00e9 \\\"q\\\"\",\"x\":1.50}} }}",
        t + 2
    );
    client.send_raw(odd.as_bytes());
    states.push((odd.into_bytes(), t + 2, 2));
    events.push(sent(&mut client, event(2, t + 3)));
    events.push(sent(&mut client, event(3, t + 3))); // the same date: allowed
    states.push(sent(&mut client, state(3, t + 4)));
    let unknown = br#"{"type":"teleport","to":"Vega"}"#;
    client.send_raw(unknown);
    let not_a_message = b"not a message {";
    client.send_raw(not_a_message);
    drop(client);

    wait_for(&scratch.records(), "the cut of the connection", |r| {
        !holes(r, hole::DISCONNECTED).is_empty()
    });
    collector.kill();
    let (records, ends) = read(&files(&scratch.records()));
    assert_eq!(ends, [End::Complete]);
    // The boot's identity, the kernel's own by default, the collector's first record.
    let kernel = std::fs::read_to_string("/proc/sys/kernel/random/boot_id").unwrap();
    assert_eq!(boot_of(&files(&scratch.records())[0]), kernel.trim_end());
    assert_eq!(lines(&records, SOURCE_STATE), states);
    assert_eq!(lines(&records, SOURCE_EVENT), events);
    let liaison_lines = of(&records, SOURCE_LIAISON);
    assert_eq!(liaison_lines.len(), 3);
    assert_eq!(
        (liaison_lines[0].kind.as_str(), liaison_lines[0].seq),
        ("hello", 1)
    );
    assert_eq!(liaison_lines[0].payload, hello);
    assert_eq!(
        (liaison_lines[1].kind.as_str(), liaison_lines[1].seq),
        ("unknown", 2)
    );
    assert_eq!(liaison_lines[1].payload, unknown);
    assert_eq!(
        (liaison_lines[2].kind.as_str(), liaison_lines[2].seq),
        ("malformed", 3)
    );
    assert_eq!(liaison_lines[2].payload, not_a_message);
    for r in of(&records, SOURCE_STATE) {
        assert_eq!(r.kind, "state");
    }
    for r in of(&records, SOURCE_EVENT) {
        assert_eq!(r.kind, "event");
    }
    assert_eq!(kinds(&records), [hole::DISCONNECTED], "no other hole");
    let cut = holes(&records, hole::DISCONNECTED)[0].body();
    assert_eq!(cut["last_event"], 3);
    assert_eq!(cut["partial_bytes"], 0);
}

/// The liaison drops events for a slow subscriber and replaces its states (contract § 3.3): the
/// events missing are a hole with their numbers, the states skipped are none.
#[test]
fn a_slow_subscriber_s_lost_events_are_a_hole_its_replaced_states_are_not() {
    let scratch = Scratch::new("slow");
    let liaison = Liaison::bind(&scratch);
    let mut collector = Process::start(&scratch, &[]);
    let mut client = liaison.accept();
    client.hello(boottime_ns());

    let mut states = Vec::new();
    let mut events = Vec::new();
    // Events from 3: the first two were published before the subscription.
    let script: [(&str, u64); 11] = [
        ("e", 3),
        ("s", 10),
        ("e", 4),
        ("e", 5),
        ("s", 11),
        ("e", 9),
        ("s", 14),
        ("e", 10),
        ("s", 20),
        ("e", 14),
        ("s", 21),
    ];
    for (what, seq) in script {
        let t = boottime_ns();
        match what {
            "e" => events.push(sent(&mut client, event(seq, t))),
            _ => states.push(sent(&mut client, state(seq, t))),
        }
    }
    drop(client);
    wait_for(&scratch.records(), "the cut of the connection", |r| {
        !holes(r, hole::DISCONNECTED).is_empty()
    });
    collector.kill();
    let (records, _) = read(&files(&scratch.records()));
    assert_eq!(lines(&records, SOURCE_STATE), states);
    assert_eq!(lines(&records, SOURCE_EVENT), events);
    let gaps: Vec<(u64, u64)> = holes(&records, hole::EVENT_GAP)
        .iter()
        .map(|h| {
            let b = h.body();
            (b["first"].as_u64().unwrap(), b["last"].as_u64().unwrap())
        })
        .collect();
    assert_eq!(gaps, [(1, 2), (6, 8), (11, 13)]);
    assert_eq!(
        kinds(&records),
        [
            hole::EVENT_GAP,
            hole::EVENT_GAP,
            hole::EVENT_GAP,
            hole::DISCONNECTED
        ],
        "the states skipped are no hole"
    );
    // Each hole dated at its detection: the arrival of the event that shows it.
    let date_of = |seq: u64| {
        of(&records, SOURCE_EVENT)
            .into_iter()
            .find(|r| r.seq == seq)
            .unwrap()
            .time_ns
    };
    for (gap, revealed_by) in holes(&records, hole::EVENT_GAP).iter().zip([3, 9, 14]) {
        assert!(gap.time_ns >= date_of(revealed_by));
    }
}

/// A line longer than the framing's limit (1 MiB) is skipped whole and written as a hole, with its
/// first bytes; the line after it is read.
#[test]
fn a_line_too_long_is_a_hole_and_the_next_one_is_read() {
    let scratch = Scratch::new("too-long");
    let liaison = Liaison::bind(&scratch);
    let mut collector = Process::start(&scratch, &[]);
    let mut client = liaison.accept();
    client.hello(boottime_ns());
    let pad = "w".repeat(cyclops_messages::framing::MAX_LINE);
    client.send(&state_with(1, boottime_ns(), json!({ "pad": pad })));
    let next = sent(&mut client, state(2, boottime_ns()));
    drop(client);
    wait_for(&scratch.records(), "the cut of the connection", |r| {
        !holes(r, hole::DISCONNECTED).is_empty()
    });
    collector.kill();
    let (records, _) = read(&files(&scratch.records()));
    assert_eq!(lines(&records, SOURCE_STATE), [next]);
    let skipped = holes(&records, hole::LINE_TOO_LONG);
    assert_eq!(skipped.len(), 1);
    let body = skipped[0].body();
    assert!(
        body["head"]
            .as_str()
            .unwrap()
            .starts_with(r#"{"type":"state""#)
    );
    assert_eq!(body["limit"], cyclops_messages::framing::MAX_LINE);
}

/// A message whose date goes back, or whose number does not go forward, for its source, is
/// neither forced nor lost: counted, and written as a hole that carries its line.
#[test]
fn a_message_the_writer_refuses_is_a_hole_that_carries_its_line() {
    let scratch = Scratch::new("refused");
    let liaison = Liaison::bind(&scratch);
    let mut collector = Process::start(&scratch, &[]);
    let mut client = liaison.accept();
    client.hello(boottime_ns());

    let t = boottime_ns();
    let first = sent(&mut client, state(1, t + 10));
    let second = sent(&mut client, state(2, t + 11));
    let back = client.send(&state(2, t + 9)); // its date goes back
    let again = client.send(&state(2, t + 12)); // its number does not go forward
    let event_ok = sent(&mut client, event(1, t + 20));
    let event_back = client.send(&event(2, t + 19)); // its date goes back
    let event_next = sent(&mut client, event(3, t + 21));
    drop(client);
    wait_for(&scratch.records(), "the cut of the connection", |r| {
        !holes(r, hole::DISCONNECTED).is_empty()
    });
    collector.kill();
    let (records, _) = read(&files(&scratch.records()));
    assert_eq!(lines(&records, SOURCE_STATE), [first, second]);
    assert_eq!(lines(&records, SOURCE_EVENT), [event_ok, event_next]);
    let refused: Vec<_> = holes(&records, hole::REFUSED)
        .iter()
        .map(|h| h.body())
        .collect();
    assert_eq!(refused.len(), 3);
    for (i, (body, line, source, seq)) in [
        (&refused[0], &back, SOURCE_STATE, 2),
        (&refused[1], &again, SOURCE_STATE, 2),
        (&refused[2], &event_back, SOURCE_EVENT, 2),
    ]
    .into_iter()
    .enumerate()
    {
        assert_eq!(body["line"].as_str().unwrap().as_bytes(), &line[..]);
        assert_eq!(body["source"], source);
        assert_eq!(body["seq"], seq);
        assert_eq!(body["refused"], i as u64 + 1, "counted");
    }
    assert!(
        refused[0]["error"]
            .as_str()
            .unwrap()
            .contains("before the last")
    );
    assert!(refused[1]["error"].as_str().unwrap().contains("not after"));
    assert!(
        holes(&records, hole::EVENT_GAP).is_empty(),
        "a refused event was received: no hole in the numbers"
    );
}

/// Killed (`SIGKILL`) while it writes: its file reads up to its last whole record, every one of
/// them a line it was sent.
#[test]
fn killed_while_writing_its_file_reads_to_the_last_whole_record() {
    let scratch = Scratch::new("killed");
    let liaison = Liaison::bind(&scratch);
    let mut collector = Process::start(&scratch, &[]);
    let mut client = liaison.accept();
    client.hello(boottime_ns());
    let t = boottime_ns();
    let pad = "x".repeat(200_000);
    let message = move |seq: u64| state_with(seq, t + seq, json!({ "pad": pad }));
    let script = message.clone();
    let writer = std::thread::spawn(move || {
        let deadline = Instant::now() + DEADLINE;
        for seq in 1..=2_000 {
            let line = script(seq).to_line();
            if Instant::now() > deadline
                || std::io::Write::write_all(&mut client.stream, &line).is_err()
            {
                break;
            }
        }
    });
    wait_for(&scratch.records(), "twenty states", |r| {
        of(r, SOURCE_STATE).len() >= 20
    });
    collector.kill();
    writer.join().unwrap();

    let (records, ends) = read(&files(&scratch.records()));
    assert!(
        matches!(ends[..], [End::Complete | End::Torn { .. }]),
        "{ends:?}"
    );
    eprintln!("killed: the file ends {:?}", ends[0]);
    let states = of(&records, SOURCE_STATE);
    assert!(states.len() >= 20);
    for (i, r) in states.iter().enumerate() {
        let seq = i as u64 + 1;
        let mut line = message(seq).to_line();
        line.pop();
        assert_eq!((r.seq, r.time_ns), (seq, t + seq));
        assert!(r.payload == line, "state {seq} is its line");
    }
}

/// The socket cut, then back: the same run of the liaison is asked `since` the last event; what
/// it still keeps comes back with no hole, what it no longer keeps is its `gap`, written at its
/// place among the events.
#[test]
fn a_socket_cut_and_back_asks_since_the_last_event() {
    let scratch = Scratch::new("since");
    let liaison = Liaison::bind(&scratch);
    let mut collector = Process::start(&scratch, &[]);
    let instance = boottime_ns();
    let mut events = Vec::new();

    let mut client = liaison.accept();
    client.hello(instance);
    for seq in 1..=5 {
        events.push(sent(&mut client, event(seq, boottime_ns())));
    }
    sent(&mut client, state(1, boottime_ns()));
    drop(client);

    // Back: the liaison still keeps 6 to 8.
    let mut client = liaison.accept();
    let (_, subscribe) = client.hello(instance);
    assert_eq!(subscribe.since, Some(5));
    for seq in 6..=8 {
        events.push(sent(&mut client, event(seq, boottime_ns())));
    }
    sent(&mut client, state(7, boottime_ns()));
    drop(client);

    // Back again: it no longer keeps 9 to 11.
    let mut client = liaison.accept();
    let (_, subscribe) = client.hello(instance);
    assert_eq!(subscribe.since, Some(8));
    let gap_line = client.send(&gap(8, 12));
    for seq in 12..=13 {
        events.push(sent(&mut client, event(seq, boottime_ns())));
    }
    drop(client);

    wait_for(&scratch.records(), "three cuts", |r| {
        holes(r, hole::DISCONNECTED).len() == 3
    });
    collector.kill();
    let paths = files(&scratch.records());
    assert_eq!(paths.len(), 1, "the same run of the liaison: the same file");
    let (records, _) = read(&paths);
    assert_eq!(lines(&records, SOURCE_EVENT), events);
    assert!(holes(&records, hole::EVENT_GAP).is_empty());
    let back: Vec<_> = holes(&records, hole::RECONNECTED)
        .iter()
        .map(|h| h.body()["since"].as_u64().unwrap())
        .collect();
    assert_eq!(back, [5, 8]);
    let gaps = holes(&records, hole::GAP);
    assert_eq!(gaps.len(), 1, "the second return lost nothing");
    assert_eq!(
        (
            gaps[0].body()["first"].as_u64(),
            gaps[0].body()["last"].as_u64()
        ),
        (Some(9), Some(11))
    );
    let gap_record = of(&records, SOURCE_LIAISON)
        .into_iter()
        .find(|r| r.kind == "gap")
        .expect("the gap's line");
    assert_eq!(gap_record.payload, gap_line);
    // At its place: received in answer to the second `since`, dated at its reception — after the
    // return it answers, before the cut that follows; its numbers between 8 and 12.
    let returns = holes(&records, hole::RECONNECTED);
    let cuts = holes(&records, hole::DISCONNECTED);
    assert!(gap_record.time_ns >= returns[1].time_ns);
    assert!(gaps[0].time_ns >= gap_record.time_ns);
    assert!(gaps[0].time_ns <= cuts[2].time_ns);
}

/// Another run of the liaison (another `instance`): a new file, which says it; the old one
/// complete.
#[test]
fn a_new_run_of_the_liaison_opens_a_new_file_and_the_old_one_is_complete() {
    let scratch = Scratch::new("instance");
    let liaison = Liaison::bind(&scratch);
    let mut collector = Process::start(&scratch, &[]);
    let first = boottime_ns();

    let mut client = liaison.accept();
    client.hello(first);
    let old_events: Vec<_> = (1..=3)
        .map(|seq| sent(&mut client, event(seq, boottime_ns())))
        .collect();
    let old_states = vec![sent(&mut client, state(1, boottime_ns()))];
    drop(client);

    let second = boottime_ns();
    let mut client = liaison.accept();
    let (hello, subscribe) = client.hello(second);
    assert_eq!(subscribe.since, None, "another run: no `since`");
    let new_events: Vec<_> = (1..=2)
        .map(|seq| sent(&mut client, event(seq, boottime_ns())))
        .collect();
    let new_states = vec![sent(&mut client, state(1, boottime_ns()))];
    drop(client);

    wait_for(&scratch.records(), "the second cut", |r| {
        holes(r, hole::DISCONNECTED).len() == 2
    });
    collector.kill();
    let paths = files(&scratch.records());
    assert_eq!(paths.len(), 2);

    let (old, ends) = read(&paths[..1]);
    assert_eq!(ends, [End::Complete]);
    assert_eq!(lines(&old, SOURCE_EVENT), old_events);
    assert_eq!(lines(&old, SOURCE_STATE), old_states);
    assert_eq!(kinds(&old), [hole::DISCONNECTED]);

    let (new, _) = read(&paths[1..]);
    assert_eq!(lines(&new, SOURCE_EVENT), new_events);
    assert_eq!(lines(&new, SOURCE_STATE), new_states);
    assert_eq!(of(&new, SOURCE_LIAISON)[0].payload, hello);
    assert_eq!(kinds(&new), [hole::NEW_INSTANCE, hole::DISCONNECTED]);
    let said = holes(&new, hole::NEW_INSTANCE)[0].body();
    assert_eq!(said["previous"], first);
    assert_eq!(said["last_event"], 3);
    assert_eq!(said["instance"], second);

    let (all, _) = read(&paths);
    assert_eq!(of(&all, SOURCE_EVENT).len(), 5, "the session reads whole");
}

/// A liaison of another major version: its `hello` and the hole recorded, no subscription —
/// the collector neither asks nor tries again in a loop; it waits connected for the next run.
#[test]
fn a_liaison_of_another_major_version_is_a_hole_and_no_subscription() {
    let scratch = Scratch::new("version");
    let liaison = Liaison::bind(&scratch);
    let mut collector = Process::start(&scratch, &[]);
    let mut client = liaison.accept();
    let protocol = Version {
        major: PROTOCOL.major + 1,
        minor: 0,
    };
    let hello = client.send(&Message::Hello(Hello {
        protocol,
        peer: "liaison".into(),
        software: "test".into(),
        instance: Some(boottime_ns()),
        actions: Vec::new(),
    }));
    let records = wait_for(&scratch.records(), "the hole of the version", |r| {
        !holes(r, hole::INCOMPATIBLE).is_empty()
    });
    client
        .stream
        .set_read_timeout(Some(Duration::from_millis(300)))
        .unwrap();
    let mut buf = [0u8; 64];
    let read = std::io::Read::read(&mut client.stream, &mut buf);
    assert!(
        matches!(&read, Err(e) if e.kind() == std::io::ErrorKind::WouldBlock),
        "the collector said nothing: {read:?}"
    );
    collector.kill();
    assert_eq!(of(&records, SOURCE_LIAISON)[0].payload, hello);
    let body = holes(&records, hole::INCOMPATIBLE)[0].body();
    assert_eq!(body["liaison"], protocol.to_string());
    assert_eq!(body["collector"], PROTOCOL.to_string());
}

/// The collector under a file size limit (`ulimit -f`, `SIGXFSZ` ignored): a write fails with
/// `EFBIG` and poisons the writer.
fn under_a_file_size_limit(scratch: &Scratch) -> Process {
    let mut command = Command::new("sh");
    command
        .arg("-c")
        .arg("trap '' XFSZ; ulimit -f 16 && exec \"$0\" \"$@\"")
        .arg(env!("CARGO_BIN_EXE_cyclops-collector"))
        .arg("--dir")
        .arg(scratch.records())
        .arg("--socket")
        .arg(scratch.socket());
    Process::spawn(command)
}

/// An I/O error poisons the file's writer: the collector goes on in a new file, which says what
/// the old one may have lost, and the record that failed is written there.
#[test]
fn an_io_error_opens_a_new_file_and_the_record_goes_on() {
    let scratch = Scratch::new("io");
    let liaison = Liaison::bind(&scratch);
    let mut collector = under_a_file_size_limit(&scratch);
    let mut client = liaison.accept();
    client.hello(boottime_ns());
    let pad = "y".repeat(500);
    let states: Vec<_> = (1..=80)
        .map(|seq| {
            sent(
                &mut client,
                state_with(seq, boottime_ns(), json!({ "pad": pad })),
            )
        })
        .collect();
    wait_for(&scratch.records(), "the 80 states", |r| {
        of(r, SOURCE_STATE).len() == 80
    });
    collector.kill();

    let paths = files(&scratch.records());
    assert!(paths.len() >= 2, "{paths:?}");
    let (records, ends) = read(&paths);
    assert!(
        ends.iter()
            .all(|e| matches!(e, End::Complete | End::Torn { .. })),
        "{ends:?}"
    );
    assert_eq!(lines(&records, SOURCE_STATE), states, "each state once");
    // Each new file says why it is: the I/O error of the one before it.
    assert!(holes(&read(&paths[..1]).0, hole::IO_ERROR).is_empty());
    for pair in paths.windows(2) {
        let (records, _) = read(&pair[1..]);
        let losses = holes(&records, hole::IO_ERROR);
        assert_eq!(losses.len(), 1, "{:?}", pair[1]);
        let body = losses[0].body();
        assert_eq!(
            body["file"].as_str().unwrap(),
            pair[0].file_name().unwrap().to_str().unwrap()
        );
        assert!(body["error"].as_str().unwrap().contains("i/o"));
    }
}

/// An I/O error, and no new file possible (its directory removed): the collector says so on its
/// standard error and exits with a non-zero status — no loop, no block.
#[test]
fn an_io_error_with_no_new_file_possible_ends_the_collector_named() {
    let scratch = Scratch::new("fatal");
    let liaison = Liaison::bind(&scratch);
    let mut collector = under_a_file_size_limit(&scratch);
    let mut client = liaison.accept();
    client.hello(boottime_ns());
    sent(&mut client, state(1, boottime_ns()));
    wait_for(&scratch.records(), "a first state", |r| {
        of(r, SOURCE_STATE).len() == 1
    });
    std::fs::remove_dir_all(scratch.records()).unwrap();

    let pad = "z".repeat(500);
    let writer = std::thread::spawn(move || {
        for seq in 2..=200 {
            let line = state_with(seq, boottime_ns(), json!({ "pad": pad })).to_line();
            if std::io::Write::write_all(&mut client.stream, &line).is_err() {
                break;
            }
        }
    });
    let status = collector.wait_exit();
    writer.join().unwrap();
    assert!(!status.success(), "{status:?}");
    let stderr = collector.stderr();
    assert!(stderr.contains("cannot open a new file"), "{stderr}");
}

/// Files change before a record would take one past the size given, and the session reads back
/// whole through `Reader::open`; a file already there under a name of the schema is never written.
#[test]
fn files_change_at_the_size_given_and_the_session_reads_back_whole() {
    let scratch = Scratch::new("sizes");
    let foreign = scratch
        .records()
        .join(cyclops_collector::files::file_name(7, 1));
    std::fs::write(&foreign, b"not the collector's").unwrap();
    let liaison = Liaison::bind(&scratch);
    let mut collector = Process::start(&scratch, &["--max-file-bytes", "4096"]);
    let mut client = liaison.accept();
    client.hello(boottime_ns());
    let mut states = Vec::new();
    let mut events = Vec::new();
    for seq in 1..=30 {
        states.push(sent(&mut client, state(seq, boottime_ns())));
        events.push(sent(&mut client, event(seq, boottime_ns())));
    }
    drop(client);
    let session = || -> Vec<_> {
        files(&scratch.records())
            .into_iter()
            .filter(|p| p != &foreign)
            .collect()
    };
    wait_until(session, "the cut of the connection", |r| {
        !holes(r, hole::DISCONNECTED).is_empty()
    });
    collector.kill();

    assert_eq!(std::fs::read(&foreign).unwrap(), b"not the collector's");
    let session = session();
    assert!(session.len() >= 3, "{session:?}");
    for (i, path) in session.iter().enumerate() {
        let name = path.file_name().unwrap().to_str().unwrap();
        assert_eq!(
            name,
            cyclops_collector::files::file_name(8, i as u64 + 1),
            "the run after the largest there, its files in order"
        );
        let size = std::fs::metadata(path).unwrap().len();
        assert!(size <= 4096, "{name}: {size} bytes");
    }
    let (records, ends) = read(&session);
    assert!(ends.iter().all(|e| *e == End::Complete), "{ends:?}");
    assert_eq!(lines(&records, SOURCE_STATE), states);
    assert_eq!(lines(&records, SOURCE_EVENT), events);
    assert_eq!(kinds(&records), [hole::DISCONNECTED]);
}

fn heartbeats(supervisor: &UnixDatagram) -> Vec<Heartbeat> {
    let mut beats = Vec::new();
    let mut buf = [0u8; 1024];
    while let Ok(n) = supervisor.recv(&mut buf) {
        match Message::parse(&buf[..n - 1]) {
            Ok(Message::Heartbeat(h)) => beats.push(h),
            other => panic!("{other:?}"),
        }
    }
    beats
}

/// The heartbeat of the binary: on the path given, at the period given, numbered from 1. The pace
/// is judged as a bound of the code's, no faster than its period, which a slower machine keeps all
/// the more; not as a count within a window, which a slower machine fills less (the CI judges the
/// code, not the machine's speed).
#[test]
fn the_heartbeat_goes_to_the_path_given_at_the_period_given() {
    let scratch = Scratch::new("heartbeat");
    let path = scratch.root.join("supervisor.sock");
    let supervisor = UnixDatagram::bind(&path).unwrap();
    supervisor.set_nonblocking(true).unwrap();
    let started = Instant::now();
    let mut collector = Process::start(
        &scratch,
        &[
            "--supervisor",
            path.to_str().unwrap(),
            "--heartbeat-ms",
            "100",
        ],
    );
    // Read as a supervisor reads, as they come: a datagram socket queues only a few
    // (`max_dgram_qlen`), and a beat it does not take is lost.
    let mut beats = Vec::new();
    while beats.len() < 5 {
        assert!(
            started.elapsed() < DEADLINE,
            "{} beats: the heartbeat does not come",
            beats.len()
        );
        std::thread::sleep(Duration::from_millis(20));
        beats.extend(heartbeats(&supervisor));
    }
    let elapsed = started.elapsed();
    let pid = collector.id();
    collector.kill();
    let seqs: Vec<u64> = beats.iter().map(|b| b.seq).collect();
    // One at its start, then one a period at most: no more since the test started it.
    assert!(
        beats.len() as u128 <= 2 + elapsed.as_millis() / 100,
        "{} beats in {elapsed:?}: {seqs:?}",
        beats.len()
    );
    for (i, b) in beats.iter().enumerate() {
        assert_eq!(b.seq, i as u64 + 1, "{seqs:?}");
        assert_eq!(b.publisher, "collector");
        assert_eq!(b.pid, pid);
        assert_eq!(b.period_ns, 100_000_000);
    }
    for w in beats.windows(2) {
        assert!(
            w[1].at_ns - w[0].at_ns >= 50_000_000,
            "no faster than the period: {} ns",
            w[1].at_ns - w[0].at_ns
        );
    }
}

/// The heartbeat comes from the loop: while nothing turns it, none is sent; it comes back with it,
/// none lost.
#[test]
fn the_heartbeat_stops_while_the_loop_is_frozen() {
    let scratch = Scratch::new("frozen");
    let path = scratch.root.join("supervisor.sock");
    let supervisor = UnixDatagram::bind(&path).unwrap();
    supervisor.set_nonblocking(true).unwrap();
    let mut collector = Collector::new(Config {
        socket: scratch.socket(), // nobody listens: the loop turns, connecting again
        dir: scratch.records(),
        sync: Duration::from_secs(1),
        max_file_bytes: 1 << 20,
        boot_id: "/proc/sys/kernel/random/boot_id".into(),
        floor_bytes: 0,
        supervisor: Some(path),
        heartbeat: Duration::from_millis(50),
    })
    .unwrap();
    // Reads the beats as they come, turning the loop (a datagram socket queues few): until `n`
    // beats came, DEADLINE at most: a loop that turns beats, however slow the machine.
    let turn_until = |collector: &mut Collector, n: usize| {
        let mut beats = Vec::new();
        let start = Instant::now();
        while beats.len() < n {
            assert!(
                start.elapsed() < DEADLINE,
                "{} beats: the loop does not beat",
                beats.len()
            );
            collector.turn().unwrap();
            beats.extend(heartbeats(&supervisor));
        }
        beats
    };
    let before = turn_until(&mut collector, 3);
    assert!(before.windows(2).all(|w| w[1].seq == w[0].seq + 1));

    let frozen_at = boottime_ns();
    std::thread::sleep(Duration::from_millis(600));
    assert!(
        heartbeats(&supervisor).is_empty(),
        "no heartbeat while the loop is frozen"
    );

    let after = turn_until(&mut collector, 1);
    assert_eq!(
        after[0].seq,
        before.last().unwrap().seq + 1,
        "none sent meanwhile"
    );
    assert!(after[0].at_ns >= frozen_at + 600_000_000);
}

/// A boot's identity, as the kernel writes it, in a file of the test's.
fn boot_id_file(scratch: &Scratch, name: &str, id: &str) -> PathBuf {
    let path = scratch.root.join(name);
    std::fs::write(&path, format!("{id}\n")).unwrap();
    path
}

/// The `boot_id` of a file, read in it alone: its one `boot`, the first record of the source
/// `collector`. (The reader orders by date: a state published before the file opened comes
/// before it.)
fn boot_of(path: &Path) -> String {
    let (records, _) = read(&[path.to_path_buf()]);
    let boots = holes(&records, BOOT);
    assert_eq!(boots.len(), 1, "{path:?}: one boot");
    assert_eq!(
        of(&records, SOURCE_COLLECTOR)[0].kind,
        BOOT,
        "{path:?}: the first of its source"
    );
    assert_eq!(boots[0].seq, of(&records, SOURCE_COLLECTOR)[0].seq);
    boots[0].body()["boot_id"].as_str().unwrap().to_string()
}

/// The files of the run `run` in `dir`.
fn run_files(dir: &Path, run: u64) -> Vec<PathBuf> {
    files(dir)
        .into_iter()
        .filter(|p| {
            let name = p.file_name().unwrap().to_str().unwrap();
            cyclops_collector::files::parse_name(name).map(|(r, _)| r) == Some(run)
        })
        .collect()
}

/// Each file a collector writes starts with the boot's identity: two runs given the same
/// `boot_id` show it equal, in every file; a run given another shows it different. A reader tells
/// whether two files are of one boot from them alone.
#[test]
fn every_file_says_its_boot_and_two_boots_are_told_apart() {
    let scratch = Scratch::new("boot");
    let a = boot_id_file(&scratch, "boot-a", "6f1c2d3e-4b5a-4c6d-8e7f-001122334455");
    let b = boot_id_file(&scratch, "boot-b", "0a9b8c7d-6e5f-4a3b-9c2d-1e0f2a3b4c5d");
    let dir = scratch.records();
    let liaison = Liaison::bind(&scratch);

    // Run 1, boot A, in several files.
    let mut collector = Process::start(
        &scratch,
        &["--boot-id", a.to_str().unwrap(), "--max-file-bytes", "4096"],
    );
    let mut client = liaison.accept();
    client.hello(boottime_ns());
    for seq in 1..=80 {
        client.send(&state(seq, boottime_ns()));
    }
    drop(client);
    wait_for(&dir, "the cut of the connection", |r| {
        !holes(r, hole::DISCONNECTED).is_empty()
    });
    collector.kill();
    // Runs 2 and 3: a file each, opened before any connection.
    for (run, boot) in [(2, &a), (3, &b)] {
        let mut collector = Process::start(&scratch, &["--boot-id", boot.to_str().unwrap()]);
        wait_until(
            || run_files(&dir, run),
            "the run's first file",
            |r| !r.is_empty(),
        );
        collector.kill();
    }

    let first = run_files(&dir, 1);
    assert!(first.len() >= 3, "{first:?}");
    let boots = |run| {
        run_files(&dir, run)
            .iter()
            .map(|p| boot_of(p))
            .collect::<Vec<_>>()
    };
    let (one, two, three) = (boots(1), boots(2), boots(3));
    assert!(
        one.iter()
            .all(|id| id == "6f1c2d3e-4b5a-4c6d-8e7f-001122334455"),
        "{one:?}"
    );
    assert_eq!(two, [one[0].clone()], "the same boot: equal");
    assert_eq!(three, ["0a9b8c7d-6e5f-4a3b-9c2d-1e0f2a3b4c5d"]);
    assert_ne!(three[0], one[0], "another boot: different");
}

/// A boot's identity that cannot be read: the collector says so and creates nothing.
#[test]
fn a_boot_id_that_cannot_be_read_is_named_and_no_file_is_opened() {
    let scratch = Scratch::new("no-boot");
    let absent = scratch.root.join("absent");
    let mut collector = Process::start(&scratch, &["--boot-id", absent.to_str().unwrap()]);
    let status = collector.wait_exit();
    assert_eq!(status.code(), Some(1), "{}", collector.stderr());
    assert!(
        collector
            .stderr()
            .contains("cannot read the boot's identity"),
        "{}",
        collector.stderr()
    );
    assert!(files(&scratch.records()).is_empty());
}

/// The free space of a disk of a bounded size, played: its capacity less the files of the
/// directory, each counted in whole blocks of 4 KiB. What a write of the collector takes of it is
/// never more than the collector counts for that write (its bytes rounded up to the block, and a
/// block more); the test sets the capacity, and frees space by removing a file, as a human would.
#[derive(Clone)]
struct Disk {
    dir: PathBuf,
    capacity: Arc<AtomicU64>,
}

const BLOCK: u64 = 4096;

impl Disk {
    fn used(&self) -> u64 {
        std::fs::read_dir(&self.dir)
            .map(|entries| {
                entries
                    .filter_map(|e| e.ok()?.metadata().ok())
                    .map(|m| m.len().div_ceil(BLOCK) * BLOCK)
                    .sum()
            })
            .unwrap_or(0)
    }

    fn left(&self) -> u64 {
        self.capacity
            .load(Ordering::SeqCst)
            .saturating_sub(self.used())
    }
}

impl Space for Disk {
    fn free(&mut self) -> std::io::Result<Free> {
        Ok(Free {
            bytes: self.left(),
            block: BLOCK,
        })
    }
}

fn floor_config(scratch: &Scratch, boot: &Path, floor: u64) -> Config {
    Config {
        socket: scratch.socket(),
        dir: scratch.records(),
        sync: Duration::from_millis(100),
        max_file_bytes: 1 << 20,
        boot_id: boot.to_path_buf(),
        floor_bytes: floor,
        supervisor: None,
        heartbeat: Duration::from_secs(1),
    }
}

/// The collector turned in a thread of the test until it stops, or until `stop` is set.
fn turning(mut collector: Collector, stop: Arc<AtomicBool>) -> JoinHandle<Option<Fatal>> {
    std::thread::spawn(move || {
        while !stop.load(Ordering::SeqCst) {
            if let Err(fatal) = collector.turn() {
                return Some(fatal);
            }
        }
        None
    })
}

const FLOOR: u64 = 256 * 1024;
const BOOT_A: &str = "6f1c2d3e-4b5a-4c6d-8e7f-001122334455";

/// A disk that fills: an old run of 64 KiB in the directory, 96 KiB above the floor, and the
/// collector given states of 2 kB as fast as it takes them, until it stops.
struct Filled {
    scratch: Scratch,
    disk: Disk,
    boot: PathBuf,
    old_run: PathBuf,
    /// The collector's end.
    fatal: Fatal,
    /// The states sent, as their records must be.
    sent: Vec<(Vec<u8>, u64, u64)>,
}

fn fill_to_the_floor(name: &str) -> Filled {
    let scratch = Scratch::new(name);
    let boot = boot_id_file(&scratch, "boot", BOOT_A);
    let old_run = scratch.records().join(file_name(1, 1));
    std::fs::write(&old_run, vec![0u8; 64 * 1024]).unwrap();
    let disk = Disk {
        dir: scratch.records(),
        capacity: Arc::new(AtomicU64::new(0)),
    };
    disk.capacity
        .store(disk.used() + FLOOR + 96 * 1024, Ordering::SeqCst);
    let liaison = Liaison::bind(&scratch);
    let collector =
        Collector::with_space(floor_config(&scratch, &boot, FLOOR), Box::new(disk.clone()))
            .unwrap();
    let running = turning(collector, Arc::new(AtomicBool::new(false)));
    let mut client = liaison.accept();
    client.hello(boottime_ns());
    let pad = "f".repeat(2_000);
    let mut sent = Vec::new();
    let start = Instant::now();
    for seq in 1.. {
        if running.is_finished() {
            break;
        }
        assert!(start.elapsed() < DEADLINE, "the collector never stopped");
        let message = state_with(seq, boottime_ns(), json!({ "pad": pad }));
        let mut line = message.to_line();
        if client.stream.write_all(&line).is_err() {
            break;
        }
        line.pop();
        sent.push(expected(line, &message));
        std::thread::sleep(Duration::from_millis(2));
    }
    let fatal = running
        .join()
        .unwrap()
        .expect("the collector stopped on its own");
    Filled {
        scratch,
        disk,
        boot,
        old_run,
        fatal,
        sent,
    }
}

/// No write takes the free space below the floor: the disk filled by the collector alone, the
/// space left after its stop is at least the floor — and it did write up to it.
#[test]
fn the_collector_never_takes_free_space_below_its_floor() {
    let filled = fill_to_the_floor("floor-never");
    let left = filled.disk.left();
    assert!(left >= FLOOR, "{left} bytes left, the floor {FLOOR}");
    assert!(
        left < FLOOR + 32 * 1024,
        "{left} bytes left: the collector stopped well above the floor"
    );
    assert!(filled.fatal.at_floor, "{}", filled.fatal);
    let (records, _) = read(&run_files(&filled.scratch.records(), 2));
    let states = lines(&records, SOURCE_STATE);
    assert!(states.len() >= 10, "{} states", states.len());
    assert_eq!(
        states,
        filled.sent[..states.len()],
        "every state up to the stop, in order"
    );
}

/// The stop is in the record: the last record of the run is the collector's `floor`, durable,
/// with the floor, the space it read and what the next record needed; the collector says it on
/// its standard error (the binary prints its end) and exits 3.
#[test]
fn the_stop_at_the_floor_is_in_the_record() {
    let filled = fill_to_the_floor("floor-record");
    let paths = run_files(&filled.scratch.records(), 2);
    let (records, ends) = read(&paths);
    assert!(ends.iter().all(|e| *e == End::Complete), "{ends:?}");
    let last = records.last().unwrap();
    assert_eq!(
        (last.source.as_str(), last.kind.as_str()),
        (SOURCE_COLLECTOR, hole::FLOOR)
    );
    assert_eq!(holes(&records, hole::FLOOR).len(), 1);
    let body = last.body();
    assert_eq!(body["floor_bytes"], FLOOR);
    let free = body["free_bytes"].as_u64().unwrap();
    let needed = body["needed_bytes"].as_u64().unwrap();
    assert!(free < FLOOR + needed, "{body}");
    assert!(free >= FLOOR, "{body}");
    assert_eq!(body["source"], SOURCE_STATE, "in place of a state");
    assert!(body["bytes"].as_u64().unwrap() > 2_000);
    assert!(
        filled.fatal.why.contains("stopped at the free-space floor"),
        "{}",
        filled.fatal
    );
    assert!(
        filled.fatal.why.contains("made durable"),
        "{}",
        filled.fatal
    );
}

/// Started again below the floor — as the supervisor does, again and again — the collector
/// creates no file; once a human frees a run, it starts a new one, and what is missing between
/// shows: the stop, then the next run's `boot`, of the same boot, later.
#[test]
fn below_the_floor_a_restart_creates_no_file_and_above_it_the_record_resumes() {
    let filled = fill_to_the_floor("floor-again");
    let dir = filled.scratch.records();
    let before = files(&dir);
    for _ in 0..3 {
        let refused = Collector::with_space(
            floor_config(&filled.scratch, &filled.boot, FLOOR),
            Box::new(filled.disk.clone()),
        )
        .err()
        .expect("below the floor");
        assert!(refused.at_floor, "{refused}");
        assert!(
            refused.why.contains("below the free-space floor at start"),
            "{refused}"
        );
        assert_eq!(files(&dir), before, "no file created");
    }

    std::fs::remove_file(&filled.old_run).unwrap();
    let collector = Collector::with_space(
        floor_config(&filled.scratch, &filled.boot, FLOOR),
        Box::new(filled.disk.clone()),
    )
    .unwrap();
    let liaison = Liaison::bind_again(&filled.scratch);
    let stop = Arc::new(AtomicBool::new(false));
    let running = turning(collector, Arc::clone(&stop));
    let mut client = liaison.accept();
    client.hello(boottime_ns());
    let resumed = sent(&mut client, state(1, boottime_ns()));
    wait_until(
        || run_files(&dir, 3),
        "a state in the next run",
        |r| !of(r, SOURCE_STATE).is_empty(),
    );
    stop.store(true, Ordering::SeqCst);
    assert!(running.join().unwrap().is_none());

    let (stopped, _) = read(&run_files(&dir, 2));
    let (next, _) = read(&run_files(&dir, 3));
    assert_eq!(lines(&next, SOURCE_STATE), [resumed]);
    let floor = stopped.last().unwrap();
    assert_eq!(floor.kind, hole::FLOOR);
    let boot = holes(&next, BOOT)[0];
    assert_eq!(
        boot.body()["boot_id"],
        BOOT_A,
        "the same boot: one line of time"
    );
    assert!(boot.time_ns > floor.time_ns, "the next run after the stop");
    // Read together, the stop is followed by the next run's boot: nothing recorded between.
    let mut both = run_files(&dir, 2);
    both.extend(run_files(&dir, 3));
    let (all, _) = read(&both);
    let at = all.iter().position(|r| r.kind == hole::FLOOR).unwrap();
    assert_eq!(all[at + 1].kind, BOOT);
}

/// The binary on the real filesystem, given a floor no disk is above: it creates no file, says
/// why, and exits 3.
#[test]
fn a_collector_started_below_its_floor_says_it_and_creates_no_file() {
    let scratch = Scratch::new("floor-start");
    let mut collector = Process::start(&scratch, &["--floor-bytes", &u64::MAX.to_string()]);
    let status = collector.wait_exit();
    assert_eq!(status.code(), Some(3), "{}", collector.stderr());
    assert!(
        collector
            .stderr()
            .contains("below the free-space floor at start"),
        "{}",
        collector.stderr()
    );
    assert!(files(&scratch.records()).is_empty());
}
