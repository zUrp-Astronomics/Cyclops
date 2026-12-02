// SOURCE: cyclops — 4_Firmware/bench/src/phd2/mod.rs
// AUTHOR: engineer
// DATE: 2026-10-18 (#195)
// STATUS: active

//! The PHD2 measurement image's program, `cyclops-phd2-bench` (#195): what PHD2 costs in CPU and
//! memory on the Pi Zero 2 W, alone and beside Cyclops's solver (`4_Firmware/image/README.md`,
//! "The PHD2 measurement image"). It shares the crate of the measurement image's program — its
//! `/proc` and `/sys` readers ([`crate::system`]), its `key=value` lines ([`crate::kv`]), its
//! manifests of frames ([`crate::manifest`]), its judge of a solution ([`crate::measure`]), its
//! keeping of measurements on the card ([`crate::run`]: `runs/<n>/status`) and its http reading
//! ([`crate::http::read_head`]) — and nothing of it changes for this one.
//!
//! - [`json`], [`rpc`]: PHD2's JSON-RPC API, without a dependency;
//! - [`procfs`], [`sampler`]: the samples, one a second;
//! - [`solver`]: cyclops-solve beside PHD2, one frame a second;
//! - [`scenario`]: one scenario, from a cold start of PHD2 to its stop;
//! - [`summary`]: what a scenario's files say, in a few lines;
//! - [`site`]: the runs on the card and the http page.

pub mod json;
pub mod procfs;
pub mod rpc;
pub mod sampler;
pub mod scenario;
pub mod site;
pub mod solver;
pub mod summary;
