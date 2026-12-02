// SOURCE: cyclops — 4_Firmware/lx200/src/lib.rs, the LX200 server of the apps and the TCP spy
// AUTHOR: engineer
// DATE: 2026-10-17
// STATUS: active

//! `cyclops-lx200`: the LX200 server Cyclops serves to the apps (SkySafari, Stellarium Mobile
//! PLUS, Luminos; INDI), on ports 4030 and 9999, and the TCP spy that captures what an app and a
//! server say to each other (the trial E-3 of the daemon's plan). The README of the crate says what
//! the server answers, from where, and what is provisional.
//!
//! - [`codec`]: TeenAstro's codec of the values, ported from `CommandCodec.cpp`;
//! - [`frame`]: the reading of the frames of a connection;
//! - [`server`]: the protocol ([`server::Session`]), the shared state and the target rule, the
//!   listeners;
//! - [`mount`]: the boundary with what the server serves — a simulated position for the trial
//!   ([`sim`]), the daemon's state at point 3;
//! - [`astro`]: time, sidereal time, precession, horizon;
//! - [`journal`]: the journal of the server and of the spy, and its reader;
//! - [`spy`]: the spy.

pub mod astro;
pub mod codec;
pub mod frame;
pub mod journal;
pub mod mount;
pub mod server;
pub mod sim;
pub mod spy;
