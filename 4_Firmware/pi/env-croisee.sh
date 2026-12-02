# The cross build for the Pi, aarch64-unknown-linux-gnu, sourced (`.`) by 4_Firmware/ci/build-pi.sh
# before cargo: Rust, and libcamera-sys's C++ shim and bindgen, against the sysroot of
# 4_Firmware/pi/sysroot-ci (SYSROOT_ARM64, posed by scripts/ci/recettes/sysroot.sh), with the host's
# clang and lld of 4_Firmware/pi/hote/paquets-ci (scripts/ci/recettes/apt.sh). The form is the one
# of scripts/ci/README.md, section 4.11, « Le build croisé ». It only sets variables: it changes
# nothing on disk, and nothing of the host (build scripts keep the host's compiler).
S="${SYSROOT_ARM64:?SYSROOT_ARM64 is not set: the sysroot recipe has not posed 4_Firmware/pi/sysroot-ci}"
T=aarch64_unknown_linux_gnu
# pkg-config (and the `pkg-config` crate, which libcamera-sys asks for libcamera): the sysroot's .pc
# files, their paths prefixed by it.
export PKG_CONFIG_ALLOW_CROSS=1
export PKG_CONFIG_SYSROOT_DIR="$S"
export PKG_CONFIG_LIBDIR="$S/usr/lib/aarch64-linux-gnu/pkgconfig:$S/usr/share/pkgconfig"
unset PKG_CONFIG_PATH
# The C++ a build script compiles for the target (the `cc` crate: libcamera-sys's C++20 shim): clang,
# for the target, on the sysroot. No crate of the workspace compiles C for the target. The shim's
# functions return C++ types under `extern "C"`, called only from Rust through its bindings, which
# clang reports on every file (-Wreturn-type-c-linkage, 85 warnings per build, CI trial run 7420) and
# gcc did not: the shim is libcamera-sys's, kept as published plus its patch (vendor/README.md), so
# the warning is turned off here rather than the code changed.
drapeaux="--target=aarch64-linux-gnu --sysroot=$S"
export "CXX_$T=clang++-18" "CXXFLAGS_$T=$drapeaux -Wno-return-type-c-linkage" "AR_$T=llvm-ar-18"
# Cargo's link: clang, for the target, on the sysroot, through lld.
export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER=clang-18
export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_RUSTFLAGS="-C link-arg=--target=aarch64-linux-gnu -C link-arg=--sysroot=$S -C link-arg=-fuse-ld=lld"
# bindgen: the libclang of the host's set (LIBCLANG_PATH, its directory beside clang's resource
# directory, so that no other libclang of the image is taken), for the target, on the sysroot, with
# clang's resource directory (without it, a libclang outside /usr does not find `stddef.h`).
ressources="$(clang-18 -print-resource-dir)"
export LIBCLANG_PATH="${ressources%/clang/*}"
export "BINDGEN_EXTRA_CLANG_ARGS_$T=--target=aarch64-linux-gnu --sysroot=$S -resource-dir $ressources"
unset S T drapeaux ressources
