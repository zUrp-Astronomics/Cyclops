#!/usr/bin/env bash
# The tests of the series' patches that are no part of OST's run, built against OST as bench.sh
# builds it (its compile_commands.json, its libostbasemodule and libostindimodule, and its libosttools, OST's
# tools out of the core since the lot L11's L11.8, which the tests call themselves) and run, each failing the bench when
# it fails (5_App/ost/README.md, "The tests beside the run"):
#   phd2guidelog_test  two PHD2 guide logs opened in the same second: two files (L1.6);
#   element_race_test  an element's value written on one thread, read on another: no torn read (L2.5);
#   preview_decode_test  a frame decoded with and without its preview: what the cores read the same (L12.1);
#   solver_parameters_test  the parameters a module sends to its solver's process written by the core as by
#                      StellarSolver, byte for byte, and the core's profiles StellarSolver's (L13.8).
# and builds, for the bench to run, stars_compare, the stars StellarSolver and StarExtractor extract, two
# module libraries that cannot be described, libostbenchcrash.so and libostbenchhang.so (probe_library.cpp,
# the part `probe`, L5.4), and three modules that make an author's mistakes, libostbenchmiss.so,
# libostbenchnostate.so and libostbenchctorstate.so (missing_module.cpp, the part `missing`, L5.15).
#     bash 5_App/ost/tests/run.sh <OST's source> <OST's build directory> [<seconds of the race>]
set -euo pipefail

TESTS="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
SRC="$1"
BUILD="$2"
SECONDS_OF_RACE="${3:-5}"
OUT="$BUILD/ost-bench-tests"
mkdir -p "$OUT"

# The flags OST compiles its element classes with: its include directories, definitions, standard.
mapfile -t FLAGS < <(python3 -I - "$BUILD/compile_commands.json" "$SRC/libs/model/element/elementimg.cpp" <<'PY'
import json, shlex, sys
entries = json.load(open(sys.argv[1]))
entry = next(e for e in entries if e["file"].endswith(sys.argv[2][-len("libs/model/element/elementimg.cpp"):]))
args = entry.get("arguments") or shlex.split(entry["command"])
skip = keep = False
for a in args[1:]:
    if skip or keep:
        if keep:
            print(a)
        skip = keep = False
        continue
    if a in ("-o", "-c", "-MF", "-MT", "-MQ"):
        skip = True
        continue
    if a == "-isystem":
        print(a)
        keep = True
        continue
    if a.startswith(("-I", "-D", "-std", "-isystem", "-f")) and not a.startswith("-fsanitize"):
        print(a)
PY
)
# OST's tools (the guide logs, fileio): in libosttools with the lot L11 (L11.8, L11.9), in the core's two
# libraries before; a test that calls a tool links it, as a module does, when the series has it.
tools=()
[ -f "$BUILD/libosttools.so" ] && tools=(-losttools)
for t in phd2guidelog_test element_race_test; do
    c++ "${FLAGS[@]}" -O1 -g -pthread "$TESTS/$t.cpp" -o "$OUT/$t" \
        -L"$BUILD" "${tools[@]}" -lostbasemodule -Wl,-rpath-link,"$BUILD/libs/stellarsolver" $(pkg-config --libs Qt6Core)
done
# The decoding without the preview (L12.1): fileio, in libosttools since L11.8 (in libostindimodule
# since 74d2dafb, in libostbasemodule before), its BLOB as libindi's, its QImage as Qt Gui's.
c++ "${FLAGS[@]}" -O1 -g -pthread "$TESTS/preview_decode_test.cpp" -o "$OUT/preview_decode_test" \
    -L"$BUILD" "${tools[@]}" -lostindimodule -lostbasemodule -lindiclient -Wl,-rpath-link,"$BUILD/libs/stellarsolver" $(pkg-config --libs Qt6Core Qt6Gui)
# The comparison of the stars (stars_compare.cpp): built here, beside the tests, and run by the bench's
# part `stars` (ost_bench.py) on its frames; with StarExtractor when OST's tree has it (the lot L13).
extractor=()
[ -f "$BUILD/libostextractor.a" ] && extractor=("$BUILD/libostextractor.a" "$BUILD/libs/stellarsolver/libsep.a")
c++ "${FLAGS[@]}" -O2 -pthread "$TESTS/stars_compare.cpp" -o "$OUT/stars_compare" "${extractor[@]}" \
    -L"$BUILD" "${tools[@]}" -lostindimodule -lostbasemodule -lindiclient -L"$BUILD/libs/stellarsolver" -lstellarsolver6 $(pkg-config --libs Qt6Core Qt6Gui)
# What a module sends to its solver's process without StellarSolver's library (L13.8, solver_parameters_test.cpp):
# the core's convertToMap() against the library's, and solverprofiles.h against StellarSolver's profiles; built when
# OST's tree has the profiles, against StellarSolver (the reference), the core loaded by the test itself.
parameters=()
if [ -f "$SRC/libs/solverprofiles.h" ]; then
    parameters=(solver_parameters_test)
    c++ "${FLAGS[@]}" -O1 -g -pthread "$TESTS/solver_parameters_test.cpp" -o "$OUT/solver_parameters_test" \
        -L"$BUILD/libs/stellarsolver" -lstellarsolver6 -ldl $(pkg-config --libs Qt6Core)
fi
# The libraries a probe cannot describe (probe_library.cpp): Qt Core's headers only, nothing of OST linked.
for broken in crash hang; do
    c++ -std=gnu++17 -shared -fPIC -O1 $(pkg-config --cflags Qt6Core) -DOST_BENCH_${broken^^} \
        "$TESTS/probe_library.cpp" -o "$OUT/libostbench$broken.so" $(pkg-config --libs Qt6Core)
done
# The modules of an author's mistakes (missing_module.cpp): a getProperty() on a key the store does not hold, a
# setStateEvent() without `signals`, in regime and in the constructor; built against the core as a module is.
for mistake in miss:MISS nostate:NO_STATE ctorstate:NO_STATE_CONSTRUCTOR; do
    c++ "${FLAGS[@]}" -shared -fPIC -O1 -g -DOST_BENCH_${mistake#*:} "$TESTS/missing_module.cpp" \
        -o "$OUT/libostbench${mistake%%:*}.so" -L"$BUILD" -lostbasemodule -Wl,-rpath-link,"$BUILD/libs/stellarsolver" \
        $(pkg-config --libs Qt6Core)
done
status=0
# OST's libraries, and theirs (StellarSolver's), found as ostserver finds them (ost_bench.py).
export LD_LIBRARY_PATH="$BUILD:$BUILD/libs/stellarsolver${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
for t in phd2guidelog_test element_race_test preview_decode_test "${parameters[@]}"; do
    args=()
    [ "$t" = element_race_test ] && args=("$SECONDS_OF_RACE")
    "$OUT/$t" "${args[@]}" && continue
    code=$?
    status=1
    # A crash prints nothing of its own: said here, the test's FAILED line with it.
    [ "$code" -gt 128 ] && echo "${t%_test}: FAILED (killed by signal $((code - 128)): crashed)"
done
exit "$status"
