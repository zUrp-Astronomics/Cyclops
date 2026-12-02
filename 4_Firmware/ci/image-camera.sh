# SOURCE: cyclops — 4_Firmware/ci/image-camera.sh, the camera's stack of the images that carry it: its steps and checks for build-image.sh
# AUTHOR: engineer
# DATE: 2026-10-17 (#124: taken out of ci/image-ost.sh, unchanged, for the product image and the
# hand controller's image)
# STATUS: active
#
# Sourced by ci/image-ost.sh (the product image, `cyclops`) and ci/image-shc.sh (the hand
# controller's image, `cyclops-shc`, which carries the same stack since #124, for the trial E-0 on
# the card), after they set DEFAULT_WORK_DIR; its functions run in build-image.sh's shell, with its
# variables (target, images, OUT_DIR, WORK_DIR, DL_DIR, EXTERNAL_DIR, br_make, fail). The camera's
# stack is the same in both images, built the same way — the packages rpi-libcamera and
# cyclops-camera, GNU time, the IMX296 turned on in config.txt — and checked the same way, here:
# what was ci/image-ost.sh's alone, moved without a change, so that the product image's build does
# what it did.
#
# Before the build (camera_prepare, from the image's image_prepare): the tag of libcamera checked,
# on github.com, to still name the commit rpi-libcamera.mk pins (a tag can move: it is then
# re-pinned on purpose, never followed); the pinned Rust and its aarch64 target; the databases, by
# ci/bench-data.sh as for the measurement image (its frames serve the check of cyclops-solve under
# qemu below). camera_before_build: Buildroot's own Rust refused, cyclops-camera rebuilt every time
# (it has no version).
#
# The checks (camera_checks), each failing the build:
# - libcamera: the version the staging directory declares (version.h, libcamera.pc) is the tag's;
#   every header it installed is, byte for byte, the tag's source or what the tag's own build
#   generated; and they declare the API vendor/ is patched for (no PixelArraySize, no
#   PixelArrayOpticalBlackRectangles; PixelArrayArea, PixelArrayReadableArea, PipelineHandler —
#   vendor/README.md). In the image: the libraries, carrying the tag's version, the rpi/vc4 IPA
#   with a signature that matches it (else libcamera would isolate it in another process), the
#   tuning files of the IMX296 and IMX477, cam — which, run under qemu, reports the tag's version;
# - cyclops-capture: aarch64, built by the pinned rustc, linked against libcamera.so.0.7, and,
#   run under qemu in the image's root filesystem, every library it needs resolved in the image —
#   libcamera from the image's /usr/lib — and its `help` answered;
# - cyclops-solve: aarch64, built by the pinned rustc, and, run under qemu (cortex-a53) in the
#   image's root filesystem, right on every frame of ci/bench-data.sh — each solved at its
#   pointing within 0.01° (cyclops-bench verify, as for the measurement's variants);
# - the databases, each matching its record (cyclops-stardb check); GNU time;
# - the kernel: the camera's drivers (imx296, imx477, unicam, the ISP) built and in the image, the
#   CMA heap libcamera allocates from, the SoC's thermal zone, the PL011's driver built in; the
#   overlays imx296.dtbo and imx477.dtbo on the boot partition, config.txt naming imx296 alone,
#   camera_auto_detect off.
# rootfs_checks: the root filesystem keeps at least ROOTFS_MIN_FREE_MB free, read in rootfs.ext4
# itself — room for the frames the procedures on the card write in /root (the camera trial's,
# about 140 MB, and the plate-solving measurement's synthetic ones); its use goes in BUILD-INFO.txt.
#
# camera_build_info prints the camera's lines of BUILD-INFO.txt: libcamera, its headers, cam under
# qemu, each program's libraries and SHA-256 (the procedures compare the card's with them), what
# cyclops-solve answered under qemu, the databases, the kernel's camera modules, the camera's lines
# of config.txt. The card's record of the camera (/etc/<record>/build.txt) is written by
# board/zero2w-camera/camera-record.sh, which both images' post-build scripts call.
#
# The image's script needs, besides these functions: IMAGE_HOST_PACKAGES holding
# CAMERA_HOST_PACKAGES, and camera_checks called before its own record and config.txt checks.

# libclang-dev: bindgen, which libcamera-sys runs to generate its bindings (Buildroot has no
# libclang; build-pi.sh takes Debian's the same way). e2fsprogs: dumpe2fs, which reads the root
# filesystem's free space.
CAMERA_HOST_PACKAGES=(libclang-dev e2fsprogs)
DATA_DIR="${IMAGE_WORK_DIR:-$DEFAULT_WORK_DIR}/camera-data"
# The room the root filesystem must keep: a camera trial's frames (about 140 MB), and margin.
ROOTFS_MIN_FREE_MB=256
# The tag rpi-libcamera.mk pins, and its commit: read from the package, written once.
LIBCAMERA_MK="$FIRMWARE_DIR/image/br2-external/package/rpi-libcamera/rpi-libcamera.mk"
LIBCAMERA_TAG="$(sed -n 's/^RPI_LIBCAMERA_TAG = //p' "$LIBCAMERA_MK")"
LIBCAMERA_COMMIT="$(sed -n 's/^RPI_LIBCAMERA_VERSION = //p' "$LIBCAMERA_MK")"
LIBCAMERA_REPO="$(sed -n 's/^RPI_LIBCAMERA_SITE = //p' "$LIBCAMERA_MK")"

camera_prepare() {
    [ -n "$LIBCAMERA_TAG" ] && [ -n "$LIBCAMERA_COMMIT" ] && [ -n "$LIBCAMERA_REPO" ] ||
        fail "cannot read the tag, commit and site of $LIBCAMERA_MK"
    echo "== libcamera: $LIBCAMERA_TAG of $LIBCAMERA_REPO" >&2
    local refs
    refs="$(git ls-remote "$LIBCAMERA_REPO" "refs/tags/$LIBCAMERA_TAG" "refs/tags/$LIBCAMERA_TAG^{}")" ||
        fail "cannot read the tags of $LIBCAMERA_REPO"
    # A lightweight tag names its commit; an annotated one has a ^{} line, which must be it.
    local named
    named="$(awk -v tag="refs/tags/$LIBCAMERA_TAG" '$2 == tag "^{}" { peeled = $1 } $2 == tag { direct = $1 }
        END { print (peeled != "" ? peeled : direct) }' <<<"$refs")"
    [ "$named" = "$LIBCAMERA_COMMIT" ] ||
        fail "the tag $LIBCAMERA_TAG names '${named:-nothing}', not the pinned commit $LIBCAMERA_COMMIT: re-pin rpi-libcamera on purpose"
    echo "$LIBCAMERA_TAG names $LIBCAMERA_COMMIT, the pinned commit" >&2

    echo "== Rust" >&2
    # shellcheck source=/dev/null
    source "$FIRMWARE_DIR/ci/rust-env.sh"
    rustup target add --toolchain "$RUST_TOOLCHAIN" aarch64-unknown-linux-gnu >&2
    rustc_version="$(cd "$FIRMWARE_DIR" && rustc --version)"
    echo "rustc for cyclops-capture and cyclops-solve: $rustc_version" >&2
    case "$rustc_version" in
        "rustc $RUST_TOOLCHAIN "*) ;;
        *) fail "rustc in $FIRMWARE_DIR is '$rustc_version', not the pinned $RUST_TOOLCHAIN" ;;
    esac
    export CYCLOPS_RUSTC="$rustc_version"

    echo "== the databases (ci/bench-data.sh)" >&2
    local data_start
    data_start=$(date +%s)
    camera_bench_host="$(CYCLOPS_HOST_TARGET_DIR="$WORK_DIR/host-target" \
        bash "$FIRMWARE_DIR/ci/bench-data.sh" "$DATA_DIR" "$DL_DIR/cyclops-catalogue" | tail -n 1)"
    [ -x "$camera_bench_host" ] || fail "bench-data.sh gave no cyclops-bench for the build machine"
    stardb_host="$(dirname "$camera_bench_host")/cyclops-stardb"
    export CYCLOPS_CAMERA_DATA="$DATA_DIR"
    echo "databases: $(($(date +%s) - data_start)) s" >&2
}

# cyclops-camera has no version: Buildroot would not see a change of the workspace. It is rebuilt
# every time. The Rust is never Buildroot's.
camera_before_build() {
    if grep -qE '^BR2_PACKAGE_HOST_RUST(C|_BIN)?=y' "$OUT_DIR/.config"; then
        fail "Buildroot's own Rust is enabled: the Rust binaries must be built by the pinned $RUST_TOOLCHAIN"
    fi
    rm -rf "$OUT_DIR/build/cyclops-camera"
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

camera_needed() { # PATH-IN-IMAGE: its NEEDED libraries, sorted, on one line
    readelf --dynamic "$target$1" | sed -n 's/.*(NEEDED).*\[\(.*\)\]/\1/p' | sort | tr '\n' ' ' | sed 's/ $//'
}

# The camera's stack: libcamera, the two programs, the databases, GNU time, the kernel, the boot.
camera_checks() {
    echo "== the camera's stack" >&2
    # (build-image.sh's boot_config comes after image_checks.)
    camera_config="$images/rpi-firmware/config.txt"
    [ -s "$camera_config" ] || fail "no config.txt in $images/rpi-firmware"
    local staging lc_build lc_src rel header generated=0 from_source=0
    # Buildroot's own STAGING_DIR (its output/staging link is not always made).
    staging="$(br_make -s --no-print-directory printvars VARS=STAGING_DIR | sed -n 's/^STAGING_DIR=//p')"
    [ -d "$staging/usr/include" ] || fail "cannot find Buildroot's staging directory ('$staging')"
    local qemu=(qemu-aarch64-static -L "$target")

    # libcamera, as the build saw it: the staging directory.
    lc_build="$(echo "$OUT_DIR"/build/rpi-libcamera-*)"
    [ -d "$lc_build" ] && [ "$(basename "$lc_build")" = "rpi-libcamera-$LIBCAMERA_COMMIT" ] ||
        fail "the build directory of rpi-libcamera is not rpi-libcamera-$LIBCAMERA_COMMIT: $lc_build"
    lc_src="$lc_build/include/libcamera"
    local version_h="$staging/usr/include/libcamera/libcamera/version.h"
    [ -s "$version_h" ] || fail "no libcamera/version.h in the staging directory"
    lc_header_version="$(sed -n 's/^#define LIBCAMERA_VERSION_\(MAJOR\|MINOR\|PATCH\)[[:space:]]*\([0-9]*\).*/\2/p' "$version_h" | paste -sd .)"
    [ "$lc_header_version" = 0.7.2 ] || fail "version.h declares libcamera $lc_header_version, not 0.7.2"
    grep -qx 'Version: 0.7.2' "$staging/usr/lib/pkgconfig/libcamera.pc" ||
        fail "libcamera.pc does not say Version: 0.7.2"
    # Every installed header: the tag's own file, or what its build generated (control_ids.h,
    # property_ids.h, version.h, the IPA interfaces...), byte for byte.
    while IFS= read -r -d '' header; do
        rel="${header#"$staging/usr/include/libcamera/libcamera/"}"
        if [ -f "$lc_src/$rel" ]; then
            cmp -s "$header" "$lc_src/$rel" || fail "the installed header libcamera/$rel differs from the tag's"
            from_source=$((from_source + 1))
        elif [ -f "$lc_build/buildroot-build/include/libcamera/$rel" ]; then
            cmp -s "$header" "$lc_build/buildroot-build/include/libcamera/$rel" ||
                fail "the installed header libcamera/$rel differs from the one the tag's build generated"
            generated=$((generated + 1))
        else
            fail "the installed header libcamera/$rel is neither in the tag's source nor generated by its build"
        fi
    done < <(find "$staging/usr/include/libcamera/libcamera" -type f -print0)
    [ "$from_source" -gt 0 ] && [ "$generated" -gt 0 ] || fail "no libcamera header checked ($from_source, $generated)"
    lc_headers="$((from_source + generated)) headers: $from_source the tag's own, $generated generated by its build"
    local property_ids="$staging/usr/include/libcamera/libcamera/property_ids.h" property
    [ -s "$property_ids" ] || fail "no property_ids.h in the staging directory"
    for property in PixelArraySize PixelArrayOpticalBlackRectangles; do
        ! grep -qE "\\b$property\\b" "$property_ids" ||
            fail "property_ids.h declares $property: not the API vendor/ is patched for (vendor/README.md)"
    done
    for property in PixelArrayArea PixelArrayReadableArea PipelineHandler; do
        grep -qE "\\b$property\\b" "$property_ids" ||
            fail "property_ids.h does not declare $property: not the API vendor/ is patched for (vendor/README.md)"
    done
    echo "libcamera headers: $lc_headers; properties as vendor/ expects" >&2

    # libcamera in the image: its libraries, its IPA and their signature, the tuning files, cam.
    local lib
    for lib in libcamera.so.0.7 libcamera-base.so.0.7; do
        [ -e "$target/usr/lib/$lib" ] || fail "/usr/lib/$lib is not in the image"
    done
    elf_check "/usr/lib/$(readlink "$target/usr/lib/libcamera.so.0.7")"
    grep -qaF "$(cat "$lc_build/.tarball-version")" "$target/usr/lib/libcamera.so.0.7" ||
        fail "libcamera.so.0.7 does not carry the version $(cat "$lc_build/.tarball-version")"
    local ipa="$target/usr/lib/libcamera/ipa/ipa_rpi_vc4.so" key openssl_bin
    elf_check /usr/lib/libcamera/ipa/ipa_rpi_vc4.so
    [ -s "$ipa.sign" ] || fail "the rpi/vc4 IPA has no signature: libcamera would isolate it in another process"
    key="$lc_build/buildroot-build/src/ipa-priv-key.pem"
    [ -s "$key" ] || fail "no IPA signing key in rpi-libcamera's build directory"
    openssl_bin="$(command -v openssl || echo "$OUT_DIR/host/bin/openssl")"
    "$openssl_bin" pkey -in "$key" -pubout -out "$WORK_DIR/ipa-pub-key.pem" 2>/dev/null ||
        fail "cannot read the IPA signing key"
    "$openssl_bin" dgst -sha256 -verify "$WORK_DIR/ipa-pub-key.pem" -signature "$ipa.sign" "$ipa" >/dev/null ||
        fail "the rpi/vc4 IPA in the image does not match its signature (stripped after signing?)"
    if find "$target/usr/lib/libcamera/ipa" -name 'ipa_*.so' ! -name ipa_rpi_vc4.so | grep . >&2; then
        fail "IPA modules other than rpi/vc4 are in the image"
    fi
    local tuning
    for tuning in imx296.json imx296_mono.json imx477.json; do
        [ -s "$target/usr/share/libcamera/ipa/rpi/vc4/$tuning" ] ||
            fail "the tuning file rpi/vc4/$tuning is not in the image"
    done
    elf_check /usr/bin/cam
    lc_cam_version="$("${qemu[@]}" "$target/usr/bin/cam" --version 2>&1 || true)"
    # (CameraManager::version() is "v" and the version: `libcamera version v0.7.2+rpt20261009`.)
    grep -qxF "libcamera version v$(cat "$lc_build/.tarball-version")" <<<"$lc_cam_version" || {
        echo "$lc_cam_version" >&2
        fail "cam, under qemu, does not report libcamera v$(cat "$lc_build/.tarball-version")"
    }
    echo "cam under qemu: $lc_cam_version" >&2

    # cyclops-capture: built by the pinned rustc, linked against the image's libcamera.
    local build="$OUT_DIR/build/cyclops-camera" program
    build_txt="$build/build.txt"
    [ -s "$build_txt" ] || fail "no build.txt in $build"
    for program in cyclops-capture cyclops-solve; do
        elf_check "/usr/bin/$program"
        readelf -p .comment "$build/$program" | grep -F "rustc version $RUST_TOOLCHAIN " >/dev/null ||
            fail "$program's .comment does not name rustc $RUST_TOOLCHAIN"
    done
    capture_needs="$(camera_needed /usr/bin/cyclops-capture)"
    case " $capture_needs " in
        *" libcamera.so.0.7 "*) ;;
        *) fail "cyclops-capture does not link libcamera.so.0.7 (it needs: $capture_needs)" ;;
    esac
    solve_needs="$(camera_needed /usr/bin/cyclops-solve)"
    # The image's dynamic loader, under qemu in the image's root filesystem, resolves every library.
    capture_resolved="$("${qemu[@]}" -E LD_TRACE_LOADED_OBJECTS=1 "$target/usr/bin/cyclops-capture" 2>&1)" || {
        echo "$capture_resolved" >&2
        fail "the image's loader could not trace cyclops-capture under qemu"
    }
    if grep -F 'not found' <<<"$capture_resolved" >&2; then
        fail "libraries of cyclops-capture are not found in the image"
    fi
    # (The loader may spell its directory /lib64 or /usr/lib64: links to /lib and /usr/lib here.)
    local resolved_lib
    resolved_lib="$(sed -n 's#^[[:space:]]*libcamera\.so\.0\.7 => \(/[^ ]*\) (.*#\1#p' <<<"$capture_resolved")"
    case "$resolved_lib" in
        /usr/lib/libcamera.so.0.7 | /lib/../usr/lib/libcamera.so.0.7 | /usr/lib64/libcamera.so.0.7) ;;
        *)
            echo "$capture_resolved" >&2
            fail "cyclops-capture does not resolve libcamera.so.0.7 to the image's /usr/lib (it resolves '$resolved_lib')"
            ;;
    esac
    [ "$(realpath "$target$resolved_lib")" = "$(realpath "$target/usr/lib/libcamera.so.0.7")" ] ||
        fail "cyclops-capture's libcamera.so.0.7, $resolved_lib, is not the image's /usr/lib/libcamera.so.0.7"
    echo "cyclops-capture, its libraries as the image's loader resolves them:" >&2
    echo "$capture_resolved" >&2
    local help
    help="$("${qemu[@]}" "$target/usr/bin/cyclops-capture" help 2>&1)" ||
        fail "cyclops-capture help, under qemu in the image, did not exit 0: $help"
    grep -qF 'cyclops-capture capture' <<<"$help" || fail "cyclops-capture help does not print its usage: $help"

    # cyclops-solve: right under qemu on every frame of bench-data.sh.
    local manifest="$WORK_DIR/camera-solve-variant.txt"
    printf 'variant=image target=aarch64-unknown-linux-gnu linkage=dynamic libc=glibc linker="Buildroot'"'"'s aarch64 gcc" cargo_env="" rustflags="" binary=%s size=0 sha256=- checked=- about="the cyclops-solve of %s"\n' \
        "$target/usr/bin/cyclops-solve" "$IMAGE_NAME" >"$manifest"
    echo "== the image's cyclops-solve under qemu-aarch64 -cpu cortex-a53, on every frame" >&2
    solve_verify="$WORK_DIR/camera-solve-verify.txt"
    if ! "$camera_bench_host" verify --variants "$manifest" --frames "$DATA_DIR/frames.txt" \
        --variant image --wrapper "qemu-aarch64-static -cpu cortex-a53 -L $target" >"$solve_verify" 2>&1; then
        cat "$solve_verify" >&2
        fail "the image's cyclops-solve is WRONG under qemu"
    fi
    grep -E '^(pass|verify) ' "$solve_verify" >&2
    grep -q 'verdict=right$' "$solve_verify" || fail "the image's cyclops-solve did not end right under qemu"

    # The databases and GNU time.
    local db="$target/usr/share/cyclops/db" name
    # (CAMERA_DATABASES: the OST-lite measurement image carries the IMX296's alone.)
    for name in ${CAMERA_DATABASES:-imx296-16mm test-20-24}; do
        [ -s "$db/$name.t3db" ] && [ -s "$db/$name.record" ] || fail "the database $name is not in the image"
        "$stardb_host" check "$db/$name.t3db" >&2 || fail "the database $name in the image does not match its record"
    done
    local time_bin="$target/usr/bin/time"
    [ -f "$time_bin" ] && [ ! -L "$time_bin" ] || fail "/usr/bin/time is not GNU time (a link to busybox?)"
    file "$time_bin" | grep 'ARM aarch64' >/dev/null || fail "/usr/bin/time is not an aarch64 executable"
    grep -qaF 'Maximum resident set size' "$time_bin" || fail "/usr/bin/time does not look like GNU time"

    # The kernel: the camera's drivers, the CMA heap, the thermal zone, the mount's UART; the
    # camera's modules in the image.
    local kconfig="$OUT_DIR/build/linux-custom/.config" option module
    [ -s "$kconfig" ] || fail "no kernel configuration at $kconfig"
    for option in 'CONFIG_VIDEO_IMX296=[ym]' 'CONFIG_VIDEO_IMX477=[ym]' 'CONFIG_VIDEO_BCM2835_UNICAM=[ym]' \
        'CONFIG_VIDEO_ISP_BCM2835=[ym]' CONFIG_DMABUF_HEAPS=y CONFIG_DMABUF_HEAPS_CMA=y CONFIG_CMA=y \
        'CONFIG_BCM2835_THERMAL=[ym]' CONFIG_SERIAL_AMBA_PL011=y; do
        grep -qxE "$option" "$kconfig" || fail "the kernel's configuration lacks $option"
    done
    kernel_release="$(cat "$OUT_DIR/build/linux-custom/include/config/kernel.release")"
    camera_modules=""
    # (unicam: the upstream driver, bcm2835-unicam, and Raspberry Pi's legacy one, -legacy.)
    for module in imx296 imx477 'bcm2835-unicam*' bcm2835-isp; do
        local found
        found="$(find "$target/lib/modules/$kernel_release" -name "$module.ko*" -printf '%f ' 2>/dev/null)"
        [ -n "$found" ] || fail "the module $module is not in the image's /lib/modules/$kernel_release"
        camera_modules+="$found"
    done
    # The overlays and config.txt (the UART's: build-image.sh).
    local overlay
    for overlay in imx296 imx477; do
        [ -s "$images/rpi-firmware/overlays/$overlay.dtbo" ] || fail "overlays/$overlay.dtbo is not on the boot partition"
    done
    grep -qx 'dtoverlay=imx296' "$camera_config" || fail "config.txt does not turn the IMX296 on (dtoverlay=imx296)"
    grep -qx 'camera_auto_detect=0' "$camera_config" || fail "config.txt does not turn camera_auto_detect off"
    [ "$(grep -cE '^[[:space:]]*dtoverlay=(imx|ov|arducam)' "$camera_config")" = 1 ] ||
        fail "config.txt names more than one camera overlay"
}

# The root filesystem's room, read in the ext4 image itself.
rootfs_checks() {
    echo "== the root filesystem" >&2
    local fs="$images/rootfs.ext4" dumpe2fs_bin header blocks free size
    [ -s "$fs" ] || fail "no rootfs.ext4 in $images"
    dumpe2fs_bin="$(command -v dumpe2fs || echo "$OUT_DIR/host/sbin/dumpe2fs")"
    header="$("$dumpe2fs_bin" -h "$fs" 2>/dev/null)" || fail "dumpe2fs cannot read $fs"
    blocks="$(sed -n 's/^Block count:[[:space:]]*//p' <<<"$header")"
    free="$(sed -n 's/^Free blocks:[[:space:]]*//p' <<<"$header")"
    size="$(sed -n 's/^Block size:[[:space:]]*//p' <<<"$header")"
    [ -n "$blocks" ] && [ -n "$free" ] && [ -n "$size" ] || fail "cannot read the size of $fs: $header"
    rootfs_line="root filesystem (ext4): $((blocks * size / 1048576)) MiB, $(((blocks - free) * size / 1048576)) MiB used, $((free * size / 1048576)) MiB free (at least $ROOTFS_MIN_FREE_MB MiB required)"
    echo "$rootfs_line" >&2
    [ $((free * size / 1048576)) -ge "$ROOTFS_MIN_FREE_MB" ] ||
        fail "the root filesystem keeps $((free * size / 1048576)) MiB free, under $ROOTFS_MIN_FREE_MB: raise BR2_TARGET_ROOTFS_EXT2_SIZE"
}

# The camera's lines of BUILD-INFO.txt, on stdout (after camera_checks).
camera_build_info() {
    local tarball_sha db
    tarball_sha="$(awk '/git4\.tar\.gz$/ { print $2 }' "$EXTERNAL_DIR/package/rpi-libcamera/rpi-libcamera.hash")"
    echo "libcamera: $LIBCAMERA_TAG ($LIBCAMERA_REPO), commit $LIBCAMERA_COMMIT," \
        "Buildroot tarball rpi-libcamera-$LIBCAMERA_COMMIT-git4.tar.gz sha256 $tarball_sha;" \
        "pipeline and IPA rpi/vc4, cam"
    echo "libcamera headers: version.h $lc_header_version; $lc_headers"
    echo "cam under qemu: $lc_cam_version"
    echo "cyclops-capture: built with the camera feature against that libcamera ($(sed -n 's/^pkg_config_cflags=//p' "$build_txt") $(sed -n 's/^pkg_config_libs=//p' "$build_txt"))"
    echo "cyclops-capture needs at run time: $capture_needs"
    echo "cyclops-capture sha256: $(sha256sum "$target/usr/bin/cyclops-capture" | cut -d' ' -f1)"
    echo "cyclops-solve needs at run time: $solve_needs"
    echo "cyclops-solve sha256: $(sha256sum "$target/usr/bin/cyclops-solve" | cut -d' ' -f1)"
    echo "cyclops-solve under qemu-aarch64 -cpu cortex-a53, in the image:"
    grep -E '^(pass|verify) ' "$solve_verify" | sed 's/^/  /'
    for db in "$target"/usr/share/cyclops/db/*.t3db; do
        echo "database /usr/share/cyclops/db/$(basename "$db"): $(stat -c %s "$db") bytes, sha256 $(sha256sum "$db" | cut -d' ' -f1)"
    done
    echo "kernel: $kernel_release; camera modules: $camera_modules"
    echo "camera: config.txt $(grep -E '^(camera_auto_detect|dtoverlay=imx)' "$camera_config" | paste -sd ' ')" \
        "(the HQ camera: dtoverlay=imx477 instead)"
}
