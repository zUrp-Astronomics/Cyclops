// SOURCE: cyclops — 4_Firmware/fake-mount/build.rs, compiles the TeenAstro board for the host
// AUTHOR: engineer
// DATE: 2026-10-15
// STATUS: active
//
// Compiles board/board.cpp — the shim of board/shim/ and the firmware of upstream/, upstream's
// plus the patches of patches/ — into a host program, `teenastro-board` in OUT_DIR, and hands its
// path to the crate as CYCLOPS_FAKE_MOUNT_BOARD.
//
// The compiler is the host's C++ compiler, found as the `cc` crate would: CXX_<host triple>, then
// HOST_CXX, then CXX, then `c++`. It needs C++14 and POSIX (`dup`, `getline`); gcc and clang on
// Linux both do.
//
// When the crate is built for another target than the host (`build-pi.sh` runs clippy and the
// release build for aarch64, with a cross CXX for the target), nothing is compiled: the board runs
// on the host that runs the tests, and no test runs for a cross target. CYCLOPS_FAKE_MOUNT_BOARD
// is then empty, and powering a board on fails with a message that says why.

use std::env;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo::rerun-if-changed=board");
    println!("cargo::rerun-if-changed=upstream");
    let host = env::var("HOST").expect("cargo sets HOST");
    let target = env::var("TARGET").expect("cargo sets TARGET");
    let host_cxx = format!("CXX_{}", host.replace('-', "_"));
    for var in [host_cxx.as_str(), "HOST_CXX", "CXX"] {
        println!("cargo::rerun-if-env-changed={var}");
    }
    if host != target {
        println!("cargo::rustc-env=CYCLOPS_FAKE_MOUNT_BOARD=");
        return;
    }

    let cxx = [host_cxx.as_str(), "HOST_CXX", "CXX"]
        .iter()
        .find_map(|var| env::var(var).ok().filter(|v| !v.is_empty()))
        .unwrap_or_else(|| "c++".to_owned());
    let crate_dir =
        PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").expect("cargo sets CARGO_MANIFEST_DIR"));
    let out =
        PathBuf::from(env::var_os("OUT_DIR").expect("cargo sets OUT_DIR")).join("teenastro-board");
    let upstream = crate_dir.join("upstream");
    let libraries = upstream.join("libraries");

    let mut command = Command::new(&cxx);
    command
        // The language of the upstream build (TeenAstroEmulator/platformio.ini).
        .arg("-std=c++14")
        .arg("-O2")
        // The board does its doubles in software (Cortex-M4, single-precision FPU): no fused
        // multiply-add, which gcc would otherwise emit on a host that has it.
        .arg("-ffp-contract=off")
        // `char` is unsigned on the board's ARM compiler, signed on x86; the upstream build of
        // the hand controller's emulator says the same (TeenAstroEmulator/platformio.ini).
        .arg("-funsigned-char")
        // The upstream native build's switch. Nothing in the firmware reads it; EMU_MAINUNIT,
        // the emulator's, is deliberately not defined (board/board.cpp).
        .arg("-DNATIVE_HAL_BUILD")
        .arg("-I")
        .arg(crate_dir.join("board/shim"))
        .arg("-I")
        .arg(&upstream)
        .arg("-I")
        .arg(upstream.join("TeenAstroMainUnit"));
    // The include directories of the upstream build, restricted to the libraries the main unit
    // reads (TeenAstroEmulator/platformio.ini, env:emu_mainunit).
    for dir in [
        "TeenAstroLA3",
        "svd3",
        "TeenAstroCoord",
        "TeenAstroCoordConv",
        "TeenAstroStepper",
        "TeenAstroCommandDef/src",
        "TeenAstroMath/src",
        "TeenAstoCustomizations",
    ] {
        command.arg("-I").arg(libraries.join(dir));
    }
    command
        .arg(crate_dir.join("board/board.cpp"))
        .arg("-o")
        .arg(&out);

    let status = command.status().unwrap_or_else(|e| {
        panic!("cannot run the C++ compiler `{cxx}` (set CXX to another one): {e}")
    });
    assert!(
        status.success(),
        "the C++ compiler `{cxx}` failed to build the TeenAstro board ({status})"
    );
    println!(
        "cargo::rustc-env=CYCLOPS_FAKE_MOUNT_BOARD={}",
        out.display()
    );
}
