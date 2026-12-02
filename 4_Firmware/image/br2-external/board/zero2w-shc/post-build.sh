#!/usr/bin/env bash
# SOURCE: cyclops — 4_Firmware/image/br2-external/board/zero2w-shc/post-build.sh
# AUTHOR: engineer
# DATE: 2026-10-16 (#109; the record and the UART check: 2026-10-16, #112; the camera's lines, rustc:
# 2026-10-17, #124; the LX200 server, the spy and NTP: 2026-10-17, #131; the ISP: 2026-10-17, #145)
# STATUS: active
#
# Second post-build script of the hand controller's image, `cyclops-shc` (BR2_ROOTFS_POST_BUILD_SCRIPT),
# after board/zero2w/post-build.sh (wifi, ssh, no serial console). Run with the target directory as
# $1 and the image's name as $2 (BR2_ROOTFS_POST_SCRIPT_ARGS, `cyclops-shc`: its record directory,
# /etc/cyclops-shc/).
#
# Writes /etc/cyclops-shc/build.txt, the card's record of its build: the commit and Buildroot
# version ci/build-image.sh exports, the rustc ci/image-camera.sh exports, the hand controller's
# delays and devices as the installed program prints them (its --print-config, run under qemu-user
# from the target directory), the UART and SPI lines of config.txt, the camera's stack (#124: the
# libcamera built, the camera lines of config.txt, where the programs and databases are — the
# product image's lines, by board/zero2w-camera/camera-record.sh; the procedures on the card read
# them), the LX200 server of the trial E-3 and the spy (#131: the server's version under qemu, its
# ports, its start, its arguments' file), NTP, where the journal is, ssh (from
# board/zero2w/post-build.sh).
#
# The wifi and the data (#404): the image is its own access point — /etc/hostapd.conf (the overlay's,
# its country set here to WIFI_COUNTRY, FR by default), /etc/default/wifi, /etc/init.d/S41wifi —
# and joins no network as it is: no /etc/wpa_supplicant.conf is left in it (wpa_supplicant's
# package installs a sample; an output directory built before #404 may hold the house's
# credentials). The other images' S41wifi, the client, is copied unchanged to
# /usr/lib/cyclops-shc/wifi-client, which S41wifi runs when /etc/default/wifi says
# WIFI_MODE=client. /data, the mount point of the data partition (/etc/init.d/S03data), is made
# here: where the data stay on the system's filesystem when the card has no room for the partition.
#
# The record names the mount's port on purpose: the human reads it on the card to know where the
# hand controller speaks. It is the one file besides shc-run that may: a description, which the
# UART check of the build (ci/shc-uart-check.sh, #112) holds to a plain file, not executable, that
# nothing in the image reads. Keep it so: a record that is sourced or run fails the build.

set -euo pipefail

TARGET_DIR="${1:?usage: post-build.sh TARGET_DIR [IMAGE_NAME]}"
IMAGE_NAME="${2:-cyclops-shc}"
: "${BINARIES_DIR:?BINARIES_DIR is not set (Buildroot sets it for post-build scripts)}"
: "${BUILD_DIR:?BUILD_DIR is not set (Buildroot sets it for post-build scripts)}"

fail() {
    echo "post-build (cyclops-shc): $*" >&2
    exit 1
}

[ "$IMAGE_NAME" = cyclops-shc ] || fail "unknown image name '$IMAGE_NAME' (cyclops-shc)"
[ "${CYCLOPS_WIFI:-}" = ap ] || fail "CYCLOPS_WIFI is '${CYCLOPS_WIFI:-}', not ap (ci/build-image.sh exports it from ci/image-shc.sh's IMAGE_WIFI)"
WIFI_COUNTRY="${WIFI_COUNTRY:-FR}"
[[ "$WIFI_COUNTRY" =~ ^[A-Z]{2}$ ]] || fail "WIFI_COUNTRY '$WIFI_COUNTRY' is not a country code of two capital letters (hostapd's country_code)"
for var in CYCLOPS_COMMIT CYCLOPS_BUILDROOT CYCLOPS_RUSTC; do
    [ -n "${!var:-}" ] || fail "$var is not set (ci/build-image.sh and ci/image-camera.sh export it)"
done

program="$TARGET_DIR/usr/bin/shc_cyclops_teenastro"
[ -x "$program" ] || fail "/usr/bin/shc_cyclops_teenastro is not in the image (package shc-cyclops-teenastro)"
command -v qemu-aarch64-static >/dev/null || fail "qemu-aarch64-static is missing (ci/build-image.sh installs qemu-user-static)"
printed="$(qemu-aarch64-static -L "$TARGET_DIR" "$program" --print-config)" ||
    fail "the image's hand controller does not run under qemu (--print-config)"
value() { sed -n "s/^$1 //p" <<<"$printed"; }
lx200="$TARGET_DIR/usr/bin/cyclops-lx200"
[ -x "$lx200" ] || fail "/usr/bin/cyclops-lx200 is not in the image (package cyclops-lx200)"
lx200_version="$(qemu-aarch64-static -L "$TARGET_DIR" "$lx200" --version)" ||
    fail "the image's cyclops-lx200 does not run under qemu (--version)"

# The wifi: the access point, one mode at a time (#404).
here="$(dirname "${BASH_SOURCE[0]}")"
rm -f "$TARGET_DIR/etc/wpa_supplicant.conf"
install -D -m 0755 "$here/../zero2w/overlay/etc/init.d/S41wifi" "$TARGET_DIR/usr/lib/cyclops-shc/wifi-client"
hostapd_conf="$TARGET_DIR/etc/hostapd.conf"
grep -qx 'country_code=FR' "$hostapd_conf" || fail "/etc/hostapd.conf has no country_code=FR line (board/zero2w-shc/overlay)"
sed -i "s/^country_code=FR\$/country_code=$WIFI_COUNTRY/" "$hostapd_conf"
ap_ssid="$(sed -n 's/^ssid=//p' "$hostapd_conf")"
ap_address="$(sed -n 's/^AP_ADDRESS=//p' "$TARGET_DIR/etc/default/wifi")"
[ -n "$ap_ssid" ] && [ -n "$ap_address" ] || fail "cannot read the access point's SSID (/etc/hostapd.conf) or address (/etc/default/wifi)"
# The data partition's mount point (#404).
mkdir -p "$TARGET_DIR/data"

config="$BINARIES_DIR/rpi-firmware/config.txt"
[ -s "$config" ] || fail "no config.txt in $BINARIES_DIR/rpi-firmware"
uart="$(grep -E '^dtoverlay=disable-bt' "$config" | paste -sd ' ')"
spi="$(grep -E '^dtparam=spi=' "$config" | paste -sd ' ')"
# The camera's lines, the product image's (#124).
# shellcheck source=/dev/null
source "$(dirname "${BASH_SOURCE[0]}")/../zero2w-camera/camera-record.sh"
camera_lines="$(camera_record "$BUILD_DIR" "$config")" || fail "cannot write the camera's lines of the record"
hostname="$(cat "$TARGET_DIR/etc/hostname")"
record="$TARGET_DIR/etc/$IMAGE_NAME"
{
    echo "image: Cyclops, the hand controller's image (#109: TeenAstro's hand controller on the OLED HAT, straight on the mount's UART; #124: the camera's stack), for the Raspberry Pi Zero 2 W, 64-bit (Buildroot $CYCLOPS_BUILDROOT)"
    echo "commit: $CYCLOPS_COMMIT"
    echo "rustc: $CYCLOPS_RUSTC"
    echo "hand controller: /usr/bin/shc_cyclops_teenastro, TeenAstro SHC $(value version) (TeenAstro $(value upstream)), delays $(value timeout_ms) ms and $(value gxas_timeout_ms) ms for :GXAS#"
    echo "mount: /dev/ttyAMA0 at $(value serial_baud) bauds, 8N1 (config.txt: ${uart:-no disable-bt}), started by /etc/init.d/S35shc, /usr/lib/cyclops-shc/shc-run"
    echo "HAT: screen $(value spi) (config.txt: ${spi:-no dtparam=spi}; spidev loaded by shc-run), lines $(value gpiochip)"
    echo "EEPROM: /var/lib/cyclops-shc/eeprom.bin"
    echo "lx200: /usr/bin/${lx200_version% *} ${lx200_version##* }, the LX200 server of the apps (the trial E-3, a simulated position, no mount), on ports 4030 and 9999, started by /etc/init.d/S50lx200, /usr/lib/cyclops-lx200/lx200-run; its arguments in /etc/default/cyclops-lx200"
    echo "spy: /usr/bin/cyclops-lx200-spy, run by hand (cyclops-lx200-spy --help)"
    echo "clock: BusyBox's ntpd, pool.ntp.org, started by /etc/init.d/S49ntp (no RTC: check \`date\` before a session)"
    echo "$camera_lines"
    echo "ISP: bcm2835-isp, loaded at boot by /etc/init.d/S20isp (libcamera's rpi/vc4 sees no camera without it; journal tag isp)"
    echo "journal: /var/log/messages (tags shc, shc-run, cyclops-lx200, lx200-run, isp), in RAM, $(sed -n 's/^SYSLOGD_ARGS=//p' "$TARGET_DIR/etc/default/syslogd")"
    echo "wifi: access point $ap_ssid (WPA2-PSK, its passphrase in /etc/hostapd.conf; country $WIFI_COUNTRY), the Pi at $ap_address/24, DHCP ${ap_address%.*}.10 to ${ap_address%.*}.100; started by /etc/init.d/S41wifi; the client instead: WIFI_MODE=client in /etc/default/wifi and an /etc/wpa_supplicant.conf written on the card"
    echo "data: /data, the card's space after the system: an ext4 partition (label cyclops-data) created at the first start and mounted at every start by /etc/init.d/S03data (journal tag data); without room on the card, /data stays on the root filesystem"
    echo "hostname: $hostname ($hostname.local; http://$hostname.local:808/ or http://$ap_address:808/, the live camera view)"
    cat "$record/ssh.txt"
} >"$record/build.txt"
echo "post-build (cyclops-shc): /etc/$IMAGE_NAME/build.txt written" >&2
