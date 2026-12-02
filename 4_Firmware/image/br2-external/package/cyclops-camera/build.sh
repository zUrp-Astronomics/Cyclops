#!/usr/bin/env bash
# SOURCE: cyclops — 4_Firmware/image/br2-external/package/cyclops-camera/build.sh
# AUTHOR: engineer
# DATE: 2026-10-16 (the product image: 2026-10-16, #101; the hand controller's image too, #124: 2026-10-17)
# STATUS: active
#
# The build step of the cyclops-camera package (cyclops-camera.mk): builds cyclops-capture (with
# its `camera` feature: the code that links libcamera) and cyclops-solve, for
# aarch64-unknown-linux-gnu, from the workspace as it is (`--locked`), with the pinned rustc —
# against the libcamera Buildroot just built and put in the staging directory (rpi-libcamera),
# through the patched libcamera-rs of 4_Firmware/vendor/ (the workspace's [patch.crates-io]).
# What ci/build-pi.sh does against Raspberry Pi OS's libcamera-dev, here against the image's.
#
# How the crates find that libcamera:
# - libcamera-sys and libcamera ask pkg-config: Buildroot's (HOST_DIR/bin/pkg-config), which reads
#   the staging directory's .pc files and prefixes their paths with it. The version it reports is
#   the one libcamera-rs selects its tables by: it must be the tag's, 0.7.2;
# - libcamera-sys compiles its C++ shim with Buildroot's aarch64 g++ (the image's libstdc++), and
#   generates its bindings with libclang (the build machine's, Ubuntu's libclang-dev: Buildroot
#   has none), for aarch64, in the staging sysroot. clang finds the C headers there, not the C++
#   ones, which the external toolchain keeps beside its sysroot: they are given to it, as g++
#   itself lists them (`g++ -E -v`);
# - the programs are linked by Buildroot's aarch64 gcc, against the staging directory.
#
# Checks, each failing the build: pkg-config's libcamera is the staging directory's, version
# 0.7.2; libcamera-sys links libcamera and was given no library directory outside it; both
# programs carry rustc's mark (.comment) of the pinned version. Writes into OUT: cyclops-capture,
# cyclops-solve (unstripped: Buildroot strips the installed copies) and build.txt, what the build
# saw (ci/image-camera.sh reads it).
#
# Environment: WORKSPACE (4_Firmware/), OUT, TARGET_CC, TARGET_CXX, STAGING_DIR, PKG_CONFIG
# (Buildroot's), CYCLOPS_RUSTC (the `rustc --version` ci/image-camera.sh pinned).

set -euo pipefail
trap 'echo "cyclops-camera: line $LINENO failed: $BASH_COMMAND" >&2' ERR

fail() {
    echo "cyclops-camera: $*" >&2
    exit 1
}

for var in WORKSPACE OUT TARGET_CC TARGET_CXX STAGING_DIR PKG_CONFIG CYCLOPS_RUSTC; do
    [ -n "${!var:-}" ] || fail "$var is not set (cyclops-camera.mk and ci/build-image.sh set it)"
done
TARGET=aarch64-unknown-linux-gnu
LIBCAMERA_VERSION=0.7.2

cd "$WORKSPACE"
rustc_version="$(rustc --version)"
[ "$rustc_version" = "$CYCLOPS_RUSTC" ] || fail "rustc in $WORKSPACE is '$rustc_version', not '$CYCLOPS_RUSTC'"

# libcamera, as the crates will see it. Buildroot's pkg-config wrapper would prefix the paths with
# HOST_DIR/bin/../<sysroot>: the same directory as STAGING_DIR, under another spelling, which the
# checks below could not compare. Its four variables are given, with STAGING_DIR's spelling.
export PKG_CONFIG PKG_CONFIG_ALLOW_CROSS=1
# (PKG_CONFIG_PATH is searched before PKG_CONFIG_LIBDIR: a build machine's own would come first.)
unset PKG_CONFIG_PATH
export PKG_CONFIG_LIBDIR="$STAGING_DIR/usr/lib/pkgconfig:$STAGING_DIR/usr/share/pkgconfig"
export PKG_CONFIG_SYSROOT_DIR="$STAGING_DIR"
export PKG_CONFIG_SYSTEM_INCLUDE_PATH="$STAGING_DIR/usr/include"
export PKG_CONFIG_SYSTEM_LIBRARY_PATH="$STAGING_DIR/usr/lib"
pc_version="$("$PKG_CONFIG" --modversion libcamera)" || fail "pkg-config does not find libcamera in $STAGING_DIR"
[ "$pc_version" = "$LIBCAMERA_VERSION" ] ||
    fail "pkg-config reports libcamera $pc_version, not $LIBCAMERA_VERSION (the tag rpi-libcamera builds)"
pc_cflags="$("$PKG_CONFIG" --cflags libcamera)"
pc_libs="$("$PKG_CONFIG" --libs libcamera)"
case " $pc_cflags " in
    *" -I$STAGING_DIR/usr/include/libcamera "*) ;;
    *) fail "pkg-config's libcamera include directory is not the staging directory's: $pc_cflags" ;;
esac
echo "cyclops-camera: libcamera $pc_version: $pc_cflags $pc_libs" >&2

# The C++ headers of the image's toolchain, for libclang.
cxx_includes="$(echo | $TARGET_CXX -x c++ -std=c++20 -E -v - 2>&1 |
    sed -n '/^#include <...> search starts here:/,/^End of search list\./p' |
    grep '/c++/' | sed 's/^[[:space:]]*/-isystem /' | tr '\n' ' ')"
[ -n "$cxx_includes" ] || fail "cannot read the C++ include directories of $TARGET_CXX"
bindgen_args="--target=$TARGET --sysroot=$STAGING_DIR $cxx_includes"
echo "cyclops-camera: bindgen's clang arguments: $bindgen_args" >&2

echo "cyclops-camera: cyclops-capture (camera) and cyclops-solve, $TARGET, $rustc_version" >&2
env -u RUSTFLAGS -u CFLAGS -u CXXFLAGS -u LDFLAGS \
    CARGO_TARGET_DIR="$OUT/cargo" \
    CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER="$TARGET_CC" \
    CC_aarch64_unknown_linux_gnu="$TARGET_CC" \
    CXX_aarch64_unknown_linux_gnu="$TARGET_CXX" \
    BINDGEN_EXTRA_CLANG_ARGS_aarch64_unknown_linux_gnu="$bindgen_args" \
    cargo build --locked --release --target "$TARGET" \
    -p cyclops-capture -p cyclops-solve --features cyclops-capture/camera ||
    fail "cargo build failed"

release="$OUT/cargo/$TARGET/release"
for program in cyclops-capture cyclops-solve; do
    [ -x "$release/$program" ] || fail "cargo built no $program"
    readelf -p .comment "$release/$program" | grep -F "rustc version ${rustc_version#rustc }" >/dev/null ||
        fail "$program's .comment does not name $rustc_version"
    install -m 0755 "$release/$program" "$OUT/$program"
done

# libcamera-sys's build script ran pkg-config: the directories it handed to the linker are in its
# output. None may lie outside the staging directory (or cargo's own build directory): the build
# machine has no other aarch64 libcamera, and must not have found one.
sys_outputs=("$OUT"/cargo/"$TARGET"/release/build/libcamera-sys-*/output)
[ "${#sys_outputs[@]}" = 1 ] && [ -s "${sys_outputs[0]}" ] ||
    fail "cannot find the single output of libcamera-sys's build script (${sys_outputs[*]})"
grep -qxF 'cargo:rustc-link-lib=camera' "${sys_outputs[0]}" ||
    fail "libcamera-sys does not link libcamera: $(grep rustc-link "${sys_outputs[0]}" | tr '\n' ' ')"
while IFS= read -r dir; do
    case "$dir" in
        "$STAGING_DIR"/* | "$OUT"/cargo/*) ;;
        *) fail "libcamera-sys was given a library directory outside the staging directory: $dir" ;;
    esac
done < <(sed -n 's/^cargo:rustc-link-search=\(native=\)\{0,1\}//p' "${sys_outputs[0]}")

{
    echo "rustc=$rustc_version"
    echo "target=$TARGET"
    echo "pkg_config_version=$pc_version"
    echo "pkg_config_cflags=$pc_cflags"
    echo "pkg_config_libs=$pc_libs"
    echo "libcamera_sys_link=$(grep -E '^cargo:rustc-link-(search|lib)=' "${sys_outputs[0]}" | tr '\n' ' ')"
} >"$OUT/build.txt"
echo "cyclops-camera: built" >&2
