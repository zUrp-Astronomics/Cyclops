# cyclops-fake-mount — the TeenAstro board, its own firmware, on the host

**Date** : 2026-10-15
**Dernière révision** : 2026-10-24
**Statut** : actif — la fausse monture des suites hôte ; le client TeenAstro de Cyclops se teste contre elle
**Référencé par** : `CLAUDE.md`, `4_Firmware/README.md`, `4_Firmware/Cargo.toml`, `4_Firmware/ci/check.sh`, `4_Firmware/ci/shc.sh`, `4_Firmware/lx200/README.md` (its codec against the board, `lx200/tests/codec_vs_board.rs`, #131), `4_Firmware/liaison/README.md` (the liaison's tests run against it, #142)

The fake mount of the host test suites **is the mount**. It runs the firmware of the TeenAstro
1.6.12 main board itself, with the two patches of TeenAstro that make Cyclops's target board,
compiled for the host. A test, or a client under test, talks to it at the
byte level, on the board's two serial ports, on a virtual clock. The client does not need to know
that the board is not a board: it reads and writes a serial line.

- [What makes it the board](#what-makes-it-the-board)
- [The interface, for the client's tests](#the-interface-for-the-clients-tests)
  - [The motors' steps](#the-motors-steps)
- [Time](#time)
- [The bridge, for a client that is not a Rust test](#the-bridge-for-a-client-that-is-not-a-rust-test)
- [What is not the board](#what-is-not-the-board)
- [Checklist of § 7](#checklist-of--7)
- [Where the firmware disagrees with 7_Docs](#where-the-firmware-disagrees-with-7_docs)
- [What a frame of Cyclops changed by one byte becomes](#what-a-frame-of-cyclops-changed-by-one-byte-becomes)
- [Layout, build, licence](#layout-build-licence)

## What makes it the board

- **The firmware is TeenAstro's, copied, not rewritten.** `upstream/` holds, at their upstream
  paths, every file of `TeenAstroMainUnit/` and the 24 library files the build reads, from
  [TeenAstro](https://github.com/charleslemaire0/TeenAstro), branch `Release_1.6`, commit
  `dbf2e369a547dfb0f01c22679fc95dddc1e78a20` (1.6.12), with its `LICENSE`. `upstream-manifest.txt`
  lists each file with its upstream git blob id. `7_Docs/contrat-teenastro.md` is written on it and
  on its parent, `efe66bd` (1.6.11), which the copy was taken at until #205.
- **What 1.6.12 changed** (`dbf2e36`, « fix for lost of ticks during recentering »): four files of
  the copy, `FirmwareDef.h` (the version), `MountGuiding.cpp`, `MountGuiding.h` and `Timer.cpp`.
  The target of the ST4 guiding, of the hand moves (`:Me#`…) and of the moves at a rate
  (`:M1…#`, `:M2…#`) is advanced by the sidereal interrupt, every tick, no longer by the main
  loop: it goes on while a test holds the loop (`hold_loop`). Contract H1, « Ce que change
  1.6.12 »; test `tests/guiding.rs`. No other test of the crate changed its verdict; those that
  read the version (`:GVN#`) read `1.6.12#`.
- **The target board: 1.6.12 plus TeenAstro's patches 0004 and 0005** [the architect,
  2026-10-23]. Two patches of addition, proposed upstream by TeenAstro, which do not touch the
  core of tracking, copied byte for byte from TeenAstro's repository, `main` @ `4f3d30cb`,
  `upstream-patches/`:

  | Patch | TeenAstro | SHA-256 | What it adds |
  |---|---|---|---|
  | `patches/0004-tracking-offset-lease.patch` | PR #68 | `4275d19722b3d45084f29c05b36c973f8bd8147433fb13d0b5f911d524e12a5d` | the board's lease of the rate offset, `:SXRL,<ms>#`, `:GXRL#` (`MountTrackingLease.cpp`, `.h`, created) |
  | `patches/0005-axes-snapshot.patch` | PR #63 | `a5223cc5be436d3ec3ee961bb2cee8945191e89fa16c04123570c3584909b102` | `:GXDS#`, the snapshot of both axes and `micros()` |

  They are TeenAstro's files and are not edited: `ci/fake-mount-upstream.sh` checks their SHA-256.
  Their contract upstream is `upstream/TeenAstroMainUnit/Commands.md` as they change it; Cyclops's
  is `7_Docs/contrat-teenastro.md` § 3.4, its facts held by `tests/lease.rs` and
  `tests/axes_snapshot.rs`. There is one configuration of the fake mount, patched: without a lease
  armed it behaves as the bare 1.6.12 for everything the other tests exercise, and none of them
  changed its verdict, save the sieve's count of one variant (below, « What a frame of Cyclops
  changed by one byte becomes »). A variant without the patches will come with the liaison's
  ticket that needs it.
- **What they touch that the copy does not hold**, and why it changes nothing here. The copy holds
  the files the board's build reads; a patch applies to those only, and the check proves that each
  file it touches outside them is in a directory the copy does not hold:
  - `TeenAstroEmulator/src/emu_mainunit_main.cpp` (0004): the emulator's translation unit, which
    the fake mount does not compile (`EMU_MAINUNIT` is not defined, below). Its hunk adds
    `MountTrackingLease.cpp` to that unit; `board/board.cpp`, the fake mount's own unit, includes
    it at the same place.
  - `libraries/TeenAstroLX200io/src/LX200Client.cpp`, `.h` (0004, 0005): TeenAstro's typed client of
    the board, the hand controller's, which the board does not compile.
  - `libraries/TeenAstroCommandDef/data/command_reply_lengths.json` (0004, 0005) and
    `teenastro_app/lib/models/lx200_reply_lengths.dart` (0004, 0005): reply-length tables for the
    generator and for the app, which no build of the board reads. The third table,
    `libraries/TeenAstroCommandDef/src/CommandReplyLength.h`, is in the copy and patched.
  - `tests/test/test_tracking_lease/`, `tests/test/test_axes_snapshot/`, `tests/README.md` (0004,
    0005): TeenAstro's native suites, which need its test harness (`mainunit_sources.inc`).
- **One patch of Cyclops, two lines**, the same at `dbf2e36` as at `efe66bd` (`XEEPROM.hpp` did not
  change). `patches/0001-XEEPROM-long-is-32-bits.patch` makes two EEPROM reads
  fill the variable they read into, which is 4 bytes on the board and 8 on a 64-bit host. The
  patch says why no shim could do it. TeenAstro's own fix of `XEEPROM.hpp`
  (`harness/xeeprom-read-global-eeprom.patch` of its repository) is another line and is not taken.
  Every other file is byte for byte the upstream file, plus the patches.
- **Checked against upstream, every run of the suite, offline.** `ci/fake-mount-upstream.sh`
  (played by `ci/check.sh`) reads no network: the link with the pinned commit is held by values
  kept here, checked against upstream when they were written — the blob ids of
  `upstream-manifest.txt`, the SHA-256 of TeenAstro's patches (in the script), and
  `upstream-blobs/`, the upstream blob of each file a patch touches, named by its id. It checks
  the SHA-256 of TeenAstro's patches, that `upstream-blobs/` holds exactly the blobs the patched
  files need and each one is the blob of its id, each unpatched file against its blob, each
  patched file against the kept blob plus the patches of `patches/` applied in their order, and
  each file a patch creates (`MountTrackingLease.cpp`, `.h`, named in the manifest with their
  patch) against what the patch creates. One byte changed in any of them, in a patch or in a kept
  blob, a file missing or in excess, fails it; `ci/tests/fake-mount-upstream_test.sh`, played
  before it, proves each of those failures on altered copies. The manifest is the trusted value:
  nothing in CI checks it against upstream's tree any more. It and `upstream-blobs/` are refreshed
  from a tree of TeenAstro at the pinned commit, the workshop's copy
  `ref/teenastro/Release_1.6_dbf2e36/` (git tree `d5ae84a13e812e57d3ba87f515e9067e27bb714a`), by
  `bash ci/fake-mount-upstream.sh refresh <TREE>`, from `4_Firmware/`: on that tree it changes
  nothing, which re-proves the values; moving the copy to another commit is another ticket.
- **The board's build, not the emulator's.** Upstream's PC emulator (`TeenAstroEmulator/`) compiles
  the firmware with `EMU_MAINUNIT`, which changes it: a Wi-Fi port, `:EW0#`/`:EW1#` answered on
  the hand-controller port, a default site at 45° N, a 180 s cap in the goto horizon. Here
  `EMU_MAINUNIT` is not defined: the firmware takes the board's paths. The shim of `board/shim/` is
  derived from the emulator's (each file says what changed), on virtual time.

## The interface, for the client's tests

The crate is `cyclops-fake-mount` (`src/lib.rs`, rustdoc for the details).

```rust
use std::io::{Read, Write};
use std::time::Duration;
use cyclops_fake_mount::{Board, Config, Port};

let board = Board::start(Config::default())?;  // powered on: its setup() runs, ~3.5 s
board.advance(Duration::from_secs(4))?;          // let it boot: Serial1 is closed until then
let mut shc = board.link(Port::Shc);             // Cyclops's end of the hand-controller line
shc.set_read_timeout(Duration::from_millis(30)); // virtual time
shc.write_all(b":GVP#")?;                         // goes on the line at 57 600 bauds
let mut reply = [0u8; 16];
let n = shc.read(&mut reply)?;                   // waits, in virtual time, for the first byte
```

- **`Board`**: the board. `start`/`new`, `power_on`, `power_off`, `restart(off)`, `is_on`,
  `reboots` (the firmware's own reboots), `erase_eeprom` (board off), `eeprom` (its 2048 bytes),
  `rtc`, `now`, `advance(d)`, `hold_loop(d)`, `set_gnss`/`gnss`, `set_rtc_after_power_cut`. On
  each port and direction (`Direction::ToBoard`, `Direction::FromBoard`): `set_line_delay`,
  `cut_line`, `tamper`, and `passed`. The triggers: `on_passage`, `fired`, `disarm` (below). The
  motors' steps: `steps(axis)` (below).
- **`Link`**: one end of a port's line. It is `Read + Write`, like a serial port.
  - A write puts the bytes on the line at the current instant, one after the other at the line's
    rate.
  - A read returns what has arrived. If nothing has, it waits in virtual time up to its read
    timeout, then fails with `io::ErrorKind::TimedOut`; it returns at the instant the first byte
    arrives.
  - `read_now()` takes what arrived without waiting. `sleep(d)` and `now()` give the client the
    same clock.
  - `exchange(frame, quiet)` writes a frame and gathers bytes until `quiet` passes. It is a helper
    for "another client", and knows no reply form.
- **Ports.** `Port::Shc` is `Serial1`, the hand-controller port where Cyclops is plugged (contract
  H2): 57 600 bauds, 8N1, one byte every 173.6 µs. `Port::Usb` is `Serial`, the USB port, for
  another client: its bytes take no line time by default (`Config::usb_byte_time`).
- **Tampering.** `tamper(port, direction, Some(f))` passes each byte entering the line through
  `f(&Passing { index, byte, at }) -> Vec<u8>`: an empty vector loses the byte, another byte
  changes it, several add to it. `index` counts every byte that entered that direction since the
  board was created; `passed(port, direction)` gives the next one, which is how a test aims at
  "the 41st byte of the next reply". A delay keeps the bytes in their order; a cut loses what
  enters the line while it lasts.
- **A trigger: an action at the passage of a frame** (§ 7, point 14).
  `on_passage(port, bytes, k, action)` arms it: when the k-th occurrence of `bytes`, counted from
  then, has passed the line of `port` towards the board, `action` runs **at that instant**:
  `Action::Write(port, frame)` (a frame on that port, as its client would write it then — on
  `Port::Usb`, "another client"), `Action::Restart(off)` (a power cut, as `restart`),
  `Action::HoldLoop(d)` (as `hold_loop`), `Action::CutLine(port, direction)` (as `cut_line`; the
  test restores the line). It returns a `Trigger`; `fired(t)` gives the instant its action ran,
  `disarm(t)` withdraws it before.
  - **Aimed at a frame, not at an instant.** What passes the line is what the board receives:
    after `tamper`, without what a cut lost, the board on; occurrences may overlap. The instant is
    the arrival of the occurrence's last byte; the board has run up to it, its own events of that
    instant included, and the bytes arriving at the same instant after it reach the board after
    the action. A frame written in one block with others is still aimed at alone: a `:SrL` of the
    USB port lands between a `:SdL` and a `:CM#` that Cyclops wrote together.
  - **The harness's own action**, run as the clock reaches the instant, within the board's state:
    not a tamper function (which runs under the board's lock and cannot write on another port),
    not a client's call. It is deterministic, as everything here.
  - **Nothing changes for a client that sets no trigger.** To see the bytes pass at their
    arrival, the harness hands each byte to the board when the clock reaches its arrival, where it
    used to hand them all at the write: the board receives the same bytes at the same instants,
    and every test of this crate, of the liaison and of the LX200 server passes unchanged.
  - Tests: `point_14_…` of `tests/checklist.rs`.
- **A GNSS receiver.** `set_gnss(Gnss::Absent | Gnss::NoFix | Gnss::Fix(GnssFix { utc, latitude,
  longitude, altitude, hdop }))`, board on or off, sets the receiver on the board's GNSS port from
  now on. `utc` is the receiver's UTC at the call; it runs with virtual time from there, through
  the board's power cuts, and need not agree with the board's clock. The receiver is the harness's
  (`board/shim/GnssReceiver.h`); what the board makes of it is the firmware's: it looks for the
  receiver once, at the end of its setup (a receiver set later is not read before the next start),
  reads it only at home or parked, and sets its clock from it once after its start, at home
  (`Command_GNSS.cpp:28-57`). Tests: `point_12_…` of `tests/checklist.rs`.
- **The clock after a power cut.** `Config::rtc_after_power_cut`, or `set_rtc_after_power_cut`:
  `RtcAfterPowerCut::Kept` (the default) or `RtcAfterPowerCut::Lost(reading)`. See [Time](#time).
- **The motors' steps.** `steps(Axis::One | Axis::Two)`, board on or off: the count of the
  steps the firmware sent that motor, now, and its changes since the last reading, dated. Below.
- **Configuring the board as Cyclops expects it** is done as a user would, through the USB port.
  `:S!3#` makes it alt-az (the board reboots, about 4.5 s). `:St±DD*MM:SS#` and `:Sg±DDD*MM:SS#`
  set the site. The EEPROM keeps all of it across restarts. `tests/common/mod.rs`, `altaz_board()`,
  does exactly this.
- **What the helpers of `tests/common/` are not.** The reader of `:GXAS#` there is written from
  the contract (§§ 5.2, 5.3) to check the firmware. It is not part of the crate: the client writes
  its own, and these tests are not its proof.

### The motors' steps

For a bench that turns the shafts of a simulated mechanics with the steps the firmware sends its
motors (`cyclops-skysim`, K6a; #239).

```rust
use cyclops_fake_mount::{Axis, Steps};

let s: Steps = board.steps(Axis::One)?;   // axis 1: RA, or azimuth; Axis::Two: Dec, or altitude
s.count;                                  // i64: the count now, at board.now()
for c in &s.changes { c.at; c.count; }    // each change since the last reading, oldest first
s.lost;                                   // u64: changes dropped for want of room, 0 if none
```

- **What is counted: the pulses on the motor's STEP line**, where its driver would see them, not a
  variable of the firmware. The shim keeps the level of every pin the firmware writes
  (`digitalWrite`, `digitalWriteFast`, `board/shim/arduino.h`); a rising edge on a motor's STEP
  pin is one step, in the sense of its DIR pin at that edge (`board/shim/sim.h`). The pins are the
  board's (VERSION 240, `Pins.TeenAstro.h`: STEP 22 and 20, DIR 2 and 4); the interrupts that
  drive them are the firmware's (`Timer.cpp:318-394`).
- **The unit is one microstep** of the driver at the microstepping the board configured
  (`:GXMM.#`, 2^n per full step; 16 by default): one pulse. A change of microsteps (`:SXMM`)
  changes the unit from then on; the count is not rescaled. The reading does not say the
  microstepping: the configuration does.
- **The sign is the firmware's axis sense with the motor not reversed**: +1 for a step towards a
  growing `pos` while `:GXMR.#` is 0, −1 while it is 1, as the shaft turns. The DIR level is
  taken back through the board's wiring (`Axis1Reverse`, `Axis2Reverse`, 1 on VERSION 240).
- **The count is not `pos`** (`:GXDP0#`, `:GXDP1#`), the firmware's position of the axis:
  - `pos` is rewritten without a step by a sync (`:CM#`, `:CU#`, …), a reset at home (`:hF#`) or
    at park, and a change of gear, steps per rotation or microsteps (`:SXMG`, `:SXMS`, `:SXMM`
    rescale it, `Command_SX.cpp:598-680`). The count does not jump: every change is one step.
  - The backlash steps turn the motor and leave `pos` alone (`Axis.hpp:181-211`).
  - While an axis moves, `pos` is ahead by the step under way: the interrupt counts it at one call
    and raises the STEP line at the next, half a step period later.
  - The count starts at 0 when the `Board` is created and is kept across power cuts and reboots:
    the motor stays where it is, the firmware's RAM does not.
- **The time** of a change is the virtual instant of its pulse, to the nanosecond, on the clock
  of `Board::now`. A reading gives the changes at or before now, and the count then.
- **The memory is bounded, and says when it overflows.** Between two readings of an axis, at most
  `Config::step_history` changes are kept (65 536 by default, 1 to 2²⁸): 16 minutes of sidereal
  tracking at the default configuration (66.85 steps a second), 1.6 s of a goto at its top rate
  (40 000 a second, measured on the default configuration), 16 bytes a change in the board
  program and 16 in the harness. Beyond, the oldest are dropped, and the next reading says how
  many in `lost`, once. The count stays exact whatever was dropped.
  - One exception, bounded too: the changes the board runs ahead of the clock are kept whole,
    because a reading inside that time needs each of them. The board runs ahead in the second of a
    reboot (`board.cpp`, `reboot`: its interrupts still step towards the last target, the loop is
    gone) and in the waits of its `setup()`: at most what the motors step in that time, 40 000
    per motor in a reboot at the top goto rate.
- **What it does not do: any mechanics.** No inertia, no gear, no backlash in the gears, no missed
  step, no stall: a pulse is a step taken. The encoders still read 0. Turning shafts, the play
  between them and the sky they point at are `cyclops-skysim`'s.
- Tests: `tests/steps.rs` — a goto moves the count as the board's own `:GXDP` (exactly at rest,
  within the step under way while it moves); tracking steps come at the sidereal cadence of the
  configured microstep (16 and 64), computed from the configuration read on the wire; a sync, a
  change of microsteps and a reset at home rewrite `pos` and not the count; a reversed motor counts
  against `pos`; an overflow is said, in the board program and across a power cut; and the count
  inside a reboot is the same with 20 changes kept as with 65 536.

## Time

- **Nothing moves by itself.** The board's time moves when the test calls `advance`, a link sleeps
  or waits in a read, or the firmware waits (`delay`, `delayMicroseconds`). An hour of the board
  takes a fraction of a second; each test of this crate runs in under two seconds, but the sieve
  of R15: about 15 000 variants, 5 s on 8 threads, 24 s on one (measured on 2026-10-18; it takes
  up to 8 threads, as many as the host has); and the two tests of `tests/steps.rs` that follow a
  long goto, 2.6 million steps at up to 40 000 a second, about 3.5 s each (measured on
  2026-10-21).
- **A run is deterministic**: the same calls give the same bytes at the same instants
  (`tests/wire.rs`, `the_same_calls_give_the_same_bytes_at_the_same_instants`). No wall clock is
  read anywhere.
- **The board's events**, in time order:
  - the firmware's interrupt timers (sidereal clock, step generators), at their periods;
  - the bytes reaching a port, each at the instant its last bit arrives;
  - the main loop, once every `Config::loop_period` (100 µs by default; the real board's is not
    measured), unless `hold_loop` holds it.
  A loop turn takes no virtual time, apart from the firmware's own waits in it. During those
  waits, as during `hold_loop`, the interrupts keep running: tracking and the sidereal clock go on.
- **The interrupt timers are the Teensy 3.2's**: a period is a whole number of 48 MHz bus cycles.
  The sidereal tick is 9972.6875 µs where 9972.695625 is asked. That is the board's real rate
  error, 0.07 s a day.
- **The real-time clock** starts at `Config::rtc` (2026-10-14T21:00:00Z by default). The firmware
  sets it as on the board. What it reads after a power cut is the test's choice
  (`Config::rtc_after_power_cut`), because the board's is not known: it depends on its backup
  supply, which the repository does not describe (contract H7, [carte 16]).
  - `Kept`, **the default, and the assumption of the fake mount** until a board says otherwise: it
    runs while the board is off, as a battery-backed clock does;
  - `Lost(reading)`: at each power-on after a power cut, it reads `reading` and runs from there.
    (A Teensy 3.2 whose clock lost its supply restarts it at the firmware's build time, in the
    Teensyduino core, outside the repository: a test that wants that passes it.)

  The first power-on reads `Config::rtc`; the firmware's own reboots never touch the clock, the
  board keeping its power. Test: `point_13_the_clock_after_a_power_cut_is_kept_or_lost_as_the_test_sets_it`.

## The bridge, for a client that is not a Rust test

`cyclops-fake-mount-bridge` (`src/bin/cyclops-fake-mount-bridge.rs`) is a binary of this crate,
built on its public interface only (`Board`, `Link`, `Board::advance`): the library is unchanged.
It puts the board's ports on TCP sockets, for a client that opens a TCP connection where it would
open a serial port — the liaison (`cyclops-liaison --tcp`) and the hand controller's suites
(`4_Firmware/shc_cyclops_teenastro/tests/`), which run against it in the CI job `shc`.

```sh
cyclops-fake-mount-bridge --shc 127.0.0.1:0 [--usb 127.0.0.1:0] [--speed 1] \
                          [--setup ':S!3#']... [--settle 15] [--gvn-reply 1.6.11]
```

It writes the addresses it listens on (`shc 127.0.0.1:<port>`, `usb …`), then `ready`, and serves
until it is killed. One connection is one cable plugged into the port: a second one is refused
while the first is open, and what the board writes while nothing is plugged is lost.

`--gvn-reply VERSION` is a test option: the board's reply to `:GVN#` on the hand-controller port
becomes `VERSION#` (the frames towards the board are watched; after a `:GVN#`, the reply is held up
to its `#`, which passes as `VERSION#`). The crate compiles one firmware, one version; the INDI
driver's test of contract H1 (`versions_h1`) needed a board that announces 1.6.11, and one that
announces another version. That driver was removed from the tree (#364; its last state: commit
8b1c9f1), and no test uses the option since. Nothing else is tampered with: the bridge exposes no
other `tamper`.

**Its rule of time, in two phases.**

- **Preparation, free-running.** Before any port accepts a connection, the bridge powers the board
  on, lets it boot, sends each `--setup` frame on the USB port as a user would configure the board,
  follows the reboots they cause, then lets `--settle` seconds pass (15 s gets past the 10 s of
  grace after power-on). Nobody is plugged in: the board runs as fast as the host can.
- **Service, on the wall clock.** From `ready` on, virtual time follows the wall clock times
  `--speed`: `virtual = v0 + (wall − w0) × speed`. The client is a real program with real timeouts
  (30 ms for a reply on the hand-controller port); on any other clock they would mean nothing. Every
  millisecond the bridge puts on the line what the client sent, runs the board to the instant the
  rule gives, and hands the client what reached its end of the line; a byte arrives at most about a
  millisecond late, and a long reply trickles in at the line's rate. When the host stalls, the next
  step catches up: the board's clock keeps the wall clock's, and the client sees a late reply, as
  from a board whose loop was held.
- `--speed` above 1 shortens what takes long on a mount (a goto) at the price of every delay the
  client measures in wall time, which becomes that many times longer in the board's time. The
  hand controller's suites run at 4 (the INDI driver's did, until #364); measured on a goto, a
  reply comes 1 ms after its frame (median), 8 ms at worst, at speeds 1, 2 and 4 alike.

## What is not the board

What follows is stubbed, or modelled where the board's behaviour is not in the TeenAstro
repository. **Marked ⚑: what changes what a client sees on the wire.**

| Part | Here | On the wire |
|---|---|---|
| Focuser (`Serial2`) | absent: the probe at power-on finds none | ⚑ `:F…#` answer as without a focuser; `:GXAS#` bytes 92-97 are 0, byte 5 bit 4 is 0. The 20 ms of `:GXAS#` with a focuser and the 500 ms of a focuser command (contract § 2.2) do not happen: `hold_loop` makes such blocks on demand |
| GNSS (`Serial3`) | a receiver simulated by the harness (`board/shim/GnssReceiver.h`), set by the test: absent (the default), without a fix, or with a fix whose UTC, position, altitude and HDOP the test chooses. Once a second, `$GPRMC` and `$GPGGA` at 9600 bauds into the 63 bytes of the port's buffer (the Teensyduino core's ring, not in the repository). TinyGPS++, not in the repository either, is replaced by Cyclops's own parser (`board/shim/TinyGPS++.h`), written to its rules | ⚑ absent: byte 3 bits 0-4 are 0 and the clock is never set from GNSS. Present: the firmware's own behaviour (F5, H7) |
| Real-time clock across a power cut | kept running (the default) or lost to a reading the test chooses (`RtcAfterPowerCut`); kept through the firmware's reboots | ⚑ the board's time after a cut, [carte 16] |
| Motor drivers, encoders | SPI and encoder stubs: steps are counted, never lost; encoders read 0. The pulses on the STEP lines are counted from the pin levels the firmware writes ([The motors' steps](#the-motors-steps)) | `:GXM…#` driver readings are 0. Positions are exact to the step |
| ST4 inputs | never pressed | — |
| Serial1 receive buffer | 63 bytes, the Teensyduino core's 64-byte ring, which is not in the repository (contract [carte 2]); `Config::shc_rx_capacity` | ⚑ beyond it, bytes are lost |
| Serial1 transmit | instantaneous: a write never blocks the loop (contract [carte 3]) | ⚑ the loop is not slowed by sending 137 bytes |
| Serial1 closed | from power-on to the end of `setup()`, and from a reboot's start: bytes arriving then are lost; at a rate other than 57 600 (`:SBn#`) it carries nothing | ⚑ line silent 3.46 s after power-on, 4.46 s across a reboot (F4) |
| USB | always open (Teensy's USB serial ignores `begin`/`end`); its bytes wait during `setup()` and are served after | ⚑ no byte time, no receive limit |
| Teensyduino start-up, reboot | not modelled: `setup()` starts at power-on; a reboot is TeenAstroMainUnit.cpp's 1 s wait, then a new power-on with the same EEPROM (contract [carte 5], [carte 6]) | ⚑ no bytes on the line during a reboot |
| `:GVB#`, `:GVD#` | VERSION 240 (Teensy 3.2), the default of `FirmwareDef.h`; the date is the host build's | ⚑ `240#`; the build date |
| C types | `long` is 64 bits here, 32 on the board. `micros()` and `millis()` do not wrap (71 min and 49.7 days on the board), and an overflow of a 32-bit `long` would not happen here. `char` is unsigned, as on ARM (`-funsigned-char`); no fused multiply-add (`-ffp-contract=off`) | the patch covers the EEPROM; nothing else of the firmware reinterprets a `long` as bytes (searched) |
| Maths library | glibc's, not newlib's: trigonometry may differ in the last bit | — |
| Interrupt priorities | none: due timers fire one after the other, each to completion | — |

## Checklist of § 7

`7_Docs/degradation-sync-teenastro.md` § 7 lists what the fake mount must simulate. Each point has
its test in `tests/checklist.rs`, `point_NN_…`, run on the firmware.

| § 7 | How | Test |
|---|---|---|
| 1. Frame buffer and order | the firmware's own (`CommandSerial.cpp`, `Command.cpp`) | `point_01_one_frame_per_loop_turn_the_hand_controller_first`, `point_01_a_ready_frame_holds_its_channel_and_frames_run_in_order`, `point_01_a_frame_start_waits_for_the_next_hash_however_long` |
| 2. The lone `#` | the firmware's own | `point_02_a_lone_hash_runs_the_residue_and_answers_on_its_channel` |
| 3. The blocked loop, late replies | `hold_loop`; the firmware's own focuser blocks need a focuser, absent (above) | `point_03_a_held_loop_delays_the_reply_past_the_clients_timeout` |
| 4. Damage on the line, both ways | `tamper`, `cut_line` | `point_04_a_byte_lost_changed_or_added_towards_the_board`, `point_04_a_byte_lost_changed_or_added_towards_cyclops`, `point_04_a_cut_line_loses_what_enters_it` |
| 5. The restart: silence, then the reboot state, model valid or not | `restart(off)`: silence = off + 3.46 s; the model from the EEPROM | `point_05_a_restart_silences_the_line_then_returns_the_reboot_state` |
| 6. Any version, any name | `tamper` on the reply | `point_06_the_line_can_announce_another_version_and_name` |
| 7. Another client between two frames | `Port::Usb`, on the same clock | `point_07_another_client_acts_between_two_frames_of_cyclops` |
| 8. The effects on the shared state | the firmware's own | `point_08_home_reset_…`, `point_08_an_open_aa_session_…`, `point_08_a_star_session_…`, `point_08_a_side_request_…`, `point_08_the_spiral_flag_…` |
| 9. Sync, grace, safety; adjustable limits | the firmware's own; limits by `:Sh`, `:So`, `:SXL…` | `point_09_limits_are_set_and_the_safety_acts_after_the_grace`; `tests/findings.rs` |
| 10. The board's clock | the firmware's own, on the virtual timers | `point_10_sidereal_time_in_hundredths_drives_the_reported_ra_and_can_jump` |
| 11. The invisible flags | the firmware's own | `point_11_refraction_encoder_mode_and_altitude_limits_are_not_in_gxas` |
| 12. A GNSS, without then with a fix | `set_gnss`: the receiver is the harness's; its probe, its reading at home, the clock set once and the flags are the firmware's | `point_12_a_gnss_fix_sets_the_clock_once_at_home_and_its_flags_fall_away_from_home`, `point_12_a_receiver_that_appears_after_the_start_is_not_read_until_the_next_start`, `point_12_a_board_that_left_home_without_a_fix_sets_its_clock_once_back_home` |
| 13. The board's clock through a power cut | `Config::rtc_after_power_cut`: kept (the default) or lost | `point_13_the_clock_after_a_power_cut_is_kept_or_lost_as_the_test_sets_it` |
| 14. An action at the passage of a frame | `on_passage`: a frame on a port, a power cut, a held loop or a cut line, at the instant the k-th occurrence of a frame has passed a line towards the board | `point_14_an_action_at_the_passage_of_a_frame`, `point_14_the_kth_occurrence_holds_the_loop_cuts_a_line_or_restarts_the_board` |

Nothing of § 7 is absent. Five parts are produced by the harness rather than by the firmware: the
loop blocks of point 3, for want of a focuser; the other version of point 6, which the board
only announces with another firmware; the GNSS receiver of point 12, which is not the board; the
clock after a power cut of point 13, which depends on the board's backup supply, absent from
the repository; and the trigger of point 14, which is the test's hand, not the board's.

## Where the firmware disagrees with 7_Docs

Where a test found the firmware saying something else than `7_Docs/`, **the firmware is the
oracle**: the test holds it to what it does (`tests/findings.rs`). The contract
(`7_Docs/contrat-teenastro.md`) was revised for OPM on 2026-10-15 (#52): the points below that bear
on the contract are carried there, and each says where. Those that bear on the degradation
(`7_Docs/degradation-sync-teenastro.md`) are carried there by its revision of the same day (#56),
and each says where too. The facts of
revised contract that a reading could not settle, the alignment session above all, are held by
`tests/opm.rs`; the contract marks them `[test name]`. The facts its revision for the daemon's
liaison (#127) read in the code without a test, its H10 and its findings 25 to 28, are held by
`tests/liaison.rs` (#132), and marked the same way; point 5 below is what the GNSS of #132
corrected in it.

1. **F8 — the grace opens only when the sync starts a stopped tracking.** *Carried into the
   degradation: F8 (its table), § 4.3 step 9 and the parameter `‹surveillance suivi actif›`, S36, R6,
   trial D5; the contract states it already, § 4.7.* Degradation F8 says a sync suspends the safety
   for 10 s. The grace is opened in `startSideralTracking`, and only if tracking was stopped
   (`MountQueriesTracking.cpp:452-461`). If tracking already runs, a sync under the minimum altitude
   is followed by the stop and the altitude error within 0.25 s.
   *Test*: `f8_the_grace_opens_only_when_the_sync_starts_a_stopped_tracking`; the stopped case,
   which does wait 10 s: `f8_from_a_stopped_tracking_the_altitude_check_waits_10_s`.
2. **F8, S36 — an axis limit raises its error during the grace.** *Carried into the degradation:
   F8 (its table), § 4.3 step 5 and step 9, S36, R6, trial D5; the contract states it already,
   § 4.7.* F8 and S36 say that during the grace tracking continues
   and the error comes after. For an axis limit, the error is raised at once, by the safety check of
   the loop turn that runs the sync; only the stop of tracking waits for the end of the grace
   (`MountQueriesTracking.cpp:276-293`). For the altitude limit, both wait
   (`MountQueriesTracking.cpp:386-398`). S36's detection (« l'octet 4 ≠ 0 ou le suivi arrêté »)
   thus sees an axis limit at once. *Test*: `s36_an_axis_limit_raises_its_error_even_during_the_grace`.
3. **Contract § 4.5 — a target posed at home under the minimum altitude does not last.** *Carried
   into the contract: § 4.5, and its hypothesis H10, which adds that the alt-az target of a climb
   from home is wiped the same way
   (`h10_a_climb_from_a_home_below_the_minimum_altitude_is_refused`).* The contract said
   `:SrL`/`:SdL` change the target « et rien d'autre ». When the mount is at home and home is under
   the minimum altitude, the altitude check raises its error at each hundredth of a sidereal second,
   and the safety check that follows it in the same loop turn syncs a mount at home with an error at
   home again (`MountQueriesTracking.cpp:327-331`), which sets the target to 0/0
   (`MountParkHomeController.cpp:281-287`). The reply is still `1`, and the target read there is not
   the one posed. *Test*: `a_target_posed_at_home_below_the_minimum_altitude_is_wiped`.
4. **Timing that the documents do not give.** *Carried into the degradation: F8, « Les délais »,
   and S36.* The altitude check
   runs at each hundredth of a sidereal second, on an altitude refreshed every 0.2 sidereal second
   (`MountQueriesTracking.cpp:361-362`): a stop for altitude comes up to about 0.25 s after its
   cause, not on the next loop turn. The axis checks run on every turn.

5. **Contract § 5.3 and H7 — away from home, byte 3 bit 0 stays at 1.** *Carried into the
   contract: § 5.3, byte 3, and H7 (#132).* The contract said the GNSS flags, bits 0 to 4, are at
   0 away from home and park. Bit 0 is the receiver found at the start
   (`Command_GX.cpp:134` ; `Application.cpp:125-130`), not a reading: it stays at 1. Bits 1 to 4
   fall 2 s after the last fix read, as H7 says. *Test*:
   `point_12_a_gnss_fix_sets_the_clock_once_at_home_and_its_flags_fall_away_from_home`.

**Confirmed, where the documents only inferred [I]:**

- contract § 4.8, [carte 9]: after a `:MS#` refused with `5`, the next goto stops at once, far from
  its target (`a_goto_after_a_goto_refused_with_5_stops_at_once`). *Carried into the contract:
  § 4.8 and its finding 12 cite the test; [carte 9] keeps the first goto's part, which no test
  shows.*
- degradation § 9, point 2: byte 99 shows 0 and 1 only, back to 0 when the model closes
  (`point_08_an_open_aa_session_absorbs_the_next_two_syncs`). *Carried into the contract: § 5.3,
  byte 99, and § 6.2, step 5.*
- contract H10, « La règle générale », and § 9, finding 25: the safety erases the saved home
  (`h10_the_safety_erases_a_saved_home_that_carries_an_error`) and the saved park
  (`h10_the_safety_erases_a_saved_park_that_carries_an_error`); a park under the minimum altitude
  is lost when the 10 s of grace after power-on end
  (`h10_a_park_under_the_minimum_altitude_is_lost_when_the_grace_of_power_on_ends`), all in
  `tests/liaison.rs`. *Carried into the contract (#132).*
- contract § 9, finding 26: `:CU#` syncs and `:MU#` aims at the saved RA read in degrees, fifteen
  times too small (`su_saves_the_right_ascension_in_hours_and_cu_mu_read_it_in_degrees`).
  *Carried into the contract: finding 26 and § 13.2 (#132).*
- contract § 9, finding 27, and degradation F12: a `:Q#` during the arrival wait leaves a stop
  that stops the next goto at once; a sync between the two does not clear it
  (`a_q_during_the_arrival_wait_leaves_a_stop_that_stops_the_next_goto`). *Carried into the
  contract: finding 27 (#132).*
- contract § 9, finding 28: `:MF#` answers nothing on an alt-az mount
  (`mf_answers_nothing_on_an_altaz_mount`).
- degradation S63: a board that left home without a fix sets its clock from the GNSS once back
  home (`point_12_a_board_that_left_home_without_a_fix_sets_its_clock_once_back_home`).
- F4: the setup keeps `Serial1` closed 3.46 s, plus 1 s for a commanded reboot
  (`point_05_a_restart_silences_the_line_then_returns_the_reboot_state`). The Teensyduino
  start-up, which [carte 6] covers, is not in it. *Carried into the degradation: F4, S11, and
  § 7, point 5.*

**Held for the sync in the liaison** (#189). The study of the sync and the centring goto in the
liaison (E12, in the workshop, not in `7_Docs/`) read these facts in the firmware; each has its
test in `tests/sync.rs`, on the firmware, and the firmware does what the study says. The contract
will mark them `[test name]` with P3a, which carries them into `7_Docs/`:

- C4: a `:MS#` in the first 200 ms after a `:M@V#` is accepted (`0`), the spiral stays armed
  through the goto, and after the arrival it moves the axes again, at rate (guiding state 4), off
  the target just centred; past the 200 ms, `:MS#` is refused `7`
  (`ms_in_the_first_200_ms_of_a_spiral_is_accepted_and_the_spiral_resumes_after`).
- C1: one byte turns `:SrL…#` into `:SUL…#`, which writes the current position to the EEPROM as
  the user position (bytes 114-121, the RA in hours), into `:SnL…#`, which writes `L<value>` as
  the current site's name (bytes 48-61 on this board, site 1); both answer `1`, the target not
  posed (`one_byte_turns_srl_into_su_which_stores_the_user_position_and_answers_1`,
  `one_byte_turns_srl_into_sn_which_writes_the_site_name`).
- C2: one byte turns `:CM#` into `:CU#`, answered `N/A#` as `:CM#`: the target becomes the user
  position, its hours read as degrees (finding 26), and the mount is synced there
  (`one_byte_turns_cm_into_cu_which_poses_the_target_and_syncs`).
- C3: one byte turns `:MS#` into `:Mn#`: no reply, no goto, guiding state 3, and axis 2 still
  moving a minute later (`one_byte_turns_ms_into_mn_a_move_without_end`).
- C6: a target posed during a goto changes what `:GXAS#` reads, not where the goto goes
  (`the_goto_does_not_read_the_shared_target_after_its_start`).

**Held for the reads of the loop** (#202). The contract admits into its closed set (§ 3.1) the
reads the closed loop and the commissioning need: the motor angle and the consigne, the axis rates,
the board's time, the motor configuration, the hardware, the model, the stored drift. Each fact it
admits them on has its test in `tests/loop_reads.rs`, on the firmware, marked `[test name]` there.
Two of them are facts the inventory the ticket started from (the analysis of the 1.6.11 firmware by
the architect, outside this repository) did not say, carried into the contract (§ 9, findings 29
and 30; § 12, point 22):

- the motor angle is `pos` plus the position in the backlash, and a guide pulse that reverses an
  axis, or `:SXMB`, moves that position without a step: the angle drops the backlash
  (`a_backlash_write_or_a_reversing_guide_pulse_moves_the_backlash_position_without_a_step`);
- `:GXCS#` carries the backlash in arc seconds and its rate in times sidereal, where the firmware's
  comment says steps and steps a second
  (`gxcs_carries_the_backlash_in_arc_seconds_and_its_rate_in_times_sidereal_not_in_steps`).

`:GVb#` and `:GVB#` answer the constants the fake mount compiles the firmware with, `AxisDriver` 3
(the TMC5160) and `VERSION` 240, not what a given board answers (contract [carte 24]).

## What a frame of Cyclops changed by one byte becomes

The residue R15 of the study E12 (§ 6.3): the board dispatches on the first letters of a frame
(`Command.cpp:93-113`, then `command[1]`, then `command[2..]` for `:GX…` and `:SX…`), so a letter
changed on the line can make another command. `tests/sieve.rs`,
`r15_a_frame_of_cyclops_changed_by_one_byte_becomes_what_the_readme_lists`, changes each byte of
the command part of Cyclops's frames to each other value, one byte at a time, and compares the
board before and after. **This section is its list: the test fails if what it observes and the
tables below differ.** It is not the contract: P3a carries what Cyclops must do of it into
`7_Docs/`.

- **The domain.** The fourteen reads of the closed set that the liaison sends (contract § 3),
  each byte between the `:` and the `#` — the commissioning's among them, `:GVb#`, `:GVB#` and
  `:GXCS#` (§ 3.1, #363, #370); the other reads of § 3.1 (#202) enter the sieve with the operation
  that sends them; the write frames of Cyclops, today and for point 3 — `:SXRr,<hex16>#` and
  `:SXRd,<hex16>#` (K4) with ρ or δ = 0.5 in canonical form, `:SrL123.456789012#`,
  `:SdL+30.000000000#`, `:CM#`, `:MS#` (contract §§ 4.5 to 4.10) — each byte before the first digit
  or comma, the sign of `:SdL` included. A digit changed is another value, which the set E covers.
  The values `:`, `#` and 0x06 are left to S09 (degradation § 5): frame effects, not commands.
  Each position takes the 252 other values: 17 388 variants. *Position* counts from the `:`, at 0.
- **What is compared**, for each variant against a board that did not receive it, at the same
  instants: the reply on the hand-controller line; the EEPROM; `:GXAS#` 250 ms and 450 ms after
  the variant, and the thirteen other reads of the closed set (`:GXCS#` among them: the motors,
  the stored rates, the limits); the axes' steps (`:GXDP0#`, `:GXDP1#`,
  on the USB port); a `:GVP#` on the hand-controller line; the
  board's own reboots.
- **The classes**, the first that applies (the human's arbitration, 2026-10-18): **1 movement** —
  a goto, a park, a guiding state or guided axes read, or the pointing crossing the sky faster
  than tracking can (more than 10″ in 200 ms beyond the control's); **2 EEPROM write**; **3 action
  on the state** — any read differs, without an EEPROM write; **4 read without effect** — a reply,
  and nothing differs; **5 refused** — no reply, or `0`, `0#`, `#`, and nothing differs.
- **The known state.** Alt-az, latitude 45°, past the grace of power-on, synced Cyclops's way at
  hour angle 1 h west and declination 30°, tracking; then another client's target T0, 2 h east at
  50° (contract § 6.2): the target is not the position, so a sync or a goto on it is a change
  whenever it comes. On this board, as the firmware leaves it at its first start, sites 0 and 1
  have names and site 2 has none, which is why `:GOP#` writes the EEPROM (`Command_G.cpp:167-182`)
  and `:GMP#` and `:GNP#` do not; the current site is site 1.
- **Each variant from the known state.** Variants run one after the other on one board, in slots
  of fixed duration, and a control board built by the same calls runs the same slots without
  them: the firmware being deterministic, a variant without effect leaves the two boards reading
  the same bytes. A variant that shows a difference is played again alone, in the first slot of a
  freshly built board, which gives its class and its effect; then the board is rebuilt. Each chunk
  of 128 variants starts on a fresh board, so a variant's slot depends on the domain, not on the
  host's threads (the same tables with 1, 3 and 8 threads). **What this does not show**: a
  variant whose effect no read of the list sees (a RAM state outside `:GXAS#` and the closed set,
  as a side requested by `:Sm`), and an effect that would depend on the instant within its chunk
  (a slot is 0.46 s, a chunk at most 59 s): a variant without difference at its slot is not played
  again at the first.
- **What it says beyond E12's C1 to C3.** `:SdL…#` changed at its `S` is `:Td…#`, which stops
  tracking; `:CM#` gives `:CS#` (a sync) and `:RM#` (the guide rate), besides E12's `:CU#` and
  `:CA#`; `:MS#` gives `:CS#` (a sync), `:TS#` (the tracking mode) and `:M@#` (a spiral armed, of
  field 0, which does not move), besides E12's moves and gotos; every `:GX…#` and `:SX…#` frame
  changed at its first letter into `$` is `:$X…#`, which reinitialises the motors
  (`Command_dollar.cpp:22-26`), and every read changed at its second into `O` is `:GO…#`, which
  writes the name of an unnamed site 2; `:SXR…` changed at its axis letter writes the stored rates
  (`:SXR0`, `:SXRA`, `:SXRD`, `:SXRX`) or poses another offset (`:SXRd`, `:SXRr`, `:SXRh`). 243 of the 266 variants of class 3 are the sign of `:SdL`,
  which poses another declination: E's ground. Since TeenAstro's patch 0005 (#329), `:GXAS#`
  changed at its position 3 into `D` is `:GXDS#`, the snapshot of the axes: a read without effect,
  class 4, where the bare 1.6.12 refused it; `:SXRr` and `:SXRd` changed at their axis letter into
  `L` are `:SXRL` with a hexadecimal value, refused (`0`) as before, the lease of patch 0004 taking
  decimal digits only. The reads of the commissioning (#370) bring nothing new: `:GVb#`, `:GVB#`
  and `:GXCS#` changed at their second letter into `O` are `:GO…#`, class 2, as every read;
  `:GXCS#` changed at its first into `$` is `:$X…#`, class 3, as every `:GX…#`; of the others,
  32 of each frame are reads without effect, and the rest refused. Since `:GXCS#` is among the reads compared,
  the stored rates that `:SXR0`, `:SXRA`, `:SXRD`, `:SXRX` write show in it too.

<!-- sieve:begin (written by tests/sieve.rs with CYCLOPS_SIEVE_BLESS=1; the test holds it) -->
| Frame | Positions | Variants | 1 movement | 2 EEPROM | 3 state | 4 read | 5 refused |
|---|---|---|---|---|---|---|---|
| `:GVP#` | 1-3 | 756 | 0 | 1 | 0 | 32 | 723 |
| `:GVN#` | 1-3 | 756 | 0 | 1 | 0 | 35 | 720 |
| `:GXAS#` | 1-4 | 1008 | 0 | 1 | 1 | 50 | 956 |
| `:Gtf#` | 1-3 | 756 | 0 | 1 | 0 | 280 | 475 |
| `:Ggf#` | 1-3 | 756 | 0 | 1 | 0 | 280 | 475 |
| `:GXrg#` | 1-4 | 1008 | 0 | 1 | 1 | 31 | 975 |
| `:GXrt#` | 1-4 | 1008 | 0 | 1 | 1 | 31 | 975 |
| `:GXEO#` | 1-4 | 1008 | 0 | 1 | 1 | 33 | 973 |
| `:GXAn#` | 1-4 | 1008 | 0 | 1 | 1 | 48 | 958 |
| `:GXAr#` | 1-4 | 1008 | 0 | 1 | 1 | 48 | 958 |
| `:GXAf#` | 1-4 | 1008 | 0 | 1 | 1 | 47 | 959 |
| `:GVb#` | 1-3 | 756 | 0 | 1 | 0 | 32 | 723 |
| `:GVB#` | 1-3 | 756 | 0 | 1 | 0 | 32 | 723 |
| `:GXCS#` | 1-4 | 1008 | 0 | 1 | 1 | 32 | 974 |
| `:SXRr,<hex16>#` | 1-4 | 1008 | 0 | 5 | 3 | 6 | 994 |
| `:SXRd,<hex16>#` | 1-4 | 1008 | 0 | 5 | 3 | 6 | 994 |
| `:SrL<ra>#` | 1-3 | 756 | 0 | 5 | 0 | 1 | 750 |
| `:SdL<dec>#` | 1-4 | 1008 | 0 | 5 | 245 | 1 | 757 |
| `:CM#` | 1-2 | 504 | 0 | 0 | 4 | 1 | 499 |
| `:MS#` | 1-2 | 504 | 6 | 0 | 3 | 4 | 491 |
| **all** | | 17388 | 6 | 34 | 266 | 1030 | 16052 |

| Frame | Position | Value | Command reached | Class | Effect observed |
|---|---|---|---|---|---|
| `:GVP#` | 2 | 0x4f `O` | `:GO` | 2 | EEPROM 75-80 |
| `:GVN#` | 2 | 0x4f `O` | `:GO` | 2 | EEPROM 75-80 |
| `:GXAS#` | 1 | 0x24 `$` | `:$X` | 3 | RA, Dec, az, LST; axis steps |
| `:GXAS#` | 2 | 0x4f `O` | `:GO` | 2 | EEPROM 75-80 |
| `:Gtf#` | 2 | 0x4f `O` | `:GO` | 2 | EEPROM 75-80 |
| `:Ggf#` | 2 | 0x4f `O` | `:GO` | 2 | EEPROM 75-80 |
| `:GXrg#` | 1 | 0x24 `$` | `:$X` | 3 | RA, Dec, az, LST; axis steps |
| `:GXrg#` | 2 | 0x4f `O` | `:GO` | 2 | EEPROM 75-80 |
| `:GXrt#` | 1 | 0x24 `$` | `:$X` | 3 | RA, Dec, az, LST; axis steps |
| `:GXrt#` | 2 | 0x4f `O` | `:GO` | 2 | EEPROM 75-80 |
| `:GXEO#` | 1 | 0x24 `$` | `:$X` | 3 | RA, Dec, az, LST; axis steps |
| `:GXEO#` | 2 | 0x4f `O` | `:GO` | 2 | EEPROM 75-80 |
| `:GXAn#` | 1 | 0x24 `$` | `:$X` | 3 | RA, Dec, az, LST; axis steps |
| `:GXAn#` | 2 | 0x4f `O` | `:GO` | 2 | EEPROM 75-80 |
| `:GXAr#` | 1 | 0x24 `$` | `:$X` | 3 | RA, Dec, az, LST; axis steps |
| `:GXAr#` | 2 | 0x4f `O` | `:GO` | 2 | EEPROM 75-80 |
| `:GXAf#` | 1 | 0x24 `$` | `:$X` | 3 | RA, Dec, az, LST; axis steps |
| `:GXAf#` | 2 | 0x4f `O` | `:GO` | 2 | EEPROM 75-80 |
| `:GVb#` | 2 | 0x4f `O` | `:GO` | 2 | EEPROM 75-80 |
| `:GVB#` | 2 | 0x4f `O` | `:GO` | 2 | EEPROM 75-80 |
| `:GXCS#` | 1 | 0x24 `$` | `:$X` | 3 | RA, Dec, az, LST; axis steps |
| `:GXCS#` | 2 | 0x4f `O` | `:GO` | 2 | EEPROM 75-80 |
| `:SXRr,<hex16>#` | 1 | 0x24 `$` | `:$X` | 3 | RA, Dec, az; axis steps |
| `:SXRr,<hex16>#` | 2 | 0x55 `U` | `:SU` | 2 | EEPROM 114-121 |
| `:SXRr,<hex16>#` | 4 | 0x30 `0` | `:SXR0` | 2 | EEPROM 122; `:GXCS#` |
| `:SXRr,<hex16>#` | 4 | 0x41 `A` | `:SXRA` | 2 | EEPROM 129; `:GXCS#` |
| `:SXRr,<hex16>#` | 4 | 0x44 `D` | `:SXRD` | 2 | EEPROM 128; `:GXCS#` |
| `:SXRr,<hex16>#` | 4 | 0x58 `X` | `:SXRX` | 2 | EEPROM 125-127; `:GXCS#` |
| `:SXRr,<hex16>#` | 4 | 0x64 `d` | `:SXRd` | 3 | tracking mode, RA, Dec, alt, az, δ; axis steps |
| `:SXRr,<hex16>#` | 4 | 0x68 `h` | `:SXRh` | 3 | tracking mode, RA, Dec, alt, az, ρ; axis steps |
| `:SXRd,<hex16>#` | 1 | 0x24 `$` | `:$X` | 3 | RA, Dec, az; axis steps |
| `:SXRd,<hex16>#` | 2 | 0x55 `U` | `:SU` | 2 | EEPROM 114-121 |
| `:SXRd,<hex16>#` | 4 | 0x30 `0` | `:SXR0` | 2 | EEPROM 122; `:GXCS#` |
| `:SXRd,<hex16>#` | 4 | 0x41 `A` | `:SXRA` | 2 | EEPROM 129; `:GXCS#` |
| `:SXRd,<hex16>#` | 4 | 0x44 `D` | `:SXRD` | 2 | EEPROM 128; `:GXCS#` |
| `:SXRd,<hex16>#` | 4 | 0x58 `X` | `:SXRX` | 2 | EEPROM 125-127; `:GXCS#` |
| `:SXRd,<hex16>#` | 4 | 0x68 `h` | `:SXRh` | 3 | tracking mode, RA, Dec, alt, az, ρ; axis steps |
| `:SXRd,<hex16>#` | 4 | 0x72 `r` | `:SXRr` | 3 | tracking mode, RA, Dec, alt, az, ρ; axis steps |
| `:SrL<ra>#` | 2 | 0x4d `M` | `:SM` | 2 | EEPROM 21-34 |
| `:SrL<ra>#` | 2 | 0x4e `N` | `:SN` | 2 | EEPROM 48-61 |
| `:SrL<ra>#` | 2 | 0x4f `O` | `:SO` | 2 | EEPROM 75-88 |
| `:SrL<ra>#` | 2 | 0x55 `U` | `:SU` | 2 | EEPROM 114-121 |
| `:SrL<ra>#` | 2 | 0x6e `n` | `:Sn` | 2 | EEPROM 48-61 |
| `:SdL<dec>#` | 1 | 0x54 `T` | `:Td` | 3 | tracking, RA, Dec, alt, az; axis steps |
| `:SdL<dec>#` | 2 | 0x4d `M` | `:SM` | 2 | EEPROM 21-25, 27-34 |
| `:SdL<dec>#` | 2 | 0x4e `N` | `:SN` | 2 | EEPROM 48-61 |
| `:SdL<dec>#` | 2 | 0x4f `O` | `:SO` | 2 | EEPROM 75-88 |
| `:SdL<dec>#` | 2 | 0x55 `U` | `:SU` | 2 | EEPROM 114-121 |
| `:SdL<dec>#` | 2 | 0x6e `n` | `:Sn` | 2 | EEPROM 48-61 |
| `:SdL<dec>#` | 2 | 0x72 `r` | `:Sr` | 3 | target RA |
| `:SdL<dec>#` | 4 | 0x00 | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x01 | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x02 | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x03 | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x04 | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x05 | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x07 | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x08 | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x09 | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x0a | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x0b | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x0c | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x0d | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x0e | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x0f | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x10 | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x11 | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x12 | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x13 | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x14 | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x15 | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x16 | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x17 | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x18 | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x19 | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x1a | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x1b | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x1c | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x1d | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x1e | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x1f | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x20 | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x21 `!` | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x22 `"` | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x24 `$` | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x25 `%` | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x26 `&` | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x27 `'` | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x28 `(` | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x29 `)` | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x2a `*` | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x2c `,` | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x2d `-` | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x2e `.` | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x2f `/` | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x30 `0` | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x3b `;` | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x3c `<` | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x3d `=` | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x3e `>` | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x3f `?` | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x40 `@` | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x41 `A` | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x42 `B` | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x43 `C` | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x44 `D` | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x45 `E` | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x46 `F` | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x47 `G` | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x48 `H` | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x49 `I` | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x4a `J` | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x4b `K` | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x4c `L` | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x4d `M` | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x4e `N` | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x4f `O` | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x50 `P` | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x51 `Q` | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x52 `R` | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x53 `S` | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x54 `T` | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x55 `U` | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x56 `V` | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x57 `W` | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x58 `X` | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x59 `Y` | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x5a `Z` | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x5b `[` | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x5c `\` | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x5d `]` | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x5e `^` | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x5f `_` | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x60 | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x61 `a` | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x62 `b` | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x63 `c` | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x64 `d` | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x65 `e` | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x66 `f` | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x67 `g` | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x68 `h` | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x69 `i` | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x6a `j` | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x6b `k` | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x6c `l` | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x6d `m` | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x6e `n` | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x6f `o` | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x70 `p` | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x71 `q` | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x72 `r` | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x73 `s` | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x74 `t` | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x75 `u` | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x76 `v` | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x77 `w` | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x78 `x` | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x79 `y` | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x7a `z` | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x7b `{` | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x7c | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x7d `}` | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x7e `~` | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x7f | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x80 | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x81 | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x82 | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x83 | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x84 | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x85 | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x86 | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x87 | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x88 | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x89 | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x8a | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x8b | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x8c | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x8d | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x8e | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x8f | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x90 | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x91 | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x92 | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x93 | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x94 | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x95 | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x96 | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x97 | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x98 | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x99 | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x9a | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x9b | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x9c | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x9d | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x9e | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0x9f | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0xa0 | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0xa1 | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0xa2 | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0xa3 | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0xa4 | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0xa5 | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0xa6 | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0xa7 | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0xa8 | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0xa9 | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0xaa | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0xab | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0xac | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0xad | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0xae | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0xaf | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0xb0 | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0xb1 | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0xb2 | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0xb3 | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0xb4 | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0xb5 | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0xb6 | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0xb7 | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0xb8 | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0xb9 | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0xba | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0xbb | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0xbc | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0xbd | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0xbe | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0xbf | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0xc0 | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0xc1 | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0xc2 | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0xc3 | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0xc4 | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0xc5 | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0xc6 | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0xc7 | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0xc8 | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0xc9 | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0xca | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0xcb | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0xcc | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0xcd | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0xce | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0xcf | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0xd0 | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0xd1 | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0xd2 | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0xd3 | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0xd4 | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0xd5 | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0xd6 | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0xd7 | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0xd8 | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0xd9 | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0xda | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0xdb | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0xdc | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0xdd | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0xde | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0xdf | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0xe0 | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0xe1 | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0xe2 | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0xe3 | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0xe4 | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0xe5 | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0xe6 | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0xe7 | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0xe8 | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0xe9 | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0xea | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0xeb | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0xec | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0xed | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0xee | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0xef | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0xf0 | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0xf1 | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0xf2 | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0xf3 | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0xf4 | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0xf5 | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0xf6 | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0xf7 | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0xf8 | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0xf9 | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0xfa | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0xfb | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0xfc | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0xfd | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0xfe | `:Sd` | 3 | target Dec |
| `:SdL<dec>#` | 4 | 0xff | `:Sd` | 3 | target Dec |
| `:CM#` | 1 | 0x52 `R` | `:RM` | 3 | guide rate |
| `:CM#` | 2 | 0x41 `A` | `:CA` | 3 | RA, Dec, alt, az; axis steps |
| `:CM#` | 2 | 0x53 `S` | `:CS` | 3 | RA, Dec, alt, az; axis steps |
| `:CM#` | 2 | 0x55 `U` | `:CU` | 3 | RA, Dec, alt, az, target RA, target Dec; axis steps |
| `:MS#` | 1 | 0x43 `C` | `:CS` | 3 | RA, Dec, alt, az; axis steps |
| `:MS#` | 1 | 0x54 `T` | `:TS` | 3 | tracking mode, ρ |
| `:MS#` | 2 | 0x40 `@` | `:M@` | 3 | spiral |
| `:MS#` | 2 | 0x41 `A` | `:MA` | 1 | goto; RA, Dec, alt, az, LST; axis steps |
| `:MS#` | 2 | 0x55 `U` | `:MU` | 1 | goto; RA, Dec, alt, az, LST, target RA, target Dec; axis steps |
| `:MS#` | 2 | 0x65 `e` | `:Me` | 1 | guiding state 3; RA, Dec, az; axis steps |
| `:MS#` | 2 | 0x6e `n` | `:Mn` | 1 | guiding state 3; RA, Dec, alt; axis steps |
| `:MS#` | 2 | 0x73 `s` | `:Ms` | 1 | guiding state 3; RA, Dec, alt, az; axis steps |
| `:MS#` | 2 | 0x77 `w` | `:Mw` | 1 | guiding state 3; RA, Dec, az; axis steps |
<!-- sieve:end -->

## Layout, build, licence

```
fake-mount/
  Cargo.toml, build.rs   the crate; build.rs compiles board/board.cpp with the host's C++ compiler
  src/lib.rs             Board, Link: the harness, on the Rust side
  src/bin/               cyclops-fake-mount-bridge: the ports on TCP, for the hand controller's suites
  board/board.cpp        the firmware as one translation unit, its scheduler, its pipe protocol
  board/shim/            the Arduino/Teensy core on virtual time (derived from TeenAstroEmulator/shim),
                         the GNSS receiver and its NMEA parser
  upstream/              TeenAstro's files, at their upstream paths, and its LICENSE
  upstream-manifest.txt  each file of upstream/ and its upstream blob id, or the patch that creates it
  upstream-blobs/        the upstream blob of each file a patch touches, named by its id (the check's)
  patches/               Cyclops's patch to the firmware, with its reason; TeenAstro's 0004 and 0005
  tests/                 wire.rs (end to end), checklist.rs (§ 7), findings.rs (vs 7_Docs),
                         opm.rs (the contract's OPM facts), liaison.rs (its facts for the liaison),
                         rate_offset.rs (the rate offset on the axes), sync.rs (E12's facts for
                         the sync), sieve.rs (R15: a frame changed by one byte), guiding.rs
                         (1.6.12: a guide's target advanced in the interrupt), steps.rs (the
                         motors' steps, #239), loop_reads.rs (the reads of the loop, #202),
                         lease.rs and axes_snapshot.rs (the patches 0004 and 0005, #329)
```

- **Process boundary.** The board runs as a child process, one per power-on. It is driven over its
  stdin and stdout by a line protocol described at the top of `board/board.cpp`. A restart is a
  new process: the board's RAM, which the firmware keeps in globals and function statics, is new.
  No `unsafe` and no FFI: the workspace's `unsafe_code = "forbid"` holds.
- **Build.** `build.rs` needs a C++14 compiler (`c++`, or CXX, CXX_<host>, HOST_CXX). The build
  takes about 4 s. When the crate is built for another target than the host (`ci/build-pi.sh`,
  for aarch64), nothing is compiled: the board runs only on the host that runs the tests.
- **Run alone**, from `4_Firmware/`: `cargo test --locked -p cyclops-fake-mount`; the upstream
  check, `bash ci/fake-mount-upstream.sh` (offline), its tests
  `bash ci/tests/fake-mount-upstream_test.sh`, its values refreshed from the workshop's copy of
  TeenAstro, `bash ci/fake-mount-upstream.sh refresh <TREE>`.
- **Licence.** The firmware is GPL-3.0-or-later (`upstream/LICENSE`,
  `upstream/TeenAstroMainUnit/license.txt`), copied with its notices. The shim derives from
  TeenAstro's emulator, under the same `LICENSE`. The crate is the workspace's GPL-3.0-only. The
  firmware is compiled into its own program; nothing of it is linked into Rust. No Rust
  dependency is added.
