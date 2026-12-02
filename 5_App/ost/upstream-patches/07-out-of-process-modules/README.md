# L7 — the modules out of ostserver's process

**Date** : 2026-10-28
**Dernière révision** : 2026-11-23
**Statut** : actif — le lot L7 de la série d'OST : la branche de Gehelem, importée sur le `main` d'OST (`2579a243` depuis #613, `e2f899ba` avant) et mesurée au banc
**Référencé par** : `5_App/ost/README.md`, `5_App/ost/upstream-patches/index.txt`

Each module of OST runs in a process of its own — ostserver started again as the module's worker,
`--module-worker-*`, tied to ostserver by a `QLocalSocket` — so that a module that crashes no longer
takes the server down. This lot is **Gehelem's own work, not ours**: his branch, imported as it
is, rebased on our base. The lots that follow (the restart, the images, the INDI reconnection) will
be written on it; what the bench measures with it below is their reference.

## Origin

| | |
|---|---|
| Forge | `https://gitlab.ostserver.fr/ost/ostserver.git` (not on `github.com/gehelem/OST`) |
| Branch | `234-no-fault-isolation-between-modules-a-crash-in-any-module-takes-down-the-whole-server` |
| Its head | `e7e53f5553f580d51276aa81494dd4824c71b3f1` (2026-10-10), still its head on 2026-10-28 and on 2026-11-12 |
| Its base | `df47f193dc3ad0fb4166f0c0cd806a243d2290a4` (« Fix: selecting a discovered server didn't connect, only filled the host », 2026-10-10), 481 commits behind our base (269 behind `869b8783`, the base until #545) |
| Our base | `2579a243` (OST's `main` on 2026-11-22, `5_App/ost/upstream.txt`) since #613; `e2f899ba` (OST's `main` on 2026-11-11) from #545; `869b8783` (0.0.24) before |
| The issue | OST's #234, `https://gitlab.ostserver.fr/ost/ostserver/-/issues/234` (no merge request; the forge's `refs/merge-requests/234` is another, older work) |

## The commits

The ten commits of `df47f193..e7e53f55`, in their order: eight imported, two excluded. Each
imported commit keeps its author (`gehelem`), its date and its message; a paragraph added before
its `Changelog:` trailer says what the rebase on `2579a243` changed (that trailer stays last: OST's
forge builds its release notes from it); it replaced, in #613, the note of the rebase on `e2f899ba`,
as that one had replaced the note of the rebase on `869b8783` in #545, and keeps what that note said,
after « On e2f899ba: ». On `2579a243` the eight apply without change but L7.1, by 3-way (`dummy.json`,
its keys renamed by `97602179`), and L7.4, whose crash test meets, at the head of
`IndiModule::onExternalEventIndi()`, the base's forwarding of the mirrored mount, focuser and camera
controls (`9e4d36c3`, `dd50a293`, `5fa54295`): both kept, the crash test first. The module the base added, dofassistant
(`71099784`), is isolated as every module: L7.4 isolates every library but the GlobalDatastore
(`Controller::isModuleTypeIsolated()`, `src/controller.cpp:319-322` of the series applied), and it runs in a
worker of its own without a line of the lot naming it.

| Patch | Upstream | Subject | What the rebase changed |
|---|---|---|---|
| L7.1 `01-dummy-crash-trigger` | `993251a9` | dummy: add a deliberate crash trigger for issue #234 testing | nothing |
| L7.2 `02-process-isolation-poc-dummy` | `97e094ae` | Process isolation POC for "dummy" (issue #234, step 1) | the base removed `Controller::~Controller()` (`c5853936`), the empty destructor the commit added its two functions after; they are added at the same place, without it. On `e2f899ba`, two conflicts more, in `CMakeLists.txt` and `src/controller.h`: the base adds `IndiBusClient` (`13d54d53`) where the commit adds the worker's and the proxy's sources and its include; both kept, the base's first. Its own lines unchanged |
| L7.3 `03-log-critical-crashed-module` | `4477b5b0` | Add Controller::logCritical(), use it for a crashed isolated module | `logCritical()` itself is in the base (`563acd88`, the same method cherry-picked without its call site): the rebase leaves it out, the commit keeps its call site |
| L7.4 `04-isolate-every-module` | `7eee88c3` | Generalize isolation to every module, move crash test to IndiModule, fix #235's otherModuleEvent broadcast | the same as L7.2's destructor, on the comment above `isModuleTypeIsolated()`; its own lines unchanged |
| L7.5 `05-forward-isolated-module-logs` | `9da86a55` | Forward an isolated module's own logs to the central log/WS log panel | nothing |
| L7.6 `06-strtoextevent-qy-case` | `fbee3608` | Fix StrToExtEvent() missing QY case breaking inter-module queries to isolated workers | nothing (the case `QY` is not in the base) |
| L7.7 `07-resync-globaldatastore-mirror` | `ea52642e` | Resync isolated workers' GlobalDatastore mirror on grid change, not a stale load-once copy | nothing |
| L7.8 `08-relay-globaldatastore-grid-reads` | `e7e53f55` | Relay GlobalDatastore grid reads and DU dumps on demand, no caching anywhere | nothing |

**Excluded**, their matter already in the base (`index.txt`, `excluded`):

- `1c09de2d` « Navigate back to Home when the currently-viewed module disappears »: the same change
  is in the base, `791f7a18`; the rebase found it empty.
- `53131807` « UI3: toast notification for critical-level log entries »: in the base as `9112570e`,
  then extended there by `12a64980` (error-level entries toasted too) and `affa6338` (no replay of
  the history on connect); resolved on the base's text, the commit had nothing left.

Nothing else was changed: no adjustment was needed to build on the base. The intermediate commits
are kept (`ea52642e`, which `e7e53f55` replaces, among them), and so is the `crashtest` property
(L7.1, moved to every INDI module by L7.4), which its author says is temporary: folding them, and
removing `crashtest`, are decisions of the review of the series. The stacked series gives exactly
the tree of the branch rebased by git (`git rebase --onto 869b8783 df47f193`) on `869b8783`. On
`e2f899ba`, the branch not being in the workshop's copy of OST, each commit was compared with itself
on `869b8783`: the same lines added and removed, each one (#545; `5_App/ost/README.md`, « The move to
e2f899ba »).

**The dependencies** (`index.txt`) are the branch's own: each commit needs those it was written
on, as `series.py prove` (b) checks — L7.3 needs L7.2, L7.4 needs L7.1 and L7.2, then L7.5, L7.7
and L7.8 each the one before them. L7.1, L7.2 and L7.6 declare none and apply at every position;
nothing after L7.3 needs it.

## What the bench measures with the lot

Trial runs 3308 and 3310 (the bench of `CI / ost-bench` played alone, the same in both), OST `869b8783` + L7, INDI 2.2.4. Every module the
bench loads runs in a worker of its own, OST's GlobalDatastore in ostserver; each holds its own
connection to indiserver:

| Nominal state | Processes | Connections to indiserver |
|---|---|---|
| `bench` (navigator, inspector) | ostserver, `worker:Navigator`, `worker:Inspector`, indiserver, both drivers | ostserver 1 (GlobalDatastore), each worker 1 |

The nominal run and its client pass as on the base (goto 0.11° from the target, the inspector's
shot published). **The three drops behave as on the base**, but for the workers:

- `kill -9` of **ostserver**: the workers die with it (each quits when its socket to ostserver
  closes); the ostserver started again starts new workers, reuses the orphaned indiserver, and
  everything comes back alone, as on the base;
- `kill -9` of **indiserver** or of **the mount's driver**: the workers survive (same pids), and
  nothing else differs from the base — the same losses, the same remedies, the same results.

**The fourth drop, `kill -9` of the inspector's worker** (`worker:Inspector`), from a fresh nominal
state:

| | |
|---|---|
| Survivors | ostserver, `worker:Navigator`, indiserver, both drivers; no new process |
| The protocol | answers throughout (2.1 s after the kill, the bench's own delay); ostserver logs « Module Inspector crashed (isolated worker process, exit code 9) » at the critical level; a client connected over the kill receives the module's removal (`dm`, Inspector) |
| Alone, 15 s later | the dump has GlobalDatastore and Navigator, **no Inspector**; 2 connections to indiserver; the mount and the camera connected; **the navigator's goto works** (0.11°); the inspector's shot fails (« unknown module - Inspector »): nothing starts the module again |
| By hand | the front's `ML` of the inspector (`inspector`, `Inspector`, profile `bench`) **restores it**: in the dump, its shot works, the goto still works. With the lot alone, its new worker held **two** connections to indiserver (4 for OST), where the worker started with the configuration holds one: not a second client, but ostserver's own socket to indiserver, inherited by the worker `ML` starts. **L6.6 corrected it** (`06-restart-without-repair/`, its README): under L6.6 the new worker holds its own connection only, 3 for OST, as at the start (`drops.worker.remedies` of `expectations.json`; trial run 3330 of #431, job `full`, and every run of `CI / ost-bench` since) |

Without the lot, the fourth drop fails: no worker of the inspector exists to be
killed (trial run 3313, the series without L7).
