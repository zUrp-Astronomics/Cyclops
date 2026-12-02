// SOURCE: cyclops — 4_Firmware/camview-bench/src/lib.rs
// AUTHOR: engineer
// DATE: 2026-10-17 (#151)
// STATUS: active — bench tool, throwaway

//! `camview-bench`, the live camera view of the hand controller's image (#151): a bench tool, not
//! the product. Its program, its anchors in the repository and how it leaves: `src/main.rs`.
//!
//! - [`raw`]: a raw frame (`R10_CSI2P`), its two views, the contrast stretch, the sharpness, BMP;
//! - [`frames`]: the frames `cam` writes in RAM, read as they come, the older ones deleted;
//! - [`capture`]: `cam`, its capture script (the sensor bounded to one frame a second, the
//!   auto-exposure off), started and started again, and the loop that reads its frames;
//! - [`hub`]: what the threads share — the recent raw frames, the state of each;
//! - [`camlog`]: what `cam` says of its frames (`--metadata`), its camera, its libcamera;
//! - [`solving`]: the resolution of the newest frame by `cyclops-solve`, on its own thread;
//! - [`sky`]: the alt-az of the solved centre, at a time and a site;
//! - [`clock`]: the UTC time, from the browser;
//! - [`save`]: the frames saved, on demand or continuously, as `.cyraw` with their sidecar, above
//!   a floor of free space;
//! - [`http`]: the page and its server.

pub mod camlog;
pub mod capture;
pub mod clock;
pub mod frames;
pub mod http;
pub mod hub;
pub mod raw;
pub mod save;
pub mod sky;
pub mod solving;
