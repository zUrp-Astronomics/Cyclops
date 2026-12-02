#!/usr/bin/env bash
# Second post-build script of the product image, `cyclops` (BR2_ROOTFS_POST_BUILD_SCRIPT), after
# board/zero2w/post-build.sh (wifi, ssh, no serial console). Run with the target directory as $1
# and the image's name as $2 (BR2_ROOTFS_POST_SCRIPT_ARGS, `cyclops`: its record directory,
# /etc/cyclops/).
#
# 1. The ISP loaded at boot: /etc/init.d/S20isp, the hand controller's image's own
#    (board/zero2w-shc/overlay/etc/init.d/S20isp, #145), copied unchanged — one file for both
#    images: libcamera's rpi/vc4 sees no camera without bcm2835-isp, which nothing else loads.
# 2. No http announcement: the measurement image's /etc/avahi/services/http.service (board/zero2w/,
#    port 80) is taken out — nothing serves http in this image; avahi still publishes cyclops.local.
# 3. Writes /etc/cyclops/build.txt, the card's record of its build: the commit and Buildroot version
#    ci/build-image.sh exports, the rustc ci/image-camera.sh exports, the processes and where they
#    start, the collector's directory and free-space floor (its --floor-bytes in the supervisor's
#    configuration), the hand controller's delays and devices as the installed program prints
#    them (its --print-config, run under qemu-user from the target directory), the fallback and
#    the delays of its hand controller (the same, from the board's port's build), the users (from
#    board/zero2w-ost/users.txt: Buildroot makes them in the root filesystem's image, after this
#    script, as it applies board/zero2w-ost/permissions.txt to their homes), the journal, the
#    UART and SPI lines of config.txt, the camera's lines (board/zero2w-camera/camera-record.sh, as
#    the hand controller's image), NTP, ssh (from board/zero2w/post-build.sh). A description: no
#    file of the image reads it.

set -euo pipefail

TARGET_DIR="${1:?usage: post-build.sh TARGET_DIR [IMAGE_NAME]}"
IMAGE_NAME="${2:-cyclops}"
: "${BUILD_DIR:?BUILD_DIR is not set (Buildroot sets it for post-build scripts)}"
: "${BINARIES_DIR:?BINARIES_DIR is not set (Buildroot sets it for post-build scripts)}"

fail() {
    echo "post-build (cyclops): $*" >&2
    exit 1
}

[ "$IMAGE_NAME" = cyclops ] || fail "unknown image name '$IMAGE_NAME' (cyclops)"
for var in CYCLOPS_COMMIT CYCLOPS_BUILDROOT CYCLOPS_RUSTC; do
    [ -n "${!var:-}" ] || fail "$var is not set (ci/build-image.sh and ci/image-camera.sh export it)"
done
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

# 1. The ISP.
install -D -m 0755 "$here/../zero2w-shc/overlay/etc/init.d/S20isp" "$TARGET_DIR/etc/init.d/S20isp"

# 2. No http.
rm -f "$TARGET_DIR/etc/avahi/services/http.service"

# 3. The record.
for program in cyclops-supervisor cyclops-liaison cyclops-collector shc_cyclops_teenastro shc_cyclops_teenastro-serial; do
    [ -x "$TARGET_DIR/usr/bin/$program" ] || fail "/usr/bin/$program is not in the image"
done
command -v qemu-aarch64-static >/dev/null || fail "qemu-aarch64-static is missing (ci/build-image.sh installs qemu-user-static)"
printed="$(qemu-aarch64-static -L "$TARGET_DIR" "$TARGET_DIR/usr/bin/shc_cyclops_teenastro" --print-config)" ||
    fail "the image's hand controller does not run under qemu (--print-config)"
value() { sed -n "s/^$1 //p" <<<"$printed"; }
printed_serial="$(qemu-aarch64-static -L "$TARGET_DIR" "$TARGET_DIR/usr/bin/shc_cyclops_teenastro-serial" --print-config)" ||
    fail "the image's hand controller of the fallback does not run under qemu (--print-config)"
serial_value() { sed -n "s/^$1 //p" <<<"$printed_serial"; }
config="$BINARIES_DIR/rpi-firmware/config.txt"
[ -s "$config" ] || fail "no config.txt in $BINARIES_DIR/rpi-firmware"
uart="$(grep -E '^dtoverlay=disable-bt' "$config" | paste -sd ' ')"
spi="$(grep -E '^dtparam=spi=' "$config" | paste -sd ' ')"
# shellcheck source=/dev/null
source "$here/../zero2w-camera/camera-record.sh"
camera_lines="$(camera_record "$BUILD_DIR" "$config")" || fail "cannot write the camera's lines of the record"
users="$(sed -e 's/#.*//' "$here/users.txt" | awk '$1 ~ /^cyclops-/ { printf "%s%s (%s)", sep, $1, $2; sep = ", " }')"
[ -n "$users" ] || fail "no user in $here/users.txt"
watchdog="$(grep -oE '"watchdog": \{[^}]*\}' "$TARGET_DIR/etc/cyclops/supervisor.json")" ||
    fail "/etc/cyclops/supervisor.json names no watchdog"
floor="$(grep -oE '"--floor-bytes", "[0-9]+"' "$TARGET_DIR/etc/cyclops/supervisor.json" | grep -oE '[0-9]+')" ||
    fail "/etc/cyclops/supervisor.json gives the collector no --floor-bytes"
hostname="$(cat "$TARGET_DIR/etc/hostname")"
record="$TARGET_DIR/etc/$IMAGE_NAME"
{
    echo "image: Cyclops, the product image (#334: the supervisor, the liaison, the hand controller on its relay, the camera's stack; #375: the collector; #376: the fallback), for the Raspberry Pi Zero 2 W, 64-bit (Buildroot $CYCLOPS_BUILDROOT) — the transport of Cyclops on the bench's Pi"
    echo "commit: $CYCLOPS_COMMIT"
    echo "rustc: $CYCLOPS_RUSTC"
    echo "start: /etc/init.d/S41cyclops starts /usr/bin/cyclops-supervisor (its configuration /etc/cyclops/supervisor.json), which starts each process through /usr/lib/cyclops/run"
    echo "liaison: /usr/bin/cyclops-liaison on /dev/ttyAMA0 (config.txt: ${uart:-no disable-bt}), its socket /run/cyclops/liaison.sock, its relay 127.0.0.1:4031, its marks in /run/cyclops-liaison"
    echo "collector: /usr/bin/cyclops-collector on /run/cyclops/liaison.sock, its records in /var/lib/cyclops-collector (durable: the root filesystem), each file with the boot's identity, never below its free-space floor ($floor bytes)"
    echo "hand controller: /usr/bin/shc_cyclops_teenastro, TeenAstro SHC $(value version) (TeenAstro $(value upstream)), delays $(value timeout_ms) ms and $(value gxas_timeout_ms) ms for :GXAS#, on the liaison's relay 127.0.0.1:4031; EEPROM /var/lib/cyclops-shc/eeprom.bin"
    echo "fallback: the liaison not holding, it and the hand controller of the relay stopped for good, then /usr/bin/shc_cyclops_teenastro-serial (delays $(serial_value timeout_ms) ms and $(serial_value gxas_timeout_ms) ms for :GXAS#) alone on /dev/ttyAMA0, --serial, until the next boot (/etc/cyclops/supervisor.json, the liaison's \"fallback\")"
    echo "HAT: screen $(value spi) (config.txt: ${spi:-no dtparam=spi}; spidev loaded by S41cyclops), lines $(value gpiochip)"
    echo "users: $users; the devices' owners in /etc/mdev.conf"
    echo "watchdog: the SoC's (bcm2835_wdt), fed by the supervisor's loop, disarmed by its clean stop; /etc/cyclops/supervisor.json: $watchdog"
    echo "$camera_lines"
    echo "ISP: bcm2835-isp, loaded at boot by /etc/init.d/S20isp (libcamera's rpi/vc4 sees no camera without it; journal tag isp)"
    echo "journal: /var/log/messages (tags cyclops-supervisor, liaison, collector, shc, S41cyclops, isp), in RAM, $(sed -n 's/^SYSLOGD_ARGS=//p' "$TARGET_DIR/etc/default/syslogd")"
    echo "clock: BusyBox's ntpd, pool.ntp.org, started by /etc/init.d/S49ntp (no RTC)"
    echo "hostname: $hostname ($hostname.local)"
    cat "$record/ssh.txt"
} >"$record/build.txt"
echo "post-build (cyclops): /etc/$IMAGE_NAME/build.txt written" >&2
