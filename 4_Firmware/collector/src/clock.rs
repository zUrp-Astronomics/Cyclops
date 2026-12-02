// SOURCE: cyclops — 4_Firmware/collector/src/clock.rs, the clock that dates in Cyclops
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! `CLOCK_BOOTTIME`, in nanoseconds: the kernel's monotonic clock counted from boot, suspend
//! included — the clock of every date of Cyclops (`7_Docs/contrat-socket-liaison.md` § 0, « Les
//! instants »). std does not read it; rustix does, without `unsafe` here.

use rustix::time::{ClockId, clock_gettime};

/// Now, on `CLOCK_BOOTTIME`, in nanoseconds.
pub fn boottime_ns() -> u64 {
    let t = clock_gettime(ClockId::Boottime);
    let secs = u64::try_from(t.tv_sec).unwrap_or(0);
    let nanos = u64::try_from(t.tv_nsec).unwrap_or(0);
    secs.saturating_mul(1_000_000_000).saturating_add(nanos)
}
