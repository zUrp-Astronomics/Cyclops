# cyclops-lx200 — the LX200 server of the apps, and the TCP spy

**Date** : 2026-10-17
**Dernière révision** : 2026-11-14
**Statut** : actif — the server of the trial E-3, on a simulated position, no mount behind; to be tried with the apps on a phone by the human
**Référencé par** : `CLAUDE.md`, `4_Firmware/README.md`, `4_Firmware/Cargo.toml`, `4_Firmware/image/README.md`

The **LX200 server Cyclops serves to the apps** — SkySafari, Stellarium Mobile PLUS, Luminos, and
INDI's LX200 drivers — on TCP ports **4030 and 9999**, and the **TCP spy** that captures what an app
and a server say to each other. Both are the trial E-3 of the daemon's plan: the conversation with
the real apps, without a mount. The design is the workshop's study E8 (`etudes/E8-serveur-lx200.md`:
what each client sends, what TeenAstro answers, the boundary, the minimal set, the sequences S1 to
S15) with the decisions of #131.

**No frame of an app reaches a board** (E8 § 4): the server answers from the daemon's state. For
the trial that state is **a simulated position**; at point 3 of the daemon's plan the daemon puts
behind the same boundary (`src/mount.rs`, the trait `Mount`) its resolved position, its goto with
re-centring and its sync of the eye–tube offset, and the server does not change.

- [Run it](#run-it)
- [What it answers](#what-it-answers)
- [How it reads the frames](#how-it-reads-the-frames)
- [The client and its epoch](#the-client-and-its-epoch)
- [The target](#the-target)
- [The simulated position](#the-simulated-position)
- [The time and the site](#the-time-and-the-site)
- [The journal](#the-journal)
- [The spy](#the-spy)
- [TeenAstro's codec, and where the server differs from the board](#teenastros-codec-and-where-the-server-differs-from-the-board)
- [The tests](#the-tests)
- [What is provisional](#what-is-provisional)
- [Dependencies, licences](#dependencies-licences)

## Run it

From `4_Firmware/`:

```
cargo run --locked -p cyclops-lx200 --bin cyclops-lx200 -- \
    --position 279.234735,38.783689 --site 48.8566,2.3522 [--sc-reply one|meade] \
    [--slew-seconds 8] [--minimum-altitude -10] [--mount-type altaz|fork-alt|fork|gem] \
    [--listen 0.0.0.0:4030 --listen 0.0.0.0:9999]
cargo run --locked -p cyclops-lx200 --bin cyclops-lx200-spy -- --listen 0.0.0.0:4040 --to 127.0.0.1:4030
```

- `--position RA,DEC`: where the simulated tube points at the start, **J2000**, decimal degrees;
- `--site LAT,LON`: decimal degrees, latitude north, **longitude east** positive;
- `--sc-reply`: how `:SC…#` is answered (below), chosen at launch;
- `--mount-type`: the type of mount served, TeenAstro's four (below), `altaz` by default;
- without `--listen`: `0.0.0.0:4030` and `0.0.0.0:9999`;
- `--check` prints the configuration and exits; `--help`, `--version`.

The journal goes to the standard output. In the hand controller's image the server starts at boot
(`/etc/init.d/S50lx200`, its arguments in `/etc/default/cyclops-lx200`, its journal in syslog) and the
spy is run by hand: `4_Firmware/image/README.md`, "The trial E-3 at the phone".

The server runs on a tokio runtime on one thread (`current_thread`), the loop chosen for the LX200
server, which has many sockets (Q7 of the workshop's `plans/architecture-processus.md`):
one task per connection, any number of clients at once, **no timeout of inactivity** (Stellarium
pauses 10 s after a failed read: a server that cut on silence would close it, E8 § 1.6).

## What it answers

E8 § 5.2, with the decisions of #131. *Board* = the same bytes as the TeenAstro board, proved
against its firmware (`tests/codec_vs_board.rs`); *decided* = a decision of E8 or #131;
*provisional* = to be confirmed by the capture of E-3.

| Frame | Reply | From where | Status |
|---|---|---|---|
| `0x06` (ACK) | the type's letter: `A` alt-az (`altaz`, `fork-alt`), `P` equatorial fork (`fork`), `G` German equatorial (`gem`) | the `Mount`'s type (`MountType`); the simulation's, `--mount-type`, `altaz` by default | board (`Command_ACK.cpp:11-27`) |
| `:GR#`, `:GD#` | `HH:MM:SS#`, `sDD*MM:SS#`; after `:U#`, `HH:MM.T#`, `sDD*MM#` | the `Mount`'s position (J2000) in the client's epoch | board (format) |
| `:U#` | nothing | the precision **of this connection**, high at the start | decided (E8 § 4.1) |
| `:Sr…#`, `:Sd…#` | `1`, or `0` when unreadable | the target of the connection | board, but for the listed deviations |
| `:MS#` | `0`; `1` under the minimum altitude; `2` any other refusal (no target, no resolution…); **one byte, nothing else** | the `Mount`'s goto | decided |
| `:CM#` | `N/A#`, at once (under 3 s) | the sync of the eye–tube offset, journaled; never a board's `:CM#` | decided |
| `:D#` | `0x7F #` while a goto is under way, else `#` | the `Mount` | board (format) |
| `:Q#` | nothing | abandons the goto under way; nothing else (Stellarium sends it before every goto and sync) | decided |
| `:Mn/s/e/w#`, `:Qn/s/e/w#`, `:RG/RC/RM/RS#`, `:R0#`…`:R4#` | nothing | journaled, passed to the `Mount` (the simulation does nothing) | — |
| `:Gc#` | `24#` | fixed | — |
| `:GM#` | `Cyclops#` | fixed | — |
| `:GT#` | `60.16427#` | fixed | — |
| `:Gt#`, `:Gtf#` | e.g. `+48*51#`, `+48*51:24#` (48.8566° N) | the site given at launch | board (codec) |
| `:Gg#`, `:Ggf#` | e.g. `-002*21#` (2.3522° E) | the site, **longitude positive west** (Meade's, as INDI reads it) | E8 § 2.3 |
| `:GG#` | `+00.0#` | the time is served in UTC | E8 § 4.4 |
| `:GL#`, `:GC#` | `HH:MM:SS#`, `MM/DD/YY#` | the system's clock, UTC (NTP in the image) | — |
| `:SG…#`, `:SL…#`, `:St…#`, `:Sg…#` | `1` | acknowledged, ignored, journaled | decided |
| `:SC…#` | `1` (`--sc-reply one`, TeenAstro's) or `1Updating Planetary Data#` + 24 blanks + `#` (`--sc-reply meade`, what INDI reads as two strings) | acknowledged, ignored | **open** (E8 § 6 point 1): chosen at launch until the capture of SkySafari says |
| `:hP#`, `:AA#`, `:AP#`, `:AL#`, `:Mg…#` | nothing | ignored (INDI writes them without reading) | E8 § 2.3 |
| `:GA#`, `:GZ#` | altitude, azimuth (from the north, through the east) | the position, precessed to the date, at the site and the system's time | recommended (E8 § 5.2) |
| `:GS#` | `HH:MM:SS#` | the local mean sidereal time | recommended |
| `:Gr#`, `:Gd#` | the target, in the connection's precision and epoch | the target a `:MS#` of this connection would take; a part missing, the held target's, else 0 | recommended |
| `:GVP#`, `:GVN#`, `:GVD#`, `:GVT#` | `Cyclops#`, `0.1.0#` (the crate's version), `Oct 17 2026#`, `00:00:00#` | fixed | decided (`Cyclops`) |
| `:GW#` | the type's letter, as the ACK's, then `T2#` with a position to serve, `N1#` without (`AT2#`, `GN1#`…) | the `Mount`: its type, its position | board (first byte, `Command_G.cpp:267-275`), recommended (the rest) |
| any other `:G…#` | `#` | — | board |
| any other frame | nothing | journaled | board |

## How it reads the frames

As the board and its Wi-Fi relay (E8 § 2.1), with the tolerances of E8 § 5.1 (`src/frame.rs`):

- spaces, CR and LF are dropped wherever they are (as on the board: `:Sr 05:34:32#` is `Sr05:34:32`);
- `0x06` outside a frame is a command; inside one, dropped;
- outside a frame, the bytes before `:` are skipped (as the relay; the board would drop the frame)
  and a lone `#` is ignored — both reported, they are signs of the client;
- several frames in a packet, a frame over several packets: one buffer per connection;
- a frame longer than **64 bytes**, `:` and `#` included, is dropped without reply (the board's 27
  bytes are the board's: this server passes nothing on).

## The client and its epoch

The server serves and reads **J2000 for Stellarium and JNow for the others** (spec, H3; E8 § 4.5),
the client recognised by its first sign, **provisionally** (#131: the trial E-3 shows what each app
sends):

| First sign, before the first frame | Client | Epoch |
|---|---|---|
| a lone `#` (Stellarium PC's « silly byte » before each read) | `stellarium` | J2000 |
| an ACK, `0x06` (INDI's `lx200generic` opens so) | `ack` | JNow |
| neither | `other` | JNow |

The sign is taken once, at the first; a contrary sign seen later is journaled (once per kind) and
changes nothing. The journal keeps every byte received, the sign taken and those seen later: what
makes the recognition reliable.

**JNow here is the mean equinox of the date: the IAU 1976 precession**, neither nutation (up to
17″) nor aberration (up to 20″) — what TeenAstro's own hand controller sends its board
(`LX200Navigation.cpp`, `equatorialEquinoxToEquatorialJNowAtDateAndTime`). It is computed **at the
system's time when the reply is made** (`src/astro.rs`). While the clock is not set — before
2026-10-01, the Pi booted in 1970 until NTP has passed — the server says so in its journal **at each
conversion**: `clock not set (system time 1970-…): the J2000/JNow conversion is made at a wrong
date; check `date` (NTP)`.

## The target

The rule of #131 (E8 § 6 point 4, retained, provisional until the capture):

- `:Sr`/`:Sd` pose **the target of the connection**, each part in the connection's epoch; each is
  also **the last right ascension or declination posed by anyone**;
- a `:MS#` (or a `:CM#`) takes the connection's own parts, and **for a part it has not posed, the
  last posed by anyone** — which covers one connection per frame (S14: `:Sr` on a socket, `:Sd` on
  a second, `:MS#` on a third). The journal says where each part came from. (Two parts posed in two
  epochs are both read in the right ascension's, and the journal says so.)
- once the `:MS#` is accepted, that target becomes **the held target**: one for the whole server,
  kept in **J2000**.

## The simulated position

`src/sim.rs`. It starts at the position given at launch (J2000). **A goto accepted takes it to the
target in a simulated time** (`--slew-seconds`, 8 s by default), linearly in right ascension (the
short way) and declination; meanwhile `:D#` answers `0x7F #`. A new `:MS#` during a goto starts again
from where the position is (E8 § 4.2: absorbed). `:Q#` stops it where it is. **A goto is refused
with `1` under the minimum altitude** (`--minimum-altitude`, −10° by default, TeenAstro's), computed
from the site and the system's time. **A `:CM#` journals the eye–tube offset it would have
measured: target minus position served, both J2000**, `ΔRA·cosδ` and `ΔDec` in arcseconds — and
applies nothing. The arrows and speeds are journaled; the position does not move with them.

**Its type of mount** (`--mount-type`, #267) is one of TeenAstro's four (`MountTypes.h:21`):
`altaz` (the default), `fork-alt`, `fork`, `gem`. It is a datum of the `Mount`, and only the ACK and
the first byte of `:GW#` answer from it, with the board's letters; nothing else of the simulation
depends on it. TeenAstro's « undefined » type (`L`) is not offered: a mount Cyclops serves has a
type. The journal's first line and `--check` (`mount_type …`) say it.

## The time and the site

`:GC#`, `:GL#` serve the **system's clock**, in UTC (`:GG#` = `+00.0#`): NTP in the image (a
convenience of the bench; in the product the time comes from the board's GNSS through the liaison,
and NTP leaves). `:Gt#`, `:Gg#` serve the **site given at launch** (in the product, the board's
GNSS). What an app pushes (`:SG`, `:SL`, `:SC`, `:St`, `:Sg`) is acknowledged and ignored.

## The journal

One line per event, on the standard output (in the image: syslog, tag `cyclops-lx200`), **the same
format for the server and the spy** (`src/journal.rs`):

```
2026-10-17T21:03:04.123456Z +12.345678 4030 c3 open 192.168.1.20:53422
2026-10-17T21:03:04.124100Z +12.346222 4030 c3 rx "#:GR#"
2026-10-17T21:03:04.124180Z +12.346302 4030 c3 note client stellarium: a lone '#' before its first frame (provisional sign, E8 § 4.5): served and read in J2000
2026-10-17T21:03:04.124390Z +12.346512 4030 c3 tx "05:34:32#"
2026-10-17T21:03:09.551020Z +17.773142 4030 c3 rx "#:Q#:Sr09:55:33#"
2026-10-17T21:03:09.551212Z +17.773334 4030 c3 tx "1"
2026-10-17T21:03:12.002501Z +20.224623 4030 c3 close closed by the client
```

- the instant on the system's clock (UTC, µs), then the seconds since the start on the monotonic
  clock (delays stay right when NTP moves the clock);
- the listening port (`-` for the program's own lines), the connection (`c<n>`, in order of
  acceptance, across ports; `c0` for the program's lines);
- `open` (the peer), `close` (why), `rx` (the bytes of one read from the client), `tx` (one write
  to it), `note` (what the server made of it: the client and its sign, a target posed, a goto
  accepted or refused and why, the held target, a sync's offset, the arrows, the clock not set);
- the bytes between quotes: printable ASCII as is, `\\` and `\"`, any other byte `\xHH` (`\x06`
  the ACK, `\xdf` Stellarium's degree sign, `\x7f` of `:D#`). A read or write longer than 32 bytes
  takes several lines, the next ones `rx+`/`tx+`: BusyBox's syslogd cuts lines at 256 bytes.

**Rewriting a session as an E8 sequence**: `journal::parse` reads a line (behind syslog's prefix,
too) and `journal::streams` gives, per (port, connection), the reads and writes in order with their
instants — the `rx`/`tx` of a sequence, ready to become a test (`tests/sequences.rs`,
`the_journal_rewrites_a_session_as_its_sequence`).

## The spy

`cyclops-lx200-spy --listen ADDRESS --to HOST:PORT` (`src/spy.rs`): it listens, opens **one
connection to `HOST:PORT` per client connection**, relays each read whole and in order, both ways,
**unchanged**, and journals both ways in the server's format — `rx` what the client sent, `tx` what
came back. A side that closes its sending half has it closed on the other side; the connection ends
when both ways have. It serves in front of Cyclops's server, and **in front of the Wi-Fi relay of the
TeenAstro board** (its ESP, port 9999, one client at a time: the spy opens one upstream connection per
client, no more). Upstream unreachable: the client's connection is closed, and the journal says why.

## TeenAstro's codec, and where the server differs from the board

`src/codec.rs` is **TeenAstro's `libraries/TeenAstroCommandDef/src/CommandCodec.cpp` (and
`CommandCodec.h`), ported to Rust function for function**, at commit `efe66bd` (1.6.11); the copy under
`fake-mount/upstream/`, its reference, is at `dbf2e36` (1.6.12) since #205, where the codec is
unchanged, with its copyright (Charles Lemaire, GPL-3.0-or-later, compatible with the
repository's GPL-3.0-only): `hmsToHms`, `hmsToDouble`, `dmsToDouble`, `doubleToHms`, `doubleToDms`,
the functions the server calls (`dateToYYYYMMDD`, `char2RA`, `char2AZ` and `char2DEC`, which it never
called, were removed by #284). The arithmetic is in the C's order (the bytes of a
formatted value depend on it) and **upstream's quirks are kept** — a « fix » would be a difference
from the board: `05:xx:yy` reads 05:00:00; low precision takes `sDD*MM:SS` and drops the seconds;
a value a hair under 24 h writes `24:00:00`. Where the C depends on the machine the port follows the board, a
Teensy (ARM, `char` unsigned).

**The deviations wanted from the board** (E8 § 4), each listed in `tests/codec_vs_board.rs`:

- `:Sr` reads the short form `HH:MM.T` in high precision and the long `HH:MM:SS` in low (the board
  refuses each in the other precision); `:Sd` reads the short `sDD*MM` in high precision (Stellarium
  always sends the long form; INDI follows the format it read);
- `:Sd` in low precision keeps the seconds of a long form (the board drops them); read back in low
  precision, the bytes are the same;
- `:U#` is the connection's, not global; the bytes before `:` are skipped, not the frame; frames up
  to 64 bytes, not 27;
- the replies E8 § 2.3 changes: `:MS#` codes `0`/`1`/`2` only, `:CM#` always `N/A#`, `:GVP#`
  `Cyclops#`, `:SG`/`:SL`/`:St`/`:Sg` always `1`, `:hP#` silent.

## The tests

`cargo test --locked -p cyclops-lx200`, in the suite (`ci/check.sh`):

- **`tests/codec_vs_board.rs`** (#131, point 2): the same frames to the server and to **the board's
  firmware**, the fake mount (`fake-mount/`), and their replies compared. The position, in both
  precisions: 319 values — the edges, values a nanodegree around whole seconds of time and of arc,
  where the rounding turns, and 300 pseudo-random ones — each posed on the board as its target
  (`:SrL`/`:SdL`, exact decimals) and given to the server as its position from the same decimal
  string: the board's `:Gr#`/`:Gd#` (the same codec functions as its `:GR#`/`:GD#`,
  `MU/Command_G.cpp`) against the server's `:GR#`/`:GD#`. The forms of a target: 21 of `:Sr` and 23 of
  `:Sd` (a tab, VT or FF before a number among them: `strtol` skips it, as the board), in both precisions, accepted or refused as the board does, the listed deviations apart — each
  met, none more — and what both accept read back with the same bytes. A change of one digit of the
  ported rounding turns it red. The type of mount (#267): the board set to each of its four types
  (`:S!n#`, its reboot), its ACK and the first byte of its `:GW#` against the server's for the same
  type;
- **`tests/sequences.rs`** (#131, point 9): the sequences of E8 § 5.3 that need no mount — S1, S2,
  S6, S7, S10, S13, S14, S15, and the server's side of S3, S4, S11 — on real sockets, the server on
  its own `current_thread` runtime, with a fixed clock; the journal rewritten as a session's sequence;
  the recommended frames; a German mount served, and every type's letter on the ACK and `:GW#`
  (#267); the clock not set and its floor; every arrow and speed; the signs after
  recognition; a target of mixed parts and epochs; `:Q#` during a goto. Scaled where E8 says « 10
  minutes » (S1: 60 pairs, every one answered; how fast is not judged, the CI judges the code, not
  the machine's speed: the latency is for a measurement on the Pi). Positions are compared by the
  tests' own oracle, the angle between two (`tests/common/`, test code since #284), proved first on
  exact geometry;
- **`tests/program.rs`** (#167): the binary `cyclops-lx200` as built, its arguments, bounds and
  refusals (exit 2), `--version`, `--help`, the `mount` and `mount_type` lines of `--check`; then its server, on an
  ephemeral port (`--listen 127.0.0.1:0`), at the system's clock, its journal read on stdout;
- **`tests/spy.rs`** (#131, point 8): five connections at once through the spy, every byte value
  both ways in reads of uneven sizes, relayed unchanged; the journal read back gives each connection's
  bytes both ways, exactly; the spy in front of the server sees what the server journals; an
  unreachable upstream;
- the unit tests: the codec's forms; the astronomy against references it did not compute — Meeus's
  examples 12.a, 12.b (sidereal time, to 1e-6°), 13.b (altitude and azimuth), 21.b (precession),
  Meeus (12.4) and Lieske's angles evaluated by hand at two centuries, the calendar
  walked a day at a time from 1600 to 2400; the frames; the journal's escape and reader; the
  simulation. The tests of the codec and of the journal's reader run under a bound of real time
  (10 s), so that a loop that never ends is a named failure, not a hang.

The server's side of S3, S4 and S11 only: **the board's side waits for point 3** (the server on the
liaison), and goto and sync are judged here in the journal and in what the app shows.

## What is provisional

- the **signs** that recognise the client, and so the epoch served (E8 § 4.5);
- the **rule of the target** across connections (E8 § 6 point 4);
- the **form of `:SC`** (E8 § 6 point 1), chosen at launch;
- **JNow** as precession only;
- what SkySafari, Stellarium Mobile and Luminos send, their delays, `:D#`, one connection per
  command or not: unknown here (closed apps) — **the capture of E-3 tells**, and its traces become
  sequences of this suite.

## Dependencies, licences

The crate is GPL-3.0-only; `src/codec.rs` is a port of TeenAstro's GPL-3.0-or-later code (its
header says so). One dependency: **tokio** (MIT; features `rt`, `net`, `io-util`, `time`), the
server's loop (Q7 of the workshop's `plans/architecture-processus.md`) — with `mio`, `socket2`,
`bytes`, `libc`, `pin-project-lite` (MIT or Apache-2.0), checked by cargo-deny with the workspace. The tests also use the fake mount.
