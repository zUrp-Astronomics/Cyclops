// SOURCE: cyclops — 4_Firmware/corpus/src/lib.rs
// AUTHOR: engineer
// DATE: 2026-10-12 (revised 2026-10-19, #268: `jpeg`)
// STATUS: active

//! The real-sky corpus of `cyclops-solve`: a few real images of the sky, pinned by fingerprint,
//! each solved by `cyclops-solve` at its default parameters but the time bound, which it runs
//! without (`check::params`), and judged against a reference solution independent of tetra3
//! (astrometry.net's `solve-field`). A host tool, run by the CI job `corpus`
//! (`4_Firmware/ci/real-corpus.sh`); it needs the network there, and nothing of it runs on the
//! Pi.
//!
//! - [`manifest`] — the images, their fingerprints, the band rule, the floor and the known
//!   failures (`corpus.txt`, compiled in).
//! - [`jpeg`] — how a JPEG of the corpus becomes the luminance image `cyclops-solve` solves.
//! - [`reference`] — the reference solution of an image, read through astrometry.net's tools.
//! - [`fits`] — the few lines of FITS that reading the reference's matched stars needs.
//! - [`judge`] — when a solution is right: the tolerances.
//! - [`check`] — the run of the corpus, its report, and what the job asserts.
//! - [`args`] — the command line of the `cyclops-corpus` tool.
//!
//! `4_Firmware/corpus/README.md` gives the provenance and licence of every image, the reasons of
//! every tolerance, and the replay command.

pub mod args;
pub mod check;
pub mod fits;
pub mod jpeg;
pub mod judge;
pub mod manifest;
pub mod reference;
