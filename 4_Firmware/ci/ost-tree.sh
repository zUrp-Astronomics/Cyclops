#!/usr/bin/env bash
# OST's tree for an image: the pinned commit, the series applied.
#
#   bash 4_Firmware/ci/ost-tree.sh DEST WORK
#
# Makes in DEST the tree an image builds OST from: the commit of 5_App/ost/upstream.txt taken from
# the workshop's git copy by 5_App/ost/source.sh, checked by its SHA-256, the series of
# 5_App/ost/upstream-patches/ applied on it by series.py, in the order of index.txt. WORK is where
# the copy is read to. Nothing of OST or of its patches is copied into this repository, and what is
# built changes when index.txt changes.
#
# Prints, one `key=value` per line on stdout: commit (OST's), head (the commit of the series'
# stack: it changes from one run to the other, the patches are applied again, each a fresh commit
# date), tree (its git tree, the same for the same series), patches (how many, by index.txt).
# Fails, naming what differs, as source.sh and series.py do.
#
# Runs where git and python3 are; on the forge, through the job's token, as the bench does.

set -euo pipefail

FIRMWARE_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
OST_DIR="$(cd "$FIRMWARE_DIR/.." && pwd)/5_App/ost"
DEST="${1:?usage: ost-tree.sh DEST WORK}"
WORK="${2:?usage: ost-tree.sh DEST WORK}"
SERIES="${OST_SERIES_DIR:-$OST_DIR/upstream-patches}"

# (In a container, the checkout may belong to another user than root.)
export GIT_CONFIG_COUNT=1 GIT_CONFIG_KEY_0=safe.directory GIT_CONFIG_VALUE_0='*'
mkdir -p "$WORK"
bash "$OST_DIR/source.sh" "$DEST" "$WORK" >&2
python3 -I "$OST_DIR/series.py" apply --series "$SERIES" --repo "$DEST" >&2
commit="$(awk '$1 == "commit" { print $2 }' "$OST_DIR/upstream.txt")"
head="$(git -C "$DEST" rev-parse HEAD)"
tree="$(git -C "$DEST" rev-parse 'HEAD^{tree}')"
patches="$(grep -c '^patch ' "$SERIES/index.txt")"
applied="$(git -C "$DEST" rev-list --count "$commit..HEAD")"
[ "$applied" = "$patches" ] ||
    { echo "ost-tree: $patches patches in index.txt, $applied applied on $commit" >&2; exit 1; }
echo "commit=$commit"
echo "head=$head"
echo "tree=$tree"
echo "patches=$patches"
