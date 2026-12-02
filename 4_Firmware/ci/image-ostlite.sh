# The OST-lite measurement image's steps of build-image.sh.
#
# Sourced by ci/build-image.sh for `ostlite`, the OST-lite measurement image (4_Firmware/image/README.md,
# "The OST-lite measurement image", #499): what OST, with the series applied and reduced to the
# modules navigator and focus, costs on the Pi Zero 2 W beside Cyclops's camera stack, measured by
# the card at its boot and served over http. IMAGE_UART is not set: the pins are left alone (`none`),
# no serial console: the card may stay wired to the mount without any risk.
#
# Before the build (image_prepare): the camera's prepare (image-camera.sh: libcamera's tag, the pinned
# Rust, the frames and the database); OST's tree (ci/ost-tree.sh: the commit of upstream.txt, the series
# applied in index.txt's order), exported for the package ostserver; the build machine's
# cyclops-ostlite-bench.
#
# The checks (image_checks), each failing the build:
# - the camera's stack (image-camera.sh), its database imx296-16mm alone (CAMERA_DATABASES);
# - OST: ostserver, ost-worker and ostsolverhost (the solver's process, beside ost-worker, where a
#   module's worker starts it), aarch64, every library in the image; the libraries of the modules
#   navigator and focus and the base's, no other libost*.so; the rule of the links (the series' L13.8,
#   #615): of ostserver, ost-worker, ostsolverhost and every libost*.so, ostsolverhost alone has
#   StellarSolver in its NEEDED, and it has it; Qt's offscreen platform and SQLite driver;
#   no zeroconf (ostserver does not link avahi nor carry its service's name); the web front, no
#   stars.hip.json, no astrometry.net index; no debian/; OpenCV: core and imgproc alone, and
#   README.md says why;
# - what must be there: ostsolverhost, indiserver and its three simulators, cyclops-capture,
#   cyclops-solve, the database imx296-16mm, the front, cyclops-ostlite-bench and the frames;
# - the mount is not touched: no liaison, hand controller or collector in the image, no INDI driver
#   but the simulators, no file of /etc naming a serial port (build-image.sh checks config.txt and
#   the serial console);
# - the start-up: S90cyclops-ostlite, S95cyclops-ostlite-run;
# - OST's series in the record: the commit, the head, the tree, the patches of index.txt;
# - under qemu-user, on rootfs.ext4 extracted: ostserver starts with the delivered database,
#   each module in its worker, it answers a DU with both modules, the states (a) to (e) played
#   shortened by cyclops-ostlite-bench (the very program that plays them on the card, built for
#   the build machine), the report and the JSON written; the solver, under qemu, right on its
#   frames; then, apart from the states, which never start it, `cyclops-ostlite-bench solver`: OST
#   again, focus's loop measuring its frames by their stars, so that its worker launches
#   ostsolverhost, which the report's reader sees under ostserver, whose answer OST takes (read in
#   OST's log or focus's values), and which OST's stop ends. What qemu cannot say — the time and
#   memory on the Pi — is the card's.

DEFCONFIG=cyclops_ostlite_zero2w_defconfig
IMAGE_NAME=cyclops-ostlite-zero2w
RECORD=cyclops-ostlite
DEFAULT_WORK_DIR="$FIRMWARE_DIR/target/image-ostlite"
# shellcheck source=/dev/null
source "$FIRMWARE_DIR/ci/image-camera.sh"
# One database in this image (decision 5 of the plan): the check of the camera's stack is told so.
CAMERA_DATABASES="imx296-16mm"
IMAGE_HOST_PACKAGES=("${CAMERA_HOST_PACKAGES[@]}")
MAIN_BINARY=/usr/bin/ostserver
# The seconds ostserver has, under qemu, at each wait, and the shortened windows of the proof.
OST_PROOF_TIMEOUT=900
OST_PROOF_WINDOW=20

image_prepare() {
    camera_prepare
    echo "== OST: the commit of upstream.txt, the series of index.txt applied" >&2
    OST_SRC="$WORK_DIR/ost-src"
    local tree_info
    tree_info="$(bash "$FIRMWARE_DIR/ci/ost-tree.sh" "$OST_SRC" "$WORK_DIR/ost-work")"
    CYCLOPS_OST_COMMIT="$(sed -n 's/^commit=//p' <<<"$tree_info")"
    CYCLOPS_OST_HEAD="$(sed -n 's/^head=//p' <<<"$tree_info")"
    CYCLOPS_OST_TREE="$(sed -n 's/^tree=//p' <<<"$tree_info")"
    CYCLOPS_OST_PATCHES="$(sed -n 's/^patches=//p' <<<"$tree_info")"
    export CYCLOPS_OST_SRC="$OST_SRC" CYCLOPS_OST_COMMIT CYCLOPS_OST_HEAD CYCLOPS_OST_TREE CYCLOPS_OST_PATCHES
    echo "OST: $CYCLOPS_OST_COMMIT, $CYCLOPS_OST_PATCHES patches, head $CYCLOPS_OST_HEAD, tree $CYCLOPS_OST_TREE" >&2
    echo "== the build machine's cyclops-ostlite-bench" >&2
    (cd "$FIRMWARE_DIR" && CARGO_TARGET_DIR="$WORK_DIR/host-target" cargo build --locked --release -p cyclops-bench --bin cyclops-ostlite-bench) >&2
    OSTLITE_BENCH_HOST="$WORK_DIR/host-target/release/cyclops-ostlite-bench"
    [ -x "$OSTLITE_BENCH_HOST" ] || fail "no cyclops-ostlite-bench for the build machine"
}

image_before_build() {
    camera_before_build
    rm -rf "$OUT_DIR"/build/ostserver-* "$OUT_DIR/build/cyclops-ostlite-bench"
}

ostlite_needed() { # PATH-IN-IMAGE: its NEEDED libraries
    readelf --dynamic "$target$1" | sed -n 's/.*(NEEDED).*\[\(.*\)\]/\1/p'
}

# The sizes of the parts of the image, kB; a part is a list of paths in the target. A symbolic link
# counts for its own few bytes.
size_kb() {
    (cd "$target" && du -skc "$@" 2>/dev/null | tail -n 1 | cut -f1)
}

ostlite_sizes() {
    local qt indi ost opencv front camera
    qt="$(size_kb $(cd "$target" && ls -d usr/lib/libQt6* usr/lib/qt6 2>/dev/null) || true)"
    indi="$(size_kb $(cd "$target" && ls -d usr/bin/indi* usr/lib/libindi* usr/share/indi 2>/dev/null) || true)"
    ost="$(size_kb usr/bin/ostserver usr/bin/ost-worker usr/bin/ostsolverhost $(cd "$target" && ls -d usr/lib/libost* usr/lib/libstellarsolver* 2>/dev/null))"
    opencv="$(size_kb $(cd "$target" && ls -d usr/lib/libopencv_* 2>/dev/null) || true)"
    front="$(size_kb var/www/ost)"
    camera="$(size_kb usr/bin/cyclops-capture usr/bin/cyclops-solve usr/bin/cam $(cd "$target" && ls -d usr/lib/libcamera* usr/share/libcamera usr/share/cyclops usr/share/cyclops-ostlite 2>/dev/null))"
    sizes_line="sizes (kB, in the root filesystem): Qt $qt, INDI $indi, OST $ost (ostserver, ost-worker, ostsolverhost, the libost*.so, StellarSolver), OpenCV core and imgproc $opencv (the module focus, README.md), front $front, camera stack $camera (libcamera, cyclops-capture, cyclops-solve, cam, the database, the frames)"
    echo "$sizes_line" >&2
}

# The proof under qemu-user, on the root filesystem image extracted. As ci/image-ost.sh does for its
# start-up (ci/qemu-exec-preload.c, compiled by Buildroot's cross compiler, in the extracted tree,
# never in the image): a program of the image cannot exec another of the image by itself.
# ostserver is given the extracted root's paths for its libraries and plugins (qemu-user does not
# redirect Qt's statx), and starts its workers from the directory it runs from: a link at
# $root/tmp/<name> of the extracted root, to the root itself, makes those paths resolve inside it,
# and QProcess finds indiserver and its tools through a PATH made of the extracted root's directories
# (Qt's lookup is another statx), which then resolve the same way.
ostlite_proof() {
    local qemu_bin root name dir preload cc words indi_link=0 rc=0 out
    qemu_bin="$(command -v qemu-aarch64-static)" || fail "qemu-aarch64-static is missing"
    root=/tmp/cyclops-ostlite-root
    rm -rf "$root"
    mkdir -p "$root"
    out="$(debugfs -R "rdump / $root" "$images/rootfs.ext4" 2>&1)" || {
        echo "$out" >&2
        fail "debugfs could not extract rootfs.ext4"
    }
    [ -x "$root/usr/bin/ostserver" ] || fail "rootfs.ext4 extracted holds no ostserver"
    mkdir -p "$root/tmp"
    ln -sfn .. "$root$root"
    # (qemu's -E splits its argument on commas.)
    [[ "$root$qemu_bin" != *,* ]] || fail "a path of the proof holds a comma"
    read -ra words <<<"$(br_make -s --no-print-directory printvars VARS=TARGET_CC | sed -n 's/^TARGET_CC=//p')"
    cc="${words[-1]}"
    [ -n "$cc" ] && [ -x "$cc" ] || fail "cannot read Buildroot's cross compiler"
    dir="$OUT_DIR/qemu-exec-preload"
    mkdir -p "$dir"
    preload="$dir/qemu-exec-preload.so"
    "$cc" -shared -fPIC -O2 -Wall -Wextra -Werror -o "$preload" "$FIRMWARE_DIR/ci/qemu-exec-preload.c" -Wl,--as-needed -ldl ||
        fail "ci/qemu-exec-preload.c does not compile with Buildroot's cross compiler"
    name=cyclops-proof-qemu-exec-preload.so
    install -m 0755 "$preload" "$root/usr/lib/$name"
    if [ ! -e /usr/share/indi ]; then
        ln -s "$root/usr/share/indi" /usr/share/indi
        indi_link=1
    fi
    # PATH of the extracted root is given to ostserver below (a --ost-env); qemu's exec plan keeps it.
    local wrap="$qemu_bin -L $root -E LD_PRELOAD=$name -E CYCLOPS_EXEC_QEMU=$qemu_bin -E CYCLOPS_EXEC_ROOT=$root"
    dir="$WORK_DIR/qemu-play"
    rm -rf "$dir"
    mkdir -p "$dir"
    echo "== ostserver under qemu-user: DU, a worker per module, the states shortened" >&2
    "$OSTLITE_BENCH_HOST" play --dir "$dir" \
        --ostserver "$wrap $root/usr/bin/ostserver" \
        --solve "$qemu_bin -L $root -cpu cortex-a53 $root/usr/bin/cyclops-solve" \
        --capture none --no-drop-caches --state-settle 5 --window "$OST_PROOF_WINDOW" --reference 20 \
        --ready-timeout "$OST_PROOF_TIMEOUT" \
        --frames "$root/usr/share/cyclops-ostlite/frames.txt" \
        --ost-db "$root/usr/share/cyclops-ostlite/ost.db" \
        --ost-lib "$root/usr/lib" \
        --ost-env "QT_PLUGIN_PATH=$root/usr/lib/qt6/plugins" \
        --ost-env "PATH=$root/usr/bin:$root/bin:$root/usr/sbin:$root/sbin" \
        --proc-root / || rc=$?
    [ "$indi_link" = 0 ] || rm -f /usr/share/indi
    if [ "$rc" != 0 ]; then
        cat "$dir/progress.txt" >&2 || true
        tail -n 80 "$dir"/ostserver-*.out "$dir"/ost/ostserver-*.log >&2 || true
        fail "the image's ostserver did not get through the states under qemu"
    fi
    python3 -I - "$dir/results.json" <<'PY' >&2 || fail "the report of the states under qemu is not what it should be"
import json, sys
r = json.load(open(sys.argv[1]))
names = [s["name"] for s in r["states"]]
assert names == list("abcde"), names
assert r["cold_du_ms"] is not None and r["cold_du_ms"] > 0, r["cold_du_ms"]
for name in "bcde":
    s = [x for x in r["states"] if x["name"] == name][0]
    workers = [p["name"] for p in s["processes"] if p["name"].startswith("ost-worker:")]
    assert sorted(workers) == ["ost-worker:Focus", "ost-worker:Navigator"], (name, workers)
d = r["states"][3]
assert d["solve"]["fed"] >= 1, d["solve"]
assert d["solve"]["wrong"] == 0, d["solve"]
e = r["states"][4]
assert e["poses"] is not None and e["poses"] >= 1, e["poses"]
print("states under qemu:", names, "cold DU", round(r["cold_du_ms"]), "ms, solver (d):", d["solve"]["answered"],
      "frames right, poses in (e):", e["poses"])
PY
    proof_report="$(sed -n 1,3p "$dir/report.txt" | sed 's/^/  /')"
    proof_line="states (a) to (e) under qemu-user (shortened: settle 5 s, window ${OST_PROOF_WINDOW} s), cyclops-ostlite-bench of the build machine, on rootfs.ext4 extracted, ostserver with each module in its worker, the DU answered"
    echo "$proof_line" >&2

    # The solver's process, which no state starts: OST again, focus's loop measuring by stars.
    # (The same extracted root and environment; indiserver's data still linked.)
    [ "$indi_link" = 0 ] || ln -s "$root/usr/share/indi" /usr/share/indi
    dir="$WORK_DIR/qemu-solver"
    rm -rf "$dir"
    mkdir -p "$dir"
    echo "== ostsolverhost under qemu-user: launched by focus's worker, answered, ended with OST" >&2
    rc=0
    solver_line="$("$OSTLITE_BENCH_HOST" solver --dir "$dir" \
        --ostserver "$wrap $root/usr/bin/ostserver" \
        --ready-timeout "$OST_PROOF_TIMEOUT" \
        --ost-db "$root/usr/share/cyclops-ostlite/ost.db" \
        --ost-lib "$root/usr/lib" \
        --ost-env "QT_PLUGIN_PATH=$root/usr/lib/qt6/plugins" \
        --ost-env "PATH=$root/usr/bin:$root/bin:$root/usr/sbin:$root/sbin" \
        --proc-root /)" || rc=$?
    [ "$indi_link" = 0 ] || rm -f /usr/share/indi
    if [ "$rc" != 0 ]; then
        cat "$dir/progress.txt" >&2 || true
        tail -n 80 "$dir"/ostserver-*.out >&2 || true
        grep -iE 'solver|Focus loop' "$dir"/ost/ostserver-*.log | tail -n 40 >&2 || true
        tail -n 40 "$dir"/ost/media/*_solver.log >&2 || true
        fail "the image's OST did not launch ostsolverhost, take its answer and end it under qemu"
    fi
    echo "$solver_line" >&2
    rm -rf "$root" 2>/dev/null || true
}

# The rule of the links of the series' L13.8 (#615): of OST's binaries in the image — ostserver,
# ost-worker, ostsolverhost and every libost*.so — ostsolverhost alone has StellarSolver in its
# NEEDED, and it has it.
ostlite_link_rule() {
    local file need binaries
    binaries="/usr/bin/ostserver /usr/bin/ost-worker /usr/bin/ostsolverhost $(cd "$target" && ls usr/lib/libost*.so 2>/dev/null | sed 's|^|/|' | tr '\n' ' ')"
    for file in $binaries; do
        need="$(ostlite_needed "$file")" || fail "cannot read the NEEDED of $file"
        if [ "$file" = /usr/bin/ostsolverhost ]; then
            grep -q '^libstellarsolver' <<<"$need" ||
                fail "ostsolverhost does not link StellarSolver: the series' rule of the links (L13.8) has it alone link it (NEEDED: $(echo $need))"
        elif grep -q '^libstellarsolver' <<<"$need"; then
            fail "$file links StellarSolver ($(grep '^libstellarsolver' <<<"$need" | paste -sd ' ')): the series' rule of the links (L13.8) leaves it to ostsolverhost alone"
        fi
    done
    echo "the rule of the links: of $(echo $binaries | wc -w) binaries of OST, ostsolverhost alone links StellarSolver" >&2
}

image_checks() {
    local file lib rel need module script
    camera_checks
    rootfs_checks

    echo "== OST" >&2
    for file in ostserver ost-worker ostsolverhost; do
        elf_check "/usr/bin/$file"
    done
    if ! readelf --dynamic "$target/usr/bin/ost-worker" | grep -q 'NEEDED.*\[libostbasemodule'; then
        fail "ost-worker does not link libostbasemodule: not the thin host"
    fi
    # The libraries of the modules: the base ones, OST's tools (out of the core since the series' L11.8),
    # navigator and focus, no other.
    local found
    found="$(cd "$target/usr/lib" && ls libost*.so 2>/dev/null | tr '\n' ' ')"
    for lib in libostbasemodule.so libostindimodule.so libosttools.so libostnavigator.so libostfocus.so; do
        [[ " $found " == *" $lib "* ]] || fail "$lib is not in the image (found: $found)"
    done
    [ "$(echo "$found" | wc -w)" = 5 ] || fail "other libost*.so than navigator, focus, the tools and the base ones in the image: $found"
    for lib in $found; do
        elf_check "/usr/lib/$lib"
    done
    readelf --dynamic "$target/usr/lib/libostfocus.so" | grep -q 'NEEDED.*\[libopencv_imgproc' ||
        fail "libostfocus does not link OpenCV's imgproc"
    ostlite_link_rule
    for lib in platforms/libqoffscreen.so sqldrivers/libqsqlite.so; do
        [ -s "$target/usr/lib/qt6/plugins/$lib" ] || fail "Qt plugin $lib is not in the image"
    done

    echo "== nothing it should not carry" >&2
    # OpenCV: core and imgproc alone, and the README says why.
    local opencv extra
    opencv="$(cd "$target/usr/lib" && ls libopencv_*.so* 2>/dev/null | sed 's/\.so.*//' | sort -u | tr '\n' ' ')"
    extra=""
    for lib in $opencv; do
        case "$lib" in libopencv_core | libopencv_imgproc) ;; *) extra+=" $lib" ;; esac
    done
    [ -z "$extra" ] || fail "OpenCV libraries other than core and imgproc in the image:$extra"
    grep -qF "OpenCV in this image" "$FIRMWARE_DIR/image/README.md" ||
        fail "image/README.md does not say why OpenCV is in the OST-lite image"
    # astrometry.net's indexes, stars.hip.json, zeroconf, OST's packaging.
    if find "$target" -name 'index-*.fits' -o -name 'stars.hip.json' -o -name 'debian' | grep . >&2; then
        fail "the image carries astrometry.net indexes, stars.hip.json or a debian/ directory"
    fi
    if readelf --dynamic "$target/usr/bin/ostserver" | grep -qE 'NEEDED.*\[(libavahi|libdbus)'; then
        fail "ostserver links avahi or D-Bus: zeroconf is off in this image"
    fi
    if grep -qaF '_ostserver_ws' "$target/usr/bin/ostserver" || find "$target" -name '*QtZeroConf*' | grep . >&2; then
        fail "ostserver still carries its zeroconf service"
    fi
    for file in stars.6.json stars.8.json; do
        [ -s "$target/var/www/ost/celestial-data/$file" ] || fail "$file is not in the front (the sky stays deep)"
    done

    echo "== what must be there" >&2
    for file in usr/bin/ostserver usr/bin/ost-worker usr/bin/ostsolverhost usr/bin/indiserver usr/bin/indi_simulator_telescope \
        usr/bin/indi_simulator_ccd usr/bin/indi_simulator_focus usr/bin/cyclops-capture usr/bin/cyclops-solve \
        usr/share/cyclops/db/imx296-16mm.t3db var/www/ost/index.html usr/bin/cyclops-ostlite-bench \
        usr/share/cyclops-ostlite/frames.txt usr/share/cyclops-ostlite/ost.db; do
        [ -e "$target/$file" ] || fail "/$file is not in the image"
    done
    for file in usr/bin/indiserver usr/bin/indi_simulator_telescope usr/bin/indi_simulator_ccd usr/bin/indi_simulator_focus; do
        elf_check "/$file"
    done
    [ ! -e "$target/usr/share/cyclops/db/test-20-24.t3db" ] || fail "a second database is in the image (decision 5 of the plan)"
    [ -e "$target/usr/share/cyclops-ostlite/db/imx296-16mm.t3db" ] || fail "/usr/share/cyclops-ostlite/db does not reach the database"

    echo "== the mount is not touched" >&2
    for file in usr/bin/cyclops-liaison usr/bin/cyclops-collector usr/bin/cyclops-supervisor \
        usr/bin/shc_cyclops_teenastro usr/bin/shc_cyclops_teenastro-serial; do
        [ ! -e "$target/$file" ] || fail "/$file is in the image: nothing here may drive the mount"
    done
    local drivers
    drivers="$(cd "$target/usr/bin" && ls indi_* | grep -vxE 'indi_(simulator_telescope|simulator_ccd|simulator_focus|getprop|setprop)' || true)"
    [ -z "$drivers" ] || fail "other INDI programs than the simulators and the tools OST calls: $drivers"
    # Nothing of the image may speak to a TeenAstro board: not an LX200 driver, not their library.
    [ -z "$(find "$target/usr/lib" "$target/usr/bin" -name '*lx200*' -o -name '*teenastro*' -o -name '*TeenAstro*')" ] ||
        fail "an LX200 or TeenAstro file is in the image"
    local serial
    serial="$(grep -rlE '^[^#]*(ttyAMA|ttyS[0-9]|/dev/serial)' "$target/etc" 2>/dev/null || true)"
    [ -z "$serial" ] || fail "a file of /etc names a serial port: $serial"
    grep -q 'nothing in this image touches the UART' "$target/etc/$RECORD/build.txt" ||
        fail "/etc/$RECORD/build.txt does not say the UART is not touched"

    echo "== the start-up" >&2
    for script in /etc/init.d/S90cyclops-ostlite /etc/init.d/S95cyclops-ostlite-run; do
        [ -x "$target$script" ] || fail "$script is not in the image, or not executable"
    done
    grep -qF 'cyclops-ostlite-bench' "$target/etc/init.d/S90cyclops-ostlite" || fail "S90cyclops-ostlite does not start the page"
    grep -qF 'run --settle 30' "$target/etc/init.d/S95cyclops-ostlite-run" || fail "S95cyclops-ostlite-run does not start the states"

    echo "== the record" >&2
    for need in "$CYCLOPS_COMMIT" "$CYCLOPS_OST_COMMIT" "$CYCLOPS_OST_TREE" "$CYCLOPS_OST_PATCHES patches"; do
        grep -qF "$need" "$target/etc/$RECORD/build.txt" || fail "/etc/$RECORD/build.txt does not say '$need'"
    done

    ostlite_sizes
    ostlite_proof
}

# BUILD-INFO.txt, on stdout.
image_build_info() {
    local hostname index_sha
    hostname="$(cat "$target/etc/hostname")"
    index_sha="$(sha256sum "$FIRMWARE_DIR/../5_App/ost/upstream-patches/index.txt" | cut -d' ' -f1)"
    echo "Cyclops, the OST-lite measurement image (#499), for the Raspberry Pi Zero 2 W, 64-bit (Buildroot)"
    echo "buildroot: $BUILDROOT_VERSION (buildroot-$BUILDROOT_VERSION.tar.xz, sha256 $BUILDROOT_SHA256)"
    echo "defconfig: image/br2-external/configs/$DEFCONFIG"
    echo "commit (cyclops): $CYCLOPS_COMMIT"
    echo "rustc: $rustc_version"
    echo "OST: commit $CYCLOPS_OST_COMMIT (5_App/ost/upstream.txt), the series of 5_App/ost/upstream-patches applied: $CYCLOPS_OST_PATCHES patches (index.txt sha256 $index_sha)"
    echo "OST's series head: commit $CYCLOPS_OST_HEAD (dated by the build); its tree $CYCLOPS_OST_TREE, the same for the same series"
    echo "OST modules in the image: navigator, focus (ostserver, ost-worker, ostbasemodule, ostindimodule, osttools; ostsolverhost, the solver's process, and StellarSolver, which it alone links); zeroconf off; OpenCV: core and imgproc, for focus"
    echo "versions: Qt $(br_make -s --no-print-directory printvars VARS=QT6BASE_VERSION | sed -n 's/^QT6BASE_VERSION=//p'), INDI $(br_make -s --no-print-directory printvars VARS=INDI_VERSION | sed -n 's/^INDI_VERSION=//p'), OpenCV $(br_make -s --no-print-directory printvars VARS=OPENCV4_VERSION | sed -n 's/^OPENCV4_VERSION=//p'), libcamera $LIBCAMERA_TAG"
    echo "$sizes_line"
    echo "$rootfs_line"
    camera_build_info
    echo "cyclops-ostlite-bench sha256: $(sha256sum "$target/usr/bin/cyclops-ostlite-bench" | cut -d' ' -f1)"
    echo "under qemu-user: $proof_line"
    echo "$proof_report"
    echo "under qemu-user, apart from the states: $solver_line"
    echo "hostname: $hostname: the measurements at http://$hostname.local/ (or http://<its address>/), /results.json; OST's web front on port 8080"
    echo "$ssh_line"
    echo "$wifi_line"
    echo "$uart_line"
    echo "image glibc: $image_glibc"
    echo "ostserver needs glibc: GLIBC_$main_glibc"
    echo "newest glibc needed by any binary of the image: GLIBC_$image_max_glibc ($image_max_glibc_file)"
    echo "build: Buildroot's make $build_seconds s; the whole script $(($(date +%s) - script_start)) s"
    echo "sdcard.img: $img_bytes bytes, sha256 $(sha256sum "$images/sdcard.img" | cut -d' ' -f1)"
    echo "$IMAGE_NAME.img.xz: $(stat -c %s "$ARTIFACT_DIR/$IMAGE_NAME.img.xz") bytes, sha256 $(sha256sum "$ARTIFACT_DIR/$IMAGE_NAME.img.xz" | cut -d' ' -f1)"
}
