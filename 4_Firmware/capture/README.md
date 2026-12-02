# cyclops-capture

**Date** : 2026-10-11
**Dernière révision** : 2026-10-17 (the trial on the camera image, #79; on the product image, #101; on the hand controller's image, `cyclops-shc`, the trial E-0, #124; the ISP at boot and the packed formats, after the first try on the card, #145; the live camera view stopped for the trial, #151)
**Statut** : actif — built and checked in CI and in the images' builds; tried once on a Pi with the IMX296 (#145), where it stopped on the pixel format, since corrected: the trial is still to be played
**Référencé par** : `CLAUDE.md`, `4_Firmware/README.md`, `4_Firmware/image/README.md`

Captures raw frames from the camera through
[libcamera-rs](https://github.com/lit-robotics/libcamera-rs), with a requested **exposure**,
**analogue gain** and **sensor mode**, and writes each frame to disk with its **sensor timestamp**
and the exposure, gain and mode **libcamera reports it applied** — not the values asked for.

Two sensors are known: a **monochrome Sony IMX296**, InnoMaker's board, the one Cyclops is to use;
and the **Sony IMX477** of the Raspberry Pi HQ camera, colour, still supported because it is easy
to find. The program **detects** which one is connected from what libcamera reports, and resolves
its modes and its tolerances for it.

It is the first piece of Cyclops's capture, and the trial of the one risk of writing Cyclops in
Rust: reaching the camera through a binding that calls itself experimental.

- [How it works](#how-it-works) — what libcamera-rs and the Pi's libcamera are asked, and where
  that is established in their code.
- [Build](#build) — the binary for the Pi, and how to rebuild it.
- [Trial on the Pi](#trial-on-the-pi) — the procedure for the person with the hardware, and what
  to report.
- [`FORMAT.md`](FORMAT.md) — the `.cyraw` frame file, and how to read it on a PC.

## Command line

```
cyclops-capture capture --mode <full|bin2x2|WxH:BITS> --exposure-us <US> --gain <GAIN> [--frames <N>] [--out <DIR>]
cyclops-capture modes
cyclops-capture help
```

- `full` and `bin2x2` name the connected sensor's modes. They are resolved once the camera is
  open, from its model as libcamera reports it (`properties::Model`), before it is configured:

  | Sensor (libcamera model) | `full` | `bin2x2` | Source |
  |---|---|---|---|
  | `imx477` | 4056×3040, 12 bits, binning 1×1 | 2028×1520, 12 bits, binning 2×2 | `drivers/media/i2c/imx477.c`, `supported_modes[]` |
  | `imx296` | 1456×1088, 10 bits, binning 1×1: its only mode | refused: the driver offers no binned mode | `drivers/media/i2c/imx296.c`, `imx296_enum_frame_size` |
  | any other | refused | refused | — |

  A refused alias stops the program with the reason (`error: camera imx296: the IMX296 has no 2x2
  binned mode…`, exit status 1) before anything is captured. Any sensor mode can be asked as
  `WIDTHxHEIGHT:BITS`, on any sensor; `modes` lists those libcamera offers.
- `--frames` defaults to 3, at most 100. Files go to `--out` (default: the current directory) and
  are never overwritten.
- After writing each frame, the program reads the file back, checks it holds exactly what was
  written, and compares what was applied to what was asked: `MATCH`, or one `MISMATCH` line per
  difference.
- Exit status: 0 every frame matches, 1 error, 2 bad command line, 3 frames written but at least
  one does not match.

A frame matches when the applied mode is the requested one (size and bit depth), the binning is the
one `full` (1×1) or `bin2x2` (2×2) implies, and the exposure and the analogue gain are within the
**tolerances of the detected sensor**: the sensor exposes whole lines, and applies a gain code,
truncated, so each rounds in its own way. They come from the sensor's helper in libcamera's
Raspberry Pi IPA (`src/ipa/rpi/cam_helper/cam_helper_<sensor>.cpp`); the reasons, line by line,
are in `src/settings.rs`:

| Sensor | Exposure | Analogue gain | Frame duration margin |
|---|---|---|---|
| IMX477 | 100 µs or 1 % (a line lasts at most 78 µs) | 2.5 % (one gain code, at most 2.2 %) | 10 ms (22 lines) |
| IMX296 | 20 µs or 1 % (a line lasts 14.8 µs) | 1.5 % (one gain code, 1.15 %) | 1 ms (4 lines, 59 µs) |
| any other | the IMX477's, the widest known: not derived from the sensor | | |

The program prints them, with the sensor, before the first frame.

## How it works

Read in the source of the crate `libcamera` 0.7.0 and of libcamera `v0.7.2+rpt20260817` (the
Raspberry Pi fork, tag of the version Raspberry Pi OS trixie ships), before writing the program:

| What | How | Where it is established |
|---|---|---|
| The sensor | the camera's `properties::Model`: `imx477`, `imx296` | libcamera takes it from the kernel driver's entity name; the monochrome and colour IMX296 share it — only the tuning file the pipeline loads gets a `_mono` suffix (`pipeline/rpi/common/pipeline_base.cpp`, `CameraData::loadIPA`). The IMX296 driver detects the monochrome sensor itself, from its `IMX296_SENSOR_INFO` register (`imx296.c`, `imx296_identify_model`) |
| Raw frames | a stream of role `StreamRole::Raw`: Unicam's output, before the ISP. Bayer on the IMX477 (`SRGGB12_CSI2P`); monochrome on the IMX296 mono, `R10_CSI2P`: its bus format is `MEDIA_BUS_FMT_Y10_1X10`, which libcamera reads as `BayerFormat::MONO`, 10 bits (`bayer_format.cpp`), packed CSI-2 like the Bayer formats | crate `src/stream.rs:17`; libcamera `pipeline/rpi/common/pipeline_base.cpp:409-416` (raw role, CSI-2 packed), `pipeline/rpi/vc4/vc4.cpp:465-497` (the raw stream takes the sensor format's size and bit depth) |
| The requested mode | a `SensorConfiguration` (output size, bit depth) set on the camera configuration | crate `src/camera.rs:106-126`, `:262`; libcamera `pipeline_base.cpp:211-214` (it chooses the sensor format), `:231-240` (`Invalid` unless a sensor mode matches it exactly: never a silent neighbour), `:529-531` (applied to the sensor) |
| The applied mode | read back after configuration: the raw stream's size and pixel format, and the camera property `ScalerCropMaximum` | libcamera `pipeline_base.cpp:557-563`: the pipeline sets `ScalerCropMaximum` to the sensor's analogue crop for the configured mode. Binning = crop ÷ output size |
| Timestamp, exposure, gain of each frame | `Request::metadata()` of the completed request: `SensorTimestamp`, `ExposureTime`, `AnalogueGain` | crate `src/request.rs:150`; libcamera `vc4/vc4.cpp:833` (timestamp of the frame), `src/ipa/rpi/common/ipa_base.cpp:1579-1581` (exposure and gain the sensor was programmed with for that frame) |

Exposure and gain are set manually from the first frame (`ExposureTimeMode` and
`AnalogueGainMode` to `Manual`, passed to `start()`). `FrameDurationLimits` goes from the exposure
to the exposure plus the sensor's margin (10 ms on the IMX477, 1 ms on the IMX296): the IPA needs a
frame some lines longer than the exposure (`frameIntegrationDiff`: 22 lines on the IMX477, 4 on
the IMX296), and would otherwise shorten the exposure to fit
(`src/ipa/rpi/cam_helper/cam_helper.cpp`, `CamHelper::getBlanking`).

The only code that touches libcamera is `src/camera.rs`, in the binary, behind the `camera`
feature. The rest — command line, frame file, interpretation of what libcamera reports — is the
library, tested on PC (`tests/`).

## Build

**On the card, the binary is the image's**: `cyclops-capture`, built by the image's build against
the image's own libcamera, is in its `/usr/bin` — in the hand controller's image, which the trial
runs on ([Trial on the Pi](#trial-on-the-pi); `4_Firmware/image/README.md`, "The hand controller's
image"), as in the product image, whose camera's stack it carries, the same. The build described below,
against Raspberry Pi OS's libcamera, is what `CI / pi-camera` compiles — clippy included — on every
change: it proves the code compiles against the Pi's libcamera package; its artefact is not what
the trial runs.

The binary is built for **Raspberry Pi OS Lite (64-bit), Debian 13 "trixie"** — tested image
`2026-10-06-raspios-trixie-arm64-lite.img.xz` (SHA-256
`483db18a48da399b5b7022ffae9a07bc6d99daab30e593aedac09b69ff422843`). It links against that system's
libcamera, `libcamera.so.0.7`.

**From CI.** Each run of the `CI / pi-camera` job publishes the artefact `cyclops-pi`: the
binary, the plate-solving program `cyclops-solve` built with it (`4_Firmware/solve/README.md`), and
`BUILD-INFO.txt` (commit, rustc, the compiler and linker, the libcamera version built against and
its packages with their URL and SHA-256, the versions of the sysroot's libc and libpisp, what each
binary needs at run time and its SHA-256).
Take it from the run of the commit to test, on the forge's page of that run.

**How it is built.** A cross build, on the CI's template (`scripts/ci/README.md`, section 4.1,
« Une cible », and section 4.11), whose recipes pose every tool once and read it again from the
runner's cache:

- the Rust toolchain of `rust-toolchain.toml`, 1.99.0, with the `rust-std` of its `targets`,
  `aarch64-unknown-linux-gnu`, each component checked against `4_Firmware/sommes-ci`; the crates
  of `Cargo.lock` (`scripts/ci/recettes/rust.sh`);
- the host's clang-18, lld-18, llvm-18, libclang (bindgen), pkg-config and qemu-user, from
  `4_Firmware/pi/hote/paquets-ci` (`scripts/ci/recettes/apt.sh`);
- the sysroot of Raspberry Pi OS trixie arm64, `4_Firmware/pi/sysroot-ci`
  (`scripts/ci/recettes/sysroot.sh`): Debian trixie and archive.raspberrypi.com, each signed by
  its key, a file of `4_Firmware/pi/` (Debian's trixie keyring; Raspberry Pi's key, taken from its
  `raspberrypi-archive-keyring` package, pinned by SHA-256); `libcamera-dev` at exactly
  `0.7.2+rpt20261009-1`, the version Raspberry Pi OS trixie published. archive.raspberrypi.com's
  index has moved on to 0.8.0, so the declaration takes `libcamera-dev`, `libcamera0.7` and
  `libcamera-ipa` from the archive's pool, which still serves them, each checked against the
  SHA-256 it writes before anything reads it; their other dependencies (`libpisp1`,
  `libtensorflow-lite2.20.0`, the libc of Raspberry Pi's rebuild, Debian's packages) come from the
  repositories. The headers of that libcamera are C++20 (`std::span`) and no longer declare two
  properties, which the published libcamera-rs 0.7.0 does not build against: the build takes
  patched copies of `libcamera` and `libcamera-sys` from `4_Firmware/vendor/` (`vendor/README.md`).

Then `ci/build-pi.sh`, which installs nothing (a tool missing: it stops with 75), sets the cross
build on those tools (`4_Firmware/pi/env-croisee.sh`: cargo links through clang and lld on the
sysroot, the `cc` crate and bindgen compile and read libcamera's C++ for aarch64, pkg-config reads
the sysroot) and:

- checks that the sysroot carries the three libcamera packages at the version `pi/sysroot-ci`
  declares, and that pkg-config reports it;
- runs clippy, warnings as errors, on all the code including the camera code, for the Pi target;
- builds the release binaries, checks they are aarch64, that `cyclops-capture` links
  `libcamera.so.0.7`, and that each starts under `qemu-aarch64` against the sysroot (its usage:
  the dynamic loader found every library it needs there).

**By hand**, on any amd64 machine with Docker, from a clone of this repository: the same recipes,
outside a job, in the order of the job's steps (each writes what it poses into the two files a job
would read, and `pose` reads them before the next one, as the runner does between two steps), then
the same script, in the image of the CI job:

```
docker run --rm -v "$PWD":/src -w /src catthehacker/ubuntu:act-latest bash -c 'set -e
  export GITHUB_PATH=/tmp/pi-path GITHUB_ENV=/tmp/pi-env; : >"$GITHUB_PATH"; : >"$GITHUB_ENV"; p0="$PATH"
  pose() { bash "scripts/ci/recettes/$1.sh" "${@:2}"; PATH="$(tac "$GITHUB_PATH" | paste -sd:):$p0"; set -a; . "$GITHUB_ENV"; set +a; }
  pose rust rust 4_Firmware; pose rust rust-deps 4_Firmware
  pose apt apt 4_Firmware/pi/hote; pose sysroot sysroot 4_Firmware/pi
  bash 4_Firmware/ci/build-pi.sh'
```

Without the runner's cache (`LCARS_CI_CACHE_DIR`), each recipe prepares its entry in `/tmp` and
says so: everything is downloaded again at each run. The binaries (`cyclops-capture`, and
`cyclops-solve`) and `BUILD-INFO.txt` land in `4_Firmware/target/pi/`.

What is pinned: the Rust toolchain, every crate (`Cargo.lock`; `libcamera` and `libcamera-sys`
are the published crates plus a patch each, checked by `ci/vendor-check.sh`), the libcamera
packages, the two keys. What is resolved once per content of `pi/sysroot-ci` and then kept: the
sysroot's other packages (the libc, `libpisp1`, `libtensorflow-lite2.20.0`), as the repositories
served them then; its `revision` line resolves them again. What is not pinned: the host's
compiler, as Ubuntu serves it to the image. The build is reproducible in what defines the program,
not bit for bit; `BUILD-INFO.txt` records what was used. A resolution breaks in one of two ways:
the archive's pool removes a libcamera package (the sysroot recipe stops on its download, naming
the file), or the repositories stop serving a dependency (apt's error). Either way, move to
another version on purpose in `pi/sysroot-ci`.

## Trial on the Pi

What the trial must show, **for the connected sensor, in each of its modes** — the IMX296's one
mode, `full`; the IMX477's two, `full` and `bin2x2`:

1. a raw frame arrives;
2. it carries a sensor timestamp;
3. the exposure, gain and mode applied are the ones asked for.

The IMX296 comes first: it is the sensor Cyclops is to use. The IMX477 procedure is kept for an HQ
camera.

**The trial runs on the project's hand controller's image, `cyclops-shc`, never on a card set up
by hand**: nothing is installed on a card with `apt`. When something must change, the image is
rebuilt and the card flashed again. The hand controller's image (`4_Firmware/image/README.md`,
"The hand controller's image") carries, since #124 (the trial E-0), the camera's stack of the
product image, the same: Raspberry Pi's libcamera at the tag this program is built for
(`v0.7.2+rpt20261009`; Raspberry Pi OS's own image of 2026-10-06 ships an older one), its `cam`
tool, `cyclops-capture` built against it, and it turns the IMX296 on. It also runs TeenAstro's hand
controller on the OLED HAT and the mount's UART, which the trial stops first (below). Not the
product image, `cyclops`: it carries the same stack, but beside OST, which would weigh on the
memory measured, and the next trial (E-2) is to run on this card.

### The card

1. **Build the image** with your public key in the repository's secret `SSH_AUTHORIZED_KEYS`:
   the commands below run over ssh. Run the workflow **`image-shc`** by hand
   (`4_Firmware/image/README.md`, "The hand controller's image"); take its artifact
   **`cyclops-shc-zero2w`**: `cyclops-shc-zero2w.img.xz` and `BUILD-INFO.txt`. Check that
   `BUILD-INFO.txt` says `ssh: on` with your key's fingerprint.
2. **Flash** `cyclops-shc-zero2w.img.xz` on a card of 1 GB or more (Raspberry Pi Imager, *Use
   custom*, no OS customisation; or `xz -dc … | sudo dd of=/dev/sdX bs=4M conv=fsync`).
3. **The camera.** The image turns the **InnoMaker IMX296** on: its `config.txt`, on the card's
   first partition (FAT), says

   ```
   camera_auto_detect=0
   dtoverlay=imx296
   ```

   The overlay's driver tells the monochrome sensor from the colour one by itself, from a register
   of the sensor: no parameter says it. `camera_auto_detect=0`: the firmware loads no other camera
   overlay beside this one. (Its other lines, `dtoverlay=disable-bt`, the mount's UART, and
   `dtparam=spi=on`, the HAT's screen: leave them.)
   - **HQ camera (IMX477)**: before booting it, put the card in a PC; on its first partition
     (FAT, readable by any system), open `config.txt` in a text editor, replace the line
     `dtoverlay=imx296` with `dtoverlay=imx477`, save, eject. Leave `camera_auto_detect=0`.
     Back to the IMX296: the other way round.

   Connect the camera to the Zero 2 W's camera connector **before powering up**.
4. **Power the Pi**, wait about a minute (it joins the wifi of the build: 2.4 GHz only), then:

   ```
   ssh root@cyclops-shc.local
   ```

   (If `.local` names do not resolve, the router's lease list gives the address of
   `cyclops-shc`.) Everything below runs on the Pi, as `root` — the image's only user.
5. **Stop the hand controller** (`shc-run` and the program, which free the UART), so that the
   trial has the card's memory and processor to itself, the Pi for the trial alone:

   ```
   /etc/init.d/S35shc stop
   /etc/init.d/S60camview-bench stop      # the live camera view (#151, a bench tool): frees the camera
   ps | grep -E 'shc|camview|/usr/bin/cam' | grep -v grep   # nothing left
   ```

   The HAT and the mount may stay connected: nothing drives them while it is stopped.
   `/etc/init.d/S35shc start` starts it again after the trial (or reboot), and
   `/etc/init.d/S60camview-bench start` the live camera view.

### Check the camera and the system

```
cat /etc/cyclops-shc/build.txt
sha256sum /usr/bin/cyclops-capture    # must equal the `cyclops-capture sha256` line of BUILD-INFO.txt
uname -r
lsmod | grep -e imx -e unicam -e isp
grep -w isp /var/log/messages
dmesg | grep -i -e imx296 -e imx477
cam --list
cam --camera 1 --list-properties
cam --camera 1 --info --stream role=raw
cyclops-capture modes
```

- `build.txt`: the commit, rustc, libcamera `0.7.2+rpt20261009` and the camera line of
  `config.txt` the image was built with (and the hand controller's lines: its delays, the mount's
  port, the HAT).
- `lsmod`: the sensor's driver (`imx296` or `imx477`), unicam (`bcm2835_unicam_legacy`) and the
  SoC's ISP (`bcm2835_isp`, with `bcm2835_mmal_vchiq` and `vc_sm_cma`). libcamera's pipeline for the
  Zero 2 W needs the ISP beside unicam, and nothing but the image's `/etc/init.d/S20isp` loads it at
  boot (#145): `grep -w isp /var/log/messages` should say `bcm2835-isp loaded, /dev/video13
  present`. Without it `cam --list` lists nothing (at `LIBCAMERA_LOG_LEVELS='RPI:DEBUG'`:
  `Unable to acquire ISP instance`); a line `modprobe bcm2835-isp failed: …` or `… missing after
  5 s` says why. Do not load it by hand: report it.
- `cam --list` should list one camera; `--list-properties` its `Model`, `imx296` or `imx477`;
  `--info --stream role=raw` the raw formats and sizes its pipeline offers — the sensor's modes:
  - **IMX296**: a single size, 1456x1088, in a monochrome 10-bit format (`R10_CSI2P`). A Bayer
    format (`SRGGB10_CSI2P`) would mean a colour IMX296. `dmesg` should say `found IMX296LL` —
    `LL` is the monochrome sensor, `LQ` the colour one;
  - **IMX477**: `SRGGB12_CSI2P` among others, with `4056x3040` and `2028x1520` among its sizes;
    `dmesg` has nothing on `imx296`.
- `cyclops-capture modes`: the same modes, as this program sees them.

libcamera logs on stderr; `export LIBCAMERA_LOG_LEVELS='*:WARN'` quiets it.

### Captures

**IMX296** — one mode, two settings, and the binned mode it does not have:

```
mkdir -p /root/trial
cyclops-capture capture --mode full   --exposure-us 100000  --gain 2 --out /root/trial; echo "exit $?"
cyclops-capture capture --mode full   --exposure-us 1000000 --gain 8 --out /root/trial; echo "exit $?"
cyclops-capture capture --mode bin2x2 --exposure-us 100000  --gain 2 --out /root/trial; echo "exit $?"
ls -l /root/trial
```

**IMX477** — two modes, two settings each:

```
mkdir -p /root/trial
cyclops-capture capture --mode full   --exposure-us 100000  --gain 2 --out /root/trial; echo "exit $?"
cyclops-capture capture --mode bin2x2 --exposure-us 100000  --gain 2 --out /root/trial; echo "exit $?"
cyclops-capture capture --mode full   --exposure-us 1000000 --gain 8 --out /root/trial; echo "exit $?"
cyclops-capture capture --mode bin2x2 --exposure-us 1000000 --gain 8 --out /root/trial; echo "exit $?"
ls -l /root/trial
```

Two settings per mode, so that values the camera would apply by default cannot pass for applied
requests. The lens cap may stay on: the trial is about the settings, not the picture. The frames
stay on the card (`/root/trial`, about 2 MB a frame on the IMX296, 18 MB in the IMX477's
`full`); the plate-solving measurement on the Pi reads them (`4_Firmware/solve/README.md`, "On the
Pi").

### What to observe

For each capture of the **IMX296**:

- a `sensor` line: `sensor imx296: mode 1456x1088:10 asked as full; tolerances exposure 20 µs or
  1 %, gain 1.5 %, frame duration margin 1000 µs`;
- a `configured:` line: `R10_CSI2P 1456x1088 stride … mode 1456x1088:10, crop 0,0,1456x1088,
  binning 1x1`. The crop is expected to be the whole array, the driver's default crop: to be
  confirmed here;
- three `frame N:` lines, each with a non-zero `timestamp` that grows from frame to frame, a
  `sequence` that grows by 1 (a larger step means dropped frames), the applied exposure and gain
  next to the asked ones — the exposure up to 15 µs short (one line), the gain up to 1.2 % short
  (one gain code): about 99 999 µs and 1.995 for the first command, 999 999 µs and 7.943 for the
  second, if the IPA does what its source says — then `MATCH`, then
  `written …1456x1088-10bit-….cyraw`;
- `exit 0`;
- and for the third command, no capture: `error: camera imx296: the IMX296 has no 2x2 binned
  mode: its driver offers one mode, 1456x1088:10 (`--mode full`)`, then `exit 1`.

For each capture of the **IMX477**:

- a `sensor` line: `sensor imx477: mode … asked as …; tolerances exposure 100 µs or 1 %, gain
  2.5 %, frame duration margin 10000 µs`;
- a `configured:` line, showing `SRGGB12_CSI2P 4056x3040 … mode 4056x3040:12 … binning 1x1` for
  `full`, and `… 2028x1520 … mode 2028x1520:12 … binning 2x2` for `bin2x2`;
- three `frame N:` lines, as above, then `MATCH`, then `written …`;
- `exit 0`.

The trial succeeds when every command ends that way.

### What to report

Copy back, as text — from the ssh session, or with `scp root@cyclops-shc.local:<file> .`:

1. the run number of the workflow `image-shc` the card was flashed from, and the output of
   every command of *Check the camera and the system*; for the IMX477, that `config.txt` was
   changed as above; whether the hand controller was stopped first;
2. the whole output (stdout and stderr) of each capture, with its `exit` line;
3. `ls -l /root/trial`, and the header of one file per mode: `head -c 800 <file>` (it is text,
   then the data starts);
4. anything else: an error line, a `MISMATCH`, a timeout, a crash. If a capture fails, also
   `dmesg | grep -i -e imx296 -e imx477 -e unicam -e cma | tail -20` (a full-resolution IMX477
   raw buffer weighs about 18 MB, and the Zero 2 W has little memory to lend the camera). If no
   camera is listed at all: the whole of `dmesg | grep -i -e imx -e unicam -e isp`, `lsmod`,
   `grep -w isp /var/log/messages`, and the
   uncommented lines of `config.txt` — on the Pi, `mount /dev/mmcblk0p1 /mnt && grep -v -e '^#'
   -e '^$' /mnt/config.txt; umount /mnt`.

If only the first frame of a run shows a `MISMATCH` and the next ones `MATCH`, report it as it is:
it measures how long the settings take to apply, which the next capture code needs to know.

## Limits

- The program has run on a Pi once (#145) and stopped before its first frame, on the pixel format
  (below, corrected since): everything above is established from the source code of
  libcamera-rs and libcamera, and from compiling against the Pi's libcamera. The trial on the Pi is
  what turns it into a fact.
- It is built against patched copies of libcamera-rs (`4_Firmware/vendor/`): C++20 and two
  properties less, for the Pi's `0.7.2+rpt20261009-1`. That they compile is proven by
  `CI / pi-camera`, and against the images' libcamera (the same tag, built from its source; the
  product image's and the hand controller's image's) by their builds; that they behave as the published crates did is read from the headers, and
  is part of what the trial on the Pi confirms (`vendor/README.md`). The same patch corrects the
  crate's table of pixel formats (#145), which the card found wrong: as published it described
  `R10_CSI2P` under the key of `R10`, and the program stopped on `no description of pixel format
  R10_CSI2P`. The corrected table is checked against libcamera's own on the PC
  (`capture/tests/pixel_format_table.rs`); the program reads only the depth from it.
- The applied mode is what libcamera reports (raw stream format, analogue crop), not a reading of
  the sensor's registers. The applied exposure and gain are those the Raspberry Pi IPA reports
  having programmed for the frame.
- It takes the first camera libcamera lists — the Zero 2 W has one camera connector.
- The IMX296 has been plugged in once, on the hand controller's image (#145, by ssh): the kernel
  found `IMX296LL`, and `cam --list`, the ISP loaded, listed it in `1456x1088-R10_CSI2P`. Its
  crop, its tolerances and the rest of the trial come still from the source of its kernel driver (branch
  `rpi-6.18.y`), of libcamera `v0.7.2+rpt20260817` and of its overlay. The trial is what confirms
  them.
- **The kernel the trial runs is not the one the IMX296 support was read in.** The hand
  controller's image, like the product image, keeps the kernel common to the project's images, the one Buildroot 2026.08 pins for the
  board: Raspberry Pi's Linux **6.12.61** (`raspberrypi/linux` at `21b41014`). The support was
  written from the driver of branch `rpi-6.18.y`. Read side by side (2026-10-16), the two
  `drivers/media/i2c/imx296.c` have the same single mode, the same refusal of the binned size
  (`imx296_enum_frame_size`), the same monochrome detection (`IMX296_SENSOR_INFO`) and the same
  `MEDIA_BUS_FMT_Y10_1X10` format; 6.18 adds a strobe output (`tout_width`, `tout_delay` module
  parameters, off by default), writes one fixed bit of a pulse register that 6.12 leaves alone,
  and gets its clock through another helper. That is a reading, not a trial: the trial says
  whether the difference counts, and the kernel does not change before a problem is seen. The
  overlay, `imx296.dtbo`, is the Raspberry Pi firmware's that Buildroot pins, not this kernel's.
- The sensor is recognised by libcamera's model name, `imx477` or `imx296`, exactly. Any other name
  is an unknown sensor: explicit modes only, and the IMX477's tolerances, which say nothing of how
  that sensor rounds.
