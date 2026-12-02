# L5 — the boundary between the core and the modules

**Date** : 2026-10-29
**Dernière révision** : 2026-11-27
**Statut** : actif — le lot L5 de la série d'OST : ce que le noyau sait d'un module isolé, l'enveloppe qu'il parle avec son worker, la sonde d'une bibliothèque hors d'ostserver, le contrat d'un module, le guide de module corrigé, le dump d'un client avant les événements faits pendant, et les deux chutes du worker sur un raté de l'auteur d'un module ; quatorze patchs à ce jour
**Référencé par** : `5_App/ost/README.md`, `5_App/ost/upstream-patches/index.txt`

**Its base**: `2579a243`, OST's `main` of 2026-11-22, since #613 ([the move](../../README.md#the-move-to-2579a243)). On `2579a243`: every patch of the lot applies without change, and two of them follow the base's code in their text. L5.14's passage on the analysis of the stars (`indi-modules/capture.<l>.md`, five languages) says what the base does: star detection, HFR and solving are `IndiModule`'s `findStars()` and `solveField()`, in `ostsolverhost` (`6ed1fb94`, `a8e73100`, `7ad7b478`), which Focus calls (`0e3928c2`); on `e2f899ba` it said that Focus extracted through its own `StarExtractor`, which L13.2 no longer gives it. L5.12's page classifies the nineteen members the base adds to `IndiModule` (`findStars()`, `solveField()`, `releaseSolver()`, `_solver`, `mAnalysisImage`, `currentImage()`, their signals, the mirrors of the mount's, the focuser's and the camera's controls), says `mImageMutex` held by `currentImage()` too (`03256253`), ten modules hosted under `QCoreApplication` and seven that report their state (dofassistant, L16.2, L17.3); the test's floor of `IndiModule` is 87 (`tests/module_contract_doc.py`), the nineteen members of the base counted and L2.6's two, `followDeviceConnection()` and `mConnectedDevices`, gone with it.

**From #545 to #612**, its base was `e2f899ba`, OST's `main` of 2026-11-11 ([that move](../../README.md#the-move-to-e2f899ba)); the lot was written and measured on `869b8783`, and its measures below say so. On `e2f899ba`: L5.1, L5.2, L5.6 to L5.11 apply without change, L5.3 and L5.4 by 3-way. L5.4's dependency on L22.1 is removed: the cache of the libraries' descriptions it is written on is the base's, #257 merged as `d2a08f4b`.

**At stake**: with every module in a worker process of its own (L7), the core keeps what it must
know of each module without asking it — first of all what saving a configuration needs (L5.1) —, and
what the core and a worker say to each other, the **envelope**, becomes a contract: defined once for
both sides, versioned, documented for whoever writes a module outside OST (T6, #531). The Cyclops
module, the step after the series, and the lot L18 will speak it. And the last thing of a module the
core still did in its own process, reading a library's description, goes to a worker too: the **probe**
(L5.4, #533, [below](#the-probe-out-of-ostserver-l54)). What binds a module and the core, as the series leaves
them, is written down for a module's author beside Gehelem's guide: the **contract of a module** (L5.12, #600,
[below](#the-contract-of-a-module-l512)); and the guide itself says what OST does (L5.14, #608,
[below](#the-guide-corrected-l514)). Two mistakes of a module's author no longer make its worker fall: a key its store
does not hold, a state it did not declare (L5.15, #627, [below](#a-key-missed-a-state-not-declared-l515)).

## What changes for the user

- **Saving a configuration saves its modules again** (L5.1). With the modules isolated, the
  front's « save configuration » (`CS`) wrote an empty configuration over the one saved: loading it
  again, or starting OST on it, loaded no module. It now saves every module, each with the profile
  it runs on — the one it was loaded with, or the one the front loaded or saved since.
- **Nothing visible changes with T6** (L5.2 to L5.10) for a module OST builds: the client protocol
  is the same, message for message ([below](#the-client-protocol-unchanged)). What changes is what a
  worker of another version meets — a refusal, loud — and three defects of the old copies (below).
- **A worker of another version is refused, not trusted** (L5.3). The log says so as an error, with
  both versions: « Module Refused refused: its worker speaks the envelope version 999, ostserver
  speaks version 2 - not registered, not restarted ». The module is not registered, nothing starts it
  again, and its configuration is kept.
- **A module's start no longer loses its logs** when its connection to ostserver comes late (L5.7,
  O-040), and **a DU no longer gives an older state** after a slow worker's late answer (L5.9, O-039).
- **The envelope is documented**, in the five languages of OST's documentation (L5.10):
  `documentation/content/dev/dev-worker/`.
- **A library's description is read by a probe** (L5.4): ostserver no longer loads a module library, at
  its first start, after a library changed, nor at an `MR`; a library whose module crashes or hangs as it
  is created no longer takes ostserver with it. Such a library is not published, and the log says why, as
  an error (the front shows it as a toast): « Module library /usr/lib/libostx.so not read: its probe crashed
  before its description ». The envelope's version becomes 3 (L5.4, documented by L5.11).
- **The contract of a module is documented** (L5.12), in the five languages, beside the module guide:
  `documentation/content/dev/dev-module/contract.<language>.md`. Nothing of OST's behaviour changes.
- **The module guide says what OST does** (L5.14), in the five languages: a module in a worker of its own, the order
  relayed to it, its webroot set by its worker, the other modules' events only to a module that listens (its example
  master calling `listenToOtherModules()`), `libosttools.so` for a module that calls a tool itself, a capture's own
  images, `StarExtractor` for the stars. The contract's page no longer lists where the guide said otherwise. Nothing
  of OST's behaviour changes.
- **A page that reads a dump, then follows the events, holds what a fresh dump says** (L5.13, O-098). A
  DU asked while the modules are busy (the start, the devices connecting) was answered with a dump older
  than the events the page had received meanwhile, and the page put back what they had changed: a list of
  devices filled meanwhile stayed partly empty in the page until it changed again. The dump now comes
  first, then what the modules said while it was made ([below](#a-clients-dump-before-the-events-made-meanwhile-l513)).
- **A module that asks for a key its store does not hold, or sets a state it did not declare, keeps its worker**
  (L5.15, O-074, O-075). `getProperty()` on a key the store does not hold logs its warning and gives `nullptr`, as
  before, but no longer leaves an empty entry that made the worker fall at the next `DU`, profile's save or rest;
  `setStateEvent()` on a module without `signals` logs a warning and does nothing else, where the worker fell, and its
  probe too in a constructor. The contract's page says both, and that a correction is not a break
  ([below](#a-key-missed-a-state-not-declared-l515)).

## The patches

| Patch | File | Subject | Depends on |
|---|---|---|---|
| L5.1 | `01-save-isolated-modules-with-profile.patch` | controller: save the isolated modules, with their current profile | L7.4 (every module isolated, in `mIsolatedModules`) |
| L5.2 | `02-one-other-module-event-payload.patch` | controller: build the payload of another module's event once, for both sides (O-036) | L7.4 (the worker's copy of the switch) |
| L5.3 | `03-one-versioned-envelope.patch` | worker: one versioned envelope between ostserver and its workers | L5.2, L10.2 (the relay to a worker), L17.1 (the wait of a DU), L17.4 (`rest`, `restAnswer`, `ready`, `reports`), L17.5 (the values a rest keeps) |
| L5.6 | `06-hook-delayed-worker-connection.patch` | worker: a test hook that delays the connection to the controller | L5.3 |
| L5.7 | `07-keep-messages-before-connection.patch` | worker: keep what the module says before the connection (O-040) | L5.3 |
| L5.8 | `08-hook-late-first-dump-answer.patch` | worker: a test hook that answers the first DU late | L5.3 |
| L5.9 | `09-dump-answer-to-its-request.patch` | worker: a DU takes only the answer to its own request (O-039) | L5.3 |
| L5.10 | `10-envelope-documented.patch` | doc: the envelope between ostserver and its workers | L5.3, L5.9 (the id, the version 2) |
| L5.4 | `04-probe-in-a-worker.patch` | worker: read a module library's description in a probe of its own | L5.9 (the envelope at version 2), L16.2 (the application of a library's worker), L6.6 (what a worker inherits) |
| L5.11 | `11-probe-documented.patch` | doc: the probe of a module library and its description | L5.4, L5.10 (the envelope's page) |
| L5.12 | `12-module-contract-documented.patch` | doc: the contract of a module | L5.4 (the probe), L5.10 (the envelope's page), L6.7 (the restart), L10.3 (the events only to the modules that listen), L16.1 (`ost-worker`), L17.4 (the rest and the wake), L2.7 (a capture's own images), L13.2 (`StarExtractor`): what the page describes |
| L5.14 | `14-guide-says-what-ost-does.patch` | documentation: the module guide says what OST does under the worker | L5.12 (the contract's page and its section), L11.10 (the section's row on the building page) |
| L5.13 | `13-dump-before-its-events.patch` | controller: send a client its dump before the events made meanwhile (O-098) | L7.4 (`requestFreshDump()`, the nested wait of a DU) |
| L5.15 | `15-absent-key-and-undeclared-state.patch` | core: a key missed stays out of the store, a state not declared is said (O-074, O-075) | L5.12 (the contract's page it corrects) |

**The numbering.** L5.4 and L5.5 are the identifiers the study of the series (#429, § 4.2) gave the
probe out of ostserver (L5.4, made by #533) and the asynchronous DU (L5.5,
closed by the measure M2, not made): T6's patches past L5.3 take the next free numbers, L5.6 to
L5.10, so that no identifier changes meaning; the probe's documentation, L5.11; the contract of a module, L5.12; a client's dump before its events, L5.13 (#607); the guide corrected, L5.14 (#608, made beside #607 and numbered after it, which landed first; it applies before L5.13, after L11.10, in the index's order); a key missed and a state not declared, L5.15 (#627), last of the index. The probe is written on
upstream's !286 (#257, the descriptions kept in the database, `MR`), the lot L22 on `869b8783`, which L5.4
needed, and in the base on `e2f899ba` (`d2a08f4b`).

Each applies alone on the base and its dependencies, at its position and stacked (`series.py prove`,
and its `selftest`, at every run of `CI / ost-bench`). Each hook comes before the fix it proves, so
that the series without the fix holds the hook without the correction; the fixes do not need their
hooks, nor the hooks their fixes.

## Zones touched, and the risk

| Patch | Where | Risk |
|---|---|---|
| L5.1 | `src/moduleworker.cpp` (`sendRegistration()`, `onModuleEvent()`), `src/moduleprocessproxy.h/.cpp` (`lib()`, `label()`, `profile()`, the registration), `src/controller.cpp` (`saveConf()`) | the worker's messages carry one more field, `profile`; a module whose worker has not registered yet is saved with its library as its class; a module whose worker crashed is no longer in `mIsolatedModules`, so not saved |
| L5.2 | `libs/utils/modulejsondumper.h/.cpp` (`OtherModuleEvent`, `OtherModuleEventDumper()`), `src/controller.cpp` (`onModuleEvent()`), `src/moduleworker.cpp` (`onModuleEvent()`) | an isolated module's `el` now reaches the others as the property alone, as a module in ostserver's process sends it; no module reads `el` today. The controller's switch gains the worker's guards: an event without a property, or with one the module does not hold, carries no payload instead of a crash |
| L5.3 | `src/moduleenvelope.h/.cpp` (new: every message, its fields, the framing), `CMakeLists.txt` (the two files, in `ostserver` and `ost-worker`), `src/moduleworker.cpp/.h`, `src/moduleprocessproxy.cpp/.h` (`handleMessage()`, `refuse()`, the signals `moduleEventReceived()` and `refused()`), `src/controller.cpp` (the module event read through the definition; a refused module's pending orders answered) | the bytes on the socket are those of before but for `register`'s `envelope`; a message of no known kind is ignored, where the proxy used to relay it as a module event; a worker of another version is refused, and a module whose library comes from elsewhere than its ostserver's build no longer runs |
| L5.6, L5.8 | `src/moduleworker.cpp/.h`: two test hooks, environment variables of the worker | none unset: they are read once and change nothing then |
| L5.7 | `src/moduleworker.cpp/.h` (`sendEnvelope()`, `onConnected()`) | a worker that never reaches ostserver keeps up to 10 000 messages, then drops the next ones with a warning |
| L5.9 | `src/moduleenvelope.h/.cpp` (`id`, the version 2), `src/moduleprocessproxy.cpp/.h` | a worker without the id would have every answer ignored: the version says it first |
| L5.10 | `documentation/content/dev/dev-worker/` (five new pages), the comments of `src/moduleworker.h` and `src/moduleprocessproxy.h` | none |
| L5.4 | `src/moduleprobe.h/.cpp` (new: the probe, as ostserver starts and waits for it), `CMakeLists.txt` (the two files, in `ostserver`), `src/controller.cpp` (`checkModules()`), `src/ostworker.cpp` (the probe's mode), `src/moduleenvelope.h/.cpp` (`description`, the version 3), `src/moduleprocessproxy.h/.cpp` (`inheritNothing()`, what L6.6 set in the proxy's constructor, now shared), the comment of `Basemodule::getModuleInfo()` | a library to read costs a process (14 to 55 ms each on the runner); a worker of version 2 is refused by an ostserver of version 3; ostserver answers nothing while it reads libraries (as before, when it loaded them), 30 s at most per library |
| L5.11 | `documentation/content/dev/dev-worker/` (the five pages) | none |
| L5.12 | `documentation/content/dev/dev-module/contract.<language>.md` (five new pages) | none in OST; a later patch that adds a public or protected member to `libs/datastore.h`, `dbmanager.h`, `basemodule.h` or `indimodule.h` must classify it on the five pages, or `tests/module_contract_doc.py` fails |
| L5.14 | `documentation/content/dev/dev-module/basics/{overview,types,master-slave,building}.<language>.md`, `indi-modules/capture.<language>.md` (seven passages, a constructor in an example), `contract.<language>.md` (a section removed) | none in OST; placed after L11.10, which writes the section's last row |
| L5.15 | `libs/datastore.cpp` (`getProperty()`), `libs/basemodule.cpp` (`setStateEvent()`), `contract.<language>.md` (two rows of « What breaks the framework », two of the API's tables, the version policy) | every module: a `getProperty()` that misses no longer inserts its key, so a `getStore().contains()` after it is false and a `createProperty()` of that key no longer refused « already exists »; a `setStateEvent()` without `signals` no longer reaches the pages, as it never did (it fell); no member of the headers changes |
| L5.13 | `src/wshandler.h/.cpp` (`holdForDump()`, `sendDump()`, the text messages for a client kept while its dump is made), `src/controller.cpp` (`OnClientEvent()`: the DU, IL and LO answered through them) | a client waits for its dump's whole making before it receives anything else, as long as before (the DU was already synchronous, up to 1 s per worker); a client's binary messages (the images) are not kept: they carry no state a dump holds |

## Active by default, or on option

Active by default; no option. The three test hooks are inactive unless their variable is set in a
worker's environment — `OST_TEST_ENVELOPE_VERSION` (L5.3), `OST_TEST_CONNECT_DELAY_MS` (L5.6),
`OST_TEST_DELAY_FIRST_DUMP_ANSWER` (L5.8) —, which only the bench does, for one module's workers (its
worker's host, `counted_host()`, reads a file `env-<module>`). L5.4 adds no hook: a probe reads
`OST_TEST_ENVELOPE_VERSION` as a module's worker does, and the bench sets it for one library's probes
(`env-<library>`, `env-libostmonitor`). The probe's bound, 30 s, is a constant of the code, not an option
(below).

## The envelope, defined once

`src/moduleenvelope.h` (namespace `OST::Envelope`) holds every message, each a type with its fields,
built by its `toJson()` and read by its `fromJson()`; the names of the fields are written once, in
`src/moduleenvelope.cpp`. No field of the envelope is written or read by hand any more in
`src/moduleworker.cpp`, `src/moduleprocessproxy.cpp` or `src/controller.cpp`: the controller's lambda
that read a module event field by field (`controller.cpp`, the old lines 388-414) now reads the
`OST::Envelope::ModuleEvent` the proxy hands it.

| Type | Direction | Defined by |
|---|---|---|
| `terminate` | ostserver → worker | `Terminate` |
| `rest` | ostserver → worker | `Rest` |
| `restAnswer` | worker → ostserver | `RestAnswer`, its `restore` a `RestValues` |
| `ready` | worker → ostserver | `Ready` |
| `register`, with `listens` and `reports` | worker → ostserver | `Register` (and its version, `envelope`) |
| `log` | worker → ostserver | `Log` |
| `interModuleRequest` | worker → ostserver | `interModuleRequestToJson()`, `interModuleRequestFromJson()` |
| `requestDump` | ostserver → worker | `RequestDump` |
| `dumpAnswer` | worker → ostserver | `DumpAnswer` (`answering()`: the answer to its request) |
| `globalDatastoreGridQuery` | worker → ostserver | `GridQuery` |
| `globalDatastoreGridAnswer` | ostserver → worker | `GridAnswer` |
| `otherModuleEvent` | ostserver → worker | `OtherModuleEventMessage` |
| the module event | worker → ostserver | `ModuleEvent` (`fromModule()`: built from the module's event; its payload for the others, `OtherModuleEventDumper()`, L5.2) |
| the order, an `OST::ExtEvent` | ostserver → worker | `orderToJson()`, `orderFromJson()` |
| the framing, the kind of a message | both | `frame()`, `takeMessage()`, `kindOf()` |

The restore file a worker back from rest reads is the `restore` of the last `restAnswer` as it is;
`Basemodule::restoreValues()` (`libs/basemodule.cpp`, outside the three files) reads its fields.

## The version, and the refusal

`register` carries `envelope`, the version the worker speaks; ostserver's is `OST::Envelope::VERSION`,
**2** (1 with L5.3, 2 with L5.9's id). Another version, or none (a worker older than the version is
read as version 0), and the proxy refuses the worker (`ModuleProcessProxy::refuse()`):

- the module is **not registered**: no `loadedModules-*` nor `loadedFamilies-*` names it, and **a DU
  leaves it out** (its fate in the DU, which the brief left free: absent, as a module whose worker
  never registered);
- the log says it **at the error level, with both versions**;
- the worker is told `terminate` and ended 2 s later if it lingers; **its end is not a fall**:
  `crashed()` is not emitted, so neither the restart of a fall (L6.7) nor the wake of a module on
  demand (L17.4: the proxy stays awake, never asks it to rest, never wakes it) starts it again;
- **an order addressed to it is logged and not delivered**; a master's request to it is answered as
  for a module not started (`nt`); orders a waking worker held are answered as for a module that
  does not come back;
- **the proxy stays**, with what `saveConf()` needs: a `CS` after the refusal keeps the module in the
  configuration, its profile and its mark on demand; `MK` removes it; the next `ML` or `CL` of it
  starts a worker again (a load by hand), which is refused again if it still speaks another version;
- **ostserver goes on**: every other module and every client as before.

## The probe out of ostserver (L5.4)

**What it removes.** To publish `controllerdata.libraries`, `Controller::checkModules()` read each installed
module library's description: it loaded the library in ostserver, created its module, read
`getModuleInfo()` and deleted it. Upstream's !286 (our lot L22) keeps the descriptions in the database and
reads a library again only when it is new or changed, or at an `MR`: the later starts load nothing. But
the first start, a start after a library changed, and every `MR` still loaded the libraries in ostserver,
and `unload()` unmaps none of them (glibc keeps an object that defines `STB_GNU_UNIQUE` symbols, which Qt's
metatypes give every module; the workshop's DOSSIER-257, [F9]). And a module whose construction crashes,
or never returns, took ostserver with it, every module running in a worker of its own since L7 (O-037).

**The design** (the form (c) of the plan, the probe in a worker):

- **The probe is `ost-worker`**, in a mode of its own, `--module-worker-probe=<the library's path>`
  with `--module-worker-socket` (no new executable: `ost-worker`'s readers outside the series stay as they
  are). It connects to ostserver's local socket, loads the library, creates its module as ostserver did
  (named after its library, `libostfocus`, no profile, no description of the others), sends **one message,
  `description`**, and ends at once (`_exit()`), without destroying its module. Its application is the one
  the library's worker would have (`QCoreApplication` for the nine modules that draw nothing, L16.2).
- **`description`** (`OST::Envelope::Description`): `envelope` (the version), `lib`, `infos` — the
  description as Qt's `QDataStream` (`Qt_6_0`) of the `QVariantMap`, in base64, the very bytes L22 keeps in
  `MODULELIBS`, so that the modules are given back the same map, its types included (`families` a
  `QStringList`, `startdatetime` a `QDateTime`), which JSON would not keep — and `error` when the probe
  could not read the library (it does not load, has no `initialize`, creates no module). **The envelope's
  version becomes 3**: a message was added (the rule of the version, L5.3). Documented by L5.11, on the
  envelope's page, in the five languages.
- **One probe per library, in turn** (`OST::Probe::describe()`, `src/moduleprobe.cpp`): ostserver listens on a
  socket of its own for each, starts the probe, and waits for its `description`, **blocking**, without its
  event loop, as it waited when it loaded the libraries itself: nothing else is read meanwhile. One per
  library so that a broken library costs only its own description, and so that the version's hook can be
  set for one library's probe (`env-<library>` on the bench).
- **What a probe inherits**: nothing of ostserver but its standard channels, as a module's worker (L6.6's
  setting, `ModuleProcessProxy::inheritNothing()`, now shared by both): an `MR` comes after the
  GlobalDatastore's connection to indiserver. Its output goes to ostserver's own.
- **The bound**, `OST::Probe::BOUND_MS`, **30 s**: a constant of the code, not an option of ostserver (an
  option would have readers outside the series: the image's `post-build.sh`, the card). Measured on the
  runner, the ten probes of a cold start took 14 to 55 ms each (trial runs 4818 to 4822, `probe.measures`):
  30 s is over 500 times the slowest, against the ten times the brief asks as a floor; the bench checks that
  floor at each run (`probe.cold.bound_holds`). Why so wide: the bench runs only
  on the runner, the Pi Zero 2 W is far slower and its measure (A5) is not made, and a sound library left
  unread because its probe was slow would be worse than a slow first start.
- **The time `libraries` is published in**, deduced from the bound: the probes run in turn, each ended at
  `BOUND_MS` at the latest (killed then), so a scan of *n* libraries to read publishes `libraries` at most
  *n* × 30 s after it starts, plus the start of *n* processes (14 to 55 ms each, above) — 30 s for the one
  library of the case `hang`, beside the inspector's (55 ms at most). A library known from the base costs no
  probe: a warm start reads none. The bench waits `probe.answer_within_s`, 90 s, for ostserver to answer and
  for a scan to end: three times the bound of the one probe of the bench that reaches it (`hang`), and over
  150 times ten probes of the slowest's 55 ms (a cold start's); a scan of the bench that took longer would leave it red, never
  waiting for it.
- **A probe that fails** — it crashes, does not answer within the bound (it is then killed), speaks another
  version of the envelope, or answers with an `error` — follows !286's rule for a library that does not
  load: **the library is not published, no row is written** (a row it had is removed with the others of
  libraries not found), and it is **read again at the next start and at the next `MR`**. **One deliberate
  difference from !286**: !286 logs a library that does not load at the info or warning level (lines of the
  base); L5.4 logs a failed probe **at the error level**, naming the library and the cause: « Module library
  <path> not read: its probe crashed before its description », « … its probe did not describe it within
  30 s », « … its probe refused: it speaks the envelope version 999, ostserver speaks version 3 ». A probe
  that dies is a broken library, not an absent one. The front toasts every error-level line (the base's
  `12a64980`): a broken library gives one at each start a client sees and at each `MR` — wanted, and a reader.
- **An `MR` during a scan** (a client's `MR` while ostserver reads libraries, its start's or another `MR`'s):
  ostserver reads nothing while it scans, so the second `MR` is read once the first scan is over, and scans
  again, whole. Measured: two `MR` sent back to back probe each library twice (`probe.mr_twice`).
- **What it does not change**: the description is the same (below); a module loaded for real still starts
  its worker and runs it first at its load (L17 keeps that first start: the probe gives the controller
  neither families nor a dump); the description a module receives in its worker stays empty (`ost-worker`'s
  `QVariantMap()`, L16.1, as before); the client protocol is upstream's (`MR`, L22.1).

**The cost of a cold start, measured, not judged** (the part `probe`, `probe.measures`): the first start on
`bench`, ten libraries to read, answers 0.5 to 1.1 s after its launch with the probes (trial runs 4818 to 4822;
their sum 219 ms in run 4818), 0.4 s when ostserver reads them itself (the series without L5.4, run 4818, job
`import`; 0.4 s again, nine libraries, run 4872, job `without-l54`); a warm start, no library read, 0.3 s, with
the probes (runs 4819 to 4822, no probe started) and without them (run 4872, job `without-l54`). A cold start
happens at the first start, and after a library changed; on a Pi, where a process starts more slowly, it is to be
measured (A5). **The module libraries ostserver maps**, read in `/proc/<pid>/maps` once it answers (a library
read is never unmapped, `unload()` above, so what the reading mapped is still there to be seen): with L5.4, none
at a cold start, after an `MR` or at a warm start (`probe.cold`, `probe.mr`, `probe.warm`); without it (run 4872,
job `without-l54`), the nine of the cold start, the ten after the `MR` that reads the library added, and none
at the warm start, which reads none (`probe.measures.cold_module_libraries`, `warm_module_libraries`).

**O-037 measured without L5.4** (trial run 4818, job `import`, the series without L5.4 and L5.11, the part
`probe`; again in run 4872, job `without-l54`): **yes, ostserver dies.** A library whose module crashes as it is
created (`libostbenchcrash.so`): ostserver never answers, at its start nor at the next; it is dead, killed by
**SIGSEGV** (its exit status −11 at each start, `probe.exits.crash`, run 4872). One whose module never returns
(`libostbenchhang.so`): ostserver never answers either, held in its start, alive (no exit status until the
bench kills it). And the monitor's probe announcing the version 999 is accepted, since there is no probe: the
monitor is published and written. With L5.4, ostserver answers in each case, no exit status.

### Readers outside the series

Cited, not changed (outside `5_App/ost/`, the brief's scope):

- **`4_Firmware/image/br2-external/board/zero2w-ostlite/post-build.sh`** (lines 18 to 21, 94 to 104) creates the
  image's `ost.db` by starting the image's `ostserver` under qemu-user when the image is built. With L22 that
  start writes `MODULELIBS` rows; with L5.4 it starts a probe per library, `ost-worker` beside `ostserver`,
  an aarch64 executable: whether qemu-user runs it from there, and under which paths the rows are keyed
  (the build's target directory or the card's), is not measured here. If the probes cannot run, the rows are
  not written, errors are logged, the seed goes on, and the card reads the libraries at its first start.
- **`4_Firmware/ci/image-ostlite.sh`** (lines 158 to 162) asserts exactly two `ost-worker:*` processes in the
  states it measures. A probe carries no `--module-worker-name=`, so the card's bench does not name it
  `ost-worker:*`; probes run only at a cold start or an `MR`, and end within milliseconds. Started by hand,
  not a status of the PR.
- **`4_Firmware/bench/src/ostlite/`**, the card's bench: `reading.rs` (lines 9 to 11) names a worker by its
  `--module-worker-name=`, which a probe has not; `states.rs` (lines 173 to 175) copies the base made at the
  build, so its starts are warm if that base holds the card's rows (above), cold otherwise.
- **The front's toasts** of the error-level lines (above).

## The contract of a module (L5.12)

**At stake** (#600, C1 of the workshop's plan of the framework): OST is a framework, its core loads libraries it does not
know, and since #545 its base carries Gehelem's guide of a module (`documentation/content/dev/dev-module/`, !291, 21
pages a language), a practical guide written when the modules ran in ostserver's process. What binds a module and the
core under the series — its states, what the core guarantees and does not, what breaks the framework, what is API —
was written in the code only. L5.12 writes it on a page of its own, `dev-module/contract.<language>.md`, in the five
languages, which points to the guide instead of repeating it and links the envelope's page (`dev-worker/`, L5.10,
L5.11) instead of copying it. Its readers: a module's author, the Cyclops module written outside Qt, and the suite of
conformance to come (C2), which will judge itself against it.

**What it applies** (the brief's decisions, and the corrections of its scoper):

- **The page is new, beside the guide; the guide is not changed** (by L5.12: L5.14 corrects it, [below](#the-guide-corrected-l514)), not even by a link: `dev-module/_index.<language>.md`
  ends with `{{% children description="true" %}}`, which lists the page by itself (weight 40, after the three chapters).
  Where the guide no longer says what OST does, the page says « the guide says X; OST does Y » (below, the list).
- **The members classified** are those declared public or protected — Qt's signals and slots included — in
  `libs/datastore.h`, `libs/dbmanager.h`, `libs/basemodule.h` and `libs/indimodule.h` as the series leaves them: 195
  (42, 23, 60 and 70), a member being its class and its name (the overloads of a name are one member). What the
  classes inherit from libindi (`INDI::BaseClient`) and Qt (`QObject`) is not classified, and the page says why: OST
  does not version it. `IndiModule`'s own overrides of `INDI::BaseClient` are, as far as they are public or protected:
  `serverDisconnected()` (`indimodule.h:30`) and `updateProperty()` (`:195`); `newDevice()`, `removeDevice()`,
  `newProperty()` and `removeProperty()` are private (`:199-202`) and stay out.
- **The rule of the classification** (written on the page, which Gehelem may reverse): API is what a module of the
  series calls or overrides (`src/modules/`, read by a search of each name, each hit read: the sequencer's `isFocuser`
  and `isGuider` are local booleans, `sequencer.cpp:681-682`; the navigator's `populateCatalog()` is commented out,
  `navigator.cpp:169`; allsky's `mImageMutex` and dummy's `getProfile()` and `moduleStatusRequest` are in comments,
  `allsky.cpp:357`, `dummy.cpp:210`, `:259`), or what the guide teaches as a point of extension; internal otherwise.
  No member is treated by the guide otherwise than this rule. Two readings of the guide are the page's: `sendModNewText()`
  is API because the guide names « `sendModNewSwitch/Number/String` » (`indi-modules/device-actions.en.md:38`), a third
  helper that is only this one; the `is*()` are API because the guide teaches them with `defineMeAs*()`
  (`indi-modules/families.en.md:26-28`), but `isOptic()`, which goes with `giveMeAnOptic()` and which the guide does not
  name.
- **The version policy** is the plan's (§ 3.1, reference a): an addition is compatible, a removal or a modification
  breaks, a member is deprecated with its delay announced before it is removed. The page says that the code has no
  mechanism for any of it (below).

**Each claim of the page, where it holds** (the page as English writes it; the four other languages say the same,
section for section, row for row: 221 lines and 125 table rows each). Lines of the tree the series leaves; `src/` and
`libs/` are OST's.

| Section | Claim | Where |
|---|---|---|
| What a module is | a library `libost*.so` of Qt's library paths, read by ostserver | `src/controller.cpp:1301-1312` |
| | its worker loads `libost` and the library's name in lower case, resolves `initialize` | `src/moduleworker.cpp:53-67` |
| | one process per module, `ost-worker` beside ostserver; without it no module loads, the path logged | `src/controller.cpp:319-334` |
| | only the GlobalDatastore stays in ostserver's process | `src/controller.cpp:270-273` |
| | `QCoreApplication` for nine modules, `QGuiApplication` for any other library | `src/ostworker.cpp:114-129`, `:176-178` |
| Its start | `availableModuleLibs` empty in a worker | `src/ostworker.cpp:42` |
| | webroot, free space, GlobalDatastore, database, `loadProfile()`, the restore, in that order after the constructor | `src/moduleworker.cpp:67-100` |
| | the signals connected after: what the constructor and the profile's load emitted reaches nobody | `src/moduleworker.cpp:102-104`, `libs/datastore.cpp:610-628` |
| | `onAfterInit()`, where an `IndiModule` connects to INDI if `startup.indiatstart` | `src/moduleworker.cpp:127-128`, `libs/indimodule.cpp:447-463` |
| | once connected: the registration, what was said before in order, the whole dump | `src/moduleworker.cpp:155-164`, `:406-421` |
| What it receives | each order to `onExternalEventRoot()`, one by one in the order of arrival | `src/moduleworker.cpp:176-190`, `:297-300` |
| | the other modules' events only after `listenToOtherModules()` | `src/controller.cpp:402-409`, `libs/basemodule.h:63-71` |
| | never another module's `lc` | `src/moduleprocessproxy.cpp:529-533` |
| | `nt` for a request without a target (absent, starting, not back from a rest), listening or not | `src/controller.cpp:2257-2275`, `:2288-2311`, `:640-652`; `src/moduleprocessproxy.cpp:526-543` |
| | `QY` to `onModuleQuery()`, its answer an event `qa` of the module, which the asker reads if it listens | `libs/basemodule.cpp:171-186`, `src/controller.cpp:402-409` |
| What it emits | its events to the pages and to the modules that listen | `src/moduleworker.cpp:308-320`, `src/controller.cpp:411-435` |
| | its logs to ostserver's log and the pages | `src/moduleworker.cpp:329-338`, `src/controller.cpp:390-391` |
| | its requests routed to the target's worker | `src/moduleworker.cpp:322-327`, `src/controller.cpp:2276-2303` |
| | only the three key-based grid reads reach the GlobalDatastore, each blocking up to 1 s | `src/moduleworker.cpp:13-34`, `:425-448` |
| Its profile | ostserver keeps its current profile (registration, `fl`, `fs`); `CS` saves it | `src/moduleprocessproxy.cpp:365-367`, `:431-432`; `src/controller.cpp:769-771` |
| The probe | at the start and at `MR`, a library new or changed, in a process of its own, 30 s at most | `src/controller.cpp:1281-1335`, `src/moduleprobe.h:20-25` |
| | the constructor with the library's name, an empty profile and map; no webroot, database, profile, `onAfterInit()`; no destructor | `src/ostworker.cpp:63-112` |
| The load | `ML`, `CL`, a restart, a wake start a worker | `src/controller.cpp:977-982`, `:704-712`, `:625-633`; `src/moduleprocessproxy.cpp:184-204` |
| | no other module's event before its registration | `src/moduleprocessproxy.h:121-124`, `src/controller.cpp:402-409` |
| The rest | marked on demand by its configuration or its `ML`, after `--restdelay` (60 s) | `src/controller.cpp:332-333`, `:704-712`, `:977-982`; `src/ost.cpp:67-68`, `:148` |
| | refused while `Busy` or `Error`, or an order or a state change within the delay; asked again | `src/moduleworker.cpp:232-240`, `:298`, `:311`; `libs/basemodule.cpp:431-436`; `src/moduleprocessproxy.cpp:335-340` |
| | accepted: its dump and its values sent, its process ends, its destructor runs | `src/moduleworker.cpp:241-262`, `:81`; `src/ostworker.cpp:34-48` |
| | its last words read by nobody | `src/moduleprocessproxy.cpp:305-309` |
| | at rest: a `DU` gives its last dump, an order wakes it, an abort or a `DP` dropped | `src/moduleprocessproxy.cpp:470-487`, `:214-231` |
| The wake | the order and the next ones kept until it can execute them | `src/moduleprocessproxy.cpp:221-231`, `:344-355`, `:248-252` |
| | `resumingFromRest()` true; its profile's values and the writable values out of any profile, without a grid, restored | `src/moduleworker.cpp:88-99`, `:127`, `:243-258`; `libs/basemodule.cpp:526-543` |
| | its orders after `ready`: at once for a `Basemodule`, its devices back for an `IndiModule`, 10 s at most | `src/moduleworker.cpp:131-151`; `libs/basemodule.cpp:437-440`; `libs/indimodule.cpp:465-477` |
| | more than 30 s: a fall | `src/moduleprocessproxy.cpp:17-19`, `:69-78` |
| The fall | any end not asked for; no destructor | `src/moduleprocessproxy.cpp:567-610` |
| | `dm` to the pages and the modules; a request held answered `nt` | `src/controller.cpp:444-473`, `:282-292`, `:640-652` |
| The restart | alone, on its current profile, 1 s then twice longer, set aside at the sixth fall in a row, the count reset after 60 s registered | `src/controller.cpp:596-635`, `:472` |
| | values not saved lost: no restore on a restart | `src/moduleprocessproxy.cpp:118-145` (the restore only on `resume`) |
| | absent during the delay: a page's order an unknown module, a master's request `nt` | `src/controller.cpp:450`, `:1185-1192`, `:2305-2311` |
| The refusal | another version of the envelope: not registered, ended, never restarted; its orders logged, not delivered | `src/moduleprocessproxy.cpp:357-364`, `:443-468`, `:513-520`, `:581-582` |
| | a probe of another version: the library not read | `src/moduleprobe.cpp:119-124`, `src/controller.cpp:1326-1330` |
| The removal | `MK`: `terminate`, then SIGTERM after 2 s; its destructor if it ends; `dm`; a request held answered `nt` | `src/controller.cpp:984-1019`; `src/moduleprocessproxy.cpp:545-565`; `src/moduleworker.cpp:218-223` |
| Guarantees | a fall takes neither ostserver nor another module; logged critical, out of the lists, restarted | `src/controller.cpp:444-473` |
| | a constructor that crashes or hangs leaves ostserver up; the library unpublished, the error logged | `src/moduleprobe.cpp:31-138`, `src/controller.cpp:1325-1330` |
| | orders delivered in order, those kept at a wake included | `src/moduleprocessproxy.cpp:221-252`, `src/moduleworker.cpp:176-190` |
| | what a module says before its connection kept, 10 000 messages at most | `src/moduleworker.cpp:406-421` |
| | a `DU` asks each worker fresh; at rest, the last dump | `src/moduleprocessproxy.cpp:470-511`, `src/controller.cpp:2215-2232` |
| | the envelope versioned, another version refused | `src/moduleenvelope.h:38`, `src/moduleprocessproxy.cpp:357-364` |
| No guarantee | a frozen worker not seen: only the process's end is a fall; no `DU` answer within 1 s, the module `null`. **Since L6.8 (#599), seen**: a worker without a heartbeat for 30 s is killed, its end a fall, which the page says since L6.14; what stays unseen is a module alive that has gone silent, and a loop held less than 30 s | `src/moduleprocessproxy.cpp:567-610`, `:500-510`; `src/controller.cpp:2230-2231`; L6.8's `ModuleProcessProxy::checkBeat()` (`06-restart-without-repair/README.md`) |
| | a fall sends nothing to INDI | `src/controller.cpp:444-473` (nothing addressed to INDI) |
| | a page's order to a worker not connected dropped | `src/moduleprocessproxy.cpp:521`, `src/controller.cpp:1262-1266` |
| | no serialisation during a grid read: a nested event loop up to 1 s | `src/moduleworker.cpp:436-445` |
| | a module that listens, that does not report its state, or left `Busy` or `Error` never rests; logged when marked | `src/moduleprocessproxy.h:92-96`, `src/moduleprocessproxy.cpp:148-151`, `src/controller.cpp:346-351`, `libs/basemodule.cpp:431-436` |
| | a probe runs the constructor, with what it does (meteo connects to INDI there) | `src/ostworker.cpp:95-104`, `src/modules/meteo/meteo.cpp:25-26` |
| What breaks | `getProperty()` on a missing key: a warning, a null entry kept | `libs/datastore.cpp:25-42` |
| | the next walk of the whole store dereferences it: a `DU`, a `PS`, a rest | `libs/utils/modulejsondumper.cpp:84-88`, `:108-112`; `src/moduleworker.cpp:242`, `:246`, `:360-363`; `libs/basemodule.cpp:502` |
| | `setStateEvent()` without `signals`: through the null of `getProperty("signals")` | `libs/basemodule.cpp:885-897` |
| | in the constructor, the probe falls, the library not read | `src/ostworker.cpp:95-104`, `src/moduleprobe.cpp:91-95`, `src/controller.cpp:1326-1330` |
| | the rights by the peer's address, removed at any leave; the orders refused but `DU`, to that client only | `src/wshandler.cpp:142-145`, `:200-206`, `:298-310` |
| | the reception of images opened only by `sendModNewNumber()` on `CCD_EXPOSURE`, closed at its image or its exposure's failure | `libs/indimodule.cpp:745-754`, `:350-369` |
| | `onOtherModuleEvent()` without `listenToOtherModules()`: never called | `src/controller.cpp:402-409` |
| | `IndiModule::onAfterInit()` and `IndiModule::updateProperty()` do the start's connection, the device lists, the reception's close | `libs/indimodule.cpp:341-391`, `:447-463`; `libs/indimodule.h:31-38`, `:188-195` |
| | a `DU` waits 1 s, then the module `null` | `src/moduleprocessproxy.cpp:500-510`, `src/controller.cpp:2230-2231` |
| | `isBusy()` true in `Error` | `libs/basemodule.cpp:431-436` |
| | four members declared, defined nowhere; the worker loads a library without resolving its symbols | `libs/datastore.h:135`, `libs/basemodule.h:29`, `libs/indimodule.h:27-28` (no definition in `libs/`); `src/moduleworker.cpp:54-55` (no load hint: lazy). « symbol lookup error », exit 127: a library calling an undefined member, loaded lazily, played locally |
| | `mGlobalDatastore` relays only the three key-based reads; the others read a local copy | `src/moduleworker.cpp:13-34`, `libs/basemodule.cpp:790-833` |
| The version | no version of the modules' API, no check at the load | `src/moduleworker.cpp:53-67` |
| | nothing marks a member deprecated | the four headers (no `deprecated`) |
| | the envelope versioned; the descriptions read again when OST's version changes | `src/moduleenvelope.h:38`; `src/controller.cpp:1294-1317` |
| The classification | each row's reason | the search of `src/modules/` above; the guide's pages it cites |

**Where the guide no longer says what OST does** (the brief's criterion 2 bis: the matter of the ticket that will correct
the guide, L5.14, [below](#the-guide-corrected-l514), which also takes these lines off the page). Each line is at the same number in the five languages (`basics/overview.<language>.md` and the others have the
same lines, language for language):

| Guide's page | Line | The guide says | At the series | Where |
|---|---|---|---|---|
| `basics/overview.<language>.md` | 7 | a library « dynamically loaded by the server » | loaded by `ost-worker`, a process per module | `src/moduleworker.cpp:53-67`, `src/controller.cpp:319-334` |
| `basics/overview.<language>.md` | 77 | « the server calls » the three methods | the worker calls `onExternalEventRoot()`; kept for a module at rest | `src/controller.cpp:1262-1266`, `src/moduleworker.cpp:297-300` |
| `basics/types.<language>.md` | 30 | « The controller only calls `setWebroot()` » after the constructor | the worker calls it, after the constructor; a probe never | `src/moduleworker.cpp:82`, `src/ostworker.cpp:95-104` |
| `basics/master-slave.<language>.md` | 82 | the controller broadcasts any module's event to all, no subscription | only to the modules that called `listenToOtherModules()`, never `lc` | `src/controller.cpp:402-409`, `src/moduleprocessproxy.cpp:529-533` |
| `indi-modules/capture.<language>.md` | 37 | `requestCapture()` enables the device's BLOBs (`B_ALSO`) | for that capture only; other modules' images do not reach it | `libs/indimodule.cpp:745-754`, `:350-369` |
| `indi-modules/capture.<language>.md` | 89 | `Focus` analyses with its own `Solver` (`libs/solver.cpp`) | `StarExtractor` (SEP); `Solver` in the static `ostsolver`, not installed | `src/modules/focus/focus.h:5`, `:119`; `CMakeLists.txt:392-395`, `:719-736` |

Read and found true at the series, so not on that list: the event chain itself (`overview:79-85`, `libs/basemodule.cpp:65-90`;
`onExternalEventIndi()` returns true for a `Basemodule`, `:312-320`, which `DEFECTS.md`'s defect 2 no longer holds
against), the webroot's delay (`types:29-37`), the guide's profiles, grids, lists and switches, unchanged by the series.

**O-073, O-074 and O-075 at the series as L5.12 found it** (the brief asked whether they still hold; L5.15 corrects
O-074 and O-075 since, [below](#a-key-missed-a-state-not-declared-l515); their matter is in the repository:
`5_App/ost/issue-264/DEFECTS.md`, numbers 3, 4 and 6, measured on `05aa1ef0`; O-073 is what `connect_kept()` works around,
[the machine's speed](../../README.md#the-machines-speed)). Read at the series, not played:

- **O-074** held, corrected by L5.15: `Datastore::getProperty()` still assigns `mStore[pProperty]` and its `return nullptr` is commented
  (`libs/datastore.cpp:32`, `:38`). What falls is no longer the server but the worker: the dumper's walk is in the
  module's process (`src/moduleworker.cpp:360-363`), and a worker that falls under a `DU` no longer takes ostserver
  (L17.1, `src/controller.cpp:2222-2232`, `src/moduleprocessproxy.cpp:493-507`).
- **O-075** held, corrected by L5.15: `setStateEvent()` writes through `getProperty("signals")` (`libs/basemodule.cpp:896`, the call the
  backlog and `DEFECTS.md` place at `:845` on `05aa1ef0`). It falls in the worker, and in its probe when called by the
  constructor.
- **O-073** holds: `mClientGrants` is keyed by `peerAddress()` and removed at any disconnection
  (`src/wshandler.cpp:142-145`, `:309`); nothing falls, the orders are refused (`:200-206`).

**Out of the page, for want of a trace in the code**: one sentence, in the first draft, said how a deprecation would be
announced until a mechanism exists (in OST's release notes); nothing in OST says it, and it was taken out. The page says
instead that nothing in the code enforces the rule.

**The proof**: `tests/module_contract_doc.py`, played by `bench.sh` after the series, before the build. It reads the
members from the four headers (a parser of their class bodies: comments, inline bodies, brace initialisers and Qt's
access labels), and of the documentation the contract's page only, in each language: each member must be in the first
cell of a table row whose second cell names its class and whose third is a status of the language (`API`, or
`internal`, `interne`, `intern`, `interno`); the page must link `dev-worker/`. It reads the guide nowhere, which already
names members of `Basemodule`.

## The guide corrected (L5.14)

**At stake** (#608, O-095): the contract's page (L5.12, and L11.10's row on the building page) listed, in « Where the
guide says otherwise », seven passages of Gehelem's guide that no longer say what OST does. An author follows the guide,
not that list: he writes a master that receives no event, or a module that calls a tool and links only the core. L5.14
corrects each passage where it stands, in the five languages, and removes the section from the five contract pages,
which then have nothing left to list there. The contract's page still points to the guide where the guide holds (its
first paragraph).

**What it applies** (the brief's decisions):

- **The passage corrected, not the page rewritten**: the series is meant for upstream, and a reviewer sees each
  correction at a glance. A sentence changes, or one is added beside it; the page around it is Gehelem's.
- **What the guide says is the code's at the series' head**, not copied from the section: the event chain's correction
  says that an abort that finds a module at rest is dropped (`isDroppedAtRest()`), which the section's row did not say;
  the `ImgStats()` box says that `StarExtractor`, like `Solver`, is a static library of OST's build, not installed.
- **`HelloMaster`'s example gets a constructor** that calls `listenToOtherModules()`: the guide showed none, and the call
  only takes effect there (the worker reads it at its registration, after the constructor); its comment is in French,
  as every comment of that page's code is, in each language.
- **The event chain links the contract's page** for what a rest is: the guide has no page of its own on it. It is the
  guide's only link to the contract.
- **`requestCapture()`**: the passage says today's behaviour; T8 noyau (O-069) will change it and the guide with it.

**Each line, where it is corrected and on what code** (the same line in each of the five languages, `de`, `en`, `es`,
`fr`, `it`: the guide's pages have the same lines language for language, and the patch keeps it so; lines of the tree
the series leaves, `src/` and `libs/` OST's):

| Line of the section | Corrected in (`<l>` = de, en, es, fr, it) | Code |
|---|---|---|
| Anatomy of a module, its first paragraph | `basics/overview.<l>.md:7` | `src/controller.cpp:309-312` (every module but the GlobalDatastore isolated), `:358-369` (its `ost-worker`), `:119` (the GlobalDatastore built by the controller); `src/moduleworker.cpp:79-94` (the worker loads `libost<lib>`, resolves `initialize`) |
| Anatomy of a module, « The event chain » | `basics/overview.<l>.md:77`, and `:87` (the rest) | `src/controller.cpp:1303-1307` (to the worker, kept at rest); `src/moduleworker.cpp:332-335` (the worker calls `onExternalEventRoot()`); `src/moduleprocessproxy.cpp:233-251` (an abort dropped at rest, the order kept, the worker woken) |
| The type catalog, the box on `getWebroot()` | `basics/types.<l>.md:30` | `src/moduleworker.cpp:94`, `:109` (the constructor, then `setWebroot()`); `src/ostworker.cpp:97-107` (the probe constructs, never sets a webroot) |
| Master/slave relationship, its last box | `basics/master-slave.<l>.md:87-88`, the example `:71-75` | `src/controller.cpp:443-450` (only to a listening worker); `src/moduleprocessproxy.cpp:617-621` (never `lc`); `src/moduleworker.cpp:392`, `src/moduleprocessproxy.cpp:455` (read at the registration); `libs/basemodule.h:62-70`; `src/modules/sequencer/sequencer.cpp:28`, `planner/planner.cpp:28`, `monitor/monitor.cpp:18` (each in its constructor) |
| Building and integrating your module, « Working on your own » | `basics/building.<l>.md:21` | `CMakeLists.txt:332` (`osttools`, shared), `:350-360` (its headers), `:749-752` (installed beside the core's two libraries) |
| Capturing an image, « Requesting the capture » | `indi-modules/capture.<l>.md:37` | `libs/indimodule.cpp:794-803` (`B_ALSO` for the module's own exposure), `:397-402` (closed on its image), `:404-416` (closed on a failed exposure) |
| Capturing an image, the box on `ImgStats()` | `indi-modules/capture.<l>.md:89` | `src/modules/focus/focus.h:5`, `:119`, `focus.cpp:397-399` (`StarExtractor`); `CMakeLists.txt:418` (`ostsolver`), `:432` (`ostextractor`), both static, neither in `OST_RUNTIME_TARGETS` (`:749-766`) |

**Out of this patch, seen on the way** (for the register): the guide's master/slave page names its examples
`hellomaster` and `helloslave` in the repository `ostmodules` (`basics/master-slave.<l>.md:7`), out of the series:
whether they call `listenToOtherModules()` is not read here. The building page's section on `ost/ostmodules`
(`basics/building.<l>.md:23-`) and its `FindOSTSERVER.cmake` name the core's two libraries only, not
`libosttools.so`.

**The proof**: a documentation, without a check of its own. `series.py prove` (the patch alone on the base and the
closure of L5.12 and L11.10) and the series' application; `tests/module_contract_doc.py`, which reads neither the
section nor the guide, green as before; and, on the tree the series leaves, no heading of the section in any language
nor any link to it (`git grep`, below).
## A client's dump before the events made meanwhile (L5.13)

**The defect, O-098** (#607): the part `relay` of the bench went red now and then on `main`
(`relay.followed_equal_dump` and `relay.el_checked`, CI run 5721), the same tree green the day before (run
5693). Its watcher, a client that reads one dump at the start then follows the events, as a page does,
held lists of devices older than a fresh dump's. Read in the code, and seen in the journal of the part:
the watcher's DU is answered by `Controller::getModulesDump()`, which dumps the modules of ostserver's
process (the GlobalDatastore) first, then asks each isolated module's worker for its own
(`ModuleProcessProxy::requestFreshDump()`, L7.4), in a nested event loop each, up to 1 s each. In those
loops the modules' events keep coming, and the controller sends each to every client at once
(`WShandler::sendmessage()`), the one waiting for its dump included. The dump, sent last, is older than
them, and the client puts back what they changed:

```
relay: the watcher connected from 0, its dump read at +2.911 s
relay: GlobalDatastore.DRIVER_INTERFACE-CCD_INTERFACE: in a fresh dump ['CCD Simulator', 'Guide Simulator'], followed by the watcher []; what the watcher was given of it (6, the last 12):
relay:   +2.606 s lc: ['CCD Simulator', 'Guide Simulator']
...
relay:   +2.911 s d: []
```

(trial run 5808, the series without L5.13, the part slowed; the same in trial run 5786 of the ticket's first
attempt, the series of `main`: « +0.091 s lc-lov create: ['CCD Simulator', 'Guide Simulator'] », then
« +0.277 s d: ['CCD Simulator'] »). A list filled while the dump is made stays as the dump had it until it
changes again — at the start, when the devices connect, every `DRIVER_INTERFACE-*` list of the
GlobalDatastore. The slower the machine, the longer the dump takes and the likelier the overlap: a
runner sharing its CPUs with the other jobs of the CI.

**The fix**: from the DU (and the `IL` and `LO`, which answer with a dump) until its dump is sent,
`WShandler` keeps every text message for that client, in order (`holdForDump()`), then sends the dump and
what it kept (`sendDump()`). What came before the dump was begun was sent already; what it kept was made
after the part of the dump it changes, or between its parts, and each event carries the state of what it
changed (a list, a property): read after the dump, in order, they leave the client with what a fresh dump
says. A DU of the same client made inside another (the nested loops read the client's next message) goes
where it began among what is kept. A client that leaves meanwhile is no longer written to: the controller
held its pointer across the loops, which may delete it (`deleteLater()` runs in a nested loop).

**What it does not change**: the DU stays synchronous and bounded as before (L5.5, an asynchronous DU,
stays closed); a client receives nothing during its dump's making that it would not have received, only
later; the other clients receive the events at once; the binary messages (the images) are not kept.

**`relay.el_checked`** went red with it for a reason of the bench's: the window in which it judges the
payloads the workers received opened 0.5 s after the watcher's first message after its dump. A watcher
whose dump came last of the start's messages received nothing more until the sequencer's `el` after the
`SV`, and the window opened after them (« the window from +0.505 s of the SV »: the 162 `el` before it, trial
run 5808). The bench now opens it from the watcher's dump (`5_App/ost/README.md`, « The relay of the
modules' events »).

## A key missed, a state not declared (L5.15)

**The defects, O-074 and O-075** (#627; measured on `05aa1ef0`, `5_App/ost/issue-264/DEFECTS.md`, numbers 3 and 4,
then read at the series, [above](#the-contract-of-a-module-l512)). `Datastore::getProperty()` read the store with
`QMap::operator[]`, which inserts a null pointer under a key it does not hold, and its `return nullptr` was commented
out (`libs/datastore.cpp:32`, `:38` at the base): after a miss the store held an entry without a property, and the
next walk of the whole store dereferenced it, in the series' lines — a page's `DU` (`src/moduleworker.cpp:399`, through
`libs/utils/modulejsondumper.cpp:84-110`), a profile's save (`libs/basemodule.cpp:502`), a rest
(`src/moduleworker.cpp:277-281`), the worker's announce (`:440`). A
mistyped key, or a `getElt*()` on a property not created, which calls it, killed the worker at each dump.
`Basemodule::setStateEvent()` wrote through `getProperty("signals")` without a test (`libs/basemodule.cpp:847` at the
base, `:896` in the series): a module without `signals` fell at its first call, and its probe too when its constructor
called it, the library then not read. The contract's page (L5.12) wrote both under « What breaks the framework ».

**The fix** (the brief's decisions):

- **`getProperty()` reads the store with `value()`**: the miss logged as a warning as before, `nullptr` given, and the
  store without the key after it (`getStore().contains()` false).
- **`setStateEvent()` without `signals`: a warning, and nothing else.** It does not create the property: a module that
  declared no state is not given one behind its back.
- **No member of `Datastore` or `Basemodule` is added, removed, or changed in its signature** (the version policy:
  `tests/module_contract_doc.py` reads the same 212 members, classified as before).
- **The contract's page**, in its five languages: the two rows of « What breaks the framework » say the behaviour
  corrected — what still falls is a module that writes through the `nullptr` it was given, and the advice to test a
  key with `getStore().contains()` first, or the result against `nullptr`, stays —; the rows of `getProperty()` and
  `setStateEvent()` in the API's tables say it in their fourth cell, both kept in the tables, where the check of the
  page finds them classified; and the version policy says that **a correction is not a break**, the clause the
  architect decided (2026-11-18, `plans/plan-ost-framework.md` § 3.1, in the workshop): a change to what an API member
  does that corrects a defect the page writes (« What breaks », « What the core does not guarantee ») or one recorded
  against OST is announced on the page, without a delay of deprecation; any other change to what an API member does
  follows the deprecation. The page then announces these two corrections. L5.15 is the first patch to write it.

**What it does not change**: `stacker`, and every other module, receive only what the core gives them all (no file
of `src/modules/` is touched); the other callers of `getProperty()` that would dereference a `nullptr` are out of
scope (`5_App/ost/issue-264/DEFECTS.md`); O-073, the clients' rights by address, is not in this patch.

**Its place**: last of the index, after L5.12, the only patch whose text its hunks take as context (the page's rows);
its hunks of `libs/` apply on the base alone.

**The proof**: the part `missing` of the bench ([OST's bench](../../README.md#a-key-missed-a-state-not-declared)), with
modules built for it (`tests/missing_module.cpp`). No expectation of another part moves: no module of OST's misses a
key or sets a state it did not declare in the bench's runs, or its worker would have fallen there.

## The questions this lot settles (N3, N7)

- **N3 — where the protocol is written: settled, in OST's documentation.** Gehelem's design note, to
  which the code pointed (« see notes/NOTES-backend-module-process-isolation-design.md … not
  duplicated here », `moduleworker.h`), is in a local notes repository nobody here can read (O-020).
  The envelope is therefore written in OST's developer documentation, which becomes its reference:
  `documentation/content/dev/dev-worker/_index.<language>.md`, in OST's five languages (its
  convention, which upstream's !286, our #257, followed), for whoever writes a module outside OST.
  `moduleworker.h` and `moduleprocessproxy.h` point to it; the code's own reference is
  `src/moduleenvelope.h`. Why: a contract the Cyclops module and L18 will speak cannot live in a note
  only its author reads.
- **N7 — a worker executable declared by a library (a Cyclops module in Rust): not settled here.**
  ostserver starts `ost-worker`, always; launching another executable is decided with the Cyclops
  module, step 6 of the plan. This lot only ensures its condition: the envelope documented so that a
  program not written in Qt can speak it — the socket's path, the framing, the version, each message's
  fields and types, the worker's arguments (the page's first sections). Why not now: which
  executable, declared where (the library's metadata, the configuration), and what it may be, is a
  question of the module that needs it, and of its packaging, which nothing in T6 measures.

## The defects of the old copies

- **O-036 (L5.2)**: the worker's copy of the controller's switch had no `el`. Read in the code, and
  measured by the bench: without L5.2, the `el` of the sequencer's worker reach the workers that listen
  wrapped as a client receives them (`relay.payloads_differ`, [below](#the-red-proofs)).
- **O-040 (L5.6, L5.7)**: what a module said before its socket was connected was dropped.
  **The measure, without the fix and without a hook** (trial run 4794, job `reference`, the series
  without the lot; the same in run 4795): the log of an inspector's start, « Indi server connected »,
  written by its `onAfterInit()`, **arrives**, at its start and at its reload (`envelope.natural`), its
  announce 0.73 to 0.75 s after its process started: on Linux the local connection completes at once,
  inside `connectToServer()`, before the module's start. **So the defect does not show by itself, and
  the red proof goes through a hook** (the human's decision of 2026-11-10: fixed in every case): L5.6
  connects the worker 3 s after the module's start; with it and without L5.7, the log is lost.
- **O-039 (L5.8, L5.9)**: a late `dumpAnswer` was taken by the next DU. Never produced by the measure
  M2 (a stopped worker answers both requests together, and the proxy reads them in one loop: which
  answer wins then depends on the reads). L5.8 makes a slow worker that keeps the order and the gap of
  its answers: its first answer, as of its request, held until the next request (3 s at most), then
  sent alone; the next 300 ms after it.

## The client protocol, unchanged

L5.3 rewrites the code that builds and relays `clientJson` and the DU; the proof is a part of the
bench, `envelope.client_flow` ([OST's bench](../../README.md#the-envelope-between-ostserver-and-its-workers)):
OST on `clients` (the monitor, the inspector without INDI: nothing moves but what the client asks), a
scripted sequence (a DU, the inspector's exposure set to 2.5, a monitor loaded by `ML`, a DU, the
monitor unloaded, a DU), every message the client receives, by kind (its event, the modules it names,
their properties) and **shape**: its keys and the type of each value, through the objects, a list's
items' shapes each once. The part plays it first, so that a defect of the protocol is judged here before
it stops the other cases.

- **Excluded, because it varies from a run to another or with the simulators**:
  - every value but those the sequence sets: the times of the log lines and of the DU's log history,
    the log's texts, the numbers of the controller's data;
  - the number of a list's items (the DU's logs grow), and the number of messages of a kind;
  - the keys of a list of values (`values`, LovJsonDumper's: the devices indiserver has, the profiles),
    data rather than form: their values' shapes are compared;
  - the GlobalDatastore's lists of devices (`lc` naming it alone): they follow indiserver's drivers,
    which come when they come — it connects 2.5 s after the start (O-045). Trial run 4796 saw them once
    during the sequence (job `red-l56`, 15 messages more, 7 shapes), which made the comparison flaky
    before this exclusion.
  **Compared as values**: the exposure the sequence sets, in an event and in the next DU
  (`envelope.client_flow_values`).
- **The reference** is recorded on the series without the lot (trial run 4797, job `reference`), the
  SHA-256 (16 digits) of each shape in `expectations.json`, `envelope.client_flow`: 15 messages, 7
  kinds, 8 shapes. With the lot (the same run, jobs `lot` and `lot-again`): the same.
- **Shown sensitive**: a mutant that wraps the module's dump in `clientJson`, and one that wraps an
  isolated module's dump in the DU, each fail it ([below](#the-red-proofs)).

The part `ondemand` reads the bytes of `rest` (its length, `ost_bench.py`): no patch of the lot
changes that message's form, and its expectation does not move.

## Validation

**Done** — OST's bench (`5_App/ost/README.md`):

- **L5.1**, the part `conf`: OST on `bench`, the inspector given the profile `other` (`PL`),
  `CS bench-saved`, its rows read in the database, then ostserver started again on `bench-saved`:

  | | With L5.1 (trial run 3374, job `full`) | Without it (trial run 3372, job `red (L5.1 conf bench)`) |
  |---|---|---|
  | the rows of `bench-saved` | `Inspector Inspector other`, `Navigator Navigator bench` | none, though OST logs « Save configuration bench-saved sucessfull » |
  | ostserver started on it | GlobalDatastore, Inspector, Navigator; the inspector's exposure is `other`'s, 2.5 | « Configuration bench-saved not found »: GlobalDatastore only |

- **T6**, the parts `relay` and `envelope` with the lot (trial run 4795, job `green`, every observation
  as `expectations.json` says; again in run 4799, jobs `lot` and `lot-again`, the bench as delivered):

  | Expectation | Observed |
  |---|---|
  | `relay.payloads_differ`, `relay.el_checked` | none differs: `el` 162 relayed, 162 the controller's; `ea` 132, `ps` 21, `ap` 6, `fc` 3, `gr` 3, each the same |
  | `envelope.version` | refused, logged as an error with 999 and 2, absent from the DU, one process after the restart delay and after an order, no worker left, saved by `CS` with `bench` and its mark, ostserver answering |
  | `envelope.natural` | the log of the start arrives, at a start and at a reload (no hook) |
  | `envelope.connection_delayed` | the announce 3.53 and 3.44 s after the process started (hook at 3 s; 2.93 to 3.14 s in run 4799, the process's start read to the hundredth); judged against 0.8 of the delay, 2.4 s: the hook counts from the module's start, after its library's load, and a worker without it announces itself 0.13 to 0.75 s after its start |
  | `envelope.early_log` | the log of the start arrives, at a start and at a reload, the connection delayed |
  | `envelope.dump_late` | five times out of five, the first DU waits 1.01 s and leaves the module out |
  | `envelope.dump_fresh` | five times out of five, the second DU gives the exposure set (2.25 to 4.25) |
  | `envelope.client_flow`, `client_flow_values` | the reference's 7 kinds and shapes; 2.5 in an event and in the DU |

  The documentation: `tests/envelope_doc.py`, played by `bench.sh`, the 16 types named on the
  envelope's page in de, en, es, fr and it.

- **L5.4**, the part `probe` ([OST's bench](../../README.md#the-probe-of-a-module-library)), with the series
  (trial runs 4819 to 4822, job `lot`; every observation as `expectations.json` says in run 4822; the phases
  `added` and `warm` and the comparisons by value since #539, trial run 4880, job `lot`, every observation as `expectations.json` says):

  | Expectation | Observed |
  |---|---|
  | `probe.cold` | a first start on `bench`, the modules the bench builds installed beside ostserver but the planner (`added_library`), its base without a description: ostserver maps none of their libraries, and of the watched only avahi's, Qt WebSockets, Qt Xml and the platform plugin (as a warm start); each of the nine libraries probed once, published, written; the five columns of `MODULELIBS` of SQLite's types `text`, `integer`, `integer`, `text`, `blob`; the slowest probe ten times under the bound; the nine descriptions, as `MODULELIBS` keeps them (each key's Qt type, read from its `QDataStream` by the bench, `qds_map()`, and its value) and as a client receives them in `controllerdata.libraries`, the reference's (`descriptions_differ`, `libraries_differ`: `{}`) |
  | `probe.added` | the planner's library copied beside ostserver while it runs: neither published nor written nor probed before an `MR`; after it, probed once, published, written, ostserver mapping none; the ten descriptions, in `MODULELIBS` and in `controllerdata.libraries`, the reference's |
  | `probe.mr` | an `MR`, the navigator and the inspector running and an inspector on demand at rest (`Resting`): each library probed once more, none mapped by ostserver, the two workers the same processes, `Resting` still without one and not started, the exposure set before the `MR` (1.5) kept, the three in the DU; `controllerdata.libraries` the reference's |
  | `probe.mr_twice` | two `MR` sent back to back: each library probed twice; ostserver answers |
  | `probe.warm` | ostserver started again on the base the cold start and the `MR`s wrote: no probe started, each of the ten libraries said known from the base (« found library <path> (known) »), none mapped by ostserver, `controllerdata.libraries` the reference's |
  | `probe.crash`, `probe.hang`, `probe.version` | each in starts of ostserver of its own, beside the inspector's library: a library whose module crashes as it is created (`libostbenchcrash.so`), one whose module never returns (`libostbenchhang.so`), the monitor's probe announcing the version 999 — at the start, at an `MR` and at the next start: ostserver answers, the inspector published, the library neither published nor written, an error naming it and its cause, its probe started again (1, 2, 3), no probe left |

  **The reference** (`probe.descriptions`, `probe.libraries`): the ten descriptions recorded on the series
  without L5.4, where ostserver read them in its own process (trial run 4818, job `import`). Every phase is
  compared with it by value (`probe_differs()`: `{}` when each library of the reference is there as it is, and
  no other); the values of the build's git and version, and of `startdatetime`, are not compared (they differ
  from a tree of the series to another, and from a start to another), their types are.

  The documentation: `tests/envelope_doc.py`, 18 names now, `--module-worker-probe` and `description` among them.

- **L5.12**, `tests/module_contract_doc.py`, played by `bench.sh` after the series (trial run 5599, job `green`,
  `bench.sh source` in the job's image): « the 195 public and protected members of Datastore, DBManager, Basemodule,
  IndiModule classified on the contract's page, in de, en, es, fr, it ». `series.py prove` green with the 97 patches.
  Locally, on the tree the series leaves (the test alone), it must fail, and fails, on each of these mutants, naming
  what is missing: the row of `isOptic()` taken out of the German page (`IndiModule::isOptic`); the status of
  `getProperty()` written `peut-être` on the French one (`Datastore::getProperty`); the class of `setStateEvent()`
  written `IndiModule` on the Italian one (`Basemodule::setStateEvent`); a public member added to `basemodule.h`
  (`Basemodule::newMemberOfALaterPatch`, on the five pages); the link to `dev-worker/` taken out of the Spanish one.
  A private member added to `basemodule.h` leaves it green, as it must.
- **L5.13**, the series applied with it (112 patches, `series.py prove` green, L5.13 alone on the base and its
  closure); `tests/module_contract_doc.py` green on the tree it leaves, as before; `git grep` of the section's five
  headings (« Where the guide says otherwise », « Wo der Leitfaden etwas anderes sagt », « Donde la guía dice otra cosa »,
  « Là où le guide dit autre chose », « Dove la guida dice altro ») and of « says otherwise » on that tree: nothing but a
  comment of `front/js/sky-projection.js`, unrelated.

- **L5.13**, the part `relay` alone, on a bench slowed (its session on one CPU, stopped 80 ms of every 100 ms,
  #559's and #593's slowing) and loaded (one CPU shared with two busy loops), the series with L5.13 and the series
  without it built side by side (trial runs 5808 and 5810, one job each): with it, `relay.followed_equal_dump` and
  every other expectation of the part hold 20 times of 20 (10 slowed, 8 loaded, 2 calm); without it, the watcher's
  lists differ from a fresh dump's 13 times of 18 (10 of 10 slowed, 3 of 8 loaded) — the GlobalDatastore's
  `DRIVER_INTERFACE-*` lists empty in the watcher's dump, read 2.9 to 3.4 s after its connection, 0.3 s after their
  `lc` filled; loaded, a worker's (the guider's `DRIVER_INTERFACE-DOME_INTERFACE`, its `lc` 0.36 s before the dump).
  Calm, the runner alone, neither variant went red (14 runs each, trial runs 5796 and 5804): the defect needs a
  machine as busy as the CI's, where `main` met it (run 5721).

- **L5.15**, the part `missing` alone (trial run 6639, job `green`, every observation as `expectations.json` says): a
  key missed, then a `DU`, a `PS`, a rest and the order that wakes it, the same worker takes an order after each, no
  fall, `nullptr` given and the key not in the store, each miss a warning; `setStateEvent()` without `signals` on an
  order, twice, the same worker, two warnings; in the constructor, the probe reads the library and the module loads.
  `series.py prove` green with the 117 patches, L5.15 alone on the base and L5.12's closure; `module_contract_doc.py`
  and `envelope_doc.py` green on the tree it leaves.

### The red proofs

Each patch taken out of the series with what depends on it, the part that holds its expectation played
(trial run 4796, a job each, one after the other, but where said); where L5.10 goes with it, the documentation's
check is switched off in that job, so that the bench reaches the part:

| Patch taken out (with its dependents) | Job | Fails on |
|---|---|---|
| L5.2 (and L5.3 to L5.10, which need it) | `red-l52` | `relay.payloads_differ`: `el` 162 relayed, 162 differ — the sequencer's `el` reach the planner, the monitor and the sequencer as a client receives them, `{"p": {"sequence": {"e": ...}}}`, where the controller gives `{"e": ...}`; every other type the same (`ea` 132, `ps` 21, `ap` 6, `fc` 3, `gr` 3) |
| L5.3 (and L5.6 to L5.10) | `red-l53` | `envelope.version`: the worker of version 999 accepted — in the DU, no line in the log, its worker left (and, the hooks gone with it, `connection_delayed` and `dump_late`) |
| L5.6 | `red-l56` | `envelope.connection_delayed`: the announce 0.52 s after the process started, at a start and at a reload, the hook's variable set |
| L5.7 | `red-l57` | `envelope.early_log`: the connection delayed (3.52 and 3.23 s), the log of the start lost, at a start and at a reload |
| L5.8 | `red-l58` | `envelope.dump_late`: the first DU answered in 0.01 s, five times out of five |
| L5.9 (and L5.10) | `red-l59` | `envelope.dump_fresh`: five times out of five, the second DU gives the exposure of the first request, 1, not the one set (2.25 to 4.25); and `envelope.version`, ostserver's version 1 |
| L5.10 | `red-l510` | `tests/envelope_doc.py`, before the build: no page, in each of the five languages |
| none: a mutant that wraps an isolated module's dump in the DU (`_pendingDumpResult`) | `mutant-du` (run 4796, and run 4798 against the reference of run 4797) | `envelope.client_flow`: the DU's two shapes not the reference's (`d`: `e74039bf32d8d589`, `ff043b14a3833c21` for `cd30c5a5eba22614`, `e4b785f69e0b935e`); `client_flow_values.in_the_dump` false |
| none: a mutant that wraps the module's dump of an event in `clientJson` | `mutant-clientjson`, run 4799 | `envelope.client_flow`: `aa Watcher`, `ea Inspector` and `fc Inspector` change shape (the module's dump no longer where a client reads it); `client_flow_values.in_an_event` false; and the part's cases after the flow cannot run (« did not reach its nominal state »: the bench reads the mount's position in the events) |
| L5.4 and L5.11 (the series without them) | `import`, run 4818 (the whole bench; the documentation's check off); `without-l54`, runs 4872 and 4880 (the part `probe`, the phases of #539) | `probe.cold`: ostserver maps the ten libraries (nine in run 4872, the planner held back), and OpenCV's two, StellarSolver, wcslib, gsl and Qt Widgets, no probe started; `probe.added`: the planner published and written after the `MR`, by ostserver itself, which then maps the ten, no probe; `probe.mr`: the same after the `MR`; `probe.crash`: ostserver never answers, at its start nor at the next (it dies by SIGSEGV, exit status −11: O-037); `probe.hang`: ostserver never answers, held in its start; `probe.version`: the monitor published and written, no error; `envelope.version`: ostserver's version 2. `probe.warm` holds (run 4880, job `without-l54`: no probe, the ten libraries known from the base, none mapped): a warm start reads no library, with or without the probe. Nothing else of the bench moves |
| L5.11 | locally, `envelope_doc.py` on the tree without it | `--module-worker-probe` and `description` not named, on each of the five pages |
| L5.12 | `red-without-l512`, trial run 5599 (`bench.sh source`, the series without L5.12) | `tests/module_contract_doc.py`, before the build: no page, in each of the five languages |
| L5.13 | trial runs 5808 and 5810 (the part `relay` alone, slowed and loaded, beside the series with it) | `relay.followed_equal_dump`: 13 times of 18, the GlobalDatastore's lists of devices (and once a worker's) as the watcher's dump had them, older than the `lc` it had received; with L5.13, 20 times of 20 green |
| L5.15 | `red`, trial run 6639 (the part `missing`, the series without L5.15) | each case: `missing.probed` (`libostbenchctorstate` not read, not published, its worker never announced), `missing.dump` (the `DU` without the module, its worker fallen), `missing.ps` (not saved, fallen), `missing.rest` (fallen, the key kept), `missing.state` (no order taken, fallen at each) |
| none: a mutant whose probe sends its description through JSON (`QJsonObject::fromVariantMap()`) | `mutant-types`, run 4819 | `probe.descriptions` (since #539, the comparison is `probe.cold.descriptions_differ`, the same reference): every library's `families` a `QVariantList` (a `QStringList`), its `startdatetime` a `QString` (a `QDateTime`) |

The series is proved by `series.py prove` and `selftest` at every run of `CI / ost-bench`.

## What upstream has

The workshop's copy of OST (`ref/ost/amont/ostserver-d01f60e2.bundle`, OST's `main` to 0.0.25) has no
worker at all: the envelope is L7's, Gehelem's branch 234, which had not moved since `e7e53f55` when
L5.1 was searched (2026-10-29). This lot did not search OST's forge again. For L5.4: OST's `main` has !286 (the descriptions in the database, `MR`; our lot L22, read in the
workshop's second copy, `ostserver-05aa1ef0.bundle`, to `05aa1ef0`), and still reads a description in
ostserver's process: no probe upstream.

## Known defects of the zone, out of this lot's scope

- **A DU that waits for a worker in vain gives the module as `null`**: `requestFreshDump()` returns a
  `QJsonValue()` (Null) when the 1 s pass, and `getModulesDump()` keeps any value but Undefined.
  Measured: five times out of five, the first DU of `envelope.dump_late` names the module `null`
  (run 4795). A client that reads a module's entry as an object meets a null; L17 keeps a module at rest
  out of that case, not a slow worker. Not fixed here: the brief bounds the DU as it is.
- **A refused module's master request is answered « module not started yet »**: the log line of
  `onInterModuleRequest()` says « not started », for a worker refused for its version. The answer (`nt`)
  is right; the words are L6.2's.
- **A module whose worker crashed is gone from `mIsolatedModules`** (L5.1): a `CS` after the crash, and
  before its restart (L6.7), saves the configuration without it.
- **A client's grant is kept by its address, not by its connection** (`WShandler`, the base: `mClientGrants`
  keyed by `peerAddress()`, removed at any disconnection of that address, `src/wshandler.cpp`): when a client of
  an address disconnects, every other client of that address loses its grant, and its orders but `DU` are
  refused (« Client not granted for updates »). Met by L5.4's bench (trial runs 4819 to 4821, `probe.hang`): the
  connections the bench gave up on while ostserver was held 30 s in its start were read with the one that
  answered, and their ends dropped its grant: its `MR` was refused, never scanned. The bench now connects again
  once ostserver answers; the defect is the base's, out of the series' scope.
- **ostserver answers nothing while it reads libraries** (L5.4, by design, as when it loaded them itself): up
  to 30 s for each library whose probe does not answer, at a start and at an `MR`.
- **A module in its worker is given no description of the libraries** (`ost-worker`'s `QVariantMap()`, L16.1):
  unchanged by L5.4, out of its scope.
- **The runner's apt cache failed during this lot** (from CI run 4787, `main`, 2026-11-10: « 500 Remote
  or cache error » on archive.ubuntu.com): `bench.sh` stops at its system packages. Not OST's; the
  trials of this lot took Ubuntu's packages from an HTTPS mirror, in the trial only.
