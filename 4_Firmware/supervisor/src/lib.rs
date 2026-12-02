// SOURCE: cyclops — 4_Firmware/supervisor/src/lib.rs, the supervisor of Cyclops's processes
// AUTHOR: engineer
// DATE: 2026-10-21
// STATUS: active

//! `cyclops-supervisor`: starts each of Cyclops's processes, reads the heartbeat of those that
//! beat, stops the one that no longer beats (SIGTERM, a delay, SIGKILL), starts again with a
//! bounded backoff any that dies, and writes all of it to the system's journal. Its contract is
//! `7_Docs/contrat-superviseur.md`; the README beside this crate says how it runs and what its
//! tests prove.
//!
//! - [`config`]: the configuration, validated as it is read.
//! - [`journal`]: the lines to the system's journal, never waiting.
//! - [`signals`]: the signals the loop sends, the kernel's or a substitute.
//! - [`supervisor`]: the loop.
//! - [`watchdog`]: the hardware watchdog the loop feeds.

pub mod config;
pub mod journal;
pub mod signals;
pub mod supervisor;
pub mod watchdog;

pub use config::{Config, Process};
pub use signals::{Kernel, Signals};
pub use supervisor::Supervisor;
