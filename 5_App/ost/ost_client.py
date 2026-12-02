#!/usr/bin/env python3
"""A client of OST's WebSocket protocol, as OST's web front speaks it (front/core/connection.js
upstream), and the checks of the bench's nominal run.

    ost_client.py [--host H] [--port P] --expect-modules A,B [--navigator NAME] [--goto]
                  [--shoot NAME] [--webroot DIR] [--timeout S]

1. Asks for the full dump (DU) and reads the modules the server describes ({"d": {"m": {...}}}).
   Every module of --expect-modules must be there, and no other but OST's own GlobalDatastore.
2. --navigator: waits for the position of that module's mount (RA, DEC), the mirror of the mount's
   EQUATORIAL_EOD_COORD it holds (giveMeMountControls()): the navigator sees the mount.
3. --goto: selects a target 3 h of RA and 20 degrees of declination away (target.targetname,
   targetra, targetde, as the planetarium does on a tap), sends actions.gototarget, and waits until
   the mount has stopped, its position read in fresh dumps: it must have ended within
   GOTO_TOLERANCE_DEG of the target; then waits for the end of what follows a goto in OST (a
   capture, a plate solving that fails).
4. --shoot NAME: sends NAME's actions.shoot (the inspector's single shot) and waits for the image
   it publishes: an `image` property whose urljpeg is set, after the shot; with --webroot, that
   file must be there, a JPEG.

Prints what it saw; exits 0 when every check passed, 1 when one failed. Standard library only: a
minimal RFC 6455 client (text frames, masked, no extensions).
"""

import argparse
import base64
import json
import math
import os
import socket
import struct
import sys
import time

# How close to the target a goto must bring the mount, in degrees. The target is given to OST in
# J2000; OST sends the mount its place of the day (precession, nutation, aberration: about 0.1
# degree for the bench's targets in 2026), and INDI 2.2.4's simulator stops where it is sent
# (README.md, the nominal run, point 3). The start is 20 degrees away.
GOTO_TOLERANCE_DEG = 1.0


class WebSocket:
    def __init__(self, host, port, timeout):
        self.sock = socket.create_connection((host, port), timeout=timeout)
        key = base64.b64encode(os.urandom(16)).decode()
        request = (
            f"GET / HTTP/1.1\r\nHost: {host}:{port}\r\nUpgrade: websocket\r\n"
            f"Connection: Upgrade\r\nSec-WebSocket-Key: {key}\r\nSec-WebSocket-Version: 13\r\n\r\n"
        )
        self.sock.sendall(request.encode())
        response = b""
        while b"\r\n\r\n" not in response:
            chunk = self.sock.recv(4096)
            if not chunk:
                raise ConnectionError("the server closed the connection during the handshake")
            response += chunk
        head, rest = response.split(b"\r\n\r\n", 1)
        self.buffer = bytearray(rest)
        if b" 101 " not in head.split(b"\r\n", 1)[0]:
            raise ConnectionError(f"handshake refused: {head.decode(errors='replace')}")
        self.fragments = b""

    def close(self):
        try:
            self.sock.close()
        except OSError:
            pass

    def send(self, obj):
        payload = json.dumps(obj, separators=(",", ":")).encode()
        header = bytearray([0x81])
        n = len(payload)
        if n < 126:
            header.append(0x80 | n)
        elif n < 65536:
            header.append(0x80 | 126)
            header += struct.pack("!H", n)
        else:
            header.append(0x80 | 127)
            header += struct.pack("!Q", n)
        mask = os.urandom(4)
        self.sock.sendall(bytes(header) + mask + bytes(b ^ mask[i % 4] for i, b in enumerate(payload)))

    def _frame(self):
        """The frame at the head of the buffer, (its first byte, its payload), taken from the buffer
        only once it is whole; None while it is not. A read that times out in the middle of a frame
        (a large dump arriving in several reads) thus leaves the buffer as it was."""
        buf = self.buffer
        if len(buf) < 2:
            return None
        b0, b1 = buf[0], buf[1]
        n, at = b1 & 0x7F, 2
        if n == 126:
            if len(buf) < 4:
                return None
            n, at = struct.unpack("!H", buf[2:4])[0], 4
        elif n == 127:
            if len(buf) < 10:
                return None
            n, at = struct.unpack("!Q", buf[2:10])[0], 10
        mask = None
        if b1 & 0x80:
            if len(buf) < at + 4:
                return None
            mask, at = bytes(buf[at:at + 4]), at + 4
        if len(buf) < at + n:
            return None
        payload = bytes(buf[at:at + n])
        del buf[:at + n]
        if mask:
            payload = bytes(b ^ mask[i % 4] for i, b in enumerate(payload))
        return b0, payload

    def receive(self):
        """The next complete text message (str), or None on a timeout."""
        try:
            while True:
                frame = self._frame()
                if frame is None:
                    chunk = self.sock.recv(65536)
                    if not chunk:
                        raise ConnectionError("the server closed the connection")
                    self.buffer += chunk
                    continue
                b0, payload = frame
                opcode = b0 & 0x0F
                if opcode == 0x8:
                    raise ConnectionError("the server closed the WebSocket")
                if opcode == 0x9:  # ping: answer pong
                    self.sock.sendall(bytes([0x8A, 0x80 | len(payload)]) + b"\0\0\0\0" + payload)
                    continue
                if opcode in (0x1, 0x2, 0x0):
                    self.fragments += payload
                    if b0 & 0x80:
                        message, self.fragments = self.fragments, b""
                        return message.decode(errors="replace")
        except socket.timeout:
            return None


def find_key(node, name):
    """Every value of a key `name` anywhere in a JSON tree."""
    found = []
    if isinstance(node, dict):
        for key, value in node.items():
            if key == name:
                found.append(value)
            found += find_key(value, name)
    elif isinstance(node, list):
        for value in node:
            found += find_key(value, name)
    return found


def element_value(prop, element):
    """An element's value in a property's JSON: {"value": x} in a dump, x alone in some events."""
    if isinstance(prop, dict) and isinstance(prop.get("e"), dict):
        value = prop["e"].get(element)
        if isinstance(value, dict):
            value = value.get("value")
        return value
    return None


def separation(ra1, dec1, ra2, dec2):
    """Angular distance in degrees; RA in hours, DEC in degrees."""
    a1, d1, a2, d2 = (math.radians(x) for x in (ra1 * 15, dec1, ra2 * 15, dec2))
    c = math.sin(d1) * math.sin(d2) + math.cos(d1) * math.cos(d2) * math.cos(a1 - a2)
    return math.degrees(math.acos(max(-1.0, min(1.0, c))))


class Ost:
    """One connection to ostserver, and what it has said: the modules of the last dump, and per
    module the last value seen of each property's elements (dump and events alike)."""

    def __init__(self, host="127.0.0.1", port=9624, timeout=2.0, log=print):
        self.ws = WebSocket(host, port, timeout)
        self.log = log
        self.modules = None  # the module names of the last dump
        self.last_dump = None  # the body of the last dump, {"m": {...}}
        self.values = {}  # module -> property -> element -> value
        self.seen = []  # (time, module, property) of every property event, in order
        self.events = []  # (event, [the modules it names]) of every message, in order
        self.prop_events = []  # (event, module, property) of every message but a dump, in order
        self.lovs = {}  # module -> list -> its values ({key: label}), as the last dump or event said
        # (module, list) -> [(time.time(), event, its values)...]: every value lovs was given, in order.
        self.lov_history = {}
        # (module, property, element) -> [(time, value)...]: every value seen of the elements
        # watch() names, dump and events alike, in order.
        self.history = {}
        # When a list: every message received from now on, as it came (decoded), with its time.
        self.raw = None

    def watch(self, module, prop, element):
        """From now on, every value of that element is kept in history, with the time it came."""
        self.history.setdefault((module, prop, element), [])

    def close(self):
        self.ws.close()

    def send(self, obj):
        self.ws.send(obj)

    def _absorb(self, event, body):
        if event == "d":
            mods = body.get("m") if isinstance(body.get("m"), dict) else {}
            self.modules = sorted(mods.keys())
            self.last_dump = body
        else:
            mods = body
        now = time.monotonic()
        for module, content in mods.items():
            # A module's lists (`l`): every one in a dump, the one that changed in an `lc`; a list
            # without values comes without its `values`.
            if isinstance(content, dict) and isinstance(content.get("l"), dict):
                for key, lov in content["l"].items():
                    if isinstance(lov, dict):
                        values = lov.get("values")
                        self.lovs.setdefault(module, {})[key] = dict(values) if isinstance(values, dict) else {}
                        self.lov_history.setdefault((module, key), []).append(
                            (time.time(), event, dict(values) if isinstance(values, dict) else {}))
            if not isinstance(content, dict) or not isinstance(content.get("p"), dict):
                continue
            for prop, pbody in content["p"].items():
                if not isinstance(pbody, dict):
                    continue
                self.seen.append((now, module, prop))
                if event != "d":
                    self.prop_events.append((event, module, prop))
                elements = pbody.get("e")
                if isinstance(elements, dict):
                    store = self.values.setdefault(module, {}).setdefault(prop, {})
                    for element, value in elements.items():
                        if isinstance(value, dict) and "value" in value:
                            value = value["value"]
                        store[element] = value
                        kept = self.history.get((module, prop, element))
                        if kept is not None:
                            kept.append((now, value))

    def pump(self, seconds, until=lambda: False):
        """Reads messages for up to `seconds`, until `until()` holds; returns until()."""
        deadline = time.monotonic() + seconds
        while time.monotonic() < deadline:
            text = self.ws.receive()
            if text is not None:
                try:
                    message = json.loads(text)
                except ValueError:
                    message = None
                if self.raw is not None:
                    self.raw.append((time.time(), message))
                if isinstance(message, dict):
                    for event, body in message.items():
                        if isinstance(body, dict):
                            self.events.append((event, sorted(body.keys())))
                            self._absorb(event, body)
            if until():
                return True
        return until()

    def dump(self, seconds=10.0):
        """Asks for the full dump; returns the module names, or None without an answer."""
        self.modules = None
        self.send({"DU": {"language": "en"}})
        self.pump(seconds, lambda: self.modules is not None)
        return self.modules

    def value(self, module, prop, element):
        return self.values.get(module, {}).get(prop, {}).get(element)

    def set_value(self, module, prop, element, value):
        self.send({"SV": {"m": {module: {"p": {prop: {"e": {element: value}}}}}}})

    def mount_position(self, navigator):
        # The mount's position as the navigator holds it: the mirror of its mount's EQUATORIAL_EOD_COORD
        # (giveMeMountControls()), named after the mount of its devices; its own mountposition, which said
        # the same, is gone since OST's aa1a7f63.
        mount = self.value(navigator, "devices", "mount")
        if not isinstance(mount, str) or not mount:
            return None
        ra = self.value(navigator, mount + "EQUATORIAL_EOD_COORD", "RA")
        dec = self.value(navigator, mount + "EQUATORIAL_EOD_COORD", "DEC")
        if isinstance(ra, (int, float)) and isinstance(dec, (int, float)) and (ra, dec) != (0, 0):
            return float(ra), float(dec)
        return None

    def wait_mount(self, navigator, seconds):
        self.pump(seconds, lambda: self.mount_position(navigator) is not None)
        return self.mount_position(navigator)

    def goto(self, navigator, seconds):
        """A goto 3 h and 20 degrees away, until the mount has stopped within GOTO_TOLERANCE_DEG
        of the target (two fresh dumps in a row give it the same position there), or `seconds`;
        returns (reached, start, end, target): reached when the mount ended within
        GOTO_TOLERANCE_DEG of the target. The target is sent once the navigator holds it (its
        three values in a fresh dump), the goto then; the duration of the wait is logged.

        The position is read in a fresh dump every second, not from OST's events: the navigator
        stores the mount's RA and DEC at each update of the mount's EQUATORIAL_EOD_COORD, but
        broadcasts them only when DEC changes (`setValue(dec, true)` emits on a change only,
        `setValue(ra, false)` never). Once the declination axis has arrived, the rest of the
        slew in RA sends no event; still events do not mean a still mount. Nor does a position
        unchanged for a while: a loaded machine can leave a dump unanswered or the simulator's
        position unchanged for seconds while the mount is still on its way (CI run 5251, 45 s to
        go, the goto ended before its target), so only the target reached ends the wait early."""
        t0 = time.monotonic()
        start = self.wait_mount(navigator, seconds)
        if start is None:
            return False, None, None, None
        target = ((start[0] + 3.0) % 24.0, start[1] + 20.0 if start[1] < 50.0 else start[1] - 20.0)
        self.set_value(navigator, "target", "targetname", "ost-bench")
        self.set_value(navigator, "target", "targetra", target[0])
        self.set_value(navigator, "target", "targetde", target[1])
        deadline = time.monotonic() + seconds

        def held():
            return (self.value(navigator, "target", "targetname") == "ost-bench"
                    and isinstance(self.value(navigator, "target", "targetra"), (int, float))
                    and abs(self.value(navigator, "target", "targetra") - target[0]) < 1e-6
                    and isinstance(self.value(navigator, "target", "targetde"), (int, float))
                    and abs(self.value(navigator, "target", "targetde") - target[1]) < 1e-6)
        while time.monotonic() < deadline and not self.pump(1.0, held):
            self.dump(5.0)
        self.set_value(navigator, "actions", "gototarget", True)
        last = start
        while time.monotonic() < deadline:
            self.pump(1.0)
            if self.dump(5.0) is None:
                continue
            here = self.mount_position(navigator)
            if here is None:
                continue
            if separation(*here, *target) <= GOTO_TOLERANCE_DEG and separation(*here, *last) <= 1e-4:
                break
            last = here
        end = self.mount_position(navigator)
        reached = end is not None and separation(*end, *target) <= GOTO_TOLERANCE_DEG
        self.log(f"goto of {navigator}: waited {time.monotonic() - t0:.2f} s of {seconds} s for the mount stopped "
                 f"at its target{'' if reached else ' - NOT SEEN'}")
        return reached, start, end, target

    def wait_idle(self, module, action, seconds):
        """Waits until `module`'s actions.<action> is back to false (the action is over). The
        state is read in a fresh dump every 2 s: OST does not always send it (the navigator puts
        gototarget back without an event when its solve fails)."""
        deadline = time.monotonic() + seconds
        while time.monotonic() < deadline:
            if self.pump(2.0, lambda: self.value(module, "actions", action) is False):
                return True
            self.dump(5.0)
        return self.value(module, "actions", action) is False

    def shoot(self, module, seconds, webroot=None):
        """The module's single shot; returns (image url or None, why not)."""
        start = time.monotonic()
        before = len(self.seen)
        self.set_value(module, "actions", "shoot", True)

        def published():
            for when, mod, prop in self.seen[before:]:
                if mod == module and prop == "image":
                    url = self.value(module, "image", "image")
                    url = url.get("urljpeg") if isinstance(url, dict) else None
                    if url:
                        return url
            return None

        if not self.pump(seconds, lambda: published() is not None):
            return None, f"no image published by {module} within {seconds:.0f} s"
        url = published()
        if webroot:
            path = os.path.join(webroot, url)
            try:
                with open(path, "rb") as f:
                    magic = f.read(3)
                mtime = os.path.getmtime(path)
            except OSError as e:
                return None, f"{module} published {url}, but {path}: {e}"
            if magic != b"\xff\xd8\xff":
                return None, f"{module} published {url}, but {path} is not a JPEG"
            if time.time() - mtime > time.monotonic() - start + 5:
                return None, f"{module} published {url}, but {path} is older than the shot"
        return url, None


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--host", default="127.0.0.1")
    parser.add_argument("--port", type=int, default=9624)
    parser.add_argument("--expect-modules", required=True, help="comma-separated module names")
    parser.add_argument("--navigator", help="the navigator module: its mount must be seen")
    parser.add_argument("--goto", action="store_true", help="the navigator's goto must move the mount")
    parser.add_argument("--shoot", help="a module whose single shot must publish its image")
    parser.add_argument("--webroot", help="OST's webroot, where the image must be")
    parser.add_argument("--timeout", type=float, default=120.0, help="seconds for each wait")
    args = parser.parse_args()

    def say(text):
        print(f"ost-client: {text}", flush=True)

    try:
        ost = Ost(args.host, args.port)
    except OSError as e:
        say(f"FAIL: cannot connect to ws://{args.host}:{args.port}: {e}")
        return 1
    say(f"connected to ws://{args.host}:{args.port}")
    ok = True

    modules = ost.dump(30.0)
    if modules is None:
        say("FAIL: no answer to the full dump (DU)")
        return 1
    expected = [m for m in args.expect_modules.split(",") if m]
    say(f"modules described by the server: {', '.join(modules) or 'none'}")
    for name in expected:
        if name not in modules:
            say(f"FAIL: module {name} is not there")
            ok = False
    others = sorted(set(modules) - set(expected) - {"GlobalDatastore"})
    if others:
        say(f"FAIL: modules that are not expected: {', '.join(others)}")
        ok = False

    if args.navigator:
        position = ost.wait_mount(args.navigator, args.timeout)
        if position is None:
            say(f"FAIL: {args.navigator} never reported the mount's position (mount not seen)")
            ok = False
        else:
            say(f"{args.navigator} sees the mount at RA {position[0]:.4f} h, DEC {position[1]:.4f} deg")
            if args.goto:
                reached, start, end, target = ost.goto(args.navigator, args.timeout)
                say(f"goto RA {target[0]:.4f} h, DEC {target[1]:.4f} deg: the mount at RA {end[0]:.4f} h, "
                    f"DEC {end[1]:.4f} deg, {separation(*start, *end):.2f} deg from where it was, "
                    f"{separation(*end, *target):.2f} deg from the target")
                if not reached:
                    say(f"FAIL: the goto did not bring the mount within {GOTO_TOLERANCE_DEG} deg of the target")
                    ok = False
                # What follows a goto in OST: a capture, then plate solving to centre, which fails
                # here (no index files); its end puts gototarget back to false.
                if not ost.wait_idle(args.navigator, "gototarget", args.timeout):
                    say(f"FAIL: {args.navigator}'s goto never ended (actions.gototarget still set)")
                    ok = False

    if args.shoot:
        url, why = ost.shoot(args.shoot, args.timeout, args.webroot)
        if url is None:
            say(f"FAIL: {why}")
            ok = False
        else:
            say(f"{args.shoot}'s shot published its image: {url}")
        if not ost.wait_idle(args.shoot, "shoot", args.timeout):
            say(f"FAIL: {args.shoot}'s shot never ended (actions.shoot still set)")
            ok = False

    ost.close()
    say("all checks passed" if ok else "FAILED")
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
