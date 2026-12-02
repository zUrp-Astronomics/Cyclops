#!/usr/bin/env python3
"""A worker of the envelope written from its page alone (documentation/content/dev/dev-worker/_index.en.md), in
Python, without Qt nor anything of OST: the worker the conformance suite (conformance.py) judges right, and, one
fault at a time, the workers it must judge wrong. No module of OST: a module `fake` of two properties. Started as
ostserver starts a worker (« The worker's process »), it connects to its socket, registers, announces its module,
beats, answers `requestDump`, `rest`, `terminate`, and exits when its socket closes.

    conformance_worker.py --module-worker-lib=fake --module-worker-name=NAME --module-worker-socket=PATH
                          --module-worker-beat=MS [--module-worker-resume] [--module-worker-restore=FILE] ...

CONFORMANCE_FAULT, when set, is the one point of the page it breaks (FAULTS below), for the library
CONFORMANCE_FAULT_LIB alone when that is set too; CONFORMANCE_ENVELOPE, the
version it speaks (the page's, which the suite's self-test reads there and gives it). Played by
tests/conformance_test.py, never by OST.
"""

import json
import os
import select
import socket
import subprocess
import sys
import tempfile
import time

# Each fault, the one check of the suite it must turn red.
FAULTS = {
    "register-lib": "register",        # its `lib` is not the one received
    "register-envelope": "register",   # its `envelope` the page's version plus one
    "register-module": "register",     # its `module` is not the name received
    "register-order": "register",      # a `log` between `register` and `aa`
    "refusal-slow": "refusal",         # a terminate before any requestDump: it exits 3 s after
    "refusal-orphan": "refusal",       # a terminate before any requestDump: it leaves a process behind
    "dump-type": "dump",               # an element of a type the page does not name
    "requests-id": "requests",         # `dumpAnswer` with the id 0, whatever it answers
    "requests-silent": "requests",     # the second requestDump left without an answer
    "rest-form": "rest",               # its restore without `changed`
    "rest-stays": "rest",              # it accepts to rest, and goes on
    "rest-no-retry": "rest",           # it refuses to rest, without `retryMs`
    "wake-keeps-file": "wake",         # back from a rest, its restore file read, not deleted
    "wake-no-ready": "wake",           # back from a rest, no `ready`
    "wake-ready-twice": "wake",        # back from a rest, `ready` twice
    "wake-ready-early": "wake",        # back from a rest, `ready` before its `aa`
    "terminate-orphan": "terminate",   # a terminate once it answered a requestDump: it leaves a process behind
    "fall-stays": "fall",              # its socket closed, it goes on
    "fall-orphan": "fall",             # its socket closed, it exits and leaves a process behind
    "messages-space": "messages",      # a `log` written with spaces
    "messages-kind": "messages",       # a message of a kind the page does not describe
}
FAULT = os.environ.get("CONFORMANCE_FAULT", "")
LIB = next((a.split("=", 1)[1] for a in sys.argv if a.startswith("--module-worker-lib=")), "")
if os.environ.get("CONFORMANCE_FAULT_LIB", LIB) != LIB:
    FAULT = ""  # the fault is another module's
if FAULT and FAULT not in FAULTS and FAULT != "listens":
    sys.exit(f"conformance_worker: unknown fault {FAULT}")


def arguments():
    args, flags = {}, set()
    for a in sys.argv[1:]:
        if a.startswith("--") and "=" in a:
            key, value = a[2:].split("=", 1)
            args[key] = value
        elif a.startswith("--"):
            flags.add(a[2:])
    return args, flags


def compact(obj):
    return json.dumps(obj, separators=(",", ":"), ensure_ascii=False)


class Worker:
    def __init__(self):
        self.args, self.flags = arguments()
        self.lib = self.args["module-worker-lib"]
        self.name = self.args["module-worker-name"]
        self.profile = self.args.get("module-worker-profile", "")
        self.beat_s = int(self.args["module-worker-beat"]) / 1000
        self.version = int(os.environ.get("CONFORMANCE_ENVELOPE", "0"))
        self.requests = 0
        self.last_activity = time.monotonic()
        self.exposure = 5
        # « --module-worker-restore: a JSON file of the values to restore, written by ostserver, to read then delete »
        restore = self.args.get("module-worker-restore")
        if restore:
            with open(restore) as f:
                values = json.load(f)
            self.exposure = values.get("profile", {}).get("p", {}).get("parms", {}).get("e", {}).get(
                "exposure", {}).get("value", self.exposure)
            if FAULT != "wake-keeps-file":
                os.unlink(restore)
        # « On Linux it is a Unix-domain stream socket whose path is that name in ostserver's temporary directory
        # ($TMPDIR, or /tmp), unless the name is itself an absolute path. »
        path = self.args["module-worker-socket"]
        if not os.path.isabs(path):
            path = os.path.join(os.environ.get("TMPDIR") or tempfile.gettempdir(), path)
        self.sock = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
        self.sock.connect(path)

    def send(self, obj, text=None):
        self.sock.sendall((text or compact(obj)).encode() + b"\n")

    def dump(self):
        """The module's full dump, as a DU gives it (dev-client/structure.en.md)."""
        exposure_type = "integer" if FAULT == "dump-type" else "int"
        return {
            "infos": {"modulelabel": self.name, "description": "a worker of the page", "library": self.lib,
                      "classname": "Fake", "families": []},
            "f": {"name": self.profile, "changed": False},
            "l": {},
            "p": {
                "signals": {"label": "State", "order": "0", "level1": "", "level2": "", "status": 0, "permission": 0,
                            "enabled": True, "badge": False, "showElts": True, "hasprofile": False, "freevalue": "",
                            "rule": 0, "hasGrid": False, "hasGraph": False,
                            "e": {"state": {"type": "light", "label": "State", "order": "0", "hint": "",
                                            "autoupdate": False, "badge": False, "value": 0}}},
                "parms": {"label": "Parameters", "order": "10", "level1": "Fake", "level2": "", "status": 0,
                          "permission": 2, "enabled": True, "badge": False, "showElts": True, "hasprofile": True,
                          "freevalue": "", "rule": 0, "hasGrid": False, "hasGraph": False,
                          "e": {"exposure": {"type": exposure_type, "label": "Exposure", "order": "10", "hint": "",
                                             "autoupdate": False, "badge": False, "directedit": True,
                                             "value": self.exposure, "min": 1, "max": 60, "step": 1, "format": "",
                                             "slider": 0}}},
            },
        }

    def announce(self):
        """« The worker sends register, then the module's full dump as a module event aa » (« The order of a session »)."""
        self.send({"evt": "register", "envelope": self.version + (1 if FAULT == "register-envelope" else 0),
                   "module": self.name + ("-other" if FAULT == "register-module" else ""), "className": "Fake",
                   "lib": self.lib + ("-other" if FAULT == "register-lib" else ""), "profile": self.profile,
                   "families": [], "listens": FAULT == "listens", "reports": True})
        log = {"cmd": "log", "level": 1, "message": "Fake module %1 started", "args": [self.name], "context": self.name}
        if FAULT == "register-order":
            self.send(log)
        resume = "module-worker-resume" in self.flags
        if resume and FAULT == "wake-ready-early":
            self.send({"cmd": "ready"})
        dump = self.dump()
        evt = "aa-dump all data"
        self.send({"evt": evt, "evtInt": 1, "module": self.name, "prop": "", "elt": "", "line": 0, "dump": dump,
                   "clientJson": {evt: {self.name: dump}}, "otherEvtModule": self.name, "otherEvtProp": "",
                   "otherEvtElt": "", "otherEvtLine": 0})
        if FAULT == "messages-space":
            self.send(log, text=json.dumps(log))
        elif FAULT != "register-order":
            self.send(log)
        if FAULT == "messages-kind":
            self.send({"cmd": "hello"})
        if resume and FAULT not in ("wake-no-ready", "wake-ready-early"):
            self.send({"cmd": "ready"})
            if FAULT == "wake-ready-twice":
                self.send({"cmd": "ready"})

    def handle(self, msg):
        cmd = msg.get("cmd")
        if cmd == "terminate":
            if FAULT == "refusal-slow" and self.requests == 0:
                time.sleep(3)
            if FAULT == "terminate-orphan" and self.requests > 0 or FAULT == "refusal-orphan" and self.requests == 0:
                self.orphan()
            os._exit(0)
        if cmd == "requestDump":
            self.requests += 1
            if FAULT == "requests-silent" and self.requests == 2:
                return
            self.send({"cmd": "dumpAnswer", "id": 0 if FAULT == "requests-id" else msg["id"], "dump": self.dump()})
        elif cmd == "rest":
            idle_ms = (time.monotonic() - self.last_activity) * 1000
            if FAULT == "rest-no-retry":
                self.send({"cmd": "restAnswer", "accepted": False})
                return
            if idle_ms < msg["afterMs"]:
                self.send({"cmd": "restAnswer", "accepted": False, "retryMs": int(msg["afterMs"] - idle_ms) + 1})
                return
            restore = {"profile": {"p": {"parms": {"e": {"exposure": {"value": self.exposure}}}}}, "changed": False,
                       "extra": {}}
            if FAULT == "rest-form":
                del restore["changed"]
            self.send({"cmd": "restAnswer", "accepted": True, "dump": self.dump(), "restore": restore})
            if FAULT != "rest-stays":
                os._exit(0)
        elif "ev" in msg and "cmd" not in msg:
            self.last_activity = time.monotonic()  # an order: none comes from the suite

    @staticmethod
    def orphan():
        """A process left behind: a child the worker does not end before its own exit."""
        subprocess.Popen([sys.executable, "-I", "-c", "import time; time.sleep(30)"])

    def run(self):
        self.announce()
        next_beat = time.monotonic() + self.beat_s
        buffer = b""
        while True:
            ready, _, _ = select.select([self.sock], [], [], max(next_beat - time.monotonic(), 0))
            if time.monotonic() >= next_beat:
                self.send({"cmd": "beat"})
                next_beat += self.beat_s
            if not ready:
                continue
            data = self.sock.recv(65536)
            if not data:
                # « A worker whose socket closes exits too. »
                if FAULT == "fall-stays":
                    while True:
                        time.sleep(60)
                if FAULT == "fall-orphan":
                    self.orphan()
                os._exit(0)
            buffer += data
            while b"\n" in buffer:
                line, buffer = buffer.split(b"\n", 1)
                if not line:
                    continue
                try:
                    msg = json.loads(line)
                except ValueError:
                    continue
                if isinstance(msg, dict):
                    self.handle(msg)


if __name__ == "__main__":
    Worker().run()
