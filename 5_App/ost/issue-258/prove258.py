#!/usr/bin/env python3
"""The proof of the patches of OST #258 (5_App/ost/issue-258/README.md), played by prove.sh on the
builds it leaves in --out: `base-*` is OST at its head, `patched-*` the same with the patches, each
under --as-needed and --no-as-needed (the second as its Debian package links).

    prove258.py --out DIR --git DIR --base COMMIT --work DIR --bench DIR
                --cmake-base FILE --cmake-patched FILE [--only PART,...]

The parts, all by default, each played on both builds so that the proof shows it bites:

  links     criterion 2: what ostbasemodule, ostinspector and ostblindpec link, in CMakeLists.txt,
            in the built link line and in their NEEDED; it must hold with the patches and fail
            without them (criterion 7);
  stacker   criterion 3: the stacker's target and find_package(OpenCV) as they were, its link line
            still ${OpenCV_LIBS}, and what ostserver maps when it is loaded; it must hold with the
            patches, and without them (criterion 7);
  identity  criterion 5: the fifteen modules load, and `libraries` is the same without and with the
            patches, cold and warm;
  measures  criterion 6: ostserver with no module configured, the inspector alone, BlindPEC alone,
            the stacker alone, built as the package links, cold and warm, 3 starts each: libraries
            mapped, PSS; the gain is checked with the patches and must fail against the same build
            without them (criterion 7).

Prints the tables of the README; writes everything to <work>/observed.json; exits 0 when every
check passed, 1 when one failed. Standard library only.
"""

import argparse
import glob
import json
import os
import re
import shutil
import signal
import socket
import sqlite3
import statistics
import subprocess
import sys
import time

PORT = 9624
SETTLE_S = 5  # from the first dump to the reading of /proc
REPEATS = 3
WAIT_S = 90  # the longest a start may take until its first dump

# The configurations the proof adds to the database: each module alone, under its package's default
# profile, and all fifteen together (the dummy module, which OST's packages do not install, too).
CONFIGURATIONS = {
    "inspector": [("Inspector", "Inspector", "default")],
    "blindpec": [("BlindPec", "Blindpec", "default")],
    "stacker": [("Stacker", "Stacker", "default")],
    "all15": [("d1-Focus", "Focus", "SHO"), ("d1-Guider", "Guider", "guide-1s"),
              ("d1-Inspector", "Inspector", "default"), ("d1-Monitor", "Monitor", "default"),
              ("d1-Navigator", "Navigator", "default"), ("d1-Parkmanager", "Parkmanager", "default"),
              ("d1-Planner", "Planner", "demo-cassiopee"), ("d1-Polar", "Polar", "default"),
              ("d1-Sequencer", "Sequencer", "SHO"), ("Allsky", "Allsky", "default"),
              ("BlindPec", "Blindpec", "default"), ("IndiPanel", "Indipanel", "default"),
              ("Meteo", "Meteo", "default"), ("Stacker", "Stacker", "default"),
              ("Dummy", "Dummy", "default")],
}
SCENARIOS = ("none", "inspector", "blindpec", "stacker")
VOLATILE = "startdatetime"  # the time the description was read: not the same in two starts


def say(text):
    print(text, flush=True)


def opencv_in(text):
    """The OpenCV components named in a link line or a NEEDED list."""
    return sorted(set(re.findall(r"libopencv_([a-z0-9_]+)\.so", text)))


def read(path):
    with open(path) as f:
        return f.read()


def normalized(libraries):
    """`libraries` without what two starts never share: the time each description was read, and the
    order of `families`, which is a QSet's (libs/basemodule.h), so a per-process hash order."""
    def clean(info):
        out = {k: v for k, v in info.items() if k != VOLATILE}
        if isinstance(out.get("families"), list):
            out["families"] = sorted(out["families"])
        return out

    return {lib: clean(info or {}) for lib, info in (libraries or {}).items()}


def differences(a, b):
    """What differs between two `libraries`, field by field, per library."""
    out = {}
    for lib in sorted(set(a) | set(b)):
        ia, ib = a.get(lib) or {}, b.get(lib) or {}
        if ia != ib:
            out[lib] = {k: (ia.get(k), ib.get(k)) for k in sorted(set(ia) | set(ib)) if ia.get(k) != ib.get(k)}
    return out


class Ost:
    """One ostserver started on a run directory, and a connection to its protocol."""

    def __init__(self, prove, inst, name, conf="none", db=None, libdir=None):
        from ost_client import WebSocket  # 5_App/ost/ost_client.py
        self.WebSocket = WebSocket
        self.dir = os.path.join(prove.work, name)
        if os.path.isdir(self.dir):
            shutil.rmtree(self.dir)
        os.makedirs(os.path.join(self.dir, "media"))
        if db:
            shutil.copy(db, os.path.join(self.dir, "ost.db"))
        libdir = libdir or inst
        env = dict(os.environ, QT_QPA_PLATFORM="offscreen", LD_LIBRARY_PATH=f"{libdir}:{inst}")
        out = open(os.path.join(self.dir, "ostserver.out"), "wb")
        self.t0 = time.monotonic()
        self.proc = subprocess.Popen(
            [os.path.join(inst, "ostserver"), f"--dbpath={self.dir}/", f"--webroot={self.dir}/media",
             f"--libpath={libdir}", f"--configuration={conf}", "--indiserver=N", "--grant=0",
             "--lng=en", "--loglevel=1", f"--logfile={self.dir}/ostserver.log", "--systemwatchinterval=0"],
            cwd=self.dir, env=env, stdout=out, stderr=subprocess.STDOUT, stdin=subprocess.DEVNULL)
        out.close()
        self.ws = None
        self.dump = None

    @property
    def db(self):
        return os.path.join(self.dir, "ost.db")

    def connect(self):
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

    @property
    def libraries(self):
        return self.dump["controllerdata"].get("libraries") or {}

    @property
    def modules(self):
        return self.dump.get("m") or {}

    def footprint(self):
        pid = self.proc.pid
        r = {}
        with open(f"/proc/{pid}/smaps_rollup") as f:
            for line in f:
                key, _, value = line.partition(":")
                if key in ("Rss", "Pss", "Pss_Anon"):
                    r[key] = int(value.split()[0])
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
        for _ in range(100):
            try:
                socket.create_connection(("127.0.0.1", PORT), 0.2).close()
                time.sleep(0.05)
            except OSError:
                break
        return self.proc.returncode


class Prove:
    def __init__(self, args):
        self.out = os.path.abspath(args.out)
        self.git = os.path.abspath(args.git)
        self.base_commit = args.base
        self.work = os.path.abspath(args.work)
        os.makedirs(self.work, exist_ok=True)
        sys.path.insert(0, os.path.abspath(args.bench))
        self.cmake_base = read(args.cmake_base)
        self.cmake_patched = read(args.cmake_patched)
        self.up = os.path.join(self.out, "base-no-as-needed")
        self.pa = os.path.join(self.out, "patched-no-as-needed")
        self.up_as = os.path.join(self.out, "base-as-needed")
        self.pa_as = os.path.join(self.out, "patched-as-needed")
        self.seed = os.path.join(self.work, "seed.db")
        self.failures = []
        self.observed = {}

    def check(self, ok, what):
        say(f"    {'ok' if ok else 'FAILED'}: {what}")
        if not ok:
            self.failures.append(what)
        return ok

    def run(self, inst, name, **kw):
        return Ost(self, inst, name, **kw).connect()

    def make_seed(self):
        """A database ostserver made without the patches, with the proof's configurations, and with
        no library description kept: the cold cache."""
        ost = self.run(self.up, "seed")
        ost.stop()
        shutil.copy(ost.db, self.seed)
        db = sqlite3.connect(self.seed)
        for conf, rows in CONFIGURATIONS.items():
            for label, kind, profile in rows:
                db.execute("INSERT INTO CONFIGURATIONS VALUES (?, ?, ?, ?)", (conf, label, kind, profile))
        db.execute("DELETE FROM MODULELIBS")
        db.commit()
        db.close()

    # -- criterion 2: the links ---------------------------------------------------------------

    @staticmethod
    def cmake_block(text, command, target):
        """The target's `command(target ...)` block in a CMakeLists.txt text."""
        m = re.search(r"^" + command + r"\(" + re.escape(target) + r"\b.*?^\)", text, re.M | re.S)
        return m.group(0) if m else ""

    def closure(self, module):
        """The OpenCV modules that `module` links, by OpenCV's own CMake files on this machine."""
        names = set()
        files = glob.glob("/usr/lib/*/cmake/opencv4/OpenCVModules.cmake") + glob.glob("/usr/share/opencv4/OpenCVModules.cmake")
        if not files:
            return None
        text = read(files[0])

        def deps(m):
            found = re.search(r"set_target_properties\(opencv_" + re.escape(m) + r" PROPERTIES\s+INTERFACE_LINK_LIBRARIES \"([^\"]*)\"", text)
            if not found:
                return []
            return re.findall(r"opencv_([a-z0-9_]+)", found.group(1))

        todo = [module]
        while todo:
            m = todo.pop()
            for d in deps(m):
                if d not in names:
                    names.add(d)
                    todo.append(d)
        return names

    def links(self, label, build, cmake):
        """Criterion 2 on one build; returns the checks that failed (the build without the patches
        must fail them)."""
        failed = []

        def expect(ok, what):
            say(f"    {'ok' if ok else 'not so'}: {what}")
            if not ok:
                failed.append(what)

        full = opencv_in(read(os.path.join(build, "link", "oststacker.txt")))
        say(f"== criterion 2 on {label}: ${{OpenCV_LIBS}}, as the stacker's link line names it, is {len(full)} modules")

        def facts(target):
            lib = "ostserver" if target == "ostserver" else f"lib{target}.so"
            return (opencv_in(read(os.path.join(build, "link", f"{target}.txt"))),
                    opencv_in(read(os.path.join(build, "needed", f"{lib}.txt"))),
                    self.cmake_block(cmake, "target_link_libraries", target))

        base_l, base_n, base_c = facts("ostbasemodule")
        say(f"    ostbasemodule: link {base_l}, NEEDED {base_n}")
        expect(base_l == [], "ostbasemodule's link line names no OpenCV module")
        expect(base_n == [], "libostbasemodule NEEDs no OpenCV library")
        expect("OpenCV_LIBS" not in base_c, "ostbasemodule's target_link_libraries has no ${OpenCV_LIBS}")

        for target, own, also in (("ostinspector", {"core", "imgproc"}, set()),
                                  ("ostblindpec", {"core", "imgproc", "video"}, self.closure("video"))):
            link, needed, block = facts(target)
            allowed = own | (also or set())
            say(f"    {target}: link {link}, NEEDED {needed}" + (f"; OpenCV's own closure of video: {sorted(also)}" if also else ""))
            expect(own <= set(link), f"{target}'s link line names {sorted(own)}")
            expect(set(link) <= allowed, f"{target}'s link line names nothing else than {sorted(allowed)}: {sorted(set(link) - allowed)}")
            expect(len(link) < len(full), f"{target}'s link line is not ${{OpenCV_LIBS}} ({len(link)} modules of {len(full)})")
            expect(own <= set(needed), f"lib{target}.so NEEDs {sorted(own)}")
            expect(set(needed) <= allowed, f"lib{target}.so NEEDs nothing else than {sorted(allowed)}: {sorted(set(needed) - allowed)}")
            expect("OpenCV_LIBS" not in block, f"{target}'s target_link_libraries has no ${{OpenCV_LIBS}}")
            expect(all(f"opencv_{c}" in block for c in sorted(own)), f"{target}'s target_link_libraries names {sorted(own)} one by one")
        return failed

    def links_all(self):
        patched = self.links("the build with the patches", self.pa, self.cmake_patched)
        self.check(not patched, "criterion 2 holds with the patches")
        say("== criterion 2, without the patches: the proof must fail there")
        base = self.links("the build without the patches", self.up, self.cmake_base)
        self.check(bool(base), f"without the patches criterion 2 fails ({len(base)} checks): the proof bites")
        # What `--as-needed` keeps shows what each calls: BlindPEC needs `video`, the proposal of #258 forgets it.
        needed = {m: opencv_in(read(os.path.join(self.pa_as, "needed", f"lib{m}.so.txt"))) for m in ("ostinspector", "ostblindpec", "ostfocus", "ostbasemodule")}
        say(f"    built --as-needed with the patches, what each keeps: {needed}")
        self.check("video" in needed["ostblindpec"], "built --as-needed, BlindPEC keeps OpenCV's video: it calls it")
        self.check(needed["ostbasemodule"] == [], "built --as-needed, libostbasemodule keeps no OpenCV")
        base_as = opencv_in(read(os.path.join(self.up_as, "needed", "libostbasemodule.so.txt")))
        say(f"    the same without the patches, libostbasemodule: {base_as}")
        self.observed["links"] = {"patched_failed": patched, "base_failed": base, "as_needed": needed, "base_as_needed_base": base_as}

    # -- criterion 3: the stacker -------------------------------------------------------------

    def stacker_static(self, label, cmake_a, cmake_b, build_a, build_b):
        """Criterion 3's static checks between two states of CMakeLists.txt and of the build."""
        failed = []

        def expect(ok, what):
            say(f"    {'ok' if ok else 'not so'}: {what}")
            if not ok:
                failed.append(what)

        say(f"== criterion 3 on {label}: the stacker and find_package(OpenCV)")
        add_a, add_b = self.cmake_block(cmake_a, "add_library", "oststacker"), self.cmake_block(cmake_b, "add_library", "oststacker")
        expect(add_a and add_a == add_b, "the stacker's add_library() block is unchanged")
        link_a, link_b = self.cmake_block(cmake_a, "target_link_libraries", "oststacker"), self.cmake_block(cmake_b, "target_link_libraries", "oststacker")
        expect(link_a and link_a == link_b, "the stacker's target_link_libraries() block is unchanged")
        expect("${OpenCV_LIBS}" in link_b, "the stacker's target links ${OpenCV_LIBS}")
        expect(re.search(r"^find_package\(OpenCV REQUIRED\)$", cmake_b, re.M) is not None, "find_package(OpenCV REQUIRED) is bare")
        la = opencv_in(read(os.path.join(build_a, "link", "oststacker.txt")))
        lb = opencv_in(read(os.path.join(build_b, "link", "oststacker.txt")))
        expect(la == lb and len(lb) > 10, f"the stacker's built link line names the same OpenCV modules ({len(la)} and {len(lb)})")
        na = read(os.path.join(build_a, "needed", "liboststacker.so.txt"))
        nb = read(os.path.join(build_b, "needed", "liboststacker.so.txt"))
        expect(opencv_in(na) == opencv_in(nb), "the stacker's NEEDED has the same OpenCV libraries")
        return failed

    def stacker(self):
        patched = self.stacker_static("the build with the patches against the build without them", self.cmake_base, self.cmake_patched, self.up, self.pa)
        self.check(not patched, "criterion 3's checks pass with the patches")
        say("== criterion 3, without the patches (the same build on both sides): the checks must pass there")
        base = self.stacker_static("the build without the patches", self.cmake_base, self.cmake_base, self.up, self.up)
        self.check(not base, "criterion 3's checks pass without the patches too")
        touched = subprocess.run(["git", "-C", self.git, "diff", "--name-only", self.base_commit, "HEAD"],
                                 capture_output=True, text=True, check=True).stdout.split()
        self.check(touched == ["CMakeLists.txt"], f"the patches change no source of the stacker: {touched}")
        self.observed["stacker"] = {"patched_failed": patched, "base_failed": base}

    # -- criterion 5: identity ----------------------------------------------------------------

    def identity(self):
        say("== criterion 5: the fifteen modules load; `libraries` the same without and with the patches, cold and warm")
        seen = {}
        labels = {label for label, _, _ in CONFIGURATIONS["all15"]}
        for name, inst in (("without the patches", self.up), ("with the patches", self.pa)):
            short = "up" if inst == self.up else "pa"
            all15 = os.path.join(inst, "all15")
            cold = self.run(inst, f"id-{short}-cold", conf="all15", db=self.seed, libdir=all15)
            time.sleep(SETTLE_S)
            cold.dump = cold.ask_dump()
            db = cold.db
            libs_cold, mods_cold = cold.libraries, set(cold.modules)
            cold.stop()
            warm = self.run(inst, f"id-{short}-warm", conf="all15", db=db, libdir=all15)
            time.sleep(SETTLE_S)
            warm.dump = warm.ask_dump()
            libs_warm, mods_warm = warm.libraries, set(warm.modules)
            warm.stop()
            seen[name] = (libs_cold, libs_warm)
            self.check(len(libs_cold) == 15, f"{name}, cold: 15 libraries published ({len(libs_cold)})")
            self.check(len(libs_warm) == 15, f"{name}, warm: 15 libraries published ({len(libs_warm)})")
            self.check(labels <= mods_cold, f"{name}, cold: the fifteen modules loaded ({sorted(labels - mods_cold)} missing)")
            self.check(labels <= mods_warm, f"{name}, warm: the fifteen modules loaded ({sorted(labels - mods_warm)} missing)")
        ref_cold, ref_warm = seen["without the patches"]
        pa_cold, pa_warm = seen["with the patches"]
        for what, a, b in (("cold", ref_cold, pa_cold), ("warm", ref_warm, pa_warm)):
            differs = differences(normalized(a), normalized(b))
            for lib, fields in list(differs.items())[:6]:
                say(f"    {what}: {lib} differs: {fields}")
        self.check(normalized(ref_cold) == normalized(pa_cold), f"`libraries`, cold: the same with and without the patches, but for {VOLATILE}")
        self.check(normalized(ref_warm) == normalized(pa_warm), f"`libraries`, warm: the same with and without the patches, but for {VOLATILE}")
        self.check(normalized(ref_cold) == normalized(ref_warm), f"`libraries`: the same cold and warm, but for {VOLATILE}")

    # -- criterion 6: the measures -------------------------------------------------------------

    def measures(self):
        say(f"== criterion 6: the measures, {REPEATS} starts each, built as the package links")
        rows = {}
        for label, inst, short in (("without the patches", self.up, "up"), ("with the patches", self.pa, "pa")):
            for conf in SCENARIOS:
                for cache in ("cold", "warm"):
                    rows[(label, conf, cache)] = []
                for i in range(REPEATS):
                    cold = self.run(inst, f"m-{short}-{conf}-{i}-cold", conf=conf, db=self.seed)
                    time.sleep(SETTLE_S)
                    rows[(label, conf, "cold")].append(cold.footprint())
                    db = cold.db
                    cold.stop()
                    warm = self.run(inst, f"m-{short}-{conf}-{i}-warm", conf=conf, db=db)
                    time.sleep(SETTLE_S)
                    rows[(label, conf, "warm")].append(warm.footprint())
                    warm.stop()

        def median(values):
            return statistics.median(values)

        def count(r):
            return len(r["libraries"])

        def opencv_count(r):
            return sum(1 for p in r["libraries"] if os.path.basename(p).startswith("libopencv_"))

        say("")
        say("| ostserver | Configured | Cache | Libraries mapped | of which OpenCV | On disk, MB | PSS, kB | anonymous, kB |")
        say("|---|---|---|---|---|---|---|---|")
        table = {}
        for (label, conf, cache), readings in rows.items():
            line = {
                "libraries": median([count(r) for r in readings]),
                "opencv": median([opencv_count(r) for r in readings]),
                "mb": round(median([r["library_bytes"] for r in readings]) / 1e6),
                "pss": median([r["Pss"] for r in readings]),
                "pss_min": min(r["Pss"] for r in readings),
                "pss_max": max(r["Pss"] for r in readings),
                "anon": median([r["Pss_Anon"] for r in readings]),
            }
            table[f"{label}/{conf}/{cache}"] = line
            say(f"| {label} | {conf} | {cache} | {line['libraries']:.0f} | {line['opencv']:.0f} | {line['mb']} | "
                f"{line['pss']:.0f} ({line['pss_min']}–{line['pss_max']}) | {line['anon']:.0f} |")
        say("")
        self.observed["measures"] = {"table": table, "readings": {"/".join(k): v for k, v in rows.items()}}

        def basenames(r):
            return {os.path.basename(p) for p in r["libraries"]}

        # Criterion 3: the same libraries with and without the patches when the stacker is loaded.
        for cache in ("cold", "warm"):
            before = basenames(rows[("without the patches", "stacker", cache)][0])
            after = basenames(rows[("with the patches", "stacker", cache)][0])
            self.check(before == after, f"criterion 3, the stacker loaded, {cache}: ostserver maps the same libraries with and without the patches: {sorted(before ^ after)}")
            b1 = basenames(rows[("without the patches", "stacker", cache)][1])
            self.check(before == b1, f"criterion 3, the stacker loaded, {cache}, without the patches: two starts map the same libraries (the check holds there too): {sorted(before ^ b1)}")

        def gain_failures(before, after, what):
            """The gain expected, where the first run established it, between two sets of readings; a
            list of what is missing."""
            failed = []
            for scenario, cache in (("none", "warm"), ("inspector", "warm"), ("blindpec", "warm")):
                libs_before = median([count(r) for r in before[(scenario, cache)]])
                libs_after = median([count(r) for r in after[(scenario, cache)]])
                ocv_after = {os.path.basename(p) for r in after[(scenario, cache)] for p in r["libraries"] if os.path.basename(p).startswith("libopencv_")}
                pss_before = median([r["Pss"] for r in before[(scenario, cache)]])
                pss_after = median([r["Pss"] for r in after[(scenario, cache)]])
                if not libs_after < libs_before:
                    failed.append(f"{what} {scenario}/{cache}: libraries {libs_before:.0f} -> {libs_after:.0f}")
                if not pss_after < pss_before:
                    failed.append(f"{what} {scenario}/{cache}: PSS {pss_before:.0f} -> {pss_after:.0f}")
                if scenario == "none" and ocv_after:
                    failed.append(f"{what} {scenario}/{cache}: OpenCV still mapped {sorted(ocv_after)}")
                if scenario == "inspector" and {o.split(".")[0] for o in ocv_after} != {"libopencv_core", "libopencv_imgproc"}:
                    failed.append(f"{what} {scenario}/{cache}: OpenCV mapped {sorted(ocv_after)}")
            return failed

        readings = {(c, k): rows[("with the patches", c, k)] for c in SCENARIOS for k in ("cold", "warm")}
        base_readings = {(c, k): rows[("without the patches", c, k)] for c in SCENARIOS for k in ("cold", "warm")}
        failed = gain_failures(base_readings, readings, "with the patches")
        self.check(not failed, f"criterion 6: the gain where it is established (no module, the inspector, BlindPEC, warm): {failed}")
        say("== criterion 6, the same gain against the build without the patches itself: the proof must fail there")
        bites = gain_failures(base_readings, base_readings, "without the patches, against itself")
        self.check(bool(bites), f"without the patches there is no gain ({len(bites)} missing): the proof bites")
        self.observed["gap"] = {"patched": failed, "base": bites}

        # What the table does not say: what mapped differs and where.
        for conf in SCENARIOS:
            for cache in ("cold", "warm"):
                before = basenames(rows[("without the patches", conf, cache)][0])
                after = basenames(rows[("with the patches", conf, cache)][0])
                only_before, only_after = sorted(before - after), sorted(after - before)
                say(f"    {conf}/{cache}: {len(only_before)} libraries gone with the patches, {len(only_after)} new: "
                    f"{only_after[:8]} gone e.g. {only_before[:6]}")
        none_before = basenames(rows[("without the patches", "none", "warm")][0])
        families = {"Qt 5": "libQt5", "VTK": "libvtk", "GDAL": "libgdal", "HDF5": "libhdf5", "ffmpeg": "libavcodec", "Tesseract": "libtesseract"}
        found = {name: sum(1 for b in none_before if b.startswith(prefix)) for name, prefix in families.items()}
        say(f"    without the patches, no module, warm, the families of what is mapped: {found}")
        self.observed["families_warm_none"] = found
        say("    the libopencv_ in the cold-start and warm-start mapped sets, with the patches:")
        for conf in SCENARIOS:
            cold = sorted({os.path.basename(p) for r in rows[("with the patches", conf, "cold")] for p in r["libraries"] if os.path.basename(p).startswith("libopencv_")})
            warm = sorted({os.path.basename(p) for r in rows[("with the patches", conf, "warm")] for p in r["libraries"] if os.path.basename(p).startswith("libopencv_")})
            say(f"    {conf}: cold {len(cold)}, warm {len(warm)}: {warm[:12]}")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--out", required=True)
    parser.add_argument("--git", required=True)
    parser.add_argument("--base", required=True)
    parser.add_argument("--work", required=True)
    parser.add_argument("--bench", required=True)
    parser.add_argument("--cmake-base", required=True)
    parser.add_argument("--cmake-patched", required=True)
    parser.add_argument("--only", default="links,stacker,identity,measures")
    args = parser.parse_args()
    prove = Prove(args)
    parts = args.only.split(",")
    start = time.monotonic()
    try:
        if "links" in parts:
            prove.links_all()
        if "stacker" in parts:
            prove.stacker()
        if "identity" in parts or "measures" in parts:
            prove.make_seed()
        if "identity" in parts:
            prove.identity()
        if "measures" in parts:
            prove.measures()
    finally:
        subprocess.run(["pkill", "-9", "-x", "ostserver"], check=False)
        with open(os.path.join(prove.work, "observed.json"), "w") as f:
            json.dump(prove.observed, f, indent=1, sort_keys=True, default=str)
    say(f"ost-258: {time.monotonic() - start:.0f} s")
    if prove.failures:
        say(f"ost-258: {len(prove.failures)} check(s) FAILED:")
        for f in prove.failures:
            say(f"  - {f}")
        return 1
    say("ost-258: every check passed")
    return 0


if __name__ == "__main__":
    sys.exit(main())
