# SOURCE: cyclops — 4_Firmware/ci/image-bench.sh, the measurement image's steps of build-image.sh
# AUTHOR: engineer
# DATE: 2026-10-15
# STATUS: active
#
# Sourced by ci/build-image.sh for `bench`, the measurement image (4_Firmware/image/README.md):
# what build-image.sh did for it alone before the OST image came (#64), moved here as it was.
# Defines the variables and functions build-image.sh expects (its header lists them); they run
# in build-image.sh's shell, with its variables.

DEFCONFIG=cyclops_bench_zero2w_defconfig
IMAGE_NAME=cyclops-bench-zero2w
RECORD=cyclops-bench
DEFAULT_WORK_DIR="$FIRMWARE_DIR/target/image"
DATA_DIR="${IMAGE_WORK_DIR:-$DEFAULT_WORK_DIR}/bench-data"
RUST_TARGETS=(aarch64-unknown-linux-gnu aarch64-unknown-linux-musl armv7-unknown-linux-gnueabihf)
# gcc-arm-linux-gnueabihf and libc6-dev-armhf-cross: the linker and the static glibc of the ARMv7
# variant.
IMAGE_HOST_PACKAGES=(gcc-arm-linux-gnueabihf libc6-dev-armhf-cross)
MAIN_BINARY=/usr/bin/cyclops-bench

# Rust, and the frames and databases of the measurement.
image_prepare() {
    echo "== Rust" >&2
    # shellcheck source=/dev/null
    source "$FIRMWARE_DIR/ci/rust-env.sh"
    rustup target add --toolchain "$RUST_TOOLCHAIN" "${RUST_TARGETS[@]}" >&2
    rustc_version="$(cd "$FIRMWARE_DIR" && rustc --version)"
    echo "rustc for every Rust binary of the image: $rustc_version" >&2
    case "$rustc_version" in
        "rustc $RUST_TOOLCHAIN "*) ;;
        *) fail "rustc in $FIRMWARE_DIR is '$rustc_version', not the pinned $RUST_TOOLCHAIN" ;;
    esac
    export CYCLOPS_RUSTC="$rustc_version"

    echo "== the frames and databases of the measurement (ci/bench-data.sh)" >&2
    data_start=$(date +%s)
    CYCLOPS_BENCH_HOST="$(CYCLOPS_HOST_TARGET_DIR="$WORK_DIR/host-target" \
        bash "$FIRMWARE_DIR/ci/bench-data.sh" "$DATA_DIR" "$DL_DIR/cyclops-catalogue" | tail -n 1)"
    [ -x "$CYCLOPS_BENCH_HOST" ] || fail "bench-data.sh gave no cyclops-bench for the build machine"
    export CYCLOPS_BENCH_HOST
    export CYCLOPS_BENCH_DATA="$DATA_DIR"
    stardb_host="$(dirname "$CYCLOPS_BENCH_HOST")/cyclops-stardb"
    echo "frames and databases: $(($(date +%s) - data_start)) s" >&2
}

# The Rust binaries are not built by Buildroot's own Rust, and they are rebuilt each time (their
# packages have no version).
image_before_build() {
    # The Rust binaries are not built by Buildroot's own Rust.
    if grep -qE '^BR2_PACKAGE_HOST_RUST(C|_BIN)?=y' "$OUT_DIR/.config"; then
        fail "Buildroot's own Rust is enabled: the Rust binaries must be built by the pinned $RUST_TOOLCHAIN"
    fi
    rm -rf "$OUT_DIR/build/cyclops-bench"
}

# cyclops-bench, GNU time, the variants, the frames and databases, the kernel.
image_checks() {
    bench_build="$OUT_DIR/build/cyclops-bench"
    # cyclops-bench: built by the pinned rustc (the unstripped binary keeps rustc's mark in .comment,
    # which Buildroot strips from the installed one), carrying the commit and the rustc it reports.
    bench="$target/usr/bin/cyclops-bench"
    [ -x "$bench" ] || fail "cyclops-bench is not in the image"
    file "$bench" | grep 'ARM aarch64' >/dev/null || fail "cyclops-bench is not an aarch64 executable"
    readelf -p .comment "$bench_build/cargo-bench/aarch64-unknown-linux-gnu/release/cyclops-bench" |
        grep -F "rustc version $RUST_TOOLCHAIN " >/dev/null ||
        fail "cyclops-bench's .comment does not name rustc $RUST_TOOLCHAIN"
    grep -qaF "$CYCLOPS_COMMIT" "$bench" || fail "cyclops-bench does not carry the commit $CYCLOPS_COMMIT"
    grep -qaF "$rustc_version" "$bench" || fail "cyclops-bench does not carry '$rustc_version'"
    for script in S90cyclops-bench S95cyclops-bench-run; do
        [ -x "$target/etc/init.d/$script" ] || fail "/etc/init.d/$script is not in the image"
    done
    # GNU time, which reads each pass's peak memory: busybox's time applet does not.
    time_bin="$target/usr/bin/time"
    [ -f "$time_bin" ] && [ ! -L "$time_bin" ] || fail "/usr/bin/time is not GNU time (a link to busybox?)"
    file "$time_bin" | grep 'ARM aarch64' >/dev/null || fail "/usr/bin/time is not an aarch64 executable"
    grep -qaF 'Maximum resident set size' "$time_bin" || fail "/usr/bin/time does not look like GNU time"

    # The variants: the ones variants.conf lists, each in the image as built (the SHA-256 the build
    # recorded after its own strip), of the architecture and linkage its target says.
    manifest="$target/usr/lib/cyclops-bench/variants.txt"
    [ -s "$manifest" ] || fail "no variants.txt in the image"
    expected_variants="$(grep -cvE '^[[:space:]]*(#|$)' "$EXTERNAL_DIR/package/cyclops-bench/variants.conf")"
    [ "$(grep -c '^variant=' "$manifest")" = "$expected_variants" ] ||
        fail "variants.txt lists $(grep -c '^variant=' "$manifest") variants, variants.conf $expected_variants"
    field() { # the value of KEY in a manifest line (unquoted)
        sed -n "s/.* $1=\"\([^\"]*\)\".*/\1/p; t; s/.* $1=\([^ ]*\).*/\1/p" <<<" $2"
    }
    variant_table=""
    while IFS= read -r line; do
        name="$(field variant "$line")"
        vtarget="$(field target "$line")"
        linkage="$(field linkage "$line")"
        binary="$target/usr/lib/cyclops-bench/$(field binary "$line")"
        [ -x "$binary" ] || fail "variant $name: $binary is not in the image"
        [ "$(sha256sum "$binary" | cut -d' ' -f1)" = "$(field sha256 "$line")" ] ||
            fail "variant $name: the binary in the image is not the one built and checked"
        [ -s "$bench_build/variants/verify-$name.txt" ] || fail "variant $name: no record of its check under qemu"
        grep -q "verdict=right$" "$bench_build/variants/verify-$name.txt" ||
            fail "variant $name: its check under qemu did not end right"
        description="$(file -b "$binary")"
        case "$vtarget" in
            aarch64-*) grep -qF 'ARM aarch64' <<<"$description" || fail "variant $name is not aarch64: $description" ;;
            armv7-*) grep -qF 'ARM, EABI5' <<<"$description" || fail "variant $name is not ARMv7 EABI5: $description" ;;
            *) fail "variant $name: unknown target $vtarget" ;;
        esac
        interp="$(readelf --program-headers "$binary" | sed -n 's/.*Requesting program interpreter: \(.*\)]/\1/p')"
        case "$linkage" in
            dynamic)
                [ -n "$interp" ] && [ -e "$target$interp" ] ||
                    fail "variant $name's interpreter '$interp' is not in the image"
                for lib in $(readelf --dynamic "$binary" | sed -n 's/.*(NEEDED).*\[\(.*\)\]/\1/p'); do
                    [ -e "$target/lib/$lib" ] || [ -e "$target/usr/lib/$lib" ] ||
                        fail "variant $name needs $lib, which is not in the image"
                done
                ;;
            static)
                [ -z "$interp" ] || fail "variant $name is said static but asks for $interp"
                ! readelf --dynamic "$binary" | grep -q '(NEEDED)' || fail "variant $name is said static but needs libraries"
                ;;
            *) fail "variant $name: unknown linkage $linkage" ;;
        esac
        variant_table+="  $name: $vtarget, $linkage, $(field libc "$line"); cargo env: $(field cargo_env "$line"); RUSTFLAGS: $(field rustflags "$line"); $(field size "$line") bytes, sha256 $(field sha256 "$line")"$'\n'
    done < <(grep '^variant=' "$manifest")

    echo "== the variants, checked under qemu before they went into the image" >&2
    for record in "$bench_build"/variants/verify-*.txt; do
        echo "-- $(basename "$record" .txt)" >&2
        grep -E '^(pass|verify) ' "$record" >&2
    done

    # The frames and databases: in the image, and the databases checked against their records.
    share="$target/usr/share/cyclops-bench"
    [ -s "$share/frames.txt" ] || fail "no frames.txt in the image"
    while IFS= read -r line; do
        for key in frame db; do
            file_rel="$(field "$key" "$line")"
            [ -s "$share/$file_rel" ] || fail "frames.txt names $file_rel, which is not in the image"
        done
    done < <(grep '^image=' "$share/frames.txt")
    for db in "$share"/db/*.t3db; do
        "$stardb_host" check "$db" >&2 || fail "$(basename "$db") in the image does not match its record"
    done
    [ -s "$share/db/imx296-16mm.t3db" ] || fail "the imx296-16mm database is not in the image"

    # The kernel offers what the measurement reads: 32-bit binaries (the ARMv7 variant on the 64-bit
    # kernel), cpufreq with the performance governor, the SoC's temperature, the firmware's
    # under-voltage alarm.
    # (The kernel is a custom tarball: Buildroot builds it in linux-custom.)
    kconfig="$OUT_DIR/build/linux-custom/.config"
    [ -s "$kconfig" ] || fail "no kernel configuration at $kconfig"
    for option in CONFIG_COMPAT=y CONFIG_CPU_FREQ=y CONFIG_CPU_FREQ_GOV_PERFORMANCE=y \
        'CONFIG_ARM_RASPBERRYPI_CPUFREQ=[ym]' 'CONFIG_BCM2835_THERMAL=[ym]' \
        'CONFIG_SENSORS_RASPBERRYPI_HWMON=[ym]'; do
        grep -qxE "$option" "$kconfig" || fail "the kernel's configuration lacks $option"
    done
    kernel_compat="CONFIG_COMPAT=y, CONFIG_CPU_FREQ_GOV_PERFORMANCE=y, $(grep -E '^CONFIG_CPU_FREQ_DEFAULT_GOV_[A-Z]+=y' "$kconfig" | sed 's/^CONFIG_CPU_FREQ_DEFAULT_GOV_\([A-Z]*\)=y/default governor \1/' | tr 'A-Z' 'a-z')"
}

# BUILD-INFO.txt, on stdout.
image_build_info() {
    hostname="$(cat "$target/etc/hostname")"
    {
        echo "Cyclops measurement image for the Raspberry Pi Zero 2 W, 64-bit (Buildroot)"
        echo "buildroot: $BUILDROOT_VERSION (buildroot-$BUILDROOT_VERSION.tar.xz, sha256 $BUILDROOT_SHA256)"
        echo "defconfig: image/br2-external/configs/$DEFCONFIG"
        echo "commit: $CYCLOPS_COMMIT"
        echo "rustc: $rustc_version"
        echo "hostname: $hostname (mDNS: $hostname.local), http on port 80"
        echo "$ssh_line"
        echo "kernel: $kernel_compat"
        echo "image glibc: $image_glibc"
        echo "cyclops-bench needs glibc: GLIBC_$main_glibc"
        echo "newest glibc needed by any binary of the image: GLIBC_$image_max_glibc ($image_max_glibc_file)"
        echo "cyclops-bench sha256: $(sha256sum "$bench" | cut -d' ' -f1)"
        echo "variants of cyclops-solve (each checked under qemu on every frame before the image):"
        printf '%s' "$variant_table"
        echo "frames: $(grep -c '^image=' "$share/frames.txt") ($(grep '^image=' "$share/frames.txt" | sed 's/^image=\([^ ]*\).*/\1/' | tr '\n' ' '))"
        for db in "$share"/db/*.t3db; do
            echo "database $(basename "$db"): $(stat -c %s "$db") bytes, sha256 $(sha256sum "$db" | cut -d' ' -f1)"
        done
        echo "build: Buildroot's make $build_seconds s; the whole script $(($(date +%s) - script_start)) s"
        echo "sdcard.img: $img_bytes bytes (= the end of its last partition, which the page reports), sha256 $(sha256sum "$images/sdcard.img" | cut -d' ' -f1)"
        echo "$IMAGE_NAME.img.xz: $(stat -c %s "$ARTIFACT_DIR/$IMAGE_NAME.img.xz") bytes, sha256 $(sha256sum "$ARTIFACT_DIR/$IMAGE_NAME.img.xz" | cut -d' ' -f1)"
    }
}
