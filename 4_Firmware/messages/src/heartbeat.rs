// SOURCE: cyclops — 4_Firmware/messages/src/heartbeat.rs, the sign of life sent to the supervisor
// AUTHOR: engineer
// DATE: 2026-10-17 (the count of the beats lost: 2026-10-18, #183; the supervisor that reads it: 2026-10-21, #304)
// STATUS: active

//! **The sign of life** (Q8 of the architecture note). Each process sends a [`Heartbeat`] to the
//! supervisor **from its main loop** — never from a thread of its own, which would live on with
//! the loop frozen. A missing heartbeat: the supervisor kills the process, restarts it, and logs
//! it. The supervisor (`4_Firmware/supervisor/`, its contract `7_Docs/contrat-superviseur.md`) reads
//! this form: one [`Heartbeat`] per datagram, its JSON line, on a local datagram socket whose path
//! the supervisor gives the process.
//!
//! Sending never waits: the socket is non-blocking, and a heartbeat the supervisor does not take
//! (absent, slow) is lost, counted.

use std::io;
use std::os::unix::net::UnixDatagram;
use std::path::{Path, PathBuf};

use crate::message::{Heartbeat, Message};

/// Sends a process's heartbeats to the supervisor's datagram socket.
#[derive(Debug)]
pub struct HeartbeatSender {
    socket: UnixDatagram,
    to: PathBuf,
    publisher: String,
    period_ns: u64,
    seq: u64,
    lost: u64,
}

impl HeartbeatSender {
    /// A sender towards the supervisor's socket at `to`, announcing `period_ns`.
    pub fn new(to: &Path, publisher: &str, period_ns: u64) -> io::Result<HeartbeatSender> {
        let socket = UnixDatagram::unbound()?;
        socket.set_nonblocking(true)?;
        Ok(HeartbeatSender {
            socket,
            to: to.to_path_buf(),
            publisher: publisher.to_string(),
            period_ns,
            seq: 0,
            lost: 0,
        })
    }

    /// Sends one heartbeat stamped `at_ns`, without waiting; returns it.
    pub fn beat(&mut self, at_ns: u64) -> Heartbeat {
        self.seq += 1;
        let heartbeat = Heartbeat {
            publisher: self.publisher.clone(),
            pid: std::process::id(),
            seq: self.seq,
            at_ns,
            period_ns: self.period_ns,
        };
        let line = Message::Heartbeat(heartbeat.clone()).to_line();
        if self.socket.send_to(&line, &self.to).is_err() {
            self.lost += 1;
        }
        heartbeat
    }

    /// Heartbeats the supervisor's socket did not take.
    pub fn lost(&self) -> u64 {
        self.lost
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_heartbeat_is_one_datagram_one_line_and_an_absent_supervisor_costs_nothing() {
        let dir = std::env::temp_dir().join(format!("cyclops-heartbeat-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("supervisor.sock");
        let _ = std::fs::remove_file(&path);
        let mut sender = HeartbeatSender::new(&path, "liaison", 1_000_000_000).unwrap();
        sender.beat(1);
        assert_eq!(sender.lost(), 1, "nobody listens");
        sender.beat(2);
        assert_eq!(sender.lost(), 2, "each beat lost is counted");

        let supervisor = UnixDatagram::bind(&path).unwrap();
        sender.beat(3);
        assert_eq!(sender.lost(), 2, "a beat taken is not lost");
        let mut buf = [0u8; 512];
        let n = supervisor.recv(&mut buf).unwrap();
        match Message::parse(&buf[..n - 1]).unwrap() {
            Message::Heartbeat(h) => {
                assert_eq!((h.seq, h.at_ns, h.publisher.as_str()), (3, 3, "liaison"));
                assert_eq!(h.pid, std::process::id());
            }
            other => panic!("{other:?}"),
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
