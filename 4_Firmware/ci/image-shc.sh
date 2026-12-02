# SOURCE: cyclops — 4_Firmware/ci/image-shc.sh, the hand controller's image's steps of build-image.sh
# AUTHOR: engineer
# DATE: 2026-10-16 (#109; the UART check tells the record from a configuration: 2026-10-16, #112;
# the camera's stack of the product image, for the trial E-0: 2026-10-17, #124; the LX200 server,
# the spy and NTP, for the trial E-3: 2026-10-17, #131; the ISP loaded at boot: 2026-10-17, #145;
# camview-bench, the live camera view, a bench tool: 2026-10-17, #151; the runner's binfmt_misc
# probed before the restart's check: 2026-10-18, #214; the probe and the host's prerequisite
# removed, the restart checked under qemu through a preloaded test library: 2026-10-18, #221)
# STATUS: active
#
# Sourced by ci/build-image.sh for `shc`, the hand controller's image (4_Firmware/image/README.md,
# #109): a minimal image for a trial on the card — TeenAstro's hand controller, ported to Linux
# (4_Firmware/shc_cyclops_teenastro/), on the Waveshare 1.3" OLED HAT, straight on the mount's
# hand-controller port through the Pi's UART, as on its own board; and, since #124, the camera's
# stack of the product image, the same, for the trial E-0 on this card (the camera trial and the
# plate-solving measurement run here, the hand controller stopped): Raspberry Pi's libcamera at its
# tag, cam, cyclops-capture and cyclops-solve built against it by the pinned rustc, the databases,
# GNU time, the IMX296 turned on in config.txt; and, since #131, for the trial E-3, the LX200 server
# of the apps (on 4030 and 9999, a simulated position, started at boot), the TCP spy (by hand) and
# BusyBox's ntpd (at boot). No OST, no INDI, no driver, no nginx. Defines the
# variables and functions build-image.sh expects (its header lists them); they run in
# build-image.sh's shell, with its variables. IMAGE_UART=mount: build-image.sh checks the UART of
# GPIO 14/15 is the mount's (dtoverlay=disable-bt), with no serial console and no getty on it.
#
# The camera's stack is ci/image-camera.sh's, as for the product image: before the build
# (camera_prepare), the tag of libcamera checked on github.com, the pinned Rust and its aarch64
# target, the databases made by ci/bench-data.sh; cyclops-camera rebuilt every time, and Buildroot's
# own Rust refused (camera_before_build). The hand controller's package has no version either: it
# is rebuilt every time (image_before_build); so is cyclops-lx200 (#131), built by the same pinned
# Rust; and camview-bench (#151).
#
# The checks (image_checks), each failing the build:
# - the hand controller: /usr/bin/shc_cyclops_teenastro, aarch64, every library it needs in the
#   image; run under qemu-user in the image's root filesystem, its --print-config says upstream's
#   delays (30 ms, 80 ms for :GXAS#), 57 600 bauds, TeenAstro efe66bd, the HAT's devices; and, run
#   under qemu on a pseudo-terminal no mount answers (ci/shc-line-check.py), it opens the line at
#   57 600 bauds 8N1 raw, sends :GVP# ten times and nothing else, says the main unit was not
#   identified, restarts, and comes back on the line; the restart under qemu goes through a test
#   library preloaded in the program, ci/shc-restart-preload.c (#221), compiled by Buildroot's
#   cross compiler outside the image and checked absent from it (shc_restart_preload, below);
# - the start-up: /etc/init.d/S35shc and /usr/lib/cyclops-shc/shc-run, the image's copies, played
#   by the image's BusyBox under qemu against stubs (ci/shc-run-check.sh): spidev loaded by name,
#   the HAT's devices waited for, the program on /dev/ttyAMA0 with its EEPROM, its output and
#   errors to syslog, started again whenever it ends; S35shc starting and stopping it;
# - the ISP at boot (#145): /etc/init.d/S20isp, run after S01syslogd and S10mdev and before S35shc
#   and S50lx200, loads bcm2835-isp, which libcamera's rpi/vc4 needs and nothing else loads (without
#   it `cam --list` lists no camera); modules.dep holds the module and its dependencies, all in the
#   image; the image's copy, played by its BusyBox under qemu against stubs (ci/shc-isp-check.sh):
#   the module loaded by name, the load logged (tag isp), a failure logged with FAIL;
# - the UART carries the hand controller only: no file of /etc or /usr/lib/cyclops-shc that could
#   configure or start something names a serial port but shc-run, which starts the hand controller
#   on it; the record /etc/cyclops-shc/build.txt may describe it, as a plain file nothing in the
#   image reads (ci/shc-uart-check.sh, #112); config.txt has no uart_2ndstage (the firmware's
#   diagnostics on the UART) and no enable_uart line;
# - the HAT: config.txt enables SPI0 once (dtparam=spi=on), and names no overlay but disable-bt
#   (the mount's UART) and imx296 (the camera, #124): no other SPI overlay, no other camera; the
#   kernel: the PL011's driver built in, the SPI controller's and spidev built (spi-bcm2835 loaded
#   by mdev from the device tree's alias, spidev by name: modules.alias holds the first's of: alias
#   and the second's spi:spidev), the GPIO character device;
# - the journal: /etc/default/syslogd bounds it (-s 1024 -b 7), S01syslogd reads that file, the
#   image's syslogd has the rotation's options, /var/log is in RAM (a link to /tmp, a tmpfs);
# - the LX200 server, the spy, NTP (#131): /usr/bin/cyclops-lx200 and /usr/bin/cyclops-lx200-spy,
#   aarch64, built by the pinned rustc; under qemu-user the server takes the image's own arguments
#   (/etc/default/cyclops-lx200, --check: ports 4030 and 9999), and, run on two ports of
#   127.0.0.1 with the spy in front of it, answers `:GVP#`, `:GR#`, `:GD#` on each and through the
#   spy, both journals holding each frame and reply (ci/lx200-image-check.py); its start-up,
#   /etc/init.d/S50lx200 and /usr/lib/cyclops-lx200/lx200-run, there; BusyBox's ntpd in the image
#   and /etc/init.d/S49ntp starting it; none of these files names a serial port (the UART check
#   below, unchanged, covers /etc; this one covers /usr/lib/cyclops-lx200 too);
# - the camera's stack (camera_checks, ci/image-camera.sh, #124), as for the product image:
#   libcamera's headers and libraries at the tag, its IPA and its signature, cam under qemu,
#   cyclops-capture and cyclops-solve built by the pinned rustc, the first linked against the
#   image's libcamera and answering its help under qemu, the second right under qemu on every frame
#   of ci/bench-data.sh, the databases against their records, GNU time, the kernel's camera drivers
#   and modules, the overlays, config.txt with camera_auto_detect=0 and dtoverlay=imx296, one
#   camera overlay;
# - camview-bench (#151), a BENCH TOOL, throwaway — the live camera view on port 808 (its anchors,
#   these lines among them: 4_Firmware/camview-bench/src/main.rs): /usr/bin/camview-bench, aarch64,
#   built by the pinned rustc; its start, /etc/init.d/S60camview-bench (after S20isp) and
#   /usr/lib/camview-bench/camview-run, its defaults /etc/default/camview-bench; /dev/shm, where its
#   frames go, a tmpfs; the http announcement of avahi on port 808, the page's; none of its files
#   names a serial port; its package's check (package/camview-bench/check.sh --image): the image's
#   S60camview-bench, played by its BusyBox under qemu, stops the supervisor, the program and the cam
#   of its frames directory — the camera free — and starts the supervisor; camview-run runs the
#   program with the defaults and starts it again; the program under qemu takes the defaults (port
#   808, the sensor bounded to one frame a second, the auto-exposure off) and, against a fake cam,
#   serves the page, a status with a frame and a view;
# - nothing of the other images but the camera's stack: no OST (ostserver, its libraries, its web
#   front, /usr/lib/cyclops-ost), no INDI (indiserver, a driver, its libraries, /usr/share/indi),
#   no mount driver, no nginx, nothing of the measurement image;
# - the record /etc/cyclops-shc/build.txt: the delays, and the mount's port and speed — shc-run's
#   port, the program's speed — which the human reads on the card; rustc, the libcamera built and
#   the camera lines of config.txt, the programs and databases, each where it says (#124), which
#   the procedures on the card read; the server's and NTP's lines (#131);
# - the root filesystem: at least ROOTFS_MIN_FREE_MB free (rootfs_checks, ci/image-camera.sh): room
#   for the frames the procedures write in /root; its use goes in BUILD-INFO.txt;
# - the field bench (#404, field_checks): the access point — hostapd aarch64, its libraries in the
#   image, answering under qemu-user; /etc/hostapd.conf saying la_campagne, WPA2-PSK, 1234567890,
#   wlan0, nl80211, the build's country, each once; /etc/default/wifi saying WIFI_MODE=ap and the
#   address; BusyBox's udhcpd and ip; /etc/init.d/S41wifi the shc overlay's, starting hostapd and
#   udhcpd; one mode at a time — no /etc/wpa_supplicant.conf (the house's credentials not in the
#   image: IMAGE_WIFI=ap, build-image.sh unsets them), the client the other images' S41wifi byte
#   for byte at /usr/lib/cyclops-shc/wifi-client, no other init script or /etc/network/interfaces
#   starting a wifi; the data partition — /etc/init.d/S03data after S01syslogd and before
#   everything that could write in /data, the mount point /data, sfdisk, partx, mkfs.ext4, e2fsck
#   and dumpe2fs in the image, each answering under qemu-user; then the image booted whole under
#   qemu-system (ci/shc-boot-check.py: its five scenarios, the data partition created, kept, full,
#   refused on a card already partitioned or without room; the access point joined by a simulated
#   station; the live view's « save » refused without a camera, 409 `no frame yet`, and the page's
#   `NOT SAVED: no frame yet`; the way back to the client), the boot's hooks absent from the image.
#
# THE RESTART UNDER QEMU (#221): the hand controller restarts by execv("/proc/self/exe"); under
# qemu-user, qemu hands that exec to the build machine's kernel with the program's own path, an
# aarch64 binary, which that kernel runs only through an aarch64 binfmt_misc handler — which the
# `images` runner has not, and no job can register (#218). The kernel does run natively a host binary
# executed from qemu-user: the line check preloads in the program (LD_PRELOAD, given to the guest by
# qemu's -E) a test library, ci/shc-restart-preload.c, which replaces that one exec by the exec of
# the host's qemu (CYCLOPS_SHC_RESTART_QEMU) on the same binary, with the same arguments and
# environment; every other exec goes through as it is. The build machine needs no binfmt_misc
# handler. What this does not prove — the ARM kernel executing /proc/self/exe itself — is the card's.

DEFCONFIG=cyclops_shc_zero2w_defconfig
IMAGE_NAME=cyclops-shc-zero2w
RECORD=cyclops-shc
DEFAULT_WORK_DIR="$FIRMWARE_DIR/target/image-shc"
# The camera's stack (#124), the product image's: its variables, camera_prepare,
# camera_before_build, elf_check, camera_needed, camera_checks, rootfs_checks, camera_build_info.
# shellcheck source=/dev/null
source "$FIRMWARE_DIR/ci/image-camera.sh"
# qemu-system-arm (qemu-system-aarch64, its raspi3b) and device-tree-compiler (fdtoverlay): the
# image booted whole (#404, ci/shc-boot-check.py); e2fsprogs (debugfs, e2fsck) comes with the
# camera's packages.
IMAGE_HOST_PACKAGES=("${CAMERA_HOST_PACKAGES[@]}" qemu-system-arm device-tree-compiler)
MAIN_BINARY=/usr/bin/shc_cyclops_teenastro
# The UART of GPIO 14/15 carries the mount's link (build-image.sh checks it).
IMAGE_UART=mount
# Its own access point (#404): no network to join, WIFI_SSID and WIFI_PSK not read (build-image.sh).
IMAGE_WIFI=ap
SYSLOGD_ARGS_WANTED='SYSLOGD_ARGS="-s 1024 -b 7"'

image_prepare() {
    camera_prepare
}

image_before_build() {
    camera_before_build
    rm -rf "$OUT_DIR"/build/shc-cyclops-teenastro-* "$OUT_DIR"/build/cyclops-lx200
    # camview-bench (#151, a bench tool) has no version either.
    rm -rf "$OUT_DIR"/build/camview-bench
}

image_checks() {
    local file lib interp printed key want got qemu_bin config_txt kconfig option alias_file modules_dir mount_port overlays line path
    qemu_bin="$(command -v qemu-aarch64-static)" || fail "qemu-aarch64-static is missing"

    echo "== the hand controller" >&2
    file="$target$MAIN_BINARY"
    [ -x "$file" ] || fail "$MAIN_BINARY is not in the image"
    file -b "$file" | grep -qF 'ARM aarch64' || fail "$MAIN_BINARY is not aarch64: $(file -b "$file")"
    interp="$(readelf --program-headers "$file" | sed -n 's/.*Requesting program interpreter: \(.*\)]/\1/p')"
    [ -z "$interp" ] || [ -e "$target$interp" ] || fail "$MAIN_BINARY's interpreter $interp is not in the image"
    shc_needs=""
    for lib in $(readelf --dynamic "$file" | sed -n 's/.*(NEEDED).*\[\(.*\)\]/\1/p'); do
        [ -e "$target/lib/$lib" ] || [ -e "$target/usr/lib/$lib" ] || fail "$MAIN_BINARY needs $lib, which is not in the image"
        shc_needs="$shc_needs $lib"
    done
    printed="$("$qemu_bin" -L "$target" "$file" --print-config 2>&1)" ||
        fail "the image's hand controller does not run under qemu: $printed"
    for want in "version 1.6.11" "upstream efe66bd9cc2c692418b5557efcceeed80137e894" "timeout_ms 30" \
        "gxas_timeout_ms 80" "serial_baud 57600" "spi /dev/spidev0.0" "gpiochip /dev/gpiochip0"; do
        grep -qxF "$want" <<<"$printed" || {
            echo "$printed" >&2
            fail "the image's hand controller, --print-config, does not say '$want'"
        }
    done
    shc_config_line="$(grep -E '^(version|timeout_ms|gxas_timeout_ms|serial_baud|spi|gpiochip) ' <<<"$printed" | paste -sd ',' | sed 's/,/, /g')"
    echo "hand controller under qemu: $shc_config_line" >&2
    # The restart under qemu (#221): the test library, built outside the image, preloaded in the
    # program by qemu's -E, with the path of this qemu, which it executes in place of
    # /proc/self/exe. QEMU_LD_PREFIX, not -L: the restarted qemu has the environment, not the
    # options; the preload and the qemu's path stay in the program's environment across the restart.
    shc_restart_preload "$qemu_bin"
    shc_line_check="$(QEMU_LD_PREFIX="$target" python3 -I "$FIRMWARE_DIR/ci/shc-line-check.py" --seconds 120 -- \
        "$qemu_bin" -E "LD_PRELOAD=$shc_restart_lib" -E "CYCLOPS_SHC_RESTART_QEMU=$qemu_bin" "$file")" || {
        echo "$shc_line_check" >&2
        fail "the image's hand controller, on a line no mount answers, did not do what it must (ci/shc-line-check.py)"
    }
    echo "$shc_line_check" >&2

    echo "== the start-up" >&2
    for file in /etc/init.d/S35shc /usr/lib/cyclops-shc/shc-run /etc/init.d/S01syslogd; do
        [ -x "$target$file" ] || fail "$file is not in the image, or not executable"
    done
    shc_run_check="$(bash "$FIRMWARE_DIR/ci/shc-run-check.sh" "$target/usr/lib/cyclops-shc/shc-run" \
        "$target/etc/init.d/S35shc" -- "$qemu_bin" -L "$target" "$target/bin/busybox" sh 2>&1)" || {
        echo "$shc_run_check" >&2
        fail "the image's shc-run or S35shc, played by its BusyBox under qemu, failed (ci/shc-run-check.sh)"
    }
    echo "$shc_run_check" >&2

    echo "== the UART carries the hand controller only" >&2
    # Only shc-run, which starts the hand controller on it, names a serial port among the files
    # of /etc and /usr/lib/cyclops-shc; the record /etc/cyclops-shc/build.txt may describe it, as a
    # plain file nothing in the image reads (ci/shc-uart-check.sh, #112).
    shc_uart_files="$(bash "$FIRMWARE_DIR/ci/shc-uart-check.sh" "$target" "$RECORD" 2>&1)" ||
        fail "the mount's UART would not carry the hand controller only: $shc_uart_files"
    echo "$shc_uart_files" >&2
    config_txt="$images/rpi-firmware/config.txt"
    if grep -nE '^[[:space:]]*(uart_2ndstage|enable_uart)' "$config_txt" >&2; then
        fail "config.txt sets uart_2ndstage or enable_uart: the UART must carry the hand controller's frames only"
    fi
    echo "config.txt: no uart_2ndstage, no enable_uart" >&2

    echo "== the HAT and the kernel" >&2
    [ "$(grep -cE '^[[:space:]]*dtparam=spi=on[[:space:]]*$' "$config_txt")" = 1 ] ||
        fail "config.txt does not enable SPI0 once (dtparam=spi=on): the HAT's screen"
    # The overlays: the mount's UART's and the camera's (#124), nothing else — no SPI overlay
    # beside the HAT's SPI0, no other camera.
    overlays="$(sed -n 's/^[[:space:]]*dtoverlay=\([^[:space:]]*\).*/\1/p' "$config_txt" | sort | paste -sd ' ')"
    [ "$overlays" = "disable-bt imx296" ] || {
        grep -nE '^[[:space:]]*dtoverlay=' "$config_txt" >&2
        fail "config.txt names the overlays '$overlays', not disable-bt (the mount's UART) and imx296 (the camera) alone: this image has the HAT's SPI0 alone, and one camera"
    }
    kconfig="$OUT_DIR/build/linux-custom/.config"
    [ -s "$kconfig" ] || fail "no kernel configuration at $kconfig"
    for option in CONFIG_SERIAL_AMBA_PL011=y 'CONFIG_SPI_BCM2835=[ym]' 'CONFIG_SPI_SPIDEV=[ym]' CONFIG_GPIO_CDEV=y; do
        grep -qxE "$option" "$kconfig" || fail "the kernel's configuration lacks $option"
    done
    modules_dir="$(find "$target/lib/modules" -mindepth 1 -maxdepth 1 -type d | head -n 1)"
    [ -n "$modules_dir" ] || fail "no /lib/modules/<version> in the image"
    shc_kernel_release="$(basename "$modules_dir")"
    alias_file="$modules_dir/modules.alias"
    if grep -qx 'CONFIG_SPI_SPIDEV=m' "$kconfig"; then
        grep -qxF 'alias spi:spidev spidev' "$alias_file" || fail "modules.alias has no spi:spidev for spidev"
    fi
    if grep -qx 'CONFIG_SPI_BCM2835=m' "$kconfig"; then
        grep -qE '^alias of:N\*T\*Cbrcm,bcm2835-spi(C\*)? spi_bcm2835$' "$alias_file" ||
            fail "modules.alias has no of: alias of spi_bcm2835 (brcm,bcm2835-spi): mdev would not load the SPI controller"
    fi
    shc_kernel_line="kernel $shc_kernel_release: PL011 built in; spi-bcm2835 $(sed -n 's/^CONFIG_SPI_BCM2835=//p' "$kconfig") (mdev, by its of: alias), spidev $(sed -n 's/^CONFIG_SPI_SPIDEV=//p' "$kconfig") (loaded by name by shc-run; of: alias for compatible \"spidev\": $(grep -cE '^alias of:.*Cspidev' "$alias_file" || true)), GPIO character device"
    echo "$shc_kernel_line" >&2

    echo "== the ISP at boot (#145)" >&2
    # libcamera's rpi/vc4 needs the SoC's ISP, which nothing else loads: /etc/init.d/S20isp loads
    # it, after syslogd (its journal) and mdev (the ISP's nodes), before the hand controller and the
    # LX200 server. rcS runs /etc/init.d/S??* in the order of their names.
    file=/etc/init.d/S20isp
    [ -x "$target$file" ] || fail "$file is not in the image, or not executable: nothing loads the ISP at boot"
    line="$(cd "$target/etc/init.d" && find . -maxdepth 1 -name 'S??*' -printf '%f\n' | LC_ALL=C sort | paste -sd ' ')"
    [ "$(tr ' ' '\n' <<<"$line" | grep -xE 'S01syslogd|S10mdev|S20isp|S35shc|S50lx200' | paste -sd ' ')" = \
        "S01syslogd S10mdev S20isp S35shc S50lx200" ] ||
        fail "the init scripts run as '$line': S20isp must come after S01syslogd and S10mdev, before S35shc and S50lx200"
    grep -qE '^[[:space:]]*if ! out="\$\("\$MODPROBE" bcm2835-isp 2>&1\)"' "$target$file" &&
        grep -qxF 'MODPROBE="${MODPROBE:-modprobe}"' "$target$file" || fail "$file does not modprobe bcm2835-isp"
    # modprobe finds it by name, with its dependencies, in the image.
    line="$(grep -E '(^|/)bcm2835-isp\.ko(\.[a-z]+)?:' "$modules_dir/modules.dep")" ||
        fail "modules.dep has no bcm2835-isp: modprobe would not find the ISP's module"
    for path in ${line%%:*} ${line#*:}; do
        [ -e "$modules_dir/$path" ] || fail "the ISP's module or a dependency is missing: $path (modules.dep: $line)"
    done
    shc_isp_check="$(bash "$FIRMWARE_DIR/ci/shc-isp-check.sh" "$target$file" \
        -- "$qemu_bin" -L "$target" "$target/bin/busybox" sh 2>&1)" || {
        echo "$shc_isp_check" >&2
        fail "the image's S20isp, played by its BusyBox under qemu, failed (ci/shc-isp-check.sh)"
    }
    echo "$shc_isp_check" >&2
    shc_isp_line="ISP: /etc/init.d/S20isp loads bcm2835-isp at boot (init scripts: $(cd "$target/etc/init.d" && find . -maxdepth 1 -name 'S??*' -printf '%f\n' | LC_ALL=C sort | paste -sd ' '); modules.dep: $line), journal tag isp"
    echo "$shc_isp_line" >&2

    echo "== the journal" >&2
    grep -qxF "$SYSLOGD_ARGS_WANTED" "$target/etc/default/syslogd" 2>/dev/null ||
        fail "/etc/default/syslogd does not set $SYSLOGD_ARGS_WANTED"
    grep -qF '/etc/default/$DAEMON' "$target/etc/init.d/S01syslogd" ||
        fail "/etc/init.d/S01syslogd does not read /etc/default/syslogd"
    got="$("$qemu_bin" -L "$target" "$target/bin/busybox" syslogd --help 2>&1 || true)"
    grep -qE '^[[:space:]]*-s SIZE' <<<"$got" && grep -qE '^[[:space:]]*-b N' <<<"$got" || {
        echo "$got" >&2
        fail "the image's syslogd has no rotation (-s SIZE, -b N)"
    }
    [ "$(readlink "$target/var/log")" = ../tmp ] || fail "/var/log is not a link to /tmp"
    grep -qE '^tmpfs[[:space:]]+/tmp[[:space:]]+tmpfs' "$target/etc/fstab" || fail "/tmp is not a tmpfs (/etc/fstab)"
    shc_journal_line="journal: /var/log/messages, in RAM (/var/log -> /tmp, tmpfs), $SYSLOGD_ARGS_WANTED (/etc/default/syslogd): at most 8 MiB; tags shc, shc-run, cyclops-lx200, lx200-run, isp"
    echo "$shc_journal_line" >&2

    echo "== the LX200 server, the spy, NTP (#131)" >&2
    lx200_checks "$qemu_bin"

    echo "== camview-bench, the live camera view (#151, a bench tool)" >&2
    camview_checks "$qemu_bin"

    # The camera's stack, the product image's (#124).
    camera_checks

    echo "== nothing of the other images but the camera's stack" >&2
    for file in /usr/bin/ostserver /usr/bin/indiserver /usr/sbin/nginx /etc/nginx \
        /var/www/ost /usr/lib/cyclops-ost /usr/share/cyclops-ost /usr/share/indi /usr/bin/cyclops-bench \
        /usr/lib/cyclops-bench /usr/share/cyclops-bench; do
        [ ! -e "$target$file" ] || fail "$file is in the hand controller's image"
    done
    if find "$target/usr/bin" "$target/usr/lib" -maxdepth 1 \( -name 'indi*' -o -name 'libindi*' -o -name 'libost*' \) | grep . >&2; then
        fail "INDI or OST is in the hand controller's image"
    fi

    echo "== the record" >&2
    [ -s "$target/etc/$RECORD/build.txt" ] || fail "no /etc/$RECORD/build.txt in the image"
    grep -qF "delays 30 ms and 80 ms for :GXAS#" "$target/etc/$RECORD/build.txt" ||
        fail "/etc/$RECORD/build.txt does not record the hand controller's delays"
    # The port and the speed, for the human on the card: the port shc-run starts the hand
    # controller on, the speed the program says (--print-config).
    mount_port="$(sed -n 's/^MOUNT_PORT="${MOUNT_PORT:-\(.*\)}"$/\1/p' "$target/usr/lib/cyclops-shc/shc-run")"
    [ -n "$mount_port" ] || fail "cannot read the default MOUNT_PORT of /usr/lib/cyclops-shc/shc-run"
    grep -qE "^mount: $mount_port at $(sed -n 's/^serial_baud //p' <<<"$printed") bauds" "$target/etc/$RECORD/build.txt" ||
        fail "/etc/$RECORD/build.txt does not say the mount's port and speed ($mount_port, $(sed -n 's/^serial_baud //p' <<<"$printed") bauds)"
    # The camera's lines (#124), as the procedures read them: rustc, the libcamera built, the camera
    # lines of config.txt, and the programs and databases, each in the image.
    grep -qxF "rustc: $rustc_version" "$target/etc/$RECORD/build.txt" ||
        fail "/etc/$RECORD/build.txt does not say rustc: $rustc_version"
    grep -qF "libcamera: $(cat "$OUT_DIR"/build/rpi-libcamera-*/.tarball-version) (github.com/raspberrypi/libcamera, commit $LIBCAMERA_COMMIT)" "$target/etc/$RECORD/build.txt" ||
        fail "/etc/$RECORD/build.txt does not name the libcamera built ($LIBCAMERA_TAG, $LIBCAMERA_COMMIT)"
    grep -qF "camera: $(grep -E '^(camera_auto_detect|dtoverlay=imx)' "$config_txt" | paste -sd ' ') (" "$target/etc/$RECORD/build.txt" ||
        fail "/etc/$RECORD/build.txt does not say the camera lines of config.txt"
    for key in programs databases; do
        line="$(sed -n "s/^$key: //p" "$target/etc/$RECORD/build.txt")"
        [ -n "$line" ] || fail "/etc/$RECORD/build.txt has no $key line"
        for path in $(grep -oE '/usr/[^ ,]+' <<<"$line"); do
            [ -s "$target$path" ] || fail "/etc/$RECORD/build.txt names $path, which is not in the image"
        done
    done
    grep -qE "^lx200: /usr/bin/cyclops-lx200 .* on ports 4030 and 9999" "$target/etc/$RECORD/build.txt" &&
        grep -qF "spy: /usr/bin/cyclops-lx200-spy" "$target/etc/$RECORD/build.txt" &&
        grep -qF "clock: BusyBox's ntpd" "$target/etc/$RECORD/build.txt" ||
        fail "/etc/$RECORD/build.txt does not say the LX200 server, the spy and NTP"
    grep -qxF "ISP: bcm2835-isp, loaded at boot by /etc/init.d/S20isp (libcamera's rpi/vc4 sees no camera without it; journal tag isp)" "$target/etc/$RECORD/build.txt" ||
        fail "/etc/$RECORD/build.txt does not say the ISP is loaded at boot by /etc/init.d/S20isp"
    echo "record: /etc/$RECORD/build.txt, the delays, the mount's port and speed, rustc, libcamera, the camera, the ISP, the programs and databases, the LX200 server, the spy, NTP" >&2

    rootfs_checks

    field_checks "$qemu_bin"
}

# The field bench (#404): the access point and one wifi mode, the data partition, then the image
# booted whole under qemu-system. $1: qemu-aarch64-static. Sets wifi_line (BUILD-INFO.txt's, which
# build-image.sh leaves to an image that is its own access point), data_line, boot_check.
field_checks() {
    local qemu_bin="$1" conf want key printed line tool path found
    echo "== the access point, one wifi mode (#404)" >&2
    elf_check /usr/sbin/hostapd
    printed="$("$qemu_bin" -L "$target" "$target/usr/sbin/hostapd" -v 2>&1 || true)"
    hostapd_version="$(grep -oE '^hostapd v[0-9][^ ]*' <<<"$printed")" ||
        fail "the image's hostapd does not answer -v under qemu: $printed"
    conf="$target/etc/hostapd.conf"
    for want in interface=wlan0 driver=nl80211 ssid=la_campagne "country_code=$WIFI_COUNTRY" hw_mode=g \
        wpa=2 wpa_key_mgmt=WPA-PSK rsn_pairwise=CCMP wpa_passphrase=1234567890; do
        grep -qxF "$want" "$conf" || fail "/etc/hostapd.conf does not say $want"
        key="${want%%=*}"
        [ "$(grep -c "^$key=" "$conf")" = 1 ] || fail "/etc/hostapd.conf sets $key more than once"
    done
    grep -qx 'WIFI_MODE=ap' "$target/etc/default/wifi" && grep -qx 'AP_ADDRESS=192.168.4.1' "$target/etc/default/wifi" ||
        fail "/etc/default/wifi does not say WIFI_MODE=ap and AP_ADDRESS=192.168.4.1"
    printed="$("$qemu_bin" -L "$target" "$target/bin/busybox" --list 2>&1)" || fail "the image's BusyBox does not run under qemu"
    grep -qx udhcpd <<<"$printed" && grep -qx ip <<<"$printed" || fail "the image's BusyBox has no udhcpd or ip applet"
    [ -e "$target/usr/sbin/udhcpd" ] || fail "/usr/sbin/udhcpd is not in the image"
    cmp -s "$target/etc/init.d/S41wifi" "$EXTERNAL_DIR/board/zero2w-shc/overlay/etc/init.d/S41wifi" ||
        fail "/etc/init.d/S41wifi is not the access point's (board/zero2w-shc/overlay)"
    grep -qF '/usr/sbin/hostapd' "$target/etc/init.d/S41wifi" && grep -qF '/usr/sbin/udhcpd' "$target/etc/init.d/S41wifi" ||
        fail "/etc/init.d/S41wifi does not start hostapd and udhcpd"
    [ ! -e "$target/etc/wpa_supplicant.conf" ] || fail "/etc/wpa_supplicant.conf is in the image: it would join a network"
    cmp -s "$target/usr/lib/cyclops-shc/wifi-client" "$EXTERNAL_DIR/board/zero2w/overlay/etc/init.d/S41wifi" &&
        [ -x "$target/usr/lib/cyclops-shc/wifi-client" ] ||
        fail "/usr/lib/cyclops-shc/wifi-client is not the other images' S41wifi, executable"
    elf_check /usr/sbin/wpa_supplicant
    found="$(cd "$target/etc/init.d" && grep -lE '^[^#]*(wpa_supplicant|hostapd|udhcpc|udhcpd)' S* | grep -vx S41wifi || true)"
    [ -z "$found" ] || fail "init scripts other than S41wifi start a wifi daemon: $found"
    if grep -nE '^[^#]*wlan' "$target/etc/network/interfaces" 2>/dev/null >&2; then
        fail "/etc/network/interfaces configures the wifi: S41wifi alone does"
    fi
    wifi_line="wifi: its own access point (#404): $hostapd_version, /etc/hostapd.conf ssid la_campagne, WPA2-PSK, country $WIFI_COUNTRY, channel $(sed -n 's/^channel=//p' "$conf"); the Pi 192.168.4.1/24 (/etc/default/wifi), BusyBox's udhcpd .10 to .100; /etc/init.d/S41wifi, one mode: no /etc/wpa_supplicant.conf, the client (WIFI_MODE=client) /usr/lib/cyclops-shc/wifi-client, the other images' S41wifi; brcmfmac roamoff=1 feature_disable=0x82000 (/etc/modprobe.d/brcmfmac.conf)"
    echo "$wifi_line" >&2

    echo "== the data partition (#404)" >&2
    [ -x "$target/etc/init.d/S03data" ] || fail "/etc/init.d/S03data is not in the image, or not executable"
    line="$(cd "$target/etc/init.d" && find . -maxdepth 1 -name 'S??*' -printf '%f\n' | LC_ALL=C sort | paste -sd ' ')"
    [ "$(tr ' ' '\n' <<<"$line" | grep -xE 'S01syslogd|S03data|S35shc|S41wifi|S60camview-bench' | paste -sd ' ')" = \
        "S01syslogd S03data S35shc S41wifi S60camview-bench" ] ||
        fail "the init scripts run as '$line': S03data must come after S01syslogd, before the programs"
    [ "${line%% S03data*}" != "$line" ] && ! tr ' ' '\n' <<<"${line%% S03data*}" | grep -qvE '^S0[12]' ||
        fail "the init scripts run as '$line': only S01 and S02 scripts may come before S03data"
    [ -d "$target/data" ] || fail "/data, the data partition's mount point, is not in the image"
    data_tools=""
    for tool in sfdisk partx mkfs.ext4 e2fsck dumpe2fs; do
        path=""
        for dir in /sbin /usr/sbin /bin /usr/bin; do
            [ -e "$target$dir/$tool" ] && path="$dir/$tool" && break
        done
        [ -n "$path" ] || fail "$tool is not in the image (S03data needs it)"
        case "$tool" in
            sfdisk | partx) printed="$("$qemu_bin" -L "$target" "$target$path" --version 2>&1)" ;;
            *) printed="$("$qemu_bin" -L "$target" "$target$path" -V 2>&1 || true)" ;;
        esac
        printed="$(grep -m1 -oE '(util-linux|E2fsprogs|mke2fs|e2fsck|dumpe2fs)[^,]*[0-9]+\.[0-9]+(\.[0-9]+)?' <<<"$printed")" ||
            fail "the image's $path does not answer its version under qemu"
        data_tools="$data_tools, $path ($printed)"
    done
    data_line="data: /data, a partition created at the first start on the card's space after the system, ext4, label cyclops-data, mounted at every start (/etc/init.d/S03data, journal tag data)${data_tools}"
    echo "$data_line" >&2

    echo "== the image booted whole under qemu-system (#404): the data partition, the access point, the view's saving" >&2
    command -v qemu-system-aarch64 >/dev/null || fail "qemu-system-aarch64 is missing (qemu-system-arm)"
    boot_check="$(python3 -I "$FIRMWARE_DIR/ci/shc-boot-check.py" --images "$images" --work "$OUT_DIR/shc-boot-check" \
        --qemu "$(command -v qemu-system-aarch64)")" || {
        echo "$boot_check" >&2
        fail "the image booted under qemu-system did not do what it must (ci/shc-boot-check.py)"
    }
    echo "$boot_check" >&2
    found="$(find "$target" \( -name '*qemu-radios*' -o -name '*qemu-probe*' \) 2>/dev/null)"
    [ -z "$found" ] || fail "a hook of the boot check is in the image: $found"
    # The disks of the boot check are 3 GiB of sparse files: not kept.
    rm -f "$OUT_DIR"/shc-boot-check/*.img
}

# The test library of the restart's check (#221). $1: qemu-aarch64-static. ci/shc-restart-preload.c,
# compiled by Buildroot's cross compiler (its TARGET_CC) into $OUT_DIR/shc-restart-preload/, beside
# the target's root filesystem, never in it — and checked absent from it, by its name and by its
# variable's name, which any copy carries. The image (rootfs.ext4) was made before: it cannot hold
# it. Sets shc_restart_lib, its path, and shc_restart_line, for BUILD-INFO.txt.
shc_restart_preload() {
    local qemu_bin="$1" src="$FIRMWARE_DIR/ci/shc-restart-preload.c" dir out lib found cc
    local -a words
    # TARGET_CC, ccache in front of it (BR2_CCACHE): the compiler is its last word.
    read -ra words <<<"$(br_make -s --no-print-directory printvars VARS=TARGET_CC | sed -n 's/^TARGET_CC=//p')"
    cc=""
    [ "${#words[@]}" -eq 0 ] || cc="${words[-1]}"
    [ -n "$cc" ] && [ -x "$cc" ] || fail "cannot read Buildroot's cross compiler (TARGET_CC: '${words[*]}')"
    dir="$OUT_DIR/shc-restart-preload"
    # qemu's -E splits its argument on commas.
    [[ "$dir$qemu_bin" != *,* ]] || fail "the test library's path or qemu's ($dir, $qemu_bin) holds a comma, which qemu's -E splits on"
    rm -rf "$dir"
    mkdir -p "$dir"
    shc_restart_lib="$dir/shc-restart-preload.so"
    out="$("$cc" -shared -fPIC -O2 -Wall -Wextra -Werror -o "$shc_restart_lib" "$src" -Wl,--as-needed -ldl 2>&1)" || {
        echo "$out" >&2
        fail "ci/shc-restart-preload.c does not compile with Buildroot's cross compiler ($cc)"
    }
    file -b "$shc_restart_lib" | grep -qF 'ARM aarch64' ||
        fail "the test library is not aarch64: $(file -b "$shc_restart_lib")"
    for lib in $(readelf --dynamic "$shc_restart_lib" | sed -n 's/.*(NEEDED).*\[\(.*\)\]/\1/p'); do
        [ -e "$target/lib/$lib" ] || [ -e "$target/usr/lib/$lib" ] || fail "the test library needs $lib, which is not in the image"
    done
    found="$(find "$target" -name 'shc-restart-preload*' 2>/dev/null; grep -rlF CYCLOPS_SHC_RESTART_QEMU "$target" 2>/dev/null || true)"
    [ -z "$found" ] || fail "the restart's test library, or a file naming its variable, is in the image: $found"
    shc_restart_line="the restart under qemu: ci/shc-restart-preload.c, compiled by Buildroot's cross compiler ($(basename "$cc")), sha256 $(sha256sum "$shc_restart_lib" | cut -d' ' -f1), preloaded in the program (qemu -E LD_PRELOAD=…, CYCLOPS_SHC_RESTART_QEMU=$qemu_bin), not in the image"
    echo "$shc_restart_line" >&2
}

# The LX200 server, the spy and NTP of the trial E-3 (#131). $1: qemu-aarch64-static.
lx200_checks() {
    local qemu_bin="$1" program printed args file
    # The pinned rustc's mark, in the build's copies (Buildroot strips .comment from the installed
    # ones), as camera_checks reads cyclops-camera's.
    for program in cyclops-lx200 cyclops-lx200-spy; do
        elf_check "/usr/bin/$program"
        readelf -p .comment "$OUT_DIR/build/cyclops-lx200/$program" | grep -qF "rustc version $RUST_TOOLCHAIN " ||
            fail "$program's .comment does not name rustc $RUST_TOOLCHAIN"
    done
    for file in /etc/init.d/S50lx200 /usr/lib/cyclops-lx200/lx200-run /etc/init.d/S49ntp; do
        [ -x "$target$file" ] || fail "$file is not in the image, or not executable"
    done
    grep -qF '/usr/lib/cyclops-lx200/lx200-run' "$target/etc/init.d/S50lx200" ||
        fail "/etc/init.d/S50lx200 does not start /usr/lib/cyclops-lx200/lx200-run"
    grep -qF '/usr/sbin/ntpd' "$target/etc/init.d/S49ntp" || fail "/etc/init.d/S49ntp does not start /usr/sbin/ntpd"
    # The server under qemu, with the image's own arguments.
    [ -s "$target/etc/default/cyclops-lx200" ] || fail "/etc/default/cyclops-lx200 is not in the image"
    args="$(LX200_ARGS='' && . "$target/etc/default/cyclops-lx200" && echo "$LX200_ARGS")"
    [ -n "$args" ] || fail "/etc/default/cyclops-lx200 sets no LX200_ARGS"
    # shellcheck disable=SC2086
    printed="$("$qemu_bin" -L "$target" "$target/usr/bin/cyclops-lx200" $args --check 2>&1)" ||
        fail "the image's cyclops-lx200 refuses the image's arguments ($args): $printed"
    grep -qxF "listen 0.0.0.0:4030 0.0.0.0:9999" <<<"$printed" || {
        echo "$printed" >&2
        fail "the image's cyclops-lx200 does not listen on 4030 and 9999"
    }
    lx200_version="$(sed -n 's/^version //p' <<<"$printed")"
    lx200_config_line="$(grep -E '^(mount|sc_reply) ' <<<"$printed" | paste -sd ';' | sed 's/;/; /g')"
    lx200_run="$(python3 -I "$FIRMWARE_DIR/ci/lx200-image-check.py" --bin-dir "$target/usr/bin" \
        --wrap "$qemu_bin -L $target")" || fail "the image's LX200 server or spy, run under qemu, failed (ci/lx200-image-check.py)"
    echo "cyclops-lx200 $lx200_version under qemu: $lx200_config_line" >&2
    echo "$lx200_run" >&2
    # NTP: BusyBox's applet (board/zero2w-shc/busybox.fragment).
    [ -e "$target/usr/sbin/ntpd" ] || fail "/usr/sbin/ntpd is not in the image (CONFIG_NTPD)"
    printed="$("$qemu_bin" -L "$target" "$target/bin/busybox" --list 2>&1)" ||
        fail "the image's BusyBox does not run under qemu: $printed"
    grep -qx ntpd <<<"$printed" || fail "the image's BusyBox has no ntpd applet (CONFIG_NTPD)"
    # No serial port named by what starts the server or NTP (the trial E-3 knows no mount).
    for file in /etc/init.d/S50lx200 /etc/init.d/S49ntp /etc/default/cyclops-lx200 /usr/lib/cyclops-lx200/lx200-run; do
        if grep -nE '^[^#]*(ttyAMA|ttyS[0-9]|/dev/serial)' "$target$file" >&2; then
            fail "$file names a serial port: the LX200 server and NTP speak to none"
        fi
    done
    lx200_line="LX200 server: /usr/bin/cyclops-lx200 $lx200_version (sha256 $(sha256sum "$target/usr/bin/cyclops-lx200" | cut -d' ' -f1)), spy /usr/bin/cyclops-lx200-spy (sha256 $(sha256sum "$target/usr/bin/cyclops-lx200-spy" | cut -d' ' -f1)); /etc/init.d/S50lx200, /usr/lib/cyclops-lx200/lx200-run, /etc/default/cyclops-lx200: $args"
    ntp_line="clock: BusyBox's ntpd (/usr/sbin/ntpd, /etc/init.d/S49ntp, pool.ntp.org)"
    echo "$lx200_line" >&2
    echo "$ntp_line" >&2
}

# camview-bench, the live camera view on port 808 (#151): a BENCH TOOL, throwaway — this function
# leaves with it (its anchors: 4_Firmware/camview-bench/src/main.rs). $1: qemu-aarch64-static.
camview_checks() {
    local qemu_bin="$1" file line
    elf_check /usr/bin/camview-bench
    readelf -p .comment "$OUT_DIR/build/camview-bench/camview-bench" | grep -qF "rustc version $RUST_TOOLCHAIN " ||
        fail "camview-bench's .comment does not name rustc $RUST_TOOLCHAIN"
    for file in /etc/init.d/S60camview-bench /usr/lib/camview-bench/camview-run; do
        [ -x "$target$file" ] || fail "$file is not in the image, or not executable"
    done
    [ -s "$target/etc/default/camview-bench" ] || fail "/etc/default/camview-bench is not in the image"
    # After the ISP's loading (S20isp), which the camera needs.
    line="$(cd "$target/etc/init.d" && find . -maxdepth 1 -name 'S??*' -printf '%f\n' | LC_ALL=C sort | paste -sd ' ')"
    [ "$(tr ' ' '\n' <<<"$line" | grep -xE 'S20isp|S60camview-bench' | paste -sd ' ')" = "S20isp S60camview-bench" ] ||
        fail "the init scripts run as '$line': S60camview-bench must come after S20isp"
    # Its frames in RAM.
    grep -qE '^tmpfs[[:space:]]+/dev/shm[[:space:]]+tmpfs' "$target/etc/fstab" ||
        fail "/dev/shm is not a tmpfs (/etc/fstab): camview-bench's frames would go to the card"
    # avahi announces the page (the shc overlay's http.service, over board/zero2w/'s port 80).
    file="$target/etc/avahi/services/http.service"
    grep -qE '<port>808</port>' "$file" && ! grep -qE '<port>80</port>' "$file" ||
        fail "/etc/avahi/services/http.service does not announce the live camera view on port 808"
    # No serial port: it speaks to none.
    for file in /etc/init.d/S60camview-bench /etc/default/camview-bench /usr/lib/camview-bench/camview-run \
        /etc/avahi/services/http.service; do
        if grep -nE '^[^#]*(ttyAMA|ttyS[0-9]|/dev/serial)' "$target$file" >&2; then
            fail "$file names a serial port: camview-bench speaks to none"
        fi
    done
    camview_check="$(bash "$EXTERNAL_DIR/package/camview-bench/check.sh" --image "$target" "$qemu_bin" 2>&1)" || {
        echo "$camview_check" >&2
        fail "camview-bench's start-up or program, under the image's BusyBox and qemu, failed (package/camview-bench/check.sh)"
    }
    echo "$camview_check" >&2
    camview_line="camview-bench (#151, a bench tool, throwaway): /usr/bin/camview-bench (sha256 $(sha256sum "$target/usr/bin/camview-bench" | cut -d' ' -f1)), the live camera view on port 808, started by /etc/init.d/S60camview-bench (after S20isp), /usr/lib/camview-bench/camview-run, /etc/default/camview-bench: $(sed -n 's/^CAMVIEW_ARGS=//p' "$target/etc/default/camview-bench"); avahi's http announcement on 808"
    echo "$camview_line" >&2
}

# BUILD-INFO.txt, on stdout.
image_build_info() {
    local hostname
    hostname="$(cat "$target/etc/hostname")"
    echo "Cyclops, the hand controller's image (#109), with the camera's stack (#124), for the Raspberry Pi Zero 2 W, 64-bit (Buildroot)"
    echo "buildroot: $BUILDROOT_VERSION (buildroot-$BUILDROOT_VERSION.tar.xz, sha256 $BUILDROOT_SHA256)"
    echo "defconfig: image/br2-external/configs/$DEFCONFIG"
    echo "commit (cyclops): $CYCLOPS_COMMIT"
    echo "rustc: $rustc_version"
    echo "added to Buildroot (br2-external): shc-cyclops-teenastro, rpi-libcamera, cyclops-camera, cyclops-lx200, camview-bench (a bench tool)"
    echo "hand controller: $MAIN_BINARY (sha256 $(sha256sum "$target$MAIN_BINARY" | cut -d' ' -f1)), needs at run time:$shc_needs"
    echo "  under qemu: $shc_config_line"
    echo "  on a line no mount answers, under qemu (ci/shc-line-check.py):"
    echo "    $shc_restart_line"
    sed 's/^/    /' <<<"$shc_line_check"
    echo "start-up: /etc/init.d/S35shc, /usr/lib/cyclops-shc/shc-run, played by the image's BusyBox under qemu (ci/shc-run-check.sh):"
    sed 's/^/  /' <<<"$shc_run_check"
    echo "$shc_isp_line"
    echo "  played by the image's BusyBox under qemu (ci/shc-isp-check.sh):"
    sed 's/^/    /' <<<"$shc_isp_check"
    echo "mount: $uart_line"
    echo "$shc_uart_files"
    echo "HAT: config.txt $(grep -E '^dtparam=spi' "$images/rpi-firmware/config.txt" | paste -sd ' '); $shc_kernel_line"
    echo "$shc_journal_line"
    echo "$lx200_line"
    echo "  under qemu: $lx200_config_line"
    echo "  $lx200_run"
    echo "$ntp_line"
    echo "$camview_line"
    echo "  played by the image's BusyBox and under qemu (package/camview-bench/check.sh --image):"
    sed 's/^/    /' <<<"$camview_check"
    camera_build_info
    echo "hostname: $hostname ($hostname.local)"
    echo "$ssh_line"
    echo "$wifi_line"
    echo "$data_line"
    echo "the image booted under qemu-system (ci/shc-boot-check.py, #404):"
    sed 's/^/  /' <<<"$boot_check"
    echo "$rootfs_line"
    echo "image glibc: $image_glibc"
    echo "the hand controller needs glibc: GLIBC_$main_glibc"
    echo "newest glibc needed by any binary of the image: GLIBC_$image_max_glibc ($image_max_glibc_file)"
    echo "build: Buildroot's make $build_seconds s; the whole script $(($(date +%s) - script_start)) s"
    echo "sdcard.img: $img_bytes bytes, sha256 $(sha256sum "$images/sdcard.img" | cut -d' ' -f1)"
    echo "$IMAGE_NAME.img.xz: $(stat -c %s "$ARTIFACT_DIR/$IMAGE_NAME.img.xz") bytes, sha256 $(sha256sum "$ARTIFACT_DIR/$IMAGE_NAME.img.xz" | cut -d' ' -f1)"
}
