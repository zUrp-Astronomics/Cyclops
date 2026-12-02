# L1 — isolated fixes

**Date** : 2026-10-29
**Dernière révision** : 2026-11-24
**Statut** : actif — le lot L1 de la série d'OST : des défauts francs, corrigés sans rien changer d'autre ; cinq patchs à ce jour (L1.5 retiré en #546 ; L1.1, L1.3 et L1.7 en #613, l'amont corrigeant les mêmes défauts ; L1.10 ajouté en #617), et les suites des questions O-012 à O-017
**Référencé par** : `5_App/ost/README.md`, `5_App/ost/upstream-patches/index.txt`

**Its base**: `2579a243`, OST's `main` of 2026-11-22, since #613 ([the move](../../README.md#the-move-to-2579a243)). On `2579a243`: L1.2, L1.6, L1.8 and L1.9 apply without change. **L1.1, L1.3 and L1.7 are retired**, their matter in the base, their identifiers not used again. **L1.1**: `Navigator::doCapture()` ends the goto in error on a capture that cannot start, the `emit abort()` that was `::abort()` gone, with the same pattern of error (`navigator.cpp:507-540`, `18950bcd`, OST's #287); the part `navfail` reads the base's line of it. **L1.3**: no fixed path in `Solver` (`solver.cpp:70-78`, `a8e73100`), and a `Solver` in a module's process sets no log level, without which StellarSolver writes nor removes any file (`extractorsolver.h:42`, `internalextractorsolver.cpp:143`); `ostsolverhost` logs each module's extraction and solving in a file of its own (`solverhost.cpp:46-60`, `37faee31`), which L1.3's `LogToFile` false would have silenced. **L1.7**: the navigator holds no `stellarSolver` any more (it calls `solveField()`, `navigator.cpp:323`), and each module's solver logs to `<webroot>/<module>_solver.log` (`indimodule.cpp:1854`, `7ad7b478`). **L1.10, added** (#617): the navigator's goto ended by a position the mount sent at
rest, written on the stacked series, the last patch of the index ([below](#the-end-of-a-goto-l110)).

**From #545 to #612**, its base was `e2f899ba`, OST's `main` of 2026-11-11 ([that move](../../README.md#the-move-to-e2f899ba)); the lot was written and measured on `869b8783`, and its measures below say so. On `e2f899ba`: L1.1, L1.2, L1.3, L1.7, L1.8 and L1.9 apply without change, L1.6 by 3-way. **L1.5 is retired** (#546), against `13d54d53` (« Rework INDI driver/device tracking around a persistent event-driven bus client ») and L2.9: its identifier is not used again. The base has the controller follow the drivers through a client of its own, `IndiBusClient`, and `Controller::onIndiBusDisconnected()` empties `_activeIndiDrivers` (and the pending starts, `_pendingMdpdBinaries` and `_pendingAutoConnectBinaries`, which L1.5 left) and publishes the empty list when that client's connection drops: L1.5's matter. On `e2f899ba` alone that client never joined an indiserver again after the first one died — libindi leaves its `isServerConnected()` true, the root cause L2.3 names for the modules (trial run 4943: no « Connected to the INDI bus » after `YA`) — so #545 kept L1.5 for the deaths after the first. L2.9 puts the client back in its disconnected state when its connection is lost, and the retry timer joins every new indiserver. Read in the code: a driver is started only through indiserver's FIFO, which indiserver opens after it listens for its clients (libindi 2.2.4, `indiserver.cpp`: the TCP and unix servers' `listen()`, then the FIFO's), and `startIndi()` connects the bus client once the FIFO is ready, as it does an orphan it reuses; so the bus client is connected to every indiserver whose drivers are in the list, and that indiserver's death drops the connection and empties the list — an orphan's too, which L1.5 never saw (`processFinished()` follows only OST's own `QProcess`). L1.5 then adds nothing: `processFinished()` would empty a list `onIndiBusDisconnected()` empties. The only window left, an indiserver slower than `startIndi()`'s 3 s wait for its FIFO that dies before the retry timer's next tick (2 s), is no case L1.5 was written for, and none the bench plays. The bench shows it: without L1.5, after the drop of indiserver, `YA` and `YK bench` start both drivers again (`drops.indiserver.remedies`, green at the head).

**At stake**: plain defects, each fixed alone, without changing anything else.

## What changes for the user

- **A goto whose capture cannot start no longer kills the navigator** (L1.1): a profile without a
  focal length, or a camera refusing the exposure, used to end the navigator's process on
  SIGABRT — all of OST before L7, the navigator's worker with it. The goto now ends in error, as a
  failed plate solving does, and the navigator stays. Retired at the move to `2579a243` (#613): the
  base does the same (`18950bcd`).
- **Allsky keeps its delay longer than its exposure when the front sets them** (L1.2): an exposure
  set longer than the delay lengthens the delay, a delay set shorter than the exposure shortens the
  exposure — which the module computed on 0, so that neither happened, and every delay set logged
  a warning and tried to set the exposure to 0.
- **No module writes to a developer's path any more** (L1.3): every star extraction of the modules
  that share OST's `Solver` deleted `/home/gilles/projets/OST/solver.log`, and every plate solving
  wrote its log there. Retired at the move to `2579a243` (#613): the base writes no fixed path
  (`a8e73100`), and logs each module's solver in a file of its own (`37faee31`).
- **Two guide logs opened in the same second are two files** (L1.6): the guider's and BlindPEC's
  PHD2 guide logs, named alike to the second, were one file, one log lost.
- **Two navigators keep two solver logs** (L1.7), `<module>_solver.log`, instead of overwriting
  one `navigator_solver.log`. Retired at the move to `2579a243` (#613): the base writes
  `<webroot>/<module>_solver.log` for each module's solver (`7ad7b478`).
- **After indiserver dies, the front can start the drivers again** (L1.5, on `869b8783`; retired on
  `e2f899ba`, whose controller does it through its bus client, `13d54d53`, with L2.9): `YK
  <configuration>` no longer answers « Driver already active, skipping » for drivers that died with
  indiserver, and the front's list of active drivers is emptied when indiserver ends.
- **A navigator or a parkmanager on its defaults names a planner as its planner** (L1.8): the
  navigator's « add to planner » reaches the planner labelled `Planner`, and parkmanager's closing
  stops it — both went to the module `Navigator`, which has neither a planning nor a stop.
- **The sequencer's RMS alert says its unit, arcsec** (L1.9), not px: a threshold set from the line
  is set in the unit it is compared in.
- **The navigator's goto ends when the mount has ended its slew** (L1.10): now and then the navigator
  logged « Slew finished » some tens of milliseconds after « Slewing to », shot and solved an image taken
  while the mount slewed, and a planner read the end of a goto that had not ended.

## Zones touched, and the risk

| Patch | Where | Risk |
|---|---|---|
| L1.1 | `src/modules/navigator/navigator.cpp`, `Navigator::Shoot()` | none found: the failure path is the one a failed solve already takes (`OnSucessSolve()`); it runs where `Shoot()` runs, on libindi's thread after a slew, as `Shoot()`'s own `setState(Busy)` does |
| L1.2 | `src/modules/allsky/allsky.cpp`, `Allsky::onExternalEvent()` | none found: the value is read where every other module reads it; the elements themselves already got it from Basemodule |
| L1.3 | `libs/solver.cpp`, `FindStars()` and `SolveStars()` | the astrometry engine's log, at the level `LOG_ALL` the Solver sets, now goes through StellarSolver's `logOutput` signal, which `Solver` relays as `solverLog`: only polar connects it, and its slot is empty |
| L1.5 (retired, #546) | `src/controller.cpp`, `Controller::processFinished()` | none found: the drivers of a dead indiserver are dead |
| L1.6 | `libs/phd2guidelog.cpp`, `PHD2GuideLog::open()` | the second log of a second is `<name>_2.txt`: a tool that expects PHD2's name (`PHD2_GuideLog_<date>_<time>.txt`) reads it as any text file |
| L1.7 | `src/modules/navigator/navigator.cpp`, `Navigator::OnNewImage()` | the log of the module of the default label is `Navigator_solver.log`, not `navigator_solver.log`: nothing in OST reads it |
| L1.8 | `src/modules/navigator/navigator.json`, `src/modules/parkmanager/parkmanager.json`, `slaves.plannermodule`'s value | a module loaded on its defaults beside a planner labelled `Navigator` loses it as its planner: no such label in OST's demo nor the wizard's (`<prefix>-Planner`); a profile that sets the slave is not touched |
| L1.9 | `src/modules/sequencer/sequencer.cpp`, `Sequencer::onOtherModuleEvent()`, the text of one log line | a tool that parses the line for `px` no longer finds it: nothing in OST reads it |
| L1.10 | `src/modules/navigator/navigator.cpp`, `onUpdateProperty()`, `slewToSelection()`, `correctOffset()`; `navigator.h` | a driver that ends a goto without ever showing Busy nor reporting the position asked (within the centering's tolerance) is waited for until the navigator's goto is aborted (`abortnavigator`) or its planner's delay ends: the telescope simulator shows Busy through its slews (32 Busy positions in trial run 6123) |

## Active by default, or on option

All active by default; none adds an option.

## The patches

| Patch | File | Subject | Depends on |
|---|---|---|---|
| L1.1 | `01-navigator-fail-capture-without-abort.patch`, retired in #613: no file | navigator: fail the capture after a goto instead of aborting the process | — |
| L1.2 | `02-allsky-exposure-delay-from-envelope.patch` | allsky: read the exposure and the delay where the client sets them | — |
| L1.3 | `03-solver-log-without-fixed-path.patch`, retired in #613: no file | Log the solver without a file of fixed path | — |
| L1.5 | `05-clear-active-drivers-on-indiserver-death.patch`, retired in #546: no file | Clear the list of active INDI drivers when indiserver dies | — |
| L1.6 | `06-guide-log-file-of-its-own.patch` | Open each PHD2 guide log in a file of its own | — |
| L1.7 | `07-navigator-solver-log-per-module.patch`, retired in #613: no file | navigator: write each navigator's solver log in a file of its own | — |
| L1.8 | `08-planner-slave-default-planner.patch` | navigator, parkmanager: name a planner as the default planner slave | — |
| L1.9 | `09-sequencer-rms-alert-in-arcsec.patch` | sequencer: log the guiding RMS alert in arcsec, its unit | — |
| L1.10 | `10-goto-end-after-the-goto.patch` | navigator: end a goto on the mount's state after the goto, not before | — |

Each applies alone on the base and at every position of the series (`series.py prove`). L1.1 to
L1.3 are the study's identifiers (#429; O-001 to O-003 of the registry); the study's L1.3, « the
files of fixed names », is three patches, one subject each: L1.3 (the shared solver's log), L1.6
(the PHD2 guide log), L1.7 (the navigator's solver log). L1.4, SQLite's wait, is decided on the
measure M4 of the bench (`5_App/ost/README.md`, « The measures »). L1.8 and L1.9 answer O-013 and
O-017 of the registry (#470, [below](#the-questions-o-012-to-o-017)). L1.10 (#617) is the last patch of the
index, after every patch that changes `src/modules/navigator/` (L2.7, L12.5, L13.8, L17.3): its blobs are the
stacked series', and it applies alone on the base and at each of its 112 positions all the same (trial run 6123).

### What upstream has, searched on 2026-10-29

On OST's forge (`gitlab.ostserver.fr/ost/ostserver`: its issues, its 250 merge requests, its 24
branches compared with `main`) and on `github.com/gehelem/OST` (its issues and pull requests, its
branches; its `main` is 0.0.19, older than the base). Gehelem's branch 234 (L7) has not moved since
`e7e53f55`.

- **L1.1** — nothing: no issue nor merge request on `emit abort()`; no branch touches
  `Navigator::Shoot()`. Checked against libindi 2.2.4's headers, the image's `libindi-dev`: no
  `abort` member in `INDI::BaseClient` nor in what it derives from (the word appears only in
  drivers' interfaces, `UniqueQueue<T>::abort()` and `JSON_THROW`), so the call is the C library's
  `abort()` — which `libostnavigator.so` imports by that name without L1.1 (`nm -D`:
  `U abort@GLIBC_2.2.5`, trial run 3372, job `red (L1.1 navfail bench)`), and no longer with it
  (trial run 3374, job `full`).
- **L1.2** — nothing: no issue nor merge request on allsky's parameters (!123, !124, !267 touch its
  values, translations and template, not `onExternalEvent()`); no branch touches `allsky.cpp`.
- **L1.3** — nothing: no issue, merge request or branch on `solver.log` or `LogFileName`.
- **L1.6** — nothing: the guide log came with !235 (BlindPEC) and !270 (the guider), both in the
  base; neither names the collision.
- **L1.7** — nothing on the collision. The branch `244-evaluate-tetra3-esa-as-a-wide-field-plate-solver`
  (Tetra3, three commits of 2026-10-25, no merge request) indents the line L1.7 changes, inside a
  new branch on the solver's backend: the two will meet when one is rebased on the other — one
  line, its name kept as L1.7 writes it.
- **L1.8, L1.9** (searched on 2026-11-02, OST's forge, its issues and merge requests on
  `plannermodule`, `rmsthreshold` and « exceeded threshold »): nothing on either; the last finds only
  !230 (the planner's visibility and retry loop, merged), for its words, not the unit.

## Validation

**Done** — OST's bench (`5_App/ost/README.md`), each patch with its expectation, failing without
it (the series without that patch, jobs `red (…)` of trial runs 3372 and 3374; for L1.8 and L1.9,
the series built whole, then without the patch and built again, in trial run 3830):

| Patch | What the bench measures with it (trial run 3374, job `full`) | Without it |
|---|---|---|
| L1.1 | `navfail`: the navigator on a profile without a focal length, a goto: the mount slews, the capture fails, logged (« Capture failed »), `gototarget` is released, the navigator's worker lives with the same pid | (run 3372) the worker dies on SIGABRT 8 s after the goto's start, « Module Navigator crashed (isolated worker process, exit code 6) », the module gone (`navfail` fails) |
| L1.2 | `allsky`: the module's delay 5 s: `parms.exposure` set to 8 lengthens the delay to 9 s; then `parms.delay` set to 4 shortens the exposure to 3.8 s | (run 3374) the delay stays 5 s, then the exposure stays 8 s, longer than the delay; « decreasing exposure value » logged on every delay set (`allsky` fails) |
| L1.3 | `logs`: a file left at `/home/gilles/projets/OST/solver.log` is still there after the inspector's shot and its star extraction | (run 3372) the shot deletes it (`logs` fails) |
| L1.5 | the drop of indiserver, then `YA` and `YK bench`: both drivers start again, devices, goto and shot | (trial run 3330 of #431, job `red-L15`) `YK` skips both drivers: no device, no goto, no shot |
| L1.6 | `tests/phd2guidelog_test.cpp`: two guide logs opened in the same second under PHD2's base name are two files, each with its header and its row | (run 3372) one file: the guider's header and row gone, BlindPEC's only (the test fails) |
| L1.7 | `logs`: the gotos of two navigators, `Navigator` and `Navigator2`, leave two solver logs | (run 3372) one, `navigator_solver.log`, opened by both (`logs` fails) |
| L1.8 (trial run 3830, job `variants`) | `slaves`: a navigator and a parkmanager on profiles without slaves read `Planner` as their planner slave; the navigator's « add to planner » puts its target in the planning of the planner labelled `Planner`, and parkmanager's `close` stops it (its `actions.stop` set) | (run 3830) both read `Navigator`, the planning stays empty, the planner is not stopped (`slaves` fails on its three values) |
| L1.9 (trial run 3830) | `masters`: « RMS 0.33 arcsec exceeded threshold 0.01 arcsec » (`masters.reset_then_guide.logged_unit`: `arcsec`) | (run 3830) « RMS 0.32 px exceeded threshold 0.01 px » (`masters` fails on `logged_unit`) |
| L1.10 (trial run 6123, job `with-l110`) | `gotoend`: the telescope's driver behind the bench's relay, which sends its last position at rest (`Idle`) again before it hands it the goto; the goto from the pole 3 h and 20° away: the driver's 32 Busy positions all before the navigator's « Slew finished » (`gotoend.busy_after_finished` 0); `slavegone`, `poses`, `plandelays` green beside it | (job `without-l110`, L1.10's line and file taken out) « Slew finished » 89 ms after « Slewing to », the solve failed 1.1 s later, 14 of the driver's Busy positions after it (`gotoend` fails on `busy_after_finished`) |

**To do**: a real camera and mount; the guider and BlindPEC themselves, which the bench neither
builds nor can run (their calibration needs stars; the CCD simulator has none without its
catalogue): L1.6 is proved on `PHD2GuideLog` alone.

## The questions O-012 to O-017

The questions of the study (#414, Q1 to Q10) that waited for a bench building the masters, which
#456 built. Each has its suite here, a patch proved red or a decision and its reason, read at the
base `869b8783` (`file:line`) or measured by the bench. What is Gehelem's to answer is written here,
and only here.

| | The finding | Its suite |
|---|---|---|
| O-012 (Q1) | the sequencer loads its guide profile just before `guide` (`sequencer.cpp:504-511`); the profile carries `calibrationvalues`, and `guide` then skips the calibration (`guider.cpp:194-210`) | **Decision, no patch** (the architect's, 2026-11-02). Measured by #456: `guide-1s` carries a calibration and `guide` skips it (the part `masters`). But a calibration kept with the profile is upstream's intent: `calibrationvalues` is saved with the profile (`"hasprofile": true`, `guider.json:66`), and the side of the pier is recorded at the calibration (`calPier`, `guider.cpp:628`) and read again for the compensation (`guider.cpp:747-748`). Reopened only if the bench shows a guiding that fails with the profile's calibration. **Q1 stays Gehelem's**: is a calibration of another night, or of the other side of the pier, meant to be taken again as it is? |
| O-013 (Q4) | `slaves.plannermodule` defaults to `"Navigator"`, `navigator.json:66` and `parkmanager.json:18` | **Patch L1.8**: the block is the planner's `slaves.navigatormodule` (`planner.json:39`) copied with its value, in a field whose list is the loaded planners; the navigator's target (`navigator.cpp:782`) and parkmanager's stop (`parkmanager.cpp:198`) went to the module `Navigator`. Red without it: the part `slaves` |
| O-014 (Q6) | the navigator emits `ready` (`navigator.cpp:504`) before it synchronises the mount (`:508`), and the planner starts the sequence on that `ready` (`planner.cpp:652-654`) | **Decision, no patch: not provable at the bench, and the order changes nothing the code shows.** The path runs only after a plate solving that succeeds, which the bench never has (no index files: `5_App/ost/README.md`, « What it does not cover »). In the code, `syncMountIfNeeded()` sends the sync, the coordinates and the return to slew (`navigator.cpp:730`, `:757`, `:760`) in the same call as the `ready`, on the navigator's thread, waiting for no answer of the mount — its own `syncdone` (`:764`) does not wait either; the planner's reaction goes through ostserver to its worker, then to the sequencer's, then to the camera. Emitting `ready` after the sync would not change what reaches the mount first. Reopened with a plate solving that succeeds (index files, or the sky), if a sequence's first exposure is seen before the mount's sync |
| O-015 (Q7) | the planner asks the navigator for a dump of its `actions` (`planner.cpp:498`), stops its slaves without condition (`:343-344`), connects the GPS and never reads it (`:132-143`) | Point by point. **(a) The dump, decision, no patch**: of the navigator, the planner reads only its `signals` (`planner.cpp:644`), and not the dump's answer; one property dumped per line of the planning, harmless; its removal changes nothing the bench can see. For Gehelem as dead code. **(b) The slaves stopped, open decision**: `abortPlanner()` sends `abortsequence` and `abortnavigator` before it checks it is running (`:343-344`, then `:346`), so a planner's `stop` while it is idle aborts a sequence started by hand. But parkmanager's closing reaches the sequencer only through it (`parkmanager.cpp:198`, the planner's `stop`): sending them only while the planner runs would let a closing go on beside a sequence started by hand. Which of the two OST wants is Gehelem's (Q7). **(c) The GPS, open decision**: the planner refuses to start without a GPS (« no GPS selected », `:132-140`), connects it (`:143`) and takes the site from its own `location` (`:576-577`); nothing reads the GPS. Dropping the requirement or filling `location` from the GPS is Gehelem's (Q7) |
| O-016 (Q9) | dummy declares itself focuser, guider, sequencer and navigator (`dummy.cpp:89-92`) and shows in those families in production | **Decision, no patch: not in production.** OST's packages do not install it (`OST_RUNTIME_TARGETS`, `CMakeLists.txt:610-626`, installed at `:628-640`, has no `ostdummy`), and a module enters a family only when it is loaded (`Controller::loadModule()`, `controller.cpp:322-339`): on a build tree, by whoever loads it. Declaring every role is what it is for, « Dummy module to show what we can do and not » (`dummy.cpp:20`) |
| O-017 (Q10) | the unit of `rmsTotal`: BlindPEC emits it in arcsec (`blindpec.cpp:1196`), the sequencer's threshold is said in arcsec (`sequencer.json:393`) but logged in px (`sequencer.cpp:777-778`), the guider seems to emit it in px | **Patch L1.9, on the log line alone**: the guider emits arcsec too — its drifts are multiplied by `getSampling()` (`guider.cpp:1580-1581`) before their RMS (`:1608`, set at `:1633`), and `getSampling()` is 206 × the pixel size / the focal length, arcsec per pixel (`indimodule.cpp:1360`); BlindPEC's is its residual times `_arcsecPerPx` (`blindpec.cpp:1081`). The threshold and both slaves' values agree; the line said px. The px the question saw are the guide logs' analyses (`analysis.rmsTotal`, `guider.cpp:942`, `blindpec.cpp:959`), which the sequencer does not read. Red without it: `masters.reset_then_guide.logged_unit` |

## The end of a goto (L1.10)

**What the job saw** (#617). On the tree that fixed the starts that lost a driver (L4.7,
[L4's README](../04-systemd/README.md#the-starts-that-lost-a-driver-the-fifo-held-open-l47)), `CI / ost-bench`
went red once more, on another part: run 6082 (commit `4cc346e`), « slavegone: navigator_killed is
{'planner_error': True, 'event': 'navigatorerror', 'before_delay': True}, expectations.json says {… 'event':
'slavelost' …} ». The part kills the navigator's worker 1.5 s after the planner logs « Navigator is slewing to
target » (`ost_bench.py`, `slavegone()` and `kill_out_of_du()`), and waits for the planner's `slavelost`; it read
`navigatorerror`: the navigator had ended its goto in error before the kill. The part `slavegone` alone, again and
again: trial run 6103, 14 passes on an idle runner, none red; trial run 6116, 24 passes with one busy loop per core,
one red, its log:

    [00:26:45.074] [INFO] [d1-Planner] Navigator is slewing to target ost-bench-target
    [00:26:45.082] [INFO] [d1-Navigator] Slewing to ost-bench-target
    [00:26:45.156] [INFO] [d1-Navigator] Slew finished
    [00:26:46.322] [INFO] [d1-Navigator] Solve new image
    [00:26:46.490] [ERROR] [d1-Navigator] Image NOT solved - Centering aborted
    [00:26:46.498] [ERROR] [d1-Planner] Planner stopped in error: navigator d1-Navigator ended its goto in error (Solver failed)
    [00:26:46.704] [CRITICAL] [CT] Module d1-Navigator crashed (isolated worker process, exit code 9) - …

« Slew finished » 74 ms after the goto was sent, for a slew of 3 h and 20 degrees from the pole: the slew had only
begun. The solve fails on the bench (no index files), and it failed before the kill.

**The cause, in OST.** The navigator waits for the goto it sent (`mWaitingSlew`, set before `sendNewNumber()` in
`slewToSelection()`, `src/modules/navigator/navigator.cpp:773-774` with the series, and in `correctOffset()`,
`:889-890`), and ends that wait at the first update of the mount's `EQUATORIAL_EOD_COORD` whose state is not Busy
(`onUpdateProperty()`, `:436-446`). Since `a64ff7d8` (« navigator: detect end of goto on any non-busy state, not just
OK », in `e2f899ba..2579a243`) that is any state but Busy: before it, `property.getState() == IPS_OK` only. A mount
sends that vector on a period of its own, and the simulator, at rest on the pole before a goto, sends it `Idle`: one
it sent before it read the goto can reach the navigator after `sendNewNumber()`, and ends the wait at once — the
`Idle` that `a64ff7d8` now accepts. The window is the time from the navigator's send to the driver's reading, a
millisecond on an idle machine; a loaded one widens it (one in 24 above, not measured apart). Every goto of every
part opens it: only `slavegone` reads what the navigator does in the goto's first seconds, the other parts wait for
the goto's end whatever ends it.

**On a real machine**: the same, on any driver that sends its position at rest on a period, as the simulator does
(its copy `Idle` in trial run 6123): the navigator shoots
and solves an image taken during the slew, a centering iteration starts from a position the mount had not reached,
and a planner starts its sequence on a goto that had not ended.

**The fix** (L1.10, [the patch](10-goto-end-after-the-goto.patch)): the wait ends on a state that is no longer Busy
once the mount was seen Busy since the goto was sent (`mSlewBusySeen`), or once the mount reports the position the
goto asked for, within the centering's tolerance (a goto shorter than the driver's period may never show Busy);
Alert ends it as before (`a64ff7d8`'s point, a driver that settles its goto on `Idle`, holds). Nothing of the bench
changes but the part that proves it: no delay lengthened, no retry, `slavegone`'s expectations as they were.

**The reproduction**, the part `gotoend` ([the bench's README](../../README.md#the-navigators-goto-and-the-mounts-position-at-rest)):
the telescope's driver behind a relay of the bench (`5_App/ost/tests/stale_position.py`), which, before it hands the
driver each goto, sends indiserver again the last position the driver sent, as it was: the update that falls in the
window, put there at every goto. Trial run 6123 (commit `c71a5e1`, `OST_BENCH_ONLY`, two jobs of `bench.sh`): job
`without-l110`, L1.10's line taken out of the index and its file removed, the copy `Idle`, « Slew finished » 89 ms
after « Slewing to », 14 of the driver's Busy positions after it (`gotoend.busy_after_finished` 14, red on it alone);
job `with-l110`, the series as delivered, the copy `Idle`, the driver's 32 Busy positions all before « Slew finished »
(0), and `slavegone`, `poses` and `plandelays`, the parts that read a goto, green beside it.

**Its expectations** (`expectations.json`, `gotoend`): a part of its own, its values what the patch claims (the copy
sent, the mount seen Busy, « Slew finished » logged, no Busy position after it); no other expectation moves: L1.10
changes nothing the other parts read but a goto no longer ending before the mount's slew, which `slavegone` expected
already (`slavelost`).

## Known defects of the zone

- An indiserver adopted as an orphan (« Reusing orphaned indiserver », `startIndi()`) is watched by
  no `QProcess`: when it dies, OST does not log it. Its drivers are forgotten, on `e2f899ba`, as any
  indiserver's: by the controller's bus client, whose connection drops (`13d54d53`, with L2.9).
- `Navigator::Shoot()` runs on libindi's thread (from `onUpdateProperty()`, after a slew), and so
  does its failure path: the elements it sets are the cross-thread case of L2.5.
- O-015 (b) and (c) above, open: the planner's `stop` aborts its slaves even when it is idle; it
  requires a GPS it does not read.
