#!/usr/bin/env python3
"""The proof of the lot L15 (the front on demand) in a real headless browser: the page served by the
nginx site cmake/cpack/complete/postinst writes, extracted from that file, in front of a real ostserver
that runs the modules. It reads the page's network requests and its real state; each assertion names its
criterion (5_App/ost/upstream-patches/15-front-on-demand/README.md).

    front_proof.py all    --build B --src S --series DIR --bench DIR --work W --pre-l15 COMMIT
        everything: the screens as they are before the lot (the baseline), the lot's criteria against it,
        then each patch taken out, the criteria it holds having to turn red.
    front_proof.py prove  (same arguments) --tree DIR [--baseline FILE] [--only 1,2,...]
        the criteria on the front tree DIR.

What is simulated, and only that: the values of the charts (bench.py's simulators reach no V-curve in the
time of a proof: the page gets real modules from ostserver and, on top of its real WebSocket, the grid values
the module would publish), the CDS behind /hips-proxy/ (a local TLS server under the name nginx proxies to),
and the native bridge of criterion 10.

Needs playwright (Python) and its browser: tests/front_proof.sh installs them. Not part of bench.sh: a trial
plays it (ci_trial), never a permanent job.
"""

import argparse
import base64
import gzip
import http.client
import http.server
import json
import os
import re
import shutil
import socket
import ssl
import subprocess
import sys
import tempfile
import threading
import time

from playwright.sync_api import sync_playwright

BASE = "http://127.0.0.1"
WS_PORT = 9624
# The twelve screens of templates/index.js, each with what its first opening has to ask for.
TEMPLATES = {
    "guider": "js/templates/guider.js",
    "focus": "js/templates/focus.js",
    "sequencer": "js/templates/sequencer.js",
    "navigator": "js/templates/navigator.js",
    "inspector": "js/templates/inspector.js",
    "polar": "js/templates/polar.js",
    "parkmanager": "js/templates/parkmanager.js",
    "monitor": "js/templates/monitor.js",
    "planner": "js/templates/planner.js",
    "allsky": "js/templates/allsky.js",
    "indipanel": "js/templates/indipanel.js",
    "stacker": "js/templates/stacker.js",
}
# What a first page may not ask for (criterion 1). templates/index.js, the registry, is the shell's.
NOT_ON_FIRST_PAGE = re.compile(
    r"^(js/templates/(?!index\.js$).*|js/sky-.*|js/hips-.*|js/quaternion\.js|lib/astronomy-engine\.js|lib/sphere-clip\.js"
    r"|lib/aladin\.js|lib/chart\.min\.js|lib/chart-error-bars\.min\.js|lib/capacitor.*|js/zeroconf\.js|celestial-data/.*)$")
SKY_FILES = re.compile(r"^(js/sky-.*|js/hips-.*|js/quaternion\.js|lib/astronomy-engine\.js|lib/sphere-clip\.js)$")
CHART_LIBS = ("lib/chart.min.js", "lib/chart-error-bars.min.js")
STAR_FILES = ("celestial-data/stars.6.json", "celestial-data/stars.8.json", "celestial-data/stars.hip.json")
VIEWPORT = {"width": 1400, "height": 900}
BROWSER_ARGS = ["--no-sandbox", "--use-angle=swiftshader", "--enable-unsafe-swiftshader", "--ignore-gpu-blocklist"]


def say(text):
    print(f"[{time.strftime('%H:%M:%S')}] {text}", flush=True)


class Failed(Exception):
    pass


def press(locator):
    """A control beside the live sky, clicked by its event. A click proper first waits for two animation frames
    with the element in the same place, and under a software GL the sky can hold them back past the click's 30 s
    (run 4522, critère 9, on a button already visible): what is proved here is what the control does."""
    locator.dispatch_event("click")


def check(condition, text):
    if not condition:
        raise Failed(text)


SIGNATURE_JS = """() => {
  const q = (s) => document.querySelector(s);
  const hidden = (e) => !e || e.classList.contains('hidden');
  const panels = [...document.querySelectorAll('#panel-layer .panel-float')]
    .filter((p) => p.dataset.scope !== '__app')
    .map((p) => ({ id: p.dataset.panel, title: p.querySelector('.panel-float-title').textContent,
                   collapsed: p.classList.contains('collapsed'), left: parseInt(p.style.left), top: parseInt(p.style.top),
                   width: p.style.width }))
    .sort((a, b) => (a.id < b.id ? -1 : 1));
  return {
    panels,
    quicknav: [...document.querySelectorAll('#quicknav-nav [data-panel-id]')].map((b) => b.dataset.panelId),
    docked: !hidden(q('#docked-view')),
    dockedContent: [...q('#docked-view').children].map((c) => c.className),
    quicknavShown: !hidden(q('#quicknav')),
    hideAllShown: !hidden(q('#hide-all-toggle')),
    reorganizeShown: !hidden(q('#reorganize-toggle')),
    sky: !!q('#sky-canvas'),
    notice: !!q('#screen-failed-notice'),
  };
}"""

HOME_JS = """() => [...document.querySelectorAll('.home-card')].map((c) => ({
  module: c.dataset.moduleName, classes: [...c.classList].filter((k) => !k.startsWith('drop')).sort().join(' '),
  columns: c.querySelectorAll('.home-card-column').length,
  canvases: c.querySelectorAll('canvas').length,
  images: c.querySelectorAll('.home-img-grid img, .home-img-grid .img-grid-cell').length,
  charts: window.Chart ? [...c.querySelectorAll('canvas')].filter((x) => window.Chart.getChart(x)).length : 0,
})).sort((a, b) => (a.module < b.module ? -1 : 1))"""

# Whether Chart.js has really drawn on a canvas: its chart object, and pixels. Without window.Chart, nothing.
CHARTS_JS = """(selector) => {
  if (!window.Chart) return { chartGlobal: false, drawn: [] };
  const drawn = [...document.querySelectorAll(selector)].map((c) => {
    const chart = window.Chart.getChart(c);
    if (!chart || !c.width || !c.height) return null;
    const px = c.getContext('2d').getImageData(0, 0, c.width, c.height).data;
    let ink = 0;
    for (let i = 3; i < px.length; i += 4) if (px[i]) ink++;
    return { type: chart.config.type, points: chart.data.datasets.map((d) => d.data.length), ink };
  }).filter(Boolean);
  return { chartGlobal: true, drawn };
}"""

INK_JS = """(selector) => {
  const c = document.querySelector(selector);
  if (!c || !c.width || !c.height) return 0;
  const px = c.getContext('2d').getImageData(0, 0, c.width, c.height).data;
  let ink = 0;
  for (let i = 3; i < px.length; i += 4) if (px[i]) ink++;
  return ink;
}"""

STUB_SKY_JS = """async () => {
  const m = await import('/js/sky-screen.js');
  const props = {
    'x/location': { elements: { lat: { value: 48.5 }, lon: { value: 2.3 }, alt: { value: 90 } } },
    'x/mountposition': { elements: { RA: { value: 5.5 }, DEC: { value: 22.0 } } },
  };
  const client = {
    topics: { property: (a, b) => a + '/' + b },
    subscribe: (topic, fn) => { fn(props[topic]); return () => {}; },
  };
  const sky = m.buildSkyDome(client, 'x', () => {}, () => new Date(), () => {});
  const out = { ra: sky.engine.mountRaDeg, dec: sky.engine.mountDecDeg, lat: sky.engine.observer && sky.engine.observer.latitude,
                canvas: !!document.querySelector('#sky-canvas') };
  sky.dispose();
  return out;
}"""

NATIVE_BRIDGE_JS = """
window.__zeroconfCalls = [];
window.androidBridge = { postMessage() {} };
window.Capacitor = {
  PluginHeaders: [{ name: 'ZeroConf', methods: [{ name: 'watch', rtype: 'callback' }, { name: 'close', rtype: 'promise' }] }],
  nativeCallback(plugin, method, options, callback) {
    window.__zeroconfCalls.push(plugin + '.' + method + ' ' + JSON.stringify(options));
    setTimeout(() => {
      callback({ action: 'added', service: { name: 'ostpi' } });
      callback({ action: 'resolved', service: { name: 'ostpi', hostname: 'ostpi.local.', port: 9624 } });
    }, 50);
    return 'call-1';
  },
  nativePromise(plugin, method) {
    window.__zeroconfCalls.push(plugin + '.' + method);
    return Promise.resolve({});
  },
};
"""


class Session:
    """One browser context with one page: its requests, its errors, its WebSocket (real, ostserver's, with
    frames added on top of it when `inject` is called)."""

    def __init__(self, proof, last_view="__controller", storage=None, init_script=None):
        self.proof = proof
        self.context = proof.browser.new_context(viewport=VIEWPORT, ignore_https_errors=True)
        self.page = self.context.new_page()
        self.requests = []
        self.errors = []
        self.dump = None
        self.socket = None
        self.inflight = 0
        self.page.on("request", self._on_request)
        self.page.on("requestfinished", self._on_finished)
        self.page.on("requestfailed", self._on_finished)
        self.page.on("pageerror", lambda e: self.errors.append(f"pageerror: {e}"))
        storage = dict(storage or {})
        if last_view:
            storage.setdefault("ostcore-ui3.lastview", last_view)
        self.page.add_init_script("""(() => {
          window.__rejections = [];
          window.addEventListener('unhandledrejection', (e) => window.__rejections.push(String(e.reason)));
          // Written on the first load of this context only, as a browser that remembers would have them.
          if (!sessionStorage.getItem('__seeded')) {
            sessionStorage.setItem('__seeded', '1');
            const items = %s;
            for (const k of Object.keys(items)) localStorage.setItem(k, items[k]);
          }
        })();""" % json.dumps(storage))
        if init_script:
            self.page.add_init_script(init_script)
        self.page.route_web_socket(re.compile(r".*:%d.*" % WS_PORT), self._on_socket)
        # No service of the outside world in this proof: a request elsewhere fails, and fails the proof.
        self.foreign = []
        self.context.route(re.compile(r"^https?://(?!127\.0\.0\.1)"), self._foreign_request)

    def _foreign_request(self, route):
        url = route.request.url
        self.foreign.append(url)
        if "/AladinLiteLogger/" in url:
            route.fulfill(status=204)  # its telemetry at start: what it answers, nothing is read of it
        elif "/MocServer/query" in url:
            # Aladin Lite asks the CDS's registry where a survey is, its own survey among them, whatever the
            # site proxies: here, the record of a survey behind the site's /hips-proxy/.
            route.fulfill(json=[{"ID": "CDS/P/DSS2/color", "obs_title": "DSS colored (the proof's)", "hips_order": "9",
                                 "hips_tile_width": "512", "hips_tile_format": "jpeg", "hips_frame": "equatorial",
                                 "dataproduct_type": "image", "hips_service_url": BASE + "/hips-proxy/dss2color"}])
        else:
            route.abort()

    def _on_finished(self, request):
        self.inflight -= 1

    def _on_request(self, request):
        self.inflight += 1
        url = request.url
        if url.startswith(BASE):
            self.requests.append(url[len(BASE):].lstrip("/").split("?")[0])

    def _on_socket(self, ws):
        server = ws.connect_to_server()
        self.socket = ws

        def from_server(message):
            if isinstance(message, str) and message.startswith('{"d"') or (isinstance(message, str) and '"grant-client"' in message[:300]):
                try:
                    self.dump = json.loads(message)["d"]
                except (ValueError, KeyError):
                    pass
            ws.send(message)
        server.on_message(from_server)
        ws.on_message(lambda message: server.send(message))

    def open(self, wait_connected=True):
        self.page.goto(BASE + "/", wait_until="load")
        if wait_connected:
            self.page.wait_for_selector("#conn-toggle.status-connected", timeout=30000)
            self.wait(lambda: self.dump is not None, 30, "no full dump received from ostserver")
        return self

    def wait(self, predicate, seconds, text):
        deadline = time.monotonic() + seconds
        while time.monotonic() < deadline:
            if predicate():
                return
            self.page.wait_for_timeout(100)
        raise Failed(text)

    def modules(self):
        return {name: m["infos"] for name, m in (self.dump.get("m") or self.dump.get("modules")).items()}

    def module_of(self, template):
        # BlindPec shares the guider's screen: the proof's guider is the Guider.
        for name, infos in sorted(self.modules().items(), key=lambda item: "lindpec" in item[0].lower()):
            if infos.get("template") == template:
                return name
        raise Failed(f"no module of template {template} in ostserver's dump: {sorted(i.get('template', '') for i in self.modules().values())}")

    def click_module(self, name):
        label = self.modules()[name]
        label = label.get("modulelabel") or label.get("label") or name
        self.page.click(f'#modbar button[title="{label}"]')

    def settled(self, seconds=20, quiet=1.5):
        """The screen's signature, once it no longer moves."""
        deadline = time.monotonic() + seconds
        last, since = None, time.monotonic()
        while time.monotonic() < deadline:
            current = self.page.evaluate(SIGNATURE_JS)
            if current != last or self.inflight > 0:
                last, since = current, time.monotonic()
            elif time.monotonic() - since >= quiet:
                return current
            self.page.wait_for_timeout(100)
        return last

    def show_panel(self, panel):
        """Its quicknav button, if the panel is hidden: a module's first opening shows them all."""
        if self.page.evaluate("(id) => document.querySelector(`.panel-float[data-panel=\"${id}\"]`).classList.contains('collapsed')", panel):
            self.page.click(f'#quicknav-nav [data-panel-id="{panel}"]')

    def inject(self, module, prop, headers, grid, extra=None):
        """A grid's values, on top of the real socket, as the server sends them (`ap`): the module's own
        property from the dump, its rows replaced."""
        body = (self.dump.get("m") or self.dump.get("modules"))[module]
        raw = dict((body.get("p") or body.get("properties") or {}).get(prop, {}))
        raw.update(hasGrid=True, gridheaders=headers, grid=grid)
        raw.update(extra or {})
        self.socket.send(json.dumps({"ap": {module: {"p": {prop: raw}}}}))

    def rejections(self):
        return self.page.evaluate("() => window.__rejections")

    def close(self):
        self.context.close()


class Tiles:
    """The CDS, for the proof: a local TLS server nginx reaches under the name it proxies to."""

    def __init__(self, work, jpeg):
        self.hits = []
        tiles = self

        class Handler(http.server.BaseHTTPRequestHandler):
            def do_GET(self):
                tiles.hits.append(self.path)
                if self.path.endswith(("/Moc.fits", "/Allsky.jpg", "/Allsky.png")):
                    # A survey may have neither (Aladin asks, and does without): its tiles are what is simulated.
                    self.send_error(404)
                    return
                if self.path.endswith("/properties"):
                    body = ("creator_did = ivo://CDS/P/DSS2/color\nobs_title = DSS colored\nhips_frame = equatorial\n"
                            "hips_order = 9\nhips_tile_width = 512\nhips_tile_format = jpeg\nhips_version = 1.4\n"
                            "dataproduct_type = image\n").encode()
                    kind = "text/plain"
                elif self.path.endswith(".json"):
                    body, kind = json.dumps({"proof": "x" * 4096}).encode(), "application/json"
                else:
                    body, kind = jpeg, "image/jpeg"
                self.send_response(200)
                self.send_header("Content-Type", kind)
                self.send_header("Content-Length", str(len(body)))
                self.end_headers()
                self.wfile.write(body)

            def log_message(self, *args):
                pass

        cert = os.path.join(work, "tiles.pem")
        subprocess.run(["openssl", "req", "-x509", "-newkey", "rsa:2048", "-nodes", "-keyout", cert, "-out", cert,
                        "-days", "2", "-subj", "/CN=alasky.cds.unistra.fr"], check=True, capture_output=True)
        self.server = http.server.ThreadingHTTPServer(("127.0.0.1", 443), Handler)
        context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
        context.load_cert_chain(cert)
        self.server.socket = context.wrap_socket(self.server.socket, server_side=True)
        threading.Thread(target=self.server.serve_forever, daemon=True).start()


class RealServers:
    """nginx on the site postinst writes, ostserver through the bench's own machinery."""

    def __init__(self, args):
        sys.path.insert(0, args.bench)
        import ost_bench
        import ost_client
        self.ost_client = ost_client
        self.bench = ost_bench.Bench(argparse.Namespace(build=args.build, work=os.path.join(args.work, "runs"), bench=args.bench))
        self.media = "/var/lib/osterix/media"
        self.www = "/var/www/pilost"
        self.current = None
        os.makedirs(self.media, exist_ok=True)
        os.makedirs(self.bench.work, exist_ok=True)
        self.bench.seed()

    def install_site(self, postinst):
        """The heredoc of `postinst` that writes $NGINX_SITE, as it installs it, and nothing else of it."""
        with open(postinst) as f:
            text = f.read()
        m = re.search(r'cat > "\$\{NGINX_SITE\}" << \'EOF\'\n(.*?)\nEOF\n', text, re.S)
        check(m, f"no nginx site in {postinst}")
        for d in ("/etc/nginx/sites-available", "/etc/nginx/sites-enabled", "/var/cache/nginx/hips"):
            os.makedirs(d, exist_ok=True)
        with open("/etc/nginx/sites-available/pilost", "w") as f:
            f.write(m.group(1) + "\n")
        for name in ("default", "pilost"):
            try:
                os.unlink(f"/etc/nginx/sites-enabled/{name}")
            except FileNotFoundError:
                pass
        os.symlink("/etc/nginx/sites-available/pilost", "/etc/nginx/sites-enabled/pilost")
        subprocess.run(["nginx", "-t"], check=True, capture_output=True)
        running = subprocess.run(["pgrep", "-x", "nginx"], capture_output=True).returncode == 0
        subprocess.run(["nginx", "-s", "reload"] if running else ["nginx"], check=True)
        time.sleep(0.5)

    def serve_tree(self, tree):
        """The tree given, at the site's root."""
        if os.path.islink(self.www):
            os.unlink(self.www)
        elif os.path.exists(self.www):
            shutil.rmtree(self.www)
        os.makedirs(os.path.dirname(self.www), exist_ok=True)
        os.symlink(tree, self.www)

    def use(self, configuration, expect=None):
        if self.current == configuration:
            return
        self.bench.teardown()
        self.bench.fresh_run(f"front-{configuration}")
        self.bench.start_ostserver(configuration, "front", webroot=self.media)
        deadline = time.monotonic() + 90
        while time.monotonic() < deadline:
            try:
                socket.create_connection(("127.0.0.1", WS_PORT), 1).close()
                break
            except OSError:
                time.sleep(0.5)
        else:
            raise Failed(f"ostserver on {configuration}: no port {WS_PORT}")
        # The modules' workers come up one by one: the proof starts once the dump holds them all.
        wanted = expect or 0
        while time.monotonic() < deadline:
            try:
                ost = self.ost_client.Ost(log=lambda text: None)
                names = ost.dump(5.0)
                ost.close()
                if names is not None and len(names) >= wanted:
                    break
            except OSError:
                pass
            time.sleep(1)
        time.sleep(5)
        self.current = configuration

    def shoot(self, module):
        ost = self.ost_client.Ost(timeout=5.0, log=lambda text: None)
        try:
            ost.dump(10.0)
            url, why = ost.shoot(module, 60)
            check(url, f"the shot of {module}: {why}")
        finally:
            ost.close()

    def stop(self):
        self.bench.teardown()
        self.current = None


class Proof:
    def __init__(self, args, servers, tree):
        self.args = args
        self.servers = servers
        self.tree = tree
        self.baseline = None
        self.results = {}
        self.record = {"screens": {}, "home": None}
        self.recording = False  # the screens before the lot: their signatures, not yet the lot's checks
        self.browser = None

    # ---- criterion 1 ------------------------------------------------------------------------

    def criterion_1(self):
        """The first page asks for no screen, no sky, no Chart.js, no Capacitor."""
        self.servers.use("m6-core")
        s = Session(self, last_view="__home").open()
        s.page.wait_for_selector(".home-grid", timeout=30000)
        s.page.wait_for_timeout(1500)
        asked = sorted(set(s.requests))
        wrong = [r for r in asked if NOT_ON_FIRST_PAGE.match(r)]
        check(not wrong, f"critère 1: the first page asks for {wrong}")
        check("js/templates/index.js" in asked, f"critère 1: the registry was not asked for: {asked}")
        check(not s.errors and not s.rejections(), f"critère 1: errors {s.errors} {s.rejections()}")
        templates = [r for r in asked if r.startswith("js/templates/")]
        say(f"critère 1: {len(asked)} files, of templates/ only {templates}")
        s.close()
        return {"asked": asked}

    # ---- criterion 2 ------------------------------------------------------------------------

    def criterion_2(self):
        """Each of the twelve screens arrives at its first opening, once, and is the screen it was."""
        self.servers.use("m6-all", expect=15)
        seen = {}
        for template, path in TEMPLATES.items():
            s = Session(self).open()
            module = s.module_of(template)
            s.page.wait_for_timeout(300)
            if not self.recording:
                check(path not in s.requests, f"critère 2: {path} asked for before {module} is opened: {s.requests}")
            before = len(s.requests)
            s.click_module(module)
            sig = s.settled()
            asked = s.requests[before:]
            self.record["screens"][template] = sig
            if not self.recording:
                check(asked.count(path) == 1, f"critère 2: {path} asked for {asked.count(path)} times at {module}'s opening: {asked}")
            check(not sig["notice"], f"critère 2: {module} shows the failure notice")
            # Back to the controller and in again: nothing asked for a second time.
            s.page.click("#conn-toggle")
            s.page.wait_for_timeout(300)
            again = len(s.requests)
            s.click_module(module)
            s.settled()
            code = [r for r in s.requests[again:] if r.endswith(".js")]
            check(not code, f"critère 2: {module} opened again asks for {code}")
            check(not s.errors and not s.rejections(), f"critère 2: {module}: errors {s.errors} {s.rejections()}")
            self.compare("critère 2", template, sig)
            seen[template] = {"asked": len(asked), "panels": len(sig["panels"]), "docked": sig["docked"]}
            s.close()
        check(seen["indipanel"]["docked"], "critère 2: indipanel is not docked (its DOCKED export)")
        return seen

    def compare(self, criterion, template, sig):
        if not self.baseline:
            return
        base = self.baseline["screens"].get(template)
        check(base, f"{criterion}: no baseline for {template}")
        for key in ("quicknav", "docked", "dockedContent", "quicknavShown", "hideAllShown", "reorganizeShown", "sky"):
            now, was = sig[key], base[key]
            if key == "quicknav" and template == "indipanel":
                # One button per INDI device, in the order the drivers answered: not the screen's, nor stable.
                now, was = sorted(now), sorted(was)
            check(now == was, f"{criterion}: {template}, {key}: {now} now, {was} before the lot")
        ids = lambda x: {p["id"]: p for p in x["panels"]}
        now, was = ids(sig), ids(base)
        check(set(now) == set(was), f"{criterion}: {template}, panels {sorted(now)} now, {sorted(was)} before the lot")
        for pid, p in now.items():
            q = was[pid]
            for key in ("title", "collapsed", "left", "width"):
                check(p[key] == q[key], f"{criterion}: {template}, panel {pid}, {key}: {p[key]} now, {q[key]} before the lot")
            # Its height depends on the values a panel holds at that instant, and the layout stacks on heights.
            check(abs(p["top"] - q["top"]) <= 80, f"{criterion}: {template}, panel {pid}, top: {p['top']} now, {q['top']} before the lot")

    # ---- criterion 3 ------------------------------------------------------------------------

    def criterion_3(self):
        """No screen, or a screen switched off: the generic renderer, nothing asked for."""
        self.servers.use("m6-all", expect=15)
        out = {}
        s = Session(self).open()
        meteo = next((n for n, i in s.modules().items() if i.get("template") not in TEMPLATES and "eteo" in n), None)
        check(meteo, f"critère 3: no meteo module without a screen: {s.modules()}")
        before = len(s.requests)
        s.click_module(meteo)
        sig = s.settled()
        asked = [r for r in s.requests[before:] if r.endswith(".js")]
        check(not asked, f"critère 3: meteo asks for {asked}")
        check(sig["panels"] and not sig["notice"], f"critère 3: meteo's generic view: {sig}")
        out["meteo"] = {"panels": len(sig["panels"])}
        focus = s.module_of("focus")
        s.close()
        s = Session(self, storage={"ostcore-ui3.disableTemplates": json.dumps([focus])}).open()
        before = len(s.requests)
        s.click_module(focus)
        sig = s.settled()
        asked = [r for r in s.requests[before:] if r.endswith(".js")]
        check(not asked, f"critère 3: focus with its screen switched off asks for {asked}")
        check(sig["panels"] and not sig["notice"], f"critère 3: focus's generic view: {sig}")
        out["focus off"] = {"panels": len(sig["panels"])}
        # The module's own switch: off, the screen is asked for at once and shows; on again, nothing asked for.
        s.page.click("#params-toggle")
        box = s.page.wait_for_selector(".profile-bar-dev-toggle input")
        check(box.is_checked(), "critère 3: the module's switch does not say its screen is off")
        before = len(s.requests)
        box.click()
        s.wait(lambda: "js/templates/focus.js" in s.requests[before:], 20, "critère 3: the switch released, focus.js is not asked for")
        bespoke = s.settled()
        check(not bespoke["notice"] and bespoke["quicknav"] != sig["quicknav"],
              f"critère 3: the switch released, the screen is not focus's: {bespoke['quicknav']}")
        check(not s.errors and not s.rejections(), f"critère 3: errors {s.errors} {s.rejections()}")
        s.close()
        return out

    # ---- criterion 4 ------------------------------------------------------------------------

    def criterion_4(self):
        """A module chosen while another's screen is on its way: only the last one shows."""
        self.servers.use("m6-all", expect=15)
        s = Session(self).open()
        navigator, inspector, guider = s.module_of("navigator"), s.module_of("inspector"), s.module_of("guider")
        held = []
        s.page.route("**/js/templates/navigator.js", lambda route: held.append(route))
        s.page.route("**/js/templates/guider.js", lambda route: held.append(route))
        s.click_module(navigator)
        s.wait(lambda: len(held) == 1, 10, "critère 4: navigator.js was not asked for")
        s.click_module(guider)
        s.wait(lambda: len(held) == 2, 10, "critère 4: guider.js was not asked for")
        s.click_module(inspector)
        sig = s.settled()
        check(sig["panels"], "critère 4: the inspector's panels are not there")
        expected = sorted(p["id"] for p in sig["panels"])
        # A mark on the panels the view has: a render of that view, however the same, makes new ones.
        s.page.evaluate("() => { for (const p of document.querySelectorAll('#panel-layer .panel-float')) p.__kept = true; }")
        # The two arrive after, in the worse order: neither may show anything.
        for route in reversed(held):
            route.continue_()
            s.page.wait_for_timeout(1500)
        after = s.settled()
        check(sorted(p["id"] for p in after["panels"]) == expected,
              f"critère 4: the panels moved when the older screens arrived: {expected}, then {[p['id'] for p in after['panels']]}")
        check(not after["sky"], "critère 4: the navigator's sky came up on the inspector")
        kept = s.page.evaluate("() => [...document.querySelectorAll('#panel-layer .panel-float')].filter((p) => p.dataset.scope !== '__app').every((p) => p.__kept)")
        check(kept, "critère 4: an older screen built the inspector's view again")
        active = s.page.evaluate("() => document.querySelector('#modbar .mod-btn.active').title")
        check(active == (s.modules()[inspector].get("modulelabel") or s.modules()[inspector].get("label")),
              f"critère 4: the active module is {active}")
        check(not s.errors and not s.rejections(), f"critère 4: errors {s.errors} {s.rejections()}")
        # The last one chosen is the one still on its way: it does show when it arrives.
        s.close()
        s = Session(self).open()
        held = []
        s.page.route("**/js/templates/navigator.js", lambda route: held.append(route))
        s.click_module(s.module_of("inspector"))
        s.settled()
        s.click_module(navigator)
        s.wait(lambda: len(held) == 1, 10, "critère 4: navigator.js was not asked for")
        s.page.wait_for_timeout(300)
        waiting = s.page.evaluate(SIGNATURE_JS)
        check(not waiting["panels"], f"critère 4: the inspector's panels stay while the navigator loads: {waiting['panels']}")
        held[0].continue_()
        s.page.wait_for_selector("#sky-canvas", timeout=30000)
        check(not s.errors and not s.rejections(), f"critère 4: errors {s.errors} {s.rejections()}")
        s.close()
        return {"panels": expected}

    # ---- criterion 5 ------------------------------------------------------------------------

    def break_file(self, relative):
        path = os.path.join(self.tree, relative)
        os.rename(path, path + ".away")
        return lambda: os.rename(path + ".away", path)

    def one_failure(self, relative, template):
        restore = self.break_file(relative)
        s = None
        try:
            s = Session(self).open()
            module = s.module_of(template)
            s.click_module(module)
            s.page.wait_for_selector("#screen-failed-notice", state="visible", timeout=30000)
            sig = s.settled()
            check(sig["panels"], f"critère 5: {relative} missing: no generic panels for {module}")
            text = s.page.inner_text("#screen-failed-notice")
            check(template in text and "reload" in text.lower(), f"critère 5: the message does not say it: {text!r}")
            check(not s.errors and not s.rejections(), f"critère 5: {relative} missing: errors {s.errors} {s.rejections()}")
            # Still missing: opening it again fails again, with the message again, no exception.
            s.page.click("#conn-toggle")
            s.page.wait_for_timeout(200)
            s.click_module(module)
            s.page.wait_for_selector("#screen-failed-notice", state="visible", timeout=30000)
            restore()
            restore = None
            # Served again: the next opening, if the browser allows it...
            s.page.click("#conn-toggle")
            s.page.wait_for_timeout(200)
            s.click_module(module)
            s.page.wait_for_timeout(1500)
            back_in_page = s.settled()
            next_opening = not back_in_page["notice"]
            if not next_opening:
                # ...else by reloading, as the message says.
                s.page.click("#screen-failed-notice button")
                s.page.wait_for_load_state("load")
                s.page.wait_for_selector("#conn-toggle.status-connected", timeout=30000)
                s.page.wait_for_timeout(500)
                s.dump = s.dump
                try:
                    s.page.wait_for_selector('#modbar .mod-btn.active', timeout=10000)
                except Exception:
                    pass
                back = s.settled()
                check(not back["notice"], f"critère 5: {relative} served again, the screen does not come back after a reload")
            check(not s.errors and not s.rejections(), f"critère 5: {relative} back: errors {s.errors} {s.rejections()}")
            say(f"critère 5: {relative} with {template}: generic view with its message; served again, back "
                f"{'at the next opening' if next_opening else 'by reloading the page'}")
            return "next opening" if next_opening else "reload"
        finally:
            if restore:
                restore()
            if s:
                s.close()

    def criterion_5(self):
        """A screen that does not load shows, and comes back; a shared dependency too."""
        self.servers.use("m6-all", expect=15)
        out = {}
        out["guider.js"] = self.one_failure("js/templates/guider.js", "guider")
        out["scaffold.js (inspector)"] = self.one_failure("js/templates/scaffold.js", "inspector")
        out["chart.min.js (focus)"] = self.one_failure("lib/chart.min.js", "focus")
        return out

    # ---- criterion 6 ------------------------------------------------------------------------

    def feed_charts(self, s):
        """The grids of the four charts, on top of the real socket."""
        focus, guider, monitor = s.module_of("focus"), s.module_of("guider"), s.module_of("monitor")
        s.inject(focus, "values", ["focpos", "loopHFRavg", "imgHFRdev", "fitk0", "fitk1", "fitk2"],
                 [[1000 + 100 * i, 2 + (i - 4) ** 2 * 0.1, 0.1, 3.6, -0.008, 0.00001] for i in range(9)])
        now = int(time.time() * 1000)
        s.inject(guider, "guiding", ["time", "RA", "DE", "pRA", "pDE", "RMS", "SNR"],
                 [[now + i * 1000, 0.3 * (i % 3), -0.2 * (i % 2), 10, -10, 0.4, 30 + i] for i in range(12)])
        s.inject(guider, "drift", ["time", "RA", "DE"], [[now + i * 1000, 0.1 * i, -0.1 * i] for i in range(12)])
        at = lambda i: {"year": 2026, "month": 11, "day": 6, "hh": 22, "mm": i, "ss": 0, "ms": 0}
        s.inject(monitor, "events", ["ts", "key", "val_num1", "val_num5"],
                 [[at(i), key, 1.0 + i * 0.1, 0.1] for i, key in enumerate(("guideRMS", "guideSNR", "imagehfr", "focusdone") * 4)])

    def criterion_6(self):
        """The home keeps its cards, and asks for no screen for a module not loaded."""
        self.servers.use("m6-all", expect=15)
        s = Session(self, last_view="__home").open()
        s.page.wait_for_selector(".home-grid", timeout=30000)
        s.page.wait_for_timeout(3000)
        self.feed_charts(s)
        s.page.wait_for_timeout(2000)
        cards = s.page.evaluate(HOME_JS)
        by = {c["module"]: c for c in cards}
        focus, guider, inspector, monitor, sequencer = (s.module_of(t) for t in ("focus", "guider", "inspector", "monitor", "sequencer"))
        check(by[focus]["columns"] == 2 and by[focus]["charts"] == 1, f"critère 6: focus's card: {by[focus]}")
        check(by[guider]["columns"] == 3 and by[guider]["charts"] == 2, f"critère 6: guider's card: {by[guider]}")
        check(by[inspector]["images"] >= 1, f"critère 6: inspector's card: {by[inspector]}")
        check(by[monitor]["charts"] == 1, f"critère 6: monitor's card: {by[monitor]}")
        check(s.page.query_selector(f'.home-card[data-module-name="{sequencer}"] .home-ring-row'), "critère 6: sequencer's card has no ring row")
        check(not s.errors and not s.rejections(), f"critère 6: errors {s.errors} {s.rejections()}")
        self.record["home"] = cards
        if self.baseline:
            check(cards == self.baseline["home"], f"critère 6: the cards {cards} now, {self.baseline['home']} before the lot")
        s.close()
        if self.recording:
            return {"cards": cards}
        # A card whose screen fails stays a card, no exception.
        restore = self.break_file("js/templates/guider.js")
        try:
            s = Session(self, last_view="__home").open()
            s.page.wait_for_selector(".home-grid", timeout=30000)
            s.page.wait_for_timeout(2000)
            check(s.page.query_selector(f'.home-card[data-module-name="{guider}"]'), "critère 6: guider's card is gone with its screen")
            check(not s.errors and not s.rejections(), f"critère 6: guider.js missing: errors {s.errors} {s.rejections()}")
            s.close()
        finally:
            restore()
        # A module of another kind only: none of the four screens.
        self.servers.use("m6-navigator", expect=1)
        s = Session(self, last_view="__home").open()
        s.page.wait_for_selector(".home-card", timeout=30000)
        s.page.wait_for_timeout(1500)
        wrong = [r for r in set(s.requests) if r.startswith("js/templates/") and not r.endswith("/index.js")]
        check(not wrong, f"critère 6: with the navigator alone, the home asks for {wrong}")
        s.close()
        return {"cards": cards}

    # ---- criterion 7 ------------------------------------------------------------------------

    def criterion_7(self):
        """The planetarium, a module of its own, behaving as before: position, search, settings, HiPS."""
        self.servers.use("m6-all", expect=15)
        out = {}
        # Importable without the navigator's screen.
        s = Session(self).open()
        alone = s.page.evaluate(STUB_SKY_JS)
        check(abs(alone["ra"] - 82.5) < 1e-9 and alone["dec"] == 22.0 and alone["canvas"], f"critère 7: the sky alone: {alone}")
        check("js/sky-screen.js" in s.requests and "js/templates/navigator.js" not in s.requests,
              f"critère 7: the sky imported alone asked for {[r for r in s.requests if 'templates/' in r or 'sky' in r]}")
        out["alone"] = alone
        s.close()
        # Asked for when the sky is to be shown, and not before.
        s = Session(self).open()
        navigator = s.module_of("navigator")
        check(not [r for r in s.requests if SKY_FILES.match(r)], f"critère 7: sky files before the navigator: {s.requests}")
        s.click_module(navigator)
        s.page.wait_for_selector("#sky-canvas", timeout=30000)
        s.settled()
        asked = set(s.requests)
        check("js/sky-screen.js" in asked and "lib/astronomy-engine.js" in asked, f"critère 7: {sorted(asked)}")
        check("lib/aladin.js" not in asked, "critère 7: Aladin asked for with the HiPS background off")
        s.wait(lambda: s.page.evaluate(INK_JS, "#sky-canvas") > 1000, 30, "critère 7: the sky is not drawn")
        # Position: ostserver's real mount position reaches the sky, which enables « center on mount ».
        s.wait(lambda: s.page.evaluate("() => { const b = document.querySelector('[data-panel-id=centerOnMount]'); return b && !b.disabled; }"),
               60, "critère 7: the sky has no mount position")
        # Search: the sky's own catalogue answers.
        s.show_panel("search")
        field = s.page.wait_for_selector('[data-panel=search] input.field-input', state="visible")
        field.fill("Vega")
        field.press("Enter")
        s.page.wait_for_selector("[data-panel=search] tr.grid-row", timeout=20000)
        rows = s.page.inner_text("[data-panel=search] tbody")
        check("Vega" in rows, f"critère 7: the search for Vega: {rows!r}")
        press(s.page.locator("[data-panel=search] tr.grid-row").first)
        # Settings: a switch changes the sky and is saved.
        saved = lambda: json.loads(s.page.evaluate("() => localStorage.getItem('ostcore-ui3.navigator.display') || '{}'"))
        box = s.page.locator("[data-panel=settings] label", has_text="Milky Way").locator("input")
        was = box.is_checked()
        press(box)
        s.wait(lambda: saved().get("showMilkyWay") == (not was), 5, f"critère 7: the setting is not saved: {saved()}")
        press(box)
        # HiPS: tiles through the site's /hips-proxy/, simulated behind it.
        before = len(s.requests)
        press(s.page.locator("[data-panel=settings] label", has_text="HiPS").locator("input"))
        s.wait(lambda: "lib/aladin.js" in s.requests[before:], 30, "critère 7: Aladin not asked for")
        s.wait(lambda: any(r.startswith("hips-proxy/dss2color/") and r.endswith((".jpg", ".jpeg", ".png", ".webp"))
                           for r in s.requests[before:]), 60,
               f"critère 7: no tile asked for: {[r for r in s.requests[before:] if 'hips' in r]}")
        s.page.wait_for_timeout(3000)
        check(saved().get("showHips") is True, f"critère 7: the HiPS background rolled itself back: {saved()}")
        check(s.page.query_selector("#bg-layer canvas:not(#sky-canvas)") or s.page.query_selector("#bg-layer .aladin-container"),
              "critère 7: Aladin is not in the background")
        # What the sky asks of the outside world: Aladin Lite's own calls to the CDS, each refused or simulated.
        foreign = sorted({u.split("?")[0] for u in s.foreign})
        unknown = [u for u in foreign if not re.search(r"unistra\.fr/(MocServer/query|cgi/AladinLiteLogger/log\.py|DSS/DSSColor/)", u)]
        check(not unknown, f"critère 7: requests out of the site: {unknown}")
        out["Aladin's own calls out, refused or simulated"] = foreign
        tiles = [r for r in s.requests[before:] if r.startswith("hips-proxy/")]
        out["tiles asked for"] = len(tiles)
        hits = self.servers.tiles_hits()
        if hits is not None:
            check(any(".jpg" in h or ".jpeg" in h for h in hits), f"critère 7: nothing reached the simulated CDS: {hits[:5]}")
            out["tiles behind nginx"] = len(hits)
        check(not s.errors, f"critère 7: errors {s.errors}")
        s.close()
        return out

    # ---- criterion 8 ------------------------------------------------------------------------

    def criterion_8(self):
        """Chart.js and the error bars follow what uses them, and each chart draws."""
        self.servers.use("m6-all", expect=15)
        out = {}
        s = Session(self).open()
        check(not [r for r in s.requests if r in CHART_LIBS], f"critère 8: chart libraries before any chart: {s.requests}")
        # A screen without a chart does not ask for them.
        s.click_module(s.module_of("sequencer"))
        s.settled()
        check(not [r for r in s.requests if r in CHART_LIBS], f"critère 8: the sequencer asks for {[r for r in s.requests if r in CHART_LIBS]}")
        s.close()
        for template, prop_panels, wanted in (("focus", "#panel-layer canvas", "lineWithErrorBars"),
                                              ("guider", "#panel-layer canvas", "line"),
                                              ("monitor", "#panel-layer canvas", "scatter")):
            s = Session(self).open()
            s.click_module(s.module_of(template))
            s.settled()
            for lib in CHART_LIBS:
                check(s.requests.count(lib) == 1, f"critère 8: {template}: {lib} asked for {s.requests.count(lib)} times")
            self.feed_charts(s)
            s.page.wait_for_timeout(2000)
            # A chart in a collapsed panel has no size: every panel of the screen shown.
            s.page.evaluate("""() => { for (const b of document.querySelectorAll('#quicknav-nav [data-panel-id]')) {
                const p = document.querySelector(`.panel-float[data-panel="${b.dataset.panelId}"]`);
                if (p && p.classList.contains('collapsed')) b.click(); } }""")
            s.page.wait_for_timeout(1500)
            charts = s.page.evaluate(CHARTS_JS, prop_panels)
            drawn = [c for c in charts["drawn"] if c["ink"] > 0 and sum(c["points"]) > 0]
            check(any(c["type"] == wanted for c in drawn), f"critère 8: {template}: no {wanted} chart drawn: {charts}")
            out[template] = drawn
            check(not s.errors and not s.rejections(), f"critère 8: {template}: errors {s.errors} {s.rejections()}")
            s.close()
        out["histogram"] = self.histogram_case()
        return out

    def histogram_case(self):
        """imagelayer.js's histogram, reached from the shell: a real shot of the inspector. Twice: as it is, and
        with Chart.js refused, where the same oracle has to find nothing (imagelayer.js used to hide the
        histogram in silence without window.Chart, so that a load error went unseen)."""
        s = Session(self).open()
        inspector = s.module_of("inspector")
        s.click_module(inspector)
        s.settled()
        self.servers.shoot(inspector)
        s.page.wait_for_timeout(1500)
        check(not [r for r in s.requests if r in CHART_LIBS], f"critère 8: Chart.js asked for with the histogram hidden: {s.requests}")
        drawn = self.open_histogram(s)
        check(drawn["chartGlobal"] and drawn["drawn"] and drawn["drawn"][0]["type"] == "bar" and drawn["drawn"][0]["ink"] > 0,
              f"critère 8: the histogram is not drawn: {drawn}")
        check(s.requests.count("lib/chart.min.js") == 1, f"critère 8: Chart.js asked for {s.requests.count('lib/chart.min.js')} times")
        s.close()
        s = Session(self).open()
        s.page.route("**/lib/chart.min.js", lambda route: route.abort())
        s.click_module(inspector)
        s.settled()
        self.servers.shoot(inspector)
        s.page.wait_for_timeout(1500)
        missing = self.open_histogram(s)
        check(not missing["chartGlobal"] and not missing["drawn"], f"critère 8: the oracle draws without window.Chart: {missing}")
        text = s.page.inner_text('.panel-float[data-panel="image-stats"] .gd-chart')
        check("could not be loaded" in text, f"critère 8: Chart.js refused, the histogram says nothing: {text!r}")
        s.close()
        return drawn

    def open_histogram(self, s):
        s.show_panel("image-stats")
        panel = '.panel-float[data-panel="image-stats"]'
        s.page.locator(f"{panel} .tab-btn, {panel} button", has_text="Histogram").first.click()
        s.page.wait_for_timeout(2500)
        return s.page.evaluate(CHARTS_JS, f"{panel} canvas")

    # ---- criterion 9 ------------------------------------------------------------------------

    def criterion_9(self):
        """The catalogue is not asked for again; mw.json only when the Milky Way is shown."""
        self.servers.use("m6-all", expect=15)
        out = {}
        s = Session(self).open()
        navigator, inspector = s.module_of("navigator"), s.module_of("inspector")
        s.click_module(navigator)
        s.page.wait_for_selector("#sky-canvas", timeout=30000)
        s.wait(lambda: "celestial-data/stars.8.json" in s.requests, 30, "critère 9: the default depth is not deep")
        s.wait(lambda: "celestial-data/mw.json" in s.requests, 30, "critère 9: the Milky Way, on by default, is not asked for")
        s.settled()
        first = sorted(r for r in s.requests if r.startswith("celestial-data/"))
        check(len(first) == len(set(first)), f"critère 9: the first sky asks twice: {first}")
        # Closed and opened again at the same depth.
        s.click_module(inspector)
        s.settled()
        mark = len(s.requests)
        s.click_module(navigator)
        s.page.wait_for_selector("#sky-canvas", timeout=30000)
        s.settled()
        again = [r for r in s.requests[mark:] if r.startswith("celestial-data/")]
        check(not again, f"critère 9: the sky opened again asks for {again}")
        s.wait(lambda: s.page.evaluate(INK_JS, "#sky-canvas") > 1000, 20, "critère 9: the sky opened again is not drawn")
        # Another depth: that one only; the first one again: nothing.
        mark = len(s.requests)
        press(s.page.locator('[data-panel=settings] button[title^="Light"]'))
        s.wait(lambda: "celestial-data/stars.6.json" in s.requests[mark:], 30, "critère 9: the light depth is not asked for")
        s.page.wait_for_timeout(1000)
        got = [r for r in s.requests[mark:] if r.startswith("celestial-data/")]
        check(got == ["celestial-data/stars.6.json"], f"critère 9: changing depth asks for {got}")
        mark = len(s.requests)
        press(s.page.locator('[data-panel=settings] button[title^="Deep"]'))
        s.page.wait_for_timeout(1500)
        got = [r for r in s.requests[mark:] if r.startswith("celestial-data/")]
        check(not got, f"critère 9: going back to a depth already loaded asks for {got}")
        check(not s.errors and not s.rejections(), f"critère 9: errors {s.errors} {s.rejections()}")
        out["first sky"] = first
        s.close()
        # The Milky Way off: mw.json waits for the switch.
        s = Session(self, storage={"ostcore-ui3.navigator.display": json.dumps({"showMilkyWay": False})}).open()
        s.click_module(s.module_of("navigator"))
        s.page.wait_for_selector("#sky-canvas", timeout=30000)
        s.wait(lambda: "celestial-data/stars.8.json" in s.requests, 30, "critère 9: no stars")
        s.settled()
        s.page.wait_for_timeout(1500)
        check("celestial-data/mw.json" not in s.requests, "critère 9: mw.json asked for with the Milky Way off")
        press(s.page.locator("[data-panel=settings] label", has_text="Milky Way").locator("input"))
        s.wait(lambda: "celestial-data/mw.json" in s.requests, 30, "critère 9: mw.json not asked for when it is switched on")
        s.close()
        return out

    # ---- criterion 10 -----------------------------------------------------------------------

    def criterion_10(self):
        """The Android app's path stays; a web page has no zeroconf and asks for nothing."""
        self.servers.use("m6-core")
        s = Session(self).open()
        s.page.wait_for_timeout(500)
        check(s.page.evaluate("() => document.querySelector('#discover-row').classList.contains('hidden')"), "critère 10: Discover shown in a web page")
        check(not [r for r in s.requests if "capacitor" in r or r == "js/zeroconf.js"], f"critère 10: {s.requests}")
        web = s.page.evaluate("""async () => {
          const before = performance.getEntriesByType('resource').map((e) => e.name);
          const z = await import('/js/zeroconf.js');
          const available = z.isAvailable();
          const found = await z.discover(10);
          const asked = performance.getEntriesByType('resource').map((e) => e.name).filter((n) => !before.includes(n));
          const core = await import('/lib/capacitor-core.js');
          return { available, found, asked, capacitorSays: core.Capacitor.isNativePlatform() };
        }""")
        check(web["available"] is False and not web["found"], f"critère 10: {web}")
        check(not [a for a in web["asked"] if "capacitor" in a], f"critère 10: isAvailable() and discover() ask for {web['asked']}")
        check(web["capacitorSays"] is False, f"critère 10: Capacitor itself says native: {web}")
        s.close()
        # The app has no page URL to take a host from: it connects to nothing until one is chosen.
        s = Session(self, init_script=NATIVE_BRIDGE_JS).open(wait_connected=False)
        s.page.wait_for_selector("#discover-row:not(.hidden)", timeout=10000)
        check(not [r for r in s.requests if "capacitor" in r], f"critère 10: native page, before Discover: {s.requests}")
        s.page.click("#discover-btn")
        s.page.wait_for_selector("#discover-results button", timeout=20000)
        name = s.page.inner_text("#discover-results button")
        check(name == "ostpi", f"critère 10: discovered {name!r}")
        calls = s.page.evaluate("() => window.__zeroconfCalls")
        check(any(c.startswith("ZeroConf.watch") and "_ostserver_ws._tcp." in c for c in calls) and "ZeroConf.close" in calls,
              f"critère 10: the plugin's calls: {calls}")
        check("lib/capacitor-zeroconf.js" in s.requests and "lib/capacitor-core.js" in s.requests, f"critère 10: {s.requests}")
        agrees = s.page.evaluate("""async () => {
          const core = await import('/lib/capacitor-core.js');
          const platform = await import('/js/zeroconf.js');
          return [core.Capacitor.isNativePlatform(), platform.isAvailable()];
        }""")
        check(agrees == [True, True], f"critère 10: native: Capacitor and isAvailable() say {agrees}")
        s.page.click("#discover-results button")
        host = s.page.input_value("#server-host")
        check(host == "ostpi", f"critère 10: the host field holds {host!r}, the .local stripped")
        check(not s.errors and not s.rejections(), f"critère 10: errors {s.errors} {s.rejections()}")
        s.close()
        return {"discovered": name, "plugin calls": calls}

    # ---- criterion 11 -----------------------------------------------------------------------

    def fetch(self, path, accept_gzip=True):
        c = http.client.HTTPConnection(BASE.split("://")[1], timeout=30)
        c.request("GET", path, headers={"Accept-Encoding": "gzip"} if accept_gzip else {})
        r = c.getresponse()
        body = r.read()
        c.close()
        return r.status, r.getheader("Content-Encoding"), r.getheader("Vary"), body

    def criterion_11(self):
        """nginx, on the site postinst writes, compresses the static text files, and only those."""
        out = {}
        for path in ("/js/app.js", "/css/base.css", "/celestial-data/mw.json", "/index.html"):
            status, encoding, vary, body = self.fetch(path)
            check(status == 200 and encoding == "gzip", f"critère 11: {path}: {status}, Content-Encoding {encoding}")
            with open(os.path.join(self.tree, path.lstrip("/")), "rb") as f:
                raw = f.read()
            check(gzip.decompress(body) == raw, f"critère 11: {path}: what is decompressed is not the file")
            out[path] = [len(raw), len(body)]
            status, encoding, _, plain = self.fetch(path, accept_gzip=False)
            check(encoding is None and plain == raw, f"critère 11: {path} without Accept-Encoding: {encoding}")
        status, encoding, _, _ = self.fetch("/assets/fonts/MaterialSymbolsOutlined-Regular.woff2")
        check(status == 200 and encoding is None, f"critère 11: the font, already compressed: {status} {encoding}")
        # /ostmedia/ and /hips-proxy/ do not change: text files there stay as they are.
        media = os.path.join(self.servers.media, "proof.json")
        with open(media, "w") as f:
            json.dump({"proof": "x" * 4096}, f)
        try:
            status, encoding, _, _ = self.fetch("/ostmedia/proof.json")
            check(status == 200 and encoding is None, f"critère 11: /ostmedia/proof.json: {status}, Content-Encoding {encoding}")
        finally:
            os.unlink(media)
        status, encoding, _, _ = self.fetch("/hips-proxy/dss2color/proof.json")
        check(status == 200 and encoding is None, f"critère 11: /hips-proxy/: {status}, Content-Encoding {encoding}")
        return out

    # ---- criterion 12 -----------------------------------------------------------------------

    def criterion_12(self):
        """M9's first page is what a real page asks for, and what nginx sends compressed."""
        self.servers.use("m6-core")
        from_m9 = self.servers.front_weights(self.tree)
        s = Session(self, last_view="__home").open()
        s.page.wait_for_selector(".home-grid", timeout=30000)
        s.page.wait_for_timeout(1500)
        asked = {r for r in s.requests if r and not r.startswith(("assets/favicon", "hips-proxy"))}
        asked.discard("")
        s.close()
        asked.add("index.html")
        m9_files = set(from_m9["page_files"])
        check(asked == m9_files, f"critère 12: the page asks for {sorted(asked - m9_files)} beyond M9, M9 counts {sorted(m9_files - asked)} it does not ask for")
        sent = 0
        for path in sorted(m9_files):
            _, _, _, body = self.fetch("/" + path)
            sent += len(body)
        computed = from_m9["page_gzip"]
        check(abs(sent - computed) <= computed * 0.03, f"critère 12: nginx sends {sent} bytes of that page, M9 says {computed}")
        return {"page": from_m9["page"], "page_gzip_m9": computed, "page_gzip_nginx": sent, "files": len(m9_files)}

    # ---- the run ---------------------------------------------------------------------------

    def run(self, only):
        failures = []
        with sync_playwright() as p:
            self.browser = p.chromium.launch(args=BROWSER_ARGS)
            say(f"Chromium {self.browser.version}")
            for n in only:
                name = f"criterion_{n}"
                say(f"== critère {n}: {getattr(self, name).__doc__}")
                try:
                    self.results[n] = {"status": "PASS", "saw": getattr(self, name)()}
                    say(f"== critère {n}: PASS")
                except Exception as e:  # a criterion that breaks is a failure, the others still run
                    self.results[n] = {"status": "FAIL", "why": f"{type(e).__name__}: {e}"}
                    failures.append(n)
                    say(f"== critère {n}: FAIL: {e}")
            self.browser.close()
        return failures


# ---- the trees and the whole run -------------------------------------------------------------------


def front_tree(args, work, name, exclude):
    """The front and its site as the series gives them without the patches `exclude`: L15's patches applied
    on the commit before L15 by `git am`, in the index's order; the data, unchanged, linked from the built tree."""
    wt = os.path.join(work, "wt-" + name)
    subprocess.run(["git", "-C", args.src, "worktree", "remove", "--force", wt], capture_output=True)
    subprocess.run(["git", "-C", args.src, "worktree", "add", "-q", "--detach", wt, args.pre_l15], check=True)
    env = dict(os.environ, GIT_COMMITTER_NAME="ost-bench", GIT_COMMITTER_EMAIL="ost-bench@localhost")
    with open(os.path.join(args.series, "index.txt")) as f:
        lines = [line.split() for line in f if line.startswith(("patch L15.", "patch L14."))]
    # L14 is built on L15: it goes with the tree only when no patch of L15 is taken out.
    l15_out = any(patch.startswith("L15.") for patch in exclude)
    for line in lines:
        if line[1] not in exclude and not (line[1].startswith("L14.") and l15_out):
            subprocess.run(["git", "-C", wt, "-c", "am.threeWay=false", "am", "--quiet", os.path.join(args.series, line[4])], check=True, env=env)
    tree = os.path.join(work, "www-" + name)
    shutil.rmtree(tree, ignore_errors=True)
    os.makedirs(tree)
    built = os.path.join(args.build, "front-www")
    for item in ("index.html", "js", "css"):
        source = os.path.join(wt, "front", item)
        (shutil.copytree if os.path.isdir(source) else shutil.copy)(source, os.path.join(tree, item))
    # Copied, not linked: lib/ for the proof that takes a file away; the data, 22 MB, linked.
    for item in ("core", "lib", "assets"):
        shutil.copytree(os.path.join(wt, "front", item), os.path.join(tree, item))
    os.symlink(os.path.join(built, "celestial-data"), os.path.join(tree, "celestial-data"))
    return tree, os.path.join(wt, "cmake/cpack/complete/postinst")


def run_all(args, servers):
    os.makedirs(args.work, exist_ok=True)
    verdict = 0
    report = {}
    # The screens before the lot: the baseline the criteria compare with.
    tree, postinst = front_tree(args, args.work, "before", {"L15.1", "L15.2", "L15.3", "L15.4", "L15.5", "L15.6", "L15.7"})
    servers.install_site(postinst)
    servers.serve_tree(tree)
    say("==== the screens before the lot, for the baseline")
    before = Proof(args, servers, tree)
    before.recording = True
    failures = before.run([2, 6])
    report["before"] = before.results
    if failures:
        say(f"the baseline itself fails on {failures}: nothing to compare with")
        verdict = 1

    # The whole lot.
    tree, postinst = front_tree(args, args.work, "after", set())
    built = os.path.join(args.build, "front-www")
    for item in ("index.html", "js", "css", "core", "lib", "assets"):
        same = subprocess.run(["diff", "-r", os.path.join(tree, item), os.path.join(built, item)], capture_output=True, text=True)
        if same.returncode:
            say(f"the tree proved is not the tree the package installs, {item}: {same.stdout[:500]}")
            verdict = 1
    report["M9"] = {"before": servers.front_weights(before.tree), "after": servers.front_weights(tree)}
    say(f"M9 by the browser's trees: the page {report['M9']['before']['page']} bytes before the lot, "
        f"{report['M9']['after']['page']} after; after gzip, {report['M9']['before']['page_gzip']} and "
        f"{report['M9']['after']['page_gzip']}")
    servers.install_site(postinst)
    servers.serve_tree(tree)
    say("==== the lot, its twelve browser criteria")
    proof = Proof(args, servers, tree)
    proof.baseline = before.record
    failures = proof.run(args.only or list(range(1, 13)))
    report["after"] = proof.results
    if failures:
        verdict = 1

    # Each patch taken out (with what depends on it): the criteria it holds turn red.
    reds = {
        "L15.1": ({"L15.1", "L15.6"}, [2]),
        "L15.2": ({"L15.2"}, [7]),
        "L15.3": ({"L15.3"}, [8]),
        "L15.4": ({"L15.4"}, [9]),
        "L15.5": ({"L15.5"}, [11]),
        "L15.6": ({"L15.6"}, [1]),
        "L15.7": ({"L15.7"}, [10]),
    }
    report["reds"] = {}
    # A line of the lot broken, where no patch out says it: the criteria that hold it turn red too.
    broken = {
        "the render's token": ("js/app.js", "if (token === contentToken) renderContentNow();", "renderContentNow();", [4]),
        "the module's switch": ("js/app.js", "isModule && !getDisableTemplates(activeView) && mod", "isModule && mod", [3]),
        "the failure's notice": ("js/app.js", "const notice = failed ? showScreenFailedNotice(wanted) : null;", "const notice = null;", [5]),
        "a card's columns": ("js/views.js", "{ focus: 2, guider: 3 }", "{ focus: 2, guider: 2 }", [6]),
        "a file M9 does not count": ("js/views.js", 'import { templates } from "./templates/index.js";',
                                     'import { templates } from "./templates/index.js";\nimport("./templates/polar.js");', [12]),
    }
    for line, (relative, old, new, criteria) in broken.items():
        tree, postinst = front_tree(args, args.work, "broken", set())
        path = os.path.join(tree, relative)
        with open(path, encoding="utf-8") as f:
            text = f.read()
        if text.count(old) != 1:
            say(f"RED NOT SEEN: {line}: {old!r} is not once in {relative}")
            verdict = 1
            continue
        with open(path, "w", encoding="utf-8") as f:
            f.write(text.replace(old, new))
        servers.install_site(postinst)
        servers.serve_tree(tree)
        say(f"==== {line} broken: criteria {criteria} have to fail")
        p = Proof(args, servers, tree)
        p.baseline = before.record
        failed = p.run(criteria)
        report["reds"][line + " broken"] = p.results
        if set(failed) != set(criteria):
            say(f"RED NOT SEEN: {line} broken, criteria {criteria}, failed {failed}")
            verdict = 1
    for patch, (exclude, criteria) in reds.items():
        name = "no-" + patch.replace(".", "")
        tree, postinst = front_tree(args, args.work, name, exclude)
        servers.install_site(postinst)
        servers.serve_tree(tree)
        say(f"==== {patch} taken out: criteria {criteria} have to fail")
        p = Proof(args, servers, tree)
        p.baseline = before.record
        failed = p.run(criteria)
        report["reds"][patch + " taken out"] = p.results
        if set(failed) != set(criteria):
            say(f"RED NOT SEEN: {patch} taken out, criteria {criteria}, failed {failed}")
            verdict = 1
    servers.stop()
    # All of it in a file, the essentials last: a log is read from its end.
    observed = os.path.join(args.work, "observed.json")
    with open(observed, "w") as f:
        json.dump(report, f, indent=1, sort_keys=True, default=str)
    say(f"what was observed is in {observed}")
    say("== M9, before and after the lot (bytes, after gzip):")
    for name in ("before", "after"):
        weights = report["M9"][name]
        for post, got in weights["posts"].items():
            say(f"  {name:6} {post:11} {got['files']:3} file(s) {got['bytes']:>9} {got['gzip']:>9}")
        say(f"  {name:6} the page            {weights['page']:>9} {weights['page_gzip']:>9}")
    for screen, got in report["M9"]["after"]["screens"].items():
        say(f"  after  {screen:11} at its opening {got['bytes']:>9} {got['gzip']:>9}  {got['files']}")
    for depth, got in report["M9"]["after"]["sky_data"].items():
        say(f"  after  the sky's data, {depth:5} {got['bytes']:>9} {got['gzip']:>9}")
    say("== the page, file by file (bytes before the lot, after):")
    size = lambda root, path: os.path.getsize(os.path.join(root, path)) if os.path.isfile(os.path.join(root, path)) else 0
    tree_before, tree_after = os.path.join(args.work, "www-before"), os.path.join(args.work, "www-after")
    for path in sorted(set(report["M9"]["before"]["page_files"]) | set(report["M9"]["after"]["page_files"])):
        was = size(tree_before, path) if path in report["M9"]["before"]["page_files"] else 0
        now = size(tree_after, path) if path in report["M9"]["after"]["page_files"] else 0
        if was != now:
            say(f"  {path:42} {was:>8} {now:>8} {now - was:>+8}")
    say("== what each criterion saw:")
    for n, r in sorted(report["after"].items()):
        say(f"  critère {n}: {r['status']}: " + json.dumps(r.get("saw", r.get("why")), default=str)[:1500])
    say("== each patch out, each line broken:")
    for patch, results in report["reds"].items():
        say(f"  {patch}: " + ", ".join(f"critère {n} {r['status']}: {r.get('why', '')[:300]}" for n, r in results.items()))
    say("== the verdicts, by criterion: " + ", ".join(f"{n} {r['status']}" for n, r in sorted(report["after"].items())))
    say("== FRONT PROOF: " + ("FAILED" if verdict else "every criterion holds, every patch out turned its criterion red"))
    return verdict


class Harness(RealServers):
    def __init__(self, args):
        super().__init__(args)
        self.args = args
        self.tiles = None

    def start_tiles(self, browser_jpeg):
        with open("/etc/hosts", "a") as f:
            f.write("\n127.0.0.1 alasky.cds.unistra.fr\n")
        self.tiles = Tiles(self.args.work, browser_jpeg)

    def tiles_hits(self):
        return self.tiles.hits if self.tiles else None

    def front_weights(self, tree):
        import ost_bench
        return ost_bench.front_weights(tree)


def make_jpeg():
    """A tile, drawn by the browser itself: nothing to install for it."""
    with sync_playwright() as p:
        browser = p.chromium.launch(args=BROWSER_ARGS)
        page = browser.new_page()
        data = page.evaluate("""() => {
          const c = document.createElement('canvas'); c.width = c.height = 512;
          const g = c.getContext('2d'); g.fillStyle = '#123'; g.fillRect(0, 0, 512, 512);
          g.fillStyle = '#fc0'; for (let i = 0; i < 200; i++) g.fillRect((i * 97) % 512, (i * 61) % 512, 3, 3);
          return c.toDataURL('image/jpeg', 0.8);
        }""")
        browser.close()
    return base64.b64decode(data.split(",", 1)[1])


def main(servers=None):
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("mode", choices=("all", "prove"))
    parser.add_argument("--build", required=True)
    parser.add_argument("--src", required=True)
    parser.add_argument("--series", required=True)
    parser.add_argument("--bench", required=True)
    parser.add_argument("--work", required=True)
    parser.add_argument("--pre-l15")
    parser.add_argument("--tree")
    parser.add_argument("--baseline")
    parser.add_argument("--only", type=lambda v: [int(x) for x in v.split(",")])
    args = parser.parse_args()
    os.makedirs(args.work, exist_ok=True)
    if not servers:
        servers = Harness(args)
        servers.start_tiles(make_jpeg())
    if args.mode == "all":
        return run_all(args, servers)
    proof = Proof(args, servers, args.tree)
    if args.baseline:
        with open(args.baseline) as f:
            proof.baseline = json.load(f)
    failures = proof.run(args.only or list(range(1, 13)))
    print(json.dumps(proof.results, indent=1, sort_keys=True, default=str))
    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main())
