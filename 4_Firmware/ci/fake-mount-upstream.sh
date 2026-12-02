#!/usr/bin/env bash
# Checks, without the network, that the firmware the fake mount compiles
# (4_Firmware/fake-mount/upstream/) is TeenAstro's own at the pinned commit
# (UPSTREAM_COMMIT below), plus the patches of fake-mount/patches/, file for file. The link with
# that commit is held by values kept in the repository, checked once against upstream when they
# were written:
#   - fake-mount/upstream-manifest.txt, the upstream git blob id of each file of the copy;
#   - the SHA-256 of the patches TeenAstro delivered, pinned below;
#   - fake-mount/upstream-blobs/, the upstream blob of each file a patch touches, named by its id.
# The check:
# 0. the patches TeenAstro delivered are the files it delivered: their SHA-256;
# 1. upstream/ holds exactly the files of the manifest: the upstream files (a blob id) and the
#    files a patch creates (the patch's name);
# 2. upstream-blobs/ holds exactly the blobs of the manifest's files that a patch touches, each one
#    the blob of its id (`git hash-object`);
# 3. each file is its blob, byte for byte, unless a patch touches it; then it is the kept upstream
#    blob plus the patches, applied in their order with `git apply`. A file a patch creates is
#    exactly what the patch creates. A patch is applied to the files of the copy only: the files it
#    touches that the copy does not hold (TeenAstro's emulator, app, test suites, the reply-length
#    table in JSON) are left out, and only in a directory the copy does not hold — a file the patch
#    touches in a directory of the copy must be in the copy, or the check fails.
# Played by check.sh. Needs bash, git and sha256sum; no network, no repository.
#
# The values are refreshed from a tree of TeenAstro at UPSTREAM_COMMIT, such as the workshop's copy
# ref/teenastro/Release_1.6_dbf2e36/ (git tree d5ae84a13e812e57d3ba87f515e9067e27bb714a):
#   bash 4_Firmware/ci/fake-mount-upstream.sh refresh <TREE>
# It rewrites the manifest's blob ids from the tree and upstream-blobs/ from its files, then plays
# the check. On the tree of the pinned commit it changes nothing: `git status` clean is the proof
# that the kept values are still upstream's. Whoever runs it vouches that TREE is that commit.
#
# FAKE_MOUNT_UPSTREAM_CRATE replaces the crate's directory (the tests, on altered copies).

set -euo pipefail

UPSTREAM_COMMIT=dbf2e369a547dfb0f01c22679fc95dddc1e78a20

# The patches TeenAstro delivered (its repository, `main` @ 4f3d30cb, upstream-patches/; its PR #68
# and #63), byte for byte: they are not edited (fake-mount/README.md, « What makes it the board »).
TEENASTRO_PATCHES="
4275d19722b3d45084f29c05b36c973f8bd8147433fb13d0b5f911d524e12a5d  0004-tracking-offset-lease.patch
a5223cc5be436d3ec3ee961bb2cee8945191e89fa16c04123570c3584909b102  0005-axes-snapshot.patch
"

fail() {
    echo "fake-mount-upstream: $*" >&2
    exit 1
}

crate="${FAKE_MOUNT_UPSTREAM_CRATE:-$(cd "$(dirname "${BASH_SOURCE[0]}")/../fake-mount" && pwd)}"
copy="$crate/upstream"
manifest="$crate/upstream-manifest.txt"
blobs="$crate/upstream-blobs"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

# The manifest's lists. An upstream line starts with a blob id, a line of a file a patch creates
# with the name of that patch.
read_manifest() {
    grep -v '^#' "$manifest" | awk 'NF { print $2 }' | LC_ALL=C sort >"$work/listed"
    grep -v '^#' "$manifest" | awk 'NF && $1 ~ /^[0-9a-f]{40}$/ { print $1 "  " $2 }' |
        LC_ALL=C sort -k2 >"$work/manifest"
    grep -v '^#' "$manifest" | awk 'NF && $1 !~ /^[0-9a-f]{40}$/ { print $1 "  " $2 }' |
        LC_ALL=C sort -k2 >"$work/created"
    # The directories of the copy: a file a patch touches there must be in the copy.
    awk '{ d = $0; if (!sub(/\/[^\/]*$/, "", d)) d = "."; print d }' "$work/listed" |
        LC_ALL=C sort -u >"$work/dirs"
}

# For each patch: the paths it touches, those it creates; which of them the copy holds. The files
# of the copy a patch touches are in $work/patched; the blobs they need in $work/needed.
read_patches() {
    patched="$work/patched"
    : >"$patched"
    : >"$work/left-out"
    for patch in "$crate"/patches/*.patch; do
        [ -e "$patch" ] || continue
        name="$(basename "$patch")"
        sed -n 's#^+++ b/##p' "$patch" | LC_ALL=C sort -u >"$work/touched.$name"
        awk '/^--- \/dev\/null$/ { getline; if (sub(/^\+\+\+ b\//, "")) print }' "$patch" |
            LC_ALL=C sort -u >"$work/creates.$name"
        LC_ALL=C comm -12 "$work/touched.$name" "$work/listed" >"$work/in-copy.$name"
        [ -s "$work/in-copy.$name" ] || fail "$name touches no file of the copy"
        while read -r path; do
            if grep -qxF "$path" "$work/listed"; then
                continue
            fi
            if grep -qxF "$(dirname "$path")" "$work/dirs"; then
                fail "$name touches $path, in a directory of the copy, and the copy does not hold it"
            fi
            echo "$name  $path" >>"$work/left-out"
        done <"$work/touched.$name"
        cat "$work/in-copy.$name" >>"$patched"
    done
    LC_ALL=C sort -u -o "$patched" "$patched"
    while read -r blob path; do
        if grep -qxF "$path" "$patched"; then
            echo "$blob"
        fi
    done <"$work/manifest" | LC_ALL=C sort -u >"$work/needed"
}

refresh() { # tree: the manifest's ids and upstream-blobs/, from that tree of TeenAstro
    local tree="$1" blob
    [ -d "$tree" ] || fail "refresh: $tree is not a directory"
    read_manifest
    while read -r _ path; do
        [ -f "$tree/$path" ] || fail "refresh: $tree has no $path"
        echo "$path $(git hash-object --no-filters "$tree/$path")"
    done <"$work/manifest" >"$work/ids"
    awk 'NR == FNR { id[$1] = $2; next }
         /^#/ || NF == 0 || $1 !~ /^[0-9a-f]{40}$/ { print; next }
         { print id[$2] "  " $2 }' "$work/ids" "$manifest" >"$work/manifest.new"
    cat "$work/manifest.new" >"$manifest"
    read_manifest
    read_patches
    rm -rf "$blobs"
    mkdir -p "$blobs"
    while read -r blob path; do
        if grep -qxF "$path" "$patched"; then
            cp "$tree/$path" "$blobs/$blob"
        fi
    done <"$work/manifest"
    echo "fake-mount-upstream: refreshed from $tree: $(wc -l <"$work/ids") ids, $(find "$blobs" -type f | wc -l) blobs" >&2
}

case "${1:-}" in
"") ;;
refresh)
    [ $# -eq 2 ] || fail "usage: $0 [refresh <TREE of TeenAstro at $UPSTREAM_COMMIT>]"
    refresh "$2"
    ;;
*) fail "usage: $0 [refresh <TREE of TeenAstro at $UPSTREAM_COMMIT>]" ;;
esac

# 0. TeenAstro's patches, against their pinned SHA-256.
echo "$TEENASTRO_PATCHES" | awk 'NF' >"$work/teenastro-patches"
(cd "$crate/patches" && sha256sum --quiet -c "$work/teenastro-patches") >&2 ||
    fail "a patch TeenAstro delivered is not the file it delivered (patches/, SHA-256 above)"

# 1. The files, against the manifest.
read_manifest
(cd "$copy" && find . -type f | sed 's#^\./##' | LC_ALL=C sort) >"$work/present"
if ! diff -u "$work/listed" "$work/present" >&2; then
    fail "upstream/ and upstream-manifest.txt do not list the same files (- listed, + present)"
fi

# 2. The kept upstream blobs: those the patched files need, no other, each the blob of its id.
read_patches
[ -d "$blobs" ] || fail "upstream-blobs/ is missing"
(cd "$blobs" && find . -type f | sed 's#^\./##' | LC_ALL=C sort) >"$work/kept"
if ! diff -u "$work/needed" "$work/kept" >&2; then
    fail "upstream-blobs/ does not hold the blobs of the patched files of the manifest (- needed, + kept)"
fi
while read -r blob; do
    [ "$(git hash-object --no-filters "$blobs/$blob")" = "$blob" ] ||
        fail "upstream-blobs/$blob is not the blob of its id"
done <"$work/kept"

# 3. The files, against their upstream blobs, modulo the patches.
# A file of the manifest a patch creates is named with that patch, and that patch creates it.
while read -r name path; do
    [ -e "$work/creates.$name" ] || fail "$path: the manifest names $name, which is not in patches/"
    grep -qxF "$path" "$work/creates.$name" || fail "$path: $name does not create it"
done <"$work/created"
for patch in "$crate"/patches/*.patch; do
    [ -e "$patch" ] || continue
    name="$(basename "$patch")"
    while read -r path; do
        if grep -qxF "$path" "$work/listed" && ! grep -qxF "$name  $path" "$work/created"; then
            fail "$name creates $path: the manifest must name it with $name"
        fi
    done <"$work/creates.$name"
done
mkdir -p "$work/tree"
while read -r blob path; do
    if grep -qxF "$path" "$patched"; then
        mkdir -p "$work/tree/$(dirname "$path")"
        cp "$blobs/$blob" "$work/tree/$path"
    elif [ "$(git hash-object --no-filters "$copy/$path")" != "$blob" ]; then
        fail "$path differs from upstream, and no patch of patches/ touches it"
    fi
done <"$work/manifest"
for patch in "$crate"/patches/*.patch; do
    [ -e "$patch" ] || continue
    name="$(basename "$patch")"
    includes=()
    while read -r path; do
        includes+=("--include=$path")
    done <"$work/in-copy.$name"
    (cd "$work/tree" && git apply -p1 "${includes[@]}" "$patch") 2>&1 ||
        fail "$name does not apply to upstream"
done
while read -r path; do
    [ -e "$work/tree/$path" ] || fail "$path: no patch of patches/ yields it"
    cmp -s "$work/tree/$path" "$copy/$path" || fail "$path is not upstream plus the patches of patches/"
done <"$patched"

echo "fake-mount-upstream: $(wc -l <"$work/listed") files, those of $UPSTREAM_COMMIT (the manifest's ids) and those the patches create; patched, from upstream-blobs/: $(tr '\n' ' ' <"$patched")" >&2
if [ -s "$work/left-out" ]; then
    echo "fake-mount-upstream: left out, outside the copy's directories:" >&2
    sed 's/^/  /' "$work/left-out" >&2
fi
