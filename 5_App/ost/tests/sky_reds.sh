#!/usr/bin/env bash
# Each patch of L14's server side proved red by the bench's part `position`: the patch and what depends on it
# reversed on the built series (only ostserver is rebuilt), the part played, and the expectation that must fail on
# it. A trial plays it after `bench.sh build`, in OST's CI image; it never builds the patch out from scratch, the
# reversed tree being the series without it (5_App/ost/README.md, "Proving a patch red").
#   bash 5_App/ost/tests/sky_reds.sh
set -euo pipefail

TESTS="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
BENCH_DIR="$(dirname "$TESTS")"
SERIES="$BENCH_DIR/upstream-patches"
WORK="${OST_BENCH_WORK:-/tmp/ost-bench}"
SRC="$WORK/ostserver"
BUILD="$WORK/build"
LOT=14-sky-without-navigator

# What these reds are played on: the same SHA-256 of each patch's diff as proof-patches.sha256.
echo "== the patches' diffs" >&2
for patch in "$SERIES/$LOT"/*.patch; do
    echo "$(sed -n '/^diff --git/,$p' "$patch" | sha256sum | cut -d' ' -f1)  $(basename "$patch")" >&2
done

case_red() { # patches, reversed in that order, then the words the bench's failure has to contain
    local reversed=$1 words=$2 out
    echo "== red: without $reversed" >&2
    for patch in $reversed; do git -C "$SRC" apply -R "$SERIES/$LOT/$patch.patch"; done
    cmake --build "$BUILD" --parallel "$(($(nproc) / 2))" --target ostserver >"$WORK/red-build.log" 2>&1 ||
        { tail -n 30 "$WORK/red-build.log" >&2; echo "RED NOT PROVED: the build without $reversed failed" >&2; exit 1; }
    out="$WORK/red-$(echo "$reversed" | tr ' ' '_').out"
    set +e
    python3 -I "$BENCH_DIR/ost_bench.py" --build "$BUILD" --work "$WORK/runs-red" --bench "$BENCH_DIR" --only position >"$out" 2>&1
    status=$?
    set -e
    if [ "$status" -eq 0 ]; then
        echo "RED NOT PROVED: the part \`position\` passes without $reversed" >&2
        exit 1
    fi
    if ! grep -- "$words" "$out" >&2; then
        echo "RED NOT PROVED: the failure without $reversed does not name '$words':" >&2
        tail -n 30 "$out" >&2
        exit 1
    fi
    for patch in $(echo "$reversed" | tac -s ' '); do git -C "$SRC" apply "$SERIES/$LOT/$patch.patch"; done
    echo "RED SEEN: without $reversed: $words" >&2
}

# The crash takes ostserver down at the reading: what the client sees is the connection going.
case_red "01-gps-reading-guarded" "the server closed the connection\|ostserver fell on a GPS location"
case_red "06-sky-screen 05-gps-time 04-choices-kept 02-mount-position" "no mountposition after the mount was chosen"
# L14.5 goes with L14.3 and L14.4: its SV handling takes L14.4's line, which it has around it.
case_red "06-sky-screen 05-gps-time 04-choices-kept 03-location-chosen" "location_published"
case_red "06-sky-screen 05-gps-time 04-choices-kept" "position_after_restart\|location_after_restart"
case_red "06-sky-screen 05-gps-time" "gps_time_published"
# The return of the mount after its driver's fall has no patch of its own: in this mutant nothing connects it again as
# its driver reappears (IndiModule::newProperty()'s connection of a device whose CONNECTION is defined disconnected, OST's
# 2e1736d0, which L2.6 did before the move to 2579a243, and onNewProperty()'s connectChosen(), the choice's own stays),
# and the wait has to turn red. The GPS, connected only that way here, loses its time with it: expected, not the matter.
echo "== red: the mount not connected again after its driver's fall" >&2
python3 -I - "$SRC" <<'PY'
import sys
src = sys.argv[1]
for path, old, new in (("libs/indimodule.cpp", "connectDevice(QString(pProperty.getDeviceName()));", ";"),
                       ("src/globaldatastore.cpp", "connectChosen(property.getDeviceName());", ";")):
    with open(f"{src}/{path}") as f:
        text = f.read()
    assert text.count(old) == 1, path
    with open(f"{src}/{path}", "w") as f:
        f.write(text.replace(old, new))
PY
cmake --build "$BUILD" --parallel "$(($(nproc) / 2))" --target ostserver >"$WORK/red-build.log" 2>&1 ||
    { tail -n 30 "$WORK/red-build.log" >&2; echo "RED NOT PROVED: the mutant's build failed" >&2; exit 1; }
out="$WORK/red-driver-return.out"
set +e
python3 -I "$BENCH_DIR/ost_bench.py" --build "$BUILD" --work "$WORK/runs-red" --bench "$BENCH_DIR" --only position >"$out" 2>&1
status=$?
set -e
words="position.driver_reconnected_without_gesture"
if [ "$status" -eq 0 ] || ! grep -- "$words" "$out" >&2; then
    echo "RED NOT PROVED: no failure naming $words" >&2
    tail -n 30 "$out" >&2
    exit 1
fi
git -C "$SRC" checkout -- libs/indimodule.cpp src/globaldatastore.cpp
echo "RED SEEN: the mount not connected again after its driver's fall: $words" >&2
echo "== every server patch of L14 proved red" >&2
