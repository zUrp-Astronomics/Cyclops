#!/usr/bin/env bash
#
# Second post-build script of the OST-lite measurement image, `cyclops-ostlite`
# (BR2_ROOTFS_POST_BUILD_SCRIPT), after board/zero2w/post-build.sh (wifi, ssh, no serial console).
# Run with the target directory as $1 and the image's name as $2 (BR2_ROOTFS_POST_SCRIPT_ARGS,
# `cyclops-ostlite`: its record directory, /etc/cyclops-ostlite/).
#
# 1. INDI, down to three drivers: INDI installs every driver it ships, the image keeps indiserver,
#    the three simulators (mount, camera, focuser), indi_getprop and indi_setprop (OST calls them),
#    and nothing else: nothing here can drive a TeenAstro board. The driver lists are the overlay's
#    drivers.xml, the simulators alone.
# 2. OpenCV, down to its core and imgproc: libopencv_core and libopencv_imgproc are what the module
#    focus links; Buildroot's opencv4 also builds objdetect and what it brings
#    (BR2_PACKAGE_FREESWITCH_OPENCV4, hidden, default y whenever opencv4 is: its dnn, calib3d,
#    features2d, flann, ml, highgui, imgcodecs, videoio and protobuf), which nothing here calls.
# 3. The web front without stars.hip.json (decision 2 of the plan: the sky stays `deep`, as OST's).
# 4. One database (decision 5): test-20-24 of the cyclops-camera package goes, imx296-16mm stays.
# 5. OST's database, seeded at build time: the image's ostserver, under qemu-user in this target
#    directory, creates ost.db on its first start, with no configuration to load; then the
#    configuration `ostlite` is added: the modules Navigator (profile `default`) and Focus (`LRGB`),
#    and the INDI drivers of the three simulators. The result is /usr/share/cyclops-ostlite/ost.db.
# 6. /etc/cyclops-ostlite/build.txt, the card's record of its build.

set -euo pipefail

TARGET_DIR="${1:?usage: post-build.sh TARGET_DIR [IMAGE_NAME]}"
IMAGE_NAME="${2:-cyclops-ostlite}"
: "${BUILD_DIR:?BUILD_DIR is not set (Buildroot sets it for post-build scripts)}"
: "${BR2_CONFIG:?BR2_CONFIG is not set (Buildroot sets it for post-build scripts)}"

fail() {
    echo "post-build (cyclops-ostlite): $*" >&2
    exit 1
}

[ "$IMAGE_NAME" = cyclops-ostlite ] || fail "unknown image name '$IMAGE_NAME' (cyclops-ostlite)"
for var in CYCLOPS_COMMIT CYCLOPS_BUILDROOT CYCLOPS_RUSTC CYCLOPS_OST_COMMIT CYCLOPS_OST_HEAD CYCLOPS_OST_TREE CYCLOPS_OST_PATCHES; do
    [ -n "${!var:-}" ] || fail "$var is not set (ci/build-image.sh and ci/image-ostlite.sh export it)"
done

# 1. INDI: the simulators, indiserver, the tools OST calls; nothing else.
keep=" indiserver indi_simulator_telescope indi_simulator_ccd indi_simulator_focus indi_getprop indi_setprop "
removed=0
for bin in "$TARGET_DIR"/usr/bin/indi_*; do
    # Some drivers are links to another driver's binary: -L, so that a link left dangling goes too.
    [ -e "$bin" ] || [ -L "$bin" ] || continue
    case "$keep" in
        *" $(basename "$bin") "*) ;;
        *) rm -f "$bin" && removed=$((removed + 1)) ;;
    esac
done
for xml in "$TARGET_DIR"/usr/share/indi/*.xml; do
    [ "$(basename "$xml")" = drivers.xml ] || rm -f "$xml"
done
for bin in indiserver indi_simulator_telescope indi_simulator_ccd indi_simulator_focus indi_getprop indi_setprop; do
    [ -x "$TARGET_DIR/usr/bin/$bin" ] || fail "/usr/bin/$bin is not in the image"
done
# The library of the LX200 drivers (the family that would speak to a TeenAstro board) goes with them.
rm -f "$TARGET_DIR"/usr/lib/libindilx200.so*
echo "post-build (cyclops-ostlite): INDI down to the three simulators ($removed other driver binaries taken out)" >&2

# 2. OpenCV: core and imgproc.
removed=0
for lib in "$TARGET_DIR"/usr/lib/libopencv_*; do
    [ -e "$lib" ] || [ -L "$lib" ] || continue
    case "$(basename "$lib")" in
        libopencv_core.* | libopencv_imgproc.*) ;;
        *) rm -f "$lib" && removed=$((removed + 1)) ;;
    esac
done
rm -f "$TARGET_DIR"/usr/lib/libprotobuf*.so*
echo "post-build (cyclops-ostlite): OpenCV down to core and imgproc ($removed libraries and links out)" >&2

# 3. The sky: stars.hip.json goes; stars.6.json and stars.8.json stay (`deep`).
[ -s "$TARGET_DIR/var/www/ost/index.html" ] || fail "OST's web front is not in /var/www/ost"
rm -f "$TARGET_DIR/var/www/ost/celestial-data/stars.hip.json"

# 4. One database.
rm -f "$TARGET_DIR"/usr/share/cyclops/db/test-20-24.t3db "$TARGET_DIR"/usr/share/cyclops/db/test-20-24.record

# 5. OST's database.
command -v qemu-aarch64-static >/dev/null || fail "qemu-aarch64-static is missing (ci/build-image.sh installs qemu-user-static)"
# The build machine's python3, not Buildroot's host-python3 (first in PATH here, without sqlite3).
SYSTEM_PYTHON=/usr/bin/python3
[ -x "$SYSTEM_PYTHON" ] || fail "$SYSTEM_PYTHON is missing (ci/build-image.sh installs python3)"
seed="$(mktemp -d)"
ost_pid=""
trap 'if [ -n "$ost_pid" ]; then kill "$ost_pid" 2>/dev/null || true; fi; rm -rf "$seed"' EXIT
# QEMU_LD_PREFIX: every absolute path the program opens is looked for in the target first — its
# libraries, Qt's plugins, OST's modules. Not the paths Qt checks with statx, which qemu-user does
# not redirect, hence QT_PLUGIN_PATH (on the card, Qt finds it by itself). --configuration names
# one that does not exist: its error is the last step of the start, after the database is made.
(cd "$seed" && QEMU_LD_PREFIX="$TARGET_DIR" QT_QPA_PLATFORM=offscreen QT_PLUGIN_PATH=/usr/lib/qt6/plugins \
    exec qemu-aarch64-static "$TARGET_DIR/usr/bin/ostserver" \
    --dbpath="$seed/" --webroot="$seed/media" --configuration=ostlite-seed-none \
    --indiserver=N --lng=en --loglevel=0 --logfile="$seed/ostserver.log" \
    --systemwatchinterval=0) >"$seed/output.log" 2>&1 &
ost_pid=$!
for _ in $(seq 1 600); do
    grep -qF 'Configuration ostlite-seed-none not found' "$seed/ostserver.log" "$seed/output.log" 2>/dev/null && break
    kill -0 "$ost_pid" 2>/dev/null || break
    sleep 1
done
if ! grep -qF 'Configuration ostlite-seed-none not found' "$seed/ostserver.log" "$seed/output.log" 2>/dev/null; then
    echo "== ostserver under qemu, its output:" >&2
    tail -n 60 "$seed/output.log" >&2 || true
    tail -n 40 "$seed/ostserver.log" >&2 || true
    fail "the image's ostserver did not get through its start under qemu (database not seeded)"
fi
kill "$ost_pid" 2>/dev/null || true
wait "$ost_pid" 2>/dev/null || true
ost_pid=""
[ -s "$seed/ost.db" ] || fail "ostserver ran but wrote no ost.db"

"$SYSTEM_PYTHON" -I - "$seed/ost.db" <<'PY'
import sqlite3, sys
db = sqlite3.connect(sys.argv[1])
cur = db.cursor()
modules = [("Navigator", "Navigator", "default"), ("Focus", "Focus", "LRGB")]
drivers = ["Telescope Simulator", "CCD Simulator", "Focuser Simulator"]
for label, moduletype, profile in modules:
    row = cur.execute("SELECT COUNT(*) FROM PROFILES WHERE MODULETYPE=? AND PROFILENAME=?", (moduletype, profile)).fetchone()
    assert row[0] == 1, f"no profile {moduletype}/{profile} in the seeded database"
assert cur.execute("SELECT COUNT(*) FROM CATALOGS").fetchone()[0] > 0, "no catalogue in the seeded database"
for table in ("CONFIGURATIONS", "INDICONFIGURATIONS"):
    cur.execute(f"DELETE FROM {table} WHERE CONFIGNAME='ostlite'")
for label, moduletype, profile in modules:
    cur.execute("INSERT INTO CONFIGURATIONS VALUES ('ostlite', ?, ?, ?)", (label, moduletype, profile))
for driver in drivers:
    cur.execute("INSERT INTO INDICONFIGURATIONS VALUES ('ostlite', ?)", (driver,))
db.commit()
print("post-build (cyclops-ostlite): ost.db seeded: configuration ostlite:", modules, drivers, file=sys.stderr)
db.close()
PY
install -D -m 0644 "$seed/ost.db" "$TARGET_DIR/usr/share/cyclops-ostlite/ost.db"

# 6. The record.
hostname="$(cat "$TARGET_DIR/etc/hostname")"
config="$BINARIES_DIR/rpi-firmware/config.txt"
[ -s "$config" ] || fail "no config.txt in $BINARIES_DIR/rpi-firmware"
camera="$(grep -E '^(camera_auto_detect|dtoverlay=imx)' "$config" | paste -sd ' ')"
record="$TARGET_DIR/etc/$IMAGE_NAME"
{
    echo "image: Cyclops OST-lite measurement image for the Raspberry Pi Zero 2 W, 64-bit (Buildroot $CYCLOPS_BUILDROOT)"
    echo "commit: $CYCLOPS_COMMIT"
    echo "rustc: $CYCLOPS_RUSTC"
    echo "OST: $CYCLOPS_OST_COMMIT, the series of 5_App/ost/upstream-patches applied on it ($CYCLOPS_OST_PATCHES patches), head $CYCLOPS_OST_HEAD, tree $CYCLOPS_OST_TREE"
    echo "OST modules: navigator, focus (ostserver, ost-worker, ostsolverhost; zeroconf off); the sky: deep (stars.hip.json out)"
    echo "INDI simulators: Telescope, CCD, Focuser Simulator; no other driver"
    echo "camera: $camera (the HQ camera: dtoverlay=imx477 instead)"
    echo "the mount: nothing in this image touches the UART of GPIO 14/15 (no liaison, no hand controller, no collector)"
    echo "hostname: $hostname (http://$hostname.local/, the front on port 8080, WebSocket on port 9624)"
    cat "$record/ssh.txt"
} >"$record/build.txt"
echo "post-build (cyclops-ostlite): /etc/$IMAGE_NAME/build.txt written" >&2
