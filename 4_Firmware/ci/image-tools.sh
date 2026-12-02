# SOURCE: cyclops — 4_Firmware/ci/image-tools.sh, the checks of what the product image carries from study E7 (#94)
# AUTHOR: engineer
# DATE: 2026-10-16 (the product image: 2026-10-16, #101)
# STATUS: active
#
# Sourced by ci/image-ost.sh, whose image_checks call tools_checks; runs in build-image.sh's
# shell, with its variables (target, images, br_make, fail). What only the product image carries
# (study E7 of the Cyclops workshop (Recalbox and Show-me webcam, 2026-10-16), § 9, C3, C6 and
# C7), checked here so that the measurement image, which carries none of it, is not failed by it;
# what the two images share (the wifi's country, `quiet`, the brcmfmac options) is checked by
# build-image.sh itself.
#
# - the wifi's regulatory database: /lib/firmware/regulatory.db and its signature, where the kernel
#   loads it from;
# - btop and its locale: /usr/bin/btop, aarch64, every library it needs in the image; the generated
#   locale archive; LANG=en_US.UTF-8, as /etc/profile.d/locale.sh exports it; then the image's
#   btop run under qemu-user, in the image's root filesystem, with that LANG and no option, then
#   with --debug only to read its log: it must get past its locale check (btop 1.4.7,
#   src/btop.cpp) to the next one, the terminal — "No tty detected!", since it runs without one —
#   having set the locale itself ("Using locale" in its debug log), not merely found LANG ("Failed
#   to set locale", the locale missing from the image) or nothing ("No UTF-8 locale detected!");
# - config.txt: boot_delay=0, and no initial_turbo.
#
# Sets tools_line, tools_btop_line and tools_boot_line, for BUILD-INFO.txt.

tools_checks() { # CONFIG_TXT: the image's config.txt, as the boot partition holds it
    local config_txt="$1" file lib interp lang qemu_bin home out rc
    echo "== the wifi's regulatory database, btop and its locale, the boot (#94)" >&2
    [ -s "$config_txt" ] || fail "no config.txt at $config_txt"

    # The regulatory database.
    for file in regulatory.db regulatory.db.p7s; do
        [ -s "$target/lib/firmware/$file" ] || fail "/lib/firmware/$file is not in the image (wireless-regdb)"
    done

    # btop: aarch64, its interpreter and libraries in the image.
    file="$target/usr/bin/btop"
    [ -f "$file" ] || fail "/usr/bin/btop is not in the image"
    file -b "$file" | grep -qF 'ARM aarch64' || fail "/usr/bin/btop is not aarch64: $(file -b "$file")"
    interp="$(readelf --program-headers "$file" | sed -n 's/.*Requesting program interpreter: \(.*\)]/\1/p')"
    [ -z "$interp" ] || [ -e "$target$interp" ] || fail "/usr/bin/btop's interpreter $interp is not in the image"
    for lib in $(readelf --dynamic "$file" | sed -n 's/.*(NEEDED).*\[\(.*\)\]/\1/p'); do
        [ -e "$target/lib/$lib" ] || [ -e "$target/usr/lib/$lib" ] ||
            fail "/usr/bin/btop needs $lib, which is not in the image"
    done

    # The locale: generated, and exported to login shells.
    [ -s "$target/usr/lib/locale/locale-archive" ] ||
        fail "no /usr/lib/locale/locale-archive in the image (BR2_GENERATE_LOCALE)"
    [ -s "$target/etc/profile.d/locale.sh" ] || fail "no /etc/profile.d/locale.sh in the image"
    lang="$(env -i sh -c '. "$1" && printf %s "${LANG:-}"' sh "$target/etc/profile.d/locale.sh")"
    [ "$lang" = en_US.UTF-8 ] || fail "/etc/profile.d/locale.sh exports LANG='$lang', not en_US.UTF-8"

    # The image's btop under qemu, with the login shell's LANG, nothing else from the build machine.
    qemu_bin="$(command -v qemu-aarch64-static)" || fail "qemu-aarch64-static is missing"
    home="$(mktemp -d)"
    rc=0
    out="$(env -i HOME="$home" LANG="$lang" "$qemu_bin" -L "$target" "$target/usr/bin/btop" </dev/null 2>&1)" || rc=$?
    grep -qF 'No tty detected!' <<<"$out" || {
        echo "$out" >&2
        fail "the image's btop, under qemu with LANG=$lang and no option, did not get past its locale check (exit $rc)"
    }
    if grep -F 'locale' "$home/.local/state/btop.log" >&2 2>/dev/null; then
        fail "the image's btop, under qemu with LANG=$lang, logged a locale problem"
    fi
    rm -rf "$home"
    home="$(mktemp -d)"
    env -i HOME="$home" LANG="$lang" "$qemu_bin" -L "$target" "$target/usr/bin/btop" --debug </dev/null >/dev/null 2>&1 || true
    grep -qF 'Using locale' "$home/.local/state/btop.log" 2>/dev/null || {
        cat "$home/.local/state/btop.log" >&2 2>/dev/null || true
        fail "the image's btop, under qemu with LANG=$lang, did not set the locale itself (en_US.UTF-8 not usable in the image)"
    }
    rm -rf "$home"
    tools_btop_line="btop $(br_make -s --no-print-directory printvars VARS=BTOP_VERSION | sed -n 's/^BTOP_VERSION=//p') (package/btop/, Buildroot master dbdf7d35): under qemu with LANG=$lang (/etc/profile.d/locale.sh) and no option, past its locale check to 'No tty detected!', the locale set by itself ('Using locale' in its debug log)"
    echo "$tools_btop_line" >&2

    # The boot.
    grep -qx 'boot_delay=0' "$config_txt" || fail "config.txt does not set boot_delay=0"
    if grep -nE '^[[:space:]]*initial_turbo' "$config_txt" >&2; then
        fail "config.txt sets initial_turbo: left out on purpose (it corrupted Show-me webcam's video stream)"
    fi
    tools_boot_line="config.txt boot_delay=0, no initial_turbo; cmdline.txt: $(cat "$images/rpi-firmware/cmdline.txt")"
    tools_line="wireless-regdb $(br_make -s --no-print-directory printvars VARS=WIRELESS_REGDB_VERSION | sed -n 's/^WIRELESS_REGDB_VERSION=//p') (/lib/firmware/regulatory.db)"
}
