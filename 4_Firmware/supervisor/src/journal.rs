// SOURCE: cyclops — 4_Firmware/supervisor/src/journal.rs, the supervisor's lines to the system's journal
// AUTHOR: engineer
// DATE: 2026-10-21
// STATUS: active

//! **The journal**: each line goes to the system's journal as one syslog datagram,
//! `<PRI>cyclops-supervisor[PID]: TEXT`, on its socket (BusyBox's syslogd, in the images: `/dev/log`;
//! it dates the line itself, and writes it to `/var/log/messages`). Facility `daemon`.
//!
//! Writing never waits: the socket is non-blocking, and a line the journal does not take (absent,
//! full) is lost and counted — the count goes out with the next report of the counters
//! (`7_Docs/contrat-superviseur.md` § 8).

use std::os::unix::net::UnixDatagram;
use std::path::{Path, PathBuf};

/// The tag of the supervisor's lines.
pub const TAG: &str = "cyclops-supervisor";

/// A line's severity, syslog's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Severity {
    /// A process could not be started, or does not hold.
    Error,
    /// A process died, froze, ignored SIGTERM; a datagram was ignored.
    Warning,
    /// A start, a first heartbeat, a stop asked for.
    Info,
}

impl Severity {
    /// Its priority, facility `daemon` (3).
    fn priority(self) -> u8 {
        3 * 8
            + match self {
                Severity::Error => 3,
                Severity::Warning => 4,
                Severity::Info => 6,
            }
    }
}

/// The supervisor's writer of lines to the system's journal.
#[derive(Debug)]
pub struct Journal {
    socket: Option<UnixDatagram>,
    to: PathBuf,
    pid: u32,
    lost: u64,
}

impl Journal {
    /// A writer towards the journal's socket at `to`. A socket that cannot be made is not an error
    /// to stop for: every line is then lost, counted.
    pub fn new(to: &Path) -> Journal {
        let socket = UnixDatagram::unbound()
            .and_then(|s| s.set_nonblocking(true).map(|()| s))
            .ok();
        Journal {
            socket,
            to: to.to_path_buf(),
            pid: std::process::id(),
            lost: 0,
        }
    }

    /// Writes one line, without waiting.
    pub fn line(&mut self, severity: Severity, text: &str) {
        let datagram = format!("<{}>{TAG}[{}]: {text}", severity.priority(), self.pid);
        let taken = match &self.socket {
            Some(socket) => socket.send_to(datagram.as_bytes(), &self.to).is_ok(),
            None => false,
        };
        if !taken {
            self.lost = self.lost.saturating_add(1);
        }
    }

    /// The lines the journal did not take.
    pub fn lost(&self) -> u64 {
        self.lost
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_is_one_syslog_datagram_and_an_absent_journal_counts_it_lost() {
        let dir = std::env::temp_dir().join(format!("cyclops-journal-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("log");
        let _ = std::fs::remove_file(&path);
        let mut journal = Journal::new(&path);
        journal.line(Severity::Info, "nobody");
        assert_eq!(journal.lost(), 1);

        let syslogd = UnixDatagram::bind(&path).unwrap();
        journal.line(Severity::Error, "a cannot start");
        journal.line(Severity::Warning, "b exited");
        journal.line(Severity::Info, "c started");
        assert_eq!(journal.lost(), 1, "a line taken is not lost");
        let mut buf = [0u8; 256];
        let pid = std::process::id();
        for expected in [
            format!("<27>cyclops-supervisor[{pid}]: a cannot start"),
            format!("<28>cyclops-supervisor[{pid}]: b exited"),
            format!("<30>cyclops-supervisor[{pid}]: c started"),
        ] {
            let n = syslogd.recv(&mut buf).unwrap();
            assert_eq!(std::str::from_utf8(&buf[..n]).unwrap(), expected);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
