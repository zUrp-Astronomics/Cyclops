// SOURCE: cyclops — 4_Firmware/solve/src/lib.rs
// AUTHOR: engineer
// DATE: 2026-10-11 (revised 2026-10-19, #268: no JPEG)
// STATUS: active

//! The resolution component of Cyclops: one image in, and out either a **valid solution** —
//! position, orientation, field, matched stars, quality indicators — or a **typed failure** with
//! its reason; in both cases the extraction and solve times, measured apart, and the sensor
//! timestamp of the image when it has one.
//!
//! The solver is tetra3 (tetra3rs, `=0.14.0`), and so is the star extraction. The database is
//! loaded from a file, checked against its record; nothing is downloaded.
//!
//! - [`image`] — the input: a luminance image, or a raw `.cyraw` frame turned into one (by 2×2
//!   superpixel for a Bayer frame, pixel for pixel for a monochrome one).
//! - [`solver`] — the processing of one image under one time bound.
//! - [`validity`] — the three conditions a solution must pass, and their default values.
//! - [`outcome`] — what the processing returns.
//! - [`synthetic`] — star fields rendered from a database's catalogue, to prove resolution
//!   without a sky.
//! - [`star_list`] — the stars of a frame as a text file: the truth of a synthetic frame, or what
//!   the extraction finds in any frame, on the frame's pixel grid.
//! - [`args`] — the command line of the `cyclops-solve` program.
//!
//! `4_Firmware/solve/README.md` describes the choices, and the procedure to run it on the Pi.

pub mod args;
pub mod image;
pub mod outcome;
pub mod solver;
pub mod star_list;
pub mod synthetic;
pub mod validity;
