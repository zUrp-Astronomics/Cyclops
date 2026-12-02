# image — the Buildroot images for the Pi Zero 2 W

**Date** : 2026-10-15
**Dernière révision** : 2026-11-23
**Statut** : actif — the measurement image built and checked by the forge before #80 and #94 (to
be built again), its measurement on the card to be run; the product image, `cyclops` — since #334
the supervisor, the liaison on the UART and the hand controller on its relay, OST and INDI out, the
hardware watchdog the supervisor feeds, the collector recording the liaison on the card, and the
fallback on the hand controller alone on the UART when the liaison does not hold —
built and its start-up played under qemu by a trial (below), to be flashed and tried with the mount
and the HAT by the human; the hand controller's image, with the
camera's stack since #124, the LX200 server since #131, and since #404 its own wifi access point and
a data partition over the rest of the card (both played under qemu-system by its build), to be
built, flashed and tried with the mount, the HAT, the camera, a phone and an iPad by the human (the trial E-0: the camera trial and the
plate-solving measurement run on it; the trial E-3: the apps on the phone); the PHD2 measurement
image, built and checked by trial run 2114 (PHD2 run under qemu on its profile), its measurement
on the card to be run; the OST-lite measurement image, built and checked by a trial
([What was played](#what-was-played-for-523)), its measurement on the card to be run
**Référencé par** : `CLAUDE.md`, `4_Firmware/README.md`, `4_Firmware/capture/README.md`, `4_Firmware/solve/README.md`, `4_Firmware/shc_cyclops_teenastro/README.md`, `4_Firmware/supervisor/README.md`, `4_Firmware/liaison/README.md`, `7_Docs/contrat-superviseur.md`, `7_Docs/contrat-teenastro.md`

Five images share this `BR2_EXTERNAL` tree, its board, its wifi and its ssh — but the hand
controller's image, which since #404 is its own wifi access point instead of a client:

- **the measurement image** (`bench`, workflow `image`), below: which compilation of
  `cyclops-solve` runs best on the card — a test outside the product;
- **the product image, `cyclops`** (`ost`, workflow `image-ost`), [its own part](#the-product-image)
  further down: the transport of Cyclops on the bench's Pi (#334) — its supervisor starts the
  liaison, the only process on the Pi's UART, and TeenAstro's hand controller on the OLED HAT,
  through the liaison's relay, each under a user of its own, their output to the journal; and the
  camera's stack — Raspberry Pi's libcamera at the tag the Cyclops binaries are built for,
  `cyclops-capture` and `cyclops-solve` built against it, the databases. It was the OST test image
  (#64), absorbed the camera image (#79), and lost OST and INDI to Cyclops's own processes (#334),
  with the INDI driver it had absorbed (#82), which left the tree at #364. The procedures on the
  card do not run on it (#124: they run on the hand controller's image);
- **the hand controller's image** (`shc`, workflow `image-shc`), [its own part](#the-hand-controllers-image-109)
  at the end: the image of the trials on the card — TeenAstro's hand controller on the OLED HAT,
  straight on the mount's hand-controller port through the Pi's UART (#109); and, since #124, the
  camera's stack of the product image, the same: **the card the camera trial and the plate-solving
  measurement on the Pi run on** (`4_Firmware/capture/README.md`, "Trial on the Pi";
  `4_Firmware/solve/README.md`, "On the Pi"; the trial E-0); and, since #131, the LX200 server of the
  apps on a simulated position, the TCP spy and NTP: the card the trial E-3 runs on, at the phone;
  and, since #404, **a field bench**: its own wifi access point, `la_campagne`, which an iPad joins
  for the live camera view, and **`/data`**, a partition made at the first start over the rest of
  the card. No OST, no INDI, no driver, no nginx;
- **the PHD2 measurement image** (`phd2`, workflow `image-phd2`, #195), [its own part](#the-phd2-measurement-image-195)
  at the very end: what PHD2 costs in CPU and memory on the Pi, alone and beside `cyclops-solve` —
  PHD2 v2.6.14 on Xvfb, with the profile the build writes, its scenarios played through its API at
  boot, the measurements kept on the card and served over http. A test outside the product;
- **the OST-lite measurement image** (`ostlite`, workflow `image-ostlite`, #499),
  [its own part](#the-ost-lite-measurement-image-499) at the very end: what OST, with the series
  applied and reduced to the modules navigator and focus, costs on the Pi beside the camera's
  stack, measured by the card at its boot, the measurements and OST's web front served over http.
  A test outside the product: no mount's driver, no liaison.

**Nothing is installed on a card with `apt`**: a card runs one of these images, as built; when
something must change, the image is rebuilt and the card flashed again.

`4_Firmware/ci/build-image.sh bench|ost|shc|phd2|ostlite` builds one; `bench` is its default.

# Wifi, boot and btop, from study E7 (#94)

**Study E7 of the Cyclops workshop (Recalbox and Show-me webcam, 2026-10-16)** compared these
images with two other Buildroot images for the Pi — Recalbox's for the Pi Zero 2 and Show-me
webcam's — and read the wifi driver of our kernel. It is kept outside this repository; it is cited
below by its sections. Of the changes it proposes (§ 9), four are in the images: C1, C3, C6 and
C7. They were aimed at the OST and camera images, merged since into the product image (#101); what
lives in the board files the images share reaches the measurement image as well, which is not
aimed at, and its part says what it gets.

| E7 | What | Where | Images |
|---|---|---|---|
| C1 | `options brcmfmac roamoff=1 feature_disable=0x82000` | `board/zero2w/overlay/etc/modprobe.d/brcmfmac.conf` | both |
| C3 | the wifi's regulatory country, `country=FR` | `board/zero2w/post-build.sh`, in `/etc/wpa_supplicant.conf` | both |
| C3 | the regulatory database, `wireless-regdb` | `configs/cyclops_ost_zero2w_defconfig` | product |
| C6 | btop 1.4.7; the locale `en_US.UTF-8`, and `LANG` | `package/btop/`; the same defconfig; `board/zero2w-locale/overlay/etc/profile.d/locale.sh` | product |
| C7 | `boot_delay=0` | `board/zero2w/config.txt` (measurement), `board/zero2w-ost/config.txt` (product) | both |
| C7 | `quiet` | `board/zero2w/cmdline.txt` | both |

**The wifi driver's options (C1).** The wifi chip's driver, `brcmfmac`, is a module that mdev
loads at boot; `modprobe` reads its options from `/etc/modprobe.d/brcmfmac.conf`, whose comments
say what each option and each bit does. Why: the human set them by hand on the board (the OST
image, 2026-10-16), with a second hand-made change to the wifi's start, and the wifi then held; a
card is not edited by hand, so the image carries them. What they do, read in the driver of our
kernel (E7, § 2.4):

- `roamoff=1` turns the firmware's own roaming engine off, and raises its beacon timeout
  (`bcn_timeout`, the beacons missed before the link is declared lost) from 2 to 4. With one
  access point, roaming has nothing to gain; under −75 dBm it scans and tries other access points,
  which cuts the link — the case of a Pi in a box, outside, far from the router.
- `feature_disable=0x82000` takes two features off the firmware: bit 13 (`0x2000`), `FWSUP`, the
  WPA handshake run by the firmware itself — it goes back to `wpa_supplicant`, which logs it; bit
  19 (`0x80000`), `SAE`, WPA3 delegated to the firmware. On the WPA2-PSK network the images join,
  only `FWSUP` is on the connection's path.

What each change, and each option, contributed is not known: E7 § 2.5 proposes the trial on the
board that would say (its C2, not done here). E7 § 2.4 expects `iw phy` to stop listing
`4WAY_HANDSHAKE_STA_PSK` among the extended features once `FWSUP` is off — to be seen on the card.
The power_save turned off by `S41wifi` (#80) stays as it was.

**The wifi's regulatory country (C3).** `/etc/wpa_supplicant.conf` says **`country=FR`** (France,
the human's choice), written by `board/zero2w/post-build.sh`, in both images.
**`WIFI_COUNTRY`**, at build, changes it: two capital letters (ISO 3166-1), or `00`, the world
domain; anything else stops the build before it starts. `wpa_supplicant` hands the country to the
kernel, which applies its rules from the regulatory database, `/lib/firmware/regulatory.db` — the
package **`wireless-regdb`** (2026.05.30, Buildroot's), in the product image only. Why:
without a country the kernel keeps the world domain, which restricts channels 12 and 13: an access
point on them may not be seen (E7, § 2.1 and § 9; Recalbox sets a country, § 2.2). In the product
image, **channels 12 and 13 are expected, to be confirmed on the card**: `iw reg get` should say
`country FR`, and an access point on channel 12 or 13 should be joined. The measurement image has
the country but not the database: [its known limits](#known-limits).

**btop (C6).** **btop 1.4.7**, the process monitor (each core's load, the memory, the network, the
processes), in the product image. Buildroot 2026.08 has no btop: `package/btop/` is
**Buildroot master's `package/btop/` at commit `dbdf7d35cd0a504afa0b8e26353f64be7a5236c2`** (the
package was added by `a7d47860`), unchanged under its header — version 1.4.7 pinned in `btop.mk`,
the source's SHA-256 `933de2e4d1b2211a638be463eb6e8616891bfba73aef5d38060bd8319baeefc6` in
`btop.hash`, GPU monitoring off. Our toolchain meets what it asks: gcc 14 or more (14.3.0; btop is
C++23), threads, wchar, the locale, glibc (2.41) (E7, § 6 and § 7). **btop stops at start without
a UTF-8 locale** ("No UTF-8 locale detected!"): the images generate `en_US.UTF-8`
(`BR2_GENERATE_LOCALE`, in English like the rest of the image) and
`/etc/profile.d/locale.sh` exports `LANG=en_US.UTF-8` to every login shell — the HDMI console,
`ssh root@…` — so that **`btop` starts with no option**. A command given to ssh directly runs
without `/etc/profile`: `ssh -t root@<host>.local btop` may stop on the locale; log in first, or
`ssh -t root@<host>.local 'LANG=en_US.UTF-8 btop'`. The package keeps the name `btop`: **when the
images move to a Buildroot that has its own `package/btop`, ours is to be removed** — the two
would clash (the same package, the same `BR2_PACKAGE_BTOP`).

**The boot (C7).** `boot_delay=0` in `config.txt`: the firmware does not wait before it starts
the kernel (unset, it applies a default of its own, believed to be 1 s, not read in a source).
`quiet` on the kernel's command line: at boot, the kernel prints only its warnings and errors on
the HDMI console (`dmesg` keeps all of it), the init scripts' lines are still there. Both as
Show-me webcam does (E7, § 4 and § 9). **No `initial_turbo`**: in Show-me webcam it corrupted the
video stream (E7, § 4); the build fails if `config.txt` sets it. The time gained is not measured.

**The checks**, each failing the build:

- in `ci/build-image.sh`, for both images: `/etc/wpa_supplicant.conf` says
  `country=<WIFI_COUNTRY>`; `/etc/modprobe.d/brcmfmac.conf` holds the line of the options;
  `cmdline.txt` says `quiet`;
- in `ci/image-tools.sh`, called by `ci/image-ost.sh` only — so that the measurement image is not
  failed for what it does not carry: `regulatory.db` and its signature
  in `/lib/firmware`; `/usr/bin/btop`, aarch64, its interpreter and every library it needs in the
  image; the generated locale archive (`/usr/lib/locale/locale-archive`); `locale.sh` exporting
  `LANG=en_US.UTF-8`; then **the image's btop, run under qemu-user in the image's root filesystem
  with that `LANG` and no option**: it must get past its locale check to the next one, the
  terminal (`No tty detected!`, as it has none there), with no locale warning in its log, and,
  run again with `--debug` to read that log, having set the locale itself (`Using locale`) — not
  merely found `LANG` (`Failed to set locale`, the locale missing from the image); `config.txt`
  says `boot_delay=0` and no `initial_turbo`.

`BUILD-INFO.txt` of the product image says the country, the driver's options,
wireless-regdb's version, what btop did under qemu, and the boot lines.

**Not built yet.** No image was built as the proof of #94, by decision. What was checked: the
three defconfigs of the time (the camera image's merged since into the product image's, #101)
resolve as written under Buildroot 2026.08 (as `build-image.sh` checks them),
with `BR2_PACKAGE_BTOP`, `BR2_PACKAGE_WIRELESS_REGDB` and `BR2_GENERATE_LOCALE="en_US.UTF-8"` in
the OST and camera images; Buildroot downloaded the sources of btop and wireless-regdb and checked
them against their hashes; `post-build.sh` writes `country=FR` by default, the country given, and
refuses `fr` or `FRA`; `tools_checks` was played on an x86-64 PC against btop 1.4.7 built for it,
a stand-in in place of qemu: it passes with the locale present and fails, each with its own
message, without the locale, without `LANG`, and with `initial_turbo`. The compilation of btop under Buildroot 2026.08, its size in the
image, and every check above play at the next build of each image; what the card does with all of
it — the wifi, channels 12 and 13, the boot time — is the board's to show.

# The measurement image

**Which compilation of `cyclops-solve` is fastest, and lightest in memory, on the Zero 2 W's
Cortex-A53?** That decides the form of the production image — architecture, C library, compiler
flags — and it is decided on a measurement, not on the options' reputation. This image is that
measurement: flash it, power the Pi, and about 15 minutes later its web page shows the results,
as plain text to copy.

It extends the hello world image of #57, which booted on the real board (2026-10-15: wifi joined,
page served by commit `23f515b`, `rustc 1.99.0`, `aarch64-unknown-linux-gnu`): same Buildroot,
same kernel and firmware, same wifi, same http on port 80. The hello world image is replaced by
this one — its server lives on in `cyclops-bench`, and its proof stands in #57.

- [What it contains](#what-it-contains)
- [The variants](#the-variants)
- [What the card measures](#what-the-card-measures)
- [Build it](#build-it)
- [ssh](#ssh)
- [Flash, wait, read, report](#flash-wait-read-report)
- [Known limits](#known-limits)
- [The product image](#the-product-image)

## What it contains

- Buildroot **2026.08** (downloaded by the build, checked by SHA-256, never copied here), its
  Bootlin aarch64 glibc toolchain, and the Raspberry Pi kernel and firmware Buildroot pins for the
  Zero 2 W (`configs/raspberrypizero2w_64_defconfig`, which our defconfig derives from).
- BusyBox init and mdev (which loads the wifi driver at boot); the wifi chip's firmware
  (`brcmfmac-sdio-firmware-rpi`) and `wpa_supplicant`; `udhcpc` for DHCP; `avahi-daemon` for
  mDNS — the Pi is `cyclops-bench.local`.
- **The wifi's power management off.** The driver, `brcmfmac`, turns the chip's power saving on
  by default, and with it the wifi was very unstable on the board (the OST image, 2026-10-16,
  stable at the console). `S41wifi` turns it off at every start, once `wpa_supplicant` has brought
  `wlan0` up — `iw dev wlan0 set power_save off` — and logs the state it reads back, on the
  console and in `/var/log/messages` (`S41wifi: power_save on wlan0: off (read back: Power save:
  off)`). A failure is logged the same way (`FAIL`) and the wifi starts anyway. `iw dev wlan0 get
  power_save` reads it again at any time.
- **Tools for the console and ssh**: `iw` (the wifi), `nano` (Buildroot's tiny build of it), and
  `curl` with OpenSSL and the root certificates (`/etc/ssl/certs/ca-certificates.crt`). This image
  has no clock: **set the date before any https** ([Known limits](#known-limits)).
- **From study E7, through the board files the images share** (#94,
  [above](#wifi-boot-and-btop-from-study-e7-94)): the wifi driver's options
  (`/etc/modprobe.d/brcmfmac.conf`, `roamoff=1 feature_disable=0x82000`), the wifi's country
  (`country=FR` in `/etc/wpa_supplicant.conf` — without the regulatory database:
  [Known limits](#known-limits)), `boot_delay=0` in `config.txt` and `quiet` on the kernel's
  command line. No btop and no locale: those are the product image's.
- **`cyclops-bench`** (`4_Firmware/bench/`): the http page on port 80 (`S90cyclops-bench`) and the
  measurement, started at boot (`S95cyclops-bench-run`).
- **Six builds of `cyclops-solve`** (`/usr/lib/cyclops-bench/<NAME>/cyclops-solve`, below), the
  **frames** they are measured on and their **databases** (`/usr/share/cyclops-bench/`), GNU
  `time` (it reads each pass's peak memory).
- **dropbear**, the ssh server, only if the build had keys ([ssh](#ssh)).
- No libcamera, no Qt, no camera: this image measures the computation.
- **Nothing on the UART of GPIO 14/15**: those pins carry the link with the mount (product
  spec), which this image leaves alone. `config.txt` enables no UART — not even
  `dtoverlay=disable-bt`, the product image's UART for the mount (#101) — the kernel's console is
  `tty1` only, and the only login prompt is on the HDMI output. The build checks it.

The tree, a `BR2_EXTERNAL` named `CYCLOPS`, under `br2-external/`:

| Path | What it is |
|---|---|
| `configs/cyclops_bench_zero2w_defconfig` | the configuration; what differs from Buildroot's Zero 2 W defconfig is written at its top |
| `package/cyclops-bench/variants.conf` | **the variants**: target, cargo environment, `RUSTFLAGS`, and why |
| `package/cyclops-bench/build-variants.sh` | builds cyclops-bench and every variant, and checks each one before it goes in |
| `package/cyclops-bench/cyclops-bench.mk`, `S90cyclops-bench`, `S95cyclops-bench-run` | the package and its init scripts |
| `board/zero2w/config.txt`, `cmdline.txt` | the Raspberry Pi firmware's boot files (`boot_delay=0`, `quiet`: #94) |
| `board/zero2w/post-build.sh` | writes the wifi credentials and country and the ssh keys into the image (or takes ssh out), and the build's record the page shows |
| `board/zero2w/dropbear-localoptions.h` | compiles password authentication out of dropbear |
| `board/zero2w/overlay/` | `S41wifi` (joins the network, turns the wifi's power_save off, asks DHCP), the wifi driver's options (`etc/modprobe.d/brcmfmac.conf`, #94), the mDNS announce of the http server |

The frames and the IMX296 database are made by `4_Firmware/ci/bench-data.sh`, on the build
machine, before Buildroot runs.

## The variants

They differ **only** by the Rust target and the compilation options: the source and the
dependencies are the workspace's (`Cargo.lock`, `--locked`), the compiler its pinned rustc 1.99.0
(installed by rustup as in #61, never Buildroot's Rust). The workspace's `[profile.release]` and
`rust-toolchain.toml` are not touched: the profile is overridden by cargo's environment
(`CARGO_PROFILE_RELEASE_*`) in the image build only, so the code's CI and the other binaries do
not change. `variants.conf` holds the exact flags and their reasons; `BUILD-INFO.txt` and the
results repeat them, with each binary's size and SHA-256.

| # | Variant | Target | What differs from R |
|---|---|---|---|
| R | reference | `aarch64-unknown-linux-gnu`, dynamic, the image's glibc | nothing: the workspace's release profile, no `target-cpu` — what #61 did for `cyclops-hello` |
| A | processor | same | `-C target-cpu=cortex-a53 -C target-feature=-aes,-sha2` |
| B | LTO | same | `CARGO_PROFILE_RELEASE_LTO=fat CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1` |
| C | musl | `aarch64-unknown-linux-musl`, static, musl's own allocator as it is | `-C target-feature=+crt-static` (musl's default, written out) |
| D | 32 bits | `armv7-unknown-linux-gnueabihf`, glibc, static | `-C target-feature=+crt-static -C relocation-model=static -C target-cpu=cortex-a53 -C target-feature=+neon` |
| T | all of it | as R | A's `RUSTFLAGS` and B's cargo environment |

Choices made here, and why:

- **A without the Crypto extension.** LLVM's Cortex-A53 has the ARMv8 Crypto extension (AES,
  SHA, PMULL); the Zero 2 W's A53 (RP3A0) has none (`/proc/cpuinfo`: `fp asimd evtstrm crc32
  cpuid`, which the results print from the card). Measured: `target-cpu=cortex-a53` alone emits
  no Crypto instruction in cyclops-solve today (0 in both disassemblies, the binaries differing by
  120 bytes), so `-aes,-sha2` changes no code; it stops the compiler from assuming what the card
  lacks — qemu's `cortex-a53`, which has the extension, would not catch a SIGILL there. The build
  refuses any variant whose target features hold `aes`, `sha2`, `sha3`, `sm4` or `crypto`, or
  whose code holds one of those instructions.
- **D is glibc, static, not PIE.** glibc, so that D against R measures 32 bits against 64, the C
  library staying the same family, while C against R measures musl against glibc. Static, so that
  it runs on this 64-bit image, which has no 32-bit glibc: the kernel runs it through
  `CONFIG_COMPAT` (checked in the kernel's configuration by the build). Not PIE because rustc
  links a static glibc binary as static-pie, which needs glibc's `rcrt1.o`, and Ubuntu's armhf
  glibc does not ship it (trial run 1760): `-C relocation-model=static`. So D also runs
  position-dependent code, which on 32-bit ARM spares the GOT indirection of global accesses — a
  small bias in its favour. `+neon` because `armv7-unknown-linux-gnueabihf` turns NEON off and
  `target-cpu` does not turn it back on; the A53 has it. Its linker and static glibc are Ubuntu
  24.04's (`gcc-arm-linux-gnueabihf`, glibc 2.39).
- **C** is linked by `rust-lld` against Rust's own self-contained musl.
- **No other variant.** An allocator other than the C library's is not allowed here (no new
  dependency), and the sensible flags are all in R to T.

**Every variant is checked before it goes into the image**, in `build-variants.sh`, and one that
fails stops the build with its name:

1. its target features hold no Crypto extension; its code (disassembled before the strip, which
   would lose ARM's mapping symbols) no Crypto instruction;
2. built by rustc 1.99.0 (its `.comment`), stripped as Buildroot strips the image's binaries, each
   with its own architecture's `strip` (Buildroot's would leave the ARMv7 one untouched); its
   SHA-256 recorded after that, and Buildroot does not strip it again;
3. its ELF: architecture, dynamic or static as its target says;
4. **run under qemu-user on every frame of the image**: each must be solved at its pointing
   within 0.01° on `ra_deg`, `dec_deg` and `roll_deg` (the criterion of
   `4_Firmware/solve/README.md`, "Runs"). aarch64: `qemu-aarch64 -cpu cortex-a53`, the glibc ones
   against the image's own glibc. ARMv7: `qemu-arm -cpu max`, because qemu-arm has no Cortex-A53
   (an AArch64 CPU in qemu), and `max` is the ARMv7 CPU with the ARMv8 AArch32 instructions
   `target-cpu=cortex-a53` allows. The job's log shows what each variant answered.

On the card, each binary is checked again against its recorded SHA-256 before it is measured, and
every pass is judged as under qemu: a variant with a wrong pass is marked `WRONG` and not ranked.

## What the card measures

**The frames** (rendered once on the build machine by `cyclops-solve synth`, so that qemu and the
card see the same files):

| Frame | Sensor, format | Field, database | Pointing (ra/dec/roll) |
|---|---|---|---|
| `imx296-orion`, `imx296-crux` | IMX296, 1456 × 1088 `R10_CSI2P` | 17.84°, `imx296-16mm` | 83.8/−1.2/0, 187.5/−60/180 |
| `imx477-2028-orion`, `-crux` | IMX477, 2028 × 1520 `SRGGB12_CSI2P` | 22.2°, `test-20-24` | same two |
| `imx477-4056-orion`, `-crux` | IMX477, 4056 × 3040 `SRGGB12_CSI2P` | 22.2°, `test-20-24` | same two |

`imx296-16mm` (band 16.06° to 19.62°) is generated during the build by the procedure of
`4_Firmware/solve/README.md`, "The database of the field", and checked (`cyclops-stardb check`);
it is never committed. The catalogue's archive is kept in `BR2_DL_DIR` between builds.

**A pass** is one variant on one frame, in its own process: `cyclops-solve solve --db <DB> --fov
<FIELD> <FRAME>`, under GNU `time`. It gives `load_ms`, `extraction_ms`, `solve_ms` and
`total_ms` (extraction + solve) as cyclops-solve prints them, the process's wall-clock time
(`wall`, exec and database load included), its **peak resident memory** (`wait4`'s, through GNU
time), and its result: solved and how far from the pointing, or the typed failure.

**The plan** (`bench/src/run.rs`):

1. the binaries are checked against their recorded SHA-256;
2. the CPU governor is set to **`performance`** (the kernel's default is `ondemand`), so that the
   frequency does not follow the load; the previous one is put back at the end;
3. 30 s for the boot to settle (wifi, DHCP, mDNS);
4. a **warm-up round**, not counted: every variant on every frame once — the files go into the
   page cache, and the pace is known;
5. **measured rounds**: in each, every variant runs its six frames in a row (a block). The order of
   the variants, and of the frames, **rotates by one each round**, so that no variant always runs
   first, last, or after the same one. At least **3 rounds**, then more while the next one fits in
   **25 minutes** of measured rounds, up to **12**.

**Around each block**, the SoC temperature (`thermal_zone`, type `cpu-thermal`) and the CPU
frequency (`cpufreq/policy0`, `cpuinfo_cur_freq`) are read before and after, and sampled every
0.5 s during it, with the firmware's under-voltage alarm (`hwmon` `rpi_volt`). A block is
reported **throttled** when its frequency fell below the maximum under the performance governor,
when an under-voltage was seen, or when it reached 80 °C (the firmware throttles at 85 °C). The
kernel's configuration is checked at build for all of it, and for `CONFIG_COMPAT`.

**How long.** Estimated before any Pi measurement, from a PC (a pass takes 25 to 55 ms there) and
qemu: about 40 s a round of 36 passes on the card, so the 12 rounds in about 8 minutes, plus the
warm-up and the settle: **about 10 to 12 minutes**. If the card is much slower, the 3-round
minimum still holds; the page shows the pace against that estimate during the measurement, and
says `SLOWER THAN ESTIMATED` when it is more than twice it.

**Kept on the card** (`/var/lib/cyclops-bench/runs/<n>/`): every pass and block is appended and
synced as it comes (`passes.txt`), the results are written when the measurement ends
(`results.txt`, synced before the status says `complete`). **A reboot does not lose them.** A
boot that finds the last measurement complete keeps it and measures nothing. A boot that finds it
interrupted (the Pi was switched off during it) keeps it, marked `interrupted`, and starts a new
one. Nothing is ever deleted.

## Build it

**On the forge**: run the workflow **`image`** (`.gitea/workflows/image.yml`) by hand — Actions,
`image`, *Run workflow*, on the branch to build. It runs on the `images` runner, in
`ubuntu:24.04`, and leaves one artifact, **`cyclops-bench-zero2w`**. Measured (#62, trial run
1766, the runner's downloads and ccache already holding this image's packages): Buildroot's make
914 s, the whole script 980 s — about 17 minutes with the system packages and Rust; the six
variants and their qemu checks take about 2 of them, the frames and the database 15 s. The first
build after a change of packages also downloads them (dropbear, GNU time, libxcrypt came in
with #62). The image: `sdcard.img` 301 990 400 bytes, the `.img.xz` about 43 MB. It never runs on
a push or a PR, and its name is not `CI`: it gates nothing.

**Built again after #64**, which split `build-image.sh` (the measurement image's own steps now in
`ci/image-bench.sh`) and gave `board/zero2w/post-build.sh` the image's name as argument: trial run
**1790**, the job of `image.yml` as it is with throwaway wifi credentials, on commit `8c43612`
(the tree delivered by #64, plus the trial's workflow files) — every check green, the authorized
test key logged in, the same 301 990 400-byte `sdcard.img`; Buildroot's make 1278 s, the whole
script 1355 s.

**By hand**, in a fresh `ubuntu:24.04` amd64 container (the script installs system packages: never
on a workstation), from the repository's root:

```
docker run --rm -v "$PWD":/cyclops -w /cyclops \
    -e WIFI_SSID='<network>' -e WIFI_PSK='<passphrase>' -e SSH_AUTHORIZED_KEYS="$(cat ~/.ssh/id_ed25519.pub)" \
    ubuntu:24.04 bash 4_Firmware/ci/build-image.sh bench
```

(`SSH_AUTHORIZED_KEYS` is optional.) The script (`4_Firmware/ci/build-image.sh`, with the
measurement image's own steps in `ci/image-bench.sh`) is the one the workflow runs. It installs the pinned Rust and its three targets, qemu-user and Ubuntu's ARMv7
toolchain; makes the frames and databases (`ci/bench-data.sh`); downloads, checks and configures
Buildroot (and fails if an option of the defconfig does not resolve as written); builds — the
variants being checked as above; then checks the result:

- `cyclops-bench` is an aarch64 binary marked by rustc 1.99.0, carrying the commit; its init
  scripts are there; `/usr/bin/time` is GNU time, not BusyBox's;
- every variant of `variants.conf` is in the image as built and checked (its SHA-256), of the
  architecture and linkage its target says; a dynamic one finds its interpreter and libraries in
  the image; the record of its qemu check ended right;
- every frame and database `frames.txt` names is in the image, and the databases match their
  records (`cyclops-stardb check`);
- the kernel has `CONFIG_COMPAT`, cpufreq with the performance governor, the SoC thermal driver
  and the firmware's hwmon;
- `S41wifi` turns the wifi's power_save off; `iw`, `nano` and `curl` are in the image and run
  under qemu from it (`--version`), `curl` with https, and the root certificates are there;
- the wifi's country in `/etc/wpa_supplicant.conf`, the options of `brcmfmac` in
  `/etc/modprobe.d/brcmfmac.conf`, `quiet` in `cmdline.txt` (#94);
- no UART in `config.txt` (`dtoverlay=disable-bt` refused too, #101), no serial console in
  `cmdline.txt`, no getty on a serial port;
- ssh as in [ssh](#ssh): off without keys; with keys, the server is there, key only — checked by
  running the image's own dropbear under qemu;
- **no binary of the image needs a newer glibc than the image's own**.

The wifi credentials come from `WIFI_SSID` and `WIFI_PSK` (on the forge, the repository's secrets
of the same names). They are written into the image — on purpose, the image joins the network by
itself — and nowhere else: not in the repository, not in the log, not in `BUILD-INFO.txt`. The
network must be WPA2-PSK (or WPA2/WPA3 mixed); `WIFI_PSK` is the passphrase (8 to 63 ASCII
characters) or the 64-hex-digit PSK. Anyone who has the image has the credentials.

The wifi's regulatory country is **`WIFI_COUNTRY`**, **`FR`** when it is not given (#94,
[above](#wifi-boot-and-btop-from-study-e7-94)): by hand, add `-e WIFI_COUNTRY=<CC>` to the
command above (two capital letters, or `00`); the workflows do not pass it, so their images say
`FR`.

**The Zero 2 W has 2.4 GHz wifi only.** A 5 GHz network is not seen: `WIFI_SSID` must name a 2.4
GHz network (a dual-band router often gives its two bands two names; the first trial of #57 failed
on exactly that).

## ssh

**Off unless asked for.** The image carries an ssh server only if the build had public keys.

1. **Create the secret**: on the forge, the repository's *Settings*, *Actions*, *Secrets*, add
   **`SSH_AUTHORIZED_KEYS`**: one or more lines of an `authorized_keys` file — your **public**
   key(s), `ssh-ed25519 AAAA… you@machine` (`cat ~/.ssh/id_ed25519.pub`; `ssh-keygen -t ed25519`
   makes one). A private key is refused by the build, and so is a line that is not a key.
2. Run the workflow `image`. Its `BUILD-INFO.txt`, and the head of the page, say **`ssh: on`**
   with the SHA-256 fingerprint of each authorized key (`ssh-keygen -lf ~/.ssh/id_ed25519.pub`
   prints yours, to compare). Without the secret: **`ssh: off`**, and there is no ssh server in the
   image at all.
3. **Connect**: `ssh root@cyclops-bench.local`. The first time, ssh asks to trust the Pi's host
   key: it was made on that card at its first ssh connection, so two cards flashed from one image
   have two different keys. Re-flashing makes a new one, and ssh then warns that the host changed
   (`ssh-keygen -R cyclops-bench.local` forgets the old one).

**Only keys log in.** `root` has an empty password, on purpose, for the HDMI console; on the
network that would be unacceptable, so dropbear is built without password authentication at all
(`board/zero2w/dropbear-localoptions.h`) and started with `-s` besides. The build runs the image's
dropbear under qemu and checks that a key that is not authorized is refused and that the server
offers public keys only (`Permission denied (publickey)`).

**Measure again by hand**, over ssh:

```
/etc/init.d/S95cyclops-bench-run again     # a new measurement; the previous ones are kept
cat /var/lib/cyclops-bench/runs/*/status   # complete, interrupted, running pid=…
```

The page follows the newest measurement; `http://cyclops-bench.local/runs` lists them all, and
`/runs/<n>` shows any one. `/etc/init.d/S95cyclops-bench-run stop` stops the one that runs (it is
then `interrupted` at the next start). `cyclops-bench help` lists the program's options.

## Flash, wait, read, report

1. **Get the artifact**: on the run's page, artifact **`cyclops-bench-zero2w`** (or through the
   API: `GET /api/v1/repos/<owner>/<repo>/actions/artifacts`, then `…/artifacts/<id>/zip`). It
   holds `cyclops-bench-zero2w.img.xz`, the SD card image, and `BUILD-INFO.txt`: Buildroot, the
   commit, rustc, ssh on or off with the fingerprints, the variants (target, flags, size,
   SHA-256), the frames, the databases, the glibc checks, the build time, the sizes and checksums
   of `sdcard.img` and of the `.img.xz`.
2. **Flash** a card of 512 MB or more; everything on it is erased. With Raspberry Pi Imager:
   *Choose OS*, *Use custom*, the `.img.xz` (Imager decompresses it), no OS customisation. Or on
   Linux, `/dev/sdX` being the card (check with `lsblk`):

   ```
   xz -dc cyclops-bench-zero2w.img.xz | sudo dd of=/dev/sdX bs=4M conv=fsync status=progress
   ```

3. **Power the Pi** — no keyboard, screen or ssh needed — and leave it alone. Nothing else should
   run on it during the measurement; a case or a heatsink is fine, as long as it stays the same
   for the whole measurement.
4. **Open <http://cyclops-bench.local/>** (or `curl http://cyclops-bench.local/`) from a machine
   on the same network, about 30 s after power-on. The name is published over mDNS by avahi
   (macOS, iOS, Linux with avahi or systemd-resolved, Windows 10+); if `.local` names do not
   resolve, the router's lease list gives the address of `cyclops-bench`. While it measures, the
   page shows the phase, the round, the pass, the pace against the estimate, the variants found
   wrong so far, the last temperature, and the last passes; a browser reloads it every 15 s.
5. **Wait for `COMPLETE`** at its top: about 10 to 12 minutes after the start if the estimate
   holds, 30 at the most unless the page says the card is much slower.
6. **Copy the whole page** as it is (select all, copy, or `curl -s http://cyclops-bench.local/ >
   results.txt`) and **report it**, with the run number of the workflow it came from. It holds the
   build (commit, rustc, Buildroot, ssh), the board (kernel, CPU and its features, memory, the
   time from boot to the http server, the image's size), the governor, the variants with their
   flags, sizes and SHA-256, the ranking (sum over the frames of the median `total_ms`, and the
   difference to R), the median `total_ms` and peak memory per variant and frame, every
   variant-and-frame line (median [min..max] of load, extraction, solve, total, wall and peak
   memory, and whether every pass was right), and the temperature, frequency and throttling.
   **Report also** anything the page does not say: whether the Pi was in a case or had a
   heatsink, what powered it. `http://cyclops-bench.local/passes`, every pass and block as
   recorded, is there if a number needs checking.

If the page never answers: plug a screen (mini-HDMI) and a USB keyboard (on the OTG port), log in
on the console as `root`, with no password, and look at `cat /var/log/messages`
(`cyclops-bench`, `wpa_supplicant`), `wpa_cli status`, `ifconfig wlan0`. The results are also in
`/var/lib/cyclops-bench/runs/<n>/results.txt` on the card's second partition (ext4), readable
from a Linux machine.

## Known limits

- **The measurement on the card has not been run yet**: the forge proves the image up to its
  artifact and checks — the variants right under qemu, the ssh server under qemu — not the boot of
  this image, nor the times on the card.
- **The power_save off, `iw`, `nano` and `curl` (#80) are not built yet**: the defconfigs resolve
  as written under Buildroot 2026.08, the build's checks for them will play at the next build,
  and whether the wifi holds with power_save off is to be seen on the board. The runs above (1790,
  1794) are of the tree before them.
- **Nor are the changes of #94** ([above](#wifi-boot-and-btop-from-study-e7-94)): the driver's
  options, the country, `boot_delay=0` and `quiet` play at the next build and on the board.
- **qemu is not the Pi.** `qemu-aarch64 -cpu cortex-a53` emulates an A53 *with* the Crypto
  extension, and qemu-arm has no A53 at all (`max`): the instruction checks above cover what qemu
  cannot. The card checks every pass again.
- **D is not PIE** (above), and its glibc is Ubuntu's 2.39, static, where R, A, B and T use the
  image's.
- **Throttling is seen through the kernel**: the frequency read back from the firmware, the
  firmware's under-voltage alarm and the temperature. There is no `vcgencmd` under Buildroot, and
  the firmware's own throttling flags are not exposed by this kernel's sysfs.
- **The boot-to-http time** is the kernel's uptime when the server listens: the firmware's boot
  before the kernel is not counted.
- **The `.img.xz` size is not on the page**: an image cannot hold the size of its own
  compression. The page gives the `.img`'s (the end of its last partition, read on the card);
  `BUILD-INFO.txt` gives both.
- **No clock**: the Pi has no RTC and the image runs no NTP; measurements are numbered, not dated.
  The clock starts at 1970 (the kernel's epoch) at every boot, so **https fails** (every
  certificate looks not yet valid) until the date is set by hand, in UTC: `date -s '2026-10-20
  21:30'`, then `curl https://…`. Plain http needs no date.
- **The wifi's country is set, `FR`, but this image has no regulatory database**
  (`wireless-regdb` is in the product image only): the kernel has nothing to apply the
  country from, so an access point on channels 12–13 may still not be seen.
- `root` has no password, and the HDMI console logs in (on purpose; ssh takes keys only).
- Buildroot does not see changes to the workspace (the package has no version): the build script
  always rebuilds it; by hand, `make cyclops-bench-rebuild all` in the output directory.

# The product image

**`cyclops`: Cyclops on the bench's Pi.** At boot, **the supervisor** starts **the liaison**, the
only process on the TeenAstro board's UART, **the collector**, which records what the liaison
publishes on the card, and **TeenAstro's hand controller ported to the Pi** on the OLED HAT, which
reaches the board **through the liaison's relay** — each under a user of its own, their output in
the system's journal — beside **the camera's stack**: Raspberry Pi's
libcamera at the tag the Cyclops binaries are built for, `cyclops-capture` and `cyclops-solve` built
against it, the plate-solving databases. No OST, no INDI, no nginx (#334). **When the liaison does
not hold**, the supervisor's fallback stops it for good and gives the board's line to the hand
controller alone, as an original TeenAstro hand controller — the last vital process, so that the
mount can still be brought home ([The fallback](#the-fallback), #376).

**This image is a transport, not a platform** [the human, 2026-10-23]: the vehicle of Cyclops on
the bench's Pi, ready to flash — never `apt` on it. Cyclops itself runs the same on any standard
Linux, whatever the architecture: a Raspberry Pi OS installed by hand, a StellarMate, an x86-64 PC.
Nothing of a process of Cyclops depends on this image: each takes its paths as arguments (the
liaison its port, its socket, its relay, its marks; the collector its directory and its floor; the
supervisor its configuration), and reads no file that only this image has. What the image adds
**around** them — their start, their users and rights, their journal — another distribution gives another way: systemd units, say, with `User=`,
`AmbientCapabilities=` and the journal of their standard output. The image calls itself "the
product image" by the repository's history.

Its name is **`cyclops`**: the host `cyclops.local`, the record `/etc/cyclops/`, the artifact
`cyclops-zero2w`. Its files keep the name `ost`, the OST test image's it was (#64) —
`configs/cyclops_ost_zero2w_defconfig`, `board/zero2w-ost/`, `ci/image-ost.sh`, the workflow
`image-ost`, `build-image.sh ost`: renaming them would serve nothing but break what names them.

- [What it carries](#what-it-carries)
- [Why OST and INDI left it](#why-ost-and-indi-left-it)
- [The start, the users, the UART, the journal](#the-start-the-users-the-uart-the-journal)
- [The hardware watchdog](#the-hardware-watchdog)
- [The fallback](#the-fallback)
- [The collector's directory and its floor](#the-collectors-directory-and-its-floor)
- [Build it](#build-it-1)
- [Flash it, wire the mount and the HAT, power it](#flash-it-wire-the-mount-and-the-hat-power-it)
- [What the human checks on the card and the mount](#what-the-human-checks-on-the-card-and-the-mount)
- [Switch the camera](#switch-the-camera)
- [ssh, memory and load](#ssh-memory-and-load)
- [What was played for #334](#what-was-played-for-334)
- [What was played for #350](#what-was-played-for-350)
- [What was played for #375](#what-was-played-for-375)
- [What was played for #376](#what-was-played-for-376)
- [Its limits](#its-limits)

## What it carries

The measurement image's base: Buildroot 2026.08, the Bootlin aarch64 glibc toolchain (gcc 14:
libcamera needs C++20), the Raspberry Pi firmware, BusyBox init and mdev, the wifi (`S41wifi`,
which turns the chip's power_save off, #80), avahi (`cyclops.local`; no http service announced:
nothing serves http), dropbear by key only ([ssh](#ssh)), the console's tools (`iw`, `nano`,
`curl` with the root certificates — [What it contains](#what-it-contains)), and **the kernel common
to the images**, Raspberry Pi's Linux 6.12.61 that Buildroot pins for the board (`raspberrypi/linux`
at `21b41014`; its `bcm2711` defconfig builds the camera's drivers, the SPI controller's and
`spidev` as modules, the PL011's driver and the GPIO character device in). On top of it
(`configs/cyclops_ost_zero2w_defconfig`, `board/zero2w-ost/`, and the packages of
`br2-external/package/`):

**Cyclops's processes**

- **The supervisor** (`4_Firmware/supervisor/`, `/usr/bin/cyclops-supervisor`), **the liaison**
  (`4_Firmware/liaison/`, `/usr/bin/cyclops-liaison`) and **the collector**
  (`4_Firmware/collector/`, `/usr/bin/cyclops-collector`), package **`cyclops-processes`**: built by
  the workspace's **pinned rustc** (`rust-toolchain.toml`, installed by rustup, never Buildroot's
  Rust), for `aarch64-unknown-linux-gnu`, linked by Buildroot's aarch64 gcc against the image's
  glibc — the toolchain the camera's programs are built with (`package/cyclops-processes/build.sh`).
- **The hand controller**, TeenAstro's (`4_Firmware/shc_cyclops_teenastro/`,
  `/usr/bin/shc_cyclops_teenastro`), package **`shc-cyclops-teenastro`** with
  `BR2_PACKAGE_SHC_CYCLOPS_TEENASTRO_RELAY`: its Makefile's own program, **the relay's delays,
  4 000 ms for both** — a frame waits behind the liaison's work on the line, up to an opening's 2 s
  (`4_Firmware/shc_cyclops_teenastro/README.md`, « The line: the relays, and the delays »). Not
  `make serial` and upstream's 30 and 80 ms, the board's port's own: those remain the hand
  controller's image's (the package's default, `BR2_PACKAGE_SHC_CYCLOPS_TEENASTRO_SERIAL`) — and
  **the fallback's**: with `BR2_PACKAGE_SHC_CYCLOPS_TEENASTRO_SERIAL_FALLBACK`, `make serial`'s
  program too, beside it, **`/usr/bin/shc_cyclops_teenastro-serial`**, upstream's 30 and 80 ms, for
  the board's port alone ([The fallback](#the-fallback)). Its EEPROM, the same for both, is
  `/var/lib/cyclops-shc/eeprom.bin`, on the card.
- **util-linux's `setpriv`** (`BR2_PACKAGE_UTIL_LINUX_SETPRIV`, with libcap-ng): how a process is
  started under its user, with its groups, the capabilities it needs or none, and no_new_privs.
  BusyBox's own `setpriv` applet, which cannot change the user and would come first in `PATH`
  (`/bin`), is left out (`board/zero2w-ost/busybox.fragment`).
- **Their start** (`board/zero2w-ost/overlay`): `/etc/init.d/S41cyclops`,
  `/usr/lib/cyclops/run`, the supervisor's configuration `/etc/cyclops/supervisor.json`; **their
  users** (`board/zero2w-ost/users.txt`, `permissions.txt`); **their devices**
  (`/etc/mdev.conf`); **a bounded journal** (`/etc/default/syslogd`) —
  [below](#the-start-the-users-the-uart-the-journal).
- **The SoC's hardware watchdog**, `bcm2835_wdt` in the kernel, fed by the supervisor —
  [below](#the-hardware-watchdog).
- **The collector's records**, `/var/lib/cyclops-collector`, on the root filesystem, never taken
  below a floor of free space — [below](#the-collectors-directory-and-its-floor).

**The camera**

- **libcamera, Raspberry Pi's fork, at the tag `v0.7.2+rpt20261009`** — commit
  `c682979b50695b93526adb1e66db33743484b63b` of `github.com/raspberrypi/libcamera` (a lightweight
  tag: it names the commit itself), downloaded by git at that commit, as the tarball Buildroot makes
  reproducibly, checked against `package/rpi-libcamera/rpi-libcamera.hash` (SHA-256
  `d405101466ff52336349ed8a167e3863c10f759080df26b6419563b60a948e58`), and compiled from those
  sources. The Cyclops binaries are built for the libcamera of Raspberry Pi OS trixie,
  `0.7.2+rpt20261009`; the Raspberry Pi OS image of 2026-10-06 ships an older rebuild
  (`rpt20260817`), whose headers they no longer build against (`4_Firmware/vendor/README.md`), and
  installing a newer one on a card with `apt` is ruled out. Buildroot 2026.08 builds upstream's
  v0.7.1; a `BR2_EXTERNAL` tree cannot redefine an in-tree package, so this is a package of its
  own, **`rpi-libcamera`**, which replaces Buildroot's `libcamera` (left off; the two exclude each
  other). Built as Buildroot builds its own (its dependencies, options and IPA strip hook taken from
  Buildroot's `libcamera.mk`), with the **Raspberry Pi pipeline of the Zero 2 W's SoC, `rpi/vc4`,
  and its IPA**, alone (not `rpi/pisp`, the Pi 5's), the IPA's **sensor tuning files** — the
  IMX296's (`imx296.json`, `imx296_mono.json`) and the IMX477's among them, in
  `/usr/share/libcamera/ipa/rpi/vc4/` — and **`cam`**, libcamera's command line tool, which lists
  the cameras and their modes. Every other optional feature is off (no udev: libcamera finds the
  media devices itself; no V4L2 compatibility layer, no Python, no GStreamer). The version
  libcamera reports is the tag's, `0.7.2+rpt20261009` (pkg-config `0.7.2`, `libcamera.so.0.7`):
  its build would ask git, which here would answer with cyclops's commit, so the package writes
  the `.tarball-version` a `meson dist` tarball of the tag carries (`rpi-libcamera.mk` says why).
- **`cyclops-capture` and `cyclops-solve`** in `/usr/bin`, package **`cyclops-camera`**:
  `cyclops-capture` with its `camera` feature, both built by the workspace's pinned rustc, for
  `aarch64-unknown-linux-gnu`, **against that libcamera**, through the patched libcamera-rs of
  `4_Firmware/vendor/` — what `ci/build-pi.sh` does against Raspberry Pi OS's `libcamera-dev`
  (the sysroot of `pi/sysroot-ci`, with clang-18), here against the image's: Buildroot's pkg-config reads the staging directory, `libcamera-sys`
  compiles its C++ shim with the image's g++ and generates its bindings with the build machine's
  libclang (Ubuntu's `libclang-dev`) in the staging sysroot (`package/cyclops-camera/build.sh`).
- **The plate-solving databases**, with their records, in `/usr/share/cyclops/db/`:
  `imx296-16mm` (the IMX296 behind the 16 mm lens, band 16.06° to 19.62°), generated during the
  build from the pinned catalogue by `ci/bench-data.sh`, as for the measurement image, and the
  committed `test-20-24` (the IMX477).
- **GNU `time`** (`/usr/bin/time -v`: the elapsed time and the peak resident memory of a run).
- **The ISP loaded at boot**: `/etc/init.d/S20isp`, the hand controller's image's own file
  (`board/zero2w-shc/overlay/etc/init.d/S20isp`, #145), copied by `board/zero2w-ost/post-build.sh`
  — libcamera's `rpi/vc4` lists no camera without `bcm2835-isp`, which nothing else loads
  ([the hand controller's image's camera](#the-camera-the-procedures-on-the-card-124)).
- **The IMX296 turned on**: `board/zero2w-ost/config.txt` is the measurement image's plus
  `camera_auto_detect=0` and `dtoverlay=imx296`, the mount's UART and the HAT's SPI (below); the
  firmware's overlays (`imx296.dtbo`, `imx477.dtbo`, `disable-bt.dtbo` among them) are on the boot
  partition. How to switch to the IMX477: [below](#switch-the-camera).

**And**

- **`/etc/cyclops/build.txt`**: the commit, rustc, the start, the liaison's port, socket, relay
  and marks, the hand controller's delays and devices, the users, the libcamera built, the camera
  `config.txt` turns on, where the programs and databases are, the ISP, the journal, NTP, ssh.
- **NTP** (BusyBox's `ntpd`, `S49ntp`, `pool.ntp.org`), as the image had it: the Pi has no clock.
  The liaison never sets the system's clock; it publishes how far it is from the board's time.
- **From study E7** (#94, [Wifi, boot and btop](#wifi-boot-and-btop-from-study-e7-94)): the wifi
  driver's options (`roamoff=1 feature_disable=0x82000`); the wifi's country, `FR` (or the build's
  `WIFI_COUNTRY`), **with the regulatory database** (`wireless-regdb`): channels 12 and 13
  expected, to be confirmed on the card; **`btop`**, which starts with no option in a login
  shell (the locale `en_US.UTF-8`, `LANG` exported by `/etc/profile.d/locale.sh`); `boot_delay=0`
  in `config.txt`, `quiet` on the kernel's command line.
- **A root filesystem of 1 GB** (ext4, read-write): room for the frames a capture writes (a full
  IMX477 frame is 18 MB; the camera trial writes twelve, six of them full: about 140 MB), and for
  the collector's records, which share it ([below](#the-collectors-directory-and-its-floor)). The
  build reads the filesystem it made (`dumpe2fs`), writes its use in `BUILD-INFO.txt`, and **fails
  below 256 MB free**. The card must be 2 GB or more.

**Not in it**: OST, INDI, nginx, Qt, D-Bus (below); **the LX200 server of the
apps** (`cyclops-lx200`): it applies nothing and answers from a simulated position
(`4_Firmware/lx200/README.md`), so the apps would be shown a false position — it stays in the hand
controller's image for its trials, and enters this one with the pointing; the hand controller's
image's live camera view (`camview-bench`, a bench tool).

## Why OST and INDI left it

From #101 to #334 this image carried OST's planetarium, started on the real mount through the INDI
driver of the TeenAstro mount (#82; it left the tree at #364, its last state at commit `8b1c9f1`) on
the Pi's UART, and INDI's telescope simulator. They left it [the architect, 2026-10-23]:

- **Cyclops is the only pilot of the TeenAstro board**, and no INDI driver speaks to it (#82's left
  the tree at #364) [the human, 2026-10-22]: the liaison is the only writer on the line (`7_Docs/contrat-teenastro.md` § 0, H2;
  the workshop's `plans/architecture-processus.md`, « La règle du découpage »). The driver held that
  same UART: the two cannot both be in the image. The bench driver has no place in the product.
- **INDI is a service under the session software of a full workstation**, not on the finder's Pi.
- **The hand controller goes through the liaison**: straight on the UART, beside the liaison, it
  would be a second writer on the line. On the hand controller's image it still is, alone, for its
  trials.

Their Buildroot packages — `ostserver`, `indi`, and `libnova`, `cfitsio`, `wcslib` — stay in
`br2-external/package/`. `indi`, `libnova` and `cfitsio` are the PHD2 measurement image's, which asks
for them (`package/phd2/Config.in`); `ostserver` and `wcslib` (which only OST needs) are the OST-lite
measurement image's since #499 (`package/ostserver/`, on the tree of the series), and the product
image still carries neither OST nor INDI (`ci/image-ost.sh` checks it). The driver's own package, `indi-cyclops-teenastro`,
left the tree with the driver (#364; its last state: commit `8b1c9f1`).

## The start, the users, the UART, the journal

**At boot**, BusyBox's init runs `/etc/init.d/S??*` in the order of their names: `S01syslogd` (the
journal), `S10mdev` (the devices, their owners), `S20isp` (the camera's ISP), `S40network` (the
loopback, where the liaison's relay listens), then **`S41cyclops`**, before `S41wifi`: nothing of
Cyclops needs the network. `S41cyclops start`:

1. **the HAT**: loads `spidev` by name — mdev does not: the device tree's SPI nodes say
   `compatible = "spidev"`, a module alias the module does not declare — then waits for
   `/dev/spidev0.0` and `/dev/gpiochip0`, 10 s at most; missing, it logs it (tag `S41cyclops`) and the
   hand controller starts all the same (it logs which device it lacks, and keeps its line);
2. **the directories under `/run`** (a tmpfs, empty at each boot), their owners and modes:
   `/run/cyclops` (the liaison's socket), `/run/cyclops-liaison` (its marks), `/run/cyclops-supervisor`
   (the heartbeats) — the table below;
3. **the supervisor**, in the background (its pid in `/var/run/cyclops-supervisor.pid`), under its
   user, through util-linux's `setpriv` — `--reuid`, `--regid`, `--init-groups`, its capabilities
   (below), `--nnp` — and through `/usr/lib/cyclops/run`, which sends its output to the journal.

**The supervisor** reads `/etc/cyclops/supervisor.json` (its format: `4_Firmware/supervisor/README.md`,
« The configuration »; its conduct: `7_Docs/contrat-superviseur.md`) and starts three processes,
the fourth held in reserve for the fallback, each **through `/usr/lib/cyclops/run NAME USER UMASK
PROGRAM ARGS…`**:

| Process | User | Program and arguments | Heartbeat | umask |
|---|---|---|---|---|
| `liaison` | `cyclops-liaison` | `/usr/bin/cyclops-liaison --serial /dev/ttyAMA0 --socket /run/cyclops/liaison.sock --relay 127.0.0.1:4031 --time-origin /run/cyclops-liaison/time-origin.json --rate-offset-mark /run/cyclops-liaison/rate-offset.json` | every 1 000 ms (`--supervisor /run/cyclops-supervisor/supervisor.sock --heartbeat-ms 1000`, added by the supervisor) | `007` |
| `collector` | `cyclops-collector` | `/usr/bin/cyclops-collector --dir /var/lib/cyclops-collector --socket /run/cyclops/liaison.sock --floor-bytes 167772160` (its boot's identity, `/proc/sys/kernel/random/boot_id`, by default) | every 1 000 ms (added by the supervisor) | `027` |
| `shc` | `cyclops-shc` | `/usr/bin/shc_cyclops_teenastro --relay 127.0.0.1:4031 --eeprom /var/lib/cyclops-shc/eeprom.bin` | none yet: its death is watched | `077` |
| `shc-serial` | `cyclops-shc` | `/usr/bin/shc_cyclops_teenastro-serial --serial /dev/ttyAMA0 --eeprom /var/lib/cyclops-shc/eeprom.bin` — **in reserve**: started by the liaison's fallback only, its journal tag `shc` | none yet | `077` |

The liaison's entry declares **the fallback**, `"fallback": {"stop": ["shc"], "start": ["shc-serial"]}`
([below](#the-fallback)).

The supervisor's other fields are its defaults (frozen after 3 periods, SIGKILL 2 s after SIGTERM,
a restart 1 s after a death, doubled at each short run up to 60 s, a process that does not hold
at its fifth short run in a row). **One writer on the UART, at any instant**: the liaison is given
`/dev/ttyAMA0`; the hand controller is given the relay, **`127.0.0.1:4031`** — the loopback, never
4030 nor 9999, the apps' ports — and no serial port; the fallback's hand controller is given
`/dev/ttyAMA0` too, and the supervisor never runs it with the liaison ([below](#the-fallback)). The
build checks that, in `/etc` and `/usr/lib/cyclops`, a serial port is named by the supervisor's
configuration, `/etc/mdev.conf` (its owner and group) and the record, and by nothing else — and, in
the configuration, **only by entries that can never live together**: a fallback stops one and
starts the other.

**`/usr/lib/cyclops/run`** does what the supervisor does not (its contract, § 11): called by the
supervisor, it makes itself the process's user with `setpriv` — its uid, its group, its groups of
`/etc/group`, **no capability left to inherit** (inheritable and ambient sets emptied),
no_new_privs — and runs itself again; then, as that user, it opens a FIFO read by BusyBox's
`logger` (tag `NAME`, facility `daemon`; the logger started without any capability), sends its
output and errors into it, sets the umask, and **executes the program in that same process**: the
pid the supervisor started is the program's, the one its heartbeats carry and its signals reach.

**The users** (`board/zero2w-ost/users.txt`, Buildroot's `makeusers`, fixed ids; none can log in:
no password, shell `/bin/false`):

| User (uid) | What it runs | What it alone has (besides root) | Groups |
|---|---|---|---|
| `cyclops-supervisor` (310) | the supervisor | **`CAP_KILL`, `CAP_SETUID`, `CAP_SETGID`**, and no other capability — permitted, effective, inheritable, ambient, and its bounding set; `/run/cyclops-supervisor`; **the hardware watchdog**, `/dev/watchdog0` (and the legacy `/dev/watchdog`, the same device) | — |
| `cyclops-liaison` (311) | the liaison | **the UART**, `/dev/ttyAMA0`, its owner; `/run/cyclops` (its socket), `/run/cyclops-liaison` (its marks) | `cyclops-supervised` |
| `cyclops-shc` (312) | the hand controller, on the relay or, at the fallback, on the UART | **the HAT**: `/dev/spidev0.0` (the screen), `/dev/gpiochip0` (its lines, the joystick); `/var/lib/cyclops-shc` (its EEPROM, 0700); **the UART's group**, `/dev/ttyAMA0` `0660`, its line at the fallback | — |
| `cyclops-capture` (313) | `cyclops-capture`, by hand ([below](#switch-the-camera)) | **the camera**: `/dev/video*`, `/dev/media*`, `/dev/v4l-subdev*`, `/dev/dma_heap/*`; `/var/lib/cyclops-capture` (its frames, 0755) | — |
| `cyclops-solve` (314) | `cyclops-solve`, by hand | nothing: it reads frames and databases, readable by all | — |
| `cyclops-collector` (315) | the collector | `/var/lib/cyclops-collector` (its records, 0750) | `cyclops-supervised`, `cyclops-liaison-clients` |

The supervisor's three capabilities are what it needs to start each process under its own user
(`CAP_SETUID`, `CAP_SETGID`) and to stop a process of another user (`CAP_KILL`); its processes hold
none, and the fallback adds none: the UART is opened to the hand controller by its group, once and
for all, not by a right the supervisor would grant at the fallback. The groups: **`cyclops-supervised`** (320), the processes that beat — the liaison and the
collector —, may write to the supervisor's socket; **`cyclops-liaison-clients`** (321) may connect
to the liaison's — **the collector**, its one client in the image (the pointing, the screen and the
phone's panel will be others); root reads it too.

**The devices** are given by `/etc/mdev.conf` — Buildroot's own (`package/busybox/mdev.conf`),
with Cyclops's lines read before its rules: `ttyAMA0` to `cyclops-liaison` and the group
`cyclops-shc`, `0660` (the fallback's line: [below](#the-fallback)); `watchdog` and `watchdog0` to
`cyclops-supervisor`; `spidev0.0` and `gpiochip0` to `cyclops-shc`; `video*`, `media*`,
`v4l-subdev*`, `dma_heap/*` to `cyclops-capture`; each of these `0600`. `spidev0.1` (CE1, not the
HAT's) stays root's.

**The rights under `/run`**:

| Path | Owner, group, mode | Why |
|---|---|---|
| `/run/cyclops` | `cyclops-liaison`, `cyclops-liaison-clients`, `2750` | the liaison's socket, `/run/cyclops/liaison.sock` (its contract's path, `7_Docs/contrat-socket-liaison.md` § 1): the liaison creates it there with its umask `007`, of the directory's group (setgid) — **`srwxrwx---`**: its group connects — the collector —, nobody else |
| `/run/cyclops-liaison` | `cyclops-liaison`, `0700` | its marks, the origin of the time and the rate offset's « en vol » (`--time-origin`, `--rate-offset-mark`): out of the clients' reach — under the umask `007` a file of `/run/cyclops` would be writable by its group |
| `/run/cyclops-supervisor` | `cyclops-supervisor`, `cyclops-supervised`, `2750` | the supervisor's socket, `supervisor.sock`, `srwxrwx---` (its umask `007`): the processes that beat send to it, nobody else |

**The rights on the card's root filesystem**, durable (`board/zero2w-ost/permissions.txt`):

| Path | Owner, group, mode | Why |
|---|---|---|
| `/var/lib/cyclops-shc` | `cyclops-shc`, `0700` | the hand controller's EEPROM, `eeprom.bin` |
| `/var/lib/cyclops-capture` | `cyclops-capture`, `0755` | the camera's frames, readable by the solver |
| `/var/lib/cyclops-collector` | `cyclops-collector`, `0750` | the collector's records, `session-<run>-<file>.cyrec`, `0640` (its umask `027`): its own to write, its group's to read (no member yet: the characterisation's pass will be one), root's ([below](#the-collectors-directory-and-its-floor)) |

**The journal**: the supervisor writes its lines straight to syslog (`cyclops-supervisor[PID]`, its
contract § 8); each process's output and errors, through `run`, under its name — **`liaison`**
(its events: `liaison: event N session_opened …`), **`collector`** (the file it writes, each hole,
its stop), **`shc`** —; `S41cyclops`'s own lines under
`S41cyclops`, the ISP's under `isp`. BusyBox's syslogd writes them to **`/var/log/messages`**, in
RAM (`/var/log` is a link to the tmpfs `/tmp`: lost at power-off), rotated at 1 MiB with seven old
files (`-s 1024 -b 7`, `/etc/default/syslogd`), 8 MiB at most.

**A `logger` that dies or lags costs a process its journal, never its work** (#383). The liaison,
the collector and the hand controller do not write to the FIFO from their loop: a line goes to a
queue of the process (64 KiB at most) and a thread of its own writes it (the liaison's
`src/journal.rs`, which the collector compiles too, `4_Firmware/liaison/README.md`; the hand
controller's `src/journal.*`). **The `logger` dead**
(killed, or ended): the FIFO has no reader, each write fails (`EPIPE`; the hand controller ignores
SIGPIPE), the process's lines are lost and counted, and the process goes on — the liaison serves
the line and beats, the collector records, the hand controller relays. `run` starts no other
`logger`: that process's journal stays empty until the supervisor starts it again, and its events
and holes are in the record all the same. **The `logger` held** (syslogd stalled, the card loaded):
the FIFO fills (64 KiB), the process's writer waits on it, then its queue fills; the lines past it
are lost and counted, and no loop waits — the heartbeats and the line's deadlines are kept. When the
`logger` reads again, the first line of the process written says how many were lost before it
(`cyclops-liaison: journal: <n> lines lost`, `cyclops-collector: journal: …`, `shc: journal: …`).
The supervisor writes to syslog itself, without waiting, its losses counted (its contract § 8).

**`S41cyclops stop`** sends SIGTERM to the supervisor, which stops its processes — the three, or after
the fallback the collector and the fallback's hand controller — (SIGTERM, then SIGKILL 2 s after), **disarms the hardware watchdog** and ends; it is waited for 10 s, then killed,
and its processes stopped by name — a supervisor killed so leaves its watchdog armed: **the board
restarts** 15 s after (below). The UART is then free. `S41cyclops restart` stops, then starts.

## The hardware watchdog

**The supervisor feeds the SoC's watchdog**, and nothing else does
(`4_Firmware/supervisor/README.md`, « The hardware watchdog »; `7_Docs/contrat-superviseur.md` § 10):
one write to `/dev/watchdog0` at each turn of its loop, 50 ms at most apart. **A supervisor frozen
or dead, a kernel frozen: the board restarts** 15 s after the last write. A process frozen or dead
is the supervisor's to restart, not the board's: the watchdog does not judge the processes.

- **The kernel**: Raspberry Pi's 6.12.61 (`bcm2711` defconfig) builds the watchdog core, its sysfs
  (`CONFIG_WATCHDOG_SYSFS`: the timeout readable in `/sys/class/watchdog/watchdog0/`) and the SoC's
  driver, `bcm2835_wdt` (`CONFIG_BCM2835_WDT=y`), **in**, without `CONFIG_WATCHDOG_NOWAYOUT`: the
  supervisor's magic close stops it. The device tree of the Zero 2 W enables its node (`pm:
  watchdog@7e100000`, `bcm2835-common.dtsi`, no `status` that disables it) — the same driver
  restarts the Pi at a `reboot`.
- **Its owner**: `/etc/mdev.conf` gives `watchdog` and `watchdog0` to `cyclops-supervisor`, `0600`;
  the supervisor takes no capability for it. Opened, it is the supervisor's alone: the device opens
  once, and no process the supervisor starts inherits it.
- **Its timeout, 15 s**: `"watchdog": {"device": "/dev/watchdog0", "timeout_s": 15}` in
  `/etc/cyclops/supervisor.json`. It is **the driver's default, which the supervisor does not
  change** — it cannot set a timeout without `unsafe` (the supervisor's README, « Dependencies »):
  `drivers/watchdog/bcm2835_wdt.c` sets `.timeout = WDOG_TICKS_TO_SECS(PM_WDOG_TIME_SET)`, `0xfffff
  >> 16` = 15 s, and `.max_hw_heartbeat_ms` 15 999 ms — **the longest the hardware counts by
  itself**, so the restart of a frozen kernel needs nothing of the kernel. Shorter is not wanted:
  15 s is 300 turns of the loop, which a Pi loaded by a solve and an SD card's stall never come
  near, and a frozen board waits 15 s at most. At start the supervisor reads it back
  (`/sys/dev/char/<major>:0/timeout`) and refuses to start if it is not 15; the build checks the
  driver's source computes 15 and that no parameter on the kernel's command line moves it
  (`bcm2835_wdt.heartbeat`, `nowayout`).
- **At boot** the supervisor journals `watchdog armed: /dev/watchdog0, timeout 15 s (the driver's,
  read back in /sys/dev/char/…/timeout); fed at every turn, 50 ms at most apart while the loop
  runs`. A watchdog it cannot arm — the node absent, not its own, a timeout that is not 15 s —
  and it **starts nothing**: `not started: the watchdog /dev/watchdog0 is configured and cannot be
  armed: …` in the journal, the supervisor ended; the board does not restart (it was never armed),
  and Cyclops does not run until the card is put right.
- **At the stop** (`S41cyclops stop`, and the init's own at a `reboot` or `poweroff`) the
  supervisor stops its processes, then writes the magic close, `watchdog disarmed: V written to
  /dev/watchdog0, closed (the magic close)`: the board does not restart. Killed (`kill -9`, or by
  `S41cyclops stop` after 10 s), it does not disarm it: the board restarts — what the watchdog is
  for.

## The fallback

**The final degradation** [the human, 2026-10-24]: when the Pi can no longer run Cyclops — the
liaison dies again and again, for a fault that a state of the board or of the line sets off —, the
supervisor saves the last vital process, **the hand controller, alone on the board's UART**, so that
the user can still drive the mount, and bring it home or park it. It is the hand controller's
image's configuration (E-1, #109): the board's port, `--serial /dev/ttyAMA0`, 57 600 bauds,
upstream's delays. The rules are the supervisor's (`7_Docs/contrat-superviseur.md` § 7); here, what
the image gives them.

- **When**: the liaison **does not hold** — five runs in a row shorter than 60 s
  (`unstable_after`, `stable_ms`: the supervisor's defaults), its mark of § 7. A death alone, or
  deaths followed by a minute of run, are restarts as before.
- **What**: `/etc/cyclops/supervisor.json`, the liaison's `"fallback": {"stop": ["shc"], "start":
  ["shc-serial"]}`. The liaison is not started again; the hand controller of the relay, which
  holds the HAT, gets SIGTERM (SIGKILL 2 s after); **once both are dead and reaped**, the supervisor
  starts `shc-serial`, `/usr/bin/shc_cyclops_teenastro-serial --serial /dev/ttyAMA0 --eeprom
  /var/lib/cyclops-shc/eeprom.bin` under `cyclops-shc`, umask `077`, through `run` like the others —
  the same EEPROM: its settings are those the user made on the relay.
- **Said**: one line of severity `err`, `liaison does not hold: 5 runs in a row shorter than 60000
  ms; its fallback: liaison, shc stopped for good, then shc-serial started once every one is
  reaped`, then `liaison's fallback: liaison, shc dead and reaped; starting shc-serial` and
  `shc-serial started: pid …`.
- **No way back**: the liaison is never started again by this supervisor; **a `reboot`** (or
  `/etc/init.d/S41cyclops restart`) comes back to the normal configuration — the human's decision,
  or the watchdog's. `shc-serial` is supervised as the others: restarted with the backoff if it
  dies, never given up.
- **What it does not touch**: the collector, which loses its source and says so in its own
  records (`4_Firmware/collector/README.md`); the camera's programs, the watchdog.
- **One writer on the UART, the right loosened**: until #376 `/dev/ttyAMA0` was the liaison's alone,
  `0600`, and the rights held the one writer. The fallback's hand controller needs it under its own
  user — it holds the HAT, which the liaison's user has not — so the UART is **`0660`, owner
  `cyclops-liaison`, group `cyclops-shc`** (no other member). Least privilege is loosened by that
  much: the hand controller's user may open the UART at any time. **The one writer is then held by
  the supervisor**: it runs the liaison and `shc-serial` never together — the second starts only
  once the first is reaped, and the first is never started again (its tests,
  `the_fallback_starts_its_replacement_once_what_it_replaces_is_reaped`: the replacement's start
  after the replaced's death) —, and by the configuration, which gives the hand controller of the
  relay no port; the build checks the configuration names a serial port only in entries a fallback
  keeps apart. No capability is added, to the supervisor or to its processes.
- **The program is the board's port's**, `make serial`'s, upstream's delays (30 ms, 80 ms for
  `:GXAS#`), not the relay's 4 000 ms, which on its own line would only slow the identification to
  about 45 s and the detection of a mute mount (`4_Firmware/shc_cyclops_teenastro/README.md`, « The
  line on the board's port »). Both programs are built by the package from the same sources.
- **Under qemu** the board is absent and the liaison does not fail by itself: the proof kills it
  (SIGKILL) at each of its runs, five short runs, and watches the fallback — what it plays:
  [What was played for #376](#what-was-played-for-376). The mount driven by the hand controller on
  the UART is the card's ([step 10](#what-the-human-checks-on-the-card-and-the-mount)).

## The collector's directory and its floor

**The collector records the liaison from the boot on** (`4_Firmware/collector/README.md`): every
line the liaison publishes, as it is, and every loss, into `/var/lib/cyclops-collector`, a run of
files per start of the collector, each file carrying the boot's identity.

- **The directory is durable** (`7_Docs/contrat-enregistrement.md` § 9, D1):
  `/var/lib/cyclops-collector`, the home of `cyclops-collector`, `0750`, on the root filesystem — ext4, the card's second
  partition, read-write: it and its files survive a `reboot` and a power cut (what a power cut
  loses at most is the collector's: the records of the last second, its README, « Durability »).
  Never under `/run` nor in a tmpfs: the build resolves the path in the image, its links followed
  (`/var/run` is `/run`, `/var/log` is `/tmp`), and refuses it under `/run`, `/tmp`, `/dev`,
  `/proc`, `/sys` or a mount of `/etc/fstab`. It shares that filesystem with the image's other
  durable writers.
- **The floor: 160 MiB** (`--floor-bytes 167772160`). No write of the collector takes the free
  space of the root filesystem below it; at it, the collector records its stop and ends, and
  deletes nothing (its README, « The free-space floor »). **Why it suffices** — what the other
  durable writers of the same filesystem must still be able to write once the collector stopped:
  - **the camera's frames**, written by hand under `cyclops-capture` in `/var/lib/cyclops-capture`,
    the largest: the camera trial writes twelve frames, six of them full IMX477 ones, about 140 MB
    ([What it carries](#what-it-carries));
  - **the fiches** (`7_Docs/contrat-fiche.md` § 11, `/var/lib/cyclops/fiche/`, no writer in the
    image yet): a version and its pointer per pass, each through a temporary copy, a few kB to tens
    of kB;
  - **the hand controller's EEPROM**, `/var/lib/cyclops-shc/eeprom.bin`, replaced whole at each
    `commit()`: a few kB.

  160 MiB is 167.8 MB: the camera trial's 140 MB, and some 28 MB for the fiches, the EEPROM and
  the system's small files. The free space the collector counts is what a writer without privilege
  can take: the blocks ext4 keeps for root (5 %, Buildroot's default, about 51 MiB of the 1 GB) are
  not in it, and stay root's — the human's over ssh.
- **What is left for the records**: the root filesystem as built keeps about 898 MiB free (run
  2740, [below](#what-was-played-for-334)); without root's 51 MiB and the floor's 160, about
  **687 MiB**. The liaison alone writes 56.2 MiB (59.0 MB) an hour, measured on the host,
  tracking (the collector's README, « Limits »): **about 12 hours of recording**, a night or so, before the floor. The
  frames, when they are recorded (`7_Docs/contrat-enregistrement.md` § 11), will need another
  answer.
- **When the floor is reached** the journal says it:
  ```
  grep -E 'collector' /var/log/messages | tail -n 6
  ```
  shows `collector: cyclops-collector: stopped at the free-space floor: {"floor_bytes":167772160,…}`,
  then the supervisor's `collector exited: exit status: 3`, its restarts (`below the free-space
  floor at start: … no file opened`), slower each time up to one a minute, and « does not hold ».
  Nothing is lost of what is on the card; what the liaison publishes from then on is not recorded.
  **What the human does**:
  1. **sees the room taken**: `df -m /` (the root filesystem), `du -sh /var/lib/cyclops-*` (who
     takes it), `ls -l /var/lib/cyclops-collector | head` (the runs, oldest first);
  2. **frees runs**: copies off the card those that are wanted (`scp
     'root@cyclops.local:/var/lib/cyclops-collector/session-00000003-*' .`), then removes them
     (`rm /var/lib/cyclops-collector/session-00000003-*`) — **the oldest runs, never the last**:
     the next run takes one more than the largest number in the directory, and removing the
     largest would give its number again to new files; never a run a fiche cites
     (`7_Docs/contrat-enregistrement.md` § 9);
  3. waits a minute at most: the supervisor's next start of the collector opens the next run, and
     `grep 'collector: cyclops-collector: writing' /var/log/messages | tail -n 1` names its file.

  **The image sets no deletion policy**: who deletes, and when, is left open by the contract
  (`7_Docs/contrat-enregistrement.md` § 9). The collector never deletes.

## Build it

**On the forge**: run the workflow **`image-ost`** (`.gitea/workflows/image-ost.yml`) by hand —
Actions, `image-ost`, *Run workflow*. It runs on the `images` runner, in `ubuntu:24.04`, and
leaves one artifact, **`cyclops-zero2w`**: `cyclops-zero2w.img.xz` and `BUILD-INFO.txt`. Same
secrets as the other images (`WIFI_SSID`, `WIFI_PSK`, `SSH_AUTHORIZED_KEYS` — the checks on the card
want ssh, so set the last one), same guards: its name is not `CI`, it never runs on a push or a PR.
How long: [What was played for #334](#what-was-played-for-334).

**By hand**, in a fresh `ubuntu:24.04` amd64 container (the script installs system packages: never
on a workstation), from the repository's root:

```
docker run --rm -v "$PWD":/cyclops -w /cyclops \
    -e WIFI_SSID='<network>' -e WIFI_PSK='<passphrase>' -e SSH_AUTHORIZED_KEYS="$(cat ~/.ssh/id_ed25519.pub)" \
    ubuntu:24.04 bash 4_Firmware/ci/build-image.sh ost
```

The artifact lands in `4_Firmware/target/image-ost/artifact/`. The script (`ci/build-image.sh`, the
image's own steps in `ci/image-ost.sh`, the camera's in `ci/image-camera.sh`, shared with the hand
controller's image) first checks on github.com that the tag `v0.7.2+rpt20261009` still names the
pinned commit, installs the pinned Rust and its aarch64 target and libclang, makes the databases
(`ci/bench-data.sh`); then builds — `cyclops-camera`, `cyclops-processes` and
`shc-cyclops-teenastro` rebuilt every time, Buildroot not seeing a change of a source without a
version — and checks the result before it makes the artifact, and fails if one check fails:

- the common checks of the images: every option of the defconfig resolved as written; the wifi,
  `iw`, `nano` and `curl` under qemu, the root certificates (#80); ssh off without keys, key only
  with them (the image's dropbear under qemu); **no binary of the image needs a newer glibc than
  the image's own**; the wifi's country, the options of `brcmfmac`, `quiet` (#94); **the UART of
  GPIO 14/15 is the mount's**: `dtoverlay=disable-bt` once, its overlay on the boot partition, no
  other UART setting, no serial console, no getty on a serial port;
- **what it carries**: `cyclops-supervisor`, `cyclops-liaison` and `cyclops-collector`, aarch64,
  marked by the pinned rustc, their libraries in the image, the liaison and the collector printing
  their usage under qemu; the hand
  controller, whose `--print-config` under qemu says **the relay's delays, 4 000 ms and 4 000 ms**,
  TeenAstro `efe66bd`, `/dev/spidev0.0`, `/dev/gpiochip0`; `/usr/bin/setpriv`, util-linux's, and no
  other `setpriv`;
- **what it does not carry**: `ostserver`, `indiserver`, any `indi*` program, `libindi*`,
  `libost*`, `libQt*`, StellarSolver, nginx, OST's web front and start-up, `/usr/share/indi`, the
  LX200 server and its spy, `camview-bench`, `cyclops-bench`, the hand controller's image's start;
- **the start-up**: `S41cyclops`, `S20isp` (byte for byte the hand controller's image's), `S49ntp`,
  `/usr/lib/cyclops/run` there and executable; the init scripts' order (`S01syslogd`, `S10mdev`,
  `S20isp`, `S40network`, `S41cyclops`, `S41wifi`); `S41cyclops` starting the supervisor on its
  configuration through `run`; **the configuration as the table above**, argument for argument;
  **the collector's directory durable**: resolved in the image, links followed, under none of
  `/run`, `/tmp`, `/dev`, `/proc`, `/sys` nor any mount of `/etc/fstab`;
  `S20isp` played by the image's BusyBox under qemu against stubs (`ci/shc-isp-check.sh`);
- **the UART carries the liaison only**: the files of `/etc` and `/usr/lib/cyclops` that name a
  serial port are the configuration (once, the liaison's), `/etc/mdev.conf` (its owner line alone)
  and the record (a regular file, not executable, that no file reads); no `uart_2ndstage`, no
  `enable_uart`;
- **the HAT**: `dtparam=spi=on` once; no overlay but `disable-bt` and `imx296`; the kernel's
  `spi-bcm2835`, `spidev`, the GPIO character device;
- **the devices' owners**: `/etc/mdev.conf` begins with Cyclops's eight lines, as above, and
  Buildroot's rules follow, unchanged; **the journal**: its bound, read by `S01syslogd`, `/var/log`
  in RAM;
- **the hardware watchdog**: the kernel's configuration with `CONFIG_WATCHDOG`,
  `CONFIG_WATCHDOG_CORE`, `CONFIG_WATCHDOG_SYSFS` and `CONFIG_BCM2835_WDT` built in, without
  `CONFIG_WATCHDOG_NOWAYOUT`; `bcm2835_wdt.c` of the kernel built computing its default timeout as
  above, and that timeout the configuration's (`"watchdog": {"device": "/dev/watchdog0",
  "timeout_s": 15}`, checked with the rest of the configuration); no watchdog parameter on the
  kernel's command line; `/dev/watchdog0`'s owner line in `/etc/mdev.conf`;
- **the camera's stack** (`camera_checks` of `ci/image-camera.sh`, as the hand controller's image):
  libcamera's headers byte for byte the tag's or its build's, the API `vendor/` is patched for;
  `libcamera.so.0.7` with the tag's version, the `rpi/vc4` IPA alone with its signature matching,
  the tuning files, `cam` under qemu; `cyclops-capture` linked against the image's libcamera,
  resolved by the image's loader and answering its `help` under qemu; **`cyclops-solve` right under
  `qemu-aarch64 -cpu cortex-a53`** on the six frames of `ci/bench-data.sh`; the databases against
  their records; GNU `time`; the kernel's camera drivers and modules; `imx296.dtbo` and
  `imx477.dtbo`, `config.txt` with `camera_auto_detect=0` and `dtoverlay=imx296`;
- the record `/etc/cyclops/build.txt` (the liaison, the hand controller on the relay with its
  delays, the users, the watchdog, rustc, the programs and databases in the image); the regulatory database, btop
  and its locale under qemu, `boot_delay=0` (#94); **the root filesystem keeps at least 256 MB
  free**;
- **the users, in `rootfs.ext4` itself**: Buildroot makes the users and applies the permission
  table when it makes the root filesystem's image, after the post-build scripts — in `rootfs.ext4`,
  not in `output/target`. The build extracts it (`debugfs -R "rdump / …"`, owners and modes kept)
  and checks the six users and their ids, `/bin/false` and no password, the two groups and their
  members (`cyclops-liaison` and `cyclops-collector` in `cyclops-supervised`, `cyclops-collector`
  alone in `cyclops-liaison-clients`), no other membership, and the homes' owners and modes — the
  collector's `/var/lib/cyclops-collector`, `0750`;
- **the start-up, under qemu-user, on that extracted tree** (`ci/cyclops-image-check.py`), as root
  in the build's container: the image's syslogd on `/dev/log`; `/dev/ttyAMA0`, a link to a
  pseudo-terminal nobody answers, owned as `/etc/mdev.conf` gives it; `/dev/watchdog0`, **a plain
  file** owned as `/etc/mdev.conf` gives it, which the supervisor writes to as to the device (the
  check refuses to run where a `/dev/watchdog0` exists: it never touches the build machine's); then
  the image's
  **`S41cyclops start`**, played by its BusyBox — the HAT stubbed (no module, no HAT here). The
  collector's directory is given, on the build machine, the owner and mode it has in the tree, and
  taken out of the tree: qemu maps a path the tree does not hold to the build machine's, and the
  collector creates its files by their absolute path, as the `/run` directories `S41cyclops`
  makes live there. It checks: the supervisor journals its three processes started and **the
  liaison's and the collector's heartbeats**; **each process under its user** — read in
  `/proc/<pid>/status`: the supervisor uid 310 with exactly `CAP_KILL`, `CAP_SETUID`, `CAP_SETGID`
  (permitted, effective, ambient and bounding), the liaison uid 311 in `cyclops-supervised`, the
  collector uid 315 in `cyclops-supervised` and `cyclops-liaison-clients`, and the hand controller
  uid 312 **with no capability**, no_new_privs for all four; **the collector connected** to the
  liaison's socket, and **its first file**, `session-00000001-000001.cyrec`, its own, `0640`, read
  record by record: **its `boot` with the machine's `boot_id`**, the kernel's, **the liaison's
  `hello`** and its states; **the liaison alone holds the UART**, of every process of the machine,
  and writes on it; **its socket** is `srwxrwx---`, `cyclops-liaison:cyclops-liaison-clients`: a
  process given that group reads the liaison's `hello` and its state, **the session `searching`**
  (a board never identified — not `mute`, which is a session lost after an opening:
  `7_Docs/contrat-socket-liaison.md` § 3.1), while the hand controller's user and the camera's,
  without the group, **are refused**; the journal holds the liaison's and the hand controller's own
  lines under their names; **the watchdog armed** (`timeout 15 s`, unverified: a plain file
  publishes no timeout), **fed** while the supervisor runs, and **held by no other process** of
  the machine — none it starts inherits it (each user's processes looked at by that user; the
  supervisor's own descriptors no one may read in the build's container, its feeds show it holds
  it); **the liaison killed (SIGKILL), the supervisor journals its death
  and starts it again**, under another pid, which beats, the watchdog still fed, and **the collector,
  the same process, records the liaison's new run in its second file** (its `boot`, then
  `new_instance`); then `S41cyclops stop`: the supervisor stops its three processes, **disarms the
  watchdog** — its line after « every process
  stopped », the file's last byte its only `V` — and ends, nothing left. Then **the camera's program and the solver, each under its user**,
  through the image's `setpriv` as [Switch the camera](#switch-the-camera) runs them — the shell
  that executes each reads its own credentials in `/proc`: under `cyclops-capture` (313, its group
  alone, no capability, no_new_privs) `cyclops-capture help` answers its usage, and that user writes
  a frame of `ci/bench-data.sh` (the first whose database the image holds, `imx296-orion`) in its
  home, `/var/lib/cyclops-capture`, `0644`; under `cyclops-solve` (314, the same) **`cyclops-solve
  solve` reads the image's database and that frame from the capture's home and solves it at its
  pointing** (within 0.01°, `cyclops-bench`'s right); that user may not write in the capture's home.
  A frame from the camera itself needs the camera: the card's (below).

  Under qemu-user a program of the image cannot execute another program of the image by itself:
  qemu hands the exec to the build machine's kernel, which runs an aarch64 binary only through a
  binfmt_misc handler — the `images` runner has none, and no job can register one (#218) — and reads
  a script's `#!/bin/sh` as its own `/bin/sh`. #221's library replaced one exec, the hand
  controller's restart; this start-up is a chain of them (the init script, `start-stop-daemon`,
  `setpriv`, `run`, `setpriv` again, the program, the loggers). So the proof preloads in every
  program a test library, **`ci/qemu-exec-preload.c`**, which makes every exec of a file of the
  image (`execve`, `execv`, `execvp`, `execvpe`, `posix_spawn`, `posix_spawnp`) an exec of the build
  machine's qemu on it, the file resolved in the image's root (its links followed there; a path
  that is not there does not exist, `ENOENT`, as on the card), a script run by its interpreter as
  the kernel would, `-0` keeping `argv[0]`, the library and its two
  variables given again to the next program; the pid does not change. It is compiled by Buildroot's
  cross compiler into `output/qemu-exec-preload/`, **not in the image**, and the build checks it is
  absent from the target and from the extracted tree; its SHA-256 goes in `BUILD-INFO.txt`. The
  proof preloads a copy of it put in `/usr/lib` of the extracted tree, its scratch copy of the image
  under `/tmp`, **by its bare name and set-user-ID** (`LD_PRELOAD=cyclops-proof-qemu-exec-preload.so`):
  the supervisor and the shell that starts its processes hold ambient capabilities and run in
  glibc's secure-execution mode, which drops a preloaded path with a slash without a word, and takes
  a bare name from the system's library directories only if the file is set-user-ID (`ld.so(8)`;
  trial runs 2650 to 2673 lost the library, by a path, at the first process with capabilities). **What
  this does not prove**: the card's kernel executing these files, the card's init running
  `S41cyclops`, mdev giving the devices their owners, the real UART, HAT and camera — the card's to
  show (below).

`BUILD-INFO.txt` also gives the commit, rustc, each program's SHA-256 and libraries, the hand
controller's configuration, `setpriv`'s version, the init scripts, the supervisor's configuration,
the UART's and the HAT's lines, the devices' owners, the users as read in `rootfs.ext4`, the
journal, every camera line (libcamera's tag, commit and tarball SHA-256, the header check, `cam`,
what `cyclops-solve` answered under qemu, the databases, the kernel's camera modules), ssh, the
wifi, btop, the boot, the root filesystem's use, the glibc checks, **the start-up under qemu, line
by line**, the build time, the sizes and checksums of `sdcard.img` and of the `.img.xz`. The card
has its record in `/etc/cyclops/build.txt`.

## Flash it, wire the mount and the HAT, power it

1. **Get the artifact** `cyclops-zero2w` of the run, and **flash** `cyclops-zero2w.img.xz` on a
   card of **2 GB or more** (the root filesystem is 1 GB), as for the measurement image
   ([Flash, wait, read, report](#flash-wait-read-report), step 2; the file name changes).
2. **The HAT** (Waveshare 1.3" OLED HAT) on the Pi's header, held **with the joystick's up at the
   top**, as for the hand controller's image ([its wiring](#flash-it-wire-it-power-it), step 2).
3. **The mount**: its hand-controller port wired to **GPIO 14 (the Pi's TXD) and 15 (RXD), and
   ground** — the wiring and its levels are the hardware's (spec, § L'interface), not this image's;
   57 600 bauds, 8N1, which the liaison sets. The mount may be on before the Pi or switched on
   after it: the liaison opens its session again and again until the board answers.
4. **The camera**, if it is to be used: the IMX296 on the camera connector **before powering up**
   (the overlay is read at boot; [Switch the camera](#switch-the-camera) for the HQ camera).
5. **Power the Pi** (on its own supply: the mount does not power it). Within seconds of the boot
   the screen shows the hand controller's intro. It joins the wifi of `WIFI_SSID` — **2.4 GHz
   only** — and is **`cyclops.local`**: `ssh root@cyclops.local` once the wifi is up.

## What the human checks on the card and the mount

On the card, with the mount, the HAT and ssh — what makes the trial (tickets #334, #350 for the
watchdog, step 7, #375 for the collector, step 9, and #376 for the fallback, step 10). Report each
with the run number of the image.

1. **The liaison opens its session.** The mount on:
   ```
   grep -E 'cyclops-supervisor|liaison' /var/log/messages | head -n 20
   ```
   shows `supervising 4 processes (liaison, collector, shc, shc-serial), heartbeats on
   /run/cyclops-supervisor/supervisor.sock; in reserve: shc-serial; fallbacks: liaison replaced by
   shc-serial (stopping liaison, shc)`, `liaison started: pid …, run 1`,
   `liaison beats:
   pid …`, `liaison: cyclops-liaison: listening at /run/cyclops/liaison.sock`, then the liaison's
   events, **`session_opened`** among them (`grep session_ /var/log/messages`). The mount switched on
   after the Pi: the session opens within seconds of it, by itself.
2. **The hand controller drives the mount through it.** The screen shows the intro, then « Main
   Unit Version », the main page (RA, Dec): a direction held, the mount moves, released, it stops;
   tracking on and off; a goto from a catalogue — the mount does what it does with the original
   hand controller, **its frames passing through the liaison**: `grep -E 'handset|relay'
   /var/log/messages` shows the relay connected and the gestures the liaison read back
   (`handset_gesture`). Behind the relay each frame may wait for the liaison's work on the line:
   a slower screen than on the hand controller's image is expected, a frame lost is not.
3. **The supervisor restarts a process that is killed.**
   ```
   kill $(pidof cyclops-liaison); sleep 3
   grep cyclops-supervisor /var/log/messages | tail -n 4
   ```
   shows `liaison exited: signal: 15 (SIGTERM), after … ms; restart in 1000 ms`, then `liaison
   started: pid …, run 2` and `liaison beats: pid …` — the hand controller loses the line for a
   few seconds and comes back on the new liaison by itself. The same with `kill -9`, and with
   `kill $(pidof shc_cyclops_teenastro)` (the screen goes out, then the intro again).
4. **Each process under its user, the devices theirs alone:**
   ```
   ps -o user,pid,args | grep -E 'cyclops|shc' | grep -v grep
   for p in cyclops-supervisor cyclops-liaison cyclops-collector shc_cyclops_teenastro; do
       echo "$p: $(grep -E '^(Uid|Groups|CapEff|CapAmb|NoNewPrivs)' /proc/$(pidof $p)/status | tr -s '\t\n' ' ')"
   done
   ls -l /dev/ttyAMA0 /dev/spidev0.0 /dev/gpiochip0 /dev/video0 /dev/media0 /dev/dma_heap/
   ls -l /run/cyclops/liaison.sock /run/cyclops-supervisor/supervisor.sock
   ```
   — the supervisor `cyclops-supervisor`, `CapEff 00000000000000e0` (kill, setgid, setuid); the
   liaison `cyclops-liaison`, the collector `cyclops-collector` (groups 315 320 321) and the hand
   controller `cyclops-shc`, `CapEff 0000000000000000`;
   `/dev/ttyAMA0` `crw-rw---- cyclops-liaison cyclops-shc`, `/dev/spidev0.0` and `/dev/gpiochip0` `cyclops-shc`,
   the camera's nodes `cyclops-capture`; the two sockets `srwxrwx---`.
5. **The journal shows it all**: steps 1 and 3 read it; `cat /proc/cmdline; cat /proc/consoles`
   (no console on `ttyAMA0`), `cat /etc/cyclops/build.txt` complete the report.
6. **The stop**: `/etc/init.d/S41cyclops stop` — `every process stopped` in the journal, the screen
   goes out, `pidof cyclops-liaison` gives nothing; `/etc/init.d/S41cyclops start` brings them back.
7. **The hardware watchdog** — what qemu cannot play, the board's restart ([The hardware
   watchdog](#the-hardware-watchdog)). Before the gestures:
   ```
   grep 'watchdog armed' /var/log/messages
   ls -l /dev/watchdog /dev/watchdog0
   cd /sys/class/watchdog/watchdog0 && cat identity timeout nowayout state
   ```
   — **the boot's line**, `watchdog armed: /dev/watchdog0, timeout 15 s (the driver's, read back in
   /sys/dev/char/…/timeout)`; both nodes `crw------- cyclops-supervisor`; `Broadcom BCM2835 Watchdog
   timer`, `15`, `0`, `active`. Then four gestures, each from a fresh boot, the time of each said
   in the report (the journal is in RAM: a restart loses it; `uptime` after the reconnection tells
   a restart):
   1. **the supervisor frozen**: `kill -STOP $(pidof cyclops-supervisor); date` — **the board
      restarts within 15 s** (ssh drops, the screen goes out, then the intro); its processes ran
      until then;
   2. **the clean stop**: `/etc/init.d/S41cyclops stop` — `watchdog disarmed: V written to
      /dev/watchdog0, closed (the magic close)` in the journal, after `every process stopped`;
      `cat /sys/class/watchdog/watchdog0/state` says `inactive`; a minute later **the board has not
      restarted** (`uptime`); `/etc/init.d/S41cyclops start` arms it again (the boot's line again);
   3. **the supervisor killed**: `kill -KILL $(pidof cyclops-supervisor); date` — **the board
      restarts within 15 s**, the liaison and the hand controller running unsupervised until then;
   4. a **`reboot`**: the board restarts once, normally (the init's stop disarms it, the driver
      stops it at the restart): no second restart 15 s after the boot.
8. **The camera**, the IMX296 connected before power-up, under its user ([below](#switch-the-camera)) —
   what qemu could not play, the camera's nodes being the card's: `cam --list` lists it; `cd
   /var/lib/cyclops-capture` then `cyclops-capture capture --mode … --exposure-us … --gain …
   --frames 1 --out .` (a mode `cyclops-capture modes` lists) writes a frame there, owned
   `cyclops-capture`, with no `Permission denied` on a node; `cyclops-solve solve --db
   /usr/share/cyclops/db/imx296-16mm.t3db --fov … <that frame>` under its user reads it (solved under
   the sky, a typed failure on the bench: both say it was read).
9. **The collector records, and its records survive a reboot** (#375). The mount on, its session
   open:
   ```
   grep -E 'collector' /var/log/messages | head -n 5
   ls -l /var/lib/cyclops-collector; sleep 60; ls -l /var/lib/cyclops-collector
   cat /proc/sys/kernel/random/boot_id
   ```
   — `collector started: pid …, run 1`, `collector beats: pid …`, `collector: cyclops-collector:
   writing /var/lib/cyclops-collector/session-…-000001.cyrec (boot <the boot_id above>, floor
   167772160 bytes)` and `connected to /run/cyclops/liaison.sock`; the directory
   `drwxr-x--- cyclops-collector`, its file `-rw-r----- cyclops-collector`, **grown** within the
   minute (about 1 MB a minute, the liaison tracking: the collector's README, « Limits »). Note the
   file's name and size, then **`reboot`**; once the card is back (`ssh`), `ls -l
   /var/lib/cyclops-collector` shows **the same file, at least that size, and a new run** beside it
   (one more in `<run>`), and the new `boot_id` differs from the one noted. `df -m /` says the room
   left; [The collector's directory and its floor](#the-collectors-directory-and-its-floor) says
   what to do at the floor.
10. **The fallback: the hand controller alone on the line** (#376, [The fallback](#the-fallback)).
    The mount on, the session open, the hand controller on its main page. Kill the liaison as
    soon as it is started again, five times (its runs then last a few seconds; the backoff spaces
    them 1, 2, 4 and 8 s):
    ```
    for k in 1 2 3 4 5; do
        until p=$(pidof cyclops-liaison); do sleep 0.2; done
        kill -9 $p; echo "killed $p"; sleep 0.5
    done
    sleep 5; grep cyclops-supervisor /var/log/messages | tail -n 8
    ps -o user,pid,args | grep -E 'cyclops|shc' | grep -v grep
    ```
    — the fifth `liaison exited: signal: 9 (SIGKILL), …; not started again: replaced by shc-serial,
    its fallback`, then **the `err` line** `liaison does not hold: 5 runs in a row shorter than
    60000 ms; its fallback: liaison, shc stopped for good, then shc-serial started once every one
    is reaped`, `shc replaced by liaison's fallback: SIGTERM to pid …`, `shc stopped: …; replaced,
    not started again`, `liaison's fallback: liaison, shc dead and reaped; starting shc-serial`,
    `shc-serial started: pid …`; `ps` shows no `cyclops-liaison`, and
    `shc_cyclops_teenastro-serial --serial /dev/ttyAMA0` under `cyclops-shc`. Then, **with the hand
    controller alone**:
    1. the screen goes out, then the intro, « Main Unit Version », the main page: the board
       identified on its own port (within seconds; `grep 'shc:' /var/log/messages | tail` says the
       line `serial /dev/ttyAMA0 at 57600`);
    2. **it moves the mount**: a direction held, the mount moves, released, it stops;
    3. **a goto, and its stop**: a goto from a catalogue starts; stopped by a key during the slew,
       the mount stops;
    4. **home or park**: the mount brought home (or parked) from the hand controller's menu, and it
       gets there;
    5. `sleep 120; grep -c 'liaison started' /var/log/messages` — the count has not grown: the
       liaison is not started again (two minutes, two backoffs of the cap and more); `ls -l
       /var/lib/cyclops-collector` — the collector still runs, and its file has stopped growing
       after the hole `disconnected` (it lost its source, recorded so, and tries again every 250 ms:
       `4_Firmware/collector/README.md`, « The connection, and `since` »);
    6. **a `reboot`**: once the card is back, steps 1 and 2 again — `supervising 4 processes …`,
       the liaison started, its session open, the hand controller on the relay; `pidof
       shc_cyclops_teenastro-serial` gives nothing.

## Switch the camera

**The camera — the IMX296 by default.** For the **Raspberry Pi HQ camera (IMX477)** instead,
**from a PC**, before booting the card with it: put the card in the PC; its first partition is
FAT, readable by any system; open **`config.txt`** there in a text editor and replace the line

```
dtoverlay=imx296
```

with

```
dtoverlay=imx477
```

Save, eject. Leave `camera_auto_detect=0` as it is: with it, the firmware loads no camera overlay
of its own beside the one named. Leave `dtoverlay=disable-bt` and `dtparam=spi=on` too: they are the
mount's UART and the HAT. Back to the IMX296: the other way round. Nothing else changes — the
IMX477's tuning file and database are in the image too.

**The camera's devices are `cyclops-capture`'s**: run the camera's programs under that user (root
can too; the procedures on the card, `4_Firmware/capture/README.md` and `4_Firmware/solve/README.md`,
run on the hand controller's image, #124):

```
setpriv --reuid=cyclops-capture --regid=cyclops-capture --init-groups --inh-caps=-all --nnp -- cam --list
setpriv --reuid=cyclops-capture --regid=cyclops-capture --init-groups --inh-caps=-all --nnp -- \
    cyclops-capture help                       # its frames in /var/lib/cyclops-capture
setpriv --reuid=cyclops-solve --regid=cyclops-solve --init-groups --inh-caps=-all --nnp -- \
    cyclops-solve help                         # reads the frames and /usr/share/cyclops/db
```

A device libcamera opens that `/etc/mdev.conf` does not give to `cyclops-capture` shows as
`Permission denied` under that user and not as root: report which.

## ssh, memory and load

ssh as for the measurement image ([ssh](#ssh)), off unless the build had `SSH_AUTHORIZED_KEYS`:
`ssh root@cyclops.local`. What to read, and report with the run number of the image:

```
free -m                                        # the memory, total, used, available
uptime                                         # the load averages (1, 5, 15 min)
top -b -n 1 | head -n 20                       # the processes by CPU, with their VSZ
for p in cyclops-supervisor cyclops-liaison cyclops-collector shc_cyclops_teenastro; do
    for pid in $(pidof "$p"); do printf '%-24s %s\n' "$p" "$(grep -E 'VmRSS|VmHWM' /proc/$pid/status | tr -s ' \n' ' ')"; done
done                                           # resident memory now (VmRSS) and at its peak (VmHWM)
df -m /                                        # the root filesystem: its room for frames and records
du -sh /var/lib/cyclops-collector              # the collector's records
```

**`btop`** (#94) shows the same live — `q` quits. Also useful: `tail -f /var/log/messages`,
`/etc/init.d/S41cyclops restart`, `date` (the clock: without the internet there was no NTP —
`date -s '2026-10-20 21:30'` sets it, in UTC), `cat /etc/cyclops/build.txt`.

## What was played for #334

**The image built whole**, on the `images` runner, in `ubuntu:24.04`: trial run **2712** of the
forge (a throwaway workflow, removed since), `build-image.sh ost` as delivered, to its end —
throwaway wifi credentials made in the run, no ssh key (ssh off) — on commit `3fe1845`; then, for
the camera's program and the solver under their users (the review of #345), trial run **2740** on
commit `e9fcf98`, the same build with those checks, every check green again. Every
check green: the camera's stack as before (libcamera `v0.7.2+rpt20261009`, its 32 headers byte for
byte, `cam` under qemu, `cyclops-solve` right on the six frames under `qemu-aarch64 -cpu cortex-a53`,
the databases against their records); the hand controller's `--print-config` with the relay's
delays (`timeout_ms 4000`, `gxas_timeout_ms 4000`); `setpriv` util-linux's; nothing of OST, INDI or
Qt; the configuration, the UART, the HAT, `mdev.conf` and the journal as above; **the root
filesystem: 1024 MiB, 125 MiB used, 898 MiB free**; the users read in `rootfs.ext4` —
`cyclops-supervisor` (310) to `cyclops-solve` (314), `cyclops-supervised` (320: `cyclops-liaison`),
`cyclops-liaison-clients` (321: nobody), the homes `cyclops-shc` 0700 and `cyclops-capture` 0755.

**The start-up under qemu** (`ci/cyclops-image-check.py`, its lines in `BUILD-INFO.txt`):

```
supervisor: uid 310 (cyclops-supervisor), groups 310, CapPrm/CapEff/CapAmb 00000000000000e0, CapBnd 00000000000000e0, NoNewPrivs 1
liaison: uid 311 (cyclops-liaison), groups 311 320, CapPrm/CapEff/CapAmb 0000000000000000, NoNewPrivs 1
hand controller: uid 312 (cyclops-shc), groups 312, CapPrm/CapEff/CapAmb 0000000000000000, NoNewPrivs 1
UART: held by the liaison and by no other process, each user's processes looked at by that user for 20 s; written on it: b'#:GVP#:GVP##:GVP##…'
socket: /run/cyclops/liaison.sock 311:321 0770; uid 314 with the group cyclops-liaison-clients: hello (protocol 2.0), state: session {"attempts": 10, "state": "searching"}, line 'serial /dev/ttyAMA0 57600', handset connected True
socket: cyclops-shc (uid 312), without the group: refused: [Errno 13] Permission denied
socket: cyclops-capture (uid 313), without the group: refused: [Errno 13] Permission denied
cyclops-supervisor[…]: liaison beats: pid …, period announced 1000 ms
liaison exited: signal: 9 (SIGKILL), after 20850 ms; restart in 1000 ms
liaison started: pid …, run 2; heartbeat every 1000 ms, frozen after 3000 ms without
stopped: every process stopped
cyclops-capture: uid 313, groups 313, CapPrm/CapEff/CapAmb 0, NoNewPrivs 1; `cyclops-capture help` answered its usage; its user wrote /var/lib/cyclops-capture/imx296-orion.cyraw (1984980 bytes, 313:313 0644)
cyclops-solve: uid 314, groups 314, CapPrm/CapEff/CapAmb 0, NoNewPrivs 1; /usr/share/cyclops/db/imx296-16mm.t3db and /var/lib/cyclops-capture/imx296-orion.cyraw read, solved at ra 83.80000 dec -1.19999 roll 0.000 (the frame's pointing 83.8 -1.2 0, within 0.01°)
cyclops-solve: refused writing in /var/lib/cyclops-capture: /bin/sh: line 0: can't create cyclops-solve-was-here: Permission denied
```

The last three lines are run 2740's; the others run 2712's, which 2740 gave again but for the pids
and times. The camera's own frame — libcamera opening the sensor's nodes under `cyclops-capture` —
needs the camera: the card's ([step 8](#what-the-human-checks-on-the-card-and-the-mount)).

The hand controller, without a HAT under qemu (`cannot open /dev/spidev0.0`, `/dev/gpiochip0`: the
screen dark, no keys, as it says), **connected to the liaison's relay** (`shc: connected to the
relay 127.0.0.1:4031`; the liaison's event `handset_connected`, its state `handset connected
True`), found no board behind it (the line a pseudo-terminal nobody answers), and **restarted
itself** about every 47 s (`restart 1` … — its `/proc/self/exe`, through the library, the same pid
for the supervisor), as it does on its image when the mount is off. Its EEPROM could not be
written under qemu (`cannot write /var/lib/cyclops-shc/eeprom.bin.new`: the extracted tree's
directory is not where qemu creates a new file) — on the card the directory is its own.

**What it took** (trial runs **2646** to **2712**), each a fact of the build machine, not of the
image, and each now held by the proof:

- run 2646, a throwaway check of the `images` runner's container: it maps users beyond root,
  `setpriv` gives the supervisor's three capabilities as ambient ones, its child under another
  user gets none, the supervisor's SIGTERM reaches it, and a socket in a setgid directory takes its
  group;
- runs 2650 to 2677: under the supervisor's credentials the library was not loaded — glibc's
  secure-execution mode drops a preloaded path with a slash; preloaded by a bare name, set-user-ID,
  from the extracted tree's `/usr/lib`, it is;
- run 2682: BusyBox's `ash` tries `/bin/id` before `/usr/bin/id`; passed as it was, the build
  machine's own `id` ran: a path that is not in the image now fails with `ENOENT`;
- runs 2688 and 2693: the liaison holds the line only during an opening, and root in that
  container cannot read another user's descriptors: each user looks at its own processes, over
  20 s;
- run 2706: the supervisor ended at once on SIGTERM, but nothing reaps it in a container with no
  init: `S41cyclops` and the proof count a zombie as ended;
- run 2712: every check green, the lines above;
- run 2733: qemu maps no `chdir` into the tree — the capture's user could not enter
  `/var/lib/cyclops-capture` by that name, nor create a file there by an absolute one (the shell
  enters the tree's own directory, its owner and mode the image's, and writes by a relative name);
- run 2740: every check green, the camera's program and the solver under their users included.

**Buildroot's make** 1575 s, the whole script 1755 s (29 minutes) on run 2712, 1822 s and 2004 s
(33 minutes) on run 2740 (on the runner's caches); `sdcard.img` 1 107 296 768 bytes,
`cyclops-zero2w.img.xz` 45 782 116 bytes (2712), 45 770 480 (2740).

In the engineer's pod: the four defconfigs resolve as written under Buildroot 2026.08 (the
hand controller's image keeps `BR2_PACKAGE_SHC_CYCLOPS_TEENASTRO_SERIAL`); Buildroot's `mkusers` on
`users.txt` (the users, groups, members and homes above); `ci/qemu-exec-preload.c` on the build
machine with a stand-in for qemu (scripts, nested `#!` with an argument, relative and absolute
links, `PATH`, `posix_spawn`, `/proc/self/exe`, `ENOENT`); `/usr/lib/cyclops/run`'s phases and its
refusals; the checks of the UART's files, `mdev.conf` and the configuration on the overlay.

Not played: the card (the human's, [above](#what-the-human-checks-on-the-card-and-the-mount)).

## What was played for #350

**The image built whole** with the hardware watchdog, on the `images` runner, in `ubuntu:24.04`:
trial run **2768** of the forge (a throwaway workflow, removed since), `build-image.sh ost` as
delivered, throwaway wifi credentials, no ssh key, on commit `64dfc22`. Every check green, the
watchdog's among them:

```
watchdog: kernel: watchdog core, its sysfs and bcm2835_wdt built in, no NOWAYOUT; bcm2835_wdt's default timeout 15 s (PM_WDOG_TIME_SET 0x000fffff ticks of 1/65536 s, the hardware's longest: 15999 ms), no parameter on the command line; /etc/cyclops/supervisor.json: /dev/watchdog0, timeout_s 15
/etc/mdev.conf: ttyAMA0 to cyclops-liaison; watchdog, watchdog0 to cyclops-supervisor; spidev0.0, gpiochip0 to cyclops-shc; video*, media*, v4l-subdev*, dma_heap/* to cyclops-capture; 0600; then Buildroot's rules
```

and, in the start-up under qemu:

```
cyclops-supervisor[…]: watchdog armed: /dev/watchdog0, timeout 15 s (not read back (not a character device): unverified); fed at every turn, 50 ms at most apart while the loop runs
watchdog: fed 40 times in 2 s by the supervisor (pid …); held by no other process, each user's looked at by that user
watchdog: fed 40 times in 2 s after the restart
cyclops-supervisor[…]: stopped: every process stopped
cyclops-supervisor[…]: watchdog disarmed: V written to /dev/watchdog0, closed (the magic close)
watchdog: 530 feeds, then V, its only one (the magic close)
```

— the rest of the proof as run 2740's. Run **2764**, before it, failed on the proof's first form,
which wanted to see the supervisor holding the file: in the runner's container no one may read the
supervisor's descriptors (its capabilities make it non-dumpable, root has no `CAP_SYS_PTRACE`); the
proof now checks that no other process holds it, the feeds saying the supervisor does. Buildroot's
make 1561 s, the whole script 1751 s; `cyclops-zero2w.img.xz` 45 781 400 bytes.

Not played: the card — the read-back of the real driver's timeout and the board's restart
([step 7](#what-the-human-checks-on-the-card-and-the-mount)).

## What was played for #375

**The image built whole** with the collector, on the `images` runner, in `ubuntu:24.04`: trial run
**2899** of the forge (a throwaway workflow, removed since), `build-image.sh ost` as delivered,
throwaway wifi credentials, no ssh key, on commit `0df1339`. Every check green, the collector's
among them: its usage under qemu, the configuration as the table above, its directory durable
(resolved in the image, under no tmpfs of `/etc/fstab`), the users read in `rootfs.ext4` —
`cyclops-collector` (315) in `cyclops-supervised` (320: `cyclops-liaison`, `cyclops-collector`) and
`cyclops-liaison-clients` (321: `cyclops-collector`), `/var/lib/cyclops-collector` its own, `0750`.
In the start-up under qemu:

```
supervising 3 processes (liaison, collector, shc), heartbeats on /run/cyclops-supervisor/supervisor.sock
collector beats: pid …, period announced 1000 ms
collector: pid …, uid 315 (cyclops-collector), groups 315 320 321, CapPrm/CapEff/CapAmb 0000000000000000, CapBnd 00000000000000e0, NoNewPrivs 1
collector: cyclops-collector: connected to /run/cyclops/liaison.sock
collector: /var/lib/cyclops-collector/session-00000001-000001.cyrec, 315:315 0640, 4 records: boot 430d7b3f-… (the kernel's), the liaison's hello (protocol 2.2, instance …), 2 states
collector: the liaison's new run in /var/lib/cyclops-collector/session-00000001-000002.cyrec, by the same collector (pid …): boot 430d7b3f-…, new_instance {"instance": …, "last_event": 2, "previous": …}
stop: the supervisor, the liaison, the collector and the hand controller ended
```

— the rest of the proof as run 2768's. Run **2894**, before it, failed on the first form of the
directory's check, which looked for `/var/lib/cyclops-collector` in Buildroot's target: the
directory is made with the users, in `rootfs.ext4`, after it; the check now resolves the path there
and looks for its parent, `rootfs.ext4` holding the directory itself. Buildroot's make 1256 s, the
whole script 1376 s; `cyclops-zero2w.img.xz` 45 838 284 bytes.

Not played: the card — the collector's files after a `reboot`, its throughput and its `sync` on the
SD card ([step 9](#what-the-human-checks-on-the-card-and-the-mount)).

## What was played for #376

**The image built whole** with the fallback, on the `images` runner, in `ubuntu:24.04`: trial run
**2928** of the forge (a throwaway workflow, removed since), `build-image.sh ost` as delivered,
throwaway wifi credentials, no ssh key, on commit `26bc548`. Every check green at the first run:
both hand controllers under qemu (`timeout_ms 4000, gxas_timeout_ms 4000` for the relay's;
`timeout_ms 30, gxas_timeout_ms 80, serial_baud 57600` for the fallback's), the configuration as
the table above, a serial port named by `liaison` and `shc-serial` alone and the HAT's program run
by `shc` and `shc-serial` alone, each pair kept apart by the liaison's fallback, `/etc/mdev.conf`'s
`ttyAMA0 cyclops-liaison:cyclops-shc 660`. In the start-up under qemu, the UART a pseudo-terminal
`311:312 0660`, held by the liaison alone for 20 s first; then the liaison killed at each of its
runs:

```
liaison exited: signal: 9 (SIGKILL), after 23690 ms; restart in 1000 ms
liaison exited: signal: 9 (SIGKILL), after 2935 ms; restart in 2000 ms
liaison exited: signal: 9 (SIGKILL), after 501 ms; restart in 4000 ms
liaison exited: signal: 9 (SIGKILL), after 459 ms; restart in 8000 ms
liaison exited: signal: 9 (SIGKILL), after 491 ms; not started again: replaced by shc-serial, its fallback
daemon.err cyclops-supervisor[…]: liaison does not hold: 5 runs in a row shorter than 60000 ms; its fallback: liaison, shc stopped for good, then shc-serial started once every one is reaped
shc replaced by liaison's fallback: SIGTERM to pid …
shc stopped: signal: 15 (SIGTERM), 51 ms after SIGTERM; replaced, not started again
liaison's fallback: liaison, shc dead and reaped; starting shc-serial
shc-serial started: pid …, run 1; no heartbeat, its death watched
hand controller of the fallback: pid …, uid 312 (cyclops-shc), groups 312, CapPrm/CapEff/CapAmb 0000000000000000, NoNewPrivs 1
UART: after the fallback, held by the fallback's hand controller (pid …) and by no other process for 20 s; written on it: b':GVP###:GVP##:GVP#:GVP#:GVP#…'
fallback: the liaison not started again (30 lines since, the 20 s of the UART's look among them), the collector (pid …) running, untouched
stop: the supervisor, the collector and the fallback's hand controller ended (the liaison and the relay's hand controller before, by the fallback)
```

— five kills, the first run (23.7 s) shorter than `stable_ms` too; the rest of the proof as run
2899's. Buildroot's make 1370 s, the whole script 1634 s; `cyclops-zero2w.img.xz` 45 748 864 bytes.

Not played: the card — the board identified by the hand controller on its own port, the mount
driven, a goto stopped, the mount brought home, the `reboot` that comes back
([step 10](#what-the-human-checks-on-the-card-and-the-mount)).

## Its limits

- **Not tried on a card**: the start-up was played under qemu on the image's own root filesystem;
  the card's init, mdev and the devices' owners, the real UART with a board, the HAT, the hand
  controller through the relay on a real mount, the camera under its user — libcamera opening its
  nodes, `cyclops-capture` writing a frame of the sensor — are the card's to show
  ([What the human checks](#what-the-human-checks-on-the-card-and-the-mount)); the solver under its
  user, on a frame in the capture's home, is played under qemu.
- **The hardware watchdog is not tried on a card** (#350): under qemu its device is a plain file,
  armed, fed, inherited by no process the supervisor starts and disarmed at the stop; the read-back of the driver's
  timeout, the board's restart when the supervisor freezes or dies, and none at the clean stop are
  the card's ([step 7](#what-the-human-checks-on-the-card-and-the-mount)). **A supervisor that
  dies** (SIGKILL, a crash) leaves its processes running, unsupervised, until the board restarts,
  15 s after. A loop that turns but supervises badly (a fault of its logic) keeps feeding it: the
  watchdog says the supervisor runs, not that it supervises well.
- **`S41cyclops stop` that waits more than 10 s** for the supervisor — a process stuck in the kernel
  — kills it, and the board restarts 15 s after: a stop that does not end is taken as a death.
- **The relay is a TCP port of the loopback**: any process of the Pi may connect to
  `127.0.0.1:4031` — one connection at a time, under the relay's guards (the liaison README). File
  rights do not apply to it; every process of this image is Cyclops's, and none but the hand
  controller connects. A rule of the kernel's firewall by user (`owner` match) would close it to the
  others — not here.
- **One client of the liaison's socket** in the image, the collector; root (the human over ssh)
  reads it too. The pointing, the screen and the phone's panel will join the group
  `cyclops-liaison-clients` with their tickets.
- **The collector is not tried on a card**: under qemu it starts, connects, beats, writes its
  file with its `boot` and the liaison's `hello`, and follows the liaison's restart; its files after
  a `reboot` on the card's ext4, its throughput and the duration of a `sync` on the SD card are the
  card's ([step 9](#what-the-human-checks-on-the-card-and-the-mount)). Its floor is proven by the
  collector's tests, not on the card; the records fill the root filesystem to it in about 12
  hours of the liaison alone. **It records the liaison only**: the camera is its ticket 2/2.
- **The fallback is not tried on a card**: under qemu the liaison is killed until it does not hold,
  and the fallback's hand controller takes the line alone and writes on it; the board identified
  on its own port, the mount driven, a goto stopped, the mount brought home, and the `reboot` that
  comes back are the card's ([step 10](#what-the-human-checks-on-the-card-and-the-mount)). **The
  UART is `0660`** for it: the hand controller's user may open it at any time, and the one writer
  is the supervisor's and the configuration's to hold, not the rights'
  ([The fallback](#the-fallback)). **The fallback is judged on deaths only**: a liaison that runs
  and beats but can no longer drive the board is not replaced (the supervisor reads no state).
- **The hand controller does not beat yet**: the supervisor watches its death only — a frozen hand
  controller is not stopped. Its heartbeat is another ticket (`7_Docs/contrat-superviseur.md` § 12).
- **The camera and the solver are not supervised**: they are run by hand, under their users; the
  camera's process of the product (with its own contract) will be a line of the supervisor's
  configuration.
- **The time comes from NTP only** (as before #334): without the internet the Pi's clock is wrong
  (set it by hand); the liaison publishes how far it is from the board's, and sets nothing.
- **The HDMI console logs in as root without a password** (on purpose, the debugging path; ssh
  takes keys only).
- **The UART, read and not seen**: `disable-bt` restoring the PL011 on GPIO 14/15 as `/dev/ttyAMA0`
  is the overlay's own description and its source in the image's kernel (`aliases`: `serial0`
  becomes the PL011); that the firmware turns it on and muxes the pins with no `enable_uart` line
  is the firmware's documented default with the PL011 primary; that mdev names it `/dev/ttyAMA0`
  follows from the kernel's naming. All three are the card's to confirm (`ls -l /dev/ttyAMA0`, then
  the session opened).
- **The camera** (unchanged since the camera image):
  - **the kernel is the common one, 6.12.61**, not the `rpi-6.18.y` the IMX296 support was read
    in: the difference, as read, is in `4_Firmware/capture/README.md`, Limits;
  - **libcamera's Raspberry Pi pipeline needs contiguous memory** — the CMA heap, 64 MB — and the
    firmware's ISP (`gpu_mem=64`); a larger heap would be a `dtoverlay=cma,cma-128` line in
    `config.txt`, a change for when a trial asks it;
  - **no udev, no hotplug**: libcamera enumerates the cameras when a program starts; a camera
    connected after boot needs a reboot anyway (the overlay is read at boot);
  - **the IPA's signing key is made by each build** (libcamera's own scheme): the IPA and
    `libcamera.so` of one build go together; never mix files of two builds.
- **qemu is not the Pi**: under qemu the programs run on the build machine's CPU and memory; the
  card's memory and load are what [ssh, memory and load](#ssh-memory-and-load) reads.
- Buildroot does not see changes to the workspace or to the hand controller (`cyclops-camera`,
  `cyclops-processes` and `shc-cyclops-teenastro` have no version): the build script always rebuilds
  them; by hand, `make cyclops-camera-rebuild cyclops-processes-rebuild
  shc-cyclops-teenastro-rebuild all` in the output directory.
- Out of the image: the LX200 server (with the pointing), the sensors' processes (each by its
  ticket: a line of the supervisor's configuration), a read-only root, an access point of its own.

# The hand controller's image (#109)

An **image for the trials on the card**: TeenAstro's own hand controller, ported to Linux
(`4_Firmware/shc_cyclops_teenastro/`), on the Waveshare 1.3" OLED HAT, speaking **straight to the
TeenAstro board on its hand-controller port, through the Pi's UART**, as it does on its own board;
and, since #124, **the camera's stack of the product image**, the same — the card the camera trial
and the plate-solving measurement run on ([below](#the-camera-the-procedures-on-the-card-124)).
No OST, no INDI, no driver, no relay, no nginx. The human flashes it, plugs the Pi into the
mount's hand-controller port, and judges: **the hand controller drives the mount as the original
does.** The trial proves the HAT (the SPI screen, the joystick), the UART's wiring, and the ported
hand controller on the real board, apart from what the product will add (in the product the hand
controller goes through the relay of Cyclops's daemon, and its delays are the relay's).

Its name: `cyclops-shc` — host `cyclops-shc.local`, record `/etc/cyclops-shc/`, artifact
`cyclops-shc-zero2w`; its files: `configs/cyclops_shc_zero2w_defconfig`, `board/zero2w-shc/`,
`package/shc-cyclops-teenastro/`, `ci/image-shc.sh`, the workflow `image-shc`,
`build-image.sh shc`; for the camera, the product image's packages (`package/rpi-libcamera/`,
`package/cyclops-camera/`) and the files the two images share (`ci/image-camera.sh`,
`board/zero2w-camera/camera-record.sh`). The two other images do not change. It keeps its name
(#124): renaming it would serve nothing now.

**The trial E-0** (#124, the part without the sky) runs on this card: on the Pi, the IMX296
plugged in, a raw frame arrives with its sensor timestamp, the exposure, the gain and the mode
asked for; and the solver runs on the Zero 2 W, on synthetic frames at the 16 mm lens's field and
on the capture's frames, with what the extraction and the solve cost there (time, peak memory,
temperature). The architect's decision: on this image, not on the product image — the next trial,
E-2, is to run on it, never beside OST, which would weigh on the memory measured; OST and INDI are
leaving the product; one card carries the hand controller and the camera.

**The trial E-3** (#131) runs on this card too: **the LX200 server Cyclops will serve to the apps**
(`4_Firmware/lx200/`), on ports 4030 and 9999, on a simulated position, no mount behind it, started at
boot; the **TCP spy** that journals what an app and a server say, run by hand, in front of that
server or in front of the TeenAstro board's own Wi-Fi relay; and **NTP**, for the time the server
serves. It judges the conversation with the real apps on a phone — formats, delays, the order of the
frames, goto and sync received, several connections, and what each app really sends
([below](#the-trial-e-3-at-the-phone-131)). The server speaks to no serial port and knows no mount:
the hand controller keeps the UART, unchanged.

**A field bench** (#404), for the nights away from the house's wifi: the card is **its own wifi
access point**, `la_campagne`, which an iPad joins with a trivial passphrase to open the live camera
view; and at its first start it gives **all the card's space after the system to `/data`**, a
partition of its own, where the bench's data go (the raw frames of `camview-bench`, `/data/camview/`,
its own ticket). [The access point, `/data`](#the-field-bench-the-access-point-data-404).

- [What it carries](#what-it-carries-1)
- [The start, the UART, the HAT, the journal](#the-start-the-uart-the-hat-the-journal)
- [The camera, the procedures on the card (#124)](#the-camera-the-procedures-on-the-card-124)
- [The LX200 server, the spy, NTP (#131)](#the-lx200-server-the-spy-ntp-131)
- [The trial E-3 at the phone (#131)](#the-trial-e-3-at-the-phone-131)
- [The field bench: the access point, `/data` (#404)](#the-field-bench-the-access-point-data-404)
- [Build it](#build-it-2)
- [Flash it, wire it, power it](#flash-it-wire-it-power-it)
- [What the human checks on the card](#what-the-human-checks-on-the-card)
- [What was played for #109](#what-was-played-for-109)
- [What was played for #124](#what-was-played-for-124)
- [What was played for #131](#what-was-played-for-131)
- [What was played for #145](#what-was-played-for-145)
- [What was played for #404](#what-was-played-for-404)
- [Its limits](#its-limits-1)

## What it carries

The measurement image's base — Buildroot 2026.08, the Bootlin aarch64 glibc toolchain (gcc 14), the
Raspberry Pi kernel 6.12.61 and firmware, BusyBox init and mdev — and the same way in for the
debugging as the other images — but the wifi: avahi, dropbear by key only ([ssh](#ssh)), iw, nano
and curl, the HDMI console, the driver's options and, as in the product image, the regulatory
database. Then:

- **its own wifi access point** (#404), instead of the other images' client: hostapd (Buildroot's,
  nl80211) on `/etc/hostapd.conf`, `la_campagne`, and BusyBox's `udhcpd`, started by its own
  `/etc/init.d/S41wifi`; the client (the other images' `S41wifi`, unchanged, as
  `/usr/lib/cyclops-shc/wifi-client`, and `wpa_supplicant`) stays in the image, off, for the way
  back ([below](#the-field-bench-the-access-point-data-404));
- **the data partition** (#404): `/etc/init.d/S03data`, util-linux's `sfdisk` and `partx`,
  e2fsprogs; `/data` made at the first start over the card's space after the system;
- **the hand controller**, `/usr/bin/shc_cyclops_teenastro`, built by its own Makefile's `serial`
  target with the image's toolchain (`package/shc-cyclops-teenastro/`: `CC`, `CXX`, `CFLAGS`,
  `CXXFLAGS` the image's): **upstream's delays**, 30 ms and 80 ms for `:GXAS#`, those of the board's
  hand controller alone on its line; its EEPROM in `/var/lib/cyclops-shc/eeprom.bin`, on the card;
- **its start** (`board/zero2w-shc/overlay`): `/etc/init.d/S35shc` and
  `/usr/lib/cyclops-shc/shc-run`, below;
- **the ISP loaded at boot** (#145): `/etc/init.d/S20isp` (`board/zero2w-shc/overlay`),
  [below](#the-camera-the-procedures-on-the-card-124);
- **the mount's UART** and **the HAT's SPI** (`board/zero2w-shc/config.txt`);
- **a bounded journal** (`/etc/default/syslogd`);
- **the camera's stack of the product image** (#124), option for option the same packages built the
  same way ([the product image's camera](#what-it-carries)): Raspberry Pi's libcamera at the tag
  `v0.7.2+rpt20261009` with its `rpi/vc4` pipeline, its IPA, its tuning files and `cam`
  (`package/rpi-libcamera/`); `cyclops-capture` and `cyclops-solve` built against it by the
  workspace's pinned rustc, and the databases `imx296-16mm` (generated during the build by
  `ci/bench-data.sh` and checked against its record) and `test-20-24`, in `/usr/share/cyclops/db/`
  (`package/cyclops-camera/`); GNU `time`; the IMX296 turned on in `config.txt`
  (`camera_auto_detect=0`, `dtoverlay=imx296`), the overlays `imx296.dtbo` and `imx477.dtbo` on the
  boot partition, the kernel's camera drivers (the common kernel's, as modules);
- **the LX200 server of the apps and the TCP spy** (#131), `/usr/bin/cyclops-lx200` and
  `/usr/bin/cyclops-lx200-spy`, built by the workspace's pinned rustc as the camera's programs
  (`package/cyclops-lx200/`); the server's start, `/etc/init.d/S50lx200` and
  `/usr/lib/cyclops-lx200/lx200-run`, its arguments in `/etc/default/cyclops-lx200`
  ([below](#the-lx200-server-the-spy-ntp-131));
- **NTP** (#131): BusyBox's `ntpd` (`board/zero2w-shc/busybox.fragment`), started by
  `/etc/init.d/S49ntp` on `pool.ntp.org`, as in the product image — the Pi has no clock;
- **the live camera view** (#151), `camview-bench`, **a bench tool, throwaway** (E-2's camera
  process replaces it): `http://cyclops-shc.local:808/`, started at boot, shows the camera at 1
  frame/s — full field or centre 1:1, the frame's age, the centre's sharpness for focusing; since
  #403, **where it points**: the newest frame solved by `cyclops-solve` on the `imx296-16mm`
  database at 17.84° (right ascension, declination, roll, field, the frame's age, or why it fails)
  and its **azimuth and height**, from the browser's time — which sets the Pi's clock, there being
  no NTP in the field — and the site entered once on the page; **two buttons**, « save » (the frame
  shown) and « continuous » (every frame, off at the start), which write the raw frame as a
  `.cyraw` and its `.txt` sidecar to **`/data/camview/`**, refused under **100 MB free** there (the
  continuous mode then turns off); the frames fetched over ssh or from the card read on a PC
  (`../camview-bench/README.md`); `/etc/init.d/S60camview-bench stop` frees the camera
  (`package/camview-bench/`);
- **`/etc/cyclops-shc/build.txt`**, the card's record: the commit, rustc, the hand controller's
  delays, the mount's port and speed, the HAT, the libcamera built, the camera lines of
  `config.txt`, the ISP's loading, where the programs and databases are, the LX200 server, the spy
  and NTP, the journal, ssh.

Not btop and its locale (the product image's, #94): only the camera's stack came in. **Root filesystem 512 MB** (256 MB before #124), read-write (the EEPROM, the
frames of the procedures in `/root`), on a card of **1 GB or more** — the rest of the card is
`/data`'s (#404), the root filesystem keeps its own room: the camera image of #79 had
512 MB for the same stack and the trials' frames (a full IMX477 frame is 18 MB, the camera trial
writes twelve, six of them full: about 140 MB; the measurement adds a few synthetic ones). The
build reads the filesystem it made (`dumpe2fs`), writes its use in `BUILD-INFO.txt`, and **fails
below 256 MB free**, as for the product image.

## The start, the UART, the HAT, the journal

**The UART** carries the hand controller's frames only, from power-on to power-off.
`dtoverlay=disable-bt` gives GPIO 14/15 to the PL011, `/dev/ttyAMA0`, as in the product image
([its UART](#the-start-the-users-the-uart-the-journal)): no `enable_uart` line, no `uart_2ndstage` (the
firmware's own diagnostics on the UART), the kernel's console on `tty1` only (`cmdline.txt`), the
only getty on `tty1`. Nothing else in the image that configures or starts something names a
serial port: the build checks that `shc-run`, which starts the hand controller on it, is the only
one of `/etc` and `/usr/lib/cyclops-shc` that does — the record `/etc/cyclops-shc/build.txt` names
it too, for the human on the card, and the check holds it to a description: a plain file, not
executable, that nothing in the image reads (`ci/shc-uart-check.sh`, #112). Until the hand controller opens the port the line is idle; it sets it to 57
600 bauds, 8N1, raw, without flow control, whatever its state; stopped, it frees it.

**The HAT**: `dtparam=spi=on` enables SPI0 and its two `spidev` nodes (the screen is on CE0,
`/dev/spidev0.0`); mdev loads the SPI controller's module from the device tree. Not `spidev`: the
nodes say `compatible = "spidev"`, whose module alias, `of:NspidevT(null)Cspidev`, the module does
not declare (it declares `spi:spidev`; read in the image kernel's `drivers/spi/spidev.c`), so
`shc-run` loads it by name, and it binds to them. DC, RST and the joystick are GPIOs the hand
controller requests itself on `/dev/gpiochip0`, with the pull-up the keys need.

**`/etc/init.d/S35shc`** starts `/usr/lib/cyclops-shc/shc-run` in the background (after syslogd and
mdev, before the wifi: the hand controller needs no network), which:

1. loads `spidev`, then waits for `/dev/spidev0.0` and `/dev/gpiochip0` (10 s at most; missing,
   it logs it and starts the hand controller all the same, which logs what it lacks);
2. runs the hand controller on `/dev/ttyAMA0`, its EEPROM in `/var/lib/cyclops-shc/`;
3. starts it again 2 s after it ends (a crash, or the status 75 it gives when it cannot restart
   itself), logging the status, without end.

**Until the mount answers.** TeenAstro's `setup()` tries to identify the mount ten times, 500 ms
apart, then gives up and goes on without pages — on its own board it would wait to be powered
again. The hand controller here logs it and restarts itself (`shc: the main unit was not
identified …`, then `shc: restart <n>: the main unit not identified by setup() …`), about every
7 s, until the mount answers: a mount switched on after the Pi is identified within seconds,
with nothing to do. On the screen, each attempt is the hand controller's intro and its version.
The hand controller also restarts itself whenever its own code asks for a reset (a setting that
needs one, a mount lost: « App. sur boutton / pour redémarrer », then a key), as on its board.

**The journal**: the hand controller's output and errors, and `shc-run`'s lines, go to syslog —
tags `shc` and `shc-run` — in `/var/log/messages`, in RAM (`/var/log` is a link to the tmpfs
`/tmp`: lost at power-off), rotated at 1 MiB with seven old files (`-s 1024 -b 7`,
`/etc/default/syslogd`), so 8 MiB at most. The mount off, the restarts log about 0.6 MB an hour:
the journal holds about half a day of it.

**A `logger` that dies or lags** (#383) costs the hand controller its lines, never its work: they
go to a queue of its own (64 KiB) that a thread of its own writes to the pipe, and SIGPIPE is
ignored (`4_Firmware/shc_cyclops_teenastro/README.md`, « Build and run »). The `logger` dead, the
lines are lost and counted and the hand controller keeps the mount's line and its keys — no
restart, no `setup()` again; `shc-run` starts a new `logger` only with the next start of the
program. The `logger` held, the pipe and the queue fill, the lines past them are lost and counted,
and the main loop does not wait; the first line written once it reads again is `shc: journal: <n>
lines lost`.

## The camera, the procedures on the card (#124)

**The camera's lines of `config.txt`** (`board/zero2w-shc/config.txt`) live beside the UART's and
the SPI's: `camera_auto_detect=0` and `dtoverlay=imx296`, as in the product image, with
`dtoverlay=disable-bt` and `dtparam=spi=on`. The build holds `config.txt` to those two overlays
and no other — no SPI overlay beside the HAT's SPI0, one camera, the IMX296 — and to
`dtparam=spi=on` and `disable-bt` once each. **For the HQ camera (IMX477)**: replace
`dtoverlay=imx296` with `dtoverlay=imx477` on the card's boot partition, as for the product image
([Switch the camera](#switch-the-camera)); leave the other lines.

**The ISP, loaded at boot** (#145). libcamera's pipeline for the Zero 2 W's SoC, `rpi/vc4`, needs
the SoC's ISP beside unicam; mdev loads unicam and the sensor's driver from the device tree, but
nothing loads the ISP's module, `bcm2835-isp`, which hangs from the VideoCore's VCHIQ service — the
same trap as `spidev`. Found on the card (image of `1b71392`, IMX296): `cam --list` listed nothing,
`Unable to acquire ISP instance` at libcamera's debug level; after `modprobe bcm2835-isp` by hand
(which brings `bcm2835_mmal_vchiq` and `vc_sm_cma`, and `/dev/video13` to `/dev/video23`), `cam
--list` listed the IMX296. **`/etc/init.d/S20isp`** loads it at boot, after syslogd and mdev,
before the hand controller and the LX200 server (neither opens the camera; the procedures, which
do, are run by hand after the boot), and logs it under the tag `isp`: `bcm2835-isp loaded,
/dev/video13 present`; or `modprobe bcm2835-isp failed: <its message>`, or the node still missing
5 s after the load — then `FAIL` on the console and the boot goes on, the camera without its ISP.
`grep -w isp /var/log/messages` reads it on the card. Stopping it does nothing.

**The procedures** — the camera trial (`4_Firmware/capture/README.md`, "Trial on the Pi"), then
the plate-solving measurement on the same card (`4_Firmware/solve/README.md`, "On the Pi") — run
on this image, over ssh (`root@cyclops-shc.local`: build it with `SSH_AUTHORIZED_KEYS`), **the hand
controller stopped** (`/etc/init.d/S35shc stop`; `start` after, or a reboot): the Pi for the
trial alone. The camera is connected **before powering up** (the overlay is read at boot). The
frames stay in `/root`. What the procedures read: `/etc/cyclops-shc/build.txt` (the commit, rustc,
libcamera, the camera line), and `BUILD-INFO.txt`'s `cyclops-capture sha256` and `cyclops-solve
sha256` lines, which the programs on the card must match.

## The LX200 server, the spy, NTP (#131)

**`/etc/init.d/S49ntp`** starts BusyBox's `ntpd` on `pool.ntp.org` (it keeps resolving until the
wifi's DHCP and DNS are there). A convenience of the bench, the Pi a wifi client: in the product the
time comes from the board's GNSS through the daemon's liaison, and NTP leaves. Without the internet
the clock stays in 1970: set it over ssh, in UTC (`date -s '2026-10-20 21:30:00'`) — which is the
case on the image's own access point (#404), the Pi's default since: no internet there (the live
view sets it from the browser's, #403).

**`/etc/init.d/S50lx200`** (after the wifi and NTP) starts `/usr/lib/cyclops-lx200/lx200-run` in the
background, which runs `cyclops-lx200` with `LX200_ARGS` of **`/etc/default/cyclops-lx200`** and
starts it again 2 s after it ends (its status logged). Those arguments, to edit on the card
(`nano /etc/default/cyclops-lx200`, then `/etc/init.d/S50lx200 restart`):

- `--position RA,DEC`: where the simulated tube points at the start, J2000, decimal degrees — Vega
  by default;
- `--site LAT,LON`: **your site**, decimal degrees, latitude north, longitude **east** positive —
  Paris by default; it is served to the apps (`:Gt#`, `:Gg#`) and decides which gotos are under the
  minimum altitude;
- `--sc-reply one|meade`: how `:SC…#` (the date an app pushes) is answered — `one` by default,
  TeenAstro's `1`; `meade`, the full reply INDI waits for;
- `--slew-seconds` (8), `--minimum-altitude` (−10°).

The server listens on **4030 and 9999**, every interface, answers from its simulated position
(`4_Firmware/lx200/README.md`: what it answers, the epoch of each client, the target, what is
provisional), and passes nothing to the mount. **Its journal** — one line per read from an app, per
reply, per event, with the instant, the port and the connection — goes to syslog, tag
`cyclops-lx200` (its supervisor's lines: `lx200-run`): `/var/log/messages`, in RAM, 8 MiB at most. An
app polling at 2 Hz writes about 2 MB an hour there: **copy a session's lines to the card** as it
runs (the procedure below does). `/etc/init.d/S50lx200 stop` frees the two ports (for the spy);
`start` takes them again.

**The spy**, `cyclops-lx200-spy --listen ADDRESS --to HOST:PORT`, is run by hand: it relays every
connection to `HOST:PORT` unchanged, and writes both ways on its standard output in the server's
journal format.

## The trial E-3 at the phone (#131)

What it judges: the conversation of SkySafari, Stellarium Mobile PLUS and Luminos with Cyclops's
server — formats, delays, the order of the frames, goto and sync received, several connections, and
what each app sends (the signs that will recognise it, and its epoch: J2000 for Stellarium, JNow for
the others). Goto and sync are judged in the server's journal and in what the app shows: no mount
moves. Then the same session in front of the TeenAstro board's own Wi-Fi relay, through the spy:
what the apps say to TeenAstro, for comparison.

**Before the session**, over ssh (`ssh root@cyclops-shc.local`), the Pi and the phone on the same
wifi — the phone on the Pi's access point, `la_campagne` (#404; the Pi at `192.168.4.1`), or both on
the house's wifi, the Pi as a client ([the way back](#the-field-bench-the-access-point-data-404)):

```
date                                            # UTC, today: NTP has passed (else: date -s, UTC)
grep -E 'cyclops-lx200|lx200-run' /var/log/messages | tail -n 5   # the server started: "clock … (set)", "listening on 0.0.0.0:4030", ":9999"
nano /etc/default/cyclops-lx200                 # your site (--site); /etc/init.d/S50lx200 restart
ip -4 addr show wlan0                           # the Pi's address, for the apps (or: ifconfig wlan0)
tail -F /var/log/messages >> /root/e3-server.log &   # the journal kept on the card (in RAM it rotates)
```

**The session, for each app, on port 4030 then on port 9999** (the app set to a Meade LX200 over
TCP/Wi-Fi — SkySafari: « Meade LX-200 Classic », Wi-Fi, **not** SkyFi; the Pi's address and the
port):

1. **Connect.** The app says it is connected; the journal shows `open`, then `note client …` with
   the sign it took (`stellarium`, `ack` or `other`).
2. **Read.** The app shows the telescope where the server says (Vega at the start): compare with the
   app's own coordinates of that star. Stellarium Mobile should agree in J2000, the others in JNow;
   an offset of about 20′ means the epoch is wrong for that app — note it.
3. **Goto** an object above the horizon: the app accepts it, and shows the telescope moving there in
   about 8 s; the journal shows the target posed, `goto (:MS#) accepted, 0`, the held target. A
   goto **under the horizon**: the app's refusal message (`1`); note its words.
4. **Sync** (« Align », « Sync ») on an object: the app does not hang (`N/A#` at once); the journal
   shows `sync (:CM#), eye–tube offset …`, the offset it would have measured.
5. **The arrows**, each direction, and **the speeds** if the app has them: the journal shows them
   (the position does not move: there is no mount).
6. **The time and the place from the app** (SkySafari: « Set Time & Location »; the others if they
   offer it), and the disconnection and connection again: the app does not hang or complain. If it
   hangs or errs on the date with `--sc-reply one`, play it again with `meade` (edit, restart), and
   note which works.
7. **Two apps at once** (or the same on both ports): both read, neither disturbs the other.

**Then in front of the TeenAstro board's Wi-Fi relay**, the same session for each app — the board's
Wi-Fi joined to the same network as the Pi and the phone (its station mode), its address `<ESP>`:

```
/etc/init.d/S50lx200 stop                       # frees 4030 and 9999
cyclops-lx200-spy --listen 0.0.0.0:9999 --to <ESP>:9999 | tee /root/e3-spy-teenastro-<app>.log
# … the session (the phone still on the Pi's address, port 9999) — the mount moves: watch it …
# Ctrl-C, then:
/etc/init.d/S50lx200 start
```

The relay takes one client at a time and closes it after 10 s of silence (study E8 § 1.6): what the
apps do about that is part of what the spy shows. (`--listen 0.0.0.0:4040 --to 127.0.0.1:4030`
puts the spy in front of Cyclops's own server, if wanted: the server journals the same.)

**What the human reports**, with the run number of the image: for each app and port, its settings,
whether it connected, what it showed at each step (the position and its epoch, the goto and its
refusal message, the sync, the arrows, the time and place, which `:SC` form it accepted); the files
`/root/e3-server.log` and `/root/e3-spy-teenastro-*.log` (`ssh root@cyclops-shc.local cat
/root/e3-server.log > e3-server.log`, and so for each), which the next tickets turn into sequences of the suite (`4_Firmware/lx200/README.md`, « The
journal »); and `date` at the start.

## The field bench: the access point, `/data` (#404)

**The access point.** At every start `/etc/init.d/S41wifi` reads `/etc/default/wifi`; with
`WIFI_MODE=ap`, as the image comes, the Pi is its own wifi network:

| | |
|---|---|
| network (SSID) | **`la_campagne`** |
| security | WPA2 (WPA2-PSK, CCMP) |
| passphrase | **`1234567890`** |
| band | 2.4 GHz, channel 6 (the Zero 2 W's radio has no 5 GHz) |
| the Pi | **`192.168.4.1`** (`/24`) — and `cyclops-shc.local`, announced by avahi |
| the others | DHCP, `192.168.4.10` to `192.168.4.100`, the Pi as their router, no DNS |

The identifiers are written in clear in `/etc/hostapd.conf`, on purpose: a default for a field
bench, a passphrase that is not mistyped on an iPad. The house's network (`WIFI_SSID`, `WIFI_PSK`)
is not in this image: the build does not read them (`IMAGE_WIFI=ap` in `ci/image-shc.sh`). To
change the identifiers, edit `/etc/hostapd.conf` on the card, then reboot; the address,
`AP_ADDRESS` of `/etc/default/wifi` (the DHCP's range follows it).

**The live camera view**: `http://cyclops-shc.local:808/`, or **`http://192.168.4.1:808/`** if the
name does not resolve. The iPad says the network has no internet: it has none, and stays joined.
**ssh**, by key as before: `ssh root@cyclops-shc.local` or `ssh root@192.168.4.1`. Without the
internet NTP cannot set the clock: the live view sets it from the iPad's at its first look (#403,
`../camview-bench/README.md`), or set it over ssh, in UTC (`date -s '2026-10-27 01:30:00'`). In the journal (`/var/log/messages`): `S41wifi` (the access point up, or
why not), `hostapd` (each device that joins or leaves), `udhcpd`; the addresses given:
`dumpleases -f /var/run/udhcpd.wlan0.leases`.

**One mode at a time.** With `WIFI_MODE=ap`, neither `wpa_supplicant` nor `udhcpc` is started; with
`WIFI_MODE=client`, neither `hostapd` nor `udhcpd`. `/etc/init.d/S41wifi stop` stops both,
whichever runs.

**Back to the wifi as a client** (the house's network), on the card, over ssh or at the HDMI
console:

```
cat > /etc/wpa_supplicant.conf <<'END'
ctrl_interface=/var/run/wpa_supplicant
country=FR
network={
    ssid="the house's network"
    key_mgmt=WPA-PSK
    psk="its passphrase"
}
END
chmod 600 /etc/wpa_supplicant.conf
sed -i 's/^WIFI_MODE=.*/WIFI_MODE=client/' /etc/default/wifi
reboot
```

The Pi then joins that network as the other images do (`/usr/lib/cyclops-shc/wifi-client`, their
`S41wifi`, unchanged) and is found at `cyclops-shc.local` on it; the access point is off. Back to the
access point: `WIFI_MODE=ap`, then reboot.

**The data partition.** At every start, `/etc/init.d/S03data` (after syslogd, before every program)
mounts it on **`/data`**. At the **first start** on a card larger than the image, it creates it: a
primary partition, the third, from the first 4 MiB boundary after the root filesystem's partition
to **the end of the card** — its size is the card's, not the image's (about 1.4 GiB on a card of
2 GB, more on a larger one) — formatted ext4, label `cyclops-data`, no blocks reserved; then it
mounts it. That takes a few seconds, once. At the next starts it checks it (`e2fsck -p`) and mounts
it, never creating it again: what was written there stays. **The root filesystem keeps its own
room** (512 MB, about 100 MB used): `/data` full takes nothing from the system, which starts and
serves the view as before.

**A card without room** — already partitioned (a third partition that is not `cyclops-data`), its
table full, or less than 64 MiB after the system — is left as it is: no partition is created or
touched, the start goes on, and `/data` is then a directory of the root filesystem, where the bench
writes, within the root filesystem's room. The journal says which, under the tag `data`
(`grep -w data /var/log/messages`): every start logs `… mounted on /data: N MiB, M MiB free`,
`created: /dev/mmcblk0p3, N MiB …`, or `no data partition: <why>`. A power cut between writing the
partition and formatting it is caught at the next start (`/var/lib/cyclops-data/pending`): it is
formatted then.

**Read `/data` from a PC.** Over the network, the Pi on its access point or on the house's wifi —
the card's dropbear has `scp` but no SFTP server, so OpenSSH's `scp` needs `-O`:

```
scp -O -r root@cyclops-shc.local:/data/camview .
ssh root@cyclops-shc.local 'tar -C /data -cf - camview' | tar -xf -     # the same, in one stream
```

Or the card itself in a PC: on Linux, its third partition, ext4, label `cyclops-data`
(`/dev/sdX3`, or `/dev/mmcblk0p3` in a built-in reader), mounts as any ext4 (`sudo mount /dev/sdX3
/mnt`); Windows and macOS do not read ext4 without an added driver — take the files over the
network instead.

## The first night, in its order (#410)

The night of the sky bench (Tuesday 2026-10-27), from nothing to the frames on the PC. Each step
points to where it is written in full.

1. **Build the image, by hand, on `main`**: on the forge, Actions, **`image-shc`**, *Run
   workflow* on the branch `main` ([Build it](#build-it-2)), with the secret `SSH_AUTHORIZED_KEYS`
   set. Download its artifact **`cyclops-shc-zero2w`** and read its **`BUILD-INFO.txt`**: the
   commit is `main`'s; it says **`ssh: on`** with the **SHA-256 fingerprint of your key** —
   `ssh-keygen -lf ~/.ssh/id_ed25519.pub` prints yours, the two must be the same (`ssh: off`: the
   secret was not set, build again); and its boots under qemu-system end with
   `shc-boot-check: passed`.
   **Only that run gives the image to flash.** A trial played by a pod of the fleet keeps no
   artifact — the fleet's rule for every trial: the runs that built this image for a ticket
   (#404's 3091, #410's) proved the build, and left nothing to download.
2. **Flash** `cyclops-shc-zero2w.img.xz` on a card of 2 GB or more, as it is, nothing resized
   ([Flash it, wire it, power it](#flash-it-wire-it-power-it), step 1); the IMX296 behind its
   16 mm on the camera connector before powering up, the HAT, the mount (steps 2 and 3); power it
   (step 4).
3. **Join `la_campagne`** from the iPad, passphrase `1234567890`
   ([What the human checks on the card](#what-the-human-checks-on-the-card), step 9, 1).
4. **Open the view**, `http://cyclops-shc.local:808/` (or `http://192.168.4.1:808/`): the Pi takes
   the iPad's time; **set the site**, « keep »; **focus**, at a night exposure (step 10, 1 to 3).
5. **Solve, move the mount with the hand controller, save**: on a starry sky the line under the
   view gives where the camera points, and follows the mount moved with the joystick; « save », and
   « continuous » for a minute (step 10, 4 and 5).
6. **Take the frames back** over ssh, from `/data/camview` to the PC (step 10, 6 and 7).

## Build it

**On the forge**: run the workflow **`image-shc`** (`.gitea/workflows/image-shc.yml`) by hand —
Actions, `image-shc`, *Run workflow*. It runs on the `images` runner, in `ubuntu:24.04`, and leaves
one artifact, **`cyclops-shc-zero2w`**: `cyclops-shc-zero2w.img.xz` and `BUILD-INFO.txt`. One
secret, `SSH_AUTHORIZED_KEYS` — set it: the trial reads the journal over ssh, and the procedures
run over it; not `WIFI_SSID` and `WIFI_PSK`, which this image does not read (#404: its own access
point). The same guards as the other images: its name is not
`CI`, it never runs on a push or a PR. How long: [What was played for #124](#what-was-played-for-124).
**The image a card is flashed with comes from this run, started by hand**: a trial played by a pod
of the fleet builds the same image and keeps no artifact
([the first night](#the-first-night-in-its-order-410), step 1).

**By hand**, in a fresh `ubuntu:24.04` amd64 container (the script installs system packages: never
on a workstation), from the repository's root:

```
docker run --rm -v "$PWD":/cyclops -w /cyclops \
    [-e SSH_AUTHORIZED_KEYS="$(cat ~/.ssh/id_ed25519.pub)"] ubuntu:24.04 \
    bash 4_Firmware/ci/build-image.sh shc
```

The artifact lands in `4_Firmware/target/image-shc/artifact/`.

**What the build checks** (`ci/build-image.sh`, its common checks — the wifi's driver options (not
the client's configuration: `IMAGE_WIFI=ap`, and no `/etc/wpa_supplicant.conf` in the image), ssh,
the UART as the mount's with no serial console and no getty, `quiet`, glibc — then
`ci/image-shc.sh`), each failing it:

- the hand controller: aarch64, its libraries in the image; under qemu-user, `--print-config` says
  upstream's delays, 57 600 bauds, TeenAstro `efe66bd`, the HAT's devices; and on a
  pseudo-terminal no mount answers (`ci/shc-line-check.py`), it opens the line at 57 600 bauds
  8N1 raw, sends `:GVP#` ten times and nothing else, says the main unit was not identified,
  restarts — the program executed again, under qemu too — and comes back on the line;
- **the restart under qemu** (#221): the hand controller restarts by `execv("/proc/self/exe")`,
  which, under qemu-user, qemu hands to the build machine's kernel with the program's own path, an
  aarch64 binary — a kernel that runs aarch64 binaries only through a binfmt_misc handler, which the
  `images` runner has not and no job can register. The line check therefore preloads in the program
  a test library, `ci/shc-restart-preload.c`: qemu's `-E` gives the program
  `LD_PRELOAD=<the library>` and `CYCLOPS_SHC_RESTART_QEMU=<the build machine's
  qemu-aarch64-static>`, and the library replaces the exec of exactly `/proc/self/exe` (through
  `execv` or `execve`) by the exec of that qemu — a host binary, which the kernel runs natively — on
  the same binary (what `/proc/self/exe` reads under qemu), with the same arguments (`-0` keeps
  `argv[0]`) and the same environment, the restart counter, `QEMU_LD_PREFIX`, the preload and its
  variable included, so that the restarted program finds its libraries and is preloaded again. Any
  other exec goes through as it is. The library is compiled by Buildroot's cross compiler
  (`TARGET_CC`) into `output/shc-restart-preload/`, after the image is made, beside the target's
  root filesystem: **it is not in the image**, and the build checks it is absent from the target
  (by its name, and by its variable's name, which any copy carries); its line, with its SHA-256,
  goes in `BUILD-INFO.txt`, and its own line `shc-restart-preload: exec of /proc/self/exe replaced
  by …` in the check's log. The machine that builds needs no binfmt_misc handler, on the `images`
  runner as in a workstation's container. **What this does not prove**: that the ARM kernel executes
  `/proc/self/exe` itself, as the card will — that is seen on the card (the restart in the
  journal, `restart 1`, with the mount switched off);
- the start: the image's `shc-run` and `S35shc`, played by the image's own BusyBox under qemu
  against stubs (`ci/shc-run-check.sh`, also played in `CI / shc` under bash and BusyBox):
  `spidev` loaded by name first, the devices waited for or their absence logged, the program on
  `/dev/ttyAMA0` with its EEPROM, its output and errors to syslog under `shc`, started again
  whenever it ends, its status logged; `S35shc` starting and stopping it;
- the ISP at boot (#145): `/etc/init.d/S20isp` there and executable, run after `S01syslogd` and
  `S10mdev` and before `S35shc` and `S50lx200`, calling `modprobe bcm2835-isp`; `modules.dep`
  holding `bcm2835-isp` and its dependencies, each in the image (modprobe finds it by name); the
  image's `S20isp` played by its BusyBox under qemu against stubs (`ci/shc-isp-check.sh`, also
  played in `CI / shc` under bash and BusyBox): the module loaded by name and nothing else,
  the load logged under `isp` with `OK`; the node missing after the wait, or modprobe failing,
  logged with its message, `FAIL`, exit 1; `stop` unloading nothing; the record saying it;
- the UART (`ci/shc-uart-check.sh`): among the files of `/etc` and `/usr/lib/cyclops-shc`, only
  `shc-run` names a serial port — and it must — besides the record `/etc/cyclops-shc/build.txt`,
  which describes it and is held to that: a regular file, not a link, not executable, named by no
  other file there (nothing sources it, runs it or reads it to start something); any other file
  that names one — an init script, a default file, an `inittab` line, another file of the record's
  directory — fails the build, as does a record that is run or sourced. The script's self-test
  plays those cases (on the overlays in `CI / shc`); no `uart_2ndstage`, no `enable_uart`
  in `config.txt`;
- the HAT and the kernel: `dtparam=spi=on` once; `config.txt` names no overlay but `disable-bt`
  and `imx296` (#124: no SPI overlay beside the HAT's SPI0, one camera); the PL011's driver built
  in, `spi-bcm2835` and `spidev` built, `modules.alias` holding the first's `of:` alias (mdev) and
  the second's `spi:spidev`, the GPIO character device;
- the journal: its bound in `/etc/default/syslogd`, read by `S01syslogd`, the image's syslogd with
  the rotation's options, `/var/log` in RAM;
- **the camera's stack, as the product image's build checks it** (#124, `camera_checks` of
  `ci/image-camera.sh`, the same function): the tag of libcamera still naming the pinned commit
  (before the build); libcamera's installed headers byte for byte the tag's or its build's, the API
  `vendor/` is patched for; `libcamera.so.0.7` carrying the tag's version, the `rpi/vc4` IPA alone
  with its signature matching it, the tuning files, `cam` reporting the tag's version under qemu;
  `cyclops-capture` and `cyclops-solve` marked by the pinned rustc, the first linked against the
  image's libcamera, resolved by the image's loader and answering its `help` under qemu, the second
  right under `qemu-aarch64 -cpu cortex-a53` on the six frames of `ci/bench-data.sh`; the two
  databases against their records; GNU `time`; the kernel's camera drivers, the CMA heap, the
  thermal zone, the camera's modules in the image; `imx296.dtbo` and `imx477.dtbo` on the boot
  partition, `config.txt` with `camera_auto_detect=0` and `dtoverlay=imx296`, one camera overlay.
  Without the stack, each of these fails;
- nothing of the other images but the camera's stack: no OST (`ostserver`, `libost*`, its web
  front, `/usr/lib/cyclops-ost`), no INDI (`indiserver`, any `indi*` program or `libindi*`,
  `/usr/share/indi`), no mount driver, no nginx, nothing of the measurement image;
- the record `/etc/cyclops-shc/build.txt`, with the hand controller's delays and the mount's port
  and speed — `shc-run`'s port, the program's speed — and (#124) rustc, the libcamera built (its
  version and commit), the camera lines of `config.txt`, the programs and databases, each in the
  image;
- **the LX200 server, the spy, NTP** (#131): `cyclops-lx200` and `cyclops-lx200-spy` aarch64, their
  libraries in the image, built by the pinned rustc; under qemu-user, the server takes the image's
  own arguments (`/etc/default/cyclops-lx200`) and listens on 4030 and 9999 (`--check`); run on two
  ports of 127.0.0.1 with the spy in front of it, it answers `:GVP#`, `:GR#` and `:GD#` on each, and
  through the spy, both journals holding each frame and reply (`ci/lx200-image-check.py`, which also
  runs on a PC against the host's build); `S50lx200`, `lx200-run`, `S49ntp` there and executable;
  the image's BusyBox with its `ntpd` applet; none of the files that start the server or NTP names a
  serial port (the UART check above, unchanged, still passes); the record says the server, the spy
  and NTP;
- the root filesystem keeps at least 256 MB free (#124), read in `rootfs.ext4`;
- **the access point and one mode** (#404): `hostapd` aarch64, its libraries in the image,
  answering `-v` under qemu-user; `/etc/hostapd.conf` saying `ssid=la_campagne`, `wpa=2`,
  `wpa_key_mgmt=WPA-PSK`, `rsn_pairwise=CCMP`, `wpa_passphrase=1234567890`, `wlan0`, `nl80211`,
  `hw_mode=g` and the build's country, each once; `/etc/default/wifi` saying `WIFI_MODE=ap` and
  `AP_ADDRESS=192.168.4.1`; BusyBox's `udhcpd` and `ip`; `/etc/init.d/S41wifi` the shc overlay's,
  starting `hostapd` and `udhcpd`; no `/etc/wpa_supplicant.conf`; the client,
  `/usr/lib/cyclops-shc/wifi-client`, the other images' `S41wifi` byte for byte, and
  `wpa_supplicant` in the image; no other init script, nor `/etc/network/interfaces`, starting a
  wifi;
- **the data partition** (#404): `/etc/init.d/S03data` there and executable, after `S01syslogd` and
  the `S02` scripts and before every other one; `/data` in the image; `sfdisk`, `partx`,
  `mkfs.ext4`, `e2fsck` and `dumpe2fs` there, each answering its version under qemu-user;
- **the image booted whole under qemu-system** (#404, `ci/shc-boot-check.py`): qemu's `raspi3b`
  (the Zero 2 W's SoC) boots the image's kernel, on its device tree with the `disable-bt` overlay
  that `config.txt` applies on the card, from copies of `sdcard.img` made larger than the image, as
  cards are. The wifi chip, which qemu lacks, is stood for by the kernel's simulated radios
  (`mac80211_hwsim`, a module of the image's kernel): `wlan0` the image's, `wlan1` the other end.
  Two hooks are written into each copy's root filesystem, never into the image, and checked absent
  from it — `ci/shc-boot-radios.sh` (the radios, before `S41wifi`) and `ci/shc-boot-probe.sh`
  (last: it writes what the boot left, then reboots). Five boots:
  1. a 2 GiB card, first start: partition 3 created, type `0x83`, from the 4 MiB boundary after the
     root's partition to the card's end, `/dev/mmcblk0p3` mounted on `/data` at its size, the
     journal saying it; on `wlan0` `hostapd` and `udhcpd`, `192.168.4.1/24`, no `wpa_supplicant`
     nor `udhcpc`; **a station on `wlan1` joins `la_campagne` with `1234567890`** and gets an
     address of `192.168.4.10`–`100` with the router `192.168.4.1`; the live camera view answers on
     port 808, at `127.0.0.1` and at `192.168.4.1`; **its « save » refused** (#410): with no camera
     under qemu there is no frame, so `POST /save`, the page's button, answers **409 `no frame
     yet`**, the status's `save_message` — which the page writes in its `#savemsg`, in red — says
     **`NOT SAVED: no frame yet`**, and no `.cyraw` is in `/data/camview`; a token written in
     `/data`;
  2. the same card again: the same partition table, the partition mounted, not created, the token
     read back; then `/data` filled to its last block — the root filesystem's room unchanged;
  3. the same card, `/data` full: the system starts, its room unchanged, the view answers, the
     access point up;
  4. a 1 GiB card already partitioned (a third partition, `0x0c`, not Cyclops's): its table and its
     first MiB unchanged, no `/data` partition, the journal saying why, `/data` on the root
     filesystem, the boot going on;
  5. a 1 GiB card with 32 MiB after the system (under the 64 MiB minimum): no partition, the journal
     saying why; and the way back to the client as written above (`WIFI_MODE=client`, an
     `/etc/wpa_supplicant.conf`): `wlan0` joins the network the radios' hook runs on `wlan1` and
     takes its address there, `wpa_supplicant` and `udhcpc` running, no access point.

  `BUILD-INFO.txt` carries each boot's line (its time, the partition, the sizes, the journal's
  lines, the station's address). **Not shown under qemu**: the Zero 2 W's own radio (`brcmfmac`,
  its firmware) as an access point, and an iPad on it — the card's.

`BUILD-INFO.txt` also carries, since #131, the server's and the spy's SHA-256, the image's arguments,
what they answered under qemu, NTP; and, since #124, rustc and the camera's lines of the product image's
(`camera_build_info`): libcamera's tag, commit and tarball SHA-256, the header check, `cam` under
qemu, each program's libraries and **SHA-256** (the procedures compare the card's with them), what
`cyclops-solve` answered under qemu, the databases, the kernel's camera modules, the camera lines
of `config.txt`; and the root filesystem's size, use and room.

## Flash it, wire it, power it

1. **Get the artifact** `cyclops-shc-zero2w` of the run and **flash** `cyclops-shc-zero2w.img.xz`
   on a card of 1 GB or more (the root filesystem is 512 MB, #124), as for the measurement image
   ([Flash, wait, read, report](#flash-wait-read-report), step 2; the file name changes). The
   card's space after the image becomes `/data` at the first start (#404): flash the image as it
   is, without resizing or partitioning anything.
   **The camera**, for the procedures: the IMX296 on the Zero 2 W's camera connector **before
   powering up** ([above](#the-camera-the-procedures-on-the-card-124)).
2. **The HAT** on the Pi's header. Hold it with **the joystick's up at the top** — up as Waveshare
   prints it on the board, GPIO 6: the screen reads that way (the panel is mounted 180° from the
   joystick on the HAT, and the hand controller drives it turned, #117:
   `../shc_cyclops_teenastro/README.md`, « How to hold the HAT »).
3. **The mount**: its hand-controller port wired to GPIO 14 (the Pi's TXD) and 15 (RXD), and ground
   — the wiring and its levels are the hardware's (spec, § L'interface), not this image's. The
   mount may be on before the Pi or switched on after it.
4. **Power the Pi.** The screen shows the hand controller's intro within seconds of the boot.
   Its wifi network `la_campagne` appears within a minute (#404,
   [the access point](#the-field-bench-the-access-point-data-404)). ssh, if wanted, from a device
   joined to it: `ssh root@cyclops-shc.local` (or `root@192.168.4.1`).

## What the human checks on the card

On the card, with the mount and the HAT — what makes the trial (ticket #109):

1. **The screen lights**, at full contrast on a new card (no EEPROM yet, below), and **reads the
   right way up with the joystick's up at the top**: the hand controller's intro, then its version.
2. **The mount on: the hand controller identifies it** (« Main Unit Version », « PCB ») **and shows
   its main page** (RA, Dec).
3. **The direction of the joystick's five positions**, the HAT held so: up N, down S, left E,
   right W — the hand controller's own convention — and the click, Shift. In a menu (Shift + left),
   up moves the selection up the screen, down moves it down.
4. **A motion** (a direction held: the mount moves, released: it stops), **tracking** (Shift +
   left, « Suivi », « Démarrer le Suivi », then « Arrêter le Suivi »), **a goto from a catalogue**
   (Shift + left, « Goto », « Catalogues », « Stars », « Bright Stars », an object above the
   horizon): the mount does what it does with the original hand controller.
5. **The rotation and its restart**: Shift + right, « Raquette », « Ergonomie », « Gaucher »; « App.
   sur boutton pour redémarrer », a key: the hand controller restarts (the intro again), the screen
   turned, the joystick's directions swapped. **Hold the HAT the other way up** (the joystick's
   printed up at the bottom): the screen reads that way, and the joystick turns with it — pushed
   toward the top of the screen (Waveshare's down, GPIO 19) it is N, and in a menu (now Shift +
   right) the selection follows the joystick up and down the screen. « Droitier » brings both back.
6. **The Pi started with the mount off, then the mount switched on**: the screen shows the intro
   and the version again and again, about every 7 s; after the mount is on, **the hand controller
   identifies it by itself** and shows its main page.
7. **The trial E-0** (#124), the IMX296 connected before power-up: the camera trial, then the
   plate-solving measurement, the hand controller stopped
   ([above](#the-camera-the-procedures-on-the-card-124)) — what each reports is in its procedure.
   Then **`/etc/init.d/S35shc start`** (or a reboot): **the hand controller drives the mount as
   before** (1, 2 and 4 again), the camera's stack in the image beside it.
8. **The trial E-3** (#131), the apps on a phone: [its own procedure](#the-trial-e-3-at-the-phone-131).
   The hand controller drives the mount meanwhile as in 1 to 6: the LX200 server beside it changes
   nothing on the UART.
9. **On the field** (#404), away from the house's wifi, a card of 2 GB or more freshly flashed, the
   camera connected:
   1. **Power the Pi**, wait a minute. On the iPad, *Settings*, *Wi-Fi*: **`la_campagne`** is
      listed; join it with **`1234567890`**. The iPad says « No Internet Connection »: expected.
   2. In Safari, **`http://cyclops-shc.local:808/`** — or **`http://192.168.4.1:808/`** if the name
      does not resolve: **the live camera view opens** and refreshes.
   3. Over ssh from a device joined to `la_campagne` (a laptop: `ssh root@cyclops-shc.local`), or at
      the HDMI console: `grep -w data /var/log/messages` says `created: /dev/mmcblk0p3, N MiB …` then
      `… mounted on /data`, and **`df -h /data` shows the card's size less the system** (about
      1.4 GiB on 2 GB); `grep -E 'S41wifi|hostapd' /var/log/messages` shows the access point up and
      the iPad associated. (The clock: the view sets it from the iPad's, step 10.)
   4. **Reboot** (`reboot`), join again: the view opens again; `grep -w data /var/log/messages`
      says `mounted on /data` without `created`, and what the bench wrote in `/data` is still there.

   Report, with the run number of the image: the iPad's model and iOS, whether `cyclops-shc.local`
   resolved on it, the lines of `grep -wE 'data|S41wifi|hostapd' /var/log/messages`, `df -h / /data`,
   and the card's size.
10. **The first night** (#403, Tuesday 2026-10-27 about 2 h), the IMX296 behind its 16 mm on the
    mount, the iPad on the Pi's network (`la_campagne`, step 9): the live view tells where the
    camera points and keeps the first real frames (`../camview-bench/README.md`). The hand
    controller moves the mount, as in 4. The night's whole order, from the image's build to the
    frames on the PC: [The first night, in its order](#the-first-night-in-its-order-410).
    1. **Open `http://cyclops-shc.local:808/`** on the iPad (or the Pi's address, port 808). The
       line `UTC …` says the Pi took the iPad's time — « the Pi's clock, set from the browser's »,
       or « agreed » if it had one already — and, over ssh, `date -u` gives the same time to a
       second or two. If it says « the browser's time (the Pi's clock not set) », the frames are
       dated all the same: say so in the report.
    2. **The site**: latitude and longitude in degrees, north and east positive (west negative),
       « keep ». Reload the page: they are still there.
    3. **The focus**, as before (the centre 1:1, the sharpness), at a night exposure — a starting
       point: 500 000 µs, gain 8, then adjusted.
    4. **Where it points**: on a starry sky, the line under the view gives the right ascension, the
       declination, the roll and the field (about 17.8°: the lens's real field, to note), the frame
       solved and its age; under it, the azimuth and the height. Check them against the sky: a
       known star centred, Stellarium or the hand controller's coordinates for the same pointing,
       the tube's direction and elevation by eye. Move the mount with the hand controller: the
       solution follows within a few seconds. Lens cap on, or clouds: the line says why there is no
       solution, in red, and the view goes on.
    5. **« save »**: the message says `saved <name>`, the count goes up. **« continuous »** for a
       minute: the button turns red, « continuous: ON », the count of frames saved grows by about
       one a second; pressed again, it stops.
    6. **Over ssh**: `ls -l /data/camview` (each frame a `.cyraw` of about 2 MB and its `.txt`),
       `df -h /data`, `cat` one sidecar; then one frame solved again on the Pi, which gives the
       `solution_ra_deg` and `solution_dec_deg` of its sidecar when `solution_of=this frame`:
       `cyclops-solve solve --db /usr/share/cyclops/db/imx296-16mm.t3db --fov 17.84 /data/camview/<name>.cyraw`.
    7. **The frames back on the PC**:
       `ssh root@cyclops-shc.local 'cd /data && tar cf - camview' | tar xf -`
       (or `scp -O -r root@cyclops-shc.local:/data/camview .`).

    To report: the image's run number and `/etc/cyclops-shc/build.txt`; the UTC line and
    `date -u`; the site entered; for a few solutions, the page's line (the coordinates, the field
    solved, the age, **the time in ms**, the frames solved against the frames shown: the cadence)
    and what the sky or Stellarium says; the alt-az against the tube; the failures and their
    reasons; the frames saved, the free space left, a sidecar, the offline solve's line; and
    `grep camview /var/log/messages` (in particular `cam ended`, `refuses --metadata`, `NOT
    SAVED`). **Not proven before that night**: `cam`'s `--metadata` lines as the program reads them
    (if they are not read, the sidecars say `applied_settings_from=the request…`), the clock set on
    the card, the times of the resolution and of the saving on the Pi, the cadence, real skies.

On a first start (no EEPROM yet, `/var/lib/cyclops-shc/eeprom.bin` absent) the hand controller
starts from zeros, its factory reset's state, **but a visible contrast**, 255 (#117: with zeros it
would drive the screen at contrast 0, nothing readable); its `setup()` then commits that file with
its own sleep delays: the screen sleeps after about 40 s without a key, a key wakes it (Shift +
right, « Raquette », « Écran » changes the delays; Shift + down, « Contraste », the contrast). A new
original hand controller's own state is not known; this is not an erased flash's (which would read
as « Gaucher » and visitor mode): `../shc_cyclops_teenastro/README.md`, « ESP.reset(), the EEPROM ».
To start again as new: `/etc/init.d/S35shc stop`, remove the file, `/etc/init.d/S35shc start`.

And over ssh, to report with the run number of the image:

```
cat /etc/cyclops-shc/build.txt                 # the build: commit, delays, UART, SPI, journal
cat /proc/cmdline; cat /proc/consoles          # no console on ttyAMA0 or ttyS0: tty1 only
ls -l /dev/ttyAMA0 /dev/spidev0.0 /dev/gpiochip0
lsmod | grep -E 'spidev|spi_bcm2835'           # the SPI's two modules loaded
grep -E 'shc(-run)?:' /var/log/messages        # the hand controller: the line opened, the identification, its restarts
ps | grep -E 'shc'                             # shc-run and the hand controller running
```

`/etc/init.d/S35shc stop` frees the UART (`start` takes it again); `CYCLOPS_SHC_TRACE=1` in the
hand controller's environment logs every frame it writes (run it by hand, S35shc stopped:
`CYCLOPS_SHC_TRACE=1 shc_cyclops_teenastro --serial /dev/ttyAMA0 --eeprom
/var/lib/cyclops-shc/eeprom.bin`).

## What was played for #109

Without building the image (by decision: the human builds and flashes it, as for #101):

- **the hand controller on a serial line, against the fake mount**: `serial_tests`
  (`4_Firmware/shc_cyclops_teenastro/README.md`, Tests), on a pseudo-terminal at the board's speed:
  the line's settings, the identification and the main page, polling and a key with every reply
  whole (2 ms at most from a frame to its reply), the mount off then on (two restarts, then
  identified), a device that cannot be opened — in the engineer's pod (the bridge built by cargo,
  the rig), then in `CI / shc`;
- **`ci/shc-run-check.sh`**, under bash and under BusyBox 1.35's ash, and refusing an `shc-run` that
  does not load `spidev`, does not restart the program, runs it on another port, or leaves its
  errors out of the journal, and an `S35shc` that does not stop it;
- **`ci/shc-line-check.py`** on the host build;
- **under Buildroot 2026.08** (its release archive, SHA-256 checked), in the engineer's pod, the
  image's output directory built in part, never the image: the three defconfigs resolve as
  written (the check `build-image.sh` makes; the two others unchanged); the package
  `shc-cyclops-teenastro` built for real — the Bootlin toolchain's gcc 14.3 for the C++ and U8g2's C,
  `-Werror` on Cyclops's files, against its Linux 5.4.255 headers (hence `src/gpio_v2.h`), in
  about 7 minutes from nothing; its program, under qemu-user 8.2.2 (Ubuntu 24.04's, the build
  machine's): `--print-config` as the build checks it, and `ci/shc-line-check.py` passed, the
  restart included (with `-L` instead of `QEMU_LD_PREFIX`, the restarted qemu loses the image's
  root and the check fails, as it must); the image's BusyBox built, and `ci/shc-run-check.sh`
  passed with it under qemu, as the build runs it; its `syslogd --help` shows `-s SIZE` and `-b N`;
  the installed `S01syslogd` reads `/etc/default/syslogd`, `/var/log` links to `/tmp`, a tmpfs; the
  kernel built (Linux 6.12.61-v8): `CONFIG_SERIAL_AMBA_PL011=y`, `CONFIG_SPI_BCM2835=m`,
  `CONFIG_SPI_SPIDEV=m`, `CONFIG_GPIO_CDEV=y`, and Buildroot's depmod's `modules.alias` holds
  `alias spi:spidev spidev` and `alias of:N*T*Cbrcm,bcm2835-spi spi_bcm2835`, and no `of:` alias
  for `compatible = "spidev"` — the reason `shc-run` loads `spidev` by name, confirmed; both post-build
  scripts, played on a copy of that target directory, wrote `/etc/cyclops-shc/build.txt`; the
  common UART check of `build-image.sh`, played on a fake boot partition, passes this image's
  `config.txt` and refuses it without `disable-bt`, with `enable_uart=0`, with `miniuart-bt`;
- **the GPIO interface for the toolchain's headers**: Buildroot's Bootlin toolchain has Linux 5.4's
  headers, without the GPIO v2 interface the HAT's backend uses; `src/gpio_v2.h` (the
  hand controller's README, The HAT) compiled against 5.4's headers and against the host's, the
  same structure sizes and ioctl numbers.

## What was played for #112

The first build of this image (`image-shc`, by the human) was red at the check « the UART carries
the hand controller only »: `/etc/cyclops-shc/build.txt` named `/dev/ttyAMA0`, and #109's check
refused any file but `shc-run` that named a serial port — the record and the check, both of #109,
contradicted each other. #112 kept the record's port (the human reads it on the card) and made the
check tell a description from a configuration (`ci/shc-uart-check.sh`, above). Nothing after that
check had ever run. Played before delivery, on the `images` runner, in `ubuntu:24.04` (a trial
workflow, removed since; runs 1893 and 1894 on the forge):

- **`build-image.sh shc` itself, unchanged, to its end**, twice per run — without
  `SSH_AUTHORIZED_KEYS`, then with a key and `SSH_TEST_IDENTITY` — on a **partial Buildroot
  build**: a `make` first in `PATH` turned the script's build call into `target-finalize
  staging-finalize` (the toolchain, the kernel, every package, `output/target`, both post-build
  scripts: the real record), every other call Buildroot's own;
- **on that partial build**, every check after the UART check passed: `config.txt` without
  `uart_2ndstage` or `enable_uart`; the HAT and the kernel (`dtparam=spi=on` once; Linux
  6.12.61-v8: the PL011 built in, `spi-bcm2835` and `spidev` modules, their `modules.alias`
  lines); the journal; nothing of the other images; the record, with its new check, `mount:
  /dev/ttyAMA0 at 57600 bauds`; then the common checks: the UART as the mount's
  (`dtoverlay=disable-bt` once, its `.dtbo` on the boot partition, no other UART setting), no
  serial console in `cmdline.txt`, no getty on a serial port in `/etc/inittab`, `quiet`; ssh off
  without keys (no dropbear in the image), and on with them — the image's dropbear, under qemu,
  refusing a key that is not authorized and the passwords, letting the test key in; glibc (the
  image's 2.41; the hand controller needs 2.38, the newest need is 2.41, `libmvec`);
- **on a stand-in for the assembled image**: `rootfs.ext4` a sparse file of the defconfig's 256 MB
  in place of the root filesystem's image, and Buildroot's own `post-image.sh` (genimage, from its
  `genimage.cfg.in`, with the real boot partition: the firmware, `config.txt`, `cmdline.txt`, the
  overlays, the kernel, the device tree) making `sdcard.img` from it — the real image's partition
  table (boot, FAT, 32 MB; the root filesystem, 256 MB), with an empty root filesystem. On it:
  the partition table's check (the last partition ends at the file's end, 301 990 400 bytes), the
  xz artifact and `BUILD-INFO.txt`, printed whole. The sizes and SHA-256 of `sdcard.img` and of
  the `.img.xz` in that `BUILD-INFO.txt` are the stand-in's, not the image's;
- **the UART check against the image's real files** (`shc-uart-check.sh --self-test` on a copy of
  the partial build's `/etc` and `/usr/lib/cyclops-shc`): they pass, and each case that must fail
  does — a getty on the UART in `inittab`, an init script, a default file, `/dev/serial0`, a
  configuration file in the record's directory, another file of `/usr/lib/cyclops-shc`, the
  record executable, a link, or sourced by an init script, `shc-run` off the port; #109's check,
  replayed on the same files, reproduced the human's red (`etc/cyclops-shc/build.txt
  usr/lib/cyclops-shc/shc-run`);
- the same self-test on the overlays, in the engineer's pod and in `CI / shc`.

Not played: the root filesystem's ext4 image and the flashable `sdcard.img` (by decision: the
human builds the image again). Of `build-image.sh`, only the partition table's check, the xz and
`BUILD-INFO.txt`'s sizes depend on them, played on the stand-in above.

## What was played for #124

**The image built whole**, on the `images` runner, in `ubuntu:24.04`: trial run **1941** of the
forge (a throwaway workflow, removed since), `build-image.sh shc` as delivered, to its end —
throwaway wifi credentials, a key in `SSH_AUTHORIZED_KEYS` and `SSH_TEST_IDENTITY` — on commit
`0011158` (the tree delivered, plus the trial's workflow). Every check green, those of #109 and
#112 included: the hand controller under qemu, on a line no mount answers, its start-up under the
image's BusyBox, the UART carrying it only (the record, with its camera lines, still a description
nothing reads), `dtparam=spi=on` once, the overlays `disable-bt` and `imx296` alone, the kernel,
the journal, ssh (the test key in, a stranger and the passwords out), glibc (the image's 2.41; the
newest need 2.41, `libmvec`). And the camera's stack, as the product image's build checks it:
libcamera `v0.7.2+rpt20261009`, commit `c682979b`, its 32 installed headers byte for byte (25 the
tag's own, 7 generated); `cam` under qemu: `libcamera version v0.7.2+rpt20261009`;
`cyclops-capture` (rustc 1.99.0) needing and resolving `libcamera.so.0.7` and
`libcamera-base.so.0.7` in the image; `cyclops-solve` right under `qemu-aarch64 -cpu cortex-a53` on
the six frames, within 0.0005° of each pointing; `imx296-16mm` (4 923 200 bytes) and `test-20-24`
against their records; kernel `6.12.61-v8`, modules `imx296`, `imx477`, `bcm2835-unicam` (and
`-legacy`), `bcm2835-isp`; `config.txt` `camera_auto_detect=0 dtoverlay=imx296`; the record with
rustc, libcamera, the camera line, the programs and the databases. **The root filesystem: 512 MiB,
94 MiB used, 417 MiB free.** Buildroot's make **1125 s**, the whole script **1205 s** (about 20
minutes, on the runner's caches: the base's packages and libcamera's sources already there);
`sdcard.img` 570 425 856 bytes, `cyclops-shc-zero2w.img.xz` 44 231 344 bytes.

**The checks fail without the stack**: in the same run, `camera_checks` (the function the build
calls) played again on copies of the image built — passing on the copy as it is, and failing on
each copy that lacks a piece: no `cyclops-capture`, no `cyclops-solve`, no `libcamera.so*`, no
`imx296-16mm.t3db`, no GNU `time`, `config.txt` without `dtoverlay=imx296`, `imx296-16mm.t3db` one
byte longer than its record.

**The product image's build is unchanged**: its camera's steps moved to `ci/image-camera.sh`
without a change — compared function by function, sourced before and after (`declare -f`): the
same bodies, but for the line that sets `camera_config` (now also in `camera_checks`, to the same
file), a scratch file's comment (`about=` of the manifest `cyclops-bench verify` reads, which it
does not print), and a `local`; its `BUILD-INFO.txt` lines are `camera_build_info`'s, the same
lines in the same order; its record's camera lines are `camera-record.sh`'s, the same four lines.
The product image was not built (#124 changes none of its content). In the engineer's pod: the
shc post-build script on a stand-in target (the record written, and refused without libcamera's
build directory); the overlay check on `config.txt` with an SPI overlay, a second camera, or no
camera (each refused); `ci/shc-uart-check.sh --self-test`.

Not played: the card (the human's).

## What was played for #131

**The image built whole**, on the `images` runner, in `ubuntu:24.04`: trial run **1956** of the
forge (a throwaway workflow, removed since), `build-image.sh shc` as delivered, to its end —
throwaway wifi credentials made in the run, no ssh key (ssh off) — on commit `9a275bb` (the server,
the spy and NTP, plus the trial's workflow). Every check green, those of #109, #112 and #124
included — the UART check unchanged and passing (`shc-run` alone names the port, the record
describes it), the hand controller and its start-up under qemu, the camera's stack. And #131's:
`cyclops-lx200` 0.1.0 and `cyclops-lx200-spy`, aarch64, built by the pinned rustc; under qemu the
server takes the image's arguments (`--position 279.234735,38.783689 --site 48.8566,2.3522
--sc-reply one`) and listens on 4030 and 9999; run on two ports with the spy in front of it, it
answered `:GVP#`, `:GR#`, `:GD#` on each and through the spy, both journals holding each frame and
reply; the image's BusyBox with `ntpd`; `S49ntp`, `S50lx200`, `lx200-run` there, none naming a
serial port; the record with the server, the spy and NTP. **The root filesystem: 512 MiB, 95 MiB
used, 416 MiB free.** Buildroot's make 1000 s, the whole script 1093 s; `sdcard.img` 570 425 856
bytes, `cyclops-shc-zero2w.img.xz` 44 292 604 bytes.

In the engineer's pod: `ci/lx200-image-check.py` against the host's build; `lx200-run` under a
POSIX shell with a stand-in program and logger (the image's arguments passed, the output and the
status logged, the program started again); `ci/shc-uart-check.sh --self-test` on the overlays with
the new files.

Not played: the card and the phone (the human's: [the trial E-3](#the-trial-e-3-at-the-phone-131)).

## What was played for #145

**The image built whole**, on the `images` runner, in `ubuntu:24.04`: trial run **1976** of the
forge (a throwaway workflow, removed since), `build-image.sh shc` as delivered, to its end —
throwaway wifi credentials made in the run, no ssh key (ssh off) — on commit `619aba8` (the ISP's
start, the corrected table, plus the trial's workflow). Every check green, those of #109, #112,
#124 and #131 included. And #145's: `/etc/init.d/S20isp` in the image, run after `S01syslogd` and
`S10mdev`, before `S35shc` and `S50lx200` (the image's init scripts: `S01seedrng S01syslogd
S02klogd S02sysctl S05avahi-setup.sh S10mdev S11modules S20isp S35shc S40network S41wifi S49ntp
S50avahi-daemon S50crond S50lx200`); `modules.dep` holding `bcm2835-isp.ko.xz` and its
dependencies (`bcm2835-mmal-vchiq`, `vc-sm-cma`, videobuf2, `videodev`, `mc`), each in the image;
the image's `S20isp` played by its BusyBox under qemu (`ci/shc-isp-check.sh`): all passed; the
record's ISP line. `cyclops-capture` built against the image's libcamera with the corrected table.
**The root filesystem: 512 MiB, 95 MiB used, 416 MiB free.** Buildroot's make 981 s, the whole
script 1088 s.

In the engineer's pod: `ci/shc-isp-check.sh` under bash and dash, and against a copy of `S20isp`
that does not log modprobe's failure (it fails, as it must); `ci/shc-uart-check.sh --self-test`
with the new file; `ci/check.sh` whole, the table's test included (`capture/tests/
pixel_format_table.rs`, which fails on the table as published: `R10_CSI2P is not found`, `R12 is
found as R12_CSI2P`).

Not played: the card (the human's): a cold boot, then `grep -w isp /var/log/messages` (`bcm2835-isp
loaded, /dev/video13 present`), `lsmod | grep isp`, `cam --list` (the IMX296, without a gesture by
hand), then the three IMX296 captures of `4_Firmware/capture/README.md`, "Trial on the Pi". That
the ISP's first node is `/dev/video13` is the card's observation of #145 (`/dev/video13` to
`/dev/video23` after the load), not read in the driver: a card that logs `missing after 5 s` while
`cam --list` lists the camera says the node's number is another.

## What was played for #214

The probe this section describes has been removed by #221, in favour of the test library preloaded
under qemu ("What the build checks", the restart under qemu): the build no longer probes nor needs
a binfmt_misc handler on the machine that builds.

**On the `images` runner, the probe negative** — the state the human's build of 2026-10-18 met:
trial run **2138** of the forge (a throwaway workflow, removed since), in `ubuntu:24.04` (qemu
`8.2.2`, Ubuntu's `qemu-user-static`), on commit `55c21d1`: `shc_binfmt_probe` of
`ci/image-shc.sh`, the build's own function, played before any build on Debian's static aarch64
BusyBox (`busybox-static_1.37.0-6+b9_arm64.deb`, SHA-256 checked) in place of the image's. It said:

```
binfmt probe: FAILED — under qemu-user, the image's BusyBox could not execute an aarch64 binary (the image's BusyBox again): status 126, it said: /tmp/tmp.t0YMV2dD5i/root/bin/busybox: exec: line 0: /tmp/tmp.t0YMV2dD5i/root/bin/busybox: Exec format error
binfmt probe: (for information only: this container's /proc/sys/fs/binfmt_misc lists no handler, or is not mounted)
build-image: THE RUNNER'S HOST, NOT THE HAND CONTROLLER: this machine cannot execute an aarch64 binary from qemu-user (no aarch64 binfmt_misc handler registered on the runner's host), so the hand controller's restart cannot be checked here and ci/shc-line-check.py is not run. This is not a fault of the hand controller. On the runner's HOST, as root, register an aarch64 binfmt_misc handler that survives a reboot (Debian 13: apt-get install qemu-user-binfmt; or the /etc/binfmt.d line of 4_Firmware/image/README.md, "The runner's prerequisite", then systemctl restart systemd-binfmt), check /proc/sys/fs/binfmt_misc/qemu-aarch64 says enabled, and run the build again
```

The probe being negative, the trial did not run `build-image.sh shc` (its step runs only after the
probe's). In the engineer's pod, without a handler either: the same function, under Debian's qemu
`10.0.13` and the same BusyBox, gave the same `Exec format error`, status 126, and the same failure;
its positive branch was played only against host stubs in place of qemu and BusyBox (the code path,
not a handler: `binfmt probe: passed`, the function returning).

**Not played: the positive branch on a handler.** It never was: #218 then established, on the
`images` runner, that no job can register a binfmt_misc handler there (the Docker the job reaches is
rootless, `binfmt_misc` cannot be mounted, `--privileged` is ignored), and #221 removed the probe.

## What was played for #221

**On the `images` runner**: trial run **2165** of the forge (a throwaway workflow, removed since,
taking `image-shc.yml`'s steps), in `ubuntu:24.04`, on commit `6e55b47`: `build-image.sh shc` went
to its end, the line check included, the library compiled by Buildroot's cross compiler and
preloaded. The check's log, as `BUILD-INFO.txt` carries it (its end):

```
shc: the main unit was not identified (setup(): ten attempts, no reply to :GVP#…:GVb#) on the line serial /dev/pts/0 at 57600 bauds
shc: restart 1: the main unit not identified by setup(); main unit responding: no (not identified); the EEPROM keeps what was committed; neither time nor site is pushed
shc-restart-preload: exec of /proc/self/exe replaced by /usr/bin/qemu-aarch64-static on /workspace/fleet/cyclops/4_Firmware/target/image-shc/output/target/usr/bin/shc_cyclops_teenastro, the same arguments and environment
shc: TeenAstro SHC 1.6.11 (TeenAstro efe66bd) on Linux: HAT sim, line serial /dev/pts/0 at 57600 bauds, EEPROM /tmp/tmpvvh4n4ip/eeprom.bin, delays 30 ms and 80 ms for :GXAS#, restarts so far 1
shc: the line /dev/pts/0 is open: 57600 bauds, 8N1, raw, no flow control
shc-line-check: passed
```

**The check still bites**: in the same job, on the same image, the same `ci/shc-line-check.py`
without the library (qemu without `-E`) failed, status 1:

```
shc: restart 1: the main unit not identified by setup(); main unit responding: no (not identified); the EEPROM keeps what was committed; neither time nor site is pushed
shc: restart: exec failed (Exec format error); exiting for the supervisor

shc-line-check: the program did not restart and come back on the line (status 75)
frames on the line, nobody answering: 10, all :GVP#: True
```

**Any other exec goes through**: the image's BusyBox (dynamically linked), under qemu, `sh -c 'exec
"$0" echo token'` on its own path. Without the library: status 126, `Exec format error`. With it,
the exec of that path went to the C library as it is and failed the same way, `ENOEXEC`; ash then
ran the file as a script through `/proc/self/exe`, which the library replaced (its line in the log),
and ash, given the binary as a script, said `line 1: syntax error: unexpected "("` (status 2) — the
one exec replaced is that of `/proc/self/exe`.

## What was played for #404

**The image built whole**, on the `images` runner, in `ubuntu:24.04`: trial run **3091** of the
forge (a throwaway workflow, removed since), `build-image.sh shc` as delivered, to its end — no
`WIFI_SSID` nor `WIFI_PSK` in the environment, a key made in the run in `SSH_AUTHORIZED_KEYS` and
`SSH_TEST_IDENTITY` — on commit `e8944f8` (the tree delivered, plus the trial's workflow). Every
check green, those of #109 to #221 included (ssh: the test key in, a stranger and the passwords
out). And #404's: `hostapd v2.12` answering under qemu-user; `/etc/hostapd.conf` and
`/etc/default/wifi` as written above, country FR; no `/etc/wpa_supplicant.conf`; the client the
other images' `S41wifi` byte for byte; `sfdisk` and `partx` of util-linux 2.41.5, `mkfs.ext4`,
`e2fsck` and `dumpe2fs` of e2fsprogs 1.47.4; the init scripts `S01seedrng S01syslogd S02klogd
S02sysctl S03data S05avahi-setup.sh S10mdev …`. **The root filesystem: 512 MiB, 104 MiB used, 407
MiB free.** Buildroot's make 1716 s; the whole script 3044 s, of which about 20 minutes are the five
boots under qemu-system (`raspi3b`, qemu 8.2.2) — the second, which fills 1.4 GiB of `/data` on
the emulated card, takes 745 s alone; `sdcard.img` 570 425 856 bytes,
`cyclops-shc-zero2w.img.xz` 46 272 892 bytes. The boots, as `BUILD-INFO.txt` carries them:

```
big card (2 GiB), first boot (195 s): partition 3 created, type 0x83, sectors 1122304 to 4194303 (1500 MiB, the card's end), ext4 on /data: 1440 MiB, 1423 MiB free; the system's root 371 MiB free; journal: first start: creating /dev/mmcblk0p3, from sector 1122304 to the end of /dev/mmcblk0 (1500 MiB)|/dev/mmcblk0p3 formatted: ext4, label cyclops-data|/dev/mmcblk0p3 (cyclops-data) mounted on /data: 1440 MiB, 1423 MiB free|created: /dev/mmcblk0p3, 1500 MiB, the card's space after the system; access point: hostapd and udhcpd on wlan0 192.168.4.1/24, no wpa_supplicant nor udhcpc; a station on wlan1 joined la_campagne (WPA2, 1234567890) and got 192.168.4.10, router 192.168.4.1; view at 192.168.4.1:808: 200
big card, second boot (745 s): the same table, partition 3 mounted, not created; the token read back; /data filled (1423+0 records out): 0 KiB left; the system's root 371 MiB free before, 371 MiB after
big card, third boot, /data full (85 s): booted, /data 0 KiB free, the token there, the system's root 371 MiB free, the view 200, the access point up
card already partitioned (1 GiB, a partition 3 of type 0x0c) (57 s): left as it is (its table and first MiB), no /data partition, journal: no data partition: /dev/mmcblk0p3 exists and is not Cyclops's (label 'none'): left as it is; /data stays on the system's filesystem; /data on the system's filesystem; the view 200, the access point up
card without room (32 MiB after the system) and WIFI_MODE=client (65 s): the table unchanged, no /data partition, journal: no data partition: 32 MiB free on /dev/mmcblk0 after the system, under 64 MiB; /data stays on the system's filesystem; the client: wpa_supplicant and udhcpc, wlan0 10.9.0.10/24 on the network home, no access point (the lease after 0 s of the probe's wait); the view 200
shc-boot-check: passed
```

**The checks bite**: the two trials before it, on the same build, were red — run **3077**, because
BusyBox's `udhcpd` wrote no pidfile (the image's BusyBox has none: `S41wifi` now has
`start-stop-daemon` make it), though the station had its lease; run **3085**, the client scenario,
because the probe looked at `wlan0` while `udhcpc` was between two rounds of discovers (the probe
now waits for the lease, 90 s at most). In both, everything else held.

**The other images are unchanged.** `board/zero2w/post-build.sh`, common to the four, writes the
client's configuration unless `CYCLOPS_WIFI=ap`, which `build-image.sh` exports for `shc` alone; in
the engineer's pod, the script before and after #404, run for `cyclops-bench`, `cyclops` and
`cyclops-phd2` with the same credentials on copies of the same target, left the same trees (and
the same lines, but for the target's path); and for `ap`, without `WIFI_SSID` nor `WIFI_PSK`, it
wrote no `/etc/wpa_supplicant.conf`. In `build-image.sh` the client's checks are the same lines,
under `IMAGE_WIFI=client`, the default. The three other defconfigs and their board files are not
touched; they were not built again. `cyclops_shc_zero2w_defconfig` resolves as written under
Buildroot 2026.08 in the pod as in the trial; `ci/shc-uart-check.sh --self-test` passes with the
new files.

Not played: the card — the Zero 2 W's own radio as the access point, an iPad on it, the first
start on a real card ([step 9](#what-the-human-checks-on-the-card)).

## What was played for #410

The work of #408 — the view's saving checked under qemu-system, the night's order — redone on
`main` (`c358726`): #408's commits were not reachable from the pod that took #410 up again.

**The image built whole**, on the `images` runner, in `ubuntu:24.04`: trial run **3178** of the
forge (a throwaway workflow, removed since), `build-image.sh shc` as delivered, to its end, with a
key made in the run in `SSH_AUTHORIZED_KEYS` and `SSH_TEST_IDENTITY`, on commit `ec76c95` (the tree
delivered, plus the trial's workflow). Every check green; `BUILD-INFO.txt` says `ssh: on — root,
by key only`, the run's key's fingerprint under it. Buildroot's make 1036 s, the whole script
1930 s; `cyclops-shc-zero2w.img.xz` 46 353 660 bytes. The first boot under qemu-system, as
`BUILD-INFO.txt` carries it, with **the saving refused** in it:

```
big card (2 GiB), first boot (163 s): partition 3 created, type 0x83, sectors 1122304 to 4194303 (1500 MiB, the card's end), ext4 on /data: 1440 MiB, 1423 MiB free; the system's root 371 MiB free; journal: first start: creating /dev/mmcblk0p3, from sector 1122304 to the end of /dev/mmcblk0 (1500 MiB)|/dev/mmcblk0p3 formatted: ext4, label cyclops-data|/dev/mmcblk0p3 (cyclops-data) mounted on /data: 1440 MiB, 1423 MiB free|created: /dev/mmcblk0p3, 1500 MiB, the card's space after the system; save without a camera: POST /save 409 'no frame yet', the page's #savemsg 'NOT SAVED: no frame yet', nothing in /data/camview; access point: hostapd and udhcpd on wlan0 192.168.4.1/24, no wpa_supplicant nor udhcpc; a station on wlan1 joined la_campagne (WPA2, 1234567890) and got 192.168.4.10, router 192.168.4.1; view at 192.168.4.1:808: 200
```

The four other boots as for #404 (449 s, 41 s, 39 s, 41 s), then `shc-boot-check: passed`.
**The run kept no artifact**: a pod's trial never does, and the image of the night is the one of
`image-shc` started by hand on `main` ([the first night](#the-first-night-in-its-order-410),
step 1). What the page shows is checked as far as no browser runs it: its `#savemsg`, written by
its script from the status's `save_message`, and that message.

Not played: a saving with a frame on the card — the camera's, the first night's (step 10, 5).

## Its limits

- **Built whole by a trial (#124, run 1941; #131, run 1956; #145, run 1976; #221, run 2165; #404, run 3091; #410, run 3178), not tried on a card**: the screen, the joystick, the
  UART's wiring, the board's replies within upstream's 30 ms on the real line, the restart with a
  real mount switched on later, the camera and the solver on the Zero 2 W are the card's to show.
  The screen's way (#117) is set from the human's finding on the card (screen and joystick at
  180°) and held on the host by the simulated HAT; the card confirms it.
- **A trial image, not the product**: in the product the hand controller goes through the relay of
  Cyclops's daemon, with the relay's delays; this image says nothing of them.
- **The camera's stack (#124) has its own limits**, the product image's
  ([its limits](#its-limits), "The camera"): the common kernel 6.12.61, not the `rpi-6.18.y` the
  IMX296 support was read in; the CMA heap of 64 MB and `gpu_mem=64`, unchanged; no udev, no
  hotplug (a camera plugged after boot needs a reboot); the IPA's signing key made by each build.
  Neither the capture nor the solver has run on a Pi yet: the procedures are what make it a fact.
  The camera and the hand controller do not run together in the procedures (the hand controller is
  stopped): what the one costs the other is not measured here.
- **The Pi powers itself**: the board's hand controller is powered by the mount; here the Pi is
  powered on its own, and while the mount is off the hand controller keeps writing `:GVP#` on the
  board's receive line. Whether the board's port tolerates it is the hardware's to judge, as the
  wiring and its levels are.
- **No RTC** (#131: NTP since): without the internet the system's date stays in 1970 — the hand
  controller does not mind (it pushes neither time nor site to the mount), but the LX200 server
  serves the system's time and converts J2000 to JNow at it: it says so in its journal at each
  conversion; check `date` before a session, set it in UTC if need be.
- **The LX200 server is the trial's** (#131): a simulated position, no mount, gotos and syncs that
  move nothing but the simulation; the board's side of the sequences (E8 S3 to S5, S8, S9, S11,
  S12) waits for the server on the daemon's liaison (point 3 of the daemon's plan). The signs that
  recognise an app, the rule of the target across connections and the form of `:SC` are
  provisional until the capture of E-3.
- **The access point (#404) is proven on simulated radios, not on the Zero 2 W's**: under
  qemu-system the image's `hostapd`, `udhcpd` and `S41wifi` run on `mac80211_hwsim`, and a station
  joins with WPA2 and takes an address; the Pi's own chip (`brcmfmac`, its firmware, with the
  options of `/etc/modprobe.d/brcmfmac.conf`) as an access point, the 2.4 GHz range at the field,
  and an iPad (its mDNS on `cyclops-shc.local`, how it keeps a network without internet) are the
  card's to show (step 9 above). If the chip does not hold the access point, `S41wifi` logs it
  (`FAIL (hostapd)`) and the boot goes on: the way back to the client, at the HDMI console, still
  works.
- **The access point's passphrase is public** (in this README and in the image): anyone in range
  can join and reach the Pi's ports — the view on 808, the LX200 server, ssh (by key only). A
  field bench's trade, decided so ([H 2026-10-25], #404); change it in `/etc/hostapd.conf` if the
  field is shared.
- **The data partition is made by the card at its first start**, not by the build: under qemu it is
  created on cards larger than the image, kept, filled, and refused on a card already partitioned
  or without room; a real card's controller and its time for `mkfs.ext4` (a few seconds expected)
  are the card's. A card flashed again starts over: the partition table is the image's, `/data` is
  made again, empty.
- **The journal is in RAM**: a power cut loses it; read it before.
- **The HDMI console logs in as root without a password** (the debugging path; ssh takes keys only).
- Buildroot does not see changes to the hand controller (its package has no version): the build
  script always rebuilds it; by hand, `make shc-cyclops-teenastro-rebuild all`.

# The PHD2 measurement image (#195)

**What does PHD2 cost in CPU and memory on the Pi Zero 2 W, alone and beside Cyclops's solver?**
The human wants PHD2, one day, as a second engine of the same holding loop — the sky's drift
measured by centroid, beside Cyclops's astrometry (its algorithms are read apart, study E13). Before
investing in it, this image measures what it costs: the Pi has 416 MB, about 350 MB of them
available on the hand controller's image (trial E-0). No sky is needed: PHD2's simulated camera
makes its own frames.

It takes the scenarios and the quantities of the workshop's protocol
(`ref/teenastro-transfert/reports/mesure-memoire-cm0.md`, written before the pivot of 2026-10-16
for Raspberry Pi OS, PHD2 compiled on the card, INDI and Python scripts, never played) — not its
OS, nor its scripts: the image is a Buildroot image of the project, and its program is Rust.

Its name: `cyclops-phd2` — host `cyclops-phd2.local`, record `/etc/cyclops-phd2/`, artifact
`cyclops-phd2-zero2w`; its files: `configs/cyclops_phd2_zero2w_defconfig`, `board/zero2w-phd2/`,
`package/phd2/`, `package/wxwidgets/`, `package/rpi-vcgencmd/`, `package/cyclops-phd2-bench/`,
`ci/image-phd2.sh`, the workflow `image-phd2`, `build-image.sh phd2`; its program
`cyclops-phd2-bench`, the second binary of `4_Firmware/bench/` (`src/phd2/`, `src/phd2_main.rs`,
tested by `tests/phd2.rs` and the modules' own tests). The three other images do not change: their
configurations are untouched, and no package they select changed (the board's shared
`post-build.sh` only learnt the new image's name).

- [What it carries](#what-it-carries-2)
- [The profile, without a human gesture](#the-profile-without-a-human-gesture)
- [The scenarios](#the-scenarios)
- [What is measured, and where it is kept](#what-is-measured-and-where-it-is-kept)
- [Build it](#build-it-3)
- [On the card: flash, power, wait, fetch](#on-the-card-flash-power-wait-fetch)
- [What the measurement will prove, and what it will not](#what-the-measurement-will-prove-and-what-it-will-not)
- [What was played for #195](#what-was-played-for-195)
- [Its limits](#its-limits-2)

## What it carries

- The measurement image's base (`board/zero2w/`): the same Buildroot 2026.08, kernel, firmware,
  `config.txt` (no UART, no camera), wifi, avahi, ssh by key only, no serial console.
- **PHD2 v2.6.14** (`package/phd2/`), the release the PPA `ppa:pch/phd2` ships and the protocol
  was read on: its tag is checked on github.com to name the pinned commit `03374a8` before the
  build, its archive against `phd2.hash`. Built for the target by Buildroot's cmake, every
  dependency from Buildroot or this tree, none downloaded by PHD2's own CMake: INDI 2.2.5's client
  library (`package/indi/`, this tree's; PHD2 asks for ≥ 2.0.0), libnova, cfitsio (this
  tree's), eigen, libcurl, libusb, googletest (PHD2 builds its guider's tests), OpenCV 4 (PHD2
  requires it on Linux, for its webcam camera), and **wxWidgets 3.2.11, GTK 3**
  (`package/wxwidgets/`: Buildroot has no wxWidgets). Built `OPENSOURCE_ONLY`: none of the camera
  vendors' binary SDKs (ZWO, QHY, ToupTek, SVBony, Player One, OGMA), which the PPA's build links.
  Their versions and sums are in `BUILD-INFO.txt`.
- **No screen: Xvfb.** PHD2 has no headless mode (its wxWidgets is mandatory, issue #683) and calls
  Xlib itself — `XInitThreads()` (`src/phd.cpp:128`), `X11` linked (`CMakeLists.txt:829`) — so it
  needs an X display; Xvfb, the X.org server's virtual framebuffer, is the smallest one. GTK 3 with
  its X11 backend only, xkbcomp (Xvfb compiles its keymap with it at start), the DejaVu fonts. GTK's
  X11 backend needs an OpenGL provider at build: Mesa, GLX, the softpipe software driver — no GPU
  driver; PHD2 draws nothing with OpenGL.
- **The profile**, written at build ([below](#the-profile-without-a-human-gesture)).
- **`cyclops-phd2-bench`**, the program of the measurement: the scenarios through PHD2's API,
  the sampler, the page on port 80 — and **`cyclops-solve`** with the IMX296's two synthetic frames
  (1456 × 1088, at the pointings of `solve/README.md`, "Runs", made by `ci/bench-data.sh` as for the
  measurement image) and their database `imx296-16mm`, in `/usr/share/cyclops-phd2/`.
- **`vcgencmd`** (`package/rpi-vcgencmd/`, from `raspberrypi/utils`): the firmware's throttling
  bits, which the kernel does not publish.
- Nothing starts INDI: PHD2's profile has no INDI device, and its server and drivers, which come
  with INDI's package, are not started (no `indiserver` in the measurement).

## The profile, without a human gesture

PHD2's configuration is a wxFileConfig file in HOME, `~/.PHDGuidingV2` (`src/phdconfig.cpp:232-244`).
The build writes it (`board/zero2w-phd2/PHDGuidingV2`, whose header gives every source line) as
`/root/.PHDGuidingV2` and `/etc/cyclops-phd2/PHDGuidingV2`; no VNC, no first-light wizard, no
mise en service by hand:

- one profile, current, its **camera `Simulator`** and its **mount `On-camera`**: PHD2 creates
  them from the profile at start (`gear_dialog.cpp:450-468`), and a profile that names them is not
  "empty", so the wizard is not shown (`phd.cpp:621-624`). With this pair the simulated camera moves
  its stars by the mount's ST4 pulses (`gear_simulator.cpp`, `ST4PulseGuideScope`): a real
  calibration and guiding loop — and no INDI mount whose declination would sit at the pole (the
  protocol's trap B1);
- `ConfigVersion` 2001 (not a new instance), the update check off (no network, no dialog), no
  confirmation to quit while capturing (a modal dialog would hold the API's `shutdown`);
- the star's least HFD at 1.0 px instead of PHD2's default 1.5: the simulator draws every star with
  one fixed 5 × 5 kernel (`gear_simulator.cpp:898-935`) whose HFD sits at that default, and PHD2 on
  the default, run under qemu for #195, lost the star ("Star lost - low HFD") on most frames,
  calibration included; at 1.0 it calibrated and guided without losing it.

PHD2's API names the equipment by PHD2's own names: the camera `Simulator`, the mount **`On
Camera`** (`scope_oncamera.cpp:42`) for the profile's `On-camera`.

**The simulator's frame is 752 × 580, not the IMX296's 1456 × 1088**: PHD2 2.6.14 fixes it
(`src/gear_simulator.cpp:91-92`, `SimCamParams::width = 752; height = 580`), read from no setting —
the profile cannot change it, and binning only makes it smaller. 752 × 580 is the nearest size
there is. The build checks that PHD2, started on the profile, answers its API with that equipment
and that frame.

Each scenario copies the profile afresh into a HOME of its own, in its directory on the card: every
scenario starts PHD2 cold, on the same configuration, and keeps PHD2's own logs (`home/PHD2/`).

## The scenarios

`cyclops-phd2-bench run` plays them in this order, each **from a cold start of PHD2** (and of
Xvfb), after the page cache is dropped and a minute of calm (the baseline); exposures of 1 s:

| | Scenario | What PHD2 does | Default length |
|---|---|---|---|
| 1 | `loop` | a loop of exposures, no star selected, no guiding | 15 min |
| 2 | `guide` | `guide` with a calibration asked for: star found, calibration, then guiding on the simulated mount | 20 min of guiding, after the calibration |
| 3 | `guide-solve` | scenario 2, with `cyclops-solve` beside it from before the calibration: one IMX296 frame a second, on `imx296-16mm` | 20 min of guiding |

About an hour in all. The order of the calls, one at a time (`reports/phd2-pilotage.md`, § 7):
`get_profile`, `get_current_equipment` (it must name `Simulator` and `On Camera`), `set_connected`,
`set_exposure`, then `loop` or `guide`, and `get_camera_frame_size` once frames come (before the
first, PHD2 says 0x0); at the end `stop_capture`, the capture's end waited for (`get_app_state`),
`shutdown`, PHD2 killed if it stays.

**A guiding that does not establish itself fails its scenario**, with its reason, and the next one
is played: `CalibrationFailed`, no `StartGuiding` within 10 minutes, `GuidingStopped` while
guiding, no `GuideStep` at all; and for any scenario, PHD2 not answering within 5 minutes of its
start, or ending by itself.

**The solver beside PHD2** is one `cyclops-solve` process, its database loaded once, as a resident
solver would be: it is given a named pipe as its frames, and the program writes one frame into the
pipe at each whole second; a second that comes while it still solves is skipped, not made up
(`bench/src/phd2/solver.rs`). Each answer is judged against the frame's pointing (right within
0.01°). `cyclops-solve` itself is not changed for this.

## What is measured, and where it is kept

**Every second** (`samples.txt`, one `key=value` line, the fields always in the same order):

- the system: `MemAvailable`, `MemFree`, the CPU busy over the four cores; the SoC's temperature,
  the clock read back from the firmware, the firmware's under-voltage alarm; the throttling bits of
  `vcgencmd get_throttled` (read every 10 s, the last reading repeated between);
- per process — PHD2, Xvfb, `cyclops-solve`, and the program itself (the instrumentation, to add
  back): CPU (% of one core), PSS (`smaps_rollup`), RSS and VmHWM (`status`);
- the phase: `calm`, `start`, `looping`, `calibrating`, `guiding`, `stop`.

**PHD2's events** (`events.txt`, every line exchanged with its API, timed): the cadence of the
guiding steps is read on PHD2's own clock, the `Timestamp` of its `GuideStep` events
(`LoopingExposures` while looping).

**The summary of a scenario** (`summary.txt`, `key=value` lines): over the measured phase
(`looping` or `guiding`), the peaks and means of every series; MemAvailable's minimum, mean, first
and last, and its **slope** (kB per minute, a least-squares fit, the first two minutes left out);
the calm phase's MemAvailable and CPU, the baseline; each process's CPU, PSS and VmHWM; the
cadence — the interval between steps, its mean, **standard deviation**, minimum and maximum, the
overhead over the exposure, and the drift (the median overhead of the last third minus the first's,
the protocol's rule, reported, not judged); the guiding's error and the stars lost; the solver's
frames fed, seconds skipped, answers right, and their times; when PHD2 answered, how long the
calibration took. Nothing is judged here against a threshold: the verdict is the human's.

**On the card**, `/var/lib/cyclops-phd2/runs/<n>/`: `status`, `plan.txt` (the build's record and
the plan), `progress.txt`, `summary.txt` (every scenario's), and per scenario `<name>/`:
`samples.txt`, `events.txt`, `solve.txt`, `facts.txt`, `summary.txt`, `phd2.log`, `xvfb.log`,
`home/` (PHD2's HOME and its logs). A complete run is kept, and the next boot plays nothing; a run
cut by a power loss is kept as `interrupted`, and the next boot plays a new one. **Over http**, as
on the measurement image: `/` (the last run: plan, progress, summaries; a browser reloads it while
it runs), `/runs`, `/runs/<n>`, `/runs/<n>/<plan.txt|summary.txt|progress.txt>`,
`/runs/<n>/<scenario>/<samples.txt|events.txt|solve.txt|summary.txt|facts.txt|phd2.log|xvfb.log|solve.err>`.

## Build it

**On the forge**: run the workflow **`image-phd2`** (`.gitea/workflows/image-phd2.yml`) by hand,
on the branch to build. It runs on the `images` runner, in `ubuntu:24.04`, and leaves one
artifact, **`cyclops-phd2-zero2w`**: `cyclops-phd2-zero2w.img.xz` and `BUILD-INFO.txt`. About an hour
on the runner's caches (trial run 2114: Buildroot's make 3044 s, the whole script 3559 s, PHD2 and
its scenarios under qemu included); X, GTK 3, Mesa, OpenCV, wxWidgets, INDI and PHD2 from nothing
take longer — the job's bound is the runner's 3 hours. Its name is
not `CI`, it never runs on a push or a PR: it gates nothing. **By hand**, as the other images:

```
docker run --rm -v "$PWD":/cyclops -w /cyclops \
    -e WIFI_SSID='<network>' -e WIFI_PSK='<passphrase>' -e SSH_AUTHORIZED_KEYS="$(cat ~/.ssh/id_ed25519.pub)" \
    ubuntu:24.04 bash 4_Firmware/ci/build-image.sh phd2
```

The wifi, its country and ssh are the measurement image's ([ssh](#ssh)): the same secrets, never
written in the repository nor in the log. `ci/image-phd2.sh` holds the image's own steps and checks:

- PHD2's tag names the pinned commit; `phd2.bin` is aarch64, finds every library it needs in the
  image, links wxGTK 3, GTK 3, OpenCV, INDI's client, cfitsio, libcurl, libusb and Xlib, and no
  camera vendor's SDK;
- Xvfb and xkbcomp are aarch64 and run under qemu (`Xvfb -help`, `xkbcomp -version`), the
  keyboard data and a font are there;
- the profile in both places is the board's file, naming the Simulator and On-camera;
- **PHD2 runs under qemu on its delivered profile**, on the image's Xvfb, driven by
  `cyclops-phd2-bench play` — the very code that plays the scenarios on the card, built for the
  build machine: scenario `loop`, shortened — Xvfb opens its display, PHD2 starts, answers its API,
  says 2.6.14 in its `Version` event, `get_current_equipment` names the camera `Simulator` and the
  mount `On Camera`, the equipment connects, the frame is 752x580, the loop gives
  `LoopingExposures`; then scenario `guide-solve`, shortened — a calibration, `StartGuiding`,
  `GuideStep` events, and `cyclops-solve` under qemu beside PHD2, its answers right. Under
  qemu-user, Xvfb runs its keymap compiler through `/bin/sh`, which the kernel runs natively: the
  build machine's `xkbcomp` and keyboard data answer it (Ubuntu's `x11-xkb-utils`, `xkb-data`);
  the image's own `xkbcomp` is checked apart. And fontconfig, under qemu-user, does not find its
  default file through qemu's path translation: it is given its host path (`FONTCONFIG_FILE`);
- `cyclops-phd2-bench` and `cyclops-solve` are aarch64, built by the pinned rustc (GTK 3 brings
  Buildroot's own host Rust into this build, for its host librsvg; the Cyclops programs are built by
  rustup's proxies on the pinned toolchain, and their `.comment` says so), the first carrying the
  commit; `cyclops-solve` under qemu (`-cpu cortex-a53`) is right on both frames; the database
  matches its record;
- the start-up scripts are there; `vcgencmd` is aarch64 and the kernel has its mailbox device
  (`CONFIG_BCM_VCIO`) and what the sampler reads (thermal, cpufreq, the firmware's hwmon);
- nothing of the other images; nothing starts Xorg at boot (X.org's package installs
  `/etc/init.d/S40xorg`, which `board/zero2w-phd2/post-build.sh` takes out) nor `indiserver`; the
  root filesystem keeps at least 256 MiB free;
- and what every image's build checks: the wifi, ssh, no UART, no serial console, glibc.

## On the card: flash, power, wait, fetch

1. **Get the artifact** `cyclops-phd2-zero2w` of a run of `image-phd2`, and **flash**
   `cyclops-phd2-zero2w.img.xz` on a card of 2 GB or more (Raspberry Pi Imager, *Use custom*; or
   `xz -dc cyclops-phd2-zero2w.img.xz | sudo dd of=/dev/sdX bs=4M conv=fsync status=progress`).
2. **Power the Pi**, no camera, no screen, nothing else on it, in the case or with the heatsink it
   will keep for the whole run. The scenarios **start by themselves** 30 s after boot
   (`/etc/init.d/S95cyclops-phd2-run`) — that is the "launch the scenarios" step: there is nothing
   to type. To play them again later, over ssh: `/etc/init.d/S95cyclops-phd2-run again` (the
   previous run is kept beside the new one).
3. **Wait about an hour.** <http://cyclops-phd2.local/> shows the plan, the scenario that plays,
   its last sample, and each scenario's summary as it ends; `done` at the top of the progress and
   `complete` in the run's status when all three are played.
4. **Fetch the measurements**: the page itself (`curl -s http://cyclops-phd2.local/ > run.txt`),
   and each scenario's files, for a script to read again:

   ```
   for s in loop guide guide-solve; do
       for f in samples.txt events.txt solve.txt summary.txt facts.txt; do
           curl -sf "http://cyclops-phd2.local/runs/1/$s/$f" -o "run1-$s-$f"
       done
   done
   ```

   (`/runs` lists the runs; replace `1`.) Report them with the workflow run the image came from,
   and what the page cannot say: the case or heatsink, the power supply.

If the page never answers: the HDMI console (log in as `root`, no password), `cat
/var/log/messages` (tags `cyclops-phd2`, `cyclops-phd2-run`); the runs are on the card's second
partition, `/var/lib/cyclops-phd2/`.

## What the measurement will prove, and what it will not

It will give, on the Zero 2 W, for PHD2 2.6.14 on Xvfb with this image's base: the memory PHD2
and Xvfb take (PSS, peak) while looping, while calibrating and while guiding on 1 s exposures; the
CPU they take; MemAvailable through each scenario and its slope (a leak shows as a steady fall);
the cadence of PHD2's guiding steps and its spread, alone and with `cyclops-solve` solving a
1456 × 1088 frame a second beside it — whether the solver slows the guiding, and what the two
together leave free; the temperature and throttling over an hour.

It will **not** prove:

- **anything about real stars**: the simulator's stars are drawn by PHD2 itself, Gaussian, on a
  noise it models; the centroid's cost on a real sky (more stars, faint ones, gradients, hot
  pixels, clouds) is not measured, nor the guiding's quality;
- **anything about a real camera's USB**: no camera is plugged; the USB transfers, the vendor's SDK
  (not even linked: `OPENSOURCE_ONLY`), the kernel's usbfs buffers and the frames of a real guide
  camera's size are not in the measurement;
- **the frame size of the IMX296** for PHD2: the simulator's frame is 752 × 580 (above); a larger
  guiding frame costs more memory and CPU than measured here;
- **INDI's cost**: no INDI device, no `indiserver`, no mount driver — PHD2 drives the simulated
  mount through its camera (On-camera); the cost of the mount's link is not measured;
- **the product's base**: this image has no OST, no liaison, no camera stack; the memory the
  product's other processes take is to be added from their own measurements;
- the PPA's build: this PHD2 is built by Buildroot, with this image's libraries (wxWidgets 3.2.11,
  GTK 3.24, OpenCV 4.13 — with modules it does not use, see the defconfig), not Ubuntu's.

## What was played for #195

**Trial run 2114** (the job of `image-phd2.yml` as it is, with throwaway wifi credentials and no
ssh key, no artifact kept, on commit `de32de5` — the tree delivered, plus the trial's workflow file):
**every check green**. Buildroot's make 3044 s, the whole script 3559 s — about an hour, on the
runner's downloads and ccache (two earlier trials, 2096 and 2108, had built the same packages and
stopped at checks since corrected). `sdcard.img` 1 107 296 768 bytes, the `.img.xz` 93 491 744
bytes; the root filesystem 284 MiB used of 1 GiB, 739 MiB free. Under qemu-user, on the runner:

- scenario `loop`, shortened to 20 s: Xvfb ready in 1.1 s, PHD2's API in 8.3 s, its `Version` event
  `2.6.14`, the profile `Cyclops simulator` with the camera `Simulator` and the mount `On Camera`,
  connected in 5.8 s, 17 frames looped, the frame 752x580;
- scenario `guide-solve`, shortened to 20 s of guiding: calibrated in 38.2 s, 16 `GuideStep`, no
  star lost, settled; `cyclops-solve` beside it fed 59 frames, 59 answered right;
- `cyclops-solve` under `qemu-aarch64 -cpu cortex-a53` right on both IMX296 frames; `phd2.bin` needs
  GLIBC_2.38 of the image's 2.41.

`BUILD-INFO.txt` of the run carries the rest: PHD2's and its dependencies' versions and sums, the
display's, the profile's sum, the qemu lines above, the programs' sums.

Before the forge, the same build and checks were played on the engineer's pod, without a container
(Buildroot 2026.08 as `build-image.sh` downloads it, the same defconfig, the same environment): the
image built whole (`sdcard.img` 1 107 296 768 bytes; the root filesystem 284 MiB used of 1 GiB),
then `ci/image-phd2.sh`'s checks run against it in a user namespace where `/usr/bin/xkbcomp` is
Debian's (the role Ubuntu's `x11-xkb-utils` plays in the container), qemu-user 10.0 standing for
Ubuntu's 8.2 — **all green**: PHD2 under qemu answered its API 3 to 6 s after its start, named the
Simulator and `On Camera`, looped (752x580 frames); in `guide-solve`, shortened to 60 s of guiding,
it calibrated in 37 s and gave 46 `GuideStep` without losing the star, beside `cyclops-solve`, which
answered 97 frames of 97 right. The times and memory qemu shows are not the Pi's.

## Its limits

- **Not run on a card yet**: the forge proves the image up to its artifact and its checks under qemu
  — the measurement is the card's to make, after this ticket, as for E-0.
- **qemu is not the Pi**: the build proves PHD2 starts on the profile, answers its API, calibrates
  and guides, and that the solver beside it is right; not the times, the memory or the cadence on
  the Zero 2 W.
- **The simulator's frame is 752 × 580**, fixed by PHD2 2.6.14; not the IMX296's 1456 × 1088
  (above).
- **Three settings of the profile depart from PHD2's defaults**, each with its reason in the file:
  no update check, no confirmation to quit while capturing, and the star's least HFD at 1.0 px (the
  simulator's star). Everything else is PHD2's
  default: no dark library, no defect map, no Guiding Assistant, the default algorithms.
- **PHD2 is built `OPENSOURCE_ONLY`**: no camera vendor's SDK is mapped, where the PPA's PHD2 maps
  them; and OpenCV carries modules PHD2 does not use but links (objdetect, dnn and what they need:
  Buildroot 2026.08's hidden FreeSWITCH option selects them as soon as OpenCV is on), which the PPA's
  PHD2 also links from Ubuntu's OpenCV.
- **The governor is set to `performance`** for the run, as the measurement image does, so that the
  CPU shares are taken at one frequency (`plan.txt` says it; `--governor keep` leaves it).
- **The base is the measurement image's, not the product's**: wifi, avahi, D-Bus (avahi's), ssh;
  GTK 3's and Mesa's libraries are in the image, only what PHD2 maps is in its PSS.
- **The cost of the instrumentation** is measured (`process=bench`), not taken off anything: the
  reader adds it back if need be. `vcgencmd` runs every 10 s.
- **No clock**: the runs are numbered, not dated (as on the measurement image); PHD2's own logs
  carry 1970 dates.
- **The HDMI console logs in as root without a password** (the debugging path; ssh takes keys only).
- Buildroot does not see changes to the workspace (`cyclops-phd2-bench` has no version): the build
  script always rebuilds it; by hand, `make cyclops-phd2-bench-rebuild all`.

# The OST-lite measurement image (#499)

**What does OST cost on the Pi Zero 2 W, once reduced to what the finder needs?** The human wants a
light image of the finder on the optimised OST; the plan and its budget are in the workshop,
`plans/image-ost-lite.md`, an estimate of 130 to 205 MB on about 350 available. Nothing of it has
been measured on the card: the one measurement dates from 2026-10-16, without the series, without
a camera. This image replaces the estimate by a reading. It is **not the product**: the mount's
driver, the liaison and the brain wait for two decisions of the human, and OST here runs on INDI's
simulators. It takes the frames of its plan: OST with the series on the upstream commit, the modules
`navigator` and `focus` alone (the others are not installed, so the probe `checkModules` only sees
them: most of what the lot L5.4 would bring, without waiting for it), the sky `deep` as OST has it,
`cyclops-capture` and `cyclops-solve` beside OST, one database (`imx296-16mm`), BusyBox as the init,
zeroconf off.

Its name: `cyclops-ostlite` — host `cyclops-ostlite.local`, record `/etc/cyclops-ostlite/`, artifact
`cyclops-ostlite-zero2w`; its files: `configs/cyclops_ostlite_zero2w_defconfig`, `board/zero2w-ostlite/`,
`package/ostserver/` (now on the tree of the series), `package/cyclops-ostlite-bench/`,
`ci/image-ostlite.sh` and `ci/ost-tree.sh`, the workflow `image-ostlite`, `build-image.sh ostlite`; its
program `cyclops-ostlite-bench`, the third binary of `4_Firmware/bench/` (`src/ostlite/`,
`src/ostlite_main.rs`, tested by `tests/ostlite.rs` and the modules' own tests). The other images do
not change: their configurations are untouched, the package `ostserver`, which they do not select,
is the only one rewritten, `ci/image-camera.sh` only learnt that an image may carry a single
database (`CAMERA_DATABASES`, unset elsewhere), and the board's shared `post-build.sh` the new
image's name.

- [What it carries](#what-it-carries-3)
- [OST and the series](#ost-and-the-series)
- [OpenCV in this image](#opencv-in-this-image)
- [The states, and what is read](#the-states-and-what-is-read)
- [Build it](#build-it-4)
- [On the card: flash, power, wait, fetch](#on-the-card-flash-power-wait-fetch-1)
- [Time the front's load by hand](#time-the-fronts-load-by-hand)
- [What the measurement proves, and what it does not](#what-the-measurement-proves-and-what-it-does-not)
- [What was played for #618](#what-was-played-for-618)
- [What was played for #523](#what-was-played-for-523)
- [What was played for #499, on an earlier series](#what-was-played-for-499-on-an-earlier-series)
- [Its limits](#its-limits-3)

## What it carries

- The measurement image's base (`board/zero2w/`): the same Buildroot 2026.08, kernel, firmware,
  toolchain, wifi, ssh by key only; `board/zero2w-ostlite/config.txt` adds the camera (`dtoverlay=imx296`,
  `camera_auto_detect=0`, `gpu_mem=64`) and no UART: **the card may stay wired to the mount**.
- OST: `ostserver`, `ost-worker` (the host of a module's process, L16), `libostbasemodule`,
  `libostindimodule`, `libosttools` (OST's tools out of the core, L11.8), `libostnavigator`, `libostfocus`,
  `ostsolverhost` (the solver's process, below) and `libstellarsolver`, the web front
  (`/var/www/ost`, `stars.hip.json` out, `stars.6.json` and `stars.8.json` kept: the sky stays `deep`,
  as `navigator.js:958` asks). The modules run each in its worker, as the series does by default.
- **`ostsolverhost`, the solver's process**: since the series' L13.8 (#615), the only process of
  OST that links StellarSolver (`5_App/ost/upstream-patches/13-extract-without-solving/README.md`).
  A module's worker starts it at its first `findStars()` or `solveField()`, from its own
  executable's directory (`QCoreApplication::applicationDirPath() + "/ostsolverhost"`,
  `libs/indimodule.cpp`), and kills it after each answer: it is installed beside `ost-worker`, in
  `/usr/bin`, built as the target of OST's CMake that it is (`package/ostserver/ostserver.mk`, not
  OST's install rules). The build fails if any other binary of OST in the image — `ostserver`,
  `ost-worker`, a `libost*.so` — has StellarSolver in its `NEEDED`, or if `ostsolverhost` has not.
  Without it, focus could not measure a frame by its stars, nor navigator solve one: neither has a
  solver of its own any more. Navigator's solve would still fail here, for want of astrometry.net's
  indexes, which the image does not carry.
- INDI 2.2.5, down to `indiserver` and the simulators of a mount, a camera and a focuser, the
  tools OST calls (`indi_getprop`, `indi_setprop`): `board/zero2w-ostlite/post-build.sh` takes every
  other driver out, and with them everything that could speak to a TeenAstro board. OST's database,
  seeded by the image's `ostserver` under qemu at build, holds the configuration `ostlite`: `Navigator`
  (profile `default`) and `Focus` (`LRGB`), the three simulators.
- Qt 6 (as Buildroot builds it: Core, Gui, Widgets, Network, WebSockets, Sql, Xml, Concurrent,
  Scxml, StateMachine, its offscreen platform) and OpenCV's core and imgproc ([below](#opencv-in-this-image)).
- The camera's stack (`ci/image-camera.sh`, the product image's): Raspberry Pi's libcamera, `cam`,
  `cyclops-capture`, `cyclops-solve`, the database `imx296-16mm`, GNU time. The IMX296's synthetic
  frames are in `/usr/share/cyclops-ostlite/` (the solver's frames when the sensor does not answer).
- `cyclops-ostlite-bench`: the states, the page, the front's http server. No avahi announcement of
  OST (zeroconf off, `OST_ZEROCONF`); the system's avahi still publishes `cyclops-ostlite.local`, as
  in every image. No NTP: the card's clock starts where the kernel leaves it, which nothing here
  reads; the planetarium, if the human opens it, is off by the difference. No nginx, no HiPS proxy.

## OST and the series

The tree the image builds is **the commit of `5_App/ost/upstream.txt`, with the series of
`5_App/ost/upstream-patches/` applied in the order of `index.txt`**: nothing of OST and no copy of a
patch is in this repository, and what is built changes when `index.txt` changes.
`ci/ost-tree.sh` makes it as the bench does: OST's git copy read from the branch `workshop` by
`5_App/ost/source.sh`, checked by its SHA-256, the commit taken and its archive checked, then
`series.py apply`. `BUILD-INFO.txt` and the record name the commit, the head of the stack, its git
tree and the number of patches: the head's **commit** changes from one run to the other (the patches
are applied again, each a new commit date), the **tree** does not — the tree is what identifies a
series, a patch taken out of the index changes it. Nothing of the series changes for this image: the
package applies no patch of its own (the former `0001-cmake-opencv-optional.patch`, for OST at
`b8499d4`, went: `find_package(OpenCV REQUIRED)` stands, and is satisfied).

## OpenCV in this image

The module `focus` measures the sharpness of a frame by its Laplacian (`libs/imagequality.cpp`, the
static library `ostimagequality`), which OST built by `#include <opencv2/...>`: `opencv_core` and
`opencv_imgproc`, alone among OST's links here (L11.3 isolated them there; the modules that need
more, `inspector`, `blindpec`, `stacker`, are not installed). That is the whole of OpenCV in this
image: `core` and `imgproc`; Buildroot's `opencv4` builds objdetect and what it brings
(`BR2_PACKAGE_FREESWITCH_OPENCV4`, hidden, `default y`), which `board/zero2w-ostlite/post-build.sh` takes
out, and the build fails if another `libopencv_*` is left. Its cost, in `BUILD-INFO.txt`, is the line
`sizes` (`OpenCV core and imgproc`).

## The states, and what is read

`cyclops-ostlite-bench run`, started by `/etc/init.d/S95cyclops-ostlite-run` 30 s after boot, writes under
`/var/lib/cyclops-ostlite/runs/<n>/` and plays in this order:

| | State | |
|---|---|---|
| (a) | the system alone | 30 s to settle, then a 60 s window: the same for each state |
| — | the solver without OST | `cyclops-solve` resident, one frame a second, 60 s: the reference of (d) |
| — | OST's cold start | page cache dropped, `ostserver` launched, a client polls `DU` until both modules are in it: the time the protocol takes from the launch, read once, because a client would change (b). OST then stopped, the cache dropped again |
| (b) | OST and its two modules, no client | relaunched; the port listening (`/proc/net/tcp`, no connection), each module in its worker (`--module-worker-name=` in `/proc`) |
| (c) | + a WebSocket client that did a `DU` | the client stays connected, reading OST's messages; the round trip of a `DU` |
| (d) | + the camera and the solver in a loop | the IMX296 if it answers a frame (`cyclops-capture`, 1 s exposures, the solver fed the oldest finished one), else the synthetic frames; **the page says which**; the solver's times on this window, to compare with the reference |
| (e) | + exposures on the simulator's camera in `focus` | the module's loop (`actions.loop`, the sharpness metric on, so OpenCV runs), the exposures counted by it |

**No state starts `ostsolverhost`**: (e) measures focus's frames by their Laplacian, which calls
no solver, and no state asks navigator for a solve. So the solver's process is in none of the
states' readings, and its cost is not in their numbers — what OST does when it extracts stars or
solves is not measured on the card. That is the true measure of these states, not an omission of
the reader: it reads every process of user space, and names the solver's `ostsolverhost` when it
lives (`src/ostlite/reading.rs`, tested; under qemu-user too, by the name qemu was given). Whether
OST launches it, the build proves under qemu, apart from the states ([below](#build-it-4)); and the
stop of OST between two states ends it with the rest of OST's descendants (`stop_ost()`), as the
same proof checks.

For each state, in `report.txt` (the page, `http://cyclops-ostlite.local/`) and `results.json`
(`/results.json`): `MemTotal`, `MemAvailable`, CMA free and total (the IMX296's heap); the load;
the time since boot; the CPU of the system and of each process over the window; for each
process, PSS, anonymous memory, RSS and threads, largest first, a worker named `ost-worker:<module>`;
the protocol: the cold figure, the port's, and the round trip of a `DU` from (c) on. After (e),
`VmHWM` of every process, then everything stops. The page keeps the runs (`/runs`, `/runs/<n>/<file>`,
`ostserver-*.log`, `solve-*.txt`); a boot does not measure again a complete run (`/etc/init.d/S95cyclops-ostlite-run
again`, over ssh, to measure again; an interrupted run is kept and measured anew).

What the `solve` lines say in camera mode: a frame of the sensor on a desk has no stars, its
solve ends `too-few-stars` or `no-match` in milliseconds; the comparison with the reference is then
only of the extraction. The synthetic frames give the same solve as `cyclops-bench`'s. `--source
synthetic` (by hand, `cyclops-ostlite-bench run --again --source synthetic`) forces them with the camera
plugged in.

## Build it

**On the forge**: run the workflow **`image-ostlite`** (`.gitea/workflows/image-ostlite.yml`) by hand, on
the branch to build. It runs on the `images` runner, in `ubuntu:24.04`, and leaves one artifact,
**`cyclops-ostlite-zero2w`**: `cyclops-ostlite-zero2w.img.xz` and `BUILD-INFO.txt`. **By hand**, as the
other images:

```
docker run --rm -v "$PWD":/cyclops -w /cyclops \
    -e WIFI_SSID='<network>' -e WIFI_PSK='<passphrase>' -e SSH_AUTHORIZED_KEYS="$(cat ~/.ssh/id_ed25519.pub)" \
    ubuntu:24.04 bash 4_Firmware/ci/build-image.sh ostlite
```

Besides what every image's build checks (the wifi, ssh, no UART, no serial console, glibc) and the
camera's stack, `ci/image-ostlite.sh` fails the build on any of:

- the libraries: another `libost*.so` than `navigator`, `focus`, OST's tools and the two base ones;
  another OpenCV than core and imgproc; astrometry.net indexes, `stars.hip.json`, zeroconf (ostserver
  linking avahi, its service name, a QtZeroConf file), `debian/`;
- **the rule of the links** (L13.8): StellarSolver in the `NEEDED` of `ostserver`, `ost-worker` or a
  `libost*.so`, or not in `ostsolverhost`'s;
- the absence of: `ostserver`, `ost-worker`, `ostsolverhost` (or one that is not aarch64),
  `indiserver`, the mount's, camera's and focuser's simulators, `cyclops-capture`, `cyclops-solve`,
  the database `imx296-16mm`, the front, `cyclops-ostlite-bench`;
- **the mount**: a liaison, a hand controller, a collector, an INDI program other than the simulators and
  OST's two tools, a serial port named in a file of `/etc`;
- under qemu-user (with `ci/qemu-exec-preload.c`, the exec of an image's program being another
  qemu), on `rootfs.ext4` extracted: `ostserver` answering a `DU` with both modules, each in its
  worker, and the five states played shortened by `cyclops-ostlite-bench play` — the very program that
  plays them on the card, built for the build machine — with the solver's frames right and exposures
  counted in (e);
- under qemu-user too, apart from the states, which never start it, **the solver's process**:
  `cyclops-ostlite-bench solver` (`src/ostlite/solver.rs`) starts OST again, its log at the debug
  level, and runs focus's loop with each frame measured by its stars (`usesharpness` off), each a
  `findStars()`: the build fails unless focus's worker launches `ostsolverhost` — read by the
  report's own reader, named `ostsolverhost`, a descendant of `ostserver` — unless OST takes an
  answer of it, and unless OST's stop leaves none alive. The answer is read on OST's side: focus's
  `focpos`, which moves only on a frame measured by its stars, or focus's warning on a frame
  without any (`Focus loop - no stars found this frame`: the simulator's camera has no catalogue
  here) — but not the warning that follows a request which failed without an answer, a crash, a
  timeout, a protocol mismatch, which `solver request failed` precedes in the debug log.

`BUILD-INFO.txt` gives the commit, the head and the count of the series, Buildroot, the versions, the
root filesystem's use, the sizes of Qt, INDI, OST (`ostsolverhost` and StellarSolver included),
OpenCV, the front and the camera's stack, and the line of the solver's process under qemu.

## On the card: flash, power, wait, fetch

1. **Get the artifact** `cyclops-ostlite-zero2w` of a run of `image-ostlite` and **flash**
   `cyclops-ostlite-zero2w.img.xz` on a card of 2 GB or more (Raspberry Pi Imager, *Use custom*; or
   `xz -dc cyclops-ostlite-zero2w.img.xz | sudo dd of=/dev/sdX bs=4M conv=fsync status=progress`). The IMX296 on
   its connector if it is at hand (else the frames are synthetic, the page says so); the mount may stay
   wired, nothing here touches the UART of GPIO 14/15.
2. **Power it**, and wait: about 15 minutes. <http://cyclops-ostlite.local/> shows the progress, then the
   report; `complete` in the run's status when it is done. A second run: over ssh,
   `/etc/init.d/S95cyclops-ostlite-run again`.
3. **Fetch**: `curl -s http://cyclops-ostlite.local/ > ostlite-run.txt` and
   `curl -s http://cyclops-ostlite.local/results.json > ostlite-run.json`; `/runs` lists the runs,
   `/runs/<n>/report.txt`, `/runs/<n>/results.json`, `/runs/<n>/solve-with-ost.txt`,
   `/runs/<n>/ostserver-states.log`. Report them with the workflow run the image came from, the
   power supply, and whether the camera answered.

If the page never answers: the HDMI console (`root`, no password), `cat /var/log/messages` (tags
`cyclops-ostlite`, `cyclops-ostlite-run`); the runs are on the root partition, `/var/lib/cyclops-ostlite/`.

## Time the front's load by hand

`cyclops-ostlite-bench serve` serves OST's front on port 8080, files as they are, nothing compressed.
To time the page's load from a phone or an iPad, once the states are played (the run is `complete`,
or during its state (c)):

1. Note the card's address (`cyclops-ostlite.local` or `ping` it from the same wifi).
2. Start OST for good if the run is over (`/etc/init.d/S95cyclops-ostlite-run again` starts a run;
   its states (b) to (e) keep OST up for about 7 minutes), or open the page during the run, while the
   progress says `state (c)` or later.
3. On the phone or the iPad, private window, nothing cached, stopwatch: open
   `http://cyclops-ostlite.local:8080/`; stop when the sky is drawn (the planetarium) and the module names
   show. Three times, cache emptied, then in the state the run is in. Report the page's address, the
   device and its browser, the three times, the state of the run.

## What the measurement proves, and what it does not

It will give, on the Zero 2 W, for this image (series head and tree in the report's build lines): what
OST and its two workers take (PSS, anonymous, RSS, threads) with no client, with a client, beside the
camera and the solver, and with exposures in `focus`; what is left (`MemAvailable`, CMA); the CPU and
the load; how long a cold start takes to answer; and whether the solver slows beside OST, on the
frames of the state (d).

It will not say what the states do not play: a real mount, a real focuser, a night, OST's other
modules, the product's liaison and supervisor, a long session — only windows of a minute. It says
nothing of systemd or a read-only root (plan's phase P1), and what the Qt or INDI build Buildroot
gives may differ from OST's own packages (2.2.4 of INDI on OST's CI, 2.2.5 here). The numbers under
qemu in `BUILD-INFO.txt` are only that the states run: the times and memory are the card's.

## What was played for #618

On the series of this head: OST at `2579a243`, the **110 patches** of `index.txt` (L13 rewritten by
#615), tree `9c539eedc…`. #618 builds and installs `ostsolverhost`, rules the links and proves the
solver's process under qemu; the states (a) to (e) do not change.

**Trial run 6024** (the workflow's steps, trial `trial-618-ostlite`, on the commit `cb2c0af` of this
branch, whose files the delivered head keeps but for the trial and this section; the job green,
`build-image.sh ostlite` to its end): Buildroot's make 2061 s, the whole script 2414 s, on the
runner's downloads and ccache; the artifact `cyclops-ostlite-zero2w.img.xz`, 65.7 MB (65 671 572
bytes), and its `BUILD-INFO.txt`. The root filesystem uses **200 MiB of 1 024** (Qt 33.7 MB, OST
4.9 — `ostserver`, `ost-worker`, `ostsolverhost`, the `libost*.so`, StellarSolver; 4.4 at #523,
without `ostsolverhost` —, OpenCV core and imgproc 5.3, INDI 4.1, the front 11.5, the camera's
stack 15.7). Versions: Qt 6.11.1, INDI 2.2.5, OpenCV 4.13.0, libcamera v0.7.2+rpt20261009.

- Every check of `ci/image-ostlite.sh` and of the camera's stack passed on this build, the new ones
  included: `ostsolverhost` in `/usr/bin`, aarch64, its libraries in the image; the rule of the
  links, ostsolverhost alone with StellarSolver in its `NEEDED`. That the rule bites was played by
  hand, on a tree of the build machine's ELFs whose `NEEDED` say what they link (the delivering
  commit's message gives the script): `ost-worker` linking StellarSolver, `libostfocus.so` linking
  it, `ostsolverhost` not linking it, each failing the check with its message; the clean tree
  passing it.
- **Under qemu-user**, the states (a) to (e) as at #523: a `DU` with both modules 1637 ms after a
  cold launch, each module in its worker, the solver's frames right, exposures counted in (e).
- **Then, apart from the states, the solver's process**: focus's worker launched `ostsolverhost`
  2 times, each a descendant of `ostserver`, read as `ostsolverhost` by the report's reader (PSS
  9783 kB, RSS 19 516 kB under qemu); OST took its answer, read in OST's log: `[WARNING] [Focus]
  Focus loop - no stars found this frame, skipping` (the simulator's frame has no star here), with
  no request failed before it; OST's stop ended it (1 alive at the stop, none after). The times and
  memory are the build machine's under qemu, not the card's.

Not played: the card, by construction of the ticket; the image is to be flashed by the human.

## What was played for #523

On the series of this head: OST at `869b878`, the **103 patches** of `index.txt` (L14 and L15
included since #499's trial), tree `170dc146c…`. #523 takes #499's work again on the `main` of
2026-11-10 and plays its trials again; the image, its checks and its program are #499's.

**Trial run 4755** (the workflow's steps, trial `trial-523-ostlite`, on the commit `9a5c5dd` of
this branch, whose files the delivered head keeps but for the trials and this section; the job
green, `build-image.sh ostlite` to its end): Buildroot's make 1801 s, the whole script 2083 s, on the
runner's downloads and ccache; the artifact `cyclops-ostlite-zero2w.img.xz`, 65.5 MB (65 490 600
bytes), 1.03 GiB uncompressed, and its `BUILD-INFO.txt`. The root filesystem uses **200 MiB of
1 024** (Qt 33.7 MB, OST with StellarSolver 4.4, OpenCV core and imgproc 5.3, INDI 4.1, the front
11.4, the camera's stack 15.7 — the estimate of the plan was 130 to 205 MB). Versions: Qt 6.11.1,
INDI 2.2.5, OpenCV 4.13.0, libcamera v0.7.2+rpt20261009.

- `ci/ost-tree.sh`, in the build: `BUILD-INFO.txt` gives OST at `869b878`, 103 patches, the head
  `4cec9c5…` (dated by the build) and its tree `170dc146c5064f80eb312176721429c45e810040`.
- **A patch taken out of the index changes the head** (trial run 4753, `trial-523-series`, its
  only job on the runner, same commit): the series applied twice, the second time with `L6.7`
  removed from the index and its file: tree `170dc146c…` → `044872b4a…`, 103 patches → 102, the
  heads differ.
- Every check of `ci/image-ostlite.sh` and of the camera's stack passed on this build (what the
  image must not carry, what it must, the mount untouched: UART none on GPIO 14/15, no serial
  console); the image's `cyclops-solve` under `qemu-aarch64 -cpu cortex-a53` solved its 6 frames
  right. That each check bites was played on #499's build ([below](#what-was-played-for-499-on-an-earlier-series));
  the checks have not changed since.
- **Under qemu-user**, on `rootfs.ext4` extracted: `ostserver`'s port listening 209 ms after the
  launch, a `DU` with both modules answered 1112 ms after it (cold page cache), each module in its
  worker (`ost-worker:Navigator`, `ost-worker:Focus`); then the states (a) to (e), shortened to
  windows of 20 s after 5 s to settle, by `cyclops-ostlite-bench play`, with `indiserver` and the
  simulators running: a `DU` round trip of 84, 51 and 60 ms in (c), (d) and (e); the solver on the
  synthetic frames, without OST 19 frames, median 155 ms, all right, in (d) 25 frames, median
  154 ms, none wrong; 32 exposures counted by `focus` in (e). The times and the memory of that run
  are the build machine's under qemu, not the card's.

How a window counts the solver: the frames *fed* during the window, and the answers that came
during it; an answer to a frame fed just before the window opens falls in it, and one to the
last frame fed may fall after it closes, so the two counts can differ by one (in (e) of run
4755: 26 frames fed, 27 answers right).

Not played: the card, by construction of the ticket; the image is to be flashed by the human, the
report and the JSON brought back ([what to report](#on-the-card-flash-power-wait-fetch-1)). The camera's mode
(`--source camera`) is not played either: there is no sensor under qemu.

## What was played for #499, on an earlier series

History: a trial on the series of `main` before L14 and L15, **not the series of the delivered
head** (90 patches, tree `e5538980a…`, where the head's has 103, tree `170dc146c…`). Its sizes were
the same to a hundred kB but the front's (11.3 MB then, 11.4 now).

**Trial run 4575** (the workflow's steps, trial `trial-499-ostlite`, on the commit that is now `7bc26d9` of this branch (the same tree; only the messages changed since); the job
green, `build-image.sh ostlite` to its end): Buildroot's make 2939 s, the whole script 3233 s, on the
runner's downloads and ccache; the artifact `cyclops-ostlite-zero2w.img.xz`, 65 MB, 1.03 GiB
uncompressed, and its `BUILD-INFO.txt`. The root filesystem uses **200 MiB of 1 024** (Qt 33.7 MB, OST
with StellarSolver 4.4, OpenCV core and imgproc 5.3, INDI 4.1, the front 11.3, the camera's stack
15.7 — the estimate of the plan was 130 to 205 MB).

- `ci/ost-tree.sh`, in the build: OST at `869b878`, the 90 patches of `index.txt`, tree
  `e5538980a…` (`BUILD-INFO.txt` names the commit of the head, dated by the build, and the tree).
- **A patch taken out of the index changes the head** (trial run 4557, its only job on the runner):
  the same script with `L6.7` removed from the index and its file: the commit and the tree of the head differ (tree
  `e5538980a…` → `928463964…`, 90 patches → 89).
- Every check of `ci/image-ostlite.sh` and of the camera's stack passed; **each one that says what
  the image must not carry bites**: played by hand, on a copy of the image's tree, one violation at
  a time (a `libostguider.so`, a `libopencv_dnn.so`, `stars.hip.json`, an astrometry.net index, a
  `debian/`, a liaison, an LX200 driver, its library, a serial port named in `/etc`, zeroconf's service
  in `ostserver`, a second database) or an absence (`ost-worker`, the focuser's simulator,
  the database, the front), each failing the check with its message; the check clean reaches its end.
- **Under qemu-user**, on `rootfs.ext4` extracted, the image's `ostserver` (Qt 6.11.1 from Buildroot, no
  host library): port 9624 listening 0.2 s after the launch, a `DU` with both modules at 1.6 s,
  each in its worker (`--module-worker-name=` on `ost-worker:Navigator` and `ost-worker:Focus`); then the
  states (a) to (e), shortened to windows of 20 s, by `cyclops-ostlite-bench play`, with `indiserver` and
  the simulators running: the solver's frames right, exposures counted by `focus` (the sharpness
  metric on). Three things made it run: ostserver finds `indiserver`, `pgrep`, `rm`, `mkfifo` and
  `ost-worker` by a `PATH` of the extracted root's directories (Qt's lookup is a `statx` qemu does not redirect); the
  proof's `ci/qemu-exec-preload.c` gained `execl`, `execlp`, `execle` (indiserver's `execlp` of a driver)
  and `__interceptor_vfork` (qemu-user refuses Qt's vfork; QProcess then uses `fork()`, as under ASan).
  The times of that run are the build machine's, not the card's.

Not played: the card, by construction of this ticket; the image is to be flashed by the human, the
report and the JSON brought back ([what to report](#on-the-card-flash-power-wait-fetch-1)). The camera's mode
(`--source camera`) is not played either: there is no sensor under qemu.

## Its limits

- **Not the product**: OST on INDI's simulators, no liaison, no driver of the mount, no read-only
  root: the choices the plan leaves for phases P1 to P3.
- **The clock**: no NTP here; `date -s` over ssh if a human opens the planetarium for long.
- **The front on port 8080 has no keep-alive and no compression**: closer to a worst case than an
  nginx would be, and measured on the card; the procedure says what to report, not a budget.
- **The sensor on a desk has no stars**: see above; `--source synthetic` compares the solver alone.
- **A new run is a new `/var/lib/cyclops-ostlite/runs/<n>/`**, kept on the card; nothing cleans them, the root
  filesystem keeps 256 MiB free for many runs.
- **Under qemu-user** the states are played on the build machine's CPU and memory: they prove the
  order, the protocol and the files, never a number.
