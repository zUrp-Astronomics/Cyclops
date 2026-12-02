#!/usr/bin/env bash
# The build step of the cyclops-processes package (cyclops-processes.mk): builds cyclops-supervisor,
# cyclops-liaison and cyclops-collector for aarch64-unknown-linux-gnu, from the workspace as it is (`--locked`), with
# the pinned rustc, linked by Buildroot's aarch64 gcc against the image's glibc — the toolchain the
# camera's programs are built with (package/cyclops-camera/build.sh). Pure Rust: no C of their own,
# no pkg-config, no bindgen.
#
# Checks, each failing the build: rustc is the pinned one (CYCLOPS_RUSTC); every program carries
# rustc's mark (.comment) of that version. Writes into OUT: cyclops-supervisor, cyclops-liaison,
# cyclops-collector (unstripped: Buildroot strips the installed copies).
#
# Environment: WORKSPACE (4_Firmware/), OUT, TARGET_CC, CYCLOPS_RUSTC (the `rustc --version`
# ci/image-camera.sh pinned).

set -euo pipefail
trap 'echo "cyclops-processes: line $LINENO failed: $BASH_COMMAND" >&2' ERR

fail() {
    echo "cyclops-processes: $*" >&2
    exit 1
}

for var in WORKSPACE OUT TARGET_CC CYCLOPS_RUSTC; do
    [ -n "${!var:-}" ] || fail "$var is not set (cyclops-processes.mk and ci/image-camera.sh set it)"
done
TARGET=aarch64-unknown-linux-gnu
PROGRAMS=(cyclops-supervisor cyclops-liaison cyclops-collector)

cd "$WORKSPACE"
rustc_version="$(rustc --version)"
[ "$rustc_version" = "$CYCLOPS_RUSTC" ] || fail "rustc in $WORKSPACE is '$rustc_version', not '$CYCLOPS_RUSTC'"

echo "cyclops-processes: ${PROGRAMS[*]}, $TARGET, $rustc_version" >&2
env -u RUSTFLAGS -u CFLAGS -u CXXFLAGS -u LDFLAGS \
    CARGO_TARGET_DIR="$OUT/cargo" \
    CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER="$TARGET_CC" \
    CC_aarch64_unknown_linux_gnu="$TARGET_CC" \
    cargo build --locked --release --target "$TARGET" \
    -p cyclops-supervisor --bin cyclops-supervisor -p cyclops-liaison --bin cyclops-liaison \
    -p cyclops-collector --bin cyclops-collector ||
    fail "cargo build failed"

release="$OUT/cargo/$TARGET/release"
for program in "${PROGRAMS[@]}"; do
    [ -x "$release/$program" ] || fail "cargo built no $program"
    readelf -p .comment "$release/$program" | grep -F "rustc version ${rustc_version#rustc }" >/dev/null ||
        fail "$program's .comment does not name $rustc_version"
    install -m 0755 "$release/$program" "$OUT/$program"
done
echo "cyclops-processes: built" >&2
