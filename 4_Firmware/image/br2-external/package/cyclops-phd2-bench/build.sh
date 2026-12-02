#!/usr/bin/env bash
# SOURCE: cyclops — 4_Firmware/image/br2-external/package/cyclops-phd2-bench/build.sh
# AUTHOR: engineer
# DATE: 2026-10-18 (#195)
# STATUS: active
#
# The build step of the cyclops-phd2-bench package (cyclops-phd2-bench.mk): builds
# cyclops-phd2-bench (crate cyclops-bench, 4_Firmware/bench/) and cyclops-solve (crate
# cyclops-solve, without the camera: it reads the frames from files) for aarch64-unknown-linux-gnu,
# from the workspace as it is (`--locked`), with the pinned rustc, linked by Buildroot's aarch64 gcc
# against the image's glibc. Pure Rust: no C, no pkg-config.
#
# The pinned rustc, explicitly: GTK 3 brings Buildroot's own host Rust into this image's build
# (host-librsvg), and Buildroot puts its host directory first in PATH, so a bare `cargo` could be
# Buildroot's. cargo and rustc are taken from rustup's proxies ($CARGO_HOME/bin, set by
# ci/rust-env.sh), on the toolchain rust-toolchain.toml pins (RUST_TOOLCHAIN).
#
# Checks, each failing the build: rustc is the pinned one (CYCLOPS_RUSTC); both programs carry
# rustc's mark (.comment) of that version. Writes into OUT: cyclops-phd2-bench, cyclops-solve
# (unstripped: Buildroot strips the installed copies).
#
# Environment: WORKSPACE (4_Firmware/), OUT, TARGET_CC, CYCLOPS_RUSTC, CARGO_HOME, RUSTUP_HOME and
# RUST_TOOLCHAIN (ci/image-phd2.sh, through ci/rust-env.sh), CYCLOPS_COMMIT (the commit the
# programs carry).

set -euo pipefail
trap 'echo "cyclops-phd2-bench: line $LINENO failed: $BASH_COMMAND" >&2' ERR

fail() {
    echo "cyclops-phd2-bench: $*" >&2
    exit 1
}

for var in WORKSPACE OUT TARGET_CC CYCLOPS_RUSTC CARGO_HOME RUSTUP_HOME RUST_TOOLCHAIN; do
    [ -n "${!var:-}" ] || fail "$var is not set (cyclops-phd2-bench.mk and ci/image-phd2.sh set it)"
done
TARGET=aarch64-unknown-linux-gnu
CARGO="$CARGO_HOME/bin/cargo"
RUSTC="$CARGO_HOME/bin/rustc"
[ -x "$CARGO" ] && [ -x "$RUSTC" ] || fail "no rustup proxies in $CARGO_HOME/bin"
export RUSTUP_TOOLCHAIN="$RUST_TOOLCHAIN" RUSTC

cd "$WORKSPACE"
rustc_version="$("$RUSTC" --version)"
[ "$rustc_version" = "$CYCLOPS_RUSTC" ] || fail "rustc in $WORKSPACE is '$rustc_version', not '$CYCLOPS_RUSTC'"

echo "cyclops-phd2-bench: cyclops-phd2-bench and cyclops-solve, $TARGET, $rustc_version" >&2
env -u RUSTFLAGS -u CFLAGS -u CXXFLAGS -u LDFLAGS \
    CARGO_TARGET_DIR="$OUT/cargo" \
    CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER="$TARGET_CC" \
    CC_aarch64_unknown_linux_gnu="$TARGET_CC" \
    "$CARGO" build --locked --release --target "$TARGET" \
    -p cyclops-bench --bin cyclops-phd2-bench -p cyclops-solve --bin cyclops-solve ||
    fail "cargo build failed"

release="$OUT/cargo/$TARGET/release"
for program in cyclops-phd2-bench cyclops-solve; do
    [ -x "$release/$program" ] || fail "cargo built no $program"
    readelf -p .comment "$release/$program" | grep -F "rustc version ${rustc_version#rustc }" >/dev/null ||
        fail "$program's .comment does not name $rustc_version"
    install -m 0755 "$release/$program" "$OUT/$program"
done
echo "cyclops-phd2-bench: built" >&2
