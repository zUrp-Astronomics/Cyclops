// SOURCE: cyclops — 4_Firmware/liaison/src/time.rs, the time the liaison establishes
// AUTHOR: engineer
// DATE: 2026-10-17 (the system's clock no longer set, only compared: 2026-10-21, #310)
// STATUS: active

//! **The time** (CT H7 ; propositions 1 and 2, arbitrated by the human on 2026-10-17, and the
//! decision of 2026-10-19, #310). TeenAstro keeps the time; the liaison reads it, says where it
//! comes from, and publishes it — it never writes it on the board, and it never sets the system's
//! clock: chrony owns it.
//!
//! - **Its origin.** *GNSS* when a reading made at home or parked shows byte 3 bits 0, 1 and 2 at
//!   1: the board has set its clock from its receiver. *Set by hand* when a time **and** a date
//!   were relayed and accepted since the board's last start (proposition 1): the relay of the hand
//!   controller (1c) tells it through [`TimeKeeper::manual`], the entry point this module defines.
//!   *Not established* otherwise. The liaison refuses nothing for want of an established time:
//!   that is the pointing's (points 3 and 5); it publishes the time, its origin, whether it is
//!   established.
//! - **The system's clock** ([`SystemClock`]) is only read: at each reading the liaison publishes
//!   how far it is from the board's time (`offset_ms`), even when the time is not established,
//!   marked so. The board gives whole seconds (CT § 5.3): its time is taken as the middle of the
//!   second read, plus the time since the reading.
//! - **Across a restart of the liaison** (proposition 2): the established origin is kept in a
//!   volatile file (under `/run`, lost when the Pi stops), with the board's time then. At the
//!   first opening of the next run, without a restart of the Pi, the origin stays established if
//!   the board's time and the system's still agree within `clock_tolerance`, and the board is not
//!   in the state of a restart (degradation F4). The same rule keeps it across a loss of the
//!   session within one run. Otherwise the time is not established, until a reading at home or
//!   parked shows the GNSS, or a setting by hand.

use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use cyclops_messages::liaison::{
    BoardUtc, ManualMarks, MountStatus, SystemClockState, TimeOrigin, TimeState, event,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// The system's real-time clock, as the liaison reads it: it compares the board's time with it
/// (proposition 2), and never sets it.
pub trait SystemClock {
    /// Its time, seconds since the Unix epoch.
    fn utc(&self) -> f64;
}

/// The system's own clock, `CLOCK_REALTIME`.
#[derive(Clone, Copy, Debug)]
pub struct Realtime;

impl SystemClock for Realtime {
    fn utc(&self) -> f64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0.0, |d| d.as_secs_f64())
    }
}

/// What a setting by hand, relayed and accepted, set (proposition 1). The relay (1c) classifies
/// the frames: `:SL…#` and `:SXT0…#` set the time, `:SC…#` and `:SXT1…#` the date (CT H7);
/// `:SXT2…#`, `:gt#` and `:gs#` both.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Setting {
    Time,
    Date,
    DateAndTime,
}

/// The board's UTC, in seconds since the Unix epoch; `None` when the fields are not a date. The
/// year has two digits: the liaison takes it in the 2000s (the century is Cyclops's to choose,
/// CT § 5.3).
pub fn unix_seconds(utc: &BoardUtc) -> Option<i64> {
    let year = 2000 + i64::from(utc.year2);
    let month = i64::from(utc.month);
    let day = i64::from(utc.day);
    let days_in_month = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) => 29,
        2 => 28,
        _ => return None,
    };
    if utc.year2 > 99 || day < 1 || day > days_in_month {
        return None;
    }
    if utc.hour > 23 || utc.minute > 59 || utc.second > 59 {
        return None;
    }
    Some(
        days_from_civil(year, month, day) * 86_400
            + i64::from(utc.hour) * 3600
            + i64::from(utc.minute) * 60
            + i64::from(utc.second),
    )
}

/// Days since 1970-01-01 of a date of the proleptic Gregorian calendar (H. Hinnant's
/// `days_from_civil`).
fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (month + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// `YYYY-MM-DDTHH:MM:SSZ`.
pub fn iso8601(unix: i64) -> String {
    let days = unix.div_euclid(86_400);
    let secs = unix.rem_euclid(86_400);
    // H. Hinnant's `civil_from_days`.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        secs / 3600,
        secs / 60 % 60,
        secs % 60
    )
}

/// Whether a reading says the board's time is the GNSS's: at home or parked, the receiver
/// present, its fix valid, the clock synchronised on it (CT H7).
pub fn gnss_establishes(s: &MountStatus) -> bool {
    (s.at_home || s.park == 2) && s.gnss.present && s.gnss.valid && s.gnss.time_synced
}

/// The file of proposition 2.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Stored {
    origin: TimeOrigin,
    /// The board's time when it was written.
    board_utc: Option<i64>,
}

/// Writes `bytes` at `path` atomically: a temporary file, synced, renamed (Q5).
pub fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let dir = path.parent().unwrap_or(Path::new("."));
    fs::create_dir_all(dir)?;
    let tmp = path.with_extension("tmp");
    {
        let mut file = File::create(&tmp)?;
        file.write_all(bytes)?;
        file.sync_all()?;
    }
    fs::rename(&tmp, path)?;
    if let Ok(d) = File::open(dir) {
        let _ = d.sync_all();
    }
    Ok(())
}

/// Events the time produces, for the liaison to publish.
pub type TimeEvents = Vec<(&'static str, Value)>;

/// The time the liaison establishes.
#[derive(Debug)]
pub struct TimeKeeper {
    origin: TimeOrigin,
    kept: bool,
    manual: ManualMarks,
    /// The board's UTC at the last reading, and when it ended.
    board: Option<(i64, Duration)>,
    offset_ms: Option<i64>,
    /// The last error writing or removing `file`.
    last_error: Option<String>,
    file: Option<PathBuf>,
    /// The file of the previous run, read at the start, used at the first opening only.
    stored: Option<Stored>,
    tolerance: f64,
}

impl TimeKeeper {
    /// A keeper whose origin survives a restart of the liaison in `file` (proposition 2), if
    /// given.
    pub fn new(file: Option<PathBuf>, tolerance: Duration) -> TimeKeeper {
        let stored = file
            .as_ref()
            .and_then(|f| fs::read(f).ok())
            .and_then(|bytes| serde_json::from_slice::<Stored>(&bytes).ok())
            .filter(|s| s.origin != TimeOrigin::NotEstablished);
        TimeKeeper {
            origin: TimeOrigin::NotEstablished,
            kept: false,
            manual: ManualMarks::default(),
            board: None,
            offset_ms: None,
            last_error: None,
            file,
            stored,
            tolerance: tolerance.as_secs_f64(),
        }
    }

    pub fn established(&self) -> bool {
        self.origin != TimeOrigin::NotEstablished
    }

    /// The board's time now, from the last reading: the middle of the second read, plus the
    /// time since.
    fn board_now(&self, now: Duration) -> Option<f64> {
        self.board
            .map(|(utc, at)| utc as f64 + 0.5 + now.saturating_sub(at).as_secs_f64())
    }

    /// A reading of the board's time, made at `at`, and how far the system's clock is from it.
    fn take_reading(&mut self, at: Duration, status: &MountStatus, clock: &dyn SystemClock) {
        self.board = unix_seconds(&status.utc).map(|utc| (utc, at));
        self.offset_ms = self
            .board_now(at)
            .map(|b| ((clock.utc() - b) * 1000.0).round() as i64);
    }

    fn agrees(&self, now: Duration, clock: &dyn SystemClock) -> bool {
        self.board_now(now)
            .is_some_and(|b| (clock.utc() - b).abs() <= self.tolerance)
    }

    /// At an opening, after its `:GXAS#` read at `at`. `reboot_state`: the reading shows the state
    /// of a restarted board (F4). `first`: the first opening of this run of the liaison.
    pub fn opening(
        &mut self,
        at: Duration,
        status: &MountStatus,
        reboot_state: bool,
        first: bool,
        clock: &dyn SystemClock,
    ) -> TimeEvents {
        let mut events = Vec::new();
        self.take_reading(at, status, clock);
        if reboot_state {
            // The board may have restarted: what was set by hand since its last start is gone.
            self.manual = ManualMarks::default();
        }
        let agree = self.agrees(at, clock);
        let stored = if first { self.stored.take() } else { None };
        let (origin, kept) = if gnss_establishes(status) {
            (TimeOrigin::Gnss, false)
        } else if self.manual.time && self.manual.date {
            (TimeOrigin::Manual, false)
        } else if !reboot_state && agree && self.established() {
            (self.origin, self.kept)
        } else if let Some(stored) = stored.filter(|_| !reboot_state && agree) {
            (stored.origin, true)
        } else {
            (TimeOrigin::NotEstablished, false)
        };
        self.set_origin(origin, kept, &mut events);
        if first && !self.established() {
            self.remove_file();
        }
        events
    }

    /// At every other valid reading.
    pub fn reading(
        &mut self,
        at: Duration,
        status: &MountStatus,
        clock: &dyn SystemClock,
    ) -> TimeEvents {
        let mut events = Vec::new();
        self.take_reading(at, status, clock);
        if gnss_establishes(status) && self.origin != TimeOrigin::Gnss {
            self.set_origin(TimeOrigin::Gnss, false, &mut events);
        }
        events
    }

    /// **The entry point of the setting by hand**, for the relay (1c): a setting of the time,
    /// of the date, or of both, relayed by the liaison and accepted by the board (replied `1`).
    /// A time **and** a date since the board's last start establish the time as set by hand
    /// (proposition 1); the board's new time is read, and published, at the next reading.
    pub fn manual(&mut self, setting: Setting) -> TimeEvents {
        let mut events = Vec::new();
        match setting {
            Setting::Time => self.manual.time = true,
            Setting::Date => self.manual.date = true,
            Setting::DateAndTime => {
                self.manual.time = true;
                self.manual.date = true;
            }
        }
        if self.manual.time && self.manual.date {
            self.set_origin(TimeOrigin::Manual, false, &mut events);
        }
        events
    }

    fn set_origin(&mut self, origin: TimeOrigin, kept: bool, events: &mut TimeEvents) {
        if (origin, kept) == (self.origin, self.kept) {
            return;
        }
        self.origin = origin;
        self.kept = kept;
        events.push((
            event::TIME_ORIGIN,
            json!({ "origin": origin, "established": self.established(), "kept": kept }),
        ));
        if self.established() {
            self.store();
        } else {
            self.remove_file();
        }
    }

    fn store(&mut self) {
        let Some(file) = &self.file else { return };
        let stored = Stored {
            origin: self.origin,
            board_utc: self.board.map(|(utc, _)| utc),
        };
        let bytes = serde_json::to_vec(&stored).expect("a time origin encodes");
        self.last_error = write_atomic(file, &bytes)
            .err()
            .map(|e| format!("{}: {e}", file.display()));
    }

    /// The file removed: an origin no longer established is not kept. A removal that fails is
    /// said in `last_error`, as a write; a file already absent is not an error — the first opening
    /// without an origin removes it whether it is there or not.
    fn remove_file(&mut self) {
        let Some(file) = &self.file else { return };
        self.last_error = match fs::remove_file(file) {
            Ok(()) => None,
            Err(e) if e.kind() == io::ErrorKind::NotFound => None,
            Err(e) => Some(format!("{}: {e}", file.display())),
        };
    }

    /// The time, as published.
    pub fn state(&self) -> TimeState {
        TimeState {
            board_utc: self.board.map(|(utc, _)| utc),
            board_utc_text: self.board.map(|(utc, _)| iso8601(utc)),
            read_at_ns: self.board.map(|(_, at)| at.as_nanos() as u64),
            origin: self.origin,
            established: self.established(),
            kept_across_restart: self.kept,
            manual: self.manual,
            system_clock: SystemClockState {
                offset_ms: self.offset_ms,
                last_error: self.last_error.clone(),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_board_date_reads_as_unix_seconds_and_back() {
        let utc = BoardUtc {
            hour: 21,
            minute: 0,
            second: 0,
            month: 10,
            day: 14,
            year2: 26,
        };
        // The fake mount's default clock, 2026-10-14T21:00:00Z.
        assert_eq!(unix_seconds(&utc), Some(1_792_011_600));
        assert_eq!(iso8601(1_792_011_600), "2026-10-14T21:00:00Z");
        assert_eq!(
            unix_seconds(&BoardUtc {
                month: 2,
                day: 29,
                year2: 28,
                ..utc
            })
            .map(iso8601)
            .as_deref(),
            Some("2028-02-29T21:00:00Z")
        );
        assert_eq!(
            unix_seconds(&BoardUtc {
                month: 2,
                day: 29,
                ..utc
            }),
            None
        );
        assert_eq!(unix_seconds(&BoardUtc { month: 0, ..utc }), None);
        assert_eq!(unix_seconds(&BoardUtc { hour: 24, ..utc }), None);
    }
}
