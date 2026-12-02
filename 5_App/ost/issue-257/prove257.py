#!/usr/bin/env python3
"""The proof of the patches of OST #257 (5_App/ost/issue-257/README.md): ostserver built without
them (--upstream) and with them (--patched), played side by side on the same database, the same
modules and the same configurations, through its WebSocket protocol and /proc.

    prove257.py --upstream DIR --patched DIR --work DIR --bench DIR [--only PART,...]

Each DIR holds ostserver, OST's libraries and the modules its packages install (prove.sh); in
DIR/extra, the dummy module, which they do not install; in DIR/probe, the probe module
(probe257.cpp), which writes what a module loaded for real receives. --bench is 5_App/ost (its
ost_client.py speaks the protocol). The parts, all by default:

  database      criterion 8: a database ostserver made without the patches, then started with them;
  identity      criterion 4: `libraries` and what a module receives, without the patches, then with
                them on a cold and a warm cache, then after MR; the fifteen modules loaded;
  invalidation  criteria 5 and 6: a library added, replaced, removed, a row of another version, MR;
                played on both builds: the patched one must pass it, the other must fail it;
  measures      criteria 3, 7 and 9: no module configured, then one, cold and warm, 3 starts each:
                the libraries mapped, their size on disk, PSS, anonymous memory, the time until
                `libraries` is published; criterion 3 must hold with the patches and fail without.

Prints what it saw, and the tables of the README; writes everything to <work>/observed.json; exits
0 when every check passed, 1 when one failed. Standard library only.
"""

import argparse
import json
import os
import shutil
import signal
import socket
import sqlite3
import statistics
import subprocess
import sys
import time
from datetime import datetime

PORT = 9624
SETTLE_S = 5  # from the first dump to the reading of /proc
REPEATS = 3
WAIT_S = 90  # the longest a start may take until its first dump

# The configurations the proof adds to the database: one module (the navigator, which links the
# solver), the fifteen OST builds but the dummy (d1's labels and profiles where d1 has the module,
# as the bench's M6), and the probe module alone.
CONFIGURATIONS = {
    "one": [("Navigator", "Navigator", "default")],
    "all": [("d1-Focus", "Focus", "SHO"), ("d1-Guider", "Guider", "guide-1s"),
            ("d1-Inspector", "Inspector", "default"), ("d1-Monitor", "Monitor", "default"),
            ("d1-Navigator", "Navigator", "default"), ("d1-Parkmanager", "Parkmanager", "default"),
            ("d1-Planner", "Planner", "demo-cassiopee"), ("d1-Polar", "Polar", "default"),
            ("d1-Sequencer", "Sequencer", "SHO"), ("Allsky", "Allsky", "default"),
            ("BlindPec", "Blindpec", "default"), ("IndiPanel", "Indipanel", "default"),
            ("Meteo", "Meteo", "default"), ("Stacker", "Stacker", "default")],
    "probe": [("Probe", "Probe257", "default")],
}
OWN = ("libostbasemodule.so", "libostindimodule.so")  # linked by ostserver itself
VOLATILE = "startdatetime"  # the time the description was read: not the same in two starts


def say(text):
    print(text, flush=True)


def module_libs(paths):
    """The module libraries among mapped paths: libost*.so but OST's own two."""
    return sorted(p for p in paths
                  if os.path.basename(p).startswith("libost") and os.path.basename(p) not in OWN)


def normalized(libraries):
    """`libraries` without the time each description was read, which two starts never share."""
    return {lib: {k: v for k, v in (info or {}).items() if k != VOLATILE}
            for lib, info in (libraries or {}).items()}


def read_times(libraries):
    return {lib: (info or {}).get(VOLATILE) for lib, info in (libraries or {}).items()}


def median(values):
    values = [v for v in values if v is not None]
    if not values:
        return None
    return statistics.median(values)


def span(values):
    values = [v for v in values if v is not None]
    if not values:
        return "—"
    m = statistics.median(values)
    fmt = (lambda x: f"{x:.2f}") if isinstance(m, float) and m < 100 else (lambda x: f"{round(x):,}".replace(",", " "))
    return f"{fmt(m)} ({fmt(min(values))}–{fmt(max(values))})"


class Ost:
    """One ostserver started on a run directory, and a connection to its protocol."""

    def __init__(self, prove, inst, name, conf="none", db=None, probe=False, before=None):
        from ost_client import WebSocket  # 5_App/ost/ost_client.py, the bench's client
        self.WebSocket = WebSocket
        self.dir = os.path.join(prove.work, name)
        if os.path.isdir(self.dir):
            shutil.rmtree(self.dir)
        os.makedirs(os.path.join(self.dir, "media"))
        if db:
            shutil.copy(db, os.path.join(self.dir, "ost.db"))
        if before:
            before(self)
        paths = [inst] + ([os.path.join(inst, "probe")] if probe else [])
        env = dict(os.environ, QT_QPA_PLATFORM="offscreen", LD_LIBRARY_PATH=":".join(paths),
                   OST257_PROBE_OUT=os.path.join(self.dir, "probe.json"))
        out = open(os.path.join(self.dir, "ostserver.out"), "wb")
        self.t0 = time.monotonic()
        self.proc = subprocess.Popen(
            [os.path.join(inst, "ostserver"), f"--dbpath={self.dir}/", f"--webroot={self.dir}/media",
             f"--libpath={paths[-1]}", f"--configuration={conf}", "--indiserver=N", "--grant=0",
             "--lng=en", "--loglevel=1", f"--logfile={self.dir}/ostserver.log", "--systemwatchinterval=0"],
            cwd=self.dir, env=env, stdout=out, stderr=subprocess.STDOUT, stdin=subprocess.DEVNULL)
        out.close()
        self.ws = None
        self.first = None  # seconds from the launch to the first dump
        self.dump = None

    @property
    def db(self):
        return os.path.join(self.dir, "ost.db")

    def connect(self):
        """Waits for the first full dump: the protocol answers once the controller is built, so
        after checkModules() and the configuration's modules."""
        deadline = self.t0 + WAIT_S
        while time.monotonic() < deadline:
            if self.proc.poll() is not None:
                raise RuntimeError(f"ostserver exited ({self.proc.returncode}) in {self.dir}")
            try:
                self.ws = self.WebSocket("127.0.0.1", PORT, 30)
                break
            except OSError:
                time.sleep(0.02)
        if self.ws is None:
            raise RuntimeError(f"ostserver does not answer in {WAIT_S} s ({self.dir})")
        self.dump = self.ask_dump()
        self.first = time.monotonic() - self.t0
        return self

    def ask_dump(self, seconds=30):
        self.ws.send({"DU": {"language": "en"}})
        deadline = time.monotonic() + seconds
        while time.monotonic() < deadline:
            text = self.ws.receive()
            if text is None:
                continue
            try:
                message = json.loads(text)
            except ValueError:
                continue
            if isinstance(message, dict) and isinstance(message.get("d"), dict) and "controllerdata" in message["d"]:
                return message["d"]
        raise RuntimeError(f"no dump in {seconds} s ({self.dir})")

    def rescan(self):
        """MR, then a dump: the controller handles a client's messages in order."""
        self.ws.send({"MR": {}})
        self.dump = self.ask_dump()
        return self.dump

    @property
    def libraries(self):
        return self.dump["controllerdata"].get("libraries") or {}

    @property
    def modules(self):
        return self.dump.get("m") or {}

    def probed(self):
        """The libraries this start loaded to read their description, and those it took from the
        database, as its log says."""
        loaded, known = [], []
        for line in self.dump.get("logs") or []:
            text = line.get("t", "")
            if text.startswith("found library "):
                path = text[len("found library "):]
                if path.endswith(" (known)"):
                    known.append(os.path.basename(path[:-len(" (known)")]))
                else:
                    loaded.append(os.path.basename(path))
        return sorted(loaded), sorted(known)

    def scan_seconds(self):
        """checkModules()' duration, from the log: its first line to the INDI drivers' scan."""
        start = end = None
        for line in self.dump.get("logs") or []:
            text, d = line.get("t", ""), line.get("d")
            try:
                at = datetime.strptime(d, "%Y-%m-%d %H:%M:%S.%f")
            except (TypeError, ValueError):
                continue
            if start is None and text.startswith("Check available modules in"):
                start = at
            if start is not None and text.startswith("Scanning INDI drivers"):
                end = at
                break
        return (end - start).total_seconds() if start and end else None

    def scanned_dirs(self):
        return [l.get("t", "")[len("Check available modules in "):] for l in self.dump.get("logs") or []
                if l.get("t", "").startswith("Check available modules in")]

    def footprint(self):
        pid = self.proc.pid
        r = {}
        with open(f"/proc/{pid}/smaps_rollup") as f:
            for line in f:
                key, _, value = line.partition(":")
                if key in ("Rss", "Pss", "Pss_Anon"):
                    r[key] = int(value.split()[0])
        with open(f"/proc/{pid}/status") as f:
            for line in f:
                if line.startswith("Threads:"):
                    r["Threads"] = int(line.split()[1])
        libs = set()
        with open(f"/proc/{pid}/maps") as f:
            for line in f:
                parts = line.split(None, 5)
                if len(parts) == 6:
                    path = parts[5].strip()
                    if path.startswith("/") and ".so" in os.path.basename(path):
                        libs.add(path)
        r["libraries"] = sorted(libs)
        r["library_bytes"] = sum(os.path.getsize(p) for p in libs if os.path.exists(p))
        return r

    def probe_map(self):
        try:
            with open(os.path.join(self.dir, "probe.json")) as f:
                return json.load(f)
        except OSError:
            return None

    def stop(self):
        if self.ws:
            self.ws.close()
        if self.proc.poll() is None:
            self.proc.send_signal(signal.SIGTERM)
            try:
                self.proc.wait(10)
            except subprocess.TimeoutExpired:
                self.proc.kill()
                self.proc.wait()
        # The port free again before the next start.
        for _ in range(100):
            try:
                socket.create_connection(("127.0.0.1", PORT), 0.2).close()
                time.sleep(0.05)
            except OSError:
                break
        return self.proc.returncode


class Prove:
    def __init__(self, args):
        self.up = os.path.abspath(args.upstream)
        self.pa = os.path.abspath(args.patched)
        self.work = os.path.abspath(args.work)
        os.makedirs(self.work, exist_ok=True)
        sys.path.insert(0, os.path.abspath(args.bench))
        self.failures = []
        self.observed = {}
        self.pristine = os.path.join(self.work, "pristine.db")
        self.seed = os.path.join(self.work, "seed.db")

    def check(self, ok, what):
        say(f"    {'ok' if ok else 'FAILED'}: {what}")
        if not ok:
            self.failures.append(what)
        return ok

    def run(self, inst, name, **kw):
        return Ost(self, inst, name, **kw).connect()

    # -- the database --------------------------------------------------------------------------

    def make_seed(self):
        """A database made by ostserver without the patches (pristine.db), and the same with the
        proof's configurations (seed.db)."""
        ost = self.run(self.up, "seed")
        ost.stop()
        shutil.copy(ost.db, self.pristine)
        shutil.copy(ost.db, self.seed)
        db = sqlite3.connect(self.seed)
        for conf, rows in CONFIGURATIONS.items():
            for label, kind, profile in rows:
                db.execute("INSERT INTO CONFIGURATIONS VALUES (?, ?, ?, ?)", (conf, label, kind, profile))
        db.commit()
        db.close()

    @staticmethod
    def tables(path):
        db = sqlite3.connect(path)
        schema = {name: sql for name, sql in db.execute("SELECT name, sql FROM sqlite_master WHERE type = 'table'")}
        content = {name: sorted(db.execute(f'SELECT * FROM "{name}"').fetchall(), key=repr) for name in schema}
        db.close()
        return schema, content

    def database(self):
        say("== criterion 8: a database made without the patches, then started with them")
        before_schema, before = self.tables(self.pristine)
        ost = self.run(self.pa, "db-patched", db=self.pristine)
        libs = ost.libraries
        ost.stop()
        after_schema, after = self.tables(ost.db)
        added = sorted(set(after_schema) - set(before_schema))
        self.check(added == ["MODULELIBS"], f"the patched ostserver adds the table MODULELIBS and no other: {added}")
        self.check(all(after_schema.get(t) == s for t, s in before_schema.items()),
                   "the schema of every table it had is unchanged")
        self.check(all(after.get(t) == rows for t, rows in before.items()),
                   "the content of every table it had is unchanged")
        self.check(len(after.get("MODULELIBS", [])) == len(libs) > 0,
                   f"MODULELIBS has one row per library published ({len(after.get('MODULELIBS', []))}, {len(libs)})")
        # And the same database, cache included, still serves ostserver without the patches.
        back = self.run(self.up, "db-back", db=ost.db)
        self.check(normalized(back.libraries) == normalized(libs),
                   "ostserver without the patches starts again on it and publishes the same libraries")
        back.stop()
        self.observed["database"] = {"tables_added": added, "rows": len(after.get("MODULELIBS", []))}

    # -- the same description ------------------------------------------------------------------

    def identity(self):
        say("== criterion 4: the same description, without and with the patches")
        runs = {}
        up = self.run(self.up, "id-upstream", conf="probe", db=self.seed, probe=True)
        runs["without the patches"] = (up.libraries, up.probe_map())
        up.stop()
        cold = self.run(self.pa, "id-cold", conf="probe", db=self.seed, probe=True)
        runs["with them, cold cache"] = (cold.libraries, cold.probe_map())
        cold.stop()
        warm = self.run(self.pa, "id-warm", conf="probe", db=cold.db, probe=True)
        runs["with them, warm cache"] = (warm.libraries, warm.probe_map())
        loaded, known = warm.probed()
        self.check(not loaded and known, f"the warm start reads every description from the database ({len(known)} known, loaded: {loaded})")
        warm.rescan()
        runs["with them, after MR"] = (warm.libraries, None)
        warm.stop()

        ref_libs, ref_probe = runs["without the patches"]
        self.check(len(ref_libs) >= 15, f"ostserver without the patches publishes {len(ref_libs)} libraries")
        self.check(ref_probe is not None, "the probe module, loaded for real, wrote what it received")
        for name, (libs, probe) in runs.items():
            if name == "without the patches":
                continue
            self.check(normalized(libs) == normalized(ref_libs),
                       f"`libraries` {name}: the same as without the patches, but for {VOLATILE}")
            self.check(sorted(libs) == sorted(ref_libs), f"`libraries` {name}: the same libraries")
            if probe is not None:
                self.check(self.typed_equal(probe, ref_probe),
                           f"what a module receives {name}: the same map, every value of the same type, but for {VOLATILE}")
        types = {t for _, p in runs.values() if p for t in self.volatile_types(p)}
        self.check(types == {"QDateTime"}, f"{VOLATILE} stays a QDateTime in what a module receives: {sorted(types)}")
        self.observed["identity"] = {"libraries": sorted(ref_libs), "probe_types": sorted(types)}

        say("== criterion 4: the fourteen modules OST installs, loaded together")
        seen = {}
        for name, inst, db in (("without the patches", self.up, self.seed), ("with them, cold cache", self.pa, self.seed)):
            ost = self.run(inst, f"all-{'upstream' if inst == self.up else 'cold'}", conf="all", db=db)
            time.sleep(SETTLE_S)
            ost.dump = ost.ask_dump()
            seen[name] = self.shape(ost.modules)
            db_after = ost.db
            code = ost.stop()
            say(f"    {name}: {len(ost.modules)} modules in the dump, ostserver ended {code}")
            if inst == self.pa:
                ost = self.run(self.pa, "all-warm", conf="all", db=db_after)
                time.sleep(SETTLE_S)
                ost.dump = ost.ask_dump()
                seen["with them, warm cache"] = self.shape(ost.modules)
                ost.stop()
        expected = {label for label, _, _ in CONFIGURATIONS["all"]} | {"GlobalDatastore"}
        ref = seen["without the patches"]
        self.check(set(ref) == expected, f"without the patches every module loads: {sorted(set(expected) - set(ref))} missing")
        for name, shape in seen.items():
            if name != "without the patches":
                self.check(shape == ref, f"{name}: every module in the dump, with the same properties and infos")

    @staticmethod
    def typed_equal(a, b):
        def strip(node):
            if isinstance(node, dict):
                if node.get("type") == "QVariantMap" and isinstance(node.get("value"), dict):
                    return {"type": "QVariantMap",
                            "value": {k: ({"type": v.get("type")} if k == VOLATILE else strip(v))
                                      for k, v in node["value"].items()}}
                return {k: strip(v) for k, v in node.items()}
            if isinstance(node, list):
                return [strip(v) for v in node]
            return node
        return strip(a) == strip(b)

    @staticmethod
    def volatile_types(probe):
        found = []
        for info in (probe.get("value") or {}).values():
            v = (info.get("value") or {}).get(VOLATILE)
            if v:
                found.append(v.get("type"))
        return found

    @staticmethod
    def shape(modules):
        """Each module as the dump gives it: its properties and their elements, its infos but the
        time it started; not the values, which move with time."""
        out = {}
        for name, body in modules.items():
            props = body.get("p") if isinstance(body, dict) else None
            infos = dict(body.get("infos") or {}) if isinstance(body, dict) else {}
            infos.pop(VOLATILE, None)
            out[name] = {"properties": {p: sorted((v.get("e") or {}).keys()) if isinstance(v, dict) else None
                                        for p, v in (props or {}).items()},
                         "infos": infos}
        return out

    # -- invalidation and MR -------------------------------------------------------------------

    def invalidation(self, inst, label):
        """Criteria 5 and 6 on one build; returns what failed (the build without the patches must
        fail it: the proof bites)."""
        failed = []

        def expect(ok, what):
            say(f"    {'ok' if ok else 'not so'}: {what}")
            if not ok:
                failed.append(what)

        work = os.path.join(self.work, f"inv-{label}-bin")
        if os.path.isdir(work):
            shutil.rmtree(work)
        shutil.copytree(inst, work, symlinks=True)
        dummy = os.path.join(inst, "extra", "libostdummy.so")
        meteo = os.path.join(work, "libostmeteo.so")

        def start(name, db, before=None):
            return self.run(work, f"inv-{label}-{name}", db=db, before=before)

        def changed(a, b):
            ta, tb = read_times(a), read_times(b)
            return sorted(lib for lib in tb if ta.get(lib) != tb[lib])

        first = start("first", self.seed)
        l0 = first.libraries
        first.stop()
        db = first.db

        again = start("again", db)
        expect(changed(l0, again.libraries) == [], f"a second start reads no library again: {changed(l0, again.libraries)}")
        l1, db = again.libraries, again.db
        again.stop()

        shutil.copy2(dummy, os.path.join(work, "libostdummy.so"))
        os.utime(os.path.join(work, "libostdummy.so"))
        added = start("added", db)
        l2, db = added.libraries, added.db
        added.stop()
        expect("libostdummy" in l2 and "libostdummy" not in l1, "a library added is published")
        expect(changed(l1, l2) == ["libostdummy"], f"a library added is the only one read: {changed(l1, l2)}")

        time.sleep(0.01)
        shutil.copy(meteo, meteo + ".new")
        os.replace(meteo + ".new", meteo)  # a new file: another mtime, the same bytes
        replaced = start("replaced", db)
        l3, db = replaced.libraries, replaced.db
        replaced.stop()
        expect(changed(l2, l3) == ["libostmeteo"], f"a library replaced is the only one read: {changed(l2, l3)}")

        def other_version(ost):
            try:
                con = sqlite3.connect(ost.db)
                con.execute("UPDATE MODULELIBS SET OSTVERSION = 'another version' WHERE PATH LIKE '%/libostfocus.so'")
                con.commit()
                con.close()
            except sqlite3.Error as e:
                say(f"    (no MODULELIBS to change: {e})")
        version = start("version", db, before=other_version)
        l4, db = version.libraries, version.db
        version.stop()
        expect(changed(l3, l4) == ["libostfocus"], f"a row of another version of OST is the only one read: {changed(l3, l4)}")

        os.remove(os.path.join(work, "libostdummy.so"))
        removed = start("removed", db)
        l5, db = removed.libraries, removed.db
        try:
            con = sqlite3.connect(db)
            rows = [os.path.basename(p) for (p,) in con.execute("SELECT PATH FROM MODULELIBS")]
            con.close()
        except sqlite3.Error:
            rows = []
        expect("libostdummy" not in l5, "a library removed is no longer published")
        expect(changed(l4, {k: v for k, v in l5.items()}) == [], f"a library removed reads no other: {changed(l4, l5)}")
        expect(rows and "libostdummy.so" not in rows, f"a library removed leaves no row ({len(rows)} rows)")

        # MR, while ostserver runs: a library added meanwhile appears, every one is read again.
        shutil.copy2(dummy, os.path.join(work, "libostdummy.so"))
        l6 = removed.rescan()["controllerdata"]["libraries"]
        removed.stop()
        expect("libostdummy" in l6, "MR publishes a library added while ostserver runs")
        expect(changed(l5, l6) == sorted(l6), f"MR reads every library again ({len(changed(l5, l6))} of {len(l6)})")
        expect(normalized({k: v for k, v in l6.items() if k != "libostdummy"}) == normalized(l5),
               "MR publishes the same descriptions, but for the time they were read")
        return failed

    def invalidations(self):
        say("== criteria 5 and 6, with the patches")
        failed = self.invalidation(self.pa, "patched")
        self.check(not failed, "with the patches: a library is read again only when added, replaced, of another version; removed, forgotten; MR reads them all")
        say("== criteria 5 and 6, without the patches: the proof must fail there")
        bites = self.invalidation(self.up, "upstream")
        self.check(bool(bites), f"without the patches the same checks fail ({len(bites)} of them): the proof bites")
        self.observed["invalidation"] = {"patched": failed, "upstream": bites}

    # -- the measures --------------------------------------------------------------------------

    def measures(self):
        say(f"== criteria 3, 7 and 9: the measures, {REPEATS} starts each")
        rows = {}
        installed = sorted(f for f in os.listdir(self.pa) if f.startswith("libost") and f.endswith(".so") and f not in OWN)
        for label, inst in (("without the patches", self.up), ("with the patches", self.pa)):
            for conf in ("none", "one"):
                for cache in ("cold", "warm"):
                    rows[(label, conf, cache)] = []
                for i in range(REPEATS):
                    cold = self.run(inst, f"m-{'up' if inst == self.up else 'pa'}-{conf}-{i}-cold", conf=conf, db=self.seed)
                    rows[(label, conf, "cold")].append(self.reading(cold))
                    warm = self.run(inst, f"m-{'up' if inst == self.up else 'pa'}-{conf}-{i}-warm", conf=conf, db=cold.db)
                    rows[(label, conf, "warm")].append(self.reading(warm))
        say("")
        say("| ostserver | Configured | Cache | `libraries` published | checkModules() | Libraries mapped | of which modules' | On disk, MB | PSS, kB | anonymous, kB | threads |")
        say("|---|---|---|---|---|---|---|---|---|---|---|")
        table = {}
        for (label, conf, cache), readings in rows.items():
            line = {
                "first": span([r["first"] for r in readings]),
                "scan": span([r["scan"] for r in readings]),
                "libraries": span([len(r["libraries"]) for r in readings]),
                "modules": span([len(module_libs(r["libraries"])) for r in readings]),
                "mb": span([r["library_bytes"] / 1e6 for r in readings]),
                "pss": span([r["Pss"] for r in readings]),
                "anon": span([r["Pss_Anon"] for r in readings]),
                "threads": span([r["Threads"] for r in readings]),
            }
            table[f"{label}/{conf}/{cache}"] = line
            say(f"| {label} | {'none' if conf == 'none' else 'the navigator'} | {cache} | {line['first']} s | "
                f"{line['scan']} s | {line['libraries']} | {line['modules']} | {line['mb']} | {line['pss']} | "
                f"{line['anon']} | {line['threads']} |")
        say("")
        self.observed["measures"] = {"table": table, "installed": installed,
                                     "readings": {"/".join(k): v for k, v in rows.items()}}

        def mapped(label, conf, cache):
            return sorted({os.path.basename(p) for r in rows[(label, conf, cache)] for p in module_libs(r["libraries"])})

        up_none = mapped("without the patches", "none", "warm")
        self.check(up_none == installed, f"without the patches, no module configured, ostserver maps every module installed ({len(up_none)} of {len(installed)}): criterion 3 measured where it must fail")
        pa_warm = mapped("with the patches", "none", "warm")
        self.check(pa_warm == [], f"with the patches, warm cache, no module configured: no module library mapped ({pa_warm})")
        pa_cold = mapped("with the patches", "none", "cold")
        self.unloading(pa_cold)
        pa_one = mapped("with the patches", "one", "warm")
        self.check(pa_one == ["libostnavigator.so"], f"with the patches, the navigator configured: its library only ({pa_one})")
        for (label, conf, cache), readings in rows.items():
            inst = self.up if label.startswith("without") else self.pa
            stray = sorted({p for r in readings for p in r["libraries"]
                            if os.path.basename(p).startswith(("libost", "libstellarsolver")) and not p.startswith(inst + "/")})
            self.check(not stray, f"{label}, {conf}, {cache}: OST's libraries mapped from its own directory only {stray}")
        cold_left = {}
        for r in rows[("with the patches", "none", "cold")]:
            for p in set(r["libraries"]) - set(rows[("with the patches", "none", "warm")][0]["libraries"]):
                cold_left[p] = os.path.getsize(p) if os.path.exists(p) else 0
        say(f"    a cold start maps, beyond a warm one, {len(cold_left)} libraries: {sorted(os.path.basename(p) for p in cold_left)}")
        self.observed["measures"]["cold_beyond_warm"] = sorted(cold_left)

    def unloading(self, kept):
        """Criterion 7: the libraries a cold start reads and unloads (QLibrary::unload()) but that
        stay mapped. glibc never unmaps an object that defines an STB_GNU_UNIQUE symbol (it marks it
        NODELETE), and GCC gives that binding to the static members of inline templates, Qt's
        metatypes among them. Measured twice: each such library's unique symbols (readelf), and
        what a bare dlopen and dlclose do to it outside OST, beside a library without any."""
        say(f"== criterion 7: a cold start leaves mapped {len(kept)} module libraries it unloaded")
        if not kept:
            self.check(True, "with the patches, cold cache: every library read is unloaded")
            self.observed["unloading"] = {}
            return
        env = dict(os.environ, LD_LIBRARY_PATH=self.pa)
        probe = ("import ctypes, _ctypes, os, sys\n"
                 "path = sys.argv[1]\n"
                 "handle = ctypes.CDLL(path)._handle\n"
                 "_ctypes.dlclose(handle)\n"
                 "maps = open('/proc/self/maps').read()\n"
                 "print('mapped' if os.path.basename(path) in maps else 'unmapped')\n")
        found = {}
        for name in kept:
            path = os.path.join(self.pa, name)
            syms = subprocess.run(["readelf", "--dyn-syms", "-W", path], capture_output=True, text=True).stdout
            unique = [line.split()[-1] for line in syms.splitlines() if " UNIQUE " in line and " UND " not in line]
            after = subprocess.run([sys.executable, "-I", "-c", probe, path], env=env, capture_output=True,
                                   text=True).stdout.strip()
            found[name] = {"unique": len(unique), "example": unique[:1], "after_dlclose": after}
            say(f"    {name}: {len(unique)} STB_GNU_UNIQUE symbols (e.g. {unique[:1]}); after a bare dlopen and dlclose: {after}")
        import ctypes.util
        control = next((n for n in ("nova", "cfitsio", "wcs") if ctypes.util.find_library(n)), None)
        control_after = None
        if control:
            control_after = subprocess.run([sys.executable, "-I", "-c", probe, ctypes.util.find_library(control)],
                                           capture_output=True, text=True).stdout.strip()
            say(f"    control, lib{control} (no unique symbol): after a bare dlopen and dlclose: {control_after}")
        self.check(all(f["unique"] > 0 and f["after_dlclose"] == "mapped" for f in found.values()),
                   "every module library a cold start leaves mapped defines STB_GNU_UNIQUE symbols, and stays mapped after a bare dlclose")
        self.check(control_after == "unmapped", f"a library without unique symbols is unmapped by the same dlclose ({control}: {control_after})")
        self.observed["unloading"] = {"kept": found, "control": [control, control_after]}

    def reading(self, ost):
        time.sleep(SETTLE_S)
        r = ost.footprint()
        r["first"] = ost.first
        r["scan"] = ost.scan_seconds()
        r["loaded"], r["known"] = ost.probed()
        r["dirs"] = ost.scanned_dirs()
        ost.stop()
        return r


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--upstream", required=True)
    parser.add_argument("--patched", required=True)
    parser.add_argument("--work", required=True)
    parser.add_argument("--bench", required=True)
    parser.add_argument("--only", default="database,identity,invalidation,measures")
    args = parser.parse_args()
    prove = Prove(args)
    parts = args.only.split(",")
    start = time.monotonic()
    try:
        prove.make_seed()
        if "database" in parts:
            prove.database()
        if "identity" in parts:
            prove.identity()
        if "invalidation" in parts:
            prove.invalidations()
        if "measures" in parts:
            prove.measures()
    finally:
        subprocess.run(["pkill", "-9", "-x", "ostserver"], check=False)
        with open(os.path.join(prove.work, "observed.json"), "w") as f:
            json.dump(prove.observed, f, indent=1, sort_keys=True, default=str)
    say(f"ost-257: {time.monotonic() - start:.0f} s")
    if prove.failures:
        say(f"ost-257: {len(prove.failures)} check(s) FAILED:")
        for f in prove.failures:
            say(f"  - {f}")
        return 1
    say("ost-257: every check passed")
    return 0


if __name__ == "__main__":
    sys.exit(main())
