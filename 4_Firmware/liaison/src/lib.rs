// SOURCE: cyclops — 4_Firmware/liaison/src/lib.rs, the liaison process
// AUTHOR: engineer
// DATE: 2026-10-17 (the relay, 1c: 2026-10-17, #147; the rate offset: 2026-10-18, #163; the unit tests' bound in real time: 2026-10-18, #213; the time only published: 2026-10-21, #310)
// STATUS: active

//! `cyclops-liaison`: **the liaison**, the process that is the only writer on the TeenAstro
//! board's hand-controller line (`7_Docs/contrat-teenastro.md`, « CT », § 0). It keeps the exchange
//! discipline (D1 to D5), the session and the state of the mount, establishes the time, and
//! publishes all of it on its local socket (`7_Docs/contrat-socket-liaison.md`) without ever
//! waiting for anybody. The pointing asks it for operations, not frames (Q1 of the architecture
//! note); it relays the frames of the hand controller (1c), on the same line, under the same
//! discipline, through the same queue, and runs the stop line of the user's lane (1d exposes the
//! lane on the socket).
//!
//! - [`engine`]: [`Liaison`], its loop, the discipline, the session, the publication;
//! - [`wire`]: the line — any byte stream — and the clock it is timed on;
//! - [`frame`]: the frames the liaison may send, the readings of the closed set;
//! - [`relay`]: the relay's listening point for the hand controller, one connection at a time;
//! - [`lx200`]: the reply form of any frame of the hand controller, TeenAstro's table;
//! - [`gesture`]: what the liaison reads of the hand controller's frames (CT § 13.2);
//! - [`lane`]: the frames of the user's lane the liaison sends today: its stop line;
//! - [`gxas`]: `:GXAS#`, checked and decoded;
//! - [`gxcs`]: `:GXCS#`, checked, its two motors decoded;
//! - [`residue`]: what the lone `#` of the opening made the board say;
//! - [`time`]: the time, its origin, how far the system's clock is from it (never set: #310);
//! - [`ops`]: the table of the operations;
//! - [`rate`]: what the liaison keeps of the rate offset: its owner, the lease, the mark;
//! - [`commissioning`]: the reading of the commissioning, its four points and `done`, and the
//!   configuration of the motors read with it;
//! - [`server`]: the socket;
//! - [`journal`]: the lines for the human, on stderr, never waited for, lost and counted when the
//!   reader is gone or lags (the collector compiles the same file);
//! - [`config`]: the parameters.
//!
//! The README beside this crate says how to run it, what it publishes, the relay, and what is
//! left to 1d and the board.

pub mod commissioning;
pub mod config;
pub mod engine;
pub mod frame;
pub mod gesture;
pub mod gxas;
pub mod gxcs;
pub mod journal;
pub mod lane;
pub mod lx200;
pub mod ops;
pub mod rate;
#[cfg(test)]
mod real_time;
pub mod relay;
pub mod residue;
pub mod server;
pub mod time;
pub mod wire;

pub use config::Config;
pub use engine::{Liaison, Paths};
pub use time::{Realtime, Setting, SystemClock};
pub use wire::{Endpoint, FdWire, Wire};
