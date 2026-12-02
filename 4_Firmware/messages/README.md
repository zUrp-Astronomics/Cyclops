# cyclops-messages — what Cyclops's processes say to each other

**Date** : 2026-10-17
**Dernière révision** : 2026-10-25
**Statut** : actif — the common crate of the messages of Cyclops's local sockets; the liaison is its first publisher
**Référencé par** : `CLAUDE.md`, `4_Firmware/Cargo.toml`, `4_Firmware/liaison/README.md`, `7_Docs/contrat-socket-liaison.md`, `7_Docs/contrat-superviseur.md`

Cyclops is a set of **isolated processes**: each owns a resource or a state (the camera, the solver,
the liaison with the mount, the pointing…), publishes what it knows on its own local socket, and
waits for nobody (the workshop's `plans/architecture-processus.md`). This crate is **the common part
of their contracts**: the messages, their framing, the single table of reasons, and what a publisher
needs so that publishing never waits. It imposes no runtime — std only — so that each process
chooses its own loop (Q7 of the note): the liaison is a plain loop, the webapp may be tokio.

- [The protocol](#the-protocol)
- [The single table of reasons](#the-single-table-of-reasons)
- [Publishing never waits](#publishing-never-waits)
- [Events, numbered](#events-numbered)
- [The sign of life](#the-sign-of-life)
- [What stays open](#what-stays-open)
- [A new publisher](#a-new-publisher)
- [Tests, dependencies](#tests-dependencies)

## The protocol

**One JSON object per line**, `\n` at its end, UTF-8, 1 MiB at most (`framing`), tagged by its
`type` (`message`):

| `type` | From | What |
|---|---|---|
| `hello` | both, first | the protocol version (`2.4`, `PROTOCOL`), the peer, its software version; a publisher adds its `instance` (when it started) and the actions it accepts, each with how it is judged (`reply` or `readback`) |
| `subscribe` | client | the states, the events, and « since n » |
| `request` | client | an action by name, with an `id` and its `args` |
| `response` | publisher | **always one per request**: `accepted` with its `result`, or `refused` with a reason and a detail; how long it waited behind the resource (`waited_ns`), how long it ran (`ran_ns`), and the reading that judged it (`judged_on`) |
| `state` | publisher | its state, as **a last value**, at a fixed cadence even without change |
| `event` | publisher | something that happened, **numbered** from 1 for this run |
| `gap` | publisher | the events a subscriber asked for and the publisher no longer keeps |
| `goodbye` | publisher | it closes the connection, and why |
| `heartbeat` | publisher, to the supervisor | its sign of life |

**The rule of the versions** (`7_Docs/contrat-socket-liaison.md` § 10.7): something added — an
action, an event, a field, a reason — makes a **minor** version; something removed, or whose meaning
changed, a **major**. Two peers of different **major** versions do not talk: the publisher answers
`goodbye` (`incompatible_version`) and closes. Instants are on `CLOCK_BOOTTIME`, in nanoseconds (`…_ns`), the
clock common to the processes.

The vocabulary of each publisher has its module: `liaison` (its `LiaisonState`, its actions, its
events, the results of its operations; since 1.1, the state of its relay of the hand controller,
`handset` and `relay`, the model read, and the events of the relay and of the lane's stop line; since
1.2, the operation of the rate offset — its actions `mount.set_rate_offset` and
`mount.cancel_rate_offset`, its arguments `Rates`, its result `RateOffset`, its state `rate_offset`,
its four events; since 1.3, the mount type's name, `mount_type_name` of the status, and the state
`mount_type`, what is verified on it, `MountType` and `unverified`; since 2.1, the reading of the
commissioning — the state `commissioning` (`Commissioning`, its points, `done` written `true`,
`false` or `"unknown"`), the action `mount.read_commissioning`, the event `commissioning_read`;
since 2.2, the configuration of the board's motors read by `:GXCS#` — the state `configuration`
(`Configuration`, per axis an `AxisConfiguration` whose fields are the fiche's variables, in their
form `V`), the event `configuration_changed`; since 2.3, the cancellation of the opening that stays
due — the field `cancel_due` of `rate_offset` (`RateCancelDue`, its cause `RateCancelCause`) and the
event `rate_offset_cancel_due`; since 2.4, the bounds of its clients — the state `socket`
(`SocketStats`), the events `client_refused` and `client_closed`, and in `RelayStats` `queued_peak`,
`outbox_peak_bytes`, `closed_not_reading`, `nodelay_failures`, `nodelay_error`). **1.1** was the first minor
version: 1.0 and the fields and events 1c added; **1.2** (#163) added the rate offset and the four
reasons of the holding; **1.3** (#201) added the mount type's name and what is verified on it, and
H3 is no longer `broken` (the mount type blocks nothing). **2.0** (#310) is 1.3
without the setting of the system's clock: the liaison compares that clock with the board's time and
no longer sets it, so the event `system_clock` and the fields `setting`, `last_set_at_ns` and
`last_set_utc` of `time.system_clock` are gone; `offset_ms` and `last_error` (the last error writing
the file that keeps the time's origin) stay. **2.1** (#363) adds the reading of the commissioning,
the first action added in a minor of `2.x`: a client of `2.0` is answered `unknown_action` for it.
**2.2** (#370) adds the configuration of the board, a state and an event. **2.3** (#395) adds the
cancellation of the opening that stays due, a field and an event, and widens `last_error` of
`time.system_clock` to a failed removal of the origin's file. **2.4** (#394) adds the bounds of the
liaison's clients: the reason `over_limit`, two events, the state `socket`, five fields of the state
`relay` and three fields of the relay's events (`count`, `cause`, `nodelay_error`);
`handset_refused` is said at most once a second, its `count` the refusals it says. A removal is a major: a client of `1.x` is closed at its
`hello`. Within a major, an older client ignores what it does not know, or is answered
`unknown_action`; the new fields of the state default when a client reads an older state. The contract of the liaison's socket, what it publishes
and accepts, is `7_Docs/contrat-socket-liaison.md`.

## The single table of reasons

`Reason` (`src/reason.rs`) is **the** table of refusal reasons of every process: the table of the
workshop's study E9 § 5.4, which this crate carries now [architect, 2026-10-17], each reason with
its identifier on the wire, the two lines of the HAT and the phrase of the panel and the journal.
**A new reason is added here, never beside it.** Added to E9 § 5.4 so far, for the architect to carry
back into E9: `wrong_step`, `out_of_range`, `handset_not_ready` (used by E9 § 5.3's actions),
`external_guiding` (study E10, A9), the liaison's `unknown_action`, `incompatible_version`,
`bad_request`, `exchange_failed`, `queue_full`, and the four reasons of the holding (#163, K4; the
socket's contract § 5), kept in the table before the pointing (K7) uses them: `tracking_stopped`,
`tracking_rate_changed`, `holding_impossible`, `dec_not_compensated`; and `over_limit` (#394; the
socket's contract §§ 2, 3.3, 5), the reason of a client closed past a bound of its publisher. A
reason a peer's version does not know reads as `unknown`.

## Publishing never waits

A publisher keeps one `Outbox` per client and writes it to the client's socket set non-blocking
(`src/outbox.rs`). A slow or dead subscriber loses messages; it never blocks the publisher nor the
other subscribers:

- a **state** not yet started is replaced by the newer one: a slow subscriber gets the latest state,
  never a backlog;
- an **event** is dropped above the soft limit (64 KiB waiting): the hole in the numbers tells the
  subscriber, which asks « since n » again;
- a **response**, a `hello`, a `gap`, a `goodbye` are kept up to the hard limit (256 KiB); beyond it
  the client does not even read what it asked, and the publisher closes it — the liaison with a
  `goodbye` (`over_limit`) when its socket can still take one, and says it (its socket's contract
  § 3.3).

A line is never cut. Proved on a real socket by `tests/publishing.rs`, and in the liaison by its
test `a_slow_subscriber_never_blocks_the_liaison`.

## Events, numbered

`EventLog` (`src/events.rs`) numbers a publisher's events from 1 and keeps the last N. A subscriber
that comes back asks « since n »: it gets the events after n that are still kept, preceded by a
`gap` if some are not; an n at or past the last number, `u64::MAX` included, gets no event and no
`gap` (contract § 9). A process that restarts starts again from 1, with a new `instance`: it does
not replay its history, and a client that sees another instance does not ask « since n » (Q2).

## The sign of life

`HeartbeatSender` (`src/heartbeat.rs`) sends a `heartbeat` — one datagram, its JSON line — to the
supervisor's Unix datagram socket, **from the publisher's main loop**, never from a thread of its own
that would live on with the loop frozen (Q8). Sending never waits: a supervisor absent or slow loses
heartbeats, counted. The supervisor reads this form, and gives a process the path and the period
(`--supervisor PATH`, `--heartbeat-ms N`): `7_Docs/contrat-superviseur.md`.

## What stays open

Study E10 (§ 6.3, A5) asks the protocol to stay open without widening:

- **actions are names in a table**: adding one changes neither the format nor the existing clients;
  a publisher refuses an action it does not know with `unknown_action`;
- a field a peer does not know is ignored; a message of a `type` a client does not know is skipped
  (`Message::parse` tells it apart from a malformed line); a reason it does not know reads `unknown`;
- **« judged on a readback »** is a generic form (`Judged::Readback`, `Readback`): an action whose
  frames answer nothing is judged on a reading made after them, and its response names that
  reading. The liaison's user lane (1d) and, one day, the pulse guide take it up.

## A new publisher

Take `Hello` (with your `instance` and your actions), `Outbox` per client, `EventLog`,
`HeartbeatSender`; publish your state as a `state` at a fixed cadence; give your vocabulary its
module beside `liaison`, and your reasons to `Reason`; write your socket's contract in `7_Docs/`
before its code. `4_Firmware/liaison/src/server.rs` is a socket server built on these pieces, with
std only.

## Tests, dependencies

- **Tests**: the unit tests of each module (the wire forms, the version, the table of reasons, the
  framing, the outbox, the event log, the heartbeat) and `tests/publishing.rs`. From `4_Firmware/`:
  `cargo test --locked -p cyclops-messages`; they run in `ci/check.sh`.
- **Dependencies**: `serde` (with `derive`) and `serde_json`, MIT OR Apache-2.0, each with its reason
  in `Cargo.toml`; checked by `deny.toml`.
