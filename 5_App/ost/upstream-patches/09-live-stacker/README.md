# L9 — the stacker, Gehelem's live stacking

**Date** : 2026-10-30
**Dernière révision** : 2026-11-23
**Statut** : fusionné dans l'amont — le lot L9 de la série d'OST, la branche 247 de Gehelem, est dans la base depuis `e2f899ba` (merge `9d195676`), `2579a243` depuis #613 : ses trente commits sont exclus de la série, ce README reste comme son histoire et ses mesures
**Référencé par** : `5_App/ost/README.md`, `5_App/ost/upstream-patches/index.txt`

A live stacking module for OST, `stacker`, inspired by ALS (Astro Live Stacker): frames from a
watched folder or from the camera's images, pre-processed, aligned, stacked one by one, the stack
saved as FITS and shown. The branch does not stop at the module: it **centralises the resident
image and the preview's stretch in `IndiModule`** (`_image`, `loadImageFromBlob()`,
`giveMeAnImage()`, the property `imgparms`), and every imaging module (allsky, focus, guider,
inspector, navigator, polar, sequencer) moves to it. This lot is **Gehelem's own work, not ours**:
his branch, imported as it is, on top of the series — after the patches of T2 — so that none of
our patches is taken again. Our next patches of `IndiModule` (L2.7) are written on it. Since merged
into OST's `main` (!280, below): when our base moves past it, the whole lot is in the base and
becomes thirty `excluded` lines of the index.

**Merged upstream, in the base since #545.** The series' base is `2579a243`, OST's `main` of
2026-11-22, since #613, `e2f899ba`, OST's `main` of 2026-11-11, before; both hold the merge `9d195676` (!280) has the branch's last commit, `1f1a49c5`, for its second
parent: the thirty commits are in the base under their own ids, and the index excludes each by it
(`excluded <commit> L9.y, … merged by 9d195676`, found by `git patch-id --stable`: the `From` line of
each file was the id of the commit the file was made from, not the upstream one). The thirty files
are gone from this directory; the lot's line stays in the index, its identifiers L9.1 to L9.30
reserved. The patches of ours on the stacker (L20, L21) and those that needed L9's resident image
(L12.1, L12.2, L13.1, L13.5) or its screen (L15.1) now declare no dependency on L9: what they need is
the base's. Below, the import and its measures as they were, on `869b8783`.

## Origin

| | |
|---|---|
| Forge | `https://gitlab.ostserver.fr/ost/ostserver.git` (not on `github.com/gehelem/OST`) |
| Branch | `247-new-stacker-module-c-live-stacking-pipeline-inspired-by-als-astro-live-stacker` |
| Its head | `1f1a49c5d289bed0190a89039a7c571691e16a81` (2026-10-28), still its head on 2026-10-30 at 10:57 UTC (`git ls-remote`) |
| Merged since | into OST's `main` by merge request !280, the same day (`9d195676`, 2026-10-30 11:21 UTC, « Closes #247 »), at that very head; the branch was then deleted from the forge. Its commits stay reachable there as `refs/merge-requests/280/head` (`1f1a49c5`) and in `main` |
| Its base | `869b8783f0225afc623ddae8f54669b335ff1c33`, our base (0.0.24, `5_App/ost/upstream.txt`): the merge-base the forge's API gave on 2026-10-30, and `git merge-base` on the branch fetched at 10:57 UTC (the same on `refs/merge-requests/280/head`) |
| The issue | OST's #247, `https://gitlab.ostserver.fr/ost/ostserver/-/issues/247` (open and without a merge request when the import began; closed by !280) |

## The commits

The thirty commits of `869b8783..1f1a49c5`, in their order: thirty imported, none excluded (the
branch starts at our base: no commit of it is in the base already). Each keeps its author
(`gehelem`), its date and its message; a paragraph added at the end of its message, before its
`Changelog:` trailer when it has one, says what the rebase changed (that trailer stays last: OST's
forge builds its release notes from it).

| Patch | Upstream | Subject | What the rebase changed |
|---|---|---|---|
| L9.1 `01-stacker-module-skeleton` | `7ddec78c` | Add stacker module skeleton | nothing |
| L9.2 `02-thread-per-stage-pipeline` | `87db23b4` | Add thread-per-stage pipeline foundation for stacker module | nothing |
| L9.3 `03-disable-generate-version` | `0bce4dcc` | Disable generate_version custom target temporarily | nothing |
| L9.4 `04-ingestion-and-play-pause-stop` | `c6d594f1` | Add unified ingestion and play/pause/stop actions to stacker module | nothing |
| L9.5 `05-fits-extension-case-insensitive` | `f882e179` | Fix case-sensitive FITS extension check in fileio::loadImage | nothing |
| L9.6 `06-incremental-stacking-stage` | `62b57ae6` | Add incremental stacking stage and fix live preview source | nothing |
| L9.7 `07-save-stack-to-fits` | `d40364c6` | Save the stack result to FITS, overwriting the same file each time | nothing |
| L9.8 `08-log-stack-statistics` | `b268c6d8` | Log stack min/max/mean after each save, drop per-queue debug spam | nothing |
| L9.9 `09-reset-accumulator-on-stop` | `3516fe5d` | Reset stack accumulator when stopping, not just on shutdown | nothing |
| L9.10 `10-preview-stats-and-default-stretch` | `d9275618` | Populate image stats/histogram and apply default stretch for stacker's preview | nothing |
| L9.11 `11-skip-discarded-stats-on-ingestion` | `f9fab55a` | Skip discarded stats/histogram computation in stacker's ingestion stages | nothing |
| L9.12 `12-sep-and-opencv-alignment` | `18232d57` | Add SEP and OpenCV frame-alignment backends to stacker (milestone 5) | nothing |
| L9.13 `13-cache-alignment-reference` | `0461a0d2` | Cache the alignment reference once per session, reject weak RANSAC fits | nothing |
| L9.14 `14-stack-reread-race` | `bc751919` | Fix stack re-read race and silence header-lookup log spam | nothing |
| L9.15 `15-skip-header-lookup-on-reread` | `e7399d86` | Skip plate-solving header lookup entirely on stacker's stack re-read | nothing |
| L9.16 `16-log-detection-and-rejection` | `1ccc8726` | Log frame detection, rejection and stack updates in stacker | nothing |
| L9.17 `17-queue-depths-in-status` | `2fb5bad4` | Expose pipeline queue depths and worker busy/idle state in status | nothing |
| L9.18 `18-sep-triangle-matching` | `e4250cca` | Fix SEP triangle matching: cap star count, dedup votes, reject thin triangles | nothing |
| L9.19 `19-alignment-config-on-play` | `661d764b` | Re-apply alignment config on Play, not just construction/live edits | nothing |
| L9.20 `20-tighten-triangle-tolerance` | `33f47f46` | Tighten SEP triangle-match tolerance, log raw matched-pair count | nothing |
| L9.21 `21-drop-inlier-ratio` | `b01b3814` | Drop the inlier-ratio requirement, keep only the absolute floor | nothing |
| L9.22 `22-stop-scanning-triangles` | `64490fc2` | Stop scanning triangles once enough confident matches are found | nothing |
| L9.23 `23-stacker-front-screen` | `0e227153` | Add a dedicated front-end screen for the stacker module | nothing |
| L9.24 `24-checkdebayer-use-after-close` | `11a336bb` | Fix checkDebayer() use-after-close segfault on justLoadBuffer loads | nothing |
| L9.25 `25-debayer-hot-pixels-master-dark` | `a3e5f5fd` | Add real pre-processing: debayer, hot-pixel removal, master dark (milestone 6) | nothing |
| L9.26 `26-keep-blob-header-records` | `384303f6` | Stop dropping header records (BAYERPAT) when capturing BLOB frames | nothing |
| L9.27 `27-enable-generate-version` | `50c53c4f` | Re-enable generate_version build-time wiring | nothing |
| L9.28 `28-preview-stretch-mode` | `01ce80c3` | Add parameterized preview stretch mode across all imager modules | nothing |
| L9.29 `29-split-image-and-imgparms` | `c4ab4e39` | Split image display into image (readonly) and imgparms (settings) | nothing |
| L9.30 `30-resident-image-in-indimodule` | `1f1a49c5` | Centralize resident-image handling and stretch mode into IndiModule | nothing |

The rebase onto the series (`git rebase --onto` the stacked series, L7 to L2.5) met no conflict,
and each commit's diff is the same as upstream's, context lines included (`git patch-id
--stable`, the thirty identical): the stacked series gives exactly the tree of the branch on top of
ours. Nothing was changed to build. The intermediate commits are kept — among them L9.3, which
comments out the target `generate_version` (« local build workaround »), and L9.27, which puts it
back; the alignment's thresholds tried and moved again (L9.13, L9.18, L9.20 to L9.22): folding them
is a decision of the review of the series.

**The dependencies** (`index.txt`): each commit needs the one before it, the one it was written
on — L9.2 needs L9.1, and so on to L9.30. None needs a patch of ours: each applies alone on the base
and the commits of the branch before it, without the rest of the series (`series.py prove`, (b)),
and every patch of ours that declares no dependency still applies after the whole lot ((c), the
stack then ending with L9.30). L9.1 declares none and applies at each position of the series.
Narrower dependencies (as L7's) were not looked for: the branch is one line of work, each commit
written on the last, and nothing in the series needs only a part of it.

**Beside our patches, read in the code**: L9.30 moves the camera's image into `IndiModule`
(`loadImageFromBlob()`), near our L2.1 — which opens the reception of a camera's images at a
module's capture and closes it at its image — without touching it: L2.1's lines and L9's do not
share a hunk. The stacker opens the reception itself, passively (`subscribeToCameraBlob()`:
`setBLOBMode(B_ALSO)` then `enableDirectBlobAccess`), to stack the captures another module asks
for. That goes against L2.1's rule, on purpose: the stacker is a declared subscriber, not a module
that receives by accident; L2.1 lets a module that opens the reception itself keep it until the
image of its own next capture, and the stacker never captures. The bench checks it (below).

## What the bench measures with the lot

**The build**: `oststacker` is a target of the bench (`bench.sh`, `OST_TARGETS`). The other modules
L9 changes and the bench does not build — the guider, BlindPEC, polar and the sequencer — build
with the whole series, L9 included (trial run 3404, job `modules`: `bench.sh build`, then their four
targets; warnings of unused parameters and variables, no error). Allsky, focus, the inspector and
the navigator are built by the bench, as before.

**The rest of the bench holds**: every expectation of `expectations.json` but the new part passes
unchanged with L9 on top (trial run 3407, job `full`: the nominal run, the four drops, the images
per module, the INDI clients, `conf`, `navfail`, `allsky`, `logs`, and the tests beside the run). No
expectation moved.

**The stacker, in its worker** (the part `stacker`, `5_App/ost/README.md`, « The stacker, in its
worker »): OST on the configuration `stacker`, the stacker and the inspector; the stacker on its
input « Camera BLOB » and the camera « CCD Simulator », then `actions.play`; three single shots of
the inspector. Trial runs 3404 (job `stacker`) and 3407 (job `full`), the same:

| | |
|---|---|
| Its process | `worker:Stacker`, a process of its own (L7), the same pid before play and after the shots |
| Play | its state `running`; « Subscribed to camera BLOB: CCD Simulator » |
| The inspector's three shots | each image received by the stacker (« New frame detected », a FITS under `<webroot>/Stacker/incoming/`) before the inspector published its own, then pre-processed (« bayered=no, output channels=1 »), stacked (« Stack updated: n frame(s) ») and the stack saved and read again, 0.1 to 0.2 s later |
| The result | 3 received, 3 stacked (`stack.size` 3), 0 rejected; `<webroot>/Stacker_stack.fits`, a FITS of 1280 × 1024 floats (`BITPIX = -32`), published as the `urlfits` of its `image` |

The stacker receives what the inspector asks for, beside the inspector, though L2.1 sends a camera's
images only to the module that asked: the stacker asked, itself, by opening its reception at play,
and L2.1 closes only what a module's own capture opened.

**Without the lot**, the part fails (trial run 3407, job `red-L9`: the lot's lines out of the index,
its directory and the target `oststacker` removed, the part `stacker` alone): the worker ostserver
starts for the stacker finds no library and aborts, « Module Stacker crashed (isolated worker process,
exit code 6) », and the dump has GlobalDatastore and Inspector only. The proof is the lot's, not
each commit's (`5_App/ost/README.md`, « Proving a patch red »).

**Not exercised**: the input « Watch folder », the alignment (off by default; the simulator's frames
need none), the pre-processing (hot pixels, master dark, debayer: the simulator's camera is
monochrome), the preview's stretch modes (`imgparms.stretch`) of the other modules, and the front's
screen of the stacker.

**Since exercised by L20** (#472): the input « Watch folder », the alignment (SEP) and the master
dark on a colour camera's frame, in the passes `stop`, `crop` and `dark` the part `stacker` gained
with the lot L20, our patches on top of this one
([its README](../20-stacker-integrity/README.md)).
