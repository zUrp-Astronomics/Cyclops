#!/usr/bin/env bash
# The CI job `ost-bench`: OST (ostserver) fetched at its pinned commit and checked, the series of
# patches of 5_App/ost/upstream-patches/ proved and applied in the order of its index, built, run
# with indiserver and the INDI simulators, and judged through its WebSocket protocol
# (5_App/ost/README.md). In OST's own CI image, as the job runs it (it installs system packages:
# never on a workstation), from the repository's root:
#   docker run --rm -v "$PWD":/cyclops -w /cyclops "$OST_BENCH_IMAGE" bash 5_App/ost/bench.sh [MODE]
# with OST_BENCH_IMAGE the `container:` of the job `ost-bench` in .gitea/workflows/ci.yml. It also
# runs in a bare `ubuntu:26.04`, installing what that image lacks (OpenCV's closure is large).
#
# MODE (default `all`):
#   source  1. the self-test of the series' proof (series.py selftest: the proof on example
#              patches, where it must pass and where it must fail), the parts the job plays
#              (tests/parts_test.py: every part but the stacker, frozen), the report of a failed run (tests/
#              report_test.py: the process each failure came under, its state and the end of its output, last,
#              after what was observed), the part masters awaiting each
#              line it judges (tests/masters_test.py, on a scripted log), and the tests of source.sh
#              (tests/source_test.sh); 2. OST at the commit of upstream.txt, taken by source.sh from
#              the git copy of OST the workshop keeps (never from OST's forge), the copy and the
#              commit's archive checked against the SHA-256 written there; 3. the proof of the
#              series against that commit (series.py prove: the index, the stack, each patch alone,
#              each at every position), then the series applied in the index's order by `git am`;
#              4. the envelope between ostserver and its workers named on its page of OST's documentation,
#              in each of its five languages, and MR on the client's messages (tests/envelope_doc.py, the lot
#              L5, and upstream's !286, in the base since d2a08f4b); every public and protected member of a
#              module's base classes classified on the contract of a module, in each of the five languages
#              (tests/module_contract_doc.py, L5.12); 5. the conformance suite of a worker against a worker
#              written from the envelope's page, right, then wrong one point at a time: each check must bite
#              (tests/conformance_test.py, #621).
#   build   source, then INDI and the build of ostserver and the modules the bench loads, and of the
#              modules only the conformance suite plays (CONFORMANCE_EXTRA).
#   all     build, then the tests beside the run (tests/run.sh: the PHD2 guide logs, an element's
#              value across threads; it also builds the comparison of the stars), then the conformance of
#              each module's worker to the envelope's page, the suite in ostserver's part (conformance.py,
#              #621: every module of OST's CMakeLists; its red fails the job once the bench has run), then
#              the bench (ost_bench.py): the nominal run and its client,
#              the case where the client must fail, the four drops (kill -9), the images per module,
#              the INDI clients OST opens by itself, a configuration saved and loaded again, the
#              navigator's capture that cannot start, allsky's exposure and delay, the logs of fixed
#              names, the masters in their workers (their chains of
#              requests, the sequencer's and the planner's delays on a slave that goes silent,
#              parkmanager's mode and phase across restarts, a slave that disappears or is not there,
#              a fallen module's restart, its backoff and its cap), the libraries each module's worker
#              maps, OST's tools out of its core (no library of the core defines one, no process without
#              a tool maps one), the stars of the extraction against StellarSolver's, the preview on demand, the
#              worker's host (what it links, its text drawn, its absence named), the probe of a module library
#              (a cold start, an MR, a library that crashes or hangs, a probe of another version), the position with no module
#              loaded (the mount, the location and the GPS time, by the GlobalDatastore), the drivers of d1 started through
#              indiserver's FIFO with the gap after each of its ends of file held open (fifo), the navigator's goto
#              after the mount's position at rest sent again (gotoend), ostserver started by its unit's line under
#              systemd's notification protocol, READY=1, its watchdog's beats, an MR off its loop (notify), each checked against
#              expectations.json, and the report: what was observed (JSON, also in observed.json), then, when
#              a part failed, each failed part with the state of the ostserver its failures came under and the end of
#              its output, then the failures (failures.txt, printed again at the end of the log). Not the stacker: frozen (#573), it went red at
#              random on a loaded runner, the code unchanged (runs 5159, 5171, 5196); played on
#              demand only, OST_BENCH_ONLY=stacker (below).
#
# OST_BENCH_BUNDLE, when set, is the path of the copy of OST, read in place of the workshop's
# (source.sh); checked all the same.
#
# OST_BENCH_ONLY, when set, is passed to ost_bench.py's --only: the parts of the bench to run, a drop
# alone among them (`drops:indiserver`), for a trial that proves one patch red, the stacker, frozen,
# which the job no longer plays (`stacker`, `stacker:<pass>`), or the measures (`measures`,
# `measures:m1`..., `measures:m6:<configuration>`, `measures:m8:<configuration>`), which the job never
# plays, and for which the script also builds the modules no part loads (OST_MEASURE_TARGETS); never
# set by the job, which plays every part but the frozen (tests/parts_test.py checks it).
#
# INDI is OST's own, 2.2.4: the bundle of .deb packages OST's CI image is built with (OST's
# CI/Dockerfile.build), which the job's image already has; elsewhere the script installs it from
# OST's generic package registry, checked by SHA-256, downloaded once and read again afterwards
# (4_Firmware/ci/pinned.sh; Ubuntu ships INDI 1.9.9; OST needs 2.0 or later), without its star
# catalogue: the bench does not plate-solve.
#
# Every step is timed, in the log as it ends and in a table at the end.

set -euo pipefail

BENCH_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
SERIES_DIR="$BENCH_DIR/upstream-patches"
MODE="${1:-all}"
case "$MODE" in
    source | build | all) ;;
    *)
        echo "ost-bench: unknown mode '$MODE' (source, build, all)" >&2
        exit 2
        ;;
esac
export DEBIAN_FRONTEND=noninteractive

# Where OST is taken and built; the bench's runs go under it too.
WORK="${OST_BENCH_WORK:-/tmp/ost-bench}"
SRC="$WORK/ostserver"
BUILD="$WORK/build"

INDI_BUNDLE_URL=https://gitlab.ostserver.fr/api/v4/projects/1/packages/generic/indi-deps/2.2.4/indi-deps-resolute.tar
# The bundle's SHA-256, as OST's registry gives it (packages/31/package_files, file_sha256) and as
# downloaded on 2026-10-27.
INDI_BUNDLE_SHA256=298567cdd69dcc040ad51ee9721b8fdfd59a8f8d61440707778ac9e8f81696d9
INDI_VERSION='2.2.4+202608202231~ubuntu26.04.1'
INDI_DEBS=(libindi1 libindi-data libindi-dev indi-bin)

# The modules the bench loads: their libraries only, beside ostserver, the host of their workers
# (the lot L16; nothing starts it but ostserver, nothing builds it for ostserver), the solver's process
# (ostsolverhost, which IndiModule starts beside its executable for a module's star extraction and plate
# solving, OST's 7ad7b478; nothing builds it for a module) and the two libraries every module links (OST
# builds them as dependencies). The monitor, a module without devices, for the
# INDI clients OST opens by itself; allsky, for its exposure and delay set from the protocol; the
# stacker (Gehelem's branch 247, in the base since 9d195676), for its stack of the camera's images, in its worker; the masters, each in a
# part of its own (the sequencer, the planner, parkmanager), and the guider the sequencer guides with.
OST_TARGETS=(ostserver ost-worker ostsolverhost ostnavigator ostinspector ostfocus ostmonitor ostallsky oststacker
    ostsequencer ostplanner ostparkmanager ostguider)
# Meteo, with the monitor and the planner a module without a tool, for the part `tools` alone (the lot L11): kept
# out of the build directory, where ostserver finds the modules every other part publishes (TOOLS_EXTRA, ost_bench.py).
# Beside it dofassistant (OST's 71099784), which no part loads: built so that it builds with the series, whose
# split of the core it follows as every module does (the lot L13, L13.7), its link line read by the part `links`.
TOOLS_EXTRA="$BUILD/tools-modules"
# The five other modules of the series, which no part of the bench loads: built only when
# OST_BENCH_ONLY names a measure (the measure M6 loads each of the fifteen alone), never by the job,
# whose duration and verdict they do not touch. Each is built on its own; one that does not build is
# a result of the measure (M6 says it missing), not a failure of the script. `frontend_www` is the front
# as the package installs it, which the measure M9 weighs.
OST_MEASURE_TARGETS=(ostblindpec ostdummy ostindipanel ostmeteo ostpolar frontend_www)
# The conformance of the workers (conformance.py) plays every module whose target OST's CMakeLists defines: those
# no part loads nor the job builds above (dummy, the INDI panel, polar today) are built for it, each on its own, and
# kept out of the build directory as meteo is, so that no part publishes them; one that does not build leaves the
# suite's set, its log saying why (build-<target>.log). The envelope's page, which the suite reads.
CONFORMANCE_EXTRA="$BUILD/conformance-modules"
CONFORMANCE_SUMMARY="$WORK/conformance-summary.txt"
rm -f "$CONFORMANCE_SUMMARY"
# The report of the bench's failures (ost_bench.py, in its work directory `runs`, written when a part failed): printed
# again by finish(), last, where the end of the log is read.
BENCH_FAILURES="$WORK/runs/failures.txt"
rm -f "$BENCH_FAILURES"
ENVELOPE_PAGE=documentation/content/dev/dev-worker/_index.en.md

fail() {
    echo "ost-bench: $*" >&2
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
    echo "ost-bench: the steps ($MODE), $SECONDS s in all:" >&2
    printf '  %s\n' "${step_rows[@]}" >&2
    # The conformance's table again, at the end of the log, where it is read: its full report is above the bench's.
    if [ -f "$CONFORMANCE_SUMMARY" ]; then
        echo "ost-bench: the conformance of the workers (its full report above, the step « the conformance of the workers »):" >&2
        cat "$CONFORMANCE_SUMMARY" >&2
    fi
    # The bench's failures again, last: each failed part, the state of the ostserver its failures came under and the
    # end of its output, then the failures (its report above, after what was observed).
    if [ -f "$BENCH_FAILURES" ]; then
        echo "ost-bench: the bench's failures (its report above, after what was observed; the step « the bench »):" >&2
        cat "$BENCH_FAILURES" >&2
    fi
    [ "$status" -eq 0 ] || echo "ost-bench: FAILED" >&2
    return "$status"
}
trap finish EXIT

pin() { # the value of key $1 in upstream.txt
    awk -v k="$1" '$1 == k { print $2; found = 1 } END { exit !found }' "$BENCH_DIR/upstream.txt" ||
        fail "no '$1' in $BENCH_DIR/upstream.txt"
}

step "system packages"
# git and python3 for the series and its proof, in every mode (curl, outside the job's image only, for
# INDI's bundle below); the rest of the bench's packages
# (paquets-ci: OST's build dependencies, what it needs at run time) in the other modes. In the job,
# the image has them and the step `Outils — apt` poses what it lacks, from the cache: nothing is
# installed here (4_Firmware/ci/system-packages.sh). Elsewhere (a bare ubuntu:26.04), what is not
# there is installed by apt-get, the indexes by their hash (by-hash, which Ubuntu's archive serves):
# a cache between the runner and the archive that kept a former Packages.gz under its plain name
# failed the update for half an hour at least on 2026-11-23 (« File has unexpected size … Mirror
# sync in progress? », trial runs 6026 to 6042); the same update by hash passed (trial run 6044).
SYSTEM_PACKAGES="$BENCH_DIR/../../4_Firmware/ci/system-packages.sh"
bash "$SYSTEM_PACKAGES" ca-certificates git python3
if [ "$MODE" != source ]; then
    bash "$SYSTEM_PACKAGES" --declared "$BENCH_DIR/paquets-ci"
fi

step "the self-test of the series' proof"
python3 -I "$BENCH_DIR/series.py" selftest ||
    fail "the proof of the series does not fail where it must, or fails where it must not"

step "the parts the job plays"
python3 -I "$BENCH_DIR/tests/parts_test.py" ||
    fail "the job does not play every part of the bench but the stacker, frozen (above: the difference)"

step "the report of a failed part"
python3 -I "$BENCH_DIR/tests/report_test.py" ||
    fail "the report of a failed run does not say, last, a failure's process and the end of its output (above: the difference)"

step "the part masters awaits each line it judges"
python3 -I "$BENCH_DIR/tests/masters_test.py" ||
    fail "the part masters judges a line of the log it has not awaited (above: the difference)"

step "the tests of OST's source"
bash "$BENCH_DIR/tests/source_test.sh" ||
    fail "source.sh does not fail where it must, or fails where it must not (above: the case)"

step "OST at its pinned commit, checked"
commit="$(pin commit)"
bash "$BENCH_DIR/source.sh" "$SRC" "$WORK"

step "the proof of the series"
python3 -I "$BENCH_DIR/series.py" prove --series "$SERIES_DIR" --repo "$SRC" --base "$commit" \
    --work "$WORK/series-proof" >&2 ||
    fail "the series is not proved on $commit (above: the case and the patch)"

step "the series of patches, in the index's order"
python3 -I "$BENCH_DIR/series.py" apply --series "$SERIES_DIR" --repo "$SRC" >&2 ||
    fail "the series does not apply on $commit"
if [ "$(git -C "$SRC" rev-parse HEAD)" = "$commit" ]; then
    echo "ost-bench: the series is empty: OST is built as pinned" >&2
else
    echo "ost-bench: OST is now $(git -C "$SRC" rev-parse HEAD)" >&2
    git -C "$SRC" log --format='  %h %s' "$commit..HEAD" >&2
fi

step "the envelope's documentation"
python3 -I "$BENCH_DIR/tests/envelope_doc.py" "$SRC" ||
    fail "the envelope between ostserver and its workers is not named on its page in every language (above: what is missing)"
step "the contract of a module"
python3 -I "$BENCH_DIR/tests/module_contract_doc.py" "$SRC" ||
    fail "a member of a module's base classes is not classified on the contract's page in every language (above: what is missing)"
step "the conformance suite against the worker of the page, right then wrong"
python3 -I "$BENCH_DIR/tests/conformance_test.py" "$SRC/$ENVELOPE_PAGE" ||
    fail "a check of the conformance suite does not bite, or bites beside its point (above: the case)"
[ "$MODE" != source ] || exit 0

step "INDI $INDI_VERSION, OST's bundle, checked"
if [ "$(dpkg-query -W -f '${Version}' indi-bin 2>/dev/null || true)" = "$INDI_VERSION" ] &&
    [ "$(dpkg-query -W -f '${Version}' libindi-dev 2>/dev/null || true)" = "$INDI_VERSION" ]; then
    echo "ost-bench: INDI $INDI_VERSION is already installed (the image has it)" >&2
else
    # The bundle, downloaded once per SHA-256 and read again afterwards (pinned.sh).
    [ "${GITHUB_ACTIONS:-}" != true ] ||
        fail "the job's image has no INDI $INDI_VERSION: nothing is installed in a CI job (the image moved?)"
    bash "$SYSTEM_PACKAGES" curl
    mkdir -p "$WORK/indi"
    bundle="$(bash "$BENCH_DIR/../../4_Firmware/ci/pinned.sh" indi-bundle "$INDI_BUNDLE_URL" "$INDI_BUNDLE_SHA256" \
        "OST's INDI bundle $INDI_VERSION")" || fail "the INDI bundle cannot be had at its SHA-256 $INDI_BUNDLE_SHA256 (above)"
    debs=()
    for name in "${INDI_DEBS[@]}"; do
        debs+=("indi-deps/${name}_${INDI_VERSION}_$([ "$name" = libindi-data ] && echo all || echo amd64).deb")
    done
    tar -x -f "$bundle" -C "$WORK/indi" indi-deps/SHA256SUMS "${debs[@]}"
    (cd "$WORK/indi/indi-deps" && grep -F -f <(printf '%s\n' "${debs[@]#indi-deps/}") SHA256SUMS | sha256sum --check --quiet) ||
        fail "a package of the bundle does not match its SHA256SUMS"
    apt-get install -y -qq --no-install-recommends -o Acquire::Retries=5 "${debs[@]/#/$WORK/indi/}" >/dev/null
fi
for name in "${INDI_DEBS[@]}"; do
    installed="$(dpkg-query -W -f '${Version}' "$name")"
    [ "$installed" = "$INDI_VERSION" ] || fail "$name $installed installed, not $INDI_VERSION"
done
echo "ost-bench: INDI $INDI_VERSION; Qt $(dpkg-query -W -f '${Version}' qt6-base-dev);" \
    "OpenCV $(dpkg-query -W -f '${Version}' libopencv-dev)" >&2

step "ostserver and the modules, built"
# The compile commands: the tests beside the run (tests/run.sh) compile with OST's own flags.
cmake -S "$SRC" -B "$BUILD" -G Ninja -DCMAKE_BUILD_TYPE=Release -DCMAKE_EXPORT_COMPILE_COMMANDS=ON \
    >"$WORK/cmake.log" 2>&1 ||
    { tail -n 60 "$WORK/cmake.log" >&2; fail "OST's cmake configuration failed"; }
# Half the cores: the runner is shared with the other jobs. No verdict of theirs depends on its speed
# (#569), nor any of the bench's (#581; `ondemand`'s, #590 and #593: its attentes are events, and OST no
# longer reads a rest as a fall, L17.8; README.md, « The machine's speed »): the half spares them the load
# of a full build beside them.
jobs=$(($(nproc) / 2))
[ "$jobs" -ge 1 ] || jobs=1
# OST's tools (the lot L11, L11.8): out of the core, loaded at their first use, so that no module of the bench
# but those that call a tool themselves builds them as a dependency. Built with the series that has them.
grep -q '^add_library(osttools ' "$SRC/CMakeLists.txt" && OST_TARGETS+=(osttools)
# StarExtractor (the lot L13, L13.2), which the tests beside the run compare with StellarSolver (the part
# `stars`): no module of the bench links it since the base extracts their stars in ostsolverhost (OST's
# 7ad7b478, L13.2 reduced at the move to 2579a243), the stacker calling SEP itself (L23.1). Built with the
# series that has it.
grep -q '^add_library(ostextractor ' "$SRC/CMakeLists.txt" && OST_TARGETS+=(ostextractor)
cmake --build "$BUILD" --parallel "$jobs" --target "${OST_TARGETS[@]}" >"$WORK/build.log" 2>&1 ||
    { grep -E -B2 -A8 'error|Error' "$WORK/build.log" | tail -n 80 >&2; fail "OST's build failed"; }
cmake --build "$BUILD" --parallel "$jobs" --target ostmeteo >"$WORK/build-ostmeteo.log" 2>&1 ||
    { grep -E -B2 -A8 'error|Error' "$WORK/build-ostmeteo.log" | tail -n 80 >&2; fail "OST's meteo did not build"; }
cmake --build "$BUILD" --parallel "$jobs" --target ostdofassistant >"$WORK/build-ostdofassistant.log" 2>&1 ||
    { grep -E -B2 -A8 'error|Error' "$WORK/build-ostdofassistant.log" | tail -n 80 >&2; fail "OST's dofassistant did not build"; }
rm -rf "$TOOLS_EXTRA"
mkdir -p "$TOOLS_EXTRA"
mv "$BUILD/libostmeteo.so" "$BUILD/libostdofassistant.so" "$TOOLS_EXTRA/"
rm -rf "$CONFORMANCE_EXTRA"
mkdir -p "$CONFORMANCE_EXTRA"
for module in $(sed -n 's/^add_library(ost\([a-z0-9]*\) SHARED.*/\1/p' "$SRC/CMakeLists.txt"); do
    case "$module" in basemodule | indimodule | tools) continue ;; esac
    if [ -e "$BUILD/libost$module.so" ] || [ -e "$TOOLS_EXTRA/libost$module.so" ]; then continue; fi
    if cmake --build "$BUILD" --parallel "$jobs" --target "ost$module" >"$WORK/build-ost$module.log" 2>&1; then
        mv "$BUILD/libost$module.so" "$CONFORMANCE_EXTRA/"
    else
        grep -E -B2 -A8 'error|Error' "$WORK/build-ost$module.log" | tail -n 40 >&2 || true
        echo "ost-bench: ost$module does not build (above): out of the conformance suite's set" >&2
    fi
done
echo "ost-bench: built for the conformance of the workers alone: $(cd "$CONFORMANCE_EXTRA" && ls)" >&2
if [[ ",${OST_BENCH_ONLY:-}," == *,measures* ]]; then
    for target in "${OST_MEASURE_TARGETS[@]}"; do
        if ! cmake --build "$BUILD" --parallel "$jobs" --target "$target" >"$WORK/build-$target.log" 2>&1; then
            grep -E -B2 -A8 'error|Error' "$WORK/build-$target.log" | tail -n 40 >&2 || true
            echo "ost-bench: $target does not build (above); the measures go on without it" >&2
        fi
    done
fi
echo "ost-bench: built on $jobs of $(nproc) cores: $(cd "$BUILD" && ls ostserver ost-worker ostsolverhost libost*.so libs/stellarsolver/libstellarsolver*.so* 2>/dev/null | tr '\n' ' ')" >&2
[ "$MODE" != build ] || exit 0

step "the tests beside the run"
bash "$BENCH_DIR/tests/run.sh" "$SRC" "$BUILD" >&2 ||
    fail "a test beside the run failed (above: which, and what it saw)"

# The conformance of each module's worker to the envelope's page, the suite in ostserver's part, every module of
# OST's CMakeLists (README.md, « The conformance of the workers »). Its red fails the job once the bench has run too,
# so that one red does not hide the other's verdict.
step "the conformance of the workers"
conformance=ok
QT_QPA_PLATFORM=offscreen LD_LIBRARY_PATH="$BUILD:$BUILD/libs/stellarsolver" \
    python3 -I "$BENCH_DIR/conformance.py" --page "$SRC/$ENVELOPE_PAGE" --worker "$BUILD/ost-worker" \
    --cmake "$SRC/CMakeLists.txt" --libdir "$BUILD" --libdir "$TOOLS_EXTRA" --libdir "$CONFORMANCE_EXTRA" \
    --build-logs "$WORK" --expect "$BENCH_DIR/expectations.json" --work "$WORK/conformance" \
    --summary "$CONFORMANCE_SUMMARY" || conformance=FAILED
step_end "$conformance"

step "the bench"
python3 -I "$BENCH_DIR/ost_bench.py" --build "$BUILD" --work "$WORK/runs" --bench "$BENCH_DIR" \
    ${OST_BENCH_ONLY:+--only "$OST_BENCH_ONLY"}
if [ "$conformance" != ok ]; then
    step_end ok
    fail "a worker does not do what the envelope's page says (above, « the conformance of the workers »: the module, the check, what it did)"
fi
