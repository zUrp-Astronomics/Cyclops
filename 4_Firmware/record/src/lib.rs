// SOURCE: cyclops — 4_Firmware/record/src/lib.rs, the session record of Cyclops
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! `cyclops-record`: the session record of Cyclops — the format, its writer, its reader and its
//! replay. Ring 1 of the workshop's `plans/anneaux-noyau.md`: it encodes, decodes and validates,
//! with no policy; its one exception to the rules of the kernel is that it reads and writes the
//! files it is named. No socket, no clock read (dates come from the records), no thread.
//!
//! A session is made of **sources** (the camera, the liaison, the commands; later the measure and
//! the pointing). Each source produces **records**: its name, a kind, a date in ns of
//! `CLOCK_BOOTTIME`, its number in the source, and an **opaque payload** — the bytes of the
//! source's own contract (a message of `cyclops-messages`, a `.cyraw` frame), which this crate
//! never interprets.
//!
//! - [`Writer`]: creates a file and appends records to it; refuses a record whose date or number
//!   goes back for its source; never rewrites; durable when the caller says (`sync`).
//! - [`Reader`]: reads one or several files, cut or altered anywhere; hands out every whole,
//!   sound record, merged in time order with a written tie-break, in bounded memory;
//!   [`Reader::next_until`] is the replay under a virtual clock.
//! - [`format`](mod@format): the bounds of the format a user names; the bytes are `README.md`'s, « The
//!   format ».

mod crc;
pub mod format;
mod name;
mod reader;
mod writer;

pub use name::{Name, NameError};
pub use reader::{Defect, End, OpenError, ReadError, Reader, Record};
pub use writer::{AppendError, Writer};

/// The CRC-32C of the format, public so that the tests can forge the files of other versions.
pub fn crc32c(data: &[u8]) -> u32 {
    crc::crc32c(data)
}
