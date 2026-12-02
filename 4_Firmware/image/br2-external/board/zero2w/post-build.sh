#!/usr/bin/env bash
# SOURCE: cyclops — 4_Firmware/image/br2-external/board/zero2w/post-build.sh
# AUTHOR: engineer
# DATE: 2026-10-15 (the wifi's regulatory country: 2026-10-16, #94; the product image's name: 2026-10-16, #101;
# the hand controller's image's name: 2026-10-16, #109; the PHD2 measurement image's name: 2026-10-18, #195)
# STATUS: active
#
# Buildroot post-build script of the images (BR2_ROOTFS_POST_BUILD_SCRIPT), run with the target
# directory as $1, after the overlay is copied, and the image's name as $2
# (BR2_ROOTFS_POST_SCRIPT_ARGS): cyclops-bench, the measurement image (the default, when there is
# no $2), cyclops, the product image, cyclops-shc, the hand controller's image (#109), or
# cyclops-phd2, the PHD2 measurement image (#195), or cyclops-ostlite, the OST-lite measurement
# image (#499). The name
# is the image's record directory, /etc/<name>/. Sections 1, 2 and 4 are common to the images;
# section 3 is the measurement image's (the others write their own record:
# board/zero2w-ost/post-build.sh, board/zero2w-shc/post-build.sh, board/zero2w-phd2/post-build.sh, board/zero2w-ostlite/post-build.sh).
#
# 1. Writes /etc/wpa_supplicant.conf from WIFI_SSID and WIFI_PSK, read from the environment (the
#    Gitea secrets of the same names, in the workflow). They end up in the image, which is wanted:
#    the image joins the network by itself. They are never printed: this script runs without
#    `set -x` and echoes neither. The SSID is written in hexadecimal, so that any byte in it is
#    safe; the passphrase is written quoted (8 to 63 printable ASCII characters), or as is when
#    it is already the 64-hexadecimal-digit PSK. The regulatory country is WIFI_COUNTRY (an
#    ISO 3166-1 alpha-2 code in capitals, or 00, the world domain), FR when it is empty or unset:
#    `country=` tells the kernel's regulatory layer which channels are allowed — 12 and 13 in
#    France (study E7 of the Cyclops workshop (Recalbox and Show-me webcam, 2026-10-16), § 9, C3).
#    The kernel applies it from the regulatory database, which the product image carries
#    (wireless-regdb) and the measurement image does not.
#    Not when CYCLOPS_WIFI is `ap` (ci/build-image.sh exports it from the image's IMAGE_WIFI): that
#    image is its own access point (the hand controller's, #404, board/zero2w-shc/) and joins no
#    network, so no client configuration is written, and WIFI_SSID and WIFI_PSK are not read. Any
#    other image, CYCLOPS_WIFI unset or `client`: as above, unchanged.
# 2. ssh, from SSH_AUTHORIZED_KEYS (the Gitea secret of that name; one or more `authorized_keys`
#    lines). Empty or unset: the dropbear server is taken out of the image — no binary, no init
#    script — and the image says `ssh: off` (in /etc/<name>/ssh.txt). Set: every line must be a public key (ssh-keygen
#    reads its fingerprint; a private key is refused), the lines become root's authorized_keys,
#    dropbear is started with `-s` (no password login; password authentication is not even
#    compiled in, board/zero2w/dropbear-localoptions.h), and the image says `ssh: on` with the
#    fingerprint of each key. No host key is written here: dropbear makes its own on the card,
#    at the first connection (`-R`), so two cards flashed from one image are two hosts.
# 3. The measurement image only: writes /etc/cyclops-bench/build.txt (the build, at the head of the
#    results) beside ssh.txt (at the head of every page), from CYCLOPS_COMMIT, CYCLOPS_RUSTC and
#    CYCLOPS_BUILDROOT.
# 4. Checks that no login console sits on a serial port: GPIO 14/15 carry the mount's link (the
#    product image's UART, the measurement image's unused pins).

set -euo pipefail
# Byte semantics: lengths are counted in bytes, and [ -~] is printable ASCII only.
export LC_ALL=C

TARGET_DIR="${1:?usage: post-build.sh TARGET_DIR [IMAGE_NAME]}"
IMAGE_NAME="${2:-cyclops-bench}"
case "$IMAGE_NAME" in
    cyclops-bench | cyclops | cyclops-shc | cyclops-phd2 | cyclops-ostlite) ;;
    *) echo "post-build: unknown image name '$IMAGE_NAME' (cyclops-bench, cyclops, cyclops-shc, cyclops-phd2 or cyclops-ostlite)" >&2 && exit 1 ;;
esac

fail() {
    echo "post-build: $*" >&2
    exit 1
}

CYCLOPS_WIFI="${CYCLOPS_WIFI:-client}"
case "$CYCLOPS_WIFI" in
    client)
        [ -n "${WIFI_SSID:-}" ] || fail "WIFI_SSID is empty: the image would not join any network"
        [ -n "${WIFI_PSK:-}" ] || fail "WIFI_PSK is empty: the image would not join any network"
        [ "${#WIFI_SSID}" -le 32 ] || fail "WIFI_SSID is longer than 32 bytes"
        ;;
    ap) ;;
    *) fail "CYCLOPS_WIFI '$CYCLOPS_WIFI' is neither client nor ap" ;;
esac
WIFI_COUNTRY="${WIFI_COUNTRY:-FR}"
[[ "$WIFI_COUNTRY" =~ ^([A-Z]{2}|00)$ ]] ||
    fail "WIFI_COUNTRY '$WIFI_COUNTRY' is not a country code (two capital letters, or 00)"
required=(CYCLOPS_COMMIT CYCLOPS_BUILDROOT)
[ "$IMAGE_NAME" = cyclops-bench ] && required+=(CYCLOPS_RUSTC)
for var in "${required[@]}"; do
    [ -n "${!var:-}" ] || fail "$var is not set (ci/build-image.sh exports it)"
done

# 1. The wifi, as a client.
if [ "$CYCLOPS_WIFI" = client ]; then
    ssid_hex="$(printf '%s' "$WIFI_SSID" | od -An -tx1 -v | tr -d ' \n')"
    hex_psk='^[0-9a-fA-F]{64}$'
    ascii_passphrase='^[ -~]{8,63}$'
    if [[ "$WIFI_PSK" =~ $hex_psk ]]; then
        psk_line="psk=$WIFI_PSK"
    elif [[ "$WIFI_PSK" =~ $ascii_passphrase ]]; then
        psk_line="psk=\"$WIFI_PSK\""
    else
        fail "WIFI_PSK is neither a passphrase of 8 to 63 printable ASCII characters nor a 64-digit hexadecimal PSK"
    fi

    conf="$TARGET_DIR/etc/wpa_supplicant.conf"
    (
        umask 077
        {
            echo "# Written at build time by 4_Firmware/image/br2-external/board/zero2w/post-build.sh"
            echo "ctrl_interface=/var/run/wpa_supplicant"
            echo "update_config=0"
            echo "country=$WIFI_COUNTRY"
            echo ""
            echo "network={"
            echo "    ssid=$ssid_hex"
            echo "    scan_ssid=1"
            echo "    key_mgmt=WPA-PSK"
            echo "    $psk_line"
            echo "}"
        } >"$conf"
    )
    chmod 0600 "$conf"
    echo "post-build: $conf written (network credentials from the environment, not shown; country $WIFI_COUNTRY)" >&2
else
    echo "post-build: CYCLOPS_WIFI=ap: no client configuration written (the image is its own access point)" >&2
fi

# 2. ssh.
mkdir -p "$TARGET_DIR/etc/$IMAGE_NAME"
ssh_txt="$TARGET_DIR/etc/$IMAGE_NAME/ssh.txt"
keys="$(printf '%s\n' "${SSH_AUTHORIZED_KEYS:-}" | tr -d '\r' | grep -vE '^[[:space:]]*(#|$)' || true)"
if [ -z "$keys" ]; then
    rm -f "$TARGET_DIR/usr/sbin/dropbear" "$TARGET_DIR/etc/init.d/S50dropbear" \
        "$TARGET_DIR/etc/default/dropbear" "$TARGET_DIR/etc/dropbear"
    for tool in dropbearkey dropbearconvert scp dbclient ssh; do
        if [ "$(readlink "$TARGET_DIR/usr/bin/$tool" 2>/dev/null)" = ../sbin/dropbear ]; then
            rm -f "$TARGET_DIR/usr/bin/$tool"
        fi
    done
    rm -rf "$TARGET_DIR/root/.ssh"
    echo "ssh: off — the image was built without SSH_AUTHORIZED_KEYS: there is no ssh server in it" >"$ssh_txt"
    echo "post-build: ssh off (no SSH_AUTHORIZED_KEYS): dropbear taken out of the image" >&2
else
    [ -x "$TARGET_DIR/usr/sbin/dropbear" ] || fail "SSH_AUTHORIZED_KEYS is set, but dropbear is not in the image"
    command -v ssh-keygen >/dev/null || fail "ssh-keygen is missing (ci/build-image.sh installs openssh-client)"
    tmp="$(mktemp -d)"
    trap 'rm -rf "$tmp"' EXIT
    fingerprints=()
    n=0
    while IFS= read -r key; do
        n=$((n + 1))
        case "$key" in
            *PRIVATE\ KEY*) fail "SSH_AUTHORIZED_KEYS line $n holds a PRIVATE key: only public keys go there" ;;
        esac
        printf '%s\n' "$key" >"$tmp/key"
        fingerprint="$(ssh-keygen -l -E sha256 -f "$tmp/key" 2>/dev/null)" ||
            fail "SSH_AUTHORIZED_KEYS line $n is not an authorized_keys line ssh-keygen can read (line not shown)"
        fingerprints+=("$fingerprint")
    done <<<"$keys"
    install -d -m 0700 "$TARGET_DIR/root/.ssh"
    (
        umask 077
        printf '%s\n' "$keys" >"$TARGET_DIR/root/.ssh/authorized_keys"
    )
    chmod 0600 "$TARGET_DIR/root/.ssh/authorized_keys"
    chmod 0700 "$TARGET_DIR/root"
    mkdir -p "$TARGET_DIR/etc/default"
    {
        echo "# Written by 4_Firmware/image/br2-external/board/zero2w/post-build.sh: no password login"
        echo "# (-s; password authentication is not compiled in either). S50dropbear adds -R: the"
        echo "# host key is made on the card at the first connection."
        echo 'DROPBEAR_ARGS="-s"'
    } >"$TARGET_DIR/etc/default/dropbear"
    {
        echo "ssh: on — root, by key only (no password login), ${#fingerprints[@]} authorized key(s):"
        for fingerprint in "${fingerprints[@]}"; do
            echo "  $fingerprint"
        done
    } >"$ssh_txt"
    echo "post-build: ssh on, ${#fingerprints[@]} authorized key(s):" >&2
    printf '  %s\n' "${fingerprints[@]}" >&2
fi

# 3. The build's record in the measurement image.
hostname="$(cat "$TARGET_DIR/etc/hostname")"
if [ "$IMAGE_NAME" = cyclops-bench ]; then
    {
        echo "image: Cyclops measurement image for the Raspberry Pi Zero 2 W, 64-bit (Buildroot $CYCLOPS_BUILDROOT)"
        echo "commit: $CYCLOPS_COMMIT"
        echo "rustc: $CYCLOPS_RUSTC"
        echo "hostname: $hostname (http://$hostname.local/)"
        cat "$ssh_txt"
    } >"$TARGET_DIR/etc/cyclops-bench/build.txt"
fi

# 4. No login on a serial port: the only getty is on tty1 (HDMI), as BR2_TARGET_GENERIC_GETTY_PORT
# says, and the kernel's console is tty1 only (board/zero2w/cmdline.txt).
if grep -nE '^[^#]*(ttyAMA|ttyS|serial)' "$TARGET_DIR/etc/inittab" >&2; then
    fail "/etc/inittab starts something on a serial port"
fi
grep -qE '^tty1::respawn:.*getty' "$TARGET_DIR/etc/inittab" ||
    fail "/etc/inittab has no getty on tty1, the HDMI console"
