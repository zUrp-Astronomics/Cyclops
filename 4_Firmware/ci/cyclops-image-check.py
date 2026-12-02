#!/usr/bin/env python3
"""The product image's start-up, played under qemu-user on the build machine, as root.

    python3 -I cyclops-image-check.py --root ROOT --qemu QEMU --preload LIB --frames FRAMES [--seconds N]

ROOT is the image's root filesystem as rootfs.ext4 holds it (ci/image-ost.sh extracts it: its users,
their homes and modes are only there, Buildroot making them with the filesystem's image), QEMU the
build machine's qemu-aarch64-static, LIB the bare name, in ROOT's /usr/lib, of
ci/qemu-exec-preload.c compiled for the image, which makes every exec of a program of the image an
exec of QEMU on it (its header says why and how), FRAMES ci/bench-data.sh's manifest of the
synthetic frames, with their pointing.

What it plays, as the card's init would, with the image's own files:
1. the journal: the image's syslogd (BusyBox), on /dev/log, writing to a file of its own;
2. the board's UART: /dev/ttyAMA0, a link to a pseudo-terminal nobody answers, owned as
   /etc/mdev.conf gives it — the liaison's user, the hand controller's group, 0660 (mdev does not
   run here); the hardware
   watchdog: /dev/watchdog0, a plain file, owned as /etc/mdev.conf gives it — the supervisor's
   user, 0600 — which the supervisor writes to as to the device (its feeds `.`, its magic close
   `V`; never a device of the build machine: the check refuses to run if /dev/watchdog0 exists);
3. the collector's directory: the tree's /var/lib/cyclops-collector, its owner and mode checked,
   is given the same owner and mode on the build machine and taken out of the tree — qemu maps a
   path the tree does not hold to the build machine's, and the collector creates its files by
   their absolute path (as the /run directories S41cyclops makes, its files live there; the check
   refuses to run if that directory exists, and removes it at its end);
4. /etc/init.d/S41cyclops start, by the image's BusyBox: the HAT (modprobe and the wait are
   stubbed: there is no kernel module and no HAT here), the directories under /run, the
   supervisor under its user, which starts the liaison, the collector and the hand controller
   under theirs, the hand controller of the fallback in reserve.

What it checks, each failing it (exit 1, the journal printed):
- the supervisor journals its four processes, the fallback's hand controller in reserve, three
  started, and the liaison's and the collector's heartbeats;
- each process runs under its user — the supervisor with CAP_KILL, CAP_SETUID and CAP_SETGID and
  no other (permitted, effective, ambient, bounding), the liaison, the collector and the hand
  controller with no capability at all — no_new_privs set for the four; the liaison in
  cyclops-supervised, the collector in cyclops-supervised and cyclops-liaison-clients;
- the collector connected to the liaison's socket (its line in the journal), and its first file,
  /var/lib/cyclops-collector/session-00000001-000001.cyrec, its own, 0640, read record by record:
  the collector's `boot` with this machine's boot_id (the kernel's, read through qemu), the
  liaison's `hello` (peer `liaison`) and its states;
- only the liaison holds the UART: of every process of the build machine, the liaison alone has the
  pseudo-terminal open, and it wrote on it;
- the liaison's socket: /run/cyclops/liaison.sock, of group cyclops-liaison-clients, 0770; a
  process given that group connects, receives the liaison's hello, subscribes and reads its state:
  the session `searching` — a board never identified, not `mute`; a process of another user
  without the group (the hand controller's, the camera's) is refused;
- the watchdog: the supervisor journals it armed, /dev/watchdog0, 15 s (unverified: a plain file
  publishes no timeout); it is fed while the supervisor runs, and no other process holds it (none it
  starts inherits it; the supervisor's own descriptors are readable by no one in the build's
  container, its feeds show it holds it);
- the journal holds the liaison's and the hand controller's own lines, under their names;
- the liaison killed (SIGKILL), the supervisor journals its death and starts it again, under
  another pid, which beats; the collector, still the same process, records the new run of the
  liaison in its run's second file: its `boot`, then `new_instance`;
- the watchdog still fed after the restart;
- the fallback (7_Docs/contrat-superviseur.md § 7): the liaison killed (SIGKILL) at each of its
  runs until it does not hold — the board absent, it does not fail by itself here —, the
  supervisor journals it once, `err`, with what it stops (the liaison, the relay's hand controller)
  and what it starts (shc-serial); the relay's hand controller stopped, then, after it in the
  journal, the fallback's started under cyclops-shc with no capability; the UART held by it alone,
  each user's processes looked at for 20 s, and it writes the hand controller's frames there
  (`:GVP#`); the liaison not started again, the collector the same process, not stopped;
- /etc/init.d/S41cyclops stop: the supervisor stops its processes, disarms the watchdog (its
  journal line after « every process stopped », the file's last byte its only `V`) and ends; none
  is left;
- the camera's program and the solver, each through the image's setpriv as the README runs them:
  under cyclops-capture, uid and gid its own, no other group, no capability, no_new_privs,
  `cyclops-capture help` answers and that user writes a frame (the first of FRAMES whose database
  the image holds) in its home, /var/lib/cyclops-capture, 0644; under cyclops-solve, the same
  credentials its own, `cyclops-solve solve` reads the image's database and that frame from the
  capture's home and solves it at its pointing (within 0.01°, cyclops-bench's right); that user may
  not write in the capture's home.
Prints one line per check, and the journal's lines it read, for BUILD-INFO.txt.
"""

import argparse
import json
import os
import re
import select
import shlex
import shutil
import signal
import socket
import struct
import subprocess
import sys
import tempfile
import time

CAP_KILL, CAP_SETGID, CAP_SETUID = 5, 6, 7
RECORDS = "/var/lib/cyclops-collector"  # the collector's --dir, /etc/cyclops/supervisor.json's
SUPERVISOR_CAPS = (1 << CAP_KILL) | (1 << CAP_SETGID) | (1 << CAP_SETUID)
GUEST_PATH = "/bin:/sbin:/usr/bin:/usr/sbin"


class Failed(Exception):
    pass


def ids(root):
    """The users and groups of the image, by name: {name: uid}, {name: (gid, members)}."""
    users, groups = {}, {}
    with open(os.path.join(root, "etc/passwd")) as f:
        for line in f:
            p = line.rstrip("\n").split(":")
            if len(p) >= 4:
                users[p[0]] = (int(p[2]), int(p[3]))
    with open(os.path.join(root, "etc/group")) as f:
        for line in f:
            p = line.rstrip("\n").split(":")
            if len(p) >= 4:
                groups[p[0]] = (int(p[2]), [m for m in p[3].split(",") if m])
    return users, groups


def status(pid):
    fields = {}
    with open(f"/proc/{pid}/status") as f:
        for line in f:
            key, _, value = line.partition(":")
            fields[key] = value.strip()
    return fields


def cmdline(pid):
    try:
        with open(f"/proc/{pid}/cmdline", "rb") as f:
            return f.read().replace(b"\0", b" ").decode(errors="replace")
    except OSError:
        return ""


def alive(pid):
    """It runs: not ended, nor a zombie nobody reaped (the build's container has no init that reaps
    the processes S41cyclops leaves to it, as the card's has)."""
    try:
        with open(f"/proc/{pid}/stat") as f:
            return f.read().rsplit(")", 1)[1].split()[0] != "Z"
    except (OSError, IndexError):
        return False


class Journal:
    def __init__(self, path):
        self.path = path

    def lines(self):
        try:
            with open(self.path, errors="replace") as f:
                return f.read().splitlines()
        except FileNotFoundError:
            return []

    def wait(self, pattern, seconds, after=0):
        """The first line from the after-th on that matches pattern, and its index."""
        rx = re.compile(pattern)
        deadline = time.monotonic() + seconds
        while True:
            lines = self.lines()
            for i in range(after, len(lines)):
                m = rx.search(lines[i])
                if m:
                    return m, i
            if time.monotonic() > deadline:
                raise Failed(f"the journal has no line matching {pattern!r} after {seconds} s")
            time.sleep(0.5)


TOLERANCE_DEG = 0.01  # cyclops-bench's: right is within it on ra, dec and roll (bench/src/measure.rs)


def angle_diff(a, b):
    d = abs(a - b) % 360.0
    return min(d, 360.0 - d)


def records(path):
    """The records of a file of the session record (4_Firmware/record/src/format.rs): (source, kind,
    time_ns, seq, payload) for each whole record, in the order written; the checksums are the
    reader's (cyclops_record), not this check's."""
    with open(path, "rb") as f:
        b = f.read()
    if b[:8] != b"CYRECORD":
        raise Failed(f"{path} is not a record file: {b[:16]!r}")
    out, at = [], 16
    while at + 64 <= len(b):
        payload_len, ext_len, time_ns, seq = struct.unpack_from("<IIQQ", b, at)
        source = b[at + 24:at + 40].rstrip(b"\0").decode()
        kind = b[at + 40:at + 56].rstrip(b"\0").decode()
        end = at + 64 + ext_len + payload_len
        if end > len(b):
            break
        out.append((source, kind, time_ns, seq, b[at + 64 + ext_len:end]))
        at = end
    return out


def first_frame(manifest, root):
    """The first frame of bench-data.sh's manifest whose database the image holds: its fields, its
    file on the build machine (path), the database's path in the image (db)."""
    with open(manifest) as f:
        for line in f:
            if line.startswith("#") or not line.strip():
                continue
            frame = dict(field.split("=", 1) for field in line.split())
            db = "/usr/share/cyclops/db/" + os.path.basename(frame["db"])
            if os.path.isfile(os.path.join(root, db.lstrip("/"))):
                frame.update(name=frame["image"], db=db,
                             path=os.path.join(os.path.dirname(os.path.abspath(manifest)), frame["frame"]))
                return frame
    raise Failed(f"no frame of {manifest} has its database in the image's /usr/share/cyclops/db")


# What a shell under a user says of itself before it executes the program: its uid, then the lines
# of its own status that carry its credentials, then a mark; the program's output follows.
SELF = "id -u && grep -E '^(Uid|Gid|Groups|CapPrm|CapEff|CapAmb|NoNewPrivs):' /proc/$$/status && echo '-- the program' && "


def as_user(qemu, root, user, stdin, command, seconds, status=0):
    """The image's setpriv, as the README runs the camera's programs, then a shell of the image
    running SELF and command: the shell's fields, the output after the mark."""
    r = subprocess.run(qemu + ["-0", "/usr/bin/setpriv", os.path.join(root, "usr/bin/setpriv"),
                               f"--reuid={user}", f"--regid={user}", "--init-groups", "--inh-caps=-all", "--nnp",
                               "--", "/bin/sh", "-c", SELF + command],
                       env={"PATH": GUEST_PATH}, stdin=stdin, capture_output=True, text=True, timeout=seconds)
    text = (r.stdout + r.stderr).strip()
    if status is not None and r.returncode != status:
        raise Failed(f"setpriv to {user}, then `{command}`: status {r.returncode}: {text}")
    head, mark, rest = text.partition("-- the program")
    if not mark and status is not None:
        raise Failed(f"a shell under {user} did not say its credentials: {text}")
    lines = head.splitlines()
    fields = {"id": lines[0].strip() if lines else ""}
    for l in lines[1:]:
        key, _, value = l.partition(":")
        fields[key] = value.strip()
    return fields, (rest or text).strip()


def check_creds(user, fields, uid, gid):
    want = (str(uid), f"{uid}\t{uid}\t{uid}\t{uid}", f"{gid}\t{gid}\t{gid}\t{gid}")
    if (fields.get("id"), fields.get("Uid"), fields.get("Gid")) != want:
        raise Failed(f"the shell setpriv gave {user} runs as id {fields.get('id')!r}, Uid {fields.get('Uid')!r}, Gid {fields.get('Gid')!r}")
    for key in ("CapPrm", "CapEff", "CapAmb"):
        if int(fields.get(key, "1"), 16) != 0:
            raise Failed(f"{user}: {key} {fields.get(key)}, not 0")
    if fields.get("NoNewPrivs") != "1":
        raise Failed(f"{user}: NoNewPrivs {fields.get('NoNewPrivs')}")
    if any(g != str(gid) for g in fields.get("Groups", "").split()):
        raise Failed(f"{user} is in other groups than its own: {fields.get('Groups')}")


def connect_as(uid, gid, extra, path, script):
    """Runs script (Python) as uid/gid with the extra groups; its output, its status."""
    r = subprocess.run([sys.executable, "-I", "-c", script, path], user=uid, group=gid,
                       extra_groups=extra, capture_output=True, text=True, timeout=120)
    return r.returncode, (r.stdout + r.stderr).strip()


CLIENT = r"""
import json, socket, sys, time
s = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
try:
    s.connect(sys.argv[1])
except PermissionError as e:
    print("refused:", e); sys.exit(3)
f = s.makefile("rwb")
hello = json.loads(f.readline())
assert hello["type"] == "hello" and hello["peer"] == "liaison", hello
f.write((json.dumps({"type": "hello", "protocol": hello["protocol"], "peer": "image-check", "software": "0"}) + "\n").encode())
f.write((json.dumps({"type": "subscribe", "states": True, "events": False}) + "\n").encode())
f.flush()
deadline = time.monotonic() + 30
while time.monotonic() < deadline:
    m = json.loads(f.readline())
    if m.get("type") == "state":
        b = m["body"]
        print(json.dumps({"protocol": hello["protocol"], "software": hello.get("software"),
                          "session": b["session"], "line": b.get("line"),
                          "handset": {"connected": b.get("handset", {}).get("connected")}}))
        sys.exit(0)
print("no state in 30 s"); sys.exit(4)
"""


# Run as one user: the pids of that user's processes that hold the file argv[1] open, looked at
# again and again for argv[2] seconds (once if 0), as a JSON list.
HOLDERS = r"""
import json, os, sys, time
tty, seconds = sys.argv[1], float(sys.argv[2])
me, found = os.getuid(), set()
end = time.monotonic() + seconds
while True:
    for pid in filter(str.isdigit, os.listdir("/proc")):
        try:
            if os.stat(f"/proc/{pid}").st_uid != me:
                continue
            for fd in os.listdir(f"/proc/{pid}/fd"):
                try:
                    if os.readlink(f"/proc/{pid}/fd/{fd}") == tty:
                        found.add(int(pid))
                except OSError:
                    pass
        except OSError:
            pass
    if time.monotonic() >= end:
        break
    time.sleep(0.02)
print(json.dumps(sorted(found)))
"""


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--root", required=True)
    ap.add_argument("--qemu", required=True)
    ap.add_argument("--preload", required=True)
    ap.add_argument("--frames", required=True, help="bench-data.sh's frames.txt")
    ap.add_argument("--seconds", type=int, default=240, help="the longest wait for one fact")
    a = ap.parse_args()
    root = os.path.abspath(a.root)
    if os.geteuid() != 0:
        print("cyclops-image-check: run as root (the build's container)", file=sys.stderr)
        return 2
    for path in ("/dev/log", "/dev/ttyAMA0", "/dev/watchdog0", "/run/cyclops", "/run/cyclops-liaison",
                 "/run/cyclops-supervisor", RECORDS):
        if os.path.lexists(path):
            print(f"cyclops-image-check: {path} exists on this machine: it would not be the image's", file=sys.stderr)
            return 2

    users, groups = ids(root)
    work = tempfile.mkdtemp(prefix="cyclops-image-check.")
    os.chmod(work, 0o755)
    journal = Journal(os.path.join(work, "messages"))
    pidfile = os.path.join(work, "supervisor.pid")
    procs, master, out = [], None, []
    qemu = [a.qemu, "-L", root, "-E", f"LD_PRELOAD={a.preload}", "-E", f"CYCLOPS_EXEC_QEMU={a.qemu}",
            "-E", f"CYCLOPS_EXEC_ROOT={root}"]
    busybox = os.path.join(root, "bin/busybox")
    exec_log = os.path.join(work, "exec.log")
    with open(exec_log, "w"):
        pass
    os.chmod(exec_log, 0o666)
    env = {"PATH": GUEST_PATH, "MODPROBE": "/bin/true", "DEVICE_WAIT": "0", "PIDFILE": pidfile,
           "CYCLOPS_EXEC_TRACE": exec_log}

    def script(action):
        r = subprocess.run(qemu + ["-0", "/bin/sh", busybox, "/etc/init.d/S41cyclops", action], env=env,
                           capture_output=True, text=True, timeout=a.seconds)
        return r.returncode, (r.stdout + r.stderr).strip()

    def say(line):
        out.append(line)
        print(line, flush=True)

    try:
        # 0. The preload reaches a program of the image under a user of the image, not only root.
        sup_uid, sup_gid = users["cyclops-supervisor"]
        for uid, gid in ((0, 0), (sup_uid, sup_gid)):
            r = subprocess.run(qemu + ["-0", "id", busybox, "-u"], env={"PATH": GUEST_PATH}, user=uid,
                               group=gid, extra_groups=[], capture_output=True, text=True, timeout=60)
            text = (r.stdout + r.stderr).strip()
            if r.returncode != 0 or "ld.so" in text or text != str(uid):
                raise Failed(f"the image's BusyBox, preloaded, under uid {uid}: status {r.returncode}: {text}")
        say(f"preload: {a.preload}, loaded by the image's programs under uid 0 and uid {sup_uid}")

        # 1. The journal.
        procs.append(subprocess.Popen(qemu + ["-0", "syslogd", busybox, "-n", "-O", journal.path],
                                      env={"PATH": GUEST_PATH}, stdout=subprocess.DEVNULL, stderr=subprocess.STDOUT))
        deadline = time.monotonic() + 60
        while not os.path.exists("/dev/log"):
            if time.monotonic() > deadline or procs[0].poll() is not None:
                raise Failed("the image's syslogd did not open /dev/log")
            time.sleep(0.2)
        say("journal: the image's syslogd under qemu, on /dev/log")

        # 1a. What the start's credentials do to a program of the image executing another: setpriv
        # to the supervisor's user, plain, with no_new_privs, with its capabilities, with both; a
        # shell then executes `id -u`. Each said; all four must answer the uid.
        caps = ["--bounding-set=-all,+kill,+setuid,+setgid", "--inh-caps=-all,+kill,+setuid,+setgid",
                "--ambient-caps=+kill,+setuid,+setgid"]
        variants = (("plain", []), ("no_new_privs", ["--nnp"]), ("capabilities", caps), ("both", caps + ["--nnp"]))
        bad = []
        for name, opts in variants:
            r = subprocess.run(qemu + ["-E", f"CYCLOPS_EXEC_TRACE={exec_log}", "-0", "/usr/bin/setpriv",
                                       os.path.join(root, "usr/bin/setpriv"), "--reuid=cyclops-supervisor",
                                       "--regid=cyclops-supervisor", "--init-groups"] + opts +
                               ["--", "/bin/sh", "-c", "id -u"],
                               env={"PATH": GUEST_PATH}, capture_output=True, text=True, timeout=120)
            text = (r.stdout + r.stderr).strip().replace("\n", " | ")
            say(f"setpriv ({name}) then a shell executing id -u: status {r.returncode}: {text}")
            if r.returncode != 0 or text != str(sup_uid):
                bad.append(name)
        if bad:
            raise Failed(f"a shell of the image, under setpriv ({', '.join(bad)}), could not execute a program of the image")

        # 1b. The chain the supervisor is started by, played alone: setpriv with the supervisor's
        # capabilities, then /usr/lib/cyclops/run, then a program, every exec traced.
        r = subprocess.run(qemu + ["-E", f"CYCLOPS_EXEC_TRACE={exec_log}", "-0", "/usr/bin/setpriv", os.path.join(root, "usr/bin/setpriv"),
                                   "--reuid=cyclops-supervisor", "--regid=cyclops-supervisor", "--init-groups",
                                   "--bounding-set=-all,+kill,+setuid,+setgid", "--inh-caps=-all,+kill,+setuid,+setgid",
                                   "--ambient-caps=+kill,+setuid,+setgid", "--nnp", "--",
                                   "/usr/lib/cyclops/run", "chain-check", "cyclops-supervisor", "007", "/bin/sh", "-c", "id -u"],
                           env={"PATH": GUEST_PATH}, capture_output=True, text=True, timeout=a.seconds)
        chain = (r.stdout + r.stderr).strip()
        try:
            m, _ = journal.wait(r"chain-check: (\d+)$", 30)
        except Failed:
            raise Failed(f"setpriv then /usr/lib/cyclops/run, as S41cyclops starts the supervisor: status {r.returncode}, nothing in the journal: {chain}")
        if m.group(1) != str(sup_uid):
            raise Failed(f"the chain ran as uid {m.group(1)}, not {sup_uid}:\n{chain}")
        say(f"chain: setpriv (the supervisor's capabilities) then /usr/lib/cyclops/run: a program under uid {sup_uid}, its output in the journal")

        # 2. The UART: a pseudo-terminal, the liaison's, as mdev would make it.
        master, slave = os.openpty()
        tty = os.ttyname(slave)
        os.close(slave)
        liaison_uid, liaison_gid = users["cyclops-liaison"]
        shc_gid = groups["cyclops-shc"][0]
        os.chown(tty, liaison_uid, shc_gid)
        os.chmod(tty, 0o660)
        os.symlink(tty, "/dev/ttyAMA0")
        say(f"UART: /dev/ttyAMA0 -> {tty}, {liaison_uid}:{shc_gid} 0660 (/etc/mdev.conf's ttyAMA0 line), nobody answering")
        watchdog = "/dev/watchdog0"
        fd = os.open(watchdog, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600)
        os.close(fd)
        os.chown(watchdog, sup_uid, sup_gid)
        os.chmod(watchdog, 0o600)
        say(f"watchdog: {watchdog}, a plain file, {sup_uid}:{sup_gid} 0600 (/etc/mdev.conf's watchdog line)")

        def fed_during(seconds):
            before = os.path.getsize(watchdog)
            time.sleep(seconds)
            return os.path.getsize(watchdog) - before

        # 3. The collector's directory, on the build machine (the docstring, point 3).
        tree_records = os.path.join(root, RECORDS.lstrip("/"))
        st = os.lstat(tree_records)
        col_uid, col_gid = users["cyclops-collector"]
        if (st.st_uid, st.st_gid, st.st_mode & 0o7777) != (col_uid, col_gid, 0o750) or os.listdir(tree_records):
            raise Failed(f"the image's {RECORDS} is {st.st_uid}:{st.st_gid} {st.st_mode & 0o7777:o}, "
                         f"holding {os.listdir(tree_records)}: not the collector's, empty, 0750")
        os.rmdir(tree_records)
        os.mkdir(RECORDS)
        os.chown(RECORDS, col_uid, col_gid)
        os.chmod(RECORDS, 0o750)
        say(f"records: {RECORDS}, the image's {col_uid}:{col_gid} 0750, empty — given the same on the build machine, where the collector's files are created under qemu")
        with open("/proc/sys/kernel/random/boot_id") as f:
            boot_id = f.read().strip()

        # 4. The start.
        rc, text = script("start")
        say(f"S41cyclops start: status {rc}: {text}")
        if rc != 0 or "OK" not in text:
            raise Failed("/etc/init.d/S41cyclops start failed")
        for d, owner, group, mode in (("/run/cyclops", "cyclops-liaison", "cyclops-liaison-clients", 0o2750),
                                      ("/run/cyclops-liaison", "cyclops-liaison", "cyclops-liaison", 0o700),
                                      ("/run/cyclops-supervisor", "cyclops-supervisor", "cyclops-supervised", 0o2750)):
            st = os.stat(d)
            want = (users[owner][0], groups[group][0], mode)
            got = (st.st_uid, st.st_gid, st.st_mode & 0o7777)
            if got != want:
                raise Failed(f"{d} is {got}, not {want}")
        say("/run: cyclops (cyclops-liaison:cyclops-liaison-clients 2750), cyclops-liaison (0700), cyclops-supervisor (cyclops-supervisor:cyclops-supervised 2750)")

        m, _ = journal.wait(r"cyclops-supervisor\[\d+\]: supervising 4 processes \(liaison, collector, shc, shc-serial\), heartbeats on [^;]*; in reserve: shc-serial; fallbacks: liaison replaced by shc-serial \(stopping liaison, shc\)$", a.seconds)
        say("journal: " + m.string)
        m, _ = journal.wait(r"liaison started: pid (\d+), run 1", a.seconds)
        liaison = int(m.group(1))
        m, _ = journal.wait(r"collector started: pid (\d+), run 1", a.seconds)
        collector = int(m.group(1))
        m, _ = journal.wait(r"shc started: pid (\d+), run 1", a.seconds)
        shc = int(m.group(1))
        m, _ = journal.wait(rf"liaison beats: pid {liaison}\b", a.seconds)
        say("journal: " + m.string)
        m, _ = journal.wait(rf"collector beats: pid {collector}\b", a.seconds)
        say("journal: " + m.string)
        with open(pidfile) as f:
            supervisor = int(f.read().strip())

        # Users and capabilities.
        def creds(name, pid, user, caps, *in_groups):
            st = status(pid)
            uid, gid = users[user]
            want_ids = f"{uid}\t{uid}\t{uid}\t{uid}"
            if st["Uid"] != want_ids or st["Gid"] != f"{gid}\t{gid}\t{gid}\t{gid}":
                raise Failed(f"{name} (pid {pid}) runs as Uid {st['Uid']!r}, Gid {st['Gid']!r}, not {user}")
            for key in ("CapPrm", "CapEff", "CapAmb"):
                if int(st[key], 16) != caps:
                    raise Failed(f"{name} (pid {pid}): {key} {st[key]}, not {caps:016x}")
            if st.get("NoNewPrivs") != "1":
                raise Failed(f"{name} (pid {pid}): NoNewPrivs {st.get('NoNewPrivs')}")
            members = st["Groups"].split()
            for group in in_groups:
                if str(groups[group][0]) not in members:
                    raise Failed(f"{name} (pid {pid}) is not in {group}: groups {members}")
            say(f"{name}: pid {pid}, uid {uid} ({user}), groups {' '.join(members)}, CapPrm/CapEff/CapAmb {caps:016x}, "
                f"CapBnd {st['CapBnd']}, NoNewPrivs 1; {cmdline(pid).split(' -0 ', 1)[-1][:160]}")
            return st

        st = creds("supervisor", supervisor, "cyclops-supervisor", SUPERVISOR_CAPS)
        if int(st["CapBnd"], 16) != SUPERVISOR_CAPS:
            raise Failed(f"the supervisor's bounding set is {st['CapBnd']}, not {SUPERVISOR_CAPS:016x}")
        creds("liaison", liaison, "cyclops-liaison", 0, "cyclops-supervised")
        creds("collector", collector, "cyclops-collector", 0, "cyclops-supervised", "cyclops-liaison-clients")
        creds("hand controller", shc, "cyclops-shc", 0)

        # The collector: connected, recording. Its first file holds its boot, the liaison's hello
        # and its states.
        m, _ = journal.wait(r"\bcollector(\[\d+\])?: cyclops-collector: connected to /run/cyclops/liaison\.sock", a.seconds)
        say("journal: " + m.string)

        def recorded(name, want, what):
            path = os.path.join(RECORDS, name)
            deadline = time.monotonic() + a.seconds
            while True:
                got = records(path) if os.path.exists(path) else []
                if want(got):
                    return path, got
                if time.monotonic() > deadline:
                    raise Failed(f"{path}: no {what} in {a.seconds} s; recorded: {[(r[0], r[1]) for r in got][:20]}")
                time.sleep(0.5)

        def hello_of(recs):
            return [json.loads(r[4]) for r in recs if (r[0], r[1]) == ("liaison", "hello")]

        def boot_of(recs):
            return [json.loads(r[4]).get("boot_id") for r in recs if (r[0], r[1]) == ("collector", "boot")]

        first, recs = recorded("session-00000001-000001.cyrec",
                               lambda r: hello_of(r) and sum(x[0] == "liaison.state" for x in r) >= 2, "hello and states")
        st = os.stat(first)
        if (st.st_uid, st.st_gid, st.st_mode & 0o777) != (col_uid, col_gid, 0o640):
            raise Failed(f"{first} is {st.st_uid}:{st.st_gid} {st.st_mode & 0o777:o}, not the collector's 0640")
        if boot_of(recs) != [boot_id]:
            raise Failed(f"{first}: its boot says {boot_of(recs)}, the kernel {boot_id}")
        hello = hello_of(recs)[0]
        if hello.get("peer") != "liaison":
            raise Failed(f"{first}: the hello recorded is {hello}")
        states = sum(r[0] == "liaison.state" for r in recs)
        say(f"collector: {first}, {col_uid}:{col_gid} 0640, {len(recs)} records: boot {boot_id} (the kernel's), "
            f"the liaison's hello (protocol {hello.get('protocol')}, instance {hello.get('instance')}), {states} states")

        # The watchdog: armed, fed, and no other process's. The supervisor's own descriptors no one
        # here may read (its capabilities make it non-dumpable, and root has no CAP_SYS_PTRACE in
        # the runner's container: trial run 2764): its feeds say it holds the file; each user's
        # processes, looked at by that user, say no process it starts inherited it.
        m, _ = journal.wait(r"watchdog armed: /dev/watchdog0, timeout 15 s \(not read back \(not a character device\): unverified\)", a.seconds)
        say("journal: " + m.string)
        fed = fed_during(2)
        if fed <= 0:
            raise Failed(f"the supervisor did not feed {watchdog} in 2 s")
        held = set()
        for uid in sorted({u for u, _ in users.values() if u >= 100} | {0}):
            gid = [g for u, g in users.values() if u == uid][0] if uid else 0
            r = subprocess.run([sys.executable, "-I", "-c", HOLDERS, watchdog, "0"], user=uid, group=gid,
                               extra_groups=[], capture_output=True, text=True, timeout=60)
            try:
                held |= set(json.loads(r.stdout))
            except ValueError:
                raise Failed(f"a look at the descriptors under uid {uid} failed: {r.stdout}{r.stderr}")
        others = held - {supervisor}
        if others:
            raise Failed(f"{watchdog} is held by {sorted(others)}, not by the supervisor (pid {supervisor}) alone")
        say(f"watchdog: fed {fed} times in 2 s by the supervisor (pid {supervisor}); held by no other process, each user's looked at by that user")

        # The UART: the liaison alone holds it, and writes on it. It opens the line for each opening
        # and closes it after a failed one: every process is looked at, again and again, for a
        # while, and whoever held it at any moment counts. Root here may not read another user's
        # descriptors (no CAP_SYS_PTRACE in the runner's container): each user of the image looks
        # at its own processes, root at root's.
        def watch_uart(seconds):
            """Every process that held the UART during seconds, each user's looked at by that user,
            and what was written on it."""
            uids = sorted({u for u, _ in users.values() if u >= 100} | {0})
            lookers = []
            for uid in uids:
                if uid == 0:
                    continue
                gid = [g for u, g in users.values() if u == uid][0]
                lookers.append(subprocess.Popen([sys.executable, "-I", "-c", HOLDERS, tty, str(seconds)], user=uid,
                                                group=gid, extra_groups=[], stdout=subprocess.PIPE,
                                                stderr=subprocess.STDOUT, text=True))
            wrote = b""
            holders = set()
            deadline = time.monotonic() + seconds
            while time.monotonic() < deadline:
                r, _, _ = select.select([master], [], [], 0.05)
                if r:
                    try:
                        wrote += os.read(master, 4096)
                    except OSError:
                        pass
                holders |= set(json.loads(subprocess.run([sys.executable, "-I", "-c", HOLDERS, tty, "0"],
                                                         capture_output=True, text=True).stdout or "[]"))
            for looker in lookers:
                text, _ = looker.communicate(timeout=60)
                try:
                    holders |= set(json.loads(text))
                except ValueError:
                    raise Failed(f"a look at the descriptors under another user failed: {text}")
            return holders, wrote

        holders, wrote = watch_uart(20)
        if holders != {liaison}:
            raise Failed(f"the UART ({tty}) was held by {sorted(holders) or 'nobody'}, not by the liaison (pid {liaison}) alone; written on it: {wrote[:80]!r}")
        if not wrote:
            raise Failed("the liaison held the UART but wrote nothing on it")
        say(f"UART: held by the liaison (pid {liaison}) and by no other process, each user's processes looked at by that user for 20 s; written on it: {wrote[:60]!r}")

        # The socket.
        sock = "/run/cyclops/liaison.sock"
        deadline = time.monotonic() + a.seconds
        while not os.path.exists(sock) and time.monotonic() < deadline:
            time.sleep(0.5)
        st_sock = os.stat(sock)
        want = (liaison_uid, groups["cyclops-liaison-clients"][0], 0o770)
        got = (st_sock.st_uid, st_sock.st_gid, st_sock.st_mode & 0o777)
        if got != want:
            raise Failed(f"{sock} is {got}, not {want}")
        clients = groups["cyclops-liaison-clients"][0]
        solve_uid, solve_gid = users["cyclops-solve"]
        rc, text = connect_as(solve_uid, solve_gid, [clients], sock, CLIENT)
        if rc != 0:
            raise Failed(f"a process with the group cyclops-liaison-clients could not read the liaison: {text}")
        state = json.loads(text.splitlines()[-1])
        if state["session"].get("state") != "searching":
            raise Failed(f"the liaison's session is {state['session']}, not searching (a board never identified)")
        say(f"socket: {sock} {liaison_uid}:{clients} 0770; uid {solve_uid} with the group cyclops-liaison-clients: hello (protocol {state['protocol']}), state: session {json.dumps(state['session'])}, line {state['line']!r}, handset connected {state['handset']['connected']}")
        for user in ("cyclops-shc", "cyclops-capture"):
            uid, gid = users[user]
            rc, text = connect_as(uid, gid, [], sock, CLIENT)
            if rc != 3:
                raise Failed(f"{user} (uid {uid}), without the group, was not refused: status {rc}: {text}")
            say(f"socket: {user} (uid {uid}), without the group: {text}")

        # The processes' own lines.
        m, _ = journal.wait(r"\bliaison(\[\d+\])?: cyclops-liaison: ", a.seconds)
        say("journal: " + m.string)
        m, _ = journal.wait(r"\bshc(\[\d+\])?: shc: ", a.seconds)
        say("journal: " + m.string)

        # A restart.
        os.kill(liaison, signal.SIGKILL)
        m, i = journal.wait(r"liaison (died|ended|exited|stopped)[^\n]*restart in", a.seconds)
        say("journal (the liaison killed, SIGKILL): " + m.string)
        m, _ = journal.wait(r"liaison started: pid (\d+), run 2", a.seconds, after=i)
        again = int(m.group(1))
        if again == liaison:
            raise Failed("the liaison started again under the same pid")
        say("journal: " + m.string)
        m, _ = journal.wait(rf"liaison beats: pid {again}\b", a.seconds)
        say("journal: " + m.string)
        creds("liaison, started again", again, "cyclops-liaison", 0, "cyclops-supervised")
        second, recs = recorded("session-00000001-000002.cyrec",
                                lambda r: any(x[1] == "new_instance" for x in r) and hello_of(r), "new_instance")
        if boot_of(recs) != [boot_id] or not alive(collector):
            raise Failed(f"{second}: boot {boot_of(recs)}, the collector (pid {collector}) alive {alive(collector)}")
        said = [json.loads(r[4]) for r in recs if r[1] == "new_instance"][0]
        say(f"collector: the liaison's new run in {second}, by the same collector (pid {collector}): boot {boot_id}, "
            f"new_instance {json.dumps(said)}")
        fed = fed_during(2)
        if fed <= 0:
            raise Failed(f"the supervisor no longer feeds {watchdog} after the liaison's restart")
        say(f"watchdog: fed {fed} times in 2 s after the restart")

        # The fallback: the liaison killed at each of its runs until it does not hold (its fifth
        # short run in a row; a run of 60 s or more resets the count, as the one killed above may
        # have lasted). It does not fail by itself here: the board is absent, and it searches.
        m, at = journal.wait(rf"liaison started: pid {again}, run 2;", a.seconds)
        current, kills = again, 0
        while True:
            os.kill(current, signal.SIGKILL)
            kills += 1
            m, at = journal.wait(r"liaison exited: [^\n]*; (restart in \d+ ms|not started again: replaced by shc-serial, its fallback)$",
                                 a.seconds, after=at + 1)
            say("journal (the liaison killed, SIGKILL): " + m.string)
            if m.group(1).startswith("not started"):
                break
            if kills >= 8:
                raise Failed(f"the liaison killed {kills} times, and no fallback")
            m, at = journal.wait(r"liaison started: pid (\d+), run \d+;", a.seconds, after=at + 1)
            current = int(m.group(1))
        m, fell = journal.wait(r"\bdaemon\.err\b[^\n]*cyclops-supervisor\[\d+\]: liaison does not hold: 5 runs in a row shorter than 60000 ms; its fallback: liaison, shc stopped for good, then shc-serial started once every one is reaped$",
                               a.seconds, after=at)
        say("journal: " + m.string)
        m, k = journal.wait(r"shc replaced by liaison's fallback: (SIGTERM to pid (\d+)|not running, not started again)$",
                            a.seconds, after=fell)
        say("journal: " + m.string)
        relay_shc = int(m.group(2)) if m.group(2) else None
        if relay_shc is not None:
            m, k = journal.wait(rf"shc stopped: [^\n]*replaced, not started again$", a.seconds, after=k)
            say("journal: " + m.string)
        m, k = journal.wait(r"liaison's fallback: liaison, shc dead and reaped; starting shc-serial$", a.seconds, after=k)
        say("journal: " + m.string)
        m, k = journal.wait(r"shc-serial started: pid (\d+), run 1;", a.seconds, after=k)
        serial = int(m.group(1))
        say("journal: " + m.string)
        if any(alive(p) for p in (current, shc, relay_shc) if p):
            raise Failed(f"the fallback's hand controller started, and alive still: {[p for p in (current, shc, relay_shc) if p and alive(p)]}")
        creds("hand controller of the fallback", serial, "cyclops-shc", 0)
        holders, wrote = watch_uart(20)
        serials = {int(x.group(1)) for x in map(re.compile(r"shc-serial started: pid (\d+),").search, journal.lines()) if x}
        if not holders or not holders <= serials:
            raise Failed(f"after the fallback the UART ({tty}) was held by {sorted(holders) or 'nobody'}, not by the fallback's hand controller {sorted(serials)} alone; written on it: {wrote[:80]!r}")
        if b":GVP#" not in wrote:
            raise Failed(f"the fallback's hand controller held the UART but wrote no :GVP# on it: {wrote[:80]!r}")
        say(f"UART: after the fallback, held by the fallback's hand controller (pid {', '.join(map(str, sorted(holders)))}) and by no other process for 20 s; written on it: {wrote[:40]!r}")
        lines = journal.lines()
        again_started = [l for l in lines[fell:] if re.search(r"liaison started: pid", l)]
        touched = [l for l in lines if re.search(r"collector (exited|stopped|frozen|replaced)", l)]
        if again_started or touched or not alive(collector):
            raise Failed(f"after the fallback: the liaison started again {again_started}, the collector {touched}, alive {alive(collector)}")
        say(f"fallback: the liaison not started again ({len(lines) - fell} lines since, the 20 s of the UART's look among them), the collector (pid {collector}) running, untouched")

        # The stop.
        rc, text = script("stop")
        say(f"S41cyclops stop: status {rc}: {text}")
        m, i = journal.wait(r"every process stopped", a.seconds)
        say("journal: " + m.string)
        m, _ = journal.wait(r"watchdog disarmed: V written to /dev/watchdog0, closed \(the magic close\)", a.seconds, after=i)
        say("journal: " + m.string)
        with open(watchdog, "rb") as f:
            written = f.read()
        if not written.endswith(b"V") or written.count(b"V") != 1 or set(written[:-1]) - {ord(".")}:
            raise Failed(f"{watchdog} after the stop: {len(written)} bytes, ending {written[-8:]!r}: not feeds then one V")
        say(f"watchdog: {len(written) - 1} feeds, then V, its only one (the magic close)")
        deadline = time.monotonic() + 30
        ended = [supervisor, collector] + sorted(serials)
        while any(alive(p) for p in ended) and time.monotonic() < deadline:
            time.sleep(0.5)
        left = [p for p in ended if alive(p)]
        if left:
            raise Failed(f"processes left after the stop: {left}")
        say("stop: the supervisor, the collector and the fallback's hand controller ended (the liaison and the relay's hand controller before, by the fallback)")

        # 4. The camera's program and the solver, each under its user, as the README's « Switch the
        # camera » runs them, through the image's setpriv. A shell under those credentials says its
        # uid, its groups, its capabilities and no_new_privs, then executes the program, which keeps
        # them. The capture's own frames need the camera (the card): its user writes a frame in its
        # home here, the frame cyclops-solve then solves, read from there under its user.
        frame = first_frame(a.frames, root)
        home = "/var/lib/cyclops-capture"
        cap_uid, cap_gid = users["cyclops-capture"]
        # (qemu -L sends a path the tree does not hold yet to the build machine's, and a chdir too
        # (trial run 2733): the shell enters the home by the tree's own directory, its owner and mode
        # the image's, and creates the frame there by a relative name.)
        tree_home = shlex.quote(os.path.join(root, home.lstrip("/")))
        with open(frame["path"], "rb") as stdin:
            fields, rest = as_user(qemu, root, "cyclops-capture", stdin,
                                   f"cd {tree_home} && umask 022 && cat >{frame['name']}.cyraw && "
                                   "exec /usr/bin/cyclops-capture help", a.seconds)
        check_creds("cyclops-capture", fields, cap_uid, cap_gid)
        if "cyclops-capture capture" not in rest:
            raise Failed(f"cyclops-capture help, under its user, did not print its usage: {rest}")
        written = os.path.join(root, home.lstrip("/"), frame["name"] + ".cyraw")
        st = os.stat(written)
        if (st.st_uid, st.st_gid, st.st_mode & 0o777) != (cap_uid, cap_gid, 0o644) or \
                st.st_size != os.path.getsize(frame["path"]):
            raise Failed(f"the frame written in {home} under cyclops-capture is {st.st_uid}:{st.st_gid} "
                         f"{st.st_mode & 0o777:o}, {st.st_size} bytes")
        say(f"cyclops-capture: uid {cap_uid}, groups {fields['Groups'] or '-'}, CapPrm/CapEff/CapAmb 0, NoNewPrivs 1; "
            f"`cyclops-capture help` answered its usage; its user wrote {home}/{frame['name']}.cyraw "
            f"({st.st_size} bytes, {cap_uid}:{cap_gid} 0644)")

        sol_uid, sol_gid = users["cyclops-solve"]
        guest_frame = f"{home}/{frame['name']}.cyraw"
        fields, rest = as_user(qemu, root, "cyclops-solve", subprocess.DEVNULL,
                               f"exec /usr/bin/cyclops-solve solve --db {frame['db']} --fov {frame['fov_deg']} {guest_frame}",
                               a.seconds)
        check_creds("cyclops-solve", fields, sol_uid, sol_gid)
        line = next((l for l in rest.splitlines() if l.startswith("frame=")), "")
        got = dict(f.split("=", 1) for f in line.split() if "=" in f)
        if got.get("result") != "solved":
            raise Failed(f"cyclops-solve, under its user, did not solve {guest_frame}: {rest}")
        off = {k: angle_diff(float(got[k + "_deg"]), float(frame[k + "_deg"])) for k in ("ra", "dec", "roll")}
        if max(off.values()) > TOLERANCE_DEG:
            raise Failed(f"cyclops-solve, under its user, solved {guest_frame} away from its pointing "
                         f"({frame['ra_deg']}, {frame['dec_deg']}, roll {frame['roll_deg']}): {line}")
        say(f"cyclops-solve: uid {sol_uid}, groups {fields['Groups'] or '-'}, CapPrm/CapEff/CapAmb 0, NoNewPrivs 1; "
            f"{frame['db']} and {guest_frame} read, solved at ra {got['ra_deg']} dec {got['dec_deg']} roll {got['roll_deg']} "
            f"(the frame's pointing {frame['ra_deg']} {frame['dec_deg']} {frame['roll_deg']}, within {TOLERANCE_DEG}°)")
        _, rest = as_user(qemu, root, "cyclops-solve", subprocess.DEVNULL,
                          f"cd {tree_home} && : >cyclops-solve-was-here", a.seconds, status=None)
        if os.path.lexists(os.path.join(root, home.lstrip("/"), "cyclops-solve-was-here")) or "denied" not in rest:
            raise Failed(f"cyclops-solve's user could write in {home}: {rest}")
        say(f"cyclops-solve: refused writing in {home}: {rest.splitlines()[-1]}")
        say("passed")
        return 0
    except (Failed, KeyError, OSError, ValueError, subprocess.TimeoutExpired) as e:
        print(f"cyclops-image-check: FAILED: {e}", file=sys.stderr)
        try:
            with open(exec_log) as f:
                trace = f.read().splitlines()
            print("== the execs (ci/qemu-exec-preload.c's trace)", file=sys.stderr)
            for line in trace[:200]:
                print("  " + line, file=sys.stderr)
        except (OSError, NameError):
            pass
        print("== the journal", file=sys.stderr)
        for line in journal.lines()[-150:]:
            print("  " + line, file=sys.stderr)
        return 1
    finally:
        if os.path.exists(pidfile):
            try:
                with open(pidfile) as f:
                    os.kill(int(f.read().strip()), signal.SIGKILL)
            except (OSError, ValueError):
                pass
        # Every qemu of this check (the processes of the image).
        for pid in filter(str.isdigit, os.listdir("/proc")):
            if f"CYCLOPS_EXEC_ROOT={root}" in cmdline(int(pid)) and int(pid) != os.getpid():
                try:
                    os.kill(int(pid), signal.SIGKILL)
                except OSError:
                    pass
        for p in procs:
            p.kill()
            p.wait()
        if master is not None:
            os.close(master)
        for path in ("/dev/log", "/dev/ttyAMA0", "/dev/watchdog0"):
            if os.path.lexists(path):
                os.unlink(path)
        for path in ("/run/cyclops", "/run/cyclops-liaison", "/run/cyclops-supervisor", RECORDS):
            shutil.rmtree(path, ignore_errors=True)
        shutil.rmtree(work, ignore_errors=True)


if __name__ == "__main__":
    sys.exit(main())
