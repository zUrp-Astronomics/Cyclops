//! The collector's journal, its standard error, played by the test as the images' `logger` can
//! leave it: a pipe whose reader is gone (the `logger` dead) and a pipe full that nobody reads (the
//! `logger` held). Neither kills the collector nor holds its loop: it records, it beats, and its
//! journal's lines are lost (`liaison/src/journal.rs`).

mod common;

use std::io::{ErrorKind, PipeReader, PipeWriter, Read, Write};
use std::os::unix::net::UnixDatagram;
use std::process::Stdio;
use std::time::{Duration, Instant};

use common::*;
use cyclops_collector::{SOURCE_EVENT, boottime_ns, hole};
use cyclops_messages::{Heartbeat, Message};
use rustix::fs::{OFlags, fcntl_getfl, fcntl_setfl};

/// Reads `reader` until `fragment` has come, within [`DEADLINE`]; what came.
fn read_until(reader: &mut PipeReader, fragment: &str) -> String {
    let mut text = Vec::new();
    let mut buf = [0u8; 65536];
    let start = Instant::now();
    while !String::from_utf8_lossy(&text).contains(fragment) {
        assert!(start.elapsed() < DEADLINE, "never came: {fragment}");
        let n = reader.read(&mut buf).unwrap();
        assert!(n > 0, "the journal closed before {fragment}");
        text.extend_from_slice(&buf[..n]);
    }
    String::from_utf8_lossy(&text).into_owned()
}

/// A pipe filled to its last byte, its reader kept and never read: every write to it blocks.
fn full_journal() -> (PipeReader, PipeWriter) {
    let (reader, mut writer) = std::io::pipe().unwrap();
    let flags = fcntl_getfl(&writer).unwrap();
    fcntl_setfl(&writer, flags | OFlags::NONBLOCK).unwrap();
    let chunk = [b'.'; 4096];
    for size in [chunk.len(), 1] {
        loop {
            match writer.write(&chunk[..size]) {
                Ok(_) => {}
                Err(e) if e.kind() == ErrorKind::WouldBlock => break,
                Err(e) => panic!("filling the pipe: {e}"),
            }
        }
    }
    // Blocking again: the collector's writes wait for a reader that never comes.
    fcntl_setfl(&writer, flags).unwrap();
    (reader, writer)
}

/// The heartbeats that came, read as a supervisor reads them.
fn beats(supervisor: &UnixDatagram, into: &mut Vec<Heartbeat>) {
    let mut buf = [0u8; 1024];
    while let Ok(n) = supervisor.recv(&mut buf) {
        if let Ok(Message::Heartbeat(h)) = Message::parse(&buf[..n - 1]) {
            into.push(h);
        }
    }
}

/// The collector, its journal `stderr`, against a played liaison: once `started` has returned,
/// two connections, each with events, cut by the liaison — lines of its journal (each connection,
/// each cut and the hole it writes) all written into that journal. It records every event and
/// every hole, and its loop goes on beating all along: ten beats at least, the first one first,
/// none missing. A loop the journal held would stop beating for good: the wait, [`DEADLINE`] at
/// most, ends only on a loop that no longer turns. How fast it beats is not judged here (the CI
/// judges the code, not the machine's speed): its pace is `tests/collector.rs`'s.
fn records_and_beats(name: &str, stderr: Stdio, started: impl FnOnce()) -> Process {
    let scratch = Scratch::new(name);
    let path = scratch.root.join("supervisor.sock");
    let supervisor = UnixDatagram::bind(&path).unwrap();
    supervisor.set_nonblocking(true).unwrap();
    let liaison = Liaison::bind(&scratch);
    let mut collector = Process::start_with_stderr(
        &scratch,
        &[
            "--supervisor",
            path.to_str().unwrap(),
            "--heartbeat-ms",
            "100",
        ],
        stderr,
    );
    started();
    let mut heard = Vec::new();
    let instance = boottime_ns();
    let mut sent = Vec::new();
    for round in 0..2u64 {
        let mut client = liaison.accept();
        client.hello(instance);
        for seq in round * 5 + 1..=round * 5 + 5 {
            let message = event(seq, boottime_ns());
            sent.push(client.send(&message));
        }
        std::thread::sleep(Duration::from_millis(100));
        beats(&supervisor, &mut heard);
        drop(client);
    }
    let records = wait_for(&scratch.records(), "every event and both cuts", |r| {
        of(r, SOURCE_EVENT).len() == sent.len() && holes(r, hole::DISCONNECTED).len() == 2
    });
    let start = Instant::now();
    while heard.len() < 10 {
        assert!(
            start.elapsed() < DEADLINE,
            "the loop no longer beats: {:?}",
            heard.iter().map(|b| b.seq).collect::<Vec<_>>()
        );
        std::thread::sleep(Duration::from_millis(20));
        beats(&supervisor, &mut heard);
    }
    assert!(collector.alive(), "the collector died of its journal");
    let kept: Vec<Vec<u8>> = of(&records, SOURCE_EVENT)
        .iter()
        .map(|r| r.payload.clone())
        .collect();
    assert_eq!(kept, sent);
    assert_eq!(holes(&records, hole::RECONNECTED).len(), 1);
    let seqs: Vec<u64> = heard.iter().map(|b| b.seq).collect();
    assert_eq!(heard[0].seq, 1, "{seqs:?}");
    assert!(
        heard.windows(2).all(|w| w[1].seq == w[0].seq + 1),
        "{seqs:?}"
    );
    collector
}

/// The `logger` dead: read until the collector's first line (`writing …`), then closed. Every
/// line after fails with `EPIPE`, and the collector goes on.
#[test]
fn a_dead_journal_neither_kills_the_collector_nor_stops_its_record() {
    let (mut reader, writer) = std::io::pipe().unwrap();
    let mut collector = records_and_beats("dead-journal", Stdio::from(writer), move || {
        read_until(&mut reader, "cyclops-collector: writing ");
        drop(reader);
    });
    collector.kill();
}

/// The `logger` held: the pipe is full before the collector starts, and nobody reads it. Its loop
/// does not wait for it; once read again, the journal takes up its lines.
#[test]
fn a_held_journal_never_holds_the_collector_s_loop() {
    let (mut reader, writer) = full_journal();
    let mut collector = records_and_beats("held-journal", Stdio::from(writer), || {});
    // Read again: the journal takes up its lines, the first one included.
    read_until(&mut reader, "cyclops-collector: writing ");
    assert!(collector.alive());
    collector.kill();
}
