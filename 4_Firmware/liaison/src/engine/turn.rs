// SOURCE: cyclops — 4_Firmware/liaison/src/engine/turn.rs, a service turn gives the hand back
// AUTHOR: engineer
// DATE: 2026-10-18 (#213; what a turn answers, asserted: 2026-10-19, #252; its system clock only read: 2026-10-21, #310)
// STATUS: active
//
// **A service turn gives the hand back in finite time**, and that is all this test asserts
// [arbitrage de l'architecte, 2026-10-18]:
// - the contract gives no duration to a turn (`7_Docs/contrat-socket-liaison.md`), and none is
//   added here: the bound below is the suite's real-time bound (`real_time.rs`, B3 applied to the
//   suite), ten seconds, not a duration of the product;
// - the « tranche de service, 5 ms » of the socket contract § 6 is something else: the longest wait
//   on the line without serving the socket, not how long serving it takes.
//
// A service turn (`Liaison::service`) is what the loop does between two slices of a wait: it
// accepts and reads the socket's clients, accepts and reads the relay's hand controller, publishes,
// beats, and writes to its clients. Its accept loops (`Server::poll`, `Relay::poll`) and the
// relay's read (`Relay::read_connection`) turn inside themselves and call nothing of a test: a turn
// that no longer comes back is seen only from another thread, which `bounded` is.

use std::io::{self, Write};
use std::os::unix::net::UnixStream;
use std::time::Duration;

use cyclops_messages::{Hello, Message, PROTOCOL};

use super::{Liaison, Paths};
use crate::config::Config;
use crate::real_time::bounded;
use crate::time::SystemClock;
use crate::wire::Wire;

/// A line that is never read in a service turn: its clock stands still.
struct Idle;

impl Wire for Idle {
    fn now(&self) -> Duration {
        Duration::from_secs(1)
    }

    fn write(&mut self, _bytes: &[u8]) -> io::Result<()> {
        Ok(())
    }

    fn read(&mut self, _until: Duration) -> io::Result<Vec<u8>> {
        Ok(Vec::new())
    }

    fn sleep_until(&mut self, _until: Duration) {}

    fn describe(&self) -> String {
        "idle".into()
    }
}

/// A system clock that stands still.
struct Still;

impl SystemClock for Still {
    fn utc(&self) -> f64 {
        1_800_000_000.0
    }
}

/// A client of the socket and a hand controller on the relay, each having written a line before
/// the turns: three turns, each coming back; they accepted both — the socket's client has the
/// liaison's `hello`, which the server writes first to whoever connects — and read the hand
/// controller's frame, waiting whole in the queue. That is what « answer » means here; the
/// client's own `hello` asks for no answer.
#[test]
fn a_service_turn_gives_the_hand_back() {
    bounded(|| {
        let dir = std::env::temp_dir().join(format!("cyclops-liaison-turn-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let paths = Paths {
            socket: dir.join("liaison.sock"),
            supervisor: None,
            time_origin: None,
            relay: Some("127.0.0.1:0".into()),
            rate_offset_mark: None,
        };
        let mut liaison = Liaison::new(Config::default(), Idle, Still, &paths).unwrap();
        let mut client = UnixStream::connect(&paths.socket).unwrap();
        let hello = Message::Hello(Hello {
            protocol: PROTOCOL,
            peer: "test".into(),
            software: "0".into(),
            instance: None,
            actions: Vec::new(),
        });
        client.write_all(&hello.to_line()).unwrap();
        let mut handset =
            std::net::TcpStream::connect(liaison.relay_address().expect("a relay")).unwrap();
        handset.write_all(b":GVP#").unwrap();
        // Both connections' bytes are in the kernel before the turns: a local socket's write is
        // there when it returns, and the TCP loopback's within a few milliseconds.
        std::thread::sleep(Duration::from_millis(50));
        for _ in 0..3 {
            liaison.service();
        }
        // Accepted, and answered: the liaison's hello, its first line.
        client
            .set_read_timeout(Some(Duration::from_secs(2)))
            .unwrap();
        let mut reader = std::io::BufReader::new(&client);
        let mut line = String::new();
        std::io::BufRead::read_line(&mut reader, &mut line).unwrap();
        match Message::parse(line.trim_end().as_bytes()) {
            Ok(Message::Hello(h)) => assert_eq!(h.peer, "liaison"),
            other => panic!("not the liaison's hello: {other:?}"),
        }
        // Read: the hand controller's frame waits whole in the queue.
        assert!(
            liaison
                .queue
                .iter()
                .any(|w| matches!(w, super::Work::Relayed { frame, .. } if frame == b":GVP#")),
            "the hand controller's frame read and queued"
        );
        let _ = std::fs::remove_dir_all(&dir);
    });
}
