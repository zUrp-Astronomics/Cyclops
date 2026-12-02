// SOURCE: cyclops — 4_Firmware/bench/build.rs
// AUTHOR: engineer
// DATE: 2026-10-15
// STATUS: active

//! Writes into the binary where it comes from, which its page and its results say:
//!
//! - the commit, from the `CYCLOPS_COMMIT` environment variable, which the image build sets
//!   (`ci/build-image.sh`); `unknown` when it is not set (a plain `cargo build` on a PC);
//! - the version of the rustc that compiles it, asked to that very rustc (`RUSTC`, which cargo
//!   sets for build scripts);
//! - the target triple it is compiled for.

use std::env;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-env-changed=CYCLOPS_COMMIT");
    println!("cargo:rerun-if-changed=build.rs");

    let commit = env::var("CYCLOPS_COMMIT")
        .ok()
        .map(|commit| commit.trim().to_owned())
        .filter(|commit| !commit.is_empty())
        .unwrap_or_else(|| "unknown".to_owned());

    let rustc = env::var("RUSTC").unwrap_or_else(|_| "rustc".to_owned());
    let output = Command::new(&rustc)
        .arg("--version")
        .output()
        .unwrap_or_else(|error| panic!("cannot run `{rustc} --version`: {error}"));
    assert!(
        output.status.success(),
        "`{rustc} --version` failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let rustc_version = String::from_utf8(output.stdout)
        .expect("rustc --version is not UTF-8")
        .trim()
        .to_owned();

    let target = env::var("TARGET").expect("cargo sets TARGET for build scripts");

    println!("cargo:rustc-env=CYCLOPS_BENCH_COMMIT={commit}");
    println!("cargo:rustc-env=CYCLOPS_BENCH_RUSTC={rustc_version}");
    println!("cargo:rustc-env=CYCLOPS_BENCH_TARGET={target}");
}
