# L13 — extract without solving

**Date** : 2026-11-03
**Dernière révision** : 2026-11-23
**Statut** : actif — le lot L13 de la série d'OST : sur `2579a243`, seul le processus du solveur, `ostsolverhost`, lie StellarSolver parmi les cibles que construit le banc, et dummy, qui tient un `Solver` à lui (L13.8, #615) ; six patchs, L13.3 hors de la série
**Référencé par** : `5_App/ost/README.md`, `5_App/ost/upstream-patches/index.txt`

**Its base**: `2579a243`, OST's `main` of 2026-11-22, since #613 ([the move](../../README.md#the-move-to-2579a243)). On `2579a243`: L13.5 applies without change. **L13.1, reduced**, **L13.2, reduced**, **L13.6** and **L13.7, conflicts resolved** at the move (#613, each patch's « Rebased on 2579a243 »). **L13.8**, written on this base (#615), takes StellarSolver out of the core.

**From #545 to #612**, its base was `e2f899ba`, OST's `main` of 2026-11-11 ([that move](../../README.md#the-move-to-e2f899ba)); the lot was written and measured on `869b8783`, and its measures below say so. On `e2f899ba`: L13.5 applies without change, its dependency on L9.22 removed (the stacker's alignment is the base's, `9d195676`). **L13.1, conflict resolved** (`CMakeLists.txt`, the context only: `fileio` moved by `74d2dafb`, the guide log's sources of `efb08b73`), the same lines removed and added; its dependency on L9.30 removed. **L13.2, conflict resolved** (`src/modules/guider/guider.h`): the base includes `ostguidelog.h` and `ostguidelogadvisor.h` (`efb08b73`, « guider: add optional OST-native session log ») beside `solver.h`; kept, `solver.h` replaced by `starextractor.h`. **L13.6, conflict resolved and reduced** (`CMakeLists.txt`): the guide log's sources (`efb08b73`), which call no gsl, stay in `ostbasemodule`; its hunk on `ostblindpec`'s link list is gone with BlindPEC (`25ad450c`), and its comment and message name the guider alone. **L13.7, reduced**: its hunk on `ostblindpec`'s link list is gone (`25ad450c`).

**On `2579a243`, the lot's object is reached again, in the base's direction** (#615; the architect's decision of
2026-11-23, way (a) of `plans/rebase-2579a243.md` § 3.2). The base extracts and solves the stars of every module
in a process of the module's own, `ostsolverhost` (`7ad7b478` and its followers), through `IndiModule::findStars()`
and `solveField()`: focus, the guider, the inspector and the sequencer extract through `findStars()` (`0e3928c2`,
`33d3264c`, `6ed1fb94`, `40d2cb1d`), the navigator and polar solve through `solveField()`. The work left the
module's process; the library did not. `ostindimodule` linked StellarSolver for two things only:

- `findStars()` and `solveField()` write the parameters they send to `ostsolverhost` with StellarSolver's
  `SSolver::Parameters::convertToMap()` (`solverhostprotocol.h:108-116` of the base, `indimodule.cpp:1961`, `:2058`);
- six modules pick those parameters in `StellarSolver::getBuiltInProfiles()`, in their own process
  (`guider.cpp:1956`, `inspector.cpp:566`, `focus.cpp:576`, `sequencer.cpp:888`, `navigator.cpp:334`, `polar.cpp:843`
  of the base).

So ostserver (its GlobalDatastore is an `IndiModule`) and every module's worker mapped StellarSolver and what it
links publicly, wcslib, gsl, Qt Widgets, for a code that no longer ran there. **L13.8** compiles StellarSolver's own
`parameters.cpp` into `libostindimodule.so` in place of the library, gives the eight built-in profiles in
`libs/solverprofiles.h`, and leaves the library to what calls it: **among the targets the bench builds, only
`ostsolverhost` links StellarSolver**, and of OST's other targets dummy, which holds a `Solver` of its own. The
measures of L13.1 to L13.7 below are those of `e2f899ba` and `869b8783`, each section says so.

**At stake**: extracting stars and solving a position are two things, and OST loaded the solver in every
process. The extraction of a frame's stars (positions, flux, HFR, shape) and the plate solving go through
the same library, StellarSolver, which `ostbasemodule` and `ostindimodule` linked: ostserver and every
module's worker mapped it, and what it links publicly — astrometry.net's engine, wcslib, gsl, Qt Widgets —,
whether one of their atoms solved anything or not. A configuration that focuses and guides, the small
target's, needs the extraction only. On `e2f899ba` this lot gave the modules that only extract an extractor
on SEP alone (the synthesis of the atomisation, A4, § 5 « L13 », atoms S3 and S4); on `2579a243`, where the
base runs both in `ostsolverhost`, it leaves StellarSolver to that process.

## What changes for the user

On `2579a243`, with L13.8 (trial run 5960, as the bench builds; M6, [below](#m6-before-and-after-l138)):

- **ostserver maps neither StellarSolver, nor wcslib, nor gsl, nor Qt Widgets**, whatever modules are
  installed: it loads no module library since L5.4, and the GlobalDatastore no longer pulls the solver in.
- **No module's worker maps them**, but gsl in focus's and the guider's, which call it
  ([the exceptions](#the-exceptions-what-a-process-calls-itself)): each worker maps those four of the watched
  libraries less (three for focus's and the guider's). With M6 (trial run 5964), ostserver maps 91 libraries instead of 97 (133.8 MB on disk
  instead of 149.5) as the bench builds, whatever modules are installed, and each worker 5 or 6 fewer, 13.9 to
  15.7 MB, 3 fewer for focus's and the guider's (10.5 MB), its anonymous memory 0.2 to 0.7 MB less.
- **`ostsolverhost` maps them**: it extracts and solves; and dummy's worker, which solves with a `Solver` of its
  own. `ostsolverhost` is started at a module's first
  `findStars()` or `solveField()`, as the base starts it (`ensureSolverProcess()`, `indimodule.cpp:1783-1858` of
  the base), never at a module's start: with the ten modules the job builds loaded, no star asked for, none runs
  (`links.solver_hosts`).
- **The stars, the parameters and the profiles are as they were**: the protocol between a module and its
  `ostsolverhost` is the base's (`kProtocolVersion` 1, the same messages, the same JSON of the parameters, written
  by the same code), and a module picks the same profile at the same index: each module publishes the same
  values (the part `stars`, `agree` and `field_modules`), its profiles, its parameters and the configurations
  saved unchanged.
- **A module outside OST's tree** that called StellarSolver through `libostindimodule.so` — a `Solver`, a
  `StellarSolver`, `StellarSolver::getBuiltInProfiles()` — links StellarSolver itself, as dummy does; for the
  profiles alone, `SolverProfiles::builtIn()` (`solverprofiles.h`, installed beside `solverhostprotocol.h`) gives
  them without the library.

## The patches

| Patch | File | Subject | Depends on |
|---|---|---|---|
| L13.1 | `01-solver-out-of-the-base.patch` | cmake: take the solver out of the base library (on `e2f899ba`: « …, for the modules that use it ») | L11.3 (the link lists it moved); L9.30 (allsky's members it left) (on `869b8783`; in the base on `e2f899ba`, `9d195676`) |
| L13.2 | `02-sep-star-extractor.patch` | libs: a star extractor on SEP alone, without StellarSolver's library (on `e2f899ba`: « modules: extract stars on SEP alone, … ») | L13.1 (the links it changes) |
| L13.5 | `05-stacker-sep-star-extractor.patch` | stacker: detect the alignment's stars on SEP alone | L13.2 (the extractor); L9.22 (the alignment's detection) (on `869b8783`; in the base on `e2f899ba`, `9d195676`) |
| L13.6 | `06-phd2-log-analysis-out-of-the-base.patch` | cmake: link gsl only to the modules that call it | L13.2 (the link lines its hunks take) |
| L13.7 | `07-no-qt-widgets.patch` | cmake: link Qt Widgets to none of OST's targets | L13.5, L13.6 (the link lines its hunks take) |
| L13.8 | `08-core-without-stellarsolver.patch` | cmake: link StellarSolver to the solver's process, not to the core | L13.7 (the link lines its hunks take, and L13.1's `ostsolver`) |

The identifiers L13.1, L13.2 and L13.4 are the synthesis's; **L13.3 is not in the series**
([below](#what-is-not-in-the-series)), and **L13.4 has no patch of its own**: the GlobalDatastore
(`src/globaldatastore.h:20`) is an `IndiModule`, and pulled StellarSolver into ostserver through
`ostindimodule`'s link only; on `e2f899ba` L13.1 removed that link, and on `2579a243` L13.8 does, nothing of the
GlobalDatastore changing (measured, [below](#validation-of-l131-to-l137-on-e2f899ba), and
[L13.8's](#validation-of-l138)). L13.5, L13.6 and L13.7 are numbered after them, in their order of
application: L13.5 is the stacker's, a patch of ours on top of L9 (in the base on `e2f899ba`), which is never rewritten; L13.6 and
L13.7 are the two changes L11 handed over to this lot (L11's README, « What is not in the series »). L13.8 is
the lot written again on `2579a243` (#615), after the others: it takes their link lines as context.

**Over L13.5, the lot L23** (#549): L23.1 replaces the stacker's detection, a `StarExtractor` with
`initialKeep` 50, by astroalign's, SEP called directly through L13.2's target `sep`, and the stacker no
longer links `ostextractor`. L13.5 stays as it is in this lot, which took the stacker out of
StellarSolver on `e2f899ba`, and goes to Gehelem with it; the part `stars` keeps its column `stacker`, StarExtractor
against StellarSolver with the parameters L13.5 gave the stacker, the guard of L13.5
([L23's README](../23-stacker-as-als/README.md)).

**L13.8, after the lot**: placed after L13.7 in `index.txt`, before L11.6. L11.8, which moves `fileio` out of
`ostindimodule`'s sources and headers two lines from L13.8's, takes L13.8's lines as context and declares it in
place of L13.7 (L11's README). The fifteen patches after it that touch one of the files L13.8 or L11.8 change
(L11.6, L12.3, L12.4, L12.5, L16.1, L6.5, L6.2, L17.3, L17.7, L5.3, L5.4, L11.9, L4.6, L23.1, L23.2) are
regenerated on the stack, `git format-patch` of their commit there: their `index a..b` lines and their hunks'
line numbers only, no line of a hunk, so that each preimage is the blob the patch before it produced, which
`series.py prove` now checks (its case (e), the bench's README); the series' tree is the same, blob for blob.

**Why each depends on the one before it.** OST's link lists are one file, `CMakeLists.txt`, where
`ostbasemodule`'s and `ostindimodule`'s keep StellarSolver, gsl and Qt Widgets within three lines of
each other, and where each module's list is changed by several patches right after its first item
(the bench's README, « Placing a patch »): a hunk then takes another patch's line as context, and
applies only where it is. L13.1 takes L11.3's lines (`ostbasemodule`'s list, focus's and the
inspector's) and L9.30's (allsky's members); each patch after it takes its predecessors'. The
dependencies are also what makes each patch move anything: gsl and Qt Widgets stay in every process
as long as StellarSolver does (L11's README). Each applies alone on the base and the closure of its
dependencies, and stacked with the series (`series.py prove`).

## What each module does with the stars

Read in the series' tree on `2579a243` (the base `2579a243` and the series); each module is in one class.

| Class | Module | What it calls, in its own process | What its worker maps of the four |
|---|---|---|---|
| **extracts, in `ostsolverhost`** | inspector | `findStars()` with the profile of its `sepprofile` (`src/modules/inspector/inspector.cpp`, `runInspection()`) | nothing |
| | focus | `findStars()` with its own four parameters over the first profile (`src/modules/focus/focus.cpp`, `buildStarDetectionParameters()`) | gsl, its own fit (below) |
| | guider | `findStars()` with the first profile (`src/modules/guider/guider.cpp`, `SMFindStars()`) | gsl, its log's analysis (below) |
| | sequencer | `findStars()` with the first profile, a light's HFR (`src/modules/sequencer/sequencer.cpp`) | nothing |
| **solves, in `ostsolverhost`** | navigator | `solveField()` with the profile of its `centeringparams.sepprofile` (`src/modules/navigator/navigator.cpp`) | nothing |
| | polar | `solveField()` with the profile of its `sepprofile` (`src/modules/polar/polar.cpp`) | nothing (not built by the job; its library links no StellarSolver, as the navigator's) |
| **its own `Solver`** | dummy | `Solver _solver` (`src/modules/dummy/dummy.h:39`), `_solver.stellarSolver.failed()` and `getSolution()` (`dummy.cpp:532`, `:547`) | StellarSolver and the three, through `ostsolver` (not built by the job: its link line, `links.linked`) |
| **SEP itself** | stacker | its alignment's detection, SEP called directly through L13.2's target `sep` (`libs/sepframealigner.cpp`, `detectStars()`, L23.1) | nothing |
| **neither** | allsky, dofassistant, the INDI panel, meteo, the monitor, parkmanager, the planner | no star | nothing |

The stacker's function is frozen (the captain's decision of 2026-11-23): L13.8 does not touch it, and it receives
what the core's link imposes on every module, `ostindimodule` without StellarSolver; its own link list (`sep`,
OpenCV, OST's tools) does not change.

## The exceptions: what a process calls itself

**A watched library stays loaded in a process only if that process's own code calls it**: the core links none of
the four for a module. Read in the series' tree on `2579a243`:

| Library | Process | Its call |
|---|---|---|
| StellarSolver, and wcslib, gsl, Qt Widgets, which it links publicly (`libs/stellarsolver/CMakeLists.txt`, `target_link_libraries(stellarsolver PUBLIC …)`) | `ostsolverhost` | `Solver solver;` (`libs/solverhost.cpp:91`, `:144`), `solver.stellarSolver.setLogLevel()` (`:50`): the extraction and the solve; linked by its own list and through `ostsolver` (L13.1) |
| the same | dummy's worker | `Solver _solver;` (`src/modules/dummy/dummy.h:39`), `_solver.stellarSolver.failed()` (`src/modules/dummy/dummy.cpp:532`), `getSolution()` (`:547`); linked through `ostsolver` |
| gsl | focus's worker | its fit of the frame's HFR, `gsl_matrix_alloc()`, `gsl_multifit_linear()`… (`src/modules/focus/focus.cpp:1044`, its headers `:8-10`), and `polynomialfit.cpp`; linked by its own list (L13.6) |
| gsl | the guider's worker | `PHD2LogAnalyzer::Analyze()` (`src/modules/guider/guider.cpp:1017`), whose spline is gsl's (`libs/phd2loganalyzer.cpp:82-84`, `gsl_spline_alloc()`…), in the static `ostphd2loganalyzer` its list links (L13.6) |

No code of OST's calls Qt Widgets, nor wcslib (`QApplication`, `QWidget`…, `wcs*`: none in `src/` nor `libs/`
but StellarSolver's tree): a process maps them only through StellarSolver.

## Zones touched by L13.8, and the risk

| Where | What | Risk |
|---|---|---|
| `CMakeLists.txt` | `ostindimodule` compiles `libs/stellarsolver/stellarsolver/parameters.cpp`, StellarSolver's `Parameters` (`convertToMap()`, `convertFromMap()`, `operator==`, Qt Core alone), and no longer links `${STELLARSOLVER_LIBRARIES}`; `solverprofiles.h` installed with `solverhostprotocol.h`; `ostsolver`'s comment | a process that loads both `libostindimodule.so` and `libstellarsolver6` (dummy's worker) has two definitions of `Parameters`' three functions, from the same source at the same version: the first loaded serves both, the same code |
| `libs/solverprofiles.h` | `SolverProfiles::builtIn()`, `StellarSolver::getBuiltInProfiles()`'s list copied, in its order (`stellarsolver.cpp` cannot be compiled without the rest of the library) | the copy is to follow StellarSolver's list when that list changes: `tests/solver_parameters_test.cpp` compares them at every run of the bench, and fails on a field, a name or an order that differs |
| `libs/solverhostprotocol.h` | its comment says where each side takes `convertToMap()` from; it includes `solverprofiles.h` | none: the protocol, its messages and its JSON are the base's |
| the six modules | `StellarSolver::getBuiltInProfiles()[i]` becomes `SolverProfiles::builtIn()[i]` (`guider.cpp`, `inspector.cpp`, `focus.cpp`, `sequencer.cpp`, `navigator.cpp`, `polar.cpp`) | none: the same profile at the same index |

`debian/` does not move: `libostindimodule.so` loses its `NEEDED` on `libstellarsolver6`, which the package still
installs, for `ostsolverhost`.

## Validation of L13.8

**The links**, the part `links` (trial run 5960, job `parts`; the bench's README, « The libraries of each module's
worker »): ostserver maps avahi's client, Qt WebSockets, Qt Xml and the platform plugin, none of the four; no
worker maps StellarSolver, wcslib nor Qt Widgets, and only focus's and the guider's map gsl; the link lines of
ostserver, `ost-worker`, `libostbasemodule.so`, `libostindimodule.so`, `libosttools.so` and every module the job
builds, dofassistant's too, name none of them but gsl in focus's and the guider's; `ostsolverhost`'s and dummy's
name the four. `nominal.libraries` and `probe.cold`, `probe.mr`, `probe.warm` (`ostserver_watched`) say the same of
ostserver and of the nominal run's workers. Of every file the job builds, only `ostsolverhost` has a `NEEDED` on
`libstellarsolver6`, and none but it names a symbol of StellarSolver's library undefined: what the modules name
undefined with StellarSolver's types in its signature is the core's `IndiModule::findStars()` and the tools'
`fileio::saveAsFITS()` (`nm -D`, `readelf -d`, `ldd`, the same run). **Red without it**: `ostindimodule` linking StellarSolver again in place of
`parameters.cpp` (job `mutants`), `links.libraries` and `links.linked` fail, every process and every link line
naming the four.

**The parameters, to the byte, and the profiles**, `tests/solver_parameters_test.cpp` (a test beside the run): the
core's `convertToMap()` and the library's, each taken from its own library, write the same JSON on the eight
profiles and on parameters whose every field is off its default, which the library reads back as they were; and
the core's profiles are StellarSolver's, eight, in its order, field for field (trial run 5960, `solver_parameters:
passed (8 profiles, 9 parameters written)`). **Red**: on the core linking StellarSolver again (« the core does not
define its own, it links StellarSolver's »), and on a profile's field changed (`8-BigSizedStars`'s `fwhm`, « a field
differs from StellarSolver's », « its JSON differs »), job `mutants`.

**The same stars**, the part `stars` (trial run 5960): every module publishes what StellarSolver's stars give at its
sampling (`agree`), the field's values unchanged (`field_modules`: the inspector and the sequencer 3.443900460442497,
40 stars, focus 3.438062154229643), the expectations of `stars` unchanged.

**The solver's process at its first use**, `links.solver_hosts`: none alive once the ten modules are loaded and no
star asked for; the parts `stars` and `seqdelays` start it (a solver process of the sequencer's that never answers:
`FindingStars`, `detection_held`). **Red**: `ensureSolverProcess()` called from `IndiModule`'s constructor (job
`mutants`), `solver_hosts` names the GlobalDatastore and the ten modules.

Every other part the job plays is as `expectations.json` says (the CI run, [below](#the-ci-run)). The trials' workflows
and scripts (`trial-615/mutants.sh`, the mutants; `trial-615/symbols.sh`, `nm`, `readelf` and `ldd` on every file
built) are in this branch's commits `291e85d` and `47b14c5`, removed from the tree since.

### M6, before and after L13.8

M6 in full but `bench`, `focus-sequencer` and `planetarium` (`bare`, `core`, the fifteen modules alone, `all`), each
started 3 times from nothing, medians; the series without L13.8 (`main`'s, `c19651a9`) and with it, as the bench
builds and as the Debian package links (`LDFLAGS=-Wl,--no-as-needed`, `debian/rules`), four jobs of one run,
trial run 5964. In MB. For ostserver and the module's worker, each process on its own: the libraries it maps and
their size on disk in brackets; its PSS; its anonymous memory. With `all`, one row per worker. BlindPEC is no
longer in OST's tree (`25ad450c`): its configuration loads nothing, and `all` misses it.

As the bench builds:

| Configuration | OST's processes, PSS | libraries mapped by OST's processes (on disk) | ostserver | the module's worker |
|---|---|---|---|---|
| `core` | 27.8 → 25.4 | 97 (149.5) → 91 (133.8) | 97 (149.5) → 91 (133.8); 27.8 → 25.4; 11.3 → 10.9 | — |
| `bare` | 29.7 → 26.7 | 97 (149.5) → 91 (133.8) | 97 (149.5) → 91 (133.8); 29.7 → 26.7; 9.4 → 9.0 | — |
| `allsky` | 35.6 → 32.6 | 99 (161.6) → 94 (147.6) | 97 (149.5) → 91 (133.8); 22.9 → 21.3; 12.2 → 11.8 | 93 (160.7) → 88 (146.7); 12.6 → 11.2; 5.0 → 4.7 |
| `blindpec` (not in OST's tree: missing) | 28.7 → 23.3 | 97 (149.5) → 91 (133.8) | 97 (149.5) → 91 (133.8); 28.7 → 23.3; 11.7 → 11.4 | — |
| `dummy` | 38.3 → 33.8 | 99 (162.2) → 99 (162.7) | 97 (149.5) → 91 (133.8); 24.4 → 21.6; 12.1 → 11.8 | 92 (161.2) → 92 (161.7); 13.8 → 12.3; 5.4 → 5.4 |
| `focus` | 41.4 → 39.1 | 107 (216.4) → 104 (205.8) | 97 (149.5) → 91 (133.8); 22.9 → 21.5; 12.3 → 11.8 | 101 (215.4) → 98 (204.9); 18.8 → 17.6; 6.5 → 6.3 |
| `guider` | 35.9 → 33.6 | 100 (163.2) → 97 (152.6) | 97 (149.5) → 91 (133.8); 23.0 → 21.6; 12.1 → 11.7 | 94 (162.2) → 91 (151.7); 13.0 → 12.0; 5.3 → 5.1 |
| `indipanel` | 43.2 → 40.4 | 99 (161.1) → 94 (147.1) | 97 (149.5) → 91 (133.8); 26.6 → 25.4; 15.4 → 15.7 | 92 (160.1) → 87 (146.1); 16.5 → 15.1; 9.3 → 9.0 |
| `inspector` | 41.4 → 39.0 | 106 (215.7) → 101 (201.9) | 97 (149.5) → 91 (133.8); 22.6 → 21.9; 11.7 → 12.1 | 100 (214.8) → 95 (200.9); 18.3 → 17.1; 6.6 → 6.2 |
| `meteo` | 34.1 → 31.9 | 98 (152.3) → 92 (136.7) | 97 (149.5) → 91 (133.8); 22.7 → 21.7; 11.9 → 11.6 | 91 (151.3) → 85 (135.6); 11.4 → 10.0; 4.8 → 4.5 |
| `monitor` | 33.8 → 30.5 | 98 (152.3) → 92 (136.7) | 97 (149.5) → 91 (133.8); 23.3 → 21.5; 11.9 → 11.5 | 91 (151.3) → 85 (135.6); 10.5 → 8.9; 3.9 → 3.5 |
| `navigator` | 35.0 → 32.3 | 99 (161.1) → 94 (147.2) | 97 (149.5) → 91 (133.8); 23.1 → 21.9; 11.9 → 11.7 | 92 (160.1) → 87 (146.2); 12.0 → 10.4; 5.1 → 4.6 |
| `parkmanager` | 34.9 → 31.7 | 98 (152.1) → 92 (136.4) | 97 (149.5) → 91 (133.8); 23.2 → 21.5; 12.0 → 11.6 | 91 (151.0) → 85 (135.4); 11.4 → 10.2; 4.9 → 4.6 |
| `planner` | 34.8 → 31.6 | 98 (152.5) → 92 (136.9) | 97 (149.5) → 91 (133.8); 23.3 → 21.6; 11.9 → 11.7 | 91 (151.5) → 85 (135.8); 11.5 → 10.1; 4.9 → 4.5 |
| `polar` | 35.3 → 32.8 | 100 (161.5) → 95 (147.7) | 97 (149.5) → 91 (133.8); 22.7 → 21.5; 11.9 → 11.7 | 94 (160.6) → 89 (146.7); 12.6 → 11.5; 4.8 → 4.5 |
| `sequencer` | 36.1 → 33.2 | 100 (162.7) → 95 (148.8) | 97 (149.5) → 91 (133.8); 22.7 → 21.6; 12.0 → 11.6 | 93 (161.6) → 88 (147.7); 13.3 → 11.5; 5.6 → 5.2 |
| `stacker` | 41.7 → 27.9 | 109 (223.2) → 104 (209.2) | 97 (149.5) → 91 (133.8); 23.3 → 17.6; 12.2 → 11.6 | 102 (222.1) → 97 (208.1); 18.6 → 10.3; 6.3 → 6.0 |
| `all` (BlindPec missing) | 142.3 → 142.1 | 124 (266.5) → 124 (267.5) | 97 (149.5) → 91 (133.8); 32.3 → 31.3; 26.9 → 23.4 | each worker below |
| `all`, Allsky's worker | | | | 93 (160.7) → 88 (146.7); 7.3 → 7.2; 5.0 → 4.7 |
| `all`, Dummy's worker | | | | 92 (161.2) → 92 (161.7); 7.5 → 9.7; 5.5 → 5.5 |
| `all`, IndiPanel's worker | | | | 92 (160.1) → 87 (146.1); 10.7 → 10.7; 8.7 → 8.4 |
| `all`, Meteo's worker | | | | 91 (151.3) → 85 (135.6); 6.2 → 6.0; 4.8 → 4.4 |
| `all`, Stacker's worker | | | | 102 (222.1) → 97 (208.1); 10.0 → 10.2; 6.4 → 6.0 |
| `all`, d1-Focus's worker | | | | 101 (215.4) → 98 (204.9); 9.9 → 10.3; 6.5 → 6.2 |
| `all`, d1-Guider's worker | | | | 94 (162.2) → 91 (151.7); 7.7 → 7.6; 5.4 → 5.1 |
| `all`, d1-Inspector's worker | | | | 100 (214.8) → 95 (200.9); 9.7 → 9.9; 6.3 → 6.1 |
| `all`, d1-Monitor's worker | | | | 91 (151.3) → 85 (135.6); 5.8 → 5.4; 4.0 → 3.6 |
| `all`, d1-Navigator's worker | | | | 92 (160.1) → 87 (146.2); 6.6 → 6.5; 5.1 → 4.8 |
| `all`, d1-Parkmanager's worker | | | | 91 (151.0) → 85 (135.4); 6.5 → 6.4; 4.9 → 4.5 |
| `all`, d1-Planner's worker | | | | 91 (151.5) → 85 (135.8); 6.3 → 6.3; 4.8 → 4.6 |
| `all`, d1-Polar's worker | | | | 94 (160.6) → 89 (146.7); 7.0 → 6.9; 5.0 → 4.5 |
| `all`, d1-Sequencer's worker | | | | 93 (161.6) → 88 (147.7); 7.4 → 7.2; 5.3 → 5.0 |

As the Debian package links:

| Configuration | OST's processes, PSS | libraries mapped by OST's processes (on disk) | ostserver | the module's worker |
|---|---|---|---|---|
| `core` | 27.8 → 35.9 | 98 (149.5) → 93 (135.6) | 98 (149.5) → 93 (135.6); 27.8 → 35.9; 11.4 → 11.0 | — |
| `bare` | 27.8 → 35.6 | 98 (149.5) → 93 (135.6) | 98 (149.5) → 93 (135.6); 27.8 → 35.6; 11.3 → 10.9 | — |
| `allsky` | 38.3 → 44.6 | 100 (161.6) → 95 (147.6) | 98 (149.5) → 93 (135.6); 24.2 → 28.6; 12.1 → 11.9 | 94 (160.7) → 89 (146.7); 14.0 → 16.0; 5.0 → 4.8 |
| `blindpec` (not in OST's tree: missing) | 26.0 → 25.8 | 98 (149.5) → 93 (135.6) | 98 (149.5) → 93 (135.6); 26.0 → 25.8; 11.8 → 11.4 | — |
| `dummy` | 36.1 → 37.2 | 100 (162.2) → 100 (162.8) | 98 (149.5) → 93 (135.6); 23.4 → 23.3; 12.3 → 11.9 | 93 (161.2) → 93 (161.7); 12.7 → 13.9; 5.6 → 5.5 |
| `focus` | 40.6 → 42.1 | 109 (216.8) → 106 (206.2) | 98 (149.5) → 93 (135.6); 23.0 → 22.9; 12.2 → 11.9 | 103 (215.8) → 100 (205.3); 17.5 → 19.3; 6.6 → 6.3 |
| `guider` | 36.6 → 36.0 | 101 (163.2) → 98 (152.6) | 98 (149.5) → 93 (135.6); 23.1 → 22.9; 12.1 → 11.7 | 95 (162.3) → 92 (151.7); 13.6 → 13.2; 5.5 → 5.0 |
| `indipanel` | 43.9 → 40.5 | 100 (161.1) → 95 (147.2) | 98 (149.5) → 93 (135.6); 26.5 → 24.8; 14.7 → 13.7 | 93 (160.1) → 88 (146.1); 16.8 → 15.0; 9.1 → 8.4 |
| `inspector` | 52.0 → 36.9 | 107 (215.8) → 102 (201.9) | 98 (149.5) → 93 (135.6); 29.2 → 21.8; 11.5 → 12.0 | 101 (214.8) → 96 (200.9); 22.9 → 15.1; 6.6 → 6.2 |
| `meteo` | 45.9 → 31.5 | 99 (152.3) → 94 (138.4) | 98 (149.5) → 93 (135.6); 30.2 → 21.7; 11.8 → 11.6 | 92 (151.3) → 87 (137.3); 15.7 → 10.1; 4.8 → 4.5 |
| `monitor` | 44.1 → 30.4 | 99 (152.3) → 94 (138.4) | 98 (149.5) → 93 (135.6); 29.6 → 21.5; 11.9 → 11.4 | 92 (151.3) → 87 (137.3); 14.6 → 9.0; 3.9 → 3.6 |
| `navigator` | 46.4 → 32.0 | 100 (161.1) → 95 (147.3) | 98 (149.5) → 93 (135.6); 30.0 → 21.4; 12.1 → 11.6 | 93 (160.1) → 88 (146.2); 16.2 → 10.5; 5.1 → 4.8 |
| `parkmanager` | 45.3 → 31.9 | 99 (152.1) → 94 (138.1) | 98 (149.5) → 93 (135.6); 29.8 → 21.8; 12.0 → 11.8 | 92 (151.0) → 87 (137.1); 15.5 → 10.0; 4.9 → 4.6 |
| `planner` | 34.8 → 31.7 | 99 (152.6) → 94 (138.6) | 98 (149.5) → 93 (135.6); 22.9 → 21.7; 12.1 → 11.6 | 92 (151.5) → 87 (137.6); 11.4 → 10.1; 4.8 → 4.4 |
| `polar` | 27.6 → 32.9 | 101 (161.6) → 96 (147.7) | 98 (149.5) → 93 (135.6); 19.0 → 21.4; 11.9 → 11.7 | 95 (160.6) → 90 (146.8); 8.7 → 11.5; 4.9 → 4.7 |
| `sequencer` | 28.1 → 33.2 | 101 (162.7) → 96 (148.8) | 98 (149.5) → 93 (135.6); 18.8 → 21.6; 11.9 → 11.5 | 94 (161.7) → 89 (147.8); 9.2 → 11.6; 5.6 → 5.1 |
| `stacker` | 88.5 → 130.7 | 426 (628.8) → 421 (614.8) | 98 (149.5) → 93 (135.6); 18.5 → 21.1; 11.6 → 11.2 | 419 (627.7) → 414 (613.8); 70.0 → 109.3; 25.7 → 25.4 |
| `all` (BlindPec missing) | 243.3 → 227.3 | 441 (672.2) → 441 (673.2) | 98 (149.5) → 93 (135.6); 32.3 → 30.0; 24.2 → 24.5 | each worker below |
| `all`, Allsky's worker | | | | 94 (160.7) → 89 (146.7); 7.8 → 6.9; 5.1 → 4.8 |
| `all`, Dummy's worker | | | | 93 (161.2) → 93 (161.7); 7.8 → 8.3; 5.5 → 5.5 |
| `all`, IndiPanel's worker | | | | 93 (160.1) → 88 (146.1); 11.3 → 10.3; 8.8 → 8.3 |
| `all`, Meteo's worker | | | | 92 (151.3) → 87 (137.3); 6.9 → 5.9; 4.9 → 4.3 |
| `all`, Stacker's worker | | | | 419 (627.7) → 414 (613.8); 103.6 → 102.1; 25.7 → 25.1 |
| `all`, d1-Focus's worker | | | | 103 (215.8) → 100 (205.3); 11.2 → 9.9; 6.6 → 6.2 |
| `all`, d1-Guider's worker | | | | 95 (162.3) → 92 (151.7); 8.2 → 7.3; 5.5 → 5.1 |
| `all`, d1-Inspector's worker | | | | 101 (214.8) → 96 (200.9); 10.7 → 9.5; 6.4 → 6.1 |
| `all`, d1-Monitor's worker | | | | 92 (151.3) → 87 (137.3); 6.0 → 5.3; 4.0 → 3.6 |
| `all`, d1-Navigator's worker | | | | 93 (160.1) → 88 (146.2); 7.2 → 6.5; 5.1 → 4.8 |
| `all`, d1-Parkmanager's worker | | | | 92 (151.0) → 87 (137.1); 7.0 → 6.1; 5.0 → 4.5 |
| `all`, d1-Planner's worker | | | | 92 (151.5) → 87 (137.6); 7.1 → 6.2; 5.0 → 4.5 |
| `all`, d1-Polar's worker | | | | 95 (160.6) → 90 (146.8); 7.6 → 6.7; 5.0 → 4.7 |
| `all`, d1-Sequencer's worker | | | | 94 (161.7) → 89 (147.8); 8.2 → 7.2; 5.6 → 5.1 |

What it says:

- **ostserver** maps fewer libraries in every configuration, whatever modules are installed beside it: 91 instead
  of 97, 133.8 MB on disk instead of 149.5, as the bench builds; 93 instead of 98, 135.6 MB instead of 149.5, as the
  package links. StellarSolver and what it links, which the GlobalDatastore pulled in through `ostindimodule`.
- **The worker of a module that neither extracts nor solves itself** loses 5 or 6 libraries, 13.9 to 15.7 MB on disk
  (allsky, the INDI panel, meteo, the monitor, the navigator, parkmanager, the planner, polar, the sequencer, the
  inspector, the stacker); **focus's and the guider's** 3, 10.5 MB, gsl staying, which they call; **dummy's** none,
  its own `Solver` linking StellarSolver. The same in both link modes, and alone or with the fifteen.
- **The anonymous memory** of each worker that loses them falls by 0.2 to 0.7 MB (the relocations of the libraries
  gone), and ostserver's with no module (`core`, `bare`) by 0.4 MB, in both link modes; PSS, which shares each file's pages among
  every process that maps it, the other job's of the same run included, moves both ways between the two builds, by
  more than the libraries weigh (the stacker's worker alone as the package links: 70.0 against 109.3 MB): the
  runner's two jobs at a time share it (L11's README: the sums compare within a run, not one process's PSS).
- **On disk, `libostindimodule.so`** grows by `parameters.cpp`, 0.5 MB as built here (5.3 against 4.8 MB); each module that picks a profile by the inlined `SolverProfiles::builtIn()`, 0.07 to 0.09 MB.

## Active by default, or on option

Everything is by default: no option, no setting. The modules' extraction parameters and the profiles
are as they were.

## On `e2f899ba`: what changed for the user

- **A module that only extracts stars no longer loads the solver**: the inspector's, focus's, the
  guider's, the sequencer's and the stacker's workers map neither StellarSolver, nor wcslib, nor Qt
  Widgets, nor — but for focus's and the guider's, which call it — gsl; nor does the worker of a module
  that looks at no star (allsky, the INDI panel, meteo, the monitor, parkmanager, the planner). Each
  such worker maps 3 to 5 libraries less, 10.1 to 15.7 MB on disk, and 1.3 to 1.7 MB of PSS less
  alone as the bench builds (M6, trial run 4032; the same libraries as the package links); with the
  fifteen modules, OST's processes take 149.6 MB of PSS instead of 158.2 as the bench builds.
- **ostserver alone** (M6 `bare`, no module installed) maps 92 libraries instead of 97, 140.0 MB on
  disk instead of 155.7: the GlobalDatastore no longer pulls StellarSolver in (L13.4).
- **The stars are the same**: the modules' extraction gives StellarSolver's stars, to the bit, and each
  module publishes the same HFR and the same count as before, on the bench's field and on frames of the
  simulators' GSC catalogue (the bench's part `stars`). The modules' parameters and profiles are as
  they were.
- **What does not change**: the navigator, polar and dummy, which resolve a position, keep StellarSolver
  and what it links; ostserver keeps it whenever one of them is installed, since it loads every module
  installed at its start ([below](#what-is-not-in-the-series)).

## On `869b8783`: what each module did with the stars

Read in the code of the series' tree before the lot (the base `869b8783` and the series up to L11);
each module is in one class, and its class is what it maps after the lot.

| Class | Module | What it calls | After the lot |
|---|---|---|---|
| **extracts only** | inspector | `Solver::FindStars()`, then the HFR and the zones' statistics (`src/modules/inspector/inspector.cpp:481-483`, `OnSucessSEP()`) | `StarExtractor` (L13.2) |
| | focus | `Solver::FindStars()` with its own four parameters (`src/modules/focus/focus.cpp:383-385`, `:536-538`, `buildStarDetectionParameters()`) | `StarExtractor` (L13.2) |
| | guider | `Solver::FindStars()`, the stars' positions for its tracking (`src/modules/guider/guider.cpp:1744-1748`) | `StarExtractor` (L13.2) |
| | sequencer | `Solver::FindStars()`, a light's HFR (`src/modules/sequencer/sequencer.cpp:908-910`) | `StarExtractor` (L13.2) |
| | stacker | a `Solver` of the base in its alignment, `FindStars()` only (`libs/sepframealigner.cpp:224-250`, `detectStars()`, L9.12): the stacker does not keep a solver of its own, contrary to A4 (§ 5, L13.2) | `StarExtractor` (L13.5) |
| **resolves** | navigator | a `StellarSolver` of its own, `SOLVE` (`src/modules/navigator/navigator.h:65`, `navigator.cpp:286-303`, `getSolution()` at `:493`) | StellarSolver, linked by itself (L13.1) |
| | polar | `Solver::SolveStars()` and `getSolution()` (`src/modules/polar/polar.cpp:812-835`, `:426-467`) | `Solver` (`ostsolver`, L13.1) |
| | dummy | `Solver`, `stellarSolver.getSolution()` in `OnSucessSolve()` (`src/modules/dummy/dummy.cpp:548-549`; its calls of `SolveStars()` are commented out, `:372`, `:521`) | `Solver` (`ostsolver`, L13.1) |
| **neither** | allsky | a `Solver _solver` member (`src/modules/allsky/allsky.h:46`) never used | nothing (L13.1 removes the member) |
| | parkmanager | `#include <solver.h>` only (`src/modules/parkmanager/parkmanager.h:5`) | nothing (L13.1 removes the include) |
| | BlindPEC, the INDI panel, meteo, the monitor, the planner | no `Solver`, no StellarSolver | nothing |

BlindPEC's pulses come from its own optical encoder (`src/modules/blindpec/pecmeter.h`), not from
stars; the guider's and BlindPEC's analysis of a PHD2 log calls gsl (L13.6).

## Zones touched by L13.1 to L13.7, and the risk

| Patch | Where | Risk |
|---|---|---|
| L13.1 | `CMakeLists.txt`: `libs/solver.cpp` out of `ostbasemodule` into a static library, `ostsolver`, linked with StellarSolver by the modules that use `Solver` (the inspector, focus, the guider, the sequencer, polar, dummy, the stacker); `ostbasemodule` and `ostindimodule` no longer link StellarSolver, the navigator links it itself; `solver.h` no longer installed. `src/modules/allsky/allsky.h`: its `Solver _solver`, never used, removed; `allsky.h` and `src/modules/parkmanager/parkmanager.h` include `<QtCore>`, which they had through `solver.h`, instead of it | a module outside OST's tree that used `Solver` through `libostbasemodule` (`ostserver-dev` installed `solver.h`) compiles `solver.cpp` and links StellarSolver itself. Static, so that ostserver never takes it for a module (L11.3's reason) |
| L13.2 | `libs/stellarsolver/CMakeLists.txt`: a target `sep`, SEP's sources alone, static; `libs/starextractor.{h,cpp}`, `StarExtractor`, in a static library `ostextractor`; the inspector, focus, the guider and the sequencer hold a `StarExtractor` instead of a `Solver`, and link `ostextractor` instead of `ostsolver` | the extraction is StellarSolver's, copied step for step (`InternalExtractorSolver::runSEPExtractor()`, `extractPartition()`, `applyStarFilters()`, `StellarSolver::generateConvFilter()`, `Solver::ssReadySEP()`): a change of StellarSolver's extraction upstream would not reach the modules until it is copied. The bench's part `stars` compares the two on every run, and fails when they differ ([below](#validation-of-l131-to-l137-on-e2f899ba)) |
| L13.5 | `libs/sepframealigner.{h,cpp}`: the stacker's alignment detects its stars with a `StarExtractor`; `CMakeLists.txt`: the stacker links `ostextractor` | the same as L13.2's, on the stacker's frames (floats) |
| L13.6 | `CMakeLists.txt`: `libs/phd2loganalyzer.cpp` out of `ostbasemodule` into a static library, `ostphd2loganalyzer`, linked with gsl by the guider and BlindPEC; focus links gsl itself (`polynomialfit.cpp`); `ostbasemodule` and `ostindimodule` no longer link gsl; `phd2loganalyzer.h` no longer installed | as L13.1's, for a module outside OST's tree that analysed a PHD2 log through the base |
| L13.7 | `CMakeLists.txt`: Qt Widgets out of every OST target's link list, `ostbasemodule` linking Qt Gui instead, which its images (`QImage`, `QPainter`) call | none of OST's code calls Qt Widgets (`QApplication`, `QWidget`…: none in `src/` nor `libs/`, but StellarSolver's tree); ostserver runs a `QGuiApplication` (`src/ost.cpp:112`) |

`debian/` does not move: the package builds as before, in `--no-as-needed` (`debian/rules`), each
patch linking, in the same gesture, what its modules call ([below](#validation-of-l131-to-l137-on-e2f899ba), `-z defs`); nothing
installed is added, and `solver.h` and `phd2loganalyzer.h` leave `ostserver-dev`.

## Validation of L13.1 to L13.7, on `e2f899ba`

Each patch is proved red by the series without it — and without what depends on it, from the series
without L13 to the series with it, one patch at a time —, built and played in the same run as the
series with the lot (`trial-479/variants.sh` and `summary.py`, and the trials' workflows, in this
branch's commits `5a09c54` and `e86ba52`, removed from the tree since).

**Nothing breaks at the link.** The series built at each step of the lot (L13.1, then L13.2, L13.5,
L13.6, L13.7) with `-DCMAKE_SHARED_LINKER_FLAGS=-Wl,-z,defs` — a library that calls a symbol none of
the libraries on its own link line defines does not link —, then `ldd -r` on ostserver and every
`libost*.so`: no undefined symbol, at any step (trial run 4014), nor as the bench builds and as the
package links (trial run 4032). The sixteen targets, the five modules the job does not build among
them (BlindPEC, dummy, the INDI panel, meteo, polar).

**What the resolution keeps is proved by the link, not by a solve**: the bench has no index files and
does not play polar (the bench's README, « What it does not cover »). The navigator, polar and dummy
link StellarSolver and resolve nothing missing (`-z defs`, `ldd -r`); the navigator's goto, its capture
and its solve that fails without index files stay as the bench says (the nominal run, the drops, the
masters, `poses`: the CI run, [below](#the-ci-run)). Nothing more is promised of a solve.

**What each process maps**, the expectations `nominal.libraries` and `links` (the bench's README,
« The libraries of each module's worker »), trial run 4023, as the bench builds; the watched libraries
beyond avahi's client, which each maps:

| | With L13 | Without L13.7 | Without L13.6 | Without L13.5 | Without L13.2 | Without L13 |
|---|---|---|---|---|---|---|
| the inspector's, the sequencer's workers | the inspector OpenCV's two; the sequencer nothing | the same | **+ gsl** | + gsl | **+ StellarSolver, wcslib, gsl, Qt Widgets** | + the four |
| focus's | OpenCV's two, gsl | the same | the same | the same | **+ StellarSolver, wcslib, Qt Widgets** | + the three |
| the guider's | gsl | the same | the same | the same | **+ StellarSolver, wcslib, Qt Widgets** | + the three |
| the stacker's | OpenCV's two | the same | **+ gsl** | **+ StellarSolver, wcslib, gsl, Qt Widgets** | + the four | + the four |
| allsky's, the monitor's, the planner's, parkmanager's | nothing | the same | **+ gsl** | + gsl | + gsl | **+ StellarSolver, wcslib, gsl, Qt Widgets** |
| the navigator's | StellarSolver, wcslib, gsl, Qt Widgets | the same | the same | the same | the same | the same |
| ostserver | OpenCV's two, StellarSolver, wcslib, gsl, Qt Widgets | the same | the same | the same | the same | the same |
| the link lines naming Qt Widgets (`links.linked`) | the navigator's only, through StellarSolver | **every one** | not read | not read | not read | not read |

(`links.linked` was read in the variants with the lot and without L13.7 only; the others lack L13.7
as well.) L13.1's own move is the step from the last column to the one before it: without it, every
worker maps the four through the base; with it alone (the column « without L13.2 »), the modules
that use `Solver` keep them, the others no longer do. Each expectation is red without its patch:
`nominal.libraries` (the inspector's worker) without L13.1, L13.2 and L13.6; `links.libraries` without L13.1, L13.2, L13.5
and L13.6; `links.linked` without L13.7, whose move the bench's `--as-needed` hides otherwise: once
StellarSolver has left the base, no process maps Qt Widgets as the bench builds, with or without L13.7;
as the package links, every one does without it ([M6](#m6-before-and-after-the-lot-on-e2f899ba)).

**L13.4, the GlobalDatastore**: ostserver with no module installed (M6 `bare`) maps no StellarSolver,
no wcslib, no gsl, no Qt Widgets once L13.1 and L13.6 are in (trial run 4032). With modules installed
it maps them again, through the navigator's, polar's and dummy's libraries it loads at its start
([below](#what-is-not-in-the-series)).

**The same stars** (criterion 3), the part `stars` (the bench's README, « The stars of the
extraction »), trial run 4023. StarExtractor's stars against StellarSolver's, each frame with each
module's parameters, as many and each star's x, y, flux and HFR — and its a, b, theta, magnitude,
peak and pixels — equal **to the bit**: the largest relative difference of every field is 0, on every
frame and every parameters. The extraction is the same code on the same data, compiled into another
library; no difference was left to explain.

| Frame | `default` (the inspector, the guider, the sequencer) | `focus` | `stacker` |
|---|---|---|---|
| the bench's field, 800 × 600, 40 stars drawn | 40 stars, the mean HFR 1.92900 px | 40, 1.92573 px | 40, 1.92900 px |
| the CCD simulator's frame, 1280 × 1024, GSC | 21, 2.13859 px | 9, 2.33955 px | 21, 2.13859 px |
| the guide simulator's frame, 1280 × 1024, GSC | 5, 3.35227 px | 2, 3.44985 px | 5, 3.35227 px |

**What the modules publish of each frame**, the CCD simulator playing it back, before the lot and after
it on the same frames (trial run 4023, the variants from the series without L13 to the series with it):
the same, to the last digit, in every variant; and each is StellarSolver's stars at the module's
sampling (`agree`).

| Frame | the inspector: HFR, stars | the sequencer: HFR, stars | focus: HFR |
|---|---|---|---|
| the field | 3.443900460442497, 40 | 3.443900460442497, 40 | 3.438062154229643 |
| the CCD's frame | 3.8181015807628, 21 | 3.8181015807628, 21 | 4.176883289989443 |
| the guide camera's frame | 2.7622667647308767, 5 | 2.7622667647308767, 5 | 2.842674419827235 |

(In arcseconds, the HFR in pixels × the sampling: 1.785 "/px with the CCD's pixel of 5.2 µm,
0.824 "/px with the guide camera's of 2.4 µm, which the simulator takes from the frame it plays.)

**The guard bites**: StarExtractor's background estimated on meshes of 32 pixels instead of
StellarSolver's 64 (`sep_background(&im, 32, 32, …)`, a trial's mutation) fails `stars.same` on
every frame and parameters, `stars.agree` for every module, and the field's values: the CCD's frame gives 20 stars
instead of 21, the field's HFR 3.443702 instead of 3.443900 (trial run 4023). The part fails as well
without L13.2 (no extractor to compare: `same` and `profile_equal` empty).

### M6, before and after the lot, on `e2f899ba`

M6 in full, every configuration the bench measures (`bare`, `core`, the fifteen modules alone, `all`),
each started 3 times from nothing, medians; the series without L13 and with it, both link modes, in one
run, trial run 4032. In MB. For ostserver and the module's worker, each process on its own: the
libraries it maps and their size on disk in brackets; its PSS; its anonymous memory. With `all`, one
row per worker. `ldd -r` finds no undefined symbol in either build of either mode (the same run).

As the bench builds:

| Configuration | OST's processes, PSS | libraries mapped by OST's processes (on disk) | ostserver | the module's worker |
|---|---|---|---|---|
| `bare` | **35.9 → 33.8** | 97 (155.7) → 92 (140.0) | 97 (155.7) → 92 (140.0); 35.9 → 33.8; 10.0 → 9.8 | — |
| `core` | 49.6 → 50.1 | 127 (271.6) → 127 (282.6) | 127 (271.6) → 127 (282.6); 49.6 → 50.1; 12.4 → 12.5 | — |
| `allsky` | 57.1 → 57.3 | 127 (271.6) → 127 (282.6) | 127 (271.6) → 127 (282.6); 40.0 → 41.8; 13.1 → 13.1 | 96 (158.3) → 91 (142.6); 17.3 → 15.6; 5.1 → 4.7 |
| `blindpec` | 60.1 → 60.1 | 127 (271.6) → 127 (282.6) | 127 (271.6) → 127 (282.6); 37.0 → 38.7; 13.4 → 13.3 | 110 (224.9) → 107 (213.0); 23.0 → 21.3; 7.0 → 6.6 |
| `dummy` | 58.1 → 58.2 | 127 (271.6) → 127 (282.6) | 127 (271.6) → 127 (282.6); 40.5 → 40.7; 13.1 → 13.1 | 96 (157.8) → 96 (157.8); 17.5 → 17.5; 5.6 → 5.6 |
| `focus` | 58.9 → 59.5 | 127 (271.6) → 127 (282.6) | 127 (271.6) → 127 (282.6); 37.7 → 39.7; 12.8 → 13.1 | 104 (213.0) → 101 (202.5); 21.0 → 19.7; 6.4 → 6.0 |
| `guider` | 57.3 → 57.2 | 127 (271.6) → 127 (282.6) | 127 (271.6) → 127 (282.6); 40.0 → 41.5; 12.9 → 13.0 | 97 (159.1) → 94 (149.0); 17.3 → 15.8; 5.4 → 5.0 |
| `indipanel` | 62.0 → 61.9 | 127 (271.6) → 127 (282.6) | 127 (271.6) → 127 (282.6); 41.6 → 43.1; 13.9 → 14.0 | 96 (157.8) → 91 (142.1); 20.4 → 18.8; 8.0 → 7.7 |
| `inspector` | 59.3 → 58.9 | 127 (271.6) → 127 (282.6) | 127 (271.6) → 127 (282.6); 38.6 → 39.8; 13.2 → 13.2 | 103 (212.3) → 98 (198.5); 20.7 → 19.2; 6.5 → 6.2 |
| `meteo` | 56.8 → 56.4 | 127 (271.6) → 127 (282.6) | 127 (271.6) → 127 (282.6); 40.2 → 41.4; 12.7 → 12.9 | 96 (158.0) → 91 (142.3); 16.6 → 15.0; 5.0 → 4.6 |
| `monitor` | 55.6 → 55.9 | 127 (271.6) → 127 (282.6) | 127 (271.6) → 127 (282.6); 39.9 → 41.8; 12.6 → 12.7 | 96 (158.0) → 91 (142.3); 15.5 → 14.1; 4.0 → 3.6 |
| `navigator` | 57.1 → 57.8 | 127 (271.6) → 127 (282.6) | 127 (271.6) → 127 (282.6); 40.2 → 40.6; 13.0 → 12.9 | 96 (157.7) → 96 (156.5); 16.9 → 17.3; 5.1 → 5.2 |
| `parkmanager` | 57.2 → 57.2 | 127 (271.6) → 127 (282.6) | 127 (271.6) → 127 (282.6); 40.5 → 41.8; 12.9 → 12.7 | 96 (157.7) → 91 (142.1); 16.6 → 15.3; 4.9 → 4.6 |
| `planner` | 57.1 → 57.0 | 127 (271.6) → 127 (282.6) | 127 (271.6) → 127 (282.6); 40.6 → 41.8; 12.8 → 13.0 | 96 (158.2) → 91 (142.5); 16.6 → 15.2; 5.0 → 4.6 |
| `polar` | 57.4 → 57.9 | 127 (271.6) → 127 (282.6) | 127 (271.6) → 127 (282.6); 40.1 → 40.4; 13.0 → 12.7 | 97 (158.3) → 97 (158.2); 17.4 → 17.1; 5.0 → 5.0 |
| `sequencer` | 58.2 → 57.7 | 127 (271.6) → 127 (282.6) | 127 (271.6) → 127 (282.6); 40.2 → 41.4; 13.1 → 12.9 | 97 (159.4) → 92 (145.5); 17.9 → 16.3; 5.6 → 5.2 |
| `stacker` | 58.6 → 58.8 | 127 (271.6) → 127 (282.6) | 127 (271.6) → 127 (282.6); 37.9 → 39.4; 12.9 → 12.9 | 106 (218.8) → 101 (205.0); 20.9 → 19.4; 6.5 → 6.1 |
| `all` | **158.2 → 149.6** | 127 (271.6) → 127 (282.6) | 127 (271.6) → 127 (282.6); 34.3 → 32.3; 24.1 → 21.5 | each worker below |
| `all`, Allsky's worker | | | | 96 (158.3) → 91 (142.6); 7.4 → 6.7; 5.1 → 4.8 |
| `all`, BlindPec's worker | | | | 110 (224.9) → 107 (213.0); 11.8 → 11.3; 7.0 → 6.7 |
| `all`, Dummy's worker | | | | 96 (157.8) → 96 (157.8); 7.7 → 8.0; 5.6 → 5.6 |
| `all`, IndiPanel's worker | | | | 96 (157.8) → 91 (142.1); 11.1 → 9.8; 8.8 → 7.5 |
| `all`, Meteo's worker | | | | 96 (158.0) → 91 (142.3); 7.0 → 6.4; 5.0 → 4.6 |
| `all`, Stacker's worker | | | | 106 (218.8) → 101 (205.0); 9.8 → 9.1; 6.5 → 6.0 |
| `all`, d1-Focus's worker | | | | 104 (213.0) → 101 (202.5); 9.8 → 9.3; 6.5 → 6.0 |
| `all`, d1-Guider's worker | | | | 97 (159.1) → 94 (149.0); 7.6 → 6.9; 5.4 → 4.9 |
| `all`, d1-Inspector's worker | | | | 103 (212.3) → 98 (198.5); 9.6 → 8.8; 6.5 → 5.9 |
| `all`, d1-Monitor's worker | | | | 96 (158.0) → 91 (142.3); 6.1 → 5.7; 4.1 → 3.7 |
| `all`, d1-Navigator's worker | | | | 96 (157.7) → 96 (156.5); 7.2 → 7.5; 5.1 → 5.1 |
| `all`, d1-Parkmanager's worker | | | | 96 (157.7) → 91 (142.1); 7.0 → 6.3; 4.9 → 4.4 |
| `all`, d1-Planner's worker | | | | 96 (158.2) → 91 (142.5); 7.1 → 6.3; 5.1 → 4.5 |
| `all`, d1-Polar's worker | | | | 97 (158.3) → 97 (158.2); 7.2 → 7.6; 5.0 → 5.0 |
| `all`, d1-Sequencer's worker | | | | 97 (159.4) → 92 (145.5); 7.8 → 7.1; 5.6 → 5.0 |

As the Debian package links:

| Configuration | OST's processes, PSS | libraries mapped by OST's processes (on disk) | ostserver | the module's worker |
|---|---|---|---|---|
| `bare` | **36.0 → 33.3** | 98 (155.7) → 93 (140.0) | 98 (155.7) → 93 (140.0); 36.0 → 33.3; 10.0 → 9.5 | — |
| `core` | 145.1 → 138.3 | 441 (668.4) → 441 (679.4) | 441 (668.4) → 441 (679.4); 145.1 → 138.3; 30.9 → 31.7 | — |
| `allsky` | 146.3 → 145.5 | 441 (668.4) → 441 (679.4) | 441 (668.4) → 441 (679.4); 129.1 → 129.9; 32.2 → 32.1 | 97 (158.3) → 92 (142.6); 17.0 → 15.5; 5.1 → 4.8 |
| `blindpec` | 171.3 → 169.8 | 441 (668.4) → 441 (679.4) | 441 (668.4) → 441 (679.4); 92.3 → 92.9; 31.7 → 31.9 | 424 (621.8) → 421 (609.8); 79.1 → 76.8; 26.1 → 25.8 |
| `dummy` | 147.1 → 147.5 | 441 (668.4) → 441 (679.4) | 441 (668.4) → 441 (679.4); 129.3 → 130.0; 32.3 → 32.3 | 97 (157.8) → 97 (157.8); 17.6 → 17.7; 5.6 → 5.6 |
| `focus` | 147.5 → 147.8 | 441 (668.4) → 441 (679.4) | 441 (668.4) → 441 (679.4); 126.6 → 128.1; 32.3 → 32.3 | 106 (213.5) → 103 (202.9); 21.0 → 19.8; 6.6 → 6.2 |
| `guider` | 146.6 → 146.6 | 441 (668.4) → 441 (679.4) | 441 (668.4) → 441 (679.4); 129.2 → 130.4; 32.1 → 32.3 | 98 (159.1) → 95 (149.0); 17.5 → 16.2; 5.5 → 5.1 |
| `indipanel` | 150.9 → 151.1 | 441 (668.4) → 441 (679.4) | 441 (668.4) → 441 (679.4); 130.7 → 132.2; 33.2 → 33.3 | 97 (157.8) → 92 (142.2); 20.2 → 18.6; 8.0 → 7.7 |
| `inspector` | 170.6 → 171.1 | 441 (668.4) → 441 (679.4) | 441 (668.4) → 441 (679.4); 92.5 → 93.4; 31.9 → 31.7 | 423 (621.6) → 418 (607.7); 78.6 → 77.6; 26.1 → 25.7 |
| `meteo` | 145.9 → 146.5 | 441 (668.4) → 441 (679.4) | 441 (668.4) → 441 (679.4); 129.3 → 131.5; 31.9 → 32.1 | 97 (158.0) → 92 (142.3); 16.6 → 15.4; 5.0 → 4.5 |
| `monitor` | 145.4 → 145.5 | 441 (668.4) → 441 (679.4) | 441 (668.4) → 441 (679.4); 129.5 → 130.9; 31.9 → 32.1 | 97 (158.0) → 92 (142.3); 15.8 → 14.0; 4.0 → 3.6 |
| `navigator` | 146.0 → 147.0 | 441 (668.4) → 441 (679.4) | 441 (668.4) → 441 (679.4); 128.8 → 129.6; 32.2 → 32.2 | 97 (157.7) → 97 (156.5); 17.1 → 17.3; 5.1 → 5.2 |
| `parkmanager` | 146.3 → 145.2 | 441 (668.4) → 441 (679.4) | 441 (668.4) → 441 (679.4); 129.4 → 130.2; 32.1 → 32.1 | 97 (157.8) → 92 (142.1); 16.8 → 15.0; 4.9 → 4.6 |
| `planner` | 146.4 → 146.1 | 441 (668.4) → 441 (679.4) | 441 (668.4) → 441 (679.4); 129.6 → 130.6; 32.1 → 32.1 | 97 (158.2) → 92 (142.5); 16.9 → 15.5; 5.0 → 4.6 |
| `polar` | 146.2 → 146.3 | 441 (668.4) → 441 (679.4) | 441 (668.4) → 441 (679.4); 129.0 → 129.2; 32.1 → 32.2 | 98 (158.3) → 98 (158.3); 17.2 → 17.1; 5.1 → 5.0 |
| `sequencer` | 147.0 → 147.5 | 441 (668.4) → 441 (679.4) | 441 (668.4) → 441 (679.4); 129.1 → 131.3; 32.3 → 32.3 | 98 (159.4) → 93 (145.5); 18.0 → 16.2; 5.6 → 5.2 |
| `stacker` | 171.5 → 171.9 | 441 (668.4) → 441 (679.4) | 441 (668.4) → 441 (679.4); 92.9 → 94.3; 31.7 → 31.7 | 423 (624.5) → 418 (610.6); 78.5 → 77.6; 25.8 → 25.4 |
| `all` | **309.2 → 305.0** | 441 (668.4) → 441 (679.4) | 441 (668.4) → 441 (679.4); 69.1 → 69.4; 40.6 → 40.7 | each worker below |
| `all`, Allsky's worker | | | | 97 (158.3) → 92 (142.6); 7.4 → 6.8; 5.2 → 4.8 |
| `all`, BlindPec's worker | | | | 424 (621.8) → 421 (609.8); 49.1 → 48.8; 26.1 → 25.8 |
| `all`, Dummy's worker | | | | 97 (157.8) → 97 (157.8); 7.7 → 8.1; 5.6 → 5.6 |
| `all`, IndiPanel's worker | | | | 97 (157.8) → 92 (142.2); 11.3 → 10.9; 9.0 → 8.7 |
| `all`, Meteo's worker | | | | 97 (158.0) → 92 (142.3); 7.0 → 6.4; 5.0 → 4.6 |
| `all`, Stacker's worker | | | | 423 (624.5) → 418 (610.6); 48.3 → 48.0; 25.8 → 25.5 |
| `all`, d1-Focus's worker | | | | 106 (213.5) → 103 (202.9); 9.8 → 9.5; 6.6 → 6.3 |
| `all`, d1-Guider's worker | | | | 98 (159.1) → 95 (149.0); 7.6 → 7.2; 5.5 → 5.1 |
| `all`, d1-Inspector's worker | | | | 423 (621.6) → 418 (607.7); 49.1 → 48.3; 26.1 → 25.5 |
| `all`, d1-Monitor's worker | | | | 97 (158.0) → 92 (142.3); 6.1 → 5.6; 4.1 → 3.7 |
| `all`, d1-Navigator's worker | | | | 97 (157.7) → 97 (156.5); 7.2 → 7.6; 5.2 → 5.2 |
| `all`, d1-Parkmanager's worker | | | | 97 (157.8) → 92 (142.1); 7.1 → 6.5; 5.0 → 4.6 |
| `all`, d1-Planner's worker | | | | 97 (158.2) → 92 (142.5); 7.1 → 6.6; 5.1 → 4.7 |
| `all`, d1-Polar's worker | | | | 98 (158.3) → 98 (158.3); 7.1 → 7.6; 5.1 → 5.1 |
| `all`, d1-Sequencer's worker | | | | 98 (159.4) → 93 (145.5); 8.0 → 7.5; 5.6 → 5.2 |

What it says:

- **The worker of a module that does not resolve** loses StellarSolver, wcslib and Qt Widgets, and gsl
  unless it calls it: 5 libraries and 13.8 to 15.7 MB on disk for the modules that call no gsl, 3 and
  10.1 to 12.0 MB for focus, the guider and BlindPEC, as the bench builds and as the package links
  alike; its PSS alone 1.3 to 1.7 MB less as the bench builds (0.8 to 2.3 as the package links), its
  anonymous memory 0.2 to 0.4 MB less (the relocations of the libraries gone). The workers of the
  navigator, polar and dummy do not move.
- **The sums move little where ostserver keeps the solver**: with one module, OST's processes take
  within 1 MB of what they took before the lot, as the bench builds, because ostserver, which loads
  every module installed at its start, still maps StellarSolver, now alone, and its PSS rises by what
  the worker no longer shares (ostserver 1.2 to 2.0 MB more with one module that does not resolve).
  With the fifteen, the workers' sum falls: 149.6 MB instead of 158.2 as the bench builds, 305.0
  instead of 309.2 as the package links (where the three modules that link every OpenCV module
  dominate, L11's README).
- **`bare`**: ostserver with no module installed, the GlobalDatastore alone, maps 92 libraries
  (140.0 MB) instead of 97 (155.7), 93 instead of 98 as the package links, its PSS 33.8 MB instead of
  35.9 (33.3 instead of 36.0 as the package links): L13.4's measure.
- **On disk, ostserver with every module installed maps 11.0 MB more** (282.6 against 271.6 MB, as many
  libraries): the modules' own libraries, which now carry what they link statically — the extractor
  and SEP in five of them, the solver in polar's and dummy's —, where StellarSolver was shared; the
  share of each file was not read.
- The PSS of a process alone moves between runs on the shared runner (L11's README): the sums compare,
  within a run.

**M7, a pose of the inspector** (the same run, as the bench builds), ms of CPU per pose net of idle:

| | The inspector, a client | The inspector, no client | The stacker playing, a client | The stacker playing, no client |
|---|---|---|---|---|
| `worker:Inspector`, before / after | 113 / 78 | 107 / 73 | 105 / 77 | 99 / 75 |
| `worker:Stacker`, before / after | — | — | 94 / 67 | 78 / 62 |
| ostserver, before / after | 8 / 3 | 6 / 5 | 6 / 9 | 6 / 6 |
| `indi_simulator_ccd`, before / after | 38 / 26 | 35 / 24 | 35 / 25 | 32 / 23 |

**The lot does not make a pose cheaper, as measured**: the CCD simulator, which the lot does not touch,
fell by the same third as the inspector's and the stacker's workers between the two builds (the runner's
load moved between them; M7 compares conditions measured in one run, the bench's README). The extraction
is the same code, compiled the same way (Release), on the same simulator's frames; a gain of the
extraction's own CPU was not expected, and none is shown apart from the noise.

## What L11 handed over

L11 wrote two changes and left them out of its series: they moved nothing as long as StellarSolver,
which links both publicly, came into every process through the base (L11's README, « What is not in
the series », which says « It moves with L13 »). Both are in this lot, and both move now:

| L11's change | Here | What it moves, measured |
|---|---|---|
| gsl, the PHD2 log analysis out of the base for the guider and BlindPEC | L13.6, focus linking gsl itself (`src/modules/focus/focus.cpp:8-10`, `polynomialfit.cpp`) | as the bench builds, gsl leaves every worker but focus's, the guider's and the navigator's (trial run 4023), and as the package links, from every worker of a module that does not call it, and from ostserver with no module installed (trial run 4032) |
| Qt Widgets, out of every OST target's link list | L13.7 | as the package links, Qt Widgets leaves every process but those of the modules that resolve, and ostserver when one is installed (`NEEDED` of every `libost*.so` but the navigator's, polar's and dummy's, trial run 4032); as the bench builds, `--as-needed` had already dropped it once StellarSolver left (`links.linked`, trial run 4023) |

L11's README is not changed: its patches are in the series as they were, and its sentence stays true;
this README is where it is settled.

## What is not in the series

**L13.3, the resolver's interface and the solver chosen by the configuration**, is the architect's
decision (#479): the form of that interface depends on the human's decision 2
(`plans/decisions-ligne-et-langage.md` § 2, still a draft) — tetra3 in C++ in OST, or out of its
process —, and laying the interface now would take that decision in the human's place. The navigator and
polar solve in `ostsolverhost` with StellarSolver, as the base does, and dummy with its own `Solver`. Nor are
the path of the index files as a property and tetra3 in this lot.

**StellarSolver's own links** (`libs/stellarsolver/CMakeLists.txt`, its `PUBLIC … Qt::Widgets`, gsl,
wcslib) are not this lot's: `ostsolverhost`, and dummy's worker, map Qt Widgets and gsl through it.

**StarExtractor and the target `sep`** (L13.2) stay: no module calls StarExtractor any more (the stacker calls SEP
itself since L23.1), and the part `stars` compares it with StellarSolver, the guard of L13.5.

**ostserver no longer maps StellarSolver when a module that resolves is installed**: on `e2f899ba` it loaded every
module installed at its start to read its description; since L5.4 the probe runs in a process of its own, and with
L13.8 no library ostserver loads links StellarSolver.

## The CI run

On `e2f899ba`, CI run 4049, on the commit `3e2fb93` of #479 (the lot, its parts of the bench, the trials removed):
every `CI / *` job green — `ost-bench`, the proof of the series, the build, the tests beside the run
(`stars_compare` built with them) and every part of the bench, `links` and `stars` among them, the
masters, the stacker and `poses` included, as `expectations.json` says; and `test`, `stardb`,
`corpus`, `pi-camera`, `shc`.

On `2579a243`, with L13.8 (#615): CI run 5968, on this branch's commit `83b2d98` (the lot, its parts of the bench, the
trials removed): `ost-bench` green — the proof of the series, the build, the tests beside the run
(`solver_parameters_test` among them) and every part the job plays as `expectations.json` says —, and `test`,
`stardb`, `corpus` and `pi-camera`; `shc` red before its first step of its own, Ubuntu's archive answering 503 to
the job's `apt-get update` (« Unable to locate package nodejs »), nothing of this branch's played. The commits
after it change this README only: CI run 5978, on `4410b8a`, all six `CI / *` jobs green.

After the review of PR #616, the patches after L13.8 regenerated on the stack and the proof's case (e) (`87ccb10`, the
series' tree the same, blob for blob): CI run 5981, `ost-bench` red on one drop's start alone, « OST on `bench` did
not reach its nominal state (drop-indiserver): Telescope Simulator not connected; no position of the navigator's
mount », the intermittent start the bench has had since #613 (runs 5940 and 5950, the bench's README), every other
part and the five other jobs green; played again on the commit that follows it. CI run 5984, on `f59b1a2` (this README
alone more): `ost-bench` red on another start alone, the part `stars`'s, « on `stars`, not connected: ['GPS
Simulator'] » (a simulator that d1's configuration starts not connected within the bench's wait), the drops and every
other part green this time, and the five other jobs green; played again on the commit that follows it. CI run 5991, on
`1dcee0a` (this README alone more): `ost-bench` red on two other starts alone, « on `park`, not connected: ['GPS
Simulator'] » and « on `poses`, not connected: ['Dome Simulator'] », the stars and the drops green this time, the five
other jobs green. In the three runs, OST's tree is the one CI run 5978 played green, blob for blob; each red is a
simulator of d1's not connected within the 90 s of `start_masters()`, a part's start, never the same one twice. CI
run 5994, on `c7b33df` (this README alone more): `ost-bench` red on the drop of indiserver alone, the mount not
connected again after indiserver's restart (`mount_connected` false at the second remedy), every other part green,
the five other jobs green. Those starts' cause, a driver of the configuration that ostserver could not start through indiserver's FIFO,
and its fix, L4.7 (#617): [L4's README](../04-systemd/README.md#the-starts-that-lost-a-driver-the-fifo-held-open-l47).
