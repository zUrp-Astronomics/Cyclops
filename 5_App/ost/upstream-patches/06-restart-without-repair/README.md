# L6 — the restart without repair

**Date** : 2026-10-29
**Dernière révision** : 2026-11-29
**Statut** : actif — le lot L6 de la série d'OST : un module qui tombe ou se fige et revient ne laisse rien derrière lui ; treize patchs à ce jour
**Référencé par** : `5_App/ost/README.md`, `5_App/ost/upstream-patches/index.txt`

**Its base**: `2579a243`, OST's `main` of 2026-11-22, since #613 ([the move](../../README.md#the-move-to-2579a243)). On `2579a243`: every patch of the lot applies without change but L6.9, by 3-way (`parkmanager.json`, its mirrors retired by `b12d019b`, its keys renamed by `97602179`).

**From #545 to #612**, its base was `e2f899ba`, OST's `main` of 2026-11-11 ([that move](../../README.md#the-move-to-e2f899ba)); the lot was written and measured on `869b8783`, and its measures below say so. On `e2f899ba`: L6.1 to L6.6 and L6.9 apply without change. **L6.7, conflict resolved** (`src/controller.cpp`): the base added `Controller::rememberLastConfiguration()` (`92aba19b`, « Remember and auto-load the last used configuration ») where L6.7 adds the restart's functions; both kept, the base's first.

**At stake**: a module that falls and comes back leaves neither a blocked master, nor a lost
state, nor a leak behind it.

## What changes for the user

- **A module loaded again after its worker crashed holds its own connection to indiserver, and
  nothing of ostserver's** (L6.6). Before, any worker started by `ML` once ostserver's own
  GlobalDatastore was connected to indiserver inherited ostserver's socket to indiserver: one
  connection held by two processes (the bench counted it in each, 4 for OST instead of 3), which
  ostserver could no longer end by closing it — indiserver would have gone on writing to it as long
  as the worker lived. The restart below (L6.7) starts workers by the same path.
- **A sequence no longer waits for ever for a guider or a star detection that does not answer**
  (L6.3). In `WaitGuide` (the guider's confirmation of guiding) and `FindingStars` (the star
  detection of the frame just taken), the sequence now ends in error after a delay, with a line in
  the log that says which: « No guiding confirmed by d1-Guider within 20 s - the sequence ends in
  error », then « Sequence error - cause: GuideTimeout ».
- **A planner no longer stays on its line when a slave fails or goes silent** (L6.4). A goto of its
  navigator that ends in error, a sequence that ends in error, or a slave that has sent nothing for
  its delay — its process dead — stop the planner in error: its line says « Failed: » and why, its
  state is Error with the cause (`navigatorerror`, `sequenceerror`, `slavetimeout`), both slaves are
  asked to abort, as a stop does.
- **Parkmanager keeps its mode and its phase across a restart** (L6.9), of its worker or of
  ostserver: in Auto, the weather watch (`OpenMonitoring`) goes on after the restart, and a weather
  alert still closes; a closing under way when the module restarts is carried to its end, the
  mount parked and the dome closed. The order a restored phase sends or waits for is judged on the
  device at the module's first step: under way or done, it is waited for and never sent again (a second
  PARK aborts a parking under way, #640); lost with the process, it is sent. A new read-only property,
  `automation`, shows the mode and the phase.

- **A module whose worker falls comes back alone** (L6.7), on the profile it was running, within two
  seconds on the runner; one that falls at each start is set aside after five restarts, with a critical
  line in the log, until someone loads it again. [The policy](#the-restart-policy) is below.
- **A master knows at once that a slave it uses disappeared** (L6.1, L6.5): a sequence whose guider's
  worker falls, or whose guider is unloaded, ends in error within two seconds (« Slave d1-Guider is
  gone - the sequence ends in error », « Sequence error - cause: SlaveLost »), not at its delay; a
  planner whose navigator or sequencer goes stops in error the same way, its cause `slavelost`.
- **A master that asks something of a slave that is not there learns it** (L6.2): a name no module
  bears, a module unloaded, a worker fallen and not back. The sequence ends in error (`SlaveAbsent`),
  the planner stops in error (`slaveabsent`), on the master's own state, where it was one line in
  ostserver's log and a wait.

- **A frozen worker is seen** (L6.8): a module's worker whose event loop is held 30 s — a handler that never
  returns, a deadlock, a stopped process — is killed, with a critical line (« Module X frozen: no heartbeat
  from its worker for 30 s - killed, its end taken as a fall »), and its end is a fall: its masters end in
  error at once (L6.5), and L6.7 restarts it, with its backoff and its cap. A module alive that has gone
  silent still beats: the masters' delays (L6.3, L6.4) are what sees it.
- **What happens to a worker before its registration reaches the log** (L6.12, L6.13): its standard error
  — a library that does not load says why there — in ostserver's log under the module's name, and a worker
  that cannot start at all named by an error line, where nothing was written.

A master that ends in error **starts nothing again**: it stops and says so, even when its slave comes
back by L6.7 (#456, § 7; #493). Going on from its line is L6.10.

## Zones touched, and the risk

| Patch | Where | Risk |
|---|---|---|
| L6.6 | `src/moduleprocessproxy.cpp` and `.h` (L7's `ModuleProcessProxy`): the worker is started with a child-process modifier that marks every descriptor above stderr close-on-exec (`close_range()` where the system has it, `fcntl()` otherwise) | a descriptor a worker was meant to inherit would be lost; none is, in L7: its socket to ostserver is named, its database path and arguments are on its command line |
| L6.3 | `src/modules/sequencer/sequencer.scxml` (the transitions `GuideTimeout` and `FindStarsTimeout` to `Error`), `sequencer.cpp` and `.h` (one timer armed on entry to `WaitGuide` or `FindingStars` by `connectToState`, stopped on exit; the two causes in the list `SMErrorCause` records), `sequencer.json` (two properties) | a guider whose confirmation takes longer than the delay ends the sequence in error: the default is upstream's own bound on a recalibration; 0 restores the wait for ever |
| L6.4 | `src/modules/planner/planner.cpp` and `.h` (one timer, armed when a wait on a slave starts and again at each event of that slave; the Error signals of the navigator and the sequencer read while the planner waits for them; `failPlanner()`), `planner.json` (one property, in `slaves`) | a slave silent longer than the delay stops the planning; its default holds the navigator's plate solve, its longest silent step |
| L6.1 | `src/controller.cpp`, `broadcastIsolatedModuleRemoved()`: `otherModuleEvent` emitted after the clients' dm | nothing reads dm before L6.5 (the monitor, the other reader of every module's events, tests the event's type) |
| L6.5 | `src/modules/sequencer/sequencer.cpp` (a dm of a slave it uses, in `onOtherModuleEvent()`; the cause in `SMErrorCause`'s list), `sequencer.scxml` (`SlaveLost`, from `Active` to `Error`), `src/modules/planner/planner.cpp` (`slavelost`) | a sequence or a planning stops for a slave that left on purpose (`MK`), by design: it was using it |
| L6.2 | `libs/model/element/common.h` (the event `nt`, between `qa` and `xx`: `xx`'s number moves, which only the processes of one build exchange), `src/controller.cpp` (`answerRequestWithoutTarget()`, `onInterModuleRequest()`), `src/moduleprocessproxy.cpp` and `.h` (`isReachable()`), the sequencer (`SlaveAbsent`) and the planner (`slaveabsent`) | a running master that asks a slave not yet started ends in error, where it used to wait for its delay |
| L6.7 | `src/controller.cpp` (`restartFallenModule()`, `forgetModuleRestart()`; the handler of `crashed()`, `ML`, `MK`, `loadConf()`) and `.h`, `src/moduleprocessproxy.cpp` and `.h` (`registeredForMs()`) | a module that falls is back without a human: what it was doing is not, and a master that uses it has already ended in error (L6.5) |
| L6.9 | `src/modules/parkmanager/parkmanager.cpp` and `.h` (`saveState()` at the end of each tick and each action, `restoreState()` in `onAfterInit()`), `parkmanager.json` (the property `automation`) | a module started again resumes what it was doing, by design; a file the module cannot write is logged and the state kept in memory, as before |
| L6.8 | `src/moduleenvelope.h` and `.cpp` (`Beat`, `BEAT_PERIOD_MS`, `BEAT_DEADLINE_MS`, `VERSION` 4), `src/moduleworker.cpp` and `.h` (the beat's timer, from the connection on), `src/ostworker.cpp` (`--module-worker-beat`, required), `src/moduleprocessproxy.cpp` and `.h` (the argument, the watch from the registration, `checkBeat()`), `src/ost.cpp` (the values logged at the start) | a module whose handler holds its loop 30 s is killed and restarted: what it was doing is lost, as at a fall; a worker of version 3 is refused |
| L6.11 | `src/moduleworker.cpp` (`OST_TEST_SILENCE_ON_SIGUSR1`: a `SIGUSR1` handler, the module's events and requests no longer sent) | none: a test hook, unset outside the bench |
| L6.12 | `src/moduleprocessproxy.cpp` and `.h` (`ForwardedOutputChannel`, `readWorkerOutput()`, the signal `workerOutput`), `src/ostworker.cpp` (`qSetMessagePattern()`), `src/controller.cpp` (the signal to the log alone) | a module that writes much to its standard error fills ostserver's log; its `qDebug()` lines are filtered by the log level, as ostserver's own |
| L6.13 | `src/moduleprocessproxy.cpp` (`onProcessError()`) | none: a line where there was none |
| L6.14 | `documentation/content/dev/dev-worker/_index.<language>.md`, `documentation/content/dev/dev-module/contract.<language>.md`, five languages | none |

## Active by default, or on option

Active by default, L6.7's restart included, with no option: its values are constants of
`src/controller.cpp`, for the human to move on what the Pi shows. L6.8's heartbeat too: its period (5 s) and its
deadline (30 s) are defined once, in `src/moduleenvelope.h`, ostserver gives the period to each worker on its
command line, and logs both at its start (« Worker heartbeat »); [why these values](#the-heartbeat-a-workers-output-and-its-start). The delays of L6.3 and L6.4 are properties, saved with the profile; 0 waits for
ever, as before: `guideparameters.guidetimeout` and `parameters.findstarstimeout` (the sequencer),
`slaves.slavetimeout` (the planner).

**Their defaults**, each the longest normal operation the code or the bench shows:

| Delay | Default | Why |
|---|---|---|
| `guidetimeout` (`WaitGuide`) | 300 s | `WaitGuide` waits for a guider starting (bounded already at 120 s by `GuideStarting`'s `GuiderTimeout`, upstream's), or, after an RMS alert, for a whole recalibration: upstream bounds a recalibration at 300 s (`Recalibrating`'s `RecalTimeout`, `sequencer.scxml`). On the bench, a calibration of the guider on the simulators takes 33 s (the part `masters`, its reset then guide) |
| `findstarstimeout` (`FindingStars`) | 120 s | the star detection of one frame, SEP with the HFR on StellarSolver's thread: under a second for the simulator's 1280 × 1024 frame on the runner (the parts `seqdelays` and `masters`); a 60-megapixel frame on a Pi is some fifty times the pixels on a core several times slower, still under the minute |
| `slavetimeout` (the planner) | 900 s | the planner's waits on its navigator: its longest silent step is its plate solve, bounded at 600 s of CPU by StellarSolver's default profile, the navigator's (`solverTimeLimit`, `libs/stellarsolver/stellarsolver/parameters.h`), after its exposure; the sequencer sends its elapsed time every second while a sequence runs, and answers its duration query at once |

The bench sets shorter delays (20 s, 10 s, 20 s, `expectations.json`, `masters.bench_delays`) to
see them expire; the part `masters` reads the defaults in the dump.

## The patches

| Patch | File | Subject | Depends on |
|---|---|---|---|
| L6.1 | `01-announce-removal-to-modules.patch` | controller: tell the other modules when an isolated module disappears | L7.4 (the isolated modules' removal, in the controller) |
| L6.2 | `02-answer-request-without-target.patch` | controller: answer a module's request whose target is not there | L7.8 (the proxy as L7 leaves it), L6.4 (the planner's stop in error) |
| L6.3 | `03-sequencer-delays-on-guide-and-star-detection.patch` | sequencer: end the sequence in error when the guider or the star detection never answers | none |
| L6.4 | `04-planner-delays-and-slave-errors.patch` | planner: stop in error when a slave fails or goes silent | none |
| L6.5 | `05-masters-end-on-lost-slave.patch` | sequencer, planner: end in error when a slave they use disappears | L6.1 (the dm a module reads), L6.3 (the list of causes it adds to), L6.4 (the planner's stop in error) |
| L6.6 | `06-worker-without-inherited-descriptors.patch` | Start a module's worker without ostserver's INDI connection | L7.2 (`ModuleProcessProxy`, which starts the worker) |
| L6.7 | `07-restart-fallen-worker.patch` | controller: restart a module whose worker fell, with a backoff and a cap | L7.8 (the proxy and `crashed()` as L7 leaves them), L5.1 (the proxy's current profile), L6.6 (a worker started while ostserver holds its connection to indiserver) |
| L6.9 | `09-parkmanager-keep-mode-and-phase.patch` | parkmanager: keep the mode and the phase across a restart | none |
| L6.8 | `08-worker-heartbeat.patch` | controller, worker: kill a frozen worker, its end a fall | L5.3 (the envelope and its version), L6.7 (a fall restarted), L16.1 (the host's arguments), L17.8 (the rest's states, the socket read at the end), L17.1 (a fall under a `DU` survived), L5.4 (the host's arguments as the probe leaves them), L5.7 (the worker's connection) |
| L6.11 | `11-hook-silenced-worker.patch` | worker: a test hook that silences a module, its worker alive | L17.4 (the worker's module events, as the rest leaves them), L5.3 (the worker's sends) |
| L6.12 | `12-worker-output-in-log.patch` | controller, worker: read a worker's standard error into ostserver's log | L17.8 (the proxy's end of process), L16.1 (`ost-worker`'s `main()`) |
| L6.13 | `13-worker-not-started-logged.patch` | controller: log a worker that does not start | L17.4 (the proxy's error handler, as the wake leaves it) |
| L6.14 | `14-heartbeat-and-output-documented.patch` | documentation: a worker's heartbeat and its output | L5.11 (the envelope's page), L5.12 (the contract's page), L6.8, L6.12, L6.13 |

The identifiers are those of the study of the series (#429, § 4.3); L6.8 (the heartbeat) came with #599,
L6.11 to L6.14 beside it, placed after L5.12 in the index; L6.10 (the resumption of a sequence or a planning
at its line) comes with its ticket. L6.1, L6.5, L6.2 and
L6.7 are placed at the end of the index, in that order (#493); each applies alone on its dependencies.
L6.3, L6.4 and L6.9 were written on top of L9, against the
sequencer as L9 left it (its images moved into `IndiModule`), and placed after it in the index;
L9 is in the base on `e2f899ba` (`9d195676`). None needs a patch of the series, and each applies on the base and at every position
(`series.py prove`).

## The restart policy

The answer of this series to the question N1 of the study of the POC (§ 7.2 of its inventory: what to
do when a module's worker falls, which the POC left open). The controller restarts, hung on `crashed()`,
as the POC planned: systemd knows ostserver, not a module (A1 Q21). ostserver's own restart stays
systemd's (L4).

| | What | Why |
|---|---|---|
| **When** | any end of a worker nobody asked for: a crash, a kill, an exit, before its registration or after, exit code 0 included; and the kill of a worker frozen (L6.8) | what `crashed()` means, on purpose (O-038): a worker ends only if something went wrong. A worker that cannot load its module exits 1 before it registers: it counts |
| **On what** | the proxy's library, label and **current** profile (`ModuleProcessProxy::profile()`, L5.1), by the usual `loadModule()` | what the module was running, a `PL` included, not what the configuration says: the human's last choice is not undone by a crash |
| **The backoff** | 1 s before the first restart, each next one twice later: 1, 2, 4, 8, 16 s | 1 s: a one-off fall costs a night nothing. Doubling: a worker's start is costly on a Pi Zero (M1, M6), and a module that keeps falling must not take the others' CPU |
| **The cap** | 5 restarts in a row: its next fall sets the module aside, a line at the critical level says so (« Module X fell 6 times in a row - set aside: nothing restarts it until it is loaded again »), and no process starts for it; so 6 processes in all, in about 31 s plus their starts | a module that falls at each start has shown it in half a minute; a passing cause (a device, a file) has had that long to go. Issue #234, point c: « just disabling that one module », the others keep working |
| **What brings the count back to zero** | a worker that had been **registered for 60 s** when it falls; `ML`, a configuration's load, `MK` | 60 s is well over the longest wait (16 s) and, as far as the runner shows, a worker's whole start, its connection and its devices included (to measure on the Pi): a module that falls at each start never gets there. A module that falls every few minutes is restarted every time: it is not what the cap is for |
| **Set aside, until** | a load by hand: `ML`, or a configuration that names the module (`CL`) | issue #234 again: a human's gesture, not a timer. ostserver's restart forgets it too (Limits, below) |
| **What is not a fall** | `MK` (the proxy's `requestTerminate()`: its end is asked for; during a restart's wait, it cancels it); a configuration loaded again (`CL`: `loadConf()` only adds what is missing, it ends no worker); ostserver's stop or its death (a dead ostserver starts nothing; its workers end when their socket does; the next ostserver loads its configuration, one process each); a host `ost-worker` absent (`loadModule()` logs it and starts nothing, no loop; at a restart too, tried once, the module left absent) | a fall is what nobody asked for. None of them runs `crashed()` |

**The delay announced**: the module is back in the dump and its worker a process 1.6 to 1.8 s after a
`kill -9` on the runner (1 s of wait, then its start; trial run 4353, jobs `green`, `mut-cap`,
`mut-reset`), the bench's bound 15 s (`restart.back_within_s`); to measure on the Pi.

**The protocol between the controller and the worker does not change** with these four patches. L6.2's
new event travels in the existing message `otherModuleEvent`, which carries the event's number; L6.1's dm too.

**L6.2 does not follow the direction of upstream's issue #235** (`gitlab.ostserver.fr/ost/ostserver/-/issues/235`,
open, no comment, re-read on 2026-11-05 by the ticket's author), which discusses a small typed C++
interface per family of verbs (`IGuidable`, `IFocusable`). A C++ reference does not cross a process, and
under L7 every target is in another. The answer goes to the sender on the path it already reads, by the
target's name; it keeps the lookup by name the issue itself calls a genuine strength, and it settles the
issue's finding: the caller finds out.

## Each patch of #493: its stake, its red proof, its limits

Every red proof is trial run 4353 unless said, one job per line: the series without the patch, the part
named, and the bench checked to fail on that part's expectations and on nothing else.

| Patch | At stake | Its red proof | Its limits |
|---|---|---|---|
| **L6.1** | the modules learn a module's disappearance, as at the base, where ~Basemodule()'s dm reached them (O-035) | no module reads it but through L6.5: job `red-l61` of trial run 4356, the series without L6.1 alone, `slavegone`: every case at its delay, `GuideTimeout`, `slavetimeout` | a module told of its own `MK` receives its own dm: no module acts on its own name |
| **L6.5** | a master does not wait for a delay when the controller knows: the delays stay for a slave that goes silent and does not die | job `red-l65` of trial run 4356, the series without L6.5, `slavegone`: the sequence ends at L6.3's 20 s, `GuideTimeout`, the planner at L6.4's 20 s, `slavetimeout` | the sequencer and the planner only: parkmanager, the navigator or BlindPEC do not read dm. The sequence counts a guider as used by `useguiding`, a focus module by `autofocusonfilterchange` or an `hfrthreshold`: a sequence of darks with those on ends in error for a focus it would not have asked for. A slave frozen is killed past the heartbeat's deadline (L6.8), then seen as gone; a slave alive that goes silent is seen by the delays alone |
| **L6.2** | a request to a slave that is not there tells its sender (O-009, upstream's #235) | job `red-l62`, the series without L6.2, `slaveabsent`: every case at its delay (20.7 s `GuideTimeout`; 20.9 and 20.8 s `slavetimeout`) | only the sequencer and the planner act on it; the others keep their line in the log. Answered when the controller sees no target: a request written to a worker that dies before reading it gets no answer, L6.1's dm says it instead. A request a slave that is there does not understand is not answered. Under L7 no module but GlobalDatastore is in ostserver's process and it cannot go, so an absent target is always an isolated module's name in practice: an in-process target absent takes the same line of code and gets the same answer, an in-process sender gets it queued; neither is played by the bench, nothing in OST reaches them |
| **L6.7** | a night is no longer lost to one fall (O-023), and a module that keeps falling does not loop | job `red-l67`, the series without L6.7, `drops:worker,restart`: the inspector stays out (`drops.worker.after`: no `Inspector`, no `worker:Inspector`, 2 connections, no shot), `restart.back` not in time. And the bench bites on its values: job `mut-cap` (a cap of 50: `restart.cap`, 7 processes in the time and no line), job `mut-reset` (a reset after 600 s: `restart.count`, `[4, 3]` where the count should be back at `[1, 1]`) | what the module was doing is lost, but for what it keeps itself (L6.9): the guider is back not guiding, a master has ended (L6.5). A worker frozen is killed past the heartbeat's deadline and restarted as after a fall (L6.8). A module waiting or set aside is out of `CS`, as any fallen module before (`saveConf()` reads the modules loaded), and out of the lists a page reads. ostserver holds the count and the aside in memory: its restart gives each module a new count, so a module that takes ostserver down at each fall loops with it, at systemd's pace. `QProcess::FailedToStart` (an executable host whose exec fails) emits no `finished()`: as under L7, the proxy stays and the module neither loads nor falls; since L6.13 a line names it. A worker that dies under a client's `DU` still takes ostserver down (Known defects, below), and a module that keeps falling is more chances of it |

**O-033**, the bench's holes: `crash_logged` now asks for the critical level: job `red-l73`, the series
without L7.3, `drops:worker`: « crash_logged is False », nothing else moves. `health()` reads the workers
as processes after each drop and each remedy (`after.workers`), so that after ostserver's fall, after
`ML` and after a restart a module in the dump is also a process: without L6.7, `workers` is
`['worker:Navigator']` (job `red-l67`).

## Validation

**Done** — OST's bench (`5_App/ost/README.md`, « The masters, in their workers »), the parts
`seqdelays`, `plandelays` and `park`, each from a fresh start of OST, every module in its worker;
with the series (trial runs 3535 and 3545, job `green`: every observation as `expectations.json`
says) and without each patch (the series without its line in the index and its file: trial run 3535,
job `red-l63`; 3523, job `red-l64`; 3545, job `red-l69`; each red on its part's expectations, never on
an error of the bench, which the trial checks). Since #493 a worker killed is seen at once, so
`seqdelays` and `plandelays` froze the slave's worker (SIGSTOP) to see the delays expire; since #599 a worker
stopped is killed as frozen (L6.8), and they silence the slave instead, its worker alive (L6.11's hook, `SIGUSR1`:
its events and requests no longer relayed, its heartbeat on), and check it the same process at the master's
error (`guider_alive`, `sequencer_alive`); and `park`
no longer loads its worker again by hand; those lines are measured again in trial runs 4353 and 4356
(jobs `green`, `red-l63`, `red-l64`; the series without L6.3 or L6.4 also goes without what needs them,
L6.5, and L6.2 for L6.4):

| Part, case | With the patch | Without it |
|---|---|---|
| `seqdelays`, the guider's worker frozen in `WaitGuide` (L6.3, delay 20 s; silenced since #599) | the sequence in error 22.2 s after the freeze, `GuideTimeout`, « No guiding confirmed by d1-Guider within 20 s - the sequence ends in error » | no error 60 s after the freeze |
| `seqdelays`, `FindingStars`, the detection held (L6.3, delay 10 s) | the sequence in error 13.4 s after its start, `FindStarsTimeout`, « Star detection not ended within 10 s - the sequence ends in error » | no error 60 s after its start |
| `plandelays`, the goto of the navigator fails, the mount's driver killed before the planner starts (L6.4) | the planner in error, `navigatorerror` (« navigator d1-Navigator ended its goto in error (Solver failed) », 11.2 s after its start, run 3535; « (Device failed) », 0.2 s, run 3523: the goto fails at once or at its solve, as the driver's death falls), its line « Failed: … » | the planner on its line, 60 s later |
| `plandelays`, the sequence ends in error, a camera alert (L6.4) | the planner in error 0.1 s after the sequencer, `sequenceerror` | the planner on its line, « Shooting », 60 s later |
| `plandelays`, the sequencer's worker frozen during « Shooting » (L6.4, delay 20 s; silenced since #599) | the planner in error within its delay, `slavetimeout` (« nothing from d1-Sequencer within 20 s while waiting for the sequence »; the delay runs from the sequencer's last event) | the planner on its line, « Shooting », 63.9 s later |
| `park`, Auto, the opening done, then the worker killed, back alone by L6.7 (L6.9) | `Auto`, `OpenMonitoring` | no `automation` property; the watch is gone |
| `park`, then ostserver killed and started again (L6.9) | `Auto`, `OpenMonitoring` | the same |
| `park`, then a weather alert (L6.9) | the closing starts (« Weather degraded — triggering close sequence ») | no closing: the dome stays open, the mount tracking |
| `park`, from a start of its own: Auto, a weather alert, the worker killed once the closing has sent the mount home, back alone by L6.7 (L6.9) | `Close`, the closing resumed (« Mode Close and phase WaitingHome restored », then at its first step « Phase WaitingHome resumed at WaitingHome: TELESCOPE_HOME GO of Telescope Simulator under way, not sent again », trial run 7088) and carried to its end: the mount parked, the dome closed, then `Idle` | the module back `Idle`: the dome open, the mount tracking, no « Close sequence complete » |
| `park`, from another start of its own: the worker killed once the order to park is sent, while the mount parks (`WaitingPark` in the module's file, `TELESCOPE_PARK` busy), its first step 6.2 s later, the parking still under way (L6.9, #640) | « Phase WaitingPark resumed at WaitingPark: TELESCOPE_PARK PARK of Telescope Simulator under way, not sent again », the closing carried to its end: the mount parked, the dome closed, then `Idle` (trial run 7088, job `green`) | the waiting phase resumed at its order, as L6.9 first did (`main` at `5ef880b`): « Parking mount » again, the second PARK aborts the parking: the dome open, the mount unparked, `Close` and `WaitingPark` for ever, `park.parking_closed` red (trial run 7088, job `red-resend`; the state of `main`'s red run 6892); without L6.9, the module back `Idle` |

`plandelays`, with and without L6.4: trial runs 3535 (job `green`) and 3523 (jobs `green` and
`red-l64`); the same in run 3495, the first measure; the worker frozen, trial run 4353.

**The disappearances and the restart** (#493), the parts `slavegone`, `slaveabsent`, `restart` and the
drop `worker`, the series whole (trial runs 4351 and 4353, job `green`, 4356 for `slavegone` and `park`; the
whole bench and every `CI / *` job green on 9118b17, run 4362; every observation as `expectations.json` says) and without each patch (the jobs of the table above). A
time here is an upper bound: the bench reads after 1.5 s of reading the client's events, then in a dump
every second.

| Case | With the patches | Without the patch |
|---|---|---|
| `slavegone`, a sequence in `WaitGuide`, the guider's worker killed (L6.1, L6.5) | 1.6 s, `SlaveLost`, state 3, « Slave d1-Guider is gone - the sequence ends in error » | 20.3 s, `GuideTimeout` |
| `slavegone`, a sequence in `WaitGuide`, the guider unloaded by `MK` (L6.1, L6.5) | 2.1 s, `SlaveLost`, state 3 | 19.7 s, `GuideTimeout` |
| `slavegone`, a planner during its goto, the navigator's worker killed (L6.1, L6.5) | 1.6 s, `slavelost`, its line « Failed: slave d1-Navigator is gone » | 28.2 s, `slavetimeout` (the delay runs from the slave's last event; L6.7's new worker probably arms it again, not read) |
| `slavegone`, a planner during « Shooting », the sequencer's worker killed (L6.1, L6.5) | 1.6 s, `slavelost`, its line « Failed: slave d1-Sequencer is gone » | 22.0 s, `slavetimeout` |
| `slavegone`, then a new sequence, on the same start, with a `PL`, its guider just fallen | it runs to « Sequence completed » | the same |
| `slaveabsent`, a sequence whose guider no module names (L6.2) | 1.1 s, `SlaveAbsent`, state 3, « No module NoSuchModule to take … » | 20.7 s, `GuideTimeout` |
| `slaveabsent`, a planner whose sequencer, then navigator, no module names (L6.2) | under 1 s, `slaveabsent`, its line « Failed: no module NoSuchModule to take QY », then « … DP » (the verb of the request) | 20.9 and 20.8 s, `slavetimeout` |
| `slaveabsent`, a sequence whose guider fell and whose new worker has not registered, held by the bench's host (L6.2) | 1.1 s, `SlaveAbsent`; the guider back once released | 20.9 s, `GuideTimeout` |
| `drops.worker`, the inspector's worker killed (L6.7) | a new `worker:Inspector` 2 s later; 15 s later in the dump, 3 connections, goto and shot; `MK` then `ML`: the same | no `Inspector`, no `worker:Inspector`, 2 connections, no shot |
| `restart`, a `PL` of `other`, then killed (L6.7) | back in 1.6–1.8 s, one process more, `--module-worker-profile=other`, its exposure 2.5, 1 connection of its own, 3 for OST, a shot | not back in 15 s, no process started |
| `restart`, killed again at once, then after 62 s of a worker (L6.7) | restarts `[delay, rank]`: `[1, 1]`, `[2, 2]`, then `[1, 1]` | — |
| `restart`, the cap, the inspector killed each time it registers and a module without a library, together (L6.7) | 6 processes each, delays 1, 2, 4, 8, 16 s, a critical line each, none in the 36 s after; the inspector's `ML`: back, one process, a shot | — |
| `restart`, what is not a fall (L6.7) | `MK`: no process in 4 s. `CL bench`: the navigator unloaded comes back, one process, the inspector's pid unchanged. `MK` during a 2 s wait: « its restart is cancelled », no process. The host gone when a restart is due: logged once, no process. ostserver stopped (SIGTERM): no process, no worker left; started again: one process each | — |

How the bench counts: the part's worker's host is a script of the bench's beside a copy of ostserver
(`counted_host()`), which writes the module's name in a file at each start and then becomes the real
host, its name kept: a process that lives some milliseconds is counted all the same, which a read of
`/proc` would miss. A module that falls before its registration is a library that does not exist
(`ML nolibrary NoLibrary bench`), OST's own path; after it, the bench kills the inspector's worker at
each registration, as the client reads its `aa`.

**Where the bench stands in for what the simulators cannot give**, said so in the part's code:

- **The navigator's goto never ends Ok on the bench** — its plate solve fails, the bench has no
  index files — so the planner never reaches « Shooting » through it. For the two cases of the
  sequence, the planner's navigator is the inspector (`slaves.navigatormodule`): the planner sends
  it its target and its goto, which the inspector refuses (it has neither), and the bench's shot of
  the inspector ends Ok/« ready », which is all the planner waits for. The planner's wait on the
  sequence is then the real one.
- **A star detection that never answers** is made: every thread the sequencer's worker starts once
  the sequence is started is held stopped by the bench (ptrace, `PTRACE_O_TRACECLONE`), its main
  thread running on; the first such thread is StellarSolver's extraction. StellarSolver itself always
  answers (`ready()` on every path of `StellarSolver::start()` and `processFinished()`): what this
  stands for is a detection whose thread hangs. On `2579a243` (#613) the detection is no thread of the
  worker's but its solver's process, `ostsolverhost` (OST's `7ad7b478`, the sequencer migrated by
  `40d2cb1d`): the bench gives the worker's directory an `ostsolverhost` that reads the requests and answers
  none, and L6.3's delay ends the sequence in error as before (`seqdelays.findingstars`, trial run 5929).
- **Parkmanager steps once a minute** (its timer, 60 s): the part `park` runs OST's processes on a
  clock ten times faster (libfaketime, `FAKETIME_ONLY_CMDS=ostserver`), the simulators on the real
  one.

**To do**: on the Pi, the delay of a restart, and the 60 s against what a worker's start takes there;
nothing else specific.

## The heartbeat, a worker's output and its start

#599: L6.8, L6.11 to L6.14. **At stake**: a module alive but blocked no longer costs a night (a frozen worker
was seen by nothing but a master's delay, and only the sequencer and the planner have one), and what happens to a
worker before its registration is in the log (O-060, O-061 of the workshop's register).

**Who beats, who listens** (L6.8). The worker beats, ostserver listens: a registered worker sends `beat`
(`{"cmd": "beat"}`) every period, from its event loop — the one its module's handlers run in, so that a handler
that holds that loop holds the beat too (a timer of its own thread would beat on under a module blocked). The
proxy watches from the worker's registration on: every period it reads first what the worker wrote and ostserver
has not read yet (ostserver's own loop held is no freeze of the worker), then a worker silent for the deadline is
logged at the critical level and killed; its end is a fall, `crashed()`, and the rest is L6.5 and L6.7, unchanged.
Not a request answered by the worker: nothing is written to a worker's socket for the heartbeat, so what a worker
has unread in it stays what the bench reads there (the part `ondemand`, 10a, counts the bytes of the `rest`
waiting in it).

**One source** (Nav2's lesson: a delay written in hard on one side restarted for nothing). `BEAT_PERIOD_MS` and
`BEAT_DEADLINE_MS` are defined once, in `src/moduleenvelope.h`. ostserver gives the period to each worker on its
command line (`--module-worker-beat`), which `ost-worker` requires: the worker holds no value of its own. ostserver
logs both at its start (« Worker heartbeat =every 5000 ms, a worker silent for 30000 ms killed »), and the part
`heartbeat` reads them there instead of writing them.

**The values**: a beat every 5 s, a deadline of 30 s. 30 s is well above what a handler holds a worker's loop for
on the runner (a pose costs the inspector's worker under 0.1 s of CPU, M7; the part `ondemand` stops a worker
13 s at most, and it must live), and well below the shortest delay a master gives a slave by default (the
sequencer's star detection, 120 s; its guider 300 s, the planner 900 s): a frozen slave is restarted before its
master gives up. 5 s, six beats a deadline: a beat or two late under load is no kill. **Whether 30 s suits a Pi
Zero 2 W is measured on a real machine** (linbench, then the validation A5), not in CI: a handler that holds its
loop longer there (a frame decoded, a solve in the loop) would be killed, and the deadline would then go above
it, the module unchanged.

**What is never watched**: a module at rest (no process, L17), a worker refused (L5.3), one asked to end (`MK`,
ostserver's stop), one that accepted to rest and is ending, a worker not registered yet (its start: at a wake,
`WAKE_BOUND_MS`, 30 s, bounds it; at a first start nothing does), a probe (bounded at 30 s by its own wait, L5.4).
The envelope's version goes to 4: a worker of version 3 is refused before it would be watched, and a worker of
version 4 started without `--module-worker-beat` exits at once, saying why (L6.12 brings that line to the log).

**The masters' delays stay** (L6.3, L6.4): they see a slave alive that has gone silent, which beats. The bench
showed them by stopping the slave's worker; with L6.8 a stopped worker is killed, so L6.11's test hook silences it
instead: `OST_TEST_SILENCE_ON_SIGUSR1` set (by the bench, for that module's worker only, `counted_host()`'s
`env-<module>`), `SIGUSR1` makes the worker relay nothing more of its module's events and requests, while it
beats and answers a `DU`. The module runs as it would: only its words are kept from the others.

**The worker's output** (L6.12, O-060). L7's comment said a worker's output « shows up interleaved in ostserver's
own log/journal »: it did not, `QProcess`'s default mode buffers a child's channels and nobody read them. Its
standard error is now read line by line into ostserver's log, under the module's name, from its start to its
end; `ost-worker` writes Qt's messages as `<type> <message>` (`qSetMessagePattern()`) so that the type gives the
level (`critical` an error, `fatal` critical), any other line a warning; to the log only, not to the pages, whose
flow of messages is unchanged (the part `envelope`'s client flow). Its standard output goes to ostserver's own.
**A worker that does not start** (L6.13, O-061): an exec that fails emits `FailedToStart` and no end; an error
line now names the module, the host and the cause; at a first start, once the event loop turns, since Qt may
report it from `start()` itself, before the controller has connected to the proxy.

**The proof**: trial run 5607 (job `green`), the series whole, the parts `heartbeat`, `workerlog`, `seqdelays`,
`plandelays`, `restart`, `envelope` and `ondemand` as `expectations.json` says: the period 5 s and the deadline
30 s read in the log; the inspector stopped 15 s then sent on, the same process, its order taken; the guider
stopped, killed, `[1, 1]`, back, the sequence in error 25.8 s after the stop, `SlaveLost`; the inspector's six
faults, restarts `[1, 1]` to `[16, 5]`, 3 critical lines, set aside, 5 processes; `d1-Focus` at rest 60 s, no
process, woken; the silenced guider's sequence in error 20.9 s after the silence, `GuideTimeout`, its worker the
same; the planner `slavetimeout` on its silenced sequencer, the same. The part `heartbeat` took 5 min 30 s on the
runner. Each red proof is trial run 5611, one job per line, the series without the patch (and L6.14, which needs
it), the part named alone, each checked to fail on that part's expectations (`trial-599-red.sh`, in the history of
#599):

| Patch | At stake | Its red proof | Its limits |
|---|---|---|---|
| **L6.8** | a frozen worker killed, restarted, its masters told | job `red-l68`, the series without L6.8 and L6.14, `heartbeat`: `values_logged` false; `slave`: the guider not killed, no critical line, no restart, the sequence still waiting; `count`: the first stop never ends the worker (`faults` `[]`) | a module alive that has gone silent, and a loop held less than 30 s, are not seen; what the module was doing is lost, as at a fall; 30 s unmeasured on the Pi |
| **L6.11** | the masters' delays proved on a slave alive | job `red-l611`, the series without L6.11, `seqdelays,plandelays`: `SIGUSR1` ends the slave's worker, the masters end on its disappearance (`SlaveLost`, `slavelost`), not on their delay, `guider_alive` and `sequencer_alive` false | a test hook: unset, `SIGUSR1` ends a worker as any process |
| **L6.12** | a worker's standard error in the log (O-060) | job `red-l612`, the series without L6.12 and L6.14, `workerlog`: no « failed to load library » line (`output.logged` false), the fall alone | a module that writes much to its standard error fills the log (its `qDebug()` filtered by the log level, as ostserver's own); a multi-line message's next lines are warnings |
| **L6.13** | a worker that does not start named in the log (O-061) | job `red-l613`, the series without L6.13 and L6.14, `workerlog`: no line names Navigator nor Inspector (`not_started.logged`) | the module stays unloaded and is not restarted, as before |
| **L6.14** | the envelope's page and the contract's say it, five languages | job `red-l614`, the series without L6.14 (`bench.sh source`): `tests/envelope_doc.py` fails, `beat` and `--module-worker-beat` not named on the envelope's page in any of the five languages | — |

## O-019: the chains between modules, under L7

On the base, a request from one module to another was delivered by a direct call, in the sender's
stack (`src/controller.cpp:1639-1640`); under L7 it goes through the slave's worker's socket. The
study of the series (line D1 of its § 3) names five sites whose chain relies on that order; the
lines below are the base's. **The four live ones held under L7**, each played on the bench's part
`masters` with its slave in its own worker and judged by a value (trial runs 3502 and 3523, job
`green`; the values in `expectations.json`, `masters`; the detail of each case in
[the bench's README](../../README.md), « The masters, in their workers »):

| Site (base) | The chain | What shows it held, in the part `masters` |
|---|---|---|
| `planner.cpp:501-512`, `proceedToSlew()` | the navigator's target and name, the sequencer's profile and object, then the navigator's `gototarget` | the navigator slews to the name set before the goto, with the line's target; the sequencer has the line's object and its profile loaded |
| `sequencer.cpp:474-487`, `SMFocusing()` | the focus profile loaded on the focus module, then `autofocus` | « Profile LRGB loaded » before « Start focus »; the focus module's exposure 0.5, its profile's, not 2 |
| `sequencer.cpp:504-511`, `SMGuideStarting()` | the guide profile loaded on the guider, then `guide` | « Profile guide-1s loaded » before « Starting guiding »; the guider's exposure 1, not 3 |
| `sequencer.cpp:735-736`, `onOtherModuleEvent()` | after an RMS alert, the guider's abort confirmed in `WaitGuide`: `resetcalibration`, then `guide` | « Resetting calibration data » before « Starting guiding »; the calibration done again, `calPulseRA` computed again |

No patch follows from them: the order of a sender's requests reaches the slave's worker as sent.

**The fifth site, `sequencer.cpp:530-531`, `SMRecalibrating()` (`resetcalibration` then `guide`), is
dead**: nothing submits `DoRecal`, the event that leads to it, as the code says itself
(`sequencer.cpp:731-733`, above the reset in `onOtherModuleEvent()`). It is not played; the chain
`resetcalibration` then `guide` is played through `735-736` only.

## Known defects of the zone

- ostserver starts other processes than its workers (indiserver at `YA`, `pgrep`, `mkfifo`) without
  closing its descriptors either: an indiserver started while ostserver holds a connection to another
  INDI server would inherit it. Not measured.
- **Once the guider's worker has been killed and loaded again, the sequencer's worker no longer
  takes the client's commands** (L7 or the sequencer, found by #456, not diagnosed): on `masters`,
  the guider's worker killed in `WaitGuide`, then `ML guider d1-Guider guide-3s`, then the
  sequencer's `abortsequence` and a `PL` of one of its profiles: neither was applied within 20 s —
  no « Profile … loaded » in its log, the profile's values not in the dump —, while its timers ran
  on (without L6.3, its `GuiderTimeout` ended the sequence 120 s after its start, the abort sent
  before it ignored). Measured in trial runs 3512 and 3523 (jobs `green` and `red-l63`). The bench
  plays each case of `seqdelays` on a start of its own. **No longer reached by a fall, not diagnosed**:
  with L6.5 a sequence does not stay in `WaitGuide` once its guider's worker falls, and the part
  `slavegone` plays a `PL` and a whole new sequence right after, which work (`then_a_sequence`, trial
  run 4353; without L6.5 too, once `GuideTimeout` has ended it: job `red-l65`). What it played, a `PL`
  and an abort while the sequence still waits, is not played again.
- **A worker that dies while a `DU` waits for the workers' dumps takes ostserver down** (L7, found
  by #456, not in this lot): `Controller`'s dump iterates over `mIsolatedModules` and waits for each
  worker's dump in a nested event loop (`ModuleProcessProxy::requestFreshDump()`); a worker's death
  in that loop delivers `crashed()`, whose handler takes the module out of `mIsolatedModules` under
  the iteration. Measured (trial run 3502, a probe not kept): `kill -9` of `worker:d1-Inspector`, then
  of `worker:d1-Guider`, 2 ms after a client's `DU`: ostserver gone both times; the same kill out of
  a `DU`: ostserver lives. The bench's parts kill a worker out of any `DU` (`kill_out_of_du()`). The
  reentrance O-022 named, a defect for L7's review or a patch of its own. **L6.7 does not fix it, and
  makes it matter more**: a night without anyone watching is what the restart is for, and a page's `DU`
  at a worker's fall ends everything, until systemd (L4) starts ostserver again. A restart's own load
  under a `DU` only adds to the map, which that iteration should survive (a `QMap` keeps its nodes on an insertion: reasoned, not measured).
- **Parkmanager's closing is slow** (not changed here): its state machine steps once a minute (its
  timer, `parkmanager.cpp`, 60 000 ms, where its own comment says « driven by the 2s timer »): a
  closing on a weather alert takes some eight minutes from the alert, the mount homed, parked, then
  the dome closed, a step a minute.
- **The resumption of each phase that waits, and what the bench proves of it** (L6.9, #640). At the
  restored module's first step, its order is read on the device: its switch on and its property busy
  (under way), ok or idle (done), it is waited for, never sent again; otherwise (the switch off, the
  property in alert), it is sent; a property not read yet is judged at a next step. `WaitingPark` (and
  `ParkingMount`), `TELESCOPE_PARK` `PARK`: proved under way by `park-parking` (above, trial run 7088).
  `WaitingHome` (and `GoingHome`), `TELESCOPE_HOME` `GO`: proved under way by `park-closing` (the same
  run); a homing ended before the first step shows its switch reset (the simulator's `HomeSP.reset()`),
  so `GO` is sent again and the mount, at home, is homed again: harmless, not played. `WaitingDomeOpen`
  (`DOME_SHUTTER` `SHUTTER_OPEN`), `WaitingUnpark` (`TELESCOPE_PARK` `UNPARK`) and `WaitingDomeClose`
  (`DOME_SHUTTER` `SHUTTER_CLOSE`): the same rule, **not proved by the bench**, which kills no worker
  in them. A restored phase whose device never defines its property waits for it, where it sent an order
  to no one before.
- **A closing on a weather alert ends Auto**, without a restart too: `OpenMonitoring` sets the mode
  to `Close` (`parkmanager.cpp`), and the end of the closing to `Idle` (`goIdle()`, the bench reads
  `Idle`): the automation does not open again by itself when the weather clears. Upstream's behaviour, which asks for a decision (open again alone or not),
  not taken here (#456, § 5); L6.9 keeps it as it is.
- **`WaitGuide` entered from `GuideGate` has two delays**: `GuideStarting`'s `GuiderTimeout` (120 s,
  upstream's) and L6.3's; the shorter ends it. A guider's first calibration longer than 120 s ends
  a sequence there, as before L6.3.
