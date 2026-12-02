#!/usr/bin/env bash
# The tests of fake-mount-upstream.sh, on copies of the fake mount's crate (its upstream/, patches/,
# upstream-manifest.txt and upstream-blobs/), altered one way each: the copy as committed passes;
# a file of upstream/ that is not its blob, a patched file that is not its blob plus the patches, a
# file missing, a file in excess, a patch TeenAstro delivered changed, a kept blob that is not its
# id's, a kept blob missing or in excess, a manifest id changed, each fails the script with the
# message that names it. `refresh` on a tree rebuilt from the copy changes nothing, and on a tree
# with one file changed it moves that file's id, which the check then refuses.
# No network: each run is watched — git's trace of every git command, spies in PATH for the
# network's tools — and, where the machine allows a user namespace, the committed copy is checked
# again with no network at all (`unshare -rn`). The script itself holds no URL and no remote.
# Played by check.sh before the check; anywhere with bash, git and sha256sum:
#   bash 4_Firmware/ci/tests/fake-mount-upstream_test.sh

set -euo pipefail

FIRMWARE="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
SCRIPT="$FIRMWARE/ci/fake-mount-upstream.sh"
CRATE="$FIRMWARE/fake-mount"
T="$(mktemp -d)"
trap 'rm -rf "$T"' EXIT
export GIT_CONFIG_NOSYSTEM=1 GIT_CONFIG_GLOBAL=/dev/null

mkdir "$T/spy"
for tool in curl wget ssh scp rsync nc ncat socat telnet ftp; do
    printf '#!/bin/sh\necho "%s $*" >>"$FMU_TEST_TOOLS_LOG"\nexit 1\n' "$tool" >"$T/spy/$tool"
    chmod +x "$T/spy/$tool"
done

failures=0
fresh() { # a copy of the crate's checked files in $T/crate
    rm -rf "$T/crate"
    mkdir "$T/crate"
    cp -R "$CRATE/upstream" "$CRATE/patches" "$CRATE/upstream-blobs" "$CRATE/upstream-manifest.txt" "$T/crate/"
}
run() { # args...: the script on $T/crate, watched; its stderr in $T/err, its status in $status
    status=0
    rm -f "$T/git.trace" "$T/tools.log"
    FAKE_MOUNT_UPSTREAM_CRATE="$T/crate" GIT_TRACE="$T/git.trace" FMU_TEST_TOOLS_LOG="$T/tools.log" \
        PATH="$T/spy:$PATH" bash "$SCRIPT" "$@" 2>"$T/err" || status=$?
}
no_network() { # nothing of the run went out: no outgoing git command, no network tool
    local tried
    tried="$({
        [ ! -e "$T/git.trace" ] || sed -n 's/^.*trace: [a-z_-]*: //p' "$T/git.trace" |
            grep -E '://|git-remote-|git[ -](clone|fetch|pull|push|ls-remote|remote)( |$)' || true
        cat "$T/tools.log" 2>/dev/null || true
    })"
    [ -z "$tried" ] && return 0
    printf 'tried the network: %s\n' "$tried" >>"$T/err"
    return 1
}
check() { # name condition...: one case
    local name="$1"
    shift
    if "$@" && no_network; then
        echo "fake-mount-upstream_test: ok    $name" >&2
    else
        echo "fake-mount-upstream_test: FAIL  $name; it said (status $status):" >&2
        sed 's/^/    /' "$T/err" >&2
        failures=$((failures + 1))
    fi
}
passes() { [ "$status" -eq 0 ]; }
fails_saying() { [ "$status" -ne 0 ] && grep -qF -- "$1" "$T/err"; }
blob_of() { # path: its id in the manifest
    awk -v p="$1" '$2 == p { print $1 }' "$T/crate/upstream-manifest.txt"
}

UNPATCHED=TeenAstroMainUnit/Command_A.cpp
PATCHED=TeenAstroMainUnit/Command_GX.cpp

fresh
run
check "the copy as committed passes" passes

fresh
echo '// one more line' >>"$T/crate/upstream/$UNPATCHED"
run
check "a file no patch touches, changed" fails_saying "$UNPATCHED differs from upstream"

fresh
sed -i '1s/^/ /' "$T/crate/upstream/$PATCHED"
run
check "a patched file, changed" fails_saying "$PATCHED is not upstream plus the patches"

fresh
rm "$T/crate/upstream/$UNPATCHED"
run
check "a file missing" fails_saying "do not list the same files"

fresh
echo extra >"$T/crate/upstream/TeenAstroMainUnit/Extra.cpp"
run
check "a file in excess" fails_saying "do not list the same files"

fresh
echo ' ' >>"$T/crate/patches/0005-axes-snapshot.patch"
run
check "a patch TeenAstro delivered, changed" fails_saying "a patch TeenAstro delivered is not the file it delivered"

fresh
blob="$(blob_of "$PATCHED")"
echo '// one more line' >>"$T/crate/upstream-blobs/$blob"
run
check "a kept blob, changed" fails_saying "upstream-blobs/$blob is not the blob of its id"

fresh
rm "$T/crate/upstream-blobs/$blob"
run
check "a kept blob missing" fails_saying "upstream-blobs/ does not hold the blobs"

fresh
cp "$T/crate/upstream/$UNPATCHED" "$T/crate/upstream-blobs/$(blob_of "$UNPATCHED")"
run
check "a kept blob in excess" fails_saying "upstream-blobs/ does not hold the blobs"

fresh
sed -i "s#^$blob  #0000000000000000000000000000000000000000  #" "$T/crate/upstream-manifest.txt"
run
check "a patched file's id changed in the manifest" fails_saying "upstream-blobs/ does not hold the blobs"

fresh
sed -i "s#^$(blob_of "$UNPATCHED")  #0000000000000000000000000000000000000000  #" "$T/crate/upstream-manifest.txt"
run
check "an unpatched file's id changed in the manifest" fails_saying "$UNPATCHED differs from upstream"

# A tree of TeenAstro rebuilt from the copy: the unpatched files as they are, the patched ones from
# their kept blobs. `refresh` on it gives back the same values.
fresh
mkdir "$T/tree"
grep -v '^#' "$T/crate/upstream-manifest.txt" | awk 'NF && $1 ~ /^[0-9a-f]{40}$/' |
    while read -r id path; do
        mkdir -p "$T/tree/$(dirname "$path")"
        if [ -e "$T/crate/upstream-blobs/$id" ]; then
            cp "$T/crate/upstream-blobs/$id" "$T/tree/$path"
        else
            cp "$T/crate/upstream/$path" "$T/tree/$path"
        fi
    done
run refresh "$T/tree"
unchanged() { diff -r "$CRATE/upstream-blobs" "$T/crate/upstream-blobs" >>"$T/err" &&
    diff "$CRATE/upstream-manifest.txt" "$T/crate/upstream-manifest.txt" >>"$T/err"; }
check "refresh on the tree of the copy changes nothing" eval 'passes && unchanged'

fresh
echo '// one more line' >>"$T/tree/$UNPATCHED"
run refresh "$T/tree"
moved() { [ "$(blob_of "$UNPATCHED")" = "$(git hash-object --no-filters "$T/tree/$UNPATCHED")" ]; }
check "refresh on a changed tree moves the id, and the check refuses it" \
    eval 'fails_saying "$UNPATCHED differs from upstream" && moved'

# No URL, no remote, in the script.
status=0
: >"$T/err"
grep -nE '://|remote|github' "$SCRIPT" >"$T/err" && status=1
check "the script holds no URL and no remote" passes

# The committed copy, with no network at all, where a user namespace is allowed.
if unshare -rn true 2>/dev/null; then
    status=0
    unshare -rn bash "$SCRIPT" 2>"$T/err" || status=$?
    check "the committed copy, under unshare -rn" passes
else
    echo "fake-mount-upstream_test: skip  unshare -rn (no user namespace here); the watch above holds" >&2
fi

[ "$failures" -eq 0 ] || { echo "fake-mount-upstream_test: $failures case(s) failed" >&2; exit 1; }
echo "fake-mount-upstream_test: all cases as expected" >&2
