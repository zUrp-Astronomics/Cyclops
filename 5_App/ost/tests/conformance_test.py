#!/usr/bin/env python3
"""The conformance suite (conformance.py) against the worker of the page (tests/conformance_worker.py), right, then
wrong one point at a time: each check must bite. Played by bench.sh once the series is applied, before the build,
on every run of the job:

    python3 -I 5_App/ost/tests/conformance_test.py PAGE

PAGE is the envelope's page of the tree played (documentation/content/dev/dev-worker/_index.en.md): the suite
reads the version there, and the worker is given the same. The cases:

- `right`: the worker of the page: every check passed, the rest and the wake among them;
- one case per fault of the worker (FAULTS in conformance_worker.py): the check it breaks red, and no other;
- `listens`: a worker whose `register` says `listens`: the rest and the wake not applicable, and the suite red, an
  empty rest being red;
- the known deviations (`conformance.known`): declared and still red, the suite green (`known-kept`); declared and
  gone, the suite red (`known-gone`); declared, and another problem of the same check, the suite red (`known-other`:
  declared in the dump of `aa` only, the same element wrong in each `dumpAnswer` too); declared on the reference, the
  suite red (`known-reference`).

Every case is a suite of its own, in a process of its own, all at once. Exit status: 0 every case as said, 1 a
difference (each said). Standard library only.
"""

import json
import os
import re
import subprocess
import sys
import tempfile
import time

HERE = os.path.dirname(os.path.abspath(__file__))
SUITE = os.path.join(os.path.dirname(HERE), "conformance.py")
WORKER = os.path.join(HERE, "conformance_worker.py")
sys.path.insert(0, HERE)
from conformance_worker import FAULTS  # noqa: E402

CASE_TIMEOUT_S = 300


def cases():
    """(name, environment, suite's arguments, expected red checks per module, expected exit, a failure expected)."""
    one = ["--lib", "fake", "--reference", "fake"]
    two = ["--lib", "fake,ref", "--reference", "ref"]
    yield "right", {}, one, {"fake": set()}, 0, None
    for fault, check in FAULTS.items():
        yield fault, {"CONFORMANCE_FAULT": fault}, one, {"fake": {check}}, 1, f"fake: {check} red"
    yield "listens", {"CONFORMANCE_FAULT": "listens"}, one, {"fake": set()}, 1, "the rest and the wake passed on no module"
    deviation = {"seen": r"`type` \"integer\", none of the page's", "what": "an element of a type the page does not name"}
    dump = json.dumps({"fake": {"dump": deviation}})
    yield ("known-kept", {"CONFORMANCE_FAULT": "dump-type", "CONFORMANCE_FAULT_LIB": "fake"}, [*two, "--known", dump],
           {"fake": {"dump"}, "ref": set()}, 0, None)
    yield "known-gone", {}, [*two, "--known", dump], {"fake": set(), "ref": set()}, 1, "it is gone, remove its declaration"
    # Declared, and another problem of the same check beside it: the check red still (the declaration names the
    # element's type in the dump of `aa`, the same element in each `dumpAnswer` is the other problem).
    other = json.dumps({"fake": {"dump": {"seen": "the dump of `aa`\\.p\\.parms\\.e\\.exposure: `type`",
                                          "what": "the element's type, in the announce only"}}})
    yield ("known-other", {"CONFORMANCE_FAULT": "dump-type", "CONFORMANCE_FAULT_LIB": "fake"}, [*two, "--known", other],
           {"fake": {"dump"}, "ref": set()}, 1, "dump red beyond its known deviation")
    ref = json.dumps({"ref": {"dump": deviation}})
    yield ("known-reference", {"CONFORMANCE_FAULT": "dump-type", "CONFORMANCE_FAULT_LIB": "ref"}, [*two, "--known", ref],
           {"fake": set(), "ref": {"dump"}}, 1, "a known deviation declared on the reference")


def main(argv):
    if len(argv) != 2 or not os.path.isfile(argv[1]):
        print("usage: conformance_test.py PAGE", file=sys.stderr)
        return 2
    page = argv[1]
    with open(page, encoding="utf-8") as f:
        version = re.search(r"The current version is (\d+)\.", f.read())
    if not version:
        print(f"conformance_test: no « The current version is N. » on {page}", file=sys.stderr)
        return 1
    work = tempfile.mkdtemp(prefix="conformance-test-")
    t0 = time.monotonic()
    running = []
    for name, env, args, expected, status, failure in cases():
        out = os.path.join(work, f"{name}.json")
        log = open(os.path.join(work, f"{name}.log"), "wb")
        proc = subprocess.Popen(
            [sys.executable, "-I", SUITE, "--page", page, "--worker", f"{sys.executable} -I {WORKER}",
             "--work", os.path.join(work, name), "--settle", "1", "--json", out, *args],
            env=dict(os.environ, CONFORMANCE_ENVELOPE=version.group(1), **env), stdout=log, stderr=subprocess.STDOUT,
            stdin=subprocess.DEVNULL)
        log.close()
        running.append((name, proc, out, expected, status, failure))
    errors = []
    for name, proc, out, expected, status, failure in running:
        try:
            code = proc.wait(timeout=max(CASE_TIMEOUT_S - (time.monotonic() - t0), 1))
        except subprocess.TimeoutExpired:
            proc.kill()
            proc.wait()
            code = None
        try:
            with open(out) as f:
                got = json.load(f)
        except (OSError, ValueError):
            got = None
        problems = []
        if got is None:
            problems.append(f"no results (exit status {code})")
        else:
            for lib, reds in expected.items():
                results = got["results"].get(lib)
                if not isinstance(results, dict):
                    problems.append(f"{lib} not played: {results}")
                    continue
                red = {check for check, s in results.items() if s == "red"}
                if red != reds:
                    problems.append(f"{lib}: red {sorted(red) or 'none'}, expected {sorted(reds) or 'none'} "
                                    f"(the results: {results})")
            if code != status:
                problems.append(f"exit status {code}, expected {status} (failures: {got['failures']})")
            if failure and not any(failure in f for f in got["failures"]):
                problems.append(f"no failure « {failure} » among {got['failures']}")
            if name == "right" and got["rested"] != ["fake"]:
                problems.append(f"the rest and the wake passed on {got['rested']}, not on the worker")
        verdict = "as said" if not problems else "DIFFERENT"
        reds = "; ".join(f"{lib}: {', '.join(sorted(r)) or 'none'}" for lib, r in expected.items())
        print(f"conformance_test: {name:<17} red expected {reds:<34} exit {status}: {verdict}", file=sys.stderr)
        for problem in problems:
            print(f"    {problem}", file=sys.stderr)
        if problems:
            with open(os.path.join(work, f"{name}.log"), errors="replace") as f:
                for line in f.readlines()[-40:]:
                    print(f"    | {line.rstrip()}", file=sys.stderr)
            errors.append(name)
    print(f"conformance_test: {len(running)} cases in {time.monotonic() - t0:.0f} s, "
          f"{'every one as said' if not errors else 'different: ' + ', '.join(errors)}", file=sys.stderr)
    return 1 if errors else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
