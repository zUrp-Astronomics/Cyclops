#!/usr/bin/env python3
"""The conformance of a module's worker to the envelope: the suite plays ostserver's part, as the envelope's page
describes it (documentation/content/dev/dev-worker/_index.en.md, « Module workers »), against one worker per
module, and judges the worker on what that page promises. It reads that page, and the client's description of a
dump it points to (dev-client/structure.en.md, server-messages.en.md), never OST's code: a module written without
Qt nor OST's tree, Cyclops's, passes the same suite, and a suite that read OST's code would judge the worker
against itself. OST's code is read to explain a deviation, never to write an expectation. Standard library only.

    conformance.py --page PAGE --worker COMMAND (--lib NAME[,NAME...] | --cmake CMAKELISTS --libdir DIR...)
                   [--build-logs DIR] [--expect EXPECTATIONS | --reference NAME --known JSON]
                   [--work DIR] [--settle S] [--json OUT] [--summary OUT]

PAGE is the envelope's page of the tree played: the suite reads the version of the envelope there (« The current
version is N. »). COMMAND is the worker's executable (split as a shell would, without a shell): OST's
`ost-worker`, or another. The modules: the libraries named by `--lib`, or every module whose target the CMakeLists
of OST defines (`add_library(ost<name> SHARED`, but the core's two libraries and the tools'), its library
`libost<name>.so` looked for in the `--libdir`s, in that order; a module whose library is in none was not built:
it leaves the set, with the end of its build log (`--build-logs`, `build-ost<name>.log`), and that is not a red.
The suite's environment is the workers' (bench.sh gives Qt its offscreen platform and the libraries' path), the
module's directory put first on LD_LIBRARY_PATH.

What it plays, for each module, each step in a worker of its own (a session), one module after the other:

  refusal    `terminate` sent at the worker's first message: the worker exits within 2 s, no process left;
  register   the first message is `register`, its fields and their types, `envelope` the page's version,
             `module` and `lib` those passed; the next message is the module event `aa`;
  requests   `requestDump` three times, its `id` 1, 2, 3: each answered by a `dumpAnswer` of the same `id`;
  rest       for a module whose `register` says `reports` true and `listens` false: `rest` gets a `restAnswer`
             of the page's form; accepted, the worker exits, no process left;
  wake       the worker accepted to rest: started again with `--module-worker-resume` and its restore file, it
             sends `register`, then `aa`, then `ready` once within 30 s, and its restore file is gone;
  terminate  `terminate` sent once the worker answered a `requestDump`: it exits within 2 s, no process left;
  fall       the socket closed once the worker answered a `requestDump`, no `terminate`: it exits within 5 s,
             no process left;
  dump       every dump the worker sends (`aa`, `dumpAnswer`, `restAnswer`) has the structure of a DU's module;
  messages   every message the worker sends, in every session: one compact JSON object per line, of a kind the
             page describes, with its fields and their types.

The suite sends no order of a client (no `ev`): it judges the framework, not a module's logic. It answers what
ostserver answers: `globalDatastoreGridAnswer` to a `globalDatastoreGridQuery` (an empty string, or 0: the suite
has no GlobalDatastore), and `otherModuleEvent` `nt` to an `interModuleRequest` (no other module is there).

Each check is passed, red (what was seen against what the page says), or not applicable (why, from the
`register` or the rest). A deviation of a module declared known (`conformance.known` in expectations.json,
`{"<module>": {"<check>": {"seen": "<a regular expression>", "what": "<what the worker does, against the page>"}}}`)
is reported, not failed, when every problem of that check matches `seen`: another problem fails it still; a known
deviation no longer seen fails, so that its correction removes the declaration; none is declared on the reference
(`conformance.reference`). The rest and the wake passed on no module fail too: an empty check is red.
Exit status: 0 every check as expected, 1 a difference (each said), 2 a usage error.
"""

import argparse
import json
import os
import re
import shlex
import shutil
import signal
import socket
import subprocess
import sys
import tempfile
import threading
import time

PAGE_NAME = "dev-worker/_index.en.md"
# What the page says, each bound with the passage it comes from (the page as the series leaves it).
# « terminate … The worker exits; after 2 s ostserver ends it. » (« terminate »)
TERMINATE_EXIT_S = 2.0
# « A worker whose socket closes exits too. » (« terminate »): the page gives no bound; 5 s is the ticket's (#621).
FALL_EXIT_S = 5.0
# « Accepted, the worker exits right after it » (« restAnswer »): no bound either; the fall's.
REST_EXIT_S = 5.0
# « Without it within 30 s, the worker is taken for fallen. » (« ready »)
READY_S = 30.0
# Bounds of the suite's own waits, no verdict on a duration (the start, an answer): long enough that a loaded
# machine does not reach them, short enough that a worker that never answers does not hold the job.
START_S = 30.0
ANSWER_S = 10.0
# What is left of a worker is read this long after its end: a child it was ending as it ended has ended too.
LEFTOVER_SETTLE_S = 0.5
# « The ids grow by one at each request. » (« requestDump »)
REQUESTS = (1, 2, 3)
# « rest, if the module has done nothing for afterMs » (« rest »), asked as ostserver asks again a module that
# refused, at its `retryMs` (« restAnswer »: « Refused, the module goes on, and ostserver asks again later »).
REST_AFTER_MS = 1000
REST_ASKS = 3
REST_RETRY_CAP_S = 5.0
# « --module-worker-beat … the period of its heartbeat » (« The worker's process »); « ostserver gives the period
# (5 000 ms) » (« beat »).
BEAT_MS = 5000
CHECKS = ("register", "refusal", "dump", "requests", "rest", "wake", "terminate", "fall", "messages")
# The core's two libraries and the tools', named libost*.so though no module (the contract of a module, « The core
# and its tools »).
NOT_MODULES = ("basemodule", "indimodule", "tools")
# OST's EvType, as the page numbers it (« The module event », `evtInt`).
EV_TYPES = ("zz", "aa", "ap", "av", "pr", "ee", "ea", "ev", "el", "ps", "gc", "gu", "gd", "gr", "lc", "lu", "ld",
            "dp", "de", "dm", "am", "fs", "fl", "fc", "uc", "qa", "nt")
NT = EV_TYPES.index("nt")


# -- types, as the page names them ------------------------------------------------------------------------------

def is_int(v):
    return isinstance(v, int) and not isinstance(v, bool)


def is_number(v):
    return isinstance(v, (int, float)) and not isinstance(v, bool)


TYPES = {
    "string": lambda v: isinstance(v, str),
    "integer": is_int,
    "number": is_number,
    "boolean": lambda v: isinstance(v, bool),
    "object": lambda v: isinstance(v, dict),
    "array": lambda v: isinstance(v, list),
    "array of strings": lambda v: isinstance(v, list) and all(isinstance(x, str) for x in v),
    "array of arrays": lambda v: isinstance(v, list) and all(isinstance(x, list) for x in v),
    "any": lambda v: True,
}


def shown(value, limit=160):
    text = json.dumps(value, ensure_ascii=False, separators=(",", ":"))
    return text if len(text) <= limit else text[:limit] + "…"


def fields(obj, where, required, optional=()):
    """The problems of `obj` against fields given as (name, type): a required one missing, any of the wrong type."""
    problems = []
    for name, kind in required:
        if name not in obj:
            problems.append(f"{where}: no `{name}` ({kind})")
        elif not TYPES[kind](obj[name]):
            problems.append(f"{where}: `{name}` is {shown(obj[name], 60)}, not {'an' if kind[0] in 'aeio' else 'a'} {kind}")
    for name, kind in optional:
        if name in obj and not TYPES[kind](obj[name]):
            problems.append(f"{where}: `{name}` is {shown(obj[name], 60)}, not {'an' if kind[0] in 'aeio' else 'a'} {kind}")
    return problems


# -- the messages of a worker (« From the worker to ostserver ») --------------------------------------------------

REGISTER = (("evt", "string"), ("envelope", "integer"), ("module", "string"), ("className", "string"),
            ("lib", "string"), ("profile", "string"), ("families", "array of strings"), ("listens", "boolean"),
            ("reports", "boolean"))
MODULE_EVENT = (("evt", "string"), ("evtInt", "integer"), ("module", "string"), ("prop", "string"), ("elt", "string"),
                ("line", "integer"), ("clientJson", "object"), ("otherEvtModule", "string"),
                ("otherEvtProp", "string"), ("otherEvtElt", "string"), ("otherEvtLine", "integer"))
COMMANDS = {
    # « log »
    "log": ((("level", "integer"), ("message", "string"), ("args", "array"), ("context", "string")), ()),
    # « interModuleRequest »: the fields of an order (« The order »)
    "interModuleRequest": ((("ev", "string"), ("mod", "string")),
                           (("prpkey", "string"), ("eltkey", "string"), ("lovkey", "string"), ("line", "integer"),
                            ("data", "object"))),
    # « dumpAnswer »
    "dumpAnswer": ((("id", "integer"), ("dump", "object")), ()),
    # « globalDatastoreGridQuery »
    "globalDatastoreGridQuery": ((("fn", "string"), ("prop", "string"), ("col", "string"), ("keyCol", "string"),
                                  ("keyValue", "string")), ()),
    # « restAnswer »: the presence of each field by the answer is the check `rest`'s
    "restAnswer": ((("accepted", "boolean"),), (("retryMs", "integer"), ("dump", "object"), ("restore", "object"))),
    # « ready », « beat »: `{"cmd": "ready"}`, `{"cmd": "beat"}`
    "ready": ((), ()),
    "beat": ((), ()),
}
EXACT = ("ready", "beat")


def compact(line):
    """Whether a line of JSON is written compactly: no whitespace outside its strings (« The socket and the
    framing »: « Each message is written compactly (no raw newline inside), then a \\n »)."""
    in_string = escaped = False
    for c in line:
        if in_string:
            if escaped:
                escaped = False
            elif c == "\\":
                escaped = True
            elif c == '"':
                in_string = False
        elif c == '"':
            in_string = True
        elif c in " \t\r\n":
            return False
    return True


def message_problems(obj):
    """What a message of a worker breaks of the page: its kind, its fields, their types."""
    if "evt" in obj and obj["evt"] == "register":
        return fields(obj, "register", REGISTER)
    if "evt" in obj:
        where = f"module event {shown(obj.get('evt'), 40)}"
        problems = fields(obj, where, MODULE_EVENT, (("otherEvtLine", "integer"), ("otherEvtPayload", "any")))
        evt, evt_int = obj.get("evt"), obj.get("evtInt")
        if isinstance(evt, str) and is_int(evt_int):
            if evt[:2] not in EV_TYPES:
                problems.append(f"{where}: `evt` names no event of the page's table")
            elif EV_TYPES.index(evt[:2]) != evt_int:
                problems.append(f"{where}: `evtInt` {evt_int}, the page's number of `{evt[:2]}` is {EV_TYPES.index(evt[:2])}")
            kind = evt[:2]
            if kind in ("fl", "fs"):
                problems += fields(obj, where, (("profile", "string"),))
            elif "profile" in obj:
                problems.append(f"{where}: `profile`, which only `fl` and `fs` carry")
            if kind == "aa":
                problems += fields(obj, where, (("dump", "object"),))
            elif "dump" in obj:
                problems.append(f"{where}: `dump`, which only `aa` carries")
            client, module = obj.get("clientJson"), obj.get("module")
            if isinstance(client, dict) and isinstance(module, str):
                inner = client.get(evt)
                if list(client) != [evt] or not isinstance(inner, dict) or list(inner) != [module]:
                    problems.append(f"{where}: `clientJson` is {shown(client, 80)}, not "
                                    f"{{\"<evt>\": {{\"<module>\": …}}}} for `{evt}` and `{module}`")
        return problems
    if "cmd" in obj:
        cmd = obj["cmd"]
        if cmd not in COMMANDS:
            return [f"a message of a kind the page does not describe: `cmd` {shown(cmd, 60)}"]
        required, optional = COMMANDS[cmd]
        problems = fields(obj, cmd, required, optional)
        if cmd in EXACT and set(obj) != {"cmd"}:
            problems.append(f"{cmd}: {shown(obj, 80)}, not {{\"cmd\": \"{cmd}\"}}")
        if cmd == "log" and is_int(obj.get("level")) and not 0 <= obj["level"] <= 4:
            problems.append(f"log: `level` {obj['level']}, not 0 to 4")
        if cmd == "globalDatastoreGridQuery" and obj.get("fn") not in ("string", "float", "int"):
            problems.append(f"globalDatastoreGridQuery: `fn` {shown(obj.get('fn'), 40)}, not string, float or int")
        return problems
    return [f"a message of a kind the page does not describe (neither `evt` nor `cmd`): {shown(obj, 80)}"]


# -- a dump (« dump: the module's full dump, as a DU gives it »: dev-client/structure.en.md, server-messages.en.md) -

ELEMENT_TYPES = ("int", "float", "bool", "string", "date", "time", "datetime", "img", "video", "light", "prg",
                 "message")
VALUE_TYPES = {"int": "integer", "float": "number", "bool": "boolean", "string": "string", "date": "object",
               "time": "object", "datetime": "object", "img": "object", "video": "object", "light": "integer",
               "prg": "object"}
DATE = ("year", "month", "day")
TIME = ("hh", "mm", "ss", "ms")
INFOS = (("modulelabel", "string"), ("description", "string"), ("library", "string"), ("classname", "string"),
         ("families", "array of strings"))
PROPERTY_REQUIRED = (("hasGraph", "boolean"), ("rule", "integer"), ("e", "object"))
PROPERTY_OPTIONAL = (("label", "string"), ("order", "string"), ("level1", "string"), ("level2", "string"),
                     ("status", "integer"), ("permission", "integer"), ("enabled", "boolean"), ("badge", "boolean"),
                     ("preicon1", "string"), ("preicon2", "string"), ("posticon1", "string"),
                     ("posticon2", "string"), ("showElts", "boolean"), ("hasprofile", "boolean"),
                     ("freevalue", "string"), ("hasGrid", "boolean"), ("showGrid", "boolean"),
                     ("gridLimit", "integer"), ("gridheaders", "array of strings"), ("grid", "array of arrays"),
                     ("graphType", "string"), ("graphParams", "object"))
ELEMENT_OPTIONAL = (("label", "string"), ("order", "string"), ("hint", "string"), ("autoupdate", "boolean"),
                    ("badge", "boolean"), ("directedit", "boolean"), ("preicon", "string"), ("posticon", "string"),
                    ("listOfValues", "object"), ("globallov", "string"), ("lovConstrained", "boolean"),
                    ("nullable", "boolean"), ("format", "string"), ("slider", "integer"), ("usems", "boolean"),
                    ("prgtype", "string"))
LOV_OPTIONAL = (("label", "string"), ("type", "string"), ("values", "object"))


def dump_problems(dump, where):
    """What a module's dump breaks of the structure the client's pages give a module of a DU."""
    if not isinstance(dump, dict):
        return [f"{where}: {shown(dump, 60)}, not an object"]
    problems = fields(dump, where, (("infos", "object"), ("p", "object"), ("l", "object"), ("f", "object")))
    if isinstance(dump.get("infos"), dict):
        problems += fields(dump["infos"], f"{where}.infos", INFOS, (("template", "string"),))
    if isinstance(dump.get("f"), dict):
        problems += fields(dump["f"], f"{where}.f", (("name", "string"), ("changed", "boolean")))
    for key, lov in (dump.get("l") or {}).items() if isinstance(dump.get("l"), dict) else ():
        if not isinstance(lov, dict):
            problems.append(f"{where}.l.{key}: not an object")
        else:
            problems += fields(lov, f"{where}.l.{key}", (), LOV_OPTIONAL)
    for key, prop in (dump.get("p") or {}).items() if isinstance(dump.get("p"), dict) else ():
        at = f"{where}.p.{key}"
        if not isinstance(prop, dict):
            problems.append(f"{at}: not an object")
            continue
        problems += fields(prop, at, PROPERTY_REQUIRED, PROPERTY_OPTIONAL)
        for name, low, high in (("status", 0, 3), ("permission", 0, 2), ("rule", 0, 2)):
            if is_int(prop.get(name)) and not low <= prop[name] <= high:
                problems.append(f"{at}: `{name}` {prop[name]}, not {low} to {high}")
        if prop.get("graphType") is not None and prop.get("graphType") not in ("XY", "DY", "SXY", "SDY", "PHD"):
            problems.append(f"{at}: `graphType` {shown(prop['graphType'], 40)}, not XY, DY, SXY, SDY or PHD")
        for name, elt in (prop.get("e") or {}).items() if isinstance(prop.get("e"), dict) else ():
            problems += element_problems(elt, f"{at}.e.{name}")
    return problems


def element_problems(elt, at):
    if not isinstance(elt, dict):
        return [f"{at}: not an object"]
    problems = fields(elt, at, (("type", "string"),), ELEMENT_OPTIONAL)
    kind = elt.get("type")
    if isinstance(kind, str) and kind not in ELEMENT_TYPES:
        return problems + [f"{at}: `type` {shown(kind, 40)}, none of the page's {len(ELEMENT_TYPES)} types"]
    if kind not in VALUE_TYPES:
        return problems
    problems += fields(elt, at, (("value", VALUE_TYPES[kind]),))
    if kind in ("int", "float"):
        problems += fields(elt, at, (), tuple((n, VALUE_TYPES[kind]) for n in ("min", "max", "step")))
    if elt.get("lovScope") is not None and elt.get("lovScope") not in ("module", "controller"):
        problems.append(f"{at}: `lovScope` {shown(elt['lovScope'], 40)}, not module or controller")
    value = elt.get("value")
    if isinstance(value, dict):
        members = {"date": DATE, "time": TIME, "datetime": DATE + TIME}.get(kind, ())
        problems += fields(value, f"{at}.value", tuple((m, "integer") for m in members))
        if kind == "prg":
            problems += fields(value, f"{at}.value", (), (("value", "number"), ("dynlabel", "string")))
        if kind == "video":
            problems += fields(value, f"{at}.value", (), (("url", "string"),))
    if kind == "light" and is_int(value) and not 0 <= value <= 3:
        problems.append(f"{at}: a light's `value` {value}, not 0 to 3")
    return problems


# -- the processes ------------------------------------------------------------------------------------------------

def become_subreaper():
    """A worker's orphans become this process's children, where the suite finds what a worker left."""
    import ctypes
    libc = ctypes.CDLL(None, use_errno=True)
    if libc.prctl(36, 1, 0, 0, 0) != 0:  # PR_SET_CHILD_SUBREAPER
        raise OSError(ctypes.get_errno(), "prctl(PR_SET_CHILD_SUBREAPER)")


def children(but=()):
    """The suite's live children, but `but`: [(pid, command)]. Its dead ones are reaped."""
    found = []
    me = os.getpid()
    for entry in os.listdir("/proc"):
        if not entry.isdigit() or int(entry) in but:
            continue
        try:
            with open(f"/proc/{entry}/stat") as f:
                fields_ = f.read().rsplit(")", 1)[1].split()
            with open(f"/proc/{entry}/cmdline", "rb") as f:
                argv = [a.decode(errors="replace") for a in f.read().split(b"\0") if a]
        except OSError:
            continue
        if int(fields_[1]) != me:
            continue
        if fields_[0] == "Z":
            try:
                os.waitpid(int(entry), os.WNOHANG)
            except ChildProcessError:
                pass
            continue
        found.append((int(entry), " ".join(argv)[:120]))
    return found


def kill_all(pids):
    for pid in pids:
        try:
            os.kill(pid, signal.SIGKILL)
        except ProcessLookupError:
            pass
    deadline = time.monotonic() + 5
    while time.monotonic() < deadline:
        for pid in pids:
            try:
                os.waitpid(pid, os.WNOHANG)
            except ChildProcessError:
                pass
        if not any(os.path.exists(f"/proc/{pid}") and not zombie(pid) for pid in pids):
            return
        time.sleep(0.05)


def zombie(pid):
    try:
        with open(f"/proc/{pid}/stat") as f:
            return f.read().rsplit(")", 1)[1].split()[0] == "Z"
    except OSError:
        return True


class Session:
    """One worker of a module, started by the suite as ostserver starts it (« The worker's process »), listened to
    on its socket (« The socket and the framing »): every line it sends kept, with its time, and judged."""

    def __init__(self, suite, module, label, extra=()):
        self.suite, self.module, self.label = suite, module, label
        self.dir = module.dir
        self.socket_path = os.path.join(self.dir, f"{label}.sock")
        self.lines = []  # (time, obj or None, raw)
        self.closed = False
        self.cond = threading.Condition()
        self.write_lock = threading.Lock()
        self.conn = None
        try:
            os.unlink(self.socket_path)
        except FileNotFoundError:
            pass
        self.server = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
        self.server.bind(self.socket_path)
        self.server.listen(1)
        args = [f"--module-worker-lib={module.lib}", f"--module-worker-name={module.name}",
                f"--module-worker-label={module.name}", "--module-worker-profile=default",
                f"--module-worker-socket={self.socket_path}", f"--webroot={self.dir}/media",
                f"--dbpath={self.dir}/db/", "--minfree=0", f"--module-worker-beat={BEAT_MS}", *extra]
        os.makedirs(f"{self.dir}/media", exist_ok=True)
        os.makedirs(f"{self.dir}/db", exist_ok=True)
        env = dict(os.environ)
        if module.libdir:
            env["LD_LIBRARY_PATH"] = ":".join(p for p in (module.libdir, env.get("LD_LIBRARY_PATH", "")) if p)
        self.log_path = os.path.join(self.dir, f"{label}.log")
        with open(self.log_path, "wb") as log:
            self.t0 = time.monotonic()
            self.proc = subprocess.Popen([*suite.worker, *args], cwd=self.dir, env=env, stdin=subprocess.DEVNULL,
                                         stdout=log, stderr=subprocess.STDOUT)
        self.server.settimeout(0.2)
        deadline = self.t0 + START_S
        while time.monotonic() < deadline and self.proc.poll() is None:
            try:
                self.conn, _ = self.server.accept()
                break
            except socket.timeout:
                continue
        self.server.close()
        if self.conn is not None:
            self.conn.settimeout(None)
            threading.Thread(target=self.read, daemon=True).start()
        else:
            self.closed = True

    def elapsed(self):
        return time.monotonic() - self.t0

    def read(self):
        buffer = b""
        while True:
            try:
                data = self.conn.recv(65536)
            except OSError:
                data = b""
            if not data:
                if buffer:
                    self.suite.violation(self.module, "messages", f"{self.label}: a last line not ended by \\n: "
                                         f"{buffer[:80]!r}")
                with self.cond:
                    self.closed = True
                    self.cond.notify_all()
                return
            buffer += data
            while b"\n" in buffer:
                raw, buffer = buffer.split(b"\n", 1)
                self.take(raw)

    def take(self, raw):
        t = self.elapsed()
        if not raw:
            return  # « an empty line is skipped »
        obj = None
        try:
            text = raw.decode("utf-8")
            obj = json.loads(text)
        except (UnicodeDecodeError, ValueError) as e:
            self.suite.violation(self.module, "messages", f"{self.label}: a line that is not JSON in UTF-8 ({e}): "
                                 f"{raw[:80]!r}")
        if obj is not None and not isinstance(obj, dict):
            self.suite.violation(self.module, "messages", f"{self.label}: a line that is not a JSON object: {raw[:80]!r}")
            obj = None
        if obj is not None:
            if not compact(text):
                self.suite.violation(self.module, "messages", f"{self.label}: a message not written compactly: "
                                     f"{raw[:80]!r}")
            for problem in message_problems(obj):
                self.suite.violation(self.module, "messages", f"{self.label}: {problem}")
            dump = None
            if obj.get("evtInt") == 1 and "evt" in obj and "dump" in obj:
                dump, where = obj["dump"], "the dump of `aa`"
            elif obj.get("cmd") == "dumpAnswer" and "dump" in obj:
                dump, where = obj["dump"], f"the dump of `dumpAnswer` {shown(obj.get('id'), 20)}"
            elif obj.get("cmd") == "restAnswer" and "dump" in obj:
                dump, where = obj["dump"], "the dump of `restAnswer`"
            if dump is not None:
                self.suite.dumps[self.module.name] += 1
                for problem in dump_problems(dump, where):
                    self.suite.violation(self.module, "dump", f"{self.label}: {problem}")
            self.answer(obj)
        with self.cond:
            self.lines.append((t, obj, raw))
            self.cond.notify_all()

    def answer(self, obj):
        """What ostserver answers at once (« globalDatastoreGridQuery », « interModuleRequest »)."""
        cmd = obj.get("cmd")
        if cmd == "globalDatastoreGridQuery":
            self.send({"cmd": "globalDatastoreGridAnswer", "value": "" if obj.get("fn") == "string" else 0})
        elif cmd == "interModuleRequest":
            self.send({"cmd": "otherModuleEvent", "evt": NT, "mod": obj.get("mod", ""), "prp": "", "elt": "",
                       "data": obj, "line": 0})

    def send(self, obj):
        if self.conn is None:
            return
        with self.write_lock:
            try:
                self.conn.sendall(json.dumps(obj, separators=(",", ":"), ensure_ascii=False).encode() + b"\n")
            except OSError:
                pass

    def messages(self):
        with self.cond:
            return [obj for _, obj, _ in self.lines if obj is not None]

    def wait(self, predicate, timeout, start=0):
        """The first message from the `start`-th on for which `predicate` is true, with its time; (None, None)."""
        deadline = time.monotonic() + timeout
        with self.cond:
            while True:
                for i in range(start, len(self.lines)):
                    t, obj, _ = self.lines[i]
                    if obj is not None and predicate(obj):
                        return i, t
                remaining = deadline - time.monotonic()
                if remaining <= 0 or self.closed:
                    return None, None
                self.cond.wait(remaining)

    def line(self, i):
        with self.cond:
            return self.lines[i][1]

    def count(self):
        with self.cond:
            return len(self.lines)

    def close_socket(self):
        if self.conn is not None:
            try:
                self.conn.shutdown(socket.SHUT_RDWR)
            except OSError:
                pass
            self.conn.close()

    def exits_within(self, bound):
        """Whether the worker ends within `bound` s, then what it left alive: (ended, took, leftovers)."""
        t = time.monotonic()
        try:
            self.proc.wait(timeout=bound)
        except subprocess.TimeoutExpired:
            return False, None, children(but=(self.proc.pid,))
        took = time.monotonic() - t
        time.sleep(LEFTOVER_SETTLE_S)
        return True, took, children()

    def end(self):
        """Whatever is left of the session, killed: the worker, what it left, its socket."""
        if self.proc.poll() is None:
            self.proc.kill()
            self.proc.wait()
        kill_all([pid for pid, _ in children()])
        if self.conn is not None:
            try:
                self.conn.close()
            except OSError:
                pass
        try:
            os.unlink(self.socket_path)
        except FileNotFoundError:
            pass

    def log_tail(self, lines=12):
        try:
            with open(self.log_path, errors="replace") as f:
                return [line.rstrip() for line in f.readlines()[-lines:]]
        except OSError:
            return []


class Module:
    def __init__(self, lib, libdir, work):
        self.lib = lib
        self.libdir = libdir
        self.name = module_name(lib)
        self.dir = os.path.join(work, lib)


def module_name(lib):
    """The name the suite gives a module (« --module-worker-name: the module's name (its label without spaces) »)."""
    return "Conformance" + lib.capitalize()


def is_aa(obj):
    return isinstance(obj.get("evt"), str) and obj.get("evtInt") == 1 and obj["evt"].startswith("aa")


class Suite:
    def __init__(self, page, worker, work, settle):
        with open(page, encoding="utf-8") as f:
            found = re.search(r"The current version is (\d+)\.", f.read())
        if not found:
            raise SystemExit(f"conformance: no « The current version is N. » on {page}")
        self.version = int(found.group(1))
        self.worker = worker
        self.work = work
        self.settle = settle
        self.results = {}  # module name → check → [status, details shown]
        self.problems = {}  # module name → check → every problem seen, which a known deviation is matched against
        self.dumps = {}
        self.lock = threading.Lock()

    def violation(self, module, check, what, problem=True):
        with self.lock:
            if problem:
                self.problems[module.name][check].append(what)
            result = self.results[module.name][check]
            result[0] = "red"
            if len(result[1]) < 8:
                result[1].append(what)
            elif len(result[1]) == 8:
                result[1].append("… (more, not shown)")

    def passed(self, module, check, what):
        with self.lock:
            result = self.results[module.name][check]
            if result[0] is None:
                result[0] = "passed"
            result[1].append(what)

    def not_applicable(self, module, check, why):
        with self.lock:
            self.results[module.name][check] = ["n/a", [why]]

    def red(self, module, check, what, session=None):
        self.violation(module, check, what)
        if session is not None:
            tail = session.log_tail()
            if tail:
                self.violation(module, check, f"the end of {os.path.basename(session.log_path)}: " + " | ".join(tail[-6:]),
                               problem=False)

    def exit_check(self, module, check, session, bound, how):
        ended, took, left = session.exits_within(bound)
        if not ended:
            self.red(module, check, f"{how}: the worker still runs {bound:g} s after (the page: « the worker exits »)",
                     session)
        elif left:
            self.red(module, check, f"{how}: the worker ended in {took:.2f} s, and left {len(left)} process(es): "
                     + "; ".join(f"{pid} {cmd}" for pid, cmd in left))
        else:
            self.passed(module, check, f"{how}: ended in {took:.2f} s, no process left")
        return ended

    def play(self, module):
        self.results[module.name] = {check: [None, []] for check in CHECKS}
        self.problems[module.name] = {check: [] for check in CHECKS}
        self.dumps[module.name] = 0
        shutil.rmtree(module.dir, ignore_errors=True)
        os.makedirs(module.dir)
        t0 = time.monotonic()
        self.refusal(module)
        register, restore = self.main(module)
        if restore is not None:
            self.wake(module, restore)
        elif self.results[module.name]["wake"][0] is None:
            self.not_applicable(module, "wake", self.results[module.name]["rest"][1][0]
                                if self.results[module.name]["rest"][0] == "n/a" else "no rest accepted")
        self.ending(module, "terminate")
        self.ending(module, "fall")
        for check in ("dump", "messages"):
            if self.results[module.name][check][0] is None:
                self.passed(module, check, f"{self.dumps[module.name]} dumps" if check == "dump" else "every message")
        if self.dumps[module.name] == 0:
            self.violation(module, "dump", "no dump received")
        return time.monotonic() - t0

    def started(self, module, check, session):
        if session.conn is None:
            self.red(module, check, f"the worker never connected within {START_S:g} s (exit status "
                     f"{session.proc.poll()})", session)
            return False
        return True

    def refusal(self, module):
        """« the worker is refused … ostserver sends terminate » (« The version, and the refusal »), and
        « terminate … The worker exits; after 2 s ostserver ends it » (« terminate »)."""
        s = Session(self, module, "refusal")
        try:
            if not self.started(module, "refusal", s):
                return
            i, _ = s.wait(lambda obj: True, START_S)
            if i is None:
                self.red(module, "refusal", f"no message within {START_S:g} s", s)
                return
            s.send({"cmd": "terminate"})
            self.exit_check(module, "refusal", s, TERMINATE_EXIT_S, "terminate at its first message")
        finally:
            s.end()

    def main(self, module):
        """The registration, the requests, then the rest: (the register, the restore to give back or None)."""
        s = Session(self, module, "main")
        restore = None
        register = None
        try:
            if not self.started(module, "register", s):
                for check in ("requests", "rest"):
                    self.red(module, check, "the worker never connected")
                return None, None
            # « The first message a worker sends is register » (« The version, and the refusal »); « The worker sends
            # register, then the module's full dump as a module event aa » (« The order of a session »).
            i, _ = s.wait(lambda obj: True, START_S)
            j, _ = s.wait(lambda obj: True, START_S, start=(i or 0) + 1) if i is not None else (None, None)
            got = s.messages()
            first = got[0] if got else None
            if first is None:
                self.red(module, "register", f"no message within {START_S:g} s", s)
            elif first.get("evt") != "register":
                self.red(module, "register", f"the first message is {shown(first, 100)}, not `register`")
            else:
                register = first
                problems = fields(first, "register", REGISTER)
                if first.get("envelope") != self.version:
                    problems.append(f"register: `envelope` {shown(first.get('envelope'), 20)}, the page's version is "
                                    f"{self.version}")
                for name, passed in (("module", module.name), ("lib", module.lib)):
                    if first.get(name) != passed:
                        problems.append(f"register: `{name}` {shown(first.get(name), 40)}, the suite passed "
                                        f"{passed!r}")
                for problem in problems:
                    self.red(module, "register", problem)
                if not problems:
                    self.passed(module, "register", f"envelope {first['envelope']}, class {first.get('className')}, "
                                f"profile {first.get('profile')!r}, families {first.get('families')}, listens "
                                f"{first.get('listens')}, reports {first.get('reports')}")
            second = got[1] if len(got) > 1 else None
            if first is not None:
                if second is None:
                    self.red(module, "register", "nothing after `register` within the bound")
                elif not is_aa(second):
                    self.red(module, "register", f"the message after `register` is {shown(second, 100)}, not the "
                             "module event `aa`")
                else:
                    self.passed(module, "register", "then `aa`")
            # « requestDump … The worker answers with dumpAnswer and the same id. The ids grow by one at each
            # request. » (« requestDump »)
            took = []
            for n in REQUESTS:
                start = s.count()
                sent = s.elapsed()
                s.send({"cmd": "requestDump", "id": n})
                k, t = s.wait(lambda obj: obj.get("cmd") == "dumpAnswer", ANSWER_S, start=start)
                if k is None:
                    self.red(module, "requests", f"`requestDump` {n}: no `dumpAnswer` within {ANSWER_S:g} s", s)
                    break
                answer = s.line(k)
                if answer.get("id") != n:
                    self.red(module, "requests", f"`requestDump` {n}: answered by `dumpAnswer` "
                             f"{shown(answer.get('id'), 20)} (the page: « the same id »)")
                took.append(t - sent)
            else:
                if self.results[module.name]["requests"][0] is None:
                    self.passed(module, "requests", "ids " + ", ".join(map(str, REQUESTS)) + " answered, in "
                                + ", ".join(f"{x * 1000:.0f}" for x in took) + " ms")
            # The rest (« rest »: « to a module on demand that can rest (reports true, listens false) »).
            if register is None or not isinstance(register.get("reports"), bool) or \
                    not isinstance(register.get("listens"), bool):
                self.not_applicable(module, "rest", "no `register` that says `reports` and `listens`")
            elif register["listens"]:
                self.not_applicable(module, "rest", "its `register` says `listens` true")
            elif not register["reports"]:
                self.not_applicable(module, "rest", "its `register` says `reports` false")
            else:
                restore = self.rest(module, s)
            return register, restore
        finally:
            if s.proc.poll() is None:
                s.send({"cmd": "terminate"})
                try:
                    s.proc.wait(timeout=TERMINATE_EXIT_S)
                except subprocess.TimeoutExpired:
                    pass
            s.end()

    def rest(self, module, s):
        """« rest … The worker answers with restAnswer »; « Accepted, the worker exits right after it » (« rest »,
        « restAnswer »): the restore to give back to the wake, or None."""
        for ask in range(1, REST_ASKS + 1):
            time.sleep(self.settle if ask == 1 else 0)
            start = s.count()
            s.send({"cmd": "rest", "afterMs": REST_AFTER_MS})
            k, _ = s.wait(lambda obj: obj.get("cmd") == "restAnswer", ANSWER_S, start=start)
            if k is None:
                self.red(module, "rest", f"`rest`: no `restAnswer` within {ANSWER_S:g} s", s)
                return None
            answer = s.line(k)
            accepted = answer.get("accepted")
            if accepted is True:
                problems = fields(answer, "restAnswer (accepted)", (("dump", "object"), ("restore", "object")))
                restore = answer.get("restore")
                if isinstance(restore, dict):
                    problems += fields(restore, "restAnswer.restore", (("profile", "object"), ("changed", "boolean"),
                                                                       ("extra", "object")))
                    for prop, values in (restore.get("extra") or {}).items() \
                            if isinstance(restore.get("extra"), dict) else ():
                        if not isinstance(values, dict):
                            problems.append(f"restAnswer.restore.extra.{prop}: {shown(values, 40)}, not "
                                            "{<element>: <value>}")
                for problem in problems:
                    self.red(module, "rest", problem)
                if not problems:
                    self.passed(module, "rest", f"accepted at ask {ask}")
                self.exit_check(module, "rest", s, REST_EXIT_S, "accepted")
                return restore if isinstance(restore, dict) else {}
            if accepted is False:
                problems = fields(answer, "restAnswer (refused)", (("retryMs", "integer"),))
                for problem in problems:
                    self.red(module, "rest", problem)
                if problems:
                    return None
                retry = min(answer["retryMs"] / 1000, REST_RETRY_CAP_S)
                if ask < REST_ASKS:
                    time.sleep(max(retry, 0))
                    continue
                self.passed(module, "rest", f"refused {REST_ASKS} times, `retryMs` {answer['retryMs']}")
                self.not_applicable(module, "wake", f"its rest refused {REST_ASKS} times (`retryMs` "
                                    f"{answer['retryMs']})")
                return None
            self.red(module, "rest", f"`restAnswer` {shown(answer, 100)}: `accepted` neither true nor false")
            return None
        return None

    def wake(self, module, restore):
        """« --module-worker-resume: present when the worker comes back from a rest »; « --module-worker-restore: a JSON
        file of the values to restore, written by ostserver, to read then delete » (« The worker's process »);
        « ready, once, from a worker started with --module-worker-resume … Without it within 30 s, the worker is taken
        for fallen » (« ready »)."""
        path = os.path.join(module.dir, "restore.json")
        with open(path, "w") as f:
            json.dump(restore, f)
        s = Session(self, module, "wake", ("--module-worker-resume", f"--module-worker-restore={path}"))
        try:
            if not self.started(module, "wake", s):
                return
            i, _ = s.wait(lambda obj: True, START_S)
            got = s.messages()
            if i is None or got[0].get("evt") != "register":
                self.red(module, "wake", f"the first message is {shown(got[0], 100) if got else 'none'}, not `register`",
                         s)
            # The order the wake owes: `register`, then `aa`, then `ready`; what comes between them is the check
            # `register`'s (the message right after `register`), not this one's.
            j, _ = s.wait(is_aa, START_S, start=1)
            k, t = s.wait(lambda obj: obj.get("cmd") == "ready", max(READY_S - s.elapsed(), 0))
            if j is None:
                self.red(module, "wake", "no `aa` after its `register`", s)
            elif k is not None and k < j:
                self.red(module, "wake", "`ready` before its `aa`")
            if k is None:
                self.red(module, "wake", f"no `ready` within {READY_S:g} s of its start", s)
            else:
                if os.path.exists(path):
                    self.red(module, "wake", f"its restore file is still there at its `ready` ({t:.2f} s)")
                time.sleep(1.0)
                readies = sum(1 for obj in s.messages() if obj.get("cmd") == "ready")
                if readies != 1:
                    self.red(module, "wake", f"`ready` {readies} times (the page: « once »)")
                if self.results[module.name]["wake"][0] is None:
                    self.passed(module, "wake", f"`register`, `aa`, `ready` at {t:.2f} s, the restore file deleted")
            if k is None and os.path.exists(path):
                self.red(module, "wake", "its restore file is still there")
        finally:
            if s.proc.poll() is None:
                s.send({"cmd": "terminate"})
                try:
                    s.proc.wait(timeout=TERMINATE_EXIT_S)
                except subprocess.TimeoutExpired:
                    pass
            s.end()

    def ending(self, module, check):
        """The worker running, once it answered a requestDump: `terminate` (« terminate »: « The worker exits »), or
        its socket closed without one (« A worker whose socket closes exits too »)."""
        s = Session(self, module, check)
        try:
            if not self.started(module, check, s):
                return
            i, _ = s.wait(is_aa, START_S)
            if i is None:
                self.red(module, check, f"no `aa` within {START_S:g} s", s)
                return
            start = s.count()
            s.send({"cmd": "requestDump", "id": 1})
            s.wait(lambda obj: obj.get("cmd") == "dumpAnswer", ANSWER_S, start=start)
            if check == "terminate":
                s.send({"cmd": "terminate"})
                self.exit_check(module, check, s, TERMINATE_EXIT_S, "terminate, running")
            else:
                s.close_socket()
                self.exit_check(module, check, s, FALL_EXIT_S, "its socket closed, running")
        finally:
            s.end()


def module_set(cmake, libdirs, build_logs):
    """The modules of OST's CMakeLists: [(lib, its directory or None, why not)]."""
    with open(cmake, encoding="utf-8") as f:
        names = re.findall(r"^add_library\(ost(\w+) SHARED", f.read(), re.M)
    found = []
    for name in names:
        if name in NOT_MODULES:
            continue
        where = next((d for d in libdirs if os.path.exists(os.path.join(d, f"libost{name}.so"))), None)
        why = None
        if where is None:
            why = "not built"
            log = os.path.join(build_logs, f"build-ost{name}.log") if build_logs else None
            if log and os.path.exists(log):
                with open(log, errors="replace") as f:
                    errors = [line.rstrip() for line in f if "error" in line.lower()]
                why += ": " + (" | ".join(errors[-6:]) if errors else "its log names no error")
            else:
                why += " (no build log)"
        found.append((name, where, why))
    return found


def judge(suite, set_, reference, known):
    """The suite's verdict: [failure], and the report's lines."""
    failures, lines = [], []
    widths = max([len(lib) for lib, _, _ in set_] + [6])
    lines.append(f"{'module':<{widths}}  " + "  ".join(f"{c:<9}" for c in CHECKS))
    rested = []
    for lib, libdir, why in set_:
        if why:
            lines.append(f"{lib:<{widths}}  out of the set: {why}")
            if lib == reference:
                failures.append(f"{lib}: the reference is not built ({why})")
            if lib in known:
                failures.append(f"{lib}: a known deviation declared on a module out of the set")
            continue
        results = suite.results[module_name(lib)]
        row = []
        declared = known.get(lib, {})
        for check in CHECKS:
            status = results[check][0] or "red"
            if check in declared:
                deviation = declared[check]
                if lib == reference:
                    failures.append(f"{lib}: a known deviation declared on the reference ({check}): a red there is a "
                                    "defect of the framework")
                problems = suite.problems[module_name(lib)][check]
                seen = [p for p in problems if re.search(deviation["seen"], p)]
                other = [p for p in problems if not re.search(deviation["seen"], p)]
                if not seen:
                    failures.append(f"{lib}: {check} is {status}, without the known deviation declared on it "
                                    f"(« {deviation['seen']} »: {deviation['what']}): it is gone, remove its declaration")
                elif other:
                    failures.append(f"{lib}: {check} red beyond its known deviation: " + "; ".join(other[:4]))
                else:
                    status = "known"
            elif status == "red":
                failures.append(f"{lib}: {check} red" + (" — on the reference: a defect of the framework"
                                                          if lib == reference else ""))
            row.append(status)
        for check in declared:
            if check not in CHECKS:
                failures.append(f"{lib}: a known deviation declared on {check!r}, which is no check of the suite")
        if results["rest"][0] == "passed" and results["wake"][0] == "passed":
            rested.append(lib)
        lines.append(f"{lib:<{widths}}  " + "  ".join(f"{s:<9}" for s in row))
    for lib in known:
        if lib not in {l for l, _, _ in set_}:
            failures.append(f"{lib}: a known deviation declared on a module the suite does not know")
    if reference not in {l for l, _, _ in set_}:
        failures.append(f"the reference {reference} is not in the set")
    if not rested:
        failures.append("the rest and the wake passed on no module: the check is empty, and empty is red")
    return failures, lines, rested


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--page", required=True, help="the envelope's page, " + PAGE_NAME)
    parser.add_argument("--worker", required=True, help="the worker's command")
    parser.add_argument("--lib", help="the modules, their libraries' names as `ML` gives them, comma-separated")
    parser.add_argument("--cmake", help="OST's CMakeLists.txt: every module whose target it defines")
    parser.add_argument("--libdir", action="append", default=[], help="where the modules' libraries are, in order")
    parser.add_argument("--build-logs", help="where build-ost<name>.log are")
    parser.add_argument("--expect", help="expectations.json: its `conformance` (reference, known)")
    parser.add_argument("--reference", help="the module of reference (else the expectations')")
    parser.add_argument("--known", help="the known deviations, as JSON (else the expectations')")
    parser.add_argument("--work", help="where the sessions go (a temporary directory by default)")
    parser.add_argument("--settle", type=float, default=3.0, help="s from the requests to the first rest")
    parser.add_argument("--json", help="the results written there, as JSON")
    parser.add_argument("--summary", help="the report's table and verdict written there too, as text")
    parser.add_argument("--only", help="the modules played, by name, comma-separated (the others reported unplayed)")
    args = parser.parse_args(argv)
    if bool(args.lib) == bool(args.cmake):
        parser.error("--lib or --cmake")
    reference, known = None, {}
    if args.expect:
        with open(args.expect) as f:
            conf = json.load(f)["conformance"]
        reference, known = conf["reference"], conf["known"]
    if args.reference:
        reference = args.reference
    if args.known:
        known = json.loads(args.known)
    if reference is None:
        parser.error("no reference: --expect or --reference")
    work = args.work or tempfile.mkdtemp(prefix="conformance-")
    os.makedirs(work, exist_ok=True)
    become_subreaper()
    suite = Suite(args.page, shlex.split(args.worker), work, args.settle)
    if args.lib:
        set_ = [(lib, None, None) for lib in args.lib.split(",")]
    else:
        set_ = module_set(args.cmake, [os.path.abspath(d) for d in args.libdir], args.build_logs)
        if args.only:
            names = args.only.split(",")
            set_ = [(lib, d, why if lib in names else "not played (--only)") for lib, d, why in set_]
    print(f"conformance: the envelope's page {args.page}, version {suite.version}; the worker {args.worker}; "
          f"{len(set_)} module(s), the reference {reference}", flush=True)
    t0 = time.monotonic()
    for lib, libdir, why in set_:
        if why:
            print(f"conformance: {lib}: out of the set, {why}", flush=True)
            continue
        module = Module(lib, libdir, work)
        took = suite.play(module)
        print(f"conformance: {lib} ({os.path.join(libdir, 'libost' + lib + '.so') if libdir else 'the worker'}), "
              f"{took:.1f} s:", flush=True)
        for check in CHECKS:
            status, details = suite.results[module.name][check]
            print(f"  {check:<9} {status or 'red'}", flush=True)
            for detail in details:
                print(f"      {detail}", flush=True)
    failures, lines, rested = judge(suite, set_, reference, known)
    summary = [f"conformance: {time.monotonic() - t0:.0f} s; the rest and the wake passed on: {', '.join(rested) or 'none'}"]
    summary += [f"  {line}" for line in lines]
    for lib, checks in known.items():
        for check, deviation in checks.items():
            summary.append(f"conformance: known deviation, {lib} {check}, every problem « {deviation['seen']} »: "
                           f"{deviation['what']}")
    if failures:
        summary += ["conformance: FAILED"] + [f"  {failure}" for failure in failures]
    else:
        summary.append("conformance: every worker as the page says (but the known deviations, each said)")
    print("\n".join(summary), flush=True)
    if args.summary:
        with open(args.summary, "w") as f:
            f.write("\n".join(summary) + "\n")
    if args.json:
        results = {}
        for lib, _, why in set_:
            played = suite.results.get(module_name(lib))
            results[lib] = why if why else {c: played[c][0] or "red" for c in CHECKS}
        with open(args.json, "w") as f:
            json.dump({"version": suite.version, "failures": failures, "rested": rested, "results": results}, f,
                      indent=1)
    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main())
