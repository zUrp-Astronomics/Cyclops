#!/usr/bin/env bash
# SOURCE: cyclops — 4_Firmware/ci/vendor-check.sh, the vendored crates are the published ones, patched
# AUTHOR: engineer
# DATE: 2026-10-15
# STATUS: active
#
# Checks that each crate of 4_Firmware/vendor/ is the crate crates.io publishes (the .crate
# archive, checked by its SHA-256, the checksum Cargo.lock held for it), plus
# vendor/<crate>.patch and nothing else, file for file. Why the copies exist: vendor/README.md.
# Played by check.sh. Needs bash, curl, sha256sum, tar, git (for `git apply`), and the network
# (static.crates.io) the first time only: each published crate is downloaded once per SHA-256 and
# read again afterwards (pinned.sh: in CI, the cache the recipes of scripts/ci/ share; elsewhere, the
# temporary directory). A published crate it cannot obtain stops it with the code 75, a prerequisite
# unavailable (check.sh).

set -euo pipefail

# crate version sha256 of the published .crate
CRATES=(
    "libcamera 0.7.0 0af3de3417824209a2f1619bce9c2b19aca5bdeb4233376208fcea87e6104f36"
    "libcamera-sys 0.7.0 bb33a6d621530b7d10c25d8871d86615e84249854d8e5974812ca77458df9253"
)

fail() {
    echo "vendor-check: $*" >&2
    exit 1
}

pinned="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)/pinned.sh"
vendor="$(cd "$(dirname "${BASH_SOURCE[0]}")/../vendor" && pwd)"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

# vendor/ holds exactly the crates above, each with its patch, and the README.
expected="README.md"
for entry in "${CRATES[@]}"; do
    read -r crate _ _ <<<"$entry"
    expected+=$'\n'"$crate"$'\n'"$crate.patch"
done
if ! diff -u <(LC_ALL=C sort <<<"$expected") <(cd "$vendor" && ls -A | LC_ALL=C sort) >&2; then
    fail "vendor/ does not hold exactly the crates this script checks (- expected, + present)"
fi

for entry in "${CRATES[@]}"; do
    read -r crate version sha256 <<<"$entry"
    published="$work/$crate"
    if ! archive="$(bash "$pinned" crates-io "https://static.crates.io/crates/$crate/$crate-$version.crate" "$sha256" \
        "$crate $version, as crates.io publishes it")"; then
        echo "vendor-check: prerequisite unavailable: $crate $version from crates.io, at its pinned SHA-256" >&2
        exit 75
    fi
    mkdir "$published"
    tar --extract --gzip --file "$archive" --directory "$published" --strip-components=1
    (cd "$published" && git apply --whitespace=nowarn "$vendor/$crate.patch") ||
        fail "$crate.patch does not apply to $crate $version as published"
    if ! diff -r "$published" "$vendor/$crate" >&2; then
        fail "vendor/$crate is not $crate $version plus $crate.patch (< expected, > vendored)"
    fi
    echo "vendor-check: vendor/$crate is $crate $version from crates.io plus $crate.patch" >&2
done
