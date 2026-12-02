#!/usr/bin/env bash
# The proof of the patches of OST #258 (5_App/ost/issue-258/README.md): OST taken at the head of its
# `main` from the git copy pinned by upstream.txt and checked (../source.sh; nothing is fetched from
# OST's forge), the patches applied there by `git am`, then OST built without them and with them, in
# one tree, Release, under -Wl,-z,defs, in the two link modes (--as-needed, and as its Debian package
# links, debian/rules: `-Wl,--no-as-needed -fPIC`), `ldd -r` checking every binary of every build.
#
# Two modes, from the repository's root, each in a container (the first installs system packages):
#   docker run --rm -v "$PWD":/cyclops -w /cyclops "$OST_BENCH_IMAGE" bash 5_App/ost/issue-258/prove.sh
#     with OST_BENCH_IMAGE the `container:` of the job `ost-bench` in .gitea/workflows/ci.yml: the
#     four builds, then what #258's own proposal gives, then prove258.py, which reads the links and
#     runs ostserver to check the README's criteria;
#   ... "$OST_CI_IMAGE" bash 5_App/ost/issue-258/prove.sh image
#     with OST_CI_IMAGE one of the ci-build images that OST's .gitlab-ci.yml names: the four builds
#     and their links, without Python or apt (the images do not have what the first mode installs).
#     A head that does not build there without the patches is written down, and is not a failure.
#
# OST_BENCH_BUNDLE, when set, is the path of the git copy of OST (../source.sh). OST258_ONLY picks
# parts of prove258.py (`links`, `stacker`, `identity`, `measures`). Not a job of the CI: played by
# hand, or by a trial. Every step is timed, in the log as it ends and in a table at the end.

set -euo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
export DEBIAN_FRONTEND=noninteractive
MODE="${1:-bench}"
case "$MODE" in
    bench | image) ;;
    *)
        echo "ost-258: unknown mode '$MODE' (bench, image)" >&2
        exit 2
        ;;
esac

WORK="${OST258_WORK:-/tmp/ost-258}"
GIT="$WORK/git"    # the clone: the base, and the patches applied by git am
TREE="$WORK/tree"  # the tree built: the base exported, then the CMakeLists.txt git am made
BUILD="$WORK/build"
OUT="$WORK/out"    # one directory per build: its binaries, its link lines, its NEEDED

# The modules OST's packages install (OST_RUNTIME_TARGETS, checked below); the dummy module, which
# they do not install, is built by the default target and is the fifteenth module of the proof.
MODULES=(ostallsky ostblindpec ostfocus ostguider ostindipanel ostinspector ostmeteo ostmonitor
    ostnavigator ostparkmanager ostplanner ostpolar ostsequencer oststacker)
EXTRA=(ostdummy)

AS_NEEDED="-Wl,--as-needed -fPIC -Wl,-z,defs"
NO_AS_NEEDED="-Wl,--no-as-needed -fPIC -Wl,-z,defs"

fail() {
    echo "ost-258: $*" >&2
    exit 1
}

step_rows=()
step_title=""
step_start=0
step_end() {
    [ -n "$step_title" ] || return 0
    local took=$((SECONDS - step_start))
    step_rows+=("$(printf '%6d s  %-7s %s' "$took" "${1:-ok}" "$step_title")")
    echo "-- $step_title: $took s" >&2
    step_title=""
}
step() {
    step_end
    step_title="$1"
    step_start=$SECONDS
    echo "== [$(date -u +%H:%M:%S)] $1" >&2
}
finish() {
    local status=$?
    if [ "$status" -ne 0 ]; then
        step_end FAILED
    else
        step_end ok
    fi
    echo "ost-258: the steps, $SECONDS s in all:" >&2
    printf '  %s\n' "${step_rows[@]}" >&2
    [ "$status" -eq 0 ] || echo "ost-258: FAILED" >&2
    return "$status"
}
trap finish EXIT

pin() { # the value of key $1 in upstream.txt
    awk -v k="$1" '$1 == k { print $2; found = 1 } END { exit !found }' "$HERE/upstream.txt" ||
        fail "no '$1' in $HERE/upstream.txt"
}

if [ "$MODE" = bench ]; then
    step "system packages"
    apt-get update -qq
    # As ../issue-257/prove.sh: OST's build dependencies, what it needs at run time, dpkg-dev for its
    # version outside git. All but python3 and procps are in OST's image already.
    apt-get install -y -qq --no-install-recommends -o Acquire::Retries=5 \
        ca-certificates curl git python3 build-essential dpkg-dev cmake pkg-config file binutils \
        qt6-base-dev qt6-scxml-dev qt6-websockets-dev qt6-tools-dev-tools qt6-l10n-tools \
        libqt6sql6-sqlite qt6-qpa-plugins libgl-dev \
        libnova-dev libgsl-dev wcslib-dev libcfitsio-dev libavahi-client-dev libavahi-common-dev \
        zlib1g-dev libeigen3-dev libraw-dev libsecret-1-dev libopencv-dev extra-cmake-modules \
        procps coreutils >/dev/null
fi
dpkg-query -W -f '${Version}' libindi-dev >/dev/null 2>&1 || fail "no libindi-dev: not OST's CI image"
echo "ost-258: $(. /etc/os-release && echo "$PRETTY_NAME"); INDI $(dpkg-query -W -f '${Version}' libindi-dev);" \
    "Qt $(dpkg-query -W -f '${Version}' qt6-base-dev); OpenCV $(dpkg-query -W -f '${Version}' libopencv-dev);" \
    "cmake $(cmake --version | head -1 | cut -d' ' -f3)" >&2

step "OST at the head of its main, from the pinned copy, checked"
commit="$(pin commit)"
rm -rf "$WORK"
mkdir -p "$TREE" "$OUT"
OST_UPSTREAM="$HERE/upstream.txt" bash "$HERE/../source.sh" "$GIT" "$WORK/source"
[ "$(git -C "$GIT" rev-parse HEAD)" = "$commit" ] || fail "the copy gives another commit than $commit"
grep -q '^    ostserver$' <(awk '/^set\(OST_RUNTIME_TARGETS/,/^\)/' "$GIT/CMakeLists.txt") ||
    fail "no OST_RUNTIME_TARGETS in CMakeLists.txt"
installed="$(awk '/^set\(OST_RUNTIME_TARGETS/,/^\)/' "$GIT/CMakeLists.txt" | tr -s ' \n' '\n' |
    grep -E '^ost' | grep -vE '^(ostserver|ostbasemodule|ostindimodule)$' | sort | tr '\n' ' ')"
[ "$installed" = "$(printf '%s\n' "${MODULES[@]}" | sort | tr '\n' ' ')" ] ||
    fail "OST's packages install the modules $installed, prove.sh says ${MODULES[*]}"
if grep -q 'rules:' "$GIT/.gitlab-ci.yml"; then
    echo "ost-258: .gitlab-ci.yml, what its ci-build jobs say:" >&2
    grep -nE 'image: .*ci-build:|SUSPENDED|when: never' "$GIT/.gitlab-ci.yml" | sed 's/^/  /' >&2 || true
fi

step "the patches, by git am"
patches=("$HERE"/0*.patch)
git -C "$GIT" -c user.name=ost-258 -c user.email=ost-258@localhost am -q "${patches[@]}" ||
    fail "the patches do not apply on $commit by git am"
git -C "$GIT" log --format='  %h %s' "$commit..HEAD" >&2
touched="$(git -C "$GIT" diff --name-only "$commit" HEAD)"
echo "$touched" | sed 's/^/  /' >&2
[ "$touched" = "CMakeLists.txt" ] || fail "the patches touch more than CMakeLists.txt: $touched"
git -C "$GIT" show "$commit:CMakeLists.txt" >"$WORK/CMakeLists.base"
git -C "$GIT" show HEAD:CMakeLists.txt >"$WORK/CMakeLists.patched"

git -C "$GIT" archive --format=tar "$commit" | tar -x -C "$TREE"
# Release, as OST's CI builds; refusing any undefined symbol at link time.
export CFLAGS="-fPIC" CXXFLAGS="-fPIC"
jobs=$(($(nproc) / 2))
[ "$jobs" -ge 1 ] || jobs=1

configure() { # $1: the linker flags
    cmake -S "$TREE" -B "$BUILD" -G "Unix Makefiles" -DCMAKE_BUILD_TYPE=Release \
        -DCMAKE_SHARED_LINKER_FLAGS="$1" -DCMAKE_EXE_LINKER_FLAGS="$1" -DCMAKE_MODULE_LINKER_FLAGS="$1" \
        >"$WORK/cmake.log" 2>&1 || { tail -n 60 "$WORK/cmake.log" >&2; return 1; }
}

opencv_in() { # the OpenCV libraries named in file $1, one per line
    { grep -oE 'libopencv_[a-z0-9_]+\.so' "$1" || true; } | sed -e 's/^libopencv_//' -e 's/\.so$//' | sort -u
}

# Builds the current tree under linker flags $2 with the default target (everything OST builds), then
# stores its binaries, link lines and NEEDED in $OUT/$1 and checks them with ldd -r. Returns non-zero
# on a build or ldd failure (the callers decide).
build_and_install() { # $1: the name of this build; $2: the linker flags
    local name="$1" flags="$2" dest="$OUT/$1"
    configure "$flags" || return 1
    # The previous link's outputs removed, so that the new flags are what links them.
    rm -f "$BUILD/ostserver" "$BUILD"/libost*.so "$BUILD"/libs/stellarsolver/libstellarsolver*.so*
    cmake --build "$BUILD" --parallel "$jobs" >"$WORK/build-$name.log" 2>&1 ||
        { grep -E -B2 -A8 'error|Error|undefined' "$WORK/build-$name.log" | tail -n 80 >&2; return 1; }
    mkdir -p "$dest/link" "$dest/needed" "$dest/extra" "$dest/all15"
    cp -a "$BUILD/ostserver" "$BUILD/libostbasemodule.so" "$BUILD/libostindimodule.so" \
        "$BUILD"/libs/stellarsolver/libstellarsolver*.so* "$dest/"
    local m t f bad=0
    for m in "${MODULES[@]}"; do cp -a "$BUILD/lib$m.so" "$dest/"; done
    for m in "${EXTRA[@]}"; do cp -a "$BUILD/lib$m.so" "$dest/extra/"; done
    # The fifteen modules together in one directory, what --libpath reads for the loading check.
    for m in "${MODULES[@]}"; do cp -a "$dest/lib$m.so" "$dest/all15/"; done
    for m in "${EXTRA[@]}"; do cp -a "$dest/extra/lib$m.so" "$dest/all15/"; done
    for t in ostserver ostbasemodule ostindimodule "${MODULES[@]}" "${EXTRA[@]}"; do
        cp -a "$BUILD/CMakeFiles/$t.dir/link.txt" "$dest/link/$t.txt"
    done
    for f in "$dest"/ostserver "$dest"/libost*.so "$dest"/extra/*.so; do
        readelf -d "$f" | sed -n 's/.*(NEEDED).*\[\(.*\)\]$/\1/p' | sort >"$dest/needed/$(basename "$f").txt"
        if LD_LIBRARY_PATH="$dest" ldd -r "$f" 2>&1 | grep -E 'undefined symbol|not found'; then
            echo "ost-258: $f has undefined symbols or missing libraries (above)" >&2
            bad=1
        fi
    done
    [ "$bad" -eq 0 ] || return 1
    echo "ost-258: $name: built under $flags; ldd -r clean on $(cd "$dest" && ls ostserver libost*.so extra/*.so | wc -l) binaries, $(du -sh "$dest" | cut -f1)" >&2
}

image_checks() { # the links of build $1, without Python: what criterion 2 asks, read from its link lines and NEEDED
    local name="$1" dest="$OUT/$1" cor=0
    local base_l base_n insp_l insp_n bpec_l bpec_n
    base_l="$(opencv_in "$dest/link/ostbasemodule.txt" | tr '\n' ' ')"
    base_n="$(opencv_in "$dest/needed/libostbasemodule.so.txt" | tr '\n' ' ')"
    insp_l="$(opencv_in "$dest/link/ostinspector.txt" | tr '\n' ' ')"
    insp_n="$(opencv_in "$dest/needed/libostinspector.so.txt" | tr '\n' ' ')"
    bpec_l="$(opencv_in "$dest/link/ostblindpec.txt" | tr '\n' ' ')"
    bpec_n="$(opencv_in "$dest/needed/libostblindpec.so.txt" | tr '\n' ' ')"
    echo "ost-258: $name: the OpenCV of ostbasemodule: link [$base_l], NEEDED [$base_n]" >&2
    echo "ost-258: $name: the OpenCV of ostinspector: link [$insp_l], NEEDED [$insp_n]" >&2
    echo "ost-258: $name: the OpenCV of ostblindpec: link [$bpec_l], NEEDED [$bpec_n]" >&2
    [ -z "$base_l$base_n" ] || cor=1
    case " $insp_l " in *" highgui "*) cor=1 ;; esac
    case " $bpec_l " in *" highgui "*) cor=1 ;; esac
    case " $bpec_l " in *" video "*) ;; *) cor=1 ;; esac
    if [ "$cor" -ne 0 ]; then
        fail "$name: the links are not the patches' (criterion 2)"
    fi
}

step "OST without the patches, built (--as-needed, -z defs)"
base_builds=yes
if ! build_and_install base-as-needed "$AS_NEEDED"; then
    base_builds=""
    if [ "$MODE" = image ]; then
        step_end "no-base"
        echo "ost-258: IMAGE: the head of OST does not build here without the patches (above): not a failure of the patches, written down" >&2
        exit 0
    fi
    fail "the head of OST does not build without the patches"
fi

step "OST without the patches, built (--no-as-needed, -z defs)"
if ! build_and_install base-no-as-needed "$NO_AS_NEEDED"; then
    [ "$MODE" = image ] && { step_end "no-base"; echo "ost-258: IMAGE: the head of OST does not link here without the patches under --no-as-needed (above): written down" >&2; exit 0; }
    fail "the head of OST does not link without the patches under --no-as-needed"
fi

step "OST with the patches, built (--as-needed, -z defs)"
cp "$WORK/CMakeLists.patched" "$TREE/CMakeLists.txt"
build_and_install patched-as-needed "$AS_NEEDED" || fail "OST with the patches does not build under --as-needed"
cmp -s "$OUT/base-as-needed/libostbasemodule.so" "$OUT/patched-as-needed/libostbasemodule.so" &&
    fail "libostbasemodule is the same file with and without the patches"

step "OST with the patches, built (--no-as-needed, -z defs)"
build_and_install patched-no-as-needed "$NO_AS_NEEDED" || fail "OST with the patches does not build under --no-as-needed"
if [ "$MODE" = image ]; then
    step "the links of the patches, without Python"
    image_checks patched-no-as-needed
    echo "ost-258: IMAGE: every check passed on this image" >&2
    exit 0
fi

step "what the proposal of #258 gives: find_package(OpenCV ... COMPONENTS core imgproc features2d calib3d)"
cp "$WORK/CMakeLists.base" "$TREE/CMakeLists.txt"
sed -i 's/^find_package(OpenCV REQUIRED)$/find_package(OpenCV REQUIRED COMPONENTS core imgproc features2d calib3d)/' "$TREE/CMakeLists.txt"
grep -q '^find_package(OpenCV REQUIRED COMPONENTS core imgproc features2d calib3d)$' "$TREE/CMakeLists.txt" ||
    fail "the proposal's line was not set in CMakeLists.txt"
PROPOSAL="$OUT/proposal"
mkdir -p "$PROPOSAL"
configure "$NO_AS_NEEDED" || fail "the proposal of #258 does not configure"
rm -f "$BUILD"/libost*.so
if cmake --build "$BUILD" --parallel "$jobs" --target ostblindpec >"$WORK/proposal-defs.log" 2>&1; then
    echo "ost-258: PROPOSAL: ostblindpec links under -z defs" >&2
    echo linked >"$PROPOSAL/blindpec-z-defs.txt"
else
    { grep -E 'undefined reference' "$WORK/proposal-defs.log" | sed 's/^.*undefined reference/undefined reference/' | sort -u | head -n 20 |
        tee "$PROPOSAL/blindpec-z-defs.txt" >&2; } || true
    echo "ost-258: PROPOSAL: ostblindpec does not link under -z defs (above): what it calls and the proposal does not link" >&2
fi
cp -a "$BUILD/CMakeFiles/ostblindpec.dir/link.txt" "$PROPOSAL/ostblindpec-z-defs.link.txt"
configure "-Wl,--no-as-needed -fPIC" || fail "the proposal of #258 does not configure without -z defs"
rm -f "$BUILD"/libost*.so
cmake --build "$BUILD" --parallel "$jobs" --target ostblindpec oststacker >"$WORK/proposal.log" 2>&1 ||
    { tail -n 40 "$WORK/proposal.log" >&2; fail "the proposal of #258 does not build ostblindpec and oststacker without -z defs"; }
cp -a "$BUILD"/libostblindpec.so "$BUILD"/libostbasemodule.so "$BUILD"/libostindimodule.so "$BUILD"/liboststacker.so "$PROPOSAL/"
cp -a "$BUILD/CMakeFiles/oststacker.dir/link.txt" "$PROPOSAL/oststacker.link.txt"
LD_LIBRARY_PATH="$PROPOSAL:$BUILD:$BUILD/libs/stellarsolver" ldd -r "$PROPOSAL/libostblindpec.so" 2>&1 | grep -E 'undefined symbol' |
    tee "$PROPOSAL/blindpec-ldd.txt" >&2 || true
readelf -d "$PROPOSAL/liboststacker.so" | sed -n 's/.*(NEEDED).*\[\(libopencv.*\)\]$/\1/p' | sort >"$PROPOSAL/stacker-needed.txt"
echo "ost-258: PROPOSAL: the stacker's OpenCV: $(wc -l <"$PROPOSAL/stacker-needed.txt") libraries in NEEDED (without the proposal: $(grep -c libopencv "$OUT/base-no-as-needed/needed/liboststacker.so.txt"))" >&2

step "the proof (prove258.py)"
python3 -I "$HERE/prove258.py" --out "$OUT" --git "$GIT" --base "$commit" --work "$WORK/runs" \
    --bench "$HERE/.." --cmake-base "$WORK/CMakeLists.base" --cmake-patched "$WORK/CMakeLists.patched" \
    ${OST258_ONLY:+--only "$OST258_ONLY"}
