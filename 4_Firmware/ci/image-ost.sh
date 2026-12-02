# The product image's steps of build-image.sh: `ost`, the product image, `cyclops`
# (4_Firmware/image/README.md, "The product image") — the transport of Cyclops on the bench's Pi
# (its files keep the name of the OST test image it was; OST, INDI and the driver left it, #334).
# At boot the supervisor starts the liaison, the only process on the board's UART (GPIO 14/15), the
# collector, which records the liaison's socket into /var/lib/cyclops-collector, and the ported hand
# controller on the OLED HAT, on the liaison's relay, each under a user of its own, their output to
# the journal; and the camera's stack: Raspberry Pi's libcamera at the tag the
# Cyclops binaries are built for, cyclops-capture and cyclops-solve built against it by the pinned
# rustc, the databases, GNU time. Defines the variables and functions build-image.sh expects (its
# header lists them); they run in build-image.sh's shell, with its variables. IMAGE_UART=mount:
# build-image.sh checks the UART of GPIO 14/15 is the mount's (dtoverlay=disable-bt), with no
# serial console and no getty on it.
#
# The camera's stack is ci/image-camera.sh's, shared with the hand controller's image (#124): its
# steps before the build (camera_prepare: the tag of libcamera, the pinned Rust, the databases),
# camera_before_build, its checks (camera_checks, rootfs_checks) and its lines of BUILD-INFO.txt
# (camera_build_info). cyclops-camera, cyclops-processes and shc-cyclops-teenastro have no
# version: they are rebuilt every time (image_before_build).
#
# The checks (image_checks), each failing the build:
# - what it carries: the supervisor, the liaison and the collector, aarch64, built by the pinned
#   rustc, their libraries in the image, the liaison and the collector printing their usage; the hand controller, aarch64, whose --print-config under qemu says the
#   relay's delays (4 000 ms for both), TeenAstro efe66bd and the HAT's devices; its build for the
#   fallback, /usr/bin/shc_cyclops_teenastro-serial, aarch64, upstream's delays (30 ms, 80 ms for
#   :GXAS#); util-linux's setpriv, and no other (no BusyBox applet first in PATH);
# - what it does not: OST (ostserver, its libraries, its web front, its start-up), INDI (indiserver,
#   any indi* program or libindi*, /usr/share/indi), nginx, Qt; nor the hand
#   controller's image's server, spy, bench view, nor the measurement image's program;
# - the start-up: /etc/init.d/S41cyclops after S01syslogd, S10mdev, S20isp (the hand controller's
#   image's own file) and S40network, before S41wifi; /usr/lib/cyclops/run; the supervisor's
#   configuration, /etc/cyclops/supervisor.json — the liaison on /dev/ttyAMA0 with its socket at its
#   contract's path, its relay on 127.0.0.1:4031 and its marks under /run, beating every second;
#   the collector on that socket, its directory /var/lib/cyclops-collector, its free-space floor,
#   beating every second; the hand controller on that relay, on no serial port; the liaison's
#   fallback, which stops it and that hand controller and starts the hand controller alone on
#   /dev/ttyAMA0 (shc-serial, the board's port's build, --serial); each through
#   /usr/lib/cyclops/run under its user;
# - the collector's directory durable (7_Docs/contrat-enregistrement.md, D1): resolved in the
#   image, its links followed, it is neither under /run, /tmp, /dev, /proc or /sys nor under a
#   mount point of /etc/fstab that is not the root filesystem's; S20isp played by the image's BusyBox under qemu (ci/shc-isp-check.sh);
# - one writer on the UART: in /etc and /usr/lib/cyclops, a serial port is named by the
#   supervisor's configuration, /etc/mdev.conf (its owner and its group) and the record (a
#   description) — by no other file; in the configuration, only by entries that can never live
#   together (a fallback stops one and starts the other: 7_Docs/contrat-superviseur.md § 7), and
#   the HAT's program the same; config.txt with no uart_2ndstage and no enable_uart;
# - the HAT: config.txt with dtparam=spi=on once and no overlay but disable-bt and imx296; the
#   kernel's SPI controller, spidev, the GPIO character device;
# - the devices' owners: /etc/mdev.conf's Cyclops lines, before Buildroot's rules, which follow
#   unchanged;
# - the hardware watchdog: the SoC's driver (bcm2835_wdt) in the kernel with the watchdog core and
#   its sysfs, without NOWAYOUT; the driver's default timeout, read in the kernel's source, the one
#   the supervisor's configuration names (no parameter on the kernel's command line moves it);
#   /dev/watchdog0 the supervisor's by /etc/mdev.conf (cyclops_devices);
# - the journal: /etc/default/syslogd bounds it, S01syslogd reads it, /var/log in RAM;
# - the camera's stack (camera_checks, ci/image-camera.sh); the regulatory database, btop, the boot
#   (tools_checks, ci/image-tools.sh, #94); the record /etc/cyclops/build.txt; the root filesystem's
#   room (rootfs_checks);
# - the users, in the root filesystem's image itself (rootfs.ext4, extracted by debugfs: Buildroot
#   makes the users and applies the permission table there, after the post-build scripts): each
#   process's user and its id, the groups and their members, the homes' owners and modes — the
#   collector's directory its own, 0750;
# - then the proof under qemu-user (ci/cyclops-image-check.py, its header says what it checks): on
#   that extracted tree, the image's syslogd, then its S41cyclops start — the supervisor and its
#   three processes each under its user, with their capabilities; the collector connected, beating,
#   its file holding the liaison's hello and the boot's identity; the liaison alone on the UART (a
#   pseudo-terminal nobody answers), its session `searching`, its socket open to its group alone,
#   its heartbeat and the processes' lines in the journal, its restart after a SIGKILL; the
#   fallback, the liaison killed until it does not hold: the hand controller of the relay stopped,
#   then the fallback's started, alone on the UART and writing on it, the liaison never started
#   again, the collector untouched; the
#   watchdog (a plain file in /dev/watchdog0's place) armed, fed, held by no other process; then
#   the stop, the watchdog disarmed; then the camera's program and the solver under their users, through the image's setpriv:
#   `cyclops-capture help`, a frame of bench-data.sh written in the capture's home by its user,
#   solved right by `cyclops-solve` under its own, on the image's database.
#
# Under qemu-user, a program of the image cannot execute another program of the image by itself
# (qemu hands the exec to the build machine's kernel, which has no aarch64 binfmt_misc handler on the
# `images` runner and reads a script's #! as its own): the proof preloads in each program a test
# library, ci/qemu-exec-preload.c, which makes every exec of a file of the image an exec of the
# build machine's qemu on it — compiled by Buildroot's cross compiler into
# $OUT_DIR/qemu-exec-preload/, beside the target, and checked absent from the image; the proof
# preloads a copy of it put in /usr/lib of the extracted tree (under /tmp, its scratch copy of the
# image), by its bare name, set-user-ID: glibc's secure-execution mode, in which the processes with
# capabilities run, takes nothing else (cyclops_preload says more).

DEFCONFIG=cyclops_ost_zero2w_defconfig
IMAGE_NAME=cyclops-zero2w
RECORD=cyclops
DEFAULT_WORK_DIR="$FIRMWARE_DIR/target/image-ost"
# The camera's stack (#124: shared with the hand controller's image): its variables, camera_prepare,
# camera_before_build, elf_check, camera_needed, camera_checks, rootfs_checks, camera_build_info.
# shellcheck source=/dev/null
source "$FIRMWARE_DIR/ci/image-camera.sh"
# (e2fsprogs, for debugfs, is among the camera's.)
IMAGE_HOST_PACKAGES=("${CAMERA_HOST_PACKAGES[@]}")
MAIN_BINARY=/usr/bin/cyclops-liaison
# The UART of GPIO 14/15 carries the mount's link (build-image.sh checks it).
IMAGE_UART=mount
SYSLOGD_ARGS_WANTED='SYSLOGD_ARGS="-s 1024 -b 7"'
# tools_checks: the wifi's regulatory database, btop, the boot (#94).
# shellcheck source=/dev/null
source "$FIRMWARE_DIR/ci/image-tools.sh"

image_prepare() {
    camera_prepare
}

# cyclops-camera, cyclops-processes and shc-cyclops-teenastro have no version: Buildroot would not
# see a change of the workspace. All are rebuilt every time. The Rust is never Buildroot's.
image_before_build() {
    camera_before_build
    rm -rf "$OUT_DIR"/build/cyclops-processes "$OUT_DIR"/build/shc-cyclops-teenastro-*
}

image_checks() {
    local qemu_bin config_txt
    qemu_bin="$(command -v qemu-aarch64-static)" || fail "qemu-aarch64-static is missing"
    config_txt="$images/rpi-firmware/config.txt"
    [ -s "$config_txt" ] || fail "no config.txt in $images/rpi-firmware"

    cyclops_contents "$qemu_bin"
    cyclops_startup "$qemu_bin"
    cyclops_uart "$config_txt"
    cyclops_watchdog
    cyclops_devices
    camera_checks
    cyclops_record
    tools_checks "$config_txt"
    rootfs_checks
    cyclops_users
    cyclops_proof "$qemu_bin"
}

# What the image carries, and what it does not.
cyclops_contents() {
    local qemu_bin="$1" program printed want file
    echo "== the supervisor, the liaison, the collector, the hand controller" >&2
    for program in cyclops-supervisor cyclops-liaison cyclops-collector; do
        elf_check "/usr/bin/$program"
        readelf -p .comment "$OUT_DIR/build/cyclops-processes/$program" | grep -qF "rustc version $RUST_TOOLCHAIN " ||
            fail "$program's .comment does not name rustc $RUST_TOOLCHAIN"
    done
    printed="$("$qemu_bin" -L "$target" "$target/usr/bin/cyclops-liaison" --help 2>&1 || true)"
    grep -qF -- '--serial PATH' <<<"$printed" && grep -qF -- '--relay HOST:PORT' <<<"$printed" || {
        echo "$printed" >&2
        fail "the image's cyclops-liaison, under qemu, does not print its usage"
    }
    printed="$("$qemu_bin" -L "$target" "$target/usr/bin/cyclops-collector" --help 2>&1 || true)"
    grep -qF -- '--floor-bytes N' <<<"$printed" && grep -qF -- '--boot-id PATH' <<<"$printed" || {
        echo "$printed" >&2
        fail "the image's cyclops-collector, under qemu, does not print its usage"
    }
    elf_check /usr/bin/shc_cyclops_teenastro
    printed="$("$qemu_bin" -L "$target" "$target/usr/bin/shc_cyclops_teenastro" --print-config 2>&1)" ||
        fail "the image's hand controller does not run under qemu: $printed"
    for want in "version 1.6.11" "upstream efe66bd9cc2c692418b5557efcceeed80137e894" "timeout_ms 4000" \
        "gxas_timeout_ms 4000" "spi /dev/spidev0.0" "gpiochip /dev/gpiochip0"; do
        grep -qxF "$want" <<<"$printed" || {
            echo "$printed" >&2
            fail "the image's hand controller, --print-config, does not say '$want': not the relay's build"
        }
    done
    shc_config_line="$(grep -E '^(version|timeout_ms|gxas_timeout_ms|spi|gpiochip) ' <<<"$printed" | paste -sd ',' | sed 's/,/, /g')"
    echo "hand controller under qemu: $shc_config_line" >&2
    # The fallback's: the board's port's build, upstream's delays (the hand controller's image's, #109).
    elf_check /usr/bin/shc_cyclops_teenastro-serial
    printed="$("$qemu_bin" -L "$target" "$target/usr/bin/shc_cyclops_teenastro-serial" --print-config 2>&1)" ||
        fail "the image's hand controller of the fallback does not run under qemu: $printed"
    for want in "version 1.6.11" "upstream efe66bd9cc2c692418b5557efcceeed80137e894" "timeout_ms 30" \
        "gxas_timeout_ms 80" "serial_baud 57600" "spi /dev/spidev0.0" "gpiochip /dev/gpiochip0"; do
        grep -qxF "$want" <<<"$printed" || {
            echo "$printed" >&2
            fail "the image's shc_cyclops_teenastro-serial, --print-config, does not say '$want': not the board's port's build"
        }
    done
    shc_serial_config_line="$(grep -E '^(version|timeout_ms|gxas_timeout_ms|serial_baud) ' <<<"$printed" | paste -sd ',' | sed 's/,/, /g')"
    echo "hand controller of the fallback under qemu: $shc_serial_config_line" >&2
    # setpriv: util-linux's, the only one.
    elf_check /usr/bin/setpriv
    printed="$("$qemu_bin" -L "$target" "$target/usr/bin/setpriv" --version 2>&1)" ||
        fail "the image's setpriv does not run under qemu: $printed"
    grep -qF 'util-linux' <<<"$printed" || fail "/usr/bin/setpriv is not util-linux's: $printed"
    setpriv_version="$printed"
    for file in /bin/setpriv /sbin/setpriv /usr/sbin/setpriv; do
        [ ! -e "$target$file" ] && [ ! -L "$target$file" ] || fail "$file is in the image: \`setpriv\` would not be util-linux's"
    done
    echo "setpriv: $setpriv_version" >&2

    echo "== nothing of OST, INDI, nginx, Qt" >&2
    for file in /usr/bin/ostserver /usr/bin/indiserver /usr/sbin/nginx /etc/nginx \
        /var/www/ost /usr/lib/cyclops-ost /usr/share/cyclops-ost /usr/share/indi /etc/ostserver.parms \
        /etc/init.d/S60ostserver /etc/init.d/S50nginx /usr/lib/qt6 /usr/bin/cyclops-lx200 /usr/bin/cyclops-lx200-spy \
        /usr/bin/camview-bench /usr/bin/cyclops-bench /usr/lib/cyclops-shc /etc/init.d/S35shc; do
        [ ! -e "$target$file" ] || fail "$file is in the product image"
    done
    if find "$target/usr/bin" "$target/usr/lib" "$target/lib" -maxdepth 1 \
        \( -name 'indi*' -o -name 'libindi*' -o -name 'libost*' -o -name 'libQt*' -o -name 'libstellarsolver*' \) | grep . >&2; then
        fail "OST, INDI or Qt is in the product image"
    fi
}

# The start-up: the init scripts, the launcher, the supervisor's configuration.
cyclops_startup() {
    local qemu_bin="$1" file line
    echo "== the start-up" >&2
    for file in /etc/init.d/S41cyclops /etc/init.d/S20isp /etc/init.d/S49ntp /etc/init.d/S01syslogd \
        /usr/lib/cyclops/run; do
        [ -x "$target$file" ] || fail "$file is not in the image, or not executable"
    done
    cmp -s "$target/etc/init.d/S20isp" "$EXTERNAL_DIR/board/zero2w-shc/overlay/etc/init.d/S20isp" ||
        fail "/etc/init.d/S20isp is not the hand controller's image's"
    # rcS runs /etc/init.d/S??* in the order of their names.
    line="$(cd "$target/etc/init.d" && find . -maxdepth 1 -name 'S??*' -printf '%f\n' | LC_ALL=C sort | paste -sd ' ')"
    [ "$(tr ' ' '\n' <<<"$line" | grep -xE 'S01syslogd|S10mdev|S20isp|S40network|S41cyclops|S41wifi' | paste -sd ' ')" = \
        "S01syslogd S10mdev S20isp S40network S41cyclops S41wifi" ] ||
        fail "the init scripts run as '$line': S41cyclops must come after S01syslogd, S10mdev, S20isp and S40network, before S41wifi"
    startup_scripts="$line"
    grep -qE '^RUN="\$\{RUN:-/usr/lib/cyclops/run\}"$' "$target/etc/init.d/S41cyclops" &&
        grep -qE '^SUPERVISOR="\$\{SUPERVISOR:-/usr/bin/cyclops-supervisor\}"$' "$target/etc/init.d/S41cyclops" &&
        grep -qE '^CONFIG="\$\{CONFIG:-/etc/cyclops/supervisor.json\}"$' "$target/etc/init.d/S41cyclops" ||
        fail "/etc/init.d/S41cyclops does not start /usr/bin/cyclops-supervisor on /etc/cyclops/supervisor.json through /usr/lib/cyclops/run"
    supervisor_config="$(python3 -I - "$target/etc/cyclops/supervisor.json" <<'PY'
import json, sys
c = json.load(open(sys.argv[1]))
assert c["socket"] == "/run/cyclops-supervisor/supervisor.sock", c["socket"]
p = {x["name"]: x for x in c["processes"]}
assert sorted(p) == ["collector", "liaison", "shc", "shc-serial"], sorted(p)
for x in p.values():
    assert x["program"] == "/usr/lib/cyclops/run", x
l, s = p["liaison"]["args"], p["shc"]["args"]
assert l[:4] == ["liaison", "cyclops-liaison", "007", "/usr/bin/cyclops-liaison"], l
opt = dict(zip(l[4::2], l[5::2]))
assert len(l[4:]) % 2 == 0 and opt == {"--serial": "/dev/ttyAMA0", "--socket": "/run/cyclops/liaison.sock",
    "--relay": "127.0.0.1:4031", "--time-origin": "/run/cyclops-liaison/time-origin.json",
    "--rate-offset-mark": "/run/cyclops-liaison/rate-offset.json"}, opt
assert p["liaison"].get("heartbeat_ms") == 1000, p["liaison"]
assert p["liaison"].get("fallback") == {"stop": ["shc"], "start": ["shc-serial"]}, p["liaison"].get("fallback")
assert all("fallback" not in x for n, x in p.items() if n != "liaison"), "a fallback other than the liaison's"
f = p["shc-serial"]["args"]
assert f[:4] == ["shc", "cyclops-shc", "077", "/usr/bin/shc_cyclops_teenastro-serial"], f
opt = dict(zip(f[4::2], f[5::2]))
assert len(f[4:]) % 2 == 0 and opt == {"--serial": "/dev/ttyAMA0", "--eeprom": "/var/lib/cyclops-shc/eeprom.bin"}, opt
assert "heartbeat_ms" not in p["shc-serial"], p["shc-serial"]
assert c["watchdog"] == {"device": "/dev/watchdog0", "timeout_s": 15}, c.get("watchdog")
assert s[:4] == ["shc", "cyclops-shc", "077", "/usr/bin/shc_cyclops_teenastro"], s
opt = dict(zip(s[4::2], s[5::2]))
assert len(s[4:]) % 2 == 0 and opt == {"--relay": "127.0.0.1:4031", "--eeprom": "/var/lib/cyclops-shc/eeprom.bin"}, opt
assert "heartbeat_ms" not in p["shc"], p["shc"]
k = p["collector"]["args"]
assert k[:4] == ["collector", "cyclops-collector", "027", "/usr/bin/cyclops-collector"], k
opt = dict(zip(k[4::2], k[5::2]))
assert len(k[4:]) % 2 == 0 and opt == {"--dir": "/var/lib/cyclops-collector", "--socket": "/run/cyclops/liaison.sock",
    "--floor-bytes": "167772160"}, opt
assert p["collector"].get("heartbeat_ms") == 1000, p["collector"]
print("liaison: cyclops-liaison --serial /dev/ttyAMA0 --socket /run/cyclops/liaison.sock --relay 127.0.0.1:4031, its marks in /run/cyclops-liaison, heartbeat 1000 ms, user cyclops-liaison, umask 007; "
      "collector: cyclops-collector --dir /var/lib/cyclops-collector --socket /run/cyclops/liaison.sock --floor-bytes 167772160 (160 MiB), heartbeat 1000 ms, user cyclops-collector, umask 027; "
      "shc: shc_cyclops_teenastro --relay 127.0.0.1:4031 --eeprom /var/lib/cyclops-shc/eeprom.bin, no heartbeat, user cyclops-shc, umask 077; "
      "the liaison's fallback: liaison and shc stopped for good, then shc-serial, in reserve until then: shc_cyclops_teenastro-serial --serial /dev/ttyAMA0 --eeprom /var/lib/cyclops-shc/eeprom.bin, no heartbeat, user cyclops-shc, umask 077; "
      "heartbeats on /run/cyclops-supervisor/supervisor.sock; watchdog /dev/watchdog0, timeout 15 s")
PY
)" || fail "/etc/cyclops/supervisor.json is not the configuration the image needs"
    echo "supervisor: $supervisor_config" >&2
    records_dir_line="$(python3 -I - "$target" <<'PY'
import json, os, posixpath, sys
root = sys.argv[1]
c = json.load(open(os.path.join(root, "etc/cyclops/supervisor.json")))
args = [x for x in c["processes"] if x["name"] == "collector"][0]["args"]
given = dict(zip(args[4::2], args[5::2]))["--dir"]
def resolve(path):
    # The path as the image resolves it: each link followed in the image's tree, not the build machine's.
    parts, done, seen = [p for p in path.split("/") if p], "/", 0
    while parts:
        part = parts.pop(0)
        here = posixpath.join(done, part)
        full = os.path.join(root, here.lstrip("/"))
        if os.path.islink(full):
            seen += 1
            assert seen < 40, "a loop of links"
            link = os.readlink(full)
            base = "/" if link.startswith("/") else done
            parts = [p for p in posixpath.normpath(posixpath.join(base, link)).split("/") if p] + parts
            done = "/"
        else:
            done = here
    return posixpath.normpath(done)
real = resolve(given)
# The directory itself is made with the users, in rootfs.ext4, after this tree (cyclops_users checks
# it there, its owner and mode); here its parent, where it will be.
parent = posixpath.dirname(real)
assert os.path.isdir(os.path.join(root, parent.lstrip("/"))), f"{given} ({real}): its parent {parent} is not a directory of the image"
def under(path, top):
    return path == top or path.startswith(top.rstrip("/") + "/")
for top in ("/run", "/tmp", "/dev", "/proc", "/sys"):
    assert not under(real, top), f"{given} resolves to {real}, under {top}: not durable"
mounts = []
for line in open(os.path.join(root, "etc/fstab")):
    f = line.split()
    if len(f) >= 3 and not f[0].startswith("#") and f[1] != "/":
        mounts.append((f[1], f[2]))
        assert not under(real, resolve(f[1])), f"{given} resolves to {real}, under {f[1]} ({f[2]}) of /etc/fstab: not the root filesystem"
print(f"collector's directory: {given}, resolved in the image to {real}: on the root filesystem (ext4, rootfs.ext4) — not under /run, /tmp, /dev, /proc, /sys nor any mount of /etc/fstab ({', '.join(m + ' ' + t for m, t in mounts)})")
PY
)" || fail "the collector's directory is not durable (7_Docs/contrat-enregistrement.md, D1)"
    echo "$records_dir_line" >&2
    shc_isp_check="$(bash "$FIRMWARE_DIR/ci/shc-isp-check.sh" "$target/etc/init.d/S20isp" \
        -- "$qemu_bin" -L "$target" "$target/bin/busybox" sh 2>&1)" || {
        echo "$shc_isp_check" >&2
        fail "the image's S20isp, played by its BusyBox under qemu, failed (ci/shc-isp-check.sh)"
    }
    echo "$shc_isp_check" >&2
}

# One writer on the UART; the HAT; the kernel.
cyclops_uart() {
    local config_txt="$1" file named overlays kconfig option
    echo "== one writer on the UART; the HAT" >&2
    named="$({ grep -rlE '^[^#]*(ttyAMA|ttyS[0-9]|/dev/serial)' "$target/etc" "$target/usr/lib/cyclops" 2>/dev/null || true; } |
        sed "s#^$target##" | LC_ALL=C sort | paste -sd ' ')"
    [ "$named" = "/etc/cyclops/build.txt /etc/cyclops/supervisor.json /etc/mdev.conf" ] ||
        fail "the files of /etc and /usr/lib/cyclops that name a serial port are '$named', not the supervisor's configuration, mdev.conf and the record alone"
    # In the configuration, only entries that can never live together: the supervisor starts a
    # fallback's replacements once what it stops — the process that declares it and its `stop` — is
    # dead and reaped, and never starts those again (7_Docs/contrat-superviseur.md § 7). Two entries
    # never live together when a fallback stops one and starts the other; any other pair may. The
    # same for the HAT's program, which holds its screen and its lines.
    uart_config_line="$(python3 -I - "$target/etc/cyclops/supervisor.json" <<'PY'
import json, re, sys
ps = json.load(open(sys.argv[1]))["processes"]
port = re.compile(r"(ttyAMA|ttyS[0-9]|/dev/serial)")
apart = set()
for x in ps:
    f = x.get("fallback")
    if f:
        for a in [x["name"]] + f.get("stop", []):
            for b in f["start"]:
                apart |= {(a, b), (b, a)}
def never_together(what, names):
    for i, a in enumerate(names):
        for b in names[i + 1:]:
            assert (a, b) in apart, f"{a} and {b} both {what}, and may live together: no fallback stops one and starts the other"
uart = [x["name"] for x in ps if any(port.search(arg) for arg in x.get("args", []))]
assert uart == ["liaison", "shc-serial"], uart
never_together("name a serial port", uart)
hat = [x["name"] for x in ps if any(arg.startswith("/usr/bin/shc_cyclops_teenastro") for arg in x.get("args", []))]
assert hat == ["shc", "shc-serial"], hat
never_together("run the HAT's program", hat)
print(f"in /etc/cyclops/supervisor.json a serial port is named by {' and '.join(uart)} alone, the HAT's program run by {' and '.join(hat)} alone; "
      "the liaison's fallback stops liaison and shc, then starts shc-serial: never two of them alive at once")
PY
)" || fail "/etc/cyclops/supervisor.json names a serial port, or runs the HAT's program, in entries that may live together"
    echo "$uart_config_line" >&2
    [ "$(grep -cE '^[^#]*(ttyAMA|ttyS[0-9]|/dev/serial)' "$target/etc/mdev.conf")" = 1 ] &&
        grep -qxE 'ttyAMA0[[:space:]]+cyclops-liaison:cyclops-shc 660' "$target/etc/mdev.conf" ||
        fail "/etc/mdev.conf names a serial port otherwise than in its ttyAMA0 line, the liaison's and the hand controller's group's"
    [ ! -x "$target/etc/cyclops/build.txt" ] && [ ! -L "$target/etc/cyclops/build.txt" ] ||
        fail "/etc/cyclops/build.txt is executable or a link: it must be a description"
    if grep -rlE '^[^#]*/etc/cyclops/build\.txt' "$target/etc" "$target/usr/lib/cyclops" | grep . >&2; then
        fail "a file of the image reads the record /etc/cyclops/build.txt"
    fi
    if grep -nE '^[[:space:]]*(uart_2ndstage|enable_uart)' "$config_txt" >&2; then
        fail "config.txt sets uart_2ndstage or enable_uart: the UART must carry the liaison's frames only"
    fi
    uart_files_line="serial port named by /etc/cyclops/supervisor.json (the liaison's --serial, and its fallback's hand controller's), /etc/mdev.conf (its owner, the liaison, and its group, the hand controller's), /etc/cyclops/build.txt (the record, read by nothing); no other file of /etc or /usr/lib/cyclops; $uart_config_line"
    echo "$uart_files_line" >&2

    [ "$(grep -cE '^[[:space:]]*dtparam=spi=on[[:space:]]*$' "$config_txt")" = 1 ] ||
        fail "config.txt does not enable SPI0 once (dtparam=spi=on): the HAT's screen"
    overlays="$(sed -n 's/^[[:space:]]*dtoverlay=\([^[:space:]]*\).*/\1/p' "$config_txt" | sort | paste -sd ' ')"
    [ "$overlays" = "disable-bt imx296" ] || fail "config.txt names the overlays '$overlays', not disable-bt and imx296 alone"
    kconfig="$OUT_DIR/build/linux-custom/.config"
    for option in CONFIG_SERIAL_AMBA_PL011=y 'CONFIG_SPI_BCM2835=[ym]' 'CONFIG_SPI_SPIDEV=[ym]' CONFIG_GPIO_CDEV=y; do
        grep -qxE "$option" "$kconfig" || fail "the kernel's configuration lacks $option"
    done
    hat_line="config.txt $(grep -E '^dtparam=spi' "$config_txt" | paste -sd ' '), overlays $overlays; kernel: spi-bcm2835 $(sed -n 's/^CONFIG_SPI_BCM2835=//p' "$kconfig"), spidev $(sed -n 's/^CONFIG_SPI_SPIDEV=//p' "$kconfig") (loaded by name by S41cyclops), GPIO character device"
    echo "HAT: $hat_line" >&2
}

# The hardware watchdog: the kernel's driver, its default timeout, the command line.
cyclops_watchdog() {
    local kconfig="$OUT_DIR/build/linux-custom/.config" driver="$OUT_DIR/build/linux-custom/drivers/watchdog/bcm2835_wdt.c"
    local cmdline="$images/rpi-firmware/cmdline.txt" option set ticks seconds want
    echo "== the hardware watchdog" >&2
    for option in CONFIG_WATCHDOG=y CONFIG_WATCHDOG_CORE=y CONFIG_WATCHDOG_SYSFS=y CONFIG_BCM2835_WDT=y; do
        grep -qxF "$option" "$kconfig" || fail "the kernel's configuration lacks $option"
    done
    # NOWAYOUT would make the magic close of the supervisor's clean stop a no-op: the board would
    # restart at each S41cyclops stop.
    ! grep -qE '^CONFIG_WATCHDOG_NOWAYOUT=y' "$kconfig" || fail "the kernel's configuration sets CONFIG_WATCHDOG_NOWAYOUT"
    # The driver's default timeout, as its source computes it: PM_WDOG_TIME_SET ticks of 1/65536 s
    # (WDOG_TICKS_TO_SECS), the hardware's longest count; no `heartbeat` parameter moves it.
    [ -s "$driver" ] || fail "no $driver in the kernel's build"
    set="$(sed -n 's/^#define PM_WDOG_TIME_SET[[:space:]]*\(0x[0-9a-f]*\)$/\1/p' "$driver")"
    grep -qxF '#define WDOG_TICKS_TO_SECS(x) ((x) >> 16)' "$driver" &&
        grep -qE '^[[:space:]]*\.timeout =[[:space:]]*WDOG_TICKS_TO_SECS\(PM_WDOG_TIME_SET\),$' "$driver" &&
        grep -qxF 'static unsigned int heartbeat;' "$driver" && [ -n "$set" ] ||
        fail "$driver does not compute its default timeout as the image expects (PM_WDOG_TIME_SET >> 16)"
    ticks=$((set))
    seconds=$((ticks >> 16))
    want="$(python3 -I -c 'import json, sys; print(json.load(open(sys.argv[1]))["watchdog"]["timeout_s"])' "$target/etc/cyclops/supervisor.json")"
    [ "$seconds" = "$want" ] ||
        fail "bcm2835_wdt's default timeout is $seconds s, /etc/cyclops/supervisor.json says $want s"
    [ -s "$cmdline" ] || fail "no cmdline.txt in $images/rpi-firmware"
    ! grep -qE '(bcm2835_wdt\.|nowayout|watchdog)' "$cmdline" ||
        fail "the kernel's command line sets a watchdog parameter: $(cat "$cmdline")"
    watchdog_line="kernel: watchdog core, its sysfs and bcm2835_wdt built in, no NOWAYOUT; bcm2835_wdt's default timeout $seconds s (PM_WDOG_TIME_SET $set ticks of 1/65536 s, the hardware's longest: $((ticks * 1000 >> 16)) ms), no parameter on the command line; /etc/cyclops/supervisor.json: /dev/watchdog0, timeout_s $want"
    echo "watchdog: $watchdog_line" >&2
}

# The devices' owners, and the journal.
cyclops_devices() {
    local conf="$target/etc/mdev.conf" ours buildroot_conf line
    echo "== the devices' owners (/etc/mdev.conf), the journal" >&2
    ours="$(grep -vE '^[[:space:]]*(#|$)' "$conf" | sed -n '1,8p')"
    [ "$ours" = "$(printf '%s\n' \
        'ttyAMA0			cyclops-liaison:cyclops-shc 660' \
        'watchdog[0-9]*		cyclops-supervisor:cyclops-supervisor 600' \
        'spidev0\.0		cyclops-shc:cyclops-shc 600' \
        'gpiochip0		cyclops-shc:cyclops-shc 600' \
        'video[0-9]+		cyclops-capture:cyclops-capture 600' \
        'media[0-9]+		cyclops-capture:cyclops-capture 600' \
        'v4l-subdev[0-9]+	cyclops-capture:cyclops-capture 600' \
        'dma_heap/.*		cyclops-capture:cyclops-capture 600')" ] || {
        echo "$ours" >&2
        fail "/etc/mdev.conf does not begin with the owners of Cyclops's devices"
    }
    buildroot_conf="$SRC_DIR/package/busybox/mdev.conf"
    [ -s "$buildroot_conf" ] || fail "no $buildroot_conf"
    [ "$(grep -vE '^[[:space:]]*(#|$)' "$conf" | sed '1,8d')" = "$(grep -vE '^[[:space:]]*(#|$)' "$buildroot_conf")" ] ||
        fail "/etc/mdev.conf's rules after Cyclops's are not Buildroot's own"
    devices_line="/etc/mdev.conf: ttyAMA0 to cyclops-liaison and the group cyclops-shc (the fallback's), 0660; watchdog, watchdog0 to cyclops-supervisor; spidev0.0, gpiochip0 to cyclops-shc; video*, media*, v4l-subdev*, dma_heap/* to cyclops-capture; 0600; then Buildroot's rules"
    echo "$devices_line" >&2
    grep -qxF "$SYSLOGD_ARGS_WANTED" "$target/etc/default/syslogd" 2>/dev/null ||
        fail "/etc/default/syslogd does not set $SYSLOGD_ARGS_WANTED"
    grep -qF '/etc/default/$DAEMON' "$target/etc/init.d/S01syslogd" || fail "/etc/init.d/S01syslogd does not read /etc/default/syslogd"
    [ "$(readlink "$target/var/log")" = ../tmp ] || fail "/var/log is not a link to /tmp"
    grep -qE '^tmpfs[[:space:]]+/tmp[[:space:]]+tmpfs' "$target/etc/fstab" || fail "/tmp is not a tmpfs (/etc/fstab)"
    journal_line="journal: /var/log/messages, in RAM (/var/log -> /tmp, tmpfs), $SYSLOGD_ARGS_WANTED (/etc/default/syslogd): at most 8 MiB; tags cyclops-supervisor, liaison, collector, shc, S41cyclops, isp"
    echo "$journal_line" >&2
}

# The record.
cyclops_record() {
    local record="$target/etc/$RECORD/build.txt" key line path
    echo "== the record" >&2
    [ -s "$record" ] || fail "no /etc/$RECORD/build.txt in the image"
    grep -qxF "rustc: $rustc_version" "$record" || fail "/etc/$RECORD/build.txt does not say rustc: $rustc_version"
    grep -qE '^liaison: /usr/bin/cyclops-liaison on /dev/ttyAMA0 ' "$record" &&
        grep -qF 'delays 4000 ms and 4000 ms for :GXAS#, on the liaison'"'"'s relay 127.0.0.1:4031' "$record" &&
        grep -qE '^fallback: the liaison not holding, it and the hand controller of the relay stopped for good, then /usr/bin/shc_cyclops_teenastro-serial \(delays 30 ms and 80 ms for :GXAS#\) alone on /dev/ttyAMA0' "$record" &&
        grep -qE '^collector: /usr/bin/cyclops-collector on /run/cyclops/liaison.sock, its records in /var/lib/cyclops-collector .*\(167772160 bytes\)$' "$record" &&
        grep -qE '^users: cyclops-supervisor \(310\), cyclops-liaison \(311\), cyclops-shc \(312\), cyclops-capture \(313\), cyclops-solve \(314\), cyclops-collector \(315\);' "$record" &&
        grep -qF 'watchdog: the SoC'"'"'s (bcm2835_wdt), fed by the supervisor'"'"'s loop, disarmed by its clean stop; /etc/cyclops/supervisor.json: "watchdog": {"device": "/dev/watchdog0", "timeout_s": 15}' "$record" ||
        fail "/etc/$RECORD/build.txt does not say the liaison, the collector, the hand controller on the relay, the fallback, the users and the watchdog"
    for key in programs databases; do
        line="$(sed -n "s/^$key: //p" "$record")"
        [ -n "$line" ] || fail "/etc/$RECORD/build.txt has no $key line"
        for path in $(grep -oE '/usr/[^ ,]+' <<<"$line"); do
            [ -s "$target$path" ] || fail "/etc/$RECORD/build.txt names $path, which is not in the image"
        done
    done
    echo "record: /etc/$RECORD/build.txt" >&2
}

# The root filesystem's image itself, extracted: the users, the groups, the homes.
cyclops_users() {
    local root out
    echo "== the users, in rootfs.ext4" >&2
    # Under /tmp, not in the work directory: the proof's processes run under the image's users, and
    # must reach their files from the root of the build machine (the checkout's directories may not
    # let any user but root through).
    root="$(mktemp -d /tmp/cyclops-proof-root.XXXXXX)"
    chmod 0755 "$root"
    out="$(debugfs -R "rdump / $root" "$images/rootfs.ext4" 2>&1)" || {
        echo "$out" >&2
        fail "debugfs could not extract rootfs.ext4"
    }
    [ -x "$root/usr/bin/cyclops-liaison" ] && [ -s "$root/etc/passwd" ] || fail "rootfs.ext4 extracted holds no /usr/bin/cyclops-liaison or /etc/passwd"
    users_line="$(python3 -I - "$root" <<'PY'
import os, stat, sys
root = sys.argv[1]
def table(name):
    return {p[0]: p for p in (l.rstrip("\n").split(":") for l in open(os.path.join(root, "etc", name))) if len(p) >= 4}
pw, gr = table("passwd"), table("group")
want = {"cyclops-supervisor": 310, "cyclops-liaison": 311, "cyclops-shc": 312, "cyclops-capture": 313, "cyclops-solve": 314,
        "cyclops-collector": 315}
for user, uid in want.items():
    p = pw.get(user)
    assert p and int(p[2]) == uid and int(p[3]) == uid, (user, p)
    assert p[6] == "/bin/false", (user, p[6])
    assert gr[user][2] == str(uid), (user, gr.get(user))
assert int(gr["cyclops-supervised"][2]) == 320 and sorted(gr["cyclops-supervised"][3].split(",")) == ["cyclops-collector", "cyclops-liaison"], gr["cyclops-supervised"]
assert int(gr["cyclops-liaison-clients"][2]) == 321 and gr["cyclops-liaison-clients"][3].split(",") == ["cyclops-collector"], gr["cyclops-liaison-clients"]
member = {"cyclops-liaison": ["cyclops-supervised"], "cyclops-collector": ["cyclops-liaison-clients", "cyclops-supervised"]}
for user in want:
    others = sorted(g for g, p in gr.items() if user in p[3].split(","))
    assert others == member.get(user, []), (user, others)
sh = [l.split(":") for l in open(os.path.join(root, "etc/shadow"))]
for p in sh:
    if p[0] in want:
        assert p[1] in ("*", "!", "!*"), (p[0], "a password")
for home, uid, mode in (("var/lib/cyclops-shc", 312, 0o700), ("var/lib/cyclops-capture", 313, 0o755),
                        ("var/lib/cyclops-collector", 315, 0o750)):
    st = os.lstat(os.path.join(root, home))
    assert stat.S_ISDIR(st.st_mode) and (st.st_uid, st.st_gid, st.st_mode & 0o7777) == (uid, uid, mode), (home, st.st_uid, st.st_gid, oct(st.st_mode))
print("users: " + ", ".join(f"{u} ({i})" for u, i in want.items()) + "; groups cyclops-supervised (320: cyclops-liaison, cyclops-collector), cyclops-liaison-clients (321: cyclops-collector); "
      "no login (shell /bin/false, no password); homes /var/lib/cyclops-shc (cyclops-shc, 0700), /var/lib/cyclops-capture (cyclops-capture, 0755), /var/lib/cyclops-collector (cyclops-collector, 0750) — read in rootfs.ext4")
PY
)" || fail "the users of rootfs.ext4 are not the image's (board/zero2w-ost/users.txt, permissions.txt)"
    echo "$users_line" >&2
    proof_root="$root"
}

# The test library of the proof (ci/qemu-exec-preload.c), compiled by Buildroot's cross compiler
# (its TARGET_CC) into $OUT_DIR/qemu-exec-preload/, beside the target, never in it — and checked
# absent from the image and from its extracted tree. Sets preload_lib and preload_line.
cyclops_preload() {
    local src="$FIRMWARE_DIR/ci/qemu-exec-preload.c" dir out lib found cc
    local -a words
    read -ra words <<<"$(br_make -s --no-print-directory printvars VARS=TARGET_CC | sed -n 's/^TARGET_CC=//p')"
    cc=""
    [ "${#words[@]}" -eq 0 ] || cc="${words[-1]}"
    [ -n "$cc" ] && [ -x "$cc" ] || fail "cannot read Buildroot's cross compiler (TARGET_CC: '${words[*]}')"
    dir="$OUT_DIR/qemu-exec-preload"
    # qemu's -E splits its argument on commas.
    [[ "$1$proof_root" != *,* ]] || fail "a path of the proof holds a comma, which qemu's -E splits on"
    rm -rf "$dir"
    mkdir -p "$dir"
    preload_lib="$dir/qemu-exec-preload.so"
    out="$("$cc" -shared -fPIC -O2 -Wall -Wextra -Werror -o "$preload_lib" "$src" -Wl,--as-needed -ldl 2>&1)" || {
        echo "$out" >&2
        fail "ci/qemu-exec-preload.c does not compile with Buildroot's cross compiler ($cc)"
    }
    file -b "$preload_lib" | grep -qF 'ARM aarch64' || fail "the test library is not aarch64: $(file -b "$preload_lib")"
    for lib in $(readelf --dynamic "$preload_lib" | sed -n 's/.*(NEEDED).*\[\(.*\)\]/\1/p'); do
        [ -e "$target/lib/$lib" ] || [ -e "$target/usr/lib/$lib" ] || fail "the test library needs $lib, which is not in the image"
    done
    found="$(find "$target" "$proof_root" -name 'qemu-exec-preload*' 2>/dev/null
        grep -rlF CYCLOPS_EXEC_ROOT "$target" "$proof_root" 2>/dev/null || true)"
    [ -z "$found" ] || fail "the proof's test library, or a file naming its variable, is in the image: $found"
    # Preloaded by its bare name from /usr/lib of the extracted tree, the proof's scratch copy of the
    # image (never the image, checked above), set-user-ID: the supervisor and the shell that starts
    # its processes hold ambient capabilities, and run in glibc's secure-execution mode, which drops
    # a preloaded path with a slash without a word and takes a bare name from the system's
    # directories only if the file is set-user-ID (ld.so(8); trial runs 2650 to 2673: by a path, the
    # chain lost the library at the first process with capabilities).
    preload_guest=cyclops-proof-qemu-exec-preload.so
    install -m 4644 "$preload_lib" "$proof_root/usr/lib/$preload_guest"
    preload_line="ci/qemu-exec-preload.c, compiled by Buildroot's cross compiler ($(basename "$cc")), sha256 $(sha256sum "$preload_lib" | cut -d' ' -f1), preloaded in every program of the image the proof runs (LD_PRELOAD=cyclops-proof-qemu-exec-preload.so, set-user-ID in /usr/lib of the extracted tree), not in the image"
    echo "$preload_line" >&2
}

# The proof under qemu-user, on the image's extracted root filesystem.
cyclops_proof() {
    local qemu_bin="$1"
    echo "== the start-up under qemu-user, on rootfs.ext4's tree (ci/cyclops-image-check.py)" >&2
    cyclops_preload "$qemu_bin"
    cyclops_proof_log="$(python3 -I "$FIRMWARE_DIR/ci/cyclops-image-check.py" --root "$proof_root" \
        --qemu "$qemu_bin" --preload "$preload_guest" --frames "$DATA_DIR/frames.txt" 2>&1)" || {
        echo "$cyclops_proof_log" >&2
        rm -rf "$proof_root"
        fail "the product image's start-up, under qemu, did not do what the card needs (ci/cyclops-image-check.py)"
    }
    echo "$cyclops_proof_log" >&2
    rm -rf "$proof_root"
}

# BUILD-INFO.txt, on stdout.
image_build_info() {
    local hostname
    hostname="$(cat "$target/etc/hostname")"
    echo "Cyclops, the product image (#334: the supervisor, the liaison, the hand controller on its relay, the camera's stack; #375: the collector; #376: the fallback), for the Raspberry Pi Zero 2 W, 64-bit (Buildroot) — the transport of Cyclops on the bench's Pi"
    echo "buildroot: $BUILDROOT_VERSION (buildroot-$BUILDROOT_VERSION.tar.xz, sha256 $BUILDROOT_SHA256)"
    echo "defconfig: image/br2-external/configs/$DEFCONFIG"
    echo "commit (cyclops): $CYCLOPS_COMMIT"
    echo "rustc: $rustc_version"
    echo "added to Buildroot (br2-external): cyclops-processes, shc-cyclops-teenastro (the relay's build, and the board's port's for the fallback), rpi-libcamera, cyclops-camera, btop; Buildroot's util-linux (setpriv)"
    for program in cyclops-supervisor cyclops-liaison cyclops-collector shc_cyclops_teenastro shc_cyclops_teenastro-serial; do
        echo "$program: /usr/bin/$program (sha256 $(sha256sum "$target/usr/bin/$program" | cut -d' ' -f1)), needs at run time: $(camera_needed "/usr/bin/$program")"
    done
    echo "hand controller under qemu: $shc_config_line"
    echo "hand controller of the fallback under qemu: $shc_serial_config_line"
    echo "setpriv: $setpriv_version"
    echo "start-up: init scripts $startup_scripts"
    echo "supervisor: $supervisor_config"
    echo "$records_dir_line"
    echo "  S20isp played by the image's BusyBox under qemu (ci/shc-isp-check.sh):"
    sed 's/^/    /' <<<"$shc_isp_check"
    echo "mount: $uart_line"
    echo "$uart_files_line"
    echo "HAT: $hat_line"
    echo "$devices_line"
    echo "watchdog: $watchdog_line"
    echo "$users_line"
    echo "$journal_line"
    camera_build_info
    echo "hostname: $hostname ($hostname.local)"
    echo "$ssh_line"
    echo "$wifi_line; $tools_line"
    echo "$tools_btop_line"
    echo "boot: $tools_boot_line"
    echo "$rootfs_line"
    echo "image glibc: $image_glibc"
    echo "the liaison needs glibc: GLIBC_$main_glibc"
    echo "newest glibc needed by any binary of the image: GLIBC_$image_max_glibc ($image_max_glibc_file)"
    echo "the start-up under qemu-user, on rootfs.ext4's tree (ci/cyclops-image-check.py):"
    echo "  $preload_line"
    sed 's/^/  /' <<<"$cyclops_proof_log"
    echo "build: Buildroot's make $build_seconds s; the whole script $(($(date +%s) - script_start)) s"
    echo "sdcard.img: $img_bytes bytes, sha256 $(sha256sum "$images/sdcard.img" | cut -d' ' -f1)"
    echo "$IMAGE_NAME.img.xz: $(stat -c %s "$ARTIFACT_DIR/$IMAGE_NAME.img.xz") bytes, sha256 $(sha256sum "$ARTIFACT_DIR/$IMAGE_NAME.img.xz" | cut -d' ' -f1)"
}
