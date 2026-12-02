# L23 — the stacker as ALS

**Date** : 2026-11-13
**Dernière révision** : 2026-11-23
**Statut** : actif — le lot L23 de la série d'OST : la série du stacker portée d'ALS par als-app et linbench, intégrée dans la nôtre ; six patchs (L23.1 à L23.6), les onze suivants aux tickets suivants
**Référencé par** : `5_App/ost/README.md`, `5_App/ost/upstream-patches/index.txt`

**Its base**: `2579a243`, OST's `main` of 2026-11-22, since #613 ([the move](../../README.md#the-move-to-2579a243)), `e2f899ba` before. On `2579a243`, the stacker is a module like the others (the human's decision of 2026-11-23): its function frozen, it gets the core's adaptations, and the lot is ported as it is. L23.1, L23.2, L23.4, L23.5 and L23.6 apply without change, L23.3 by 3-way (`stacker.json`, its keys renamed by `97602179`). L23.1 and L23.2 call SEP through L13.2's target `sep`, which L13.2 keeps on this base for them.

**At stake**: Gehelem's stacker (L9, in the base since `9d195676`) aligns almost nothing on dense
fields (one raw frame stacked of 481 on m42 and on star) and its memory climbs to 12 GB. The
captain had it redone on ALS's algorithms, stage by stage, by als-app and linbench: their series of
17 patches gives ALS's image and holds 5.8 to 7.7 frames/s at saturation, about 1.4 GB of memory
(the workshop's `ready-room/fleet/lcars-fleet/BILAN-OST.md`). It was written on `e2f899ba` without
our series; its integration is cyclops's, in three tickets: this lot takes its patches 0001 to 0006
(#549), the next tickets 0007 to 0011, then 0012 to 0017.

## The origin

- **linbench's series**: `ready-room/fleet/lcars-fleet/patches-cyclops.tar` of the workshop, SHA-256
  `fe866ac2a004996c2ad6f70667367e9f3c0e091ae2dd8f5f7175b4d9b1374725`, 17 `git format-patch` files and
  their `SHA256SUMS`; author `captain <captain@lcars.local>`, written on `e2f899ba` without our series.
- **The patch `000N` is L23.N**, so that linbench's report and the messages stay traceable. Each
  original file is kept here, under `orig/`, as the archive has it (a name that does not end in
  `.patch`: no patch of the series), its SHA-256 the archive's `SHA256SUMS`:

| | Original (`orig/`) | SHA-256 |
|---|---|---|
| L23.1 | `0001-stacker-detect-the-alignment-stars-as-astroalign-doe.patch.orig` | `efd3d8f71181bacb31233ab7b20051e66d02f79c03f99ee2e3e707a522537a58` |
| L23.2 | `0002-stacker-align-by-ALS-s-point-match-astroalign-s-tria.patch.orig` | `5488535181244cf71b7dfba165ae2cb4874817af03c7c2eefa9d70617ca0d498` |
| L23.3 | `0003-stacker-debayer-like-ALS-bilinear-with-a-superpixel-.patch.orig` | `4dc7c844c9a4a67d0b0d9266fa6a77449676bb44796b062cac2c565bcedd3f93` |
| L23.4 | `0004-stacker-save-the-stack-at-most-every-5-s-and-1.5-s-a.patch.orig` | `23db56e34b8bbcb6c89a469c74b992550d5039349e8ac7be1f6477b0eab5b5ef` |
| L23.5 | `0005-stacker-copy-the-stack-s-result-only-when-no-frame-w.patch.orig` | `6aaed51057b6646f4ab556a43dfe1ea716816ed40e0aea2a874d519ec7562fd0` |
| L23.6 | `0006-stacker-make-the-period-of-the-file-size-check-setta.patch.orig` | `54fe180340ffa65b9e9420bd43b5343081a0f06bae334b29d1254bca3b176082` |

  `sha256sum orig/*` gives them; `diff` of an original and its patch shows what the integration
  changed, which the section [below](#what-the-integration-changed) says patch by patch.
- **What each patch computes is linbench's**: the algorithms, their parameters and their defaults,
  measured and made the same as ALS's by als-app and linbench, whose work their polishing stays.
  The integration changed four things only: the form of the settings (environment variables become
  properties of the module), the comments (no « linbench Hn » left in the code; the messages keep
  their measures and their references), the licence headers, and what the series' conflicts asked.

## The patches

| Patch | File | Subject | Depends on |
|---|---|---|---|
| L23.1 | `01-detect-stars-as-astroalign.patch` | stacker: detect the alignment stars as astroalign does | L13.2, the target `sep` it links; L13.5, the stacker's extraction it replaces (its lines in `sepframealigner.{h,cpp}`, its link to `ostextractor`); L13.7, the stacker's link list as it leaves it (Qt Widgets out, two lines below the line L23.1 changes: as L13.7 needs L13.5 for those lines, the rule of L13) |
| L23.2 | `02-als-point-match.patch` | stacker: align by ALS's point match, astroalign's triangles as fallback | L23.1, the detection of its control points (`detectStars()`, the 50 brightest by flux) |
| L23.3 | `03-debayer-as-als.patch` | stacker: debayer like ALS (bilinear), with a superpixel option | none: it applies at every position of the series |
| L23.4 | `04-save-at-most-every-5-s.patch` | stacker: save the stack at most every 5 s, and 1.5 s after the last result | L21.2, the stage's loop (`serve()`) it overrides and `run()`'s guard of it, which it keeps; L20.1, `pop()` as it leaves it (its generation), beside which `popFor()` is written: no line of `stackqueue.h` is three lines away from L20.1's and L21.1's |
| L23.5 | `05-result-only-when-no-frame-waits.patch` | stacker: copy the stack's result only when no frame waits, or once a second | L23.4, `input()`, the stage's queue it reads; L20.1, the drop of a stopped session's result (the generation's check of `QueueWorker::serve()`), which the stage is now told of |
| L23.6 | `06-file-check-period-setting.patch` | stacker: make the period of the file size check settable | none: it applies at every position of the series |

**Placed after every other patch of the index**, as the lot of the stacker's series; L23.3 and L23.6
declare nothing and apply at every position (`series.py prove`, (c)). **L23.6 does not depend on
L23.3** (its hunks stay three lines of base away from L23.3's in `ingestworker.{h,cpp}`,
`stacker.cpp` and `stacker.json`), as linbench's 0006 did not on 0003. **L23.4 does not need L21.1**:
its hunks in `saveworker.{h,cpp}` stay away from L21.1's (the declaration of `serve()` after
`setDestinationPath()`, its definition before `process()`), and its pending result works whether the
save queue keeps its latest item or not; both stay, L21.1 the queue's latest result, L23.4 the period
of the saves (« H4 + L21.1 gardés », als-app's table of the stages).

## What each patch does

- **L23.1**, the alignment's stars: `SepFrameAligner::detectStars()` runs astroalign 2.6.2's
  `_find_sources`, the detection ALS aligns with — SEP's background (64 × 64 tiles, 3 × 3 filter), a
  threshold of 5 × its global RMS, SEP's extraction (minarea 5, its default kernel and deblending),
  the brightest by flux first, no photometry — instead of StellarSolver's extraction, which kept the
  50 largest ovals before any sort by brightness. SEP is called directly, through L13.2's static
  target `sep`.
- **L23.2**, the alignment's search: ALS's point match (`libs/pointmatch.{h,cpp}`, a port of
  `stack.py`'s `match_control_points` with its point-match-fix), on the green channel, in centred
  subsets of 10, 33 then 100 % of the frame, 50 control points each, the last accepted rotation tried
  first; when it does not conclude, astroalign 2.6.2's `find_transform` on the same points, accepted
  at 25 matches. The line « Alignment check » keeps its format, its fields read anew (the message).
- **L23.3**, the debayer: the stacker debayers the corrected mosaic itself, bilinear as ALS does
  (`cv::cvtColor`, ALS's rule for the pattern), or by superpixel (half the size), instead of fileio's
  nearest neighbour; the other modules are untouched.
- **L23.4**, the saves: the save stage keeps the latest result and writes it at most every 5 s while
  results come, and 1.5 s after the last, as ALS writes its work file.
- **L23.5**, the copies of the result: align+stack copies the stack for the post-processing only when
  no frame waits behind the one it stacked, or once a second; every frame is stacked.
- **L23.6**, the period of the check of a file's size until it stops growing, 100 ms by default.

## What the integration changed

| Patch | Conflicts with the series, resolved | The settings | Comments and licences |
|---|---|---|---|
| L23.1 | over L13.5: its `detectStars()` (a `StarExtractor`, `initialKeep` 50) replaced whole by 0001's; its link to `ostextractor` replaced by the target `sep` of L13.2, instead of 0001's copy of seven SEP sources compiled into `oststacker` (L13.2's target is static: SEP's hidden visibility in `libs/stellarsolver` does not stop a static link); `sepframealigner.h` includes `<structuredefinitions.h>` (and `<QList>`) instead of `<starextractor.h>`, and SEP is included as `sep/sep.h`, as `starextractor.cpp` does (0001's `stellarsolver/sep/…` is not on OST's include path: trial run 5051) | none | the comments of `detectStars()` and of the header say what it does now; astroalign's MIT notice and permission text above `detectStars()`, a port of `_find_sources` |
| L23.2 | its include beside L23.1's (`<solver.h>` in linbench's base, `<structuredefinitions.h>` here); **a guard**: a subset of a reference one pixel wide or high is empty, and no control point is detected there (`Subset::empty()`). SEP divides by an image's size: a subset 0 pixels wide stops the worker on SIGFPE (read on SEP's copy, a 0 × 59 image). The pass `raise`'s first frame is 1 × 600, and its three subsets are 0 pixels wide: with the guard the frame goes on to ORB, which throws as before, and `stacker.raise` holds (« Dropped frame », the same worker). Nothing changes for a frame of two pixels or more | none | five « linbench H8 » removed; the head of `pointmatch.{h,cpp}` names its two origins: ALS (`gehelem/als`, `stack.py`, from als-app's fork at `041c87b4`, GPL v3 or later, « The ALS Authors »), and astroalign 2.6.2 (`find_transform` and its helpers), its MIT notice and permission text |
| L23.3 | none | `OST_H1_DEBAYER` becomes the property `debayer` of `stacker.json`, a choice (`"rule": 0`, as `alignmentbackend`): `bilinear`, the default, or `superpixel`; read in `applyPreprocessConfiguration()`, on its change (`SV`) and at Play, given to the pre-processing under its lock (`setSuperpixelDebayer()`) | one « linbench H1 » removed; the comment names ALS's `Debayer` and its licence; `<cstdlib>`, which only the variable's reading needed, removed |
| L23.4 | 0004 replaced `QueueWorker::run()` by `SaveWorker::run()`: the save stage lost L21.2's guard (a save that throws ended the worker). Its loop is now `SaveWorker::serve()`, `serve()` made virtual (L21.2's), under `run()`'s guard: an exception drops the result with its line, and the loop starts again; the result is named by `setInFlight()`. **At the stage's stop**, 0004 dropped the result it held: it is saved. **At Stop**, the save queue is not cleared (as in the base, `stacker.cpp`'s « Save queue intentionally left to drain »), and the result held is written 1.5 s after the last, or replaced by a later one before (a Play at once, the same file): never dropped. L20.1's check of the generation has nothing to drop in the save stage: it guards the push to the next stage, and the save stage has none | none: the 5 s and 1.5 s stay constants | three « linbench H4 » removed |
| L23.5 | 0005 lost, at Stop, the frames stacked since the last result handed down: the reset cleared the accumulator, the stack file without them. The reset now hands the stack down first when frames were stacked since the last result handed down — the result withheld, or the result of the frame in flight at the stop, which `QueueWorker::serve()` drops with the stopped session's items (L20.1) and now tells the stage of (`resultDropped()`) | none: the 1 000 ms stay a constant | three « linbench H10 » and one « H4 » removed |
| L23.6 | none | `OST_H11_POLL_MS` becomes `input.pollms` of `stacker.json`, an integer in ms (`min` 1, `max` 10 000, as `inspector.json`'s), 100 by default; given in `applyInputConfiguration()` (at Play, and on a change while running) to `setFileCheckPeriod()`, an atomic the pre-processing reads at each frame; a period that is not positive is 100 ms, as before | one « linbench H11 » removed |

**No environment variable is read**: `git diff` of the six patches adds no `qgetenv`, `getenv`,
`qEnvironmentVariable*` nor `OST_H…`, and no line of code with « linbench » or an « Hn »
(`grep '^+' 23-stacker-as-als/0*.patch`).

## The properties

| Property, element | Patch | Values | Default |
|---|---|---|---|
| `debayer.bilinear`, `debayer.superpixel` | L23.3 | one of the two (`"rule": 0`) | `bilinear` |
| `input.pollms` | L23.6 | an integer, 1 to 10 000 ms | 100 |

Both are saved with the module's profile (`"hasprofile": true`). Inserted between upstream keys
(`debayer` after `preprocess`, `pollms` after `blob`), never last.

## What the bench shows

The part `stacker` plays six more passes (`5_App/ost/README.md`, « The stacker, in its worker »),
each the proof of one patch:

| Pass (patch) | What the bench does | With the lot (trial run 5053) | Without the patch (trial run 5057, its job) |
|---|---|---|---|
| `detect` (L23.1) | `stackfolder`, aligned; two frames of the bench's field among 60 diffuse blobs (σ 5 px, flux 40 000), drawn anew in each frame | `stack.size` 1, 2; « Alignment check … features 50 vs ref 50, triangles 100 vs ref 1, … correspondences 39, inliers 37 » | job `red-L23.1`, L23.1 and L23.2 out: StarExtractor's 10 brightest of its 50 largest ovals are blobs, « features 10 vs ref 10, triangles 120 vs ref 116, … correspondences 1, inliers 0 », « Could not align frame », `stack.size` 1, 1. Job `without-L23.2`, L23.2 alone out: green, `stack.size` 1, 2 by the triangles (10 correspondences, 9 inliers) |
| `match` (L23.2) | `stackfolder`, aligned; two frames of 100 stars of the same brightness, each flux drawn again per frame (5 %) | `stack.size` 1, 2; « features 50 vs ref 50, triangles 100 vs ref 1, … correspondences 27, inliers 27 »: the point match on the whole frame | job `without-L23.2`: the triangles of the ten brightest, « correspondences 2, inliers 0 », « Could not align frame », `stack.size` 1, 1 |
| `debayer` (L23.3) | `stackplain`; a colour frame 64 × 48, RGGB, its sensels drawn at random; then Stop, `debayer.superpixel` set, Play, the same mosaic | the property in the dump, `bilinear` true; the stack 64 × 48 × 3, each plane within 0.5 ADU of the bilinear demosaic (the integer rounding of OpenCV's 16-bit means); then 32 × 24 × 3, its superpixel to the bit | job `red-L23.3`: no property `debayer`; the stack nearest neighbour's, 25 290 to 38 331 ADU from the bilinear demosaic; the superpixel never set, the stack 64 × 48 × 3 again |
| `save` (L23.4) | `stackplain`; six frames of constant values 0.3 s apart, the stack file watched every 10 ms; two frames more, Stop once they are stacked | two saves, the last 1.51 s after the last frame stacked; a save after the stop, 8 frames in the file | job `red-L23.4`, L23.4 and L23.5 out: six saves, the last 0.01 s after the last frame, none after the stop (8 frames in the file all the same). Job `without-L23.5`: green, two saves, 1.51 s |
| `result` (L23.5) | `stackplain`; the StackWorker held while eight frames of 2048 × 1536 wait, then let go; a new session the same way, Stop once three are stacked | 8 stacked, 2 results handed to the post-processing (the first and the last); at the stop 3 stacked, 3 in the stack file | job `without-L23.5`: 8 results for 8 frames; at the stop 3 stacked, **2** in the stack file — the result of the frame in flight at the stop, dropped by L20.1's check, which the base loses too, and which L23.5's reset now hands down |
| `poll` (L23.6) | `stackplain`; three frames of the field, then a new session with `input.pollms` 20, the same three frames | `input.pollms` 100 in the dump, then 20; the two stacks the same, pixel for pixel | a speed only: no red; linbench's measure in the message (100 ms caps the rate at 5.95 frames/s, 20 ms holds 10.0 at 10 and 10.6 at 12) |

**Each red on its pass alone**: the trial (`trial-549-reds.yml`, not kept in the tree, README « Proving a
patch red ») takes the patch's line out of the index and its file away, with the patches of L23 that need
it — L23.1 with L23.2, which does not apply without it; L23.4 with L23.5, which calls `input()` — then
plays the pass with `OST_BENCH_ONLY`, and fails unless the bench fails on that pass and on no other. Its
five jobs (trial run 5057): `red-L23.1` (`stacker:detect`), `without-L23.2` (`stacker:detect` green,
`stacker:match` red), `red-L23.3` (`stacker:debayer`), `red-L23.4` (`stacker:save`), `without-L23.5`
(`stacker:save` green, `stacker:result` red). The first trial of these jobs (trial run 5055) stopped at the
bench's failure without saying where (the runner's `bash -e`): not counted.

**The guards of the passes**: `save`'s eight frames in the file after the stop, and `result`'s every frame
stacked in the file, are the guarantees of the architect's decisions (the result held written at Stop;
the last result handed down before the reset), checked with the lot; `result`'s red without L23.5
shows that the base, L20.1's drop of the frame in flight, already lost a frame there.

**Our lots keep their guarantees**: the eight passes of L20 and L21 (`camera`, `stop`, `dark`,
`crop`, `burst`, `raise`, `indi`, `full`) give what their expectations say, unchanged, with the lot
(trial run 5052): a frame in flight at Stop dropped (L20.1), the colour frame corrected before it is
debayered (L20.2), a frame of another size rejected (L20.3), the queues at 1 (L21.1), the frame a
stage throws on dropped and the worker the same (L21.2), the camera's images back after indiserver
(L21.3), the failed saves logged and the file kept (L21.4).

## Found in linbench's patches, left to als-app

- **0002**: a reference frame one pixel wide or high makes the three subsets empty, and SEP's
  background then divides by zero: the worker dies on SIGFPE (guarded here, above). No real camera
  gives such a frame; the bench's pass `raise` does.
- **0004**: the save stage's own loop dropped L21.2's guard and the result it held when the stage
  stopped (both kept here, above).
- **0005**: the frames stacked since the last result handed down were missing from the stack file
  after a Stop (handed down here, above).

## Not covered

- linbench's patches 0007 to 0017: the next tickets;
- the bound of the frames waiting for align+stack (0007, 0008), the deletion of `incoming/`'s files
  (0010), the workers' priority (0011): with them;
- the speed: the bench guards what the patches compute and when they save; the rates and the memory
  are linbench's measures, cited in each message, on its i7-7700HQ.
