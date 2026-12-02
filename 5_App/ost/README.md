# ost — OST's bench and the series of patches we propose to it

**Date** : 2026-10-27
**Dernière révision** : 2026-12-02
**Statut** : actif — le banc d'OST et la série de patchs ; chaque patch de la série s'y prouve et s'y juge, avant et après
**Référencé par** : `CLAUDE.md`, `5_App/README.md`, `.gitea/workflows/ci.yml` (job `ost-bench`), `5_App/ost/bench.sh`

OST (ostserver, Gehelem's « Observatoire Sans Tête ») has no test suite of its own, and nothing
ran it off a Pi. This bench is the proof every patch we propose to OST is judged on, before and
after — what the fake mount (`4_Firmware/fake-mount/`) is to TeenAstro. The job `CI / ost-bench`
plays it on every PR and on `main`: a required status, on purpose, since the series of patches
below is a deliverable of this repository and must never turn red in silence. The series lives
here too, in lots, with its index and its mechanical proof, which the job plays before the build.

- [What it does](#what-it-does)
- [The source, and nothing of OST copied](#the-source-and-nothing-of-ost-copied)
- [The series of patches](#the-series-of-patches)
  - [Adding a patch](#adding-a-patch)
  - [Placing a patch](#placing-a-patch)
  - [An upstream commit, imported](#an-upstream-commit-imported)
  - [The proof, alone](#the-proof-alone)
  - [The move to e2f899ba](#the-move-to-e2f899ba)
  - [The move to 2579a243](#the-move-to-2579a243)
- [The environment](#the-environment)
- [The nominal run and its client](#the-nominal-run-and-its-client)
- [The drops](#the-drops)
- [The images per module](#the-images-per-module)
- [The INDI clients OST opens by itself](#the-indi-clients-ost-opens-by-itself)
- [A configuration saved, then loaded again](#a-configuration-saved-then-loaded-again)
- [The navigator's capture that cannot start](#the-navigators-capture-that-cannot-start)
- [Allsky's exposure and delay](#allskys-exposure-and-delay)
- [The logs of fixed names](#the-logs-of-fixed-names)
- [The stacker, in its worker](#the-stacker-in-its-worker)
- [The masters, in their workers](#the-masters-in-their-workers)
- [The fallen modules](#the-fallen-modules)
- [The heartbeat of the workers](#the-heartbeat-of-the-workers)
- [A worker's output and its start](#a-workers-output-and-its-start)
- [The relay of the modules' events](#the-relay-of-the-modules-events)
- [The envelope between ostserver and its workers](#the-envelope-between-ostserver-and-its-workers)
- [A key missed, a state not declared](#a-key-missed-a-state-not-declared)
- [The conformance of the workers](#the-conformance-of-the-workers)
- [The images of a shared camera, pose by pose](#the-images-of-a-shared-camera-pose-by-pose)
- [The planner slave on its defaults](#the-planner-slave-on-its-defaults)
- [The libraries of each module's worker](#the-libraries-of-each-modules-worker)
- [OST's tools, out of its core](#osts-tools-out-of-its-core)
- [The stars of the extraction](#the-stars-of-the-extraction)
- [The worker's host](#the-workers-host)
- [The workers on demand](#the-workers-on-demand)
- [The position without a module](#the-position-without-a-module)
- [indiserver under systemd](#indiserver-under-systemd)
- [The tests beside the run](#the-tests-beside-the-run)
- [The front, in a browser](#the-front-in-a-browser)
- [The measures](#the-measures)
  - [M6, OST's footprint per configuration](#m6-osts-footprint-per-configuration)
  - [M8, what ostserver holds beyond its core](#m8-what-ostserver-holds-beyond-its-core)
  - [M7, the cost of a pose](#m7-the-cost-of-a-pose)
  - [M9, what the front serves](#m9-what-the-front-serves)
- [Proving a patch red](#proving-a-patch-red)
- [The job, its values at delivery](#the-job-its-values-at-delivery)
- [What it does not cover](#what-it-does-not-cover)
- [Files](#files)

## What it does

`5_App/ost/bench.sh`, in seven steps, each timed:

1. **the source**: OST at the commit of `upstream.txt`, taken from the workshop's git copy of OST
   ([below](#the-source-and-nothing-of-ost-copied)), the copy and the commit's archive checked
   against the SHA-256 written there; before it, the check of the parts the job plays
   (`tests/parts_test.py`, [below](#the-job-its-values-at-delivery)), every part but the stacker, the
   report of a failed run (`tests/report_test.py`, [below](#what-it-does)), and
   the part `masters` on a scripted log (`tests/masters_test.py`, [below](#the-masters-in-their-workers));
2. **the series**: [proved](#the-series-of-patches), its proof's self-test first, then applied by
   `git am` in the order of its index, `upstream-patches/index.txt`; then the envelope between
   ostserver and its workers named on its page of OST's documentation, in its five languages
   (`tests/envelope_doc.py`, [below](#the-envelope-between-ostserver-and-its-workers)), and every public and
   protected member of a module's base classes classified on the contract of a module, in its five languages,
   each class giving at least its floor of members, and the core's libraries and the tools' named there
   (`tests/module_contract_doc.py`, [below](#the-envelope-between-ostserver-and-its-workers)); then the
   conformance suite against a worker written from the envelope's page, right then wrong one point at a time
   (`tests/conformance_test.py`, [below](#the-conformance-of-the-workers));
3. **the build**: ostserver, the host of the modules' workers, the two libraries every module links,
   StellarSolver, and the ten
   modules the bench loads (navigator, inspector, focus, monitor, allsky, stacker — built, the job no
   longer plays it —, and the masters: sequencer, planner, parkmanager, guider), and, out of the build
   directory, meteo, for the part `tools`, and dofassistant, which no part loads (the lot L13), and dummy, the
   INDI panel and polar, for the conformance of the workers alone;
4. **the tests beside the run**: four tests built against OST's libraries ([below](#the-tests-beside-the-run));
5. **the conformance of the workers**: the suite in ostserver's part against the worker of each of the fifteen
   modules, judged on the envelope's page (`conformance.py`, [below](#the-conformance-of-the-workers));
6. **the run**: ostserver with its embedded indiserver, the telescope and CCD simulators, judged by
   a client of its WebSocket protocol (`ost_client.py`);
7. **the observations**: the drops (`kill -9` of each process, a module's own process among them),
   the images each module receives, the INDI clients OST opens by itself, a configuration saved
   then loaded again, the navigator's capture that cannot start, the navigator's goto after a position the mount sent
   at rest (`gotoend`), allsky's exposure and delay, the
   logs of fixed names, the masters in their
   workers — their chains of requests, their delays, parkmanager's state across restarts —, a slave
   that disappears or is not there, a fallen module's restart, the heartbeat of the workers, what a worker
   leaves in the log before its registration, the
   relay of the modules' events to the workers, the images of a shared camera pose by pose, the
   planner slave of a module on its defaults, the libraries each module's worker maps, OST's tools out of
   its core, the stars of
   the extraction, the preview on demand, the worker's host, the workers on demand, the envelope between ostserver and its workers, the probe of a module library, a key the store does not hold and a state the module did not declare (`missing`), the position with no module loaded, indiserver under systemd — the orphaned
   indiserver's end, indiserver's absence in the log, its unit driven by ostserver, the unit as the packages install it,
   its FIFO with the gap after each of its ends of file held open (`fifo`) —, compared with `expectations.json` (`ost_bench.py`). The
   [measures](#the-measures), numbers that compare with nothing, are played on demand only, and so
   is [the stacker](#the-stacker-in-its-worker), frozen (#573): the job no longer plays it.

The end of the log says why a run failed, for it is read from its end (the tools that read a CI log keep its last
150 lines). After everything observed, as JSON (also in `<work>/observed.json`, `<work>` the `runs` of the bench's
directory), `ost_bench.py` gives, when a part failed, each failed part and, for each of its failures, the process it
came under — the last the bench started before it in that part —: its state, noted before the bench's teardown kills
it (`alive`, `exit <code>`, `signal <n>`, read where the bench reaped it: as a subreaper it reaps every child, and a
Popen whose child it reaped says 0), ostserver running or not when that process is another (the unit's line of
`notify`, `strace`), and the end of its `ostserver-<label>.out` and `.log` (the log's own lines, indiserver's
counted), or a line that says the part started none; then the failures, « FAILED, against expectations.json ». The
report holds in 90 lines; `bench.sh` prints it again last, after its table of the steps and the conformance's
(`<work>/failures.txt`). `tests/report_test.py`, before the build, plays it on stubs that fail.

Run it as the job does, in the job's image (the `container:` of `ost-bench` in
`.gitea/workflows/ci.yml`; it installs system packages: never on a workstation), from the
repository's root:

    docker run --rm -v "$PWD":/cyclops -w /cyclops <that image> bash 5_App/ost/bench.sh [source | build | all]

`source` stops after the series, `build` after the build. The proof alone needs neither:
[below](#the-proof-alone).

## The source, and nothing of OST copied

- **Where OST comes from**: not OST's forge (`https://gitlab.ostserver.fr/ost/ostserver.git`), a
  third party's, whose availability is not ours (a trial, run 4127, stayed 12 h 40 on a fetch from
  it, then failed): the git copy of OST the project's workshop keeps, the file `bundle_path` of the
  branch `bundle_branch` of this very repository, `ref/ost/amont/ostserver-2579a243.bundle` of
  `workshop`. It is a complete `git bundle` of OST's `main` up to `2579a243` (3 159 commits, 50 MB,
  drawn from OST's forge on 2026-11-22; a shallow bundle does not read in an empty repository),
  described in the workshop's `ref/ost/README.md`, « La copie git d'OST ». `source.sh` reads it from this
  repository's forge with the checkout's own credentials, a partial fetch of the branch's last
  commit (its trees, then the copy's blob alone), each read bounded to 15 min.
  `OST_BENCH_BUNDLE`, when set, names a copy on disk to read instead (a workstation, a pod that
  mounts the workshop), checked all the same.
- **The copy, checked before any use**: its SHA-256, `bundle_sha256` of `upstream.txt`,
  `2b14e2a44744d2abc35ad99da460ac885976c0e0c63d287ab827e1fb1a27a9cb`. A copy of another SHA-256
  fails the job, naming the file and both SHA-256.
- **The commit**: `2579a243f75a1b4e11b73bcf240d74723510c8a2` (« debian: sync changelog version to
  0.0.25+git340.g32bc8ec0c », 2026-11-22), the head of OST's `main` that day, and still on 2026-11-23,
  where the series is to be proposed: Gehelem's stacker (branch 247, merged as `9d195676`), our #257
  (merged as `d2a08f4b`) and StellarSolver's work in a process of each module's, `ostsolverhost`
  (`7ad7b478` and its followers), are in it. It is taken from the copy at its id: the commit taken must be that id. A commit
  the copy does not hold fails the job, naming the commit and the copy; **nothing is fetched from
  OST's forge in its place**.
- **The fingerprint**: the SHA-256 of `git archive --format=tar <commit>`,
  `18abbe97e66b63e3b67b8c5e2d8458e00e3ac5e21655b7c5f5270a3397fbff0e`, computed on 2026-11-22, the
  value of the workshop's `ref/ost/README.md` (the workshop has no archive of this commit beside the
  copy). A wrong fingerprint fails the job: proved
  in trial (run 3249, then on `869b8783`, the commit fetched, the archive's SHA-256 compared with a
  fingerprint of zeros, the job failed and said both).
- **The tests of the source**: `tests/source_test.sh`, played by the job before the source, on
  copies of its own (a small repository that is not OST, bundled there), git allowed no transport
  but local files: the copy as pinned gives the commit; an altered copy, a commit the copy does not
  hold, an archive of another SHA-256, an `upstream.txt` without the copy's pins, a copy that is not
  there, each fails `source.sh`, saying what differs. None of them tries another source: git's refusal
  of a transport is silent to the script, so each run is watched (git's own trace, and spies in `PATH`
  for the network's tools) and what is seen fails the case; the watch is tested on scripts that do
  try, a URL, a `host:path`, a named remote, `curl`. A program reaching the network by itself is not
  seen. The copy read from the checkout's forge is played too, on a bare repository beside it: no
  branch, no copy on the branch, then the copy.
- **Nothing of OST is in the code's history**: neither source, nor front, nor library, nor the copy
  — the copy is on the branch `workshop`, never on `main` — the precedent of the Buildroot package
  (`image/br2-external/package/ostserver/`) and of the hand controller's checks.
- **To move OST**: draw a new copy of OST into the workshop (a complete bundle that holds the new
  commit), then change, in one commit, on purpose, `bundle_path` and `bundle_sha256` of
  `upstream.txt` (if the copy is new), `commit` and `archive_sha256`, and the expectations the move
  changes.
- **Read only**: the job reads nothing from OST's forge but its CI image (the job's `container:`,
  which the runner keeps by its digest) and, outside the job's image only, its package registry
  (INDI's bundle); it never pushes, opens or comments anything there, nor on
  `github.com/gehelem/OST`.

## The series of patches

`upstream-patches/` holds our contributions to OST, as `git format-patch` writes them: what the
human will propose to Gehelem as merge requests, lot by lot, on OST's `main`. Its base is
`2579a243` since #613, `e2f899ba` from #545 (the human's decision of 2026-11-12), `869b8783`, OST
0.0.24, before: what each move did to each patch of the series is said below ([the move to
e2f899ba](#the-move-to-e2f899ba), [the move to 2579a243](#the-move-to-2579a243)).
**The series holds today**:

- **L7** (`07-out-of-process-modules/`, the modules out of ostserver's process): Gehelem's own
  branch, imported and rebased on the base, its origin, its commits and what the bench measures
  with it in [its README](upstream-patches/07-out-of-process-modules/README.md);
- **the INDI client of each module** (#431): L2.1, L2.3, L2.4 and L2.6 (retired at [the move to 2579a243](#the-move-to-2579a243), the base connecting a returning device itself) of the lot L2
  ([its README](upstream-patches/02-module-indi-client/README.md)) and L6.6 of the lot L6
  ([its README](upstream-patches/06-restart-without-repair/README.md)), our own patches, applied
  after L7; and L2.9 (#546), the controller's own client of the INDI bus (`13d54d53`) joined to a
  restarted indiserver, as L2.3 does for the modules (L1.5, the list of drivers cleared at
  indiserver's death, is retired: the base does it through that client, `13d54d53`, with L2.9,
  [L1's README](upstream-patches/01-isolated-fixes/README.md)); and L2.10 (#547), a module's lists of
  devices refreshed when a device's `CONNECTION` or `DRIVER_INFO` is defined, so that a device that
  client connected first is listed;
- **the plain defects** (#433): L5.1 of the lot L5 ([its README](upstream-patches/05-core-module-boundary/README.md)),
  the configuration that saves the isolated modules; L1.2 and L1.6 of the lot L1 (L1.1, L1.3 and L1.7
  retired at [the move to 2579a243](#the-move-to-2579a243), the base fixing the same defects);
  L2.5 of the lot L2, the elements' values guarded on the road of upstream's !273; and L1.10 (#617), the navigator's
  goto ended on the mount's state after the goto, no longer on a position the mount sent at rest before it read it
  (the last patch of the index, [L1's README](upstream-patches/01-isolated-fixes/README.md#the-end-of-a-goto-l110));
- **the masters and their delays** (#456): L6.3, L6.4 and L6.9 of the lot L6
  ([its README](upstream-patches/06-restart-without-repair/README.md)), the sequencer's and the
  planner's delays on their slaves, parkmanager's state across a restart;
- **L10** (`10-module-event-relay/`, the relay of the modules' events to the workers, #468): the
  lists of devices written again only when they change, no list change relayed to the workers, the
  other modules' events relayed only to the workers whose module reads them — what ostserver no
  longer holds at the start of the fifteen modules, and how it is proved, in
  [its README](upstream-patches/10-module-event-relay/README.md);
- **the images of a shared camera, and the questions O-012 to O-017** (#470): L2.7 and L2.8 of the lot
  L2, a module receives a camera's images only for its own captures, a failed exposure included;
  L1.8 and L1.9 of the lot L1, the planner slave's default and the unit of the sequencer's RMS alert;
  the suites of O-012 to O-017 in [L1's README](upstream-patches/01-isolated-fixes/README.md#the-questions-o-012-to-o-017),
  those of O-047 to O-049 in [L2's](upstream-patches/02-module-indi-client/README.md);
- **L20** (`20-stacker-integrity/`, the stacker keeps its stack, #472): three patches of ours on
  Gehelem's stacker, a frame in pre-processing at a stop dropped, a colour camera's frame corrected before it is
  debayered, a frame of another size rejected before alignment, each proved by its pass of the part
  `stacker` ([its README](upstream-patches/20-stacker-integrity/README.md));
- **L21** (`21-stacker-continuity/`, the stacker neither freezes nor falls behind, #474): four
  patches of ours on Gehelem's stacker, only the latest result of the stack post-processed, saved and
  re-read for the preview, a frame a stage throws on dropped and the stage going on, the camera's
  images subscribed again on a new connection to indiserver, the FITS file closed when its save
  fails, each proved by its pass of the part `stacker` ([its README](upstream-patches/21-stacker-continuity/README.md));
- **L11** (`11-build-and-links/`, the build and the links, #476): a build without a type built as
  Release, libindi linked as a client only, OpenCV out of the base for the two modules that measure
  sharpness, zeroconf behind a CMake option on by default — ostserver with no module installed maps
  97 libraries instead of 123 as the bench builds, 98 instead of 429 as the Debian package links; what
  each patch moves, and the three changes of the synthesis that move nothing a process maps, in
  [its README](upstream-patches/11-build-and-links/README.md); and, after L13 (#481), the inspector
  linked to the OpenCV components it calls instead of every one (L11.6) — as the Debian package
  links, its worker maps 99 libraries instead of 418 (L11.7, BlindPEC's, is retired with BlindPEC,
  which left OST's tree, `25ad450c`); and, after L6.14 (#604), OST's tools out of its core (L11.8 to
  L11.10): `fileio`, stretch, the debayer, `dms` and the guide logs in `libosttools`, which neither
  `libostbasemodule` nor `libostindimodule` defines nor links, loaded by `IndiModule`'s image members at
  their first use and by a module's host before a module library that names them, linked by the modules
  that call a tool themselves; the API unchanged, a module that calls only it links nothing more;
  ostserver and the workers of the modules without a tool load no tool's code; the contract's page says
  it, in the five languages;
- **L13** (`13-extract-without-solving/`, extract without solving, #479 and #615): the solver out of the
  base library; a star extractor on SEP alone, StellarSolver's extraction without its library, which the
  stacker's alignment used (whose detection is astroalign's since L23.1, below); gsl and Qt Widgets
  linked only where they are called. On `e2f899ba`, a module that only extracted stars, or none, mapped
  neither StellarSolver, astrometry.net's engine, wcslib nor Qt Widgets, and found the same stars. On
  `2579a243` the base extracts and solves every module's stars in `ostsolverhost`, a process of the
  module's own started at its first `findStars()` or `solveField()` ([the move](#the-move-to-2579a243)),
  and L13.8 (#615) takes StellarSolver out of the core: `IndiModule` writes the parameters it sends there
  with StellarSolver's own `parameters.cpp`, compiled into `libostindimodule.so`, the modules pick them in
  StellarSolver's built-in profiles copied into `solverprofiles.h`, and only `ostsolverhost` links the
  library, and dummy, which holds a `Solver` of its own: ostserver and no module's worker map
  StellarSolver, wcslib nor Qt Widgets, nor gsl but the workers of focus and the guider, which call it;
  what each patch moved, M6 before and after, in [its README](upstream-patches/13-extract-without-solving/README.md);
- **L12** (`12-preview-on-demand/`, the preview on demand, #488): `imgparms.preview`, a profile setting
  on by default, given to the inspector, focus and the navigator; off, a module decodes its frames
  without their histogram nor their `QImage` — their headers, their debayer and the statistics the
  cores read kept — and publishes the same values without writing any image; what each patch moves,
  the test and the part that prove it, M7 with the preview off, in
  [its README](upstream-patches/12-preview-on-demand/README.md);
- **L16** (`16-thin-worker-host/`, the thin host, #491): a module's worker runs in `ost-worker`, an
  executable of its own installed beside ostserver, which links neither Qt WebSockets, nor Qt Xml, nor
  avahi, nor any module, and holds none of the controller's resources; nine of the fifteen modules
  under `QCoreApplication`, those that draw nothing; without the host, no module loads and the log
  names the path looked for — each worker maps 4 or 5 libraries fewer, and with the fifteen modules OST's processes take 149.4 MB of PSS instead of 150.2 as the bench builds, 255.5 instead of 258.2 as the package links: a thin gain, measured as it is, in
  [its README](upstream-patches/16-thin-worker-host/README.md);
- **the disappearances and the restart** (#493): L6.1, L6.5, L6.2 and L6.7 of the lot L6
  ([its README](upstream-patches/06-restart-without-repair/README.md)): the modules told of a module's
  disappearance, the sequencer and the planner ending in error on it under their delays, a request
  without a target answered to its sender, a fallen module restarted by the controller on its current
  profile, its backoff and its cap: the policy and its reasons are written there;
- **the heartbeat, and what happens to a worker** (#599): L6.8 and L6.11 to L6.14 of the lot L6
  ([its README](upstream-patches/06-restart-without-repair/README.md#the-heartbeat-a-workers-output-and-its-start)): a
  worker whose event loop is held 30 s killed, its end a fall that L6.7 restarts, the period and the deadline
  defined once in OST's envelope (its version 4); a test hook that silences a slave, its worker alive, for the
  masters' delays; a worker's standard error in ostserver's log (O-060), a worker that does not start named there
  (O-061); the envelope's page and the contract's, in the five languages;
- **L15** (`15-front-on-demand/`, the front on demand, #498 and #502): a page loads its shell, then each screen and its
  libraries at their first opening, the planetarium in a module of its own, the sky's catalogue kept in the page,
  gzip in the site `postinst` installs, and no screen changes — 1 837 374 bytes a page instead become
  832 436, and 516 311 after gzip; what each patch moves, M9 before and after, its proof in a
  real browser, in [its README](upstream-patches/15-front-on-demand/README.md);
- **L17** (`17-workers-on-demand/`, the workers on demand, #497): a module marked « on demand » by its
  configuration or its `ML` has no process when it does nothing and comes back on an order of a master or
  a page; the mark in the configuration (`CONFIGURATIONS_ONDEMAND`), the rest and the wake, the values posed
  kept, the devices of the others left alone, each patch with its red proof, and the measure, in
  [its README](upstream-patches/17-workers-on-demand/README.md).
- **T6, the envelope between the core and the workers** (#531): L5.2, L5.3, L5.6 to L5.10 of the lot L5
  ([its README](upstream-patches/05-core-module-boundary/README.md)): what ostserver and a module's worker
  say to each other defined once (`src/moduleenvelope.h`), versioned (a worker of another version refused,
  loudly, and never restarted), and documented in OST's developer documentation, in its five languages; the
  payload of another module's event built once (O-036), what a module says before its connection kept
  (O-040), a DU that takes only the answer to its own request (O-039), each fix proved by a test hook of
  its own; the client protocol unchanged, message for message.
- **L14** (`14-sky-without-navigator/`, the sky without a navigator, #516): the position of the mount chosen, the location
  chosen and the GPS's time published by the GlobalDatastore, with no module loaded, in the controller, and a page that opens
  a sky on them without loading a navigator; what each patch moves, its proof in a real browser, and M5, M6 and M9, in
  [its README](upstream-patches/14-sky-without-navigator/README.md), which says why the GlobalDatastore, against
  `controller.cpp`'s comment that it should stay a plain store.
- **L5.4, the probe out of ostserver** (#533), and L5.11, its documentation, of the lot L5
  ([its README](upstream-patches/05-core-module-boundary/README.md#the-probe-out-of-ostserver-l54)): a library's
  description read by `ost-worker` in a process of its own, never by ostserver — at a cold start and at an `MR`
  ostserver maps no module library, and a library whose module crashes or hangs, or whose probe speaks another
  version of the envelope, is left unread, said as an error, without taking ostserver with it (O-037).
- **L5.12, the contract of a module** (#600), of the lot L5
  ([its README](upstream-patches/05-core-module-boundary/README.md#the-contract-of-a-module-l512)): a page beside
  Gehelem's module guide, in OST's five languages, which says what binds a module and the core as the series leaves
  it — what a module sees, its states, what the core guarantees and does not, what breaks the framework —, classifies
  each public and protected member of `Datastore`, `DBManager`, `Basemodule` and `IndiModule` as API or internal,
  states the version policy and that the code has no mechanism for it, and said where the guide no longer says what
  OST does; L5.14 (#608, [its README](upstream-patches/05-core-module-boundary/README.md#the-guide-corrected-l514))
  corrects those passages of the guide itself, in the five languages, `HelloMaster`'s example calling
  `listenToOtherModules()`, and the page no longer lists them.
- **L5.13, a client's dump before the events made meanwhile** (#607, O-098), of the lot L5
  ([its README](upstream-patches/05-core-module-boundary/README.md#a-clients-dump-before-the-events-made-meanwhile-l513)):
  what a client is sent while its DU is made over the workers' nested waits is kept and sent after its dump,
  which no longer puts back what those events changed — the part `relay`'s intermittent red.
- **L4** (`04-systemd/`, indiserver under systemd, #588): installed by its package, indiserver runs in a systemd unit of
  its own, `ostserver-indiserver.service`, which systemd starts again when indiserver dies and which ostserver drives:
  the front's start, stop and kill of indiserver (`YA`, `YZ`, `YT`) are `systemctl` calls a polkit rule allows
  ostserver's user, on that unit alone, and ostserver kills no process by its PID; the unit and ostserver read the
  FIFO's path from one file. Out of the package, ostserver keeps `--indiserver=Y` and `N`, without four defects:
  indiserver started inheriting nothing of ostserver (O-043), an adopted indiserver's end seen (O-044), indiserver's
  absence logged once per module (O-046), no driver started a second time on an indiserver that outlived ostserver
  (O-087, the base's own guard since `a0c97bde`, L4.4 retired at the move to `2579a243`). And L4.7 (#617), indiserver's
  FIFO held open by the controller, every command written through it: indiserver, which closes its FIFO and opens it
  again at each end of file, read one after each command, and a driver whose start fell in that gap was never started
  (« FIFO not available »), the cause of the starts `CI / ost-bench` lost now and then since `2579a243`. What changes
  for the user, the procedure that proves it under systemd on linbench, the starts' red and its proof, in
  [its README](upstream-patches/04-systemd/README.md).
- **L23** (`23-stacker-as-als/`, the stacker as ALS, #549): the first six of the seventeen patches with
  which als-app and linbench redid Gehelem's stacker on ALS's algorithms, after every other patch of the
  index: the alignment's stars detected as astroalign does (SEP called directly, over L13.5), ALS's point
  match with astroalign's triangles as its fallback, the debayer bilinear as ALS's or by superpixel (the
  property `debayer`), the stack saved at most every 5 s and 1.5 s after the last result, its copy for the
  post-processing only when no frame waits, the period of the file size check (the property
  `input.pollms`); what each computes is linbench's, its settings properties of the module, its proof a
  pass of the part `stacker`, its original and what the integration changed in
  [its README](upstream-patches/23-stacker-as-als/README.md). Our lots keep their guarantees.

**In the base, no longer in the series**: L9 (`09-live-stacker/`), Gehelem's branch 247, the live
stacking module and the resident image moved into `IndiModule`, merged into OST's `main` as !280
(`9d195676`); L22 (`22-module-library-descriptions/`), our #257 as OST merged it, !286 (`d2a08f4b`).
Their 32 commits are `excluded` lines of the index, each with the merge that carries it; their
directories keep their READMEs (their origin, what the bench measured with them) and no patch; their
identifiers stay reserved. What the bench judges of them, it judges in the base: the part `stacker`,
the warm start.

The other patches come with their tickets.

- **One directory per lot**, numbered in the order of presentation and named in English:
  `00-harness/`, `01-isolated-fixes/`, `02-module-indi-client/`, `03-shared-devices/`,
  `04-systemd/`, `05-core-module-boundary/`, `06-restart-without-repair/`,
  `07-out-of-process-modules/`, `08-service-classes/` — the lots set out for the start, provisional
  until the review of the series —, `09-live-stacker/`, Gehelem's branch 247 (in the base, no
  patch), and `10-module-event-relay/`, the first lot of the atomisation, `11-build-and-links/`,
  `12-preview-on-demand/`, `13-extract-without-solving/`, `14-sky-without-navigator/`, `15-front-on-demand/`, `16-thin-worker-host/`, `17-workers-on-demand/`, and
  `20-stacker-integrity/` and `21-stacker-continuity/`, our patches of the stacker (L10 to L19 are the atomisation's),
  `22-module-library-descriptions/`, upstream's !286 (in the base, no patch), and `23-stacker-as-als/`, the stacker
  ported from ALS by als-app and linbench (its originals under `orig/`, files that are no patch of the series). In a lot, the
  patches are numbered from 01: `Lx.y` is the patch `yy-<name>.patch` of the lot `x`, an identifier
  that does not change and is cited everywhere.
- **The index, `upstream-patches/index.txt`, is the only source of the order and of the
  dependencies.** One line per lot (`lot <Ln> <directory>`), then one per patch, in the order of
  application: `patch <Lx.y> <Lx> <dependencies> <file>`, the dependencies being identifiers placed
  before it, separated by commas, or `-`. The order follows the dependencies, not the lots' numbers
  (the patches of L2 and L6 will need L7's). A commit kept out of the series is listed there too,
  never applied: `excluded <commit> <reason>`. The head of the file says it again.
- **The bench applies the series in the index's order**, by `git am` on the pinned commit
  (`series.py apply`), never in the order of the files' names. The commits keep their author; the
  committer is `ost-bench`.
- **A patch that changes a measured behaviour changes its expectation in the same commit**
  (`expectations.json`): the drops and the images below are today's behaviour, the reference the
  patches will move.

**The proof**, `series.py prove`, at every run of `CI / ost-bench`, after the source and before the
build. It proves, and fails the job on the first that is missing, naming the case and the patch
(`series: FAILED (b) L2.1 (02-module-indi-client/01-….patch): …`):

- **(d) the index is coherent**, checked first: each patch has its file, in its lot's directory,
  under its number; no `.patch` file and no directory outside the index; no dependency on an
  identifier that is absent, in a cycle, or placed after; no patch is a commit the index excludes;
  and when a patch's message has `Depends on:` lines, they say what the index says (an imported
  commit has none: its author's message is not rewritten);
- **(a) the series applies stacked**, in the index's order (`git am`);
- **(b) each patch applies alone** on the base and the closure of its declared dependencies
  (`git am`);
- **(c) each patch that declares no dependency applies at each position**: before each patch of the
  series and after the last (`git apply --check`), the stack being the series without it and without
  what depends on it;
- **(e) the `index a..b` lines chain on the stack**, checked while (a) stacks the series (#615): for each
  file a patch changes, `a` is the blob the stack has before it — the base's, or the one the patch before
  it that touched the file produced; none for a file it creates — and `b` the blob applying it gives.
  `git am` applies by context, so a patch whose blobs are another stack's still applies: only this case
  sees it. A patch written on the base and its dependencies ([below](#adding-a-patch)) is regenerated on
  the stack (`git format-patch` of its commit there) before it enters the series; so is every patch after
  it that touches one of its files, its hunks unchanged.

It proves **application**, in a worktree of OST at the pinned commit; it does not build each patch
alone. That campaign — each patch alone built and through the bench, about 11 minutes each — is
played before the presentation, not at every run.

**The proof proves its failures too**: before OST is fetched, the job plays `series.py selftest`.
On example patches it makes with `git format-patch` against a small repository it builds (not
OST), the proof must pass on a correct series — L7.1, then L2.1 that needs it, placed before it by
its name, one commit excluded — and `apply` must follow the index's order; and it must fail, on the
case expected, for each of these series: a patch that does not apply on the stack (a); a patch that
needs another without declaring it (b); a patch that does not apply at a position, its context
taking another's line (c); a dependency on an absent identifier, a patch file outside the index, a
`Depends on:` line contrary to the index, a dependency placed after, a cycle, a patch without its
file, an excluded commit in the series (d); a patch whose index line names another blob than the
stack's, which applies all the same (e). A case that passes green fails the job.

### Adding a patch

1. **Write it on the base and its dependencies**: a clone of OST at the pinned commit
   ([by hand](#the-proof-alone)) with only the patches it declares as dependencies applied, so that
   its context is base text; a commit there, `git format-patch -1`. The proof then checks it on the
   stacked series and at every position (`bench.sh source` leaves the stacked series in
   `/tmp/ost-bench/ostserver`).
2. **The file in its lot**: `upstream-patches/<lot>/<yy>-<name>.patch`, `yy` the next number of the
   lot, `<name>` in English, lower case and hyphens.
3. **Its line in the index**, at its place in the order of application: after its dependencies,
   which are only real shared bricks — code it needs to work, never the text a hunk would take as
   context.
4. **Its message, in OST's upstream form**: in English; a subject `zone: imperative in lower case`
   (`zone` being `front`, `debian`, a module's name, `render`, `cmake`, `packaging`…) or one
   sentence in the imperative, capitalised, without prefix (upstream's median subject: 56
   characters); a body with **Problem**, **Root cause**, **Fix**, **Verification** (Verification: what the
   bench shows, the expectation it moves, the stacks proved); then the lines `Lot: Lx` and one
   `Depends on: Lx.y <lot>/<yy>-<name>.patch (the brick)` per dependency, or `Depends on: none`.
5. **The expectations it moves**, changed in the same commit (`expectations.json`): the bench must
   fail without the patch — say in its message which expectation fails without it.
6. **Proved**: `bench.sh` green with the patch, the proof included.

A correction to a patch is folded into it (the file regenerated, the proof played again), never
stacked as a patch of correction; a new defect found in review is a patch of its own.

### Placing a patch

What makes « each patch applies alone, at any position » hold is where its hunks are, more than
the discipline of dependencies: a hunk applies only if its context lines are intact.

- **Never insert at the end of a file** (nor at the end of a class, a chapter, a list): it is the
  point every patch takes, so the one none may take.
- **In a JSON of properties** (the modules' `*.json`), an added key is never the last: it goes
  between two upstream keys, and the trailing comma of the last one is never touched.
- **A hunk never takes the text of another patch of the series as context**: every context line is
  base text, at least three lines of base separate what one patch changes from what another
  changes, and two patches never insert at the same point. The exception: a patch may take the
  text of a dependency it declares.
- The shared files of OST, with their free insertion points, are to be counted as patches come
  (candidates: `src/controller.cpp`, `libs/basemodule.*`, `libs/indimodule.*`, the modules' JSON,
  the translations, `debian/`, `documentation/`): a rule found on one of them is written here.
- **`CMakeLists.txt`** (the rule of the lot L11, the first to share it widely). OST's build is one
  file, and its targets' link lists look alike — `ostindimodule`, `Qt::Core`, `Qt::Concurrent`,
  `Qt::Widgets`… in each module —, so a hunk anchors only on what names its target:
  - **three lines of context, never fewer**: L11 first tried one (`git format-patch -U1`), to put
    two patches one line apart in `ostbasemodule`'s list; git applied the line added to focus's list
    in the INDI panel's, and the inspector's in BlindPEC's, where the same two lines stood (trial run
    3938: focus and the inspector built without their symbol). The proof did not see it: it proves
    that a patch applies, not where;
  - **a line added to a target's link list goes right after its first item**, the line after
    `target_link_libraries(<target> PRIVATE`, so that the target's name is in the context;
  - **the link list of a shared target** (`ostbasemodule`, `ostindimodule`, `ostserver`) **takes
    at most one patch's change within three lines**: two patches that move two third parties out of
    the same list one line apart cannot both apply alone (L11.3 and L11.4 in `ostbasemodule`'s);
  - **a new target goes before a module's banner** (`# Dummy module`), and a block that completes
    `ostserver` right after its `add_executable(...)`: never next to the `add_dependencies(...
    generate_version)` lines, which Gehelem's stacker commented out and back (L9.3 and L9.27, in the base
    since `9d195676`).

### An upstream commit, imported

A commit of Gehelem's (a branch of OST's forge or of `github.com/gehelem/OST`) taken into the
series:

- **its author, its date and its message are kept**: `git format-patch` of the commit rebased on
  our base, never rewritten; its message carries no `Lot:` nor `Depends on:` line — the index holds
  its lot and its dependencies;
- **a note added at the end of its message says what the rebase changed** (the conflicts and how
  they were resolved, or « rebased on e2f899ba without change »), as its last paragraph but its
  trailers: a `Changelog:` line stays last, since OST's forge builds its release notes only from
  the trailers of a message's last paragraph (`CI/CI-upload-release-tag.sh`); a move of the base
  writes the note again, for the new base, keeping what the former note said that is still true;
  **a commit merged upstream that applies on our base as it is** is not rebased: its file is
  `git format-patch` of the upstream commit itself, its message untouched, no note (L22, !286: the
  architect's decision of #533, so that the series' realignment on OST's head finds the very commits
  upstream has, and takes them out — which the move to `e2f899ba` did, #545);
- **a commit whose matter is already in the base is excluded**, never applied: its line in the index
  is `excluded <its commit> <reason>`, the reason naming the commit of the base that carries it. The
  proof fails if a patch of the series is that commit. A commit in the base under its own id is
  excluded by that id, found by its patch-id (`git patch-id --stable`), not by the `From` line of its
  file, which is the id of the commit the file was made from (L9, L22).

### The proof, alone

Anywhere with git and python3 (standard library), from the repository's root, as the job plays it.
The self-test, a few seconds:

    python3 -I 5_App/ost/series.py selftest

The proof against OST, on a repository at the pinned commit (`upstream.txt`), taken from the
workshop's copy of OST by `source.sh`, which checks the copy and the commit's archive (from the
repository's checkout, which it reads the branch `workshop` of; or, with the copy on disk,
`OST_BENCH_BUNDLE=<the copy>` before it):

    bash 5_App/ost/source.sh /tmp/ost /tmp/ost-work
    python3 -I 5_App/ost/series.py prove --series 5_App/ost/upstream-patches --repo /tmp/ost --base 2579a243f75a1b4e11b73bcf240d74723510c8a2

then `series.py apply --series 5_App/ost/upstream-patches --repo /tmp/ost` to apply it there, in
the index's order. In the job's image, `bench.sh source` plays all of it.

### The move to e2f899ba

The series moved from `869b8783` (OST 0.0.24) to `e2f899ba` (OST's `main` on 2026-11-11, 212 commits
later) in #545 and #546, whole, before the series of the stacker is put on it. Each of the 121
patches of the index then became one of three things, and one patch was added:

- **ported**, under the same identifier: without change (its hunks as they were, the file kept); by
  3-way (the same lines added and removed, its context moved); conflict resolved (the files and how);
  reduced (what left the patch, and the upstream commit that took its object);
- **excluded**: an upstream commit in the base, under its own id (L9, L22), an `excluded` line of the
  index naming the merge that carries it ([above](#an-upstream-commit-imported));
- **retired**: a patch of ours whose matter is in the base, or whose object left it; its lot's README
  names the upstream commit. Its identifier is never used again;
- **added**: a patch of ours the move made necessary, under a new identifier (L2.9 and L2.10,
  defects of the base the bench caught).

87 ported, 32 excluded, 2 retired (L11.7 in #545; L1.5 in #546), and 2 added (L2.9, #546; L2.10,
#547): the index holds 89 patches. A dependency on an identifier that left the series is removed from the index and
from the patch's `Depends on:` lines (`none` when nothing is left); such a patch is then proved alone
on the base and at every position. The order of the index did not change; L2.9 is placed after L2.3,
its sibling for the modules, and L2.10 after it; neither needs anything. The red proofs of the lots were not played again on
`e2f899ba`: they stay as they were written, on `869b8783`; the bench on `e2f899ba`, its expectations
unchanged but where an upstream commit is cited, proves what each patch keeps. L2.9 and L2.10, new,
have their own (trial run 4956, job `l29`; trial run 4972, jobs `without` and `with`).

**What the move changed in the bench**, each change in a commit that names its upstream commit:

- **BlindPEC left OST's tree** (`25ad450c`), and its link line with it: the part `links` no longer reads
  it, nor expects it.
- **The controller follows INDI's drivers through a client of its own**, `IndiBusClient` (`13d54d53`):
  one connection more in ostserver, in the nominal state (`controller_indi_clients`) and in every
  `ost_indi_connections`, 3 then 4. On the base alone, that client never joined an indiserver again
  once one had died: libindi leaves its `isServerConnected()` true, the root cause L2.3 names for the
  modules, so `_indiBusRetryTimer` never called `connectServer()` again (after `YA` and `YK`, 3
  connections instead of 4, `drops.indiserver.remedies`). A break of the base, not a change of it: the
  expectation stays, and **L2.9 fixes it** ([L2's README](upstream-patches/02-module-indi-client/README.md)),
  red without it (trial run 4956). With it, the bus client empties the controller's list of drivers at
  every death of indiserver, and **L1.5 is retired**
  ([L1's README](upstream-patches/01-isolated-fixes/README.md)).
- **indiserver no longer starts again a driver that dies** (`-r 0`, `4bc7849c`, on purpose): the
  bench starts again itself the driver it kills, by the line `start <driver>` in indiserver's FIFO,
  once the killed process is reaped ([the drops](#the-drops)), in the drop of the driver, in the
  part `position`, and in `plandelays`, once the planner's error is read, in place of its wait of 60 s
  for indiserver's restart. `drops.driver` keeps its expectations (a new `indi_simulator_telescope`, the mount
  connected again, the goto: L2.6's proof); `position` keeps `driver_restarted_new_pid`,
  `driver_reconnected_without_gesture` and `driver_back_goto_followed`, and plays the mount's
  disconnection and reconnection on its driver alive, before the kill.
- **The client flow** (`envelope.client_flow`, kind `d`): the dumps now carry
  `controllerdata.indiactivedrivers[].name` (`542a8b19`) and the GlobalDatastore's `infos.template`
  (`01809c1d`), changes of format, and the reference of the dumps is written again for them:
  `97fa4738c6f0695e` and `c25710a2ae0c4282`. Their shapes were not stable at first: over ten sets of the
  part on `e2f899ba` with the series (trial runs 4936, 4946, 4956 three times, 4960 four times; run
  4962), four gave `a2971809bbe543b4` and `a9884e277908cdcc`, the GlobalDatastore's lists
  `DRIVER_INTERFACE-CCD_INTERFACE` and `DRIVER_INTERFACE-FILTER_INTERFACE` empty through the whole
  sequence while the CCD Simulator was connected — a false state of OST, not a variation. **The cause is
  the base's** (`libs/indimodule.cpp`): libindi calls a module's `newDevice()` before any property of
  the device is defined, and the lists are refreshed there and on a `CONNECTION` that changes, never on
  one defined; since `13d54d53` the controller's bus client connects each device 300 ms after its
  driver registers, before the GlobalDatastore joins indiserver, so a device already connected when the
  GlobalDatastore discovers it is listed only by a later refresh — another device's `newDevice()`, or
  the one 500 ms after the connection. When the CCD's properties come later than that, as when its
  driver loads a saved configuration (the controller's `CONFIG_LOAD`; earlier parts of the bench leave
  one), nothing lists it: with the simulators' configurations saved, 11 sets of 12 end empty (trial
  run 4972, job `without`, the CCD's definitions 0.9 s after the GlobalDatastore's refresh). **L2.10
  fixes it** ([L2's README](upstream-patches/02-module-indi-client/README.md)): 12 sets of 12 filled,
  all `97fa4738c6f0695e` and `c25710a2ae0c4282`, in the same conditions (job `with`). Without saved
  configurations the CCD comes in time and every set is filled, with L2.10 or without it (trial runs
  4966 and 4968, 26 sets without it; 4971, 12 without and 12 with, under CPU load): the configuration
  the driver loads is what delays it.

- **The part `park`** (`closing_started`), red once in run 4962 of #546 and already in run 4895 on
  `869b8783`: **a race of the bench**, not a change of OST. Once ostserver is killed and started again,
  the restarted OST loads the weather station's saved configuration twice — the controller at the
  device's connection (`CONFIG_LOAD`, `13d54d53`), parkmanager at its start (`startup.confsatstart`,
  already on `869b8783`) — and the bench raised its alert as soon as parkmanager was back: a load that
  reaches the simulator after the alert puts its `WEATHER_CONTROL` back to the saved value, and the
  closing never starts. Watched by a client of the bench on the simulator (trial run 4977, eight
  passes of eight red): `Weather=1`, then 2 to 4 ms later « Loading device configuration... » twice,
  `Weather=0`. The bench now waits for both loads in the restarted ostserver's log, then a second,
  before its alert: six passes of six green, both loads seen before each alert (trial run 4981). No
  expectation changes. Since #559 it waits for the controller's load alone and holds its alert until the
  closing starts: parkmanager's own load may not come on a slow machine ([the machine's
  speed](#the-machines-speed)).

| Patch | File | Became | State |
|---|---|---|---|
| L7.1 | `01-dummy-crash-trigger.patch` | ported | without change |
| L7.2 | `02-process-isolation-poc-dummy.patch` | ported | conflict resolved, `CMakeLists.txt`, `src/controller.h`: the base's IndiBusClient (`13d54d53`) kept beside the worker's sources and include |
| L7.3 | `03-log-critical-crashed-module.patch` | ported | without change |
| L7.4 | `04-isolate-every-module.patch` | ported | without change |
| L7.5 | `05-forward-isolated-module-logs.patch` | ported | without change |
| L7.6 | `06-strtoextevent-qy-case.patch` | ported | 3-way |
| L7.7 | `07-resync-globaldatastore-mirror.patch` | ported | without change |
| L7.8 | `08-relay-globaldatastore-grid-reads.patch` | ported | without change |
| L1.5 | `05-clear-active-drivers-on-indiserver-death.patch` | retired (#546) | its matter is in the base: `Controller::onIndiBusDisconnected()` (`13d54d53`) empties the list when the bus client's connection drops, which with L2.9 it does at every death of indiserver (L1's README) |
| L2.1 | `01-blobs-on-capture-only.patch` | ported | without change |
| L2.3 | `03-reconnect-restarted-indiserver.patch` | ported | conflict resolved, `libs/indimodule.cpp`, `libs/indimodule.h`: the base has its own `serverDisconnected()` (`542a8b19`, the lists of devices emptied); the reconnection is written into it, its declaration moved to the public section |
| L2.9 | `09-reconnect-bus-client-to-restarted-indiserver.patch` | added (#546) | the controller's bus client (`13d54d53`) joined to a restarted indiserver; written on `e2f899ba`, red without it (trial run 4956, job `l29`) |
| L2.10 | `10-device-lists-on-definition.patch` | added (#547) | a module's lists of devices refreshed when a device's `CONNECTION` or `DRIVER_INFO` is defined: a device the controller's bus client (`13d54d53`) connected first was listed by chance; written on `e2f899ba`, red without it (trial run 4972, job `without`) |
| L2.4 | `04-indi-client-for-device-modules.patch` | ported | without change |
| L2.6 | `06-reconnect-returning-device.patch` | ported | without change |
| L6.6 | `06-worker-without-inherited-descriptors.patch` | ported | without change |
| L5.1 | `01-save-isolated-modules-with-profile.patch` | ported | without change |
| L1.1 | `01-navigator-fail-capture-without-abort.patch` | ported | without change |
| L1.2 | `02-allsky-exposure-delay-from-envelope.patch` | ported | without change |
| L1.3 | `03-solver-log-without-fixed-path.patch` | ported | without change |
| L1.6 | `06-guide-log-file-of-its-own.patch` | ported | 3-way |
| L1.7 | `07-navigator-solver-log-per-module.patch` | ported | without change |
| L2.5 | `05-element-value-mutex.patch` | ported | without change |
| L9.1 | `01-stacker-module-skeleton.patch` | excluded `7ddec78c` | in the base, merged by `9d195676` (!280) |
| L9.2 | `02-thread-per-stage-pipeline.patch` | excluded `87db23b4` | in the base, merged by `9d195676` (!280) |
| L9.3 | `03-disable-generate-version.patch` | excluded `0bce4dcc` | in the base, merged by `9d195676` (!280) |
| L9.4 | `04-ingestion-and-play-pause-stop.patch` | excluded `c6d594f1` | in the base, merged by `9d195676` (!280) |
| L9.5 | `05-fits-extension-case-insensitive.patch` | excluded `f882e179` | in the base, merged by `9d195676` (!280) |
| L9.6 | `06-incremental-stacking-stage.patch` | excluded `62b57ae6` | in the base, merged by `9d195676` (!280) |
| L9.7 | `07-save-stack-to-fits.patch` | excluded `d40364c6` | in the base, merged by `9d195676` (!280) |
| L9.8 | `08-log-stack-statistics.patch` | excluded `b268c6d8` | in the base, merged by `9d195676` (!280) |
| L9.9 | `09-reset-accumulator-on-stop.patch` | excluded `3516fe5d` | in the base, merged by `9d195676` (!280) |
| L9.10 | `10-preview-stats-and-default-stretch.patch` | excluded `d9275618` | in the base, merged by `9d195676` (!280) |
| L9.11 | `11-skip-discarded-stats-on-ingestion.patch` | excluded `f9fab55a` | in the base, merged by `9d195676` (!280) |
| L9.12 | `12-sep-and-opencv-alignment.patch` | excluded `18232d57` | in the base, merged by `9d195676` (!280) |
| L9.13 | `13-cache-alignment-reference.patch` | excluded `0461a0d2` | in the base, merged by `9d195676` (!280) |
| L9.14 | `14-stack-reread-race.patch` | excluded `bc751919` | in the base, merged by `9d195676` (!280) |
| L9.15 | `15-skip-header-lookup-on-reread.patch` | excluded `e7399d86` | in the base, merged by `9d195676` (!280) |
| L9.16 | `16-log-detection-and-rejection.patch` | excluded `1ccc8726` | in the base, merged by `9d195676` (!280) |
| L9.17 | `17-queue-depths-in-status.patch` | excluded `2fb5bad4` | in the base, merged by `9d195676` (!280) |
| L9.18 | `18-sep-triangle-matching.patch` | excluded `e4250cca` | in the base, merged by `9d195676` (!280) |
| L9.19 | `19-alignment-config-on-play.patch` | excluded `661d764b` | in the base, merged by `9d195676` (!280) |
| L9.20 | `20-tighten-triangle-tolerance.patch` | excluded `33f47f46` | in the base, merged by `9d195676` (!280) |
| L9.21 | `21-drop-inlier-ratio.patch` | excluded `b01b3814` | in the base, merged by `9d195676` (!280) |
| L9.22 | `22-stop-scanning-triangles.patch` | excluded `64490fc2` | in the base, merged by `9d195676` (!280) |
| L9.23 | `23-stacker-front-screen.patch` | excluded `0e227153` | in the base, merged by `9d195676` (!280) |
| L9.24 | `24-checkdebayer-use-after-close.patch` | excluded `11a336bb` | in the base, merged by `9d195676` (!280) |
| L9.25 | `25-debayer-hot-pixels-master-dark.patch` | excluded `a3e5f5fd` | in the base, merged by `9d195676` (!280) |
| L9.26 | `26-keep-blob-header-records.patch` | excluded `384303f6` | in the base, merged by `9d195676` (!280) |
| L9.27 | `27-enable-generate-version.patch` | excluded `50c53c4f` | in the base, merged by `9d195676` (!280) |
| L9.28 | `28-preview-stretch-mode.patch` | excluded `01ce80c3` | in the base, merged by `9d195676` (!280) |
| L9.29 | `29-split-image-and-imgparms.patch` | excluded `c4ab4e39` | in the base, merged by `9d195676` (!280) |
| L9.30 | `30-resident-image-in-indimodule.patch` | excluded `1f1a49c5` | in the base, merged by `9d195676` (!280) |
| L6.3 | `03-sequencer-delays-on-guide-and-star-detection.patch` | ported | without change |
| L6.4 | `04-planner-delays-and-slave-errors.patch` | ported | without change |
| L6.9 | `09-parkmanager-keep-mode-and-phase.patch` | ported | without change |
| L10.1 | `01-device-lists-only-on-change.patch` | ported | conflict resolved, `libs/indimodule.cpp`: `refreshDeviceslovs()` as `542a8b19` rewrote it, every list empty while not connected, kept |
| L10.2 | `02-no-list-change-to-workers.patch` | ported | without change |
| L10.3 | `03-events-only-to-listeners.patch` | ported | without change |
| L2.7 | `07-images-only-through-own-captures.patch` | ported | without change |
| L2.8 | `08-close-reception-on-failed-exposure.patch` | ported | without change |
| L1.8 | `08-planner-slave-default-planner.patch` | ported | without change |
| L1.9 | `09-sequencer-rms-alert-in-arcsec.patch` | ported | without change |
| L20.1 | `01-drop-in-flight-frame-on-stop.patch` | ported | without change; dependency on L9.9 removed |
| L20.2 | `02-raw-blob-to-pre-processing.patch` | ported | without change; dependency on L9.25, L9.26 removed |
| L20.3 | `03-reject-other-size-before-alignment.patch` | ported | without change; dependency on L9.12, L9.26 removed |
| L21.1 | `01-latest-result-only.patch` | ported | without change; dependency on L9.2, L9.7, L9.10, L9.14 removed |
| L21.2 | `02-drop-frame-a-stage-throws-on.patch` | ported | without change; dependency on L9.2, L9.13 removed |
| L21.3 | `03-renew-blob-subscription.patch` | ported | without change; dependency on L9.4 removed |
| L21.4 | `04-close-fits-on-failed-save.patch` | ported | without change |
| L11.1 | `01-release-without-build-type.patch` | ported | without change |
| L11.2 | `02-indi-client-only.patch` | ported | without change |
| L11.3 | `03-imagequality-out-of-the-base.patch` | ported | conflict resolved, `CMakeLists.txt`: `fileio` moved to `ostindimodule` by `74d2dafb` |
| L11.5 | `05-zeroconf-option.patch` | ported | without change |
| L13.1 | `01-solver-out-of-the-base.patch` | ported | conflict resolved, `CMakeLists.txt`: context only (`74d2dafb`, the guide log of `efb08b73`); dependency on L9.30 removed |
| L13.2 | `02-sep-star-extractor.patch` | ported | conflict resolved, `src/modules/guider/guider.h`: the includes of `efb08b73` kept |
| L13.5 | `05-stacker-sep-star-extractor.patch` | ported | without change; dependency on L9.22 removed |
| L13.6 | `06-phd2-log-analysis-out-of-the-base.patch` | ported | conflict resolved, `CMakeLists.txt`: the guide log of `efb08b73` kept in `ostbasemodule`; reduced, its hunk on `ostblindpec` gone with BlindPEC (`25ad450c`) |
| L13.7 | `07-no-qt-widgets.patch` | ported | reduced: its hunk on `ostblindpec`'s link list gone with BlindPEC (`25ad450c`) |
| L11.6 | `06-inspector-opencv-components.patch` | ported | without change |
| L11.7 | `07-blindpec-opencv-components.patch` | retired | its object left the base: BlindPEC, gone to ost/ostmodules (`25ad450c`) |
| L12.1 | `01-decode-without-preview.patch` | ported | without change; dependency on L9.28 removed |
| L12.2 | `02-preview-profile-setting.patch` | ported | without change; dependency on L9.30 removed |
| L12.3 | `03-inspector-without-preview.patch` | ported | without change |
| L12.4 | `04-focus-without-preview.patch` | ported | without change |
| L12.5 | `05-navigator-without-preview.patch` | ported | without change |
| L16.1 | `01-worker-host.patch` | ported | conflict resolved, `CMakeLists.txt`: the base's IndiBusClient (`13d54d53`) kept among ostserver's sources |
| L16.2 | `02-core-application.patch` | ported | without change |
| L6.1 | `01-announce-removal-to-modules.patch` | ported | without change |
| L6.5 | `05-masters-end-on-lost-slave.patch` | ported | without change |
| L6.2 | `02-answer-request-without-target.patch` | ported | without change |
| L6.7 | `07-restart-fallen-worker.patch` | ported | conflict resolved, `src/controller.cpp`: `rememberLastConfiguration()` of `92aba19b` kept beside the restart |
| L15.1 | `01-screens-on-demand.patch` | ported | conflict resolved, `front/js/app.js`, `front/js/templates/index.js`: on the focused backend's client of #256 (`ab151ede`, `fb564129`); GlobalDatastore's screen (`cc6b6565`) a loader of the registry; dependency on L9.23 removed |
| L15.2 | `02-sky-screen.patch` | ported | conflict resolved, `front/js/templates/navigator.js`, `front/js/sky-screen.js`: the planetarium moved as `fb564129` left it, `client.mediaBaseUrl` of #256 |
| L15.3 | `03-chart-libraries-on-demand.patch` | ported | 3-way |
| L15.4 | `04-sky-catalog-kept.patch` | ported | without change |
| L15.5 | `05-gzip-static-files.patch` | ported | without change |
| L15.6 | `06-home-cards-from-screens.patch` | ported | conflict resolved, `front/js/views.js`: the cards of #256 kept |
| L15.7 | `07-zeroconf-native-only.patch` | ported | 3-way |
| L14.1 | `01-gps-reading-guarded.patch` | ported | without change |
| L14.2 | `02-mount-position.patch` | ported | conflict resolved, `src/globaldatastore.cpp`: the template metadata of `01809c1d` kept |
| L14.3 | `03-location-chosen.patch` | ported | without change |
| L14.4 | `04-choices-kept.patch` | ported | without change |
| L14.5 | `05-gps-time.patch` | ported | without change |
| L14.6 | `06-sky-screen.patch` | ported | conflict resolved, `front/js/app.js`, `front/js/sky-screen.js`, `front/js/templates/index.js`, `front/js/views.js`, `front/js/templates/sky.js`: the sky, a view of the focused backend (#256) |
| L17.1 | `01-dump-survives-a-worker-falling.patch` | ported | without change |
| L17.2 | `02-on-demand-mark.patch` | ported | conflict resolved, `libs/dbmanager.h`: `deleteDbConfiguration()` of `f39eca5f` kept |
| L17.3 | `03-modules-report-their-state.patch` | ported | reduced: its hunk on `src/modules/blindpec/blindpec.cpp` gone with the file (`25ad450c`) |
| L17.4 | `04-rest-and-wake.patch` | ported | 3-way |
| L17.5 | `05-keep-posed-values.patch` | ported | without change |
| L17.6 | `06-no-device-config-on-wake.patch` | ported | without change |
| L17.7 | `07-focus-idle-after-abort.patch` | ported | without change |
| L5.2 | `02-one-other-module-event-payload.patch` | ported | without change |
| L5.3 | `03-one-versioned-envelope.patch` | ported | 3-way |
| L5.6 | `06-hook-delayed-worker-connection.patch` | ported | without change |
| L5.7 | `07-keep-messages-before-connection.patch` | ported | without change |
| L5.8 | `08-hook-late-first-dump-answer.patch` | ported | without change |
| L5.9 | `09-dump-answer-to-its-request.patch` | ported | without change |
| L5.10 | `10-envelope-documented.patch` | ported | without change |
| L22.1 | `01-module-library-descriptions-in-the-database.patch` | excluded `681164ed` | in the base, merged by `d2a08f4b` (!286) |
| L22.2 | `02-module-library-descriptions-documented.patch` | excluded `5a48232c` | in the base, merged by `d2a08f4b` (!286) |
| L5.4 | `04-probe-in-a-worker.patch` | ported | 3-way; dependency on L22.1 removed |
| L5.11 | `11-probe-documented.patch` | ported | without change |

### The move to 2579a243

The series moved from `e2f899ba` to `2579a243` (OST's `main` on 2026-11-22, 0.0.25+git340, 183 commits
later) in #613, whole, before the tickets of the core that touch the files the base changed most
(`libs/indimodule.cpp`, 1 431 lines more, `src/controller.cpp`, 562): Gehelem centralised StellarSolver in
`IndiModule` (`findStars()`, `solveField()`), then moved its work into a process of each module's,
`ostsolverhost` (`7ad7b478` and its followers). The architect's measure of the move, on the text alone
(the workshop's `plans/rebase-2579a243.md`), gave 49 patches clean, 12 by 3-way and 52 failures, most of
them a cascade behind three conflicts of juxtaposition (L7.4, L16.1, L17.4). The series was ported
commit by commit, each patch cherry-picked from the series stacked on `e2f899ba` onto the series stacked
on `2579a243`, so that every 3-way had its exact ancestor; each file was then written again by
`git format-patch` from that stack, so that its `index` lines name objects of the stack. Each patch's
message ends with a note « Rebased on 2579a243 » that says what the move changed, before its `Lot:` and
`Depends on:` lines (an imported commit of L7: its note of the move before, written again, its
`Changelog:` trailer last). The statuses are those of [the move to e2f899ba](#the-move-to-e2f899ba).

The decisions the move followed (the architect's, 2026-11-23):

- **L13 follows the base's direction.** Focus, the guider, the inspector and the sequencer no longer hold
  L13.2's extraction in their process: they pass by `findStars()`, as upstream migrated them (`0e3928c2`,
  `33d3264c`, `6ed1fb94`, `40d2cb1d`). The rest of the lot follows as far as the base allows: L13.1 only
  takes the solver out of `ostbasemodule` (`ostindimodule` links StellarSolver, which `findStars()` and
  `solveField()` call), L13.2 keeps the target `sep`, `StarExtractor` and `ostextractor`, which the
  stacker uses. The lot's object, a module that only extracts stars loading no StellarSolver, was not
  reached at the move; #615 wrote the lot again on this base, in the base's direction, with L13.8
  ([its README](upstream-patches/13-extract-without-solving/README.md)).
- **The stacker is a module like the others** (the human's decision of 2026-11-23): L20, L21 and L23 are
  ported as they are, and what L23.1 and L23.2 take of L13 (L13.2's target `sep`) stays.
- **What upstream did in substance is retired or reduced**, with the upstream commit and the line that
  shows it: L1.1, L1.3, L1.7 and L4.4 retired, as the measure read them; L2.3 and L4.3 reduced. The reading
  of each against the base retired L2.6 too: the base connects a device whose driver comes back in every
  module (`2e1736d0`), and the series without L2.6 keeps the drop of the mount's driver green (trial run
  5929, job `l26`). The table below gives each one's line.
- **The module the base added, dofassistant** (`71099784`), follows the cut of the series as every module
  does, its function unchanged: it no longer opens the reception of its camera's images itself (L2.7), it
  is hosted under `QCoreApplication` (L16.2), it says that it reports its state (L17.3), and its link list
  names no Qt Widgets (L13.7). It calls `fileio`'s methods on its frames: its host loads `libosttools.so`
  before it, as for every such module (L11.8), and it links nothing more.

**108 ported, 5 retired** (L1.1, L1.3, L1.7, L2.6, L4.4), **1 added** (L2.11, a defect of the base the bench
caught, written on the base alone, as L2.9 and L2.10 were at the move to `e2f899ba`): the index holds 109 patches, its 34
`excluded` lines unchanged. L4.5's dependency on L4.4 and L17.4's on L2.6 are removed from the index and from
their messages; the order of the index did not change. The red proofs of the lots were not played again on `2579a243`: they
stay as they were written; the bench on `2579a243`, its expectations unchanged but where an upstream
commit or the decision on L13 is cited, proves what each patch keeps: every part the job plays green, the proof
included, in 2 607 s, the bench 2 320 s of it (trial run 5934, under the job's 75 minutes).

**What the move changed in the bench**, each change citing its upstream commit:

- **StellarSolver in every process again**: `IndiModule::findStars()` and `solveField()` write their parameters
  with StellarSolver's `convertToMap()` (`solverhostprotocol.h:108-116`, `7ad7b478`), so `ostindimodule` links
  StellarSolver, and ostserver and every module's worker map `libstellarsolver6`, `libwcs`, `libgsl` and
  `libQt6Widgets` (trial run 5926): `nominal.libraries`, `links.libraries`, `links.linked` and
  `probe.cold`, `probe.mr`, `probe.warm` (`ostserver_watched`) written again, on the decision on L13 of the move;
  and written again by #615, L13.8 taking StellarSolver out of `ostindimodule`
  ([the libraries of each module's worker](#the-libraries-of-each-modules-worker)).
- **The solver's process, built and installed beside the host**: `IndiModule` starts `ostsolverhost` from the
  directory of its executable (`indimodule.cpp:1855`, `7ad7b478`). `bench.sh` builds it (`OST_TARGETS`), and
  `bare_bin()` copies it beside the host of a part's own directory: without it, a worker started from there
  never had its stars nor its solution (trial run 5926: `plandelays`, `ondemand`). `bench.sh` builds
  `ostextractor` too, which no module of the bench links any more, for the comparison of the stars.
- **The mount's position read where the base publishes it**: the navigator's `mountposition` is gone
  (`aa1a7f63`); `ost_client.mount_position()` reads the navigator's mirror of its mount's
  `EQUATORIAL_EOD_COORD` (`giveMeMountControls()`, `<mount>EQUATORIAL_EOD_COORD`, `RA`, `DEC`), every part that
  waits for the navigator to see the mount with it. The GlobalDatastore's `mountposition` (L14.2) is not touched.
- **The navigator's capture that cannot start** (`navfail`): L1.1 retired, the part reads the base's lines of
  the failure (`18950bcd`), its expectations unchanged.
- **The solver logs** (`logs`): each module that extracts or solves logs to `<webroot>/<module>_solver.log`
  (`7ad7b478`): the inspector's shot leaves `Inspector_solver.log` beside the two navigators'
  (`logs.navigator_solver_logs`).
- **A star detection that never answers** (`seqdelays`, FindingStars): the extraction is no longer a thread of
  the sequencer's worker but its `ostsolverhost` (`7ad7b478`, `40d2cb1d`), where ptrace held nothing (trial run
  5926): the bench gives the part's directory a solver that reads the requests and answers none, and reads that
  the sequencer's worker started it (`seqdelays.findingstars.detection_held`, `threads_held` before); L6.3's
  delay ends the sequence in error, `FindStarsTimeout`, as before (trial run 5929).
- **The inspector's stars** (`stars`): the inspector extracts with the profile its parameters name
  (`sepprofile`, « 7-MidSizedStars » by default, `b3a39ac1`), 32 stars of the field instead of 40 (trial run
  5926); the part sets it to « 1-Default », the parameters it compares with, and the inspector agrees with
  StellarSolver's stars again (trial run 5929).
- **The package** (`package`): the base writes ostserver.service's user in a drop-in (`5c23a681`), and L4.6
  indiserver's in its own: the part plays the drop-in each script writes, as it plays its `sed` lines, its
  expectations unchanged.
- **The client flow** (`envelope.client_flow`): the inspector has elements more in `parms`, `hfrlayout` and
  `triangleangle` (`081e0ed1`), and in `parameters`, `sepprofile` (`b3a39ac1`): its event of `parms` and the
  dumps have other shapes, the same in three runs (trial runs 5926, 5929, 5930), and the reference is written
  again for them: `f9a80ac57b67fbbc`, and `6b5a8c4c00e28524` and `f4ca62bd650d9220`.
- **The planner on its sequencer silenced** (`plandelays`): the series moved, before L2.11, the case ended on the former
  capture's watchdog (`ad8ed08b`), before the silence, `sequenceerror` (trial run 5930): a break of the base,
  not a change of it: the expectation stays, and **L2.11 fixes it**
  ([L2's README](upstream-patches/02-module-indi-client/README.md)).

| Patch | File | Became | State |
|---|---|---|---|
| L7.1 | `01-dummy-crash-trigger.patch` | ported | 3-way: src/modules/dummy/dummy.json, its keys renamed by 97602179 |
| L7.2 | `02-process-isolation-poc-dummy.patch` | ported | without change |
| L7.3 | `03-log-critical-crashed-module.patch` | ported | without change |
| L7.4 | `04-isolate-every-module.patch` | ported | conflict resolved, `libs/indimodule.cpp`, `onExternalEventIndi()`: the crash test first, then the base's forwarding of the mirrored controls (`9e4d36c3`, `dd50a293`, `5fa54295`) |
| L7.5 | `05-forward-isolated-module-logs.patch` | ported | without change |
| L7.6 | `06-strtoextevent-qy-case.patch` | ported | without change |
| L7.7 | `07-resync-globaldatastore-mirror.patch` | ported | without change |
| L7.8 | `08-relay-globaldatastore-grid-reads.patch` | ported | without change |
| L2.1 | `01-blobs-on-capture-only.patch` | ported | conflict resolved, `libs/indimodule.cpp`: `connectAllDevices()` as `249f184d` rewrote it, its `B_ALSO` removed; `libs/indimodule.h`: `mCaptureBlobs` beside `mIndiConnectFailureLogged`, `mIndiManualDisconnect` (`b09b8590`, `249f184d`) |
| L2.3 | `03-reconnect-restarted-indiserver.patch` | ported | reduced: the reconnection is the base's (`serverDisconnected()`, `indimodule.cpp:583-601`, `4bc4f301`); left, the loss logged, `serveractions`, the public declaration |
| L2.9 | `09-reconnect-bus-client-to-restarted-indiserver.patch` | ported | without change |
| L2.10 | `10-device-lists-on-definition.patch` | ported | 3-way: libs/indimodule.cpp, newProperty() and updateProperty() as 2e1736d0 and 9e4d36c3 left them |
| L2.11 | `11-capture-watchdog-on-failed-exposure.patch` | added (#613) | the base's watchdog of a capture (`ad8ed08b`) ended when the camera refuses its exposure: left running, it ended the next capture as a timeout before it started; written on `2579a243`, red without it (trial run 5930, `plandelays.sequencer_silenced`) |
| L2.4 | `04-indi-client-for-device-modules.patch` | ported | conflict resolved, `libs/indimodule.cpp`: `mIndiManualDisconnect` of `249f184d` kept beside `mIndiUsed` in `connectIndiTimer()` and `connectIndi()` |
| L2.6 | `06-reconnect-returning-device.patch` | retired | its matter is in the base: every module's `newProperty()` connects a device whose `CONNECTION` is defined disconnected, as a driver that comes back defines it (`indimodule.cpp:610-615`, `2e1736d0`); the series without it, the drop of the mount's driver green, no remedy (`drops.driver`, trial run 5929, job `l26`) |
| L6.6 | `06-worker-without-inherited-descriptors.patch` | ported | without change |
| L5.1 | `01-save-isolated-modules-with-profile.patch` | ported | without change |
| L1.1 | `01-navigator-fail-capture-without-abort.patch` | retired | its matter is in the base: `Navigator::doCapture()` ends the goto in error instead of `::abort()`, with the same pattern (`navigator.cpp:507-540`, `18950bcd`, #287) |
| L1.2 | `02-allsky-exposure-delay-from-envelope.patch` | ported | without change |
| L1.3 | `03-solver-log-without-fixed-path.patch` | retired | its matter is in the base: no fixed path (`solver.cpp:70-78`, `a8e73100`); a `Solver` in a module's process sets no log level, and StellarSolver writes or removes no file without one (`extractorsolver.h:42`, `internalextractorsolver.cpp:143`); `ostsolverhost` logs each module in a file of its own (`solverhost.cpp:46-60`, `37faee31`), which `LogToFile` false would undo |
| L1.6 | `06-guide-log-file-of-its-own.patch` | ported | without change |
| L1.7 | `07-navigator-solver-log-per-module.patch` | retired | its matter is in the base: the navigator holds no `stellarSolver` (it calls `solveField()`, `navigator.cpp:323`), and each module's solver logs to `<webroot>/<module>_solver.log` (`indimodule.cpp:1854`, `7ad7b478`) |
| L2.5 | `05-element-value-mutex.patch` | ported | without change |
| L6.3 | `03-sequencer-delays-on-guide-and-star-detection.patch` | ported | without change |
| L6.4 | `04-planner-delays-and-slave-errors.patch` | ported | without change |
| L6.9 | `09-parkmanager-keep-mode-and-phase.patch` | ported | 3-way: src/modules/parkmanager/parkmanager.json, its mirrors retired by b12d019b and its keys renamed by 97602179 |
| L10.1 | `01-device-lists-only-on-change.patch` | ported | without change |
| L10.2 | `02-no-list-change-to-workers.patch` | ported | without change |
| L10.3 | `03-events-only-to-listeners.patch` | ported | without change |
| L2.7 | `07-images-only-through-own-captures.patch` | ported | without change, and extended: the module the base added, dofassistant (`71099784`), loses its two `setBLOBMode(B_ALSO)` |
| L2.8 | `08-close-reception-on-failed-exposure.patch` | ported | without change |
| L1.8 | `08-planner-slave-default-planner.patch` | ported | without change |
| L1.9 | `09-sequencer-rms-alert-in-arcsec.patch` | ported | without change |
| L20.1 | `01-drop-in-flight-frame-on-stop.patch` | ported | without change |
| L20.2 | `02-raw-blob-to-pre-processing.patch` | ported | without change |
| L20.3 | `03-reject-other-size-before-alignment.patch` | ported | without change |
| L21.1 | `01-latest-result-only.patch` | ported | without change |
| L21.2 | `02-drop-frame-a-stage-throws-on.patch` | ported | without change |
| L21.3 | `03-renew-blob-subscription.patch` | ported | without change |
| L21.4 | `04-close-fits-on-failed-save.patch` | ported | without change |
| L11.1 | `01-release-without-build-type.patch` | ported | without change |
| L11.2 | `02-indi-client-only.patch` | ported | without change |
| L11.3 | `03-imagequality-out-of-the-base.patch` | ported | without change |
| L11.5 | `05-zeroconf-option.patch` | ported | without change |
| L13.1 | `01-solver-out-of-the-base.patch` | ported | reduced: `ostindimodule` keeps StellarSolver (`convertToMap()`, `solverhostprotocol.h:108-116`); `ostsolverhost` links `ostsolver`; focus, the guider, the inspector, the sequencer, polar and the navigator link neither (`6ed1fb94`, `a8e73100`, `7ad7b478`) |
| L13.2 | `02-sep-star-extractor.patch` | ported | reduced (the decision L13 of #613): the four modules' `StarExtractor` and their link to `ostextractor` gone, the base extracting their stars through `findStars()` (`0e3928c2`, `33d3264c`, `6ed1fb94`, `40d2cb1d`); the target `sep`, `StarExtractor` and `ostextractor` kept for the stacker |
| L13.5 | `05-stacker-sep-star-extractor.patch` | ported | without change |
| L13.6 | `06-phd2-log-analysis-out-of-the-base.patch` | ported | conflict resolved, `CMakeLists.txt`: focus's and the guider's lists without `ostextractor` (L13.2) |
| L13.7 | `07-no-qt-widgets.patch` | ported | conflict resolved, `CMakeLists.txt`: `ostindimodule`'s list keeps StellarSolver (L13.1); extended to `ostdofassistant` (`71099784`) |
| L11.6 | `06-inspector-opencv-components.patch` | ported | without change |
| L12.1 | `01-decode-without-preview.patch` | ported | without change |
| L12.2 | `02-preview-profile-setting.patch` | ported | conflict resolved, `libs/indimodule.cpp`, `onStretchModeChanged()`: on `currentImage()`'s snapshot (`03256253`) |
| L12.3 | `03-inspector-without-preview.patch` | ported | conflict resolved, `src/modules/inspector/inspector.cpp`: each check on its function's snapshot, `publishCollimationImages(img, ...)` (`03256253`) |
| L12.4 | `04-focus-without-preview.patch` | ported | adapted, `src/modules/focus/focus.cpp`: `refreshPreview()` on its snapshot, `SMComputeResult()` on `currentImage()` (`03256253`) |
| L12.5 | `05-navigator-without-preview.patch` | ported | conflict resolved, `src/modules/navigator/navigator.cpp`: after `refreshFilterLov()` (`81bd4454`); on the snapshot and `mAnalysisImage` (`03256253`) |
| L16.1 | `01-worker-host.patch` | ported | conflict resolved, `CMakeLists.txt`, `debian/ostserver.install`, `debian/ostserver-complete.install`: `ostsolverhost` (`5300ebf9`) kept beside `ost-worker` |
| L16.2 | `02-core-application.patch` | ported | without change, and extended: dofassistant (`71099784`) among the modules under `QCoreApplication` |
| L6.1 | `01-announce-removal-to-modules.patch` | ported | without change |
| L6.5 | `05-masters-end-on-lost-slave.patch` | ported | without change |
| L6.2 | `02-answer-request-without-target.patch` | ported | without change |
| L6.7 | `07-restart-fallen-worker.patch` | ported | without change |
| L15.1 | `01-screens-on-demand.patch` | ported | conflict resolved, `front/js/app.js`, `renderContentNow()`: the notice removed with the base's logs panels (`7edbf9ac`) |
| L15.2 | `02-sky-screen.patch` | ported | conflict resolved, `front/js/templates/navigator.js`, `front/js/sky-screen.js`: the same functions moved as the base has them (`aa1a7f63`) |
| L15.3 | `03-chart-libraries-on-demand.patch` | ported | conflict resolved, `front/js/templates/focus.js`: the base's import of `buildFocusControlsPanel` (`a9d427ce`) kept first |
| L15.4 | `04-sky-catalog-kept.patch` | ported | without change |
| L15.5 | `05-gzip-static-files.patch` | ported | without change |
| L15.6 | `06-home-cards-from-screens.patch` | ported | 3-way: front/js/views.js, its cards and logs of f9cd7636, 388755ff and f019f2d4 |
| L15.7 | `07-zeroconf-native-only.patch` | ported | without change |
| L14.1 | `01-gps-reading-guarded.patch` | ported | without change |
| L14.2 | `02-mount-position.patch` | ported | without change |
| L14.3 | `03-location-chosen.patch` | ported | 3-way: src/globaldatastore.json, its keys renamed by 97602179 |
| L14.4 | `04-choices-kept.patch` | ported | without change |
| L14.5 | `05-gps-time.patch` | ported | without change |
| L14.6 | `06-sky-screen.patch` | ported | conflict resolved, `front/js/sky-screen.js`: the base's sky reads a navigator's mount from its mirror (`aa1a7f63`); the GlobalDatastore's `mountposition` read beside it |
| L17.1 | `01-dump-survives-a-worker-falling.patch` | ported | without change |
| L17.2 | `02-on-demand-mark.patch` | ported | without change |
| L17.3 | `03-modules-report-their-state.patch` | ported | without change, and extended: dofassistant (`71099784`) declares that it reports its state |
| L17.4 | `04-rest-and-wake.patch` | ported | conflict resolved, `libs/indimodule.cpp` (`newProperty()`, `2e1736d0`), `libs/indimodule.h` (the solver's private block, `7ad7b478`); dependency on L2.6 removed |
| L17.5 | `05-keep-posed-values.patch` | ported | without change |
| L17.6 | `06-no-device-config-on-wake.patch` | ported | without change |
| L17.7 | `07-focus-idle-after-abort.patch` | ported | 3-way: src/modules/focus/focus.cpp, as 856fcb47 and 6f39efa4 left it |
| L5.2 | `02-one-other-module-event-payload.patch` | ported | without change |
| L5.3 | `03-one-versioned-envelope.patch` | ported | without change |
| L5.6 | `06-hook-delayed-worker-connection.patch` | ported | without change |
| L5.7 | `07-keep-messages-before-connection.patch` | ported | without change |
| L5.8 | `08-hook-late-first-dump-answer.patch` | ported | without change |
| L5.9 | `09-dump-answer-to-its-request.patch` | ported | without change |
| L5.10 | `10-envelope-documented.patch` | ported | without change |
| L5.4 | `04-probe-in-a-worker.patch` | ported | without change |
| L5.11 | `11-probe-documented.patch` | ported | without change |
| L17.8 | `08-rest-answer-read-at-the-end.patch` | ported | without change |
| L5.12 | `12-module-contract-documented.patch` | ported | without change but the page: the nineteen members the base adds to `IndiModule` classified, `_image` and `mImageMutex` as `03256253` declares them, ten modules under `QCoreApplication`, seven that report their state; L2.6's two members gone |
| L6.8 | `08-worker-heartbeat.patch` | ported | without change |
| L6.11 | `11-hook-silenced-worker.patch` | ported | without change |
| L6.12 | `12-worker-output-in-log.patch` | ported | without change |
| L6.13 | `13-worker-not-started-logged.patch` | ported | without change |
| L6.14 | `14-heartbeat-and-output-documented.patch` | ported | without change |
| L11.8 | `08-image-code-out-of-the-core.patch` | ported | conflict resolved and rewritten on `03256253`: `_image` a `QSharedPointer<fileio>` made and destroyed by the table, the pixels of `findStars()` and `solveField()` through it (`imageBuffer`); `ostsolverhost` kept in `CMakeLists.txt` |
| L11.9 | `09-guide-logs-out-of-the-base.patch` | ported | without change |
| L11.10 | `10-core-and-tools-documented.patch` | ported | without change but the page: `findStars()` and `solveField()` read the pixels through `libosttools.so` |
| L5.14 | `14-guide-says-what-ost-does.patch` | ported | without change but the guide's passage on the stars (`indi-modules/capture.<l>.md`, five languages): star detection and solving are `IndiModule`'s `findStars()` and `solveField()`, in `ostsolverhost` (`6ed1fb94`, `a8e73100`, `7ad7b478`), which Focus calls (`0e3928c2`), no longer its own `StarExtractor` (L13.2 reduced) |
| L4.1 | `01-processes-without-inherited-descriptors.patch` | ported | conflict resolved, `src/controller.cpp`: after the base's USB and serial devices (`80e4dd6e`); extended to the export's `zip` (`7032e649`) |
| L4.2 | `02-adopted-indiserver-watched.patch` | ported | conflict resolved, `src/controller.h`: beside `scanUsbDevices()` and what follows (`2ef52865`, `80e4dd6e`, `f3cb53a3`) |
| L4.3 | `03-indiserver-absence-logged-once.patch` | ported | reduced: the failure logged once is the base's (`indimodule.cpp:855-862`, `b09b8590`); left, the probe by a plain socket, on the base's flag |
| L4.4 | `04-no-second-driver-on-a-running-server.patch` | retired | its matter is in the base: `startIndiDriver()` starts no driver whose binary runs already (`scanIndiOsProcesses()`, `controller.cpp:1706-1721`, `a0c97bde`); applied by 3-way it doubled that guard |
| L4.5 | `05-indiserver-unit.patch` | ported | without change; dependency on L4.4 removed (its guard is the base's, `a0c97bde`) |
| L4.6 | `06-indiserver-unit-package.patch` | ported | conflict resolved and rewritten on `5c23a681`: indiserver's user in a drop-in of its unit, as the base writes ostserver's; `zip` of `7032e649` kept in the dependencies |
| L23.1 | `01-detect-stars-as-astroalign.patch` | ported | without change |
| L23.2 | `02-als-point-match.patch` | ported | without change |
| L23.3 | `03-debayer-as-als.patch` | ported | 3-way: src/modules/stacker/stacker.json, its keys renamed by 97602179 |
| L23.4 | `04-save-at-most-every-5-s.patch` | ported | without change |
| L23.5 | `05-result-only-when-no-frame-waits.patch` | ported | without change |
| L23.6 | `06-file-check-period-setting.patch` | ported | without change |
| L5.13 | `13-dump-before-its-events.patch` | ported | without change |

## The environment

| | |
|---|---|
| Image | OST's own CI image, `gitlab.ostserver.fr:5050/ost/ostserver/ci-build@sha256:16067664078b373d1e3f79bb1d9f73cc3331cac773904d4d2e56e4add662b6f7` (the tag `26.04` on 2026-10-27; built by OST's `CI/Dockerfile.build`; 1.3 GB compressed, kept by the runner after its first pull) |
| System | Ubuntu 26.04 LTS |
| INDI | 2.2.4+202608202231~ubuntu26.04.1 (libindi1, libindi-dev, indi-bin: the simulators, indiserver), OST's own bundle, which the image carries |
| Qt | 6.10.2+dfsg-7 |
| OpenCV | 4.10.0+dfsg-7ubuntu5 (OST's `CMakeLists.txt` requires it) |
| Build | CMake and Ninja, `Release`, the targets `ostserver ost-worker ostnavigator ostinspector ostfocus ostmonitor ostallsky oststacker ostsequencer ostplanner ostparkmanager ostguider` (`bench.sh`, `OST_TARGETS`); for [the measures](#the-measures) only, also `ostblindpec ostdummy ostindipanel ostmeteo ostpolar` (`OST_MEASURE_TARGETS`) |

**Why OST's image and not `ubuntu:26.04` with apt**: the closure of `libopencv-dev` (ffmpeg,
openmpi, hdf5, rocm…) never got through the runner's apt cache — 299 packages refused with 503 in
run 3246, and 40 minutes without finishing in run 3247 — and it would have loaded that cache while
the other jobs install theirs. OST's image has it all; the script installs only what it lacks
(`bench.sh`, `system packages`), and still runs in a bare `ubuntu:26.04`, where it installs
everything and INDI from OST's package registry, checked by SHA-256.

## The nominal run and its client

OST runs as its own service does (`ostserver.service`, `cmake/cpack/ostserver.parms.skel`):
`QT_QPA_PLATFORM=offscreen`, `--indiserver=Y` (ostserver starts indiserver as its child, on its FIFO
`/tmp/ostserverIndiFIFO`), `--grant=0`. Its database is seeded by ostserver itself — its first
start, asked for a configuration that does not exist, writes OST's profiles and catalogues — then
given the bench's (`ost_bench.py`, `seed`):

- the configuration **`bench`**: the navigator (`Navigator/bench`, OST's `Navigator/default`: mount
  « Telescope Simulator », camera « CCD Simulator ») and the inspector (`Inspector/bench`, OST's
  `Inspector/default`), and the INDI drivers « Telescope Simulator » and « CCD Simulator »;
- the configuration **`blobs`** and its profiles, for [the images](#the-images-per-module).

The client, `ost_client.py`, speaks OST's protocol as its front does (`front/core/connection.js`):
a WebSocket on port 9624, JSON events. It checks, and exits 1 when one is missing:

1. **the modules described** (`DU`, the full dump): the expected ones are there, no other but OST's
   own GlobalDatastore;
2. **the navigator sees the mount**: its `mountposition`;
3. **a goto brings it to its target**: a target 3 h and 20° away (`target`, as the planetarium
   sets it), then `actions.gototarget` once the navigator holds the target; its position read in a fresh
   dump each second until it has stopped within 1° of the target (`GOTO_TOLERANCE_DEG`; two dumps in a
   row alike there), or the client's wait: a position unchanged for 5 s no longer ends it, a loaded machine
   leaves one so while the mount still slews (#581). OST sends the mount the target's place of the day (J2000 to
   JNow: precession, nutation, aberration, about 0.1° here), and INDI 2.2.4's telescope simulator
   stops where it is sent, whatever the hour: alone, from the pole where it starts, it ended
   within 0.04° of what it was sent at 22:09, 10:49, 04:00 and 16:00 UTC, its clock shifted
   (trial run 3279). Then the end of what follows a goto in OST: a capture, a plate solving that
   fails here (no index files);
4. **a capture by a module produces its image**: the inspector's single shot (`actions.shoot`)
   publishes its `image` (`urljpeg`), and the file is a JPEG in OST's webroot, newer than the shot.

**The client bites**: the bench runs it a second time expecting the focus module, which `bench`
does not load; it must exit 1, and does (`FAIL: module Focus is not there`).

**The lists of devices** a page reads (`nominal.device_lists`): in a dump once the nominal state is
reached, the ten `DRIVER_INTERFACE-*` lists of each INDI module (the navigator, the inspector, OST's
GlobalDatastore), the same in each — `GENERAL` and `GUIDER` the CCD and the mount, `CCD` and
`FILTER` the CCD, `TELESCOPE` the mount, the others empty. The lot L10 must not change them (the same
without it, trial runs 3783 and 3804).

**The libraries OST's processes load** (`nominal.libraries`, the lots L11 and L13): once the nominal
state is reached, which of a few watched libraries ostserver and each module's worker map
(`/proc/<pid>/maps`; `WATCHED_LIBRARIES`, `ost_bench.py`): libindi's driver and alignment libraries,
which an INDI client does not call (L11.2); OpenCV's core and imgproc, which only the modules that
measure sharpness or align frames call (L11.3); avahi's client, of the zeroconf announcement, on by
default (L11.5); StellarSolver, which only the modules that resolve a position call, and what it
loads, wcslib, gsl and Qt Widgets (L13); Qt WebSockets and Qt Xml, which only the controller calls, and
Qt's platform plugin, which only a `QGuiApplication` loads (L16). Today: avahi's, Qt WebSockets and Qt
Xml in ostserver alone; the platform plugin in ostserver and the inspector's worker, not the
navigator's, which runs under `QCoreApplication`; libindi's two in none;
OpenCV's two in the inspector's worker, not in the navigator's; StellarSolver, wcslib, gsl and Qt Widgets
in the navigator's worker, not in the inspector's; none of them in ostserver since #257 (the lot L22, in the
base since `d2a08f4b`): it reads the
modules' descriptions from its database (the bench's seed wrote them), where before it loaded every module
installed beside it at each start (`Controller::checkModules()`) and kept them mapped — OpenCV's two,
StellarSolver, wcslib, gsl and Qt Widgets in ostserver too (trial run 4818, job `import`: those six leave
ostserver's list with #257, in `nominal` and `links`, and nothing else of the bench moves). A cold start, and
an `MR`, read the descriptions by a probe since L5.4, still without any of them in ostserver
([below](#the-probe-of-a-module-library)). Without L11.2, libindi's two come back in all three; without L11.3,
OpenCV's two in the navigator's worker (trial run 3962, [L11's README](upstream-patches/11-build-and-links/README.md));
without L13.1 or L13.2, StellarSolver and the three in the inspector's worker; without L13.6, gsl
(trial run 4023, [L13's README](upstream-patches/13-extract-without-solving/README.md)); without L16,
avahi's, Qt WebSockets and Qt Xml in each worker, without L16.2 the platform plugin in the navigator's
(trial run 4283, [L16's README](upstream-patches/16-thin-worker-host/README.md)).

Two facts of OST's the client works around, each by reading a fresh dump (`DU`) instead of
waiting for an event:

- when its plate solving fails, the navigator puts `gototarget` back to false without sending it
  (`setValue(false, false)`, `navigator.cpp`);
- the navigator stores the mount's RA and DEC at each update of its `EQUATORIAL_EOD_COORD`, but
  sends `mountposition` only when DEC changes (`setValue(ra, false)`, then `setValue(dec, true)`,
  which emits on a change only: `libs/model/element/elementtemplate.h`). Once the declination
  axis has arrived, the rest of the slew in RA sends nothing. The client of #412 took 3 s without
  an event for the end of the slew, and read the mount where its declination had arrived: how
  far the RA axis still had to go depends on the sidereal time, hence a verdict that depended on
  the hour — 7.6° from the target at 21:20 UTC (run 3261, green), 33.1° at 10:49 (run 3275, red).
  The client now reads the position in a dump every second, and the mount has stopped when it
  has not changed for 5 s.

**The verdict does not depend on the hour** (trial run 3284, #421): the bench run with the clock
of ostserver, indiserver and the simulators shifted (libfaketime, the bench and the client on the
real clock), the client of #412 (`a3a3d87`) and this one on the same nominal run:

| UTC of the simulated sky | The client of #412: distance read, verdict | This client: distance read, verdict |
|---|---|---|
| 21:20 (run 3261's hour) | 7.62°, green | 0.11°, green |
| 22:09 (run 3266's) | 32.95°, **red** | 0.28°, green |
| 10:49 (run 3275's) | 33.12°, **red** | 0.12°, green |
| 04:00 | 7.61°, green | 0.26°, green |
| 16:00 | — | 0.11°, green |
| 01:30 | — | 0.26°, green |

The pole reads RA 0 h or 12 h depending on the sidereal time, so the target is RA 3 h or 15 h,
DEC 70°; the 0.1–0.3° left is J2000 against the place of the day. **The check still bites**: at
10:49, the whole bench (the nominal run and the three drops of then) gave every observation as
`expectations.json` says — a goto with the mount disconnected (the mount's driver dropped, before
`YC`) or without indiserver leaves the mount at the pole, 20.00° from the target, `goto: false`;
after `YC` or `restart-unit`, 0.12°, `goto: true`.

## The drops

With the lot L7, each module runs in a process of its own, its worker, started by ostserver: an
`ost-worker` since the lot L16 (`--module-worker-name=<module>`, which the bench names
`worker:<module>`), OST's
GlobalDatastore staying in ostserver. **The nominal state is checked first** (`nominal` in
`expectations.json`): its processes — ostserver, `worker:Inspector`, `worker:Navigator`, indiserver,
both drivers — and the connections to indiserver of each of OST's processes, one each (ostserver's
is its GlobalDatastore's). Then four separate passes, each from a fresh nominal state of `bench`:
`kill -9` of **ostserver**, of **indiserver**, of the **mount's driver**
(`indi_simulator_telescope`), of **the inspector's worker** (`worker:Inspector`). In each:

- the kill comes 5 s after the nominal state (`settle_before_kill_s`): 500 ms after it connects,
  each INDI module asks every device it knows to connect (`OnStartupConnectDevices`), OST's
  GlobalDatastore last, 2.5 s after the start; a kill inside that window races those requests,
  and two runs disagreed on two passes (3249, 3250) before the bench waited it out;
- the processes are read once the kill's effects are those `expectations.json` says — the dead gone, the
  restarted started, for a worker the client told and the crash logged —, or after `drops_wait_s` (60 s) when
  they never are (2 s after the kill, `settle_s`, before #581): a **survivor** is alive with the same pid, a
  **new process** did not exist before;
- **the bench plays the supervisor** as OST's unit does (`ostserver.service`,
  `Restart=on-failure`): it starts ostserver again when ostserver is dead, and nothing else;
- **the mount's driver killed is started again by the bench**, as indiserver itself did until
  `4bc7849c` (« Disable indiserver's own driver auto-restart (-r 0) »: OST starts indiserver with
  `-r 0`, on purpose, so that a driver killed stays down): once the killed process is reaped — then
  indiserver has read the end of its output and told its clients the device is gone —, the line
  `start indi_simulator_telescope` in indiserver's FIFO (`/tmp/ostserverIndiFIFO`, the way OST starts
  its drivers). Not the supervisor's doing, which starts ostserver alone (`supervisor_restarted`
  stays empty): the start indiserver made before, which the drop of the driver needs to prove that the
  modules connect a device whose driver comes back (L2.6, `drops.driver.after`; the base's own since `2e1736d0`, on `2579a243`);
- the delay until the protocol answers a new client its full dump, from the kill;
- for a module's worker, a client stays connected over the kill: the bench notes the modules OST
  tells it are removed (`dm`), and whether ostserver logs the crash at the critical level (the level
  read in the line: without L7.3 it is an error, and the pass fails, O-033);
- **what came back alone**, read once it has: when `expectations.json` says everything comes back (the
  nominal state's connections, both devices), once the nominal state is there, on a client kept, bounded by
  `drops_wait_s`; when it says something does not, 15 s later (`window_s`), fixed, what OST does not bring back
  by itself within it being the measure. Then the protocol and the modules of its dump; each
  worker as a process (`workers`, O-033: a module in the dump does not say its process came back); OST's
  connections to indiserver, ostserver's and its workers' together, counted by the kernel
  (`/proc/net/tcp`, not OST's own `serveractions.conserv`, which followed no drop before L2.3);
  the mount's and the camera's INDI connections (`indi_getprop`); then by use, a goto (until the mount has
  stopped at its target, `ost_client.goto()`) and an inspector's shot, each bounded by `drops_wait_s`;
- then, **the remedies by hand** of `expectations.json`, in order, each followed by the same
  check: a step is what OST's front sends (`YA` starts indiserver, `YK <configuration>` its
  drivers, `YC <driver>` connects a driver's devices, `ML <library> <label> <profile>` loads a
  module) or `restart-unit`, what `systemctl restart`
  of OST's unit does (every process of the unit killed, ostserver started again). Each step is sent once the
  one before has taken effect (`YA`: indiserver listening, one of OST's processes connected to it; `MK`: the module out of the dump, its worker gone;
  `ML`: the module in the dump, its worker started; `restart-unit`: the nominal state), on one client.

Every client of a pass is kept until the pass ends: ostserver keeps a client's grant by its address and
forgets it when any client of that address leaves ([the machine's speed](#the-machines-speed)).

Every observation is compared with `expectations.json`: a pass fails when it differs. **They are
OST's behaviour with the series**, not the one we want in the end: a patch that changes it changes
its expectation in the same commit.

**What the bench measures today** (OST `869b8783` with the series — L7, then L1.5, L2.1, L2.3, L2.4,
L2.6 and L6.6 —, INDI 2.2.4; trial run 3330 of #431, its job `full`, the bench of `CI / ost-bench`
played alone, a trial not kept in the tree; the same, every observation as `expectations.json`
says, with the series of #433, trial run 3374, job `full`, and with the lot L9 on top, trial run
3407, job `full`):

| `kill -9` of | Survivors (same pid) | New processes | The supervisor | The protocol answers | Alone, 15 s later | By hand |
|---|---|---|---|---|---|---|
| **ostserver** | indiserver, both drivers (**the workers die with ostserver**) | — | starts ostserver | 4.2 s after the kill | **everything back**: the ostserver started again starts its workers again and reuses the orphaned indiserver; 3 INDI connections (one per process), mount and camera connected, goto and shot work | nothing |
| **indiserver** | ostserver, both workers | — | nothing (ostserver lives) | 2.0 s (it never stopped) | **nothing back**: the drivers died with indiserver, ostserver logs « indiserver crashed » and does not start it again; 0 INDI connections (the modules try again every 2 s), no device, no goto, no shot | the front's **`YA` + `YK bench` restores everything**: `YA` starts an indiserver, the modules connect to it by themselves (L2.3), `YK` starts both drivers (L1.5), the devices the modules had connected are connected again (L2.6): 3 connections, goto and shot work; `restart-unit` too |
| **the mount's driver** | indiserver, the camera's driver, ostserver, both workers | `indi_simulator_telescope` (indiserver starts it again: « restart #0 »; on `e2f899ba`, the bench does, through indiserver's FIFO, since `4bc7849c`) | nothing | 2.0 s (it never stopped) | **everything back**: the modules connect the mount again as its driver defines it (L2.6); goto and shot work | nothing |
| **the inspector's worker** | ostserver, `worker:Navigator`, indiserver, both drivers | `worker:Inspector` (the controller starts it again, L6.7) | nothing (ostserver lives) | 2.1 s (it never stopped) | **everything back**: ostserver logs « Module Inspector crashed (isolated worker process, exit code 9) » at the critical level, a client connected over the kill receives the inspector's removal (`dm`), and the module is back in about 2 s on its current profile: in the dump, a process, its own connection to indiserver, 3 for OST, goto and shot work | nothing needed; the front's **`MK Inspector`, then `ML inspector Inspector bench`** gives the same, its new worker holding its own connection only (L6.6) |

**Since #493**, the last row is L6.7's (trial run 4353, jobs `green` and `red-l67`, [L6's
README](upstream-patches/06-restart-without-repair/README.md)); before it, the inspector stayed out until
the front's `ML`, the shot failing (« unknown module - Inspector »).

**What each patch of #431 moved**, measured without it (the series without that patch, on the part
of the bench that holds its expectation, the jobs `red-*` of trial run 3330):

| Without | The part played | What the bench gives, and the expectation that fails |
|---|---|---|
| L1.5 | the drop of indiserver | after `YA` + `YK bench`, 3 connections but the mount and the camera disconnected, no goto, no shot: `YK` skips both drivers, « Driver already active » (`drops.indiserver.remedies`) |
| L2.3 | the drop of indiserver | after `YA` + `YK bench`, 0 connection of OST (`drops.indiserver.remedies`) |
| L2.6 | the drop of the mount's driver | the mount stays disconnected, the goto fails (`drops.driver.after`) |
| L6.6 | the drop of the inspector's worker | after `ML`, 4 connections of OST counted: the new worker holds 2, one of them ostserver's own socket, inherited, which the bench sees held by both processes and counts in each (`drops.worker.remedies`) |
| L2.1 | [the images](#the-images-per-module) | each measured capture goes to every module loaded (`blobs.receivers`) |
| L2.4 | [the INDI clients](#the-indi-clients-ost-opens-by-itself) | the monitor and the inspector on `noindi` hold one connection each (`clients.indi_connections`) |

**On `e2f899ba`** (#546): L1.5 is retired, its matter in the base (`13d54d53`, with L2.9). L2.9 is
added: without it, after `YA` + `YK bench`, 3 connections of OST, the controller's bus client not
back (`drops.indiserver.remedies`; trial run 4956, job `l29`, the series without L2.9 alone).

**Before the series of #431** (OST `869b8783` with L7, trial runs 3308 and 3310): after indiserver's
death, `YA` + `YK bench` did not restore — `YK` answered « Driver already active, skipping » (the
list of active drivers was not cleared when indiserver died) and the modules never connected to the
new indiserver; only `restart-unit` did. After the mount's driver's death, the mount stayed
disconnected until the front's `YC indi_simulator_telescope`. After `ML` of the inspector, its new
worker held two connections to indiserver (4 for OST): its own, and ostserver's, inherited (L6.6).

**What differs from the base**, OST `869b8783` alone (trial run 3252): the nominal state has two
more processes, the modules' workers, and OST's three connections to indiserver are spread over
ostserver and its workers instead of all in ostserver; the workers die with ostserver, and survive
the death of indiserver or of a driver; the protocol answers ostserver's restart 4.2–4.4 s after
the kill (4.1–4.2 s on the base). The fourth drop has no counterpart on the base, where the
inspector is no process of its own: without L7, it fails (trial run 3313, the bench with the lot's
lines taken out of the index: red on the nominal processes, on the survivors of two drops and on
the fourth drop, « worker:Inspector: 0 processes before the kill »).

What a supervisor of OST must do today, read from it: after ostserver's death, start it again —
it recovers alone; after indiserver's, start it again (the front's `YA`, then `YK` of the
configuration) — OST does not start it by itself; after a driver's, start it again — on `e2f899ba`
neither indiserver (`-r 0`, `4bc7849c`) nor OST does, and the bench writes `start <driver>` into
indiserver's FIFO; the modules then connect its devices by themselves (L2.6); after a module's
worker's, nothing since L6.7 — the controller starts it again (`ML` before it).

A race seen once, kept for what it may say: in trial run 3249, ostserver killed about 0.1 s after
its GlobalDatastore connected to indiserver (the bench did not wait yet), the ostserver started
again reused the orphaned indiserver, then logged nothing more and handled no goto nor shot; in
run 3250, killed 2 s later, it recovered. The bench now kills out of that window
(`settle_before_kill_s`) and does not judge it.

## The images per module

**The suspicion** that started it, read in OST's code at the base: each INDI module turns on the
camera's images (`setBLOBMode(B_ALSO)`, `libs/indimodule.cpp:405` and `:607`) and nothing turns them
off: a capture would go, whole, to every module that ever used the camera.

**The method**: OST on the configuration `blobs`, every INDI client of OST's — the modules and
OST's GlobalDatastore — given an INDI server of its own in its profile: a TCP relay of the bench,
on its port (`blobs.ports`), towards indiserver. The relay counts what indiserver sends to that
client — its `setBLOBVector` messages, their bytes and the size each declares — and records each
`enableBLOB` the client sends. Nothing of OST or INDI is patched. Then, for 1, 2, 3 modules: the
module loaded (`ML`, as the front does), a capture measured (the inspector's single shot); the
module uses the camera its own way (the inspector's shot, the focus module's loop stopped after its
first image, the navigator's goto and its capture); a capture measured again. The kernel's count of
indiserver's established connections is printed beside, to show every client went through a relay.

**What the bench measured before #431** (trial run 3252, the series empty; the same with the lot
L7, trial runs 3308 and 3310, each module's INDI connection then from its worker, through its relay):
one capture was sent whole to every module connected to the camera — with 3 modules, 3 × 3.5 MB
through indiserver for one image, of which one is used. **What turned a module's reception on was its
loading, not its capture**: each module sent one `<enableBLOB device='CCD Simulator'>Also</enableBLOB>`,
in the seconds after it was loaded (`connectAllDevices()`, at the start's `devatstart`), and none
after; the `setBLOBMode` of its capture sent nothing new — the mode was already `Also`. Nothing
turned it off.

**What the bench measures with L2.1** (trial run 3330, job `full`): the reception is opened by the
capture and closed by its image.

| Measured capture | Clients of indiserver | The image went to | Each received |
|---|---|---|---|
| the inspector loaded, after its own shot | 2 (GlobalDatastore, inspector) | the inspector | 1 image, 3 506 129 bytes (a FITS of 2 629 440 bytes, base64) |
| + the focus module **loaded, before any use of the camera** | 3 | the inspector | the same |
| + the focus module after its loop | 3 | the inspector | the same |
| + the navigator **loaded, before any use of the camera** | 4 | the inspector | the same |
| + the navigator after its goto and its capture | 4 | the inspector | the same |

Each module sends `<enableBLOB device='CCD Simulator'>Also</enableBLOB>` when it asks for a capture,
and `Never` when its image has arrived, within a second for the simulator: the focus module and the
navigator once each, for their own captures, which they still receive; the inspector at each of its
shots. OST's GlobalDatastore, an INDI client too, never turns it on and receives nothing.
`expectations.json` (`blobs.receivers`) holds who receives each measured capture: without L2.1, every
module loaded (the series without it, trial run 3330, job `red-L21`).

## The INDI clients OST opens by itself

OST on the configuration `clients` (`ost_bench.py`, `clients`): the monitor, a module without
devices, on OST's own profile `Monitor/default`, and the inspector on `noindi`, the bench's
`Inspector/bench` with `startup.indiatstart` false; both drivers. Once both modules are in the dump,
OST is left alone 10 s (`clients.wait_s`: the modules' timer acts every 2 s, OST's GlobalDatastore
connects 2.5 s after the start); then the connections to indiserver of each of OST's processes,
counted by the kernel.

| | ostserver (its GlobalDatastore) | `worker:Monitor` | `worker:Inspector` (`noindi`) |
|---|---|---|---|
| With L2.4 (trial run 3330, job `full`) | 1 | 0 | 0 |
| Without it (job `red-L24`) | 1 | 1 | 1 |

## A configuration saved, then loaded again

The part `conf` (L5.1): OST on `bench`; the inspector given the bench's profile `other` (`PL`, as
the front loads a profile: `bench` with another exposure, `conf.other_exposure`); the configuration
saved under a new name (`CS bench-saved`) and its rows read in OST's database (`CONFIGURATIONS`:
label, class, profile); then ostserver started again on `bench-saved`: its modules, and the
inspector's exposure in a fresh dump. `expectations.json`, `conf`:

| | With the series (trial run 3374, job `full`) | Without L5.1 (trial run 3372, job `red (L5.1 conf bench)`) |
|---|---|---|
| `PL other`, then the inspector's exposure in the dump | 2.5, `other`'s | 2.5 |
| `CS bench-saved` | « Save configuration bench-saved sucessfull »; rows `Inspector Inspector other`, `Navigator Navigator bench` | the same log line; **no row** |
| ostserver started on `bench-saved` | GlobalDatastore, Inspector, Navigator; the inspector's exposure 2.5 | « Configuration bench-saved not found »: GlobalDatastore only |

## The navigator's capture that cannot start

The part `navfail` (L1.1): OST on `navfail`, the navigator on the bench's profile `nofl` — `bench`
without a focal length (`optic.fl` absent: the element keeps 0, below its minimum of 1) — and a
goto. After the slew, the navigator gives the camera its focal length before its capture
(`setFocalLengthAndDiameter()`), which fails. The bench reads whether the mount slewed, whether
the navigator's worker lives with the same pid, the modules of a fresh dump, `gototarget`, and
ostserver's log (the capture's failure, a crash). `expectations.json`, `navfail`. On `2579a243` the
base fixes the defect L1.1 fixed, the same way (`Navigator::doCapture()`, `18950bcd`, OST's #287), and
L1.1 is retired: the part reads the base's lines of the failure, « Invalid optic focal length/diameter
- capture aborted » or « Capture request failed - centering aborted », its expectations unchanged. The
table is the series on `869b8783`:

| | With the series (trial run 3374, job `full`) | Without L1.1 (trial run 3372, job `red (L1.1 navfail bench)`) |
|---|---|---|
| the mount slewed (from the pole, 20° away) | yes | yes |
| `worker:Navigator` | the same pid | **dead**: « Module Navigator crashed (isolated worker process, exit code 6) », SIGABRT, 8 s after the goto's start |
| the dump's modules | GlobalDatastore, Navigator | GlobalDatastore |
| `gototarget` | false | — (no module) |
| logged | « Capture failed (focal length and diameter not set) - centering aborted » | the crash |
| `libostnavigator.so` imports `abort` (`nm -D --undefined-only`) | no | `U abort@GLIBC_2.2.5` |

## The navigator's goto and the mount's position at rest

The part `gotoend` (L1.10, #617): OST on `masters`, d1's eight simulators, the telescope's driver behind a relay of
the bench: an `indi_simulator_telescope` first on ostserver's `PATH`, which indiserver inherits, runs
`tests/stale_position.py`, which runs the system's driver on a socket pair of its own and relays every message, whole,
in the order each side sent it. Before it hands the driver a goto (a `newNumberVector` of `EQUATORIAL_EOD_COORD`), it
sends indiserver again the last `setNumberVector` of `EQUATORIAL_EOD_COORD` the driver sent, as it was: the mount's
position at rest, as one the driver sends on its period and that falls between a client's goto and the driver's
reading of it — a millisecond, now and then, here at every goto. It writes each goto, each copy and each of the
driver's positions with its state in a record. The navigator's goto 3 h and 20° from the mount; read, within
`gotoend.wait_s` (120 s): the copy sent (`stale_sent`), the mount seen Busy (`busy_seen`), the navigator's « Slew
finished » (`finished`), and the driver's Busy positions after that line (`busy_after_finished`, 0: the navigator ends
its goto once the mount has ended its slew). Without L1.10: « Slew finished » 89 ms after « Slewing to », 14 Busy
positions after it (trial run 6123, [L1's README](upstream-patches/01-isolated-fixes/README.md#the-end-of-a-goto-l110)).

## Allsky's exposure and delay

The part `allsky` (L1.2): OST on `allsky` (the allsky module, `ostallsky`, built for it, on no
profile of its own), `parms.exposure` then `parms.delay` set by `SV` as the front sends them, each
read back in a fresh dump. `expectations.json`, `allsky`:

Both elements are set by Basemodule already (the property updates itself), and the 0 the module
writes over them without L1.2 is refused by their minimum; what L1.2 changes is the module's own
rule between the two, on the value it reads: an exposure longer than the delay lengthens the delay
(to the next step above the exposure), a delay shorter than the exposure shortens the exposure (to
95 % of the delay). The module starts with an exposure of 1 s and a delay of 5 s:

| `SV` | With the series (trial run 3374, job `full`) | Without L1.2 (trial run 3374, job `red (L1.2 allsky bench)`) |
|---|---|---|
| `parms.exposure` 8 | exposure 8 s, **delay 9 s** | exposure 8 s, delay 5 s |
| then `parms.delay` 4 | delay 4 s, **exposure 3.8 s** | delay 4 s, exposure 8 s; « Delay must be greater than exposure, decreasing exposure value - 5% », then « value too low 0 » |

## The logs of fixed names

The part `logs` (L1.3, L1.7): OST on `logs`, two navigators (`Navigator` and `Navigator2`, the same
profile) and the inspector. The bench leaves a file at the path OST's shared `Solver` logged to,
`/home/gilles/projets/OST/solver.log` (creating the directories it lacks, removed after), then the
inspector's shot, whose star extraction runs through that `Solver`: is the file still there? Then a
goto of each navigator, each followed by its capture and its plate solving (which fails: no index
files): the solver logs in OST's webroot. `expectations.json`, `logs`:

| | With the series (trial run 3374, job `full`) | Without the patch (trial run 3372) |
|---|---|---|
| the file left at `/home/gilles/projets/OST/solver.log`, after the inspector's shot | still there | **deleted** (without L1.3, job `red (L1.3 logs bench)`) |
| the solver logs in the webroot, after both gotos | `Navigator_solver.log`, `Navigator2_solver.log` | **`navigator_solver.log` alone**, opened by both (without L1.7, job `red (L1.7 logs bench)`) |

The navigators' logs are empty (0 bytes): with no index files, the solve stops before it writes;
the file is created, and truncated, at each solve's start (`fopen(..., "w")`).

On `2579a243` (#613), L1.3 and L1.7 are retired: the base writes no fixed path (`a8e73100`) and each module's
solver, its `ostsolverhost`, logs to `<webroot>/<module>_solver.log` (`7ad7b478`). The part keeps its
expectations but one: the inspector's shot leaves `Inspector_solver.log` beside the navigators' two
(`logs.navigator_solver_logs`, trial run 5926).

## The stacker, in its worker

**Frozen: the job no longer plays the part `stacker`** (#573). It went red at random on a loaded
runner, the code unchanged, always on the same error, « the stacker is not running after play »:
runs 5159 (`stacker:raise`), 5171 (`stacker:full`) and 5196 (`stacker:raise`). The stacker is a
module, and the core is still under work: it is frozen, not repaired nor removed. Its code in
`ost_bench.py` and its section of `expectations.json` are kept as they are — the fixed 10 s of
`stacker_play()` among them —, and what follows is what it judges when it is played. `ost_bench.py`
names it in `FROZEN`: the default of `--only`, what the job plays, is every part but it, which
`tests/parts_test.py` checks before the build. It is played on demand, by a trial
(`trial-<ticket>-<subject>.yml`, [proving a patch red](#proving-a-patch-red)) that runs `bench.sh`
with `OST_BENCH_ONLY=stacker`, all its passes, or `OST_BENCH_ONLY=stacker:<pass>`, one alone. Its
replacement is a work of its own, later.

The part `stacker` (Gehelem's live stacking, the lot L9 until it was merged upstream, in the base
since `9d195676`, L20 and L21, our patches of it, and L23, the stacker as ALS) plays
fourteen passes, OST started afresh for each: `stacker` plays them all, `stacker:<pass>` one alone.

**The pass `camera`** (Gehelem's stacker): OST on `stacker`, the stacker on the
bench's profile `bench` — OST has none of its own: the INDI server and startup of the inspector's
`bench`, the camera « CCD Simulator », its input the camera's images (`input.blob`), not a folder —
and the inspector on `bench`. Once the camera is connected and 5 s more (`settle_before_kill_s`),
the stacker's `actions.play`, as the front sends it; then three shots of the inspector
(`stacker.shots`): the stacker takes the images of captures it did not ask for. The bench reads the
stacker's worker (`worker:Stacker`, the same pid throughout), its input and state in the dump, its
log (« Subscribed to camera BLOB »), the images it received (the files it writes under
`<webroot>/Stacker/incoming/`), its `stack.size`, the frames it rejected — received and not
stacked, whatever line its log gives (« Rejected frame », « Could not align frame », « Could not use
frame », shown): a line renamed upstream can no longer make the count pass empty —, and the stack it wrote,
`<webroot>/Stacker_stack.fits`: its FITS header and the `urlfits` of its `image` in the dump.
`expectations.json`, `stacker`:

| | With the series and L9 (trial runs 3404, job `stacker`, and 3407, job `full`) | Without L9 (trial run 3407, job `red-L9`) |
|---|---|---|
| the dump's modules | GlobalDatastore, Inspector, Stacker; `worker:Stacker` its own process, the same pid after the shots | GlobalDatastore, Inspector: the worker started for the stacker finds no `liboststacker.so` and aborts, « Module Stacker crashed (isolated worker process, exit code 6) »; the part fails there |
| the stacker's input, then its state after play | `folder` false, `blob` true; `running`; « Subscribed to camera BLOB: CCD Simulator » | — |
| after 3 shots of the inspector | 3 images received, 3 stacked (`stack.size` 3), 0 rejected | — |
| the stack | `Stacker_stack.fits`: `SIMPLE = T`, `BITPIX = -32`, 1280 × 1024 (the simulator's frame), published as the image's `urlfits` | — |

Each image is in the stacker's log before the inspector has published its own, and stacked; the
stack is saved at once for the session's first frame, then 1.5 s after the last (L23.4): the inspector's L2.1, which opens its own reception for its
capture and closes it at its image, does not close the stacker's, which the stacker opened itself
and keeps (it never captures). The alignment is off (`alignment.enabled`, the module's default): the simulator's frames
are not aligned, only stacked.

**The passes of L20** (`expectations.json`, `stacker.stop`, `.dark`, `.crop`), each the proof of
one patch ([L20's README](upstream-patches/20-stacker-integrity/README.md) gives what each shows
without its patch):

- **`stop`** (L20.1): OST on `stackfolder`, the stacker alone on its profile `folder` — its input a
  folder of the bench's (`<work>/stacker-frames`), aligned (SEP). The bench writes its own frames
  there: a star field of 40 stars, 800 × 600, 16 bits, the same for the same seed
  (`stacker.field`), each frame moved by a few pixels and with its own noise, each written beside
  the folder and renamed into it. Two frames stacked (the second aligned); then a third written
  slowly — its header and a first part, then 512 bytes every 30 ms, while the stacker's
  pre-processing waits for its size to stop growing —, Stop meanwhile, the rest of the file half a
  second after the stop is logged. The bench checks that the frame was in pre-processing at the
  stop (its « Pre-process check » after « Stacker stopped »), then reads `stack.size`, the stack's
  updates after the stop, the stack file's SHA-256 and date; then Play again and a fourth frame of
  the field: `stack.size` and its alignment checks. Expected: 0, none, the file unchanged; 1, none.
- **`dark`** (L20.2): OST on `stackdark`, the stacker on its profile `dark` — the camera's images,
  the bench's master dark subtracted (`<work>/stacker-dark.fits`, 1280 × 1024 at 20 ADU), no hot
  pixel removed — and the inspector. The CCD simulator made a colour camera (`SIM_TESTS.BAYER`, RGGB
  in its header) writing each frame for the bench too (`UPLOAD_BOTH`, `UPLOAD_DIR`). Play, one
  shot of the inspector. Expected: the incoming file the raw mosaic with its `BAYERPAT`,
  « bayered=yes, output channels=3 », the stack in three planes, and each plane's mean, 8 pixels
  away from the edges, the mean of max(raw − 20, 0) over that colour's sensels of the camera's own
  frame, within 0.5 ADU. The simulator's sky is at 54.5 ADU: the three planes read 34.513 to 34.518
  against 34.513 to 34.517 expected, 54.5 without the dark (trial run 3865). The tolerance: the
  debayer was fileio's nearest neighbour, which copies sensels, so a plane's mean was its colour's
  mean but for the copies at the window's edges, a gap of 0.001 ADU measured; since L23.3 it is ALS's
  bilinear, whose interpolated pixels spread the simulator's stars over their neighbours: the planes
  read 34.671, 34.580 and 34.668 against 34.514, 34.517 and 34.512 (trial run 5053), gaps of 0.06 to
  0.16 ADU. 0.5 ADU is three times the largest, and 40 times below the 20 ADU a dark skipped leaves. A dark above the sky (200 ADU in trial run 3863) would clamp
  every sensel to 0 and prove nothing: the dark is below it.
- **`crop`** (L20.3): OST on `stackfolder`, as `stop`. Two frames of the field stacked; a third, the
  same field through a region of interest (640 × 480 at 80, 60, `stacker.crop.crop`); a fourth of
  the field. Expected: `stack.size` 1, 2, 2, 3, the cropped frame « Rejected frame … : frame is
  640x480, 1 channel(s) - session reference is 800x600, 1 channel(s) », without an alignment
  check, one line of rejection in all — the expectation that fails if the stacker's lines of
  rejection disappear.

The bench's field gives the stacker its 40 stars as control points (50 at most, L23.1's detection),
and ALS's point match aligns it (L23.2); before L23.1 and L23.2, SEP's 10 stars a frame and 9 inliers
of 10 correspondences (the triangles' cap and floor) aligned it.

**The passes of L21** (`expectations.json`, `stacker.burst`, `.raise`, `.indi`, `.full`), each the
proof of one patch ([L21's README](upstream-patches/21-stacker-continuity/README.md) gives what each
shows without its patch, and why the bounds):

- **`burst`** (L21.1): OST on `stackplain`, the stacker alone on its profile `plain` — the bench's
  folder, not aligned. 32 frames of the field, 3072 × 2048, one every 0.2 s, while the thread of the
  stacker's SaveWorker is held (`ThreadHolder`: ptrace, that thread alone stopped — a save to the
  Pi's card slower than the frames); every frame stacked, the module's own thread is held (the
  worker's main thread, where the module re-reads each saved stack for its preview) while the save
  stage is let go for 3 s; then the module's thread is let go and Stop sent at once. The bench
  follows `status.postqueue` and `.savequeue` in every event (`ost_client.Ost.watch()`), the time
  from Stop to `status.state` = `idle`, and the stack's last size before « Stacker stopped ».
  Expected: the queues at 1 at most, Stop to `idle` within 0.5 s, 32 frames accepted and 32 the
  last size — the guard that no frame is skipped, only results. On the runner, played free, the
  disk and the CPU keep up with the frames: the bench holds the stages the Pi makes slow.
- **`raise`** (L21.2): OST on `stackplain`. A session's first frame one pixel wide (1 × 600, on which
  OpenCV's ORB throws when it caches the session's reference), then two frames of the field.
  Expected: one line « Dropped frame » naming it, the worker's pid unchanged, no crash logged, the
  stacker in the dump, `stack.size` 0, 1, 2.
- **`indi`** (L21.3): OST on `stacker`, the stacker on the camera's images, and the inspector. Play,
  a shot; indiserver killed (`kill -9`), then `YA` and `YK stacker` as the front sends them; once the
  camera is connected again and 15 s more (`window_s`), two shots. Expected: one image received and
  stacked before, the camera back, `running`, two images received after and `stack.size` 3, one
  line « BLOB subscription renewed ».
- **`full`** (L21.4): OST on `stackplain`, its webroot on the container's /dev/shm (a tmpfs of
  64 MiB, the small file system of its own the job's container has: it refuses the bench a mount).
  A frame stacked and its stack written; the worker's descriptors counted and its soft limit of
  descriptors lowered to them and 6 more (`stacker.full.headroom`); the file system filled; 8
  frames; the space freed; a frame. Expected: 8 « Could not save stack to », the previous stack
  file unchanged and readable, as many descriptors after the failures as before, then `stack.size`
  10 and the stack written, the same worker throughout.

**The passes of L23** (`expectations.json`, `stacker.detect`, `.match`, `.debayer`, `.save`,
`.result`, `.poll`), each the proof of one patch ([L23's README](upstream-patches/23-stacker-as-als/README.md)
gives what each shows without its patch):

- **`detect`** (L23.1): OST on `stackfolder`, aligned. Two frames of the bench's field among 60
  diffuse blobs (σ 5 px, a flux of 40 000), larger than its stars and fainter, drawn anew in each
  frame. Expected: `stack.size` 1, 2, the second frame aligned. StellarSolver's extraction keeps the
  50 largest ovals, the blobs, before the brightest; astroalign's keeps the brightest.
- **`match`** (L23.2): OST on `stackfolder`, aligned. Two frames of 100 stars of the same
  brightness, each star's flux drawn again in each frame (5 %): the ten brightest of one frame are not
  the other's. Expected: `stack.size` 1, 2, the second frame aligned by the point match (its line
  « Alignment check » reports the triangles against 1).
- **`debayer`** (L23.3): OST on `stackplain`. A colour frame of the bench (64 × 48, RGGB, its sensels
  drawn at random) stacked alone: each plane within 1 ADU of the mosaic's bilinear demosaic, two pixels
  away from the edges (`as_bilinear`); the property `debayer` in the dump, bilinear; then Stop,
  `debayer.superpixel` set, Play, the same mosaic: the stack 32 × 24 × 3, its superpixel exactly
  (R, the mean of the two G, B per 2 × 2 block).
- **`save`** (L23.4): OST on `stackplain`. Six frames of constant values 0.3 s apart, the stack file
  noted by the bench as it changes (every 10 ms). Expected: two saves, the first frame's and the
  last's, that one 1.2 to 3 s after the last frame stacked (1.5 s, ALS's quiet delay); then two frames
  more and Stop as soon as they are stacked: a save after the stop, and eight frames in the stack
  file (frame n of value n × 1 000: the stack's mean says how many).
- **`result`** (L23.5): OST on `stackplain`. The thread of the StackWorker held (ptrace) while eight
  frames of 2048 × 1536 wait for it, then let go: eight frames stacked back to back, at most three
  results handed to the post-processing (`status.postqueue` going up, in its events: the first, the
  last, and one a second); then a new session, frames waiting the same way, Stop once three are
  stacked: every frame stacked in the stack file.
- **`poll`** (L23.6, a speed only): OST on `stackplain`. `input.pollms` at 100 in the dump, three
  frames of the field stacked; then a new session, `input.pollms` set to 20, the same three frames:
  the same stack, pixel for pixel.

## The masters, in their workers

The masters — the sequencer, the planner, parkmanager — and the slaves they drive run in parts of
their own, on configurations of their own, never in `nominal`: the nominal state is the measure of
non-regression of the whole series, and modules added to it would move every one of its
expectations. They take **OST's own simulator demo**, the configuration `d1` its database ships
(`src/db.sql`): its labels (`d1-Sequencer`, `d1-Guider`…), which its profiles name as each other's
slaves, and its eight drivers — the telescope, the CCD, the guide camera, the dome, the weather, the
filter wheel, the GPS and the focuser simulators, all of OST's image's `indi-bin` 2.2.4. OST's
profiles are used as they are (the guider's `guide-1s` and `guide-3s`, the focus module's `SHO` and
`LRGB`, the navigator's and the inspector's `default`), but the bench's own: the sequencer's, one per
thing played (from OST's `SHO`), the planner's (from `demo-cassiopee`, every target visible, an
empty planning) and parkmanager's (from `default`, Auto at any time, the weather must be OK)
(`ost_bench.py`, `seed_masters`). Two configurations: `masters` (the sequencer, the guider, the focus
module, the navigator, the planner, the inspector) and `park` (parkmanager alone, with the mount, the
dome, the weather and the GPS). The CCD and guide simulators draw the stars of OST's image's GSC
catalogue (`gsc-data`) once a module gives them a focal length.

**`masters`** — each module in its worker (`worker:d1-Sequencer`…, the dump's modules and the
processes), the delays L6.3 and L6.4 add, at their defaults, in the dump; then the chains of
requests between modules that the base delivered in the sender's stack, and L7 through a socket per
worker (O-019; the study of the series, line D1): each played with its slave in its worker, judged
by a value (trial runs 3502 and 3523, job `green`, every value as `expectations.json` says; the numbers below are 3502's):

| The chain (OST's code) | Played | What shows it held |
|---|---|---|
| `planner.cpp`, `proceedToSlew()`: the navigator's `targetra`, `targetde`, `targetname`, the sequencer's profile and object, then the navigator's `gototarget` | a planning of one line, 3 h and 20° from the mount | the navigator logs « Slewing to ost-bench-target » (the name set before the goto), its three values are the line's, the mount ends within 1° of the line's target; the sequencer has the line's object and logged its profile loaded |
| `sequencer.cpp`, `SMFocusing()`: the focus profile loaded on the focus module (`PL`), then `autofocus` | a sequence whose first line asks for a focus, the focus module on `SHO` (exposure 2 s), the sequencer's focus profile `LRGB` (0.5 s) | in the focus module's log, « Profile LRGB loaded » before « Start focus »; its exposure 0.5 |
| `sequencer.cpp`, `SMGuideStarting()`: the guide profile loaded on the guider, then `guide` | a sequence with guiding, the guider on `guide-3s` (exposure 3 s), the sequencer's guide profile `guide-1s` (1 s) | « Profile guide-1s loaded » before « Starting guiding »; its exposure 1 |
| `sequencer.cpp`, `onOtherModuleEvent()`: the guider's abort confirmed in `WaitGuide`, after an RMS alert: `resetcalibration`, then `guide` | the same sequence, an RMS threshold of 0.01 arcsec any guiding exceeds | « RMS 0.33 px exceeded threshold » (arcsec in fact, and so logged with L1.9: `masters.reset_then_guide.logged_unit`), the guider aborted, then in its log « Resetting calibration data » before « Starting guiding » and « No calibration data found - starting calibration first »: the calibration done again (33 s), its values set again |

**Each line judged is awaited** (#642): the log interleaves the lines of every worker, so a line of one
module may be written after the line of another the part has waited for. The sequencer's « Profile bplan
loaded » is awaited as the navigator's « Slewing to » is (60 s); the guider's three lines after the
sequencer's « resetting calibration and restarting » are each awaited from that line on, up to
`recalibration_s`, and one absent at that bound is a failure that names it. Read once after the
sequencer's line, they were missed when the guider wrote them a moment later, `reset_then_guide.in_order`
false with OST right (#639). `tests/masters_test.py` plays `masters()` on a scripted log that writes a
line only as the part waits, each of those lines after the one before it, and once without the guider's
second « Starting guiding »; `main`'s code before #642 is red on it (`in_order` and `calibration_started`
false, `sequencer_profile_loaded` false). The other lines the part judges are of the module whose line it
awaited, written before it: one worker's lines reach the log in its order.

**Every chain held under L7**: the order of a sender's requests reaches the slave's worker as sent.
The fifth site the study names, `SMRecalibrating()` (`resetcalibration` then `guide`), is **dead**:
nothing submits `DoRecal`, as the code says itself (`sequencer.cpp`, above the reset in
`onOtherModuleEvent()`); it is not played. The guide profile `guide-1s` carries a calibration
(`calibrationvalues` is saved with the profile): loaded before `guide`, it skips the calibration
(O-012: decided without a patch, [L1's README](upstream-patches/01-isolated-fixes/README.md#the-questions-o-012-to-o-017)). The goto is played first: the mount starts at the pole, where guiding
cannot hold its stars (the guider's RA compensation, 1/cos(DEC)).

**`seqdelays`** (L6.3), **`plandelays`** (L6.4), **`park`** (L6.9) — what each master does when a
slave dies or goes silent, and parkmanager across restarts; the cases, the results with and without
each patch, and where the bench stands in for what the simulators cannot give are in
[L6's README](upstream-patches/06-restart-without-repair/README.md), « Validation ». In short:
`seqdelays` silences the guider as soon as the sequencer starts it (`WaitGuide`), its worker alive (L6.11's
hook, `SIGUSR1`: its events no longer relayed, its heartbeat on; a worker stopped is killed as frozen since
L6.8, [below](#the-heartbeat-of-the-workers), and one killed is seen at once since L6.5, [below](#the-fallen-modules)),
and checks its worker the same process at the sequence's error, then, on a
start of its own, gives the sequencer's worker a solver's process that never answers (its directory's
`ostsolverhost`, a script of the bench that reads the requests and answers none: the extraction is that
process's since OST's `7ad7b478`; before the move to `2579a243`, every thread the worker started held by
ptrace), its star detection first (`FindingStars`); `plandelays` kills the mount's driver before the planner's goto (and starts it again
through indiserver's FIFO once the planner's error is read, as [the drops](#the-drops) do since
`4bc7849c`), raises a
camera alert during its sequence (an exposure out of bounds, which the CCD driver refuses), silences
the sequencer during its sequence, its worker alive (the same hook); `park` runs OST's processes on a clock ten times faster
(libfaketime, `FAKETIME_ONLY_CMDS=ostserver`, the simulators on the real clock: parkmanager steps
once a minute), engages Auto, kills its worker, which comes back alone (L6.7), kills ostserver then
starts it again, raises a weather alert once the restarted controller has sent the weather station's saved
configuration ([the move](#the-move-to-e2f899ba)) and holds it until the closing starts (a load that
reaches the simulator after the alert — the controller's, or parkmanager's own, which comes only if its
list of devices is there 500 ms of its clock after its start, and on a slow machine may not come at all —
puts its control back: the bench sets it again, and says how many times); then, on a start of its own, engages Auto, raises a weather
alert, kills its worker once the closing has sent the mount home; then, on another start of its own (`park-parking`, #640), the
same, its worker killed once the order to park is sent, while the mount parks: on the event, not in a window (the phase
`WaitingPark` in the module's own file, `<webroot>/d1-Parkmanager/parkmanager-state.json`, and the mount's `TELESCOPE_PARK`
busy, read every 0.1 s), the state of the parking read again at the restored module's first step (`parking_restart`: the case
is played only if it is still under way then, INDI's telescope aborting a parking that receives a second PARK), and the
closing must end (`parking_closed`). Each of its orders waits for the
event that says OST can take it (`auto` for parkmanager's start and the controller's load of the weather
station's configuration; the alert for the restarted controller's load), each reading for the state it reads (the opening's, the restored
mode and phase, the closing's, in fresh dumps and in the simulators), each up to `park.wait_s`, and
its client is never closed for another while it gives orders ([the machine's
speed](#the-machines-speed)); the one duration left is the window of 3 s in which the worker is killed
in `kill_in_phase`, kept narrow on purpose. `park-parking` judges no duration, but it is played only if the mount's
parking (from the pole to its park position, some 15 s on the simulator's real clock) outlasts the worker's restart and
the restored module's first step (6.2 and 6.5 s after the kill, trial run 7088): a slower restart is said
(`parking_restart.parking_at_first_step` false, the mount's state then logged), never taken for a green.

**A worker killed while a client's `DU` waits for the workers' dumps takes ostserver down**
(measured, trial run 3502: 2 kills of 3, 2 ms after a `DU`): a defect of L7, found here, outside
this series' patches (L6's README, « Known defects »). The bench kills a worker out of any `DU`.
**Once the guider's worker has been killed and loaded again, the sequencer's worker no longer took
the client's `PL` nor its `abortsequence`** (measured, trial runs 3512 and 3523, not diagnosed; L6's
README, « Known defects »): the bench plays each case of `seqdelays` on a start of its own.

## The fallen modules

Three parts (#493, the patches L6.1, L6.5, L6.2 and L6.7), the cases, the results with and without each
patch, and [the restart's policy](upstream-patches/06-restart-without-repair/README.md#the-restart-policy)
in L6's README.

- **`slavegone`** (L6.1, L6.5), on `masters`, each with a delay the bench sets short (20 s): a sequence in
  `WaitGuide`, the guider's worker killed, then, on a start of its own, the guider unloaded (`MK`); on a
  third start, a planner during its goto, the navigator's worker killed, then during « Shooting », the
  sequencer's. The master in error, on its own state, its time from the fault compared with its delay:
  half of it for the sequence, whose delay runs from the entry in `WaitGuide`, a moment before the fault
  (a sequence ended by that delay read 19.6 s of 20). After the first case, a `PL` and a whole new
  sequence: the sequencer takes them.
- **`slaveabsent`** (L6.2), on `masters`: a sequence, then a planner, on slaves no module names; on a
  start of its own, a sequence on a guider whose worker fell and whose new worker has not registered.
  Read on the master's signals, under its delay.
- **`restart`** (L6.7), on `bench`, on a worker's host of the bench's (`counted_host()`), a script that
  counts the processes started for a module, even one that lives some milliseconds, and that can hold one
  before it registers: a kill, its restart on the profile a `PL` loaded, its connection, its shot; the count,
  forgotten after 60 s of a worker; the cap, together on the inspector killed each time it registers and on
  a module whose library does not exist, then `ML`; what is not a fall: `MK`, `CL`, `MK` during a wait, the
  host gone when a restart is due, ostserver stopped then started again. No `DU` reaches a worker's death: a
  client's `DU` at that moment takes ostserver down, [above](#the-masters-in-their-workers). A worker the
  part kills or reads, or ostserver it stops, that is not one process at that moment is a value, `not_one`
  (where, and how many processes; `[]` expected), its processes then said in the log — never an exception
  (#610).

## The heartbeat of the workers

The part `heartbeat` (the lot L6, L6.8, #599), on `masters`, on a worker's host of the bench's that counts the
processes started for each module (`counted_host()`), ostserver started with a short delay of rest
(`--restdelay=5`). The heartbeat's period and deadline are read in ostserver's log, the line it writes at its start
(« Worker heartbeat =every 5000 ms, a worker silent for 30000 ms killed »), never written in the bench: they are
defined once, in OST's envelope (`src/moduleenvelope.h`), and every wait of the part is a bound past them. Four
cases, on one start, each judged against `expectations.json`, `heartbeat`:

1. **`short`**: the inspector's worker stopped (`SIGSTOP`) for half the deadline, then sent on: the same process
   a whole deadline and more later, no critical line, no fall, and an order taken (its exposure set, in the dump).
2. **`slave`**: a sequence on the profile `bbeat` (guiding, `WaitGuide` without a delay: `guidetimeout` 0), the
   guider's worker stopped as the sequencer starts it: killed, a critical line (« Module d1-Guider frozen: no
   heartbeat from its worker for 30 s - killed, its end taken as a fall »), restarted by L6.7 (`[1, 1]`), back in
   the dump, and the sequence in error on its slave's disappearance (`SlaveLost`, L6.5), not before the deadline
   less a period.
3. **`count`**: the inspector's worker stopped, stopped again, killed three times, then stopped, each fault on a
   worker registered (its announce `aa` read): L6.7's restarts `[1, 1]`, `[2, 2]`, `[4, 3]`, `[8, 4]`, `[16, 5]`,
   then the sixth fall in a row sets it aside — one count for stops and kills alike, 5 processes, none after.
4. **`rest`**: `d1-Focus` loaded again marked on demand (`ML`), at rest a deadline and more: no process started,
   no critical line, no fall; then an order wakes it, and it takes it.

Without L6.8 nothing is killed and the values are not logged: the part fails on `values_logged`, `slave` and
`count` (trial run 5611, job `red-l68`; green: trial run 5607; [L6's README](upstream-patches/06-restart-without-repair/README.md#the-heartbeat-a-workers-output-and-its-start)).

## A worker's output and its start

The part `workerlog` (the lot L6, L6.12 and L6.13, O-060 and O-061, #599): what happens to a worker before its
registration, in ostserver's log. On `bench`, a module whose library does not exist (`ML nolibrary NoLibrary`):
the line its worker writes to its standard error (« ModuleWorker: failed to load library … ») is in ostserver's
log under its name, at the error level (Qt's `critical`), before the line of its fall (`output`). Then ostserver
alone in a directory whose worker's host is executable but cannot be executed (a script whose interpreter does
not exist): each module's worker fails to start, and an error line names each (« Module Navigator: its worker
did not start (…) »), no worker runs (`not_started`). Green: trial run 5607; without L6.12 `output` fails, without
L6.13 `not_started` (trial run 5611, jobs `red-l612` and `red-l613`).

## The relay of the modules' events

The part `relay` (the lot L10, `10-module-event-relay/`): OST on `relay`, the masters'
configuration and the monitor — seven modules, three of which read the other modules' events (the
sequencer, the planner, the monitor: their `onOtherModuleEvent()`), four that do not (the guider, the
focus module, the navigator, the inspector) — `d1`'s eight simulators, **ostserver under strace**
(its writes, `-xx`: what it writes to each worker's socket, decoded message by message). Two clients:
a watcher, which reads one dump then only the events, as a page follows the lists; and the client
that asks. Once every module is in the dump and every device connected, the mount unparked (the
telescope simulator starts as it was left, and the part `park`, played before, leaves it parked: in
CI run 3806 the goto was refused), 5 s more:

1. **the mount asked to connect while it is connected** (`indi_setprop "Telescope
   Simulator.CONNECTION.CONNECT=On"`): its driver sends its `CONNECTION` switch again, unchanged, to
   every module; the `lc` each module sends in the next 3 s, as the watcher receives them;
2. **the lists of devices**: the ten `DRIVER_INTERFACE-*` of each INDI module in a fresh dump, and
   whether the watcher, by its events alone, holds the same;
3. **a goto of the navigator, then the inspector's shot**; the watcher is closed after them (OST
   keeps a client's grant by its address and forgets it when any client of that address leaves:
   [L10's README](upstream-patches/10-module-event-relay/README.md), « Known defects »);
4. **what ostserver wrote to each worker**, from its start: the `lc` relayed to the workers, the
   workers that received another module's event, those that received the navigator's during the
   goto.

`expectations.json`, `relay`, with the series (trial run 3803, job `variants`, the part alone on the
series built by `bench.sh`, the lot's patches taken out by the job and the tree built again):

| | With L10 | Without the patch |
|---|---|---|
| the `lc` each module sends, the CONNECTION unchanged | 0 | 30 per INDI module, without L10.1 |
| the lists of devices, in a dump and followed | the same, equal (the monitor, no INDI client, its ten empty) | the same |
| the `lc` written to the workers | 0 | 2 469 without L10.2 (run 3797), to the three that listen |
| the workers that received another module's event | the sequencer's, the planner's, the monitor's | all seven, without L10.3 |
| those that received the navigator's during its goto | the same three | all seven, without L10.3 |

**The payloads the workers receive** (L5.2, `relay.payloads_differ`, `relay.el_checked`): before the goto, the
sequencer's filter wheel is set again to the same device (`SV` of `devices.filter`), and its elements' lists of
filters are cleared and filled (`refreshFilterLov()`), an `el` each. Every other module's event ostserver writes to
a worker while the watcher listens is judged against the payload the controller's switch gives for the same event,
derived from the message the watcher received (the module's name for `dm`, the property's state for `ps`, nothing
for `dp`, the property alone for the property's events, the whole module's dump of the event otherwise). With the
lot (trial run 4795): none differs, the 162 `el` among them; without L5.2, the `el` differ (its README).

Without the lot, 89 971 `lc` written to the workers, about 12 850 to each; with it, the inspector's
worker receives no other module's event in the whole run.

**The window of the payloads** opens 0.5 s after the watcher has read its dump, and closes 0.5 s before it
is closed. It opened from the watcher's first message after its dump until #607: a watcher whose dump
was the last of the start's messages received nothing more until the sequencer's `el`, and the window
opened after them, `el_checked` false (O-098, trial run 5808).

**What the part journals** (#607), to name a cause where it goes red: when the watcher's lists are not a
fresh dump's, for each list that differs, what the watcher was given of it, in order, from its connection
(its dump `d`, each `lc`, a module's `aa`), with the time and the values, and when it read its dump; at
every run, the watcher's `el` of the sequencer after the `SV`, the sequencer's `el` and `fc` written to the
workers before the window, in it before the `SV` and after it, and when the `SV` reached the sequencer's
worker; and, when no `el` of the sequencer reached the workers after the `SV`, the sequencer's log from the
`SV` on.

**O-098, a dump older than the events before it** (#607, [L5.13](upstream-patches/05-core-module-boundary/README.md#a-clients-dump-before-the-events-made-meanwhile-l513)):
the part went red now and then on `main` (CI run 5721, `followed_equal_dump` and `el_checked`): the watcher's
DU, answered while the devices connected, was made over the nested waits of the workers' dumps, and the
events of those waits reached the watcher before its dump, which put back what they had changed — every
list of the GlobalDatastore filled meanwhile stayed partly empty. L5.13 sends a client its dump before them.

## The envelope between ostserver and its workers

The part `envelope` (T6, the lot L5, [its README](upstream-patches/05-core-module-boundary/README.md)). OST on
`bench`, with a worker's host of the bench's (`counted_host()`) that gives a module's workers the variables of a
file `env-<module>`: the test hooks of the lot, for that module alone. Each case is an inspector loaded by `ML`
under a label of its own (`envelope.*` in `expectations.json`):

- **`version`** (L5.3): `Refused`, on demand, its worker announcing the version 999 (`OST_TEST_ENVELOPE_VERSION`):
  the log's line (its level, both versions), the DU, the processes started for it after the restart delay of a
  fall and after an order addressed to it, a worker left, the configuration a `CS` saves (its profile, its mark),
  ostserver answering;
- **`natural`**, **`connection_delayed`**, **`early_log`** (O-040, L5.6, L5.7): `Early`, no hook, then `Late`, its
  connection delayed by 3 s (`OST_TEST_CONNECT_DELAY_MS`), each loaded then unloaded twice: the time from its
  process's start (`/proc`) to its announce (its `aa`), and whether the log of its start (« Indi server
  connected », its `onAfterInit()`) reached ostserver's log;
- **`dump_late`**, **`dump_fresh`** (O-039, L5.8, L5.9): `Slow`, its first answer to a DU late
  (`OST_TEST_DELAY_FIRST_DUMP_ANSWER`), five times a new worker: no DU before its announce, then a DU (the late
  one), its exposure set, a DU, which must give the exposure set;
- **`client_flow`**, **`client_flow_values`** (criterion 7 of #531): OST on `clients`, a scripted sequence, every
  message the client receives by kind and shape, against the reference recorded on the series without the lot
  (its dumps' written again on `e2f899ba` for two changes of their format, `542a8b19` and `01809c1d`, #547),
  and the exposure the sequence sets, in an event and in the DU. What is compared and what is not: the lot's
  README, « The client protocol, unchanged ».

Each order waits for the event that says OST can take it — an `ML` of a label for the previous worker of that
label gone and the label out of the dump, the `ML` of the flow for the exposure set in an event, its `MK` for
`Watcher` in a dump — and each reading for the event it reads (the announce, the log of the start, the
configuration's rows in the base, `Slow`'s start over in the log, read without a DU, the nominal state in fresh
dumps), each up to `envelope.event_wait_s`, journaled with its duration; the client is never closed for another
([the machine's speed](#the-machines-speed)). What stays a duration is what is measured: no restart within
`no_restart_wait_s` (6 s) after the refusal and after an order, the delay `connect_delay_s` and its 0.8, the DU
the hook delays (1 s, `took >= 1.0`) and the 0.2 s between the SV and the DU that must follow it, the window of
the client flow (opened `flow_settle_s` after the modules are there, closed 1 s after the last DU's answer).

`bench.sh` also checks the envelope's documentation once the series is applied, before the build:
`tests/envelope_doc.py`, each type of the envelope named, as code, on its page
(`documentation/content/dev/dev-worker/_index.<language>.md`), in each of the five languages; it reads that page
only, not the whole of the developer documentation, where `log` and `rest` already stand. Since L5.4 it
also checks the probe's argument and message there, and, since #257 (in the base, `5a48232c`), `MR` and
`MODULELIBS` on the client's messages (`documentation/content/dev/dev-client/client-messages.<language>.md`).

Then the contract of a module (L5.12, #600): `tests/module_contract_doc.py` reads the public and protected members
of `Datastore`, `DBManager`, `Basemodule` and `IndiModule` from their headers (`libs/datastore.h`, `dbmanager.h`,
`basemodule.h`, `indimodule.h`) as the series leaves them, 195 today, and asks each to be classified, API or
internal, in a row of a table of the contract's page (`documentation/content/dev/dev-module/contract.<language>.md`),
in each of the five languages, and the page to link the envelope's. Of the documentation it reads that page
only, not the guide beside it. A patch that adds a member to one of those headers without classifying it turns
it red ([the lot L5](upstream-patches/05-core-module-boundary/README.md#the-contract-of-a-module-l512)).

## The probe of a module library

The part `probe` (#533, L5.4; the design, the measures and the readers outside the series in
[L5's README](upstream-patches/05-core-module-boundary/README.md#the-probe-out-of-ostserver-l54)). Since #257 the
bench's seed writes the descriptions of the build's libraries (`MODULELIBS`), so every other part starts warm and
reads none; this part starts cold: a base whose `MODULELIBS` is emptied, a directory of its own beside
ostserver (`counted_host()`, whose host counts each probe under its library's name, `libostmonitor`, and gives
it the variables of `env-<library>`), and `processes()` names a probe `probe:<library>` (`probe.*` in
`expectations.json`):

- **`cold`**: OST on `bench`, the modules the job builds installed but one, the planner (`added_library`):
  what ostserver maps (`/proc/<pid>/maps`: no module library; of the watched, those of a warm start), each
  library probed once, published and written, SQLite's type of each column, and each description, read from
  `MODULELIBS`'s `QDataStream` (`qds_map()`: each key's Qt type and value) and from `controllerdata.libraries`,
  compared by value with the reference (`descriptions`, `libraries`: recorded on the series without L5.4,
  ostserver reading them in its own process; `descriptions_differ`, `libraries_differ`, `{}` when equal); the
  values of the build's git and version and of `startdatetime` are not compared (`volatile`), their types are.
  The slowest probe must stay ten times under the bound (`bound_holds`); the probes' times, a cold start's and
  a warm one's, and the module libraries ostserver maps at each, are measured, not judged (`measures`);
- **`added`**: the planner's library copied beside ostserver while it runs: neither published nor written nor
  probed before an `MR`; after it, probed, published and written, nothing mapped in ostserver, the ten
  descriptions the reference's;
- **`mr`**, **`mr_twice`**: an `MR` with the navigator and the inspector running and an inspector on demand at
  rest: each library probed once more, none in ostserver, the modules as they were (the same processes, the one
  at rest not woken, a value set kept), `controllerdata.libraries` the reference's; two `MR` back to back, two
  scans;
- **`warm`**: ostserver started again on the base those wrote: no probe, each library said known from the base,
  none mapped, `controllerdata.libraries` the reference's;
- **`crash`**, **`hang`**, **`version`**: each in starts of ostserver of its own, beside the inspector's library,
  a library whose module crashes as it is created and one whose module never returns (`tests/probe_library.cpp`,
  built by `tests/run.sh`, in no patch and no package), and the monitor's probe announcing the version 999
  (`OST_TEST_ENVELOPE_VERSION`): at the start, at an `MR` and at the next start, ostserver answers, the
  library is neither published nor written, an error names it and its cause, its probe is started again;
  ostserver's exit status, when it is dead, is measured (`exits`; the series without L5.4: −11, SIGSEGV).

The bench waits `answer_within_s`, 90 s, for ostserver to answer and for a scan to end: the time `libraries`
is published in is bounded by the probe's, 30 s per library to read
([L5's README](upstream-patches/05-core-module-boundary/README.md#the-probe-out-of-ostserver-l54)), and the one
probe of the bench that reaches it is the case `hang`'s.

## A key missed, a state not declared

The part `missing` (#627, [L5.15](upstream-patches/05-core-module-boundary/README.md#a-key-missed-a-state-not-declared-l515);
O-074 and O-075, `issue-264/DEFECTS.md`, numbers 3 and 4): two mistakes of a module's author that made its worker
fall. Three modules built for the bench by `tests/run.sh` against `libostbasemodule`, as a module is
(`tests/missing_module.cpp`, in no patch and no package): `libostbenchmiss`, a module with its state whose order
`orders.miss` asks its store for a property it does not hold (`getProperty("nosuchproperty")`) and writes in `seen`
what it was given and whether its store holds the key after it; `libostbenchnostate`, a module that declared no state
(no `giveMeAState()`, no `defineMeAs*()`), whose order `orders.state` calls `setStateEvent()`; `libostbenchctorstate`,
the same, which also calls it in its constructor. Each order, once done, counts itself in `seen.calls`: that event says
the worker took it. They are installed alone beside ostserver (`counted_host()`, every process started for a module
counted), ostserver on no configuration, `--restdelay=5`. Five cases, each judged against `expectations.json`,
`missing`:

- **`probed`**: `libostbenchctorstate`'s probe reads it (published in `controllerdata.libraries`, no « not read »
  line), and its worker, loaded by `ML`, announces itself;
- **`dump`**: a key missed, then a client's `DU`, then an order: the `DU` gives the module's entry, the same worker takes
  the order, no fall, each miss logged as a warning, `getProperty()` giving `nullptr` and the store without the key
  after it;
- **`ps`**: a key missed, then a profile's save (`PS`), then an order: the profile saved (« Profile missed saved »), the
  same worker, no fall;
- **`rest`**: the same module loaded on demand, a key missed, then its rest and the order that wakes it: at rest, back,
  the order taken, one process more (the woken one), no fall;
- **`state`**: `libostbenchnostate`, `setStateEvent()` on an order, twice: the same worker takes both, each logged as a
  warning (« setStateEvent - no property signals … not set »).

No `DU` but `dump`'s and `probed`'s: a client's `DU` walks every module's store, and each case must fall, without the
patch, on what it plays alone. Every wait is an event's, bounded by `event_wait_s` (30 s), or the rest's (`rest_s` and
30 s more). `fall_lines` counts the lines of the log that say a fall of the module after the case's start: a fall
writes two (« crashed ( » and « restarts in »).

| Case | With L5.15 (trial run 6639, job `green`) | Without it (trial run 6639, job `red`, the series without L5.15) |
|---|---|---|
| `probed` | the three libraries published, none « not read », the module loaded, no fall | `libostbenchctorstate` « not read » (its probe crashed), not published; its worker never announces itself (10 lines of falls) |
| `dump` | the `DU` gives the module, the same worker takes the next order, `nullptr` given, the key not kept, 2 warnings | the `DU` without the module's entry; its worker fell (2 lines), another took the next order |
| `ps` | « Profile missed saved », the same worker takes the next order | not saved; its worker fell (2 lines) |
| `rest` | at rest, back, the order taken by the woken worker (1 process), `kept` false, no fall | its worker fell (2 lines), 2 processes, `kept` true |
| `state` | both orders taken by the same worker, 2 warnings | neither order taken; its worker fell at each (4 lines), no warning |

In the red job the counts were named `falls`; the same lines, counted the same way.

## The conformance of the workers

The bench's parts judge the envelope **from ostserver's side**: `envelope` the refusal of another version, `restart`
and `ondemand` a fall's restart and the rest. Nothing judged it from the worker's side: that a worker, whatever its
module, says and does what the envelope's page describes. `conformance.py` does (#621, the plan of the framework's
§ 3.1, item 2): the suite **plays ostserver** against one worker per module, and judges the worker. A red there is a
defect of the framework (`ost-worker`, `Basemodule`, the core's dumpers), not of a module's logic: the suite sends no
order of a client (no `ev`).

**Written from the page alone.** Its expectations come from the envelope's page as the series leaves it
(`documentation/content/dev/dev-worker/_index.en.md`, the lot L5, L5.10 to L5.14 and L6.14), and, for the dump it
says « as a DU gives it », from the client's description of a module of a DU (`dev-client/structure.en.md`,
`server-messages.en.md`); the version of the envelope is read on the page (« The current version is 4. »), never in
OST's code. Cyclops's module will have only that page: a suite that read OST's code would judge the worker against
itself, and one that knows only the page proves too that the page is enough. OST's code is read to explain a
deviation (below), never to write an expectation. Standard library only, no Qt: it judges any worker, given as a
command (`--worker`), `ost-worker` or another.

**Where it runs.** `bench.sh`, the step « the conformance of the workers », after the tests beside the run and
before the bench; its red fails the job once the bench has run too, so that one red does not hide the other's
verdict. Its full report (each module, each check, what was seen) is in that step's log; its table and its verdict
are written again at the end of the job's log, under the table of the steps. Before the build, in every mode, the step « the conformance suite against the worker of the page, right
then wrong » plays its self-test (below).

**The set**: every module whose target OST's `CMakeLists.txt` defines at the head of the series
(`add_library(ost<name> SHARED`, but the core's `basemodule` and `indimodule` and the tools' `tools`): fifteen today —
allsky, dofassistant, dummy, focus, guider, indipanel, inspector, meteo, monitor, navigator, parkmanager, planner,
polar, sequencer, stacker. The job built twelve of them already; `bench.sh` builds the three others for the suite
(dummy, the INDI panel, polar), each on its own, and keeps them out of the build directory in `conformance-modules/`,
as it keeps meteo and dofassistant in `tools-modules/`: ostserver publishes every module library it finds in its
directory, and no other part may see them. A module whose target does not build leaves the set, its build log saying
why (`build-ost<name>.log`): that is not a red of the suite, and this README says it with the error. None today.
The stacker is a module like the others (the human's rule, 2026-11-23): its function is frozen, the part `stacker`
too, and it passes the suite as every module does.

**Monitor is the reference**: in the series it links `ostindimodule` alone (no tool, [below](#osts-tools-out-of-its-core));
a red on it is a defect of the framework without ambiguity, and no deviation may be declared on it.

**The environment**, the same for every module: no ostserver, no indiserver; each module in a directory of its own
(`$WORK/conformance/<module>/`), its database folder empty (`--dbpath`: the worker creates its base, with none of OST's profiles, whose
script `db.sql` only ostserver's resources hold — the worker's log: « QIODevice::read (QFile, ":db.sql"): device not
open »), its webroot, `--minfree=0`, `--module-worker-beat=5000` (the period the page gives); the name
`Conformance<Lib>` (« its label without spaces »), the label the same, the profile `default`; Qt on its offscreen
platform, the module's directory first on `LD_LIBRARY_PATH`. An `IndiModule` connects to an INDI server that is not
there: it says so in its log and goes on. The suite answers what ostserver answers at once: `globalDatastoreGridAnswer`
to a `globalDatastoreGridQuery` (an empty string, or 0: it has no GlobalDatastore), `otherModuleEvent` `nt` to an
`interModuleRequest` (no other module is there).

**What it checks**, each module in five sessions, a worker of its own each (the page's lines as the series leaves it):

| Check | What the suite does | What it expects | The page |
|---|---|---|---|
| `refusal` | `terminate` at the worker's first message | it exits within 2 s, no process left | the refusal: « ostserver sends `terminate` » (`_index.en.md:45`); « The worker exits; after 2 s ostserver ends it » (`:216`) |
| `register` | reads the first two messages | the first is `register`, each of its nine fields there and of its type, `envelope` the page's version, `module` and `lib` those passed; the next is the module event `aa` | `:42`, `:52`, `:72-86` |
| `requests` | `requestDump` with the ids 1, 2, 3, one after the other | each answered by a `dumpAnswer` of the same `id` | `:127-135`, `:204` |
| `rest` | to a module whose `register` says `reports` true and `listens` false: `rest` (`afterMs` 1 000) 3 s after the requests; a refusal asked again at its `retryMs`, three times at most, as ostserver asks again | a `restAnswer`: `accepted`; refused, `retryMs`; accepted, `dump` and `restore` (`profile`, `changed`, `extra` of objects), then its exit within 5 s, no process left | `:150-162`, `:212` |
| `wake` | the worker that accepted, started again with `--module-worker-resume` and `--module-worker-restore` (its `restore` in the file) | `register`, then `aa`, then `ready` once within 30 s of its start, its restore file deleted | `:26-27`, `:52`, `:162`, `:166` |
| `terminate` | `terminate` once the worker answered a `requestDump` | it exits within 2 s, no process left | `:216` |
| `fall` | the socket closed once the worker answered a `requestDump`, no `terminate` | it exits within 5 s, no process left | « A worker whose socket closes exits too » (`:216`), `:54` |
| `dump` | every dump the worker sends, in every session (`aa`, `dumpAnswer`, `restAnswer`) | a DU's module: `infos` (`modulelabel`, `description`, `library`, `classname`, `families`), `p`, `l`, `f` (`name`, `changed`); each property its `e`, `rule`, `hasGraph` and the types of the fields it has; each element one of the page's types, its `value` of that type, the members of a date's, a time's, a datetime's value | `:101`, `:133`, `:159`; `dev-client/structure.en.md:45-370`, `server-messages.en.md:60-160` |
| `messages` | every line the worker writes, in every session | a compact JSON object (no whitespace outside its strings) ended by `\n`, of a kind the page describes from a worker (`register`, the module event, `log`, `interModuleRequest`, `dumpAnswer`, `globalDatastoreGridQuery`, `restAnswer`, `ready`, `beat`), its fields there and of their types; a module event's `evtInt` its `evt`'s number, its `clientJson` `{"<evt>": {"<module>": …}}`, `profile` with `fl` and `fs` only, `dump` with `aa` only | `:37-38`, `:70-170` |

Each check is passed, red (what was seen against what the page says, the end of the worker's log beside it when it
did not answer), or not applicable, with the reason read in the `register` (`listens` true, `reports` false) or the
rest (refused three times). The rest and the wake must be passed on one module at least: empty, the check is red.

**The bounds.** The 2 s of `terminate` and the 30 s of `ready` are the page's. The page gives none to the exit on a
closed socket nor to the exit after an accepted rest (« right after it »): 5 s, the ticket's decision for the fall,
taken for both. The other waits are the suite's own and judge nothing: 30 s for a worker to connect and speak, 10 s
for an answer; the time each `dumpAnswer` took is reported, not judged (the page's 1 s is ostserver's wait, after
which a DU gives the module as `null`, « What the core does not guarantee »; no verdict of the job depends on the
machine's speed, [below](#the-machines-speed)). What a worker leaves is read 0.5 s after its end: the suite is a
subreaper (`PR_SET_CHILD_SUBREAPER`), every orphan of a worker becomes its child.

**Each check bites** (criterion 2 of #621): `tests/conformance_worker.py` is a worker written from the page alone, in
Python, no module of OST (a module `fake` of two properties); `tests/conformance_test.py` plays the suite against it
right, then once per fault, each a worker that breaks one point of the page, and asks that one check red and no
other; then the rest made empty and the known deviations. Every case is a suite in a process of its own, all at once
(33 to 34 s in CI runs 6195, 6200 and 6206, every case as said in each: its step is green, and it fails on the first
case that is not):

| Case | The worker | Red |
|---|---|---|
| `right` | as the page says | none; the rest and the wake passed |
| `register-lib`, `register-envelope`, `register-module`, `register-order` | its `lib` not the one received; its `envelope` the page's version plus one; its `module` not the name received; a `log` between `register` and `aa` | `register` |
| `refusal-slow`, `refusal-orphan` | a `terminate` before any `requestDump`: it exits 3 s after; it exits and leaves a process behind | `refusal` |
| `dump-type` | an element of a type the page does not name | `dump` |
| `requests-id`, `requests-silent` | `dumpAnswer` with the id 0; the second `requestDump` left without an answer | `requests` |
| `rest-form`, `rest-stays`, `rest-no-retry` | its `restore` without `changed`; it accepts to rest and goes on; it refuses to rest, without `retryMs` | `rest` |
| `wake-keeps-file`, `wake-no-ready`, `wake-ready-twice`, `wake-ready-early` | its restore file read, not deleted; no `ready`; `ready` twice; `ready` before its `aa` | `wake` |
| `terminate-orphan` | a `terminate` once it answered a `requestDump`: it leaves a process behind | `terminate` |
| `fall-stays`, `fall-orphan` | its socket closed, it goes on; it exits and leaves a process behind | `fall` |
| `messages-space`, `messages-kind` | a `log` written with spaces; a message `{"cmd":"hello"}` | `messages` |
| `listens` | its `register` says `listens` | none, the rest and the wake not applicable: the suite red, empty |
| `known-kept`, `known-gone`, `known-other`, `known-reference` | a deviation declared and seen; declared and gone; declared and another problem of the check beside it; declared on the reference | the suite green; red; red; red |

**The self-test bites too** (#624). A fault's case proves its point only if the suite's comparison that judges that
point is what turns it red. The suite's self-test once stayed green over its 19 cases with the comparisons of
`envelope` and `module` in `register` neutralised (the qualifier of #621). Eight points of the page had no fault of
their own then: `envelope` and `module` in `register`, `ready` before `aa` and twice in the wake, a `requestDump`
left unanswered, a refused rest without `retryMs`, and a process left behind after the refusal and after the fall.
Each now has its fault (the cases `register-envelope` to `fall-orphan` above). Every one of the eight was already
judged by `conformance.py`, so the suite itself is unchanged. The proof, played from the repository's root against a
copy of the suite with one comparison neutralised, needs only a page that gives the version (the suite reads nothing
else on it):

```sh
T=$(mktemp -d); cp 5_App/ost/conformance.py "$T/"; cp -r 5_App/ost/tests "$T/"
echo "The current version is 4." > "$T/page.md"
sed -i 's/if first.get("envelope") != self.version:/if False:/' "$T/conformance.py"    # one mutant at a time
python3 -I "$T/tests/conformance_test.py" "$T/page.md"
```

Each mutant turns its own case `DIFFERENT` (the suite green where the case expects it red), and no other case.
`module` is neutralised alone: the loop over `module` and `lib` keeps `lib` (`(("lib", module.lib),)`), so
`register-lib` stays as said. The exception is the process left behind. The suite reads it in one function,
`exit_check`, which the refusal, the rest, the terminate and the fall all call. Its mutant turns `terminate-orphan`
`DIFFERENT` along with the two new cases. Each mutant, the `sed` expression applied to the copy, and the cases it
turns `DIFFERENT`, each played on `conformance.py` as `main` has it at `057b8d0`, against this worker:

| Point | The mutant | Cases `DIFFERENT` |
|---|---|---|
| `envelope` | `s/if first.get("envelope") != self.version:/if False:/` | `register-envelope` |
| `module` | `s/for name, passed in (("module", module.name), ("lib", module.lib)):/for name, passed in (("lib", module.lib),):/` | `register-module` |
| `ready` before `aa` | `s/elif k is not None and k < j:/elif False:/` | `wake-ready-early` |
| `ready` once | `s/if readies != 1:/if False:/` | `wake-ready-twice` |
| a `requestDump` unanswered | the red and its `break` taken out of `if k is None:` in the requests, the loop going on (`continue`) | `requests-silent` |
| `retryMs` of a refusal | `problems = fields(answer, "restAnswer (refused)", …)` made `problems = []`, `answer["retryMs"]` read `answer.get("retryMs", 0)` | `rest-no-retry` |
| a process left behind | `s/^        elif left:/        elif False:/` in `exit_check` | `refusal-orphan`, `terminate-orphan`, `fall-orphan` |

**A deviation found** is not corrected here: it is declared in `expectations.json`, `conformance.known`, per module and
per check, with `seen`, a regular expression every problem of the check must match (another problem is red still),
and `what`, what the worker does against the page. A declared deviation no longer seen is red, so that the correction
must remove its declaration. One, on four modules, today:

- **A time's value without `ms`** (`dump`; allsky, dummy, navigator, parkmanager, each with elements `time`). The page
  gives a time's value as `{"hh": int, "mm": int, "ss": int, "ms": int}`, its `usems` saying « whether milliseconds
  should be displayed » (`dev-client/structure.en.md:274-275`). The worker writes `ms` only when `usems` is true: the
  core's dumper, `ElementJsonDumper::visit(ElementTime *)` (`libs/utils/elementjsondumper.cpp:356`, OST's `573dafa1`,
  in the base, not the series). A `datetime`'s value always has its `ms` (`:378`). Seen at the first trial (run 6191),
  in every dump of these modules: `allsky.p.coming.e.sunrise.value: no ms`, `navigator.p.gpstime.e.time.value`... The
  page or the dumper is to change; which, OST's maintainers decide.

**At delivery**, CI run 6200 (`19f6e9e`), the table the job's log gives at its end, and the same in run 6206
(`352baf3`, this README's lines alone since); the same in run 6195 (`0519323`, the code but that table at the end), and
in the trial run 6191 (`3fa802a`) but the four `known`, red there before their declaration:

| Module | Built | `refusal` | `register` | `requests` | `rest` | `wake` | `terminate` | `fall` | `dump` | `messages` | Run |
|---|---|---|---|---|---|---|---|---|---|---|---|
| allsky | the build directory | passed | passed | passed | passed | passed | passed | passed | **known** (a time's `ms`) | passed | 6200, 6206 |
| dofassistant | tools-modules | passed | passed | passed | passed | passed | passed | passed | passed | passed | 6200, 6206 |
| dummy | conformance-modules | passed | passed | passed | n/a (`reports` false) | n/a (`reports` false) | passed | passed | **known** (a time's `ms`) | passed | 6200, 6206 |
| focus | the build directory | passed | passed | passed | passed | passed | passed | passed | passed | passed | 6200, 6206 |
| guider | the build directory | passed | passed | passed | passed | passed | passed | passed | passed | passed | 6200, 6206 |
| indipanel | conformance-modules | passed | passed | passed | n/a (`reports` false) | n/a (`reports` false) | passed | passed | passed | passed | 6200, 6206 |
| inspector | the build directory | passed | passed | passed | passed | passed | passed | passed | passed | passed | 6200, 6206 |
| meteo | tools-modules | passed | passed | passed | n/a (`reports` false) | n/a (`reports` false) | passed | passed | passed | passed | 6200, 6206 |
| **monitor** (the reference) | the build directory | passed | passed | passed | n/a (`listens` true) | n/a (`listens` true) | passed | passed | passed | passed | 6200, 6206 |
| navigator | the build directory | passed | passed | passed | passed | passed | passed | passed | **known** (a time's `ms`) | passed | 6200, 6206 |
| parkmanager | the build directory | passed | passed | passed | n/a (`reports` false) | n/a (`reports` false) | passed | passed | **known** (a time's `ms`) | passed | 6200, 6206 |
| planner | the build directory | passed | passed | passed | n/a (`listens` true) | n/a (`listens` true) | passed | passed | passed | passed | 6200, 6206 |
| polar | conformance-modules | passed | passed | passed | passed | passed | passed | passed | passed | passed | 6200, 6206 |
| sequencer | the build directory | passed | passed | passed | n/a (`listens` true) | n/a (`listens` true) | passed | passed | passed | passed | 6200, 6206 |
| stacker | the build directory | passed | passed | passed | n/a (`reports` false) | n/a (`reports` false) | passed | passed | passed | passed | 6200, 6206 |

## The images of a shared camera, pose by pose

[The images per module](#the-images-per-module) measures one capture, the inspector's, after each
module was loaded and used the camera. The part `poses` (L2.7, L2.8; O-047 to O-049) judges every
image of the whole run. OST on `poses`: OST's demo `d1`'s modules that capture — the sequencer, the
guider, the focus module, the navigator, the inspector — and allsky (`Allsky/poses`, the bench's:
the CCD simulator and the inspector's optic), `d1`'s eight simulators. Every profile of each module
type, and OST's GlobalDatastore's, has its INDI server on a relay of the bench, one per module
(`poses.ports`), so that a profile loaded during the run keeps it. **The relay judges each image**:
an exposure its client sends (`newNumberVector` `CCD_EXPOSURE`) is pending until an image of that
device answers it, the client's own, or the device puts its `CCD_EXPOSURE` in alert (refused, no
image will come); an image that comes with no exposure of the client's pending is a **stray**, another
module's capture.

Played, the mount unparked first (`park` leaves it parked):

1. **`slew`**: the navigator's goto, 3 h and 20° away; once it logs « Slewing to », the inspector's
   single shot. The shot is over before the slew (`during_slew`: the navigator's own image comes
   after it);
2. **`sequencer_focus`**: the sequencer on `bfocus`, whose first line asks the focus module for a
   focus (the profile `LRGB`, then `autofocus`), until the focus module has received 3 images of its
   own; then the sequence and the focus aborted;
3. each module's own poses: the sequencer on `bstars` (one light), the guider's `guide` (two frames, on
   the guide camera), allsky's loop (one image: its schedule set to manual, then its `loop`, which
   clears the `abort` the module starts with; then `abort`);
4. **`refused`**: the inspector's exposure set to 0.001 s, below the CCD simulator's minimum of
   0.01 s (INDI's `CCD`, `CCD_EXPOSURE_VALUE`'s bounds), and its shot: the driver refuses it, its
   `CCD_EXPOSURE` in alert; then the focus module's loop, stopped after its first image.

`expectations.json`, `poses`: the receivers of each case's images, the strays of the whole run per
module, whether each module received its own:

| | With the series | Without L2.7 | Without L2.8 |
|---|---|---|---|
| `slew`: the inspector's shot during the navigator's slew went to | the inspector | the inspector **and the navigator** | the inspector |
| `sequencer_focus`: the focus module's images went to | the focus module | the focus module, **the sequencer and the navigator** | the focus module |
| `refused`: after the inspector's refused exposure, the focus module's image went to | the focus module | the focus module and the navigator | the focus module **and the inspector** |
| strays, the whole run | none | **the sequencer 3** (the focus run's), **the navigator 8** (every image of the CCD after its goto's start, and the guider's two frames of the guide camera, not diagnosed) | **the inspector 1** |
| each module received its own images | every one; OST's GlobalDatastore none | **the navigator none**: it asked no exposure | every one |

Trial runs 3830 to 3836 (job `variants`: the series built by `bench.sh`, then the tree set to the
series without the patches of #470, given back all of them or all but one, built again), the same
receivers and strays in each; allsky's own image from run 3835 on, once the part started its loop as
the front does. **Without L2.7, the navigator never captures**: in its goto, `Navigator::newBLOB()`
takes any image of its camera as its capture (`navigator.cpp`, `mState != "idle"`), so it solved the
inspector's frame, taken while the mount was still slewing, and ended its goto on it. Without L2.8,
the inspector, still waiting for its shot after the refusal, received the focus module's frame.

## The planner slave on its defaults

The part `slaves` (L1.8, O-013): OST on `slaves`, a navigator and a parkmanager on the bench's
`noslaves` (their `bench` without `slaves`: their defaults), and a planner labelled `Planner`, no
driver. The default planner slave of each, in a dump; the navigator's target sent by its « add to
planner » (`addtoplanner`); parkmanager's `close`, which sends the planner its `stop`.
`expectations.json`, `slaves`:

| | With L1.8 (trial run 3830) | Without it (3830) |
|---|---|---|
| `slaves.plannermodule`, the navigator's and parkmanager's | `Planner` | `Navigator` |
| the navigator's target in the planner's planning | yes | no |
| the planner stopped by parkmanager's closing (its `actions.stop`) | yes | no |

## The libraries of each module's worker

The part `links` (the lots L13 and L11): OST on `links`, the ten modules the job builds (`LINKS_MODULES`,
`ost_bench.py`) under M6's labels and profiles, d1's eight simulators. Once every module is in the
dump and 5 s more, the watched libraries (as `nominal.libraries`) each of OST's processes maps, and
what the link line of each of OST's files the job builds names among them (`build.ninja`'s
`LINK_LIBRARIES`): what a process maps when nothing drops what it does not call, as the Debian
package links (`--no-as-needed`, `debian/rules`), whatever Ubuntu's `--as-needed` keeps here.
`build.ninja` has the link line of every target of OST's, built or not: the part reads, beside the
files the job builds, the solver's process (`ostsolverhost`), dofassistant's library, which `bench.sh`
builds out of the build directory, and dummy's, which the job does not build (`LINKS_TARGETS`).
BlindPEC's link line was read too until BlindPEC left OST's tree for ost/ostmodules (`25ad450c`).
Among the watched libraries, OpenCV's video and highgui: a link line that names every OpenCV module
(`${OpenCV_LIBS}`) names both, the stacker's alone with the series (L11.6). And **the solver's
processes alive** at that reading (`solver_hosts`, each named by the module whose `--logfile` it was
given): none, no star having been asked for. `IndiModule` starts a module's `ostsolverhost` at its first
`findStars()` or `solveField()` (`ensureSolverProcess()`, `7ad7b478`), never at its start; that it is
started then, the parts `stars` and `seqdelays` show (the stars the modules publish, the sequencer's
solver process that never answers).

`expectations.json`, `links`, with the series (trial run 5960, #615; OpenCV's video and highgui, and
BlindPEC's link line, trial run 4116; the host, Qt WebSockets, Qt Xml and the platform plugin, trial run 4283;
OST's tools, `libosttools`, trial run 5668):

| | Maps | Its link line names |
|---|---|---|
| ostserver | avahi's client, Qt WebSockets, Qt Xml, Qt's platform plugin (no module's third party since L5.4: it loads no module library) | avahi's client, Qt WebSockets, Qt Xml |
| `ost-worker`, the workers' host | — | nothing |
| `ostsolverhost`, the solver's process | (none alive: none is started before a module asks for stars) | StellarSolver, wcslib, gsl, Qt Widgets |
| the navigator's worker | OST's tools | nothing |
| focus's | OpenCV's core and imgproc, gsl, the platform plugin, OST's tools | OpenCV's core and imgproc, gsl |
| the guider's | gsl, the platform plugin, OST's tools | gsl, OST's tools (its logs) |
| the inspector's | OpenCV's core and imgproc, the platform plugin, OST's tools | OpenCV's core and imgproc |
| the stacker's | OpenCV's core and imgproc, OST's tools | OpenCV's core, imgproc, video and highgui (`${OpenCV_LIBS}`, every OpenCV module), OST's tools (its own `fileio`) |
| allsky's | the platform plugin, OST's tools | nothing |
| the sequencer's | OST's tools | nothing |
| the monitor's, the planner's, parkmanager's | nothing | nothing (`libostbasemodule.so`, `libostindimodule.so`, `libosttools.so` neither) |
| dofassistant's library (not loaded) | — | nothing |
| dummy's library (not built by the job) | — | StellarSolver, wcslib, gsl, Qt Widgets (its own `Solver`, through `ostsolver`), OST's tools |

The modules that take images map OST's tools from their worker's start: their code calls `fileio`'s methods
on `_image`, and their library, linked with `-z now`, loads only once that code is (L11.8). Only those that
call a tool themselves link it.

Without L13.8, ostserver, every worker and every link line of a module name StellarSolver, wcslib, gsl and
Qt Widgets beside what the table says, `libostindimodule.so` linking StellarSolver (trial run 5960, job `mutants`,
`ostindimodule` linking StellarSolver again in place of `parameters.cpp`: `links.libraries` and `links.linked`
red); with `ostsolverhost` started at every module's start (the same job, `ensureSolverProcess()` called from
`IndiModule`'s constructor), `solver_hosts` names the GlobalDatastore and the ten modules
([L13's README](upstream-patches/13-extract-without-solving/README.md)). On `e2f899ba`, without L13.1 every
worker mapped StellarSolver and the three; without L13.2, the inspector's, focus's, the guider's and the
sequencer's; without L13.5, the stacker's; without L13.6, every worker mapped gsl; without L13.7, every link
line named Qt Widgets (trial run 4023). Without L11.6, the inspector's link line names OpenCV's video and
highgui (trial run 4116, [L11's README](upstream-patches/11-build-and-links/README.md)). Without L16, each
worker maps avahi's client, Qt WebSockets and Qt Xml, and the platform plugin; with L16.1 alone, those of
the modules under `QCoreApplication` still map the plugin (trial run 4283,
[L16's README](upstream-patches/16-thin-worker-host/README.md)).

## OST's tools, out of its core

The part `tools` (the lot L11, L11.8 and L11.9, [its README](upstream-patches/11-build-and-links/README.md#l118-to-l1110-osts-tools-out-of-its-core)):
no process that uses no tool maps the code of one. **The libraries as files**: the dynamic symbols each of
OST's libraries that is no module defines (`nm -DC --defined-only`, `NOT_MODULES`: `libostbasemodule.so`,
`libostindimodule.so`, `libosttools.so`), searched for each tool's pattern (`tools.symbols`: `fileio`,
`Stretch`, the debayer's `dc1394_*`, `dms`, the three guide logs; `nan.h` defines none); the tools' library
is read too, so that patterns that find nothing would show. **The processes running**: OST on `tools`, the
three modules of the series that use no tool (`TOOLS_MODULES`: meteo, the monitor, the planner) under M6's
labels and profiles, installed alone beside ostserver (`bare_bin()`), d1's eight simulators, then ostserver with
no module installed (M6's `bare`); meteo, which no other part loads, is built by `bench.sh` out of the build
directory (`tools-modules/`, `TOOLS_EXTRA`), where ostserver would publish it among its libraries to every other
part's client (dofassistant beside it, which no part loads: the part `links` reads its link line); the libraries each of OST's processes maps, read every 0.25 s from ostserver's launch to the end of
the wait (every module in the dump, or the protocol answering, and 10 s more), in a thread that reaps nothing
(`MapsWatch`); each library among them that defines a symbol of a tool, with those tools.

`expectations.json`, `tools`, with the series (trial run 5668): the core's two libraries define no
symbol of a tool, `libosttools.so` every one (`defined`); none of the four processes, ostserver and the
workers of meteo, the monitor and the planner, maps a library that defines one (`processes`), nor
ostserver with no module installed (`bare`). Without L11.8 (and the two patches that need it), ostserver and
each worker map `libostbasemodule.so` (`bayer`, `dms`, the guide logs, `stretch`) and `libostindimodule.so`
(`fileio`); without L11.9, `libostbasemodule.so` (the guide logs); the part fails on `defined`,
`processes` and `bare` (trial runs 5671 and 5677). The modules that take images map `libosttools.so` from their
worker's start, the part `links` reads it ([above](#the-libraries-of-each-modules-worker)), and do what
they did: every other part as `expectations.json` says.

## The stars of the extraction

The part `stars` (the lot L13): the stars the modules that only extract find with StarExtractor are
StellarSolver's. On three frames (`stars.frames`): **the bench's field** (`stacker.field`, 40 stars,
800 × 600, the frame of seed `stars.field_seed`, with a camera's keywords) and **two frames of OST's
image's GSC catalogue**, what the CCD and the guide simulators draw where the mount points once given a
focal length (`stars.focal_length`), each written by its driver (`UPLOAD_LOCAL`). OST on `stars`: d1's
inspector, focus module and sequencer, d1's eight simulators.

- **The modules on the frames**: the CCD simulator plays each frame back from a directory of its own
  (`CCD_DIRECTORY_LOCATION`, `CCD_DIRECTORY_TOGGLE`, INDI 2.2.4's), and the inspector's shot, the focus
  module's loop and the sequencer's light (`bstars`) each take it: the HFR and the stars each publishes
  (the `image` element, focus's `results.hfr`), and its sampling (`getSampling()`: the camera's pixel
  size, the optic's focal length and reducer).
- **The extraction against StellarSolver's**: `tests/stars_compare` (built by `tests/run.sh`) loads each
  frame as a module does (`fileio`) and extracts its stars with the parameters of each module —
  `default`, StellarSolver's first profile (the inspector, the guider, the sequencer; the inspector's own
  since `b3a39ac1` is its `parameters.sepprofile`, « 7-MidSizedStars » by default, which the part sets to
  the first); `focus`, with
  focus's four, read in its dump; `stacker`, `initialKeep` 50 on the frame as floats, the stacker's
  extraction as L13.5 leaves it and the guard of L13.5 (since L23.1 the stacker detects its stars as
  astroalign does, SEP called directly, and no longer through StarExtractor) — by
  StellarSolver's internal extractor, as `Solver::FindStars()` runs it, and by StarExtractor, through
  the modules' interface.

`expectations.json`, `stars`: StarExtractor's profile is StellarSolver's (`profile_equal`); for each
frame and parameters, **the same stars** (`same`: as many, each star's x, y, flux and HFR within
`tolerance`, 1e-6 of relative difference); for each frame and module, **what it publishes is
StellarSolver's stars at its sampling** (`agree`: the stars counted, the mean HFR × the sampling within
the tolerance); and on the field, a frame the same at every run, **each module's values**
(`field_modules`). With the series (trial run 4023): the same stars on every frame, to the bit (the
largest relative difference of every field 0); the field 40 stars for each parameters, the CCD's frame
21 (9 with focus's), the guide camera's 5 (2); the inspector and the sequencer publish 3.4439 on the
field (40 stars), focus 3.4381. **Before the lot and after it, on the same frames, every module
publishes the same values, to the last digit** (the variants of trial run 4023, from the series without
L13 to the series with it). **The guard bites**: StarExtractor's background estimated on meshes of 32
pixels instead of 64 fails `same`, `agree` and `field_modules` on every frame (trial run 4023, the CCD's
frame then 20 stars instead of 21).

**On `2579a243`, the modules extract in their `ostsolverhost`** (`7ad7b478`), with StellarSolver itself; what the
part then holds of them, `agree` and `field_modules`, is that the parameters they pick and send arrive as they
were: since L13.8 (#615), the profiles come from `solverprofiles.h` and the core writes them without
StellarSolver's library, and every module publishes the same values, the field's to the last digit, 3.4439
(40 stars) for the inspector and the sequencer, 3.4381 for focus (trial run 5960, the expectations of `stars`
unchanged).

## The worker's host

The part `workerhost` (the lot L16). **The host as a file**, in the build: its `NEEDED` (`readelf -d`)
and its link line (`build.ninja`'s `LINK_LIBRARIES`, what Ubuntu's `--as-needed` can hide) name
neither Qt WebSockets, nor Qt Xml, nor avahi, nor any `libost<module>.so` (`workerhost.forbidden`, the
base and `libostindimodule` being permitted); its symbols (`readelf -s`) hold none of the controller's
compiled resources (`qInitResources_resources`, `_globaldatastore`, `_translations`), which ostserver's
hold: a check that finds nothing in ostserver would prove nothing of the host. Played in both link
modes in the trial; the job plays it as the bench builds.

**The host running**: OST on `preview` (d1's inspector, focus module and navigator, its eight
simulators), the CCD simulator playing back the bench's field. Each worker's `/proc/<pid>/exe` is
`ost-worker`. **The inspector draws its text in it**: a shot, whose HFR map is drawn
(`Inspector::OnSucessSEP()`, `QPainter::drawText()`) before it is written; the map written, the worker
alive, no crash in the log (`workerhost.draws`). Put under `QCoreApplication`, the worker aborts there
and the part fails.

**The host removed**: ostserver's binary alone in a directory (`bare_bin(host=False)`), on `bench`, and
the monitor asked for by `ML`: no module in the dump, no worker started, ostserver alone, and for each
of the three the log's line naming the path looked for (`workerhost.absent`):

    [ERROR] [CT] Module Navigator not loaded: no executable worker host at <directory>/ost-worker

What each patch moves, the cases that turn the part red, and M6 before and after, in
[L16's README](upstream-patches/16-thin-worker-host/README.md).

## The workers on demand

The part `ondemand` (the lot L17, [its README](upstream-patches/17-workers-on-demand/README.md)): OST on
`masters`, with `--restdelay=5` and a worker's host that counts the processes (`counted_host()`), its focus and
inspector loaded again with the mark. Each observation is read on the processes, indiserver's clients, the
dump, the log, the database (`expectations.json`, `ondemand`, one entry per point of the lot's criteria).
The part relies on the bench's seed: the profile `Focus/bsharp` (the sharpness rather than the stars, an autofocus the
simulators finish) and the sequencer's `bodfocus` (M6's configuration `focus-sequencer` is its own, too). The moments of
a worker's stop are held, not hoped for: the worker stopped (`SIGSTOP`) while its socket holds the unread `rest`, read in the
kernel's count (`unix_read_queue()`), then the worker's end held behind `counted_host()` (`holdexit-<module>`, the proxy's
process alive after the worker has answered); the same host makes a worker fall before it registers (`fall-<module>`) or
stay away past the bound (`hold-<module>`).

## The position without a module

The part `position` (the lot L14). OST on `m6-core`, no module loaded, its drivers started after the GlobalDatastore has
connected to indiserver, and the GlobalDatastore alone publishes: no position nor GPS time before any driver; once the GPS
driver is up, the time of the GPS chosen by OST's seeded profile (within 90 s, its period of updates at most); no
position while no mount is chosen, though the mount's driver is running (`devices.mount` empty); `No such GPS` chosen, the
Locations grid's refresh icon guarded (L14.1); the mount chosen, connected as it appears and then followed through an
`indi_setprop` goto, in the dump and in events (`ea`, which is how an element's value reaches a client), equal to what INDI
says; a row added to `locations` and chosen by name (`SV`, `location.location`), the published lat, lon and alt its own;
the mount disconnected, its driver alive, the property withdrawn, back at the connection; the mount's driver killed,
started again by the bench through indiserver's FIFO once the killed process is reaped (`start indi_simulator_telescope`,
as [the drop of the driver](#the-drops) does: indiserver no longer starts a driver that dies, `-r 0`, `4bc7849c`): a new
process, connected again with no gesture, and a position that follows a goto afterwards, ostserver alive after it;
indiserver killed, the property withdrawn, back after `YA` + `YK`; ostserver killed, started again, INDI left
running: position, location and GPS time back without a gesture. Each compared with `expectations.json` (`position`).
What it costs and proves: [L14's README](upstream-patches/14-sky-without-navigator/README.md).

## indiserver under systemd

The lot L4 ([its README](upstream-patches/04-systemd/README.md)), in six parts and two observations of parts that were
there. The bench plays systemd for indiserver's unit as it plays it for ostserver's ([the drops](#the-drops)), and the
socket systemd gives ostserver's unit for its notifications (`notify`).

- **What indiserver holds of ostserver's** (`nominal.indiserver_inherited`, L4.1, O-043): in the nominal state,
  indiserver's descriptors above 2 that ostserver holds too — the same socket or pipe (its inode), the same file (its
  path), read in `/proc/<pid>/fd` of both; the FIFO they both open, `/dev/` and the `anon_inode`s (an eventfd names
  no instance) apart. None.
- **The drivers after ostserver's restart** (`drops.ostserver.drivers`, L4.4, O-087): once ostserver, killed and
  started again on the orphaned indiserver, has brought everything back, one process of each driver of `bench`.
- **`orphan`** (L4.2, O-044): ostserver on `bench`, killed and started again; it adopts the orphaned indiserver
  (« Reusing orphaned indiserver »), which the bench then kills: its end logged (« The adopted indiserver (PID n) is
  gone »), the controller's `indiserver` « D » in a fresh dump (it read « U » before), and a `YZ` after it that signals
  nothing (no « Orphaned indiserver stopped (PID n) »: the PID is forgotten).
- **`absence`** (L4.3, O-046): ostserver on `bench`, indiserver killed and left away 35 s (`absence.absent_s`), then
  `YA`: for each INDI module — OST's GlobalDatastore, the inspector's and the navigator's workers —, its lines about
  its connection (« Indi server », « Couldn't connect », its worker's output) while indiserver is away, its loss among
  them, and its return after `YA`. Once each, nothing in between. What ostserver itself writes to its stderr meanwhile
  — libindi's line at each attempt of the controller's own bus client — is printed, not judged.
- **`indiunit`** (L4.5): ostserver started as its package's unit starts it — the environment of the file both units
  read (`OST_INDI_UNIT`, `OST_INDI_FIFO`), `--indiserver=Y` as an `ostserver.parms` kept across an upgrade says —,
  under `strace -f`, which records every signal it or a process it starts sends; indiserver run by the bench as its
  unit runs it (`IndiUnit`: the FIFO made again, `indiserver -f FIFO -m 1000 -r 0` in a session of its own), and a
  `systemctl` of the bench's first on ostserver's `PATH`, which sends the bench what it is asked and the descriptors it
  inherited, and which the bench answers as systemd would (`SystemctlServer`). At its start, then killed and started
  again: the unit's indiserver is ostserver's, one process of each driver. `YA`: `systemctl restart`, a new
  indiserver, OST connected to it; `YZ`: `systemctl stop`, no indiserver, the state « D »; `YA` and `YK` again, then
  `YT` on the camera's driver: `systemctl kill --signal=SIGKILL` then `systemctl restart`, every process of the unit
  before it gone, a new indiserver. And over the whole part: no signal of ostserver's processes to a process the unit
  ever held (nor to a group, nor through a pidfd), nothing inherited by `systemctl`.
- **`package`** (L4.6): what the packages install, read in the build's install script (`cmake_install.cmake`, the
  files of the components Runtime and Complete and where they go: `cmake --install` would need the modules the job
  does not build), each file copied there under the run's directory; indiserver's unit, its environment file and the
  polkit rule there; the units' lines (the unit runs `/usr/bin/indiserver -f ${OST_INDI_FIFO}` with `-r 0`, restarts
  always, reads the file; `ostserver.service` reads it, wants and follows the unit, and neither requires it, nor binds
  to it, nor is part of it); the rule's action, unit and user; the dependencies on indiserver and polkit of every
  packaging, Debian's install lists; the lines of the six scripts that write the user into the unit and the rule,
  played on the copies with a user of the bench's; the scripts that stop the unit at the removal. And
  `ostserver.service`'s lines under systemd's notification protocol (L4.11, `package.*.ostserver_service`): `Type=notify`,
  `NotifyAccess=all`, `TimeoutStartSec=120`, `WatchdogSec=30`, `Restart=on-failure`, `RestartSec=5`, `RestartSteps=3`,
  `RestartMaxDelaySec=40`, `OOMPolicy=continue`, and its `ExecStart=` as it was (the `ostserver.parms` it reads). And
  the two drop-ins the installing scripts write (`ostserver.service.d/local.conf`, `ostserver-indiserver.service.d/local.conf`)
  at the removal (L4.12, `package.removal`, `removal_sequences()`): `wiring`, which script each packaging runs at each
  step, read where it is wired (CPack Debian's `CONTROL_EXTRA`, `debian/rules`' copies for the dh build, CPack RPM's
  `*_SCRIPT_FILE`, the `install=` of each package of `arch/PKGBUILD` and the functions its file defines); then
  `sequences`, each package manager's, for each of the four packagings (`cpack-deb`, `dh`, `cpack-rpm`, `arch`), on a
  root of its own: the variant's files copied as the build's install script installs them, its scripts run whole by
  `sh` with the arguments their manager passes and in its order ([L4's README](upstream-patches/04-systemd/README.md#the-drop-ins-at-the-removal-l412)),
  `/usr/`, `/etc/`, `/var/` and `/run/systemd/system` rewritten into the root, a `getent`, a `chown` and a
  `systemctl` of the bench's first on their `PATH` (the users' homes in the root; nothing done to the machine): the
  final removals (purge, erase, `pacman -R`), a Debian removal without the purge, an upgrade of each variant, the
  switches between them both ways (on RPM and Arch in both orders), and a purge with a file of the administrator's
  in `ostserver.service.d/`. What each leaves: each drop-in directory's files and their `User=` (`null`: no
  directory), the user's data lost or changed (`~/.ost`, its `ostserver.parms`, `/var/lib/osterix`), the scripts
  that failed.
- **`fifo`** (L4.7, #617): ostserver on `masters`, d1's eight simulators, with an `indiserver` first on its `PATH` that
  runs the system's with `tests/fifo_reopen_delay.c` preloaded (built by the part with the machine's `cc`): each
  opening of the FIFO for reading but indiserver's first waits `fifo.reopen_ms` (300 ms). indiserver closes its FIFO
  and opens it again each time it reads an end of file there — each time its last writer closes it —, and between the
  two the FIFO has no reader: microseconds, which the delay holds open, so that what falls in that gap is seen to every
  time. Then, within `fifo.wait_s` (90 s, `start_masters()`'s), every device connected (`fifo.not_connected` empty),
  no « FIFO not available » in ostserver's log (`fifo.fifo_unavailable`), and indiserver never opened its FIFO again
  (`fifo.reopened`, the lines the preloaded library writes on its standard error, which ostserver logs). Without
  L4.7: the eight starts refused (« FIFO not available »), the eight devices absent after 90 s, indiserver's FIFO
  opened again once, after the probe that found it ready ([L4's README](upstream-patches/04-systemd/README.md#the-starts-that-lost-a-driver-the-fifo-held-open-l47)).
- **`notify`** (L4.8 to L4.11, #622): ostserver started by `ostserver.service`'s own `ExecStart=` line, read from the
  tree — `/bin/sh -c '… | xargs -d "\n" <ostserver>'` —, its options in an `ostserver.parms` of the bench's, one per
  line, comments, indented comments and lines of blanks among them; in its environment the `NOTIFY_SOCKET` of a
  datagram socket the bench reads (`NotifySocket`, each datagram's time, text and sender's PID, `SO_PASSCRED`),
  `WATCHDOG_USEC` (`notify.watchdog_usec`, 3 s) and `WATCHDOG_PID`, the shell's PID, as systemd gives its main
  process's; and the test hook of L4.9 (`OST_TEST_HOLD_LOOP_MS`, `notify.hold_ms`: 6 s after the loop starts, held
  6 s). Its start held by a library whose probe hangs (`libostbenchhang`, the part `probe`'s, beside the inspector's):
  - `notify.start`: a client that connects from the moment the port opens is answered after its handshake waited at
    least `held_s` (25 s: the start really held), `READY=1` comes once, and not before that answer, within
    `ready_margin_s` (5 s: both come at the loop's first turns; `READY=1` sent at the `listen()` would come some
    30 s before it). Beside it, not judged, `notify.launch` tells a death from a slowness: the unit's line at the
    check (`alive`, `exit <code>`, `signal <n>`: xargs's status, 123 to 125 when ostserver ended badly, xargs saying
    how in `ostserver-notify.out`), ostserver running or not, and from the launch the port open (`port_open_s`, its
    first connection accepted), the handshake answered (`answered_s`) and `READY=1` (`ready_s`), each absent when it
    did not come; a start that fails says them in its line;
  - `notify.beats`: the period ostserver logs, 750 ms (a quarter of `WATCHDOG_USEC`); between the beats, never less
    than 0.9 of it (the timer, never faster) and never `WATCHDOG_USEC` or more (systemd's deadline), but one gap, while
    the hook holds the loop, of the hold less a period at least, and beyond the deadline; three beats or more after it;
  - `notify.mr`: an `MR` (the probe that hangs takes its 30 s, `held` 25 s or more), a `DU` 2 s after it answered
    before the scan ends, no gap between beats of `WATCHDOG_USEC` or more over the scan, the libraries published at its
    end, the inspector's and not the one that hangs;
  - `notify.sender`: the datagrams `READY=1` and `WATCHDOG=1` alone, all from ostserver's PID, none from the shell's
    (the main process: what `NotifyAccess=all` is for); none of systemd's three variables in the environment of
    ostserver's children, the probe that hangs (alive during the `MR`) and indiserver;
  - `notify.without`: then ostserver started as every other part starts it, `WATCHDOG_USEC` set and no `NOTIFY_SOCKET`,
    under `strace -f` (`sendto`, `sendmsg`, `write`): over four times `WATCHDOG_USEC` after its dump, no call that
    carries `READY=1` or `WATCHDOG=1`, no line of its log about systemd.

## The tests beside the run

Two defects, a decoding and what a module sends to its solver's process are proved beside OST's run, by tests of
the bench built against OST as `bench.sh` builds it (`tests/run.sh`: its compile commands, its `libostbasemodule`
and `libostindimodule`, its `libosttools`, where `fileio` is since L11.8, and its StellarSolver), after the build
and before the bench; one failing fails the job (`run.sh` also builds, for the part `stars`, the
comparison of the stars, `tests/stars_compare.cpp`, which it does not run):

- **`tests/phd2guidelog_test.cpp`** (L1.6): two guide logs opened in the same second under the
  guider's and BlindPEC's base name, `PHD2_GuideLog`, then a row each: two files, each with its own
  header and its own row. The guider runs in the masters' parts but is not calibrated there (its
  calibration needs stars, which the CCD simulator draws only from its catalogue); BlindPEC is no
  longer in OST's tree (`25ad450c`), its name kept by the test as a second module's.
- **`tests/element_race_test.cpp`** (L2.5): an `ElementImg` and an `ElementString` written on one
  thread — what libindi's thread does in a module's INDI callback — and read on another, the main
  thread's dump, for 5 s; every field of a value stamped with one counter: a read is torn when its
  fields come from different writes. ThreadSanitizer was the first choice; it cannot run on the
  runner (« incompatible memory layout », the sandbox refusing to disable ASLR, trial run 3362).
- **`tests/preview_decode_test.cpp`** (L12.1): the same FITS frame, mono then colour (an RGGB Bayer
  frame), handed to `fileio::loadBlob()` as a module's INDI client hands it, decoded with the preview
  and without (`setPreview(false)`): the same header records, the same buffer — debayered for the
  colour frame — byte for byte, the same statistics (min, max, median, mean, stddev, SNR, dimensions,
  channels); without the preview no histogram and a null `QImage`, with it both; and a `fileio` that
  decoded a frame with its preview keeps neither once it decodes one without.
- **`tests/solver_parameters_test.cpp`** (L13.8), built when OST's tree has `libs/solverprofiles.h`: the
  parameters a module's `findStars()` or `solveField()` sends to `ostsolverhost`, which `libostindimodule.so`
  writes with its own `convertToMap()` (StellarSolver's `parameters.cpp` compiled into it), written as
  `libstellarsolver6`'s writes them, byte for byte — each library's function taken from its own handle
  (`dlsym`), the core's from the core's file and not the library's —, on the eight built-in profiles and on
  parameters whose every field is off its default, and read back by the library's `convertFromMap()` as they
  were; and `SolverProfiles::builtIn()` StellarSolver's `getBuiltInProfiles()`: eight profiles, in its
  order, each the same name, description and fields (`Parameters::operator==`, `inflags`) and the same JSON.

| | With the series (trial run 3374, job `full`) | Without the patch |
|---|---|---|
| `phd2guidelog_test` | `PHD2_GuideLog_<date>_<time>.txt` and `…_2.txt`, each with its header and its row | one file, the guider's header gone, BlindPEC's header and row only (without L1.6, trial run 3372, job `red (L1.6 nominal phd2guidelog)`) |
| `element_race_test` | about 1.7 million reads in 5 s (6 million writes), none torn | **a crash** within the first second, the heap corrupted (« corrupted double-linked list », « double free or corruption », « malloc(): unsorted double linked list corrupted »), SIGABRT, six runs out of six (without L2.5, trial run 3374, job `red (L2.5 nominal element_race)`): the crash class of !273, on the element's value |
| `preview_decode_test` | the mono and the colour frame, 64 × 48: the same 9 and 12 header records, buffer (6 144 and 18 432 bytes, the colour frame in three channels) and statistics with and without the preview; without, no histogram and a null `QImage` (trial run 4212, job `full`) | a mutation of L12.1, not its absence (the test calls `setPreview()`): the debayer skipped without the preview fails it, « the dimensions differ: 64x48x3 against 64x48x1 », and so does the median not computed without it, « median 0.000000 without the preview, 1975.000000 with it » (trial run 4206, job `red-decode`) |
| `solver_parameters_test` | the core's and the library's `convertToMap()`, two definitions, the same JSON on the 9 parameters, read back as they were; the 8 profiles StellarSolver's (trial run 5960, job `parts`) | `ostindimodule` linking StellarSolver again, `parameters.cpp` out of it: « libostindimodule.so's convertToMap() is …/libstellarsolver6.so.2's: the core does not define its own, it links StellarSolver's »; a profile's field changed (`8-BigSizedStars`'s `fwhm` 7 instead of 8): « a field differs from StellarSolver's », « its JSON differs » (trial run 5960, job `mutants`) |

## The preview on demand

The part `preview` (the lot L12): OST on `preview`, d1's inspector, focus module and navigator, d1's
eight simulators; the CCD simulator plays back the bench's field (`stacker.field`, the frame of the
part `stars`), so that every pose is the same frame. Each module poses three times — the inspector's
single shot, focus's loop until its first HFR, the navigator's goto and the capture after it —, its
`imgparms.preview` switched by `SV` before each pose while it runs: on, off, then on again
(`preview.switches`). Then the inspector's switch off saved in a profile of its own (`PS`,
`preview.profile`), the configuration saved (`CS`, `preview.saved`), ostserver started again on it
(its INDI drivers those of `preview`, written by the bench) and the inspector's pose played again.

`expectations.json`, `preview`: the switch as the dump reads it before each pose (`switch`); the
JPEGs of the module written or rewritten in the webroot by each pose (`written`: with the preview, the
inspector's frame and its maps, focus's frame, the navigator's; without, none); what each module
publishes of the frame the same at every pose (`same`: its image element, and focus's `results.hfr`,
the preview's URL and histogram aside, each number within `tolerance`); after the restart
(`reload`), the configuration's row of the inspector on `bpreview`, its switch read back off, no JPEG
written and the same values. With the series (trial run 4212): each module publishes the same values
at its three poses — the inspector 40 stars and an HFR of 3.443900460442497, focus 3.438062154229643,
the values of the part `stars` on the same field —, with the preview the inspector writes five JPEGs
(the frame, HFR, corners, shape, collim), focus and the navigator one, without it none; after the
restart the switch is off, the pose the same and no JPEG. Without L12.3, L12.4 and L12.5 the part
fails on `switch`, `written` and `same` (trial run 4206, job `red-modules`).
[L12's README](upstream-patches/12-preview-on-demand/README.md) says the rest.

## The front, in a browser

The bench judges OST through its protocol; the front's own behaviour is the lot L15's proof, which is **not part of
`bench.sh` nor of the job** (its jobs are required statuses, and a browser would lengthen the chain of every ticket): a trial
plays it, `bash 5_App/ost/tests/front_proof.sh` in the job's image. It downloads its browser. What it proves and what it
simulates: [L15's README](upstream-patches/15-front-on-demand/README.md#the-proof). The script stays here, to be played again
by whatever moves the front.

## The measures

Numbers to decide on, not expectations: never compared, never failing. `ost_bench.py --only
measures` (or `measures:m1` … `measures:m9`, and `measures:m6:<configuration>` or
`measures:m8:<configuration>` for one configuration of M6 or M8) plays them, on a build of OST; the job does not, and `bench.sh` plays them
only when `OST_BENCH_ONLY` names one. Each starts from a fresh state; what they print is kept in the
observed JSON, which the bench also writes to `<work>/observed.json`. M1 to M5 below are **measured
in trial run 3368, job `full`** (OST `869b8783` with the series of T2, INDI 2.2.4, the runner's
x86-64 in OST's image, 12 cores), its step « the measures »; M6 and M7, [OST's footprint per
configuration](#m6-osts-footprint-per-configuration) and [the cost of a
pose](#m7-the-cost-of-a-pose), in trial run 3670, by the command their section gives; M8, [what
ostserver holds beyond its core](#m8-what-ostserver-holds-beyond-its-core), in trial run 3713. M1
to M5's:

    python3 -I 5_App/ost/ost_bench.py --build /tmp/ost-bench/build --work /tmp/ost-bench/runs-m --bench 5_App/ost --only measures:m1,measures:m2,measures:m3,measures:m4,measures:m5

Elsewhere — the Pi 4 or the Pi 5 the human plays M1 on — the same command, from the repository's
root, against a build of OST with the series (the tree `bench.sh source` leaves in
`/tmp/ost-bench/ostserver`, built with the targets of `bench.sh`, `OST_TARGETS`, against INDI 2.0 or
later), with indiserver, the simulators, `indi_getprop` and python3 installed (`strace` for M3).

**M1, memory and start per process** (`bench`: ostserver, the navigator's and the inspector's
workers). PSS is readable in the container (`/proc/<pid>/smaps_rollup`): it is PSS, RSS beside it.
10 s after the nominal state:

| Process | PSS | of which anonymous | RSS |
|---|---|---|---|
| ostserver (its GlobalDatastore) | 32 289 kB | 12 812 kB | 60 600 kB |
| `worker:Navigator` | 19 296 kB | 7 556 kB | 47 428 kB |
| `worker:Inspector` | 19 367 kB | 7 580 kB | 47 892 kB |
| indiserver | 2 052 kB | 1 180 kB | 5 456 kB |
| `indi_simulator_telescope` | 5 914 kB | 2 268 kB | 17 604 kB |
| `indi_simulator_ccd` | 6 183 kB | 2 452 kB | 18 132 kB |

A worker costs about 19 MB of PSS (7.5 MB its own), ostserver 32 MB: OST's two modules cost 39 MB
beside ostserver's 32. From the launch of ostserver: its workers' processes start at 0.31 and
0.32 s; the protocol answers a full dump at 0.6 s; both modules are in it at 0.65 s; the nominal
state (each INDI client connected, mount and camera connected, the navigator seeing the mount) at
2.95 s. On the runner's x86-64: the Pi's numbers are the human's to measure (O-041).

**M2, a DU with a frozen worker** (`kill -STOP` of `worker:Inspector`, then `kill -CONT`): the
latency of a client's DU, median of 10 nominal, 5 stopped, 8 after the SIGCONT:

| | Nominal | Inspector's worker stopped | After SIGCONT |
|---|---|---|---|
| a DU's latency | 0.032 s | 1.022 s | 0.030 s |
| the inspector in the dump | with its properties | **named, with an empty body** | with its properties |

Each DU waits its 1 s bound for the stopped worker (`requestFreshDump()`), one worker, so 1 s per
frozen worker per DU; the dump names the module without anything of it. **A late answer taken for
the next DU (O-039) was not seen**: the inspector's exposure, set while it was stopped (3.25), was
in every dump from the first after the SIGCONT, sent at once; the five answers the worker owed were
read in the proxy before that DU asked again. The race stays possible when an answer comes during
the next DU's wait (a slow worker rather than a stopped one); this sequence did not produce it.

**M3, the cost of the broadcast** (`bench`, a goto of the navigator, then the inspector's shot):
ostserver's CPU time over the window (a first run), then, ostserver under strace (its writes only,
a second run), the messages and bytes it writes to each worker's socket:

| | The goto (18.8 s) | The shot (1.0 s) |
|---|---|---|
| ostserver to `worker:Navigator` | 144 messages, 30 030 bytes: 7.6 messages/s, 1.6 kB/s | 62 messages, 16 620 bytes: 64 messages/s, 17 kB/s |
| ostserver to `worker:Inspector` | 140 messages, 29 369 bytes: 7.4 messages/s, 1.6 kB/s | 63 messages, 16 774 bytes: 65 messages/s, 17 kB/s |

CPU over the whole window (19.8 s): ostserver 0.19 s (1 % of a core), `worker:Navigator` 0.22 s,
`worker:Inspector` 0.25 s. Each worker receives every module's events, its own among them: the
inspector's shot is 60-odd messages to the navigator, the navigator's goto 140 to the inspector.
M3 now also counts, among the messages, the other modules' events (`otherModuleEvent`): 128 of the
inspector's 141 during the goto before the lot L10, none with it (trial run 3804; the rest, the
client's DUs and commands; [L10's README](upstream-patches/10-module-event-relay/README.md)).

**M4, SQLite under concurrent access**: 30 rounds, each the navigator's profile saved (`PS`, in its
worker), the inspector's (`PS`, in its), and a configuration saved (`CS`, in ostserver), sent
together, a round every 0.3 s from the client (39 s in all, the client reading OST's answers
between rounds): **no « database is locked », no `SQLITE_BUSY`, no other database error** in the
logs; 30 profiles of each module and 30 configurations written. Qt's SQLite driver waits for a
lock (its default busy timeout, `QSQLITE_BUSY_TIMEOUT`, 5 s) and OST's writes are short: nothing
here makes L1.4 necessary.

**M5, the INDI traffic out of images** (`traffic`: the navigator and the inspector on their
`blobs` profiles, each INDI client of OST's through a relay of the bench that counts what
indiserver sends it, per device, `setBLOBVector` apart). A module receives every device of the bus,
in its profile or not:

| | The start (8.4 s, until the nominal state and 5 s more) | Idle (30 s) | A goto of the navigator (17.8 s) |
|---|---|---|---|
| ostserver's GlobalDatastore | 390 messages, 160 kB | 360 messages, 93 kB (3.1 kB/s) | 269 messages, 72 kB |
| `worker:Navigator` (mount, camera, GPS in its profile) | 747 messages, 319 kB; none from devices out of its profile | 360 messages, 93 kB (3.1 kB/s); none | 261 messages, 71 kB, and its one image; none |
| `worker:Inspector` (camera, focuser in its profile) | 686 messages, 287 kB, **46 % from the mount**, out of its profile | 360 messages, 93 kB (3.1 kB/s), **67 % from the mount** | 269 messages, 72 kB, **70 % from the mount** |

Each INDI client defines the 123 properties of the two simulators at its start. Out of images, the
traffic is the same for every client, about 3 kB/s idle with these two simulators, and what a
module does not use is most of it for the inspector. With L2.1, images go only to the module that
asked (the navigator's one image during its goto).

### M6, OST's footprint per configuration

**The configuration `planetarium`** (the lot L14): no module, the mount and a location chosen in the GlobalDatastore (`choose_in_datastore()`), d1's eight simulators, `worker:Navigator` not there, M5 replayed on it (`m5_planetarium()`); its numbers, against `navigator` in the same run, in [L14's README](upstream-patches/14-sky-without-navigator/README.md#m6-m5-and-m9).

The instrument of the atomisation of OST: what each configuration of modules costs, so that a lot
that loads less can show its gain, before and after, by the same command. Each configuration is
named and played alone by `--only measures:m6:<configuration>`; `measures:m6` plays them all:

- **`core`**: ostserver and its GlobalDatastore, no module loaded (`m6-core`, a configuration with
  drivers and no module: OST loads no driver for it, the measure loads them by `YK`, as the front's
  INDI panel does);
- **`bare`**: the same, with no module installed either: ostserver's binary, and its workers' host,
  copied without any module into a
  directory (`<work>/m6-bare-bin`), its own libraries found through `LD_LIBRARY_PATH`. At its
  start, ostserver loads every `libost*.so` it finds — in `--libpath`, beside its binary, in
  `/usr/lib/ost` and `/usr/lib` —, instantiates each module once to read its description, and
  never unloads the library (`Controller::checkModules()`, `src/controller.cpp`): `core` pays for
  every module installed, `bare` for none;
- **each of the fifteen modules alone** (`allsky`, `blindpec`, `dummy`, `focus`, `guider`,
  `indipanel`, `inspector`, `meteo`, `monitor`, `navigator`, `parkmanager`, `planner`, `polar`,
  `sequencer`, `stacker`), on OST's demo `d1`'s label and profile where `d1` has the module, on its
  own defaults otherwise (a profile OST does not ship), the stacker on the bench's `bench`
  (`ost_bench.py`, `M6_MODULES`);
- **`all`**: the fifteen together, under the same labels and profiles;
- **`bench`**: the nominal run's configuration as it is (the navigator and the inspector, two
  drivers), beside M1.
- **`focus-sequencer`** (the lot L17): a sequencer and a focus on demand, in one start, the PSS of OST's
  processes with the focus at rest then held awake, and the delays of a wake
  ([its README](upstream-patches/17-workers-on-demand/README.md#the-measure)).

Every configuration but `bench` has the same INDI side, `d1`'s eight simulators, so that two
configurations differ by their modules only. Each is started **3 times** from nothing
(`M6_REPEATS`); each time: from ostserver's launch, the delay until the protocol answers a full
dump and until each module is in it; 10 s later (`M6_SETTLE_S`, as M1), for **each process** —
ostserver, each worker, indiserver, each driver —, its PSS, its anonymous part (`Pss_Anon`), its
RSS (`/proc/<pid>/smaps_rollup`) and its threads (`/proc/<pid>/status`); the first time, the
shared libraries it maps (`/proc/<pid>/maps`), each with its size on disk. A module that is not in
the dump 45 s after the launch (`M6_WAIT_S`) is said missing, with what the logs say of it — a
result, not a failure of the instrument. The figures below are the median of the 3 starts, the
lowest and the highest beside it.

**Measured in trial run 3670** (the series of this tree: OST `869b8783` with the lots L7, L1, L2,
L5, L6 and L9 as `upstream-patches/index.txt` lists them, applied by `bench.sh` — its head was
`7bfdcb4e` in that run, a commit id `git am` stamps anew at each application; OST's image
`ci-build@sha256:16067664…`, [the environment](#the-environment); the runner's x86-64, 12 cores),
in the job's image, as [the job](#what-it-does) runs, `OST_BENCH_ONLY` set (`bench.sh` then
builds the five modules the job does not, `OST_MEASURE_TARGETS`, each on its own: one that would not
build would be said, and M6 would say it missing; all five built):

    OST_BENCH_ONLY=measures:m6,measures:m7 bash 5_App/ost/bench.sh

**Every module of the series loads alone**: none missing, in any start of any configuration. In kB
(PSS, RSS) and seconds from ostserver's launch:

| Configuration | The protocol answers | Every module in the dump | ostserver: PSS | anonymous | threads | the module's worker: PSS | anonymous | RSS | threads | OST's processes, PSS | every process, PSS |
|---|---|---|---|---|---|---|---|---|---|---|---|
| `core` | 0.32 (0.32–0.32) s | — | 52 594 (52 228–53 028) | 13 640 (13 536–13 696) | 13 (13–13) | — | — | — | — | 52 594 (52 228–53 028) | 87 529 (87 158–87 547) |
| `bare` | 0.25 (0.25–0.25) s | — | 44 110 (44 089–44 876) | 12 560 (12 372–12 608) | 13 (13–13) | — | — | — | — | 44 110 (44 089–44 876) | 78 980 (78 701–79 451) |
| `allsky`, `worker:Allsky` | 0.37 (0.36–0.38) s | 0.38 (0.37–0.38) s | 40 563 (40 167–40 843) | 13 704 (13 508–13 768) | 2 (2–2) | 22 942 (22 725–23 182) | 7 844 (7 804–7 864) | 48 756 (48 252–48 808) | 13 (13–13) | 63 505 (62 892–64 025) | 97 835 (96 665–98 260) |
| `blindpec`, `worker:BlindPec` | 0.32 (0.31–0.33) s | 0.37 (0.34–0.39) s | 39 866 (39 518–39 951) | 13 924 (13 900–13 960) | 2 (2–2) | 25 187 (24 938–25 446) | 8 356 (8 292–8 452) | 51 932 (51 892–52 380) | 13 (13–13) | 64 804 (64 705–65 397) | 99 138 (98 929–99 620) |
| `dummy`, `worker:Dummy` | 0.3 (0.3–0.37) s | 0.37 (0.32–0.38) s | 41 205 (41 019–41 662) | 14 100 (13 780–14 132) | 2 (2–2) | 23 146 (23 024–23 249) | 8 264 (8 244–8 352) | 48 624 (48 600–48 692) | 13 (13–13) | 64 351 (64 043–64 911) | 98 454 (98 378–98 639) |
| `focus`, `worker:d1-Focus` | 0.34 (0.32–0.36) s | 0.35 (0.34–0.37) s | 40 619 (40 543–40 987) | 13 608 (13 484–13 612) | 2 (2–2) | 23 147 (23 088–23 211) | 8 016 (7 916–8 100) | 48 900 (48 624–49 128) | 13 (13–13) | 63 754 (63 707–64 134) | 98 165 (98 035–98 288) |
| `guider`, `worker:d1-Guider` | 0.33 (0.32–0.33) s | 0.35 (0.34–0.35) s | 41 340 (40 565–41 479) | 13 912 (13 872–14 016) | 2 (2–2) | 22 811 (22 638–23 472) | 8 200 (8 076–8 224) | 48 784 (48 252–48 924) | 13 (13–13) | 64 290 (63 203–64 812) | 98 568 (97 762–99 122) |
| `indipanel`, `worker:IndiPanel` | 0.32 (0.29–0.34) s | 0.35 (0.32–0.36) s | 41 684 (41 151–42 381) | 14 320 (14 080–14 628) | 2 (2–2) | 25 415 (25 273–25 687) | 10 712 (10 420–10 772) | 50 860 (50 800–51 132) | 13 (13–13) | 66 957 (66 566–68 068) | 101 279 (100 899–102 381) |
| `inspector`, `worker:d1-Inspector` | 0.37 (0.37–0.38) s | 0.38 (0.37–0.38) s | 40 978 (40 684–41 113) | 13 736 (13 704–13 784) | 2 (2–2) | 22 724 (22 681–23 227) | 8 004 (7 900–8 064) | 48 156 (48 024–48 204) | 13 (13–13) | 63 794 (63 408–64 205) | 98 095 (97 632–98 527) |
| `meteo`, `worker:Meteo` | 0.35 (0.34–0.39) s | 0.36 (0.34–0.4) s | 40 255 (40 132–41 061) | 13 448 (13 396–13 476) | 2 (2–2) | 22 016 (21 717–22 180) | 7 640 (7 608–7 672) | 47 572 (47 264–47 696) | 13 (13–13) | 62 435 (61 849–63 077) | 96 675 (96 285–97 478) |
| `monitor`, `worker:d1-Monitor` | 0.35 (0.33–0.37) s | 0.35 (0.34–0.37) s | 40 369 (40 146–41 291) | 13 248 (13 212–13 408) | 2 (2–2) | 20 891 (20 874–21 058) | 6 528 (6 496–6 552) | 45 724 (45 656–45 944) | 12 (12–12) | 61 243 (61 037–62 349) | 94 590 (94 366–95 822) |
| `navigator`, `worker:d1-Navigator` | 0.34 (0.33–0.34) s | 0.34 (0.34–0.35) s | 41 025 (40 974–41 435) | 13 584 (13 576–13 648) | 2 (2–2) | 22 851 (22 488–23 142) | 7 900 (7 816–7 948) | 47 948 (47 500–48 228) | 13 (13–13) | 63 923 (63 876–64 116) | 98 282 (98 262–98 478) |
| `parkmanager`, `worker:d1-Parkmanager` | 0.35 (0.34–0.36) s | 0.36 (0.35–0.36) s | 40 695 (40 571–41 003) | 13 460 (13 308–13 500) | 2 (2–2) | 22 839 (22 411–22 857) | 7 720 (7 536–7 752) | 47 696 (47 340–47 816) | 13 (13–13) | 63 552 (62 982–63 842) | 97 318 (97 248–97 949) |
| `planner`, `worker:d1-Planner` | 0.36 (0.35–0.38) s | 0.37 (0.35–0.38) s | 41 111 (41 107–41 334) | 13 540 (13 520–13 548) | 2 (2–2) | 22 434 (22 361–22 600) | 7 792 (7 708–7 800) | 47 688 (47 388–47 764) | 13 (13–13) | 63 541 (63 472–63 934) | 97 913 (97 849–98 193) |
| `polar`, `worker:d1-Polar` | 0.36 (0.36–0.38) s | 0.37 (0.37–0.39) s | 40 078 (40 044–40 686) | 13 480 (13 440–13 652) | 2 (2–2) | 22 355 (22 087–23 071) | 7 768 (7 768–7 780) | 47 960 (47 880–48 640) | 13 (13–13) | 62 433 (62 131–63 757) | 96 846 (96 446–97 947) |
| `sequencer`, `worker:d1-Sequencer` | 0.32 (0.32–0.36) s | 0.34 (0.33–0.38) s | 40 345 (40 081–40 425) | 13 856 (13 828–13 892) | 2 (2–2) | 22 942 (22 837–23 273) | 8 240 (8 228–8 372) | 49 228 (48 944–49 476) | 13 (13–13) | 63 287 (62 918–63 698) | 97 605 (97 232–97 974) |
| `stacker`, `worker:Stacker` | 0.34 (0.33–0.35) s | 0.35 (0.34–0.36) s | 39 898 (39 866–40 514) | 13 532 (13 504–13 592) | 2 (2–2) | 22 978 (22 727–23 511) | 8 188 (8 084–8 200) | 48 888 (48 688–49 192) | 17 (17–17) | 62 844 (62 625–64 025) | 97 220 (96 958–97 803) |
| `all` | 0.72 (0.7–0.79) s | 0.76 (0.74–8.51) s | 212 897 (212 776–222 623) | 201 832 (201 620–211 532) | 2 (2–2) | below | below | below | below | 406 566 (400 724–407 480) | 434 694 (431 650–440 467) |
| `bench` | 0.34 (0.29–0.35) s | 0.35 (0.31–0.36) s | 38 204 (38 103–38 231) | 13 768 (13 652–13 916) | 2 (2–2) | below | below | below | below | 76 766 (76 221–77 005) | 90 531 (90 401–90 852) |

What it says:

- **PSS divides each shared page between the processes that map it**: ostserver's falls from
  52.6 MB in `core` to about 40 MB as soon as a worker maps the same libraries. The sums compare;
  a process alone does not. **A module alone costs 8.6 to 14.4 MB of PSS beyond `core`** (OST's
  processes: 61.2 MB with the monitor, 67.0 MB with the INDI panel, 62.4–64.8 MB for the others);
  its worker 20.9 to 25.4 MB of PSS, of which 6.5 to 10.7 MB anonymous, its own.
- **The modules installed cost the core 8.5 MB of PSS** (`core` against `bare`, 52.6 MB against
  44.1) and 23 libraries mapped, 62.1 MB on disk: the fifteen `libost*.so`, and what they link that
  the core does not (Qt6Scxml, Qt6StateMachine, OpenCV's calib3d, dnn, features2d, flann and video,
  protobuf). A module not used but installed is paid in ostserver.
- **ostserver has 13 threads alone (`core`, `bare`), 2 as soon as a module is loaded**, its workers
  13 each (the monitor's 12, the stacker's 17): measured, not diagnosed.
- **`all`, the fifteen together, costs 406.6 MB of PSS in OST's processes** (434.7 MB with INDI's),
  and **ostserver alone 212.9 MB, of which 201.8 MB anonymous** — 13.6 MB when one module is loaded:
  ostserver's own memory, with fifteen workers, is more than the fifteen workers' together (each
  9.2 to 14.6 MB of PSS there, 6.7 to 10.5 MB anonymous). Measured on 3 starts (201.6 to
  211.5 MB). One of the 3 starts took 8.5 s until every module was in the dump, the others 0.74
  and 0.76 s. **Diagnosed by [M8](#m8-what-ostserver-holds-beyond-its-core)**: memory freed after
  the start's relay of the modules' events to the workers, which glibc keeps for a few minutes.
- **The INDI side** (`core`): indiserver 2.0 MB of PSS, each of the eight simulators 3.8 to 4.4 MB
  (17 MB of RSS, 68 libraries, 48.3 MB on disk), the same in every configuration.
- **Starting**: the protocol answers at 0.25 s (`bare`), 0.32 s (`core`), 0.30 to 0.37 s with one
  module, which is in the dump at most 0.07 s later (the medians'); 0.72 s and 0.76 s with the fifteen.

`all`, each process (kB):

| Process | PSS | anonymous | RSS | threads | libraries mapped |
|---|---|---|---|---|---|
| `indi_simulator_ccd` | 3 368 (3 355–3 430) | 2 444 (2 444–2 452) | 17 616 (17 608–17 824) | 4 (4–4) | 68 (48.3 MB) |
| `indi_simulator_dome` | 3 031 (3 007–3 058) | 2 228 (2 228–2 244) | 17 128 (16 992–17 196) | 1 (1–1) | 68 (48.3 MB) |
| `indi_simulator_focus` | 3 013 (2 980–3 024) | 2 220 (2 220–2 228) | 16 872 (16 768–16 920) | 1 (1–1) | 68 (48.3 MB) |
| `indi_simulator_gps` | 2 910 (2 886–2 941) | 2 192 (2 188–2 192) | 16 604 (16 588–16 680) | 1 (1–1) | 68 (48.3 MB) |
| `indi_simulator_guide` | 3 339 (3 299–3 390) | 2 396 (2 396–2 396) | 17 464 (17 420–17 584) | 4 (4–4) | 68 (48.3 MB) |
| `indi_simulator_telescope` | 3 406 (3 395–3 457) | 2 356 (2 356–2 356) | 17 604 (17 548–17 624) | 1 (1–1) | 69 (48.3 MB) |
| `indi_simulator_weather` | 2 993 (2 954–3 013) | 2 232 (2 232–2 232) | 16 952 (16 880–16 952) | 1 (1–1) | 68 (48.3 MB) |
| `indi_simulator_wheel` | 2 932 (2 894–2 935) | 2 196 (2 188–2 196) | 16 656 (16 576–16 712) | 1 (1–1) | 68 (48.3 MB) |
| `indiserver` | 5 939 (3 159–7 933) | 5 496 (2 704–7 488) | 9 584 (7 004–11 616) | 1 (1–1) | 7 (10.3 MB) |
| `ostserver` | 212 897 (212 776–222 623) | 201 832 (201 620–211 532) | 255 048 (254 660–264 472) | 2 (2–2) | 146 (280.5 MB) |
| `worker:Allsky` | 12 446 (12 311–13 021) | 9 728 (9 636–10 372) | 50 424 (50 048–50 656) | 13 (13–13) | 122 (220.9 MB) |
| `worker:BlindPec` | 14 575 (14 389–14 980) | 10 296 (10 160–10 744) | 53 592 (53 424–54 052) | 13 (13–13) | 129 (234.4 MB) |
| `worker:Dummy` | 12 748 (12 733–13 252) | 10 264 (10 244–10 752) | 50 616 (50 084–50 628) | 13 (13–13) | 122 (220.4 MB) |
| `worker:IndiPanel` | 13 510 (13 276–13 786) | 10 532 (10 496–10 892) | 50 872 (50 796–51 004) | 13 (13–13) | 122 (220.5 MB) |
| `worker:Meteo` | 12 363 (12 137–12 591) | 9 928 (9 688–10 176) | 49 608 (49 332–49 952) | 13 (13–13) | 122 (220.6 MB) |
| `worker:Stacker` | 13 122 (12 596–13 183) | 10 332 (9 844–10 376) | 50 788 (50 592–51 156) | 17 (17–17) | 125 (228.1 MB) |
| `worker:d1-Focus` | 12 735 (12 484–13 446) | 10 016 (9 688–10 540) | 50 960 (50 764–51 140) | 13 (13–13) | 123 (222.2 MB) |
| `worker:d1-Guider` | 12 815 (10 630–13 369) | 10 220 (8 016–10 752) | 51 036 (48 616–51 084) | 13 (13–13) | 123 (221.7 MB) |
| `worker:d1-Inspector` | 12 415 (12 233–12 977) | 9 772 (9 692–10 476) | 50 084 (49 596–50 248) | 13 (13–13) | 122 (221.6 MB) |
| `worker:d1-Monitor` | 9 172 (9 150–9 235) | 6 732 (6 700–6 732) | 46 268 (46 240–46 640) | 12 (12–12) | 122 (220.6 MB) |
| `worker:d1-Navigator` | 12 114 (12 059–12 928) | 9 592 (9 588–10 440) | 49 984 (49 788–50 564) | 13 (13–13) | 122 (220.3 MB) |
| `worker:d1-Parkmanager` | 12 487 (12 268–12 733) | 9 800 (9 748–10 264) | 49 788 (49 648–50 372) | 13 (13–13) | 122 (220.4 MB) |
| `worker:d1-Planner` | 12 368 (12 218–12 718) | 9 776 (9 680–10 200) | 49 792 (49 440–49 820) | 13 (13–13) | 122 (220.8 MB) |
| `worker:d1-Polar` | 12 284 (12 171–12 869) | 9 576 (9 564–10 320) | 49 876 (49 812–50 284) | 13 (13–13) | 123 (220.9 MB) |
| `worker:d1-Sequencer` | 13 036 (12 779–13 762) | 10 180 (9 972–10 716) | 51 012 (50 596–51 888) | 13 (13–13) | 123 (222.0 MB) |


`bench`: OST's processes 76.8 MB of PSS (ostserver 38.2 MB, the navigator's and the inspector's
workers 19.3 and 19.2 MB), beside M1's 32.3, 19.3 and 19.4 MB (run 3368, the series of T2).

**The libraries.** The observed JSON lists, for each process of each configuration, the libraries
it maps with their size on disk (`measures.M6.configurations.<configuration>.processes`, and
`library_sizes`); M6 prints what a module's worker maps beyond the bare core's ostserver:

| The module's worker maps, beyond `bare`'s ostserver | Modules |
|---|---|
| its own library, nothing else | allsky, dummy, indipanel, inspector, meteo, monitor, navigator, parkmanager, planner |
| and Qt6Scxml (about 0.5 MB on disk) | focus, sequencer |
| and Qt6StateMachine (0.4 MB) | guider, polar |
| and OpenCV's calib3d, features2d and flann (10.2 MB with liboststacker) | stacker |
| and Qt6StateMachine, OpenCV's calib3d, dnn, features2d, flann and video, protobuf (16.5 MB with libostblindpec) | blindpec |

**What a module pulls in is next to nothing: the core already maps it.** The bare core maps 123
libraries, 218.3 MB on disk, 120 of them third parties' (182.4 MB): Qt (Core, Gui, Widgets…),
OpenCV's core and imgproc, OpenBLAS (38.6 MB), ICU's data (33.1 MB), libnova… — ostserver links
them through `libostbasemodule`, and every worker was ostserver again, mapping them too (it has its own
host since the lot L16, below, which links `libostbasemodule` all the same). Splitting
OST so that a configuration loads less is a matter of what ostserver and `libostbasemodule` link,
not of the modules.

**On disk** (`disk_bytes`, the build as `bench.sh` leaves it, not stripped by the bench):

| | |
|---|---|
| `ostserver` | 14.4 MB |
| `libostbasemodule.so`, `libostindimodule.so` | 31.0 MB, 3.6 MB |
| the fifteen modules' `libost*.so` | allsky 3.0, blindpec 3.7, dummy 2.5, focus 3.8, guider 3.4, indipanel 2.6, inspector 3.7, meteo 2.7, monitor 2.7, navigator 2.4, parkmanager 2.5, planner 2.9, polar 2.6, sequencer 3.5, stacker 6.6 MB |
| every `libost*.so` together | 83.3 MB |
| `libstellarsolver6.so.2.7` | 1.4 MB |
| the third parties' libraries a configuration maps, each counted once | OST's processes: 128 libraries, 195.8 MB, in every configuration where the modules are installed (ostserver maps them all); 120, 182.4 MB in `bare`. INDI's processes add 2 (0.1 MB) |

**A module in ostserver's own process no longer exists.** `Controller::isModuleTypeIsolated()`
(`src/controller.cpp`) isolates every library but `globaldatastore`, and nothing selects it: no
option, no setting. The in-process branch of `Controller::loadModule()` is still in the code, after
the isolated one, but no module reaches it: `all` is measured in the only mode there is, every
module in its worker (the lot L7, `07-out-of-process-modules/`).

**The client found wanting.** M6's `all` first broke the client (trial run 3659: « the server
closed the WebSocket »; run 3665: the protocol never answered): a dump of fifteen modules arrives in
several reads, and a read that timed out in the middle of a frame lost the frame's header, the next
read taking its payload for a header. `ost_client.py` now takes a frame from its buffer only once
it is whole; checked against a server sending a 300 kB frame in 50 kB pieces 0.3 s apart, read with
a 0.1 s timeout: the old client loses the frame, this one reads it and the next. M6 also waits 15 s
for a DU, which waits for each worker's dump.

**On the Pi** (arm64; the human's to play, A5 of the atomisation): M6 and M7, from the
repository's root, against a build of OST with the series — the tree `bench.sh source` leaves in
`/tmp/ost-bench/ostserver`, built with both lists of `bench.sh`, `OST_TARGETS` and
`OST_MEASURE_TARGETS`, against INDI 2.0 or later:

    cmake -S /tmp/ost-bench/ostserver -B /tmp/ost-bench/build -G Ninja -DCMAKE_BUILD_TYPE=Release
    cmake --build /tmp/ost-bench/build --target <OST_TARGETS> <OST_MEASURE_TARGETS>
    python3 -I 5_App/ost/ost_bench.py --build /tmp/ost-bench/build --work /tmp/ost-bench/runs-m --bench 5_App/ost --only measures:m6,measures:m7

It needs python3 (its standard library only), `/proc`, and what the bench already needs: indiserver,
`indi_getprop` and `d1`'s eight simulators (`indi_simulator_telescope`, `_ccd`, `_guide`, `_dome`,
`_weather`, `_wheel`, `_gps`, `_focus`: INDI's `indi-bin`); nothing of x86's. One configuration at
a time is `--only measures:m6:<configuration>`. **`all` may not fit in the Zero 2 W's 512 MB**: it
took 435 MB of PSS on the runner.

**With the lot L11** (#476, `11-build-and-links/`: libindi as a client only, OpenCV out of the base,
zeroconf on option), trial run 3962, every configuration above but `bench`, before and after the lot
in one run, both as the bench builds and as the Debian package links (`--no-as-needed`): `bare` maps
97 libraries (155.7 MB) instead of 123 (218.4 MB), 98 instead of 429 (623.8 MB) as the package links;
a module's worker 96 to 110 instead of 122 to 129, 97 instead of 428 as the package links for a module
that does not call OpenCV, its anonymous memory 5 MB instead of 27; `all`, OST's processes, 152.0 MB
of PSS instead of 188.5, and 305.4 instead of 569.4 as the package links. **The modules installed cost
the core less** (`core` against `bare`): 127 libraries against 97 with the lot. The tables, each
module, in [its README](upstream-patches/11-build-and-links/README.md).

**With the lot L13** (#479, `13-extract-without-solving/`: the solver out of the base, the extraction on
SEP alone, gsl and Qt Widgets linked where they are called), trial run 4032, the same configurations
before and after the lot in one run, both link modes: the worker of a module that does not resolve
maps 3 to 5 libraries less (StellarSolver, wcslib, Qt Widgets, and gsl unless it calls it), 10.1 to
15.7 MB on disk; `bare` 92 libraries (140.0 MB) instead of 97 (155.7); `all`, OST's processes, 149.6 MB
of PSS instead of 158.2 as the bench builds. ostserver still maps StellarSolver when a module that
resolves is installed (`Controller::checkModules()`). The tables in [its README](upstream-patches/13-extract-without-solving/README.md).

**With the lot L16** (#491, `16-thin-worker-host/`: each worker in its host, nine modules under
`QCoreApplication`), trial run 4283, the same configurations before and after the lot in one job, both
link modes: a worker maps 4 or 5 libraries fewer (Qt WebSockets, Qt Xml, avahi's two, and Qt's platform plugin under `QCoreApplication`), its PSS 0.3 to 1.6 MB less, its anonymous memory −0.2 to +0.1 MB; ostserver's PSS up to 1.2 MB more, the pages it no longer shares; OST's processes, −0.8 to +0.4 MB with one module, 149.4 MB instead of 150.2 with the fifteen, 255.5 instead of 258.2 as the package links. The tables in [its README](upstream-patches/16-thin-worker-host/README.md).

**With L11.8 to L11.10** (#604, OST's tools out of its core), trial run 5671, `bare`, the monitor, dummy, focus and
`all`, before and after the three patches in one job, both link modes: the workers of the modules without a tool and
ostserver map the core's two libraries 7.3 MB smaller on disk (and, as the bench builds, no longer `libcfitsio`), a
worker whose module takes images maps `libosttools.so` more; PSS moves by less than a megabyte — `bare` 36.2 → 35.6 MB
as the bench builds, 36.1 → 35.4 as the package links; `all`, OST's processes, 143.2 → 141.8 MB and 236.1 → 237.0. The
tables in [L11's README](upstream-patches/11-build-and-links/README.md#m6-before-and-after-l118-to-l1110).

### M8, what ostserver holds beyond its core

The question M6 left: **what in ostserver — the controller, not a worker — holds about 190 MB more
anonymous memory with the fifteen modules loaded than with one?** The answer, measured: **nothing it
uses**. It is memory freed after the start's relay of the modules' events to the workers, which
glibc's heap keeps for a few minutes before it gives it back. Played by `--only measures:m8`, or one
configuration by `measures:m8:<configuration>` (`ost_bench.py`, `M8_STEPS`, `m8`):

- **the steps**, each the step before and more, on M6's labels and profiles and d1's eight
  simulators, configurations `m8-<step>`:
  - `1`: the navigator;
  - `2`: + the inspector;
  - `4`: + the focus module, the guider;
  - `8`: + the sequencer, the planner, parkmanager, the monitor;
  - `8b`: the navigator and the seven `8` does not load: allsky, BlindPEC, dummy, the INDI panel,
    meteo, polar, the stacker;
  - `15`: the fifteen (M6's `all`);
- **installed or loaded**: `core` and `bare` (M6's: no module loaded, the fifteen installed or none),
  and `1-alone`, the navigator loaded with only its library installed (`<work>/m8-alone-bin`, as
  M6's `bare`);
- each started 3 times from nothing; 10 s after every module is in the dump (M6's settle), no
  client connected: ostserver's PSS and `Pss_Anon`, and its anonymous memory by where it lies
  (`/proc/<pid>/smaps`: the brk **heap** — glibc's main arena, where ostserver's main thread
  allocates —, the anonymous mappings, the files' anonymous pages);
- **`idle`**: `15` started once, then left alone 600 s, no client, a reading every 60 s;
- **`lc`**: `15` started once, a client connected from the protocol's first answer and reading
  every event (a DU every second until every module is in the dump, then 10 s more): the `lc` it
  received from each module — what each module's worker sent, which the controller sends to every
  client — and every event by kind; ostserver's memory then, the client still connected. Added with
  the lot L10 (#468), to count what L10.1 removes.

**Measured in trial run 3713** (the series of this tree, as M6; OST's image, the runner's x86-64, 12
cores), median (lowest–highest) of 3 starts, kB:

| Configuration | Loaded | Installed | ostserver: PSS | anonymous | of which the heap | its workers' PSS | every module in the dump |
|---|---|---|---|---|---|---|---|
| `bare` | 0 | none | 21 289 (21 221–21 541) | 12 580 (12 388–12 604) | 5 444 (5 192–5 448) | — | — |
| `core` | 0 | the fifteen | 28 685 (28 541–29 155) | 13 724 (13 636–13 828) | 5 828 (5 828–5 832) | — | — |
| `1-alone` | 1 | the navigator | 24 333 (23 927–24 845) | 12 660 (12 640–12 692) | 5 916 (5 904–5 920) | 16 173 | 0.29 s |
| `1` | 1 | the fifteen | 27 076 (27 060–27 646) | 13 784 (13 604–13 808) | 6 548 (6 504–6 552) | 12 678 | 0.37 s |
| `2` | 2 | the fifteen | 30 392 (30 013–36 196) | 14 292 (14 220–14 336) | 7 044 (6 960–7 116) | 29 885 | 0.39 s |
| `4` | 4 | the fifteen | 29 564 (28 979–32 850) | 16 152 (15 296–19 336) | 8 964 (8 252–12 164) | 53 719 | 0.42 s |
| `8` | 8 | the fifteen | 32 317 (28 900–32 832) | 20 804 (17 404–21 348) | 13 892 (10 624–14 380) | 96 370 | 0.54 s |
| `8b` | 8 | the fifteen | 32 364 (31 767–32 683) | 22 112 (21 744–22 640) | 15 272 (14 936–15 360) | 102 396 | 0.60 s |
| `15` | 15 | the fifteen | 218 056 (212 824–257 941) | 209 856 (201 828–247 060) | 202 600 (194 676–239 824) | 184 047 | 9.19 (1.12–10.87) s |

**The curve.** ostserver's anonymous memory grows by about 1 MB per module up to eight, then jumps:
13.8 MB with one, 20.8 and 22.1 MB with two different sets of eight, 209.9 MB with fifteen. It is
not one module: the two sets of eight, which share only the navigator, give the same figure. All of
the excess is in the **brk heap**, never in the anonymous mappings (2.7 to 3.8 MB in every
configuration, 63 to 94 mappings) nor the files' pages (4.1 MB). With fifteen, every module is in
the dump 9 s after the launch, against 0.6 s with eight.

**Installed or loaded: loaded.** With nothing loaded, the fifteen installed cost ostserver 1.1 MB
of anonymous memory (`core` 13.7 MB, `bare` 12.6 MB: the libraries' relocations and data, 4.1 MB of
anonymous file pages against 3.6); the same 1.1 MB with the navigator loaded (`1` 13.8 MB,
`1-alone` 12.7 MB). The installed modules do not make the excess: the probe of the modules
(`Controller::checkModules()`, `src/controller.cpp:1114-1163` of the series' tree), which
instantiates each installed module in ostserver, costs 1.1 MB and does not grow with what is loaded.

**Fixed or growing: neither — it falls.** `idle`, in the same run, ostserver alone with its fifteen
workers and no client, kB:

| After the reading at settle | 0 s | 60 s | 120 s | 180 s | 240 s | 300 to 600 s |
|---|---|---|---|---|---|---|
| ostserver, anonymous | 212 344 | 192 316 | 14 848 | 14 848 | 5 028 | 5 028–5 032 |
| of which the heap | 205 160 | 191 180 | 14 284 | 14 284 | 4 464 | 4 464 |
| ostserver, PSS | 223 351 | 203 248 | 25 807 | 25 810 | 15 488 | 15 199–15 379 |

The fifteen workers live throughout; ostserver takes 2.5 s of CPU in the 600 s (its timers and the
workers' INDI traffic relayed). **The excess is reached at the start, held one to two minutes, then
given back to the system**: at 240 s, ostserver holds less anonymous memory than `core`. The
allocation whose release lets glibc's heap shrink, one or two minutes after the start, was not
looked for.

**The cause.** A diagnostic patch, played in trial only and never part of the series
(`5_App/ost/trial-464/diag.patch` in this branch's commit `8d5884a`, removed from the tree since),
gave ostserver, with `OST_DIAG_MEMORY` set, a line on stderr every second: its heap as glibc counts
it (`mallinfo2()`: `uordblks` in use, `fordblks` free and kept), and, from `ModuleProcessProxy`,
the messages and bytes relayed to the workers (`sendOtherModuleEvent()`), the lines received from
them by kind, and the bytes written to the workers' sockets and not yet sent
(`QLocalSocket::bytesToWrite()`, all the proxies together); on demand, `malloc_trim(0)` and the
same figures after. With `OST_DIAG_NO_LC_RELAY` set, `sendOtherModuleEvent()` returned at once for
an `lc` event. Trial runs 3713 and 3727, on the steps' configurations, ostserver read 10 s after
every module is in the dump:

| | `1` | `2` | `4` | `8` | `8b` | `15` | `15`, `lc` not relayed |
|---|---|---|---|---|---|---|---|
| `lc` lines received from each INDI module's worker (the monitor sends none) | 483 | 934 | 1 586 | 2 203–2 355 | 2 119–2 251 | 3 607–3 917 | 2 796–3 403 |
| lines received from the workers, every kind | 497 | 1 893 | 6 397 | 16 123 | 18 151 | 53 911 | 41 757–47 097 |
| messages relayed to the workers | 665 | 4 092 | 26 128 | 128 626 | 145 184 | 808 010 | 10 318–10 328 |
| bytes relayed to the workers | 0.2 MB | 1.2 MB | 8.0 MB | 40.7 MB | 45.7 MB | 257.8 MB | 4.7–4.9 MB |
| bytes waiting in the workers' sockets, at most | 31 kB | 102 kB | 487 kB | 31.8 MB | 33.7 MB | **220.2 MB** | 0.4–0.6 MB |
| the heap in use, at most | 6.0 MB | 6.4 MB | 7.3 MB | 40.5 MB | 42.5 MB | **244.4 MB** | 13.0–13.1 MB |
| the heap in use, at the reading | 6.0 MB | 6.4 MB | 7.3 MB | 8.7 MB | 8.7 MB | 13.5 MB | 13.0–13.1 MB |
| ostserver, anonymous, at the reading | 13.5 MB | 14.5 MB | 16.2 MB | 21.5 MB | 22.4 MB | **212.6 MB** | **24.5–25.0 MB** |
| the same after `malloc_trim(0)` | 12.7 MB | 12.9 MB | 13.9 MB | 15.4 MB | 15.4 MB | **20.1 MB** | 19.4–19.7 MB |

(`15`'s columns: run 3727, one start; run 3713 gave the same in two starts — anonymous 211.9 and
212.1 MB, 19.9 and 18.9 MB after `malloc_trim(0)`, at most 197.7 and 202.9 MB waiting in the
sockets. `15`, `lc` not relayed: two starts.)

What it says:

- **At the reading, ostserver uses 13.5 MB of heap with fifteen modules**; the 198 MB beyond it are
  free chunks glibc keeps in its main arena (`fordblks`), and `malloc_trim(0)` gives them back:
  212.6 MB of anonymous memory become 20.1 MB.
- **They were in use 1 s before: the peak is the relay to the workers.** During the start, the heap
  in use climbs to 244.4 MB, 9.4 s after the launch, and of it 220.2 MB — nine tenths — are bytes
  written to the workers' sockets and not yet sent; they drain in the next second, and the heap
  falls to 13.5 MB in use. The line that allocates them is
  **`src/moduleprocessproxy.cpp:247`** of the series' tree, `_socket->write(bytes)` in
  `ModuleProcessProxy::sendOtherModuleEvent()` (lines 233-248): the bytes are copied into the
  `QLocalSocket`'s write buffer, which holds them until the worker's socket takes them. It is called
  for every worker (`src/controller.cpp:344-348`, `Controller::otherModuleEvent` connected to each
  proxy) at each event a worker sends, which the controller relays to all of them
  (`src/controller.cpp:350-380`, the `emit otherModuleEvent(...)` of line 372): 53 911 lines received
  make 808 010 messages, 257.8 MB, in about 8 s, while every worker is busy with the same storm.
- **What is relayed is the modules' `lc`**: 98 % of the lines received, in every step (52 904 of
  53 895 with fifteen). A
  module's worker sends an `lc` with the whole list at each change of one of its lists
  (`Datastore::onLovChanged()`, `libs/datastore.cpp:370-374`), and an INDI module empties then refills
  its ten lists of devices at every update of a device's `CONNECTION` switch
  (`IndiModule::refreshDeviceslovs()`, `libs/indimodule.cpp:1096`, called from `updateProperty()`,
  line 324). The number of `lc` each worker sends grows with the number of modules (483 alone, 934
  with two, 3 607 to 3 917 with fifteen): read in the code, not measured apart — every INDI module
  asks every device to connect at its start (`OnStartupConnectDevices()`, line 403), and each
  `CONNECTION` update that follows reaches every module. Relayed to every worker, the traffic grows
  then faster than the square of the number of modules.
- **The proof by the cut**: the same patch, `lc` not relayed to the workers
  (`OST_DIAG_NO_LC_RELAY`), and nothing else changed — the workers still send their `lc`, the
  controller still relays every other event. With fifteen modules, at most 0.6 MB waits in the
  sockets, the heap in use peaks at 13.1 MB, and **ostserver holds 24.5 and 25.0 MB of anonymous
  memory**, against 212.6: the excess over one module (13.5 to 13.8 MB) falls from 199 MB to 11 MB,
  **94 to 95 % of it**; every module is in the dump at 3.5 to 3.7 s, against 10.5. With one module the cut
  changes nothing (13.8 MB): one worker has no other to relay to but itself.
- **Why it jumps between eight and fifteen**: the relayed bytes (40.7 MB with eight, 257.8 MB with
  fifteen) grow faster than the workers drain them; with eight, 31.8 MB waited at most and glibc
  kept 6 MB of it (21.5 MB anonymous, 15.4 MB after `malloc_trim(0)`); with fifteen, 220 MB, all
  kept. How much glibc keeps depends on what is still allocated above the freed chunks in the heap,
  hence the spread of `15` (201.8 to 247.1 MB over its 3 starts).

**For the atomisation** (`plans/atomisation-ost.md` § 6.1): the cause is the relay to the workers,
not the probe of the modules — the dynamic loading of the modules removes it only if fewer workers
run at a time. What was not tried: heaptrack (Ubuntu 26.04's, on the build with debug information)
profiled `1` (a peak of 6.6 MB of heap), but under it ostserver with fifteen
modules did not answer the protocol within the 60 s the measure gives it (trial run 3727); the counters and the cut
above answer without it.

**With the lot L10** (#468, `10-module-event-relay/`: the lists written again only when they change,
no `lc` relayed to the workers, the other events only to the workers that read them), trial run
3804: `15` gives ostserver **21.5 MB** of anonymous memory (20.9–22.4), its heap 14.6 MB, every
module in the dump at 0.66 s, against 211.1 MB (202.3–213.2) and 8.7 s without the lot in the same
run; `lc` counts 73 to 151 `lc` per module's worker at the start, against 2 954 to 3 160. The
detail, each patch alone and without each, in [its README](upstream-patches/10-module-event-relay/README.md).

### M7, the cost of a pose

OST on `stacker` (the stacker and the inspector, the camera simulator),
in four conditions: the stacker stopped, then playing; in each, a client of the protocol connected
throughout and reading everything, as a front would, then **no client at all** (a client connects
to send the shot and leaves at once). In each condition, an idle window of 15 s, then **N = 10
single shots of the inspector** (`M7_POSES`), each over when its JPEG is written again, the frame
stacked when the stacker plays, and its workers have stopped computing for 0.5 s; the CPU time of
each process (`/proc/<pid>/stat`, `utime` + `stime`) over the 10 poses, per pose, net of the idle
window's rate (raw beside it). The modules that consume images and that the bench drives by a
capture of their own are the inspector (its single shot) and the stacker (the images of captures it
did not ask for); the navigator's capture follows a goto and a plate solving that fails here, the
focus module's, the guider's, polar's and BlindPEC's need stars and loops the bench does not measure
by the pose, allsky's runs on its own delay: not measured here.

Trial run 3670, ms of CPU per pose, net of idle (raw):

| | The inspector, a client | The inspector, no client | The stacker playing, a client | The stacker playing, no client |
|---|---|---|---|---|
| `worker:Inspector` | 87 (87) | 79 (80) | 81 (85) | 78 (79) |
| `worker:Stacker` | -1 (2) | 3 (3) | 104 (106) | 96 (97) |
| ostserver | 6 (6) | 4 (6) | 9 (11) | 7 (8) |
| indiserver | 3 (6) | 4 (5) | 3 (7) | 4 (5) |
| `indi_simulator_ccd` | 23 (25) | 25 (25) | 26 (28) | 27 (27) |
| `indi_simulator_telescope` | -3 (0) | -1 (0) | 1 (3) | 0 (0) |
| 10 poses, 10 stacked when it plays | 26.1 s | 18.0 s | 30.0 s | 10.5 s |

- **The preview is prepared without anyone to see it**: the inspector's worker spends about 80 ms
  per pose with no client connected — its JPEGs and what it computes to publish —, what it spends
  with one. **A connected client changes nothing beyond the noise**: ostserver 6 and 9 ms per pose
  with one, 4 and 7 without, in run 3670; the same or reversed in runs 3652 and 3659.
- **Stacking costs the stacker's worker about 100 ms per pose**, beside the inspector's 80.
- **The noise**: the kernel counts CPU time in ticks of 10 ms, so per pose to about 1 ms; the idle
  window's rate, subtracted, makes the negatives (a process idle in both). Between trials on the
  runner, the inspector's worker gave 75 to 87 ms per pose (runs 3652 and 3670) and 103 to 111 ms
  (run 3659), the stacker's 87 to 118 ms: the runner is shared, its load moves the figures by a
  third. M7 compares conditions measured in one run, not runs.
- The walls are the bench's waits, not a cost (a client reads its events between the polls).

**The inspector without its preview** (the lot L12): a fifth condition, right after « the inspector,
no client », the same with the inspector's `imgparms.preview` off (set by a client that leaves at
once); its JPEG no longer written, a pose is over when the camera's exposure is (`ExposureWatch`, an
INDI client of the bench that reads `CCD_EXPOSURE` only, connected from the idle window on) and the
workers have stopped computing. Trial run 4212, ms of CPU per pose, net of idle (raw):

| | The inspector, a client | The inspector, no client | **The same, its preview off** | The stacker playing, a client | The stacker playing, no client |
|---|---|---|---|---|---|
| `worker:Inspector` | 84 (84) | 75 (76) | **47 (47)** | 77 (79) | 78 (79) |
| `worker:Stacker` | 2 (2) | 1 (1) | 2 (2) | 73 (73) | 63 (64) |
| ostserver | 1 (4) | 3 (4) | 1 (3) | 7 (9) | 5 (6) |
| indiserver | 7 (10) | 17 (19) | 4 (5) | 3 (7) | 3 (5) |
| `indi_simulator_ccd` | 27 (29) | 31 (32) | 25 (26) | 24 (26) | 26 (26) |
| `indi_simulator_telescope` | -2 (1) | -1 (0) | 0 (1) | 2 (2) | 0 (1) |
| 10 poses, 10 stacked when it plays | 26.2 s | 16.4 s | 14.4 s, the JPEG rewritten 0 times | 31.1 s | 10.6 s |

- **The preview is about a third of the inspector's pose**: 28 ms of its 75 with no client, on the
  CCD simulator's frames — the histogram, the stretched `QImage` and its five JPEGs; the 47 ms left
  are the decoding, the statistics and its analyses.

### M9, what the front serves

`ost_bench.py --only measures:m9` (`OST_BENCH_ONLY=measures bash 5_App/ost/bench.sh build` first: the target
`frontend_www`, the front as the package installs it, is built only for the measures): no process started, no browser. The
tree `<build>/front-www`, followed as the study A2 followed it (§ 5.2): `index.html`; its style sheets; its `<script>`;
the static closure of `js/app.js`, `import … from` followed and `import()` not; the icon font its style sheets name. Then
each of the twelve screens of the registry at its first opening: its closure beyond the page's, with Chart.js and its
plugin when it waits for them at its load (`await loadChartLibs()`); then the sky's data, by depth. Each figure twice, as
it is and after gzip: `zlib` at nginx's default level, 1, for what the site compresses, the font as it is. A favicon
(8 539 or 48 391 bytes) is not counted, as in A2.

Run 4555, head `e4ab63b`; before and after, and A2's figures compared, in [L15's README](upstream-patches/15-front-on-demand/README.md#m9-before-and-after):

| Post | Before: files | bytes | gzip | After: files | bytes | gzip |
|---|---:|---:|---:|---:|---:|---:|
| `index.html` | 1 | 14 417 | 5 865 | 1 | 13 695 | 5 530 |
| style sheets | 4 | 82 326 | 31 140 | 4 | 82 662 | 31 241 |
| `<script>` | 2 | 212 240 | 83 551 | 0 | 0 | 0 |
| static closure of `js/app.js` | 39 | 1 204 651 | 438 913 | 17 | 412 339 | 155 800 |
| icon font | 1 | 323 740 | 323 740 | 1 | 323 740 | 323 740 |
| **the page** | **47** | **1 837 374** | **883 209** | **23** | **832 436** | **516 311** |

Each screen at its first opening, on top of the page, after the lot (before the lot, all of it was in the page):

| Screen | Files | Bytes | gzip |
|---|---:|---:|---:|
| guider | 3 | 247 825 | 96 948 |
| focus | 3 | 228 148 | 90 103 |
| sequencer | 2 | 15 935 | 6 812 |
| navigator | 9 | 669 406 | 234 604 |
| inspector | 2 | 17 710 | 7 494 |
| polar | 2 | 18 517 | 7 890 |
| parkmanager | 2 | 12 892 | 5 441 |
| monitor | 4 | 236 091 | 93 271 |
| planner | 2 | 15 039 | 6 441 |
| allsky | 2 | 13 298 | 5 635 |
| indipanel | 1 | 4 068 | 1 960 |
| stacker | 2 | 13 427 | 5 735 |

The sky's data, by depth, when the sky is built (in `celestial-data/`, the depth's stars and the five shared files, `mw.json` among them):

| Depth | Bytes | gzip |
|---|---:|---:|
| `light` | 1 746 940 | 420 511 |
| `deep` (the default) | 5 977 502 | 1 098 901 |
| `full` | 16 300 547 | 2 922 413 |

The page: 1 004 938 bytes fewer (− 54.7 %), 366 898 fewer after gzip (− 41.5 %).

The proof's criterion 12 checks these against a real page: the files counted are exactly those it asks for, and
what the real nginx sends for them is within 3 %. Reads no process's time: on the Pi, the page's loading time is A5's.

## Proving a patch red

Each patch's expectation must fail without it. A trial plays it on the runner (a
`trial-<ticket>-<subject>.yml` workflow, not kept in the tree): the patch's line taken out of
`upstream-patches/index.txt` and its file removed, then `bench.sh` with `OST_BENCH_ONLY` set to the
part of the bench that holds its expectation — `nominal`, `drops`, a drop alone (`drops:ostserver`,
`drops:indiserver`, `drops:driver`, `drops:worker`), `blobs`, `clients`, `conf`, `navfail`,
`allsky`, `logs`, `stacker` or one of its passes alone (`stacker:camera`, `stacker:stop`,
`stacker:dark`, `stacker:crop`, `stacker:burst`, `stacker:raise`, `stacker:indi`, `stacker:full`, `stacker:detect`,
`stacker:match`, `stacker:debayer`, `stacker:save`, `stacker:result`, `stacker:poll`), `masters`, `seqdelays`, `plandelays`, `park`, `slavegone`, `slaveabsent`, `restart`, `heartbeat`, `workerlog`, `relay`, `poses`, `slaves`,
`links`, `tools`, `stars`, `preview`, `workerhost`, `ondemand`, `envelope`, `missing`, `position`, `orphan`, `absence`,
`indiunit`, `package`, `fifo`, `gotoend`, comma-separated — which
`bench.sh` passes to `ost_bench.py --only`. The
job never sets it: `CI / ost-bench` plays every part but the stacker, frozen ([the stacker](#the-stacker-in-its-worker)),
which only such a trial plays now. A patch proved by [a test beside the
run](#the-tests-beside-the-run) fails `bench.sh` before the bench, whatever part is named. A trial
job of #433 also checks that the bench fails on the patch's own failure (its expectation, or the
test's `FAILED` line), not on another: a build that breaks is no proof.

**An imported upstream commit is proved red by its lot, not commit by commit**: the rule above was
written for our patches, each one fix, each its expectation. A branch of Gehelem's is imported
whole, its intermediate commits kept ([above](#an-upstream-commit-imported)), and the bench judges
what the branch gives, not each step of it: the trial takes every line of the lot out of the index
and its directory away, then plays the part that holds the lot's expectation, which must fail on
it. L7 was proved so (its fourth drop, trial run 3313), and L9 (the part `stacker`, its README),
when the series still imported it. L9 was proved red absent (its library missing); L20's and L21's patches prove the part `stacker` red
on a stacker present and defective, each without its patch ([L20's README](upstream-patches/20-stacker-integrity/README.md),
[L21's](upstream-patches/21-stacker-continuity/README.md)).

**A patch of the build is proved red by what the processes map**, not by a part's behaviour: the lot
L11 builds the series with and without each patch in one trial, in the bench's link mode and the
Debian package's, and compares the `NEEDED` of OST's files, their closure (`ldd`) and M6 `bare`; its
expectation in the bench is `nominal.libraries`, and its build without a type or with an option off
is checked in that trial only, the job building as Release with the options by default
([L11's README](upstream-patches/11-build-and-links/README.md)). The lot L13 is proved so too, its
expectations `nominal.libraries` and the part `links`, whose link lines (`links.linked`) see what the
bench's `--as-needed` drops: Qt Widgets, which L13.7 takes out of OST's link lists, is mapped by no
process as the bench builds once StellarSolver has left the base, but by every one as the package
links ([L13's README](upstream-patches/13-extract-without-solving/README.md)). L11.6 is proved so too, by
`links.linked` ([L11's README](upstream-patches/11-build-and-links/README.md)); L11.7 was, BlindPEC's
link line read in `build.ninja`, before BlindPEC left OST's tree (`25ad450c`) and L11.7 the series. The lot L16 is proved so too,
by `links` and `nominal.libraries`, and by the part `workerhost`, red on each link put back and on the
inspector under `QCoreApplication` ([L16's README](upstream-patches/16-thin-worker-host/README.md)). L11.8 and
L11.9 are proved so too, by the part `tools`, each out with the patches that need it, red on `defined`,
`processes` and `bare`; L11.10, a documentation, by the series' check of the contract (`module_contract_doc.py`),
the series alone; the red trial of L11.8 and L11.9 gives that check its list of names as before, without
L11.10's three ([L11's README](upstream-patches/11-build-and-links/README.md#l118-to-l1110-osts-tools-out-of-its-core)).

**The lot L4's patches are proved red one by one, each with what depends on it in the lot** (L4.1 with L4.5 and
L4.6, L4.4 with L4.5 and L4.6, L4.5 with L4.6): the part of its proof, which must fail on its expectation alone; L4.6,
a patch of the package, by the part `package`, which reads what the packages install
([L4's README](upstream-patches/04-systemd/README.md#what-the-bench-proves)); L4.12 by the same part, red on
`package.removal` alone.

**The lot L23's patches are proved red one by one, with what depends on them in the lot**: the trial
takes the patch out with the patches of L23 that need it, which `series.py` would refuse alone — L23.1
with L23.2, L23.4 with L23.5 — and plays the pass of its proof, which must fail on it alone; the same
pass green with only the dependents taken out (`stacker:detect` without L23.2, `stacker:save` without
L23.5). L23.6, a speed only, has its guard of the result (`stacker:poll`) and linbench's measure in its
message ([L23's README](upstream-patches/23-stacker-as-als/README.md)).

## The job, its values at delivery

| | |
|---|---|
| The job's image | `gitlab.ostserver.fr:5050/ost/ostserver/ci-build@sha256:16067664…` ([above](#the-environment)) |
| INDI | 2.2.4+202608202231~ubuntu26.04.1 |
| Qt | 6.10.2+dfsg-7 |
| OpenCV | 4.10.0+dfsg-7ubuntu5 |
| The script, alone on the runner | 984 s with the lot L9 (trial run 3407, job `full`, beside its job `red-L9` for its first 4 minutes): packages 10 s, source, proof and series 39 s, build 159 s (the stacker added), the tests beside the run 13 s, the bench 763 s (its part `stacker` under 15 s alone, trial run 3404); 801 s with the series of #433 (trial run 3374, job `full`): packages 20 s, source, proof and series 22 s, build 113 s (allsky added), the tests beside the run 13 s, the bench 633 s (its new parts `conf`, `navfail`, `allsky` and `logs` about 2 minutes, the drops and the images as before); 691 s with the series of #431 (trial run 3330, job `full`): packages 8 s, source, proof and series 10 s, build 69 s (the monitor added), the bench 604 s, the INDI clients among it (under 30 s); 835 s with the lot L7 alone (trial run 3308, the bench 707 s), 706 s with the series empty (trial run 3252) |
| When it runs | **beside the other `CI / *` jobs, first in the file** (no `needs` in `ci.yml` since #582): the runner takes a run's jobs in the file's order; last in the file with one place free, `ost-bench` started only once `shc` had ended, as if it still had its `needs` (run 5243, #574). In the trials of #582 the runner served two jobs at a time: `ost-bench` held one place from the run's start to its end, the five others followed one another on the other. It ran after them from run 3256 (`test` red beside it, on a duration: the extraction of the IMX477 full frame in 6.1 s against a 5 s budget) to #582: since #569 no verdict of `test`, `corpus` nor `shc` depends on the machine's speed, since #559, #581, #590, #593 and #595 no part of the bench ([the machine's speed](#the-machines-speed)). Its build takes half the cores |
| The job in the whole CI (trial runs 5572, 5579 and 5582 of #582, `8437ea5`, all six `CI / *` green, each suite played) | run 5572: `ost-bench` 15:47:51 to 16:25:34 (script 2262 s: build 102 s, bench 2016 s), `test` to 16:06:45, `stardb` 16:06:46 to 16:06:58, `corpus` 16:06:58 to 16:08:18, `pi-camera` 16:08:19 to 16:10:03, `shc` 16:10:04 to 16:17:59, the run 37 min 46 s; run 5579: `ost-bench` 17:21:15 to 18:00:30 (script 2354 s: build 122 s, bench 1994 s), `test` to 17:28:39, `stardb` 17:28:40 to 17:28:54, `corpus` 17:28:54 to 17:30:45, `pi-camera` 17:30:45 to 17:32:58, `shc` 17:32:59 to 17:41:44, the run 39 min 20 s; run 5582: `ost-bench` 18:04:53 to 18:43:00 (script 2286 s: build 112 s, bench 2019 s), `test` to 18:24:03, `stardb` 18:24:04 to 18:24:16, `corpus` 18:24:17 to 18:25:44, `pi-camera` 18:25:44 to 18:27:40, `shc` 18:27:41 to 18:36:12, the run 38 min 11 s. Each run lasts its bench, which no longer waits for the others. Read in each job's log: its first line and its « Job succeeded »; `ost-bench`'s start is the end of its script less the script's « in all » (its log is longer than what is read of it), `test`'s start is not read (the same), after the run's start. Between 5572 and 5579, run 5574 lost its `ost-bench` in the middle of the bench while the forge was unreachable: its log stops at 17:00:20, no part red, the five others green. Before #582 (run 3257), the bench ran alone after the others, then 11 min 4 s |
| Its stability on `2579a243`, with L4.7 and L1.10 (#617) | five consecutive runs of `ci.yml` on the branch of #617, one tree (`8cb6471`'s: L1.10 on L4.7; the commits after it empty, then this README's lines), no red between them, `ost-bench` green in each, every part of the job played: run 6126 (`8cb6471`, `ost-bench` green; `test` red, its log unreadable at the forge (HTTP 500), green on the same tree in the four runs that follow: `test` plays `4_Firmware/ci/check.sh`, which reads nothing of `5_App/`), 6127 (`4f6a548`), 6139 (`7c4dfea`), 6149 (`302ebb9`) and 6158 (`8dc1c2c`), these four with all six `CI / *` green. Before them, on L4.7's tree alone (`c54f26e`, `2d034ca`, `4cc346e`): 6050, 6066, 6069, 6075 and 6076 green, 6064 red before OST (the runner's apt cache down), 6082 red on `slavegone`, the third defect L1.10 fixes ([L4's README](upstream-patches/04-systemd/README.md#the-starts-that-lost-a-driver-the-fifo-held-open-l47)). On the series of `main` before #617: about one red in two (5940, 5950, 5981, 5984, 5991, 5994 red; 5955, 5968, 5978, 5997 green); five greens in a row at that rate, about 3 % |
| With the conformance of the workers (#621) | CI run 6200 (`19f6e9e`), all six `CI / *` green: `ost-bench` 09:29:52 to 10:23:15, 53 min 23 s, the script 3192 s: the conformance's self-test 34 s, the build 228 s (dummy, the INDI panel and polar added), the conformance of the workers 127 s, the bench 2519 s; run 6206 (`352baf3`, this README's lines alone after
`19f6e9e`), all six green: 10:23:54 to 11:18:51, 54 min 57 s, the script 3292 s (self-test 33 s, build 275 s,
conformance 127 s, bench 2536 s); run 6195 (`0519323`): 52 min 12 s, the script 3126 s (self-test 33 s, build 214 s, conformance 129 s, bench 2546 s). Before it, on `main`'s tree (run 6169, `72aa288`, #617): 47 min 11 s, the script 2817 s (build 213 s, bench 2383 s). What the suite adds is its two steps, 161 s (34 + 127); the build of the three modules does not show beside the build's own spread (213 to 228 s), nor does the bench's spread (2383 to 2546 s) owe anything to it. Under the 75 minutes |
| With ostserver under systemd's notification protocol (#622, L4.8 to L4.11, the part `notify`) | consecutive runs of `ci.yml` on the branch of #622, one tree for OST and the bench (`c28fdf0`'s; the commits after it this README's lines alone), all six `CI / *` green in each, every part of the job played: run 6247 (`c28fdf0`): `ost-bench` 14:01:19 to 14:54:49, the script 3197 s (proof 219 s, build 263 s, conformance 127 s, bench 2496 s); run 6288 (`812637e`, the PR's `pull_request`, started again after its cancellation): `ost-bench` 10:51:21 to 11:40:38, the script 2952 s (proof 94 s, build 177 s, conformance 126 s, bench 2481 s). The part `notify` adds about 100 s to the bench (its trials alone: 98 to 102 s, trial run 6244); its two starts of ostserver held 30 s each by the probe that hangs, at the start and at the `MR`. Between them, runs 6258, 6268, 6274 and 6282 were cancelled before their end by hand on the forge, to free the runner, not by the repository: a cancelled run is neither green nor red, it does not count and does not break the series. Since 6247 only this README's lines have changed. Under the 75 minutes |
| With the lot L6's restart (#493) | run 4362, all six `CI / *` green: the script 2060 s, the bench 1838 s (1467 s before it, run 4317: the three new parts) |
| The parts it plays | every part of the bench (`PARTS` in `ost_bench.py`) but `stacker`, frozen since #573 ([the stacker](#the-stacker-in-its-worker)): it went red at random on a loaded runner, the code unchanged (runs 5159 and 5196, `stacker:raise`, 5171, `stacker:full`, « the stacker is not running after play »). `FROZEN` names it, the default of `--only` leaves it out; `tests/parts_test.py`, before the build, plays `Bench.run()` on that default with every part a stub and fails when the parts played are not exactly `PARTS` without `stacker` (another part left out, or a part added to `PARTS` that `run()` does not play), when `stacker` alone does not play it, or when `ci.yml` sets `OST_BENCH_ONLY`. On demand: a trial with `OST_BENCH_ONLY=stacker` (or `stacker:<pass>`) |
| The job's limit | 75 minutes since #545, at least 1.5 times the longest measured: the bench alone in 2 845 s on `e2f899ba` (trial run 4936); 45 minutes before |

## The machine's speed

`park` and `envelope` no longer depend on the speed of the machine (#559). On a slow one (run 4895, `ost-bench`
started beside the other jobs) both went red with the code right, and the cause was the bench's: `connect()`
closes a client whose dump is late (2 s) and opens another, and ostserver keeps a client's grant by its address
and forgets it when any client of that address leaves (`WShandler::socketDisconnected()`). When a slow
ostserver reads the first one's leaving after the second's coming, every `SV` and `ML` of the second is refused
(« Client not granted for updates », sent to that client only, in no log): parkmanager's `auto` never took, the
envelope's `ML` neither. Both parts now keep their client (`connect_kept()`), send each order once the event that
says OST can take it has come, and read each state once it is there, each attente bounded by `park.wait_s` or
`envelope.event_wait_s` and journaled with its duration (`timed()`; `show_waits()` sums each part up, the longest
of each kind against its limit). What stays a duration is what is measured: the 3 s window of `kill_in_phase`; the margin of `park-parking` (the mount's
parking against the worker's restart and its first step, [the part](#the-masters-in-their-workers));
`no_restart_wait_s`, `connect_delay_s` and its 0.8, the hook's 1 s and `took >= 1.0`, the 0.2 s between the SV and
the DU that must follow it, the window of the client flow.

The proof is a trial that slows the bench itself, not the runner (`trial-559-slow.yml`, in the history of #559):
`ost_bench.py` and every process it starts in a session of their own, on one CPU, the session stopped
(`SIGSTOP`) 80 ms of every 100 ms; a loop of the CPU takes 4 to 5 times as long (1.2 to 1.6 s calm, 4.8 to 5.5 s
slowed), each part is played calm, then slowed, in a `HOME` of its own:

| Trial run | Tree | `park`, calm / slowed | `envelope`, calm / slowed |
|---|---|---|---|
| 5138 | `898ddf9`'s (`babc818`) | 177 s green / 728 s **red** | 68 s green / 95 s green |
| 5156 | this one's (`4012124`) | 170 s green / 255 s green | 62 s green / 117 s green |
| 5161 | this one's (`4012124`) | 178 s green / 191 s green | 62 s green / 107 s green |
| 5165 | this one's (`4012124`) | 178 s green / 193 s green | 62 s green / 103 s green |

On `898ddf9`, `park` loses its second `auto` (no « Auto mode engaged » in `park-closing`): `after_closing_restart`
is `None` and `closed` has the mount unparked; `envelope`, slowed so, stays green there. The longest attentes of
the three green runs, slowed: `park`, the end of the closing 55 s, the opening 30 s, a client's dump 26 s (of
200 s each); `envelope`, `Late`'s announce 6.2 s (of 63 s), `Slow`'s first DU 5.8 s, its start over 3.9 s (of
60 s).

**Every part but `ondemand`, first** (#581; `ondemand` since, #590, #593 and #595, below). The same slowing played every part the job plays (`trial-581-slow.yml`,
in the history of #581), each by its own `ost_bench.py` in a `HOME` of its own, with two differences so that it
does not undo what the bench does itself: a process the bench stopped (`seqdelays`, `plandelays` and
`ondemand` froze a worker with `SIGSTOP` then; since #599 the first two silence it) is neither stopped nor sent on by the slowing until the bench sends
it on, and a process under `ptrace` (`strace` in `relay`, the bench's `ThreadFreezer` then) is left to its tracer.
#559's trial sent every process of the session on every 100 ms: the worker the bench had frozen ran again, and
`seqdelays`, `plandelays` and `ondemand` went red for it (trial run 5333), not for the machine's speed. A loop
of the CPU takes 1.0 to 1.5 s calm, 5.4 to 5.5 s slowed.

| Trial run | Trees (one build) | Red, slowed |
|---|---|---|
| 5413 | `e3e07e7`'s (`main`), the head's at `dcaef86` | `main`: `ondemand` (`mark`: the CS's rows read 2 s after it, one mark of two written; the CL sent 1 s after the MK, the focus module not back). The head: `ondemand`, the same |
| 5425 | the head's at `35d8548`, twice | `ondemand` only, each time at another step (below) |

Every other part, 25 of the 26 the job plays, is green slowed on the head twice in a row (5425). On `main` they
were green too under this slowing (5413), but the cause of #574's red (CI run 5251, `drops:ostserver`,
`after.goto` false, `ost-bench` beside the five other jobs) is not reproduced by it: a loaded runner leaves
the bench's fresh dumps or the simulator's position unchanged for seconds, which the 100 ms cycle does not.

What changed, each attente an event's, bounded, journaled by `timed()` (or, for the goto, by the client's log):

- `connect()` keeps its client (`connect_kept()`) for every part: a client given up on, whose leaving a slow
  ostserver reads after the next one's coming, dropped the next one's grant (`probe`'s `MR` and `ML` refused,
  trial run 5367, the previous trial of #581, `main`'s tree); `nominal` keeps its client while the client runs;
- `ost_client.goto()` ends once the mount has stopped at its target, no longer after 5 s of an unchanged
  position; the target sent before the goto is awaited in the navigator;
- `drops`: every client of a pass kept to its end; the kill's effects read once they are `expectations.json`'s;
  what comes back alone awaited when it all comes back, the 15 s window kept where something does not; each
  remedy's step sent once the one before took effect; health()'s goto, shot and their ends bounded by
  `drops_wait_s` (60 s; the goto 45 s, its end 20 s, the shot 30 s, its end 15 s before);
- `probe`: the MR's publication and rows, the inspector's value before the MR, the rest of `Resting`, the
  warm start's lines, bounded by `answer_within_s` (they were 2 s, 10 s or 30 s);
- `relay`: the sequencer's `el` awaited (`el_wait_s` 30 s, a fixed 2 s before); `conf`: the CS's rows
  (`conf.wait_s` 30 s, 3 s before); `navfail`: the capture's failure and the goto's end (`navfail.wait_s`
  60 s, 5 s before); `allsky`: each value in the dump (`allsky.wait_s` 30 s, 2 s before);
- `ondemand`: the CS's rows, an MK's unloading before the ML or the CL that follows it, the removal of an MK
  at rest, the profile asked during a wake (`back_within_s`, 20 s; 1 s or 2 s before); the rest of its states,
  #590 (below).

What stays a duration is what is measured, or a window on OST's own timers: `settle_before_kill_s` (5 s after the
nominal state, past the GlobalDatastore's connection 2.5 s after the start); `window_s` where OST must not bring
something back by itself; `clients.wait_s`; `relay.unchanged_wait_s` (the lists sent within 3 s);
`ondemand.quiet_s` (nothing starts again within it); the masters' parts' fixed pauses, green slowed. A verdict
on a measured duration keeps its bound, its margin measured slowed: `drops.*.protocol_within_s` (10 or 15 s),
`seqdelays` (the delay plus `margin_s`), `plandelays.within_s`, `probe.cold.bound_holds` (10 times the slowest
probe under 30 s). `heartbeat` (#599): its waits are bounds past the deadline ostserver logs (the deadline, two
periods and `margin_s`), its one verdict on a duration a lower bound, which a slower machine only lengthens
(`slave.not_before_deadline`: the sequence's error not before the deadline less a period); `workerlog`'s waits are
events. The stacker is frozen (#573), not played.

**`ondemand`: the bench's attentes are events (#590), OST reads no rest as a fall (L17.8, #593), and the part judges it (#595).** The same slowing
played `ondemand` alone (`trial-590-slow.yml`, in the history of #590; the bench's lines stamped with the clock,
the run's ostserver logs packed in the job's log):

| Trial run | Trees (one build) | Slowed |
|---|---|---|
| 5472 | `main`'s (`dd84d85`), twice | red both times: once `rest` (the focus's INDI connection still counted, one client lost of two) and `visible` (a `dm`), then « OnDemandInspector did not wake (its order lost?) »; once `rest` (the inspector's connection) and `mk_while_waking` (`woke` false) |
| 5478 | the head's at `a891e57`, twice | `visible` only (`dm_events` 3, then 1), the client's messages read behind the moment (below) |
| 5485 | the head's at `d398250`, twice | green once; once `values` and `page_order` (the value posed lost: OST's defect, below) |
| 5503 | #593's head at `4c6ce52`: the series twice, then the series without L17.8 twice (`trial-593-slow.yml`, in the history of #593) | green four times; with L17.8 no rest read as a fall, without it 10 and 6 (below) |
| 5515 | #593's head at `52feb7e`: the series without L17.8, five times | green five times; 1, 2, 4, 2 and 1 rests read as falls (below) |
| 5529 | #593's head at `cbb2318`: the series twice | green twice, no rest read as a fall (below) |
| 5548 | #595's head at `1a169b8`, the count judged: the series twice, then the series without L17.8 twice (`trial-595-slow.yml`, in the history of #595) | the series green twice, no rest read as a fall; without L17.8 red twice, `rests_read_as_falls` 3 then 11 (below) |

What `main`'s bench read wrong: a worker's process alone said the module's state. Between a fall and its restart
(L6.7, 1 s and more) no process runs, and the bench took that gap for a rest: it read the INDI connections of the
worker restarted in it, counted the fall's `dm`, sent its next order into the gap (« Controller::onExternalEvent -
unknown module - OnDemandInspector », the order lost) or to a worker that was not the woken one. What changed:

- a rest is the last state ostserver's log said for the module after the step's mark (« Module … is at rest »,
  after « wakes », « is back », « crashed », « restarts in », « fell », « did not come back from its rest within »,
  `STATE_LINES`) and no worker of it alive; a wake, « Module … is back »; each bounded (the part's `rest_s` +
  `rest_margin_s`, or `back_within_s`) and journaled by `timed()`; a page's order, the races and the falls wait
  for the module at rest first;
- the events a verdict counts (`visible`'s `dm`, the sequence's, the MK's, the falls') are counted from a mark
  taken once the client has read what ostserver sent so far (a DU answered: its dump comes after every message
  before it). A predicate that read the log and `/proc` at each message (`pump()`'s `until`) left the client
  tens of seconds behind slowed: the falls' `dm` of before the rest came after its mark (5478). The part's
  predicates now read at most every 0.25 s;
- each value a step reads once set (the value posed, the long exposure, the camera's setting and its
  configuration saved, the racer's exposures), the ML refused at rest, the profile asked at rest, the wake held,
  the sequencer's two requests to the focus before its fall or its MK, the restart without a host before the
  host comes back, the autofocus started before its abort, the guider back within the delay L6.7 announced plus
  `back_within_s`: each awaited, bounded, journaled (1 to 10 s, fixed, before);
- the racer stopped once its order is executed and its socket drained (0.5 s before); after its stop, its rest
  then its wake read from its return, not from the bench's release, which the proxy's own end of a held worker
  (4 s after its answer) may precede; its end (`exited-<racer>`) seen within 20 ms, the client left unread
  meanwhile.

Fixed, as what the part measures: `quiet_s`; the window `rest_within` + 2 s of the modules that cannot rest; the
DUs' 2 s that must wake nothing; `after_wake_s` after the shot, where the wake must not reload the devices'
configurations, and after a fresh sequencer has connected, before its sequence; `rest_s` + 3 s of the long
exposure, the worker kept; the 1.5 s of the PL and the DU sent while the wake is held; the 0.5 s after the
guider's kill, ostserver alive. `rest_s` stays 5 s: the delay is not what goes red.

**OST's defect, seen slowed, corrected by L17.8** (#590, #593). A worker on demand that accepted its rest wrote
its answer, waited 1 s at most for it to be written (`waitForBytesWritten(1000)`, which returns after one write,
not the last) and quit; the proxy decided on the process's end without reading what its socket still held
(`ModuleProcessProxy::onProcessFinished()`: a rest only if `_restAccepted` was already set). When the end was
read first, or the answer was cut, the rest was a fall: « Module … crashed (isolated worker process, exit code
0) », its `dm`, a restart of L6.7 on the module's profile, the count of falls advanced (`d1-Focus` « restart 3 of
5 in a row » from three rests in a row, trial run 5478), the values posed and not saved lost (5485: `values` and
`page_order.exposure_after_wake` red, « [05:59:07.133] Module d1-Inspector crashed (isolated worker process,
exit code 0) », the exposure 1, not 1.75). L17.8 ([L17's README](upstream-patches/17-workers-on-demand/README.md#a-rest-accepted-is-never-a-fall-l178)):
the worker writes its whole answer before it ends, and the proxy, at the end of a worker asked to rest and not
yet answered, reads what the socket still holds first. The envelope does not change.

Slowed, `ondemand` alone (`trial-593-slow.yml`, in the history of #593; `trial-595-slow.yml`, #595's), the part
counts each end of a worker with exit code 0 that ostserver logged as a fall (« end(s) of a worker with exit code 0
read by ostserver as a fall »), on every pass of its run. Since #595 it judges that count,
`ondemand.rests_read_as_falls`, 0 expected: no step of the part ends a worker with code 0 but its rest (the bench's
kills are 9, a host's `fall-<module>` 1, and `holdexit-<module>` exits with the worker's own status), so each one is
a rest read as a fall.

| Trial run | Series | Passes | Rests read as falls, per pass | Answers read at the process's end |
|---|---|---|---|---|
| 5503 | with L17.8 | 2, green | 0, 0 | 4, 5 (« Module … ended before its answer to the rest was read: the answer read at its end ») |
| 5503 | without L17.8 | 2, green (the count not judged yet) | 10, 6 | — |
| 5515 | without L17.8 | 5, green (the count not judged yet) | 1, 2, 4, 2, 1 | — |
| 5529 | with L17.8 | 2, green | 0, 0 | 2, 1 |
| 5548 | with L17.8, the count judged | 2, green | 0, 0 | 7, 1 (of the lines the trial prints) |
| 5548 | without L17.8, the count judged | 2, red | 3, 11 | — |

Each answer read at the end is a rest the series without L17.8 would have read as a fall. Before the count was
judged, the part stayed green without L17.8 in seven passes (5503, 5515): the bench's waits go past a fall (the next
rest ends the count), and none of those falls hit a rest a verdict needs, as one did in 5485 (e.g. 5515, the first
pass: « [2026-11-16 10:05:26.048] [CRITICAL] [CT] Module d1-Focus crashed (isolated worker process, exit code 0) »).
With the count judged, the series without L17.8 is red on it whether or not a fall hits such a rest: in 5548,
« ondemand: rests_read_as_falls is 3, expectations.json says 0 », then 11 (there, falls also hit `master_order`,
`rest_during_sequence`, and in the second pass `values`, `page_order` and `stopping_before_answer`).

## What it does not cover

- **systemd**: the bench plays the supervisor by hand, in the container, for ostserver's unit and, in the part
  `indiunit`, for indiserver's (L4). No unit runs under systemd here, no package is built nor installed, no polkit
  rule read by polkitd: the lot L4's procedure on linbench does it ([its README](upstream-patches/04-systemd/README.md#the-proof-on-a-real-machine-linbench)).
  The drops run ostserver out of the package (`--indiserver=Y`): under the package's units, indiserver is not
  ostserver's child, and ostserver's drop leaves it running, as here; with the unit OST shipped before L4
  (`KillMode=control-group`), it was killed with ostserver.
- **The front's reconnection in a browser**: it comes with systemd. Its screens: [below the bench](#the-front-in-a-browser), by a trial.
- **A slave alive that has gone silent**: the heartbeat (L6.8, [above](#the-heartbeat-of-the-workers)) sees a
  worker whose event loop is held, not a module whose loop turns while it does nothing it should; only a master's
  delay sees that, and `seqdelays` and `plandelays` silence a slave (L6.11) to see those delays expire. Whether the
  heartbeat's 30 s suit a Pi Zero 2 W is measured on a real machine (linbench, then the validation A5), not here.
- **The Pi**: the bench runs on x86-64; the measures M1 (memory and start per process) and M6 and
  M7 (the footprint per configuration, the cost of a pose) are the human's to play on the Pi
  ([the measures](#the-measures)).
- **Plate solving**: no index files, no star catalogue (`gsc`): the navigator's solve fails, as
  expected; the capture before it is what is checked.
- **The other modules** of OST: polar, dummy and the INDI panel are built by the job for the conformance of
  the workers alone, meteo for it and the part `tools`: no other part runs them, and the suite judges their workers
  against the envelope's page, not their logic ([the conformance](#the-conformance-of-the-workers));
  [the measure M6](#the-measures) loads each alone, nothing more. Polar,
  which Gehelem's stacker changed, was built with the whole series in a trial on `869b8783`
  ([L9's README](upstream-patches/09-live-stacker/README.md)), not by the job. BlindPEC left OST's
  tree for ost/ostmodules (`25ad450c`): nothing of the bench builds it, and the measures still name
  it, as they were measured. The guider runs in the
  masters' parts, on the Guide Simulator, which draws the stars of OST's image's GSC catalogue once
  it is given a focal length; L1.6's test stays beside the run.
- **The navigator's plate solve**: no index files, it fails (above); the planner's cases that need a
  goto ended Ok take the inspector as the navigator's stand-in ([the masters](#the-masters-in-their-workers)).
- **The stacker**: frozen, the job no longer plays it (#573; runs 5159, 5171 and 5196, red at
  random on a loaded runner, the code unchanged): a trial plays it on demand, `OST_BENCH_ONLY=stacker`
  ([the stacker](#the-stacker-in-its-worker)). What its passes prove of L20, L21 and L23 is proved
  only when a trial plays them; the job builds the stacker, it does not run it.
- **The speed of the machine**: no part the job plays depends on it any more (#559, `park` and `envelope`;
  #581, the others: trial run 5413, red on `main`, 5425, green twice; #590 and #593, `ondemand`: its attentes are
  events, and L17.8 ends the rests read as falls, trial runs 5503 and 5515; #595, the part judges their count,
  trial run 5548, [the machine's speed](#the-machines-speed)).
  `ost-bench` runs beside the other jobs since #582 (`ci.yml`; trial runs 5572, 5579 and 5582,
  [the job](#the-job-its-values-at-delivery)).

## Files

| File | What |
|---|---|
| `upstream.txt` | where OST is taken from: the workshop's copy of OST (its branch, its path, its SHA-256), the commit, its archive's SHA-256 |
| `source.sh` | OST's source: the copy read from the workshop and checked, the commit taken from it and checked |
| `upstream-patches/` | the series, a directory per lot (L1, L2, L4, L5, L6, L7, L10, L11, L12, L13, L14, L15, L16, L17, L20, L21 and L23 today, each with its README; L9 and L22, in the base, their README alone), and `index.txt`, its order and dependencies |
| `series.py` | the series' index, its proof (`prove`), its application (`apply`), the proof's self-test (`selftest`); standard library and git |
| `ost_client.py` | the client of OST's protocol, and the nominal checks (standard library only) |
| `conformance.py` | the conformance suite of a worker: ostserver's part played against one worker per module, each judged on the envelope's page (standard library only) |
| `ost_bench.py` | the bench: the database, the nominal run, the drops, the images, the INDI clients, the configuration saved, the navigator's failed capture, allsky, the logs of fixed names, the stacker, the masters and their delays, the relay of the modules' events, the envelope between ostserver and its workers, the probe of a module library, a key missed and a state not declared, the images of a shared camera pose by pose, the planner slave on its defaults, the libraries of each module's worker, OST's tools out of its core, the stars of the extraction, the preview on demand, the worker's host, the position, indiserver under systemd (the orphan's end, the absence, the unit driven, the package, its FIFO), the navigator's goto after a position at rest, the report; the measures M1 to M8 on demand, and what was observed in `<work>/observed.json` too |
| `expectations.json` | what each part of the bench must give: OST's behaviour with the series |
| `tests/` | the tests of `source.sh` (`source_test.sh`), the tests beside the run (`phd2guidelog_test.cpp`, `element_race_test.cpp`, `preview_decode_test.cpp`, `solver_parameters_test.cpp`), the comparison of the stars the part `stars` runs (`stars_compare.cpp`), the two module libraries a probe cannot describe that the part `probe` installs (`probe_library.cpp`), the three modules of an author's mistakes that the part `missing` installs (`missing_module.cpp`), the library the part `fifo` preloads into indiserver to hold the gap of its FIFO open (`fifo_reopen_delay.c`), the relay the part `gotoend` puts between indiserver and the telescope's driver (`stale_position.py`), `run.sh`, which builds them against OST and plays the tests, `parts_test.py`, the check of the parts the job plays (every part but the stacker, frozen), `report_test.py`, the report of a failed run (its end: each failure's process, its state, the end of its output, then the failures), and `masters_test.py`, the part `masters` played on a scripted log whose lines come only as the part waits (each line it judges awaited, [the masters](#the-masters-in-their-workers)), which `bench.sh` plays before the source, and `front_proof.sh` and `front_proof.py`, the lot L15's proof in a real browser, and `sky_proof.sh`, `sky_proof.py` and `sky_reds.sh`, the lot L14's, each played by a trial, never by `bench.sh`; `envelope_doc.py`, the check of the envelope's documentation (the lot L5), and `module_contract_doc.py`, the check of the contract of a module (L5.12; its floor of members read, and the core's libraries and the tools' named, L11.10), which `bench.sh` plays after the series; `conformance_worker.py`, a worker written from the envelope's page, right or wrong one point at a time, and `conformance_test.py`, the conformance suite against it, which `bench.sh` plays after them |
| `bench.sh` | the job: the source, the series proved and applied, the envelope's documentation checked, the conformance suite's self-test, the build, the tests beside the run, the conformance of the workers, then the bench |
| `issue-257/` | outside the series: two patches for OST's branch #257, on its base `d01f60e2` as it is (the module libraries' descriptions kept in OST's database, `MR`), and their proof, played by hand in OST's image (`prove.sh`); its own README |
| `issue-258/` | outside the series: three patches for OST's issue #258, on the head of its `main` `05aa1ef0` as it is (OpenCV linked module by module), and their proof, played by hand in OST's image (`prove.sh`); its own README |
| `issue-264/` | outside the series: a patch for OST's `main` at `05aa1ef0` (`dummy` rewritten as a working catalogue), its proof played by hand in OST's image (`prove.sh`), the versioned output of that proof, the defects it found; its own README |
