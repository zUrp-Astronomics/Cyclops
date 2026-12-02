// SOURCE: cyclops — 4_Firmware/liaison/tests/reset.rs, the connections closed under the liaison
// AUTHOR: engineer
// DATE: 2026-10-19 (#252)
// STATUS: active
//
// A peer that closes its connection with bytes it has not read resets it: the liaison's next read
// fails (ECONNRESET), and the contract says the peer gone at once — a client of the socket
// (`7_Docs/contrat-socket-liaison.md` § 4.2), the hand controller on the relay (§ 10.6). These
// tests hold « at once »: the state published in the very turn that reads the reset no longer
// counts the peer.
//
// And a client that closes while its operation runs (`a_client_gone_in_the_middle_leaves_the_line_
// whole`, #142, moved here by #252).
//
// **Alone in their binary, one after the other**: a close reaches the liaison only once no process
// holds the descriptor any more, and a test that spawns a board beside it — the fake mount's
// firmware is a process — holds a copy of every descriptor between its fork and its exec. Under
// the load of the mutation tool that window lasted long enough for both kinds of test to fail with
// no mutation at all (a false « caught »). Here each test holds `ONE_AT_A_TIME` from its first line:
// nothing is spawned while a connection closes.

mod common;

use std::time::Duration;

use common::*;
use cyclops_messages::liaison::{Session, action, event};
use cyclops_messages::{Message, PROTOCOL};

const S: fn(u64) -> Duration = Duration::from_secs;
const MS: fn(u64) -> Duration = Duration::from_millis;

/// Held by each test of this binary for its whole length.
static ONE_AT_A_TIME: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn one_at_a_time() -> std::sync::MutexGuard<'static, ()> {
    ONE_AT_A_TIME
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// A bench whose liaison has its session open.
fn identified() -> Bench {
    let board = altaz_board();
    let mut bench = Bench::new(&board);
    bench.run_until_identified(S(5));
    bench
}

#[test]
fn a_connection_reset_is_gone_in_the_turn_that_reads_it() {
    let _alone = one_at_a_time();
    let board = altaz_board();
    let mut bench = Bench::new(&board);
    bench.run_until_identified(S(5));
    let mut watcher = bench.subscriber();

    // A client of the socket, the liaison's hello unread.
    let reset = bench.client();
    bench.run(MS(20));
    assert_eq!(bench.published(&mut watcher).clients, 2);
    drop(reset);
    assert_eq!(
        bench.published(&mut watcher).clients,
        1,
        "the reset client counted no more in that turn's state"
    );

    // The hand controller, a reply unread.
    let mut h = bench.handset();
    h.send(b":GVP#");
    bench.run(MS(100));
    drop(h);
    // The TCP reset of the loopback is in the kernel once its close returns; a few milliseconds
    // all the same, as the relay's own tests give it.
    std::thread::sleep(MS(20));
    assert!(
        !bench.published(&mut watcher).handset.connected,
        "the hand controller gone in that turn's state"
    );
    assert_eq!(bodies(&mut watcher, event::HANDSET_DISCONNECTED).len(), 1);
}

/// A client that leaves in the middle never leaves the line half-way: the operation runs to its
/// end, its response has nowhere to go, and that is said. The client's socket is closed at the
/// very instant the operation's first frame goes on the line.
#[test]
fn a_client_gone_in_the_middle_leaves_the_line_whole() {
    use std::io::Write;
    let _alone = one_at_a_time();
    use std::sync::{Arc, Mutex};
    let mut bench = identified();
    let mut watcher = bench.subscriber();
    let mut stream = std::os::unix::net::UnixStream::connect(&bench.paths.socket).unwrap();
    let hello = cyclops_messages::Hello {
        protocol: PROTOCOL,
        peer: "test".into(),
        software: "0".into(),
        instance: None,
        actions: Vec::new(),
    };
    stream.write_all(&Message::Hello(hello).to_line()).unwrap();
    for (id, action) in [(1, action::CHECK), (2, action::READ_MODEL)] {
        let request = cyclops_messages::Request {
            id,
            action: action.into(),
            args: serde_json::Value::Null,
        };
        stream
            .write_all(&Message::Request(request).to_line())
            .unwrap();
    }
    let client = Arc::new(Mutex::new(Some(stream)));
    let held = Arc::clone(&client);
    let mut seen = Vec::new();
    bench.board.tamper(
        cyclops_fake_mount::Port::Shc,
        cyclops_fake_mount::Direction::ToBoard,
        Some(Box::new(move |p: &cyclops_fake_mount::Passing| {
            seen.push(p.byte);
            if seen.ends_with(b":GVP") {
                held.lock().unwrap().take(); // the client is gone
            }
            vec![p.byte]
        })),
    );
    let mark = bench.mark();
    bench.run(S(2));
    assert!(client.lock().unwrap().is_none(), "closed during the check");
    let frames: Vec<String> = bench
        .frames_since(mark)
        .into_iter()
        .filter(|f| f != ":GXAS#")
        .collect();
    assert_eq!(
        frames[..10],
        [
            ":GVP#", ":GVN#", ":GXrg#", ":GXrt#", ":GXEO#", ":Gtf#", ":Ggf#", ":GXAn#", ":GXAr#",
            ":GXAf#"
        ],
        "both ran whole"
    );
    let orphans = watcher.events_of(event::ORPHANED);
    let ids: Vec<u64> = orphans
        .iter()
        .map(|e| e.body["id"].as_u64().unwrap())
        .collect();
    assert_eq!(ids, [1, 2]);
    assert!(matches!(bench.state().session, Session::Identified { .. }));
    assert_eq!(bench.state().exchanges.failed, 0);
}
