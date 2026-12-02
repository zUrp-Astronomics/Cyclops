# L10 — the relay of the modules' events to the workers

**Date** : 2026-11-02
**Dernière révision** : 2026-11-23
**Statut** : actif — le lot L10 de la série d'OST, le premier de l'atomisation : ostserver ne monte plus à 200 Mo au démarrage des quinze modules ; trois patchs
**Référencé par** : `5_App/ost/README.md`, `5_App/ost/upstream-patches/index.txt`

**Its base**: `2579a243`, OST's `main` of 2026-11-22, since #613 ([the move](../../README.md#the-move-to-2579a243)). On `2579a243`: the three apply without change.

**From #545 to #612**, its base was `e2f899ba`, OST's `main` of 2026-11-11 ([that move](../../README.md#the-move-to-e2f899ba)); the lot was written and measured on `869b8783`, and its measures below say so. On `e2f899ba`: L10.2 and L10.3 apply without change. **L10.1, conflict resolved** (`libs/indimodule.cpp`): the base rewrote `refreshDeviceslovs()` (`542a8b19`, #273): every list empty while the module is not connected to indiserver, the lists emptied then filled at each call. L10.1 keeps that rule — the devices are read only while connected, so every list is computed empty otherwise — and writes a list again only when what it must hold changes, as before.

**At stake**: OST's full mode on a Raspberry Pi Zero 2 W (512 MB). With the fifteen modules loaded,
ostserver — the controller, not a module — took about 200 MB of anonymous memory at its start, a
peak enough for the kernel's OOM killer there. The cause, measured by M8 (#464, the bench's README,
« M8 »): the controller relayed every event of every module to every module's worker, 98 % of them
`lc`, a module's whole list sent again at each change, written to the workers' sockets faster than
they read them.

## What changes for the user

- **ostserver no longer climbs to 200 MB at the start of the fifteen modules**: 21.5 MB of anonymous
  memory 10 s after every module is in the dump, against 211.1 MB without the lot (M8, trial run
  3804), and every module in the dump at 0.66 s instead of 8.7 s.
- **Nothing visible changes in the pages**: the lists of devices a client of the protocol reads are
  the same, in a dump as by following the `lc` (the controller still sends every `lc` to the
  clients, `src/controller.cpp`, the envelope of each worker's event); only the workers no longer
  receive them.
- **A module receives the other modules' events only if it reads them**: the sequencer, the planner
  and the monitor, as before; the twelve others receive none.

## The patches

| Patch | File | Subject | Depends on |
|---|---|---|---|
| L10.1 | `01-device-lists-only-on-change.patch` | indimodule: write a list of devices again only when it changes | none |
| L10.2 | `02-no-list-change-to-workers.patch` | Relay no module's list change to the other modules' workers | L7.4 (`ModuleProcessProxy::sendOtherModuleEvent()`, the relay to the workers) |
| L10.3 | `03-events-only-to-listeners.patch` | Relay the other modules' events only to the workers that read them | L7.4 (the relay to each worker's proxy, the worker's registration) |

The identifiers are those of the synthesis of the atomisation (A4, § 5, L10); the split in three is
the synthesis's. L10.1 applies on the base and at every position; L10.2 and L10.3 on the base with
L7.4's closure and stacked (`series.py prove`). **L10.2 depends on L7.4, not on nothing**: the
ticket says L10.1 and L10.2 need no other lot, but the relay L10.2 cuts is L7.4's code
(`sendOtherModuleEvent()` exists nowhere before it); the index says so.

## Zones touched, and the risk

| Patch | Where | Risk |
|---|---|---|
| L10.1 | `libs/indimodule.cpp`, `IndiModule::refreshDeviceslovs()`: what each of the ten lists must hold is computed first (the connected devices of its interface, as before), and a list is emptied and filled again only when that differs from what it holds | a list whose content changes is written as before; one that does not change sends nothing, where it sent its clearing and each of its entries again, to the clients too |
| L10.2 | `src/moduleprocessproxy.cpp`, `ModuleProcessProxy::sendOtherModuleEvent()`: an `lc` returns at once | a module that would read the lists of another through `onOtherModuleEvent()` no longer would; none does (the synthesis, § 4.7: the three overrides read `ea`, `ev` and `qa`) |
| L10.3 | `libs/basemodule.h` and `.cpp` (`listenToOtherModules()`, `listensToOtherModules()`, declared like the families), the three modules that override `onOtherModuleEvent()` (`sequencer.cpp`, `planner.cpp`, `monitor.cpp`: one line in their constructor), `src/moduleworker.cpp` (`"listens"` in the registration), `src/moduleprocessproxy.cpp` and `.h` (kept from the registration, false until it), `src/controller.cpp` (the relay to a proxy only when its module listens) | a module that overrides `onOtherModuleEvent()` and forgets to declare it receives nothing; its events before its worker's registration are not relayed to it (there were none to act on: the registration is the worker's first message) |

**The declaration travels in `register`**, the worker's first message (L7.4), as #468 asks: L5.3
(T6) will freeze the worker's envelope, and this field has to precede it or be folded into it. It
is a boolean: a module reads every other module's events or none (the planner filters its slaves
itself, by name, and its slaves may change with its profile).

## Active by default, or on option

Active by default; nothing to set. **What the planner's delay sees changes**: L6.4 re-arms the
planner's delay on any event of the slave it waits for (`planner.cpp`, `onOtherModuleEvent()`); the
`lc` of that slave no longer reach it. The bench's masters' parts (`masters`, `seqdelays`,
`plandelays`) stay as `expectations.json` says with the lot (CI run 3815, `CI / ost-bench`, every
part).

## Validation

**The part `relay`** of the bench (the bench's README, « The relay of the modules' events »): OST on
the masters' configuration and the monitor (seven modules, `d1`'s eight simulators), ostserver under
strace (its writes); the mount asked to connect while it is connected; the lists of devices a client
reads; a goto of the navigator and the inspector's shot; then what ostserver wrote to each worker,
from its start. Trial run 3803 (job `variants`): the series with the lot, without L10.3, without the
lot; trial run 3797: without L10.1, without L10.2 (and the same three again, with the same values),
the goto and the shot of that run not started — a defect of the bench, since corrected (« Known
defects », below), which leaves the start and the lists as they are:

| `expectations.json`, `relay` | With L10 | Without L10.1 | Without L10.2 | Without L10.3 | Without L10 |
|---|---|---|---|---|---|
| `lc_on_unchanged_connection`: the `lc` each module sends in 3 s, the mount's CONNECTION sent again unchanged | 0 | **30 per INDI module** (the monitor, without INDI client: 0) | 0 | 0 | 30 |
| `device_lists`, `followed_equal_dump`: the lists of devices in a dump, and those a client that read one dump then only the events holds | the same, equal | the same, equal | the same, equal | the same, equal | the same, equal |
| `lc_to_workers`: the `lc` written to the workers' sockets | 0 | 0 | **2 469** (823 to each of the three that listen) | 0 | 89 971 |
| `receivers`: the workers that received another module's event | the sequencer's, the planner's, the monitor's | the same | the same | **all seven** | all seven |
| `heard_navigator_during_goto` | the same three | — | — | **all seven** | all seven |
| the inspector's worker, other modules' events during the goto | 0 | — | — | 30 | 447 |

`—`: run 3797, whose goto did not start. The lists of devices on `relay`: the
`GENERAL` list the eight simulators, `CCD` the CCD and the guide cameras, `FILTER` the CCD and the
wheel, `GUIDER` the two cameras and the mount, one device each in `TELESCOPE`, `FOCUSER`, `GPS`,
`WEATHER`, `DOME`, `AUX` empty; the monitor's ten lists empty (it opens no INDI client, L2.4). On the
nominal run (`nominal.device_lists`, `bench`, the navigator, the inspector and the GlobalDatastore):
`GENERAL` and `GUIDER` the CCD and the mount, `CCD` and `FILTER` the CCD, `TELESCOPE` the mount, the
others empty — the same with and without the lot (trial runs 3783 and 3804, both green on `nominal`).

**M8, the fifteen modules** (`measures:m8:15`: ostserver 10 s after every module is in the dump, no
client, 3 starts, median (lowest–highest); `measures:m8:lc`: one start, a client connected from the
protocol's first answer counting the `lc` it receives from each module, which the controller sends
to the clients as each worker sends them). Trial run 3804 (job `variants`), the four in one run:

| | Without L10 | L10.1 alone | L10.2 alone | L10 |
|---|---|---|---|---|
| ostserver, anonymous | **211 144 kB** (202 268–213 244) | — | **21 332 kB** (21 228–21 368) | 21 468 kB (20 852–22 404) |
| of which the heap | 204 376 kB | — | 14 304 kB | 14 616 kB |
| ostserver, PSS | 222 335 kB | — | 32 400 kB | 32 678 kB |
| every module in the dump | 8.72 (2.94–8.74) s | — | 0.74 s | 0.66 s |
| the `lc` the client received, in all | 42 747 | **1 909** | — | 1 943 |
| per module's worker | **2 954 to 3 160** | **73 to 151** | — | 73 to 151 |
| the GlobalDatastore's (in ostserver) | 179 | 73 | — | 73 |

- **The red proof of L10.2** (#468, criterion 2): without it, 211.1 MB, above the 150 MB asked; with
  it alone, 21.3 MB, below the 40 MB asked, in the same run. **The lot without L10.2 does not give
  the 150 MB**: L10.1 and L10.3 each remove most of the storm by themselves — 21.3 MB with both, the
  lot without L10.2 (trial run 3788); 27.8 MB (24.3–29.5) with L10.1 alone (run 3788), its `lc` fewer by
  twenty, relayed still; with L10.3, only the three workers that listen take them (2 469 `lc` on
  `relay` without L10.2, against 69 647 to seven workers without the lot, run 3797). Each patch is
  proved red on its own expectation of the part `relay`, above; the 150 MB on the series without
  the lot.
- **L10.1** (criterion 3): the `lc` each module's worker sends at the start of the fifteen, about
  3 000 without it, 73 to 151 with it — what a list holds changes as the devices connect, the rest
  was the same lists sent again.
- **The rest of ostserver's memory**: 21.5 MB of anonymous memory with the lot and fifteen
  modules, its heap 14.6 MB; with one module, 13.8 MB and 6.5 MB (M8, `1`, run 3713). Not
  diagnosed further.

**M3, the cost of the broadcast** (`bench`, a goto then the inspector's shot; ostserver under strace,
what it writes to each worker, the other modules' events apart). Trial run 3804:

| | Without L10 | L10 |
|---|---|---|
| ostserver to `worker:Inspector`, the goto (18.7 s) | 141 messages, of which **128 other modules' events** | 13 messages (its DUs), **0** |
| the same, the shot (1.0 s) | 63, of which 62 | 1 (the shot), 0 |
| ostserver to `worker:Navigator`, the goto | 145, of which 128 | 17 (its DUs and its goto), 0 |
| the same, the shot | 62, of which 62 | none |

M3 counted 140 for the inspector during the goto in run 3368 (#468, criterion 5).

**The masters do not regress** — `masters`, `seqdelays`, `plandelays`, with the lot: every value as
`expectations.json` says, the part `relay` with them (CI run 3815, `CI / ost-bench`, the six
`CI / *` jobs green).

## Known defects of the zone

- **OST keeps a client's grant by its address, and forgets it when any client of that address
  leaves** (`src/wshandler.cpp`, `onNewConnection()` and `socketDisconnected()`, `mClientGrants`
  keyed by `peerAddress()`): two pages from the same machine, one closed, and the other's commands
  are refused (« Client not granted for updates »), its dumps still answered. Found by the part
  `relay` (trial runs 3783 to 3797: its goto and shot never reached the workers, `SV` absent from
  what ostserver wrote to them); not in this lot, the bench keeps its watcher until the end.
- The controller's relay is still a broadcast to every worker that listens: the planner receives
  every module's events and keeps its slaves' only. A declaration by module, finer, is not needed
  for the memory (the three listeners took 2 469 `lc` without L10.2, and 823 each).
- `malloc_trim` (the synthesis's 6.1.6) is not in this lot, as #468 decides; M8 with the lot leaves
  21.5 MB of anonymous memory to ostserver, its heap 14.6 MB, what is held there not measured.
