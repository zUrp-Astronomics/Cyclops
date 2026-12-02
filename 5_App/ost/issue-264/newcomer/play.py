#!/usr/bin/env python3
"""Drives a newcomer's module through OST's protocol, as prove264.py drives dummy, from the keys in
driver.json: loads it by ML, writes the focal length, triggers the action, reads the published
result and the module's state. Prints one line per check; exit 0 when they all pass.

driver.json: lib, label, cmake_target, module (the label without spaces), param [prop, elt], action [prop, elt],
result [prop, elt]; state values are read from the property `signals` (elements state, statedescription).
"""

import argparse
import json
import os
import sys
import time


def main():
    a = argparse.ArgumentParser()
    a.add_argument("--bench", required=True)
    a.add_argument("--driver", required=True)
    args = a.parse_args()
    sys.path.insert(0, os.path.join(args.bench, "issue-264"))
    sys.path.insert(0, args.bench)
    from prove264 import Client
    d = json.load(open(args.driver, encoding="utf-8"))

    failed = []

    def check(name, ok, detail):
        print(f"[play] {'ok' if ok else 'FAILED'} {name}: {detail}", flush=True)
        if not ok:
            failed.append(name)

    c = Client()
    OK, ERROR = 1, 3
    module = d["module"]
    mods = c.until(lambda: c.modules() or None, timeout=30)
    print(f"[play] modules at start: {sorted(mods or [])}", flush=True)
    c.send("ML", {"lib": d["lib"], "label": d["label"]})
    loaded = c.until(lambda: module in c.modules() or None, timeout=30)
    check("ml", bool(loaded), f"ML lib={d['lib']} label={d['label']!r}: module {module!r} in the dump")
    if not loaded:
        c.close()
        sys.exit(1)

    pp, pe = d["param"]
    ap, ae = d["action"]
    rp, re = d["result"]
    write = d.get("write_event", "SV")

    def wr(p, e, v):
        if write == "SV":
            c.sv(module, p, e, v)
        else:
            c.sa(module, p, {e: v})

    def state():
        return c.value(module, "signals", "state"), c.value(module, "signals", "statedescription")

    initial = state()
    check("state.initial", initial[0] == 0 and initial[1] == "", f"at load: signals.state={initial[0]!r}, statedescription={initial[1]!r} (want 0, '', as skeleton says)")
    res_before = c.value(module, rp, re)
    wr(pp, pe, 250)
    got = c.until(lambda: c.value(module, pp, pe) == 250 or None, timeout=8)
    check("param", bool(got), f"{pp}.{pe} = 250 read back from a fresh dump: {c.value(module, pp, pe)!r}")

    wr(ap, ae, True)
    got = c.until(lambda: (c.value(module, rp, re) == 2 and state()[0] == OK and state()[1]) or None, timeout=8)
    res, st = c.value(module, rp, re), state()
    check("result", res == 2, f"action with 250 mm: {rp}.{re} = {res!r} (want 2.0)")
    check("state.ready", st[0] == OK and str(st[1]).lower() == "ready", f"signals.state={st[0]!r}, statedescription={st[1]!r} (want 1, 'ready')")

    # A focal length that is not strictly positive: the state goes to error and no new result appears.
    wr(pp, pe, 0)
    c.until(lambda: c.value(module, pp, pe) == 0 or None, timeout=8)
    wr(ap, ae, True)
    c.until(lambda: state()[0] == ERROR or None, timeout=8)
    res2, st2 = c.value(module, rp, re), state()
    check("state.error", st2[0] == ERROR, f"action with 0 mm: signals.state={st2[0]!r}, statedescription={st2[1]!r} (want 3)")
    check("result.after-error", res2 != 500 and res2 == res or res2 in (0, 0.0, "", None), f"action with 0 mm: {rp}.{re} = {res2!r} (no new result)")

    wr(pp, pe, 1000)
    c.until(lambda: c.value(module, pp, pe) == 1000 or None, timeout=8)
    wr(ap, ae, True)
    c.until(lambda: (c.value(module, rp, re) == 0.5 and state()[0] == OK) or None, timeout=8)
    res3, st3 = c.value(module, rp, re), state()
    check("result.again", res3 == 0.5 and st3[0] == OK, f"action with 1000 mm: {rp}.{re} = {res3!r}, signals.state={st3[0]!r}, statedescription={st3[1]!r}")

    c.close()
    print(f"[play] {'every check passed' if not failed else str(len(failed)) + ' check(s) FAILED: ' + ', '.join(failed)}", flush=True)
    sys.exit(0 if not failed else 1)


if __name__ == "__main__":
    main()
