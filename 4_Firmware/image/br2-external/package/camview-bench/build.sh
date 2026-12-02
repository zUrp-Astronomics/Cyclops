#!/usr/bin/env bash
# SOURCE: cyclops — 4_Firmware/image/br2-external/package/camview-bench/build.sh
# AUTHOR: engineer
# DATE: 2026-10-17 (#151)
# STATUS: active — a bench tool, throwaway (its anchors: 4_Firmware/camview-bench/src/main.rs)
#
# The build step of the camview-bench package (camview-bench.mk): builds camview-bench for
# aarch64-unknown-linux-gnu, from the workspace as it is (`--locked`), with the pinned rustc,
# linked by Buildroot's aarch64 gcc against the image's glibc — package/cyclops-lx200/build.sh's
# way. Pure Rust: the workspace's own crates (cyclops-solve and its tetra3, cyclops-capture's
# library) and rustix, all linked in.
#
# Checks, each failing the build: rustc is the pinned one (CYCLOPS_RUSTC); the program carries
# rustc's mark (.comment) of that version. Writes OUT/camview-bench (unstripped: Buildroot strips
# the installed copy).
#
# Environment: WORKSPACE (4_Firmware/), OUT, TARGET_CC, CYCLOPS_RUSTC.

set -euo pipefail
trap 'echo "camview-bench: line $LINENO failed: $BASH_COMMAND" >&2' ERR

fail() {
    echo "camview-bench: $*" >&2
    exit 1
}

for var in WORKSPACE OUT TARGET_CC CYCLOPS_RUSTC; do
    [ -n "${!var:-}" ] || fail "$var is not set (camview-bench.mk and ci/image-camera.sh set it)"
done
TARGET=aarch64-unknown-linux-gnu

cd "$WORKSPACE"
rustc_version="$(rustc --version)"
[ "$rustc_version" = "$CYCLOPS_RUSTC" ] || fail "rustc in $WORKSPACE is '$rustc_version', not '$CYCLOPS_RUSTC'"

echo "camview-bench: $TARGET, $rustc_version" >&2
env -u RUSTFLAGS -u CFLAGS -u CXXFLAGS -u LDFLAGS \
    CARGO_TARGET_DIR="$OUT/cargo" \
    CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER="$TARGET_CC" \
    CC_aarch64_unknown_linux_gnu="$TARGET_CC" \
    cargo build --locked --release --target "$TARGET" -p cyclops-camview-bench --bins ||
    fail "cargo build failed"

program="$OUT/cargo/$TARGET/release/camview-bench"
[ -x "$program" ] || fail "cargo built no camview-bench"
readelf -p .comment "$program" | grep -F "rustc version ${rustc_version#rustc }" >/dev/null ||
    fail "camview-bench's .comment does not name $rustc_version"
install -m 0755 "$program" "$OUT/camview-bench"
echo "camview-bench: built" >&2
