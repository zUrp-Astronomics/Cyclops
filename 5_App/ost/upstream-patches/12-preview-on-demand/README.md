# L12 — the preview on demand

**Date** : 2026-11-04
**Dernière révision** : 2026-11-23
**Statut** : actif — le lot L12 de la série d'OST : un module dont l'aperçu est coupé décode ses poses sans histogramme, sans `QImage` ni JPEG, et publie les mêmes valeurs ; cinq patchs, l'aperçu actif par défaut
**Référencé par** : `5_App/ost/README.md`, `5_App/ost/upstream-patches/index.txt`

**Its base**: `2579a243`, OST's `main` of 2026-11-22, since #613 ([the move](../../README.md#the-move-to-2579a243)). On `2579a243`: L12.1 applies without change. **L12.2 to L12.5, conflicts resolved**: the base keeps the frame in a `QSharedPointer<fileio>` and reads it through snapshots (`currentImage()`, `mAnalysisImage`, `03256253`); each check of the preview is made on the snapshot its function reads, in place of `_image`, the same checks; L12.5's `giveMeAPreviewSwitch()` comes after the navigator's `refreshFilterLov()` (`81bd4454`).

**From #545 to #612**, its base was `e2f899ba`, OST's `main` of 2026-11-11 ([that move](../../README.md#the-move-to-e2f899ba)); the lot was written and measured on `869b8783`, and its measures below say so. On `e2f899ba`: the five apply without change. L12.1's dependency on L9.28 and L12.2's on L9.30 are removed: the stretch mode, `loadImageFromBlob()` and `imgparms` are the base's, Gehelem's stacker merged as `9d195676`.

**At stake**: at every frame it decodes, a module computes what its preview shows, whether a client
looks at it or not — the histogram (`fileio::CalcStats()`), the stretched `QImage`
(`fileio::generateQImage()`), then the module's JPEGs. M7 measured the inspector's worker at about
80 ms of CPU per pose with no client connected, as much as with one (trial run 3670). On the Pi Zero
2 W, the small target, that is CPU and memory taken from the cores for an image nobody sees: a finder
or a focus without a screen open. This lot lets a profile turn a module's preview off (the synthesis
of the atomisation, A4, § 5 « L12 », atom S10).

## What changes for the user

- **A setting, `imgparms.preview`** (« Preview »), in the image parameters of the inspector, focus
  and the navigator, beside the stretch and the JPEG quality: **on by default**, the behaviour of
  today; saved and loaded with the profile as the other elements of `imgparms`; read at each frame,
  so that switched while the module runs it holds from the next pose on.
- **Off, the module publishes the same values and writes no image**: the frame is decoded as before —
  its headers, its buffer debayered, its statistics — and analysed as before; the image element
  carries its values (the statistics, the stars, the HFR, the solution) without a URL and without a
  histogram; no JPEG is written in the webroot, the inspector's maps (HFR, corners, shape, collim)
  and focus's tilt maps included, and the maps of a frame before are blanked.
- **What it saves**: the inspector's worker spends 47 ms of CPU per pose instead of 75 with no
  client connected, its preview off (M7, trial run 4212, on the runner's x86-64: the Pi's figure is
  the human's to measure, [below](#m7-the-inspector-without-its-preview)); five JPEGs a pose fewer
  in the webroot.
- **What does not change**: every other module (the guider, polar, BlindPEC, allsky, the sequencer,
  the stacker) has no such setting and keeps its preview ([below](#what-is-not-in-the-series)); a
  frame the inspector loads from a file (`fileselect`) is shown whatever the setting.

## The patches

| Patch | File | Subject | Depends on |
|---|---|---|---|
| L12.1 | `01-decode-without-preview.patch` | libs: decode a frame without preparing its preview | — (L9.28, the stretch mode beside which the switch sits, and `loadBlob()`'s `justLoadBuffer` (on `869b8783`; in the base on `e2f899ba`, `9d195676`)) |
| L12.2 | `02-preview-profile-setting.patch` | libs: a profile setting that turns a module's preview off | L12.1 (the decoding); L9.30 (`loadImageFromBlob()`, `imgparms`) (on `869b8783`; in the base on `e2f899ba`, `9d195676`) |
| L12.3 | `03-inspector-without-preview.patch` | inspector: write no image of a frame decoded without its preview | L12.2 (`imgparms.preview`) |
| L12.4 | `04-focus-without-preview.patch` | focus: write no image of a frame decoded without its preview | L12.2 |
| L12.5 | `05-navigator-without-preview.patch` | navigator: write no image of a frame decoded without its preview | L12.2 |

The synthesis's L12.1 and L12.2, then « L12.3 and the rest », one patch per module of the minimal
configurations. Each applies alone on the base and the closure of its dependencies, and stacked with
the series (`series.py prove`); none takes another's text as context but its dependencies'. The
resident image and `imgparms` are Gehelem's (L9.29, L9.30, in his `main` since !280): the patches are
written on top of them, nothing of his rewritten.

**How it is made.** `fileio` gets a switch, `setPreview()`, on by default, and `hasPreview()`, which
says how a frame was decoded. Off, `loadBlob()` decodes the frame the full way but for two things:
`CalcHisto()` computes no histogram (and drops what a frame before left of one), and
`generateQImage()` is not called (the `QImage` is left null). **`justLoadBuffer` does not move**: it
also skips `parseHeader()`, the debayer and `CalcStats()` — a colour camera's frame would reach the
extraction undebayered —, and the stacker's ingestion uses it (L9.11). `ImgStats()` publishes a
histogram only when one was computed. `IndiModule::giveMeAPreviewSwitch()` gives a module the
element `imgparms.preview`; `loadImageFromBlob()` reads it at each frame, and a module that has not
given it to itself keeps its preview whatever its profile says — a module that drew its preview from
an empty `QImage` would publish a blank one, which is why the element is given only by the three that
honour it. `onStretchModeChanged()` redraws nothing of a frame decoded without its `QImage`.

## What each module reads of a frame

The risk the synthesis names (§ 5, L12): a core that reads the histogram or the `QImage` would change
its results without the preview. Read in the series' tree at its head (the base `869b8783` and the
series up to L11.7):

| Module | What its core reads of the frame | The histogram, the `QImage` |
|---|---|---|
| inspector | the buffer and the statistics: the extraction (`_solver.ResetSolver(stats, getImageBuffer())`, `runInspection()`), the sharpness (`min[0]`, `max[0]`, `computeSharpness()`), the collimation (`stddev[0]`, `min[0]`, `max[0]`, `analyzeFrame()`) | the maps only: `OnSucessSEP()` draws HFR, corners and shape on the `QImage`; the quadrant HFRs it computes there from the `QImage`'s width are drawn, never published; `analyzeFrame()` draws its overlay on it |
| focus | the buffer and the statistics: the extraction and the sharpness (`SMFindStars()`, `measureLoopFrame()`) | the JPEG only (`refreshPreview()`); its tilt maps are drawn from the zones' results, not from the frame |
| navigator | the buffer and the statistics: the solve (`stellarSolver.loadNewImageBuffer(getStats(), getImageBuffer())`, `OnNewImage()`) | the JPEG only (`refreshPreview()`) |

No core reads either: none of the three is kept on its preview (the brief's « si ça coince »).
`fileio`'s statistics that the cores read — min, max, median, mean, stddev, SNR — are computed by
`CalcStats()` as before; only `CalcHisto()`, its last step, is skipped.

## Zones touched, and the risk

| Patch | Where | Risk |
|---|---|---|
| L12.1 | `libs/fileio.h`: `setPreview()`, `hasPreview()`, `mPreview`; `libs/fileio.cpp`: `loadBlob()`'s `generateQImage()` under the switch, `CalcHisto()` returning at once without it, `ImgStats()`'s histogram only when constructed | none with the switch on, the default: every caller's path is the one of before |
| L12.2 | `libs/indimodule.{h,cpp}`: `giveMeAPreviewSwitch()`, `loadImageFromBlob()` reading the element, `onStretchModeChanged()` returning on a frame without its `QImage` | a client that sets the element on a module without it gets the error of an unknown element, as for any |
| L12.3 | `src/modules/inspector/inspector.cpp`: the switch given; `refreshPreview()`, `OnSucessSEP()` and `publishCollimationImages()` publish the values without a URL and write nothing; `analyzeFrame()`'s painter left inactive, the overlay's drawing returning at once | d1's inspector analyses with the collimation too, so the part `preview` plays its path without the preview (no `collim.jpeg`), but compares the image element only, not the collimation's stars, correction and screws: those are proved equal by the code read (they come from the buffer and the statistics, never the `QImage`) |
| L12.4 | `src/modules/focus/focus.cpp`: the switch given; `refreshPreview()` publishes the values without a URL; the four tilt maps not written when the last frame was decoded without its preview | the tilt maps are played only by an autofocus with zones, which the part `preview` does not run |
| L12.5 | `src/modules/navigator/navigator.cpp`: the switch given; `refreshPreview()` and `OnSucessSolve()` publish without a URL | the solve fails on the bench (no index files): its success path without the preview is read, not run |

The front reads the image element as before: without a URL it has no JPEG to show, and no histogram
to draw. Nothing of the front is in the lot.

## Validation

Trial runs 4206 and 4212 (`trial-488-preview.yml`, removed from the tree since), OST `869b8783` and
the series with L12, the job's image.

**The decoding** (criterion 2), `tests/preview_decode_test.cpp`, beside the run (the bench's README,
« The tests beside the run »): a frame of 64 × 48, mono then RGGB, decoded with the preview and
without — the same 9 and 12 header records, the same buffer (6 144 and 18 432 bytes: the colour frame
debayered into three channels either way), the same min, max, median, mean, stddev and SNR per
channel; without the preview no histogram and a null `QImage`, and none left of a frame decoded with
it before (trial run 4212). **The guard bites**, two mutations of L12.1 in the job `red-decode` of
trial run 4206: the debayer skipped without the preview — the colour frame keeps one channel
(« the dimensions differ: 64x48x3 against 64x48x1 »), its statistics and buffer differ —, then the
median not computed without it (« median 0.000000 without the preview, 1975.000000 with it »): the
test fails on each, on its own `FAILED` lines.

**The modules' results** (criteria 3 and 4), the part `preview` (the bench's README, « The preview on
demand »), trial run 4212: each module's three poses of the same frame, its switch on, off, on,
switched while it runs; what each publishes the same at each pose, but the URL of its JPEG:

| Module | What it publishes of the field, each pose | JPEGs written, the preview on | off |
|---|---|---|---|
| inspector | 40 stars, HFR 3.443900460442497, min 942, max 18604, median 1000, mean 1014.5685, stddev 307.2052 | `d1-Inspector.jpeg`, `…HFR.jpeg`, `…corners.jpeg`, `…shape.jpeg`, `…collim.jpeg` | none |
| focus | `results.hfr` and the image's HFR 3.438062154229643, the same statistics | `d1-FocusCCD Simulator.jpeg` | none |
| navigator | the same statistics, its solve failing without index files either way | `d1-Navigator.jpeg` | none |

The switch holds from the pose after it is set, both ways. The inspector's switch off saved in its
profile `bpreview` (`PS`), the configuration saved (`CS`: the inspector's row on `bpreview`), ostserver
started again on it: the switch read back off, the pose publishing the same values and writing no
JPEG. The values are the part `stars`'s on the same field (the bench's README, « The stars of the
extraction »): what the preview switched off leaves of the extraction is what it was before the lot.

**Red without the modules' patches** (the job `red-modules` of trial run 4206, the series without
L12.3, L12.4 and L12.5): no module has `imgparms.preview` (the dump reads none), every pose writes its
JPEGs, the part fails on `switch`, `written` and `same`. L12.2 is proved with them: the modules' patches
call it, and none builds without it.

**Every other part as before**: the switch on by default, no expectation of `expectations.json` moves
but the new part's ([the CI run](#the-ci-run)).

## M7, the inspector without its preview

M7 (the bench's README, « M7, the cost of a pose ») gets a fifth condition, played right after « the
inspector, no client » in the same trial: the same, the inspector's `imgparms.preview` off, set by a
client that leaves at once. Its JPEG no longer written, a pose is over when the camera's exposure is
(an INDI client of the bench's reading `CCD_EXPOSURE` only, connected from the idle window on) and the
inspector's worker has stopped computing. Trial run 4212, ms of CPU per pose, net of idle (raw):

| | The inspector, no client | The same, its preview off |
|---|---|---|
| `worker:Inspector` | 75 (76) | **47 (47)** |
| ostserver | 3 (4) | 1 (3) |
| indiserver | 17 (19) | 4 (5) |
| `indi_simulator_ccd` | 31 (32) | 25 (26) |
| 10 poses | 16.4 s | 14.4 s |
| the inspector's JPEG rewritten | 10 times | none |

The preview was 28 ms of the inspector's 75 per pose on this frame (the CCD simulator's own, 1280 ×
1024, 16 bits): its histogram, its stretched `QImage`, and the five JPEGs; what is left, 47 ms, is the
decoding, the statistics, and the analyses the inspector's profile runs (the extraction and its
zones among them). The same trial's other
conditions, as before the lot: the inspector with a client 84 ms, the stacker playing 73 and 63 ms
beside the inspector's 77 and 78. On the runner, shared, its load moves the figures between trials by
a third (M7, « the noise »): the comparison holds within the run. On the Pi Zero 2 W, the human's to
measure.

## What is not in the series

- **The preview that follows a page's subscription** (the synthesis's Q11): a module would compute
  its preview only while a page looks at it. That needs the controller to know which client looks at
  which module, a change of the protocol; not in any lot.
- **The other modules that pose** — the guider, polar, BlindPEC, allsky, the sequencer — keep their
  preview: none calls `giveMeAPreviewSwitch()`, and `loadImageFromBlob()` decodes their frames the
  full way whatever their profile says. Each would be a patch like L12.3, after a reading of what its
  core takes from the frame.
- **The stacker** is left as it is: it has no resident image (it re-reads its stack from disk for its
  preview), its ingestion uses `justLoadBuffer`, which does not move, and it is another architect's.

## The CI run

CI run 4214, on this branch's commit `b26995c` (the lot, its test, its part of the bench, the trials
removed): every `CI / *` job green — `ost-bench`, the proof of the series with L12, the build, the
tests beside the run (`preview_decode_test` among them) and every part of the bench, `preview`
included, as `expectations.json` says, no expectation of before moved; and `test`, `stardb`,
`corpus`, `pi-camera`, `shc`. The commit after it changes this README only.
