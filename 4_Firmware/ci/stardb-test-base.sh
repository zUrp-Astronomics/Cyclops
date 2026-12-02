#!/usr/bin/env bash
# SOURCE: cyclops — 4_Firmware/ci/stardb-test-base.sh, the CI job `stardb`
# AUTHOR: engineer
# DATE: 2026-10-11
# STATUS: active
#
# Shows that the database generation is reproducible: it downloads the pinned catalogue, generates
# the test database twice from the parameters of its committed record, and requires both runs to
# give the same bytes as each other and as the committed `stardb/bases/test-20-24.t3db`, with the
# same record. It generates the small test database only: this job is a required status on `main`.
#
# Its tools: the pinned Rust of rust-env.sh (in CI, the toolchain and the crates the steps of the
# chains pose, scripts/ci/recettes/rust.sh; elsewhere rustup, and the crates from crates.io). The
# catalogue's archive is downloaded once per SHA-256 and read again afterwards (pinned.sh: in CI, the
# cache the recipes share; elsewhere the temporary directory), from files.pythonhosted.org.
# The catalogue's URL and fingerprints come from the tool itself (`cyclops-stardb catalog`): the
# archive is checked here, the extracted file by the generator.

set -euo pipefail

source "$(dirname "${BASH_SOURCE[0]}")/rust-env.sh"
cd "$FIRMWARE_DIR"

fail() {
    echo "stardb: $*" >&2
    exit 1
}

echo "== build cyclops-stardb" >&2
cargo build --locked --release -p cyclops-stardb
tool="$FIRMWARE_DIR/target/release/cyclops-stardb"

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

pin() {
    "$tool" catalog | sed -n "s/^$1=//p"
}

echo "== catalogue: $(pin package) $(pin version)" >&2
sdist="$(bash "$FIRMWARE_DIR/ci/pinned.sh" catalogue "$(pin sdist_url)" "$(pin sdist_sha256)" \
    "the catalogue's archive, $(pin package) $(pin version)")" ||
    fail "the catalogue archive cannot be had at its pinned SHA-256 (above)"
tar --extract --gzip --file "$sdist" --directory "$work" "$(pin sdist_member)"
catalog="$work/$(pin sdist_member)"

committed="stardb/bases/test-20-24"
for run in 1 2; do
    echo "== generation $run" >&2
    mkdir "$work/run$run"
    "$tool" regenerate --catalog "$catalog" --record "$committed.record" \
        --out "$work/run$run/test-20-24.t3db"
done

echo "== the two generations are identical" >&2
cmp "$work/run1/test-20-24.t3db" "$work/run2/test-20-24.t3db" ||
    fail "two generations from the same inputs differ"
cmp "$work/run1/test-20-24.record" "$work/run2/test-20-24.record" ||
    fail "two generations from the same inputs give different records"

echo "== and identical to the committed test database" >&2
if ! cmp "$work/run1/test-20-24.record" "$committed.record"; then
    diff "$committed.record" "$work/run1/test-20-24.record" >&2 || true
    fail "the committed record is not what the generator writes"
fi
cmp "$work/run1/test-20-24.t3db" "$committed.t3db" ||
    fail "the committed test database is not what the generator writes"
"$tool" check "$committed.t3db"

echo "== reproducible: $(sha256sum "$committed.t3db")" >&2
