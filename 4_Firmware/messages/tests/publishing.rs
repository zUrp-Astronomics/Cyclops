// SOURCE: cyclops — 4_Firmware/messages/tests/publishing.rs, publishing never waits
// AUTHOR: engineer
// DATE: 2026-10-17
// STATUS: active
//
// « Publier n'attend jamais » (the workshop's architecture note, « Les frontières »): a publisher
// writes to a subscriber that never reads, through its outbox, on a real socket, and goes on; the
// subscriber, reading at last, finds whole lines, the newest state, and the holes in the event
// numbers that tell it what it lost. And a subscriber that comes back asks « since n ».

use std::io::Read;
use std::os::unix::net::UnixStream;
use std::sync::mpsc;
use std::time::Duration;

use cyclops_messages::events::EventLog;
use cyclops_messages::framing::{Line, LineDecoder};
use cyclops_messages::outbox::{Limits, Outbox};
use cyclops_messages::{Event, Message, State};
use serde_json::{Value, json};

fn event(seq: u64) -> Vec<u8> {
    Message::Event(Event {
        publisher: "test".into(),
        seq,
        at_ns: seq,
        kind: "tick".into(),
        body: json!({ "padding": "x".repeat(200) }),
    })
    .to_line()
}

fn state(seq: u64) -> Vec<u8> {
    Message::State(State {
        publisher: "test".into(),
        seq,
        at_ns: seq,
        body: Value::Null,
    })
    .to_line()
}

#[test]
fn a_subscriber_that_never_reads_never_blocks_the_publisher() {
    let (mut publisher_end, mut subscriber_end) = UnixStream::pair().unwrap();
    publisher_end.set_nonblocking(true).unwrap();
    let mut outbox = Outbox::new(Limits {
        soft: 16 * 1024,
        hard: 64 * 1024,
    });
    // 20 000 events of ~300 bytes: far more than the socket and the outbox hold. The loop goes
    // on, without waiting for the subscriber: it ends. It runs on a thread of its own, so that a
    // publisher that waited for the subscriber, which never reads meanwhile, is a named failure:
    // a minute without its end is that wait, not a slow machine (the loop takes milliseconds).
    let (done, ended) = mpsc::channel();
    std::thread::spawn(move || {
        for seq in 1..=20_000 {
            outbox.push_event(event(seq));
            outbox.push_state(state(seq));
            outbox.flush(&mut publisher_end).unwrap();
        }
        let _ = done.send((outbox, publisher_end));
    });
    let (mut outbox, mut publisher_end) = ended
        .recv_timeout(Duration::from_secs(60))
        .expect("the publisher waited for a subscriber that never reads");
    assert!(outbox.dropped() > 10_000, "{}", outbox.dropped());
    assert!(outbox.bytes() <= 16 * 1024);
    assert!(outbox.replaced() > 0);
    // The subscriber reads at last; the publisher, going on, finds room again.
    let mut received = Vec::new();
    subscriber_end.set_nonblocking(true).unwrap();
    let mut buf = [0u8; 65536];
    while let Ok(n) = subscriber_end.read(&mut buf) {
        received.extend_from_slice(&buf[..n]);
    }
    for seq in 20_001..=20_010 {
        outbox.push_event(event(seq));
        outbox.flush(&mut publisher_end).unwrap();
        while let Ok(n) = subscriber_end.read(&mut buf) {
            received.extend_from_slice(&buf[..n]);
        }
    }
    let mut decoder = LineDecoder::default();
    let mut events = Vec::new();
    for line in decoder.push(&received) {
        let Line::Whole(line) = line else {
            panic!("a line too long")
        };
        match Message::parse(&line).unwrap() {
            Message::Event(e) => events.push(e.seq),
            Message::State(_) => {}
            other => panic!("{other:?}"),
        }
    }
    assert_eq!(decoder.pending(), 0, "no line was cut");
    assert!(events.windows(2).all(|w| w[0] < w[1]));
    assert!(
        events.windows(2).any(|w| w[1] > w[0] + 1),
        "the holes say what was lost"
    );
    assert!(events.len() < 20_000);
}

#[test]
fn a_subscriber_that_comes_back_gets_what_it_missed_or_the_gap() {
    let mut log = EventLog::new("liaison", 8);
    for i in 0..20 {
        log.push(i, "tick", Value::Null);
    }
    let since = log.since(15);
    assert!(since.gap.is_none());
    assert_eq!(
        since.events.iter().map(|e| e.seq).collect::<Vec<_>>(),
        [16, 17, 18, 19, 20]
    );
    let since = log.since(3);
    assert_eq!(since.gap.unwrap().first_kept, 13);
    assert_eq!(since.events.len(), 8);
}
