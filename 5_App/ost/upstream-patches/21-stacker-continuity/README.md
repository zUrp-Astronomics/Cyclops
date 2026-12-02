# L21 — the stacker neither freezes nor falls behind

**Date** : 2026-11-02
**Dernière révision** : 2026-11-23
**Statut** : actif — le lot L21 de la série d'OST : quatre défauts du stacker de L9 qui gèlent une session ou la mettent en retard sans fin, corrigés et prouvés au banc ; quatre patchs
**Référencé par** : `5_App/ost/README.md`, `5_App/ost/upstream-patches/index.txt`

**Its base**: `2579a243`, OST's `main` of 2026-11-22, since #613 ([the move](../../README.md#the-move-to-2579a243)). On `2579a243`: the four apply without change.

**From #545 to #612**, its base was `e2f899ba`, OST's `main` of 2026-11-11 ([that move](../../README.md#the-move-to-e2f899ba)); the lot was written and measured on `869b8783`, and its measures below say so. On `e2f899ba`: the four apply without change; L21.1, L21.2 and L21.3 no longer declare a dependency: the stacker they correct, L9 when they were written, is the base's (Gehelem's branch 247, merged as `9d195676`). Each is now proved alone on the base and at every position of the series.

**At stake**: live stacking is done at 1 to 4 s a pose, often on a small machine (Cyclops's Pi).
Four defects of the stacker (L9, Gehelem's live stacking) **freeze the session or put it ever
further behind**: a save queue whose memory grows under a burst, a Stop that waits behind a preview
redrawn for every frame, a process that dies on one frame and takes the stack with it, a session
that says `running` and receives nothing after indiserver restarted, a full disk that leaves the
stacker deaf even once there is room again. They are the ranks 4 to 7 of als-app's review of the
stacker (head `77542217`, class I1, continuity), read in the code there, never provoked; the bench
provokes each here, without and with its patch. L20 (#472) fixed what loses or corrupts the stack;
this lot fixes what freezes it.

## What changes for the user

- **A burst no longer puts the stacker behind** (L21.1): the post-processing, the save and the
  preview take the latest result of the stack only. Every frame accepted is stacked, as before;
  only intermediate results are skipped, as ALS does (`src/als/logic.py:416`, a degradation it
  wants). The save queue no longer holds a full-size copy of the stack per frame it could not keep
  up with, and Stop no longer waits behind a re-read of every save.
- **A frame on which a stage throws is dropped, the session goes on** (L21.2): « Dropped frame … :
  its align+stack stage threw (…) », and the next frame is stacked, by the same process; the stack
  so far is kept. A frame that throws is dropped, never processed again.
- **After indiserver restarted, the session receives the camera's images again** (L21.3), without
  anything from the user: « Camera BLOB subscription renewed: … defined again ».
- **A full disk no longer leaves the stacker deaf** (L21.4): a save that fails closes its file; once
  the disk has room, the next frame is read, stacked and written. The previous stack file stays
  readable and whole throughout, as it did.

## The patches

| Patch | File | Subject | Depends on |
|---|---|---|---|
| L21.1 | `01-latest-result-only.patch` | stacker: keep only the latest result for post-processing, save and preview | — (L9.2, the queues between the stages; L9.7, the save stage, fed a copy of the stack per frame; L9.10, the re-read of each saved stack on the module's thread; L9.14, the save's handoff to that re-read (on `869b8783`; in the base on `e2f899ba`, `9d195676`)) |
| L21.2 | `02-drop-frame-a-stage-throws-on.patch` | stacker: drop a frame a stage throws on, and go on with the next | — (L9.2, the loop of a stage; L9.13, the reference cached at a session's first frame, where ORB throws (on `869b8783`; in the base on `e2f899ba`, `9d195676`)) |
| L21.3 | `03-renew-blob-subscription.patch` | stacker: renew the camera's BLOB subscription on a new connection to indiserver | — (L9.4, the camera's BLOB subscription (on `869b8783`; in the base on `e2f899ba`, `9d195676`)) |
| L21.4 | `04-close-fits-on-failed-save.patch` | fileio: close the FITS file when a save fails | none: `saveAsFITS()` is the base's, before L9 |

**Patches of ours on top of Gehelem's branch**, never folded into its commits, nor into L20's; that
branch, L9, is in the base since #545. On `869b8783`, each depended on the commits of L9 it corrects only, and applies alone on the base and the closure of
those (L21.1 from L9.14 on, L21.2 from L9.13 on, L21.3 from L9.4 on), stacked with the series, and
in any order with the others of L21 and L20: none needs another (`series.py prove`; every pair of
L20's and L21's seven patches in both orders, and twenty orders of all seven, on L9, `git apply`).
L21.4 declares nothing and applies at every position of the series (68). Their hunks stay three
lines of base away from L20's: in `QueueWorker::run()`, which L20.1 changed, L21.2 renames the loop
`serve()` and guards it from a new `run()`, and notes the item in flight above `emit busy()`, the
lines L20.1 does not touch.

**Read again on the series applied**: als-app's citations are at the head `77542217`; on the series
with L20 they fall on the same code, moved by L20's lines — `stackqueue.cpp:8-18` (push),
`stackworker.cpp:116-119` (the copy of the result per frame), `stacker.cpp:86` (the saveComplete
connected to `onStackSaved()`, `:454-481`), `queueworker.cpp:14-43` (no guard; L20.1's generation
check inside), `stacker.cpp:441-452` (`subscribeToCameraBlob()`, its
`mBlobSubscribedCamera` never cleared), `libs/fileio.cpp:971-975, 1049-1060, 1112-1116` (the
returns without `fits_close_file()`, the same lines: no patch of the series touches `saveAsFITS()`).

## Zones touched, and the risk

| Patch | Where | Risk |
|---|---|---|
| L21.1 | `stackqueue.h`/`.cpp` (`setKeepLatestOnly()`: `push()` replaces an item not yet taken), `stacker.cpp` (the post-process and save queues set so), `saveworker.h`/`.cpp` (`saveComplete` posted to the module's thread, one pending at most) | the preview and the saved file skip intermediate results under a burst; the last one is always saved and re-read. `saveComplete` is now emitted on the module's thread, which is where its only slot ran already |
| L21.2 | `queueworker.h`/`.cpp` (`run()` guards the loop, now `serve()`; `itemDropped`; `recoverFromFailure()`), `stackworker.h`/`.cpp` (the reference of a frame that threw before anything was stacked cleared), `stacker.h`/`.cpp` (the line) | a stage's state after an exception: StackWorker's is put back (its reference); the others hold none across items (IngestWorker's configuration is read under a lock released on unwinding, its master dark cached only once loaded) |
| L21.3 | `stacker.h`/`.cpp` (`onNewDevice()`) | the subscription is sent again whenever the camera is defined, a driver restarted included: libindi then sends nothing (the mode is unchanged on that connection), and the line still says it renewed |
| L21.4 | `libs/fileio.cpp` `saveAsFITS()`: the four returns after a write that failed close the file first | every module that saves a FITS: a failed save no longer leaks; the partial file stays on disk, as before (the stacker's `.tmp`, removed by its next save) |

## What the bench shows

The part `stacker` of the bench (`5_App/ost/README.md`, « The stacker, in its worker ») plays four
more passes, each the proof of one patch, on the bench's own data.

| Pass | What the bench does | With the lot (trial runs 3906 and 3909) | Without the patch (trial runs 3906 and 3909, each patch alone taken out) |
|---|---|---|---|
| `burst` (L21.1) | the stacker on the bench's folder, not aligned; 32 frames of 3072 × 2048 at 0.2 s, while the thread of its SaveWorker is held (ptrace); every frame stacked, the module's thread held while the save stage is let go for 3 s; Stop as soon as the module's thread is let go | the save and post-process queues at 1 at most; Stop to `idle` 0.05 s; one re-read of the stack after the hold; 32 frames accepted, the stack's last size before the stop 32 | the save queue at 32, the worker's resident memory 954 MiB (246 MiB with the patch); 32 re-reads queued before Stop, Stop to `idle` 1.99 s; 32 accepted, 32 before the stop: no frame lost either way |
| `raise` (L21.2) | the stacker on the folder; a session's first frame one pixel wide (1 × 600), then two frames of the field | « Dropped frame …/thin.fits : its align+stack stage threw (OpenCV(4.10.0) ./modules/imgproc/src/resize.cpp:4155: error: (-215:Assertion failed) inv_scale_x > 0 in function 'resize') », the worker's pid unchanged, `stack.size` 0, 1, 2 | « Module Stacker crashed (isolated worker process, exit code 6) » (std::terminate), the module gone from the dump, no frame stacked after |
| `indi` (L21.3) | the stacker on the CCD simulator's images; one shot stacked; indiserver killed, started again as the front does (`YA`, `YK` of the configuration); once the camera is back, two shots of the inspector | « Camera BLOB subscription renewed: CCD Simulator defined again »; the two images received and stacked, `stack.size` 3, `running` | `running`, the stacker's own connection back, the camera connected again (L2.6), and 0 image received: `stack.size` stays 1, no line says it |
| `full` (L21.4) | the webroot on the container's /dev/shm (a tmpfs of 64 MiB); a frame stacked and written; the worker's descriptors counted (25), its limit lowered to them and 6 more; the file system filled; 8 frames; the space freed; a frame | 8 « Could not save stack to », the previous stack's SHA-256 and date unchanged and readable; 25 descriptors after the failures; then `stack.size` 10 and the stack written | 8 « Could not save stack to » and the previous stack kept (as with the patch: the base already writes a temporary file); but a descriptor per failure: after six, the limit — the next frames seen late, then, the space freed, the worker dies on the next frame (exit code 5) |

**Why the bench holds threads**: on the runner, the disk and the CPU keep up with any rate of frames
the pre-processing lets through (it waits at least 100 ms per frame for a file to stop growing):
played free, the burst never fills the save queue, and the module re-reads a stack of 2048 × 1536 in
about 50 ms, faster than frames come (trial run 3896, without the lot: the save queue at 12 only once
its stage was held, then 20 frames with the save free, Stop to `idle` in 0.0 s). The Pi is where a save to the card and a re-read of the stack are
slower than the frames; the bench reproduces that slowness by holding the thread that is slow
there (`ThreadHolder`: PTRACE_SEIZE and PTRACE_INTERRUPT of that thread alone, the process going
on). It holds the module's thread only once every frame is stacked: the watched folder's changes
are served on that thread, and a frame put while it is held is only seen after.

**The bounds of `burst`**: the save and post-process queues at **1** at most — a queue that keeps
its latest item holds one, never more, whatever the burst. Stop to `idle` within **0.5 s**: with the
patch, one re-read at most is pending before Stop, and the delay measured is 0.05 s — a re-read of
the stack and the events of 32 frames that waited with it; without it, every save that came while
the module's thread was busy has its re-read queued before Stop (32 re-reads of about 60 ms each: 1.99 s). 0.5 s is
ten times the delay measured with the patch, and four times under it without.

**The limit of descriptors of `full`**: the base leaks one descriptor per failed save; the
process's limit (1 048 576 in the job's container) would take a million failed saves to reach. The
bench lowers the worker's soft limit (`prlimit`) to the descriptors it holds plus 6: six failed
saves reach it, the state a Pi's stacker reaches after its own limit's worth of frames on a full
card. The 8 failures then also show what als-app foresaw: the frames after the limit are not read.

**The guards**: two expectations of the brief are green without their patch, and say so — the
stack's last size before the stop in `burst` (32 both ways: the base loses no frame; the guard is
that L21.1 skips results, not frames), and in `full` the line of each failed save and the previous
stack kept (the base writes a temporary file and renames it: E2 held already). They stay as guards;
the red of `burst` and `full` is the queues and Stop, and the descriptors and what follows them.

**N2 is real**: libindi 2.2.4 forgets the BLOB modes it was asked for when it connects
(`BaseClient::connectServer()` clears them, `AbstractBaseClientPrivate::clear()`) and never sends
them again; indiserver gives a new client none (`ClInfo`): the pass `indi` without L21.3 shows it,
0 image after the restart. The subscription is sent again once the camera is defined on the new
connection, not when it connects: an `enableBLOB` for a device before `getProperties` makes
indiserver send that client only that device (`ClInfo::crackBLOBHandling()`, `addDevice()`).

**The frame of `raise`**: als-app had found none. A session's first frame becomes the alignment
reference of both backends, whatever the alignment's setting (`StackWorker::process()`,
`setReference()`), and OpenCV's ORB builds its image pyramid by eight levels of 1/1.2: for a frame
one pixel wide, the fifth level is 0 pixels wide, and `cv::resize()` asserts. No other input was
found that throws in a stage on this code (read: the pre-processing's failures are all returns; a
frame of another size is rejected before alignment since L20.3).

**The rest of the bench holds**: the passes `camera`, `stop`, `dark` and `crop` give what they gave
(trial runs 3902 and 3906), and every other part of the bench is as `expectations.json` says, with
the lot (CI run 3913, the six `CI / *` jobs green, `CI / ost-bench` every part).

## Not covered

- **the bound of the pre-process and align+stack queues**, and which frames to skip when the
  stacking itself cannot keep up (the rest of S1): a choice that touches the result, the human's,
  its own ticket. No accepted frame is dropped by this lot;
- the ranks 8 to 10 of als-app's review (the FITS keywords and the final copy, the temporary files
  and `incoming/`, the corners darkened by hot-pixel removal), and what it leaves to discuss;
- the partial file of a failed save stays on disk (the stacker's `.tmp`, removed by its next
  save);
- the bench reproduces a slow save and a slow module's thread by holding them; it does not measure
  how slow they are on a Pi (the measures are the human's there).
