#!/usr/bin/env bash
# A pinned file, downloaded once per SHA-256 and read again afterwards: played by the scripts of the
# CI jobs for the files they pin and that no recipe of scripts/ci/recettes/ poses (the published
# crates of vendor-check.sh, the catalogue's sdist of stardb-test-base.sh and real-corpus.sh, the
# images of the corpus, the INDI bundle of 5_App/ost/bench.sh).
#
#   bash 4_Firmware/ci/pinned.sh TOOL URL SHA256 WHAT
#
# prints the path of the file, in the immutable entry `TOOL/SHA256/` of the cache the recipes share,
# `$LCARS_CI_CACHE_DIR/$GITHUB_REPOSITORY/` (scripts/ci/socle.sh, `entree_immuable`, kept as the
# template gives it): the entry is read again if its file has the pinned SHA-256; else it is
# prepared beside it — the file downloaded and checked against the SHA-256 before it is published,
# by `mv -T` — and a job that loses the race reads the winner's. Out of a CI job (a workstation, a
# pod), the socle puts the entry in the temporary directory (`${RUNNER_TEMP:-/tmp}/outils-sans-cache/`,
# it says so on stderr): it is read again there as long as it lasts. The file is read, never
# written: a caller copies it, or extracts from it.
#
# It fails, the socle's message on stderr, when the file cannot be had: the download failed, or did
# not give the SHA-256, or an entry is there that is not valid (the socle says to remove it). Its
# messages go to stderr: stdout is the path alone. A script of its own, not a function: the socle
# relies on `set -e`, which bash ignores in a function called from a condition (`if ! f=$(…)`).

set -euo pipefail

[ "$#" -eq 4 ] || { echo "usage: pinned.sh TOOL URL SHA256 WHAT" >&2; exit 2; }
tool="$1" url="$2" sha="$3" what="$4"
[[ "$tool" =~ ^[a-z0-9][a-z0-9._-]*$ && "$sha" =~ ^[0-9a-f]{64}$ && "$url" == https://* ]] ||
    { echo "pinned: not a tool, an https:// URL and a SHA-256: '$tool' '$url' '$sha'" >&2; exit 2; }

# shellcheck source=../../scripts/ci/socle.sh
. "$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)/scripts/ci/socle.sh"

name="${url##*/}"
name="${name%%\?*}"
[[ "$name" =~ ^[A-Za-z0-9._+-]+$ ]] || name=file

pinned_valid() {
    [ -f "$1/$name" ] && [ "$(sha256sum "$1/$name" | cut -d' ' -f1)" = "$sha" ]
}

pinned_prepare() {
    telecharger "$url" "$1/$name" sha256 "$sha"
    chmod 444 "$1/$name"
}

entree_immuable "$(parent_cache "$tool")" "$sha" pinned_prepare pinned_valid "$what" >&2
printf '%s\n' "$ENTREE/$name"
