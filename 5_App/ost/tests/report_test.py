#!/usr/bin/env python3
"""The report of a failed run of the bench (ost_bench.py), read from the end of the log: played by bench.sh before
the build, no OST, no network:

    python3 -I 5_App/ost/tests/report_test.py

Three checks:
- `exit_state()` says how a process the bench started stands, `alive`, `exit <code>` or `signal <n>`, its end
  reaped by reap() (the bench reaps every child, as a subreaper) as well as by its Popen: a process killed and
  reaped by reap() is `signal 9`, where its Popen's poll() says 0;
- `notify_start_failure()`, the line of the part notify when its start fails, tells a death from a slowness: the
  unit's line ended or alive, ostserver running or not, each instant from the launch or « never »;
- `Bench.run()` on three parts, each a stub that fails, two of them on a process named ostserver (`sleep` under that
  name, which teardown() kills as it kills ostserver): one left alive and judged after its teardown, one killed by
  SIGKILL before the part raises, the third starting none. The output ends with the report — each failed part, the
  state of the process its failure came under, noted before the teardown, the end of its files or a line saying
  there is none, then « FAILED, against expectations.json » and the failures —, after the whole JSON of what was
  observed; the report is no longer than REPORT_LINES, and written to failures.txt in the work directory,
  observed.json beside it.

It starts processes named ostserver and kills, as the bench does, every process of the machine named as the bench's
are (teardown()): the job's container, never a workstation. Exit status: 0 the report as said, 1 a difference (each
said). Standard library only.
"""

import importlib.util
import io
import json
import os
import shutil
import signal
import subprocess
import sys
import tempfile
import time

HERE = os.path.dirname(os.path.abspath(__file__))
BENCH = os.path.dirname(HERE)
SLEEP = shutil.which("sleep")


def load():
    sys.path.insert(0, BENCH)  # ost_bench.py imports ost_client beside it
    spec = importlib.util.spec_from_file_location("ost_bench", os.path.join(BENCH, "ost_bench.py"))
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def reaped(ost_bench, proc):
    """`proc` reaped by the bench's reap(), not by its Popen."""
    deadline = time.monotonic() + 10
    while proc.pid not in ost_bench.REAPED and time.monotonic() < deadline:
        ost_bench.reap()
        time.sleep(0.01)


def exit_states(ost_bench, errors):
    alive = subprocess.Popen([SLEEP, "30"])
    if ost_bench.exit_state(alive) != "alive":
        errors.append(f"a process running is {ost_bench.exit_state(alive)}, not alive")
    alive.kill()
    reaped(ost_bench, alive)
    got = ost_bench.exit_state(alive)
    if got != "signal 9" or alive.returncode != 0:
        errors.append(f"a process killed by SIGKILL and reaped by reap() is {got} (its Popen's returncode "
                      f"{alive.returncode}), not signal 9 (and 0, ECHILD)")
    three = subprocess.Popen(["/bin/sh", "-c", "exit 3"])
    reaped(ost_bench, three)
    if ost_bench.exit_state(three) != "exit 3":
        errors.append(f"a process ended by exit 3 and reaped by reap() is {ost_bench.exit_state(three)}")
    five = subprocess.Popen(["/bin/sh", "-c", "exit 5"])
    five.wait()
    if ost_bench.exit_state(five) != "exit 5":
        errors.append(f"a process ended by exit 5 and reaped by its Popen is {ost_bench.exit_state(five)}")


def notify_lines(ost_bench, errors):
    start = {"answered": False, "ready_once": False, "held": False, "ready_not_before_answer": False}
    dead = ost_bench.notify_start_failure(90, start, {"unit_line": "exit 125", "ostserver_running": False,
                                                      "port_open_s": 1.25})
    slow = ost_bench.notify_start_failure(90, start, {"unit_line": "alive", "ostserver_running": True,
                                                      "port_open_s": 0.8, "answered_s": 30.28})
    print(f"report_test: notify, dead: {dead}", file=sys.stderr)
    print(f"report_test: notify, slow: {slow}", file=sys.stderr)
    for line, want in ((dead, ("no client answered or no READY=1 within 90 s: ", "the unit's line exit 125",
                               "ostserver not running", "the port open after 1.25 s",
                               "the handshake answered never", "READY=1 never")),
                       (slow, ("the unit's line alive", "ostserver running", "the port open after 0.8 s",
                               "the handshake answered after 30.28 s", "READY=1 never"))):
        for piece in want:
            if piece not in line:
                errors.append(f"notify's line « {line} » does not say « {piece} »")


def fake_ostserver(bench, label, what="ostserver"):
    """A process named ostserver (sleep), started as start_ostserver() starts ostserver."""
    bench.ost = subprocess.Popen(["ostserver", "300"], executable=SLEEP, stdin=subprocess.DEVNULL)
    bench.launched(label, what)


def fresh(bench, name):
    bench.run_dir = os.path.join(bench.work, name)
    os.makedirs(bench.run_dir)


def a_run(ost_bench, errors):
    bench = ost_bench.Bench.__new__(ost_bench.Bench)
    bench.work = tempfile.mkdtemp(prefix="report-test-")
    bench.observed, bench.failures, bench.waits = {}, [], []
    bench.part, bench.launches, bench.failed_parts, bench.run_dir, bench.ost = None, [], [], None, None
    bench.expect = {"drops": {}}
    bench.seed = lambda: None
    bench.show_log = lambda label: None

    def allsky():  # judged after its teardown, as park is: ostserver alive until the teardown
        fresh(bench, "allsky")
        with open(os.path.join(bench.run_dir, "ostserver-allsky.log"), "w") as f:
            for i in range(200):
                f.write(f"allsky line {i}\n[indiserver] chatter {i}\n")
            f.write("allsky: the last line of its own\n")
        with open(os.path.join(bench.run_dir, "ostserver-allsky.out"), "w") as f:
            f.write("out one\nout two\n")
        fake_ostserver(bench, "allsky")
        bench.observed["allsky"] = {"exposure": 1}
        bench.teardown()
        bench.failures.append("allsky: exposure is 1, expectations.json says 2")

    def notify():  # the unit's line killed before the part raises; no .out, an empty .log
        fresh(bench, "notify")
        open(os.path.join(bench.run_dir, "ostserver-notify.log"), "w").close()
        fake_ostserver(bench, "notify", "the unit's line, /bin/sh")
        bench.ost.send_signal(signal.SIGKILL)
        reaped(ost_bench, bench.ost)
        raise RuntimeError("no client answered or no READY=1 within 90 s")

    def logs():  # no ostserver started
        bench.failures.append("logs: the solver's log is missing")

    bench.allsky, bench.notify, bench.logs = allsky, notify, logs
    ost_bench.become_subreaper = lambda: None
    stdout, sys.stdout = sys.stdout, io.StringIO()
    try:
        status = bench.run({"allsky", "notify", "logs"})
    finally:
        output, sys.stdout = sys.stdout.getvalue(), stdout
    lines = output.splitlines()
    try:
        dumped = lines.index("ost-bench: == what was observed (JSON):")
        begins = lines.index(next(line for line in lines if line.startswith("ost-bench: == the failed parts")))
    except (ValueError, StopIteration):
        errors.append(f"the output has no JSON of what was observed or no report after it: {lines[-20:]}")
        return
    report = lines[begins:]
    print("report_test: the report of the run:", file=sys.stderr)
    for line in report:
        print(f"  | {line}", file=sys.stderr)
    with open(os.path.join(bench.work, "observed.json")) as f:
        if json.load(f) != bench.observed or "allsky" not in bench.observed:
            errors.append("observed.json is not what was observed")
    json_end = next(i for i in range(dumped + 1, len(lines)) if lines[i] == "}")
    if json.loads("\n".join(lines[dumped + 1:json_end + 1])) != bench.observed:
        errors.append("the output does not hold the whole JSON of what was observed")
    if status != 1:
        errors.append(f"run() returned {status} on failures, not 1")
    if begins < json_end:
        errors.append("the report comes before the JSON")
    if len(report) > ost_bench.REPORT_LINES:
        errors.append(f"the report has {len(report)} lines, more than {ost_bench.REPORT_LINES}")
    with open(os.path.join(bench.work, ost_bench.FAILURES_FILE)) as f:
        if f.read().splitlines() != report:
            errors.append(f"{ost_bench.FAILURES_FILE} is not the report printed")
    text = "\n".join(report)
    failed = report.index("ost-bench: == FAILED, against expectations.json:")
    if report[failed + 1:] != [f"ost-bench:   {failure}" for failure in bench.failures] or len(bench.failures) != 3:
        errors.append(f"the report does not end with the failures, one per line: {report[failed:]}")
    for piece in ("-- allsky: 1 failure", "ostserver-allsky, started as ostserver: alive; in allsky/",
                  "ostserver-allsky.out, its last 2 of 2 lines:", "      out two",
                  "ostserver-allsky.log, its last ", " of 201 lines but indiserver's (200, not shown):",
                  "      allsky: the last line of its own",
                  "-- notify: 1 failure", "ostserver-notify, started as the unit's line, /bin/sh: signal 9, "
                  "ostserver not running", "ostserver-notify.out: not there, no output", "ostserver-notify.log: empty",
                  "-- logs: 1 failure", "its failure 1: no ostserver started by logs before it, no output nor state of one"):
        if piece not in text:
            errors.append(f"the report does not say « {piece} »")
    if "[indiserver]" in text or "allsky line 199" not in text:
        errors.append("the end of the log shown is not ostserver's own last lines")
    shutil.rmtree(bench.work, ignore_errors=True)


def main():
    ost_bench = load()
    errors = []
    exit_states(ost_bench, errors)
    notify_lines(ost_bench, errors)
    a_run(ost_bench, errors)
    for error in errors:
        print(f"report_test: FAILED: {error}", file=sys.stderr)
    if not errors:
        print("report_test: a failed part's report says its failures, its process's state and the end of its output, "
              "last", file=sys.stderr)
    return 1 if errors else 0


if __name__ == "__main__":
    sys.exit(main())
