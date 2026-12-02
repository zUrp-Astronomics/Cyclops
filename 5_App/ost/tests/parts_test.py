#!/usr/bin/env python3
"""The parts the job `ost-bench` plays: every part of the bench (`PARTS`, ost_bench.py) but `stacker`,
frozen (#573), and the stacker still played when it is named. Played by bench.sh before the build:

    python3 -I 5_App/ost/tests/parts_test.py

The job runs `bench.sh` without `OST_BENCH_ONLY`, so ost_bench.py without `--only`: the parts it plays are
the default of `--only`. The check takes that default, then plays `Bench.run()` on it with every part
replaced by a stub that notes its name (no OST, no process started): it fails when the parts played are
not exactly `PARTS` without `stacker` — another part excluded, or a part added to `PARTS` that `run()`
does not play —, when `stacker` alone does not play the stacker, or when a line of the CI's workflow,
not a comment, names `OST_BENCH_ONLY`. Exit status: 0 the parts as said, 1 a difference (each said). Standard library only.
"""

import importlib.util
import os
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
BENCH = os.path.dirname(HERE)
CI = os.path.join(BENCH, "..", "..", ".gitea", "workflows", "ci.yml")
# The one part the job does not play (#573): written here, not read from ost_bench.py, so that freezing
# another part there fails this check.
FROZEN = {"stacker"}


def load():
    sys.path.insert(0, BENCH)  # ost_bench.py imports ost_client beside it
    spec = importlib.util.spec_from_file_location("ost_bench", os.path.join(BENCH, "ost_bench.py"))
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def played(ost_bench, parts):
    """The parts Bench.run(parts) plays, every part a stub: the names, in the order played."""
    bench = ost_bench.Bench.__new__(ost_bench.Bench)
    seen = []
    nominal = {"processes": 0, "indi_connections": 0, "device_lists": 0, "libraries": 0, "indiserver_inherited": 0}
    bench.work = tempfile.mkdtemp(prefix="parts-test-")
    bench.observed, bench.failures = {}, []
    bench.part, bench.launches, bench.failed_parts = None, [], []
    bench.expect = {"nominal": nominal, "drops": {"ostserver": {}}}
    bench.seed = bench.teardown = lambda: None
    bench.show_log = lambda label: None
    bench.measures = lambda *a: seen.append("measures")

    def nominal_run():
        seen.append("nominal")
        bench.observed.update(nominal=dict(nominal), nominal_client_exit=0, client_must_fail_exit=1)
    bench.nominal = nominal_run
    bench.drop = lambda target: seen.append("drops")
    bench.stacker = lambda passes: seen.append("stacker")
    for part in ost_bench.PARTS:
        if part not in ("nominal", "drops", "stacker"):
            setattr(bench, part, lambda part=part: seen.append(part))
    ost_bench.become_subreaper = lambda: None
    stdout, sys.stdout = sys.stdout, open(os.devnull, "w")
    try:
        bench.run(set(parts))
    finally:
        sys.stdout.close()
        sys.stdout = stdout
    if bench.failures:
        seen.append(f"failures {bench.failures}")
    return seen


def main():
    ost_bench = load()
    errors = []
    parts = set(ost_bench.PARTS)
    default = ost_bench.arguments().get_default("only").split(",")
    if set(default) != parts - FROZEN or len(default) != len(set(default)):
        errors.append(f"the job's parts (the default of --only) are {sorted(default)}: excluded "
                      f"{sorted(parts - set(default))}, expected {sorted(FROZEN)} alone")
    seen = played(ost_bench, default)
    if sorted(set(seen)) != sorted(parts - FROZEN) or len(seen) != len(set(seen)):
        errors.append(f"the job plays {seen}: missing {sorted(parts - FROZEN - set(seen))}, "
                      f"beyond {sorted(set(seen) - (parts - FROZEN))}")
    on_demand = played(ost_bench, ["stacker"])
    if on_demand != ["stacker"]:
        errors.append(f"`--only stacker` plays {on_demand}, not the stacker alone")
    with open(CI) as f:  # its comments may name it: a trial sets it
        if any("OST_BENCH_ONLY" in line for line in f if not line.lstrip().startswith("#")):
            errors.append(f"{os.path.normpath(CI)} sets OST_BENCH_ONLY: the job must play the default parts")
    for error in errors:
        print(f"parts_test: FAILED: {error}", file=sys.stderr)
    if not errors:
        print(f"parts_test: the job plays the {len(seen)} parts but {sorted(FROZEN)}, `stacker` on demand",
              file=sys.stderr)
    return 1 if errors else 0


if __name__ == "__main__":
    sys.exit(main())
