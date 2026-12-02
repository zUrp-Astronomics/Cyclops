// SOURCE: cyclops — 4_Firmware/capture/src/lib.rs
// AUTHOR: engineer
// DATE: 2026-10-11
// STATUS: active

//! The part of `cyclops-capture` that needs no camera: the command line, the frame file format,
//! and the reading of what libcamera reports. It builds and is tested on any PC.
//!
//! The camera code itself lives in the binary (`src/main.rs`, `src/camera.rs`), behind the
//! `camera` feature, because it links against libcamera.

pub mod args;
pub mod frame_file;
pub mod settings;
