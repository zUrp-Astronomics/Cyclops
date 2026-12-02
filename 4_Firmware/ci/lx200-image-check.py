#!/usr/bin/env python3
# SOURCE: cyclops — 4_Firmware/ci/lx200-image-check.py, the image's LX200 server and spy, run and asked
# AUTHOR: engineer
# DATE: 2026-10-17 (#131)
# STATUS: active
#
#   python3 -I 4_Firmware/ci/lx200-image-check.py --bin-dir DIR [--wrap 'qemu-aarch64-static -L ROOT']
#
# Played by ci/image-shc.sh on the image's programs, under qemu-user: runs cyclops-lx200 (from
# DIR) on two ports of 127.0.0.1 at a known position, and cyclops-lx200-spy in front of the first;
# asks the server `:GVP#`, `:GR#`, `:GD#` as Stellarium would, on its two ports, then through the
# spy; checks the replies, and that both journals (their standard output) hold what went each way.
# On a PC, the host's build: --bin-dir 4_Firmware/target/debug, no --wrap.
#
# Prints one line saying what it saw; exits 1, saying why, on any failure.

import argparse
import shlex
import socket
import subprocess
import sys
import time

POSITION = "83.633333,22.014444"  # M1, J2000: 05:34:32 +22*00:52
EXPECTED = [(b"#:GVP#", b"Cyclops#"), (b"#:GR#", b"05:34:32#"), (b"#:GD#", b"+22*00:52#")]


def free_port():
    with socket.socket() as s:
        s.bind(("127.0.0.1", 0))
        return s.getsockname()[1]


def ask(port, frame, want, deadline):
    """Connects (retrying until the deadline, qemu starts slowly), sends, reads up to '#'."""
    while True:
        try:
            with socket.create_connection(("127.0.0.1", port), timeout=5) as s:
                s.sendall(frame)
                got = b""
                while not got.endswith(b"#"):
                    chunk = s.recv(64)
                    if not chunk:
                        break
                    got += chunk
                if got != want:
                    sys.exit(f"lx200-image-check: {frame!r} on port {port}: {got!r}, not {want!r}")
                return
        except (ConnectionRefusedError, socket.timeout, ConnectionResetError) as e:
            if time.monotonic() > deadline:
                sys.exit(f"lx200-image-check: nothing answers on port {port}: {e}")
            time.sleep(0.2)


def main():
    p = argparse.ArgumentParser()
    p.add_argument("--bin-dir", required=True)
    p.add_argument("--wrap", default="")
    a = p.parse_args()
    wrap = shlex.split(a.wrap)
    p1, p2, p3 = free_port(), free_port(), free_port()
    server = subprocess.Popen(
        wrap + [f"{a.bin_dir}/cyclops-lx200", "--position", POSITION, "--site", "48.85,2.35",
                "--listen", f"127.0.0.1:{p1}", "--listen", f"127.0.0.1:{p2}"],
        stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
    spy = subprocess.Popen(
        wrap + [f"{a.bin_dir}/cyclops-lx200-spy", "--listen", f"127.0.0.1:{p3}", "--to", f"127.0.0.1:{p1}"],
        stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
    try:
        deadline = time.monotonic() + 60
        for port in (p1, p2, p3):
            for frame, want in EXPECTED:
                ask(port, frame, want, deadline)
        time.sleep(0.5)
    finally:
        for proc in (spy, server):
            proc.terminate()
    out_server = server.communicate(timeout=10)[0].decode(errors="replace")
    out_spy = spy.communicate(timeout=10)[0].decode(errors="replace")
    for name, out, ports in (("server", out_server, (p1, p2)), ("spy", out_spy, (p3,))):
        for port in ports:
            for frame, want in EXPECTED:
                for kind, data in (("rx", frame), ("tx", want)):
                    needle = f" {port} c"
                    line = f' {kind} "{data.decode()}"'
                    if not any(needle in l and l.endswith(line) for l in out.splitlines()):
                        sys.exit(f"lx200-image-check: the {name}'s journal has no{line} on port {port}:\n{out}")
    version = next((l for l in out_server.splitlines() if "cyclops-lx200 " in l), "")
    print(f"LX200 server and spy run: :GVP# :GR# :GD# answered on two ports of the server and through the spy, "
          f"both journals holding each frame and reply ({version.split(' note ', 1)[-1][:60]}…)")


if __name__ == "__main__":
    main()
