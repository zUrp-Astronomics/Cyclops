#!/usr/bin/env bash
# SOURCE: cyclops — 4_Firmware/ci/mutants.sh, the mutation testing of the workspace's crates
# AUTHOR: engineer
# DATE: 2026-10-18
# STATUS: active
# REVISED: 2026-10-21, #307: any member of the workspace, named; the tests from the reverse
# dependencies; what a crate cannot compile on the runner excluded, and said
#
# Mutation testing (#158): cargo-mutants changes one line of a crate at a time (a function's body
# replaced by a constant, an operator swapped, a condition negated…) and plays the tests against
# each change. A mutant the tests catch is a line they watch; a mutant that survives is either a
# useless line or a blind spot of the suite (DOCTRINE.md of the workshop, § 4). The product is the
# map of the survivors, 4_Firmware/mutants/CARTE.md — not a score.
#
#   bash 4_Firmware/ci/mutants.sh [all | <crate>...] [-- <cargo-mutants options>]
#
# <crate> is any member of the workspace, named without `cyclops-` (solve, capture, liaison,
# fake-mount…). The list of members is read from cargo at each call, never written here: a name
# that is not a member is refused, exit 2, with the members' list. With no crate, or with `all`,
# the three crates whose map exists since #158 — liaison, messages and lx200 —, one after the
# other (the architect's decision, 2026-10-19: all the members in one go would pass the 180
# minutes of the workflow; the others are played one at a time, named). After `--`, options
# passed as they are to each run, e.g. `-- --shard 0/4` to play the first quarter of the mutants
# of a crate (k counted from 0), `-- -F <regex>` to play only the mutants whose name matches, or
# `-- --list` to list the mutants without playing them. The results of a crate land in
# 4_Firmware/target/mutants/<crate>/mutants.out/ (missed.txt, timeout.txt, caught.txt,
# unviable.txt, outcomes.json, a log per mutant).
#
# Measured on the runner, four jobs at a time: messages 3 min, liaison 28, lx200 19 (run 2036),
# solve 41 min in eight shards played one after the other (run 2338, #289/#307). At four jobs some tests fail under the load
# (4_Firmware/mutants/CARTE.md, « Stability »): one or two mutants of a full run are counted
# caught that a run alone shows missed. MUTANTS_JOBS=1 removes the load, at about four times the
# duration.
#
# Off the required statuses on purpose: it takes hours, and the jobs of .gitea/workflows/ci.yml are
# statuses required on `main`. It is started by hand, by .gitea/workflows/mutants.yml (or here).
#
# The tests each mutant meets are those of the suite that can see it: a test sees a crate only if
# its package links it. So the tests of a crate's mutants are those of the members that depend on
# it, directly or not, by a normal, build or dev dependency — the inverted tree of
# `cargo tree --invert`, read at each call and printed (`== the tests of: …`). That is
# `cargo test --workspace` restricted to what can fail, and it is what --test-package says below.
# On 2026-10-21: messages → messages, liaison, collector; fake-mount → fake-mount, liaison, lx200;
# solve → solve, corpus; capture and stardb → themselves, solve, corpus; liaison, lx200 → themselves.
#
# A crate is played in what it compiles on the runner. Code behind a feature that needs what the
# runner does not have is excluded (`--exclude`), and the run prints what is not played: without
# the exclusion, its mutants compile as the crate unmutated and would count as missed. Today one
# case, `capture`: its binary (`src/main.rs`, `src/camera.rs`) needs the feature `camera`, which
# links libcamera; it is compiled by `CI / pi-camera` only, and no test of the suite runs it.
# A member whose Cargo.toml declares features and has no entry below gets a warning: what it
# compiles off its default features is not known here.
#
# cargo-mutants is development tooling, never a dependency of the code (deny.toml does not know
# it): a release binary, at a pinned version, checked by SHA-256, downloaded from its release page
# (check.sh's cargo-deny, by contrast, comes from its release archive committed in ci/tools/). Its
# licence is MIT (its Cargo.toml and LICENSE at v27.1.0). It needs the network the first time.

set -euo pipefail

source "$(dirname "${BASH_SOURCE[0]}")/rust-env.sh"
cd "$FIRMWARE_DIR"

CARGO_MUTANTS_VERSION=27.1.0
# From the release page of sourcefrog/cargo-mutants, v27.1.0 (2026-06-02), asset digest of
# cargo-mutants-x86_64-unknown-linux-gnu.tar.gz
CARGO_MUTANTS_SHA256=dfe6dc37d0342c891d2829b5a695aa57c2d0edecef7e7d0399a30cc6e206411e

install_cargo_mutants() {
    local dir="$CARGO_HOME/cargo-mutants-$CARGO_MUTANTS_VERSION" tmp
    if [ ! -x "$dir/cargo-mutants" ]; then
        [ "$(uname -m)" = x86_64 ] || { echo "mutants: no pinned cargo-mutants for $(uname -m)" >&2; return 1; }
        tmp="$(mktemp -d)"
        curl --proto '=https' --tlsv1.2 --silent --show-error --fail --location --retry 3 --retry-all-errors \
            --output "$tmp/cargo-mutants.tar.gz" \
            "https://github.com/sourcefrog/cargo-mutants/releases/download/v$CARGO_MUTANTS_VERSION/cargo-mutants-x86_64-unknown-linux-gnu.tar.gz"
        echo "$CARGO_MUTANTS_SHA256  $tmp/cargo-mutants.tar.gz" | sha256sum --check --quiet
        mkdir -p "$dir"
        tar --extract --gzip --file "$tmp/cargo-mutants.tar.gz" --directory "$tmp"
        install -m 0755 "$(find "$tmp" -type f -name cargo-mutants | head -1)" "$dir/cargo-mutants"
        rm -rf "$tmp"
    fi
    CARGO_MUTANTS="$dir/cargo-mutants"
    "$CARGO_MUTANTS" mutants --version >&2
}

# The members of the workspace, without `cyclops-`, one per line, from cargo.
members() {
    cargo tree --workspace --locked --depth 0 --prefix none --edges normal \
        | sed -n 's/^cyclops-\([a-z0-9-]*\) v[^ ]* (\/.*$/\1/p' | sort -u
}

# The members whose tests link cyclops-$1 (itself included), comma-separated, with `cyclops-`.
test_packages() {
    cargo tree --workspace --locked --prefix none --edges normal,build,dev --invert "cyclops-$1" \
        | sed -n 's/^\(cyclops-[a-z0-9-]*\) v[^ ]* (\/.*$/\1/p' | sort -u | paste -sd, -
}

known="$(members)"
[ -n "$known" ] || { echo "mutants: cargo gave no member of the workspace" >&2; exit 1; }

crates=()
while [ $# -gt 0 ]; do
    case "$1" in
        --) shift; break ;;
        all) crates+=(liaison messages lx200); shift ;;
        *)
            if grep -qxF -- "$1" <<< "$known"; then
                crates+=("$1"); shift
            else
                echo "mutants: '$1' is not a member of the workspace; the members (without cyclops-), or all:" >&2
                echo "$known" | paste -sd' ' - >&2
                exit 2
            fi ;;
    esac
done
[ ${#crates[@]} -gt 0 ] || crates=(liaison messages lx200)

install_cargo_mutants

# Each mutant is a build and a test run in a copy of the workspace: without debug information the
# builds and links are shorter, and no test reads it.
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0

# Parallel copies. The tests of the liaison and of lx200 measure delays against the fake mount;
# under too many neighbours a test failing on time would count a mutant as caught that is not —
# the error that hides a blind spot. Four jobs on the runner's twelve processors: the measured cost
# of that is above (one or two false « caught » per full run); fewer jobs, a longer run.
JOBS="${MUTANTS_JOBS:-4}"

status=0
for crate in "${crates[@]}"; do
    tests="$(test_packages "$crate")"
    excludes=()
    case "$crate" in
        capture)
            excludes=(--exclude capture/src/main.rs --exclude capture/src/camera.rs)
            echo "== not played in cyclops-capture: src/main.rs and src/camera.rs, the binary, which needs the feature camera (libcamera, absent from the runner; compiled by CI / pi-camera, run by no test of the suite)" >&2
            ;;
        *)
            if grep -q '^\[features\]' "$crate/Cargo.toml"; then
                echo "mutants: warning: cyclops-$crate declares features; only what it compiles with its default features is played" >&2
            fi
            ;;
    esac
    out="$FIRMWARE_DIR/target/mutants/$crate"
    rm -rf "$out"
    mkdir -p "$out"
    echo "== mutants of cyclops-$crate, commit $(git rev-parse HEAD 2>/dev/null || echo unknown)" >&2
    echo "== the tests of: $tests" >&2
    start=$(date +%s)
    # Exit 2: mutants missed; 3: timeouts; 4: the baseline (the suite, unmutated) is red, and no
    # mutant was played. The two first are the result; the third stops everything.
    rc=0
    "$CARGO_MUTANTS" mutants --package "cyclops-$crate" --test-package "$tests" "${excludes[@]}" \
        --jobs "$JOBS" --output "$out" "$@" || rc=$?
    echo "== cyclops-$crate: exit $rc, $(( $(date +%s) - start )) s" >&2
    case $rc in
        0 | 2 | 3) ;;
        *) echo "mutants: cargo-mutants failed on cyclops-$crate (exit $rc)" >&2; status=$rc ;;
    esac
done
exit $status
