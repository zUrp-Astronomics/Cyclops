#!/usr/bin/env bash
# The proof of the rewrite of OST's dummy module (5_App/ost/issue-264/README.md): OST taken at the
# commit of upstream.txt from a git copy, never from its forge; the patches applied there by
# `git am`; OST built twice in one tree, without the patches then with them, Release and linked as
# its Debian package links (debian/rules: `-Wl,--no-as-needed -fPIC`), with `-Wl,-z,defs`, every
# binary then checked by `ldd -r`; then prove264.py plays the checks on both builds. In OST's own
# CI image, as the job `ost-bench` uses it (it installs system packages: never on a workstation),
# from the repository's root:
#   docker run --rm -v "$PWD":/cyclops -w /cyclops "$OST_BENCH_IMAGE" bash 5_App/ost/issue-264/prove.sh
# with OST_BENCH_IMAGE the `container:` of the job `ost-bench` in .gitea/workflows/ci.yml. Not a job
# of the CI: played by hand, or by a trial. The output goes to stdout and to proof-output.txt under
# OST264_OUTPUT (default: the work directory).

set -euo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
export DEBIAN_FRONTEND=noninteractive

WORK="${OST264_WORK:-/tmp/ost-264}"
GIT="$WORK/git"      # the clone: the base, and the patches applied by git am
TREE="$WORK/tree"    # the tree built: the base exported, then the same patches applied
BUILD="$WORK/build"
OUTPUT="${OST264_OUTPUT:-$WORK/proof-output.txt}"

# Every module OST ships, dummy included.
MODULES=(ostallsky ostblindpec ostfocus ostguider ostindipanel ostinspector ostmeteo ostmonitor
    ostnavigator ostparkmanager ostplanner ostpolar ostsequencer oststacker ostdummy)

fail() {
    echo "ost-264: $*" >&2
    exit 1
}

apt-get update -qq
apt-get install -y -qq --no-install-recommends -o Acquire::Retries=5 \
    ca-certificates curl git python3 build-essential dpkg-dev cmake ninja-build pkg-config file \
    qt6-base-dev qt6-scxml-dev qt6-websockets-dev qt6-tools-dev-tools qt6-l10n-tools \
    libqt6sql6-sqlite qt6-qpa-plugins libgl-dev \
    libnova-dev libgsl-dev wcslib-dev libcfitsio-dev libavahi-client-dev libavahi-common-dev \
    zlib1g-dev libeigen3-dev libraw-dev libsecret-1-dev libopencv-dev extra-cmake-modules \
    procps coreutils >/dev/null
dpkg-query -W -f '${Version}' libindi-dev >/dev/null 2>&1 || fail "no libindi-dev: not OST's CI image"
command -v indiserver >/dev/null || fail "no indiserver: not OST's CI image"
for sim in indi_simulator_ccd indi_simulator_telescope; do
    command -v "$sim" >/dev/null || fail "no $sim: the simulators are not in this image"
done
echo "ost-264: INDI $(dpkg-query -W -f '${Version}' libindi-dev); Qt $(dpkg-query -W -f '${Version}' qt6-base-dev);" \
    "OpenCV $(dpkg-query -W -f '${Version}' libopencv-dev)" >&2

rm -rf "$WORK"
mkdir -p "$WORK" "$TREE"
OST_UPSTREAM="$HERE/upstream.txt" bash "$HERE/../source.sh" "$GIT" "$WORK"
commit="$(git -C "$GIT" rev-parse HEAD)"
[ "$commit" = "$(awk '$1 == "commit" { print $2 }' "$HERE/upstream.txt")" ] || fail "OST is not at upstream.txt's commit"

patches=("$HERE"/0001-*.patch)   # the module only: the 0002 (documentation) has its own check, check264doc.py
[ -e "${patches[0]}" ] || fail "no patch in $HERE"
git -C "$GIT" -c user.name=ost-264 -c user.email=ost-264@localhost am -q "${patches[@]}" ||
    fail "the patches do not apply on $commit by git am"

git -C "$GIT" archive --format=tar "$commit" | tar -x -C "$TREE"
export CFLAGS="-fPIC" CXXFLAGS="-fPIC" LDFLAGS="-Wl,--no-as-needed -fPIC -Wl,-z,defs"
cmake -S "$TREE" -B "$BUILD" -G Ninja -DCMAKE_BUILD_TYPE=Release -DCMAKE_EXPORT_COMPILE_COMMANDS=ON \
    >"$WORK/cmake.log" 2>&1 || { tail -n 60 "$WORK/cmake.log" >&2; fail "OST's cmake configuration failed"; }
jobs=$(($(nproc) / 2))
[ "$jobs" -ge 1 ] || jobs=1
targets=(ostserver "${MODULES[@]}")

build_and_install() { # $1: the directory of this build's binaries
    local dest="$1"
    cmake --build "$BUILD" --parallel "$jobs" --target "${targets[@]}" >"$WORK/build-$(basename "$dest").log" 2>&1 ||
        { grep -E -B2 -A8 'error|Error' "$WORK/build-$(basename "$dest").log" | tail -n 80 >&2; fail "OST's build failed"; }
    mkdir -p "$dest/probe"
    cp -a "$BUILD/ostserver" "$BUILD/libostbasemodule.so" "$BUILD/libostindimodule.so" \
        "$BUILD"/libs/stellarsolver/libstellarsolver*.so* "$dest/"
    for m in "${MODULES[@]}"; do cp -a "$BUILD/lib$m.so" "$dest/"; done
    local f bad=0
    for f in "$dest"/ostserver "$dest"/libost*.so; do
        if LD_LIBRARY_PATH="$dest" ldd -r "$f" 2>&1 | grep -E 'undefined symbol|not found'; then
            echo "ost-264: $f has undefined symbols or missing libraries (above)" >&2
            bad=1
        fi
    done
    [ "$bad" -eq 0 ] || fail "ldd -r: undefined symbols in $(basename "$dest")"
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
    c++ "${flags[@]}" -O2 -shared -fPIC -Wl,--no-as-needed -Wl,-z,defs "$HERE/probe264.cpp" \
        -o "$dest/libostprobe264.so" -L"$dest" -lostbasemodule -lindiclient $(pkg-config --libs Qt6Core) ||
        fail "the Basemodule probe does not build against $(basename "$dest")"
    c++ "${flags[@]}" -DPROBE_INDI -O2 -shared -fPIC -Wl,--no-as-needed -Wl,-z,defs "$HERE/probe264.cpp" \
        -o "$dest/libostprobe264indi.so" -L"$dest" -lostindimodule -lostbasemodule -lindiclient $(pkg-config --libs Qt6Core) ||
        fail "the IndiModule probe does not build against $(basename "$dest")"
    echo "ost-264: $(basename "$dest") built" >&2
}

build_and_install "$WORK/original"
(cd "$TREE" && git apply "${patches[@]}") || fail "the patches do not apply on the exported tree"
build_and_install "$WORK/rewritten"
cmp -s "$WORK/original/libostdummy.so" "$WORK/rewritten/libostdummy.so" && fail "the patched libostdummy is the same binary"

patched=""
for p in "${patches[@]}"; do
    patched+="$(sha256sum "$p" | cut -d' ' -f1):$(basename "$p"),"
done
python3 -I "$HERE/check264.py" --bundle "$WORK/ost-copy/ostserver-05aa1ef0.bundle" --output "$WORK/static.txt" --no-proof-output
run="${GITHUB_RUN_ID:-local}"
python3 -I "$HERE/prove264.py" --original "$WORK/original" --rewritten "$WORK/rewritten" \
    --work "$WORK/runs" --bench "$HERE/.." --probe-json "$HERE/probe264.json" \
    --output "$OUTPUT.tmp" --run "$run" --patches "$patched" && status=0 || status=$?
cat "$WORK/static.txt" "$OUTPUT.tmp" >"$OUTPUT" 2>/dev/null || cp "$OUTPUT.tmp" "$OUTPUT"
exit "$status"
