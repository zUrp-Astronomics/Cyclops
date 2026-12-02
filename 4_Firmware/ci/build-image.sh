#!/usr/bin/env bash
# SOURCE: cyclops — 4_Firmware/ci/build-image.sh, builds a Buildroot image for the Pi Zero 2 W
# AUTHOR: engineer
# DATE: 2026-10-15 (wifi country, brcmfmac options, quiet: 2026-10-16, #94; two images, the UART
# check per image: 2026-10-16, #101; the hand controller's image: 2026-10-16, #109; the camera's
# stack in the hand controller's image, the procedures on the card moved to it: 2026-10-17, #124;
# the PHD2 measurement image: 2026-10-18, #195)
# STATUS: active
#
#   bash 4_Firmware/ci/build-image.sh [bench|ost|shc|phd2|ostlite]
#
# Builds one of the four images of 4_Firmware/image/ (README.md there), each a Raspberry Pi
# Zero 2 W that joins the wifi by itself, with an ssh server that only lets the keys of
# SSH_AUTHORIZED_KEYS in:
# - bench (the default): the measurement image. At boot it measures cyclops-solve compiled in
#   several ways (variants.conf of the cyclops-bench package) on synthetic frames, then serves the
#   results over http — all its Rust binaries compiled by the workspace's pinned rustc
#   (rust-toolchain.toml, installed by rust-env.sh), never by Buildroot's rust package. Its own
#   steps and checks: ci/image-bench.sh.
# - ost: the product image, `cyclops`, the transport of Cyclops on the bench's Pi (its files keep
#   the name `ost`; OST, INDI and the INDI driver left it, #334). At boot the supervisor starts the
#   liaison, the only process on the UART of GPIO 14/15, and the ported hand controller on the OLED
#   HAT, on the liaison's relay, each under its own user, their output to the journal; the camera's
#   stack: Raspberry Pi's libcamera at the tag the Cyclops binaries are built for, cyclops-capture
#   and cyclops-solve built against it by the workspace's pinned rustc, the databases, GNU time, the
#   IMX296 turned on in config.txt. Its own steps and checks, among them its start-up run under qemu
#   on the root filesystem's image: ci/image-ost.sh; the camera's: ci/image-camera.sh, shared with
#   shc.
# - shc: the hand controller's image (#109), for the trials on the card: TeenAstro's hand
#   controller ported to Linux, on the OLED HAT (its SPI enabled), straight on the mount's
#   hand-controller port through the UART of GPIO 14/15, restarted until it identifies the mount,
#   its output in a bounded journal; and the camera's stack of the product image, the same (#124):
#   the camera trial and the plate-solving measurement run on this image (E-0), not on the product
#   image. No OST, no INDI, no driver, no nginx. Its own steps and checks, among them the hand
#   controller and its start-up run under qemu: ci/image-shc.sh; the camera's: ci/image-camera.sh.
# - phd2: the PHD2 measurement image (#195): what PHD2 v2.6.14 costs in CPU and memory on the Pi,
#   alone and beside cyclops-solve — PHD2 on Xvfb with the profile the build writes (camera
#   Simulator, mount On-camera), the scenarios played through its JSON-RPC API by
#   cyclops-phd2-bench, which samples every process and the board every second and serves the
#   results over http. Its own steps and checks, among them PHD2 run under qemu on its profile:
#   ci/image-phd2.sh.
# - ostlite: the OST-lite measurement image (#499): OST with the series, reduced to the modules
#   navigator and focus, and the camera's stack, measured by the card at its boot, the results and
#   OST's front served over http. Its own steps and checks, among them the states played under qemu
#   on the root filesystem's image: ci/image-ostlite.sh.
#
# The wifi (IMAGE_WIFI, set by ci/image-<image>.sh): `client` (the default: bench, ost, phd2) — the
# image joins the network of WIFI_SSID and WIFI_PSK by itself; `ap` (shc, #404) — the image is its
# own access point and joins no network: WIFI_SSID and WIFI_PSK are neither required nor read, and
# are taken out of the environment before anything runs, so that they cannot enter it; the
# image's own checks (image_checks) check its wifi.
#
# Runs as root in a fresh `ubuntu:24.04` container: the workflows `.gitea/workflows/image.yml`
# (bench), `image-ost.yml` (ost), `image-shc.yml` (shc), `image-phd2.yml` (phd2) and
# `image-ostlite.yml` (ostlite) on the `images` runner, or by hand
# (4_Firmware/image/README.md).
# It installs system packages: never run it on a workstation. Needs the network, WIFI_SSID and
# WIFI_PSK in the environment (for an image whose IMAGE_WIFI is client); SSH_AUTHORIZED_KEYS is
# optional (absent or empty: no ssh server in the image). WIFI_COUNTRY, optional, is the wifi's regulatory country written in the image
# (two capital letters, or 00; FR when absent or empty). SSH_TEST_IDENTITY, the path of a private
# key whose public half is in SSH_AUTHORIZED_KEYS, makes the ssh check also log in with it (the
# trial of #62 does; the workflows have no private key).
#
# Buildroot is downloaded at the pinned release below, checked by SHA-256, never copied in the
# repository. BR2_DL_DIR, when set (the `images` runner sets it and keeps it between jobs), holds
# Buildroot's downloads, its release archive and the star catalogue of the databases; the ccache is
# Buildroot's default, ~/.buildroot-ccache, shared by the images.
#
# Leaves in $IMAGE_WORK_DIR/artifact/ (default 4_Firmware/target/image/artifact/ for bench,
# 4_Firmware/target/image-ost/artifact/ for ost, 4_Firmware/target/image-shc/artifact/ for shc,
# 4_Firmware/target/image-phd2/artifact/ for phd2, 4_Firmware/target/image-ostlite/artifact/ for
# ostlite): the SD card image, xz-compressed (cyclops-bench-zero2w.img.xz, cyclops-zero2w.img.xz,
# cyclops-shc-zero2w.img.xz, cyclops-phd2-zero2w.img.xz, cyclops-ostlite-zero2w.img.xz), and
# BUILD-INFO.txt. Fails if a check
# fails — every check is listed in 4_Firmware/image/README.md.

set -Eeuo pipefail
# A command that fails outside a `|| fail` says where, instead of ending the job without a word.
trap 'echo "build-image: line $LINENO failed: $BASH_COMMAND" >&2' ERR

BUILDROOT_VERSION=2026.08
# From https://buildroot.org/downloads/buildroot-2026.08.tar.xz.sign (signed by Buildroot's
# release key), and measured on the download.
BUILDROOT_SHA256=87aaca4164ea9d5c8085854953018263f7963f07c22e73a2a2185cc98c581c34

fail() {
    echo "build-image: $*" >&2
    exit 1
}

IMAGE="${1:-bench}"
FIRMWARE_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
case "$IMAGE" in
    bench | ost | shc | phd2 | ostlite) ;;
    *) fail "unknown image '$IMAGE': bench (the measurement image), ost (the product image, cyclops), shc (the hand controller's image), phd2 (the PHD2 measurement image) or ostlite (the OST-lite measurement image)" ;;
esac
# The image's own steps: DEFCONFIG, IMAGE_NAME, RECORD (its /etc/<record>/ directory),
# DEFAULT_WORK_DIR, IMAGE_HOST_PACKAGES, MAIN_BINARY, IMAGE_UART (optional: what the UART of GPIO
# 14/15 is, below), IMAGE_WIFI (optional: client or ap, above), and the functions image_prepare,
# image_before_build, image_checks and image_build_info, called below in that order.
# shellcheck source=/dev/null
source "$FIRMWARE_DIR/ci/image-$IMAGE.sh"

script_start=$(date +%s)
[ "$(id -u)" = 0 ] || fail "run as root, in an ubuntu:24.04 container"
# shellcheck source=/dev/null
. /etc/os-release
[ "${ID:-}" = ubuntu ] && [ "${VERSION_ID:-}" = 24.04 ] ||
    fail "this is ${PRETTY_NAME:-an unknown system}, not Ubuntu 24.04"
[ "$(uname -m)" = x86_64 ] || fail "the build host must be x86_64"
IMAGE_WIFI="${IMAGE_WIFI:-client}"
case "$IMAGE_WIFI" in
    client)
        # Checked before an hour of build, not after: the post-build script needs them.
        [ -n "${WIFI_SSID:-}" ] || fail "WIFI_SSID is not set (the wifi network the image joins)"
        [ -n "${WIFI_PSK:-}" ] || fail "WIFI_PSK is not set (the passphrase of that network)"
        export WIFI_SSID WIFI_PSK
        ;;
    ap)
        # Its own access point: the house's network does not enter this image.
        unset WIFI_SSID WIFI_PSK
        ;;
    *) fail "IMAGE_WIFI '$IMAGE_WIFI' is neither client nor ap" ;;
esac
# board/zero2w/post-build.sh writes the client's configuration only for `client`.
export CYCLOPS_WIFI="$IMAGE_WIFI"
# The wifi's regulatory country (#94), FR by default; board/zero2w/post-build.sh writes it.
export WIFI_COUNTRY="${WIFI_COUNTRY:-FR}"
[[ "$WIFI_COUNTRY" =~ ^([A-Z]{2}|00)$ ]] ||
    fail "WIFI_COUNTRY '$WIFI_COUNTRY' is not a country code (two capital letters, or 00)"
# Optional: absent or empty, the image has no ssh server. Never printed.
export SSH_AUTHORIZED_KEYS="${SSH_AUTHORIZED_KEYS:-}"
ssh_keys="$(printf '%s\n' "$SSH_AUTHORIZED_KEYS" | tr -d '\r' | grep -vcE '^[[:space:]]*(#|$)' || true)"
if [ -n "${SSH_TEST_IDENTITY:-}" ]; then
    [ -r "$SSH_TEST_IDENTITY" ] || fail "SSH_TEST_IDENTITY $SSH_TEST_IDENTITY is not readable"
    [ "$ssh_keys" -gt 0 ] || fail "SSH_TEST_IDENTITY is set, but SSH_AUTHORIZED_KEYS is empty"
fi

EXTERNAL_DIR="$FIRMWARE_DIR/image/br2-external"
WORK_DIR="${IMAGE_WORK_DIR:-$DEFAULT_WORK_DIR}"
SRC_DIR="$WORK_DIR/buildroot-$BUILDROOT_VERSION"
OUT_DIR="$WORK_DIR/output"
ARTIFACT_DIR="$WORK_DIR/artifact"
LOG="$WORK_DIR/build.log"
DL_DIR="${BR2_DL_DIR:-$WORK_DIR/dl}"
mkdir -p "$WORK_DIR"

echo "== system packages" >&2
export DEBIAN_FRONTEND=noninteractive
apt-get update -qq
# Buildroot's mandatory host packages (manual, § 2.1), plus: libncurses-dev (menuconfig, by hand),
# curl (Buildroot's archive, rustup, the catalogue), git (the commit), xz-utils (the image's
# compression), libssl-dev (BR2_LINUX_KERNEL_NEEDS_HOST_OPENSSL builds host-openssl, but the
# kernel's scripts also look for the host's headers), binutils (readelf, for the glibc checks),
# qemu-user-static (binaries of the image run on the build machine: the measurement's variants,
# the ssh server, the images' programs), openssh-client (ssh-keygen for the keys' fingerprints, ssh for
# the check of the image's ssh server); and the image's own (IMAGE_HOST_PACKAGES, ci/image-*.sh).
apt-get install -y -qq --no-install-recommends \
    build-essential binutils bc bzip2 ca-certificates cpio curl file findutils git gzip \
    libncurses-dev libssl-dev make patch perl python3 rsync sed tar unzip wget xz-utils \
    qemu-user-static openssh-client "${IMAGE_HOST_PACKAGES[@]}" \
    >/dev/null

# The commit the binaries and BUILD-INFO.txt name. safe.directory: in a container, the checkout
# may belong to another user than root.
CYCLOPS_COMMIT="$(git -c safe.directory='*' -C "$FIRMWARE_DIR" rev-parse HEAD 2>/dev/null)" ||
    fail "cannot read the commit of $FIRMWARE_DIR (is it a git checkout?)"
export CYCLOPS_COMMIT
export CYCLOPS_BUILDROOT="$BUILDROOT_VERSION"

image_prepare

echo "== Buildroot $BUILDROOT_VERSION" >&2
archive_dir="$DL_DIR/buildroot-release"
archive="$archive_dir/buildroot-$BUILDROOT_VERSION.tar.xz"
mkdir -p "$archive_dir"
if ! echo "$BUILDROOT_SHA256  $archive" | sha256sum --check --quiet 2>/dev/null; then
    rm -f "$archive"
    curl --proto '=https' --tlsv1.2 --silent --show-error --fail --location --retry 3 \
        --retry-all-errors --output "$archive.part" \
        "https://buildroot.org/downloads/buildroot-$BUILDROOT_VERSION.tar.xz"
    echo "$BUILDROOT_SHA256  $archive.part" | sha256sum --check --quiet ||
        fail "buildroot-$BUILDROOT_VERSION.tar.xz does not match its pinned SHA-256"
    mv "$archive.part" "$archive"
fi
if [ ! -f "$SRC_DIR/.cyclops-sha256" ] || [ "$(cat "$SRC_DIR/.cyclops-sha256")" != "$BUILDROOT_SHA256" ]; then
    rm -rf "$SRC_DIR"
    mkdir -p "$SRC_DIR"
    tar --extract --xz --file "$archive" --directory "$SRC_DIR" --strip-components=1
    echo "$BUILDROOT_SHA256" >"$SRC_DIR/.cyclops-sha256"
fi

br_make() {
    make -C "$SRC_DIR" O="$OUT_DIR" BR2_EXTERNAL="$EXTERNAL_DIR" "$@"
}

echo "== configuration: $DEFCONFIG" >&2
br_make "$DEFCONFIG" >&2
# A misspelt or unmet option vanishes from .config without a word: every option the defconfig
# sets must be found, as written, in the resolved configuration.
missing=0
while IFS= read -r line; do
    grep -qxF -- "$line" "$OUT_DIR/.config" || {
        echo "build-image: $DEFCONFIG sets '$line', the resolved .config does not" >&2
        missing=1
    }
done < <(grep -E '^BR2_[A-Z0-9_]+=' "$EXTERNAL_DIR/configs/$DEFCONFIG")
[ "$missing" = 0 ] || fail "the defconfig does not resolve as written"

image_before_build
# dropbear is installed again: post-build.sh takes it out of the target when there are no keys,
# and a later build with keys in the same output directory must find it back.
rm -f "$OUT_DIR"/build/dropbear-*/.stamp_target_installed

echo "== build (full log: $LOG; the job shows Buildroot's steps only)" >&2
start=$(date +%s)
if ! br_make 2>&1 | tee "$LOG" | grep --line-buffered -E '^>>> |^build-variants: '; then
    echo "== the last 150 lines of the build log" >&2
    tail -n 150 "$LOG" >&2
    fail "the Buildroot build failed"
fi
build_seconds=$(($(date +%s) - start))
echo "build: $build_seconds s" >&2

echo "== checks" >&2
target="$OUT_DIR/target"
images="$OUT_DIR/images"
[ -s "$images/sdcard.img" ] || fail "no sdcard.img in $images"
grep -qx 'options brcmfmac roamoff=1 feature_disable=0x82000' "$target/etc/modprobe.d/brcmfmac.conf" 2>/dev/null ||
    fail "/etc/modprobe.d/brcmfmac.conf does not set the options of brcmfmac (roamoff=1 feature_disable=0x82000)"
if [ "$IMAGE_WIFI" = client ]; then
    [ -s "$target/etc/wpa_supplicant.conf" ] || fail "no wifi configuration in the image"

    # The wifi's regulatory country and the options of its driver (#94), common to the images:
    # study E7 of the Cyclops workshop (Recalbox and Show-me webcam, 2026-10-16), § 2.4 and § 9, C1, C3.
    grep -qx "country=$WIFI_COUNTRY" "$target/etc/wpa_supplicant.conf" ||
        fail "/etc/wpa_supplicant.conf does not set country=$WIFI_COUNTRY"
    wifi_line="wifi: country $WIFI_COUNTRY (/etc/wpa_supplicant.conf); brcmfmac roamoff=1 feature_disable=0x82000 (/etc/modprobe.d/brcmfmac.conf)"
    echo "$wifi_line" >&2

    # The wifi chip's power management, turned off at every start by S41wifi (#80).
    grep -qE '^[[:space:]]*[^#[:space:]].*iw dev "\$IFACE" set power_save off' "$target/etc/init.d/S41wifi" ||
        fail "/etc/init.d/S41wifi does not turn the wifi's power_save off"
else
    # Its own access point (#404): image_checks checks it, and sets wifi_line.
    [ ! -e "$target/etc/wpa_supplicant.conf" ] ||
        fail "/etc/wpa_supplicant.conf is in an image that is its own access point: it would join a network"
    wifi_line=""
fi
# The tools of the console (#80): iw, nano, curl with TLS and the root certificates. Each is run
# under qemu, from the image, so that it is known to find its libraries there.
[ -s "$target/etc/ssl/certs/ca-certificates.crt" ] || fail "no root certificates (/etc/ssl/certs/ca-certificates.crt) in the image"
for tool in /usr/sbin/iw /usr/bin/nano /usr/bin/curl; do
    [ -x "$target$tool" ] || fail "no $tool in the image"
    version="$(qemu-aarch64-static -L "$target" "$target$tool" --version 2>&1)" ||
        fail "the image's $tool --version does not run under qemu: $version"
    echo "$tool: $(printf '%s\n' "$version" | sed -n 1p)" >&2
done
curl_version="$(qemu-aarch64-static -L "$target" "$target/usr/bin/curl" --version 2>&1)"
grep -qE '^Protocols:.* https( |$)' <<<"$curl_version" && grep -qE '^Features:.* SSL( |$)' <<<"$curl_version" || {
    echo "$curl_version" >&2
    fail "the image's curl has no https"
}

image_checks

# The UART of GPIO 14/15, the mount's link. Each image says what it is in IMAGE_UART (#101):
# - none, when the image says nothing (the measurement image): the pins are left alone — no UART
#   enabled in config.txt: no enable_uart=1, no UART overlay or parameter, and not
#   dtoverlay=disable-bt either, which gives the pins the PL011;
# - mount (the product image, the hand controller's image): the PL011 on the pins for the mount, as /dev/ttyAMA0 —
#   dtoverlay=disable-bt, once, its overlay on the boot partition — and no other UART setting: no
#   enable_uart=0 (the pins would not be muxed to it), no mini-UART or other UART overlay or
#   parameter, nothing that locks the core clock.
# For both: no serial console, no getty on a serial port.
IMAGE_UART="${IMAGE_UART:-none}"
boot_config="$images/rpi-firmware/config.txt"
boot_cmdline="$images/rpi-firmware/cmdline.txt"
[ -s "$boot_config" ] && [ -s "$boot_cmdline" ] || fail "no config.txt or cmdline.txt in $images/rpi-firmware"
case "$IMAGE_UART" in
    none)
        if grep -nE '^[[:space:]]*(enable_uart=1|dtoverlay=(mini)?uart|dtoverlay=miniuart-bt|dtoverlay=disable-bt|dtparam=uart)' "$boot_config" >&2; then
            fail "config.txt enables a UART: GPIO 14/15 carry the mount's link, which this image leaves alone"
        fi
        uart_line="UART: none on GPIO 14/15 (config.txt enables none); no serial console, no getty on a serial port"
        ;;
    mount)
        [ "$(grep -cE '^[[:space:]]*dtoverlay=disable-bt[[:space:]]*$' "$boot_config")" = 1 ] ||
            fail "config.txt does not give GPIO 14/15 to the PL011 once (dtoverlay=disable-bt): the mount's link"
        [ -s "$images/rpi-firmware/overlays/disable-bt.dtbo" ] ||
            fail "overlays/disable-bt.dtbo is not on the boot partition"
        if grep -nE '^[[:space:]]*(enable_uart=0|dtoverlay=(mini)?uart|dtoverlay=miniuart-bt|dtparam=uart|core_freq|force_turbo)' "$boot_config" >&2; then
            fail "config.txt sets another UART, or locks the core clock: GPIO 14/15 are the PL011's, for the mount (dtoverlay=disable-bt alone)"
        fi
        uart_line="UART: dtoverlay=disable-bt, the PL011 on GPIO 14/15 for the mount (/dev/ttyAMA0), no Bluetooth; no serial console, no getty on a serial port"
        ;;
    *) fail "IMAGE_UART '$IMAGE_UART' is neither none nor mount" ;;
esac
if grep -nE 'console=(serial|ttyAMA|ttyS)' "$boot_cmdline" >&2; then
    fail "cmdline.txt puts a console on a serial port: GPIO 14/15 carry the mount's link"
fi
if grep -nE '^[^#]*(ttyAMA|ttyS|serial)' "$target/etc/inittab" >&2; then
    fail "/etc/inittab starts something on a serial port"
fi
# The kernel's messages kept off the console at boot (#94; study E7 of the Cyclops workshop
# (Recalbox and Show-me webcam, 2026-10-16), § 9, C7).
grep -qE '(^| )quiet( |$)' "$boot_cmdline" || fail "cmdline.txt does not say quiet"

# ssh: off without keys, on with them, key only.
ssh_txt="$target/etc/$RECORD/ssh.txt"
[ -s "$ssh_txt" ] || fail "no /etc/$RECORD/ssh.txt in the image"
if [ "$ssh_keys" = 0 ]; then
    [ ! -e "$target/usr/sbin/dropbear" ] && [ ! -e "$target/etc/init.d/S50dropbear" ] ||
        fail "no SSH_AUTHORIZED_KEYS, but an ssh server is in the image"
    grep -q '^ssh: off' "$ssh_txt" || fail "no SSH_AUTHORIZED_KEYS, but the image does not say ssh: off"
    ssh_line="ssh: off (built without SSH_AUTHORIZED_KEYS: no ssh server in the image)"
else
    [ -x "$target/usr/sbin/dropbear" ] && [ -x "$target/etc/init.d/S50dropbear" ] ||
        fail "SSH_AUTHORIZED_KEYS is set, but dropbear is not in the image"
    grep -q '^ssh: on' "$ssh_txt" || fail "SSH_AUTHORIZED_KEYS is set, but the image does not say ssh: on"
    [ "$(grep -c 'SHA256:' "$ssh_txt")" = "$ssh_keys" ] ||
        fail "the image shows $(grep -c 'SHA256:' "$ssh_txt") fingerprints for $ssh_keys keys"
    [ "$(grep -cvE '^[[:space:]]*(#|$)' "$target/root/.ssh/authorized_keys")" = "$ssh_keys" ] ||
        fail "root's authorized_keys does not hold the $ssh_keys keys"
    grep -qx 'DROPBEAR_ARGS="-s"' "$target/etc/default/dropbear" ||
        fail "/etc/default/dropbear does not start dropbear with -s"
    # The host key is made on the card, never here: two cards must not share it.
    if find "$target" -name 'dropbear_*_host_key' | grep . >&2; then
        fail "a host key is in the image: two cards flashed from it would share their identity"
    fi

    echo "== the image's ssh server, run under qemu: keys in, passwords out" >&2
    sshd_dir="$(mktemp -d)"
    qemu=(qemu-aarch64-static -L "$target")
    "${qemu[@]}" -0 dropbearkey "$target/usr/sbin/dropbear" -t ed25519 -f "$sshd_dir/host_key" >/dev/null 2>&1 ||
        fail "the image's dropbearkey does not run under qemu"
    "${qemu[@]}" "$target/usr/sbin/dropbear" -F -E -s -r "$sshd_dir/host_key" -p 127.0.0.1:2222 \
        -P "$sshd_dir/pid" 2>"$sshd_dir/log" &
    sshd=$!
    for _ in $(seq 1 50); do
        (echo >/dev/tcp/127.0.0.1/2222) 2>/dev/null && break
        sleep 0.2
    done
    ssh_opts=(-o BatchMode=yes -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null
        -o ConnectTimeout=20 -o IdentitiesOnly=yes -p 2222)
    ssh-keygen -q -t ed25519 -N '' -f "$sshd_dir/stranger"
    stranger="$(ssh "${ssh_opts[@]}" -i "$sshd_dir/stranger" root@127.0.0.1 true 2>&1 || true)"
    password="$(ssh "${ssh_opts[@]}" -o PreferredAuthentications=password,keyboard-interactive \
        root@127.0.0.1 true 2>&1 || true)"
    login=""
    if [ -n "${SSH_TEST_IDENTITY:-}" ]; then
        login="$(ssh -v "${ssh_opts[@]}" -i "$SSH_TEST_IDENTITY" root@127.0.0.1 true 2>&1 || true)"
    fi
    kill "$sshd" 2>/dev/null || true
    wait "$sshd" 2>/dev/null || true
    grep -F 'Permission denied (publickey)' <<<"$stranger" >/dev/null || {
        echo "$stranger" >&2
        cat "$sshd_dir/log" >&2
        fail "the image's ssh server did not refuse a key that is not authorized as expected"
    }
    grep -F 'Permission denied (publickey)' <<<"$password" >/dev/null || {
        echo "$password" >&2
        fail "the image's ssh server offers something else than public keys"
    }
    echo "a key that is not authorized: $(grep -F 'Permission denied' <<<"$stranger")" >&2
    echo "a password: $(grep -F 'Permission denied' <<<"$password") — the server offers public keys only" >&2
    if [ -n "${SSH_TEST_IDENTITY:-}" ]; then
        grep -F 'Authenticated to 127.0.0.1' <<<"$login" >/dev/null || {
            echo "$login" >&2
            cat "$sshd_dir/log" >&2
            fail "the image's ssh server refused SSH_TEST_IDENTITY, whose public key is authorized"
        }
        echo "the authorized test key: $(grep -F 'Authenticated to' <<<"$login")" >&2
    fi
    rm -rf "$sshd_dir"
    ssh_line="$(cat "$ssh_txt")"
fi

# glibc: the image's version, and the newest symbol version each binary of the image asks for —
# the dynamic variants and cyclops-bench, or the product image's programs, included.
libc="$target/lib/libc.so.6"
[ -e "$libc" ] || fail "no libc.so.6 in the image"
# glibc writes "GNU C Library (...) stable release version X.Y." in libc.so.6.
# (No `| head`: under pipefail, the writer it cuts short would fail the script.)
image_glibc="$(grep -aoE 'release version [0-9]+\.[0-9]+' "$libc" | sed -n '1s/release version //p')"
[ -n "$image_glibc" ] || fail "cannot read the glibc version of $libc"
glibc_needed() { # the newest GLIBC_x.y among the version needs of an ELF file, or nothing
    # (A kernel module, a static or a non-glibc ELF asks for none: grep finds nothing, not an error.)
    readelf --version-info --wide "$1" 2>/dev/null |
        sed -n '/Version needs section/,$p' | { grep -oE 'Name: GLIBC_[0-9]+(\.[0-9]+)+' || true; } |
        sed 's/Name: GLIBC_//' | sort -V | tail -n 1
}
main_glibc="$(glibc_needed "$target$MAIN_BINARY")"
[ -n "$main_glibc" ] || fail "$MAIN_BINARY asks for no GLIBC symbol version: is it linked against glibc?"
image_max_glibc=0
image_max_glibc_file=-
too_new=0
while IFS= read -r -d '' elf; do
    [ "$(head -c 4 "$elf" | od -An -c | tr -d ' \n')" = 177ELF ] || continue
    needed="$(glibc_needed "$elf")"
    [ -n "$needed" ] || continue
    if [ "$(printf '%s\n%s\n' "$needed" "$image_glibc" | sort -V | tail -n 1)" != "$image_glibc" ]; then
        echo "build-image: ${elf#"$target"} needs GLIBC_$needed, the image ships $image_glibc" >&2
        too_new=1
    fi
    if [ "$(printf '%s\n%s\n' "$needed" "$image_max_glibc" | sort -V | tail -n 1)" = "$needed" ] &&
        [ "$needed" != "$image_max_glibc" ]; then
        image_max_glibc=$needed
        image_max_glibc_file=${elf#"$target"}
    fi
done < <(find "$target" -type f -print0)
[ "$too_new" = 0 ] || fail "binaries of the image need a newer glibc than the image's $image_glibc"

# The page reports the image's size as the end of the card's last partition: it is the .img's
# size only if genimage leaves nothing after it. Read from the image's own partition table (MBR).
img_bytes="$(stat -c %s "$images/sdcard.img")"
partitions_end="$(python3 -c '
import struct, sys
mbr = open(sys.argv[1], "rb").read(512)
assert mbr[510:512] == b"\x55\xaa", "no MBR signature"
ends = []
for i in range(4):
    start, sectors = struct.unpack_from("<II", mbr, 446 + 16 * i + 8)
    if sectors:
        ends.append((start + sectors) * 512)
print(max(ends))
' "$images/sdcard.img")" || fail "cannot read the partition table of sdcard.img"
[ "$partitions_end" = "$img_bytes" ] ||
    fail "sdcard.img is $img_bytes bytes, its last partition ends at $partitions_end: the page's .img size would be wrong"

echo "== artifact" >&2
rm -rf "$ARTIFACT_DIR"
mkdir -p "$ARTIFACT_DIR"
xz --threads=0 --stdout -6 "$images/sdcard.img" >"$ARTIFACT_DIR/$IMAGE_NAME.img.xz"
image_build_info >"$ARTIFACT_DIR/BUILD-INFO.txt"
cat "$ARTIFACT_DIR/BUILD-INFO.txt"
