#!/usr/bin/env bash
# SOURCE: cyclops — 4_Firmware/image/br2-external/package/camview-bench/check.sh
# AUTHOR: engineer
# DATE: 2026-10-17 (#151)
# STATUS: active — a bench tool, throwaway (its anchors: 4_Firmware/camview-bench/src/main.rs)
#
#   bash check.sh                     the package's scripts, under the host's sh
#   bash check.sh --image TARGET QEMU  the image's (TARGET, the root filesystem built), under its
#                                      BusyBox run by QEMU (qemu-aarch64-static), and its program
#
# Plays the start-up of the live camera view on a PC, against stubs, and checks:
#   1. `S60camview-bench stop` frees the camera: it stops the supervisor (start-stop-daemon -K on
#      its pidfile) and the program (killall camview-bench), and kills the cam writing into the
#      frames directory — and only it: a cam writing elsewhere is left — then says OK;
#   2. `S60camview-bench start` starts /usr/lib/camview-bench/camview-run in the background, with
#      its pidfile;
#   3. camview-run runs the program with CAMVIEW_ARGS of the defaults file, its output to syslog
#      (tag camview-bench), and starts it again when it ends, the status logged (tag camview-run);
#   4. with --image: the image's /usr/bin/camview-bench, under QEMU, takes the image's defaults
#      (--check: port 808, cam's arguments with --metadata, the script bounding the sensor to
#      1 frame/s, the auto-exposure off; the resolution on the image's imx296-16mm database, which
#      is there with its record, at 17.84°; the frames saved to /data/camview above 100 MB; the
#      clock set from the browser), and, run on a port of 127.0.0.1 against a fake cam (a host
#      script writing small frames), serves the page, a status with a frame, the view as a BMP,
#      and saves the frame shown as a .cyraw with its sidecar.
#
# With --image, the scripts run under the image's BusyBox and their tr and sleep are its applets.
# Prints one line per check; exits 1 on the first failure.

set -euo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
S60="$HERE/S60camview-bench"
RUN="$HERE/camview-run"
DEFAULTS="$HERE/camview-bench.default"
RUN_SHELL=(sh)
TARGET=""
if [ "${1:-}" = --image ]; then
    [ $# -eq 3 ] || { echo "usage: check.sh [--image TARGET QEMU]" >&2; exit 2; }
    TARGET="$2" QEMU="$3"
    S60="$TARGET/etc/init.d/S60camview-bench"
    RUN="$TARGET/usr/lib/camview-bench/camview-run"
    DEFAULTS="$TARGET/etc/default/camview-bench"
    RUN_SHELL=("$QEMU" -L "$TARGET" "$TARGET/bin/busybox" sh)
    APPLETS="$QEMU -L $TARGET $TARGET/bin/busybox"
fi

fail() {
    echo "camview-bench check: $*" >&2
    exit 1
}
for file in "$S60" "$RUN" "$DEFAULTS"; do
    [ -r "$file" ] || fail "no $file"
done

work="$(mktemp -d)"
cams=()
cleanup() {
    for pid in "${cams[@]}"; do kill -9 "$pid" 2>/dev/null || true; done
    rm -rf "$work"
}
trap cleanup EXIT
mkdir -p "$work/bin" "$work/frames"
# The processes, read through a link outside the image: under qemu-user -L, /proc is the image's
# own, empty, directory.
ln -s /proc "$work/proc"

# The stubs: start-stop-daemon and killall record their arguments.
for stub in start-stop-daemon killall; do
    cat >"$work/bin/$stub" <<EOF
#!/bin/sh
echo "$stub \$*" >>"$work/calls"
EOF
    chmod +x "$work/bin/$stub"
done
# The image's applets, when given.
if [ -n "${APPLETS:-}" ]; then
    for applet in tr sleep; do
        printf '#!/bin/sh\nexec %s %s "$@"\n' "$APPLETS" "$applet" >"$work/bin/$applet"
        chmod +x "$work/bin/$applet"
    done
fi

# 1. stop: two fake cams, one writing into the frames directory, the other elsewhere.
sh -c 'while :; do sleep 1; done' /usr/bin/cam --camera=1 --capture "--file=$work/frames/frame-#.bin" &
ours=$!
disown "$ours"
cams+=("$ours")
sh -c 'while :; do sleep 1; done' /usr/bin/cam --camera=1 --capture "--file=$work/elsewhere/frame-#.bin" &
other=$!
disown "$other"
cams+=("$other")
sleep 0.3
out="$(PATH="$work/bin:$PATH" PIDFILE="$work/pid" FRAMES_DIR="$work/frames" PROC="$work/proc" "${RUN_SHELL[@]}" "$S60" stop 2>&1)" ||
    fail "stop failed: $out"
grep -qx 'Stopping the live camera view: OK' <<<"$out" || fail "stop does not say OK: $out"
# (A process killed stays a zombie until this script reaps it: alive is a state other than Z.)
alive() { [ -r "/proc/$1/stat" ] && [ "$(sed 's/.*) \(.\).*/\1/' "/proc/$1/stat")" != Z ]; }
! alive "$ours" || fail "stop left the cam writing into the frames directory: the camera is not free"
alive "$other" || fail "stop killed a cam writing elsewhere"
grep -qx "start-stop-daemon -K -q -p $work/pid" "$work/calls" || fail "stop does not stop the supervisor: $(cat "$work/calls")"
grep -qx 'killall camview-bench' "$work/calls" || fail "stop does not stop the program: $(cat "$work/calls")"
echo "S60camview-bench stop: the supervisor, the program, and the cam of its frames directory stopped (not another); OK"

# 2. start.
: >"$work/calls"
out="$(PATH="$work/bin:$PATH" PIDFILE="$work/pid" FRAMES_DIR="$work/frames" PROC="$work/proc" "${RUN_SHELL[@]}" "$S60" start 2>&1)" ||
    fail "start failed: $out"
grep -qx "start-stop-daemon -S -q -b -m -p $work/pid -x /usr/lib/camview-bench/camview-run" "$work/calls" ||
    fail "start does not start camview-run in the background: $(cat "$work/calls")"
echo "S60camview-bench start: /usr/lib/camview-bench/camview-run in the background, with its pidfile"

# 3. camview-run, with a program that ends at once.
cat >"$work/bin/program" <<EOF
#!/bin/sh
echo "\$*" >>"$work/program-args"
echo "a line of the program"
exit 3
EOF
cat >"$work/bin/logger" <<EOF
#!/bin/sh
[ "\$1" = -t ] || exit 2
tag="\$2"; shift 2
if [ \$# -gt 0 ]; then echo "\$tag: \$*" >>"$work/journal"; else while IFS= read -r line; do echo "\$tag: \$line" >>"$work/journal"; done; fi
EOF
chmod +x "$work/bin/program" "$work/bin/logger"
PATH="$work/bin:$PATH" PROGRAM="$work/bin/program" DEFAULTS="$DEFAULTS" LOGGER="$work/bin/logger" RESTART_SECONDS=1 \
    "${RUN_SHELL[@]}" "$RUN" &
run=$!
disown "$run"
cams+=("$run")
for _ in $(seq 1 100); do
    ends="$(grep -c 'started again' "$work/journal" 2>/dev/null || true)"
    [ "${ends:-0}" -ge 2 ] && break
    sleep 0.1
done
kill -9 "$run" 2>/dev/null || true
args="$(sed -n 's/^CAMVIEW_ARGS="\(.*\)"$/\1/p' "$DEFAULTS")"
[ -n "$args" ] || fail "$DEFAULTS sets no CAMVIEW_ARGS"
[ "$(head -n 1 "$work/program-args")" = "$args" ] || fail "camview-run gave the program '$(head -n 1 "$work/program-args")', not '$args'"
grep -qx 'camview-bench: a line of the program' "$work/journal" || fail "the program's output is not in the journal: $(cat "$work/journal")"
grep -qx "camview-run: $work/bin/program ended with status 3, started again in 1 s" "$work/journal" ||
    fail "camview-run does not log the program's end: $(cat "$work/journal")"
[ "$(grep -c '^camview-run: starting' "$work/journal")" -ge 2 ] || fail "camview-run did not start the program again: $(cat "$work/journal")"
echo "camview-run: the program run with '$args', its output to syslog (tag camview-bench), started again after its end (status logged, tag camview-run)"

# 4. The image's program, under QEMU.
[ -n "$TARGET" ] || exit 0
program="$TARGET/usr/bin/camview-bench"
[ -x "$program" ] || fail "no /usr/bin/camview-bench in the image"
[ -x "$TARGET/usr/bin/cam" ] || fail "no /usr/bin/cam in the image: the live view has nothing to run"
# shellcheck disable=SC2086
printed="$("$QEMU" -L "$TARGET" "$program" $args --check 2>&1)" ||
    fail "the image's camview-bench refuses the image's defaults ($args): $printed"
for want in "listen 0.0.0.0:808" \
    "cam /usr/bin/cam --camera=1 --capture --metadata --stream=role=raw,width=1456,height=1088,pixelformat=R10_CSI2P --script=/dev/shm/camview-bench/script.yaml --file=/dev/shm/camview-bench/frame-#.bin" \
    "exposure_us 30000" "gain 3.55" "      AeEnable: false" "      ExposureTimeMode: 1" "      AnalogueGainMode: 1" \
    "      FrameDurationLimits: [1000000, 1000000]" \
    "solve /usr/share/cyclops/db/imx296-16mm.t3db fov 17.84 threads 1" \
    "save /data/camview floor_mb 100" "site /data/camview/site.txt" "set_clock true"; do
    grep -qxF -- "$want" <<<"$printed" || fail "the image's camview-bench --check does not say '$want': $printed"
done
for db in /usr/share/cyclops/db/imx296-16mm.t3db /usr/share/cyclops/db/imx296-16mm.record; do
    [ -s "$TARGET$db" ] || fail "the image has no $db: the live view's resolution has no database"
done
echo "camview-bench under qemu, the image's defaults: port 808, cam on the IMX296's raw mode with its metadata, the sensor bounded to 1 frame/s, the auto-exposure off, 30000 µs, gain 3.55; solved on imx296-16mm (in the image) at 17.84°; saved to /data/camview above 100 MB; the clock set from the browser"

# Run on a port of 127.0.0.1, against a fake cam writing 64 x 48 frames (R10_CSI2P, 3840 bytes).
cat >"$work/fake-cam" <<'CAM'
#!/bin/sh
for a in "$@"; do case "$a" in --file=*) file="${a#--file=}" ;; esac; done
n=0
while :; do
    head -c 3840 /dev/zero >"$(printf '%s' "$file" | sed "s/#/cam0-stream0-$(printf %06d "$n")/")"
    n=$((n + 1))
    sleep 0.5
done
CAM
chmod +x "$work/fake-cam"
live="$work/live"
kill_live() {
    local cmdline pid
    for cmdline in /proc/[0-9]*/cmdline; do
        pid="${cmdline#/proc/}" pid="${pid%/cmdline}"
        if tr '\0' ' ' <"$cmdline" 2>/dev/null | grep -qF -- "--file=$live/"; then kill -9 "$pid" 2>/dev/null || true; fi
    done
}
trap 'kill_live; cleanup' EXIT
"$QEMU" -L "$TARGET" "$program" --listen 127.0.0.1:0 --cam "$work/fake-cam" \
    --stream role=raw,width=64,height=48,pixelformat=R10_CSI2P --frames-dir "$live" \
    --save-dir "$work/saved" 2>"$work/program.log" &
served=$!
disown "$served"
cams+=("$served")
port=""
for _ in $(seq 1 100); do
    port="$(sed -n 's/^listening on 127\.0\.0\.1:\([0-9][0-9]*\)$/\1/p' "$work/program.log")"
    [ -n "$port" ] && break
    sleep 0.1
done
[ -n "$port" ] || fail "the image's camview-bench, under qemu, does not listen: $(cat "$work/program.log")"
ask() {
    exec 3<>"/dev/tcp/127.0.0.1/$port"
    printf '%s %s HTTP/1.1\r\nHost: check\r\n\r\n' "$1" "$2" >&3
    cat <&3
    exec 3<&-
}
get() { ask GET "$1"; }
status=""
for _ in $(seq 1 60); do
    status="$(get /status.json | tail -n 1)"
    grep -qE '"frame":[0-9]+,' <<<"$status" && break
    sleep 0.5
done
grep -qE '"frame":[0-9]+,' <<<"$status" ||
    fail "the image's camview-bench, under qemu, read no frame of the fake cam in 30 s: $status; $(cat "$work/program.log")"
get / | grep -qF '<title>camview-bench</title>' || fail "the image's camview-bench does not serve its page"
get /full.bmp >"$work/full.bmp"
head -n 4 "$work/full.bmp" | grep -qF 'Content-Type: image/bmp' && grep -qF 'Content-Length: 1846' "$work/full.bmp" ||
    fail "the image's camview-bench does not serve the full view as a BMP of 32 x 24"
saved="$(ask POST /save | tail -n 1)"
name="${saved#saved }"
[ "$name" != "$saved" ] && [ -s "$work/saved/$name" ] && [ -s "$work/saved/${name%.cyraw}.txt" ] ||
    fail "the image's camview-bench does not save the frame shown: $saved; $(ls "$work/saved" 2>&1)"
head -n 1 "$work/saved/$name" | grep -qx 'CYCLOPS-RAW 1' || fail "$name is not a .cyraw"
echo "camview-bench under qemu, on 127.0.0.1:$port against a fake cam: the page, the status with frame $(sed -n 's/.*"frame":\([0-9]*\),.*/\1/p' <<<"$status"), the full view as a BMP, the frame saved ($name and its sidecar)"
