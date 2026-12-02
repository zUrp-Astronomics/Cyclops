#!/usr/bin/env bash
# Plays a newcomer's module as new-module.en.md says: OST taken at upstream.txt's commit, the two
# patches applied by git am, the module of TOURDIR put in the tree, then the shell blocks of that
# page, read from the page and run as written (only the placeholder target name replaced, the
# server sent to the background), and the module driven through OST's protocol. In OST's own CI
# image (the `container:` of job `ost-bench` in .gitea/workflows/ci.yml; it installs system
# packages), from the repository's root:
#   bash 5_App/ost/issue-264/newcomer/play.sh 5_App/ost/issue-264/newcomer/tour-N
# Prints everything; exit 0 when every check passed.

set -euo pipefail
ROOT="$(pwd)"
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
BASE="$HERE/.."
TOUR="$(cd "$1" && pwd)"
WORK="${OST264_PLAY_WORK:-/tmp/ost-264-play}"
export DEBIAN_FRONTEND=noninteractive

driver() { python3 -I -c 'import json,sys; print(json.load(open(sys.argv[1]))[sys.argv[2]])' "$TOUR/driver.json" "$1"; }

apt-get update -qq
apt-get install -y -qq --no-install-recommends -o Acquire::Retries=5 \
    ca-certificates curl git python3 build-essential dpkg-dev cmake ninja-build pkg-config file \
    qt6-base-dev qt6-scxml-dev qt6-websockets-dev qt6-tools-dev-tools qt6-l10n-tools \
    libqt6sql6-sqlite qt6-qpa-plugins libgl-dev \
    libnova-dev libgsl-dev wcslib-dev libcfitsio-dev libavahi-client-dev libavahi-common-dev \
    zlib1g-dev libeigen3-dev libraw-dev libsecret-1-dev libopencv-dev extra-cmake-modules \
    procps coreutils >/dev/null

rm -rf "$WORK"; mkdir -p "$WORK"
GIT="$WORK/git"
OST_UPSTREAM="$BASE/upstream.txt" bash "$BASE/../source.sh" "$GIT" "$WORK"
git -C "$GIT" -c user.name=ost-264 -c user.email=ost-264@localhost am -q "$BASE"/0001-*.patch "$BASE"/0002-*.patch

echo "[play] run: ${GITHUB_RUN_ID:-local}"
echo "[play] OST: $(git -C "$GIT" rev-parse HEAD~2)"
for p in "$BASE"/0001-*.patch "$BASE"/0002-*.patch; do
    echo "[play] patch $(basename "$p"): sha256=$(sha256sum "$p" | cut -d' ' -f1)"
done
echo "[play] tour: $(basename "$TOUR")"

cd "$GIT"
if [ -f "$TOUR/CMakeLists.diff" ]; then
    git apply "$TOUR/CMakeLists.diff" || { echo "[play] FAILED: the module's CMakeLists.diff does not apply" ; exit 1; }
fi
cp -a "$TOUR/module/." .
TARGET="$(driver cmake_target)"

# The shell blocks of the page, as written: 0, the build; 1, the run; 2, the simulators (not played:
# this module drives no device).
python3 -I - "$GIT/documentation/content/dev/dev-module/new-module.en.md" "$WORK" <<'PY'
import re, sys
text = open(sys.argv[1], encoding="utf-8").read()
blocks = re.findall(r"```shell\n(.*?)```", text, re.S)
assert len(blocks) >= 3, f"expected three shell blocks, found {len(blocks)}"
for i, b in enumerate(blocks):
    open(f"{sys.argv[2]}/block{i}.sh", "w", encoding="utf-8").write(b)
PY
sed -i "s/ostmymodule/$TARGET/g" "$WORK/block0.sh"
echo "[play] build block, as written (target ${TARGET}):"
cat "$WORK/block0.sh"
export CMAKE_BUILD_PARALLEL_LEVEL="$(( $(nproc) / 2 > 0 ? $(nproc) / 2 : 1 ))"
echo "[play] CMAKE_BUILD_PARALLEL_LEVEL=$CMAKE_BUILD_PARALLEL_LEVEL (the commands are not changed)"
if ! bash -e "$WORK/block0.sh" >"$WORK/build.log" 2>&1; then
    echo "[play] FAILED: the build block failed; end of its output:"
    grep -nE 'error|Error|undefined|\*\*\*' "$WORK/build.log" | tail -n 80
    tail -n 60 "$WORK/build.log"
    exit 1
fi
tail -n 3 "$WORK/build.log"
echo "[play] build ok: $(ls -la "$GIT/build/lib${TARGET}.so")"

cd "$GIT/build"
echo "[play] run block, as written (sent to the background):"
cat "$WORK/block1.sh"
{ sed -e '$ s/$/ >server.log 2>\&1 \&/' "$WORK/block1.sh"; echo 'echo $! >server.pid'; } >"$WORK/run.sh"
bash "$WORK/run.sh"
echo "[play] server pid $(cat server.pid)"
trap 'kill "$(cat "$GIT/build/server.pid")" 2>/dev/null || true' EXIT
set +e
python3 -I "$HERE/play.py" --bench "$BASE/.." --driver "$TOUR/driver.json"
status=$?
set -e
if [ "$status" -ne 0 ]; then echo "[play] end of the server's log:"; tail -n 40 server.log; fi
exit "$status"
