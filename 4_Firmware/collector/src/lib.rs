// SOURCE: cyclops — 4_Firmware/collector/src/lib.rs, the collector
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! `cyclops-collector`: a process of ring 2 (the workshop's `plans/anneaux-noyau.md`). It is a
//! client of the liaison's socket (`7_Docs/contrat-socket-liaison.md`) and writes what it
//! receives, line for line, into the session record of `cyclops-record`, in the files of a
//! directory; every loss it sees is a record of its own. It owns those files, and nothing else.
//!
//! - [`Collector`]: its loop, one [`Collector::turn`] at a time — the heartbeat, the `sync`, the
//!   connection, the lines.
//! - [`files`]: the files of a session, their names, a new one at a size, after an I/O error, or
//!   for a new run of the liaison; the boot's identity each starts with; the free-space floor no
//!   write goes below.
//! - [`journal`]: the collector's lines for the human, on stderr, never waited for, lost and
//!   counted when the reader is gone or lags — the liaison's own source file, compiled here.
//!
//! The sources, the holes, the durability, the names: `README.md` beside this crate.

mod clock;
mod collector;
pub mod files;
// The liaison's journal, the same file: the collector does not depend on the liaison's crate, and
// a second copy would drift (liaison/src/journal.rs, its head).
#[path = "../../liaison/src/journal.rs"]
pub mod journal;

pub use clock::boottime_ns;
pub use collector::{
    BOOT, Collector, Config, RETRY, SOURCE_COLLECTOR, SOURCE_EVENT, SOURCE_LIAISON, SOURCE_STATE,
    hole,
};
pub use files::{Fatal, Free, Space, Statvfs};
