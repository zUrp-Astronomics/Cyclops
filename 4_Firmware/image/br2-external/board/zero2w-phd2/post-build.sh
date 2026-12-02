#!/usr/bin/env bash
# SOURCE: cyclops — 4_Firmware/image/br2-external/board/zero2w-phd2/post-build.sh
# AUTHOR: engineer
# DATE: 2026-10-18 (#195)
# STATUS: active
#
# Second post-build script of the PHD2 measurement image, `cyclops-phd2`
# (BR2_ROOTFS_POST_BUILD_SCRIPT), after board/zero2w/post-build.sh (wifi, ssh, no serial console).
# Run with the target directory as $1 and the image's name as $2 (BR2_ROOTFS_POST_SCRIPT_ARGS,
# `cyclops-phd2`: its record directory, /etc/cyclops-phd2/).
#
# 1. PHD2's profile (board/zero2w-phd2/PHDGuidingV2, its header says what it holds and why), written
#    where PHD2 reads it: /root/.PHDGuidingV2, and /etc/cyclops-phd2/PHDGuidingV2, the copy
#    cyclops-phd2-bench puts in each scenario's HOME.
# 2. No X server at boot: the X.org package installs /etc/init.d/S40xorg, which starts Xorg on the
#    console; it is taken out — the only X server of this image is the Xvfb each scenario starts.
# 3. /etc/cyclops-phd2/build.txt, the card's record of its build, at the head of every run: the
#    commit, Buildroot, rustc, PHD2 and its tag's commit, wxWidgets, the X server, the profile's
#    equipment, where the frames are, ssh (from board/zero2w/post-build.sh).

set -euo pipefail

TARGET_DIR="${1:?usage: post-build.sh TARGET_DIR [IMAGE_NAME]}"
IMAGE_NAME="${2:-cyclops-phd2}"
BOARD_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

fail() {
    echo "post-build (cyclops-phd2): $*" >&2
    exit 1
}

[ "$IMAGE_NAME" = cyclops-phd2 ] || fail "unknown image name '$IMAGE_NAME' (cyclops-phd2)"
for var in CYCLOPS_COMMIT CYCLOPS_BUILDROOT CYCLOPS_RUSTC CYCLOPS_PHD2_VERSION CYCLOPS_PHD2_COMMIT CYCLOPS_WX_VERSION; do
    [ -n "${!var:-}" ] || fail "$var is not set (ci/build-image.sh and ci/image-phd2.sh export it)"
done
[ -x "$TARGET_DIR/usr/bin/phd2.bin" ] || fail "/usr/bin/phd2.bin is not in the image (package phd2)"
[ -x "$TARGET_DIR/usr/bin/Xvfb" ] || fail "/usr/bin/Xvfb is not in the image"

# 1. The profile.
install -D -m 0644 "$BOARD_DIR/PHDGuidingV2" "$TARGET_DIR/etc/$IMAGE_NAME/PHDGuidingV2"
install -D -m 0644 "$BOARD_DIR/PHDGuidingV2" "$TARGET_DIR/root/.PHDGuidingV2"

# 2. No Xorg at boot.
rm -f "$TARGET_DIR/etc/init.d/S40xorg"

# 3. The record.
hostname="$(cat "$TARGET_DIR/etc/hostname")"
{
    echo "image: Cyclops PHD2 measurement image for the Raspberry Pi Zero 2 W, 64-bit (Buildroot $CYCLOPS_BUILDROOT)"
    echo "commit: $CYCLOPS_COMMIT"
    echo "rustc: $CYCLOPS_RUSTC"
    echo "phd2: $CYCLOPS_PHD2_VERSION (tag v$CYCLOPS_PHD2_VERSION, commit $CYCLOPS_PHD2_COMMIT), /usr/bin/phd2, OPENSOURCE_ONLY (no camera vendor SDK)"
    echo "wxwidgets: $CYCLOPS_WX_VERSION, GTK 3"
    echo "display: Xvfb (/usr/bin/Xvfb), started by cyclops-phd2-bench for each scenario; no screen, no VNC"
    echo "profile: /etc/$IMAGE_NAME/PHDGuidingV2 (and /root/.PHDGuidingV2): camera Simulator, mount On-camera; the simulator's frame is 752x580, fixed by PHD2"
    echo "solver: /usr/bin/cyclops-solve; frames and database: /usr/share/cyclops-phd2/frames.txt (imx296-16mm)"
    echo "hostname: $hostname (http://$hostname.local/)"
    cat "$TARGET_DIR/etc/$IMAGE_NAME/ssh.txt"
} >"$TARGET_DIR/etc/$IMAGE_NAME/build.txt"
echo "post-build (cyclops-phd2): the profile and /etc/$IMAGE_NAME/build.txt written" >&2
