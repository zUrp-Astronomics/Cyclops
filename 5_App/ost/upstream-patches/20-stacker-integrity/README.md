# L20 — the stacker keeps its stack

**Date** : 2026-11-02
**Dernière révision** : 2026-11-23
**Statut** : actif — le lot L20 de la série d'OST : trois défauts du stacker de L9 qui perdent ou corrompent la pile, corrigés et prouvés au banc ; trois patchs
**Référencé par** : `5_App/ost/README.md`, `5_App/ost/upstream-patches/index.txt`

**Its base**: `2579a243`, OST's `main` of 2026-11-22, since #613 ([the move](../../README.md#the-move-to-2579a243)). On `2579a243`: the three apply without change.

**From #545 to #612**, its base was `e2f899ba`, OST's `main` of 2026-11-11 ([that move](../../README.md#the-move-to-e2f899ba)); the lot was written and measured on `869b8783`, and its measures below say so. On `e2f899ba`: the three apply without change, and declare no dependency: the stacker they correct, L9 when they were written, is the base's (Gehelem's branch 247, merged as `9d195676`). Each is now proved alone on the base and at every position of the series.

**At stake**: the stacker (L9, Gehelem's live stacking) serves video-assisted astronomy, poses of 1
to 4 s, a stack watched as it grows. Three of its defects **lose or corrupt the user's stack without
any sign**: a session overwritten by its own stop, a colour stack left uncorrected while the log reads
as for a corrected one, a frame out of the field stacked with black edges. They are the ranks 1 to 3
of als-app's review of the stacker (head `77542217`, the thirty commits of L9), read in the code
there, never provoked; the bench provokes each here, without and with its patch.

## What changes for the user

- **Stop keeps the stopped session's stack** (L20.1): a frame that was being pre-processed when Stop
  came is dropped, as the frames still queued are; it no longer becomes, after the reset, a stack of
  one frame that overwrites `<module>_stack.fits`, nor the reference the next session's first frame
  is aligned against.
- **A colour camera's frames are corrected** (L20.2): with the camera's images as input, the master
  dark (and hot-pixel removal, when set) applies to a colour camera's raw frame before it is
  debayered, as it does to a watched folder's frame; the stack stays in colour.
- **A frame of another size is rejected, aligned or not** (L20.3): a region of interest or another
  binning in the middle of a session is rejected with its reason (`Rejected frame … : frame is WxH,
  N channel(s) - session reference is …`), no longer stacked with its out-of-field edges at 0 when
  alignment is on.

## The patches

| Patch | File | Subject | Depends on |
|---|---|---|---|
| L20.1 | `01-drop-in-flight-frame-on-stop.patch` | stacker: drop a frame still in pre-processing when the session stops | — (L9.9, the `StackResetSentinel` the frame got behind (on `869b8783`; in the base on `e2f899ba`, `9d195676`)) |
| L20.2 | `02-raw-blob-to-pre-processing.patch` | stacker: correct a colour camera's frame before debayering it | — (L9.25, the hot pixels and the master dark the frame skipped; L9.26, the decoding of the BLOB it replaces (on `869b8783`; in the base on `e2f899ba`, `9d195676`)) |
| L20.3 | `03-reject-other-size-before-alignment.patch` | stacker: reject a frame of another size before aligning it | — (L9.12, the alignment and its `warpAffine`; L9.26, the shape check's reason (on `869b8783`; in the base on `e2f899ba`, `9d195676`)) |

**Patches of ours on top of Gehelem's branch**, never folded into its commits: L9 was imported as it
is ([its README](../09-live-stacker/README.md)), and is in the base since #545. On `869b8783`, each
depended on the commits of L9 it corrects, and
applies alone on the base and the closure of those (L20.1 from L9.9 on, L20.2 and L20.3 from L9.26
on), stacked with the series, and in any order with the two others: none needs another, and their
hunks in `stacker.cpp` are ten lines apart (`series.py prove`; each one alone on L9 and the three in
both orders, `git apply`). No other patch of the series touches the stacker's files.

**Read again on the series applied**: als-app's citations are at the head `77542217`; on the series
applied (`bench.sh source`, without L20) they fall on the same lines — `stacker.cpp:214-233`
(`stop()`, its clears and the sentinel at 233), `:272-273` (`loadBlob(pblob, 64)`),
`queueworker.cpp:28-31` (the result pushed without condition), `ingestworker.cpp:195` (the wait for
a stable file) and `:238-251` (the branch of a 3-channel frame), `stackworker.cpp:73-76` (the
aligned frame, then the accumulator's check), `framealigner.cpp:43` and `:66` (the reference's
size, `warpAffine` to it), `fileio.cpp:411-416` (`parseHeader()`, then `checkDebayer()` and
`debayer()`). The stacker's files are the same after L9 alone and after the whole series.

## Zones touched, and the risk

| Patch | Where | Risk |
|---|---|---|
| L20.1 | `stackqueue.h`/`.cpp` (a generation, started again by `clear()`, given by `pop()`), `queueworker.cpp` (`run()` forwards no result of an item taken before its input was cleared), `stacker.h`/`.cpp` (`mIngestionMutex`, held by `newBLOB()` from its check of `mRunning` until its frame is queued, taken by `stop()` to clear `mRunning`) | a frame being aligned and stacked at the stop still counts in the stopped session, as before (it precedes the sentinel), but its stack is no longer saved: the stack file keeps what it held at the stop. The save queue still drains. `stop()` may wait for a `newBLOB()` under way (writing one file) |
| L20.2 | `stacker.cpp` `newBLOB()`: the BLOB written to the incoming file as it came, instead of decoded by `fileio::loadBlob()` and written again; `ingestworker.cpp`: a comment | the incoming file is the camera's own FITS, header included, a third of the size of three debayered planes; a BLOB that is not FITS fails at the pre-processing (« Could not use frame »), as it failed before when `loadBlob()` could not read it. The INDI thread no longer computes statistics nor a preview nobody read |
| L20.3 | `stackworker.cpp` `process()`: the frame's size and type against the reference's, before alignment; the reason, one function for both checks | none for a frame of the reference's shape; the accumulator's own check stays, after alignment |

## What the bench shows

The part `stacker` of the bench (`5_App/ost/README.md`, « The stacker, in its worker ») now plays
four passes; three are this lot's, each on the bench's own data.

| Pass | What the bench does | With the lot (trial runs 3857 and 3865) | Without the patch (trial run 3867, each patch alone taken out) |
|---|---|---|---|
| `stop` (L20.1) | the stacker on a folder of the bench's star fields, aligned (SEP); two frames stacked, a third written slowly, Stop while its pre-processing waits for its last bytes; then Play and a fourth frame | the frame's pre-process check after « Stacker stopped »; then `stack.size` 0, no stack update, the stack file's SHA-256 and date unchanged; at the next Play, `stack.size` 1 and no alignment check | after « Stacker stopped », « Stack updated: 1 frame(s) », `stack.size` 1, the stack file replaced by a stack of one frame; at the next Play, the first frame aligned against that frame of the stopped session and stacked as the second, `stack.size` 2 |
| `dark` (L20.2) | the CCD simulator a colour camera (`SIM_TESTS.BAYER`, RGGB), its frame also written for the bench (`UPLOAD_BOTH`); a master dark of 20 ADU; one shot | the incoming file the raw mosaic (`NAXIS 2`, `BAYERPAT RGGB`); « bayered=yes, output channels=3 »; the stack in three planes; each plane's mean 34.513 to 34.518 ADU, the camera's frame's max(raw − 20, 0) over that colour's sensels 34.513 to 34.517 | the incoming file three debayered planes; the stack still in three planes, but each plane at 54.5 ADU, the frame without its dark |
| `crop` (L20.3) | the same folder, aligned; two frames of the field, the same field through a region of interest (640 × 480), the field again | `stack.size` 1, 2, 2, 3; the cropped frame « Rejected frame … : frame is 640x480, 1 channel(s) - session reference is 800x600, 1 channel(s) », no alignment check of it | the cropped frame aligned (8 inliers of 11 correspondences) and stacked: `stack.size` 1, 2, 3, 4, no line of rejection |

**The tolerance of `dark`, 0.5 ADU**: the debayer was fileio's, nearest neighbour (dc1394), which
copies sensels; a plane's mean, 8 pixels away from the edges, was then its colour's sensels' mean
but for the copies at the window's edges: 0.001 ADU measured. 0.5 ADU is 500 times that, and 40
times below the 20 ADU a dark skipped leaves. Since L23.3 (the lot L23, #549) the stacker debayers as
ALS does, bilinear: the simulator's stars spread over the interpolated pixels, and the planes read
34.671, 34.580 and 34.668 ADU against 34.514, 34.517 and 34.512 (trial run 5053), gaps of 0.06 to
0.16 ADU; 0.5 ADU stays three times the largest, and the dark still 40 times above it. **The dark is below the sky** (54.5 ADU, the simulator's
noise 10): a dark of 200 ADU, tried first (trial run 3863), clamps every sensel to 0 and the stack
to 0.001 whether or not the patch is there — no proof. **B4 stays true**: with the patch the stack is
in colour, `BAYERPAT` reaches the pre-processing in the incoming file; als-app's condition, that the
fix not give a monochrome stack, is an expectation of the pass (`stack_fits`, `preprocessed`).

**Proved red**: each pass fails without its patch, on its own expectations and only them, the build and the
rest of the pass otherwise as with the lot (trial run 3867: the patch's line taken out of the index
and its file removed, `OST_BENCH_ONLY=stacker:<pass>`, the job checking that every failure the bench
reports is one of the pass's). These are the first oracles of value of the part `stacker` proved
red on a stacker present and defective: L9's proof was its library missing (its README).
**The count of rejections no longer passes empty**: the pass `camera` counts as rejected the frames
received and not stacked, whatever the line; the pass `crop` expects one line of rejection
(`rejections_logged`), which fails if the stacker's three lines are renamed — without L20.3, it is
0 and fails.

**The rest of the bench holds**: the pass `camera` (L9's) gives what it gave (trial run 3857: 3 received, 3 stacked, 0 rejected,
1280 × 1024 floats) — L20.2 writes the BLOB as it came instead of decoding it and writing it again,
the same frame for a monochrome camera —, and every other part of the bench is as
`expectations.json` says, with the lot (CI run 3868, the six `CI / *` jobs green, `CI / ost-bench`
every part).

## Not covered

- the ranks 4 to 10 of als-app's review (unbounded queues and the preview, the stages' exception
  guard, the BLOB subscription, cfitsio's descriptor, the FITS keywords and the final copy, the
  temporary files and `incoming/`, the corners darkened by hot-pixel removal), and what it leaves to
  discuss (alignment off by default, a reference never renewed, the quality filter, the fate of a
  frame whose dark is unusable): their own tickets;
- a frame already debayered by what wrote it (a 3-channel FITS) still skips the dark and hot-pixel
  removal, with the same line as a corrected frame: its fate is als-app's B2, « to discuss »;
- the race of `newBLOB()` against `stop()` (L20.1's mutex) is closed by reading, not provoked: the
  bench opens the window of a frame in pre-processing, on a watched folder.
