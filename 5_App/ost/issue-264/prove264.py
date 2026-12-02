#!/usr/bin/env python3
"""The proof of the rewrite of OST's dummy module (5_App/ost/issue-264/README.md): ostserver built
without the patches (--original) and with them (--rewritten), each with its two INDI simulators
and two instances of the module, driven through OST's WebSocket protocol.

    prove264.py --original DIR --rewritten DIR --work DIR --bench DIR --probe-json FILE
                --output FILE [--run RUN] [--patches SHA256:NAME,...] [--only PART,...]

Each DIR is an install made by prove.sh: ostserver, OST's libraries, the fifteen modules, the probe
modules (probe264.cpp) in DIR/probe. --bench is 5_App/ost (its ost_client.py speaks the protocol).

Every check has an id, written literally in this file: check264.py verifies that each line of the
versioned output (--output) is one of them, played on the build its line says. A concept check
must pass on the rewritten module and fail on the original one: the proof bites, or this exits 1.
Standard library only.
"""

import argparse
import json
import os
import shutil
import signal
import socket
import sqlite3
import subprocess
import sys
import time

PORT = 9624
INDI_PORT = 7624
WAIT_S = 60
PROPERTY_TIMEOUT_S = 6.0
# Two instances: their labels differ, because the controller refuses a second module of the same name.
ALPHA = "Alpha"
BETA = "Beta"
CAMERA = "CCD Simulator"
MOUNT = "Telescope Simulator"
ALL_MODULES = [("Focus", "Focus"), ("Guider", "Guider"), ("Inspector", "Inspector"), ("Monitor", "Monitor"),
               ("Navigator", "Navigator"), ("Parkmanager", "Parkmanager"), ("Planner", "Planner"), ("Polar", "Polar"),
               ("Sequencer", "Sequencer"), ("Allsky", "Allsky"), ("BlindPec", "Blindpec"), ("IndiPanel", "Indipanel"),
               ("Meteo", "Meteo"), ("Stacker", "Stacker"), ("Catalogue", "Dummy")]
# `libraries` varies with the moment it is read and with the git of the build (libs/basemodule.cpp:26-29, :440).
VOLATILE_LIBRARY_FIELDS = {"startdatetime", "baseGithash", "baseGitdate", "baseGitmessage", "baseversion",
                           "baseindiGithash", "baseindiGitdate", "baseindiGitmessage", "baseindiVersion",
                           "thisGithash", "thisGitdate", "thisGitmessage", "thisversion"}


def fingerprint(path):
    h = subprocess.run(["sha256sum", path], capture_output=True, text=True, check=True).stdout
    return h.split()[0]


class Client:
    """One connection to OST's protocol: every message read is kept in self.events, in order."""

    def __init__(self, port=PORT, language="en", timeout=8):
        from ost_client import WebSocket
        deadline = time.monotonic() + WAIT_S
        self.ws = None
        while time.monotonic() < deadline:
            try:
                self.ws = WebSocket("127.0.0.1", port, timeout)
                break
            except OSError:
                time.sleep(0.05)
        if self.ws is None:
            raise RuntimeError("ostserver does not answer on its WebSocket")
        self.events = []
        self.language = language
        self.last_dump = None
        self.scale = 1.0  # shortened on the original build, where most waits end on a timeout

    def close(self):
        self.ws.close()

    def send(self, event, body):
        self.ws.send({event: body})

    def pump(self, seconds=0.1):
        """Reads what the server sent for `seconds`, every parsed message into self.events."""
        end = time.monotonic() + seconds
        while time.monotonic() < end:
            remaining = max(0.01, end - time.monotonic())
            self.ws.sock.settimeout(min(remaining, 0.05))
            try:
                text = self.ws.receive()
            except (socket.timeout, TimeoutError):
                continue
            if text is None:
                continue
            try:
                message = json.loads(text)
            except ValueError:
                continue
            if isinstance(message, dict):
                self.events.append(message)

    def dump(self):
        self.ws.sock.settimeout(8)
        before = len(self.events)
        self.send("DU", {"language": self.language})
        deadline = time.monotonic() + 15
        while time.monotonic() < deadline:
            self.pump(0.05)
            for message in self.events[before:]:
                if "d" in message and isinstance(message["d"], dict) and "m" in message["d"]:
                    self.last_dump = message["d"]
                    return self.last_dump
        raise RuntimeError("no dump")

    def modules(self):
        return self.dump()["m"]

    def prop(self, module, prop):
        m = self.modules().get(module)
        if not isinstance(m, dict):
            return None
        return (m.get("p") or {}).get(prop)

    def value(self, module, prop, element):
        p = self.prop(module, prop)
        if not p or element not in (p.get("e") or {}):
            return None
        return p["e"][element].get("value")

    def element(self, module, prop, element):
        p = self.prop(module, prop)
        if not p or element not in (p.get("e") or {}):
            return None
        return p["e"][element]

    def sv(self, module, prop, element, value):
        self.send("SV", {"m": {module: {"p": {prop: {"e": {element: value}}}}}})

    def sa(self, module, prop, values):
        self.send("SA", {"m": {module: {"p": {prop: {"e": values}}}}})

    def grid(self, event, module, prop, values=None, line=None):
        body = {}
        if values is not None:
            body["e"] = values
        if line is not None:
            body["i"] = line
        self.send(event, {"m": {module: {"p": {prop: body}}}})

    def icon(self, event, module, prop, element=None):
        body = {} if element is None else {"e": {element: ""}}
        self.send(event, {"m": {module: {"p": {prop: body}}}})

    def profile(self, event, module, name):
        self.send(event, {"m": {module: {"profile": name}}})

    def until(self, predicate, timeout=PROPERTY_TIMEOUT_S, step=0.15):
        """The first non-falsy result of predicate(), read from fresh dumps; None on timeout."""
        deadline = time.monotonic() + timeout * self.scale
        last = None
        while True:
            try:
                last = predicate()
            except (KeyError, TypeError, IndexError):
                last = None
            if last:
                return last
            if time.monotonic() >= deadline:
                return last
            time.sleep(step)

    def wait_value(self, module, prop, element, want, timeout=PROPERTY_TIMEOUT_S):
        return self.until(lambda: self.value(module, prop, element) == want or None, timeout)

    def logs_since(self, mark):
        return [e["l"] for e in self.events[mark:] if "l" in e and isinstance(e["l"], dict)]

    def events_since(self, mark, key):
        return [e for e in self.events[mark:] if key in e or any(k.split("-")[0] == key for k in e)]


class Ost:
    def __init__(self, prove, inst, name, conf="none", db=None, connect=True):
        self.dir = os.path.join(prove.work, name)
        if os.path.isdir(self.dir):
            shutil.rmtree(self.dir)
        os.makedirs(os.path.join(self.dir, "media"))
        if db:
            shutil.copy(db, os.path.join(self.dir, "ost.db"))
        paths = [inst, os.path.join(inst, "probe")]
        env = dict(os.environ, QT_QPA_PLATFORM="offscreen", LD_LIBRARY_PATH=":".join(paths),
                   OST264_PROBE_OUT=os.path.join(self.dir, "probe.jsonl"),
                   OST264_PROBE_JSON=prove.probe_json)
        env.update(getattr(prove, "extra_env", {}))
        self.proc = subprocess.Popen(
            [os.path.join(inst, "ostserver"), f"--dbpath={self.dir}/", f"--webroot={self.dir}/media",
             f"--libpath={inst}", f"--configuration={conf}", "--indiserver=N", "--grant=0",
             "--lng=en", "--loglevel=1", f"--logfile={self.dir}/ostserver.log", "--systemwatchinterval=0"],
            cwd=self.dir, env=env, stdout=open(os.path.join(self.dir, "ostserver.out"), "wb"),
            stderr=subprocess.STDOUT, stdin=subprocess.DEVNULL)
        self.client = Client() if connect else None

    def connect_ready(self):
        self.client.until(lambda: self.client.modules(), timeout=WAIT_S)
        return self

    def stop(self):
        try:
            if self.client:
                self.client.close()
        except Exception:
            pass
        if self.proc.poll() is None:
            self.proc.send_signal(signal.SIGTERM)
            try:
                self.proc.wait(10)
            except subprocess.TimeoutExpired:
                self.proc.kill()
                self.proc.wait()
        for _ in range(200):
            try:
                socket.create_connection(("127.0.0.1", PORT), 0.1).close()
                time.sleep(0.05)
            except OSError:
                break
        return self.proc.returncode


class Prove:
    def __init__(self, args):
        self.args = args
        self.original = os.path.abspath(args.original)
        self.rewritten = os.path.abspath(args.rewritten)
        self.work = os.path.abspath(args.work)
        self.probe_json = os.path.abspath(args.probe_json)
        os.makedirs(self.work, exist_ok=True)
        sys.path.insert(0, os.path.abspath(args.bench))
        self.lines = []
        self.failures = []
        self.build = ""
        self.indi = None

    # -- recording -------------------------------------------------------------------------

    def say(self, text):
        print(text, flush=True)
        self.lines.append(text)

    def check(self, cid, ok, observed=""):
        """A concept check: ok must be true on the rewritten module, false on the original one."""
        ok = bool(ok)
        status = "ok" if ok else "FAILED"
        self.say(f"[{self.build}] {status} {cid} :: {observed}")
        if self.build == "rewritten" and not ok:
            self.failures.append(f"{cid} fails on the rewritten module: {observed}")
        if self.build == "original" and ok:
            self.failures.append(f"{cid} passes on the original module: the proof does not bite there")

    def fact(self, cid, ok, observed=""):
        """A check of the build as a whole, the same expected on both builds (criterion 3)."""
        self.say(f"[{self.build}] {'ok' if ok else 'FAILED'} {cid} :: {observed}")
        if not ok:
            self.failures.append(f"{cid}: {observed}")

    def answer(self, cid, observed):
        """A point of the survey's section 10, as observed: played, never failing the run."""
        self.say(f"[answer] {cid} :: {observed}")

    # -- the bench -----------------------------------------------------------------------------

    def start_indi(self):
        self.stop_indi()
        self.indi = subprocess.Popen(["indiserver", "-p", str(INDI_PORT), "indi_simulator_telescope", "indi_simulator_ccd"],
                                     stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        for _ in range(200):
            try:
                socket.create_connection(("127.0.0.1", INDI_PORT), 0.2).close()
                break
            except OSError:
                time.sleep(0.05)
        time.sleep(1.0)

    def stop_indi(self):
        if self.indi and self.indi.poll() is None:
            self.indi.terminate()
            try:
                self.indi.wait(5)
            except subprocess.TimeoutExpired:
                self.indi.kill()
                self.indi.wait()
        self.indi = None
        subprocess.run(["pkill", "-9", "-f", "indi_simulator"], check=False)
        subprocess.run(["pkill", "-9", "-x", "indiserver"], check=False)
        for _ in range(100):
            try:
                socket.create_connection(("127.0.0.1", INDI_PORT), 0.2).close()
                time.sleep(0.05)
            except OSError:
                return

    def seed_db(self, inst, name, confs):
        """A database made by this ostserver, with the configurations `confs` {name: [(label, type, profile)]}."""
        ost = Ost(self, inst, f"seed-{name}", "none")
        ost.connect_ready()
        ost.stop()
        db_path = os.path.join(self.work, f"seed-{name}.db")
        shutil.copy(os.path.join(ost.dir, "ost.db"), db_path)
        db = sqlite3.connect(db_path)
        for conf, rows in confs.items():
            for label, kind, profile in rows:
                db.execute("INSERT INTO CONFIGURATIONS VALUES (?, ?, ?, ?)", (conf, label, kind, profile))
        db.commit()
        db.close()
        return db_path

    def indi_prop(self, spec):
        out = subprocess.run(["indi_getprop", "-t", "2", spec], capture_output=True, text=True, timeout=10).stdout
        return out.strip().rsplit("=", 1)[-1] if "=" in out else None

    # -- the concepts --------------------------------------------------------------------------

    def play(self, inst, build, db):
        self.build = build
        self.say(f"== the concepts, played on the {build} dummy")
        self.start_indi()
        ost = Ost(self, inst, f"concepts-{build}", "catalogue", db=db)
        ost.connect_ready()
        c = ost.client
        if build == "original":
            c.scale = 0.3
        try:
            c.until(lambda: BETA in c.modules() and ALPHA in c.modules(), timeout=30)
            time.sleep(2.0)  # INDI connect, device enumeration (IndiModule connects after 500 ms)
            for concept in (self.c_skeleton, self.c_types, self.c_permission, self.c_directedit, self.c_autoupdate,
                            self.c_rules, self.c_lovs, self.c_grids, self.c_profiles, self.c_graphs, self.c_status,
                            self.c_actions, self.c_progress, self.c_enable, self.c_dynamic, self.c_icons, self.c_logs,
                            self.c_lifecycle, self.c_families, self.c_intermodule, self.c_guards, self.c_indi, self.c_images):
                try:
                    concept(c, ost)
                except Exception as exc:
                    self.check(f"crash.{concept.__name__}", False, f"{type(exc).__name__}: {exc}")
        finally:
            if getattr(self, "french", None):
                self.french.close()
                self.french = None
            code = ost.stop()
            self.stop_indi()
        return code

    def c_skeleton(self, c, ost):
        libraries = c.dump()["controllerdata"]["libraries"]
        info = libraries.get("libostdummy") or {}
        if self.build == "rewritten":
            self.qrc_loaded = c.prop(ALPHA, "types") is not None
        self.check("skeleton.description", info.get("description") == "Dummy module: a working catalogue of what a module can do",
                   f"infos.description={info.get('description')!r}")
        infos = (c.modules().get(ALPHA) or {}).get("infos") or {}
        self.check("skeleton.instance-infos", infos.get("classname") == "Dummy" and infos.get("description", "").startswith("Dummy module:")
                   and infos.get("library") == "dummy" and infos.get("modulelabel") == ALPHA,
                   f"classname={infos.get('classname')}, library={infos.get('library')}, label={infos.get('modulelabel')}")

    def c_types(self, c, ost):
        c.sv(ALPHA, "types", "flag", True)
        self.check("types.bool-drives-light", c.wait_value(ALPHA, "types", "lamp", 1), f"lamp={c.value(ALPHA, 'types', 'lamp')}")
        c.sv(ALPHA, "types", "count", 42)
        self.check("types.int-drives-progress", c.until(lambda: (c.element(ALPHA, "types", "meter") or {}).get("value", {}).get("value") == 42 or None),
                   f"meter={c.value(ALPHA, 'types', 'meter')}")
        c.sv(ALPHA, "types", "ratio", 2.5)
        self.check("types.float-read", c.until(lambda: " 2.5 " in str(c.value(ALPHA, "types", "summary") or "") or None), f"summary={c.value(ALPHA, 'types', 'summary')!r}")
        c.sv(ALPHA, "types", "text", "/stream")
        self.check("types.string-drives-video", c.until(lambda: (c.value(ALPHA, "types", "clip") or {}).get("url") == "/stream" or None), f"clip={c.value(ALPHA, 'types', 'clip')!r}")
        c.sv(ALPHA, "types", "day", {"year": 2027, "month": 3, "day": 4})
        c.sv(ALPHA, "types", "hour", {"hh": 1, "mm": 2, "ss": 3, "ms": 0})
        c.sv(ALPHA, "types", "moment", {"year": 2027, "month": 3, "day": 4, "hh": 5, "mm": 6, "ss": 7, "ms": 8})
        self.check("types.date-time-written", c.until(lambda: "2027-03-04" in str(c.value(ALPHA, "types", "summary") or "") and "01:02:03" in str(c.value(ALPHA, "types", "summary") or "") or None),
                   f"summary={c.value(ALPHA, 'types', 'summary')!r}")
        moment = c.value(ALPHA, "types", "moment") or {}
        self.check("types.datetime-echoed", moment.get("year") == 2027 and moment.get("hh") == 5, f"moment={moment}")
        pic = c.value(ALPHA, "types", "picture") or {}
        url = pic.get("urljpeg")
        self.check("types.image-written", url and os.path.isfile(os.path.join(ost.dir, "media", url)), f"picture.urljpeg={url!r}")

    def c_permission(self, c, ost):
        mark = len(c.events)
        c.sv(ALPHA, "permro", "value", "should not stick")
        c.pump(1.0)
        logs = c.logs_since(mark)
        self.check("permission.ro-refused", any("readonly" in str(l.get("t", "")) for l in logs) and c.value(ALPHA, "permro", "value") in (None, ""),
                   f"value={c.value(ALPHA, 'permro', 'value')!r}, log error seen={any('readonly' in str(l.get('t', '')) for l in logs)}")
        c.sv(ALPHA, "permrw", "value", "rw-value")
        self.check("permission.rw-copied", c.wait_value(ALPHA, "permro", "value", "rw-value"), f"permro.value={c.value(ALPHA, 'permro', 'value')!r}")
        c.sv(ALPHA, "permwo", "value", "wo-value")
        self.check("permission.wo-accepted", c.wait_value(ALPHA, "permro", "lastwrite", "wo-value"), f"permro.lastwrite={c.value(ALPHA, 'permro', 'lastwrite')!r}")

    def c_directedit(self, c, ost):
        c.sv(ALPHA, "direct", "alone", 5)
        self.check("directedit.sv-alone-accepted", c.wait_value(ALPHA, "directresult", "alone", 5), f"directresult.alone={c.value(ALPHA, 'directresult', 'alone')}")
        mark = len(c.events)
        c.sv(ALPHA, "direct", "first", 9)
        c.pump(0.8)
        logs = c.logs_since(mark)
        self.check("directedit.sv-on-form-refused", any("requires SA" in str(l.get("t", "")) for l in logs) and c.value(ALPHA, "direct", "first") == 0,
                   f"first={c.value(ALPHA, 'direct', 'first')}")
        c.sa(ALPHA, "direct", {"alone": 5, "first": 3})
        c.pump(0.6)
        self.check("directedit.sa-incomplete-dropped", c.value(ALPHA, "direct", "first") == 0, f"first={c.value(ALPHA, 'direct', 'first')} after an SA without `second`")
        c.sa(ALPHA, "direct", {"alone": 5, "first": 3, "second": 4})
        self.check("directedit.sa-accepted", c.wait_value(ALPHA, "directresult", "sum", 7), f"sum={c.value(ALPHA, 'directresult', 'sum')}")

    def c_autoupdate(self, c, ost):
        c.sv(ALPHA, "autodefault", "value", 11)
        self.check("autoupdate.element-flag-inert", c.wait_value(ALPHA, "autodefault", "value", 11), f"value={c.value(ALPHA, 'autodefault', 'value')} (element autoupdate=false, property default true)")
        mark = len(c.events)
        c.sv(ALPHA, "autooff", "even", 3)
        c.pump(0.6)
        logs = c.logs_since(mark)
        self.check("autoupdate.property-off-module-refuses-odd", c.value(ALPHA, "autooff", "even") == 0 and any("refuses the odd value 3" in str(l.get("t", "")) for l in logs),
                   f"even={c.value(ALPHA, 'autooff', 'even')}")
        c.sv(ALPHA, "autooff", "even", 8)
        self.check("autoupdate.property-off-module-writes-even", c.wait_value(ALPHA, "autooff", "even", 8), f"even={c.value(ALPHA, 'autooff', 'even')}")
        c.sv(ALPHA, "autooff", "forced", 6)
        self.check("autoupdate.element-true-still-written-by-base", c.wait_value(ALPHA, "autooff", "forced", 6), f"forced={c.value(ALPHA, 'autooff', 'forced')}")

    def c_rules(self, c, ost):
        c.sv(ALPHA, "ruleone", "b", True)
        self.check("rules.one-of-many-selects", c.until(lambda: c.value(ALPHA, "ruleone", "b") is True and c.value(ALPHA, "ruleone", "a") is False or None), f"a={c.value(ALPHA,'ruleone','a')}, b={c.value(ALPHA,'ruleone','b')}")
        self.check("rules.result-followed", c.wait_value(ALPHA, "ruleresult", "one", "b"), f"ruleresult.one={c.value(ALPHA,'ruleresult','one')!r}")
        c.sv(ALPHA, "ruleone", "b", False)
        c.pump(0.5)
        self.check("rules.one-of-many-refuses-unset", c.value(ALPHA, "ruleone", "b") is True, f"b={c.value(ALPHA,'ruleone','b')} after a false")
        c.sv(ALPHA, "ruleatmost", "a", True)
        c.sv(ALPHA, "ruleatmost", "b", True)
        self.check("rules.at-most-one", c.until(lambda: c.value(ALPHA, "ruleatmost", "b") is True and c.value(ALPHA, "ruleatmost", "a") is False or None), "b lit, a cleared")
        c.sv(ALPHA, "ruleatmost", "b", False)
        self.check("rules.at-most-one-allows-none", c.wait_value(ALPHA, "ruleatmost", "b", False), "unset allowed")
        c.sv(ALPHA, "ruleany", "a", True)
        c.sv(ALPHA, "ruleany", "b", True)
        self.check("rules.any", c.until(lambda: c.value(ALPHA, "ruleany", "a") is True and c.value(ALPHA, "ruleany", "b") is True or None), "both lit")
        c.sv(ALPHA, "ruleactions", "next", True)
        self.check("rules.setelt-keeps-the-rule", c.until(lambda: c.value(ALPHA, "ruleone", "c") is True and c.value(ALPHA, "ruleone", "b") is False or None) and c.wait_value(ALPHA, "ruleresult", "one", "c"),
                   "next moves b to c, through setElt")
        self.check("rules.button-released", c.wait_value(ALPHA, "ruleactions", "next", False), "released after")

    def c_lovs(self, c, ost):
        def lov(e):
            return dict((c.element(ALPHA, "lovs", e) or {}).get("listOfValues") or {})

        self.check("lov.local-from-json", lov("local") == {"a": "Alpha", "b": "Beta"}, f"local={lov('local')}")
        self.check("lov.int-and-float-locals", lov("localint") == {"1": "One", "2": "Two"} and lov("localfloat") == {"0.5": "Half", "1.5": "One and a half"},
                   f"localint={lov('localint')}, localfloat={lov('localfloat')}")
        module_lov = (c.modules().get(ALPHA, {}).get("l") or {}).get("colours") or {}
        self.check("lov.module-scope", "red" in str(module_lov) and (c.element(ALPHA, "lovs", "module") or {}).get("lovScope") == "module",
                   f"colours={module_lov}, scope={(c.element(ALPHA, 'lovs', 'module') or {}).get('lovScope')}")
        controller = (c.element(ALPHA, "lovs", "controller") or {}).get("lovScope")
        controller_lov = (c.dump().get("lovs") or {}).get("loadedModules-dummy") or ""
        self.check("lov.controller-scope", controller == "controller" and ALPHA in str(controller_lov) and BETA in str(controller_lov),
                   f"scope={controller}, loadedModules-dummy={controller_lov}")
        c.sv(ALPHA, "lovactions", "add", True)
        self.check("lov.add-at-run-time", c.until(lambda: "c" in lov("local") or None), f"local={lov('local')}")
        c.sv(ALPHA, "lovactions", "remove", True)
        self.check("lov.remove-at-run-time", c.until(lambda: "c" not in lov("local") and lov("local") or None), f"local={lov('local')}")

    def c_grids(self, c, ost):
        def rows():
            return (c.prop(ALPHA, "gridedit") or {}).get("grid")

        def sum_rows():
            return c.value(ALPHA, "gridsum", "rows"), c.value(ALPHA, "gridsum", "total")

        c.grid("GC", ALPHA, "gridedit", {"name": "one", "qty": 2})
        c.grid("GC", ALPHA, "gridedit", {"name": "two", "qty": 3})
        self.check("grid.gc-adds", c.until(lambda: rows() and len(rows()) == 2 or None), f"grid={rows()}")
        self.check("grid.module-recomputes", c.until(lambda: sum_rows() == (2, 5) or None), f"rows,total={sum_rows()}")
        c.grid("GU", ALPHA, "gridedit", {"name": "two", "qty": 30}, line=1)
        self.check("grid.gu-updates", c.until(lambda: sum_rows() == (2, 32) or None), f"rows,total={sum_rows()}")
        c.grid("GH", ALPHA, "gridedit", line=1)
        self.check("grid.gh-moves-up", c.until(lambda: rows() and rows()[0][0] == "two" or None), f"grid={rows()}")
        c.grid("GB", ALPHA, "gridedit", line=0)
        self.check("grid.gb-moves-down", c.until(lambda: rows() and rows()[0][0] == "one" or None), f"grid={rows()}")
        c.grid("GF", ALPHA, "gridedit", line=0)
        self.check("grid.gf-fetches", c.wait_value(ALPHA, "gridsum", "fetched", "one"), f"gridsum.fetched={c.value(ALPHA, 'gridsum', 'fetched')!r}")
        c.grid("GD", ALPHA, "gridedit", line=0)
        self.check("grid.gd-deletes", c.until(lambda: sum_rows() == (1, 30) or None), f"rows,total={sum_rows()}")
        c.grid("GR", ALPHA, "gridedit")
        self.check("grid.gr-resets", c.until(lambda: sum_rows() == (0, 0) or None), f"rows,total={sum_rows()}")
        log = (c.prop(ALPHA, "gridlog") or {}).get("grid")
        self.check("grid.result-grid-fifo", log is not None and len(log) == 5, f"{len(log) if log is not None else None} rows, gridLimit 5, events played: 9")

    def c_profiles(self, c, ost):
        c.sv(ALPHA, "profiled", "value", 123)
        c.sv(ALPHA, "profiled", "name", "first")
        c.sv(ALPHA, "unprofiled", "value", 7)
        c.grid("GC", ALPHA, "gridedit", {"name": "kept", "qty": 1})
        c.until(lambda: c.value(ALPHA, "profiled", "value") == 123)
        c.profile("PS", ALPHA, "p264")
        self.check("profile.fs-heard", c.until(lambda: (c.value(ALPHA, "profileinfo", "saves") or 0) >= 1 and c.value(ALPHA, "profileinfo", "current") == "p264" or None),
                   f"profileinfo.saves={c.value(ALPHA, 'profileinfo', 'saves')}, current={c.value(ALPHA, 'profileinfo', 'current')!r}")
        handler_before = c.value(ALPHA, "profileinfo", "handlercalls")
        c.sv(ALPHA, "profiled", "value", 999)
        c.sv(ALPHA, "unprofiled", "value", 8)
        c.grid("GR", ALPHA, "gridedit")
        c.until(lambda: c.value(ALPHA, "profiled", "value") == 999)
        self.check("profile.fc-heard", c.until(lambda: (c.value(ALPHA, "profileinfo", "changes") or 0) >= 1 or None), f"profileinfo.changes={c.value(ALPHA, 'profileinfo', 'changes')}")
        c.profile("PL", ALPHA, "p264")
        self.check("profile.restored", c.wait_value(ALPHA, "profiled", "value", 123) and c.value(ALPHA, "profiled", "name") == "first", f"profiled.value={c.value(ALPHA, 'profiled', 'value')}, name={c.value(ALPHA, 'profiled', 'name')!r}")
        self.check("profile.unsaved-not-restored", c.value(ALPHA, "unprofiled", "value") == 8, f"unprofiled.value={c.value(ALPHA, 'unprofiled', 'value')} (hasprofile off)")
        self.check("profile.grid-restored", (c.prop(ALPHA, "gridedit") or {}).get("grid") == [["kept", 1]], f"grid={(c.prop(ALPHA, 'gridedit') or {}).get('grid')}")
        self.check("profile.handler-not-called-on-load", c.until(lambda: (c.value(ALPHA, "profileinfo", "handlercalls") or 0) == (handler_before or 0) + 1 and (c.value(ALPHA, "profileinfo", "loads") or 0) >= 1 or None),
                   f"handlercalls={c.value(ALPHA, 'profileinfo', 'handlercalls')} (one SV after the save, none from the load), loads={c.value(ALPHA, 'profileinfo', 'loads')}")

    def c_graphs(self, c, ost):
        for key, cid in (("graphxy", "graph.xy"), ("graphdy", "graph.dy"), ("graphphd", "graph.phd"),
                         ("graphsxy", "graph.sxy"), ("graphsdy", "graph.sdy")):
            before = len((c.prop(ALPHA, key) or {}).get("grid") or [])
            c.sv(ALPHA, "graphactions", "add", True)
            ok = c.until(lambda: len((c.prop(ALPHA, key) or {}).get("grid") or []) == before + 1 and (c.prop(ALPHA, key) or {}).get("graphType") or None)
            self.check(cid, ok, f"grid rows {before}+1, graphType={(c.prop(ALPHA, key) or {}).get('graphType')}, params={(c.prop(ALPHA, key) or {}).get('graphParams')}")
        c.sv(ALPHA, "graphactions", "clear", True)
        self.check("graph.clear", c.until(lambda: all(len((c.prop(ALPHA, k) or {"grid": [1]}).get("grid") or []) == 0 for k in ("graphxy", "graphsdy")) or None), "every grid cleared")

    def c_status(self, c, ost):
        c.sv(ALPHA, "jobparms", "steps", 3)
        c.sv(ALPHA, "jobparms", "stepms", 200)
        c.sv(ALPHA, "actions", "start", True)
        self.check("status.busy-on-start", c.until(lambda: c.value(ALPHA, "signals", "state") == 2 and c.value(ALPHA, "signals", "statedescription") == "busy" or None), f"state={c.value(ALPHA, 'signals', 'state')}, description={c.value(ALPHA, 'signals', 'statedescription')!r}")
        self.check("status.ready-at-the-end", c.until(lambda: c.value(ALPHA, "signals", "statedescription") == "ready" and c.value(ALPHA, "signals", "state") == 1 and c.value(ALPHA, "signals", "event") == "done" or None, timeout=8),
                   f"state={c.value(ALPHA, 'signals', 'state')}, description={c.value(ALPHA, 'signals', 'statedescription')!r}, event={c.value(ALPHA, 'signals', 'event')!r}, val_int={c.value(ALPHA, 'signals', 'val_int')}")
        c.sv(ALPHA, "jobparms", "failat", 2)
        c.sv(ALPHA, "actions", "start", True)
        self.check("status.error-named", c.until(lambda: c.value(ALPHA, "signals", "state") == 3 and c.value(ALPHA, "signals", "event") == "jobfailed" or None, timeout=8),
                   f"state={c.value(ALPHA, 'signals', 'state')}, event={c.value(ALPHA, 'signals', 'event')!r}")
        c.sv(ALPHA, "jobparms", "failat", 0)

    def c_actions(self, c, ost):
        c.sv(ALPHA, "jobparms", "steps", 20)
        c.sv(ALPHA, "jobparms", "stepms", 200)
        c.until(lambda: c.value(ALPHA, "jobparms", "steps") == 20 or None)
        runs_before = c.value(ALPHA, "job", "runs") or 0
        c.sv(ALPHA, "actions", "start", True)
        self.check("actions.lit-on-click", c.until(lambda: c.value(ALPHA, "actions", "start") is True or None), f"actions.start={c.value(ALPHA, 'actions', 'start')}")
        mark = len(c.events)
        c.sv(ALPHA, "jobparms", "steps", 2)
        c.pump(0.4)
        self.check("actions.params-disabled-while-running", c.value(ALPHA, "jobparms", "steps") == 20 and any("disabled" in str(l.get("t", "")) for l in c.logs_since(mark)),
                   f"steps={c.value(ALPHA, 'jobparms', 'steps')}")
        c.sv(ALPHA, "actions", "start", True)
        c.pump(0.4)
        self.check("actions.restart-refused", c.value(ALPHA, "job", "runs") == runs_before + 1, f"runs={c.value(ALPHA, 'job', 'runs')}, before={runs_before}")
        c.sv(ALPHA, "actions", "abort", True)
        self.check("actions.abort-releases", c.until(lambda: c.value(ALPHA, "actions", "start") is False and c.value(ALPHA, "actions", "abort") is False or None), f"start={c.value(ALPHA, 'actions', 'start')}, abort={c.value(ALPHA, 'actions', 'abort')}")
        self.check("actions.abort-ends-on-ready", c.until(lambda: c.value(ALPHA, "signals", "event") == "abort" and c.value(ALPHA, "signals", "statedescription") == "ready" or None), f"event={c.value(ALPHA, 'signals', 'event')!r}, description={c.value(ALPHA, 'signals', 'statedescription')!r}")
        self.check("actions.params-enabled-after", c.until(lambda: (c.prop(ALPHA, "jobparms") or {}).get("enabled") is True or None), f"enabled={(c.prop(ALPHA, 'jobparms') or {}).get('enabled')}")
        c.sv(ALPHA, "jobparms", "steps", 3)
        c.sv(ALPHA, "jobparms", "stepms", 100)
        c.until(lambda: c.value(ALPHA, "jobparms", "steps") == 3 or None)
        c.sv(ALPHA, "actions", "start", True)
        self.check("actions.released-at-the-end", c.until(lambda: c.value(ALPHA, "signals", "event") == "done" and c.value(ALPHA, "actions", "start") is False or None, timeout=8), f"start={c.value(ALPHA, 'actions', 'start')}")

    def c_progress(self, c, ost):
        # c_actions and c_status ran operations: the determinate bar is at 100, the labels have moved on.
        bar = c.value(ALPHA, "job", "bar") or {}
        self.check("progress.bar-reaches-100", isinstance(bar, dict) and bar.get("value") == 100, f"bar={bar}")
        self.check("progress.dynlabel-written", isinstance(bar, dict) and str(bar.get("dynlabel", "")).startswith("Step"), f"bar.dynlabel={bar.get('dynlabel') if isinstance(bar, dict) else bar!r}")
        spinner = c.element(ALPHA, "job", "spinner") or {}
        self.check("progress.spinner-type-from-json", spinner.get("prgtype") == "spinner", f"spinner.prgtype={spinner.get('prgtype')}")

    def c_enable(self, c, ost):
        c.sv(ALPHA, "lockactions", "lock", True)
        self.check("enable.property-disabled", c.until(lambda: (c.prop(ALPHA, "lockable") or {}).get("enabled") is False or None), f"enabled={(c.prop(ALPHA, 'lockable') or {}).get('enabled')}")
        mark = len(c.events)
        c.sv(ALPHA, "lockable", "value", 5)
        c.pump(0.4)
        self.check("enable.write-refused-while-disabled", c.value(ALPHA, "lockable", "value") == 0 and any("disabled" in str(l.get("t", "")) for l in c.logs_since(mark)), f"value={c.value(ALPHA, 'lockable', 'value')}")
        c.sv(ALPHA, "lockactions", "unlock", True)
        c.until(lambda: (c.prop(ALPHA, "lockable") or {}).get("enabled") is True or None)
        c.sv(ALPHA, "lockable", "value", 6)
        self.check("enable.write-accepted-when-enabled", c.wait_value(ALPHA, "lockable", "value", 6), f"value={c.value(ALPHA, 'lockable', 'value')}")

    def c_dynamic(self, c, ost):
        mark = len(c.events)
        absent = c.prop(ALPHA, "dynprop") is None
        c.sv(ALPHA, "dynactions", "create", True)
        self.check("dynamic.created", absent and c.until(lambda: c.element(ALPHA, "dynprop", "text") is not None or None), f"absent before={absent}, dynprop.text present={c.element(ALPHA, 'dynprop', 'text') is not None}")
        ap_mark = len(c.events)
        c.sv(ALPHA, "dynactions", "send", True)
        c.pump(0.5)
        ap_seen = [e for e in c.events[ap_mark:] if any(k.split("-")[0] == "ap" for k in e) and ALPHA in str(e) and "dynprop" in str(e)]
        self.check("dynamic.senddump-publishes", ap_seen, f"{len(ap_seen)} ap event(s) on dynprop")
        c.sv(ALPHA, "dynactions", "delete", True)
        self.check("dynamic.deleted", c.until(lambda: c.prop(ALPHA, "dynprop") is None or None), f"dynprop gone={c.prop(ALPHA, 'dynprop') is None}")
        c.pump(0.3)
        dp_seen = [e for e in c.events[mark:] if any(k.split("-")[0] == "dp" for k in e)]
        self.check("dynamic.dp-event", dp_seen, f"{len(dp_seen)} dp event(s)")

    def c_icons(self, c, ost):
        for ev, cid, element, expected in (("I1", "icons.i1", None, "I1"), ("I2", "icons.i2", None, "I2"), ("I3", "icons.i3", None, "I3"),
                                           ("I4", "icons.i4", None, "I4"), ("J1", "icons.j1", "field", "J1 field"), ("J2", "icons.j2", "field", "J2 field")):
            c.icon(ev, ALPHA, "icons", element)
            self.check(cid, c.wait_value(ALPHA, "iconresult", "last", expected), f"last={c.value(ALPHA, 'iconresult', 'last')!r}")

    def c_logs(self, c, ost):
        # The second client stays connected: ostserver keeps a grant per peer address, and the end
        # of any connection from that address removes it (see defects.md).
        french = Client(language="fr")
        self.french = french
        french.dump()
        mark_en = len(c.events)
        mark_fr = len(french.events)
        c.sv(ALPHA, "logactions", "info", True)
        c.sv(ALPHA, "logactions", "warning", True)
        c.sv(ALPHA, "logactions", "error", True)
        c.sv(ALPHA, "logactions", "debug", True)
        c.pump(1.0)
        french.pump(1.0)
        en = [l for l in c.logs_since(mark_en) if l.get("t", "").startswith("Catalogue message")]
        fr = [l for l in french.logs_since(mark_fr) if l.get("t", "").startswith("Message du catalogue")]
        self.check("logs.translated-en", {l["t"] for l in en} == {"Catalogue message info", "Catalogue message warning", "Catalogue message error", "Catalogue message debug"},
                   f"{sorted(l['t'] for l in en)}")
        self.check("logs.translated-fr-by-client", "Message du catalogue info" in {l["t"] for l in fr}, f"{sorted(l['t'] for l in fr)}")
        levels = sorted({l.get("l") for l in en})
        self.check("logs.levels", len(levels) >= 3, f"levels={levels}")

    def c_lifecycle(self, c, ost):
        c.sv(ALPHA, "lifeparm", "value", 7)
        c.until(lambda: c.value(ALPHA, "lifeparm", "value") == 7)
        c.profile("PS", ALPHA, "life")
        c.pump(0.5)
        c.send("ML", {"lib": "dummy", "label": "Gamma", "profile": "life"})
        self.check("life.constructor-sees-json-default", c.until(lambda: c.value("Gamma", "lifeinfo", "inconstructor") == 1 or None, timeout=10),
                   f"inconstructor={c.value('Gamma', 'lifeinfo', 'inconstructor')} (JSON default 1)")
        self.check("life.afterinit-sees-profile", c.value("Gamma", "lifeinfo", "inafterinit") == 7, f"inafterinit={c.value('Gamma', 'lifeinfo', 'inafterinit')} (profile value 7)")
        self.check("life.webroot-known-after-init", c.value("Gamma", "lifeinfo", "webroot") is True, f"webroot={c.value('Gamma', 'lifeinfo', 'webroot')}")
        had = c.value("Gamma", "lifeinfo", "inafterinit") is not None
        c.send("MK", {"name": "Gamma"})
        self.check("life.killed", c.until(lambda: "Gamma" not in c.modules() or None) and had, f"killed, lifeinfo present before: {had}")

    def c_families(self, c, ost):
        lib = c.dump()["controllerdata"]["libraries"].get("libostdummy") or {}
        self.check("family.in-library-info", "catalogue" in (lib.get("families") or []), f"families={lib.get('families')}")
        infos = (c.modules().get(ALPHA) or {}).get("infos") or {}
        self.check("family.in-instance-infos", "catalogue" in (infos.get("families") or []), f"families={infos.get('families')}")
        scope = (c.element(ALPHA, "slaves", "familymember") or {}).get("lovScope")
        self.check("family.slot-lists-members", scope == "controller", f"slaves.familymember scope={scope}")

    def c_intermodule(self, c, ost):
        def select(mod, peer):
            c.sv(mod, "slaves", "peermodule", peer)
            c.until(lambda: c.value(mod, "slaves", "peermodule") == peer or None)

        select(ALPHA, BETA)
        select(BETA, ALPHA)
        c.sv(ALPHA, "peerparms", "text", "ping")
        c.until(lambda: c.value(ALPHA, "peerparms", "text") == "ping" or None)
        c.sv(ALPHA, "peeractions", "sendvalue", True)
        self.check("intermodule.setvalue", c.wait_value(BETA, "peerinbox", "text", "ping") and c.wait_value(BETA, "peerresult", "received", "ping"),
                   f"Beta.peerinbox.text={c.value(BETA, 'peerinbox', 'text')!r}")
        self.check("intermodule.button-released", c.wait_value(ALPHA, "peeractions", "sendvalue", False), "released")
        c.sv(ALPHA, "peeractions", "createline", True)
        self.check("intermodule.createline", c.until(lambda: len((c.prop(BETA, "peerlines") or {}).get("grid") or []) >= 1 or None), f"Beta.peerlines={(c.prop(BETA, 'peerlines') or {}).get('grid')}")
        self.check("intermodule.onother-event-seen", c.until(lambda: (c.value(ALPHA, "peerresult", "linecount") or 0) >= 1 or None), f"Alpha.peerresult.linecount={c.value(ALPHA, 'peerresult', 'linecount')}")
        c.sv(ALPHA, "peeractions", "askdump", True)
        self.check("intermodule.request-dump", c.wait_value(ALPHA, "peerresult", "dumpseen", True), f"Alpha.peerresult.dumpseen={c.value(ALPHA, 'peerresult', 'dumpseen')}")
        c.sv(ALPHA, "peerparms", "number", 21)
        c.until(lambda: c.value(ALPHA, "peerparms", "number") == 21 or None)
        c.sv(ALPHA, "peeractions", "askquery", True)
        self.check("intermodule.query-answered", c.wait_value(ALPHA, "peerresult", "queryanswer", 42), f"queryanswer={c.value(ALPHA, 'peerresult', 'queryanswer')}")
        # Beta saves a profile, and Alpha asks it to load that profile.
        c.sv(BETA, "profiled", "value", 5)
        c.until(lambda: c.value(BETA, "profiled", "value") == 5 or None)
        c.profile("PS", BETA, "p2")
        c.pump(0.3)
        c.sv(BETA, "profiled", "value", 6)
        c.until(lambda: c.value(BETA, "profiled", "value") == 6 or None)
        c.sv(ALPHA, "peerparms", "profile", "p2")
        c.until(lambda: c.value(ALPHA, "peerparms", "profile") == "p2" or None)
        c.sv(ALPHA, "peeractions", "loadprofile", True)
        self.check("intermodule.request-profile-load", c.wait_value(BETA, "profiled", "value", 5), f"Beta.profiled.value={c.value(BETA, 'profiled', 'value')}")
        c.sv(ALPHA, "peeractions", "startpeer", True)
        self.check("intermodule.listens-to-peer-status", c.until(lambda: c.value(ALPHA, "peerresult", "ready") is True or None, timeout=10), f"peerresult.signal={c.value(ALPHA, 'peerresult', 'signal')!r}, ready={c.value(ALPHA, 'peerresult', 'ready')}")
        self.check("intermodule.peer-actually-ran", c.until(lambda: c.value(BETA, "signals", "event") == "done" or None), f"Beta.signals.event={c.value(BETA, 'signals', 'event')!r}, Beta.job.runs={c.value(BETA, 'job', 'runs')}")

    def c_guards(self, c, ost):
        # The slave guard: on Alpha, no peer selected.
        c.sv(ALPHA, "slaves", "peermodule", "")
        c.until(lambda: c.value(ALPHA, "slaves", "peermodule") == "" or None)
        mark = len(c.events)
        c.sv(ALPHA, "peeractions", "sendvalue", True)
        self.check("guards.empty-slave-reported", c.until(lambda: c.value(ALPHA, "signals", "event") == "noslave" and c.value(ALPHA, "signals", "state") == 3 or None), f"signals.event={c.value(ALPHA, 'signals', 'event')!r}, state={c.value(ALPHA, 'signals', 'state')}")
        self.check("guards.empty-slave-logged", any("No peer module selected" in str(l.get("t", "")) for l in c.logs_since(mark)), "log seen")
        self.check("guards.empty-slave-button-released", c.wait_value(ALPHA, "peeractions", "sendvalue", False), "released")
        c.sv(ALPHA, "slaves", "peermodule", BETA)
        c.until(lambda: c.value(ALPHA, "slaves", "peermodule") == BETA or None)
        # The device guards: no camera, then a device that does not exist.
        c.sv(ALPHA, "devices", "camera", "")
        c.until(lambda: c.value(ALPHA, "devices", "camera") == "" or None)
        c.sv(ALPHA, "indiactions", "shoot", True)
        self.check("guards.no-device-reported", c.until(lambda: c.value(ALPHA, "signals", "event") == "nodevice" or None), f"event={c.value(ALPHA, 'signals', 'event')!r}")
        self.check("guards.no-device-button-released", c.wait_value(ALPHA, "indiactions", "shoot", False), "released")
        c.sv(ALPHA, "devices", "camera", "Ghost camera")
        c.until(lambda: c.value(ALPHA, "devices", "camera") == "Ghost camera" or None)
        c.sv(ALPHA, "indiactions", "shoot", True)
        self.check("guards.capture-failure-reported", c.until(lambda: c.value(ALPHA, "signals", "event") == "capturefailed" or None, timeout=10), f"event={c.value(ALPHA, 'signals', 'event')!r}")
        c.sv(ALPHA, "devices", "camera", "")

    def c_indi(self, c, ost):
        c.sv(ALPHA, "devices", "camera", CAMERA)
        c.sv(ALPHA, "devices", "mount", MOUNT)
        c.until(lambda: c.value(ALPHA, "devices", "mount") == MOUNT or None)
        lovs = (c.modules().get(ALPHA) or {}).get("l") or {}
        self.check("indi.devices-listed", c.prop(ALPHA, "indistatus") is not None and CAMERA in str(lovs.get("DRIVER_INTERFACE-CCD_INTERFACE", "")) and MOUNT in str(lovs.get("DRIVER_INTERFACE-TELESCOPE_INTERFACE", "")),
                   f"ccd={lovs.get('DRIVER_INTERFACE-CCD_INTERFACE')}, telescope={lovs.get('DRIVER_INTERFACE-TELESCOPE_INTERFACE')}")
        self.check("indi.role-gives-properties", all(c.prop(ALPHA, p) is not None for p in ("devices", "parms", "image", "imgparms", "signals", "actions")) and c.element(ALPHA, "actions", "start") is not None,
                   "devices, parms, image, imgparms, signals, actions")
        c.sv(ALPHA, "indiactions", "readmount", True)
        self.check("indi.getmod-number-and-text", c.until(lambda: c.value(ALPHA, "indistatus", "driver") not in (None, "") or None, timeout=10) and c.wait_value(ALPHA, "indiactions", "readmount", False),
                   f"driver={c.value(ALPHA, 'indistatus', 'driver')!r}, ra={c.value(ALPHA, 'indistatus', 'ra')}, dec={c.value(ALPHA, 'indistatus', 'dec')}")
        c.sv(ALPHA, "indiparms", "temperature", -15)
        c.until(lambda: c.value(ALPHA, "indiparms", "temperature") == -15 or None)
        c.sv(ALPHA, "indiactions", "settemp", True)
        self.check("indi.onupdateproperty-and-sendnumber", c.until(lambda: c.value(ALPHA, "indistatus", "temperature") not in (None, 0) or None, timeout=15),
                   f"temperature={c.value(ALPHA, 'indistatus', 'temperature')}")
        self.check("indi.simulator-received-number", c.until(lambda: self.indi_prop(f"{CAMERA}.CCD_TEMPERATURE.CCD_TEMPERATURE_VALUE") not in (None, "0") or None, timeout=15), f"camera temperature: {self.indi_prop(f'{CAMERA}.CCD_TEMPERATURE.CCD_TEMPERATURE_VALUE')}")
        c.sv(ALPHA, "indiactions", "toggleframe", True)
        self.check("indi.sendswitch", c.until(lambda: self.indi_prop(f"{CAMERA}.CCD_FRAME_TYPE.FRAME_FLAT") == "On" or None, timeout=8), f"FRAME_FLAT={self.indi_prop(f'{CAMERA}.CCD_FRAME_TYPE.FRAME_FLAT')}")
        self.check("indi.getmod-switch", c.wait_value(ALPHA, "indistatus", "frameflat", True), f"frameflat={c.value(ALPHA, 'indistatus', 'frameflat')}")
        c.sv(ALPHA, "indiactions", "toggleframe", True)
        c.until(lambda: self.indi_prop(f"{CAMERA}.CCD_FRAME_TYPE.FRAME_LIGHT") == "On" or None, timeout=8)

    def c_images(self, c, ost):
        c.sv(ALPHA, "parms", "exposure", 1)
        c.until(lambda: c.value(ALPHA, "parms", "exposure") == 1 or None)
        previews_before = c.value(ALPHA, "indistatus", "previews") or 0
        c.sv(ALPHA, "indiactions", "shoot", True)
        self.check("images.preview-published", c.until(lambda: (c.value(ALPHA, "image", "image") or {}).get("urljpeg") or None, timeout=30), f"image.urljpeg={(c.value(ALPHA, 'image', 'image') or {}).get('urljpeg')!r}")
        url = (c.value(ALPHA, "image", "image") or {}).get("urljpeg")
        self.check("images.jpeg-on-disk", url and os.path.isfile(os.path.join(ost.dir, "media", url)), f"file={url!r}")
        self.check("images.capture-ends-ready", c.until(lambda: c.value(ALPHA, "signals", "event") == "capturedone" and c.value(ALPHA, "signals", "statedescription") == "ready" and c.value(ALPHA, "indiactions", "shoot") is False or None, timeout=15),
                   f"event={c.value(ALPHA, 'signals', 'event')!r}, shoot={c.value(ALPHA, 'indiactions', 'shoot')}")
        previews = c.value(ALPHA, "indistatus", "previews") or 0
        self.check("images.previews-counted", previews == previews_before + 1, f"previews {previews_before} -> {previews}")
        c.sv(ALPHA, "imgparms", "stretch", 0)
        self.check("images.stretch-republishes", c.until(lambda: (c.value(ALPHA, "indistatus", "previews") or 0) >= previews + 1 or None, timeout=8), f"previews={c.value(ALPHA, 'indistatus', 'previews')}")
        c.sv(ALPHA, "guardparms", "watchdog", 1)
        c.until(lambda: c.value(ALPHA, "guardparms", "watchdog") == 1 or None)
        c.sv(ALPHA, "parms", "exposure", 8)
        c.until(lambda: c.value(ALPHA, "parms", "exposure") == 8 or None)
        c.sv(ALPHA, "indiactions", "shoot", True)
        self.check("images.watchdog-fires", c.until(lambda: c.value(ALPHA, "signals", "event") == "timeout" and c.value(ALPHA, "indiactions", "shoot") is False or None, timeout=6),
                   f"event={c.value(ALPHA, 'signals', 'event')!r}, shoot={c.value(ALPHA, 'indiactions', 'shoot')}")
        threads = {e: c.value(ALPHA, "threadinfo", e) for e in ("afterinit", "event", "other", "timer", "indi")}
        self.check("threads.reported", threads.get("event") == "module thread" and threads.get("indi") == "other thread", f"{threads}")
        if self.build == "rewritten":
            self.threads_observed = threads

    # -- the modules loaded --------------------------------------------------------------------

    def modules_load(self, inst, build, db):
        self.build = build
        self.say(f"== the fifteen modules, loaded on the {build} build")
        self.start_indi()
        ost = Ost(self, inst, f"all-{build}", "all", db=db)
        ost.connect_ready()
        c = ost.client
        expected = {label for label, _ in ALL_MODULES} | {"GlobalDatastore"}
        loaded = c.until(lambda: expected <= set(c.modules()) or None, timeout=45)
        modules = set(c.modules())
        libraries = c.dump()["controllerdata"].get("libraries") or {}
        ost.stop()
        self.stop_indi()
        self.fact("load.fifteen-modules", loaded, f"{len(modules - {'GlobalDatastore'})} loaded, missing: {sorted(expected - modules)}, ostserver exit {ost.proc.returncode}")
        return libraries

    @staticmethod
    def normalized(libraries):
        return {lib: {k: v for k, v in (info or {}).items() if k not in VOLATILE_LIBRARY_FIELDS}
                for lib, info in (libraries or {}).items()}

    # -- the survey's section 10 ---------------------------------------------------------------

    def q_points_rewritten(self):
        inst = self.rewritten
        self.build = "rewritten"

        # Point 3: the .qrc loads with no Q_INIT_RESOURCE (dummy.cpp has none): its properties exist.
        self.answer("Q3.qrc-without-init-resource", f"the rewritten dummy has no Q_INIT_RESOURCE (check264.py) and its properties from dummy.json are served: {getattr(self, 'qrc_loaded', None)}")

        # Points 1, 2, 7 (the store), 9, 16, 17 and 13 on the probe modules.
        conf = {"probe": [("ProbeBase", "Probe264", "default"), ("ProbeIndi", "Probe264indi", "default")]}
        db = self.seed_db(inst, "probe", conf)
        self.start_indi()
        ost = Ost(self, inst, "probe-run", "probe", db=db)
        c = ost.connect_ready().client
        c.until(lambda: "ProbeBase" in c.modules() and "ProbeIndi" in c.modules(), timeout=30)
        time.sleep(1)

        def probed():
            path = os.path.join(ost.dir, "probe.jsonl")
            try:
                return [json.loads(l) for l in open(path)]
            except OSError:
                return []

        c.sv("ProbeBase", "probe", "value", 3)
        c.until(lambda: c.value("ProbeBase", "probe", "value") == 3 or None)
        time.sleep(0.5)
        reached = [r for r in probed() if r.get("module") == "ProbeBase" and r.get("event") == "SV" and r.get("hook") == "onExternalEvent"]
        self.answer("Q1.basemodule-alone", f"SV on a Basemodule-only module: value applied by the base = {c.value('ProbeBase', 'probe', 'value') == 3}, its onExternalEvent reached {len(reached)} time(s)")
        c.sv("ProbeIndi", "probe", "value", 4)
        c.until(lambda: c.value("ProbeIndi", "probe", "value") == 4 or None)
        time.sleep(0.5)
        reached_indi = [r for r in probed() if r.get("module") == "ProbeIndi" and r.get("event") == "SV" and r.get("hook") == "onExternalEvent"]
        self.answer("Q1.control-indimodule", f"the same SV on an IndiModule: its onExternalEvent reached {len(reached_indi)} time(s)")

        # Point 2: SV on a directedit button: the base applied it before the handler; setValue(true,true) emits nothing.
        mark = len(c.events)
        c.sv("ProbeIndi", "probe", "btn", True)
        c.pump(1.0)
        r = [x for x in probed() if x.get("element") == "btn"]
        eas = [e for e in c.events[mark:] if any(k.split("-")[0] == "ea" for k in e) and "ProbeIndi" in str(e) and '"probe"' in json.dumps(e)]
        self.answer("Q2.base-applies-before-handler", f"the handler reads the button as {r[-1].get('seen') if r else None} before writing it")
        self.answer("Q2.settrue-emits-nothing", f"{len(eas)} ea event(s) for one SV, the handler having called setValue(true, true) (one ea is the base's write)")

        # Point 9: an empty slave name.
        mark = len(c.events)
        c.sv("ProbeIndi", "probe", "emptyslave", True)
        c.pump(1.0)
        logs = [l.get("t") for l in c.logs_since(mark) if "module" in str(l.get("t", "")).lower()]
        self.answer("Q9.empty-slave-name", f"otherModuleSetValue with an empty name logs: {logs}")

        # Point 16: `prgtype: progressbar` and the JSON lists.
        spin = c.element("ProbeIndi", "probe", "wrongprg") or {}
        self.answer("Q16.prgtype-progressbar", f"element declared prgtype=progressbar, dumped prgtype={spin.get('prgtype')!r}")

        # Point 8: bools without directedit, in each rule: SV refused, SA applied.
        for rule, label in ((0, "OneOfMany"), (1, "AtMostOne"), (2, "Any")):
            prop = f"boolrule{rule}"
            mark = len(c.events)
            c.sv("ProbeIndi", prop, "b", True)
            c.pump(0.6)
            refused = any("requires SA" in str(l.get("t", "")) for l in c.logs_since(mark))
            c.sa("ProbeIndi", prop, {"a": False, "b": True, "c": False})
            c.pump(0.6)
            after = {e: c.value("ProbeIndi", prop, e) for e in "abc"}
            self.answer(f"Q8.rule{rule}-{label.lower()}", f"bool without directedit, SV: refused={refused}; SA {{a:false,b:true,c:false}} (the front's group choice) gives {after}")

        # Point 17: an unpublished batch, and `ee`.
        mark = len(c.events)
        c.sv("ProbeIndi", "probe", "batch", True)
        c.pump(1.0)
        eas = [e for e in c.events[mark:] if any(k.split("-")[0] == "ea" for k in e) and "batch applied" in json.dumps(e)]
        visible = c.value("ProbeIndi", "probe", "batcha")
        self.answer("Q17.unpublished-batch", f"batcha written with setValue(false), then an unchanged element with setValue(true): {len(eas)} ea event(s) carrying its new value; a fresh dump reads it as {visible!r}")
        everything = c.events
        ee_count = sum(1 for e in everything if any(k.split("-")[0] == "ee" for k in e))
        self.answer("Q17.anything-sends-ee", f"{ee_count} ee events among the {len(everything)} messages this connection received")

        # Not in the survey: a client grant is kept per peer address, and removed when any connection from
        # that address ends, so the connections still open are refused until a new one is made.
        other = Client()
        other.close()
        time.sleep(0.5)
        mark = len(c.events)
        before = c.value("ProbeIndi", "probe", "value")
        c.sv("ProbeIndi", "probe", "value", 77)
        c.pump(0.8)
        refused = any("not granted" in str(l.get("t", "")) for l in c.logs_since(mark))
        unchanged = c.value("ProbeIndi", "probe", "value") == before
        self.answer("note.grant-lost-on-disconnect", f"a second client connects and closes; the first client's next SV: refused={refused}, value unchanged={unchanged}")
        keep = Client()  # a new connection grants the address again
        keep.dump()

        # Point 7, last on this server: a miss of getProperty leaves a null entry in the store, and the
        # next full dump walks the store.
        c.sv("ProbeIndi", "probe", "storemiss", True)
        c.pump(0.5)
        r = [x for x in probed() if x.get("hook") == "storemiss"]
        self.answer("Q7.getproperty-miss-store", f"getStore().contains on an absent key after a miss of getProperty: {r[-1] if r else None}")
        survived = True
        try:
            c.dump()
        except (RuntimeError, ConnectionError, OSError) as exc:
            survived = False
            self.answer("Q7.dump-after-a-miss", f"the next full dump (DU) ends the connection: {type(exc).__name__}")
        time.sleep(0.5)
        self.answer("Q7.dump-after-a-miss-exit", f"ostserver after that DU: {'alive' if ost.proc.poll() is None and survived else 'exited ' + str(ost.proc.poll())} (the store holds a null entry for the absent key)")

        code = ost.stop()
        self.stop_indi()

        # Point 7: setStateEvent on a module with no signals: a server of its own, it may not survive.
        self.extra_env = {"OST264_PROBE_ACTION": "state"}
        db2 = self.seed_db(inst, "probe2", {"probe": [("ProbeBase", "Probe264", "default")]})
        ost = Ost(self, inst, "probe-state", "probe", db=db2, connect=False)
        time.sleep(4)
        rc = ost.proc.poll()
        self.extra_env = {}
        self.answer("Q7.setstateevent-without-signals", f"setStateEvent on a module with no `signals` property: ostserver {'exited ' + str(rc) if rc is not None else 'still running'} (exit code -11 is SIGSEGV)")
        ost.stop()

        # Point 5: what a probe of meteo, indipanel and stacker does at the server's start.
        self.point5(inst)
        # Point 6: startup flags.
        self.point6(inst)

    def point5(self, inst):
        """A fake INDI server counts the connections made while the libraries are only inspected."""
        accepted = {"n": 0}
        import threading
        server = socket.create_server(("127.0.0.1", INDI_PORT))
        server.settimeout(0.2)
        stop = threading.Event()

        def serve():
            while not stop.is_set():
                try:
                    conn, _ = server.accept()
                    accepted["n"] += 1
                    conn.close()
                except (socket.timeout, TimeoutError):
                    continue
                except OSError:
                    return

        t = threading.Thread(target=serve, daemon=True)
        t.start()
        ost = Ost(self, inst, "point5", "none")  # no module configured: only the inspection of each library
        ost.connect_ready()
        time.sleep(1.5)
        threads = int(subprocess.run(["sh", "-c", f"ls /proc/{ost.proc.pid}/task | wc -l"], capture_output=True, text=True).stdout.strip())
        ost.stop()
        stop.set()
        server.close()
        self.answer("Q5.library-inspection", f"with no module configured, ostserver opens {accepted['n']} connection(s) to the INDI port during its start; {threads} threads afterwards")

    def point6(self, inst):
        """Point 6: startup.indiatstart/devatstart false, against the 2 s timer and the automatic connect."""
        self.start_indi()
        conf = {"probe": [("Late", "Dummy", "off")]}
        db = self.seed_db(inst, "p6", conf)
        # A profile that turns the startup flags off, written in the database directly.
        off = {"p": {"startup": {"e": {"indiatstart": {"value": False}, "devatstart": {"value": False}, "confsatstart": {"value": False}}}}}
        conn = sqlite3.connect(db)
        conn.execute("INSERT OR REPLACE INTO PROFILES VALUES (?, ?, ?)", ("Dummy", "off", json.dumps(off)))
        conn.commit()
        conn.close()
        ost = Ost(self, inst, "point6", "probe", db=db)
        c = ost.connect_ready().client
        c.until(lambda: "Late" in c.modules(), timeout=30)
        atstart = c.value("Late", "startup", "indiatstart")
        time.sleep(1.0)
        before_timer = self.indi_prop(f"{CAMERA}.CONNECTION.CONNECT")
        time.sleep(4.0)
        conserv = c.value("Late", "serveractions", "conserv")
        after = self.indi_prop(f"{CAMERA}.CONNECTION.CONNECT")
        self.answer("Q6.startup-flags", f"profile with indiatstart/devatstart false loaded: indiatstart in the module = {atstart}; 1 s after the load the camera's CONNECTION is {before_timer}; 5 s after, serveractions.conserv = {conserv} and the camera's CONNECTION is {after} (the 2 s timer connected anyway)")
        ost.stop()
        self.stop_indi()

    def point13(self):
        """Point 13 runs on the original build: only its dummy.qrc still lists dummy.fr.md."""
        self.build = "original"
        conf = {"probe": [("Doc", "Dummy", "default"), ("ProbeIndi", "Probe264indi", "default")]}
        db = self.seed_db(self.original, "p13", conf)
        ost = Ost(self, self.original, "point13", "probe", db=db)
        c = ost.connect_ready().client
        c.until(lambda: "ProbeIndi" in c.modules() and "Doc" in c.modules(), timeout=30)
        time.sleep(0.5)
        c.sv("ProbeIndi", "probe", "help", True)
        c.pump(0.8)
        records = []
        try:
            records = [json.loads(l) for l in open(os.path.join(ost.dir, "probe.jsonl"))]
        except OSError:
            pass
        r = [x for x in records if x.get("hook") == "help"]
        self.answer("Q13.help-resource", f"with the original dummy.qrc (dummy.fr.md lowercase) loaded: {r[-1] if r else 'not observed'}")
        ost.stop()

    # -- main ----------------------------------------------------------------------------------

    def run(self):
        self.say(f"# run: {self.args.run or 'local'}")
        self.say("# base: 05aa1ef0ba8d4b099bff054c4e8bc847061e2af8")
        for item in filter(None, (self.args.patches or "").split(",")):
            digest, name = item.split(":", 1)
            self.say(f"# patch {name}: sha256={digest}")
        for build, inst in (("rewritten", self.rewritten), ("original", self.original)):
            self.build = build
            db = self.seed_db(inst, build, {"catalogue": [(ALPHA, "Dummy", "default"), (BETA, "Dummy", "default")],
                                            "all": [(label, kind, "default") for label, kind in ALL_MODULES]})
            self.say(f"# ostserver {build}: {fingerprint(os.path.join(inst, 'ostserver'))}")
            self.play(inst, build, db)
        rewritten_db = self.seed_db(self.rewritten, "all-rewritten", {"all": [(l, k, "default") for l, k in ALL_MODULES]})
        original_db = self.seed_db(self.original, "all-original", {"all": [(l, k, "default") for l, k in ALL_MODULES]})
        libs_rewritten = self.modules_load(self.rewritten, "rewritten", rewritten_db)
        libs_original = self.modules_load(self.original, "original", original_db)
        self.build = "rewritten"
        na, nb = self.normalized(libs_original), self.normalized(libs_rewritten)
        changed = sorted(k for k in set(na) | set(nb) if na.get(k) != nb.get(k))
        self.fact("load.libraries-only-dummy-changes", changed == ["libostdummy"], f"libraries changed (excluding {sorted(VOLATILE_LIBRARY_FIELDS)}): {changed}")
        self.build = "answer"
        self.say("== the points of section 10, played")
        self.q_points_rewritten()
        self.point13()
        self.answer("Q12.callback-threads", f"{getattr(self, 'threads_observed', None)}")
        self.say("== end of the proof")
        if self.failures:
            self.say(f"ost-264: {len(self.failures)} check(s) failed:")
            for f in self.failures:
                self.say(f"  - {f}")
            return 1
        self.say("ost-264: every check passed")
        return 0


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--original", required=True)
    parser.add_argument("--rewritten", required=True)
    parser.add_argument("--work", required=True)
    parser.add_argument("--bench", required=True)
    parser.add_argument("--probe-json", required=True)
    parser.add_argument("--output", required=True)
    parser.add_argument("--run", default="")
    parser.add_argument("--patches", default="")
    args = parser.parse_args()
    prove = Prove(args)
    code = 2
    try:
        code = prove.run()
    finally:
        subprocess.run(["pkill", "-9", "-x", "ostserver"], check=False)
        prove.stop_indi()
        with open(args.output, "w") as f:
            f.write("\n".join(prove.lines) + "\n")
    return code


if __name__ == "__main__":
    sys.exit(main())
