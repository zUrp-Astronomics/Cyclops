# SOURCE: cyclops — 4_Firmware/ci/image-phd2.sh, the PHD2 measurement image's steps of build-image.sh
# AUTHOR: engineer
# DATE: 2026-10-18 (#195)
# STATUS: active
#
# Sourced by ci/build-image.sh for `phd2`, the PHD2 measurement image (4_Firmware/image/README.md,
# "The PHD2 measurement image", #195): what PHD2 costs in CPU and memory on the Pi Zero 2 W, alone
# and beside cyclops-solve — PHD2 v2.6.14 without a screen, on Xvfb, with the profile the build
# writes (camera Simulator, mount On-camera), driven by cyclops-phd2-bench through its JSON-RPC API.
# Defines the variables and functions build-image.sh expects (its header lists them); they run in
# build-image.sh's shell, with its variables. IMAGE_UART is not set: the pins are left alone, as in
# the measurement image (same board files, board/zero2w/).
#
# Before the build (image_prepare): the pinned Rust and its aarch64 target; the IMX296's frames and
# database by ci/bench-data.sh, and the build machine's cyclops-bench, cyclops-phd2-bench and
# cyclops-solve it builds; the tag of PHD2 checked on github.com to name the pinned commit. Before
# make (image_before_build): cyclops-phd2-bench, which has no version, rebuilt every time. GTK 3
# brings Buildroot's own host Rust (host-librsvg), which the other images refuse: here it builds that
# host tool only, and package/cyclops-phd2-bench/build.sh builds the Cyclops programs with the
# workspace's pinned rustc, checked in their .comment below.
#
# The checks (image_checks), each failing the build:
# - PHD2: /usr/bin/phd2 (its wrapper) and /usr/bin/phd2.bin, aarch64, every library it needs in the
#   image; built by the phd2 package at the pinned tag; no camera vendor SDK in it (OPENSOURCE_ONLY);
# - the display: /usr/bin/Xvfb and /usr/bin/xkbcomp (Xvfb compiles its keymap with it at start),
#   aarch64, their libraries; the keyboard data; a font;
# - the profile: /etc/cyclops-phd2/PHDGuidingV2 and /root/.PHDGuidingV2, both the board's file;
# - PHD2 run under qemu, with the delivered profile, on the image's Xvfb under qemu
#   (cyclops-phd2-bench play, the very code that plays the scenarios on the card, built for the
#   build machine): Xvfb opens its display, PHD2 starts, answers its API, its Version event says
#   2.6.14, get_current_equipment names the camera Simulator and the mount On Camera (the name
#   PHD2 gives the profile's On-camera, scope_oncamera.cpp:42), the equipment
#   connects, the frame is 752x580, and the loop of exposures gives LoopingExposures — scenario
#   `loop`, shortened. Then scenario `guide-solve`, shortened: a calibration, StartGuiding,
#   GuideStep events, and cyclops-solve under qemu beside PHD2 answering its frames right. Under
#   qemu-user, Xvfb runs its keymap compiler through /bin/sh, which the kernel runs natively: the
#   build machine's xkbcomp and keyboard data answer it (x11-xkb-utils, xkb-data); the image's own
#   xkbcomp is checked apart, under qemu (`-version`). What qemu cannot say — the time and memory
#   on the Pi — is the measurement's;
# - cyclops-phd2-bench and cyclops-solve: aarch64, built by the pinned rustc (the build's copies'
#   .comment), carrying the commit; cyclops-solve under qemu (-cpu cortex-a53) right on every frame
#   of the image's frames.txt (cyclops-bench verify); the database checked against its record;
# - the start-up: /etc/init.d/S90cyclops-phd2 (the page) and S95cyclops-phd2-run (the scenarios);
# - vcgencmd: aarch64, its libraries; the kernel's mailbox device (CONFIG_BCM_VCIO), which it reads,
#   and what the sampler reads in /sys (temperature, cpufreq, under-voltage alarm);
# - nothing of the other images: no OST, no nginx, no mount driver, no camera stack, nothing of the
#   measurement image; nothing in /etc/init.d starts Xorg (X.org's S40xorg is taken out by
#   board/zero2w-phd2/post-build.sh) nor indiserver — INDI's server and drivers come with
#   its package, PHD2 links its client library alone;
# - the root filesystem: at least ROOTFS_MIN_FREE_MB free; its use goes in BUILD-INFO.txt.

DEFCONFIG=cyclops_phd2_zero2w_defconfig
IMAGE_NAME=cyclops-phd2-zero2w
RECORD=cyclops-phd2
DEFAULT_WORK_DIR="$FIRMWARE_DIR/target/image-phd2"
DATA_DIR="${IMAGE_WORK_DIR:-$DEFAULT_WORK_DIR}/bench-data"
# x11-xkb-utils and xkb-data: the keymap compiler Xvfb runs at start, when the image's Xvfb runs
# under qemu-user (above).
IMAGE_HOST_PACKAGES=(x11-xkb-utils xkb-data)
MAIN_BINARY=/usr/bin/phd2.bin
ROOTFS_MIN_FREE_MB=256
PHD2_MK="$FIRMWARE_DIR/image/br2-external/package/phd2/phd2.mk"
WX_MK="$FIRMWARE_DIR/image/br2-external/package/wxwidgets/wxwidgets.mk"
PHD2_REPO=https://github.com/OpenPHDGuiding/phd2.git
# How long the shortened scenarios last under qemu, and how long PHD2 may take there.
QEMU_LOOP_S=20
QEMU_GUIDE_S=20
QEMU_READY_S=900
QEMU_CALIBRATION_S=1800

image_prepare() {
    echo "== Rust" >&2
    # shellcheck source=/dev/null
    source "$FIRMWARE_DIR/ci/rust-env.sh"
    rustup target add --toolchain "$RUST_TOOLCHAIN" aarch64-unknown-linux-gnu >&2
    rustc_version="$(cd "$FIRMWARE_DIR" && rustc --version)"
    case "$rustc_version" in
        "rustc $RUST_TOOLCHAIN "*) ;;
        *) fail "rustc in $FIRMWARE_DIR is '$rustc_version', not the pinned $RUST_TOOLCHAIN" ;;
    esac
    export CYCLOPS_RUSTC="$rustc_version"

    echo "== PHD2: its tag names the pinned commit" >&2
    CYCLOPS_PHD2_VERSION="$(sed -n 's/^PHD2_VERSION = //p' "$PHD2_MK")"
    CYCLOPS_PHD2_COMMIT="$(sed -n 's/^PHD2_COMMIT = //p' "$PHD2_MK")"
    CYCLOPS_WX_VERSION="$(sed -n 's/^WXWIDGETS_VERSION = //p' "$WX_MK")"
    [ -n "$CYCLOPS_PHD2_VERSION" ] && [ -n "$CYCLOPS_PHD2_COMMIT" ] && [ -n "$CYCLOPS_WX_VERSION" ] ||
        fail "cannot read PHD2_VERSION, PHD2_COMMIT or WXWIDGETS_VERSION in their packages"
    local refs named
    refs="$(git ls-remote "$PHD2_REPO" "refs/tags/v$CYCLOPS_PHD2_VERSION" "refs/tags/v$CYCLOPS_PHD2_VERSION^{}")" ||
        fail "cannot list the tags of $PHD2_REPO"
    named="$(awk -v tag="refs/tags/v$CYCLOPS_PHD2_VERSION" '$2 == tag "^{}" { peeled = $1 } $2 == tag { direct = $1 }
        END { print (peeled != "" ? peeled : direct) }' <<<"$refs")"
    [ "$named" = "$CYCLOPS_PHD2_COMMIT" ] ||
        fail "the tag v$CYCLOPS_PHD2_VERSION names '${named:-nothing}', not the pinned commit $CYCLOPS_PHD2_COMMIT: re-pin phd2 on purpose"
    echo "v$CYCLOPS_PHD2_VERSION names $CYCLOPS_PHD2_COMMIT, the pinned commit" >&2
    export CYCLOPS_PHD2_VERSION CYCLOPS_PHD2_COMMIT CYCLOPS_WX_VERSION

    echo "== the frames and the database (ci/bench-data.sh)" >&2
    CYCLOPS_BENCH_HOST="$(CYCLOPS_HOST_TARGET_DIR="$WORK_DIR/host-target" \
        bash "$FIRMWARE_DIR/ci/bench-data.sh" "$DATA_DIR" "$DL_DIR/cyclops-catalogue" | tail -n 1)"
    [ -x "$CYCLOPS_BENCH_HOST" ] || fail "bench-data.sh gave no cyclops-bench for the build machine"
    host_bin="$(dirname "$CYCLOPS_BENCH_HOST")"
    for tool in cyclops-phd2-bench cyclops-stardb; do
        [ -x "$host_bin/$tool" ] || fail "no $tool for the build machine in $host_bin"
    done
    export CYCLOPS_PHD2_DATA="$DATA_DIR"
}

image_before_build() {
    rm -rf "$OUT_DIR/build/cyclops-phd2-bench"
}

elf_check() { # PATH-IN-IMAGE: aarch64, its interpreter and every library it needs in the image
    local file="$target$1" lib interp
    [ -f "$file" ] || fail "$1 is not in the image"
    file -b "$file" | grep -qF 'ARM aarch64' || fail "$1 is not aarch64: $(file -b "$file")"
    interp="$(readelf --program-headers "$file" | sed -n 's/.*Requesting program interpreter: \(.*\)]/\1/p')"
    [ -z "$interp" ] || [ -e "$target$interp" ] || fail "$1's interpreter $interp is not in the image"
    for lib in $(readelf --dynamic "$file" | sed -n 's/.*(NEEDED).*\[\(.*\)\]/\1/p'); do
        [ -e "$target/lib/$lib" ] || [ -e "$target/usr/lib/$lib" ] ||
            fail "$1 needs $lib, which is not in the image"
    done
}

needed() { # PATH-IN-IMAGE: its NEEDED libraries, sorted, on one line
    readelf --dynamic "$target$1" | sed -n 's/.*(NEEDED).*\[\(.*\)\]/\1/p' | sort | tr '\n' ' ' | sed 's/ $//'
}

# The versions the record reads from Buildroot, read in one call (each call parses all of Buildroot).
VERSIONS_READ="WXWIDGETS_VERSION INDI_VERSION LIBNOVA_VERSION CFITSIO_VERSION OPENCV4_VERSION EIGEN_VERSION
LIBCURL_VERSION LIBUSB_VERSION GTEST_VERSION LIBGTK3_VERSION XSERVER_XORG_SERVER_VERSION MESA3D_VERSION
RPI_VCGENCMD_VERSION XKEYBOARD_CONFIG_VERSION DEJAVU_VERSION RUST_BIN_VERSION"
printvar() { # VARIABLE (one of VERSIONS_READ): its value in Buildroot
    [ -n "${versions_cache:-}" ] ||
        versions_cache="$(br_make -s --no-print-directory printvars VARS="$VERSIONS_READ")"
    sed -n "/^$1=/{s///p;q}" <<<"$versions_cache"
}

# Plays SCENARIO, shortened, under qemu with the image's binaries: its summary on stdout. $1: the
# scenario, $2: its directory, then options for cyclops-phd2-bench.
qemu_play() {
    local scenario="$1" dir="$2" qemu_bin
    shift 2
    qemu_bin="$(command -v qemu-aarch64-static)" || fail "qemu-aarch64-static is missing"
    rm -rf "$dir"
    mkdir -p "$dir" /usr/share/X11/xkb/compiled
    # Under qemu-user, fontconfig does not find its default file through qemu's path translation
    # ("Cannot load default config file: No such file: (null)"): given by its host path.
    FONTCONFIG_FILE="$target/etc/fonts/fonts.conf" "$host_bin/cyclops-phd2-bench" play --dir "$dir" --scenario "$scenario" \
        --xvfb "$qemu_bin -L $target $target/usr/bin/Xvfb" \
        --phd2 "$qemu_bin -L $target $target/usr/bin/phd2.bin" \
        --solve "$qemu_bin -L $target -cpu cortex-a53 $target/usr/bin/cyclops-solve" \
        --frames "$target/usr/share/cyclops-phd2/frames.txt" \
        --profile "$target/etc/$RECORD/PHDGuidingV2" \
        --display 87 --instance 1 --vcgencmd none --no-drop-caches --calm 1 \
        --ready-timeout "$QEMU_READY_S" --connect-timeout "$QEMU_READY_S" \
        --calibration-timeout "$QEMU_CALIBRATION_S" "$@"
}

summary_field() { # SUMMARY LINE-PREFIX KEY: the value of KEY on the first line starting with LINE-PREFIX
    grep -m1 -E "^$2" <<<"$1" | tr ' ' '\n' | sed -n "s/^$3=//p" | head -n 1
}

image_checks() {
    local file qemu_bin out rc dir line kconfig option steps
    qemu_bin="$(command -v qemu-aarch64-static)" || fail "qemu-aarch64-static is missing"

    echo "== PHD2" >&2
    for file in /usr/bin/phd2.bin; do
        elf_check "$file"
    done
    [ -x "$target/usr/bin/phd2" ] || fail "/usr/bin/phd2 (PHD2's wrapper) is not in the image"
    grep -qF 'exec "$0.bin"' "$target/usr/bin/phd2" || fail "/usr/bin/phd2 is not PHD2's wrapper (exec \"\$0.bin\")"
    # (Its version is a wide string in the binary: it is read from its Version event, under qemu, below.)
    phd2_needs="$(needed /usr/bin/phd2.bin)"
    for lib in libwx_gtk3u_core libopencv_core libindiclient libcfitsio libcurl libusb-1.0 libX11; do
        grep -qE "(^| )$lib" <<<"$phd2_needs" || fail "phd2.bin does not link $lib: $phd2_needs"
    done
    # GTK 3 comes through wxWidgets' GTK 3 port.
    file="$(find "$target/usr/lib" -maxdepth 1 -name 'libwx_gtk3u_core-*.so.*' -type f | head -n 1)"
    [ -n "$file" ] || fail "no libwx_gtk3u_core in /usr/lib"
    readelf --dynamic "$file" | grep -qE 'NEEDED.*\[libgtk-3\.so' || fail "$(basename "$file") does not link GTK 3"
    if grep -qiE '(asiCamera2|toupcam|qhyccd|SVBCameraSDK|PlayerOneCamera|ogmacam)' <<<"$phd2_needs"; then
        fail "phd2.bin links a camera vendor's SDK: built without OPENSOURCE_ONLY?"
    fi
    phd2_line="PHD2 $CYCLOPS_PHD2_VERSION (tag v$CYCLOPS_PHD2_VERSION, commit $CYCLOPS_PHD2_COMMIT, archive sha256 $(awk '/phd2-.*tar.gz$/ { print $2 }' "$EXTERNAL_DIR/package/phd2/phd2.hash")), OPENSOURCE_ONLY; /usr/bin/phd2.bin sha256 $(sha256sum "$target/usr/bin/phd2.bin" | cut -d' ' -f1); needs: $phd2_needs"
    echo "$phd2_line" >&2

    echo "== the display" >&2
    elf_check /usr/bin/Xvfb
    elf_check /usr/bin/xkbcomp
    [ -d "$target/usr/share/X11/xkb/rules" ] || fail "no keyboard data (/usr/share/X11/xkb/rules) in the image"
    find "$target/usr/share/fonts" -name '*.ttf' | grep -q . || fail "no TrueType font in the image (GTK draws with one)"
    out="$("$qemu_bin" -L "$target" "$target/usr/bin/xkbcomp" -version 2>&1)" ||
        fail "the image's xkbcomp does not run under qemu: $out"
    xkbcomp_version="$(sed -n 1p <<<"$out")"
    # Xvfb has no -version: its usage, under qemu, says it runs.
    out="$("$qemu_bin" -L "$target" "$target/usr/bin/Xvfb" -help 2>&1 || true)"
    grep -qE '^use: X \[:<display>\]' <<<"$out" || {
        echo "$out" >&2
        fail "the image's Xvfb does not run under qemu (-help)"
    }
    xvfb_version="X.Org $(printvar XSERVER_XORG_SERVER_VERSION), runs under qemu"
    display_line="display: Xvfb ($xvfb_version), xkbcomp ($xkbcomp_version), xkeyboard-config $(printvar XKEYBOARD_CONFIG_VERSION), X.org server $(printvar XSERVER_XORG_SERVER_VERSION), GTK $(printvar LIBGTK3_VERSION) (X11), Mesa $(printvar MESA3D_VERSION) (GLX, softpipe: for GTK's build, PHD2 draws nothing with OpenGL), fonts DejaVu $(printvar DEJAVU_VERSION)"
    echo "$display_line" >&2

    echo "== the profile" >&2
    for file in "/etc/$RECORD/PHDGuidingV2" /root/.PHDGuidingV2; do
        cmp -s "$target$file" "$EXTERNAL_DIR/board/zero2w-phd2/PHDGuidingV2" ||
            fail "$file is not board/zero2w-phd2/PHDGuidingV2"
    done
    for line in 'ConfigVersion=2001' 'currentProfile=1' '[profile/1/camera]' 'LastMenuChoice=Simulator' '[profile/1/scope]' 'LastMenuChoice=On-camera'; do
        grep -qxF "$line" "$target/etc/$RECORD/PHDGuidingV2" || fail "the profile has no line '$line'"
    done
    profile_line="profile: /etc/$RECORD/PHDGuidingV2 = /root/.PHDGuidingV2 (sha256 $(sha256sum "$target/etc/$RECORD/PHDGuidingV2" | cut -d' ' -f1)): camera Simulator, mount On-camera, update check off"

    echo "== the programs, built by the pinned rustc" >&2
    for program in cyclops-phd2-bench cyclops-solve; do
        elf_check "/usr/bin/$program"
        readelf -p .comment "$OUT_DIR/build/cyclops-phd2-bench/$program" | grep -qF "rustc version $RUST_TOOLCHAIN " ||
            fail "$program's .comment does not name rustc $RUST_TOOLCHAIN"
    done
    grep -qaF "$CYCLOPS_COMMIT" "$target/usr/bin/cyclops-phd2-bench" || fail "cyclops-phd2-bench does not carry the commit $CYCLOPS_COMMIT"
    for file in "/usr/share/cyclops-phd2/frames.txt" /usr/share/cyclops-phd2/db/imx296-16mm.t3db /usr/share/cyclops-phd2/db/imx296-16mm.record; do
        [ -s "$target$file" ] || fail "$file is not in the image"
    done
    [ "$(grep -c '^image=imx296-' "$target/usr/share/cyclops-phd2/frames.txt")" -ge 2 ] ||
        fail "frames.txt lists fewer than two IMX296 frames"
    "$host_bin/cyclops-stardb" check "$target/usr/share/cyclops-phd2/db/imx296-16mm.t3db" >&2 ||
        fail "the database in the image does not match its record"
    dir="$(mktemp -d)"
    echo "variant=image target=aarch64-unknown-linux-gnu linkage=dynamic libc=glibc linker=cc cargo_env=\"\" rustflags=\"\" binary=$target/usr/bin/cyclops-solve size=0 sha256=- checked=- about=\"the image's\"" >"$dir/variants.txt"
    solve_verify="$("$CYCLOPS_BENCH_HOST" verify --variants "$dir/variants.txt" \
        --frames "$target/usr/share/cyclops-phd2/frames.txt" --variant image \
        --wrapper "$qemu_bin -L $target -cpu cortex-a53")" || {
        echo "$solve_verify" >&2
        fail "the image's cyclops-solve, under qemu, is not right on every frame"
    }
    rm -rf "$dir"
    grep -E '^(pass|verify) ' <<<"$solve_verify" >&2

    echo "== the start-up" >&2
    for file in /etc/init.d/S90cyclops-phd2 /etc/init.d/S95cyclops-phd2-run; do
        [ -x "$target$file" ] || fail "$file is not in the image, or not executable"
    done
    grep -qF 'cyclops-phd2-bench serve' "$target/etc/init.d/S90cyclops-phd2" 2>/dev/null ||
        grep -qF '$DAEMON serve' "$target/etc/init.d/S90cyclops-phd2" || fail "S90cyclops-phd2 does not start the page"
    grep -qF '$DAEMON run --settle 30' "$target/etc/init.d/S95cyclops-phd2-run" || fail "S95cyclops-phd2-run does not start the scenarios"

    echo "== vcgencmd and the board's readings" >&2
    elf_check /usr/bin/vcgencmd
    kconfig="$OUT_DIR/build/linux-custom/.config"
    [ -s "$kconfig" ] || fail "no kernel configuration at $kconfig"
    for option in 'CONFIG_BCM_VCIO=[ym]' 'CONFIG_BCM2835_THERMAL=[ym]' 'CONFIG_ARM_RASPBERRYPI_CPUFREQ=[ym]' \
        'CONFIG_SENSORS_RASPBERRYPI_HWMON=[ym]'; do
        grep -qxE "$option" "$kconfig" || fail "the kernel's configuration lacks $option"
    done
    board_line="board readings: vcgencmd get_throttled (raspberrypi/utils $(printvar RPI_VCGENCMD_VERSION), /dev/vcio: CONFIG_BCM_VCIO=$(sed -n 's/^CONFIG_BCM_VCIO=//p' "$kconfig")), the SoC's temperature (bcm2835_thermal), cpufreq, the under-voltage alarm (raspberrypi-hwmon)"

    echo "== nothing of the other images" >&2
    for file in /usr/bin/ostserver /usr/sbin/nginx /usr/bin/cyclops-bench \
        /usr/lib/cyclops-bench /usr/bin/cyclops-capture /usr/bin/shc_cyclops_teenastro /usr/bin/cyclops-lx200; do
        [ ! -e "$target$file" ] || fail "$file is in the PHD2 measurement image"
    done
    [ ! -e "$target/etc/init.d/S40xorg" ] || fail "/etc/init.d/S40xorg is in the image: Xorg would start at boot"
    if grep -rlE '(/usr/bin/Xorg|/usr/bin/X )' "$target/etc/init.d" >&2; then
        fail "something in /etc/init.d starts Xorg: the only X server is the Xvfb of each scenario"
    fi
    if grep -rlE 'indiserver' "$target/etc/init.d" >&2; then
        fail "something in /etc/init.d starts indiserver: the PHD2 profile has no INDI device"
    fi

    echo "== PHD2 under qemu, on the image's Xvfb, with the delivered profile: scenario loop, shortened" >&2
    qemu_dir="$WORK_DIR/qemu-play"
    rc=0
    loop_summary="$(qemu_play loop "$qemu_dir/loop" --loop "$QEMU_LOOP_S")" || rc=$?
    echo "$loop_summary" >&2
    if [ "$rc" != 0 ]; then
        tail -n 40 "$qemu_dir/loop/xvfb.log" "$qemu_dir/loop/phd2.log" >&2 2>/dev/null || true
        fail "PHD2, under qemu with the delivered profile, did not play the loop (exit $rc)"
    fi
    grep -qE '^profile .*camera=Simulator mount="On Camera"' <<<"$loop_summary" ||
        fail "PHD2's API, under qemu, does not name the profile's equipment (camera Simulator, mount On Camera)"
    grep -qxE 'camera frame=752x580' <<<"$loop_summary" || fail "the simulator's frame, under qemu, is not 752x580"
    grep -qF '"PHDVersion":"'"$CYCLOPS_PHD2_VERSION"'"' "$qemu_dir/loop/events.txt" ||
        fail "PHD2's Version event, under qemu, does not say $CYCLOPS_PHD2_VERSION"
    steps="$(summary_field "$loop_summary" 'cadence event=LoopingExposures' steps)"
    [ "${steps:-0}" -ge 2 ] || fail "PHD2, under qemu, gave ${steps:-no} LoopingExposures while looping"
    qemu_loop_line="loop: $(grep -E '^(xvfb|phd2|profile|equipment|looping|camera) ' <<<"$loop_summary" | paste -sd ';' | sed 's/;/; /g')"
    echo "$qemu_loop_line" >&2

    echo "== PHD2 under qemu: scenario guide-solve, shortened (a calibration, guiding, cyclops-solve beside)" >&2
    rc=0
    guide_summary="$(qemu_play guide-solve "$qemu_dir/guide-solve" --guide "$QEMU_GUIDE_S")" || rc=$?
    echo "$guide_summary" >&2
    if [ "$rc" != 0 ]; then
        tail -n 40 "$qemu_dir/guide-solve/phd2.log" "$qemu_dir/guide-solve/solve.err" >&2 2>/dev/null || true
        fail "PHD2, under qemu, did not calibrate and guide beside cyclops-solve (exit $rc)"
    fi
    steps="$(summary_field "$guide_summary" 'cadence event=GuideStep' steps)"
    [ "${steps:-0}" -ge 2 ] || fail "PHD2, under qemu, gave ${steps:-no} GuideStep while guiding"
    [ "$(summary_field "$guide_summary" 'solve ' right)" -ge 1 ] 2>/dev/null ||
        fail "cyclops-solve, under qemu beside PHD2, answered no frame right"
    qemu_guide_line="guide-solve: $(grep -E '^(calibration|guiding|solve) ' <<<"$guide_summary" | paste -sd ';' | sed 's/;/; /g')"
    echo "$qemu_guide_line" >&2

    echo "== the record" >&2
    [ -s "$target/etc/$RECORD/build.txt" ] || fail "no /etc/$RECORD/build.txt in the image"
    for line in "commit: $CYCLOPS_COMMIT" "rustc: $rustc_version"; do
        grep -qxF "$line" "$target/etc/$RECORD/build.txt" || fail "/etc/$RECORD/build.txt does not say '$line'"
    done
    grep -qF "phd2: $CYCLOPS_PHD2_VERSION (tag v$CYCLOPS_PHD2_VERSION, commit $CYCLOPS_PHD2_COMMIT)" "$target/etc/$RECORD/build.txt" ||
        fail "/etc/$RECORD/build.txt does not name PHD2's version and commit"

    echo "== the root filesystem" >&2
    local fs="$images/rootfs.ext4" dumpe2fs_bin header blocks free size
    [ -s "$fs" ] || fail "no rootfs.ext4 in $images"
    dumpe2fs_bin="$(command -v dumpe2fs || echo "$OUT_DIR/host/sbin/dumpe2fs")"
    header="$("$dumpe2fs_bin" -h "$fs" 2>/dev/null)" || fail "dumpe2fs cannot read $fs"
    blocks="$(sed -n 's/^Block count:[[:space:]]*//p' <<<"$header")"
    free="$(sed -n 's/^Free blocks:[[:space:]]*//p' <<<"$header")"
    size="$(sed -n 's/^Block size:[[:space:]]*//p' <<<"$header")"
    [ -n "$blocks" ] && [ -n "$free" ] && [ -n "$size" ] || fail "cannot read the size of $fs"
    rootfs_line="root filesystem (ext4): $((blocks * size / 1048576)) MiB, $(((blocks - free) * size / 1048576)) MiB used, $((free * size / 1048576)) MiB free (at least $ROOTFS_MIN_FREE_MB MiB required)"
    echo "$rootfs_line" >&2
    [ $((free * size / 1048576)) -ge "$ROOTFS_MIN_FREE_MB" ] ||
        fail "the root filesystem keeps $((free * size / 1048576)) MiB free, under $ROOTFS_MIN_FREE_MB: raise BR2_TARGET_ROOTFS_EXT2_SIZE"
}

# The versions and sums of what PHD2 is built with, from Buildroot and this tree, on stdout.
dependencies_info() {
    local pkg name version hashfile candidate origin sums
    echo "PHD2's dependencies, as built (version; the sha256 of each archive, from its .hash file):"
    for pkg in wxwidgets:WXWIDGETS indi:INDI libnova:LIBNOVA cfitsio:CFITSIO opencv4:OPENCV4 eigen:EIGEN \
        libcurl:LIBCURL libusb:LIBUSB gtest:GTEST libgtk3:LIBGTK3 x11r7/xserver_xorg-server:XSERVER_XORG_SERVER \
        mesa3d:MESA3D rpi-vcgencmd:RPI_VCGENCMD; do
        name="${pkg%%:*}"
        version="$(printvar "${pkg#*:}_VERSION")"
        hashfile="" origin=""
        for candidate in "$EXTERNAL_DIR/package/$name" "$SRC_DIR/package/$name"; do
            if [ -s "$candidate/$(basename "$name").hash" ]; then
                hashfile="$candidate/$(basename "$name").hash"
                origin="$([[ "$candidate" == "$EXTERNAL_DIR"* ]] && echo br2-external || echo "Buildroot $BUILDROOT_VERSION")"
                break
            fi
        done
        [ -n "$hashfile" ] || fail "no hash file for $name"
        sums="$(awk '$1 == "sha256" && tolower($3) !~ /(licen[cs]e|copying|gpl|\/mit$)/ { print $3 " " $2 }' "$hashfile" | paste -sd ',' | sed 's/,/, /g')"
        echo "  $(basename "$name") $version ($origin): $sums"
    done
}

# BUILD-INFO.txt, on stdout.
image_build_info() {
    local hostname
    hostname="$(cat "$target/etc/hostname")"
    echo "Cyclops, the PHD2 measurement image (#195), for the Raspberry Pi Zero 2 W, 64-bit (Buildroot)"
    echo "buildroot: $BUILDROOT_VERSION (buildroot-$BUILDROOT_VERSION.tar.xz, sha256 $BUILDROOT_SHA256)"
    echo "defconfig: image/br2-external/configs/$DEFCONFIG"
    echo "commit (cyclops): $CYCLOPS_COMMIT"
    echo "rustc: $rustc_version (the Cyclops programs); Buildroot's host Rust $(printvar RUST_BIN_VERSION) builds host-librsvg only, for GTK"
    echo "added to Buildroot (br2-external): phd2, wxwidgets, rpi-vcgencmd, cyclops-phd2-bench; from the tree already: indi, libnova, cfitsio"
    echo "$phd2_line"
    dependencies_info
    echo "$display_line"
    echo "$profile_line"
    echo "simulator: PHD2's camera simulator makes the frames, 752x580 — fixed in PHD2 2.6.14 (src/gear_simulator.cpp:91-92, no setting), not the IMX296's 1456x1088"
    echo "under qemu-user, the image's Xvfb, PHD2 and cyclops-solve (cyclops-phd2-bench play, shortened; the keymap compiled by the build machine's xkbcomp):"
    echo "  $qemu_loop_line"
    echo "  $qemu_guide_line"
    echo "cyclops-phd2-bench sha256: $(sha256sum "$target/usr/bin/cyclops-phd2-bench" | cut -d' ' -f1)"
    echo "cyclops-solve sha256: $(sha256sum "$target/usr/bin/cyclops-solve" | cut -d' ' -f1); under qemu-aarch64 -cpu cortex-a53, in the image:"
    grep -E '^(pass|verify) ' <<<"$solve_verify" | sed 's/^/  /'
    echo "database /usr/share/cyclops-phd2/db/imx296-16mm.t3db: $(stat -c %s "$target/usr/share/cyclops-phd2/db/imx296-16mm.t3db") bytes, sha256 $(sha256sum "$target/usr/share/cyclops-phd2/db/imx296-16mm.t3db" | cut -d' ' -f1)"
    echo "$board_line"
    echo "hostname: $hostname (http://$hostname.local/), the page on port 80"
    echo "$ssh_line"
    echo "$wifi_line"
    echo "$uart_line"
    echo "$rootfs_line"
    echo "image glibc: $image_glibc"
    echo "phd2.bin needs glibc: GLIBC_$main_glibc"
    echo "newest glibc needed by any binary of the image: GLIBC_$image_max_glibc ($image_max_glibc_file)"
    echo "build: Buildroot's make $build_seconds s; the whole script $(($(date +%s) - script_start)) s"
    echo "sdcard.img: $img_bytes bytes, sha256 $(sha256sum "$images/sdcard.img" | cut -d' ' -f1)"
    echo "$IMAGE_NAME.img.xz: $(stat -c %s "$ARTIFACT_DIR/$IMAGE_NAME.img.xz") bytes, sha256 $(sha256sum "$ARTIFACT_DIR/$IMAGE_NAME.img.xz" | cut -d' ' -f1)"
}
