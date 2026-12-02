// SOURCE: cyclops — 4_Firmware/liaison/src/wire.rs, the byte stream to the board and its clock
// AUTHOR: engineer
// DATE: 2026-10-17 (a deadline already past reads what is there: 2026-10-18, #159; the unit test under a bound in real time: 2026-10-18, #213; the Unix line and the rate's choice removed, the test on TCP: 2026-10-21, #310)
// STATUS: active

//! The line to the board: **any byte stream** — the Pi's UART, a pseudo-terminal, a socket (the
//! workshop's architecture note, last paragraph). The liaison sees it through [`Wire`], which also
//! gives the clock the line is timed on: `CLOCK_BOOTTIME` on the Pi ([`boottime`]), the board's
//! virtual clock in the tests against the fake mount.
//!
//! [`FdWire`] is the Wire of the program: a serial port set raw at the board's rate, or a TCP
//! connection (the fake mount's bridge, `cyclops-fake-mount-bridge`). It waits for bytes with
//! `poll`, up to a deadline, and never flushes what it wrote: a process that dies still sends the
//! bytes it gave the kernel (degradation S33).

use std::fs::{File, OpenOptions};
use std::io::{self, Read, Write};
use std::net::TcpStream;
use std::os::fd::{AsFd, BorrowedFd};
use std::os::unix::fs::OpenOptionsExt;
use std::path::PathBuf;
use std::time::Duration;

use rustix::event::{PollFd, PollFlags, poll};
use rustix::termios::{ControlModes, OptionalActions, tcgetattr, tcsetattr};
use rustix::time::{ClockId, Timespec, clock_gettime};

/// The line to the board, and the clock it is timed on.
pub trait Wire {
    /// Now, on the clock common to Cyclops's processes: `CLOCK_BOOTTIME`.
    fn now(&self) -> Duration;
    /// Writes `bytes` in one call (D1, point 2).
    fn write(&mut self, bytes: &[u8]) -> io::Result<()>;
    /// Waits until bytes arrive, or until `until`; returns them, none at `until`. An `until`
    /// already past does not wait: what is in the buffer now, if anything (the liaison's read at a
    /// deadline, `Liaison::wait`).
    fn read(&mut self, until: Duration) -> io::Result<Vec<u8>>;
    /// Waits until `until` without reading: the line is broken, and waits for its reopening.
    fn sleep_until(&mut self, until: Duration);
    /// Opens the line again after an error of the line itself (a device gone, a connection
    /// closed). The liaison calls it before its next opening.
    fn reopen(&mut self) -> io::Result<()> {
        Ok(())
    }
    /// What the line is, for the published state.
    fn describe(&self) -> String;
}

/// `CLOCK_BOOTTIME`: the kernel's monotonic clock counted from boot, suspend included — the one
/// libcamera stamps its frames with, common to Cyclops's processes (architecture note,
/// « Les frontières »).
pub fn boottime() -> Duration {
    let t = clock_gettime(ClockId::Boottime);
    Duration::new(
        u64::try_from(t.tv_sec).unwrap_or(0),
        u32::try_from(t.tv_nsec).unwrap_or(0),
    )
}

/// The board's rate on its hand-controller port: `Serial1.begin(57600)` (CT H2).
pub const BAUD: u32 = 57_600;

/// Where the program's line is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Endpoint {
    /// A serial device, set raw at [`BAUD`], 8N1.
    Serial(PathBuf),
    /// A TCP connection to `HOST:PORT`.
    Tcp(String),
}

impl Endpoint {
    fn describe(&self) -> String {
        match self {
            Endpoint::Serial(path) => format!("serial {} {BAUD}", path.display()),
            Endpoint::Tcp(address) => format!("tcp {address}"),
        }
    }
}

enum Stream {
    File(File),
    Tcp(TcpStream),
}

impl Stream {
    fn fd(&self) -> BorrowedFd<'_> {
        match self {
            Stream::File(f) => f.as_fd(),
            Stream::Tcp(s) => s.as_fd(),
        }
    }

    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        match self {
            Stream::File(f) => f.read(buf),
            Stream::Tcp(s) => s.read(buf),
        }
    }

    fn write_all(&mut self, bytes: &[u8]) -> io::Result<()> {
        match self {
            Stream::File(f) => f.write_all(bytes),
            Stream::Tcp(s) => s.write_all(bytes),
        }
    }
}

/// The program's line: a serial port, or a TCP connection.
pub struct FdWire {
    endpoint: Endpoint,
    stream: Option<Stream>,
}

impl FdWire {
    /// Opens the line.
    pub fn open(endpoint: Endpoint) -> io::Result<FdWire> {
        let stream = Some(connect(&endpoint)?);
        Ok(FdWire { endpoint, stream })
    }

    /// The line, not opened yet: the first opening of the liaison opens it.
    pub fn closed(endpoint: Endpoint) -> FdWire {
        FdWire {
            endpoint,
            stream: None,
        }
    }

    fn stream(&mut self) -> io::Result<&mut Stream> {
        self.stream
            .as_mut()
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotConnected, "the line is closed"))
    }
}

fn connect(endpoint: &Endpoint) -> io::Result<Stream> {
    match endpoint {
        Endpoint::Serial(path) => {
            let file = OpenOptions::new()
                .read(true)
                .write(true)
                .custom_flags(rustix::fs::OFlags::NOCTTY.bits() as i32)
                .open(path)?;
            set_raw(&file, BAUD)?;
            Ok(Stream::File(file))
        }
        Endpoint::Tcp(address) => {
            let stream = TcpStream::connect(address)?;
            stream.set_nodelay(true)?;
            Ok(Stream::Tcp(stream))
        }
    }
}

/// The serial port raw, at `baud`, 8 bits, no parity, one stop bit, no flow control, the
/// receiver on, the modem lines ignored: what `Serial1.begin(57600)` is on the board (CT H2).
/// Nothing pending is flushed.
fn set_raw(file: &File, baud: u32) -> io::Result<()> {
    let mut t = tcgetattr(file)?;
    t.make_raw();
    t.set_speed(baud)?;
    t.control_modes |= ControlModes::CLOCAL | ControlModes::CREAD;
    t.control_modes -= ControlModes::CSTOPB | ControlModes::PARENB | ControlModes::CRTSCTS;
    tcsetattr(file, OptionalActions::Now, &t)?;
    Ok(())
}

impl Wire for FdWire {
    fn now(&self) -> Duration {
        boottime()
    }

    fn write(&mut self, bytes: &[u8]) -> io::Result<()> {
        let result = self.stream()?.write_all(bytes);
        if result.is_err() {
            self.stream = None;
        }
        result
    }

    fn read(&mut self, until: Duration) -> io::Result<Vec<u8>> {
        loop {
            let left = until.saturating_sub(boottime());
            let stream = self.stream()?;
            let timeout = Timespec {
                tv_sec: i64::try_from(left.as_secs()).unwrap_or(i64::MAX),
                tv_nsec: i64::from(left.subsec_nanos()),
            };
            let ready = {
                let mut fds = [PollFd::from_borrowed_fd(stream.fd(), PollFlags::IN)];
                match poll(&mut fds, Some(&timeout)) {
                    Ok(n) => n,
                    Err(rustix::io::Errno::INTR) => continue,
                    Err(e) => return Err(e.into()),
                }
            };
            if ready == 0 {
                return Ok(Vec::new());
            }
            let mut buf = [0u8; 256];
            match stream.read(&mut buf) {
                Ok(0) => {
                    self.stream = None;
                    return Err(io::Error::new(
                        io::ErrorKind::UnexpectedEof,
                        "the line closed",
                    ));
                }
                Ok(n) => return Ok(buf[..n].to_vec()),
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(e) => {
                    self.stream = None;
                    return Err(e);
                }
            }
        }
    }

    fn sleep_until(&mut self, until: Duration) {
        std::thread::sleep(until.saturating_sub(boottime()));
    }

    fn reopen(&mut self) -> io::Result<()> {
        self.stream = None;
        self.stream = Some(connect(&self.endpoint)?);
        Ok(())
    }

    fn describe(&self) -> String {
        self.endpoint.describe()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn boottime_moves_forward() {
        let a = boottime();
        std::thread::sleep(Duration::from_millis(2));
        assert!(boottime() > a);
    }

    // Under a bound in real time (`real_time.rs`, B3): a write that sends nothing leaves the
    // board's `read_exact` waiting, a read that returns nothing leaves the loop on the reply
    // turning, and both must fail the test by name.
    #[test]
    fn a_tcp_line_reads_what_comes_and_times_out_on_silence() {
        crate::real_time::bounded(|| {
            let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let address = listener.local_addr().unwrap().to_string();
            let mut wire = FdWire::open(Endpoint::Tcp(address.clone())).unwrap();
            let (mut board, _) = listener.accept().unwrap();
            wire.write(b":GVP#").unwrap();
            let mut got = [0u8; 5];
            board.read_exact(&mut got).unwrap();
            assert_eq!(&got, b":GVP#");
            board.write_all(b"TeenAstro#").unwrap();
            let deadline = wire.now() + Duration::from_secs(5);
            let mut reply = Vec::new();
            while reply.len() < 10 {
                reply.extend(wire.read(deadline).unwrap());
            }
            assert_eq!(reply, b"TeenAstro#");
            let start = wire.now();
            assert!(
                wire.read(start + Duration::from_millis(20))
                    .unwrap()
                    .is_empty()
            );
            assert!(wire.now() >= start + Duration::from_millis(20));
            // A deadline already past: what is in the buffer, without waiting.
            board.write_all(b"1").unwrap();
            std::thread::sleep(Duration::from_millis(20));
            let past = wire.now() - Duration::from_secs(1);
            assert_eq!(wire.read(past).unwrap(), b"1");
            let start = wire.now();
            assert!(wire.read(past).unwrap().is_empty());
            assert!(
                wire.now() < start + Duration::from_secs(1),
                "it did not wait"
            );
            drop(board);
            assert!(wire.read(wire.now() + Duration::from_secs(1)).is_err());
            assert_eq!(wire.describe(), format!("tcp {address}"));
        });
    }
}
