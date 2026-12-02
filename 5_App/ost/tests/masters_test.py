#!/usr/bin/env python3
"""The part `masters` judges each line of the log it reads once it has awaited it. Played by bench.sh
before the build:

    python3 -I 5_App/ost/tests/masters_test.py [OST_BENCH_PY]

`Bench.masters()` of `ost_bench.py` (beside this directory, or the file given) is played whole, without OST:
its client, its start and the dump's values are stubs, and ostserver's log is a script. A line of the script
is written only as the bench waits (each turn of `wait_dump()`, the loop under `wait_log()`, writes the
next), and only once the order that causes it has been sent (`startsequence`, the planner's `start`) — so a
line the part reads without having awaited it is not there yet. The script is an order OST may write, its
workers beside each other: after the sequencer's « resetting calibration and restarting », the guider's
« Resetting calibration data », « Starting guiding » and « No calibration data found », each a turn later
(the race of #639); after the navigator's « Slewing to », the sequencer's « Profile bplan loaded », the mount
at its target at once. Two cases:

- `late`: every line comes, each after the one the part waits for before it: `reset_then_guide` must be
  expectations.json's, `planner_values_then_goto.sequencer_profile_loaded` true, and no failure on
  `reset_then_guide` noted;
- `absent`: the guider's second « Starting guiding » never comes: the part must note a failure that names
  that line, and none that names another.

Nothing waits for a duration: the stubs count turns. Exit status: 0 the part judged as said, 1 a difference
(each said). Standard library only.
"""

import importlib.util
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
BENCH = os.path.dirname(HERE)
# Turns of wait_dump() before it gives up: more than the lines of any phase of the script.
TURNS = 50
# The guider's lines after the sequencer's « resetting calibration and restarting », in OST's order and words
# (README.md, « The masters, in their workers »).
GUIDER_AFTER_RESET = ("Resetting calibration data", "Starting guiding", "No calibration data found - starting calibration first")


def load(path):
    sys.path.insert(0, BENCH)  # ost_bench.py imports ost_client beside it
    spec = importlib.util.spec_from_file_location("ost_bench", path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def script(ob, target, absent=()):
    """ostserver's log, phase by phase: each phase opened by the order that causes it, (module, action), its
    lines in the order OST writes them, but those of `absent` (the guider's lines after the reset, by text)."""
    s, g, f, n, p = ob.SEQUENCER, ob.GUIDER, ob.FOCUS, ob.NAVIGATOR, ob.PLANNER
    # Written here, as OST writes them, not read from ost_bench.py: the part is judged on OST's lines.
    reset = [f"[{g}] {text}" for text in GUIDER_AFTER_RESET]
    return [
        ((p, "start"), [f"[{n}] Slewing to {target}", f"[{s}] Profile bplan loaded"]),
        ((s, "startsequence"), [f"[{f}] Profile LRGB loaded", f"[{f}] Start focus"]),
        ((s, "startsequence"), [f"[{g}] Profile guide-1s loaded", f"[{g}] Starting guiding",
                                f"[{s}] RMS 0.33 arcsec exceeded threshold 0.01 arcsec",
                                f"[{s}] The guider aborted: resetting calibration and restarting",
                                *(line for line in reset if not any(a in line for a in absent))]),
    ]


class Log:
    """The script written as the bench waits: `order()` opens the next phase its order causes, `turn()`
    writes the next line of the phases opened."""

    def __init__(self, phases):
        self.phases = list(phases)
        self.pending = []
        self.lines = ["[controller] ostserver started"]

    def order(self, module, action):
        if self.phases and self.phases[0][0] == (module, action):
            self.pending += self.phases.pop(0)[1]

    def turn(self):
        if self.pending:
            self.lines.append(self.pending.pop(0))


class Client:
    """The client of ostserver masters() is given: its orders noted in the log's script, nothing else."""

    def __init__(self, log, modules):
        self.log, self.modules = log, modules

    def set_value(self, module, prop, element, value):
        if prop == "actions" and value is True:
            self.log.order(module, element)

    def wait_mount(self, module, seconds):
        return 0.0, 89.0  # at the pole, where the mount starts

    def mount_position(self, module):
        return 3.0, 69.0  # the planner's target, masters() computes it from the pole: reached at once

    def send(self, message):
        pass

    def pump(self, seconds, until=None):
        return until() if until else None

    def close(self):
        pass


def play(ob, absent=()):
    """masters() on the script; its observed values and its failures."""
    with open(os.path.join(BENCH, "expectations.json")) as f:
        expect = json.load(f)
    log = Log(script(ob, expect["masters"]["target"], absent))
    ost = Client(log, list(expect["masters"]["modules"]))
    bench = ob.Bench.__new__(ob.Bench)
    bench.expect, bench.observed, bench.failures = expect, {}, []
    bench.fresh_run = bench.teardown = lambda *a: None
    bench.show_logs = bench.show_log = lambda *a: None
    bench.start_masters = lambda *a, **k: ost
    bench.load_profile = lambda *a: None
    bench.stop_sequence = lambda *a: None
    bench.run_log = lambda mark=0: log.lines[mark:]
    values = {(ob.GUIDER, "calibrationvalues", "calPulseRA"): 1.5}
    bench.dumped = lambda ost, module, prop, elt, *a, **k: values.get((module, prop, elt))

    def wait_dump(ost, until, seconds):
        """until() at each turn, a line of the script written after each; up to TURNS turns."""
        for _ in range(TURNS):
            if until():
                return True
            log.turn()
        return until()
    bench.wait_dump = wait_dump
    ob.processes = lambda: {}
    stdout, sys.stdout = sys.stdout, open(os.devnull, "w")
    try:
        bench.masters()
    finally:
        sys.stdout.close()
        sys.stdout = stdout
    return bench.observed.get("masters", {}), bench.failures, expect["masters"]


def main():
    ob = load(sys.argv[1] if len(sys.argv) > 1 else os.path.join(BENCH, "ost_bench.py"))
    errors = []
    observed, failures, cfg = play(ob)
    if observed.get("reset_then_guide") != cfg["reset_then_guide"]:
        errors.append(f"late: reset_then_guide is {observed.get('reset_then_guide')}, the guider's lines each written "
                      f"after the sequencer's; expectations.json says {cfg['reset_then_guide']}")
    if observed.get("planner_values_then_goto", {}).get("sequencer_profile_loaded") is not True:
        errors.append(f"late: the sequencer's « Profile bplan loaded », written after the navigator's « Slewing to », "
                      f"not seen: {observed.get('planner_values_then_goto')}")
    if any("reset_then_guide" in failure for failure in failures):
        errors.append(f"late: failures noted {[f for f in failures if 'reset_then_guide' in f]}")
    _, failures, _ = play(ob, absent=("Starting guiding",))
    named = [f for f in failures if "reset_then_guide" in f and "« Starting guiding »" in f]
    others = [f for f in failures if "reset_then_guide" in f
              and any(f"« {text}" in f for text in ("Resetting calibration data", "No calibration data found"))]
    if not named:
        errors.append(f"absent: no failure names the guider's « Starting guiding », which never came: {failures}")
    if others:
        errors.append(f"absent: failures name lines that came: {others}")
    for error in errors:
        print(f"masters_test: FAILED: {error}", file=sys.stderr)
    if not errors:
        print("masters_test: the part masters awaits each of the guider's lines after the sequencer's, and names "
              "the one that does not come", file=sys.stderr)
    return 1 if errors else 0


if __name__ == "__main__":
    sys.exit(main())
