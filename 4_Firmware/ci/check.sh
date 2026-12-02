#!/usr/bin/env bash
# SOURCE: cyclops — 4_Firmware/ci/check.sh, the checks of the Rust workspace
# AUTHOR: engineer
# DATE: 2026-10-11
# STATUS: active
#
# The suite: formatting, clippy with warnings as errors, the tests (built at opt-level 1, their
# debug checks kept: the step says why), and the licences of every dependency. This exact command
# is the `## Test` of CLAUDE.md and the `test` job of .gitea/workflows/ci.yml — change one, change
# the other two.
#
# It must pass on a bare machine: the CI image as is, an empty HOME, no cache. It therefore obtains
# what it needs at pinned versions, checked by SHA-256: Rust, by rust-env.sh — the toolchain the
# steps of the chains put on the PATH in CI (scripts/ci/recettes/rust.sh, the job `test` and the
# relevance probe, which plays it twice under an empty HOME), else rustup, which it downloads when the
# machine has none; cargo-deny, from the official release archive committed in ci/tools/, without
# the network. Its tests (tests/check-cargo-deny_test.sh) run first; `check.sh --install-cargo-deny
# DIR` installs it alone, into DIR, and prints the binary's path.
#
# A prerequisite it cannot obtain stops it with the code 75 before anything is built — the
# toolchain (rust-env.sh), the crates of Cargo.lock (`cargo fetch`: in CI, the vendored crates of
# the step `Dépendances — Rust`, offline), the C++ compiler of the fake mount, the published crates
# vendor-check.sh compares — never with a red: a pod plays this command without network nor the
# steps of the chains, and the relevance probe reads 75 as « prerequisite unavailable ». Its tests:
# tests/check-prerequisites_test.sh, played right after them.
#
# The camera code is not built here: it links against libcamera, which a PC does not have. It is
# compiled, and clippy-checked, for aarch64 against the Pi's own libcamera, in the sysroot of
# pi/sysroot-ci, by build-pi.sh (CI job `pi-camera`).
#
# The stardb tests check the committed test database without the catalogue: it loads in tetra3 and
# matches its record. Its regeneration from the catalogue, a 15 MB download, is
# stardb-test-base.sh (CI job `stardb`).
#
# The fake mount (fake-mount/) compiles the TeenAstro firmware with the host's C++ compiler (`c++`,
# or CXX), which the machine must have; and its firmware is checked against TeenAstro's own at the
# pinned commit by fake-mount-upstream.sh, offline: through the upstream values kept in fake-mount/
# (the manifest's blob ids, upstream-blobs/), refreshed from the workshop's copy of TeenAstro by
# `fake-mount-upstream.sh refresh <TREE>`. Its tests (tests/fake-mount-upstream_test.sh) run first.
#
# The patched copies of libcamera-rs in vendor/ (built only by build-pi.sh, for the Pi) are checked against the
# crates crates.io publishes, plus their patches, by vendor-check.sh.

set -euo pipefail

CI_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

CARGO_DENY_VERSION=0.20.2
# From the release page of EmbarkStudios/cargo-deny, asset digest
CARGO_DENY_SHA256=9f12ed4c49936e09b48bf862b595cde2fe64fcbd9d74dfacac6131ca824c8d5f
# That asset, byte for byte, taken once from the release page and committed: the digest above is
# the proof of its origin. Its licences (MIT, Apache-2.0) are in it, beside the binary.
CARGO_DENY_ARCHIVE="$CI_DIR/tools/cargo-deny-$CARGO_DENY_VERSION-x86_64-unknown-linux-musl.tar.gz"

install_cargo_deny() { # DIR: the archive checked, then extracted into DIR; CARGO_DENY its binary
    local dir="$1"
    [ "$(uname -m)" = x86_64 ] || { echo "check: no pinned cargo-deny for $(uname -m)" >&2; return 1; }
    [ -f "$CARGO_DENY_ARCHIVE" ] || { echo "check: $CARGO_DENY_ARCHIVE is missing" >&2; return 1; }
    echo "$CARGO_DENY_SHA256  $CARGO_DENY_ARCHIVE" | sha256sum --check --quiet ||
        { echo "check: $CARGO_DENY_ARCHIVE does not match its pinned SHA-256" >&2; return 1; }
    mkdir -p "$dir"
    tar --extract --gzip --no-same-owner --file "$CARGO_DENY_ARCHIVE" --directory "$dir" --strip-components=1
    CARGO_DENY="$dir/cargo-deny"
}

if [ "${1:-}" = --install-cargo-deny ]; then
    [ $# -eq 2 ] || { echo "usage: check.sh --install-cargo-deny DIR" >&2; exit 2; }
    install_cargo_deny "$2"
    echo "$CARGO_DENY"
    exit 0
fi

unavailable() {
    echo "check: prerequisite unavailable: $*" >&2
    exit 75
}

echo "== the prerequisites" >&2
source "$CI_DIR/rust-env.sh"
cd "$FIRMWARE_DIR"
cargo fetch --locked >&2 || unavailable "the crates of Cargo.lock (cargo fetch)"
command -v "${CXX:-c++}" >/dev/null || unavailable "a C++ compiler (${CXX:-c++}), for the fake mount's firmware"
# The vendored crates first: it obtains the published crates it compares them with.
echo "== the vendored crates are the published ones, plus their patches" >&2
bash "$FIRMWARE_DIR/ci/vendor-check.sh"
# Each prerequisite above out of reach, on stubs: 75, named. Not within its own cases (they play this
# script, which would play them again).
if [ -z "${CHECK_PREREQUISITES_TEST:-}" ]; then
    bash "$CI_DIR/tests/check-prerequisites_test.sh"
fi

echo "== format" >&2
cargo fmt --all --check

echo "== clippy, warnings as errors" >&2
cargo clippy --locked --workspace --all-targets -- -D warnings

echo "== tests" >&2
# The tests are built at opt-level 1, for this command only (#646): in the dev profile unoptimised,
# the 223 test binaries take 398 to 464 s to run, and the relevance probe, which plays this suite
# twice, was killed by its 15 minutes; at opt-level 1, 166 to 184 s (#645). The dev profile keeps
# its checks — debug-assertions and overflow-checks are set apart from opt-level, on by default in
# dev — and the manifest's `[profile.dev.package.cyclops-centroid]` still wins for that package
# (opt-level 3). Cargo.toml is not touched: a `cargo test` typed by hand is as it was. Only here,
# not in rust-env.sh, which other scripts source (mutants.sh, power-of-ten.sh, which measures an
# opt-level 0 IR, and others), and not in a file of its own, which the probe's measure, played on
# the base with the harness of the head (CLAUDE.md, `## Harness`), would not find.
CARGO_PROFILE_DEV_OPT_LEVEL=1 cargo test --locked --workspace

echo "== the fake mount's firmware is TeenAstro's, at the pinned commit" >&2
bash "$FIRMWARE_DIR/ci/tests/fake-mount-upstream_test.sh"
bash "$FIRMWARE_DIR/ci/fake-mount-upstream.sh"

echo "== licences" >&2
bash "$FIRMWARE_DIR/ci/tests/check-cargo-deny_test.sh"
install_cargo_deny "$CARGO_HOME/cargo-deny-$CARGO_DENY_VERSION"
"$CARGO_DENY" --locked check licenses

echo "== all checks passed" >&2
