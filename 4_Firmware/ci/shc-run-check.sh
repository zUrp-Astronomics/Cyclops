#!/usr/bin/env bash
# SOURCE: cyclops — 4_Firmware/ci/shc-run-check.sh, plays the hand controller's start-up on a PC, against stubs
# AUTHOR: engineer
# DATE: 2026-10-16 (#109)
# STATUS: active
#
#   bash 4_Firmware/ci/shc-run-check.sh [SHC_RUN [S35SHC]] [-- SHELL...]
#
# Plays shc-run, the supervisor of TeenAstro's hand controller in the hand controller's image
# (image/br2-external/board/zero2w-shc/overlay/usr/lib/cyclops-shc/shc-run, or the copy given, the
# image's at its build), with stubs for the program, modprobe and logger, and checks what the
# image relies on:
#   1. spidev is loaded, by name, before the program starts;
#   2. the HAT's devices are waited for, and their absence logged after the wait, the program
#      started all the same;
#   3. the program runs on /dev/ttyAMA0 (the default, not given here) with its EEPROM in the
#      directory given, created if missing;
#   4. its output and errors go to the logger, tagged `shc`; the supervisor's own lines `shc-run`;
#   5. when it ends — status 75 (it could not restart itself), a crash — it is logged with its
#      status and started again, each time;
# and checks S35shc (the image's /etc/init.d/S35shc, or the copy given): shc-run started in the
# background with a pidfile, and stopped with the program.
#
# SHELL: what runs shc-run, `sh` by default — it needs `set -o pipefail` (BusyBox's ash and bash
# have it); the image's build gives the image's own BusyBox under qemu-user. The stubs are host
# scripts: a program run under qemu-user starts them through the host's kernel.
# Used by ci/shc.sh (CI / shc, bash) and ci/image-shc.sh (the image's copies, under
# its BusyBox). Prints one line per check; exits 1 on the first failure.

set -euo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
BOARD="$HERE/../image/br2-external/board/zero2w-shc/overlay"
SHC_RUN="$BOARD/usr/lib/cyclops-shc/shc-run"
S35SHC="$BOARD/etc/init.d/S35shc"
if [ $# -gt 0 ] && [ "$1" != -- ]; then SHC_RUN="$1"; shift; fi
if [ $# -gt 0 ] && [ "$1" != -- ]; then S35SHC="$1"; shift; fi
[ $# -gt 0 ] && [ "$1" = -- ] && shift
RUN_SHELL=("$@")
[ ${#RUN_SHELL[@]} -gt 0 ] || RUN_SHELL=(sh)

fail() {
    echo "shc-run-check: $*" >&2
    exit 1
}
[ -r "$SHC_RUN" ] || fail "no shc-run at $SHC_RUN"
[ -r "$S35SHC" ] || fail "no S35shc at $S35SHC"

work="$(mktemp -d)"
pid=""
cleanup() {
    if [ -n "$pid" ]; then
        kill -- -"$pid" 2>/dev/null || kill "$pid" 2>/dev/null || true
        wait "$pid" 2>/dev/null || true
    fi
    rm -rf "$work"
}
trap cleanup EXIT
mkdir -p "$work/bin"

# The stubs. logger: `-t TAG MESSAGE...`, or `-t TAG` and the lines of its input.
cat >"$work/bin/logger" <<EOF
#!/bin/sh
[ "\$1" = -t ] || exit 2
tag="\$2"; shift 2
if [ \$# -gt 0 ]; then echo "\$tag: \$*" >>"$work/journal"; else while IFS= read -r l; do echo "\$tag: \$l" >>"$work/journal"; done; fi
EOF
cat >"$work/bin/modprobe" <<EOF
#!/bin/sh
echo "modprobe \$*" >>"$work/calls"
EOF
# The program: run 1 ends with 75 (it could not restart itself), run 2 with 139 (a crash, as the
# shell reports it), run 3 runs until killed.
cat >"$work/bin/shc" <<EOF
#!/bin/sh
n=\$(( \$(cat "$work/runs" 2>/dev/null || echo 0) + 1 ))
echo "\$n" >"$work/runs"
echo "program \$*" >>"$work/calls"
echo "shc: run \$n on stdout"
echo "shc: run \$n on stderr" >&2
case "\$n" in
1) exit 75 ;;
2) exit 139 ;;
*) exec sleep 3600 ;;
esac
EOF
chmod +x "$work/bin/logger" "$work/bin/modprobe" "$work/bin/shc"

wait_for() { # FILE PATTERN SECONDS
    local i
    for i in $(seq 1 $((${3} * 10))); do
        grep -qE -- "$2" "$1" 2>/dev/null && return 0
        sleep 0.1
    done
    return 1
}

play() { # SPI_DEVICE GPIO_CHIP
    rm -f "$work/journal" "$work/calls" "$work/runs"
    rm -rf "$work/eeprom"
    env PATH="$work/bin:$PATH" PROGRAM="$work/bin/shc" MODPROBE="$work/bin/modprobe" LOGGER="$work/bin/logger" \
        EEPROM_DIR="$work/eeprom" SPI_DEVICE="$1" GPIO_CHIP="$2" DEVICE_WAIT=1 RESTART_SECONDS=0 \
        setsid "${RUN_SHELL[@]}" "$SHC_RUN" </dev/null >"$work/out" 2>&1 &
    pid=$!
    wait_for "$work/runs" '^3$' 30 || {
        cat "$work/out" "$work/journal" >&2 2>/dev/null || true
        fail "the program was not started three times"
    }
    sleep 0.3
    kill -- -"$pid" 2>/dev/null || kill "$pid" 2>/dev/null || true
    wait "$pid" 2>/dev/null || true
    pid=""
}

# Devices present (/dev/null stands for both: a character device).
play /dev/null /dev/null
first_call="$(sed -n 1p "$work/calls")"
[ "$first_call" = "modprobe spidev" ] || fail "spidev is not loaded first, by name: $(paste -sd '|' "$work/calls")"
echo "shc-run: spidev loaded by name before the program"
grep -qx "shc-run: /dev/null present" "$work/journal" || fail "the HAT's devices are not reported present"
[ "$(grep -c '^program ' "$work/calls")" = 3 ] || fail "the program did not run three times"
while IFS= read -r line; do
    [ "$line" = "program --serial /dev/ttyAMA0 --eeprom $work/eeprom/eeprom.bin" ] ||
        fail "the program is not run on /dev/ttyAMA0 with its EEPROM: $line"
done < <(grep '^program ' "$work/calls")
[ -d "$work/eeprom" ] || fail "the EEPROM's directory was not made"
echo "shc-run: the program on /dev/ttyAMA0 at its own rate, its EEPROM in the directory given (made)"
grep -qx 'shc: shc: run 1 on stdout' "$work/journal" && grep -qx 'shc: shc: run 1 on stderr' "$work/journal" ||
    fail "the program's output and errors do not reach the journal tagged shc"
echo "shc-run: the program's output and errors in the journal, tag shc"
grep -qE "^shc-run: .* ended with status 75, started again" "$work/journal" &&
    grep -qE "^shc-run: .* ended with status 139, started again" "$work/journal" ||
    fail "the program's end is not logged with its status: $(grep '^shc-run' "$work/journal" | paste -sd '|')"
[ "$(grep -c '^shc-run: starting ' "$work/journal")" = 3 ] || fail "the starts are not logged"
echo "shc-run: an end (75, 139) logged with its status, the program started again each time"

# Devices missing.
play "$work/no-spidev" "$work/no-gpiochip"
grep -qx "shc-run: $work/no-spidev missing after 1 s: the hand controller starts without it" "$work/journal" &&
    grep -qx "shc-run: $work/no-gpiochip missing after 1 s: the hand controller starts without it" "$work/journal" ||
    fail "missing devices are not logged: $(grep '^shc-run' "$work/journal" | paste -sd '|')"
echo "shc-run: the HAT's devices missing after the wait: logged, the program started all the same"

# S35shc.
grep -qE '^[[:space:]]*start-stop-daemon -S .*-b .*-m -p "\$PIDFILE" -x /usr/lib/cyclops-shc/shc-run' "$S35SHC" ||
    fail "S35shc does not start shc-run in the background with its pidfile"
grep -qE '^[[:space:]]*start-stop-daemon -K .*-p "\$PIDFILE"' "$S35SHC" &&
    grep -qE '^PROGRAM=shc_cyclops_teenastro$' "$S35SHC" && grep -qE '^[[:space:]]*killall "\$PROGRAM"' "$S35SHC" ||
    fail "S35shc does not stop shc-run and the program"
echo "S35shc: shc-run started in the background; stopped with the program"
echo "shc-run-check: all passed (shell: ${RUN_SHELL[*]})"
