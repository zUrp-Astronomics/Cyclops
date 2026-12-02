#!/usr/bin/env python3
"""The bench's part `gotoend` (ost_bench.py): a relay between indiserver and the telescope's driver.

    stale_position.py RECORD DRIVER [ARG...]

Started by indiserver in place of the driver (an `indi_simulator_telescope` first on its PATH), it runs DRIVER
on a socket pair of its own and relays every message between the two, whole, in the order each side sent it.
One thing more: before it hands the driver a goto (a newNumberVector of EQUATORIAL_EOD_COORD), it sends
indiserver again the last setNumberVector of EQUATORIAL_EOD_COORD the driver sent, as it was — the position
and the state of the mount at rest. A driver sends that vector on a period of its own: the copy is the one
that falls between a client's goto and the driver's reading of it, where it lasts a millisecond and comes
now and then, put there at every goto.

RECORD gets one line per event, the wall clock first (time.time()): `goto` at each goto handed to the driver,
`stale <state>` at each copy sent before it, `set <state>` at each setNumberVector of EQUATORIAL_EOD_COORD the
driver sent. Standard library only; the driver's standard error is its own (indiserver's).
"""

import os
import re
import selectors
import socket
import subprocess
import sys
import time

VECTOR = b"EQUATORIAL_EOD_COORD"
START = re.compile(rb"<([A-Za-z]+)")
STATE = re.compile(rb"""state=["']([A-Za-z]+)["']""")
NAME = re.compile(rb"""name=["']([^"']*)["']""")


def elements(buffer):
    """The whole elements at the head of `buffer` and what is left after them."""
    out = []
    while True:
        stripped = buffer.lstrip()
        match = START.match(stripped)
        if not match:
            # Not an element (none is expected): passed on as it is, up to the next one.
            cut = stripped.find(b"<", 1) if stripped[:1] == b"<" else stripped.find(b"<")
            if not stripped or (stripped[:1] == b"<" and cut < 0):
                return out, stripped
            out.append(stripped if cut < 0 else stripped[:cut])
            buffer = b"" if cut < 0 else stripped[cut:]
            continue
        head_end = stripped.find(b">")
        if head_end < 0:
            return out, stripped
        if stripped[head_end - 1:head_end] == b"/":
            end = head_end + 1
        else:
            close = stripped.find(b"</" + match.group(1), head_end)
            end = stripped.find(b">", close) + 1 if close >= 0 else 0
            if end <= 0:
                return out, stripped
        out.append(stripped[:end])
        buffer = stripped[end:]


def head(element):
    """The start tag of an element: its name, the vector it names, its state."""
    tag = element[:element.find(b">") + 1]
    start, name, state = START.match(element), NAME.search(tag), STATE.search(tag)
    if not start:
        return b"", b"", ""
    return (start.group(1), name.group(1) if name else b"",
            state.group(1).decode() if state else "")


def main():
    record_path, driver = sys.argv[1], sys.argv[2:]
    ours, theirs = socket.socketpair()
    child = subprocess.Popen(driver, stdin=theirs, stdout=theirs, close_fds=True)
    theirs.close()
    record = open(record_path, "a", buffering=1)
    last_set = None
    from_server, from_driver = b"", b""
    selector = selectors.DefaultSelector()
    selector.register(0, selectors.EVENT_READ, "server")
    selector.register(ours, selectors.EVENT_READ, "driver")

    def to_server(data):
        view = memoryview(data)
        while view:
            view = view[os.write(1, view):]

    while True:
        for key, _ in selector.select():
            if key.data == "server":
                data = os.read(0, 65536)
                if not data:
                    ours.close()
                    sys.exit(child.wait())
                done, from_server = elements(from_server + data)
                for element in done:
                    tag, name, _ = head(element)
                    if tag == b"newNumberVector" and name == VECTOR:
                        if last_set is not None:
                            to_server(last_set)
                            record.write(f"{time.time():.3f} stale {head(last_set)[2]}\n")
                        record.write(f"{time.time():.3f} goto\n")
                    ours.sendall(element + b"\n")
            else:
                data = ours.recv(65536)
                if not data:
                    sys.exit(child.wait())
                done, from_driver = elements(from_driver + data)
                for element in done:
                    tag, name, state = head(element)
                    if tag == b"setNumberVector" and name == VECTOR:
                        last_set = element + b"\n"
                        record.write(f"{time.time():.3f} set {state}\n")
                    to_server(element + b"\n")


if __name__ == "__main__":
    main()
