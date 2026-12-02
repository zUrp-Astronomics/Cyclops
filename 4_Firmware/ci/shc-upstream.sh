#!/usr/bin/env bash
# Checks that the TeenAstro code the ported hand controller compiles
# (4_Firmware/shc_cyclops_teenastro/upstream/: TeenAstroSHC, its libraries, U8g2) is TeenAstro's
# own, at the pinned commit efe66bd, file for file, and that its fonts are U8g2's. The reference is
# not TeenAstro's forge: it is the copy of TeenAstro at efe66bd the project's workshop keeps, the
# tree ref/teenastro/Release_1.6/ of the branch `workshop` of this repository, read on the project's
# own forge (the checkout's `origin`, with the credentials actions/checkout keeps in the checkout),
# as 5_App/ost/source.sh reads OST. The link with efe66bd is the values pinned in this repository:
# the blob ids of upstream-manifest.txt (`git ls-tree -r efe66bd`) and the blob id of U8g2's
# u8g2_fonts.c, FONTS_BLOB below; a workshop copy that differs from them fails the check.
# 1. upstream/ holds exactly the files of upstream-manifest.txt;
# 2. the workshop's copy is the manifest: for each path, the blob id of the manifest (the trees
#    only are read, then the blobs a patch or the fonts need);
# 3. each file is that blob, byte for byte, unless a patch of patches/ touches it; then it is the
#    blob plus the patches, applied with `git apply`. The patches are the two the ticket permits
#    (#100): the screen's constructor in SmartController.cpp, the #ifndef around LX200_GXAS_TIMEOUT
#    in LX200Client.h; any other patched path fails;
# 4. fonts/u8g2_fonts_shc.c is what fonts/extract.sh extracts from U8g2's u8g2_fonts.c, the blob
#    FONTS_BLOB of the workshop's copy, for the fonts of fonts/fonts.txt: each font identical to
#    upstream's, byte for byte.
# Nothing is read from TeenAstro's forge; when the project's forge fails, no other source is tried.
# Played by shc.sh, in the CI job `shc`, after its tests, ci/shc-upstream-test.sh. Needs bash,
# git, awk and the project's forge.
#
# SHC_FONTS_BLOB, when set, is read in place of FONTS_BLOB (the tests, whose fonts are not U8g2's).

set -euo pipefail

UPSTREAM_COMMIT=efe66bd9cc2c692418b5557efcceeed80137e894
WORKSHOP_BRANCH=workshop
WORKSHOP_TREE=ref/teenastro/Release_1.6
FONTS_PATH=libraries/U8g2/src/clib/u8g2_fonts.c
FONTS_BLOB="${SHC_FONTS_BLOB:-f4a43b635d7b497b440f666b33f529f0c073c3eb}"
PERMITTED_PATCHED='TeenAstroSHC/SmartController.cpp
libraries/TeenAstroLX200io/src/LX200Client.h'

fail() {
    echo "shc-upstream: $*" >&2
    exit 1
}

shc="$(cd "$(dirname "${BASH_SOURCE[0]}")/../shc_cyclops_teenastro" && pwd)"
copy="$shc/upstream"
manifest="$shc/upstream-manifest.txt"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

# 1. The files, against the manifest.
grep -v '^#' "$manifest" | awk 'NF { print $2 }' | LC_ALL=C sort >"$work/listed"
(cd "$copy" && find . -type f | sed 's#^\./##' | LC_ALL=C sort) >"$work/present"
if ! diff -u "$work/listed" "$work/present" >&2; then
    fail "upstream/ and upstream-manifest.txt do not list the same files (- listed, + present)"
fi

# 2. The workshop's copy, against the manifest. A partial read of the branch: its last commit and
#    its trees; the blobs a patch or the fonts need are fetched after, by their id.
repo="$(git -C "$shc" rev-parse --show-toplevel 2>/dev/null)" ||
    fail "$shc is not in a git checkout: no forge to read the workshop's copy of TeenAstro from"
origin="$(git -C "$repo" remote get-url origin 2>/dev/null)" ||
    fail "the checkout $repo has no remote 'origin' to read $WORKSHOP_TREE of $WORKSHOP_BRANCH from"
ref="$work/workshop.git"
git init -q --bare "$ref"
# The checkout's credentials (actions/checkout keeps the job's token in its http.*.extraheader).
while read -r key value; do
    git -C "$ref" config --add "$key" "$value"
done < <(git -C "$repo" config --local --get-regexp '^http\..*\.extraheader$' || true)
git -C "$ref" remote add origin "$origin"
git -C "$ref" config remote.origin.promisor true
git -C "$ref" config remote.origin.partialclonefilter blob:none
timeout 900 git -C "$ref" fetch -q --depth 1 --filter=blob:none origin "refs/heads/$WORKSHOP_BRANCH" ||
    fail "cannot read the branch $WORKSHOP_BRANCH from $origin (the workshop's copy of TeenAstro)"
workshop="$(git -C "$ref" rev-parse FETCH_HEAD)"
git -C "$ref" cat-file -e "$workshop:$WORKSHOP_TREE" 2>/dev/null ||
    fail "no $WORKSHOP_TREE on the branch $WORKSHOP_BRANCH ($workshop) of $origin"
grep -v '^#' "$manifest" | awk 'NF { print $1 "  " $2 }' | LC_ALL=C sort -k2 >"$work/manifest"
sed "s#^#$WORKSHOP_TREE/#" "$work/listed" | xargs git -C "$ref" ls-tree -r "$workshop" -- |
    awk -v prefix="$WORKSHOP_TREE/" '{ path = $4; sub("^" prefix, "", path); print $3 "  " path }' |
    LC_ALL=C sort -k2 >"$work/workshop"
if ! diff -u "$work/workshop" "$work/manifest" >&2; then
    fail "the workshop's $WORKSHOP_TREE ($WORKSHOP_BRANCH, $workshop) is not upstream-manifest.txt, the tree of $UPSTREAM_COMMIT (- workshop, + manifest)"
fi

# 3. The files, against their blobs, modulo the patches.
patched="$work/patched"
: >"$patched"
for patch in "$shc"/patches/*.patch; do
    [ -e "$patch" ] || continue
    sed -n 's#^+++ b/##p' "$patch" >>"$patched"
done
LC_ALL=C sort -u -o "$patched" "$patched"
while read -r path; do
    grep -qxF "$path" <<<"$PERMITTED_PATCHED" ||
        fail "a patch touches $path: the ticket permits two patches only (SmartController.cpp, LX200Client.h)"
done <"$patched"
while read -r blob path; do
    if grep -qxF "$path" "$patched"; then
        mkdir -p "$work/tree/$(dirname "$path")"
        timeout 900 git -C "$ref" cat-file blob "$blob" >"$work/tree/$path" ||
            fail "cannot read the blob $blob of $path from the workshop's copy"
    elif [ "$(git hash-object --no-filters "$copy/$path")" != "$blob" ]; then
        fail "$path differs from upstream, and no patch of patches/ touches it"
    fi
done <"$work/manifest"
for patch in "$shc"/patches/*.patch; do
    [ -e "$patch" ] || continue
    git -C "$work/tree" apply -p1 "$patch" 2>&1 || fail "$(basename "$patch") does not apply to upstream"
done
while read -r path; do
    cmp -s "$work/tree/$path" "$copy/$path" || fail "$path is not upstream plus the patches of patches/"
done <"$patched"

# 4. The fonts, extracted again from U8g2's u8g2_fonts.c (31 MB, fetched for this check only), the
#    pinned blob of the workshop's copy.
fonts_blob="$(git -C "$ref" rev-parse "$workshop:$WORKSHOP_TREE/$FONTS_PATH" 2>/dev/null)" ||
    fail "no $FONTS_PATH in the workshop's $WORKSHOP_TREE ($workshop)"
[ "$fonts_blob" = "$FONTS_BLOB" ] ||
    fail "the workshop's $FONTS_PATH is the blob $fonts_blob, the pinned one (efe66bd's) is $FONTS_BLOB"
timeout 900 git -C "$ref" cat-file blob "$FONTS_BLOB" >"$work/u8g2_fonts.c" ||
    fail "cannot read the blob $FONTS_BLOB of $FONTS_PATH from the workshop's copy"
[ "$(git hash-object --no-filters "$work/u8g2_fonts.c")" = "$FONTS_BLOB" ] ||
    fail "the $FONTS_PATH read from the workshop is not the blob $FONTS_BLOB"
bash "$shc/fonts/extract.sh" "$work/u8g2_fonts.c" "$shc/fonts/fonts.txt" >"$work/u8g2_fonts_shc.c" ||
    fail "fonts/extract.sh failed on upstream's $FONTS_PATH"
cmp -s "$work/u8g2_fonts_shc.c" "$shc/fonts/u8g2_fonts_shc.c" ||
    fail "fonts/u8g2_fonts_shc.c is not the extraction of fonts.txt from upstream's $FONTS_PATH"
fonts="$(grep -cv '^#' "$shc/fonts/fonts.txt" || true)"

echo "shc-upstream: $(wc -l <"$work/listed") files, those of $UPSTREAM_COMMIT (the workshop's" \
    "$WORKSHOP_TREE at $workshop, as the manifest pins); patched: $(tr '\n' ' ' <"$patched");" \
    "$fonts fonts, U8g2's bytes (blob $FONTS_BLOB)" >&2
