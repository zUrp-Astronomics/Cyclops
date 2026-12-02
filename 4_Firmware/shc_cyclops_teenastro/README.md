# shc_cyclops_teenastro — TeenAstro's hand controller, on Linux, on the OLED HAT

**Date** : 2026-10-16
**Dernière révision** : 2026-11-14
**Statut** : actif — the hand controller of the TeenAstro mount, ported to the Pi; built and tested in CI on the host (simulated HAT); in the hand controller's image (#109), straight on the mount's UART, not yet built nor tried on a card
**Référencé par** : `CLAUDE.md`, `4_Firmware/README.md`, `4_Firmware/liaison/README.md`, `7_Docs/contrat-socket-liaison.md`, `4_Firmware/ci/shc.sh`, `4_Firmware/ci/shc-upstream.sh`, `4_Firmware/ci/shc-upstream-test.sh`, `4_Firmware/image/README.md`, `4_Firmware/image/br2-external/package/shc-cyclops-teenastro/`, `.gitea/workflows/ci.yml` (job `shc`)

TeenAstro's own hand controller, `TeenAstroSHC` at commit `efe66bd` (1.6.11), compiled for Linux
without rewriting its code. On the Pi Zero 2 W it draws on the SH1106 of the Waveshare 1.3" OLED
HAT and is driven by its joystick; the user keeps everything the hand controller offers: moving the
tube, its menus, the GNSS state, the time and site settings. It reaches the mount through **a
relay**, which alone holds the wire to the board: **the liaison's** (`../liaison/`, #147, « The relay
of the hand controller »), which the product image runs (`127.0.0.1:4031`, the default of
`--relay HOST:PORT`). Until #334 it could also be the INDI driver's relay, in the `ost` image; the
driver left the tree at #364 (its last state: commit `8b1c9f1`). For the trial of the hand controller's image (#109,
`../image/README.md`) it speaks **straight on the board's hand-controller port**, the Pi's UART, as
on its own board, with upstream's delays ([The line on the board's port](#the-line-on-the-boards-port-109)). The product image
carries that build too, for **the supervisor's fallback**: once the liaison does not hold, the hand
controller alone on the UART, `--serial`, until the next boot (`../image/README.md`, « The
fallback », `7_Docs/contrat-superviseur.md` § 7, #376).

- [What runs, and what does not](#what-runs-and-what-does-not)
- [Layout](#layout)
- [Build and run](#build-and-run)
- [The HAT](#the-hat)
- [The line: the relay, and the delays](#the-line-the-relay-and-the-delays)
- [The line on the board's port (#109)](#the-line-on-the-boards-port-109)
- [ESP.reset(), the EEPROM](#espreset-the-eeprom)
- [The upstream copy, its two patches, the fonts](#the-upstream-copy-its-two-patches-the-fonts)
- [The shims](#the-shims)
- [Tests](#tests)
- [What upstream does that shows here](#what-upstream-does-that-shows-here)
- [Dependencies and licences](#dependencies-and-licences)

## What runs, and what does not

- **The hand controller's code, as it is**: `upstream/TeenAstroSHC/` and the libraries it compiles,
  copied from TeenAstro at `efe66bd`, checked against the copy of it the project's workshop keeps
  (`../ci/shc-upstream.sh`), with two patches only (below). Built as for its Wemos D1 mini (`ARDUINO_ESP8266_WEMOS_D1MINI`, as upstream's
  own emulator defines it), in French, the default of `LANGUAGE` (`TeenAstroLanguage.h`).
- **The entry** (`src/main.cpp`) does what `TeenAstroSHC.ino` does, and one thing more: one
  `LX200Client`, one `SmartHandController`, one `TeenAstroMountStatus`, `setup()` with the HAT's
  pins and screen model, then `update()` forever. **It pushes neither time nor site** to the mount:
  the board's hand controller does not (`TeenAstroSHC.ino:40-63`), and Cyclops reads the date, the
  time and the site and never writes them (`7_Docs/contrat-teenastro.md`, H7). Upstream's emulator entry pushes the PC's time
  (`TeenAstroEmulator/emu/shc_emu.cpp:887-899`): it is not taken. **The one thing more**: when
  `setup()` has not identified the main unit — it gives up after ten attempts
  (`SmartController.cpp:101-113`) and returns without pages, where the board's hand controller then
  waits to be powered again — the program logs it (`shc: the main unit was not identified …`) and
  restarts itself, as `ESP.reset()` does ([below](#espreset-the-eeprom)), until the main unit
  answers (#109). A mount switched on after the hand controller is taken at the next `setup()`.
- **Not built with `EMU_SHC`**: that option sends `:EW1#`/`:EW0#`, which the real board leaves
  unanswered.
- **Out of scope**: the hand controller's wifi (the ESP8266's: a stub, always off) and the focuser
  (F and f are absent; the startup's focuser probe, `:Fa#`, goes unanswered).
- **The HAT belongs to the hand controller** for now: the OPM mode, which will share it, is the OPM
  ticket's.

## Layout

```
shc_cyclops_teenastro/
  Makefile               builds the program, the units' tests (pin table, journal, shims), the suites; `make check`
  src/main.cpp           the entry (TeenAstroSHC.ino's), the options, the restart
  src/numbers.*          the numbers of the command line and the environment, read whole and in range
  src/journal.*          the journal: its lines queued, written by a thread of its own, the losses counted
  src/hat.*              the HAT's pin table, and the backend chosen at run time
  src/hat_linux.cpp      the backend on the Pi: spidev and the GPIO character device
  src/hat_sim.cpp        the simulated HAT the tests drive (an SH1106 and eight keys)
  src/screen_text.cpp    the screen's text, caught on its way into U8g2 (for the simulated HAT)
  src/line.h             the line, either one: what LX200Client speaks on, and Serial.end() closes
  src/relay_link.*       the line to the liaison's relay, over TCP (--relay)
  src/serial_link.*      the line straight on the board's port, a serial device (--serial, #109)
  src/gpio_v2.h          the GPIO character device's v2 interface, when the toolchain's headers lack it
  shim/                  what the hand controller needs of Arduino, ESP8266 and U8x8lib on Linux
  upstream/              TeenAstro's code at efe66bd (hand controller, libraries, U8g2), and LICENSE
  upstream-manifest.txt  each file of upstream/ and its upstream blob id
  patches/               the two patches applied to upstream/, each with its motive
  fonts/                 the fonts the hand controller uses, extracted from U8g2's u8g2_fonts.c
  tests/                 hat_tests.cpp (the pin table, the linux backend refused); journal_tests.cpp (the journal);
                         unit_tests.cpp (dtostrf, the EEPROM's commit, the numbers, the options refused);
                         harness.* and shc_rig.* (what the suites stand on: the runner, the processes,
                         the proxy, the program driven);
                         liaison_tests.cpp (the program through the liaison, #147, #364),
                         serial_tests.cpp (the program of `make serial` on a pseudo-terminal, #109)
```

## Build and run

A C and C++ compiler and the Linux headers, nothing else: `make -C 4_Firmware/shc_cyclops_teenastro`
gives `build/shc_cyclops_teenastro` (the relay's delays, 4 000 ms), `build/hat_tests`,
`build/journal_tests` and `build/unit_tests`; `make
serial` gives `build/serial/shc_cyclops_teenastro`, the same program with **upstream's delays** (30
ms, 80 ms for `:GXAS#`: `LX200Client.h:28-30`), for the board's port itself (#109). `CC`, `CXX`,
`CFLAGS` and `CXXFLAGS` on make's command line build it for another machine: the hand controller's
image builds `make serial` so, with Buildroot's aarch64 toolchain
(`../image/br2-external/package/shc-cyclops-teenastro/`). The delays are compiled in: the two
builds are two programs, each in its own directory, and `--print-config` says which is which.

```
shc_cyclops_teenastro [--relay HOST:PORT | --serial DEVICE] [--eeprom FILE] [--hat linux|sim]
                      [--sim-control PORT]
shc_cyclops_teenastro --print-config
```

| Option | Default | What |
|---|---|---|
| `--relay` | `127.0.0.1:4031` | the line: the liaison's relay (`cyclops-liaison --relay`, `127.0.0.1:4031` by default). `HOST` is an IPv4 address, never a name: no resolver, no DNS to wait for (#392; the liaison's relay is on the loopback only). 9999, the default until #364, was the INDI driver's relay's; it is a port of the apps now, which the liaison refuses for its relay |
| `--serial` | | the line: the board's hand-controller port on this serial device, at 57 600 bauds 8N1 (the hand controller's image: `/dev/ttyAMA0`); not with `--relay` |
| `--eeprom` | `shc-eeprom.bin` | the hand controller's EEPROM, a file; its place in the image is the image ticket's |
| `--hat` | `linux` | `linux`: the Pi's SPI and GPIO; `sim`: the simulated HAT, with `--sim-control` |
| `--print-config` | | the version, the delays, the serial line's rate, the pin table and the lines requested, then exit |

It logs its journal (`shc: …`) on stdout and stderr, line by line. `CYCLOPS_SHC_TRACE` set in its
environment logs every frame it writes.

**Its numbers are read whole and in range** (#392, `src/numbers.*`): a port, `--relay`'s or
`--sim-control`'s, is 1 to 65535, its digits and nothing else (`4031x`, `65536`, `0`, an empty port
are refused, with status 2 and a line that says it — `atoi` took `4031x` for 4031, and a value past
`int` was undefined behaviour); `CYCLOPS_SHC_RESTARTS`, the count the program passes to itself
across its restarts, is 0 to `INT_MAX`: any other value is said (`shc: CYCLOPS_SHC_RESTARTS=… is not
a count …: taken as 0`) and taken as 0, and the count stops at `INT_MAX`.

**Its journal never kills it nor holds it** (#383, `src/journal.*`). On both images its stdout and
stderr go to BusyBox's `logger` (the product image's `/usr/lib/cyclops/run`: a FIFO; the hand
controller's image's `shc-run`: a pipe). A line is put in a queue bounded at 64 KiB and the caller
returns; one thread of the journal's own writes the lines, in their order, each to its stream,
with `write(2)`; SIGPIPE is ignored from the program's start. **The `logger` dead**: the writes fail
(`EPIPE`), the lines are lost and counted, and the hand controller goes on relaying the keys — no
SIGPIPE, so no restart and no `setup()` again, nothing of the EEPROM lost that was not committed;
the journal stays dead until the program starts again (`shc-run` starts a new `logger` with it).
**The `logger` held**: the pipe fills, then the queue; the lines past it are lost and counted, and
the main loop never waits. Once the `logger` reads again, the first line written is preceded by
`shc: journal: <n> lines lost`, the count since the last line written. Before an exit or the
restart's `exec`, the last lines are given 200 ms at most. `--print-config`'s answer is not the
journal: it is written on stdout directly, and the program ends. `journal_tests` holds the journal
alone on a pipe held then dead, the loss line and its count included ([Tests](#tests)); `journal_dead`
and `journal_held` hold the program with it.

## The HAT

The pins are those of Waveshare's manual and schematic, confirmed by ticket #100 (`src/hat.h`;
`tests/hat_tests.cpp` holds them against the ticket's, written there by hand):

| | GPIO | The hand controller |
|---|---|---|
| screen SCLK, MOSI, CS | 11, 10, 8 (SPI0, CE0) | the SH1106, `/dev/spidev0.0` |
| screen DC, RST | 24, 25 | outputs |
| joystick click | 13 | **Shift** |
| joystick up, down | 6, 19 | **N**, **S** |
| joystick left, right | 5, 26 | **E**, **W** (the hand controller's convention: left = E) |
| KEY1, KEY2, KEY3 | 21, 20, 16 | free: not requested, no frame (Cyclops's, later) |
| F, f | — | absent (`-1`: OneButton does not read it) |

The keys are active low and the HAT has no pull-up: every button line is requested **with the Pi's
internal pull-up** (`OneButton(pin, true, true)`, `TeenAstroPad.cpp:246`: active low, `INPUT_PULLUP`).
Nothing touches GPIO 14 and 15 (the mount's UART).

The devices follow from that wiring and are not options: the screen on `/dev/spidev0.0` (SPI0,
CE0), the lines on `/dev/gpiochip0` (the Pi's GPIO controller: line offset = BCM number) —
`SPI_DEVICE` and `GPIO_CHIP` in `src/hat.h`, printed by `--print-config`. `--spi` and `--gpiochip`,
which nothing passed, are gone (#273).

**How to hold the HAT, and the screen's way** (#117). The joystick's table above is the one that
holds (ticket #100): **up** is GPIO 6, the joystick's up as Waveshare prints it on the board. On the
card the screen and the joystick are at 180° from each other — the human's finding: driven as U8g2's
SH1106 driver drives it, the panel showed its screen upside down to whoever holds the joystick's up
at the top. **It is the screen that turns**, in Cyclops's code, not in `upstream/`: the HAT's screen
class (`shim/u8g2_ext_hat.h`) drives the panel through U8g2's own SH1106 driver with its scan turned
(`shim/u8x8_hat.cpp`: U8g2's flip mode 1, segment remap `0xa0` and COM scan `0xc0`, from the init on).
So, **by default, hold the HAT with the joystick's up (GPIO 6) at the top**: the screen reads that
way, and up is N, down S, left E, right W, the hand controller's convention. The hand controller's
rotation setting (« Ergonomie » → « Gaucher », `EEPROM_DISPLAY180`) stays its own: U8g2's rotation
`U8G2_R2` for the screen and N/S and E/W swapped for the joystick (`SmartController.cpp:68-77`,
`TeenAstroPad.cpp:250-257`), together, as on its board: **with « Gaucher », hold the HAT the other way
up** (GPIO 6 at the bottom), the screen reads that way, and the joystick's up — then the side of
GPIO 19 — is N. The panel's scan is the HAT's mounting, the same in both settings; the test
`orientation` holds both ([Tests](#tests)).

**The `linux` backend** (`src/hat_linux.cpp`) uses the Linux kernel's own interfaces and **no
library beyond the C library**: `<linux/spi/spidev.h>` for the screen (one SPI write per run of
bytes with the same DC, at the clock and mode U8g2's SH1106 driver gives: 4 MHz, mode 0), and the
GPIO character device v2, `<linux/gpio.h>` (kernel 5.10 or later), which carries the pull-up, for DC,
RST and the buttons. It requests only the lines of the table, and refuses any other. What the
image gives it (#109): SPI enabled (`dtparam=spi=on`), the `spidev` module loaded by name (mdev
does not load it from the device tree), read-write access to `/dev/spidev0.0` and `/dev/gpiochip0`;
no package to add (libgpiod is not used). **The toolchain's headers**: the v2 interface is the
running kernel's ABI (the images': Linux 6.12), but Buildroot 2026.08's Bootlin aarch64 toolchain,
the images', carries Linux 5.4's headers, which have neither v2 nor the bias flags: `src/gpio_v2.h`
then defines the part the backend uses, copied verbatim from the image kernel's own UAPI header
(its licence, GPL-2.0-only WITH Linux-syscall-note, and its lines, at the top of the file), and
holds the structures' sizes to the kernel's (`static_assert`). With newer headers, theirs are used.

**A screen it cannot drive as it should stays dark, and says why** (#392): better a dark screen than
one that shows a wrong position; the keys and the line go on. **The SPI device opened but not
configured** — its mode, its word size or its clock refused —: it is closed and the screen never
driven, `shc: hat: cannot configure /dev/spidev0.0 (its mode, SPI mode 0, 4000000 Hz): …; the screen
stays dark`, as when the device does not open (before, it was said and taken for a success, and the
screen driven in whatever mode the device was left in). **DC or RST not driven**
(`GPIO_V2_LINE_SET_VALUES` refused: the SH1106 would take commands for data and garble): said once,
`shc: hat: cannot drive GPIO 24 (DC) high: …; the screen is switched off, nothing more is sent to
it`; nothing more goes to the screen, and the other line switches it off as far as it can (RST held
low, the panel reset and so off, when DC failed; the display-off command when RST failed). The
journal says each once: no line per frame. Retrying later is not done. `hat_tests` drives the
backend on `/dev/null`, which opens and refuses every request: the SPI configuration refused, a
device that does not open, a GPIO chip that refuses its lines; a refused `SET_VALUES` on a line the
chip gave cannot be provoked without a GPIO chip, and is read in `src/hat_linux.cpp`.

**The `sim` backend** (`src/hat_sim.cpp`), for the tests: the screen is an SH1106 fed by the very
bytes the SPI would carry, readable as pixels and as the text of the last frame (each string U8g2
drew, its position and colour: `src/screen_text.cpp` catches them with the linker's `--wrap`); the
keys are the HAT's eight, each on its GPIO, a released key reading high only if its line was
configured with the pull-up. Its pixels are as seen on the HAT held with the joystick's up at the
top, the panel mounted 180° from the joystick: the scan the program sent decides which way the
screen reads there, and the simulated HAT reports it (`sh1106 a0 c0`) beside U8g2's rotation. A test
drives it over TCP (`--sim-control`); its protocol is at the top of `src/hat_sim.cpp`.

**The frame buffer**: full (`_F_`), not one page (`_1_`). Upstream says the catalogue needs it
(`u8g2_ext.h:59`: one draw pass instead of eight), its other two screens already use it, and it
costs 1 KiB on a Pi. The catalogue goto test covers it.

## The line: the relay, and the delays

`src/relay_link.*`: an `IX200Transport` (the one `LX200Client` takes built with
`TEENASTRO_NATIVE_BUILD`) on a TCP connection to the relay, with `TCP_NODELAY` (Nagle would hold a
frame up to 40 ms behind the delayed acknowledgement of one without reply), opened again on demand
when it drops, close-on-exec.

**Nothing on the relay's side can hold the hand controller's loop** (#392); a relay gone bad is a
dead line, each frame failing at its delay, as a relay that refuses:

- **The connection is bounded.** The relay's address is an IPv4 address, never a name: no resolver,
  no DNS to wait for. An attempt, at most every 500 ms (`RETRY_MS`, as before), is a non-blocking
  `connect`: a write waits for it **100 ms at most** (`CONNECT_WAIT_MS`), and the attempt goes on in
  the kernel; the next writes see whether it succeeded, and it is **given up 3 s after it started**
  (`CONNECT_GIVE_UP_MS`). The relay on the loopback answers in microseconds, at the first write, as
  before. A host that never answers held the loop before for the kernel's SYN retries, about 2 min
  each attempt; now a write waits 100 ms, then the frame its delay, as when the relay refuses. A
  peer that accepts late — its first SYN lost, the kernel's retransmission at 1 s or 3 s — is taken
  at the next write. With the frame's delay at 4 s, each write after a failed frame finds the last
  attempt given up and starts another: one attempt per frame, never more often than `RETRY_MS`.
  The journal says the relay down once, `shc: the
  relay 127.0.0.1:4031 does not answer (<why>); retrying every 500 ms`, until it answers.
- **What the relay sends for a frame is bounded.** From `flush()`, which `LX200Client` calls before
  each frame, the link takes **4 096 bytes at most** (30 times a `:GXAS#` reply, the longest asked)
  and **nothing past twice the frame's delay** (1 s at least). A relay that sends more, or longer,
  is broken: the connection is closed, said once, `shc: the relay sent more than 4096 bytes for one
  frame: connection closed, opened again at the next frame; said once`, and opened again at the next
  frame. Before, `flush()` read as long as the relay sent, and `LX200Client`'s own loops on
  `available()` — its `flushInput()`, its wait of a reply, whose delay restarts at each byte — as
  long as bytes came without a `#`: a relay that kept sending held the hand controller, keys and
  screen frozen. The liaison's relay never comes near the bounds.

`relay_flood` and `relay_black_hole` hold both from the main page ([Tests](#tests)): the keys read
all along, the screen redrawn, a key acted on.

Behind the relay, a frame waits for the work the liaison has under way on the line. Upstream's
delays — 30 ms for the instance, 80 ms for `:GXAS#`, the permanent polling — assume a hand
controller alone on its line: here they would expire, the late reply would be taken for the next
frame's (LX200Client empties its input before each frame), and failures would pile up. **The
longest wait is measured at the board's speed** (the bridge at `--speed 1`: the other tests run at
`--speed 4`, which divides the line's time by four), and judged in the virtual time of the
liaison's own test: the CI judges the code, not the machine's speed.

**Behind the liaison's relay** (#147) a frame waits for the work the liaison has on the line: its
opening, its readings, the operations its clients ask, the re-readings after a relayed setting, its
stop line. The liaison puts the frame in the queue of its operations and publishes its wait
(`relay.wait`, `7_Docs/contrat-socket-liaison.md` § 10.4); its periodic work passes first when due,
so a hand controller polling without a pause waits at most one of them. Measured twice:
`liaison_tests`' `relay_wait_at_board_speed`, the binary at the board's speed, a probe polling
`:GXAS#` on the relay, as the hand controller does, without a delay of its own, while the liaison
runs read operations, reads again after relayed settings, runs its stop line after the probe left
in the middle of a move, checks the board after a relayed `:$!#` and opens again, opens again after
a mute board given back, and, restarted in the middle of a move, opens its first session and stops
the orphan move; and the liaison's own test
(`the_wait_of_the_handsets_frames_behind_the_liaison_is_measured`, in virtual time against the fake
mount):

| The liaison's traffic | Longest wait, virtual time (the liaison's test) | Longest wait at the board's speed (CI run 1983) |
|---|---|---|
| its polling, idle | 34 ms | 72 ms |
| read operations (`mount.check`, `mount.read_model`) | 155 ms | 198 ms |
| the settings, the site and the model read again after a relayed setting | 177 ms | 223 ms |
| its stop line, the probe gone in the middle of a move (proposition 10) | 34 ms | 74 ms |
| a restart relayed (`:$!#`), the session opened again | — | 73 ms |
| a mute board given back, the session opened again (a frame meets the opening at any point of it) | — | 1 555 ms |
| **an opening met at its start** (the lone `#`, its 2 s, then its readings): a mute line given back in the liaison's test; the liaison restarted in the middle of a move in CI, the probe connected again at once, the orphan move then stopped (proposition 11) | **2 129 ms** | **2 168 ms** (the liaison's own `relay.wait.max_wait_ns`: 2 127 ms) |

Behind a mute line the liaison opens back to back, each opening lasting its `‹délai max›`, and one
frame of the hand controller passes between two: a frame waits at most one opening. At the board's
speed the mute alone did not show it (runs 1981 and 1982: about 1 560 ms, six mutes of different
lengths), the probe's frames meeting the openings anywhere in them; the liaison's restart does, its
first opening starting as its relay listens.

**The delays retained: 4 000 ms for both**, the instance's (`SHC_TIMEOUT_MS`, given to the
constructor, without a patch) and `:GXAS#`'s (`LX200_GXAS_TIMEOUT`, given by the build: patch
0002). The bound of the wait is the liaison's session opening (2 s, then its readings), under the
4 000 ms: measured 2 199 ms at most at the board's speed (#159), 1.8 s below. The bound is judged
in every CI run by the liaison's own test, in virtual time, the same on every machine
(`the_wait_of_the_handsets_frames_behind_the_liaison_is_measured`: under 4 000 ms);
`relay_wait_at_board_speed` measures the wait again at the board's speed and logs it, with the
delays, as information — a wait measured on a shared runner says its load as much as the liaison's
sequences (#569) — and judges that the probe is answered through each phase. Measuring it against
the delays at the board's speed is for a real machine, off CI. The pointing's sequences, to
come (points 3 and 5), will lengthen it: `[carte 17]` stays open. The cost, accepted by ticket #100:
a really mute board makes each frame wait 4 s before it fails, and the hand controller declares it
lost only after more than four failures. A frame sent while the board does not answer at all gets
no reply from the relay, late or not: it cannot be given to another frame.

**Where the 4 000 ms come from** (history). They were set by #100 behind the INDI driver's relay,
the only relay then (the driver was removed by #364; its last state: commit `8b1c9f1`). Its test
`relay_wait_at_board_speed` of `shc_tests` measured, at the board's speed, the longest wait behind
the driver's sequences:

| The driver's sequence | Longest wait of a frame at the relay (CI, runs 1831 and 1835) |
|---|---|
| its own polling, idle | 127, 130 ms |
| an INDI goto | 127, 126 ms |
| a rigid session of four stars | 133, 132 ms |
| the rigid session's last star (its delay: 2 s, `LX200Client.h:35`) | 130, 133 ms |
| a reboot through the relay (`:$!#`), the session opened again | 58, 54 ms |
| **a mute board given back: the session opening D5** (the lone `#`, its 2 s, `:GVP#`, `:GVN#`) | **2 099, 2 295 ms** |

The bound was the driver's session opening too (2 s, then two frames), plus the re-reads its lock
let pass first (2 295 ms); 4 000 ms left 1.7 s above it. Behind the liaison the bound is the same,
its opening: **the delays did not change for the liaison**, nor with the driver's removal.

## The line on the board's port (#109)

For the trial of the hand controller's image (`../image/README.md`, the hand controller's image),
the hand controller speaks **straight to the board**, on its hand-controller port, as on its own
board: no relay. `--serial DEVICE` (`src/serial_link.*`, Cyclops's code; upstream's own
serial transport, `StreamTransport`, wraps an Arduino `Stream` and is not compiled here):

- the device opened at **57 600 bauds**, the rate the `.ino` passes to `Ser.begin()`
  (`SmartConfig.h`, `SERIAL_BAUD`), **8N1, raw** (no echo, no line discipline, no translation of
  CR or NL), no flow control, the modem lines ignored (`CLOCAL`) — whatever state the device was
  in, and read back after it is set;
- `flush()` as on the board: the output sent (`tcdrain`, Arduino's `Stream::flush()`), then the
  input discarded (what `LX200Client::flushInput()` reads away); a write returns once the bytes
  are in the kernel's buffer, as the board's once they are in its UART's, and LX200Client's delay
  runs from there;
- opened on demand, again after a failure, at most every 500 ms; a device that cannot be opened is
  a dead line (writes fail, no byte comes), logged once; close-on-exec, so a restart frees it;
  not opened exclusively (`TIOCEXCL` would outlive the program while anything else holds the
  device, and refuse the restarted program its own port).

**The delays are upstream's**: 30 ms for a reply, 80 ms for `:GXAS#` (`LX200Client.h:28-30`, the
board's hand controller's own, `TeenAstroSHC.ino:36`), given by `make serial`. The relay's 4 000 ms
([above](#the-line-the-relay-and-the-delays)) are for a frame that waits behind the liaison's
work; on its own line nothing holds a frame up, and those delays would only slow the
identification (about 45 s) and the detection of a mute mount. With upstream's, `setup()` gives up
in about 5 s on a mount that does not answer — ten `:GVP#` 500 ms apart, then the version's
message (1.5 s) — and the program restarts: about one restart every 7 s while the mount is off,
each a few lines of log. The mount switched on, the next `setup()` identifies it (the board's
port is closed for 3.46 s after its power-on: fake mount, `../fake-mount/README.md`).

What is held on a PC, in CI (`tests/serial_tests.cpp`): the line's settings, the identification
and the main page, the polling and a key's frames with every reply whole (2 ms at most from frame
to reply, the fake mount at the board's speed), the mount off then on, a device that cannot be
opened. What only the card can say — the PL011's latency, the wiring, the board's real timing
against 30 ms — is the trial's (`../image/README.md`).

## ESP.reset(), the EEPROM

**`ESP.reset()` restarts the program**, at both its sites: `SmartController.cpp:370-384`
(`powerCycleRequired`, set by the rotation, the submodel, the mount type, the motors, the encoders, a
factory reset, a reboot of the main unit…) and `:385-399` (`notResponding()`, more than four
failures). As the board's reset reruns `setup()`, identification included, the program executes
itself again (`execv` of `/proc/self/exe`, same arguments), and logs it:
`shc: restart <n>: ESP.reset() from SmartHandController::update(); main unit responding: yes|no …`.
The same restart follows a `setup()` that has not identified the main unit (#109):
`shc: restart <n>: the main unit not identified by setup(); main unit responding: no (not identified) …`. Nothing else survives: the sockets
and devices are close-on-exec, the restarted program pushes neither time nor site. If the exec
fails, the program exits with status 75, for a supervisor to start it again. `Serial.end()`, which
the mount-type menu calls before its reset (`Settings_Mount.cpp:138`), closes the relay connection.

**The EEPROM is a file** (`--eeprom`), with the ESP8266's semantics (`shim/EEPROM.h`): `begin()`
reads it, `commit()` replaces it atomically and durably, a restart loses what was not committed.
**A commit is durable** (#392, `shim/eeprom.cpp`): the bytes into `<file>.new`, synced, renamed over
the file, **then the directory synced** — without it a power cut could lose the rename, and bring
the previous EEPROM back: a valid state, but a setting just committed gone without a word. Each step
that fails is said (`shc: EEPROM: cannot write …`, `cannot replace …`, `… replaced, but its
directory … not synced: …; a power cut may bring the previous EEPROM back`) and `commit()` returns
false; the file is then the previous one or the new one, never a mix, and `<file>.new` is removed
when the rename did not happen. `unit_tests` holds a commit read again, and a commit that cannot
write its file or replace it, said; the directory's sync cannot be made to fail there, and is read
in `shim/eeprom.cpp`.

**A missing file** — a new card, before `setup()` has ever committed — **starts as zeros everywhere
but the screen's contrast** (`EEPROM_Contrast`, address 20), **which starts at 255** (#117): with 0
there, the hand controller drives the SH1106 at contrast 0 and the screen shows nothing readable.
255 is the contrast menu's « Max » (`Settings_SHC.cpp:172`) and its fallback. Then `setup()` does
what it does on its board: it finds T1 and T2 (the dimming and sleep delays) below 3, writes 3 and
commits, the contrast byte with them (`SmartController.cpp:81-94`); so on the first start the screen
lights at full contrast, then sleeps after about 40 s without a key (T1 = T2 = 3: the sleep's test
comes first, `SmartController.cpp:516-528`), a key waking it (Shift + right, « Raquette », « Écran »
changes both delays). Zeros elsewhere are the state the hand controller's own factory reset leaves
(`Settings_SHC.cpp:208-222`, which writes 0 everywhere, the contrast included: a factory reset made
from the menu gives contrast 0 again, as upstream wrote it; Shift + down, « Contraste », sets it
back). **This is not what a new board's flash would give**: the state of an original hand
controller when new cannot be established here (the ESP8266 core is not copied), and an erased flash
(0xFF) would read as « rotated » and « visitor mode » (`SmartController.cpp:68-69`) — this file gives
neither — as well as contrast 255.

## The upstream copy, its two patches, the fonts

`upstream/` holds, at their upstream paths, the files the build reads (found by the compiler's
dependencies), from [TeenAstro](https://github.com/charleslemaire0/TeenAstro), branch `Release_1.6`,
commit `efe66bd9cc2c692418b5557efcceeed80137e894`: `TeenAstroSHC/` (its `.cpp` and `.h`, the French
texts; `TeenAstroSHC.ino` and `SmartConfig.h` for reference, not compiled), the libraries
`TeenAstroLX200io`, `TeenAstroCommandDef`, `TeenAstroMountStatus`, `TeenAstroMath`, `TeenAstroPad`,
`TeenAstroCatalog`, `TeenAstroLanguage`, `TeenAstoCustomizations`, `U8g2ext`, `OneButton`,
`ephemeris-master`, `TeenAstroWifi.h` (for its EEPROM map; the wifi itself is a stub), and U8g2's
`src/` (`U8g2lib.h`, `U8x8lib.h`, `clib/`) but its two font files; with their licences. 212 files,
each listed with its blob id in `upstream-manifest.txt`. The libraries it shared with the INDI
driver (`LX200Client`, `TeenAstroMountStatus`…) had their own copy here, as ticket #100 accepted;
since the driver left the tree (#364), this copy is the only one.

`../ci/shc-upstream.sh`, run by the CI job `shc`, checks that `upstream/` is the manifest's
files, that the workshop's copy of TeenAstro is the manifest's tree, that each file is its upstream
blob, or the blob plus the patches for the two patched files (and only those two), and that the
fonts are U8g2's. It does
not read github.com: its reference is the copy of TeenAstro at `efe66bd` the project's workshop
keeps, `ref/teenastro/Release_1.6/` of this repository's branch `workshop`, read on the project's
own forge (the checkout's `origin`), as the OST bench reads OST. The link with `efe66bd` is the
values pinned here: the manifest's blob ids (`git ls-tree -r efe66bd`) and the blob id of U8g2's
`u8g2_fonts.c` (`FONTS_BLOB` in the script); a workshop copy that differs from them fails the check,
as does a forge that does not serve the branch: no other source is tried. Its tests,
`../ci/shc-upstream-test.sh`, played before it, run it on altered copies, against a forge of their
own (git only, no network): a file that differs, out of the patches or in a patched file, a file
missing or one too many, a font that differs, a third patch, a workshop copy that is not the
manifest or whose `u8g2_fonts.c` is not the pinned blob, each fails it.

**The two patches** (each file carries its motive), the only changes to TeenAstro's code:

| Patch | File | What |
|---|---|---|
| `0001-SH1106-on-the-HAT-SPI.patch` | `TeenAstroSHC/SmartController.cpp:48` | decided by the human: the SH1106 on the HAT's SPI, full buffer, instead of I2C; the class is Cyclops's (`shim/u8g2_ext_hat.h`, `-include`d), `u8g2_ext.h` stays intact |
| `0002-GXAS-timeout-from-the-build.patch` | `libraries/TeenAstroLX200io/src/LX200Client.h:29` | `#ifndef` around `LX200_GXAS_TIMEOUT`, so that the build gives it |

**The fonts.** U8g2's `u8g2_fonts.c` weighs 31 MB; the hand controller draws with eight of its fonts
(read in the code: `fonts/fonts.txt`). `fonts/extract.sh` copies their definitions, byte for byte,
into `fonts/u8g2_fonts_shc.c`; the upstream check extracts them again from upstream's blob and
requires the same bytes. `u8x8_fonts.c` (1.6 MB) is not used and not copied.

## The shims

All are Cyclops's code. Upstream's emulator (`TeenAstroEmulator/shim/`) proves the hand controller
builds off the board and was read, but none of its shims is copied: they target Windows and SDL2, its
keyboard (`TeenAstroPad_sdl.cpp`) rewrites `TeenAstroPad` (ticket #100 keeps the real one), and its
entry pushes the time.

| Shim | What it stands for |
|---|---|
| `shim/Arduino.h`, `shim/arduino.cpp` | Arduino's core: types, `PROGMEM`, the clock (`millis()` from the program's start, `CLOCK_MONOTONIC`), the pins (to the HAT backend), `Serial` (its `end()` closes the relay connection), `ESP.reset()` (the restart) |
| `shim/dtostrf.h` | Arduino's `dtostrf`, its signature (upstream calls it), bounded: it never writes more than the larger of 8 bytes and the field asked (`\|width\| + precision + 2`), which every buffer upstream passes holds (each call listed there, held by `unit_tests`); a value too long for it is written `?` in the field, never cut short (#392) |
| `shim/Print.h` | Arduino's `Print`, U8g2's base class |
| `shim/EEPROM.h`, `shim/eeprom.cpp` | the ESP8266's emulated EEPROM, in a file, committed atomically and durably; a missing file, zeros but the contrast, 255 |
| `shim/pgmspace.h` | the ESP8266's `<pgmspace.h>` |
| `shim/ESP8266*.h`, `shim/WiFiClient.h` | the names `TeenAstroWifi.h` declares |
| `shim/TeenAstroWifi_stub.cpp` | `TeenAstroWifi`: always off |
| `shim/u8g2_ext_hat.h` | the SH1106 on the HAT's SPI, as a `U8G2_EXT` (patch 0001), its panel driven turned, as the HAT mounts it |
| `shim/u8x8_hat.cpp` | U8g2's byte and GPIO callbacks for the HAT, its display callback (U8g2's SH1106 driver, the scan turned), and the three `U8x8lib.cpp` functions the hand controller names (the I2C ones refuse: there is no I2C screen) |

## Tests

`make check`, in the CI job `shc` (`../ci/shc.sh`, which runs each suite by its own target, side by
side: `make check-hat`, `check-serial`, `check-liaison`): the pin table's test, the journal's and
the units' (`check-hat`, no rig: `unit_tests` runs the program alone), then the hand
controller **on the simulated HAT, against the fake mount, through the liaison and its relay**
(`liaison_tests`), then the program of `make serial` on the board's port (`serial_tests`). They
stand on `tests/harness.*` (the runner of a suite, the processes, an LX200 client) and
`tests/shc_rig.*`: a **proxy** between the hand controller and the relay that records its frames
and their replies (the listening point), and the hand controller, its EEPROM set as a user would
have left it (screen sleep after 2550 s, medium button speed). They need a C++ compiler, the fake
mount's bridge (`BRIDGE`) and the liaison (`LIAISON`), both built by cargo; no INDI.

`liaison_tests` (#147, #364): the fake mount behind its bridge, the binary `cyclops-liaison` plugged
on it by `--tcp` as on the Pi's UART, the hand controller on its relay through the proxy. **The
oracle**: for each sequence of keys, the frames expected, written by hand in
`tests/liaison_tests.cpp`, each with the line of the hand controller's code at `efe66bd` that sends
it; the polling of `:GXAS#` is set aside, and every reply is checked against its form (the upstream
table, `CommandMeta.h`). The effect on the mount is read by an oracle independent of the liaison:
the bridge's USB port (`--usb`), where the tests read `:GXAS#`, the site and the date themselves.

| Test | Keys | What it holds |
|---|---|---|
| `hat_tests` | — | the pin table and the lines requested, against the ticket's brochage; the linux backend on `/dev/null`, which refuses every request: the SPI device's configuration refused, `spiOpen()` fails and says it, the screen dark, never said on (before #392: taken for a success); a device that does not open, the same; a GPIO chip that refuses its lines, said, a key read released |
| `unit_tests` | — | `dtostrf`: every call upstream makes (its buffer, width and precision copied by hand) holds the bound; for the infinities, NaN, the largest magnitudes, any width and precision, never a byte past the bound; the values the screens show, as `sprintf` writes them; too long, `?` in the field. The numbers: `4031`, `+42` taken; `4031x`, ` 4031`, `-`, `0x10`, `65536`, past `long` refused. The EEPROM: a commit read again, no temporary left; a commit that cannot write its file, or replace it, false and said. The program (`SHC`): `--relay 127.0.0.1:4031x`, `:65536`, `:0`, `:`, `localhost:4031`, `--sim-control 12x` refused, status 2, said; `CYCLOPS_SHC_RESTARTS` `abc`, `3x`, `-1`, past `long`: said and taken as 0; `2147483647`, `12` taken; the simulated HAT's `status` the same count, `3x` and past `long` giving 0 (#392; before, `atoi`: the program ran on `4031x`) |
| `journal_tests` | — | the journal alone (`src/journal.*`), its stderr a pipe the test fills (64 KiB) and never reads, SIGPIPE at its default: 200 lines of 1 000 bytes queued without waiting, those past the queue's 64 KiB lost and counted; read again, the lines kept in their order, their text whole, and one line `shc: journal: <n> lines lost` before the first line taken after the losses, `<n>` the lines missing; the reader then closed: each line lost and counted, the process alive (#383) |
| `startup` | — | `:GVP#`…`:GVb#` (the board identified: `TeenAstro`, `1.6.12`), three `:Fa#` unanswered; the main page; then only polling, every reply whole and the right one; the liaison publishes the hand controller connected and identified, no frame stopped, the three `:Fa#` its only lost replies, its session kept; no date, time nor site pushed |
| `manual_motion` | up held, released | `:Mn#`, `:Qn#`; the guiding « buttons » then back to 0 on the USB port, the mount moved north; the liaison published the release, a reframe |
| `tracking` | Shift + left, « Suivi », « Démarrer le Suivi »; again, « Arrêter le Suivi » | `:Te#`, then `:Td#`; tracking on, then off, on the USB port |
| `catalog_goto` | Shift + left, « Goto », « Catalogues », « Stars », « Bright Stars », the first object (above the horizon) | `:Gtf#`, `:GS#`, `:GXT1#`, `:SrL…#`, `:SdL…#`, `:MS#` (accepted); the mount within 1′ of the target sent, on the USB port; the liaison published the goto as a target, read back |
| `free_keys` | KEY1-3 tapped and held | no frame; still the main page; the mount neither moves nor tracks, on the USB port |
| `reset_rotation` | Shift + right, « Raquette », « Ergonomie », « Gaucher », a key | `EEPROM_DISPLAY180` committed, no frame; `ESP.reset()`: the same process executed again, connected again, `setup()`'s frames again; the screen turned; up now sends `:Ms#`/`:Qs#`, the mount moved south on the USB port; the board's site and date unchanged, read on the USB port, no date, time nor site pushed; the liaison kept its session |
| `orientation` | in each setting, the default and « Gaucher » (`EEPROM_DISPLAY180` 0, 255, given before the start): Shift + left (« Gaucher »: right), then the vertical line that moves to the next menu line, then the other | the panel's scan reported by the simulated HAT, the same in both settings, U8g2's rotation 0 or 2; in the pixels, as seen with the joystick's up at the top, each line pressed moves the selected menu line toward its own side of the HAT (up, GPIO 6: the top; down, GPIO 19: the bottom), and back to the first line |
| `fresh_eeprom` | — (no EEPROM file) | the program says it started without one; the main page lit at contrast 255; the file `setup()` committed: zeros but `EEPROM_Contrast` 255 and T1, T2 3 |
| `reset_mute` | the board's process stopped; Shift + left and back until « pas Connecté »; the board given back; a key | the liaison opens its session again; `ESP.reset()` with « main unit responding: no »; connected again, `setup()`'s frames again, the board identified; the board's site and date unchanged, no date, time nor site pushed |
| `handset_gone_in_a_move` | up held, the program killed | proposition 10 end to end: the liaison stops the axis (`:Qn#`), the guiding back to 0 on the USB port, the stop line said, never `:Q#` |
| `probe_reconnection_is_served` | — | the probe of `relay_wait_at_board_speed` leaves and comes back as a hand controller that restarts: its connection closed first, then a new one, 300 ms between the two; the new one answered, never refused. Connected before the old one was closed (that test's order until #159), it was refused by the relay's one connection at a time whenever a pass of the relay fell between the two, and never answered: the race that failed `relay_wait_at_board_speed` now and then, made certain (#159) |
| `relay_wait_at_board_speed` | — | the measure of the delays above, behind the liaison, ending with the liaison restarted in the middle of a move: the probe queued at its first opening's start, the orphan move stopped (proposition 11); the longest wait and the delays logged, not judged (#569); fails if a phase but the board's mute has no frame of the probe answered. What the test asks of its probe (a setting, `:$!#`, a move, a move then leave, connect again) is queued and acknowledged, never one in place of another while the probe waits for a reply that does not come (6 s; #159) |
| `journal_dead` | up held, released | the program's stdout and stderr a pipe (its journal as the images give it, `CYCLOPS_SHC_TRACE` set: a line per frame), SIGPIPE at its default as on the images; the pipe read until « setup done », then closed: the main page, `:Mn#`, `:Qn#`, the move and its stop on the USB port, the same process, never restarted (#383; before it, SIGPIPE killed it at the next line) |
| `journal_held` | up held, released | the same, the pipe full before the program starts and never read while it runs; then read again: « setup done » comes (#383; before it, the first line held the program before its `setup()`) |
| `relay_flood` | Shift + left, after three turns of the loop | from the main page, the proxy sends `0` without end and nothing else, on every connection: the keys read again at three turns of the loop (60 s at most; how often is not judged, #569), the screen redrawn; Shift + left then opens the action menu, or says the board lost, or restarts the program from « pas Connecté », in four rounds at most (a combination read once per 4 s turn is not always taken, as in `reset_mute`); the journal says the connection closed for more than 4 096 bytes in a frame (#392; before it, the keys went unread from the flood on: `flush()` and the wait of a reply read as long as bytes came) |
| `relay_black_hole` | Shift + left, after three turns of the loop | from the main page, the proxy closes the connection and its address drops every SYN after (its listening queue set to 0 and filled; the test checks a probe connection is held): the same, the journal saying `no answer within 3000 ms` (#392; before it, the keys went 30 s unread: `connect` waited for the kernel's SYN retries) |

Until #364 the five tests from `free_keys` to `reset_mute` ran in `shc_tests`, behind the INDI
driver's relay, their effect read by an INDI client; `shc_tests` also played `startup`,
`manual_motion`, `tracking`, `catalog_goto` and `relay_wait_at_board_speed` behind the driver, and
`with_indi_goto`, the hand controller active during an INDI goto. The suite left with the driver
(its last state: commit `8b1c9f1`).

Then `serial_tests` (#109): the program of `make serial` on a pseudo-terminal, `--serial`, its other
end carried to the fake mount's hand-controller port at the board's speed (`--speed 1`) by a wire
that records the frames and the replies; the wire unplugged is the mount switched off.

| Test | What it holds |
|---|---|
| `serial_build` | `--print-config`: 30 ms, 80 ms for `:GXAS#`, 57 600 bauds |
| `serial_reply_oracle` | the oracle of the replies, on frames written by hand: a reply late past the delay, filed under the next frame, passes; a byte lost, a byte more, a packet garbled, a reply missing are refused |
| `serial_startup` | the device, cooked before, at 57 600 bauds 8N1 raw without flow control once opened; `setup()`'s frames (the oracle of `startup`), the board identified, the main page; then only polling, every reply whole and the right one, read in order in the bytes the board sent, on the frames whose replies have arrived (the last frame of a snapshot is left out: its reply may still be on the line); a reply the host delays past upstream's 30 or 80 ms is read with the next frame, as on the board: counted and reported, not failed; the identification is the last run of `setup()`'s frames, an attempt before it may have failed so; the main page still there; up held and released: `:Mn#`, `:Qn#`; neither date, nor time, nor site; no restart |
| `serial_mount_off_then_on` | the mount off: `:GVP#` alone, ten per `setup()`; « not identified » said, restarts 1 and 2, the same process; the mount on: identified (`setup()`'s frames), the main page, no restart after it |
| `serial_no_device` | a device that cannot be opened: said, and restarted as for a mount off |

Every suite ends its output with its counts, then one line `FAILED <suite> <test> (<s> s): <where it
failed>` per failed test (the harness's `runTests`, #159): the end of a CI log names them. The
failure's whole message, with its journals, logs and states, is above, framed, where the test
failed.

Two rules of the rig against a loaded host (#159): the replies of a snapshot of the proxy are judged
all but the last frame's — the hand controller keeps polling, and the last reply may still be on its
way (as `serial_tests`' `settled`); and a key whose effect is the program's restart (`reset_rotation`,
`reset_mute`) is tapped by `tapRestarting`, never sent again to the restarted program when the exec
cut the sim's `ok` (`tap` would hand it to the new program in its start-up, as a key held there).

The relevance probe does not see these tests (it plays `check.sh`): assumed (#82, #100).

## What upstream does that shows here

- **On its main page the hand controller never declares a mute board**: each refresh removes one
  failure (`SmartController_Display.cpp:435`) and its failed `:GXAS#` adds one
  (`TeenAstroMountStatus.cpp:387`). Failures elsewhere count (entering the action menu refreshes
  the state, `Actions_Tel.cpp:224`): then « !! ERREUR !! pas Connecté » waits for a key, and
  the reset follows. `reset_mute` follows that path.
- After a setting that asks for a restart, « App. sur boutton / pour redémarrer » waits for a key
  (`SmartController.cpp:374`), as on the board.
- The main page shows nothing while the board's state is not valid (a mute board).
- At startup the hand controller probes the focuser three times (`:Fa#`, 200 ms each); the board
  without focuser does not reply.

## Dependencies and licences

The program is the repository's, GPL-3.0-only; what it compiles:

| Dependency | Why | Licence |
|---|---|---|
| TeenAstro at `efe66bd`: `TeenAstroSHC`, `TeenAstroLX200io`, `TeenAstroCommandDef`, `TeenAstroMountStatus`, `TeenAstroMath`, `TeenAstroPad`, `TeenAstroCatalog` (and its catalogues), `TeenAstroLanguage`, `TeenAstoCustomizations`, `U8g2ext`, `TeenAstroWifi.h` | the hand controller itself, its client of the board, its keys, its catalogues, its screen's menus | GPL-3.0-or-later (`upstream/LICENSE`, `upstream/TeenAstroSHC/LICENSE`) |
| U8g2, Oliver Kraus: `U8g2_Arduino` 2.35.7 as TeenAstro carries it (one file changed, `u8x8_cad.c`: casts) | the screen library the hand controller draws with, its SH1106 driver | BSD-2-Clause (`upstream/libraries/U8g2/LICENSE`) |
| OneButton 2.5.0, Matthias Hertel | `TeenAstroPad`'s buttons: debounce, click, long press | BSD-3-Clause (`upstream/libraries/OneButton/LICENSE`) |
| ephemeris 1.0.1, Sébastien Marchand | the solar system's objects, and the catalogue's coordinates brought to the date (`LX200Navigation.cpp:46`) | GPL-3.0-or-later (`upstream/libraries/ephemeris-master/README.md`) |
| the Linux kernel's UAPI headers (`spidev.h`, `gpio.h`), and the part of `gpio.h` copied in `src/gpio_v2.h` (Linux 6.12.61 of the images) | the HAT on the Pi | GPL-2.0 WITH Linux-syscall-note: a program may use them under any licence |
| the C and C++ standard libraries | | glibc LGPL-2.1-or-later, libstdc++ GPL-3.0 with the runtime exception |

**The fonts** (`fonts/u8g2_fonts_shc.c`, U8g2's), each under its own terms, read on 2026-10-16 on
U8g2's wiki (`fntgrpadobex11`, `fntgrpx11`, `fntgrpunifont`):

| Fonts | Licence |
|---|---|
| `helvR08_te`, `helvR10_te`, `helvR10_tf`, `helvR12_te`, `helvR12_tf` (Helvetica), `courB18_tn` (Courier) | Copyright Adobe Systems Incorporated / Digital Equipment Corporation, X11 permission notice (« Permission to use, copy, modify, distribute and sell… »), reproduced in U8g2's `LICENSE` |
| `6x13_tf` | X11 public domain font (« Public domain font. Share and enjoy. ») |
| `unifont_t_greek` (GNU Unifont) | SIL Open Font License 1.1 and GPLv2+: GNU GPL version 2 or later with the GNU Font Embedding Exception; compatible with the project's GPL-3.0 |

The tests also use the liaison and the fake mount (the repository's; the fake mount's firmware
GPL-3.0-or-later).
