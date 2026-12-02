#!/usr/bin/env bash
# The tests of source.sh, OST's source for the bench, on copies of its own (a small repository that
# is not OST, bundled here): the copy as pinned gives the commit; a copy of another SHA-256, a
# commit the copy does not hold, an archive of another SHA-256, each fails the script with a message
# that names what differs, and none of them tries any other source. Git only, no network: git is
# allowed no transport but local files, which would make an attempt fail in silence, so each run is
# watched: git's own trace of every git run, and spies in PATH for the network's tools; what they
# see fails the case, and the watch is itself tested on scripts that do try. A program that reaches
# the network by itself (a python's urllib) is not seen. The last cases read the copy from a
# checkout's forge, as the job does, that forge being a bare repository here.
# Played by bench.sh before the source; anywhere with git and bash:
#   bash 5_App/ost/tests/source_test.sh

set -euo pipefail

SOURCE="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)/source.sh"
T="$(mktemp -d)"
trap 'rm -rf "$T"' EXIT
export GIT_ALLOW_PROTOCOL=file
export GIT_CONFIG_NOSYSTEM=1 GIT_CONFIG_GLOBAL=/dev/null
export GIT_AUTHOR_NAME=t GIT_AUTHOR_EMAIL=t@t GIT_COMMITTER_NAME=t GIT_COMMITTER_EMAIL=t@t
export GIT_AUTHOR_DATE='2026-11-04T00:00:00Z' GIT_COMMITTER_DATE='2026-11-04T00:00:00Z'

# The upstream: two commits, the first one pinned (an ancestor, not a head of the bundle).
git init -q "$T/up"
echo one >"$T/up/a"
git -C "$T/up" add a
git -C "$T/up" commit -q -m one
base="$(git -C "$T/up" rev-parse HEAD)"
echo two >"$T/up/a"
git -C "$T/up" commit -q -am two
git -C "$T/up" tag head
git -C "$T/up" bundle create -q "$T/copy.bundle" head
copy_sha256="$(sha256sum "$T/copy.bundle" | cut -d' ' -f1)"
archive_sha256="$(git -C "$T/up" archive --format=tar "$base" | sha256sum | cut -d' ' -f1)"
unknown=0123456789abcdef0123456789abcdef01234567

# The network's tools: in the run's PATH, they write down their call and fail, installed or not.
mkdir "$T/spy"
for tool in curl wget ssh scp rsync nc ncat socat telnet ftp lftp aria2c; do
    printf '#!/bin/sh\necho "%s $*" >>"$OST_TEST_TOOLS_LOG"\nexit 1\n' "$tool" >"$T/spy/$tool"
    chmod +x "$T/spy/$tool"
done

failures=0
upstream() { # bundle_sha256 commit archive_sha256: an upstream.txt
    printf 'bundle_branch workshop\nbundle_path ref/copy.bundle\nbundle_sha256 %s\ncommit %s\narchive_sha256 %s\n' \
        "$1" "$2" "$3" >"$T/upstream.txt"
}
watched() { # command...: the command under the watch, its stderr in $T/err, its status in $status
    status=0
    rm -f "$T/git.trace" "$T/tools.log"
    GIT_TRACE="$T/git.trace" OST_TEST_TOOLS_LOG="$T/tools.log" PATH="$T/spy:$PATH" "$@" 2>"$T/err" || status=$?
}
run() { # bundle: the script on it
    rm -rf "$T/dest" "$T/work"
    OST_UPSTREAM="$T/upstream.txt" OST_BENCH_BUNDLE="$1" watched bash "$SOURCE" "$T/dest" "$T/work"
}
check() { # name condition...: one case
    local name="$1"
    shift
    if "$@"; then
        echo "source_test: ok    $name" >&2
    else
        echo "source_test: FAIL  $name; it said:" >&2
        sed 's/^/    /' "$T/err" >&2
        failures=$((failures + 1))
    fi
}
says() { grep -qF -- "$1" "$T/err"; }
# What the trace saw of git, by every path and in its children: its commands alone, without the
# trace's own columns.
traced() { [ ! -e "$T/git.trace" ] || sed -n 's/^.*trace: [a-z_-]*: //p' "$T/git.trace"; }
# git's commands that can go out; a named remote or a host:path is no URL, so this is by command.
outgoing='^(/[^ ]*/)?git[ -]((clone|fetch|fetch-pack|pull|push|ls-remote|remote|submodule)( |$)|archive .*--remote)'
no_other_source() { # source...: nothing tried but those; what was, added to $T/err
    local tried source only=()
    for source in "$@"; do only+=(-e "$source"); done
    tried="$({
        traced | grep -E '://|git-remote-' || true
        traced | grep -E "$outgoing" | grep -vF "${only[@]}" || true
        cat "$T/tools.log" 2>/dev/null || true
    })"
    [ -z "$tried" ] && return 0
    printf 'tried, beside the copy: %s\n' "$tried" >>"$T/err"
    return 1
}
fetched_the_copy() { # bundle: the trace did see the fetch from it, so that its silence means something
    traced | grep -E "$outgoing" | grep -qF -- "$1" || { echo "the trace saw no fetch from $1" >>"$T/err"; return 1; }
}

# The watch, on scripts that try elsewhere once their copy has failed, each in its way: it must see
# them all, whether git refuses the transport (as here) or not. The same scripts' status is not
# looked at: the attempt alone is what the watch is for.
git init -q "$T/control"
while read -r attempt; do
    watched bash -c "cd '$T/control' && { git fetch -q '$T/copy.bundle' $unknown || $attempt; }"
    if no_other_source "$T/copy.bundle"; then
        echo "source_test: FAIL  the watch did not see: $attempt" >&2
        failures=$((failures + 1))
    else
        echo "source_test: ok    the watch sees: $attempt" >&2
    fi
done <<'ATTEMPTS'
git fetch -q https://forge.invalid/ost.git HEAD
git fetch -q http://forge.invalid/ost.git HEAD
git fetch -q ssh://git@forge.invalid/ost.git HEAD
git fetch -q git://forge.invalid/ost.git HEAD
git fetch -q git@forge.invalid:ost.git HEAD
git fetch -q forge.invalid:ost.git HEAD
git remote add forge forge.invalid:ost.git
git clone -q forge.invalid:ost.git elsewhere
git pull -q forge.invalid:ost.git HEAD
git ls-remote forge.invalid:ost.git
git archive --remote=forge.invalid:ost.git HEAD
"$(command -v git)" fetch -q forge.invalid:ost.git HEAD
git -c url.https://forge.invalid/.insteadOf=ost: fetch -q ost:ost.git HEAD
curl -fsSL https://forge.invalid/ost.tar
wget -q https://forge.invalid/ost.tar
ssh git@forge.invalid
ATTEMPTS

upstream "$copy_sha256" "$base" "$archive_sha256"
run "$T/copy.bundle"
check "the copy as pinned gives the commit" \
    eval '[ "$status" -eq 0 ] && [ "$(git -C "$T/dest" rev-parse HEAD)" = "$base" ] && [ "$(cat "$T/dest/a")" = one ] && fetched_the_copy "$T/copy.bundle" && no_other_source "$T/copy.bundle"'

cp "$T/copy.bundle" "$T/altered.bundle"
printf 'x' >>"$T/altered.bundle"
altered_sha256="$(sha256sum "$T/altered.bundle" | cut -d' ' -f1)"
run "$T/altered.bundle"
check "an altered copy fails, naming the file and both SHA-256" \
    eval '[ "$status" -ne 0 ] && says "$T/altered.bundle" && says "$altered_sha256" && says "$copy_sha256" && [ ! -e "$T/dest" ] && no_other_source "$T/altered.bundle"'

upstream "$copy_sha256" "$unknown" "$archive_sha256"
run "$T/copy.bundle"
check "a commit the copy does not hold fails, naming the commit and the copy, and nothing else is tried" \
    eval '[ "$status" -ne 0 ] && says "$unknown" && says "is not in the copy of OST $T/copy.bundle" && fetched_the_copy "$T/copy.bundle" && no_other_source "$T/copy.bundle"'

wrong=0000000000000000000000000000000000000000000000000000000000000000
upstream "$copy_sha256" "$base" "$wrong"
run "$T/copy.bundle"
check "an archive of another SHA-256 fails, naming both, and nothing else is tried" \
    eval '[ "$status" -ne 0 ] && says "$archive_sha256" && says "$wrong" && fetched_the_copy "$T/copy.bundle" && no_other_source "$T/copy.bundle"'

printf 'commit %s\n' "$base" >"$T/upstream.txt"
run "$T/copy.bundle"
check "an upstream.txt without the copy's pins fails, naming the key" \
    eval '[ "$status" -ne 0 ] && says "no '\''bundle_branch'\''"'

upstream "$copy_sha256" "$base" "$archive_sha256"
run "$T/missing.bundle"
check "a copy that is not there fails, naming it" \
    eval '[ "$status" -ne 0 ] && says "$T/missing.bundle" && no_other_source "$T/missing.bundle"'

# The copy read from the checkout's forge, the job's way: a checkout of its own, its origin a bare
# repository beside it, without then with what the workshop holds. Nothing but that origin and the
# copy read from it may be tried, on the failures as on the success.
mkdir -p "$T/checkout/5_App/ost"
cp "$SOURCE" "$T/checkout/5_App/ost/source.sh"
git init -q "$T/checkout"
git init -q --bare "$T/forge.git"
git -C "$T/forge.git" config uploadpack.allowFilter true
git -C "$T/checkout" remote add origin "$T/forge.git"
read_copy() { # the script on the forge, as it stands
    rm -rf "$T/dest" "$T/work"
    OST_UPSTREAM="$T/upstream.txt" watched env -u OST_BENCH_BUNDLE bash "$T/checkout/5_App/ost/source.sh" "$T/dest" "$T/work"
}

upstream "$copy_sha256" "$base" "$archive_sha256"
read_copy
check "a forge without the branch fails, naming it, and nothing else is tried" \
    eval '[ "$status" -ne 0 ] && says "cannot read the branch workshop from $T/forge.git" && no_other_source origin'

git -C "$T/up" push -q "$T/forge.git" head:refs/heads/workshop
read_copy
check "a branch without the copy fails, naming it, and nothing else is tried" \
    eval '[ "$status" -ne 0 ] && says "no ref/copy.bundle on the branch workshop" && no_other_source origin'

git init -q "$T/workshop"
mkdir "$T/workshop/ref"
cp "$T/copy.bundle" "$T/workshop/ref/copy.bundle"
git -C "$T/workshop" add ref
git -C "$T/workshop" commit -q -m copy
git -C "$T/workshop" push -q -f "$T/forge.git" HEAD:refs/heads/workshop
read_copy
check "the copy read from the forge gives the commit, and nothing else is tried" \
    eval '[ "$status" -eq 0 ] && [ "$(git -C "$T/dest" rev-parse HEAD)" = "$base" ] && fetched_the_copy "$T/work/ost-copy/copy.bundle" && no_other_source origin "$T/work/ost-copy/copy.bundle"'

[ "$failures" -eq 0 ] || { echo "source_test: $failures case(s) failed" >&2; exit 1; }
echo "source_test: all cases as expected" >&2
