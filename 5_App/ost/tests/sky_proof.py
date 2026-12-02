#!/usr/bin/env python3
"""The proof of the lot L14 (the sky without a navigator) in a real headless browser, on the same harness as the
proof of L15 (front_proof.py): the site nginx serves, a real ostserver with no module loaded, a real page. Its
criteria are those of 5_App/ost/upstream-patches/14-sky-without-navigator/README.md, 8 to 13; each assertion names
its criterion. What is simulated: nothing but the time, for the GPS: ostserver and its INDI drivers run on a clock
shifted by SHIFT_H hours (libfaketime), the browser on the true one.

    sky_proof.py all --build B --src S --series DIR --bench DIR --work W --pre-l15 COMMIT

the criteria on the built tree, then each line broken and L14.6 taken out, the criterion that holds it having to
turn red, then what the lot adds to a page (M9, before and after).

Needs playwright (Python) and its browser: tests/sky_proof.sh installs them. Not part of bench.sh.
"""

import argparse
import json
import os
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import front_proof as fp  # noqa: E402

SHIFT_H = 6
GPS = "GPS Simulator"
SKY_BUTTON = '#modbar button[title="Sky"]'
SKY_JS = "async () => { const m = await import('/js/templates/sky.js'); return m.currentSky(); }"
ENGINE_JS = """async () => { const m = await import('/js/templates/sky.js'); const s = m.currentSky(); if (!s) return null;
  return { ra: s.engine.mountRaDeg, dec: s.engine.mountDecDeg, lat: s.engine.observer.latitude, lon: s.engine.observer.longitude,
           now: s.getTime().getTime() }; }"""
FREEZE_JS = """async () => { const m = await import('/js/templates/sky.js'); const s = m.currentSky();
  const t = s.getTime(); s.engine.getTime = () => t; s.engine.render(); }"""
HASH_JS = """(selector) => { const c = document.querySelector(selector); const px = c.getContext('2d').getImageData(0, 0, c.width, c.height).data;
  let h = 0; for (let i = 0; i < px.length; i += 32) h = (h * 31 + px[i]) | 0; return h; }"""


class SkyProof:
    def __init__(self, args, servers):
        self.args = args
        self.servers = servers
        self.browser = None
        self.results = {}

    def client(self):
        ost = self.servers.ost_client.Ost(timeout=5.0, log=lambda text: None)
        ost.dump(10.0)
        return ost

    def yk(self):
        ost = self.client()
        ost.send({"YK": {"name": "m6-core"}})
        deadline = time.monotonic() + 60
        while time.monotonic() < deadline and not fp_device(ost, GPS):
            ost.pump(1.0)
        ost.close()
        fp.check(fp_device(None, GPS), "the GPS chosen is not connected after YK")

    def choose(self, prop, element, value):
        ost = self.client()
        ost.set_value("GlobalDatastore", prop, element, value)
        ost.pump(2.0)
        ost.close()

    def open_sky(self):
        s = fp.Session(self, last_view="__home").open()
        self.wait_modules(s)
        s.page.click(SKY_BUTTON)
        s.page.wait_for_selector("#sky-canvas", timeout=30000)
        s.wait(lambda: s.page.evaluate(fp.INK_JS, "#sky-canvas") > 1000, 40, "the sky does not draw")
        return s

    @staticmethod
    def wait_modules(s):
        names = list(s.modules())
        fp.check(names == ["GlobalDatastore"], f"more than the GlobalDatastore is loaded: {names}")

    # ---- the criteria (of the lot's README) --------------------------------------------

    def criterion_8(self):
        """The sky opens without a navigator: no module loaded, an entry on the page reaches a sky that draws."""
        self.servers.use("m6-core", expect=0)
        s = self.open_sky()
        check_files = [r for r in s.requests if r in ("js/templates/navigator.js",)]
        fp.check(not check_files, f"critère 8: navigator's screen asked for: {check_files}")
        fp.check("js/templates/sky.js" in s.requests and "js/sky-screen.js" in s.requests, f"critère 8: {[r for r in s.requests if 'sky' in r]}")
        fp.check(not s.errors, f"critère 8: page errors {s.errors}")
        s.close()
        return {"asked": sorted(r for r in s.requests if r.startswith("js/templates/") or r.startswith("js/sky"))}

    def criterion_9(self):
        """A page that does not open this sky asks for neither js/sky-screen.js nor the catalogue."""
        self.servers.use("m6-core", expect=0)
        s = fp.Session(self, last_view="__home").open()
        s.page.wait_for_timeout(3000)
        asked = set(s.requests)
        fp.check(not (asked & {"js/sky-screen.js", "js/templates/sky.js"}) and not [r for r in asked if r.startswith("celestial-data/")],
                 f"critère 9: {sorted(r for r in asked if 'sky' in r or 'celestial' in r)}")
        s.close()
        return {"asked_for": len(asked)}

    def criterion_10(self):
        """The marker: none before a real position; then it follows the mount, as INDI says, not a marker at 0 h 0 °."""
        self.servers.use("m6-core", expect=0)
        self.yk()
        s = self.open_sky()
        before = s.page.evaluate(ENGINE_JS)
        fp.check(before and before["ra"] is None and before["dec"] is None, f"critère 10: a marker before any position: {before}")
        self.choose("devices", "mount", fp_mount(self))
        s.wait(lambda: (s.page.evaluate(ENGINE_JS) or {}).get("ra") is not None, 30, "critère 10: no marker after the mount was chosen")
        here = s.page.evaluate(ENGINE_JS)
        fp.check(not (abs(here["ra"]) < 1e-6 and abs(here["dec"]) < 1e-6), f"critère 10: a marker at 0 h 0°: {here}")
        target_ra, target_dec = round(((here["ra"] / 15.0) + 2.0) % 24.0, 3), round(max(min(here["dec"] - 20.0, 80.0), -80.0), 3)
        fp_goto(self, target_ra, target_dec)
        s.wait(lambda: fp_close(s.page.evaluate(ENGINE_JS), target_ra, target_dec), 90, f"critère 10: the marker did not follow the goto to {target_ra} h {target_dec}°")
        there = s.page.evaluate(ENGINE_JS)
        fp.check(not s.errors, f"critère 10: page errors {s.errors}")
        s.close()
        return {"before": before, "after_goto": there}

    def criterion_11(self):
        """The location is chosen on this screen, and the sky changes with it."""
        self.servers.use("m6-core", expect=0)
        ost = self.client()
        ost.send({"GC": {"m": {"GlobalDatastore": {"p": {"locations": {"e": {"name": "Faraway", "lat": -33.5, "lon": 150.2, "alt": 300.0}}}}}}})
        ost.send({"GC": {"m": {"GlobalDatastore": {"p": {"locations": {"e": {"name": "Hometown", "lat": 48.0, "lon": 2.0, "alt": 100.0}}}}}}})
        ost.pump(2.0)
        ost.close()
        s = self.open_sky()
        s.page.evaluate(FREEZE_JS)  # the comparison of the sky below, at one instant
        def published(name, seconds=8):
            watcher = self.client()
            try:
                deadline = time.monotonic() + seconds
                while time.monotonic() < deadline:
                    watcher.dump(5.0)
                    if watcher.value("GlobalDatastore", "location", "location") == name:
                        return True
                    time.sleep(0.2)
                return False
            finally:
                watcher.close()
        field = "[data-panel=location] input[list]"
        s.page.wait_for_selector(field, timeout=20000)
        def choose(name):
            # The field is redrawn by the server's answers: a commit lost to a redraw is typed again, a few times.
            for _ in range(3):
                s.page.wait_for_timeout(700)
                s.page.fill(field, name)
                s.page.locator(field).evaluate("(e) => e.blur()")
                if published(name):
                    return
        hint = s.page.inner_text("[data-panel=location]")
        fp.check("Global data" in hint, f"critère 11: the screen does not say where locations are managed: {hint!r}")
        # The sky first, at one frozen instant and once the catalogue is drawn (the pixels steady), so that only the
        # location can change it; then what the engine holds.
        def steady_hash():
            last, deadline = None, time.monotonic() + 25
            while time.monotonic() < deadline:
                current = s.page.evaluate(HASH_JS, "#sky-canvas")
                if current == last:
                    return current
                last = current
                s.page.wait_for_timeout(1000)
            return last
        steady_hash()
        choose("Hometown")
        fp.check(published("Hometown", 1), "critère 11: the first location is not published")
        s.page.wait_for_timeout(1500)
        first = steady_hash()
        choose("Faraway")
        fp.check(published("Faraway", 1), "critère 11: the location is not published")
        s.page.wait_for_timeout(1500)
        second = steady_hash()
        fp.check(first != second, "critère 11: the sky rendered did not change with the location")
        s.wait(lambda: abs((s.page.evaluate(ENGINE_JS) or {}).get("lat", 0) + 33.5) < 0.01, 15, "critère 11: the location does not reach the sky's engine")
        published = self.client()
        lat = published.dump(5.0) and published.value("GlobalDatastore", "location", "lat")
        published.close()
        fp.check(lat is not None and abs(float(lat) + 33.5) < 0.01, f"critère 11: the location published is not the one chosen: {lat}")
        fp.check(not s.errors, f"critère 11: {s.errors}")
        s.close()
        return {"latitude_published": lat}

    def criterion_12(self):
        """The time: a GPS shifted from the browser leads the sky and it advances between updates; without one, the browser's."""
        # Without a GPS: OST on its own, no driver started, whatever the other criteria left running.
        self.servers.current = None
        self.servers.use("m6-core", expect=0)
        s = self.open_sky()
        browser_now = s.page.evaluate("() => Date.now()")
        no_gps = s.page.evaluate(ENGINE_JS)["now"]
        fp.check(abs(no_gps - browser_now) < 5000, f"critère 12: without a GPS, not the browser's time: {no_gps - browser_now} ms")
        clock = s.page.inner_text("#sky-clock")
        fp.check("browser" in clock, f"critère 12: the clock does not say browser time: {clock!r}")
        s.close()
        # With a GPS, its clock shifted from the browser's: ostserver and its drivers on a shifted clock.
        servers = self.servers
        env = servers.bench.env
        servers.bench.env = dict(env, LD_PRELOAD=fp_libfaketime(), FAKETIME=f"+{SHIFT_H}h", FAKETIME_DONT_FAKE_MONOTONIC="1")
        servers.current = None
        try:
            servers.use("m6-core", expect=0)
            self.yk()
            s = self.open_sky()
            s.wait(lambda: "GPS" in s.page.inner_text("#sky-clock"), 60, f"critère 12: the sky does not say GPS time: {s.page.inner_text('#sky-clock')!r}")
            reading = s.page.evaluate(ENGINE_JS)["now"]
            browser_now = s.page.evaluate("() => Date.now()")
            shift = reading - browser_now
            fp.check(abs(shift - SHIFT_H * 3600000) < 90000, f"critère 12: the sky's time differs from the browser's by {shift / 3600000:.2f} h, the GPS's by {SHIFT_H} h")
            s.page.wait_for_timeout(8000)
            later = s.page.evaluate(ENGINE_JS)["now"]
            advance = later - reading
            fp.check(6000 < advance < 12000, f"critère 12: {advance} ms of sky time in 8 s of browser time")
            fp.check(not s.errors, f"critère 12: {s.errors}")
            s.close()
        finally:
            servers.bench.env = env
            servers.bench.teardown()
            servers.current = None
        return {"shift_h": SHIFT_H, "advance_ms_in_8s": advance}

    def criterion_13(self):
        """Nothing dead on this screen, the Global data grids still editable where they are, nothing else broken."""
        self.servers.use("m6-core", expect=0)
        s = self.open_sky()
        text = s.page.inner_text("#panel-layer")
        fp.check("Center target" not in text and "Search" not in text, f"critère 13: a command that supposes a navigator: {text[:200]!r}")
        settings = s.page.inner_text("[data-panel=settings]")
        fp.check("Sensor field" not in settings, f"critère 13: the sensor's frame offered: {settings[:200]!r}")
        # The grid of locations, as before, on the Global data module's screen.
        s.click_module("GlobalDatastore")
        s.page.wait_for_selector("[data-prop=locations] table.grid-table tr.grid-row", timeout=20000)
        fp.check(s.page.query_selector("[data-prop=locations] .grid-actions") is not None, "critère 13: the locations grid is no longer editable")
        fp.check(not s.errors, f"critère 13: {s.errors}")
        s.close()
        return {"quicknav": "ok"}

    def diagnose(self):
        """What the GlobalDatastore says and what ostserver logged, when a criterion fails."""
        try:
            ost = self.servers.ost_client.Ost(timeout=2.0, log=lambda text: None)
            ost.dump(5.0)
            body = (ost.last_dump.get("m") or {}).get("GlobalDatastore", {})
            ost.close()
            devices = (body.get("p") or {}).get("devices", {}).get("e", {})
            fp.say(f"  the GlobalDatastore: {sorted((body.get('p') or {}).keys())}, its devices "
                   f"{ {k: (v.get('value') if isinstance(v, dict) else v) for k, v in devices.items()} }")
            for name in sorted(os.listdir(self.servers.bench.run_dir)):
                if name.startswith("ostserver-") and name.endswith(".log"):
                    with open(os.path.join(self.servers.bench.run_dir, name), errors="replace") as f:
                        own = [line.rstrip() for line in f if "GlobalDatastore" in line]
                    fp.say(f"  {name}: the GlobalDatastore's lines, the last 30:")
                    for line in own[-30:]:
                        print(f"    {line}", flush=True)
            import ost_bench
            got = ost_bench.indi_getprop("Telescope Simulator.*")
            fp.say(f"  the mount, as INDI says: { {k: v for k, v in got.items() if 'CONNECTION' in k or 'EQUATORIAL' in k} }")
        except Exception as e:  # a diagnostic that fails says so, nothing more
            fp.say(f"  no diagnostic: {e!r}")

    # ---- running them -------------------------------------------------------------------

    def run(self, only):
        failures = []
        with fp.sync_playwright() as p:
            self.browser = p.chromium.launch(args=fp.BROWSER_ARGS)
            fp.say(f"Chromium {self.browser.version}")
            for n in only:
                name = f"criterion_{n}"
                fp.say(f"== L14 critère {n}: {getattr(self, name).__doc__}")
                try:
                    self.results[n] = {"status": "PASS", "saw": getattr(self, name)()}
                    fp.say(f"== L14 critère {n}: PASS")
                except Exception as e:
                    self.results[n] = {"status": "FAIL", "why": f"{type(e).__name__}: {e}"}
                    failures.append(n)
                    fp.say(f"== L14 critère {n}: FAIL: {e}")
                    self.diagnose()
            self.browser.close()
        return failures


def fp_device(ost, device):
    import ost_bench
    return ost_bench.device_connected(device)


def fp_mount(proof):
    import ost_bench
    return ost_bench.MOUNT


def fp_goto(proof, ra, dec):
    import ost_bench
    ost_bench.Bench.simulator_goto(ra, dec)


def fp_libfaketime():
    import ost_bench
    return ost_bench.LIBFAKETIME


def fp_close(engine, ra_hours, dec):
    if not engine or engine["ra"] is None:
        return False
    return abs(engine["ra"] - ra_hours * 15.0) < 1.5 and abs(engine["dec"] - dec) < 1.5


def run_all(args, servers):
    tree_after, postinst = fp.front_tree(args, args.work, "l14-after", set())
    tree_before, _ = fp.front_tree(args, args.work, "l14-before", {"L14.6"})
    servers.install_site(postinst)
    servers.serve_tree(tree_after)
    built = os.path.join(args.build, "front-www")
    import subprocess
    verdict = 0
    for item in ("index.html", "js", "css", "core", "lib", "assets"):
        same = subprocess.run(["diff", "-r", os.path.join(tree_after, item), os.path.join(built, item)], capture_output=True, text=True)
        if same.returncode:
            fp.say(f"the tree proved is not the tree the package installs, {item}: {same.stdout[:500]}")
            verdict = 1
    fp.say("==== L14: the browser's criteria")
    proof = SkyProof(args, servers)
    failures = proof.run(args.only or [8, 9, 10, 11, 12, 13])
    if failures:
        verdict = 1
    if args.only:  # a partial run, for working on a criterion: no reds, no M9
        servers.stop()
        fp.say("== the verdicts (partial): " + ", ".join(f"{n} {r['status']}" for n, r in sorted(proof.results.items())))
        return verdict
    reds = {}
    # Each line of the lot broken, or its screen taken out: the criterion that holds it turns red.
    broken = [
        ("the marker at 0 h 0°", "js/templates/sky.js", "  current = { engine: sky.engine, getTime };",
         "  if (sky.engine) { sky.engine.mountRaDeg = 0; sky.engine.mountDecDeg = 0; }\n  current = { engine: sky.engine, getTime };", [10]),
        ("the location not changing the sky", "js/sky-screen.js", "      engine.setSite(lat, lon, alt || 0);\n", "      engine.setSite(0, 0, alt || 0);\n", [11]),
        ("the GPS time ignored", "js/templates/sky.js", "new Date(Date.now() + (offset === null ? 0 : offset))", "new Date(Date.now())", [12]),
        ("the sensor's frame offered", "js/templates/sky.js", "{ sensor: false }", "{}", [13]),
        ("the sky in the page", "js/app.js", 'import { templates } from "./templates/index.js";',
         'import { templates } from "./templates/index.js";\nimport "./templates/sky.js";', [9]),
    ]
    for line, (relative, old, new, criteria) in ((b[0], b[1:]) for b in broken):
        tree, _ = fp.front_tree(args, args.work, "l14-broken", set())
        path = os.path.join(tree, relative)
        with open(path, encoding="utf-8") as f:
            text = f.read()
        if text.count(old) != 1:
            fp.say(f"RED NOT SEEN: {line}: the line is not once in {relative}")
            verdict = 1
            continue
        with open(path, "w", encoding="utf-8") as f:
            f.write(text.replace(old, new))
        servers.install_site(postinst)
        servers.serve_tree(tree)
        fp.say(f"==== {line} broken: criteria {criteria} have to fail")
        p = SkyProof(args, servers)
        failed = p.run(criteria)
        reds[line] = {"failed": failed, "results": p.results}
        if set(failed) != set(criteria):
            fp.say(f"RED NOT SEEN: {line} broken, criteria {criteria}, failed {failed}")
            verdict = 1
    fp.say("==== L14.6 taken out: critère 8 has to fail")
    servers.install_site(postinst)
    servers.serve_tree(tree_before)
    p = SkyProof(args, servers)
    failed = p.run([8])
    reds["L14.6 taken out"] = {"failed": failed, "results": p.results}
    if failed != [8]:
        fp.say(f"RED NOT SEEN: L14.6 taken out, critère 8 failed: {failed}")
        verdict = 1
    # M9, what the lot adds to a page.
    weights = {"before": servers.front_weights(tree_before), "after": servers.front_weights(tree_after)}
    servers.stop()
    fp.say("== M9, before and after L14.6 (bytes, after gzip):")
    for name, w in weights.items():
        fp.say(f"  {name:6} the page {w['page']:>9} {w['page_gzip']:>9}")
    screen = weights["after"]["screens"].get("sky")
    if screen:
        fp.say(f"  after  the sky's screen at its opening {screen['bytes']:>9} {screen['gzip']:>9}  {screen['files']}")
    fp.say("== what each criterion saw:")
    for n, r in sorted(proof.results.items()):
        fp.say(f"  critère {n}: {r['status']}: " + json.dumps(r.get("saw", r.get("why")), default=str)[:800])
    fp.say("== each line broken:")
    for line, got in reds.items():
        why = "; ".join(f"{n} {r['status']} {r.get('why', '')[:200]}" for n, r in got["results"].items())
        fp.say(f"  {line}: failed {got['failed']}: {why}")
    fp.say("== the verdicts: " + ", ".join(f"{n} {r['status']}" for n, r in sorted(proof.results.items())))
    fp.say("== SKY PROOF: " + ("FAILED" if verdict else "every criterion holds, every break turned its criterion red"))
    return verdict


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("mode", choices=("all",))
    for option in ("--build", "--src", "--series", "--bench", "--work", "--pre-l15"):
        parser.add_argument(option, required=True)
    parser.add_argument("--only", type=lambda v: [int(x) for x in v.split(",")], default=None)
    args = parser.parse_args()
    os.makedirs(args.work, exist_ok=True)
    servers = fp.Harness(args)
    return run_all(args, servers)


if __name__ == "__main__":
    sys.exit(main())
