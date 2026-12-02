#!/usr/bin/env bash
# SOURCE: cyclops — 4_Firmware/ci/shc-uart-check.sh, the hand controller's image: the mount's UART carries the hand controller only
# AUTHOR: engineer
# DATE: 2026-10-16 (#112)
# STATUS: active
#
#   bash 4_Firmware/ci/shc-uart-check.sh TARGET [RECORD]
#   bash 4_Firmware/ci/shc-uart-check.sh --self-test [TARGET]
#
# The check of the hand controller's image (ci/image-shc.sh, `build-image.sh shc`) that nothing
# that configures or starts something in the image can put anything but the hand controller on
# the mount's UART. In the target directory TARGET (the image's root filesystem), among the files
# of /etc and /usr/lib/cyclops-shc, the only ones that name a serial port (ttyAMA*, ttyS<n>,
# /dev/serial*) on a line that is not a comment are:
#   - /usr/lib/cyclops-shc/shc-run, which starts the hand controller on it — and it must name it;
#   - the record /etc/RECORD/build.txt (RECORD: cyclops-shc by default), written by
#     board/zero2w-shc/post-build.sh: it tells the human, on the card, on which port and at what
#     speed the hand controller speaks (`cat /etc/cyclops-shc/build.txt`). It only describes, and
#     the check holds it to that: a regular file, not a link, not executable, and named by no
#     other file of /etc or /usr/lib/cyclops-shc — nothing runs it, sources it or reads it to
#     start something. A record that does any of it fails the check like any other file.
# Any other file that names a serial port — an init script, a default file, an inittab line, a
# file of the record's directory other than build.txt — fails it.
# (#109 had the record fail the check: the two were written together and contradicted each other;
# #112 kept the record's port, for the human, and made the check tell a description from a
# configuration.)
#
# Prints one line saying what it found; exits 1, saying why, when the check fails.
#
# --self-test plays the check on copies of /etc and /usr/lib/cyclops-shc: of TARGET when given
# (the image's, at its build), else of the board's overlays (image/br2-external/board/zero2w/
# and zero2w-shc/) with a record as post-build.sh writes it. The copy as it is must pass; each of
# the cases below, added to it, must fail. Played by ci/shc.sh (CI / shc) on the
# overlays.

set -euo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
SERIAL_RE='^[^#]*(ttyAMA|ttyS[0-9]|/dev/serial)'

fail() {
    echo "shc-uart-check: $*" >&2
    exit 1
}

# check TARGET RECORD: the check itself; prints its line, or says why and returns 1.
check() {
    local target="$1" record="$2" named record_file readers
    [ -d "$target/etc" ] || { echo "shc-uart-check: no /etc in $target" >&2; return 1; }
    record_file="etc/$record/build.txt"
    named="$(cd "$target" && grep -rlE "$SERIAL_RE" etc usr/lib/cyclops-shc 2>/dev/null | sort | paste -sd ' ')" || true
    local others=() file has_shc_run=0 has_record=0
    for file in $named; do
        case "$file" in
            usr/lib/cyclops-shc/shc-run) has_shc_run=1 ;;
            "$record_file") has_record=1 ;;
            *) others+=("$file") ;;
        esac
    done
    if [ ${#others[@]} -gt 0 ]; then
        echo "shc-uart-check: files of the image that would configure or start something name a serial port: ${others[*]} (only shc-run may, and the record $record_file describes it)" >&2
        return 1
    fi
    if [ "$has_shc_run" = 0 ]; then
        echo "shc-uart-check: /usr/lib/cyclops-shc/shc-run does not name the mount's serial port: the hand controller is not on it" >&2
        return 1
    fi
    # The record, whether it names the port or not: a description, or it fails (a link is not
    # followed by grep -r, so it is refused whatever it points to).
    if [ -L "$target/$record_file" ] || { [ -e "$target/$record_file" ] && [ ! -f "$target/$record_file" ]; }; then
        echo "shc-uart-check: the record /$record_file is not a regular file: a record only describes" >&2
        return 1
    fi
    if [ -e "$target/$record_file" ]; then
        if [ -n "$(find "$target/$record_file" -perm /111)" ]; then
            echo "shc-uart-check: the record /$record_file is executable: a record only describes" >&2
            return 1
        fi
        readers="$(cd "$target" && grep -rlE "^[^#]*$record/build\\.txt" etc usr/lib/cyclops-shc 2>/dev/null |
            grep -vxF "$record_file" | sort | paste -sd ' ')" || true
        if [ -n "$readers" ]; then
            echo "shc-uart-check: the record /$record_file is named by $readers: a record is read by the human, not by the image" >&2
            return 1
        fi
    fi
    if [ "$has_record" = 1 ]; then
        echo "UART: named by shc-run, which starts the hand controller on it, and described by the record /$record_file (a plain file nothing in the image reads); no other file of /etc or /usr/lib/cyclops-shc names a serial port"
    else
        echo "UART: named by shc-run alone, which starts the hand controller on it; no other file of /etc or /usr/lib/cyclops-shc names a serial port"
    fi
}

self_test() {
    local base="${1:-}" fresh out case_name
    work="$(mktemp -d)"
    trap 'rm -rf "$work"' EXIT
    fresh="$work/fresh"
    mkdir -p "$fresh"
    if [ -n "$base" ]; then
        [ -d "$base/etc" ] && [ -d "$base/usr/lib/cyclops-shc" ] || fail "no /etc or /usr/lib/cyclops-shc in $base"
        mkdir -p "$fresh/usr/lib"
        cp -a "$base/etc" "$fresh/etc"
        cp -a "$base/usr/lib/cyclops-shc" "$fresh/usr/lib/cyclops-shc"
        echo "self-test on a copy of $base's /etc and /usr/lib/cyclops-shc"
    else
        local board="$HERE/../image/br2-external/board"
        cp -a "$board/zero2w/overlay/." "$board/zero2w-shc/overlay/." "$fresh/"
        mkdir -p "$fresh/etc/cyclops-shc"
        # As Buildroot's skeleton has it (the getty on tty1, BR2_TARGET_GENERIC_GETTY_PORT).
        printf '%s\n' '::sysinit:/etc/init.d/rcS' 'tty1::respawn:/sbin/getty -L tty1 0 vt100 # GENERIC_SERIAL' >"$fresh/etc/inittab"
        # As board/zero2w-shc/post-build.sh writes it.
        printf '%s\n' 'commit: 0000000' \
            'mount: /dev/ttyAMA0 at 57600 bauds, 8N1 (config.txt: dtoverlay=disable-bt), started by /etc/init.d/S35shc, /usr/lib/cyclops-shc/shc-run' \
            'ssh: off' >"$fresh/etc/cyclops-shc/build.txt"
        printf '%s\n' 'ssh: off' >"$fresh/etc/cyclops-shc/ssh.txt"
        echo "self-test on the board's overlays, with a record as post-build.sh writes it"
    fi

    out="$(check "$fresh" cyclops-shc 2>&1)" || fail "the image's files as they are fail the check: $out"
    echo "pass   as it is: $out"

    # Each case: a name, then a shell snippet run in a fresh copy ($t), which must make it fail.
    local cases=(
        "a getty on the UART in /etc/inittab" \
        'echo "ttyAMA0::respawn:/sbin/getty -L ttyAMA0 115200 vt100" >>"$t/etc/inittab"'
        "an init script that starts something else on /dev/ttyAMA0" \
        'printf "#!/bin/sh\nexec /usr/bin/other --port /dev/ttyAMA0\n" >"$t/etc/init.d/S36other"; chmod +x "$t/etc/init.d/S36other"'
        "a default file that sets a port (/dev/ttyS0)" \
        'mkdir -p "$t/etc/default"; echo "MOUNT_PORT=/dev/ttyS0" >"$t/etc/default/shc"'
        "a configuration through /dev/serial0" \
        'echo "device /dev/serial0" >"$t/etc/other.conf"'
        "a configuration file in the record's directory" \
        'echo "port=/dev/ttyAMA0" >"$t/etc/cyclops-shc/mount.conf"'
        "another file of /usr/lib/cyclops-shc" \
        'printf "#!/bin/sh\nstty -F /dev/ttyAMA0 9600\n" >"$t/usr/lib/cyclops-shc/other"'
        "the record executable" \
        'chmod +x "$t/etc/cyclops-shc/build.txt"'
        "the record a link" \
        'mv "$t/etc/cyclops-shc/build.txt" "$t/build.real"; ln -s ../../build.real "$t/etc/cyclops-shc/build.txt"'
        "the record sourced by an init script" \
        'printf "#!/bin/sh\n. /etc/cyclops-shc/build.txt\n" >"$t/etc/init.d/S36record"'
        "shc-run no longer on the mount's port" \
        'sed -i "s#/dev/ttyAMA0#/dev/null#g" "$t/usr/lib/cyclops-shc/shc-run"'
    )
    local i t snippet
    for ((i = 0; i < ${#cases[@]}; i += 2)); do
        case_name="${cases[i]}"
        snippet="${cases[i + 1]}"
        t="$work/case$i"
        cp -a "$fresh" "$t"
        eval "$snippet"
        if out="$(check "$t" cyclops-shc 2>&1)"; then
            fail "the check passes $case_name: $out"
        fi
        echo "fails  $case_name: ${out#shc-uart-check: }"
    done
    echo "shc-uart-check self-test: passed"
}

if [ "${1:-}" = --self-test ]; then
    self_test "${2:-}"
else
    [ $# -ge 1 ] || fail "usage: shc-uart-check.sh TARGET [RECORD] | --self-test [TARGET]"
    check "$1" "${2:-cyclops-shc}"
fi
