#!/usr/bin/env bash
# OST's source for the bench, at the commit of upstream.txt, taken from the git copy of OST the
# project's workshop keeps (a bundle on the branch `workshop` of this repository, on its own forge),
# never from OST's forge: the copy checked by its SHA-256 before any use, the commit taken from it,
# the SHA-256 of its `git archive` checked. Called by bench.sh (the step « OST at its pinned
# commit, checked »), and by tests/source_test.sh against copies of its own:
#   bash 5_App/ost/source.sh DEST WORK
# DEST, the repository made (removed first), checked out at the commit; WORK, where the copy is
# read to. It fails, naming what differs, on a copy of another SHA-256, a commit the copy does not
# hold, an archive of another SHA-256: no other source is tried.
#
# OST_BENCH_BUNDLE, when set, is the copy's path, read in place of the workshop's (a workstation, a
# pod that has the workshop; the tests); checked all the same. OST_UPSTREAM, when set, is the
# upstream.txt read in place of the bench's (the tests).

set -euo pipefail

BENCH_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
UPSTREAM="${OST_UPSTREAM:-$BENCH_DIR/upstream.txt}"
DEST="${1:?usage: source.sh DEST WORK}"
WORK="${2:?usage: source.sh DEST WORK}"

fail() {
    echo "ost-bench: $*" >&2
    exit 1
}

pin() { # the value of key $1 in upstream.txt
    awk -v k="$1" '$1 == k { print $2; found = 1 } END { exit !found }' "$UPSTREAM" ||
        fail "no '$1' in $UPSTREAM"
}

bundle_branch="$(pin bundle_branch)"
bundle_path="$(pin bundle_path)"
bundle_sha256="$(pin bundle_sha256)"
commit="$(pin commit)"
archive_sha256="$(pin archive_sha256)"

# The copy: the workshop's file, read from this repository's forge, unless OST_BENCH_BUNDLE names one.
if [ -n "${OST_BENCH_BUNDLE:-}" ]; then
    bundle="$OST_BENCH_BUNDLE"
    [ -f "$bundle" ] || fail "the copy of OST $bundle (OST_BENCH_BUNDLE) is not a file"
    echo "ost-bench: the copy of OST is $bundle (OST_BENCH_BUNDLE)" >&2
else
    repo="$(git -C "$BENCH_DIR" rev-parse --show-toplevel 2>/dev/null)" ||
        fail "$BENCH_DIR is not in a git checkout: set OST_BENCH_BUNDLE to the copy of OST ($bundle_path of the branch $bundle_branch)"
    origin="$(git -C "$repo" remote get-url origin 2>/dev/null)" ||
        fail "the checkout $repo has no remote 'origin' to read $bundle_path of $bundle_branch from: set OST_BENCH_BUNDLE"
    bundle="$WORK/ost-copy/$(basename "$bundle_path")"
    copy="$WORK/ost-copy/workshop.git"
    rm -rf "$WORK/ost-copy"
    mkdir -p "$WORK/ost-copy"
    git init -q --bare "$copy"
    # The checkout's credentials (actions/checkout keeps the job's token in its http.*.extraheader).
    while read -r key value; do
        git -C "$copy" config --add "$key" "$value"
    done < <(git -C "$repo" config --local --get-regexp '^http\..*\.extraheader$' || true)
    # A partial read: the branch's last commit and its trees, the copy's blob alone fetched after.
    git -C "$copy" remote add origin "$origin"
    git -C "$copy" config remote.origin.promisor true
    git -C "$copy" config remote.origin.partialclonefilter blob:none
    timeout 900 git -C "$copy" fetch -q --depth 1 --filter=blob:none origin "refs/heads/$bundle_branch" ||
        fail "cannot read the branch $bundle_branch from $origin (the workshop's copy of OST)"
    workshop="$(git -C "$copy" rev-parse FETCH_HEAD)"
    timeout 900 git -C "$copy" cat-file blob "$workshop:$bundle_path" >"$bundle" ||
        fail "no $bundle_path on the branch $bundle_branch ($workshop) of $origin"
    rm -rf "$copy"
    echo "ost-bench: the copy of OST is $bundle_path of $bundle_branch ($workshop), $(stat -c %s "$bundle") bytes" >&2
fi

got_bundle="$(sha256sum "$bundle" | cut -d' ' -f1)"
[ "$got_bundle" = "$bundle_sha256" ] ||
    fail "the copy of OST $bundle has SHA-256 $got_bundle, upstream.txt says $bundle_sha256"

rm -rf "$DEST"
mkdir -p "$DEST"
git -C "$DEST" init -q
git -C "$DEST" fetch -q "$bundle" "$commit" ||
    fail "the commit $commit (upstream.txt) is not in the copy of OST $bundle; no other source is tried"
fetched="$(git -C "$DEST" rev-parse FETCH_HEAD)"
[ "$fetched" = "$commit" ] || fail "fetched $fetched from $bundle, not $commit"
got_sha256="$(git -C "$DEST" archive --format=tar "$fetched" | sha256sum | cut -d' ' -f1)"
[ "$got_sha256" = "$archive_sha256" ] ||
    fail "the archive of $commit has SHA-256 $got_sha256, upstream.txt says $archive_sha256"
git -C "$DEST" checkout -q --detach "$fetched"
echo "ost-bench: OST $commit ($(git -C "$DEST" log -1 --format='%cs, %s' HEAD)), archive SHA-256 $got_sha256: as pinned; the copy's SHA-256 $got_bundle: as pinned" >&2
