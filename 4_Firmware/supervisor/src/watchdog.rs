//! **The hardware watchdog** (`7_Docs/contrat-superviseur.md` § 10): the Linux watchdog device
//! the configuration names, opened once at start, fed by the supervisor's turn and by nothing else,
//! disarmed by its clean stop alone.
//!
//! - **Armed** when it is opened ([`arm`]), before any process starts. Named but not opened —
//!   absent, refused, already open —, it is a refusal to start: a watchdog configured that does
//!   not work must not pass for one that does.
//! - **Fed** by [`Watchdog::feed`], one byte that is not `V`, written by the loop's turn
//!   (`Supervisor::turn`): no thread, no timer. A supervisor whose loop no longer turns — frozen,
//!   dead — no longer feeds it, nor does a frozen kernel, and the board restarts at the timeout.
//! - **Disarmed** by [`Watchdog::disarm`], the driver's « magic close » (`V`, then the close),
//!   after the supervisor's clean stop. Nothing else writes `V`: the type has no `Drop` of its own,
//!   so a panic or a death closes the device without it, and the driver keeps counting.
//!
//! **The timeout is the driver's.** It is set by an ioctl (`WDIOC_SETTIMEOUT`), which the crate
//! cannot make: the workspace forbids `unsafe`, the ioctl of rustix (in the lock) is an `unsafe
//! fn`, and the one crate of the watchdog API (`watchdog-device` 0.2.0, MIT) opens nothing but
//! `/dev/watchdog` and `/dev/watchdogN`, never a path of the configuration, for two crates more
//! in the lock (nix 0.27, log) (README, « Dependencies »).
//! The configuration says the timeout the board runs with; the supervisor reads the driver's back
//! from sysfs (`/sys/dev/char/MAJOR:MINOR/timeout`, `CONFIG_WATCHDOG_SYSFS`) before opening the
//! device, and refuses to start if they differ. A device whose driver does not publish it (the
//! legacy node `/dev/watchdog`, a file of the tests) is armed all the same, its timeout said
//! unverified in the journal.

use std::fs::{File, OpenOptions};
use std::io::Write;
use std::os::unix::fs::{FileTypeExt, MetadataExt};
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::supervisor::TICK;

/// What one feed writes: any byte but `V` keeps the device alive and cancels a magic close begun.
pub const FEED: &[u8] = b".";

/// The magic close: `V`, then the close.
pub const MAGIC_CLOSE: &[u8] = b"V";

/// The shortest timeout a configuration takes: 40 turns of [`TICK`]. A turn that a start (fork
/// and exec), a burst of datagrams or the scheduler of a loaded Pi lengthens stays far below it;
/// a loop that has not turned for 2 s is not a loop that runs.
pub const MIN_TIMEOUT: Duration = Duration::from_secs(2);
const _: () = assert!(MIN_TIMEOUT.as_millis() >= 40 * TICK.as_millis());

/// The longest timeout a configuration takes: an hour. Beyond it a frozen board is not watched.
pub const MAX_TIMEOUT: Duration = Duration::from_secs(3_600);

/// The watchdog of the configuration.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WatchdogConfig {
    /// The device, `/dev/watchdog0` on the card (its driver publishes its timeout there).
    pub device: PathBuf,
    /// The driver's timeout, in whole seconds (the driver's unit).
    pub timeout: Duration,
}

/// What sysfs says of the driver's timeout.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReadBack {
    /// The timeout in seconds, and the file it was read from.
    Read { seconds: u64, from: PathBuf },
    /// Not published: why.
    Unread(String),
}

/// glibc's `gnu_dev_major` and `gnu_dev_minor`, on `st_rdev`.
fn major_minor(rdev: u64) -> (u64, u64) {
    let major = ((rdev & 0x0000_0000_000f_ff00) >> 8) | ((rdev & 0xffff_f000_0000_0000) >> 32);
    let minor = (rdev & 0x0000_0000_0000_00ff) | ((rdev & 0x0000_0fff_fff0_0000) >> 12);
    (major, minor)
}

/// The driver's timeout of `device`, read in `sys` (`/sys` on the card). An error: the device
/// cannot be looked at (absent, refused), or its driver published something that is not a number
/// of seconds.
pub fn read_back(device: &Path, sys: &Path) -> Result<ReadBack, String> {
    let meta = std::fs::metadata(device).map_err(|e| format!("{}: {e}", device.display()))?;
    if !meta.file_type().is_char_device() {
        return Ok(ReadBack::Unread("not a character device".to_string()));
    }
    let (major, minor) = major_minor(meta.rdev());
    let from = sys.join(format!("dev/char/{major}:{minor}/timeout"));
    let text = match std::fs::read_to_string(&from) {
        Ok(text) => text,
        Err(e) => {
            return Ok(ReadBack::Unread(format!(
                "{} cannot be read: {e}",
                from.display()
            )));
        }
    };
    match text.trim().parse::<u64>() {
        Ok(seconds) => Ok(ReadBack::Read { seconds, from }),
        Err(_) => Err(format!(
            "{} says {:?}, not a timeout in seconds",
            from.display(),
            text.trim()
        )),
    }
}

/// The open watchdog.
#[derive(Debug)]
pub struct Watchdog {
    file: File,
    device: PathBuf,
    timeout: Duration,
    failing: bool,
}

/// Arms the watchdog of `cfg`: the driver's timeout read back in `sys` first (an error, or a
/// timeout that is not the configuration's, and the device is never opened), then the device
/// opened — from then on the board restarts unless it is fed. Returns it and the journal's line.
pub fn arm(cfg: &WatchdogConfig, sys: &Path) -> Result<(Watchdog, String), String> {
    let device = cfg.device.display();
    let want = cfg.timeout.as_secs();
    let read = read_back(&cfg.device, sys)?;
    let said = match &read {
        ReadBack::Read { seconds, from } if *seconds != want => {
            return Err(format!(
                "the driver's timeout is {seconds} s ({}), the configuration's {want} s",
                from.display()
            ));
        }
        ReadBack::Read { from, .. } => format!("the driver's, read back in {}", from.display()),
        ReadBack::Unread(why) => format!("not read back ({why}): unverified"),
    };
    let file = OpenOptions::new()
        .write(true)
        .open(&cfg.device)
        .map_err(|e| format!("{device} cannot be opened: {e}"))?;
    let line = format!(
        "watchdog armed: {device}, timeout {want} s ({said}); fed at every turn, {} ms at most apart while the loop runs",
        TICK.as_millis()
    );
    Ok((
        Watchdog {
            file,
            device: cfg.device.clone(),
            timeout: cfg.timeout,
            failing: false,
        },
        line,
    ))
}

impl Watchdog {
    /// Feeds it: one write, which never waits on the device. Returns the journal's line when a
    /// feed fails after one that did not, or succeeds again after one that failed; none
    /// otherwise.
    pub fn feed(&mut self) -> Option<String> {
        match (&self.file).write(FEED) {
            Ok(1) if self.failing => {
                self.failing = false;
                Some(format!("watchdog {} fed again", self.device.display()))
            }
            Ok(1) => None,
            Ok(n) => self.fails(&format!("{n} bytes written")),
            Err(e) => self.fails(&e.to_string()),
        }
    }

    fn fails(&mut self, why: &str) -> Option<String> {
        if self.failing {
            return None;
        }
        self.failing = true;
        Some(format!(
            "watchdog {} not fed: {why}; the board restarts {} s after the last feed unless one succeeds",
            self.device.display(),
            self.timeout.as_secs()
        ))
    }

    /// The magic close: `V` written, the device closed. Called once, after the supervisor's clean
    /// stop alone. Returns the journal's line, and whether it succeeded.
    pub fn disarm(self) -> (bool, String) {
        let device = self.device.display().to_string();
        let written = (&self.file).write(MAGIC_CLOSE);
        drop(self.file);
        match written {
            Ok(1) => (
                true,
                format!("watchdog disarmed: V written to {device}, closed (the magic close)"),
            ),
            Ok(n) => (
                false,
                format!(
                    "watchdog not disarmed: {n} bytes written to {device}; the board restarts in {} s",
                    self.timeout.as_secs()
                ),
            ),
            Err(e) => (
                false,
                format!(
                    "watchdog not disarmed: {device}: {e}; the board restarts in {} s",
                    self.timeout.as_secs()
                ),
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Dir(PathBuf);

    impl Dir {
        fn new(tag: &str) -> Dir {
            let dir = std::env::temp_dir().join(format!("cyclops-wd-{tag}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            Dir(dir)
        }
    }

    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// A sysfs of the test's own, publishing `timeout` for /dev/null's numbers (1:3).
    fn sys(dir: &Dir, timeout: &str) -> PathBuf {
        let sys = dir.0.join("sys");
        std::fs::create_dir_all(sys.join("dev/char/1:3")).unwrap();
        std::fs::write(sys.join("dev/char/1:3/timeout"), timeout).unwrap();
        sys
    }

    fn cfg(device: &Path, seconds: u64) -> WatchdogConfig {
        WatchdogConfig {
            device: device.to_path_buf(),
            timeout: Duration::from_secs(seconds),
        }
    }

    #[test]
    fn the_numbers_of_a_device_are_glibcs() {
        assert_eq!(major_minor(0x0103), (1, 3));
        // makedev(250, 0) and makedev(4096, 263), glibc's encoding: the high bits of each number
        // above its low ones.
        assert_eq!(major_minor(0xfa00), (250, 0));
        assert_eq!(major_minor(0x0000_1000_0010_0007), (4096, 263));
    }

    #[test]
    fn the_timeout_is_read_back_where_the_driver_publishes_it() {
        let dir = Dir::new("readback");
        let sys = sys(&dir, "15\n");
        let null = Path::new("/dev/null");
        assert_eq!(
            read_back(null, &sys).unwrap(),
            ReadBack::Read {
                seconds: 15,
                from: sys.join("dev/char/1:3/timeout")
            }
        );
        // A character device whose driver publishes nothing; a plain file.
        let empty = dir.0.join("empty");
        assert!(matches!(
            read_back(null, &empty).unwrap(),
            ReadBack::Unread(why) if why.contains("cannot be read")
        ));
        let plain = dir.0.join("plain");
        std::fs::write(&plain, "").unwrap();
        assert_eq!(
            read_back(&plain, &sys).unwrap(),
            ReadBack::Unread("not a character device".to_string())
        );
        // Absent; not a number.
        let absent = dir.0.join("absent");
        assert!(read_back(&absent, &sys).unwrap_err().contains("absent"));
        let sys = self::sys(&dir, "soon");
        assert!(read_back(null, &sys).unwrap_err().contains("not a timeout"));
    }

    #[test]
    fn a_timeout_the_driver_does_not_have_is_refused_before_the_device_is_opened() {
        let dir = Dir::new("arm");
        let null = Path::new("/dev/null");
        let sys = sys(&dir, "15\n");
        let (_, line) = arm(&cfg(null, 15), &sys).unwrap();
        assert!(
            line.contains("timeout 15 s (the driver's, read back in"),
            "{line}"
        );
        let e = arm(&cfg(null, 10), &sys).unwrap_err();
        assert!(e.contains("the driver's timeout is 15 s"), "{e}");
        assert!(e.contains("the configuration's 10 s"), "{e}");
        // A file whose timeout cannot be read back: refused if it cannot be opened, else armed and
        // said unverified. A directory is never opened for writing, even by root.
        let e = arm(&cfg(&dir.0, 15), &sys).unwrap_err();
        assert!(e.contains("cannot be opened"), "{e}");
        let plain = dir.0.join("plain");
        std::fs::write(&plain, "").unwrap();
        let (_, line) = arm(&cfg(&plain, 15), &sys).unwrap();
        assert!(
            line.contains("not read back (not a character device): unverified"),
            "{line}"
        );
    }

    #[test]
    fn a_feed_is_one_byte_and_only_the_disarm_writes_v() {
        let dir = Dir::new("feed");
        let plain = dir.0.join("watchdog");
        std::fs::write(&plain, "").unwrap();
        let (mut w, _) = arm(&cfg(&plain, 2), &dir.0).unwrap();
        for _ in 0..3 {
            assert_eq!(w.feed(), None);
        }
        assert_eq!(std::fs::read(&plain).unwrap(), b"...");
        let (ok, line) = w.disarm();
        assert!(ok, "{line}");
        assert_eq!(std::fs::read(&plain).unwrap(), b"...V");

        // Dropped, not disarmed: no V.
        let plain = dir.0.join("dropped");
        std::fs::write(&plain, "").unwrap();
        let (mut w, _) = arm(&cfg(&plain, 2), &dir.0).unwrap();
        assert_eq!(w.feed(), None);
        drop(w);
        assert_eq!(std::fs::read(&plain).unwrap(), b".");
    }

    #[test]
    fn a_failed_feed_is_said_once_and_its_recovery_once() {
        // /dev/full refuses every write (ENOSPC).
        let dir = Dir::new("full");
        let full = Path::new("/dev/full");
        let (mut w, _) = arm(&cfg(full, 2), &dir.0).unwrap();
        let first = w.feed().unwrap();
        assert!(
            first.contains("not fed") && first.contains("2 s"),
            "{first}"
        );
        assert_eq!(w.feed(), None);
        // The same descriptor made to succeed: /dev/full's cannot; the recovery is the state's.
        w.failing = true;
        w.file = OpenOptions::new().write(true).open("/dev/null").unwrap();
        assert!(w.feed().unwrap().contains("fed again"));
        assert_eq!(w.feed(), None);
    }
}
