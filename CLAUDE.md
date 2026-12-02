# Cyclops

Cyclops is the finder and the closed-loop guiding of a telescope on a TeenAstro mount: it solves
the sky through its own camera, presents itself to the apps as an LX200 mount, and is the only
driver of the mount's board. What the product is meant to do is the showcase's: `README.md` and
`9_Assets/zurp.yml`. The contracts are in `7_Docs/`, each named in a sentence by
`7_Docs/README.md`: with the mount, `contrat-teenastro.md` (its § 0 says whom it binds) and its
companion `degradation-sync-teenastro.md`; between Cyclops's processes, `contrat-socket-liaison.md`,
`contrat-superviseur.md`, `contrat-camera-solveur.md`, `contrat-conduite.md`, `contrat-fiche.md`,
`contrat-enregistrement.md`.

Each component is described by its README, and nowhere else — this file does not repeat them:

- `4_Firmware/capture/`, `cyclops-capture`: captures raw frames from the camera through libcamera — `capture/README.md`.
- `4_Firmware/solve/`, `cyclops-solve`: one image or `.cyraw` frame in, a valid solution or a typed failure out — `solve/README.md`.
- `4_Firmware/stardb/`, `cyclops-stardb`: generates the plate-solving databases from a pinned star catalogue (host tool) — `stardb/README.md`.
- `4_Firmware/corpus/`: judges `cyclops-solve` on real-sky images against astrometry.net, job `CI / corpus` — `corpus/README.md`.
- `4_Firmware/fake-mount/`: the fake mount of the host suites, the TeenAstro board's own firmware on the host — `fake-mount/README.md`.
- `4_Firmware/liaison/`, `cyclops-liaison`: the liaison, the only process on the mount's line — `liaison/README.md`, `7_Docs/contrat-socket-liaison.md`.
- `4_Firmware/messages/`, `cyclops-messages`: the common crate of the messages of Cyclops's processes — `messages/README.md`.
- `4_Firmware/supervisor/`, `cyclops-supervisor`: starts Cyclops's processes, kills the frozen, restarts the dead — `supervisor/README.md`, `7_Docs/contrat-superviseur.md`.
- `4_Firmware/collector/`, `cyclops-collector`: the record of the liaison's socket — `collector/README.md`.
- `4_Firmware/record/`, `cyclops-record`: the session record — `record/README.md`.
- `4_Firmware/lx200/`, `cyclops-lx200`: the LX200 server of the apps, and the TCP spy — `lx200/README.md`.
- `4_Firmware/shc_cyclops_teenastro/`: TeenAstro's hand controller, compiled for Linux, on the OLED HAT — `shc_cyclops_teenastro/README.md`.
- The bricks of the core (ring 0), each in its README: `actuator/`, `centroid/`, `distortion/`, `estim/`, `exposure/`, `fusion/`, `law/`, `pec/`, `register/`, `stats/`.
- `4_Firmware/skysim/`: a proof tool of the host bench, never in the product — `skysim/README.md`.
- `4_Firmware/camview-bench/`: the live camera view, a throwaway bench tool — `camview-bench/README.md`.
- `4_Firmware/image/`: the Buildroot images for the Pi Zero 2 W, and `bench/`, the programs they measure with — `image/README.md`.
- `4_Firmware/vendor/`: crates taken from here instead of crates.io, each a published crate plus a patch — `vendor/README.md`.
- `4_Firmware/mutants/CARTE.md`: the map of the mutants the suite misses.
- `5_App/ost/`: the bench of OST (ostserver) and the series of patches of our contributions to it, in lots, with its index — OST fetched at its pinned commit, the series proved and applied in the index's order, built, run against the INDI simulators, judged through its protocol, job `CI / ost-bench` — `5_App/ost/README.md`.

## Stack

- Platform: **Cyclops runs the same on any standard Linux, whatever the architecture** (aarch64,
  x86-64) — a Raspberry Pi OS installed by hand, a StellarMate, a PC beside Ekos. Nothing in its
  processes assumes a distribution, an init or an architecture.
- Hardware: the Raspberry Pi Zero 2 W is the mockup, and the smallest host aimed at: what holds on
  it holds everywhere. A camera behind a telephoto lens; Cyclops talks to the mount and to a phone.
  The camera's sensor is a monochrome Sony IMX296 (InnoMaker's board, the priority) or the Sony
  IMX477 of the Raspberry Pi HQ camera (the one `README.md` and `9_Assets/zurp.yml` show),
  detected when the capture starts.
- The Buildroot images of `4_Firmware/image/` are the transport of the tests on the mockup, built
  and flashed as they are — never `apt` on a flashed card: an image is rebuilt and the card flashed
  again. What an image brings around the processes (the start-up, the users, the journal) is
  brought otherwise on another system.
- Software: Rust, for the device as for any PC tooling. The Rust workspace is `4_Firmware/`: run
  `cargo` from there, where `rust-toolchain.toml` pins the compiler (1.99.0).
- One exception, C++, for the one program that is TeenAstro's C++: the hand controller
  `4_Firmware/shc_cyclops_teenastro/`, TeenAstro's Arduino C++ (and U8g2's C), copied at `efe66bd`,
  over Cyclops's shims (Arduino, ESP8266, the HAT), built with `make` by any C/C++ compiler with the
  Linux headers (gnu++17, as upstream's emulator: `-fpermissive`). The HAT goes through the kernel's
  own interfaces (spidev, the GPIO character device), no library.
- The camera is reached through libcamera-rs (crate `libcamera`, pinned `=0.7.0`) over Raspberry
  Pi's libcamera at the tag `v0.7.2+rpt20261009`, which the product image builds from source
  (`image/br2-external/package/rpi-libcamera/`). The CI job `pi-camera` compiles against Raspberry
  Pi OS Lite 64-bit (Debian 13 "trixie") and the `libcamera-dev:arm64 0.7.2+rpt20261009-1` it
  published (archive.raspberrypi.com, whose index has moved on to 0.8.0): a sysroot arm64 declared
  in `4_Firmware/pi/sysroot-ci`, which takes the libcamera packages of that version from the
  archive's pool, each pinned by SHA-256, and their other dependencies from the repositories, read
  by the host's clang-18 and lld; `4_Firmware/ci/build-pi.sh` builds against it.

## Conventions

- `README.md`, `9_Assets/`, `LICENSE`, `LICENSE-HARDWARE` and `.github/workflows/zurp-site.yml` are the
  showcase, written by the zUrp-Astronomics organisation for all its products at once: a project
  ticket does not touch them.
- The `0_` to `9_` folder tree and the naming of board files are defined by the organisation, § 5 of
  the kit: https://github.com/zUrp-Astronomics/.github/blob/main/readme-kit/README.md — follow it, do
  not restate it here. There are no hardware files yet.
- A component is described in its own README, or its contract in `7_Docs/`; this file only points
  to them. A change to a component changes its README, not this file.
- The liaison (`4_Firmware/liaison/`) is the only writer on the TeenAstro board's line; what binds
  it and its sources is `7_Docs/contrat-teenastro.md` § 0. Where that contract and the board's
  firmware disagree, the firmware (the fake mount's) is the oracle: the known disagreements are in
  `4_Firmware/fake-mount/README.md`.
- The code is GPL-3.0-only. Every dependency of the code must carry a GPLv3-compatible licence:
  `4_Firmware/deny.toml` lists the accepted ones, and the suite checks them with cargo-deny. A new
  dependency comes with the reason for it, written next to it in its `Cargo.toml`.
- The star catalogue is data, not code, and the rule above does not apply to it: `gaia_merged.bin`
  (PyPI package `gaia-catalog` 0.1.2) and the databases generated from it are distributed beside
  the code under their own licences — Gaia DR3 under CC BY-SA 3.0 IGO, Hipparcos 2 under ESA's terms
  with a non-commercial clause. Those licences, their credits and what they imply are written in
  `4_Firmware/stardb/DATA-LICENCES.md`; a database is not redistributable commercially as it is.
- `4_Firmware/fake-mount/upstream/` is TeenAstro's code, not Cyclops's: the board firmware and the
  library files it compiles, copied at their upstream paths from commit `dbf2e36` (1.6.12), under their own
  GPL-3.0-or-later `LICENSE`. It is not edited. What the host build needs lives in
  `fake-mount/board/` (shim, entry point) and `fake-mount/src/`; a change to a firmware file that
  cannot be avoided is a patch of `fake-mount/patches/`, with its reason, applied to the copy.
  `4_Firmware/ci/fake-mount-upstream.sh` checks the copy against upstream, modulo those patches,
  offline: through the upstream values the repository keeps (`fake-mount/upstream-manifest.txt`,
  `fake-mount/upstream-blobs/`).
- `4_Firmware/shc_cyclops_teenastro/upstream/` is TeenAstro's code too: the hand controller, the
  libraries it compiles and U8g2, at `efe66bd`, under their licences. It is not edited, but for its two patches (`shc_cyclops_teenastro/patches/`:
  the screen on the HAT's SPI in `SmartController.cpp`, an `#ifndef` around `LX200_GXAS_TIMEOUT`),
  the only ones the ticket (#100) permits; U8g2's 31 MB `u8g2_fonts.c` is not copied: the fonts the
  hand controller uses are extracted into `shc_cyclops_teenastro/fonts/`. What Linux lacks is in its
  `shim/`, all Cyclops's code. `4_Firmware/ci/shc-upstream.sh` checks the copy, the patches and the
  fonts against upstream.
- Code that needs libcamera sits behind the `camera` feature, in the binary
  (`4_Firmware/capture/src/main.rs`, `camera.rs`). Everything that can be decided without a camera
  is in the library and tested on PC under `4_Firmware/capture/tests/`.

## Test

bash 4_Firmware/ci/check.sh

## Harness

4_Firmware/actuator/tests
4_Firmware/actuator/Cargo.toml
4_Firmware/bench/tests
4_Firmware/bench/Cargo.toml
4_Firmware/capture/tests
4_Firmware/capture/Cargo.toml
4_Firmware/collector/tests
4_Firmware/collector/Cargo.toml
4_Firmware/camview-bench/tests
4_Firmware/camview-bench/Cargo.toml
4_Firmware/corpus/tests
4_Firmware/corpus/Cargo.toml
4_Firmware/exposure/tests
4_Firmware/exposure/Cargo.toml
4_Firmware/solve/tests
4_Firmware/solve/Cargo.toml
4_Firmware/stardb/tests
4_Firmware/stardb/Cargo.toml
4_Firmware/stats/tests
4_Firmware/stats/Cargo.toml
4_Firmware/lx200/tests
4_Firmware/lx200/Cargo.toml
4_Firmware/liaison/tests
4_Firmware/liaison/Cargo.toml
4_Firmware/messages/tests
4_Firmware/messages/Cargo.toml
4_Firmware/pec/tests
4_Firmware/pec/Cargo.toml
4_Firmware/record/tests
4_Firmware/record/Cargo.toml
4_Firmware/fusion/tests
4_Firmware/fusion/Cargo.toml
4_Firmware/distortion/tests
4_Firmware/distortion/Cargo.toml
4_Firmware/estim/tests
4_Firmware/estim/Cargo.toml
4_Firmware/centroid/tests
4_Firmware/centroid/Cargo.toml
4_Firmware/skysim/tests
4_Firmware/skysim/Cargo.toml
4_Firmware/law/tests
4_Firmware/law/Cargo.toml
4_Firmware/register/tests
4_Firmware/register/Cargo.toml
4_Firmware/supervisor/tests
4_Firmware/supervisor/Cargo.toml
4_Firmware/fiche/tests
4_Firmware/fiche/Cargo.toml
4_Firmware/fake-mount/tests
4_Firmware/fake-mount/Cargo.toml
4_Firmware/fake-mount/build.rs
4_Firmware/fake-mount/board
4_Firmware/fake-mount/upstream
4_Firmware/fake-mount/upstream-manifest.txt
4_Firmware/fake-mount/upstream-blobs
4_Firmware/fake-mount/patches
4_Firmware/ci/fake-mount-upstream.sh
4_Firmware/ci/tests/fake-mount-upstream_test.sh
4_Firmware/ci/vendor-check.sh
4_Firmware/vendor
4_Firmware/Cargo.toml
4_Firmware/Cargo.lock
4_Firmware/ci/check.sh
4_Firmware/ci/rust-env.sh
4_Firmware/ci/tests/check-prerequisites_test.sh
4_Firmware/ci/pinned.sh
scripts/ci/socle.sh
4_Firmware/deny.toml

## Commands

- Build for Raspberry Pi OS against the libcamera packages it published (0.7.2, from the archive's
  pool), as `CI / pi-camera` does: the recipes of its chains (the toolchain with its aarch64
  target, the crates, the host's clang and lld, the sysroot), then, from the repository's root,
  `bash 4_Firmware/ci/build-pi.sh`, which installs nothing and stops with 75 when a tool is
  missing; by hand, the same in a fresh `catthehacker/ubuntu:act-latest` amd64 container (it needs
  the network), the command in `4_Firmware/capture/README.md`, "Build"
  — the binaries land in `4_Firmware/target/pi/` (a card runs the product image's).
- Solve `.cyraw` frames, from `4_Firmware/`:
  `cargo run --locked --release -p cyclops-solve -- solve --db <FILE.t3db> --fov <DEG> <FRAME.cyraw>...`
  — `synth` writes a synthetic frame; `4_Firmware/solve/README.md`.
- Solve the real-sky corpus and judge it against astrometry.net, as `CI / corpus` does, in a fresh
  `debian:trixie` container (it installs system packages; it needs the network), from the
  repository's root:
  `docker run --rm -v "$PWD":/cyclops -w /cyclops debian:trixie bash 4_Firmware/ci/real-corpus.sh`
  — the manifest is `4_Firmware/corpus/corpus.txt`; `4_Firmware/corpus/README.md`.
- Generate a plate-solving database for a field-of-view band, from `4_Firmware/`:
  `cargo run --locked --release -p cyclops-stardb -- generate --catalog <gaia_merged.bin> --min-fov <DEG> --max-fov <DEG> --out <FILE.t3db>`
  — `catalog` says where the catalogue comes from, `check <FILE.t3db>` checks a database against
  its record; the test database regenerated as CI plays it (needs the network), from the
  repository's root: `bash 4_Firmware/ci/stardb-test-base.sh`; `4_Firmware/stardb/README.md`.
- The fake mount's tests, from `4_Firmware/`: `cargo test --locked -p cyclops-fake-mount`; its
  firmware against the upstream values the repository keeps, offline (the manifest's blob ids,
  the kept blobs of the patched files): `bash ci/fake-mount-upstream.sh`, its own tests
  `bash ci/tests/fake-mount-upstream_test.sh`; those values refreshed from the workshop's copy of
  TeenAstro at `dbf2e36` (`ref/teenastro/Release_1.6_dbf2e36/`, no change expected):
  `bash ci/fake-mount-upstream.sh refresh <TREE>` — `4_Firmware/fake-mount/README.md`.
- Build and test TeenAstro's hand controller on Linux: `make -C 4_Firmware/shc_cyclops_teenastro`
  (any C/C++ compiler, the Linux headers); its tests and its image's start-up checks, as
  `CI / shc` plays them, in a fresh `catthehacker/ubuntu:act-latest` amd64 container, the job's
  image (it installs the system packages the image lacks; it needs the network), from the
  repository's root:
  `docker run --rm -v "$PWD":/cyclops -w /cyclops catthehacker/ubuntu:act-latest bash 4_Firmware/ci/shc.sh`; its
  tests alone, from `4_Firmware/`, after
  `cargo build -p cyclops-fake-mount --bin cyclops-fake-mount-bridge -p cyclops-liaison`:
  `make -C shc_cyclops_teenastro check`; its TeenAstro code against the workshop's copy of
  TeenAstro at `efe66bd` (branch `workshop`, read on the project's forge, the checkout's `origin`):
  `bash 4_Firmware/ci/shc-upstream.sh`, its tests `bash 4_Firmware/ci/shc-upstream-test.sh` (git
  only) — `4_Firmware/shc_cyclops_teenastro/README.md`.
- Run the LX200 server of the apps on a simulated position, or the spy, from `4_Firmware/`:
  `cargo run --locked -p cyclops-lx200 --bin cyclops-lx200 -- --position RA,DEC --site LAT,LON`,
  `cargo run --locked -p cyclops-lx200 --bin cyclops-lx200-spy -- --listen ADDRESS --to HOST:PORT`;
  their tests: `cargo test --locked -p cyclops-lx200` — `4_Firmware/lx200/README.md`.
- Run the liaison, from `4_Firmware/`, on a serial port or against the fake mount's bridge:
  `cargo run --locked -p cyclops-liaison -- --serial /dev/ttyAMA0 | --tcp HOST:PORT [--socket PATH] [--supervisor PATH] [--relay HOST:PORT] [--time-origin PATH | --no-time-origin] [--rate-offset-mark PATH | --no-rate-offset-mark]`;
  its tests and the messages': `cargo test --locked -p cyclops-liaison -p cyclops-messages`
  — `4_Firmware/liaison/README.md`, `7_Docs/contrat-socket-liaison.md`,
  `4_Firmware/messages/README.md`.
- The bench of OST, as `CI / ost-bench` plays it, in OST's own CI image (the `container:` of that
  job in `.gitea/workflows/ci.yml`; it installs system packages; it needs the network), from the
  repository's root:
  `docker run --rm -v "$PWD":/cyclops -w /cyclops <that image> bash 5_App/ost/bench.sh [source | build | all]`
  — a patch for OST goes in its lot under `5_App/ost/upstream-patches/`, with its line in the
  index and the expectations it moves; the proof of the series alone, anywhere with git and
  python3: `python3 -I 5_App/ost/series.py selftest`, and `prove` against a clone of OST at its
  commit; `5_App/ost/README.md`.
- Mutation testing of any crate of the workspace (cargo-mutants 27.1.0; it needs the network the
  first time), from the repository's root:
  `bash 4_Firmware/ci/mutants.sh [all | <crate>...] [-- <cargo-mutants options>]`
  — on the forge, the workflow `mutants`, started by hand, never a `CI / *` status; the usage in
  the head of `4_Firmware/ci/mutants.sh`, the map in `4_Firmware/mutants/CARTE.md`.
- Build a Buildroot image for the Pi Zero 2 W, in a fresh `ubuntu:24.04` amd64 container (it
  installs system packages; it needs the network and the wifi credentials; `SSH_AUTHORIZED_KEYS`
  is optional), from the repository's root:
  `docker run --rm -v "$PWD":/cyclops -w /cyclops -e WIFI_SSID=… -e WIFI_PSK=… [-e SSH_AUTHORIZED_KEYS=…] ubuntu:24.04 bash 4_Firmware/ci/build-image.sh <IMAGE>`
  — on the forge, its workflow, started by hand, on the `images` runner; `4_Firmware/image/README.md`.
  The five images:
  - `bench` (the default; workflow `image`): measures `cyclops-solve`'s compilation variants at boot (not the product);
  - `ost` (workflow `image-ost`, artifact `cyclops-zero2w`): the product image, `cyclops`, the transport of Cyclops on the mockup;
  - `shc` (workflow `image-shc`, artifact `cyclops-shc-zero2w`): the hand controller's image, **the card the procedures on the Pi run on**, and the trial E-3;
  - `phd2` (workflow `image-phd2`, artifact `cyclops-phd2-zero2w`): what PHD2 costs on the Pi (not the product);
  - `ostlite` (workflow `image-ostlite`, artifact `cyclops-ostlite-zero2w`): what OST with the series and two modules costs on the Pi (not the product).
  `ost`, `shc`, `phd2` and `ostlite` depend on `ci/bench-data.sh` and `cyclops-bench` for their databases and
  their check of `cyclops-solve`.

## Gotchas

- `CI / corpus` asserts two things on the real corpus, under `cyclops-solve`'s default
  parameters but the time bound, which it runs without (`NO_TIME_BOUND`, `corpus/src/check.rs`):
  **no false solution** (one fails the job), and **at least the floor** of images solved right.
  The floor is 20 of the 23 images, measured once under the band rule (CI run 1682, commit
  `c350bf7`, 2026-10-12) and not tuned afterwards; it and the three known failures (`orion2.jpg`,
  `orion_trees.jpg`, `virgo.jpg`, all `no-match`) are in `4_Firmware/corpus/corpus.txt`. A known
  failure that starts to solve right is good news, not a fault. The time of each image is in the
  report, as information: no verdict of any job depends on the machine's speed (#569). The other
  defaults and the extraction are not tuned to pass the corpus, and no image is taken out of it.
  It also depends on raw.githubusercontent.com (the images), Debian, PyPI and crates.io being
  reachable.
- **The band rule**: the database of a field covers `field × (1 − m)` to `field × (1 + m)`, centred
  on it; the corpus writes `m` once (`margin 0.10` in `corpus.txt`, ± 10 %, the design's default)
  and derives every band from it — no band is written by hand. A field at the edge of its band
  fails where a centred band solves it (`4_Firmware/corpus/README.md`, Results).
- The suite needs the network and a C++ compiler, nothing else: on a machine without Rust,
  `check.sh` installs rustup, the pinned toolchain and cargo-deny itself, each checked by SHA-256;
  the fake mount builds the TeenAstro firmware with the machine's `c++` (CI image's: verified, run
  1729), and checks it offline against the upstream values kept in `fake-mount/` (refreshed from
  the workshop's copy of TeenAstro by `ci/fake-mount-upstream.sh refresh`). A prerequisite it
  cannot obtain (no network, a read-only rustup) stops it with the code 75 before anything is
  built (`ci/tests/check-prerequisites_test.sh`). CI and the relevance probe
  (`.gitea/workflows/probe-test-relevance.yml`) play it in `catthehacker/ubuntu:act-latest` with
  an empty HOME, after the recipes of the job `test`'s chains (`scripts/ci/recettes/rust.sh`): the
  pinned toolchain on the PATH and the crates of `Cargo.lock`, read from the runner's cache, so
  that it downloads nothing (`rust-env.sh` takes a pinned toolchain on the PATH as it is when there
  is no rustup). Change that image in `ci.yml` and in the probe together.
- The CI follows LCARS's template (`scripts/ci/README.md`, at lcars-fleet's c561110a9, its
  section 4.12 at bd883184b): each job poses its tools by the template's recipes, kept as received
  (`scripts/ci/`: `socle.sh`, `mesure.sh`, `recettes/rust.sh`, `recettes/apt.sh`,
  `recettes/sysroot.sh`, `recettes/node.sh`, which no step calls, and `amorce.sh`, at bd883184b),
  the versions and sums declared in `4_Firmware/sommes-ci`
  (with the `rust-std` of the `targets` of `rust-toolchain.toml`, aarch64, which every job's
  toolchain thus carries), in the `paquets-ci` of each apt set and in `4_Firmware/pi/sysroot-ci`,
  the Pi's sysroot; its scripts read the files they pin once per SHA-256 (`ci/pinned.sh`), and
  install nothing in a CI job (`ci/system-packages.sh`). The image without node (`corpus`,
  `debian:trixie`) gets node, git and its linker from the template's amorce: the step `Amorce`,
  whose `run:` is the text of `scripts/ci/amorce.sh` between its marks, installs them in the image
  by apt from an entry of the CI's cache (the head of `.gitea/workflows/ci.yml`).
- The hand controller is not in the suite either: `check.sh` builds and tests the Rust workspace,
  the bridge included, and the relevance probe does not see it (assumed, #82 and #100). Its build
  and tests run in `CI / shc` only (the images build the hand controller again, without its tests).
- The hand controller's delays are not upstream's: behind the liaison's relay a frame waits for the
  liaison's work under way, up to its session opening's 2 s and its readings (2 199 ms at most at the
  board's speed, #159), so both its delays are 4 000 ms (`shc_cyclops_teenastro/Makefile`); the
  liaison's own test judges the wait under them in virtual time, the same on every machine, and
  the test `relay_wait_at_board_speed` of `liaison_tests` measures it again at `--speed 1` and logs
  it, not judged — no verdict of any job depends on the machine's speed (#569); against the delays
  at the board's speed, it is measured on a real machine, off CI. The 4 000 ms were first
  set behind the INDI driver's relay, whose opening bounded the wait the same way (2 099 and
  2 295 ms, CI runs 1831 and 1835; the driver left the tree at #364). The pointing's sequences will
  lengthen it ([carte 17]). A change to the liaison's sequences or delays is a change to those
  measures.
- The camera code is not compiled by the suite: it links against libcamera. The CI job
  `CI / pi-camera` compiles it, clippy included, against the Pi's libcamera. A green `CI / test`
  alone says nothing about `camera.rs`.
- libcamera-sys generates part of its bindings from the libcamera version pkg-config reports: code
  that compiles against upstream libcamera may not compile against the Pi's `+rpt` build.
  `build-pi.sh` refuses any other version than the pinned one, which it reads in
  `4_Firmware/pi/sysroot-ci`, the only place of that version and of the three packages' sums.
  archive.raspberrypi.com's index no longer serves it (it moved on to 0.8.0, #536): the sysroot
  takes the libcamera packages from the pool, each checked against its SHA-256 before anything
  reads it, and the rest from the repositories, once per content of the declaration; a warm job
  reads that entry again and no source. A resolution (a change of `sysroot-ci`) thus breaks in one
  of two ways: the pool removes a libcamera package (the recipe stops on the file's download, and
  the move to another version is decided on purpose), or the repositories stop serving a
  dependency (`libpisp1`, `libtensorflow-lite2.20.0`, a Debian package), and apt's error stops it.
  Either way, the move to another version (and `## Stack`) is decided then, on purpose; a warm job
  does not see either.
- `4_Firmware/vendor/` replaces the published libcamera-rs 0.7.0, `libcamera` and `libcamera-sys`
  (`[patch.crates-io]`): the Pi's libcamera `0.7.2+rpt20261009-1` declares its API with
  `std::span` (C++20) and no longer declares two properties, which the published crates do not
  build against. Each copy is the published crate plus its `<crate>.patch`, nothing else
  (`ci/vendor-check.sh`, in the suite): change it through the patch. Why, and when to remove
  them: `4_Firmware/vendor/README.md`.
- A database's bytes depend on the platform that generates it, through the C library's maths
  functions: the same tetra3 on the same inputs gave identical bytes twice in CI, and other bytes
  (same star and pattern counts) on another machine. The committed test database is the output of
  the CI image. If `CI / stardb` says the two generations agree but differ from the committed base,
  the image has moved: regenerate the test base in that image (`cyclops-stardb regenerate`) and
  commit it with its record.
