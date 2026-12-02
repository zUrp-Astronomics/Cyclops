#!/usr/bin/env bash
# The tests of check.sh's prerequisites: a prerequisite it cannot obtain stops it with the code 75,
# « prerequisite unavailable » (`## Test`, CLAUDE.md; the relevance probe reads it), before anything
# is built, and names it:
#   1. no Rust and no rustup, the network refused: rustup cannot be downloaded;
#   2. a rustup that cannot install the pinned toolchain (a pod's, read-only, without network);
#   3. the pinned toolchain on the PATH, without rustup (what CI's chains pose), rustup neither
#      downloaded nor run, and the crates of Cargo.lock that `cargo fetch` cannot obtain;
#   4. the same, the crates there, and no C++ compiler for the fake mount;
#   5. the same, a compiler there, and the published crates vendor-check.sh compares that cannot be
#      downloaded.
# The toolchain is a stub (rustc and cargo that answer their versions, clippy's and rustfmt's, and
# `cargo fetch` as the case says, and fail any other command), the network's tools spies that fail
# and log their calls: no test downloads anything, builds anything or touches the repository.
# Played by check.sh after its own prerequisites; anywhere with bash and coreutils:
#   bash 4_Firmware/ci/tests/check-prerequisites_test.sh

set -euo pipefail

CI="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
CHECK="$CI/check.sh"
VERSION="$(sed -n 's/^channel = "\(.*\)"$/\1/p' "$CI/../rust-toolchain.toml")"
[ -n "$VERSION" ] || { echo "check-prerequisites_test: no channel in rust-toolchain.toml" >&2; exit 1; }
T="$(mktemp -d)"
trap 'rm -rf "$T"' EXIT

# The machine's tools, without any Rust nor rustup of its own.
system_path=""
for dir in /usr/local/sbin /usr/local/bin /usr/sbin /usr/bin /sbin /bin; do
    [ -d "$dir" ] && [ ! -L "$dir" ] || continue
    [ -e "$dir/rustup" ] || [ -e "$dir/cargo" ] || [ -e "$dir/rustc" ] && continue
    system_path="${system_path:+$system_path:}$dir"
done

mkdir "$T/spy" "$T/toolchain" "$T/rustup"
for tool in curl wget; do
    printf '#!/bin/sh\necho "%s $*" >>"$CPT_LOG"\nexit 7\n' "$tool" >"$T/spy/$tool"
    chmod +x "$T/spy/$tool"
done
cat >"$T/toolchain/rustc" <<EOF
#!/bin/sh
[ "\$1" = -V ] && { echo "rustc $VERSION (stub)"; exit 0; }
echo "stub rustc: unexpected \$*" >&2
exit 99
EOF
cat >"$T/toolchain/cargo" <<EOF
#!/bin/sh
case "\$1 \${2:-}" in
    "-V "*) echo "cargo $VERSION (stub)" ;;
    "clippy -V") echo "clippy 0.1.0 (stub)" ;;
    "fmt --version") echo "rustfmt 1.0.0 (stub)" ;;
    "fetch "*) [ "\$CPT_FETCH" = ok ] && exit 0; echo "error: failed to download (stub)" >&2; exit 101 ;;
    *) echo "stub cargo: unexpected \$*" >&2; exit 99 ;;
esac
EOF
# A rustup that has no toolchain and cannot install one.
cat >"$T/rustup/rustup" <<'EOF'
#!/bin/sh
echo "rustup $*" >>"$CPT_LOG"
echo "error: could not create temp file: Read-only file system (stub)" >&2
exit 1
EOF
chmod +x "$T/toolchain/rustc" "$T/toolchain/cargo" "$T/rustup/rustup"

failures=0
run=0
# CASE EXPECTED_MESSAGE PATH [VAR=VALUE...]: check.sh exits 75 and says EXPECTED_MESSAGE.
expect_75() {
    local what="$1" message="$2" path="$3" status=0
    shift 3
    run=$((run + 1))
    mkdir -p "$T/$run/home"
    : >"$T/$run/log"
    env -i PATH="$path" HOME="$T/$run/home" TMPDIR="$T/$run" RUNNER_TEMP="$T/$run" CPT_LOG="$T/$run/log" \
        CHECK_PREREQUISITES_TEST=1 \
        https_proxy=http://127.0.0.1:9 HTTPS_PROXY=http://127.0.0.1:9 "$@" \
        bash "$CHECK" >"$T/$run/out" 2>&1 || status=$?
    if [ "$status" -ne 75 ]; then
        echo "check-prerequisites_test: FAIL: $what: exit $status, not 75; its output:" >&2
        sed 's/^/  | /' "$T/$run/out" >&2
        failures=$((failures + 1))
    elif ! grep -qF "$message" "$T/$run/out"; then
        echo "check-prerequisites_test: FAIL: $what: 75, but no « $message »; its output:" >&2
        sed 's/^/  | /' "$T/$run/out" >&2
        failures=$((failures + 1))
    else
        echo "check-prerequisites_test: ok: $what: 75, « $message »" >&2
    fi
}
# The log of the last case's spies and rustup: no line expected.
quiet() {
    if [ -s "$T/$run/log" ]; then
        echo "check-prerequisites_test: FAIL: $1: called $(tr '\n' ';' <"$T/$run/log")" >&2
        failures=$((failures + 1))
    fi
}

expect_75 "no Rust, no rustup, no network" "rustup could not be downloaded" "$T/spy:$system_path"
expect_75 "a rustup that cannot install Rust $VERSION" "rustup cannot install Rust $VERSION" \
    "$T/rustup:$T/spy:$system_path"
expect_75 "the toolchain on the PATH, the crates out of reach" "the crates of Cargo.lock" \
    "$T/toolchain:$T/spy:$system_path" CPT_FETCH=no
quiet "the toolchain on the PATH: neither rustup nor a download"
grep -qF "rustup is not used" "$T/$run/out" || {
    echo "check-prerequisites_test: FAIL: the toolchain on the PATH is not taken as it is" >&2
    failures=$((failures + 1))
}
expect_75 "no C++ compiler" "a C++ compiler" \
    "$T/toolchain:$T/spy:$system_path" CPT_FETCH=ok CXX="$T/none/c++"
expect_75 "the published crates out of reach" "libcamera 0.7.0 from crates.io" \
    "$T/toolchain:$T/spy:$system_path" CPT_FETCH=ok

if [ "$failures" -gt 0 ]; then
    echo "check-prerequisites_test: $failures of $run cases failed" >&2
    exit 1
fi
echo "check-prerequisites_test: all $run cases passed" >&2
