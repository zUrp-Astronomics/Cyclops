#!/usr/bin/env bash
# SOURCE: cyclops — 4_Firmware/ci/real-corpus.sh, the CI job `corpus`
# AUTHOR: engineer
# DATE: 2026-10-12
# STATUS: active
#
# Solves the real-sky corpus with cyclops-solve and judges every solution against an independent
# reference (4_Firmware/corpus/README.md):
#   1. builds cyclops-stardb and cyclops-corpus;
#   2. generates one database per band of the corpus with cyclops-stardb, from the pinned
#      catalogue (checked by SHA-256, as ci/stardb-test-base.sh does); the bands are
#      `cyclops-corpus plan`'s, centred on each expected field by the margin of corpus.txt;
#   3. takes the images of the corpus from their pinned commit, each checked by its SHA-256;
#   4. solves each image with astrometry.net's solve-field, the reference, from the Debian
#      packages pinned in corpus/paquets-ci;
#   5. runs `cyclops-corpus check`, which checks each image against its SHA-256, solves it with
#      cyclops-solve at its default parameters, judges it, and prints the report. Its exit status
#      is the job's: it fails on a single false solution, or on fewer images right than the
#      floor written in corpus.txt (README.md, "The job").
#
# Its tools. In CI (the job `corpus`), the steps of the chains pose them, read from the cache: the
# pinned Rust (rust-env.sh), and the apt set of corpus/paquets-ci — netpbm; astrometry.net and its
# Tycho-2 index files, both pinned there (another version could solve differently, so it is
# re-pinned on purpose, never floated) —, and the job's step Amorce, the template's amorce
# (scripts/ci/amorce.sh), gcc and libc6-dev, Rust's linker, installed in the image from the CI's
# cache; the script installs nothing (system-packages.sh). The catalogue's archive and the images
# are downloaded once per SHA-256 and read again afterwards (pinned.sh). Elsewhere it runs as root
# in a fresh `debian:trixie` amd64 container, where it installs that set by apt-get: never on a
# workstation. Replay, from the repository's root:
#   docker run --rm -v "$PWD":/cyclops -w /cyclops debian:trixie bash 4_Firmware/ci/real-corpus.sh
# Needs the network, the first time: Debian, rustup and crates, files.pythonhosted.org (the
# catalogue), raw.githubusercontent.com (the images).

set -euo pipefail

FIRMWARE_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

fail() {
    echo "real-corpus: $*" >&2
    exit 1
}

# shellcheck source=/dev/null
. /etc/os-release
[ "${VERSION_CODENAME:-}" = trixie ] || fail "this is ${PRETTY_NAME:-an unknown system}, not Debian trixie"

echo "== system packages" >&2
# gcc and libc6-dev, the linker Rust needs: in CI, the job's step Amorce (corpus/paquets-ci, why).
bash "$FIRMWARE_DIR/ci/system-packages.sh" ca-certificates curl gcc libc6-dev
bash "$FIRMWARE_DIR/ci/system-packages.sh" --declared "$FIRMWARE_DIR/corpus/paquets-ci"
# solve-field's Python (image2pnm, removelines) imports astrometry.net's modules and numpy from the apt
# set in CI: an entry of the runner's cache, which nothing may write once published (a modified entry
# is refused on the next run, CI run 6779). No bytecode is written beside them.
export PYTHONDONTWRITEBYTECODE=1
# astrometry.net's configuration: the one beside solve-field, in the apt set the chain posed
# (its index path rewritten for the entry by the recipe), else the image's.
solve_field="$(command -v solve-field)" || fail "no solve-field on the PATH"
astrometry_cfg="$(dirname "$(dirname "$(dirname "$solve_field")")")/etc/astrometry.cfg"
[ -f "$astrometry_cfg" ] || astrometry_cfg=/etc/astrometry.cfg
echo "real-corpus: $solve_field, its configuration $astrometry_cfg: $(grep -E '^[[:space:]]*add_path' "$astrometry_cfg" | tr '\n' ' ')" >&2

source "$(dirname "${BASH_SOURCE[0]}")/rust-env.sh"
cd "$FIRMWARE_DIR"

echo "== build cyclops-stardb and cyclops-corpus" >&2
cargo build --locked --release -p cyclops-stardb -p cyclops-corpus
stardb="$FIRMWARE_DIR/target/release/cyclops-stardb"
corpus="$FIRMWARE_DIR/target/release/cyclops-corpus"

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
mkdir "$work/databases" "$work/images" "$work/reference"

pin() {
    "$stardb" catalog | sed -n "s/^$1=//p"
}

echo "== catalogue: $(pin package) $(pin version)" >&2
sdist="$(bash "$FIRMWARE_DIR/ci/pinned.sh" catalogue "$(pin sdist_url)" "$(pin sdist_sha256)" \
    "the catalogue's archive, $(pin package) $(pin version)")" ||
    fail "the catalogue archive cannot be had at its pinned SHA-256 (above)"
tar --extract --gzip --file "$sdist" --directory "$work" "$(pin sdist_member)"
catalog="$work/$(pin sdist_member)"

"$corpus" plan >"$work/plan"

while read -r kind name min max; do
    [ "$kind" = band ] || continue
    echo "== database for band $name: $min° to $max°" >&2
    "$stardb" generate --catalog "$catalog" --min-fov "$min" --max-fov "$max" \
        --out "$work/databases/$name.t3db"
done <"$work/plan"

while read -r kind file sha256 url; do
    [ "$kind" = image ] || continue
    echo "== image $file" >&2
    # Read from the cache, by its SHA-256 (cyclops-corpus check checks it again by its name).
    image="$(bash "$FIRMWARE_DIR/ci/pinned.sh" corpus-image "$url" "$sha256" "the image $file of the corpus")" ||
        fail "the image $file cannot be had at its pinned SHA-256 (above)"
    cp "$image" "$work/images/$file"
    # The reference. Its scale range, 5° to 40° of width, is wide and owes nothing to the
    # expected field; --crpix-center puts the tangent point at the image centre.
    if ! solve-field --config "$astrometry_cfg" --overwrite --no-plots --new-fits none --crpix-center \
        --scale-units degwidth --scale-low 5 --scale-high 40 --cpulimit 120 \
        --temp-dir "$work" --dir "$work/reference" "$work/images/$file" >"$work/$file.log" 2>&1; then
        tail -n 20 "$work/$file.log" >&2
    fi
    grep -E 'Field center: \(RA,Dec\)|Field size|log-odds ratio' "$work/$file.log" >&2 ||
        echo "solve-field did not solve $file" >&2
done <"$work/plan"

echo "== cyclops-solve on the corpus, judged against the reference" >&2
"$corpus" check --images "$work/images" --databases "$work/databases" \
    --reference "$work/reference"
