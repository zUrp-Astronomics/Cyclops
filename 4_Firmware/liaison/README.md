# cyclops-liaison — the only writer on the mount's line

**Date** : 2026-10-17
**Dernière révision** : 2026-10-25
**Statut** : actif — the liaison process: the line, the session, the state, the time, the socket, the relay of the hand controller, the operation of the rate offset; tested against the fake mount, and end to end with the ported hand controller; the user's lane (1d) comes next
**Référencé par** : `CLAUDE.md`, `4_Firmware/Cargo.toml`, `4_Firmware/README.md`, `7_Docs/contrat-teenastro.md`, `7_Docs/contrat-socket-liaison.md`, `7_Docs/degradation-sync-teenastro.md`, `4_Firmware/messages/README.md`, `4_Firmware/shc_cyclops_teenastro/README.md`, `7_Docs/contrat-superviseur.md`

`cyclops-liaison` is **the process that holds the TeenAstro board's hand-controller line**
(`7_Docs/contrat-teenastro.md`, « CT », § 0 and H2): the only writer on it, it keeps the exchange
discipline, the session and the state of the mount, establishes the time, and publishes all of it
on its local socket (`7_Docs/contrat-socket-liaison.md`) without ever waiting for anybody. The
pointing (point 2 of the daemon's plan) will ask it for **operations**, not frames; **the ported hand
controller** reaches the mount through its **relay** (1c), on the same line, under the same
discipline, through the same queue; the user's lane (1d) will join them.

- [Run it](#run-it)
- [The line](#the-line)
- [The loop](#the-loop)
- [The session and the state](#the-session-and-the-state)
- [The time](#the-time)
- [The operations](#the-operations)
- [The rate offset](#the-rate-offset)
- [The relay of the hand controller](#the-relay-of-the-hand-controller)
- [The stop line of the lane](#the-stop-line-of-the-lane)
- [The socket, the heartbeat](#the-socket-the-heartbeat)
- [The tests](#the-tests)
- [What is left](#what-is-left)
- [Dependencies, licences](#dependencies-licences)

## Run it

From `4_Firmware/`:

```
cargo run --locked -p cyclops-liaison -- --serial /dev/ttyAMA0 \
    [--socket /run/cyclops/liaison.sock] [--supervisor PATH] [--relay 127.0.0.1:4031] \
    [--time-origin /run/cyclops/liaison-time-origin.json | --no-time-origin] \
    [--rate-offset-mark /run/cyclops/liaison-rate-offset.json | --no-rate-offset-mark] \
    [--max-clients 16]
```

On a PC, against the fake mount's bridge (`4_Firmware/fake-mount/README.md`, « The bridge »):

```
cargo run --locked -p cyclops-fake-mount --bin cyclops-fake-mount-bridge -- --shc 127.0.0.1:0 \
    --setup ':S!3#' --setup ':St+45*00:00#' --setup ':Sg+000*00:00#' --settle 2
cargo run --locked -p cyclops-liaison -- --tcp 127.0.0.1:<port> --socket /tmp/liaison.sock \
    --no-time-origin
```

and put the ported hand controller on its relay (`4_Firmware/shc_cyclops_teenastro/`, built by
`make` there; `--hat sim` needs no HAT):

```
4_Firmware/shc_cyclops_teenastro/build/shc_cyclops_teenastro --relay 127.0.0.1:4031 --hat sim \
    --sim-control 4040 --eeprom /tmp/shc-eeprom.bin
```

then speak to the liaison with any client of JSON lines, `socat - UNIX-CONNECT:/tmp/liaison.sock`:
`{"type":"hello","protocol":"2.4","peer":"me","software":"0"}`,
`{"type":"subscribe","states":true,"events":true}`,
`{"type":"request","id":1,"action":"mount.check"}`. Its journal — every event — goes to stderr,
without ever waiting for it ([The journal](#the-journal)).
`--help` lists the timing parameters (those of the degradation's § 3.2).

The line may be absent at the start: the liaison opens it again at each opening. It never sets
the system's clock — chrony owns it (#310) —: it publishes how far that clock is from the board's
time, and so needs no capability. The product image runs it on the Pi's UART under the supervisor, its relay on
`127.0.0.1:4031`, its socket open to the group `cyclops-liaison-clients` (`../image/README.md`, « The
product image », #334).

## The line

**Any byte stream** (`src/wire.rs`): the Pi's UART, a pseudo-terminal, a TCP connection. A serial
port is set raw at the board's rate (57 600 bauds, 8N1, no flow control) and **never flushed**: a
process that dies still sends what it gave the kernel (degradation S33). The bytes are waited for
with `poll`, up to a deadline. **At its deadline the line is read once more, without waiting**
(#159, `Liaison::wait`): a reply already in the buffer then is received, not lost. The deadline
passes while the loop serves its socket, or while the process is preempted, and the bytes may have
come well within it: the delay bounds the board's answer (CT D3), not the liaison's turn; and D1's
`‹silence›` ends with the buffer emptied for real, never with bytes a late turn did not read (B1).
The wait stays bounded (B3): that read does not wait [test
`a_reply_in_the_buffer_at_its_deadline_is_received`]. The delays and limits that are the UART's
are parameters (`src/config.rs`), not laws of the liaison.

The clock is **`CLOCK_BOOTTIME`**, common to Cyclops's processes; the tests put the board's virtual
clock in its place, through the same trait (`Wire`).

What reaches the board from the liaison itself is a `Frame` (`src/frame.rs`), **the readings of the
closed set** (CT § 3); a `WriteFrame`, **its writing frames**, today `:SXRr,<hex16>#` and
`:SXRd,<hex16>#` in canonical form, built from a value (#163); — there is no way to make a frame from
arbitrary bytes — or a `LaneFrame` (`src/lane.rs`), the frames of the lane's table its stop line sends (`:Q<d>#`,
`:Q#`). The lone `#` of the opening (D5) is written by the opening alone. The relay's frames are the
hand controller's, as it writes them, under the relay's guards (CT § 0): neither the closed set nor
the canonical forms apply to them.

## The loop

One loop, which **nothing blocks** (Q7: no runtime; std and `poll`), and **one thread on the
line**: the loop's. The journal has a thread of its own (`src/journal.rs`), which writes its lines
to standard error and never touches the line nor waits for the loop:

- every wait on the line is cut into slices of 5 ms at most (`service`); between two slices the loop
  accepts the socket's clients, reads their requests — each within the bounds of a pass ([The
  bounds of the clients](#the-bounds-of-the-clients)) —, publishes its state at its cadence, sends
  its heartbeat, and writes to each client what its socket takes;
- the line goes **one exchange at a time** (D1: `‹silence›`, the buffer drained, the frame in one
  write; D3: the reply in its form, the delay starting again at each byte; D4: after an expired
  delay, an invalid reply or unexpected bytes, a `:GXAS#` first, which validates itself);
  `‹N échecs›` in a row lose the session, polluted exchanges included — bytes after a reply's `#`,
  or drained by the next silence, are the trail of that exchange, which fails without an
  `exchange_failed` [arbitrage de l'architecte, 2026-10-18] (#215; `Liaison::exchange_out`); one
  exchange is bounded on the line's clock (B3, the test `engine::bound`);
- an operation holds the line from its first frame to its last (D2); a request that comes meanwhile
  waits in the queue, its wait measured and published.

## The session and the state

- **Out of session**, it opens (D5: the lone `#`, `‹délai max›`, `‹silence›`; `:GVP#`, `:GVN#`;
  `:GXrg#`, `:GXrt#`, `:GXEO#`, `:GXAS#`, `:Gtf#`, `:Ggf#`) every `‹période de reprise›`. What the
  `#` made the board say — the residue of a frame cut by a power failure of the Pi — is classified
  (degradation F6) and published, with `:GXAn#` read too. A product other than `TeenAstro`, a version
  other than `1.6.11` and `1.6.12` (H1, `engine::BOARD_VERSIONS`): nothing else is sent. The session
  open, it reads the commissioning (below): `:GVb#`, `:GVB#`, `:GXCS#`.
- **In session**, it reads `:GXAS#` every 250 ms when the line is free, and every second what
  `:GXAS#` does not show of a broken hypothesis (H5, H6).
- **Published**: the session (`searching`, `identified`, `mute` since…, `unexpected_version`), the
  hypotheses H1, H3 to H6, the last `:GXAS#` decoded whole — **the guiding whole**: byte 3 bits 5-7,
  byte 2 bits 0-3 and 7 — with its age, **the mount type** (H3, #201: its code and its name, and
  `mount_type`, what is verified in alt-az only — the rate offset and OPM — on any other type; read
  and published, it blocks nothing: H3 holds once read, whatever the type), the versions, the site, the settings, the state of a
  restarted board (F4) and when a restart was seen, the exchanges' counters, the serialisation.
- **The commissioning, read** (`src/commissioning.rs`; `7_Docs/contrat-mise-en-service.md` § 3;
  protocol 2.1, #363): the state `commissioning` — its four points (the hardware floor, a TMC driver
  over SPI, `:GVb#` and `:GVB#`; the microsteps at 1/256, byte 14 of each motor of `:GXCS#`; off
  alt-az, the tracking compensation on both axes, in each `:GXAS#`; the GNSS time, not applicable
  while the patch 0006 is not in the contract) and `done`, `true`, `false` or `"unknown"`, read on
  the board whatever tool wrote it. Read at each opening; `:GXCS#` again after a relayed `:SXM…#`,
  `:T1#`, `:T2#`, `:SXTP…#`, `:$…#`, and every `‹relecture mise en service›` (10 s,
  `--commissioning-ms`) when the line is free; every point on `mount.read_commissioning`. A point
  that changes is the event `commissioning_read`; at the loss of the session every point is unread
  again. Only readings of the closed set: the operation that writes, `mount.commission`, comes later.
- **The configuration of the motors** (`src/gxcs.rs`, `src/commissioning.rs`;
  `7_Docs/contrat-enregistrement.md` § 10, S1 and S2; protocol 2.2, #370): the state
  `configuration`, from the same `:GXCS#` as the microsteps, at the same date — per axis (motor 1,
  motor 2) `current` (`low_ma`, `high_ma`), `reduction` (× 1000), `steps_per_turn`, `microsteps`,
  `reversed`, `silent`, `backlash_setting` (`arcsec`, `rate`), the fiche's variables in their form
  `V` (`7_Docs/contrat-fiche.md` § 5.5), with `read_at_ns` and `cause`. Bytes 0 to 31 only, the
  motors as they run, in RAM: `:SXMm` writes the EEPROM alone, and the silent mode it sets shows
  after a restart of the board. **Absent** (`null`) until a reading succeeds in the session, and
  from the loss of the session; a reading that fails — a reply out of its form, a checksum wrong —
  keeps the last one read well, with its date. Each reading that changes a value is the event
  `configuration_changed`, one per axis, before and after each value; the first of the session
  is one, from nothing. `driver` is read in the commissioning, its point `hardware`.
## The time

`src/time.rs`, CT H7 and propositions 1 and 2 (arbitrated by the human on 2026-10-17), and the
architect's decision of 2026-10-19 (#310): the board's time and site are published, never
propagated to the Pi.

- **origin GNSS** when a reading at home or parked shows byte 3 bits 0, 1, 2 at 1; **set by hand**
  when a time and a date were relayed and accepted since the board's last start — through **the entry
  point the relay calls**, `Liaison::relayed_time_setting(Setting)`
  (`7_Docs/contrat-socket-liaison.md`, « L'heure »); **not established** otherwise;
- **published**, even when not established (marked so in the state), with **how far the system's
  clock is from it** (`system_clock.offset_ms`, at each reading; the board gives whole seconds, its
  time is taken at the middle of the second read). The liaison **never sets the system's clock**:
  chrony owns it; giving chrony the board's time as a source is a later ticket;
- **across a restart of the liaison**, the established origin is kept in a file under `/run`,
  written atomically; at the next start it stays established if the board's time and the system's
  still agree within a second and the board is not in the state of a restart; a restart of the board
  forgets it. A write or a removal of the file that fails is said in `time.system_clock.last_error`;
  a file already gone is not an error.

The liaison refuses nothing for want of an established time: that is the pointing's.

## The operations

A client asks for an **operation by name** (`src/ops.rs`, a table: adding one is adding a line); the
liaison runs it whole, serialised, and answers its result or a refusal with a reason of the single
table (`cyclops_messages::Reason`). A client that leaves in the middle never leaves the line
half-way: the operation ends, and its response has nowhere to go (event `orphaned`). The operations
of #142 are readings of the closed set: `mount.identify`, `mount.read_state` (judged on its reading),
`mount.read_site`, `mount.read_settings`, `mount.check` (step 0 of the degradation's § 4.3),
`mount.read_model`; `mount.read_commissioning` (protocol 2.1, above; since 2.2 it updates the
configuration too); and the first that write, the
rate offset's (below). Each operation carries the protocol version that added it (`since`): a client
whose `hello` said an older one is answered `unknown_action` for it. The other operations of
CT § 6 come with points 3 and 5, with their writing frames and the guard of intent their name
carries (CT § 8: never `:A0,r<n>#` nor `:AB#` to re-align).

## The rate offset

`src/engine/rate.rs` (the sequences on the line), `src/rate.rs` (the owner, the lease, the mark),
`src/frame.rs` (the canonical form); CT § 6.4 ; the socket's contract, § 4.5 ; the degradation,
§ 5.11, S71 to S88 (#163, K4). The pointing (K7) holds a target by posing a rate offset about once a
second; the liaison builds the frames, keeps what it posed, and takes it back when nobody does.

- **`mount.set_rate_offset`** `{"ra_rate": ρ, "dec_rate": δ}`: two finite numbers (`bad_request`),
  |ρ| ≤ 1 and |δ| ≤ 15 (`‹borne›`, `out_of_range`), H4 to H6 holding (`hypothesis_broken`) —
  nothing reaches the line otherwise. The mount type is not a guard (#201): off alt-az the pose
  goes, and `:SXRd` answers `0` where the compensation is on RA alone (S72). Then the mark written, the lease renewed, `:SXRr,<ρ>#`,
  `:SXRd,<δ>#` (**δ = 0 posed as the signature**, `ff00000000000000`: never « fixed » into zero, it is
  what tells Cyclops's δ after a restart of the Pi), `:SXRr` back to zero at once if `:SXRd`
  answers `0`, and `:GXAS#`, on which it is judged: the values read, `match` to the bit, the reply of
  `:SXRd`, the tracking and the mode, the owner, the lease left. **It gives back what it read; it
  decides nothing more** (what the pointing does of a readback that differs is K7's).
- **`mount.cancel_rate_offset`**: on a reading younger than `‹fraîcheur›` (150 ms), read if needed,
  the offset is cancelled only if it is Cyclops's (`:SXRr` and `:SXRd` at zero, `:GXAS#`); another
  client's is never touched (`sent` false). Allowed under a broken hypothesis (CT § 6.1).
- **The owner**, after every reading: `cyclops` when bytes 68 and 76 are what the last pose may have
  left, to the bit; `other`; `none`. A change from `cyclops` is said (`rate_offset_changed`, with the
  relayed frame that did it, if any), and removes the mark. **A pose over another client's offset is
  not refused**: the pointing does not ask for one but on an action of the user.
- **The lease** (`‹bail décalage›`, 5 s, `--lease-ms`): renewed by each pose, closed by a
  cancellation; at its end the liaison cancels its own offset itself (`lease`). It is the board's
  offset's, not a client's: a pointing that restarts and poses nothing lets it end.
- **The mark « en vol »** (`--rate-offset-mark`, under `/run`): written atomically before each pose,
  removed when a reading shows no offset of Cyclops. **At the opening**, with the mark, any offset read
  is Cyclops's and cancelled (`mark`) — even this liaison's last pose, its lease running [architect,
  2026-10-18]; without it, at a run's first opening, a δ carrying the signature is cancelled
  (`signature`), another offset is left and said (`rate_offset_found`). The two limits, the
  degradation's R12 and R14, are tested to show them.
- **The cancellation due** (#395; CT § 6.4, « À l'ouverture »): a cancellation of the opening that
  ends without zero read — an exchange failed, the session kept or not, or a readback not zero —
  stays due under its cause; the liaison tries it again at most once per `‹période de reprise›`
  (1 s) after the last, a turn of its loop's own work, without a ceiling, until zero is read or a
  pose of Cyclops replaces it. Meanwhile any non-zero offset read is Cyclops's (the rule of the
  opening, prolonged: R12 and R14 last as long), and the mark stays; the mark is written when the
  obligation begins if it is not there (the signature), so the obligation survives a loss of the
  session and a restart of the liaison.
- Published: the state `rate_offset` (the values read, the owner, the last pose, the lease left, the
  mark, the cancellation due) and five events, `rate_offset_set` (a holding begins),
  `rate_offset_cancelled`, `rate_offset_changed`, `rate_offset_found`, `rate_offset_cancel_due`
  (the cancellation of the opening failed, still due).

## The relay of the hand controller

`src/relay.rs`, `src/engine/handset.rs`; CT § 0 (« le relais de la raquette portée ») and § 13.2;
the socket's contract, § 10.

- **A local TCP port**, `--relay` (`127.0.0.1:4031`): a loopback address, never 4030 nor 9999 (the
  apps'); port 0, one the system chooses, said on stderr (`relay listening at …`). With `--socket`,
  it makes the liaison multi-instance. **One connection at a time**: a second is closed, and said
  ([The bounds of the clients](#the-bounds-of-the-clients)). The ported hand controller joins it
  with `--relay HOST:PORT`, unchanged.
- **Frames assembled whole**, as TeenAstro's relay and #82's read them, and put in **the queue of the
  operations**: a frame passes between two operations, never in the middle, in session or not; its
  wait is measured and published (`relay.wait`). A frame the client did not finish dies with its
  connection. The reply is read in the form of TeenAstro's own table (`src/lx200.rs`, its
  `getReplyType` ported line by line), with `‹délai(c)›`, doubled for a reading `:G…#`.
- **The guards** of CT § 0, taken from #82: `:SB…#` answered `0`, `:U#` and frames over 27 bytes
  not sent; a lost reply makes the next exchange a `:GXAS#`, and counts among the failures that lose
  the session; after a frame that restarts the board, `:GVP#` must answer or the session is lost;
  after a setting, the site, the time, park or home, the settings and the site are read again, and
  the model after an alignment, a sync or a setting; a `:AA#` accepted suspends the pointing's syncs
  until its two syncs close it, read back, or `:AB#`/`:AC#`.
- **Proposition 3**: `:MS#`, `:MA#`, `:MU#` pass only after a `:GXAS#` that shows no goto; else the
  hand controller gets `5`, unsent.
- **The gestures** (CT § 13.2, `src/gesture.rs`): each is read back with a `:GXAS#` and published as
  a numbered event, `handset_gesture`, with its class — `target`, `drop`, `reframe`, `relayed`,
  `nothing` — and what the reading established; the state `handset` (connected, identified, its
  `:AA#` session, its pier side request, its last goto, its move under way). The time and the date
  set by hand, relayed and replied `1`, go to `Liaison::relayed_time_setting`. **The liaison
  publishes; what the pointing does with it is points 3 and 5.**
- **Its periodic work first.** The opening, the reading of the state, the stop line and the
  re-readings pass before the queue when they are due, and one frame of the hand controller passes
  between two openings: a hand controller that polls without a pause (as the ported one does)
  starves neither.

## The stop line of the lane

`src/lane.rs`, `src/engine/handset.rs`; CT § 13.1, the line `move stop`, which 1c lays inside the
liaison [architect, 2026-10-17]; 1d will expose the lane on the socket. `:Q<d>#`, the guiding read
back at 0 within `‹délai freinage›` (2 s, `--brake-ms`), `:Q<d>#` again, `‹N arrêts›` (2,
`--stops`) in all, then `:Q#` **only when no goto is read**, and « not stopped » said. It does not
hold the line between its frames. It runs for **proposition 10** (the hand controller's connection
closed on a move it started) and **proposition 11** (a guiding « buttons » read at an opening and
again a `‹période de reprise›` later, no move held by the relay or the lane: `:Qn#`, `:Qs#`,
`:Qe#`, `:Qw#`). Event `move_stop`.

## The socket, the heartbeat

A Unix stream socket (`src/server.rs`), JSON lines of `cyclops-messages`: the `hello` and its
version, states at 250 ms even without change, numbered events with « since n », operations
always answered, a slow client that loses messages and never blocks the loop. The heartbeat goes
from the main loop to the supervisor's datagram socket every second; a frozen loop stops it. All of
it is the contract `7_Docs/contrat-socket-liaison.md`.

## The bounds of the clients

No local client, of the socket or of the relay, holds the loop or grows the liaison's memory
without bound, whatever it sends and however many of them there are (#394; the socket's contract
§§ 2, 3.3, 10). **Beyond a bound the client pays, not the line**: it is closed, never served more
slowly by a liaison that would slow down for it.

| Bound | Value | Beyond it |
|---|---|---|
| connections accepted in a pass, at the socket and at the relay (`server::ACCEPTS_PER_PASS`, `relay::ACCEPTS_PER_PASS`) | 4 each | they wait in the listening socket's backlog, for the next pass |
| bytes read from a client of the socket in a pass (`server::READ_PER_PASS`), lines handled (`LINES_PER_PASS`) | 16 KiB, 64 lines | they wait in the client's read ahead (4 KiB at most) and in the kernel; a pass's requests are at most 64 per client |
| clients of the socket connected at once (`--max-clients`) | 16 | one more is answered `goodbye` (`over_limit`) and closed; said by `client_refused`, counted in `socket.refused` |
| a client's outbox (the socket's contract § 3.3) | 64 KiB of events, 256 KiB of what it asked for | events dropped; past 256 KiB, closed, with a `goodbye` if its socket can still take one whole; said by `client_closed`, counted in `socket.closed_not_reading` |
| bytes read from the relay's connection in a pass (`relay::READ_PER_PASS`) | 8 KiB | they wait in its read ahead (512 bytes at most) and in the kernel |
| frames of the hand controller in the liaison's queue (`relay_pending`), whatever their connection, an ACK counted as a frame | 8 | the relay stops reading its connection until they are served; the most at once is `relay.queued_peak` |
| replies waiting for the hand controller (`relay::OUTBOX_MAX`), and the connection's send buffer asked of the kernel (`relay::SEND_BUFFER`) | 16 KiB; 4 KiB (Linux doubles it) | the connection is closed — the hand controller, which does not speak the protocol, has only the close —, said by `handset_disconnected` (`cause` `not_reading`), counted in `relay.closed_not_reading` |
| connections refused, at the socket and at the relay, said (`REFUSALS_SAID_EVERY`) | once a second at most | each event, `client_refused` or `handset_refused`, carries the `count` it says |

**The memory they can hold, at most**: a client of the socket, its line being assembled (1 MiB,
`MAX_LINE`), its read ahead (4 KiB) and its outbox (256 KiB), about 1.26 MiB — **some 20 MiB for the
16 clients**, 4 % of the Pi Zero 2 W's 512 MB; the relay, a frame being assembled (256 bytes), its
read ahead (512 bytes), its replies waiting (16 KiB) and 8 frames queued (256 bytes each), about
19 KiB. The kernel keeps each socket's buffers besides, at the system's defaults (208 KiB for the
send buffer of a Unix socket on the host of the tests, `net.core.wmem_default`); the relay's is
asked small, a loopback connection taking megabytes from a peer that does not read (2.6 MB
measured on that host).

**The ceiling of 16 clients**: the product image starts one client today, the collector
(`../image/br2-external/board/zero2w-ost/overlay/etc/cyclops/supervisor.json`); the architecture
plans five — the conduite, the pointing, the LX200 server, the PHD2 façade, the collector — and the
socket's contract names the HAT and the webapp besides (§ 0): seven. Doubled, for a client that
restarts and connects again before its old connection is seen closed, and for a tool plugged in to
look (a spy, a test client): 14; 16.

**`TCP_NODELAY`** on the relay's connection (#82: a frame after one without reply must not wait for
a delayed acknowledgement): a failure is said, in `handset_connected` (`nodelay_error`) and in the
state (`relay.nodelay_failures`, `relay.nodelay_error`). It does not fail on a loopback connection
just accepted, and the tests cannot provoke it on the host: the proof is the reading of
`Relay::poll`.

## The journal

Its lines for the human — its start (`listening at …`, `relay listening at …`), a line absent at
the start, and **every event** (`liaison: event <n> <kind> <body>`) — go to its standard error
through its journal, `src/journal.rs`: the loop puts a line in a queue bounded at 64 KiB and
returns; a thread of the journal's own writes it. On the images
that stream is a FIFO read by BusyBox's `logger` (`../image/README.md`, « The start, the users,
the UART, the journal »):

- **the `logger` dead**: the writes fail (`EPIPE`); the lines are lost and counted, and the
  liaison goes on — it serves the line, its socket, its relay, and beats. A dead journal stays dead
  until the liaison is started again; the events are on its socket all the same, and in the
  collector's record;
- **the `logger` held**: the pipe fills, the journal's thread waits on it, the queue fills, and the
  lines past it are lost and counted; the loop never waits — the heartbeat and the line's
  deadlines are kept. Once the `logger` reads again, the first line written is preceded by
  `cyclops-liaison: journal: <n> lines lost`, the count since the last line written.

How the journal is made (`src/journal.rs`):

- the binary starts it once, first (`journal::start(name)`); `journal::line(text)` then writes from
  anywhere. Before `start` — the library driven by a test in its own process — a line goes nowhere;
- a line is put in a queue bounded at **64 KiB** (`MAX_PENDING_BYTES`, a pipe's capacity; one
  longer line passes when nothing waits), and the caller returns: it takes only the queue's lock,
  which the writer holds to pop a line and never while it writes. **One thread of the journal's
  own** writes the lines, in their order, each with its `\n`;
- a line the queue cannot take or the stream refuses is **lost and counted**; the next line the
  stream takes is preceded by **`<name>: journal: <n> lines lost`** (`1 line lost`), the count since
  the last line written; the lines themselves keep their text;
- `journal::flush(within)` gives the last lines a bounded time before the process exits
  (`EXIT_FLUSH`, 200 ms).

**The collector compiles the same file** as its own module (`#[path]` in
`../collector/src/lib.rs`): one source for the two journals, and no dependency between the two
crates. The journal is not in `cyclops-messages`, the crate of what the processes say to each
other. Its unit tests (lines in order; a dead stream that loses and counts each line; a held one
that never holds the caller and whose next line says the loss; the loss line's form) run in both
crates. The supervisor writes its own lines to syslog itself, with the same rule
(`7_Docs/contrat-superviseur.md` § 8); the hand controller, in C++, has its own of the same form
(`../shc_cyclops_teenastro/src/journal.*`).

Its exit statuses do not depend on its journal: **2** for a wrong usage, **1** when its socket or
its relay cannot be made, a dead journal or not — the last lines are given 200 ms at most to
leave. Before #383 a dead journal made the next `eprintln!` panic (the status 101, the liaison
stopped at its next event) and a held one stopped the loop.

## The tests

Against the fake mount (`4_Firmware/fake-mount/`), the board's own firmware on a virtual clock: the
liaison's line is a link of its hand-controller port and its clock the board's, so a minute of the
board takes a fraction of a second, deterministically. Every byte the liaison writes is recorded,
and the tests hold it to the readings of the closed set. From `4_Firmware/`:
`cargo test --locked -p cyclops-liaison`; they run in `ci/check.sh`.

- `tests/degradation.rs`: the situations of the degradation the liaison holds, named as it names them
  (`deg_s01_…` to `deg_s63_…`), and the entry point of the setting by hand; since #163, the
  liaison's part of the rate offset's situations, `deg_s71_…` to `deg_s88_…` and `deg_r14_…` — the
  residues of a cut `:SXR…` frame left in the board's buffer by cutting the line in the middle of
  the frame (the fake mount's tamper), the board restarted, the session lost. Who holds every other
  situation, S01 to S64, is the degradation's § 12.
- `tests/degradation.rs` also holds **the situations of 1c** (S18 and S19 for the relay's part, S55
  to S63), under the degradation's names, or names of 1c's own where those suppose a sequence of
  the pointing (§ 12 of the degradation); and S33's part, on a pseudo-terminal.
- `tests/relay.rs`: the relay — frames whole and their replies, the guards, one connection at a
  time, the gestures and propositions 6 to 9, the stop line (never `:Q#` on a goto read), and the
  wait of the hand controller's frames behind this liaison, measured (the longest: the opening,
  about 2.1 s, under the hand controller's 4 000 ms). A test client plays the hand controller on the
  relay's port.
- `tests/commissioning.rs`: the reading of the commissioning, the tests of
  `7_Docs/contrat-mise-en-service.md` § 7 (`mes_…`): each point read done or not, a board configured
  by another tool on the USB port or through the relay, `done` unknown out of session, nothing
  changed on the board, the cost on the line, and a client of `2.0` that does not know the action.
- `tests/configuration.rs`: the configuration of the motors (S1, S2) — published by axis, each
  value accepted by the fiche's decoder (`cyclops-fiche`) as `equals` of a dependency; absent before
  the opening and from a loss of the session or a restart of the board; one `:GXCS#` for it and the
  microsteps' point; an event at each change, relayed or made on the USB port, none without one; a
  reply that is not one, kept.
- `tests/journal.rs`: the binary on the fake mount (a TCP bridge of the test's, the board's clock on
  the wall clock), its standard error a pipe the test plays as the images' `logger`: closed once
  the start-up lines are read, the liaison opens its session, serves the line and beats every
  100 ms; full before it starts and never read, the same, and its lines come once it is read
  again; and its exit statuses (2, 1) with a dead journal.
- `tests/bounds.rs`: the bounds of the clients — while a client floods the liaison (connections
  without end, to the socket and to the relay; writes without end; bytes outside a frame, then a
  frame never finished; a burst of ACKs), the heartbeat within its period, the readings at their
  cadence, and a healthy client that gets every state and every response; each bound's length,
  and what happens beyond it: a connection beyond the ceiling, a client that does not read its
  refusals or its responses, a hand controller that does not read its replies, refusals in a
  burst; the queue's bound across a reconnection. A flood shows a pass that no longer ends — the
  bench's watchdog fails the test —, not the CPU a pass takes, which is real time and not the
  board's; the unit tests of `src/server.rs` and `src/relay.rs` count a single pass.
- `tests/socket.rs`: the socket's contract — the `hello` and the version (a client of `1.x` closed at
  its `hello`), every request answered, an
  unknown action refused, the operations, the wait measured, a client gone in the middle, « since n »
  and the gap, a slow subscriber that never blocks, the heartbeat that stops when the loop freezes.
- The unit tests of the modules: the frames, `:GXAS#` and `:GXCS#` decoded and refused, the
  configuration kept and its changes, the residue's classes, the
  board's date, the line on a TCP connection, the reply forms of TeenAstro's table, the frames
  assembled, the gestures' table, the stop line's frames.
- **End to end**, outside `check.sh`: the ported hand controller drives the fake mount through the
  binary `cyclops-liaison` on `--tcp`, the effect read on the bridge's USB port —
  `4_Firmware/shc_cyclops_teenastro/tests/liaison_tests.cpp`, in the CI job `shc` (`ci/shc.sh`).

Two facts the fake mount's board cannot show — it is a VERSION 240, a Teensy 3.2 without the
encoders' pins, which refuses `:SXME` and `:SXEE` (`HASEncoder`) — are posed in the packet instead:
motors off (S14) and encoders on (S16), the `:GXAS#` replies rewritten and re-encoded with their
checksum (`tests/common/mod.rs`, `rewrite_gxas`).

## What is left

- **1d**, the user's lane: `move` (start, renew, stop — taking the stop line above), `rate.set`
  (CT § 13.1), actions judged on the readback, through the same queue.
- **The operation of the commissioning**, `mount.commission` (`7_Docs/contrat-mise-en-service.md`
  § 4), with the command right; and the GNSS time's reading, with the patch 0006.
- **Points 3 and 5**: the other operations of CT § 6 (the sync that preserves the target, the
  centring goto, OPM); **K7**, the holding in the pointing, which asks for the rate offset; a renewal
  of the lease without a frame, if [carte 22] asks for it.
- **On a board**: the delays and `‹silence›` [carte 1], `‹délai freinage›` at the rate in force, the
  board's start-up [carte 6], the clock through a power cut [carte 16]; the wait of a hand
  controller's frame behind the pointing's sequences [carte 17]; the essays D11 and D12 of the
  degradation; the load of the 5 ms service slices on the Zero 2 W.
- **The card**: the product image (#334) runs it under the supervisor, which reads its heartbeat
  (`7_Docs/contrat-superviseur.md`); its start-up was played under qemu, not yet on a board.

## Dependencies, licences

GPL-3.0-only, as the workspace. `cyclops-messages` (this workspace); `serde`, `serde_json` (MIT OR
Apache-2.0); `rustix` (Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT), for `CLOCK_BOOTTIME`,
termios, `poll`, `O_NOCTTY` and the relay connection's send buffer, which std does not expose. Each has its reason in
`Cargo.toml`; `deny.toml` checks them. The workspace's `unsafe_code = "forbid"` holds: the system
calls are rustix's.
