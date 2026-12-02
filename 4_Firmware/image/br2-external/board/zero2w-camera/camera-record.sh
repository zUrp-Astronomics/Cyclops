# SOURCE: cyclops — 4_Firmware/image/br2-external/board/zero2w-camera/camera-record.sh
# AUTHOR: engineer
# DATE: 2026-10-17 (#124: the camera's lines of board/zero2w-ost/post-build.sh, unchanged, shared
# with the hand controller's image)
# STATUS: active
#
# Sourced by the post-build scripts of the images that carry the camera's stack — the product
# image (board/zero2w-ost/post-build.sh) and the hand controller's image
# (board/zero2w-shc/post-build.sh) — for the camera's lines of their record, /etc/<name>/build.txt.
# Not a post-build script itself, and not run: it defines one function.
#
# camera_record BUILD_DIR CONFIG_TXT prints, on stdout, four lines: the libcamera built (the
# version it reports, from the .tarball-version rpi-libcamera.mk writes, and its commit, from its
# build directory's name), the camera lines of CONFIG_TXT (the boot partition's config.txt), where
# the programs are, where the databases are. Returns 1, saying why on stderr, when it cannot tell
# which libcamera was built or finds no config.txt. The procedures on the card read these lines
# (4_Firmware/capture/README.md, "Trial on the Pi"; 4_Firmware/solve/README.md, "On the Pi").

camera_record() {
    local build_dir="$1" config="$2" libcamera_dirs libcamera_commit libcamera_version camera
    libcamera_dirs=("$build_dir"/rpi-libcamera-*)
    if [ "${#libcamera_dirs[@]}" != 1 ] || [ ! -s "${libcamera_dirs[0]}/.tarball-version" ]; then
        echo "camera-record: cannot tell which libcamera was built (${libcamera_dirs[*]})" >&2
        return 1
    fi
    libcamera_commit="$(basename "${libcamera_dirs[0]}" | sed 's/^rpi-libcamera-//')"
    libcamera_version="$(cat "${libcamera_dirs[0]}/.tarball-version")"
    if [ ! -s "$config" ]; then
        echo "camera-record: no config.txt at $config" >&2
        return 1
    fi
    camera="$(grep -E '^(camera_auto_detect|dtoverlay=imx)' "$config" | paste -sd ' ')"
    echo "libcamera: $libcamera_version (github.com/raspberrypi/libcamera, commit $libcamera_commit), pipeline rpi/vc4"
    echo "camera: $camera (config.txt on the boot partition; the HQ camera: dtoverlay=imx477 instead)"
    echo "programs: /usr/bin/cyclops-capture, /usr/bin/cyclops-solve, /usr/bin/cam, /usr/bin/time (GNU)"
    echo "databases: /usr/share/cyclops/db/imx296-16mm.t3db (IMX296, 17.84°), /usr/share/cyclops/db/test-20-24.t3db (IMX477, 22.2°)"
}
