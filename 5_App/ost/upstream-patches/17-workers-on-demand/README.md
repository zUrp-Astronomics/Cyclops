# L17 — the workers on demand

**Date** : 2026-11-09
**Dernière révision** : 2026-11-23
**Statut** : actif — le lot L17 de la série d'OST : un module marqué « à la demande » n'a pas de processus au repos ; huit patchs
**Référencé par** : `5_App/ost/README.md`, `5_App/ost/upstream-patches/index.txt`

**Its base**: `2579a243`, OST's `main` of 2026-11-22, since #613 ([the move](../../README.md#the-move-to-2579a243)). On `2579a243`: L17.1, L17.2, L17.5, L17.6 and L17.8 apply without change, L17.7 by 3-way (`focus.cpp`). **L17.3, extended**: the module the base added, dofassistant (`71099784`), says when it works by `setStateEvent()`; it declares that it reports its state. **L17.4, conflict resolved**: `newProperty()` beside the base's connection on `CONNECTION` (`2e1736d0`), `indimodule.h` beside the private block of the base's solver process (`7ad7b478`).

**From #545 to #612**, its base was `e2f899ba`, OST's `main` of 2026-11-11 ([that move](../../README.md#the-move-to-e2f899ba)); the lot was written and measured on `869b8783`, and its measures below say so. On `e2f899ba`: L17.1, L17.5, L17.6 and L17.7 apply without change, L17.4 by 3-way. **L17.2, conflict resolved** (`libs/dbmanager.h`): the base declares `deleteDbConfiguration()` (`f39eca5f`, the configurations deleted, `CD`) where L17.2 declares `getDbOnDemandModules()`; both kept. **L17.3, reduced**: its line in `src/modules/blindpec/blindpec.cpp` is gone with the file (`25ad450c`).

**At stake**: on the Pi Zero 2 W each worker at rest costs 8.6 to 14.4 MB of PSS for nothing (M6, the
synthesis's L17). A configuration that does not name a module already does not pay for it: the gain
is for a service used only from time to time, the autofocus between two series of poses. Measured here on the
runner, x86, after L16: the [M6 figures](#the-measure) below, whatever they are.

## What changes for the user

A module **marked on demand** by its configuration, or by the `ML` that loads it, has no process when
it does nothing, and comes back by itself when a master or a page gives it an order.

- **No process at rest**: its worker and its connection to indiserver are gone; `ostserver` keeps for it
  only a small object (its names, its current profile, its last dump).
- **Still visible at rest**: it stays in a `DU`'s dump with its last values, in `loadedModules-*` and
  `loadedFamilies-*`; a page gets no `dm`, a master no error; a sequence or a planner in progress does not
  end in error (`SlaveLost` of L6.5); a `ML` of the same name is refused.
- **A DU wakes nothing**, and a page reloading its view starts no process.
- **It comes back on an order**: a sequence's autofocus on a focus at rest brings it back, receives
  its orders in order (the profile, then `autofocus`), completes its autofocus, the sequence goes on.
  A page's order (a value, an action) is executed once it is back.
- **A job is never cut**: a module rests only when it says it does nothing (below). A pose longer than the
  delay, an autofocus: the same worker, to its end.
- **A value posed and not saved survives** (L17.5), the device settings of the others are not reloaded
  (L17.6), and a worker that does not come back answers (below).
- **A rest is never taken for a fall** (L17.8), however loaded the machine: no `dm`, no restart, no fall
  counted against the module's cap of restarts, its values posed kept. Before L17.8, on a loaded machine, a
  rest could end as « crashed (isolated worker process, exit code 0) »; a night of autofocus between poses
  could leave the focus module set aside at its cap of restarts without its ever having fallen.
- **`MK` at rest** removes the module and announces its `dm` without starting anything, and nothing
  brings it back.

A module with no mark runs as before: nothing changes without one, and a base created before this
lot loads and marks nothing.

## The mark and its use

Marked at load: the optional key `ondemand` of `ML` (`{"ML": {"lib": ..., "label": ..., "profile": ...,
"ondemand": true}}`), the one change to what the pages send (Q11 and the synthesis' L15 are left alone);
no front screen sets it in this lot. Saved with the configuration (`CS`), in the table
`CONFIGURATIONS_ONDEMAND` (configuration, module label), created by ostserver the first time it reads or
writes it: `db.sql` plays whole only at the creation of a base (since #257, L22.1 on `869b8783`, in the base on `e2f899ba`, its `CREATE TABLE IF NOT
EXISTS` statements also on an existing base, never its rows), and its positional four-value `INSERT`s, as
the bench's, must go on working. `CL` brings the mark back; a module restarted by L6.7 keeps it.
`availableconfs` does not carry it to the pages.

Why per module and absent by default: a module at rest loses its results (below); not an imposition.

Two families never rest, and say so in the log when they are marked (« Module … is marked on demand but
will not rest: it listens to the other modules » or « … it does not say when it works (no
setStateEvent) »):

- those that listen to the others (the sequencer, the planner, the monitor): an absent module would
  miss those events, which are not replayed;
- those that do not say their state (dummy, indipanel, meteo, parkmanager, stacker): parkmanager
  watches the weather, stopping it would be dangerous.

## The delay

`ostserver --restdelay=<seconds>`, 60 by default: the module rests after having done nothing for this
long. The bench uses 5 s (the delay matters only by being passed).

## What counts as doing nothing

A module rests only if the module says, in its state (`Basemodule::isBusy()`), that it works no more: its
`signals.state`, as `setStateEvent()` left it, is neither `Busy` nor `Error`. It is the worker that decides,
at the moment the controller asks, with `afterMs` of the rest delay: it refuses if its module is working or
has received an order or changed its state within the delay, and says when to ask again. The controller's
timer restarts at each order it sends, and only starts for a marked module that can rest. A rest asked of a
module that answers it is an `accepted` with its last dump, and it exits; a `refused` goes on, a pending
order is delivered, and the same again later.

Choosing `Error` as « not idle » errs on the safe side: a module left in error (a guider, for
example) can stay awake until its next order, but nothing is lost.

## The return, and when it can execute an order

Two things before a worker takes an order: **its registration**, and **its INDI devices**: a focus just
registered does not yet have its camera. The worker, resumed by the controller (`--module-worker-resume`),
says `ready` when `readyForOrders()` holds (`IndiModule`: its INDI connection up, every device connected
and described, no new property for 300 ms, at most 10 s; a module without devices at once), and only
then the proxy delivers the orders it held, in the order they came. On the runner, in the part and in M6 (trial runs 4621 and 4630): 36 to 92 ms from the order to the registration, 0.42 to 0.52 s to the order delivered.

- A DU reads the last dump while no worker can answer (`ModuleProcessProxy::requestFreshDump()`): the
  comment of `controller.cpp`, which rejects a cached dump because it goes stale, does not apply
  here: nothing changes it while no process runs. Asked in the moment a worker has been asked to rest
  and has not answered, a DU waits up to 1 s for that answer and its dump, and without one leaves the
  module out of that DU (the worker frozen, the bench's case): never a `null`, as a module still
  starting is left out.
- An `abort` at rest (the sequencer sends `abortfocus` to its two slaves at each stop) or a `DP` is
  dropped without waking: nothing runs.
- A worker that does not come back (no host, a fall before registering, set aside by L6.7, the
  bound `WAKE_BOUND_MS` of 30 s) answers what waited: a master receives `nt` (L6.2) and ends in error
  as for any absent module, a page's order leaves an error line in the log. Nothing waits for ever.
  **What says it**: on a fall, the controller broadcasts the `dm` first and answers `nt` right after; a
  master listening to the module (the sequencer's L6.5) has often already ended on the `dm`, its
  `No module … to take` line comes or not by a matter of a few milliseconds, so the bench does not
  read `nt` on the fall's path. It reads it on the paths where it arrives first: an `MK` during the wake
  (`mk_while_waking`: answered before the `dm`) and a module set aside (`set_aside_answers`: gone, no
  `dm` to come). Red on them without the branch that answers (below).
- A rest is no fall: it neither advances L6.7's count nor shows as one; a worker that reached rest ends its
  count of falls in a row. A woken worker that falls is a fall: L6.1, L6.5, L6.7 apply.
- A rest accepted is a rest whatever order its answer and its process's end reach ostserver in (L17.8,
  [below](#a-rest-accepted-is-never-a-fall-l178)); a worker that ends during its stop without having accepted
  (or after refusing) is a fall.

## What survives a rest

**Survives**: the current profile and the values posed and not saved (L17.5): at the rest, the worker gives
the controller its profile's values (`pr`, `saveProfile()`'s own form) and those of the properties the pages
write and no profile keeps (its list of searches and the like, the grids aside), and whether the profile
was changed; a temporary file gives them to the returning worker
(`--module-worker-restore`) before its connection to the controller, so its first dump already shows them.

**Does not survive**: the module's results, the last curve and last image, as in a restart of L6.7; the
values of the writable grids that no profile keeps (the navigator's search results, for instance).

## The solver's process at a rest, a fall, a kill (on `2579a243`)

Since the move to `2579a243` (#613), a module's star extraction and plate solving run in a process of its
worker's, `ostsolverhost`: `findStars()` and `solveField()` (`libs/indimodule.cpp:2096`, `:2199` of the
series applied) start it from the worker's directory (`:2025`), write the frame to
`/dev/shm/ostsolver-<module>-<worker's pid>.raw` (`:2033`), send it one request on its stdin and wait for its
answer, at most `kParentSolverTimeoutMs`, 35 s (`libs/solverhostprotocol.h:37-38`, armed at
`libs/indimodule.cpp:2195` and `:2268`). The answer read, or that bound past (`onSolverTimeout()`, `:2272`),
`releaseSolver()` kills it (`:2189`, `:2262`, `:2282`): it lives only for one call. The child reads its
requests in a loop that ends at the end of its stdin (`libs/solverhost.cpp:294`, its `return 0` `:327`), each
job bounded by its own timer (20 s for an extraction, 30 s for a solving, `libs/solverhost.cpp:99`, `:178`).
Read in the code, not measured; nothing of this lot changes it.

- **A rest** (L17.4): the worker accepts it only when its module is neither `Busy` nor in `Error` and has
  received no order and changed no `signals` for the delay (`src/moduleworker.cpp:269`, `:333`, `:347`),
  60 s by default (`--restdelay`, `src/ost.cpp:69`), longer than a call's 35 s: a call an order or a state
  change started has then ended, and its child with it. A call the module started on its own, under a delay
  shorter than 35 s, meets the rest: the worker ends at once (`QCoreApplication::quit()`,
  `src/moduleworker.cpp:296`), its module not destroyed, so its `QProcess` kills nothing; the child, its stdin
  closed with the worker's end, finishes its job under its own timer, writes its answer to nobody, and ends at
  its next read (`libs/solverhost.cpp:294`). The call's result is lost, as the module's results are; the
  returning worker starts no solver until its module calls `findStars()` or `solveField()` again. The frame
  written to `/dev/shm` for that call stays, under the former worker's pid.
- **A fall** (L6.7, a crash, a `kill -9`): the same, but at any moment, a call under way or not: the worker's
  end closes the child's stdin, the child ends after its job; the restarted worker has no solver and no
  pending call. The frame of a call under way stays in `/dev/shm`.
- **A kill by the heartbeat** (L6.8): the proxy kills the worker alone (`QProcess::kill()`,
  `src/moduleprocessproxy.cpp:380`), not its process group, and its end is a fall: the child ends as above. A
  call under way does not stop the worker's heartbeat: `findStars()` and `solveField()` wait for the answer in
  the event loop (`onSolverProcessOutput()`), not in a loop of their own, but for the child's start
  (`waitForStarted()`, at most 5 s).

## The return and the devices of the others

A worker back from rest skips `loadDevicesConfs()` (L17.6): a device already connected keeps what others have
set on it since. A device absent or disconnected reconnects as before; a first start and a restart of L6.7 are
unchanged.

**What the bench found, and why the proof is what it is.** On today's OST the reload the brief feared reaches no device:
`OnStartupConnectDevices()` calls `connectAllDevices()` then, at once, `loadDevicesConfs()`. Run without L17.6 and traced
(`strace` of the woken worker, trial run 4696): its 752 writes hold no `CONFIG_PROCESS` at all, although it logs « Loading
device conf » for each device. Each device's `CONNECTION` was just sent (`connectAllDevices()`), `loadDevicesConfs()` then skips
it behind `isConnected()`. That the skip is the only reason is shown by the mutant below: the same reload played one second
later, once the connections are back, does overwrite the value. `CONFIG_LOAD` of the bench's control restores the camera, so
the file and the driver are fine: the reload never left the worker.

So L17.6 changes nothing observable today, and L17.6 is written against the day that order changes (or that a device takes longer
to answer its `CONNECTION`): there the wake would overwrite, at each autofocus, the settings of cameras and mounts others use
(the profiles `Focus` and `Inspector` of `db.sql` have `confsatstart` true). The proof by the value is therefore a mutant
that makes the reload reach the devices: `QTimer::singleShot(1000, …)` around `loadDevicesConfs()` (trial run 4697). Without
L17.6, job `red-l176-value`: the camera's value set during the rest is overwritten (`value_after_wake` false). With L17.6, job
`green-l176-delayed`: intact. `wake_reloaded_confs` of the part reads, on the log, that no reload is asked at a wake: it
counts the line `loadDevicesConfs()` writes for each device, as the log file has it (`[d1-Inspector] loadDevicesConfs - Loading
device conf for <device>`). Without L17.6 and without the mutant (trial run 4782, job `red-l176-log`) the part fails on it:
`wake_reloaded_confs` true, the log holding `[INFO] [d1-Focus] loadDevicesConfs - Loading device conf for Telescope Simulator`
and the like, while `value_after_wake` stays true, as said above; with L17.6 (job `green` of the same run) it is false.

## The patches

| | Subject | Proved by |
|---|---|---|
| L17.1 | `controller`, the worker's fall during a DU: the dump iterates over a copy of the names, and its wait survives its proxy being deleted (the defect of [L6's README](../06-restart-without-repair/README.md) « A worker that dies while a DU waits ») | `ondemand.du_during_fall`, red without it |
| L17.2 | the mark in the configuration | `ondemand.mark`, `no_mark` |
| L17.3 | the modules say whether they report their state; the log says why a marked module cannot rest | `ondemand.will_not_rest` |
| L17.4 | the rest and the wake (the proxy's state, the worker's `rest`/`ready`, the wake-up failures, `MK` at rest) | `ondemand.rest`, `visible`, `page_order`, `master_order`, `rest_during_sequence`, `long_work`, `mk_at_rest`, `waking_race`, `stopping_before_answer`, `stopping_after_answer`, `host_gone`, `fall_before_registration`, `wake_bound`, `mk_while_waking`, `set_aside_answers`, `falls` |
| L17.5 | the values posed survive | `ondemand.values` |
| L17.6 | no reload of the device configurations on return | `ondemand.device_values` |
| L17.7 | a focus aborted says it no longer works (optional in the brief; without it an aborted focus stays awake) | `ondemand.abort_rests` |
| L17.8 | a rest accepted never read as a fall: the worker's answer written whole before it ends, read by the proxy at the process's end when the end came first (#593; after L5.3, whose envelope it reads) | `ondemand.rests_read_as_falls` (#595): slowed, 0 with it, 1 to 11 per pass without it, red without it since the count is judged ([below](#a-rest-accepted-is-never-a-fall-l178)) |

Protocol between the controller and the worker (L7's), new in this lot: `{"cmd":"rest","afterMs":N}` and its
`restAnswer` (`accepted`, `retryMs`, `dump`, `restore`), `{"cmd":"ready"}`, the registration's `reports`; the
worker's arguments `--module-worker-resume` and `--module-worker-restore`.

## Validation

The bench's part `ondemand` (`--only ondemand`), on OST's `masters` configuration, its focus and
inspector loaded again with the mark, with a delay of 5 s and a worker's host of the bench's that counts
the processes (`counted_host()`). Each observation is a value read on the processes, indiserver's clients, the dump, the
log, the database: the expectations are in `expectations.json`, `ondemand`. A module said gone from a dump
(`mk_at_rest.gone_from_the_dump`, `host_gone.focus_removed`) is read on a dump that came: a DU without an answer is no
module removed, and makes them false.

| Criterion of #497 | Proved by (`ondemand.*`) |
|---|---|
| 1. nothing changes without a mark; an old base | `no_mark` (and every other part of the bench, all green with the lot) |
| 2. the mark in the configuration, `CS` at rest (the profile changed since the load), `CL` | `mark` |
| 3. no process at rest, no INDI connection (read on the processes and on indiserver's side) | `rest` |
| 4. still visible at rest; a sequence in progress goes on | `visible` (the dump's values, the lists, no `dm`, `ML` refused), `rest_during_sequence` (the focus rests while the sequence poses: no `SlaveLost`, no `dm`, the sequence completes) |
| 5. a DU wakes nothing | `visible.du_woke_nothing` |
| 6. a master's order wakes (autofocus in order and to its end, longer than the delay) | `master_order` |
| 7. a page's order wakes | `page_order` |
| 8. a job is never cut (shoot of 9 s of real time, an autofocus) | `long_work`, `master_order`; red on a rest that looks only at the time ([below](#the-red-proofs)) |
| 9. a value posed | `values` |
| 10. the devices of the others | `device_values` |
| 11. a wake that fails answers | the host gone `host_gone`; a fall before registering `fall_before_registration`; the 30 s bound `wake_bound`; `nt` read on `mk_while_waking` and `set_aside_answers`; a page's order logged in the first three |
| 12. the falls keep their policy | `falls`: a woken worker that falls, `rank_after_rest` (a rest ends the count), the back-off read, its cap and its set-aside; `set_aside_answers` |
| 13. `MK` at rest | `mk_at_rest` |
| 14. the races | `waking_race`, `stopping_before_answer` (an order and a DU while the rest asked is unread: `rest_asked` read on the worker's socket, its 30 bytes unread, the order held there, the module in no `null` DU), `stopping_after_answer` (the same, the worker ended and its process held: an order and a DU in the moment before `finished`), `du_during_fall` |
| 15. a module that cannot rest says so | `will_not_rest` |
| 16. the measure | [below](#the-measure) |
| 17. the series | [below](#the-red-proofs), `CI / ost-bench` |

### The red proofs

Each patch taken out of the series, with what depends on it, the bench played on the part `ondemand`, which
must fail, and fail on its expectation. Trial runs 4630, 4648, 4697, 4702, 4704 and 4782, the job of each patch (a run per batch of jobs, each against the bench as it stood then; the job `green` of run 4702 is the part, green, on the head of the patches):

| Patch taken out (with its dependents) | Job | Fails on |
|---|---|---|
| L17.1 | run 4630, `red-l171` | `ondemand.du_during_fall`: ostserver gone (`survived` false) |
| L17.2 (and 3, 4, 5, 6) | run 4704, `red-l172` | `ondemand.rest`, `mark` (`saved_marks` empty), `will_not_rest` (no module says why), `visible`, `page_order`, `values`: no mark nor rest (the part stops further on and what it observed is still judged) |
| L17.3 (and 4, 5, 6) | run 4704, `red-l173` | `ondemand.rest`, `will_not_rest`: no module says why it will not rest (`mark` holds: the mark is L17.2) |
| L17.4 (and 5, 6) | run 4702, `red-l174` | `ondemand.rest`: the module keeps its worker |
| L17.5 | run 4630, `red-l175` | `ondemand.values`: `value_after_wake` false, the exposure posed gone (`exposure_after_wake` 1, the profile's) |
| L17.6 | run 4697, `red-l176-value`, with the mutant that makes the reload reach the devices ([above](#the-return-and-the-devices-of-the-others)) | `ondemand.device_values`: `value_after_wake` false, the camera's value set during the rest overwritten by the saved one |
| L17.6, without the mutant | run 4782, `red-l176-log` | `ondemand.device_values`: `wake_reloaded_confs` true, the reload logged at the wake (the value intact: nothing reaches the devices today) |
| L17.7 | run 4648, `red-l177` | `ondemand.abort_rests`: `rested` false, the aborted focus never rests |
| A rest that looks only at the time (L17.4 mutated: `isBusy()` taken out of the worker's answer; criterion 8) | run 4630, `red-busy` | `ondemand.long_work`: `same_worker` false, the pose cut by the rest (and the autofocus, in `master_order`) |
| Orders received while stopping lost (L17.4 mutated: `queueOrder` drops those of `Stopping`; criterion 14) | run 4697, `red-stopping`; run 4704, `red-stopping` | `ondemand.stopping_before_answer`: `order_executed` false (run 4697); the order lost before the first wake, the part stops « did not wake » (run 4704) |
| Requests not answered (L17.4 mutated: `answerPendingOrders` no longer answers the master; criterion 11) | run 4697, `red-nt` | `ondemand.mk_while_waking`: `master_told_by_nt` false |
| The count of falls not ended by a rest (L17.4 mutated: the `restReached` handler does nothing; criterion 12) | run 4697, `red-reset` | `ondemand.falls`: `rank_after_rest` 2, the back-off shifted |

The series is proved by `series.py prove` and `selftest` at every run of `CI / ost-bench`.

## A rest accepted is never a fall (L17.8)

**What changes for the user**: on a loaded machine (a Pi Zero 2 W busy with a sequence, a stack, a guide), a module
on demand that rests rests. Before L17.8 its rest could be read as a fall: « Module … crashed (isolated worker
process, exit code 0) », a `dm` to the pages, a restart on its profile, the values posed and not saved lost, and the
count of falls in a row advanced, so that three or five rests could set a focus aside at its cap of restarts
(L6.7) without its having fallen once.

**The defect** (#590's trial runs 5472, 5478, 5485): the worker that accepts writes its answer, waited at most 1 s
for it (`waitForBytesWritten(1000)`, which returns after one write, not the last) and quits; the proxy recognised
the rest in `onProcessFinished()` only if the answer had already been read. The end of the process and the data of
its socket reach ostserver by two different notifications, in either order.

**The fix**, with no change to the envelope (the same messages, read in another order; `OST::Envelope::VERSION`
stays 3):

- the worker writes its whole answer before it ends (`ModuleWorker::writeAllBeforeTheEnd()`: until nothing is left
  to write, bounded at 10 s, below the proxy's 30 s wait for an answer; past it the end is a fall, as it is);
- the proxy, when the process of a worker asked to rest and not yet answered ends, first reads what its socket
  still holds (`ModuleProcessProxy::readWhatRemains()`): an accepted answer there is a rest, and the log says so,
  « Module … ended before its answer to the rest was read: the answer read at its end ». A worker that ends during
  its stop without having accepted, or after refusing, is a fall, as before (`stopping_before_answer`,
  `stopping_after_answer`, `falls`).

Placed after L5.3 (and L5.4, L5.11): it reads the envelope L5.3 defined, in the lines L5.3 rewrote of L17.4; it
changes no line of either.

**Its proof**, the part `ondemand` alone, slowed as #581's and #590's trials (the bench's session on one CPU, stopped
80 ms of every 100 ms; `trial-593-slow.yml`, in the history of #593, and `trial-595-slow.yml`, of #595):

| Trial run | Series | Passes | Rests read as falls, per pass | Answers read at the end |
|---|---|---|---|---|
| 5503 | with L17.8 | 2, green | 0, 0 | 4, 5 |
| 5503 | without L17.8 | 2, green | 10, 6 | — |
| 5515 | without L17.8 | 5, green | 1, 2, 4, 2, 1 | — |
| 5529 | with L17.8 | 2, green | 0, 0 | 2, 1 |
| 5548 | with L17.8, the count judged | 2, green | 0, 0 | 7, 1 |
| 5548 | without L17.8, the count judged | 2, red | 3, 11 | — |

With L17.8 the race still happens (twelve ends read before their answer in the four passes of 5503 and 5529, eight in
5548's two) and each is a rest. Without it, before #595, the part stayed green in seven passes although 26 rests were
read as falls: the bench's waits go past a fall,
and none of those falls hit one of the rests a verdict needs (`values`, `page_order`, `rest_during_sequence`), as
one did in #590's run 5485 (`values` and `page_order.exposure_after_wake` red, the exposure 1, not 1.75). Since
#595 the part judges them: `ondemand.rests_read_as_falls`, the ends of a worker with exit code 0 ostserver logged
as a fall on every pass of the part, 0 expected (no step of the part ends a worker with code 0 but its rest). In
5548 the series without L17.8 is red on it twice, « ondemand: rests_read_as_falls is 3, expectations.json says 0 »,
then 11; the series with it green twice.

## The measure

M6 gains a configuration `focus-sequencer` (`--only measures:m6:focus-sequencer`), a sequencer and a focus
marked on demand, read in one start: the PSS of OST's processes with the focus at rest, then held awake, and the
delay of each of three wakes, from the order to the registration, to `ready`, and until the client sees the value
it set. Trial run 4630, job `m6`, on the runner (x86, Ubuntu 26.04, as the bench builds; a delay of 20 s, the
worker held read before it rests):

| | PSS of OST's processes (KiB) |
|---|---|
| focus at rest | 60 186 (ostserver 44 657, `worker:d1-Sequencer` 15 529) |
| focus held awake | 68 044 (ostserver 38 539, `worker:d1-Sequencer` 12 651, `worker:d1-Focus` 16 854) |
| **gain at rest** | **7 858 KiB, 7.7 MB** |

The gain is the total's, shared pages' PSS moving between the processes: ostserver and the sequencer read
higher with no focus to share them with. Below the 8.6 to 14.4 MB the synthesis expected of a worker, measured
then before L16 and alone: not nothing on a 512 MB Pi, and not in the noise of three samples of a
single start, but only one start, here on x86: to be read again on the Pi.

| The wake (3 of them) | |
|---|---|
| from the order to the registration | 78, 80, 92 ms |
| from the order to `ready` | 499, 506, 512 ms |
| from the order to the value seen by the client | 0.50, 0.51, 0.52 s |

The start of a module at load (M8) takes 0.29 to 0.37 s; a wake 0.42 to 0.52 s (across trial runs 4621 and
4630), of which the 300 ms of quiet of `readyForOrders()`. Decision 6 (a master waits for nothing new)
holds: the sequencer's `FocusTimeout` is 180 s, the bench's shortest delay 20 s, and a wake lasts under one
second on the runner. The wait is in the ready, not the process start (registration under 0.1 s).

## Limits, and what remains to measure on the Pi

- **A worker's first start remains**: the module starts at load, then rests after the delay
  (decision 2). L5.4, the probe (#533), does not remove it: the probe reads a library's description, and
  gives the controller neither the families nor the dump a module's first start gives.
- **A module's results at rest**: lost (decision 5).
- **The page of a module at rest** shows its last values; its first order wakes it (decision 3).
- **`Error` keeps a module awake** (above).
- **The proof of criterion 10**: green says no reload is asked and the value is intact; red, by the value,
  needs the mutant above: today nothing reaches the devices at a wake ([above](#the-return-and-the-devices-of-the-others)).
- **`nt` on the path of a fall**: the master's `nt` comes after the fall's `dm`, read only when the sequencer has
  not already ended on it; the bench reads `nt` on an `MK` during a wake and on a module set aside.
- **A DU during a stop of the worker**: a worker frozen in the moment a rest is asked leaves its module out of the
  DU of that moment, after the bounded wait (1 s), and is back in the next.
- **A device a module does not use but the indiserver knows**, not connected, delays a wake by its 10 s
  bound (`readyForOrders()` looks at every device).
- **The figures are the runner's** (x86): the gain and the delay on the Pi Zero 2 W, 512 MB, remain to be
  measured. On that smaller machine the 300 ms of quiet of `readyForOrders()` and the worker's start may be
  longer, and the delay of a wake should be read against the masters' delays, none below 20 s on the bench.
