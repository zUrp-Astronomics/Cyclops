#!/usr/bin/env bash
# Cross-builds the workspace for Raspberry Pi OS Lite 64-bit, Debian 13 "trixie" (arm64), against
# the Pi's own libcamera, and checks what it built: the « Suite » of the CI job `pi-camera`
# (.gitea/workflows/ci.yml), and the same command by hand, after the same recipes
# (4_Firmware/capture/README.md, "Build"). Run from the repository's root:
#
#   bash 4_Firmware/ci/build-pi.sh
#
# It installs nothing and downloads nothing. What it builds with, the steps of the job's chains
# have posed, and it takes them where they put them:
#   · the toolchain of 4_Firmware/rust-toolchain.toml with the `rust-std` of aarch64-unknown-linux-gnu
#     (its `targets`), on the PATH, and the crates of Cargo.lock, offline: scripts/ci/recettes/rust.sh;
#   · clang-18, lld-18, llvm-18, libclang, pkg-config and qemu-user of 4_Firmware/pi/hote/paquets-ci,
#     on the PATH: scripts/ci/recettes/apt.sh;
#   · the sysroot of 4_Firmware/pi/sysroot-ci, the Pi's libraries, libcamera at the pinned version
#     and the libc of Raspberry Pi's rebuild among them, by SYSROOT_ARM64:
#     scripts/ci/recettes/sysroot.sh.
# A prerequisite missing stops it with the code 75 (« prerequisite unavailable »), before anything
# is built.
#
# libcamera's version is not written here: it is read from the `deb` line of libcamera-dev in
# 4_Firmware/pi/sysroot-ci, the only place of that version and of the three packages' sums (why they
# are pinned, and never float: that file's head). The sysroot must carry the three packages at that
# version, and pkg-config must report it: libcamera-sys generates part of its bindings from the
# version pkg-config reports, and code that compiles against another libcamera proves nothing.
#
# Does: clippy with warnings as errors on all the code, camera code included, for the Pi target;
# then the release build. Leaves in 4_Firmware/target/pi/ the two programs that run on the Pi —
# cyclops-capture (camera, links libcamera) and cyclops-solve (plate solving, does not) — and
# BUILD-INFO.txt. Each is checked: an aarch64 executable (`file`); cyclops-capture needs
# libcamera.so.0.7; both start under qemu-aarch64 against the sysroot and print their usage, which
# needs no camera (the dynamic loader has then found every library they need in the sysroot).

set -euo pipefail

TARGET=aarch64-unknown-linux-gnu
FIRMWARE_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
PI_DIR="$FIRMWARE_DIR/pi"

fail() {
    echo "build-pi: $*" >&2
    exit 1
}

unavailable() {
    echo "build-pi: prerequisite unavailable: $*" >&2
    exit 75
}

# The prerequisites, all before anything is built.
[ -f "${SYSROOT_ARM64:-}/usr/lib/aarch64-linux-gnu/libc.so.6" ] ||
    unavailable "the arm64 sysroot of 4_Firmware/pi/sysroot-ci (SYSROOT_ARM64, the step « Outils — sysroot »)"
for tool in clang-18 clang++-18 ld.lld-18 llvm-ar-18 llvm-readelf-18 pkg-config file qemu-aarch64; do
    command -v "$tool" >/dev/null ||
        unavailable "$tool, of the host's set 4_Firmware/pi/hote/paquets-ci (the step « Outils — apt »)"
done
channel="$(sed -n 's/^channel *= *"\(.*\)"$/\1/p' "$FIRMWARE_DIR/rust-toolchain.toml")"
command -v cargo >/dev/null && command -v cargo-clippy >/dev/null &&
    [ "$(cargo -V | cut -d' ' -f2)" = "$channel" ] && [ "$(rustc -V | cut -d' ' -f2)" = "$channel" ] ||
    unavailable "cargo, rustc and clippy $channel, the toolchain of rust-toolchain.toml, on the PATH (the step « Outils — Rust »)"
[ -d "$(rustc --print sysroot)/lib/rustlib/$TARGET/lib" ] ||
    unavailable "the rust-std of $TARGET in the toolchain $channel (the targets of rust-toolchain.toml, the step « Outils — Rust »)"
(cd "$FIRMWARE_DIR" && cargo fetch --locked >/dev/null) ||
    unavailable "the crates of Cargo.lock (the step « Dépendances — Rust »)"

# libcamera's version, from the declaration: the version of the one `deb` line of libcamera-dev.
mapfile -t dev_debs < <(sed -n 's|^deb [^ ]*/libcamera-dev_\([^_ ]*\)_arm64\.deb [0-9a-f]\{64\}$|\1|p' "$PI_DIR/sysroot-ci")
[ "${#dev_debs[@]}" = 1 ] || fail "4_Firmware/pi/sysroot-ci declares ${#dev_debs[@]} libcamera-dev .deb, not one"
libcamera_version="${dev_debs[0]}"
# The three packages, in the sysroot, at that version (its `.paquets`: name, version, architecture).
libcamera_info=()
for package in libcamera-dev libcamera0.7 libcamera-ipa; do
    line="$(grep -E "^deb [^ ]*/${package}_[^_ ]*_arm64\.deb [0-9a-f]{64}$" "$PI_DIR/sysroot-ci" || true)"
    [ -n "$line" ] || fail "4_Firmware/pi/sysroot-ci declares no .deb of $package"
    read -r _ url sha256 <<<"$line"
    in_sysroot="$(awk -v p="$package" '$1 == p { print $2 }' "$SYSROOT_ARM64/.paquets")"
    [ "$in_sysroot" = "$libcamera_version" ] ||
        fail "the sysroot carries $package at ${in_sysroot:-no version}, not the declared $libcamera_version"
    libcamera_info+=("$package:arm64 $in_sysroot, from $url, sha256 $sha256")
done
version_in_sysroot() {
    awk -v p="$1" '$1 == p { print $2 }' "$SYSROOT_ARM64/.paquets"
}
libc_version="$(version_in_sysroot libc6)"
libpisp_version="$(version_in_sysroot libpisp1)"

# shellcheck source=../pi/env-croisee.sh
. "$PI_DIR/env-croisee.sh"
libcamera_pc_version="$(pkg-config --modversion libcamera)" ||
    fail "pkg-config does not find libcamera in the sysroot"
echo "libcamera for the build: package $libcamera_version, pkg-config $libcamera_pc_version" >&2
case "$libcamera_version" in
    "$libcamera_pc_version"+* | "$libcamera_pc_version"-*) ;;
    *) fail "pkg-config reports libcamera $libcamera_pc_version, not the declared $libcamera_version" ;;
esac

cd "$FIRMWARE_DIR"
echo "== clippy, warnings as errors, camera code included, for $TARGET" >&2
cargo clippy --locked --workspace --all-targets --features camera --target "$TARGET" -- -D warnings

echo "== release build for $TARGET" >&2
cargo build --locked --release --features camera --target "$TARGET"

out="$FIRMWARE_DIR/target/pi"
rm -rf "$out"
mkdir -p "$out"
for program in cyclops-capture cyclops-solve; do
    cp "target/$TARGET/release/$program" "$out/"
    kind="$(file -b "$out/$program")"
    case "$kind" in
        *"ARM aarch64"*) echo "$program: $kind" >&2 ;;
        *) fail "$out/$program is not an aarch64 executable: $kind" ;;
    esac
done
needed_by() {
    llvm-readelf-18 --dynamic "$out/$1" | sed -n 's/.*(NEEDED).*\[\(.*\)\]/\1/p' | sort | tr '\n' ' '
}
capture_needs="$(needed_by cyclops-capture)"
case " $capture_needs " in
    *" libcamera.so.0.7 "*) ;;
    *) fail "cyclops-capture does not link libcamera.so.0.7 (it needs: $capture_needs)" ;;
esac
solve_needs="$(needed_by cyclops-solve)"

# Each program started under qemu-user against the sysroot, the host's LD_LIBRARY_PATH unset for it:
# its usage, without a camera. The bound is the wait for a program that does not end, not a measure.
for program in cyclops-capture cyclops-solve; do
    echo "== $program --help, under qemu-aarch64 against the sysroot" >&2
    usage="$(timeout 300 qemu-aarch64 -L "$SYSROOT_ARM64" -U LD_LIBRARY_PATH "$out/$program" --help)" ||
        fail "$program --help does not run under qemu-aarch64 against the sysroot (code $?)"
    [ -n "$usage" ] || fail "$program --help printed nothing under qemu-aarch64"
    printf '%s\n' "$usage" | sed -n '1,3p' >&2
done

{
    echo "cyclops-capture and cyclops-solve for Raspberry Pi OS Lite 64-bit (Debian 13 trixie, arm64)"
    echo "commit: $(git -C "$FIRMWARE_DIR" rev-parse HEAD 2>/dev/null || echo unknown)"
    echo "rustc: $(rustc --version)"
    echo "compiler and linker: $(clang-18 --version | head -n 1), $(ld.lld-18 --version | head -n 1)"
    echo "built against: libcamera-dev:arm64 $libcamera_version (pkg-config $libcamera_pc_version), declared in 4_Firmware/pi/sysroot-ci"
    for line in "${libcamera_info[@]}"; do
        echo "libcamera package: $line"
    done
    echo "libc6:arm64 of the sysroot: $libc_version"
    echo "libpisp1:arm64 of the sysroot: $libpisp_version"
    echo "sysroot: $SYSROOT_ARM64 ($(wc -l <"$SYSROOT_ARM64/.paquets") packages)"
    echo "cyclops-capture needs at run time: $capture_needs"
    echo "cyclops-capture sha256: $(sha256sum "$out/cyclops-capture" | cut -d' ' -f1)"
    echo "cyclops-solve needs at run time: $solve_needs"
    echo "cyclops-solve sha256: $(sha256sum "$out/cyclops-solve" | cut -d' ' -f1)"
} >"$out/BUILD-INFO.txt"
cat "$out/BUILD-INFO.txt"
# What the artefact `cyclops-pi` publishes, all three, before the step that uploads it.
for f in cyclops-capture cyclops-solve BUILD-INFO.txt; do
    [ -s "$out/$f" ] || fail "$out/$f is missing or empty"
done
