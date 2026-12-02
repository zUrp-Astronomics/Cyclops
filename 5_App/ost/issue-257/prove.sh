#!/usr/bin/env bash
# The proof of the patches of OST #257 (5_App/ost/issue-257/README.md): OST fetched at the head of
# its branch for #257 (upstream.txt) and checked; the patches applied there by `git am`; OST built
# twice in one tree, without the patches then with them, Release and linked as its Debian package
# links (debian/rules: `-Wl,--no-as-needed -fPIC`), with `-Wl,-z,defs`, every binary then checked
# by `ldd -r`; then prove257.py runs both builds side by side and checks the criteria of the README.
# In OST's own CI image, as the job `ost-bench` uses it (it installs system packages: never on a
# workstation), from the repository's root:
#   docker run --rm -v "$PWD":/cyclops -w /cyclops "$OST_BENCH_IMAGE" bash 5_App/ost/issue-257/prove.sh
# with OST_BENCH_IMAGE the `container:` of the job `ost-bench` in .gitea/workflows/ci.yml. Not a job of
# the CI: played by hand, or by a trial.
#
# Every step is timed, in the log as it ends and in a table at the end.

set -euo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
export DEBIAN_FRONTEND=noninteractive

WORK="${OST257_WORK:-/tmp/ost-257}"
GIT="$WORK/git"      # the clone: the base, and the patches applied by git am
TREE="$WORK/tree"    # the tree built: the base exported, then the same patches applied
BUILD="$WORK/build"

# The modules OST's packages install (OST_RUNTIME_TARGETS, CMakeLists.txt; checked below), and the
# dummy module, which they do not install: the library the proof adds and removes.
MODULES=(ostallsky ostblindpec ostfocus ostguider ostindipanel ostinspector ostmeteo ostmonitor
    ostnavigator ostparkmanager ostplanner ostpolar ostsequencer oststacker)
EXTRA=(ostdummy)

fail() {
    echo "ost-257: $*" >&2
    exit 1
}

step_rows=()
step_title=""
step_start=0
step_end() {
    [ -n "$step_title" ] || return 0
    local took=$((SECONDS - step_start))
    step_rows+=("$(printf '%6d s  %-7s %s' "$took" "${1:-ok}" "$step_title")")
    echo "-- $step_title: $took s" >&2
    step_title=""
}
step() {
    step_end
    step_title="$1"
    step_start=$SECONDS
    echo "== [$(date -u +%H:%M:%S)] $1" >&2
}
finish() {
    local status=$?
    if [ "$status" -ne 0 ]; then
        step_end FAILED
    else
        step_end ok
    fi
    echo "ost-257: the steps, $SECONDS s in all:" >&2
    printf '  %s\n' "${step_rows[@]}" >&2
    [ "$status" -eq 0 ] || echo "ost-257: FAILED" >&2
    return "$status"
}
trap finish EXIT

pin() { # the value of key $1 in upstream.txt
    awk -v k="$1" '$1 == k { print $2; found = 1 } END { exit !found }' "$HERE/upstream.txt" ||
        fail "no '$1' in $HERE/upstream.txt"
}

step "system packages"
apt-get update -qq
# As bench.sh: OST's build dependencies, and what it needs at run time; dpkg-dev for its version
# outside git (generate-version.sh).
apt-get install -y -qq --no-install-recommends -o Acquire::Retries=5 \
    ca-certificates curl git python3 build-essential dpkg-dev cmake ninja-build pkg-config file \
    qt6-base-dev qt6-scxml-dev qt6-websockets-dev qt6-tools-dev-tools qt6-l10n-tools \
    libqt6sql6-sqlite qt6-qpa-plugins libgl-dev \
    libnova-dev libgsl-dev wcslib-dev libcfitsio-dev libavahi-client-dev libavahi-common-dev \
    zlib1g-dev libeigen3-dev libraw-dev libsecret-1-dev libopencv-dev extra-cmake-modules \
    procps coreutils >/dev/null
dpkg-query -W -f '${Version}' libindi-dev >/dev/null 2>&1 || fail "no libindi-dev: not OST's CI image"
echo "ost-257: INDI $(dpkg-query -W -f '${Version}' libindi-dev); Qt $(dpkg-query -W -f '${Version}' qt6-base-dev);" \
    "OpenCV $(dpkg-query -W -f '${Version}' libopencv-dev)" >&2

step "OST at the head of its branch for #257, checked"
url="$(pin url)"
commit="$(pin commit)"
rm -rf "$WORK"
mkdir -p "$GIT" "$TREE"
git -C "$GIT" init -q
# Bounded, and tried three times: a fetch that stalls (run 4127 hung 12 h on a broken TLS stream)
# fails in minutes instead of holding the runner.
fetched=""
for attempt in 1 2 3; do
    if timeout 600 git -C "$GIT" -c http.lowSpeedLimit=1000 -c http.lowSpeedTime=60 \
        fetch -q --depth 1 "$url" "$commit"; then
        fetched=yes
        break
    fi
    echo "ost-257: fetch $attempt of 3 failed" >&2
    sleep 10
done
[ -n "$fetched" ] || fail "cannot fetch $commit from $url"
[ "$(git -C "$GIT" rev-parse FETCH_HEAD)" = "$commit" ] || fail "fetched another commit than $commit"
got="$(git -C "$GIT" archive --format=tar "$commit" | sha256sum | cut -d' ' -f1)"
[ "$got" = "$(pin archive_sha256)" ] || fail "the archive of $commit has SHA-256 $got, upstream.txt says $(pin archive_sha256)"
git -C "$GIT" checkout -q --detach "$commit"
branch_head="$(git ls-remote "$url" "refs/heads/$(pin branch)" | cut -f1)"
echo "ost-257: OST $commit ($(git -C "$GIT" log -1 --format='%cs, %s')); the branch's head is now ${branch_head:-unknown}" >&2
grep -q '^    ostserver$' <(awk '/^set\(OST_RUNTIME_TARGETS/,/^\)/' "$GIT/CMakeLists.txt") ||
    fail "no OST_RUNTIME_TARGETS in CMakeLists.txt"
installed="$(awk '/^set\(OST_RUNTIME_TARGETS/,/^\)/' "$GIT/CMakeLists.txt" | tr -s ' \n' '\n' |
    grep -E '^ost' | grep -vE '^(ostserver|ostbasemodule|ostindimodule)$' | sort | tr '\n' ' ')"
[ "$installed" = "$(printf '%s\n' "${MODULES[@]}" | sort | tr '\n' ' ')" ] ||
    fail "OST's packages install the modules $installed, prove.sh says ${MODULES[*]}"

step "the patches, by git am"
patches=("$HERE"/0*.patch)
git -C "$GIT" -c user.name=ost-257 -c user.email=ost-257@localhost am -q "${patches[@]}" ||
    fail "the patches do not apply on $commit by git am"
git -C "$GIT" log --format='  %h %s' "$commit..HEAD" >&2
touched="$(git -C "$GIT" diff --name-only "$commit" HEAD)"
echo "$touched" | sed 's/^/  /' >&2
if echo "$touched" | grep -qE '^(debian/|CI/|\.gitlab-ci|CHANGELOG|generate-version|src/version)'; then
    fail "the patches touch what OST's maintainer keeps (debian/, CI/, the changelog, the version)"
fi

step "OST without the patches, built"
git -C "$GIT" archive --format=tar "$commit" | tar -x -C "$TREE"
# Release, as OST's CI builds; linked as its Debian package links (debian/rules), and refusing any
# undefined symbol at link time.
export CFLAGS="-fPIC" CXXFLAGS="-fPIC" LDFLAGS="-Wl,--no-as-needed -fPIC -Wl,-z,defs"
cmake -S "$TREE" -B "$BUILD" -G Ninja -DCMAKE_BUILD_TYPE=Release -DCMAKE_EXPORT_COMPILE_COMMANDS=ON \
    >"$WORK/cmake.log" 2>&1 || { tail -n 60 "$WORK/cmake.log" >&2; fail "OST's cmake configuration failed"; }
jobs=$(($(nproc) / 2))
[ "$jobs" -ge 1 ] || jobs=1
targets=(ostserver "${MODULES[@]}" "${EXTRA[@]}")

build_and_install() { # $1: the directory of this build's binaries
    local dest="$1"
    cmake --build "$BUILD" --parallel "$jobs" --target "${targets[@]}" >"$WORK/build-$(basename "$dest").log" 2>&1 ||
        { grep -E -B2 -A8 'error|Error' "$WORK/build-$(basename "$dest").log" | tail -n 80 >&2; fail "OST's build failed"; }
    mkdir -p "$dest/probe" "$dest/extra"
    cp -a "$BUILD/ostserver" "$BUILD/libostbasemodule.so" "$BUILD/libostindimodule.so" \
        "$BUILD"/libs/stellarsolver/libstellarsolver*.so* "$dest/"
    for m in "${MODULES[@]}"; do cp -a "$BUILD/lib$m.so" "$dest/"; done
    for m in "${EXTRA[@]}"; do cp -a "$BUILD/lib$m.so" "$dest/extra/"; done
    # Nothing undefined: every binary, its libraries found in its directory.
    local f bad=0
    for f in "$dest"/ostserver "$dest"/libost*.so "$dest"/extra/*.so; do
        if LD_LIBRARY_PATH="$dest" ldd -r "$f" 2>&1 | grep -E 'undefined symbol|not found'; then
            echo "ost-257: $f has undefined symbols or missing libraries (above)" >&2
            bad=1
        fi
    done
    [ "$bad" -eq 0 ] || fail "ldd -r: undefined symbols in $(basename "$dest")"
    # The probe module (probe257.cpp), built with OST's own flags against this build.
    mapfile -t flags < <(python3 -I - "$BUILD/compile_commands.json" <<'PY'
import json, shlex, sys
entry = next(e for e in json.load(open(sys.argv[1])) if e["file"].endswith("libs/basemodule.cpp"))
args = entry.get("arguments") or shlex.split(entry["command"])
skip = keep = False
for a in args[1:]:
    if skip or keep:
        if keep:
            print(a)
        skip = keep = False
        continue
    if a in ("-o", "-c", "-MF", "-MT", "-MQ"):
        skip = True
        continue
    if a == "-isystem":
        print(a)
        keep = True
        continue
    if a.startswith(("-I", "-D", "-std", "-f")):
        print(a)
PY
    )
    c++ "${flags[@]}" -O2 -shared -fPIC -Wl,--no-as-needed -Wl,-z,defs "$HERE/probe257.cpp" \
        -o "$dest/probe/libostprobe257.so" -L"$dest" -lostbasemodule -lindiclient $(pkg-config --libs Qt6Core) ||
        fail "the probe module does not build against $(basename "$dest")"
    echo "ost-257: $(basename "$dest"): $(cd "$dest" && ls ostserver libost*.so | wc -l) binaries, $(du -sh "$dest" | cut -f1)" >&2
}
build_and_install "$WORK/upstream"

step "OST with the patches, built in the same tree"
(cd "$TREE" && git apply "${patches[@]}") || fail "the patches do not apply on the exported tree"
build_and_install "$WORK/patched"
cmp -s "$WORK/upstream/ostserver" "$WORK/patched/ostserver" && fail "the patched ostserver is the same binary"

step "the proof (prove257.py)"
python3 -I "$HERE/prove257.py" --upstream "$WORK/upstream" --patched "$WORK/patched" --work "$WORK/runs" \
    --bench "$HERE/.." ${OST257_ONLY:+--only "$OST257_ONLY"}
