#!/usr/bin/env bash
# The CI job `shc`: TeenAstro's hand controller, ported to Linux, built and tested, in a fresh
# `catthehacker/ubuntu:act-latest` amd64 container, the job's image (outside CI it installs system
# packages: never on a workstation), from the repository's root:
#   docker run --rm -v "$PWD":/cyclops -w /cyclops catthehacker/ubuntu:act-latest bash 4_Firmware/ci/shc.sh
#
# Its tools: in CI, the job's image and the steps of its chains pose them (.gitea/workflows/ci.yml:
# git, curl, the C and C++ compilers and make in the image, the pinned Rust of rust-env.sh, the apt
# set of shc_cyclops_teenastro/paquets-ci, BusyBox), and the script installs nothing: a tool that is
# not there stops it with the code 75 (« prerequisite unavailable »), named, before anything is
# built. Elsewhere it installs the same packages by apt-get (system-packages.sh), build-essential
# for the compilers when they are not there.
#
# 1. The fake mount's bridge and the liaison, cyclops-liaison (cargo, the pinned toolchain of
#    rust-env.sh).
# 2. The hand controller's TeenAstro code is TeenAstro's, at the pinned commit, modulo its two
#    patches, and its fonts U8g2's, against the workshop's copy of TeenAstro read on the project's
#    forge (shc-upstream.sh, after its tests, shc-upstream-test.sh).
# 3. The ported hand controller (shc_cyclops_teenastro/Makefile), its pin table's test and its
#    tests built; then its three suites side by side (#186): its pin table and its journal
#    (hat_tests, journal_tests, and unit_tests, the shims, the numbers and the options: `make
#    check-hat`); the same
#    program built with upstream's delays (`make serial`), straight on the board's port through a
#    pseudo-terminal, against the fake mount (serial_tests, ticket #109); the hand controller
#    through the liaison, the binary cyclops-liaison plugged on the bridge by --tcp, the hand
#    controller on its relay, the effect read on the bridge's USB port (liaison_tests, tickets #147
#    and #364).
# 4. The start-up of the hand controller's image (image/br2-external/board/zero2w-shc/: shc-run,
#    S35shc), played against stubs by bash and by BusyBox's ash, the image's shell
#    (shc-run-check.sh, ticket #109); the loading of the SoC's ISP at its boot (S20isp), played
#    the same way (shc-isp-check.sh, ticket #145); and the check that the mount's UART carries the hand
#    controller only, played on the image's overlays as it is and with each file that would put
#    something else on the UART (shc-uart-check.sh --self-test, ticket #112).
#
# Until #364 this job was `indi-driver`, this script ci/indi-driver.sh: it also built and tested
# the INDI driver of the mount, removed from the tree with it.
#
# The relevance probe does not see this suite (it plays check.sh), as it does not see the images':
# assumed (tickets #82 and #100).
#
# Each step is timed, in the log as it ends and in a table at the end, each suite too. Each suite runs
# to its end, a suite that fails does not stop the others, and the log ends with the failed tests
# named (#159).

set -euo pipefail

FIRMWARE_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

work="$(mktemp -d)"
logs="$work/logs"
mkdir -p "$logs"
failed_suites=()

# Every step timed (#159): its start in the log (UTC), its duration as it ends, and all of them in a
# table at the end. `step` ends the step under way, if any, and starts the next.
step_rows=()
step_title=""
step_start=0
step_end() {
    [ -n "$step_title" ] || return 0
    local took=$((SECONDS - step_start))
    step_rows+=("$(printf '%6d s  %-7s %s' "$took" "${1:-ok}" "$step_title")")
    echo "-- $step_title: $took s" >&2
    step_title=""
}
step() {
    step_end
    step_title="$1"
    step_start=$SECONDS
    echo "== [$(date -u +%H:%M:%S)] $1" >&2
}

# The suites of tests, side by side (#186), one step: each started in the background, its output
# kept whole in its own log and written as it comes, each line prefixed by the suite's name; each
# suite's duration in the table, beside the step's. A suite that fails does not stop the others, and
# the script fails after them. Arguments: `name command... [-- name command...]...`.
suites_side_by_side() {
    step "the suites, side by side"
    local names=() pids=() name i result took
    while [ "$#" -gt 0 ]; do
        name="$1"
        shift
        local args=()
        while [ "$#" -gt 0 ] && [ "$1" != "--" ]; do
            args+=("$1")
            shift
        done
        [ "$#" -eq 0 ] || shift
        echo "== [$(date -u +%H:%M:%S)] $name: started" >&2
        (
            start=$SECONDS
            if "${args[@]}" 2>&1 | tee "$logs/$name.log" | sed -u "s/^/$name| /" >&2; then
                result=ok
            else
                result=FAILED
            fi
            echo "$result $((SECONDS - start))" >"$logs/$name.status"
            echo "== [$(date -u +%H:%M:%S)] $name: $result in $((SECONDS - start)) s" >&2
        ) &
        names+=("$name")
        pids+=("$!")
    done
    for i in "${!names[@]}"; do
        wait "${pids[$i]}" || true
        name="${names[$i]}"
        read -r result took <"$logs/$name.status" || { result=FAILED; took=0; }
        step_rows+=("$(printf '%6d s  %-7s   %s' "$took" "$result" "$name")")
        [ "$result" = ok ] || failed_suites+=("$name")
    done
    if [ "${#failed_suites[@]}" -eq 0 ]; then
        step_end ok
    else
        step_end FAILED
    fi
}

# The end of the log: the steps and their durations, then the failed tests named (#159): each suite
# ends with one `FAILED <suite> <test>` line per failed test (the harness's runTests); their
# messages, with their diagnostics, are above, where each test failed.
finish() {
    local status=$?
    if [ "$status" -ne 0 ]; then
        step_end FAILED
    else
        step_end ok
    fi
    echo "shc: the steps, $SECONDS s in all:" >&2
    printf '  %s\n' "${step_rows[@]}" >&2
    if [ "${#failed_suites[@]}" -gt 0 ] || [ "$status" -ne 0 ]; then
        echo "shc: FAILED" >&2
        if [ "${#failed_suites[@]}" -gt 0 ]; then
            echo "shc: the suites that failed: ${failed_suites[*]}; the tests:" >&2
            grep -hE '^([0-9:]{8}  )?FAILED [a-z_]+_tests ' "$logs"/*.log | sed 's/^[0-9:]*  //; s/^/  /' >&2 ||
                true
            # A binary that died (a crash, an exception out of a thread) writes no FAILED line: the
            # test it was running is its last RUN without a PASS or a FAIL after it.
            local name died
            for name in "${failed_suites[@]}"; do
                died="$(awk '/^[0-9:]+  RUN  /{t=$3} /^[0-9:]+  (PASS|FAIL) /{t=""} END{print t}' "$logs/$name.log")"
                [ -z "$died" ] || echo "  $name $died: did not end (the binary died while it ran)" >&2
            done
        fi
    fi
    rm -rf "$work"
    return "$status"
}
trap finish EXIT

# A prerequisite out of reach: the code 75, named, before anything is built.
unavailable() {
    echo "shc: prerequisite unavailable: $*" >&2
    exit 75
}

# The C and C++ compilers and make can build the hand controller: the Makefile's CC and CXX (cc and
# c++ unless given), and the headers of the C++ library and of Linux (spidev, the HAT's SPI); the C
# compiler is also Rust's linker. Empty when they can, else what is missing.
compilers_missing() {
    local tool probe
    for tool in "${CC:-cc}" "${CXX:-c++}" make; do
        command -v "$tool" >/dev/null 2>&1 || { echo "$tool"; return 0; }
    done
    probe="$(mktemp -d)"
    printf '#include <thread>\n#include <linux/spi/spidev.h>\nint main() { return SPI_MODE_0; }\n' >"$probe/probe.cpp"
    if ! "${CXX:-c++}" -std=gnu++17 -o "$probe/probe" "$probe/probe.cpp" -lpthread >/dev/null 2>&1; then
        echo "a ${CXX:-c++} that builds a program with the C++ library and the Linux headers (linux/spi/spidev.h)"
    fi
    rm -rf "$probe"
}

step "system packages"
# The compilers and make: in CI, the job's image (catthehacker/ubuntu:act-latest) has them; elsewhere,
# build-essential and the Linux headers when they are not there. git and curl, for the upstream check
# and the toolchain; busybox, of the apt set: its ash plays the hand controller's image's start-up
# (step 4), as the image's shell. In CI, a package that is not there stops system-packages.sh with
# the code 75, named.
missing="$(compilers_missing)"
if [ -n "$missing" ]; then
    [ "${GITHUB_ACTIONS:-}" != true ] ||
        unavailable "$missing, of the job's image (catthehacker/ubuntu:act-latest): nothing is installed in a CI job"
    bash "$FIRMWARE_DIR/ci/system-packages.sh" build-essential linux-libc-dev
    missing="$(compilers_missing)"
    [ -z "$missing" ] || unavailable "$missing, after build-essential and linux-libc-dev"
fi
echo "shc: the compilers: ${CC:-cc} ($(command -v "${CC:-cc}")), ${CXX:-c++} ($(command -v "${CXX:-c++}")), make ($(command -v make))" >&2
bash "$FIRMWARE_DIR/ci/system-packages.sh" ca-certificates curl git
bash "$FIRMWARE_DIR/ci/system-packages.sh" --declared "$FIRMWARE_DIR/shc_cyclops_teenastro/paquets-ci"

step "Rust: the toolchain, the fake mount's bridge, and the liaison"
source "$FIRMWARE_DIR/ci/rust-env.sh"
(cd "$FIRMWARE_DIR" && cargo build --locked -p cyclops-fake-mount --bin cyclops-fake-mount-bridge \
    -p cyclops-liaison --bin cyclops-liaison)

step "the hand controller's TeenAstro code is TeenAstro's, at the pinned commit"
bash "$FIRMWARE_DIR/ci/shc-upstream-test.sh"
bash "$FIRMWARE_DIR/ci/shc-upstream.sh"

step "the hand controller"
make -C "$FIRMWARE_DIR/shc_cyclops_teenastro" -j"$(nproc)" all serial tests

# The three suites run side by side (#186): the hand controller's pin table, its journal and its
# units (hat_tests, journal_tests, unit_tests); the hand
# controller on its serial line (serial_tests), then through the liaison (liaison_tests), against
# the fake mount. They share nothing but the machine: each its own temporary directory (mkdtemp),
# its own processes (each in its own group), its ports chosen by the kernel or drawn below the
# ephemeral range (freePort, tests/harness.cpp), its pseudo-terminal; their binaries are built
# above, and `make check*` only runs them.
# The measure of #186 (trial run 2078, ten rounds in a row, 10 green of 10) played them beside the
# driver's suite and shc_tests, removed by #364; liaison_tests now carries shc_tests' five tests
# that had no equivalent in it, and bounds the job.
BRIDGE="$FIRMWARE_DIR/target/debug/cyclops-fake-mount-bridge"
LIAISON="$FIRMWARE_DIR/target/debug/cyclops-liaison"
suites_side_by_side \
    hat_tests make -C "$FIRMWARE_DIR/shc_cyclops_teenastro" check-hat -- \
    serial_tests make -C "$FIRMWARE_DIR/shc_cyclops_teenastro" check-serial BRIDGE="$BRIDGE" -- \
    liaison_tests make -C "$FIRMWARE_DIR/shc_cyclops_teenastro" check-liaison BRIDGE="$BRIDGE" LIAISON="$LIAISON"
[ "${#failed_suites[@]}" -eq 0 ] || exit 1

step "the hand controller's image's start-up, against stubs (bash, then BusyBox's ash)"
bash "$FIRMWARE_DIR/ci/shc-run-check.sh" -- bash
bash "$FIRMWARE_DIR/ci/shc-run-check.sh" -- busybox sh

step "the hand controller's image: the ISP loaded at boot, against stubs (bash, then BusyBox's ash)"
bash "$FIRMWARE_DIR/ci/shc-isp-check.sh" -- bash
bash "$FIRMWARE_DIR/ci/shc-isp-check.sh" -- busybox sh

step "the hand controller's image: the mount's UART carries the hand controller only (its check, on the overlays)"
bash "$FIRMWARE_DIR/ci/shc-uart-check.sh" --self-test

step_end
echo "== the hand controller: all checks passed" >&2
