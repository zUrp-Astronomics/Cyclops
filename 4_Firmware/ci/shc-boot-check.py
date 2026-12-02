#!/usr/bin/env python3
"""The hand controller's image booted whole under qemu-system (#404): its data partition and its
access point, on copies of the SD card image built.

    python3 -I shc-boot-check.py --images OUTPUT/images --work DIR [--qemu qemu-system-aarch64]

qemu's raspi3b machine (the Zero 2 W's SoC, BCM2837, and its SD host) boots the image's own
kernel (images/Image) on its own device tree (bcm2710-rpi-zero-2-w.dtb, with the disable-bt
overlay config.txt applies on the card, by fdtoverlay) and the root filesystem of a copy of
sdcard.img, made larger than the image as a card is. Two hooks are written into each copy's root
filesystem, never into the image: ci/shc-boot-radios.sh as /etc/init.d/S40zz-qemu-radios (the
kernel's simulated radios, mac80211_hwsim, stand for the wifi chip qemu lacks: wlan0 the image's,
wlan1 the other end) and ci/shc-boot-probe.sh as /etc/init.d/S99zz-qemu-probe (it writes what the
boot left in /root/qemu-probe.txt and reboots). After each boot the host reads that file, and the
copy's partition table, and judges. The scenarios, each a boot:

- big (2 GiB), first: the data partition created on the card's space after the system, mounted on
  /data, a token written there; the access point up on wlan0 (hostapd, udhcpd, 192.168.4.1/24,
  no wpa_supplicant, no udhcpc), a station on wlan1 joins la_campagne with the README's passphrase
  and gets an address; the live camera view answers on port 808, locally and at 192.168.4.1; its
  « save » (POST /save), with no camera under qemu, is refused — 409 `no frame yet`, the status's
  save_message, which the page shows in #savemsg, `NOT SAVED: no frame yet`, no frame written;
- big, second: the partition kept (the same table), mounted again, not created, the token read
  back; then /data filled to its last block;
- big, full: the system boots with /data full, its own room unchanged, the view answers;
- foreign (1 GiB): a third partition already on the card, not Cyclops's: left as it is (the table
  and its first MiB the same), no /data partition, the journal says why, the boot goes on;
- client (1 GiB): the room after the system under the minimum (the root's partition stretched to
  32 MiB from the end): no /data partition, the journal says why; and the README's way back to the
  client (/etc/default/wifi WIFI_MODE=client, an /etc/wpa_supplicant.conf written): wlan0 joins
  the network `home` the radios' hook runs on wlan1 and takes its address there, no access point
  on wlan0.

Prints one line per scenario on stdout; fails (status 1) at the first scenario that does not hold,
with the guest's console. What it cannot show is the card's: the Zero 2 W's own radio (brcmfmac)
as an access point, and an iPad on it.
"""

import argparse
import os
import secrets
import shutil
import struct
import subprocess
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
SECTOR = 512
MIB = 1024 * 1024
ALIGN = 8192  # sectors: S03data's 4 MiB boundary
TIMEOUT = 900  # seconds, a boot under TCG
DONE = b"cyclops-qemu-probe: done"


class Failed(Exception):
    pass


def run(cmd, **kw):
    return subprocess.run(cmd, check=False, capture_output=True, text=True, **kw)


def mbr(path):
    """The four primary entries: (type, start, sectors)."""
    with open(path, "rb") as f:
        head = f.read(512)
    if head[510:512] != b"\x55\xaa":
        raise Failed(f"{path}: no MBR signature")
    out = []
    for i in range(4):
        e = head[446 + 16 * i : 446 + 16 * (i + 1)]
        start, sectors = struct.unpack_from("<II", e, 8)
        out.append((e[4], start, sectors))
    return out


def set_entry(path, index, ptype, start, sectors):
    with open(path, "r+b") as f:
        f.seek(446 + 16 * index)
        f.write(bytes([0, 0xFE, 0xFF, 0xFF, ptype, 0xFE, 0xFF, 0xFF]) + struct.pack("<II", start, sectors))


def copy_range(src, dst, offset, length, back=False):
    """Copies length bytes at offset of src into dst (a file of its own), or back."""
    chunk = 4 * MIB
    if back:
        with open(dst, "rb") as f, open(src, "r+b") as g:
            g.seek(offset)
            while True:
                b = f.read(chunk)
                if not b:
                    break
                g.write(b)
        return
    with open(src, "rb") as f, open(dst, "wb") as g:
        f.seek(offset)
        left = length
        while left:
            b = f.read(min(chunk, left))
            if not b:
                break
            if b.count(0) == len(b):
                g.seek(len(b), 1)
            else:
                g.write(b)
            left -= len(b)
        g.truncate(length)


def debugfs(img, commands, work):
    script = os.path.join(work, "debugfs.cmds")
    with open(script, "w") as f:
        f.write("\n".join(commands) + "\n")
    r = run(["debugfs", "-w", "-f", script, img])
    if r.returncode != 0:
        raise Failed(f"debugfs on {img}: {r.returncode}: {r.stderr.strip()}")


def inject(disk, work, extra):
    """Writes the two hooks, and the extra (path in the guest, local file, mode), into the copy's
    root filesystem (its second partition)."""
    _, start, sectors = mbr(disk)[1]
    root = os.path.join(work, "root.img")
    copy_range(disk, root, start * SECTOR, sectors * SECTOR)
    files = [
        ("/etc/init.d/S40zz-qemu-radios", os.path.join(HERE, "shc-boot-radios.sh"), "0100755"),
        ("/etc/init.d/S99zz-qemu-probe", os.path.join(HERE, "shc-boot-probe.sh"), "0100755"),
    ] + extra
    cmds = []
    for guest, local, mode in files:
        cmds += [f"rm {guest}", f"write {local} {guest}", f"sif {guest} mode {mode}",
                 f"sif {guest} uid 0", f"sif {guest} gid 0"]
    debugfs(root, cmds, work)
    for guest, local, _ in files:
        r = subprocess.run(["debugfs", "-R", f"cat {guest}", root], check=False, capture_output=True)
        with open(local, "rb") as f:
            if r.stdout != f.read():
                raise Failed(f"debugfs did not write {guest} into the copy's root filesystem: {r.stderr.decode(errors='replace').strip()}")
    copy_range(disk, root, start * SECTOR, sectors * SECTOR, back=True)
    os.unlink(root)


def probe_result(disk, work):
    """The probe's file, read in a copy of the disk's root filesystem, its journal replayed."""
    _, start, sectors = mbr(disk)[1]
    root = os.path.join(work, "root-read.img")
    copy_range(disk, root, start * SECTOR, sectors * SECTOR)
    r = run(["e2fsck", "-fy", root])
    if r.returncode >= 4:
        raise Failed(f"e2fsck on the root filesystem after the boot: status {r.returncode}: {r.stdout[-2000:]}")
    r = run(["debugfs", "-R", "cat /root/qemu-probe.txt", root])
    os.unlink(root)
    out = {}
    for line in r.stdout.splitlines():
        if "=" in line:
            k, v = line.split("=", 1)
            out[k] = v
    return out


def read_bytes(disk, offset, length):
    with open(disk, "rb") as f:
        f.seek(offset)
        return f.read(length)


def boot(args, disk, scenario, token, name):
    logs = [os.path.join(args.work, f"{name}-{scenario}-serial{i}.log") for i in (0, 1)]
    for p in logs:
        if os.path.exists(p):
            os.unlink(p)
    append = (f"root=/dev/mmcblk0p2 rootwait console=ttyS0,115200 console=ttyAMA0,115200 "
              f"cyclopscheck={scenario} cyclopstoken={token}")
    cmd = [args.qemu, "-M", "raspi3b", "-m", "1G", "-kernel", args.kernel, "-dtb", args.dtb,
           "-drive", f"file={disk},if=sd,format=raw", "-append", append,
           "-serial", f"file:{logs[0]}", "-serial", f"file:{logs[1]}",
           "-display", "none", "-monitor", "none", "-no-reboot"]
    t0 = time.monotonic()
    p = subprocess.Popen(cmd, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
    seen = False
    while time.monotonic() - t0 < TIMEOUT:
        if p.poll() is not None:
            break
        for path in logs:
            try:
                with open(path, "rb") as f:
                    if DONE in f.read():
                        seen = True
            except FileNotFoundError:
                pass
        if seen:
            time.sleep(5)
            break
        time.sleep(2)
    if p.poll() is None:
        p.terminate()
        try:
            p.wait(10)
        except subprocess.TimeoutExpired:
            p.kill()
            p.wait()
    seconds = time.monotonic() - t0
    qemu_out = p.stdout.read().decode(errors="replace") if p.stdout else ""
    return seen, seconds, logs, qemu_out


def console_tail(logs, qemu_out):
    parts = []
    for path in logs:
        try:
            with open(path, "rb") as f:
                text = f.read().decode(errors="replace")
        except FileNotFoundError:
            text = ""
        parts.append(f"--- {os.path.basename(path)} (last 150 lines)\n" + "\n".join(text.splitlines()[-150:]))
    if qemu_out.strip():
        parts.append("--- qemu\n" + qemu_out.strip())
    return "\n".join(parts)


def expect(cond, what, result):
    if not cond:
        raise Failed(f"{what}; the probe said: " + "; ".join(f"{k}={v}" for k, v in result.items()))


def kb(result, key):
    try:
        return int(result.get(key, ""))
    except ValueError:
        return -1


def access_point(r):
    expect(r.get("pid_hostapd_wlan0"), "no hostapd on wlan0 (/var/run/hostapd.wlan0.pid)", r)
    expect(r.get("pid_udhcpd_wlan0"), "no udhcpd on wlan0 (/var/run/udhcpd.wlan0.pid)", r)
    expect(not r.get("pid_wpa_supplicant"), "wpa_supplicant runs beside the access point", r)
    expect(not r.get("pid_udhcpc_wlan0"), "udhcpc runs on wlan0 beside the access point", r)
    expect(r.get("wlan0_inet") == "192.168.4.1/24", "wlan0 is not 192.168.4.1/24", r)
    lease = r.get("station_lease", "").split()
    expect(len(lease) == 3 and lease[0].startswith("192.168.4.") and 10 <= int(lease[0].rsplit(".", 1)[1]) <= 100
           and lease[1] == "192.168.4.1" and lease[2] == "255.255.255.0",
           "a station on wlan1, la_campagne and 1234567890, got no address 192.168.4.10-100 with the router 192.168.4.1", r)
    expect(r.get("view_ap") == "200", "the live camera view does not answer at http://192.168.4.1:808/", r)
    return f"access point: hostapd and udhcpd on wlan0 192.168.4.1/24, no wpa_supplicant nor udhcpc; a station on wlan1 joined la_campagne (WPA2, 1234567890) and got {lease[0]}, router {lease[1]}; view at 192.168.4.1:808: 200"


def save_refusal(r):
    """The view's « save » with no camera: refused, and the page told why."""
    expect(r.get("save_code") == "409" and r.get("save_body") == "no frame yet",
           f"POST /save without a frame answered {r.get('save_code')} '{r.get('save_body')}', not 409 'no frame yet'", r)
    expect(r.get("save_message") == "NOT SAVED: no frame yet",
           f"the status's save_message, which the page shows, is '{r.get('save_message')}', not 'NOT SAVED: no frame yet'", r)
    expect(r.get("page_savemsg") == "1" and r.get("page_shows_save_message") == "1",
           "the page has no #savemsg written from the status's save_message", r)
    expect(r.get("saved_frames") == "0", f"{r.get('saved_frames')} .cyraw in /data/camview after a refused saving", r)
    return "save without a camera: POST /save 409 'no frame yet', the page's #savemsg 'NOT SAVED: no frame yet', nothing in /data/camview"


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n", 1)[0])
    ap.add_argument("--images", required=True)
    ap.add_argument("--work", required=True)
    ap.add_argument("--qemu", default="qemu-system-aarch64")
    args = ap.parse_args()
    args.kernel = os.path.join(args.images, "Image")
    base_dtb = os.path.join(args.images, "bcm2710-rpi-zero-2-w.dtb")
    overlay = os.path.join(args.images, "rpi-firmware", "overlays", "disable-bt.dtbo")
    sdcard = os.path.join(args.images, "sdcard.img")
    for path in (args.kernel, base_dtb, overlay, sdcard):
        if not os.path.isfile(path):
            print(f"shc-boot-check: {path} is missing", file=sys.stderr)
            return 1
    shutil.rmtree(args.work, ignore_errors=True)
    os.makedirs(args.work)
    args.dtb = os.path.join(args.work, "qemu.dtb")
    r = run(["fdtoverlay", "-i", base_dtb, "-o", args.dtb, overlay])
    if r.returncode != 0:
        print(f"shc-boot-check: fdtoverlay disable-bt: {r.stderr.strip()}", file=sys.stderr)
        return 1
    version = run([args.qemu, "--version"]).stdout.splitlines()[0]
    print(f"qemu: {version}, machine raspi3b, the image's kernel and bcm2710-rpi-zero-2-w.dtb with disable-bt (fdtoverlay)")

    image_table = mbr(sdcard)
    _, root_start, root_sectors = image_table[1]
    root_end = root_start + root_sectors
    data_start = (root_end + ALIGN - 1) // ALIGN * ALIGN

    def disk(name, size):
        path = os.path.join(args.work, f"{name}.img")
        r = run(["cp", "--sparse=always", sdcard, path])
        if r.returncode != 0:
            raise Failed(f"cp: {r.stderr}")
        with open(path, "r+b") as f:
            f.truncate(size)
        return path

    last = {"logs": [], "qemu": ""}

    def play(disk_path, name, scenario, token):
        seen, seconds, logs, qemu_out = boot(args, disk_path, scenario, token, name)
        last["logs"], last["qemu"] = logs, qemu_out
        result = probe_result(disk_path, args.work)
        if result.get("done") != "yes":
            raise Failed(f"the probe did not finish (console marker seen: {seen}, {seconds:.0f} s)")
        return result, seconds

    lines = []
    current = None
    try:
        # The big card: created, kept, filled.
        big = disk("big", 2 * 1024 * MIB)
        inject(big, args.work, [])
        token = secrets.token_hex(8)
        current = "big, first"
        r, s = play(big, "big", "first", token)
        t = mbr(big)
        p3 = t[2]
        expect(t[:2] == image_table[:2], "the system's partitions changed", r)
        expect(p3[0] == 0x83 and p3[1] == data_start and 0 <= 2 * 1024 * MIB // SECTOR - (p3[1] + p3[2]) < 2048,
               f"partition 3 is {p3}, not type 0x83 from sector {data_start} to the card's end", r)
        expect(r.get("data_source") == "/dev/mmcblk0p3", "/data is not /dev/mmcblk0p3", r)
        size_kb = p3[2] * SECTOR // 1024
        expect(0.9 * size_kb <= kb(r, "data_kb_total") <= size_kb, f"/data's size is not its partition's ({size_kb} KiB)", r)
        expect("first start: creating" in r.get("journal_data", "") and "created:" in r.get("journal_data", ""),
               "the journal does not say the partition was created", r)
        expect(r.get("token_written") == token, "the token was not written in /data", r)
        expect(r.get("view_local") == "200", "the live camera view does not answer at http://127.0.0.1:808/", r)
        save_line = save_refusal(r)
        ap_line = access_point(r)
        root_avail = kb(r, "root_kb_avail")
        lines.append(f"big card (2 GiB), first boot ({s:.0f} s): partition 3 created, type 0x83, sectors {p3[1]} to {p3[1] + p3[2] - 1} "
                     f"({p3[2] * SECTOR // MIB} MiB, the card's end), ext4 on /data: {kb(r, 'data_kb_total') // 1024} MiB, "
                     f"{kb(r, 'data_kb_avail') // 1024} MiB free; the system's root {root_avail // 1024} MiB free; "
                     f"journal: {r.get('journal_data')}; {save_line}; {ap_line}")

        current = "big, second"
        r, s = play(big, "big", "second", token)
        expect(mbr(big) == t, "the partition table changed at the second boot", r)
        expect(r.get("data_source") == "/dev/mmcblk0p3", "/data is not /dev/mmcblk0p3 at the second boot", r)
        expect("creating" not in r.get("journal_data", "") and "mounted on /data" in r.get("journal_data", ""),
               "the second boot did not just mount the partition", r)
        expect(r.get("token_read") == token, "the token written at the first boot is not read back", r)
        expect(0 <= kb(r, "data_kb_avail_after_fill") < 4096, "/data was not filled to its end", r)
        expect(kb(r, "root_kb_avail_after_fill") >= kb(r, "root_kb_avail") - 1024,
               "filling /data took room from the system's filesystem", r)
        lines.append(f"big card, second boot ({s:.0f} s): the same table, partition 3 mounted, not created; the token read back; "
                     f"/data filled ({r.get('fill_status')}): {kb(r, 'data_kb_avail_after_fill')} KiB left; the system's root "
                     f"{kb(r, 'root_kb_avail') // 1024} MiB free before, {kb(r, 'root_kb_avail_after_fill') // 1024} MiB after")
        root_before_fill = kb(r, "root_kb_avail")

        current = "big, full"
        r, s = play(big, "big", "full", token)
        expect(r.get("data_source") == "/dev/mmcblk0p3", "/data is not mounted with the partition full", r)
        expect(0 <= kb(r, "data_kb_avail") < 4096, "/data is not full", r)
        expect(r.get("token_read") == token, "the token is lost", r)
        expect(kb(r, "root_kb_avail") >= root_before_fill - 2048, "the system's filesystem lost room", r)
        expect(r.get("view_local") == "200", "the live camera view does not answer with /data full", r)
        access_point(r)
        lines.append(f"big card, third boot, /data full ({s:.0f} s): booted, /data {kb(r, 'data_kb_avail')} KiB free, the token there, "
                     f"the system's root {kb(r, 'root_kb_avail') // 1024} MiB free, the view 200, the access point up")

        # A card already partitioned.
        current = "foreign"
        foreign = disk("foreign", 1024 * MIB)
        foreign_sectors = 1024 * MIB // SECTOR - data_start
        set_entry(foreign, 2, 0x0C, data_start, foreign_sectors)
        mark = b"CYCLOPS-NOT-OURS" + secrets.token_bytes(MIB - 16)
        with open(foreign, "r+b") as f:
            f.seek(data_start * SECTOR)
            f.write(mark)
        inject(foreign, args.work, [])
        before = mbr(foreign)
        r, s = play(foreign, "foreign", "foreign", token)
        expect(mbr(foreign) == before, "the partition table of an already partitioned card changed", r)
        expect(read_bytes(foreign, data_start * SECTOR, MIB) == mark, "the foreign partition's first MiB changed", r)
        expect(not r.get("data_source"), "a partition is mounted on /data", r)
        expect("exists and is not Cyclops's" in r.get("journal_data", ""), "the journal does not say why there is no data partition", r)
        expect(r.get("data_written") == "/", "the data do not go to the system's /data", r)
        expect(r.get("view_local") == "200", "the live camera view does not answer", r)
        access_point(r)
        lines.append(f"card already partitioned (1 GiB, a partition 3 of type 0x0c) ({s:.0f} s): left as it is (its table and first MiB), "
                     f"no /data partition, journal: {r.get('journal_data')}; /data on the system's filesystem; the view 200, the access point up")

        # A card with no room after the system, and the way back to the client.
        current = "client"
        small = disk("client", 1024 * MIB)
        _, s2, _ = mbr(small)[1]
        set_entry(small, 1, 0x83, s2, 1024 * MIB // SECTOR - 32 * MIB // SECTOR - s2)
        defaults = os.path.join(args.work, "wifi.default")
        with open(defaults, "w") as f:
            f.write("WIFI_MODE=client\nAP_ADDRESS=192.168.4.1\n")
        wpa = os.path.join(args.work, "wpa_supplicant.conf")
        with open(wpa, "w") as f:
            f.write("ctrl_interface=/var/run/wpa_supplicant\ncountry=FR\n\nnetwork={\n    ssid=\"home\"\n"
                    "    key_mgmt=WPA-PSK\n    psk=\"house-network\"\n}\n")
        inject(small, args.work, [("/etc/default/wifi", defaults, "0100644"),
                                  ("/etc/wpa_supplicant.conf", wpa, "0100600")])
        before = mbr(small)
        r, s = play(small, "client", "client", token)
        expect(mbr(small) == before, "the partition table of a card without room changed", r)
        expect(not r.get("data_source"), "a partition is mounted on /data", r)
        expect("under 64 MiB" in r.get("journal_data", ""), "the journal does not say the card has no room", r)
        expect(r.get("data_written") == "/", "the data do not go to the system's /data", r)
        expect(not r.get("pid_hostapd_wlan0") and not r.get("pid_udhcpd_wlan0"), "an access point runs on wlan0 in client mode", r)
        expect(r.get("pid_wpa_supplicant") and r.get("pid_udhcpc_wlan0"), "no wpa_supplicant or udhcpc in client mode", r)
        expect(any(a.startswith("10.9.0.") for a in r.get("wlan0_inet", "").split()),
               "wlan0 did not take an address of the network home", r)
        expect(r.get("view_local") == "200", "the live camera view does not answer", r)
        lines.append(f"card without room (32 MiB after the system) and WIFI_MODE=client ({s:.0f} s): the table unchanged, no /data partition, "
                     f"journal: {r.get('journal_data')}; the client: wpa_supplicant and udhcpc, wlan0 {r.get('wlan0_inet')} on the network home, "
                     f"no access point (the lease after {r.get('client_lease_wait_s')} s of the probe's wait); the view 200")
    except Failed as e:
        print(f"shc-boot-check: {current}: {e}", file=sys.stderr)
        if last["logs"]:
            print(console_tail(last["logs"], last["qemu"]), file=sys.stderr)
        return 1
    for line in lines:
        print(line)
    print("shc-boot-check: passed")
    return 0


if __name__ == "__main__":
    sys.exit(main())
