#!/usr/bin/env python3
# SOURCE: cyclops — 4_Firmware/ci/shc-line-check.py, the hand controller of an image on a serial line, without a mount
# AUTHOR: engineer
# DATE: 2026-10-16 (#109; the restart under qemu through a preloaded test library: 2026-10-18, #221)
# STATUS: active
#
#   [QEMU_LD_PREFIX=<target>] python3 -I 4_Firmware/ci/shc-line-check.py [--seconds N] -- PROGRAM...
#
# Runs the hand controller (PROGRAM..., e.g. `qemu-aarch64-static -E LD_PRELOAD=<library> -E
# CYCLOPS_SHC_RESTART_QEMU=<qemu> <target>/usr/bin/shc_cyclops_teenastro` with
# QEMU_LD_PREFIX=<target>: the image's, under qemu-user) on the
# simulated HAT, its line `--serial` a pseudo-terminal whose other end nobody answers — a mount
# switched off — and checks:
#   - the program opened the line at 57 600 bauds, 8N1, raw, no flow control (the pseudo-terminal
#     starts cooked, at another rate), and said so;
#   - it sent the identification, `:GVP#`, ten times (setup()'s attempts), and nothing else;
#   - it said the main unit was not identified, and restarted: the program executed again, back on
#     the line, sending `:GVP#` again.
# Under qemu-user the restart (the program executing /proc/self/exe) would be qemu handing the
# host's kernel an aarch64 binary, which it runs only through a binfmt_misc handler; instead, the
# test library ci/shc-restart-preload.c, preloaded in the program (qemu's -E LD_PRELOAD=…), replaces
# that one exec by the exec of the host's qemu (CYCLOPS_SHC_RESTART_QEMU) on the same binary, with
# the same arguments and environment — a host binary, which the kernel runs natively (#221). The
# image's root is given by QEMU_LD_PREFIX, not by -L, and the preload by -E into the program's
# environment, so that the restarted program finds its libraries and is preloaded again. Without
# the library, the restart fails there ("Exec format error") and this check fails. Prints what it
# saw; exits 1 if a check fails. Used by ci/image-shc.sh.

import os
import pty
import select
import socket
import subprocess
import sys
import tempfile
import termios
import time


def free_port():
    s = socket.socket()
    s.bind(("127.0.0.1", 0))
    port = s.getsockname()[1]
    s.close()
    return port


def main():
    args = sys.argv[1:]
    seconds = 60
    if args[:1] == ["--seconds"]:
        seconds = int(args[1])
        args = args[2:]
    if args[:1] == ["--"]:
        args = args[1:]
    if not args:
        print("usage: shc-line-check.py [--seconds N] -- PROGRAM...", file=sys.stderr)
        return 2

    master, slave = pty.openpty()
    name = os.ttyname(slave)
    # Cooked, at 9600 bauds: what the program must change.
    t = termios.tcgetattr(slave)
    t[4] = t[5] = termios.B9600
    t[3] |= termios.ICANON | termios.ECHO
    termios.tcsetattr(slave, termios.TCSANOW, t)

    work = tempfile.mkdtemp()
    log_path = os.path.join(work, "shc.log")
    with open(log_path, "w") as log:
        proc = subprocess.Popen(args + ["--serial", name, "--hat", "sim", "--sim-control", str(free_port()),
                                        "--eeprom", os.path.join(work, "eeprom.bin")],
                                stdout=log, stderr=subprocess.STDOUT, stdin=subprocess.DEVNULL)
    wire = b""
    end = time.time() + seconds
    raw_seen = None
    while time.time() < end:
        r, _, _ = select.select([master], [], [], 0.2)
        if r:
            try:
                wire += os.read(master, 4096)
            except OSError:
                pass
        text = open(log_path, errors="replace").read()
        if raw_seen is None and "is open:" in text:
            a = termios.tcgetattr(master)
            raw_seen = (a[4] == termios.B57600 and a[5] == termios.B57600
                        and not a[3] & (termios.ICANON | termios.ECHO | termios.ISIG)
                        and not a[1] & termios.OPOST
                        and (a[2] & termios.CSIZE) == termios.CS8
                        and not a[2] & (termios.PARENB | termios.CSTOPB))
        if proc.poll() is not None:
            break
        if "restarts so far 1" in text and wire.count(b":GVP#") > 10:
            break
    proc.kill()
    proc.wait()
    text = open(log_path, errors="replace").read()
    frames = [f + "#" for f in wire.decode("ascii", "replace").split("#") if f]

    failures = []
    if "is open: 57600 bauds, 8N1, raw, no flow control" not in text:
        failures.append("the program did not say it opened the line at 57600 bauds, 8N1, raw")
    if raw_seen is not True:
        failures.append("the line is not at 57600 bauds, 8N1, raw after the program opened it")
    if frames[:10] != [":GVP#"] * 10 or any(f != ":GVP#" for f in frames):
        failures.append("the program did not send :GVP# ten times, and nothing else: %r" % frames[:20])
    if "restarts so far 1" not in text or len(frames) <= 10:
        failures.append("the program did not restart and come back on the line (status %s)" % proc.returncode)
    if "shc: the main unit was not identified" not in text:
        failures.append("the program did not say the main unit was not identified")
    if "shc: restart 1: the main unit not identified by setup()" not in text:
        failures.append("the program did not ask for its restart")
    print("the line: %s at 57600 bauds, 8N1, raw: %s" % (name, "yes" if raw_seen else "no"))
    print("frames on the line, nobody answering: %d, all :GVP#: %s" % (len(frames), all(f == ":GVP#" for f in frames)))
    for line in text.splitlines():
        if line.startswith("shc: the line") or "not identified" in line or "restart" in line:
            print("  " + line)
    if failures:
        print("--- the program's log", file=sys.stderr)
        print(text, file=sys.stderr)
        for f in failures:
            print("shc-line-check: " + f, file=sys.stderr)
        return 1
    print("shc-line-check: passed")
    return 0


if __name__ == "__main__":
    sys.exit(main())
