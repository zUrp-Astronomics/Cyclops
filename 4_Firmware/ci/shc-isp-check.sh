#!/usr/bin/env bash
# SOURCE: cyclops — 4_Firmware/ci/shc-isp-check.sh, plays the loading of the ISP at boot of the hand controller's image on a PC, against stubs
# AUTHOR: engineer
# DATE: 2026-10-17 (#145)
# STATUS: active
#
#   bash 4_Firmware/ci/shc-isp-check.sh [S20ISP] [-- SHELL...]
#
# Plays S20isp, the init script of the hand controller's image that loads the SoC's ISP at boot
# (image/br2-external/board/zero2w-shc/overlay/etc/init.d/S20isp, or the copy given, the image's at
# its build), with stubs for modprobe and logger, and checks what the camera relies on:
#   1. `start` loads bcm2835-isp, by name, and nothing else;
#   2. the module loaded and the ISP's node present: logged (tag `isp`), OK, exit 0;
#   3. the module loaded but the node missing after the wait: logged, FAIL, exit 1;
#   4. modprobe failing: logged with its message, FAIL, exit 1 — the failure is seen;
#   5. `stop` unloads nothing.
#
# SHELL: what runs S20isp, `sh` by default; the image's build gives the image's own BusyBox under
# qemu-user. The stubs are host scripts: a program run under qemu-user starts them through the
# host's kernel. Used by ci/shc.sh (CI / shc, bash and BusyBox's ash, beside
# shc-run-check.sh) and ci/image-shc.sh (the image's copy, under its BusyBox). Prints one line per
# check; exits 1 on the first failure.

set -euo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
S20ISP="$HERE/../image/br2-external/board/zero2w-shc/overlay/etc/init.d/S20isp"
if [ $# -gt 0 ] && [ "$1" != -- ]; then S20ISP="$1"; shift; fi
[ $# -gt 0 ] && [ "$1" = -- ] && shift
RUN_SHELL=("$@")
[ ${#RUN_SHELL[@]} -gt 0 ] || RUN_SHELL=(sh)

fail() {
    echo "shc-isp-check: $*" >&2
    exit 1
}
[ -r "$S20ISP" ] || fail "no S20isp at $S20ISP"

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
mkdir -p "$work/bin"

# The stubs. logger: `-t TAG MESSAGE...`. modprobe: records its arguments; fails, with a message,
# when $work/modprobe-fails exists.
cat >"$work/bin/logger" <<EOF
#!/bin/sh
[ "\$1" = -t ] || exit 2
tag="\$2"; shift 2
echo "\$tag: \$*" >>"$work/journal"
EOF
cat >"$work/bin/modprobe" <<EOF
#!/bin/sh
echo "modprobe \$*" >>"$work/calls"
if [ -e "$work/modprobe-fails" ]; then
    echo "modprobe: module \$1 not found in modules.dep" >&2
    exit 1
fi
EOF
chmod +x "$work/bin/logger" "$work/bin/modprobe"

status=0
play() { # ACTION ISP_DEVICE: runs S20isp ACTION; its output in $work/out, its status in $status
    rm -f "$work/journal" "$work/calls"
    status=0
    env PATH="$work/bin:$PATH" MODPROBE="$work/bin/modprobe" LOGGER="$work/bin/logger" \
        ISP_DEVICE="$2" ISP_WAIT=1 "${RUN_SHELL[@]}" "$S20ISP" "$1" </dev/null >"$work/out" 2>&1 || status=$?
    touch "$work/journal" "$work/calls"
}
journal() { paste -sd '|' "$work/journal"; }

# The module loads, the node is there (/dev/null stands for it: a character device).
play start /dev/null
[ "$(cat "$work/calls")" = "modprobe bcm2835-isp" ] ||
    fail "start does not load bcm2835-isp alone, by name: $(paste -sd '|' "$work/calls")"
echo "S20isp: start loads bcm2835-isp, by name"
grep -qx "isp: bcm2835-isp loaded, /dev/null present" "$work/journal" ||
    fail "the load is not logged: $(journal)"
[ "$status" = 0 ] && grep -q 'OK$' "$work/out" || fail "a load is not OK, exit 0 (status $status): $(cat "$work/out")"
echo "S20isp: the module loaded and the ISP's node present: logged (tag isp), OK"

# The module loads, the node does not appear.
play start "$work/no-video13"
grep -qx "isp: bcm2835-isp loaded, but $work/no-video13 missing after 1 s; libcamera may see no camera" "$work/journal" ||
    fail "a missing node is not logged: $(journal)"
[ "$status" = 1 ] && grep -q 'FAIL$' "$work/out" || fail "a missing node is not FAIL, exit 1 (status $status): $(cat "$work/out")"
echo "S20isp: the ISP's node missing after the wait: logged, FAIL, exit 1"

# modprobe fails.
touch "$work/modprobe-fails"
play start /dev/null
rm -f "$work/modprobe-fails"
grep -qx "isp: modprobe bcm2835-isp failed: modprobe: module bcm2835-isp not found in modules.dep; libcamera will see no camera" "$work/journal" ||
    fail "modprobe's failure is not logged with its message: $(journal)"
[ "$status" = 1 ] && grep -q 'FAIL$' "$work/out" || fail "modprobe's failure is not FAIL, exit 1 (status $status): $(cat "$work/out")"
echo "S20isp: modprobe failing: logged with its message, FAIL, exit 1"

# stop.
play stop /dev/null
[ "$status" = 0 ] && [ ! -s "$work/calls" ] || fail "stop does something (status $status): $(paste -sd '|' "$work/calls")"
echo "S20isp: stop unloads nothing"
echo "shc-isp-check: all passed (shell: ${RUN_SHELL[*]})"
