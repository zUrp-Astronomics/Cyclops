//! The UTC time, from the browser: the Pi Zero 2 W has no real-time clock, and in the field no NTP.
//!
//! When the page opens, it sends the browser's time (`POST /time?unix_ms=N`). If the Pi's clock
//! agrees with it within [`AGREEMENT`], the Pi's clock is kept: it has been set already (NTP at
//! home, or an earlier page). Otherwise the Pi's clock is set from the browser's
//! (`clock_settime`, with `--set-clock`, root only); if it cannot be, the browser's time is kept
//! beside it, as an offset, and the frames are dated by it all the same.
//!
//! Before any browser time in a run of the program, the UTC time is **not known**: the Pi's clock
//! may be its build's date, and nothing on the card tells it from a right one.

use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Within this, the Pi's clock and the browser's agree: the Pi's is kept.
pub const AGREEMENT: Duration = Duration::from_secs(2);

/// Where the UTC time comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// The Pi's clock, which agreed with a browser's.
    PiClock,
    /// The Pi's clock, set from a browser's.
    SetFromBrowser,
    /// A browser's time, kept as an offset to the Pi's clock, which could not be set.
    BrowserOffset,
}

impl Source {
    pub fn name(self) -> &'static str {
        match self {
            Source::PiClock => "the Pi's clock, which agreed with the browser's",
            Source::SetFromBrowser => "the Pi's clock, set from the browser's",
            Source::BrowserOffset => "the browser's time (the Pi's clock not set)",
        }
    }
}

/// The UTC time as this program knows it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Clock {
    /// Added to the Pi's clock: the browser's time minus the Pi's, when the Pi's could not be set.
    pub offset_ms: i64,
    /// `None` until a browser's time came.
    pub source: Option<Source>,
}

/// The Pi's clock, milliseconds since the Unix epoch.
pub fn system_ms() -> i64 {
    match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(d) => i64::try_from(d.as_millis()).unwrap_or(i64::MAX),
        Err(e) => -i64::try_from(e.duration().as_millis()).unwrap_or(i64::MAX),
    }
}

/// Sets the Pi's clock (`CLOCK_REALTIME`) to `unix_ms`: root only (`CAP_SYS_TIME`).
pub fn set_system_clock(unix_ms: i64) -> Result<(), String> {
    let timespec = rustix::time::Timespec {
        tv_sec: unix_ms.div_euclid(1000),
        tv_nsec: unix_ms.rem_euclid(1000) * 1_000_000,
    };
    rustix::time::clock_settime(rustix::time::ClockId::Realtime, timespec)
        .map_err(|error| format!("clock_settime: {error}"))
}

impl Clock {
    /// The UTC time now, if known.
    pub fn now_ms(&self) -> Option<i64> {
        self.source.map(|_| system_ms() + self.offset_ms)
    }

    /// The UTC time of the instant `at`, if known.
    pub fn at_ms(&self, at: Instant) -> Option<i64> {
        let ago = i64::try_from(at.elapsed().as_millis()).unwrap_or(i64::MAX);
        self.now_ms().map(|now| now - ago)
    }

    /// Takes a browser's time, `browser_ms`, against the Pi's clock `system_ms`: keeps the Pi's
    /// clock if they agree, else sets it through `set` (when `may_set`), else keeps the browser's
    /// time as an offset. What it did, for the page and the journal.
    pub fn take_browser_time(
        &mut self,
        browser_ms: i64,
        system_ms: i64,
        may_set: bool,
        set: impl FnOnce(i64) -> Result<(), String>,
    ) -> String {
        let off_ms = browser_ms - system_ms;
        let off = format!("{:.1} s", off_ms as f64 / 1000.0);
        if off_ms.unsigned_abs() <= AGREEMENT.as_millis() as u64 {
            self.offset_ms = 0;
            self.source = Some(Source::PiClock);
            return format!("the Pi's clock agrees with the browser's ({off}): kept");
        }
        let refused = if may_set {
            match set(browser_ms) {
                Ok(()) => {
                    self.offset_ms = 0;
                    self.source = Some(Source::SetFromBrowser);
                    return format!("the Pi's clock set from the browser's (it was {off} off)");
                }
                Err(error) => error,
            }
        } else {
            "--set-clock not given".to_string()
        };
        self.offset_ms = off_ms;
        self.source = Some(Source::BrowserOffset);
        format!(
            "the Pi's clock is {off} off the browser's and was not set ({refused}): the browser's time is kept beside it"
        )
    }
}
