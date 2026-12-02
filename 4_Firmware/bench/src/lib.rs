// SOURCE: cyclops — 4_Firmware/bench/src/lib.rs
// AUTHOR: engineer
// DATE: 2026-10-15
// STATUS: active

//! The measurement program of the Buildroot measurement image (`4_Firmware/image/README.md`):
//! which compilation of cyclops-solve is fastest, and lightest in memory, on the Pi Zero 2 W's
//! Cortex-A53.
//!
//! - [`run`]: on the card, every variant on every frame, interleaved, round after round, with the
//!   temperature and frequency around each variant; the results kept on the card;
//! - [`http`]: the page, plain text — the progress while it measures, then the results;
//! - [`measure`]: one pass, one process, and whether its result is right; the image build uses it
//!   too (`cyclops-bench verify`), under qemu, before a variant goes into the image;
//! - [`report`]: the text of the progress, the results and the records;
//! - [`system`]: what `/proc` and `/sys` say of the board;
//! - [`manifest`], [`kv`], [`stats`]: the manifests, the `key=value` lines, the medians;
//! - [`phd2`]: the PHD2 measurement image's program, `cyclops-phd2-bench` (#195), which uses the
//!   modules above and changes none of them;
//! - [`ostlite`]: the OST-lite measurement image's program, `cyclops-ostlite-bench` (#499), which
//!   uses them too.

pub mod http;
pub mod kv;
pub mod manifest;
pub mod measure;
pub mod ostlite;
pub mod phd2;
pub mod report;
pub mod run;
pub mod stats;
pub mod system;

/// The commit of the repository the binary was built from (`unknown` outside the image build).
pub const COMMIT: &str = env!("CYCLOPS_BENCH_COMMIT");
/// What the rustc that compiled the binary says of itself (`rustc --version`).
pub const RUSTC: &str = env!("CYCLOPS_BENCH_RUSTC");
/// The target triple the binary was compiled for.
pub const TARGET: &str = env!("CYCLOPS_BENCH_TARGET");

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rustc_written_in_the_binary_is_the_pinned_one() {
        let toolchain = include_str!("../../rust-toolchain.toml");
        let channel = toolchain
            .lines()
            .find_map(|line| line.strip_prefix("channel = \""))
            .and_then(|rest| rest.strip_suffix('"'))
            .expect("a channel in rust-toolchain.toml");
        assert!(
            RUSTC.starts_with(&format!("rustc {channel} ")),
            "{RUSTC} is not rustc {channel}"
        );
    }
}
