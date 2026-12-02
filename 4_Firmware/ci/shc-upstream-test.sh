#!/usr/bin/env bash
# The tests of shc-upstream.sh, on copies of its own: a checkout made here, holding the script and
# the hand controller's upstream/, manifest, patches and fonts as they are in this repository, its
# origin a bare repository beside it, the forge, whose branch `workshop` holds a workshop's copy
# of TeenAstro built from them (each manifest file, the two patched files taken back to their
# upstream blob by `git apply -R`). U8g2's u8g2_fonts.c (31 MB) is not in this repository: the
# workshop's stand-in is fonts/u8g2_fonts_shc.c itself, from which extract.sh draws the same file
# again, and its blob is given to the script by SHC_FONTS_BLOB in place of U8g2's.
# The copy as it is passes; each alteration fails the script with a message that names it: a file
# of upstream/ that differs, out of the patches or in a patched file; a file missing from upstream/
# or one too many; a font that differs; a patch on a third file; a workshop copy that is not the
# manifest, or whose u8g2_fonts.c is not the pinned blob; a forge without the branch. Git is allowed
# no transport but local files, and each run is traced: a URL or a network tool seen fails the case.
# Played by shc.sh before shc-upstream.sh; anywhere with git, awk and bash:
#   bash 4_Firmware/ci/shc-upstream-test.sh

set -euo pipefail

CI_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
SHC="$(cd "$CI_DIR/../shc_cyclops_teenastro" && pwd)"
TREE=ref/teenastro/Release_1.6
FONTS_PATH=libraries/U8g2/src/clib/u8g2_fonts.c
T="$(mktemp -d)"
trap 'rm -rf "$T"' EXIT
export GIT_ALLOW_PROTOCOL=file
export GIT_CONFIG_NOSYSTEM=1 GIT_CONFIG_GLOBAL=/dev/null
export GIT_AUTHOR_NAME=t GIT_AUTHOR_EMAIL=t@t GIT_COMMITTER_NAME=t GIT_COMMITTER_EMAIL=t@t
export GIT_AUTHOR_DATE='2026-11-14T00:00:00Z' GIT_COMMITTER_DATE='2026-11-14T00:00:00Z'

# The pristine material: the hand controller's files the script reads.
mkdir -p "$T/pristine"
cp -a "$SHC/upstream" "$SHC/upstream-manifest.txt" "$SHC/patches" "$SHC/fonts" "$T/pristine/"

# The workshop's copy: every manifest file at its upstream blob, U8g2's fonts' stand-in, and a file
# the manifest does not list (the workshop holds all of TeenAstro's tree).
ws="$T/workshop/$TREE"
grep -v '^#' "$SHC/upstream-manifest.txt" | awk 'NF { print $2 }' | while read -r path; do
    mkdir -p "$ws/$(dirname "$path")"
    cp "$SHC/upstream/$path" "$ws/$path"
done
for patch in "$SHC"/patches/*.patch; do
    git -C "$ws" apply -R -p1 "$patch"
done
mkdir -p "$ws/$(dirname "$FONTS_PATH")"
cp "$SHC/fonts/u8g2_fonts_shc.c" "$ws/$FONTS_PATH"
echo "not the hand controller's" >"$ws/README.md"
fonts_blob="$(git hash-object --no-filters "$ws/$FONTS_PATH")"
git init -q "$T/workshop"
git -C "$T/workshop" add ref
git -C "$T/workshop" commit -q -m workshop
# The stand-in is right only if every blob is the manifest's: else the cases below prove nothing.
grep -v '^#' "$SHC/upstream-manifest.txt" | awk 'NF' | while read -r blob path; do
    [ "$(git -C "$T/workshop" rev-parse "HEAD:$TREE/$path")" = "$blob" ] ||
        { echo "shc-upstream-test: the workshop built here is not the manifest at $path" >&2; exit 1; }
done

git init -q --bare "$T/forge.git"
git -C "$T/forge.git" config uploadpack.allowFilter true
git -C "$T/forge.git" config uploadpack.allowAnySHA1InWant true
git -C "$T/workshop" push -q "$T/forge.git" HEAD:refs/heads/workshop

# The network's tools: in the run's PATH, they write down their call and fail, installed or not.
mkdir "$T/spy"
for tool in curl wget ssh scp rsync nc ncat socat telnet ftp lftp aria2c; do
    printf '#!/bin/sh\necho "%s $*" >>"$SHC_TEST_TOOLS_LOG"\nexit 1\n' "$tool" >"$T/spy/$tool"
    chmod +x "$T/spy/$tool"
done

checkout="$T/checkout"
shc="$checkout/4_Firmware/shc_cyclops_teenastro"
fresh() { # a checkout as the repository has it, its origin the forge
    rm -rf "$checkout"
    mkdir -p "$checkout/4_Firmware/ci" "$shc"
    cp "$CI_DIR/shc-upstream.sh" "$checkout/4_Firmware/ci/"
    cp -a "$T/pristine/." "$shc/"
    git init -q "$checkout"
    git -C "$checkout" remote add origin "$T/forge.git"
}
status=0
run() { # the script on the checkout, traced; its stderr in $T/err, its status in $status
    status=0
    rm -f "$T/git.trace" "$T/tools.log"
    GIT_TRACE="$T/git.trace" SHC_TEST_TOOLS_LOG="$T/tools.log" PATH="$T/spy:$PATH" \
        SHC_FONTS_BLOB="${1:-$fonts_blob}" bash "$checkout/4_Firmware/ci/shc-upstream.sh" 2>"$T/err" ||
        status=$?
}
failures=0
check() { # name condition...: one case
    local name="$1"
    shift
    if "$@"; then
        echo "shc-upstream-test: ok    $name" >&2
    else
        echo "shc-upstream-test: FAIL  $name; it said:" >&2
        sed 's/^/    /' "$T/err" >&2
        failures=$((failures + 1))
    fi
}
says() { grep -qF -- "$1" "$T/err"; }
# Nothing reached but the forge: no URL in git's trace, no remote helper, no network tool; and the
# forge was read, so that this silence means something.
only_the_forge() {
    local tried
    tried="$({
        grep -E '://|git-remote-|github' "$T/git.trace" 2>/dev/null || true
        cat "$T/tools.log" 2>/dev/null || true
    })"
    [ -z "$tried" ] || { printf 'tried, beside the forge: %s\n' "$tried" >>"$T/err"; return 1; }
    grep -qF "$T/forge.git" "$T/git.trace" || { echo "the trace saw no read of the forge" >>"$T/err"; return 1; }
}
fails() { [ "$status" -ne 0 ]; }

fresh
run
check "the copy as it is passes, the forge alone read" \
    eval '[ "$status" -eq 0 ] && says "212 files, those of efe66bd" && only_the_forge'

fresh
printf '\n' >>"$shc/upstream/TeenAstroSHC/SHC_text.h"
run
check "a file of upstream/ that differs, out of the patches, fails, naming it" \
    eval 'fails && says "TeenAstroSHC/SHC_text.h differs from upstream" && only_the_forge'

fresh
printf '\n' >>"$shc/upstream/TeenAstroSHC/SmartController.cpp"
run
check "a patched file that is not upstream plus its patch fails, naming it" \
    eval 'fails && says "TeenAstroSHC/SmartController.cpp is not upstream plus the patches" && only_the_forge'

fresh
rm "$shc/upstream/TeenAstroSHC/SHC_text.h"
run
check "a file missing from upstream/ fails, naming it" \
    eval 'fails && says "do not list the same files" && says "-TeenAstroSHC/SHC_text.h"'

fresh
echo extra >"$shc/upstream/TeenAstroSHC/extra.h"
run
check "a file too many in upstream/ fails, naming it" \
    eval 'fails && says "do not list the same files" && says "+TeenAstroSHC/extra.h"'

fresh
sed -i '0,/0x/s/0x/0X/' "$shc/fonts/u8g2_fonts_shc.c"
run
check "a font that differs from U8g2's fails" \
    eval 'fails && says "fonts/u8g2_fonts_shc.c is not the extraction" && only_the_forge'

fresh
sed -i 's#libraries/TeenAstroLX200io/src/LX200Client.h#libraries/TeenAstroLX200io/src/LX200Client.cpp#g' \
    "$shc/patches/0002-GXAS-timeout-from-the-build.patch"
run
check "a patch on a third file fails, naming it" \
    eval 'fails && says "a patch touches libraries/TeenAstroLX200io/src/LX200Client.cpp"'

fresh
run 0000000000000000000000000000000000000000
check "a workshop whose u8g2_fonts.c is not the pinned blob fails, naming both" \
    eval 'fails && says "0000000000000000000000000000000000000000" && says "$fonts_blob" && only_the_forge'

# A workshop copy that is not the manifest: a file altered, then a file removed.
git -C "$T/workshop" checkout -q -b altered
printf '\n' >>"$ws/TeenAstroSHC/SHC_text.h"
git -C "$T/workshop" commit -q -am altered
git -C "$T/workshop" push -q -f "$T/forge.git" HEAD:refs/heads/workshop
fresh
run
check "a workshop file that is not the manifest's blob fails, naming it" \
    eval 'fails && says "is not upstream-manifest.txt" && says "TeenAstroSHC/SHC_text.h" && only_the_forge'

git -C "$T/workshop" rm -q "$TREE/TeenAstroSHC/SHC_text.h"
text_blob="$(awk '$2 == "TeenAstroSHC/SHC_text.h" { print $1 }' "$SHC/upstream-manifest.txt")"
git -C "$T/workshop" commit -q -m removed
git -C "$T/workshop" push -q -f "$T/forge.git" HEAD:refs/heads/workshop
run
check "a file missing from the workshop fails, naming it" \
    eval 'fails && says "is not upstream-manifest.txt" && says "+$text_blob  TeenAstroSHC/SHC_text.h" && only_the_forge'

git -C "$T/forge.git" update-ref -d refs/heads/workshop
run
check "a forge without the branch fails, naming it, and nothing else is tried" \
    eval 'fails && says "cannot read the branch workshop from $T/forge.git" && only_the_forge'

git -C "$checkout" remote remove origin
run
check "a checkout without origin fails" \
    eval 'fails && says "has no remote '\''origin'\''"'

[ "$failures" -eq 0 ] || { echo "shc-upstream-test: $failures case(s) failed" >&2; exit 1; }
echo "shc-upstream-test: all cases as expected" >&2
