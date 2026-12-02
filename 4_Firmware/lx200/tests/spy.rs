// SOURCE: cyclops — 4_Firmware/lx200/tests/spy.rs, the TCP spy relays unchanged and journals both ways
// AUTHOR: engineer
// DATE: 2026-10-17
// STATUS: active
//
// The spy (#131, point 8) in front of a server of the test: several connections at once, every byte
// value both ways, reads longer than a journal line; it must relay the bytes unchanged both ways
// and write them in its journal, from which the reader of the journal gives back, connection by
// connection, exactly what each side sent. Then the spy in front of Cyclops's own server.

mod common;

use std::io::{Read, Write};
use std::net::{Shutdown, SocketAddr, TcpListener, TcpStream};
use std::time::Duration;

use common::*;
use cyclops_lx200::journal::{self, Journal, Way};

/// What the upstream server of the test sends first on each connection: every byte value.
fn greeting() -> Vec<u8> {
    (0..=255).collect()
}

/// A server of the test: greets, then sends back each byte it receives, plus one (mod 256), until
/// the client closes its side; then closes.
fn upstream() -> SocketAddr {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = l.local_addr().unwrap();
    std::thread::spawn(move || {
        for s in l.incoming() {
            let mut s = s.unwrap();
            std::thread::spawn(move || {
                s.write_all(&greeting()).unwrap();
                let mut buf = [0u8; 1000];
                loop {
                    let n = s.read(&mut buf).unwrap();
                    if n == 0 {
                        break;
                    }
                    let back: Vec<u8> = buf[..n].iter().map(|b| b.wrapping_add(1)).collect();
                    s.write_all(&back).unwrap();
                }
                s.shutdown(Shutdown::Write).unwrap();
            });
        }
    });
    addr
}

/// Starts the spy, on its own thread and runtime, in front of `to`; returns its address and its
/// journal.
fn spy(to: SocketAddr) -> (SocketAddr, Capture) {
    let capture = Capture::default();
    let journal = Journal::new(Box::new(capture.clone()));
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    l.set_nonblocking(true).unwrap();
    let addr = l.local_addr().unwrap();
    std::thread::spawn(move || {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        rt.block_on(async move {
            let l = tokio::net::TcpListener::from_std(l).unwrap();
            cyclops_lx200::spy::run(l, to.to_string(), journal).await
        })
    });
    (addr, capture)
}

/// The bytes a client of the test sends: its number, in every byte value, in writes of uneven
/// sizes.
fn payload(i: u8) -> Vec<u8> {
    (0..5000u32)
        .map(|k| (k as u8).wrapping_mul(7).wrapping_add(i))
        .collect()
}

#[test]
fn the_spy_relays_both_ways_unchanged_and_journals_them_connection_by_connection() {
    let (addr, capture) = spy(upstream());
    let clients: Vec<_> = (0..5u8)
        .map(|i| {
            std::thread::spawn(move || {
                let mut s = TcpStream::connect(addr).unwrap();
                s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
                let sent = payload(i);
                let reader = s.try_clone().unwrap();
                let read = std::thread::spawn(move || {
                    let mut got = Vec::new();
                    let mut r = reader;
                    r.read_to_end(&mut got).unwrap();
                    got
                });
                for (k, chunk) in sent.chunks(1 + 97 * usize::from(i + 1)).enumerate() {
                    s.write_all(chunk).unwrap();
                    if k % 3 == 0 {
                        std::thread::sleep(Duration::from_millis(2));
                    }
                }
                s.shutdown(Shutdown::Write).unwrap();
                let got = read.join().unwrap();
                (sent, got)
            })
        })
        .map(|t| t.join().unwrap())
        .collect();

    // Unchanged both ways: the upstream server received each byte (it sent each back, plus one),
    // and the client received the greeting and those bytes.
    for (sent, got) in &clients {
        let mut want = greeting();
        want.extend(sent.iter().map(|b| b.wrapping_add(1)));
        assert_eq!(got, &want);
    }

    // The journal, read back: five connections, each with what its client sent (rx) and what it
    // received (tx), whole, in order.
    let text = capture.wait_until(|t| t.matches(" close ").count() == 5);
    let records = capture.records();
    let streams = journal::streams(&records);
    assert_eq!(streams.len(), 5, "{text}");
    let mut seen: Vec<(Vec<u8>, Vec<u8>)> = streams
        .values()
        .map(|ex| {
            let way = |w: Way| {
                ex.iter()
                    .filter(|e| e.way == w)
                    .flat_map(|e| e.bytes.clone())
                    .collect::<Vec<u8>>()
            };
            (way(Way::Rx), way(Way::Tx))
        })
        .collect();
    let mut want: Vec<(Vec<u8>, Vec<u8>)> = clients
        .iter()
        .map(|(s, g)| (s.clone(), g.clone()))
        .collect();
    seen.sort();
    want.sort();
    assert_eq!(seen, want);
    // Each line: an instant, the spy's port, a connection; reads longer than a line are cut, and
    // put together again by the reader.
    let port = addr.port();
    assert!(
        records
            .iter()
            .all(|r| r.port.is_none() || r.port == Some(port))
    );
    assert!(records.iter().any(|r| r.kind == "rx+") && records.iter().any(|r| r.kind == "tx+"));
    for conn in 1..=5 {
        assert!(
            records.iter().any(|r| r.kind == "open" && r.conn == conn),
            "open c{conn}"
        );
        assert!(
            records.iter().any(|r| r.kind == "close" && r.conn == conn),
            "close c{conn}"
        );
    }
    assert!(
        text.lines().all(|l| l.len() < 200),
        "a line syslog would cut"
    );
}

#[test]
fn the_spy_in_front_of_the_server_sees_what_the_server_journals() {
    let run = start_sim(Duration::ZERO, TestClock::at(evening()));
    let (addr, capture) = spy(run.addrs[0]);
    let mut st = Client::connect(addr);
    assert_eq!(st.ask(b"#:GR#"), b"05:34:32#");
    assert_eq!(st.ask1(b"#:Q#:Sr09:55:33#"), b"1");
    assert_eq!(st.ask1(b":Sd+69\xdf03:55#"), b"1");
    assert_eq!(st.ask1(b":MS#"), b"0");
    drop(st);
    capture.wait_for("c1 close");
    run.journal.wait_for("c1 close");
    let flat = |records: &[journal::Record]| {
        let s = journal::streams(records);
        let ex = s.values().next().unwrap().clone();
        let way = |w: Way| {
            ex.iter()
                .filter(|e| e.way == w)
                .flat_map(|e| e.bytes.clone())
                .collect::<Vec<u8>>()
        };
        (way(Way::Rx), way(Way::Tx))
    };
    let (spy_rx, spy_tx) = flat(&capture.records());
    assert_eq!(spy_rx, b"#:GR##:Q#:Sr09:55:33#:Sd+69\xdf03:55#:MS#");
    assert_eq!(spy_tx, b"05:34:32#110");
    assert_eq!(flat(&run.journal.records()), (spy_rx, spy_tx));
}

#[test]
fn a_spy_that_cannot_reach_its_server_says_so_and_closes() {
    // A port nobody listens on: bound, then released.
    let dead = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap();
    let (addr, capture) = spy(dead);
    let mut c = Client::connect(addr);
    assert_eq!(c.within(Duration::from_secs(2)), b"");
    let text = capture.wait_for("cannot reach");
    assert!(
        text.contains(&format!("c1 close cannot reach {dead}")),
        "{text}"
    );
}
