#!/usr/bin/env bash
#
# The build step of the cyclops-ostlite-bench package (cyclops-ostlite-bench.mk): builds
# cyclops-ostlite-bench (crate cyclops-bench, 4_Firmware/bench/) for aarch64-unknown-linux-gnu, from
# the workspace as it is (`--locked`), with the pinned rustc, linked by Buildroot's aarch64 gcc
# against the image's glibc. Pure Rust: no C, no pkg-config.
#
# Checks, each failing the build: rustc is the pinned one (CYCLOPS_RUSTC); the program carries
# rustc's mark (.comment) of that version. Writes into OUT: cyclops-ostlite-bench (unstripped:
# Buildroot strips the installed copy).
#
# Environment: WORKSPACE (4_Firmware/), OUT, TARGET_CC, CYCLOPS_RUSTC, CARGO_HOME, RUSTUP_HOME and
# RUST_TOOLCHAIN (ci/image-ostlite.sh, through ci/rust-env.sh), CYCLOPS_COMMIT (the commit it
# carries).

set -euo pipefail
trap 'echo "cyclops-ostlite-bench: line $LINENO failed: $BASH_COMMAND" >&2' ERR

fail() {
    echo "cyclops-ostlite-bench: $*" >&2
    exit 1
}

for var in WORKSPACE OUT TARGET_CC CYCLOPS_RUSTC CARGO_HOME RUSTUP_HOME RUST_TOOLCHAIN; do
    [ -n "${!var:-}" ] || fail "$var is not set (cyclops-ostlite-bench.mk and ci/image-ostlite.sh set it)"
done
TARGET=aarch64-unknown-linux-gnu
CARGO="$CARGO_HOME/bin/cargo"
RUSTC="$CARGO_HOME/bin/rustc"
[ -x "$CARGO" ] && [ -x "$RUSTC" ] || fail "no rustup proxies in $CARGO_HOME/bin"
export RUSTUP_TOOLCHAIN="$RUST_TOOLCHAIN" RUSTC

cd "$WORKSPACE"
rustc_version="$("$RUSTC" --version)"
[ "$rustc_version" = "$CYCLOPS_RUSTC" ] || fail "rustc in $WORKSPACE is '$rustc_version', not '$CYCLOPS_RUSTC'"

echo "cyclops-ostlite-bench: $TARGET, $rustc_version" >&2
env -u RUSTFLAGS -u CFLAGS -u CXXFLAGS -u LDFLAGS \
    CARGO_TARGET_DIR="$OUT/cargo" \
    CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER="$TARGET_CC" \
    CC_aarch64_unknown_linux_gnu="$TARGET_CC" \
    "$CARGO" build --locked --release --target "$TARGET" -p cyclops-bench --bin cyclops-ostlite-bench ||
    fail "cargo build failed"

program="$OUT/cargo/$TARGET/release/cyclops-ostlite-bench"
[ -x "$program" ] || fail "cargo built no cyclops-ostlite-bench"
readelf -p .comment "$program" | grep -F "rustc version ${rustc_version#rustc }" >/dev/null ||
    fail "the program's .comment does not name $rustc_version"
install -m 0755 "$program" "$OUT/cyclops-ostlite-bench"
echo "cyclops-ostlite-bench: built" >&2
