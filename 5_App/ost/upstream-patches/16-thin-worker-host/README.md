# L16 — the thin host

**Date** : 2026-11-05
**Dernière révision** : 2026-11-23
**Statut** : actif — le lot L16 de la série d'OST : le worker d'un module tourne dans `ost-worker`, un exécutable à lui, et neuf modules sur quinze sous `QCoreApplication` ; deux patchs ; le gain mesuré est mince (M6, essai 4283)
**Référencé par** : `5_App/ost/README.md`, `5_App/ost/upstream-patches/index.txt`

**Its base**: `2579a243`, OST's `main` of 2026-11-22, since #613 ([the move](../../README.md#the-move-to-2579a243)). On `2579a243`: **L16.1, conflict resolved** (`CMakeLists.txt`'s `OST_RUNTIME_TARGETS`, `debian/ostserver.install`, `debian/ostserver-complete.install`: `ostsolverhost`, `5300ebf9`, kept beside `ost-worker`); `IndiModule` starts `ostsolverhost` beside its executable (`applicationDirPath()`, `indimodule.cpp:1855`), the host's directory, where both are installed. **L16.2, extended**: the module the base added, dofassistant (`71099784`), draws nothing (its frames saved as FITS and JPEG, no painter): it joins the modules hosted under `QCoreApplication`.

**From #545 to #612**, its base was `e2f899ba`, OST's `main` of 2026-11-11 ([that move](../../README.md#the-move-to-e2f899ba)); the lot was written and measured on `869b8783`, and its measures below say so. On `e2f899ba`: L16.2 applies without change. **L16.1, conflict resolved** (`CMakeLists.txt`): among ostserver's sources, the base's `IndiBusClient` (`13d54d53`) stays; the worker's leave for `ost-worker`, as before.

**At stake**: a module's worker was ostserver started again (`src/controller.cpp`,
`QCoreApplication::applicationFilePath()`), so it was linked like the controller: Qt WebSockets, Qt Xml,
avahi, the controller's compiled resources, and a `QGuiApplication` constructed before the fork in its
`main()`. On the Pi Zero 2 W, 512 MB, every worker paid for what only the controller calls (the plan of
the atomisation, § 8, point 5; the synthesis, A4, § 5 « L16 »).

## What changes for the user

- **`ost-worker`, installed beside `ostserver`**, is what runs each module. Nothing to set: the
  controller starts it from its own directory, with the arguments L7 gives a worker. `ps` shows
  `ost-worker --module-worker-name=<module> …` where it showed `ostserver --module-worker-name=…`.
- **A package or an installation without it loads no module, and says so**: each module asked for logs
  the path looked for, and no process starts in its place, ostserver least of all:

      [ERROR] [CT] Module Navigator not loaded: no executable worker host at /usr/bin/ost-worker

- **`ostserver --module-worker-…` no longer exists**: the worker mode is gone from `src/ost.cpp`, and
  ostserver refuses those options as unknown.
- **What it saves is small, and said as it is**: each worker maps 4 or 5 libraries fewer of about 90,
  0.5 to 0.7 MB on disk; its PSS falls by 0.3 to 0.5 MB under `QGuiApplication` and by 0.8 to 1.6 MB under
  `QCoreApplication`, but **ostserver's rises by up to 1.2 MB**, the pages it no longer shares with its
  worker counting for it alone. OST's processes together: **−0.8 to +0.4 MB with one module, −0.8 MB
  with the fifteen** (150.2 → 149.4 MB) as the bench builds; −0.9 to +1.0 MB and −2.7 MB (258.2 → 255.5 MB)
  as the Debian package links. A worker's anonymous memory, its own: −0.2 to +0.1 MB. See
  [what it says](#what-the-measure-says).

## The patches

| Patch | File | Subject | Depends on |
|---|---|---|---|
| L16.1 | `01-worker-host.patch` | cmake: run each module's worker in a host of its own | L7.8 (the worker and its proxy, as L7 leaves them) |
| L16.2 | `02-core-application.patch` | worker: host a module that draws nothing under QCoreApplication | L16.1 |

The identifiers are the synthesis's (A4, § 5, L16). The lot sits on top of L7, Gehelem's branch 234,
which upstream has not merged, and can be proposed or withdrawn apart from it and from the lots between:
nothing after it needs it, and its only declared brick is L7.8. It applies stacked, and alone on the
closure of its dependencies (`series.py prove`).

**L16.2 is no longer tied to L4.** The synthesis linked it to T9, which puts the controller under
`QCoreApplication`; L4 is not in the plan's queue (§ 8), and L16 touches the workers' host alone. **The
controller under `QGuiApplication` is intended here**: it is L4's matter, and what ostserver links is
out of this lot too.

## The application of each module's host

The host constructs a `QCoreApplication` only for a library it lists (`needsNoGuiApplication()`,
`src/ostworker.cpp`); any other keeps `QGuiApplication`, a module outside OST's tree among them. **What
requires one**: without a `QGuiApplication`, Qt's font database aborts the process at the first text
drawn, the proof [below](#the-proof-that-it-must-keep-it). `QImage`, its conversions and its JPEG plugin
need none. What was read: each module's own code, what it links (`libostbasemodule`, `libostindimodule`,
and `libs/fileio.*`, `libs/stretch.*`, `libs/solver.*`, `libs/starextractor.*`, which paint nothing: no
`QPainter`, no `QFont`, only `QImage`), and StellarSolver's library. Line numbers: the tree with the
series applied.

| Module | Host | Why | Played under this host |
|---|---|---|---|
| allsky | `QGuiApplication` | draws text on its frame: `QFont`, `QPainter::drawText()`, `allsky.cpp:466-498` | the parts `allsky`, `poses`; no part judges this drawing |
| BlindPEC | `QGuiApplication`, **in doubt** | paints on a `QImage`, lines without text (`blindpec.cpp:1313`): no text is drawn, but nothing here establishes that this painting is safe without one, and the job does not build it | M6's load |
| dummy | `QCoreApplication` | no painter, no font: a `QImage` saved as JPEG (`dummy.cpp:451`) | M6's load |
| focus | `QGuiApplication` | draws text on its tilt maps: `focus.cpp:855-859`, `:917-928`, `:1013-1016`, `:1113-1116` | the parts `masters`, `preview` |
| guider | `QGuiApplication`, **in doubt** | paints ellipses on a `QImage`, without text (`guider.cpp:1767`): the same doubt as BlindPEC | the parts `masters`, `seqdelays` |
| INDI panel | `QCoreApplication` | no painter, no font: `QImage`s saved as JPEG (`indipanel.cpp:184`, `:296`) | M6's load |
| inspector | `QGuiApplication` | draws text on its HFR map: `QFont`, `QPainter::drawText()`, `inspector.cpp:741-746` | the part `workerhost`, [red without it](#the-proof-that-it-must-keep-it) |
| meteo | `QCoreApplication` | draws nothing, holds no image | M6's load |
| monitor | `QCoreApplication` | draws nothing, holds no image | the parts `clients`, `relay` |
| navigator | `QCoreApplication` | `<QPainter>` included, no painter (`navigator.cpp:2`); a `QImage` saved as JPEG (`:247`). StellarSolver includes `<QApplication>` and calls nothing of it (`stellarsolver.cpp:8`), and its `QMessageBox::critical()`s, on a file its external extractor cannot write (`externalextractorsolver.cpp:450`, `:478`, `:1064`), need a `QApplication`, which neither application is | the parts `nominal`, `preview` (its JPEG written), `navfail`, `logs` |
| parkmanager | `QCoreApplication` | `<QPainter>` included, no painter (`parkmanager.cpp:2`), no image | the part `park` |
| planner | `QCoreApplication` | draws nothing, holds no image | the parts `masters`, `plandelays` |
| polar | `QGuiApplication` | draws text on its overlay: `QFont`, `QPainter::drawText()`, `polar.cpp:770-780` | M6's load |
| sequencer | `QCoreApplication` | `<QPainter>` included, no painter (`sequencer.cpp:2`); a `QImage` saved as JPEG (`:839`) | the parts `masters`, `seqdelays` |
| stacker | `QCoreApplication` | no painter, no font: its stack's `QImage` saved as JPEG (`stacker.cpp:514`) | the part `stacker` |

The part `links` reads which application each worker built, from outside: Qt's platform plugin
(`libqoffscreen.so`) is mapped only under a `QGuiApplication`. M6 reads the same for the five modules the
job does not build ([below](#m6-before-and-after-the-lot): BlindPEC and polar map it; dummy, the INDI
panel and meteo do not).

### The proof that it must keep it

The inspector put under `QCoreApplication` (its name added to the list), in the host as delivered; the
part `workerhost`, its shot on the bench's field:

    workerhost: [CRITICAL] [CT] Module d1-Inspector crashed (isolated worker process, exit code 6) - removed, every other module and every client connection kept running
    workerhost: the inspector draws its text in its host: {'map_written': False, 'worker_alive': False, 'crashed': True}; JPEGs written ['d1-Inspector.jpeg', 'd1-Inspectorcollim.jpeg']
    == FAILED, against expectations.json:
      workerhost: draws is {'map_written': False, 'worker_alive': False, 'crashed': True}, expectations.json says {'map_written': True, 'worker_alive': True, 'crashed': False}

and, the worker's standard error forwarded by that trial to read why it dies (it goes nowhere otherwise,
[below](#what-is-not-in-the-series)):

    QFontDatabase: Must construct a QGuiApplication before accessing QFontDatabase

Trial runs 4283 (job `red`) and 4297. With the host as delivered, the same shot writes its five JPEGs and
the worker lives: `{'map_written': True, 'worker_alive': True, 'crashed': False}`.

## Zones touched, and the risk

| Patch | Where | Risk |
|---|---|---|
| L16.1 | `src/ostworker.cpp` (new: the host's `main()`), `CMakeLists.txt` (the target `ost-worker`, before the INDI panel's banner; `moduleworker.*` out of ostserver's sources; `OST_RUNTIME_TARGETS`), `src/ost.cpp` (the worker mode out), `src/controller.cpp` (`Controller::loadModule()`), `src/controller.h`, `src/moduleworker.h` (comments), `debian/ostserver.install`, `debian/ostserver-complete.install` | a build that names its targets (`--target ostserver`) must name `ost-worker` too: `bench.sh` does; `cmake --build` alone builds it. The host is looked for in ostserver's directory only: a package that puts it elsewhere loads no module, and says so. **The controller's resources**: a worker never reads them, but only because `DBManager::dbInit()` creates the database when it is absent and the controller's own `dbInit()` has run before it starts any worker (`src/controller.cpp`): a database deleted under a running OST, then a module loaded, would have the worker create an empty one where ostserver's copy of the SQL filled it before |
| L16.2 | `src/ostworker.cpp` | a module of the list that comes to draw text aborts at its first text: the list is to be read again when a module of it does. A library outside the list keeps `QGuiApplication`: an error costs memory, not a crash. Under `QCoreApplication`, `QT_QPA_PLATFORM` no longer matters to that worker |

`--no-as-needed` stays in `debian/rules`: the package wants it, the modules being loaded by `dlopen`; it is
one of the two modes measured. The protocol between the controller and a worker does not move: the same
arguments, the same socket, the same messages.

## Active by default, or on option

By default, nothing to set: no option, no setting. The ticket left it free; a single host choosing its
application by module is the least to install and to keep in step.

## Validation

Trial runs 4280, 4283 and 4297 (`trial-491-host.yml`, its scripts `trial-491/variants.sh`, `mutate.py`,
`summary.py`, in this branch's commit `bf5cf9a`, removed from the tree since), OST `869b8783` and the
series with L16, the job's image. Two link modes: **as the bench builds** (Ubuntu's `--as-needed`), and
**as the Debian package links** (`debian/rules`, `-Wl,--no-as-needed`).

**The host's links** (criterion 1), `readelf -d`, run 4283:

| | `NEEDED` of `ost-worker` |
|---|---|
| As the bench builds | `libostbasemodule.so libQt6Gui.so.6 libQt6Network.so.6 libindiclient.so.2 libQt6Core.so.6 libstdc++.so.6 libgcc_s.so.1 libc.so.6` |
| As the package links | the same and `libGLX.so.0 libOpenGL.so.0 libQt6Concurrent.so.6 libQt6Sql.so.6 libcfitsio.so.10 libnova-0.16.so.0 libz.so.1 libm.so.6`, which `libostbasemodule`'s public link list gives it |

Neither Qt WebSockets, nor Qt Xml, nor avahi, nor a module's library; `libostindimodule` is not needed
either. None of the controller's resources in its symbols, the three in ostserver's.

**The part `workerhost` is green in both modes, and red on each case**, each played and each failing on the
line named (job `red`, trial run 4283; `r-*` as the bench builds, `rp-*` as the package links):

| Put back, or broken | Mode | The part fails on |
|---|---|---|
| Qt WebSockets, Qt Xml, avahi's client on the host's link line | bench | `linked_forbidden`: the link line, which `--as-needed` hides from `NEEDED` |
| the same three | package | `needed_forbidden` and `linked_forbidden` |
| `ostfocus` on its link line | bench | `linked_forbidden`, the same |
| `src/resources.qrc` in its sources | bench | `resources` |
| the inspector under `QCoreApplication` | bench | `draws` ([above](#the-proof-that-it-must-keep-it)) |
| the check of the host's presence removed from `loadModule()` | bench | `absent`: no line in the log |
| the series without L16 | bench | `executables` (`ostserver`), `absent` (the three modules started: **the fall-back the ticket forbids**), `nominal.libraries`, `links.libraries`, `links.linked` |
| L16.1 without L16.2 | bench | `links.libraries`: the platform plugin in every worker |

In those last two, ostserver's list in `links.libraries` also differs by `libopencv_video`: the trial
builds BlindPEC, which the job does not, and ostserver loads every module installed.

**A host removed** (criterion 6), the part `workerhost`, every run: ostserver's binary alone in a directory,
on `bench` (the navigator and the inspector), and the monitor asked for by `ML`: the dump holds
`GlobalDatastore` alone, one ostserver, no worker, and the three lines:

    [ERROR] [CT] Module Navigator not loaded: no executable worker host at /tmp/ost-bench/runs/workerhost-absent-bin/ost-worker
    [ERROR] [CT] Module Inspector not loaded: no executable worker host at /tmp/ost-bench/runs/workerhost-absent-bin/ost-worker
    [ERROR] [CT] Module Monitor not loaded: no executable worker host at /tmp/ost-bench/runs/workerhost-absent-bin/ost-worker

**The package installs it** (criterion 5), trial run 4280: `cmake --build`, then
`DESTDIR=<throwaway> cmake --install <build> --component <c>` for `Runtime` and `Complete`:

    -- Installing: /tmp/dest-Runtime/usr/bin/ostserver
    -- Installing: /tmp/dest-Runtime/usr/bin/ost-worker
    -- Installing: /tmp/dest-Complete/usr/bin/ostserver
    -- Installing: /tmp/dest-Complete/usr/bin/ost-worker

and `usr/bin/ost-worker` beside `usr/bin/ostserver` in `debian/ostserver.install` and
`debian/ostserver-complete.install`. `arch/PKGBUILD` and the RPM install the same components: they follow.
The `.deb` itself was not built.

**What a worker does does not change** (criterion 2): the job's every part as `expectations.json` says
([the CI run](#the-ci-run)). The expectations the lot moves, with their reason: `nominal.libraries` and
`links.libraries` (no worker maps avahi's client, and the three new watched libraries are read: Qt
WebSockets and Qt Xml in ostserver alone, the platform plugin under `QGuiApplication` alone),
`links.linked` (`ost-worker`'s line, naming none; ostserver's naming the three), and the new part
`workerhost`. The bench's own changes follow the host: its name among the processes it counts and kills,
the part `park`'s faster clock (`FAKETIME_ONLY_CMDS`) given to it too, `bare_bin()` copying it.

## M6, before and after the lot

Job `measures` of trial run 4283, 01:31 to 02:39, no other run of this project beside it (it `needs` the
job `red`: PSS divides a page between all who map it). The same command before and after, each configuration 3 times
from nothing, medians: `core`, `bare`, each of the fifteen modules, `all`. **Before → after** in every
table; kB of PSS and anonymous memory, as M6 reads them (the bench's README,
« M6, OST's footprint per configuration »).

**« The four »**, what no worker maps any more, in every module and both modes: `libQt6WebSockets.so.6`,
`libQt6Xml.so.6`, `libavahi-client.so.3`, `libavahi-common.so.3`. **« The plugin »**, what a worker under
`QCoreApplication` does not map either: `libqoffscreen.so`. Nothing is mapped that was not. Every other
library stays, Qt Gui among them: `libostbasemodule` links it for `QImage`.

### As the bench builds

Each module alone (« Gui », « Core »: the application its host constructs):

| Module | Its host | The worker's libraries | their size on disk, MB | its PSS, kB | its anonymous, kB | ostserver's PSS, kB | OST's processes, PSS, kB |
|---|---|---|---|---|---|---|---|
| allsky | Gui | 91 → 87 | 142.7 → 142.2 | 15 979 → 15 529 | 4 792 → 4 720 | 42 507 → 42 909 | 58 512 → 58 523 |
| blindpec | Gui | 107 → 103 | 213.1 → 212.5 | 21 747 → 21 482 | 6 672 → 6 600 | 38 953 → 39 387 | 60 675 → 60 907 |
| dummy | Core | 96 → 91 | 157.8 → 157.2 | 17 639 → 16 300 | 5 608 → 5 484 | 41 465 → 42 312 | 59 104 → 58 612 |
| focus | Gui | 101 → 97 | 202.6 → 202.1 | 20 057 → 19 540 | 6 056 → 6 136 | 40 427 → 40 500 | 60 321 → 60 011 |
| guider | Gui | 94 → 90 | 149.0 → 148.5 | 16 178 → 15 866 | 5 060 → 5 060 | 42 576 → 43 229 | 58 830 → 59 095 |
| indipanel | Core | 91 → 86 | 142.2 → 141.6 | 18 853 → 17 636 | 7 668 → 7 492 | 43 767 → 44 427 | 62 530 → 62 063 |
| inspector | Gui | 98 → 94 | 198.6 → 198.0 | 19 318 → 18 889 | 6 140 → 5 968 | 40 612 → 40 751 | 59 930 → 59 567 |
| meteo | Core | 91 → 86 | 142.4 → 141.7 | 15 229 → 13 957 | 4 544 → 4 456 | 42 564 → 43 744 | 57 919 → 57 823 |
| monitor | Core | 91 → 86 | 142.4 → 141.7 | 14 481 → 13 018 | 3 628 → 3 520 | 42 583 → 43 575 | 57 064 → 56 563 |
| navigator | Core | 96 → 91 | 156.5 → 155.9 | 16 698 → 15 867 | 4 944 → 5 072 | 41 263 → 42 275 | 57 922 → 58 356 |
| parkmanager | Core | 91 → 86 | 142.1 → 141.5 | 15 489 → 14 117 | 4 536 → 4 468 | 42 283 → 43 479 | 57 862 → 57 631 |
| planner | Core | 91 → 86 | 142.6 → 141.9 | 15 337 → 14 058 | 4 520 → 4 472 | 42 329 → 43 256 | 57 804 → 57 393 |
| polar | Gui | 97 → 93 | 158.3 → 157.8 | 17 291 → 16 810 | 4 936 → 4 868 | 41 432 → 41 819 | 58 783 → 58 514 |
| sequencer | Core | 92 → 87 | 145.6 → 144.9 | 16 614 → 15 010 | 5 196 → 5 064 | 42 639 → 43 373 | 59 253 → 58 452 |
| stacker | Core | 101 → 96 | 205.0 → 204.4 | 19 835 → 18 351 | 6 076 → 5 976 | 40 114 → 41 263 | 60 045 → 59 595 |

`all`, each process:

| Process | Libraries | their size on disk, MB | PSS, kB | anonymous, kB | No longer maps |
|---|---|---|---|---|---|
| `ostserver` | 127 → 127 | 282.7 → 282.7 | 31 980 → 33 403 | 20 936 → 21 136 | — |
| `worker:Allsky` | 91 → 87 | 142.7 → 142.2 | 6 814 → 6 899 | 4 808 → 4 728 | the four |
| `worker:BlindPec` | 107 → 103 | 213.1 → 212.5 | 11 489 → 11 294 | 6 680 → 6 584 | the four |
| `worker:Dummy` | 96 → 91 | 157.8 → 157.2 | 8 060 → 7 745 | 5 564 → 5 464 | the four, the plugin |
| `worker:IndiPanel` | 91 → 86 | 142.2 → 141.6 | 9 880 → 9 567 | 7 644 → 7 516 | the four, the plugin |
| `worker:Meteo` | 91 → 86 | 142.4 → 141.7 | 6 469 → 5 975 | 4 544 → 4 308 | the four, the plugin |
| `worker:Stacker` | 101 → 96 | 205.0 → 204.4 | 9 385 → 8 981 | 6 084 → 5 824 | the four, the plugin |
| `worker:d1-Focus` | 101 → 97 | 202.6 → 202.1 | 9 275 → 9 486 | 6 048 → 6 036 | the four |
| `worker:d1-Guider` | 94 → 90 | 149.0 → 148.5 | 7 073 → 7 016 | 4 944 → 4 920 | the four |
| `worker:d1-Inspector` | 98 → 94 | 198.6 → 198.0 | 9 125 → 9 026 | 6 168 → 5 952 | the four |
| `worker:d1-Monitor` | 91 → 86 | 142.4 → 141.7 | 5 560 → 5 355 | 3 708 → 3 720 | the four, the plugin |
| `worker:d1-Navigator` | 96 → 91 | 156.5 → 155.9 | 7 815 → 7 312 | 5 148 → 4 996 | the four, the plugin |
| `worker:d1-Parkmanager` | 91 → 86 | 142.1 → 141.5 | 6 463 → 5 956 | 4 572 → 4 264 | the four, the plugin |
| `worker:d1-Planner` | 91 → 86 | 142.6 → 141.9 | 6 418 → 6 254 | 4 544 → 4 584 | the four, the plugin |
| `worker:d1-Polar` | 97 → 93 | 158.3 → 157.8 | 7 690 → 7 519 | 5 040 → 4 736 | the four |
| `worker:d1-Sequencer` | 92 → 87 | 145.6 → 144.9 | 7 394 → 7 085 | 5 260 → 5 088 | the four, the plugin |
| OST's processes | 127 → 127 (each library once) | 282.7 → 282.7 | 150 162 → 149 360 | | |
| every process, INDI's too | | | 185 948 → 184 817 | | |

`core` (ostserver alone, the modules installed): 127 libraries before and after, PSS 50 814 → 50 732,
anonymous 12 668 → 12 640. `bare`: 92 libraries, PSS 34 008 → 33 914, anonymous 9 832 → 9 888. On disk,
`ostserver` 14.4 → 13.3 MB, `ost-worker` 3.0 MB: 1.9 MB more in all, not stripped.

### As the Debian package links

| Module | Its host | The worker's libraries | their size on disk, MB | its PSS, kB | its anonymous, kB | ostserver's PSS, kB | OST's processes, PSS, kB |
|---|---|---|---|---|---|---|---|
| allsky | Gui | 92 → 88 | 142.7 → 142.2 | 15 388 → 15 231 | 4 788 → 4 708 | 128 407 → 129 396 | 143 783 → 144 771 |
| blindpec | Gui | 108 → 104 | 213.1 → 212.6 | 21 722 → 21 346 | 6 648 → 6 616 | 125 396 → 125 668 | 147 720 → 146 859 |
| dummy | Core | 97 → 92 | 157.8 → 157.2 | 17 789 → 16 420 | 5 584 → 5 492 | 127 556 → 129 345 | 145 708 → 145 777 |
| focus | Gui | 103 → 99 | 203.0 → 202.5 | 20 017 → 19 619 | 6 220 → 6 156 | 126 811 → 127 009 | 146 849 → 146 552 |
| guider | Gui | 95 → 91 | 149.0 → 148.5 | 16 539 → 15 730 | 5 136 → 5 072 | 128 615 → 129 378 | 145 171 → 144 888 |
| indipanel | Core | 92 → 87 | 142.2 → 141.6 | 19 100 → 17 599 | 7 684 → 7 568 | 130 038 → 131 445 | 149 342 → 149 044 |
| inspector | Gui | 99 → 95 | 198.6 → 198.1 | 19 508 → 18 782 | 6 160 → 5 972 | 126 903 → 127 370 | 146 411 → 146 270 |
| meteo | Core | 92 → 87 | 142.4 → 141.7 | 15 100 → 14 170 | 4 604 → 4 500 | 128 753 → 129 708 | 144 109 → 143 878 |
| monitor | Core | 92 → 87 | 142.4 → 141.8 | 14 276 → 13 042 | 3 640 → 3 532 | 128 804 → 129 417 | 143 058 → 142 459 |
| navigator | Core | 97 → 92 | 156.6 → 155.9 | 17 324 → 15 798 | 5 152 → 5 036 | 127 856 → 129 658 | 145 180 → 145 401 |
| parkmanager | Core | 92 → 87 | 142.2 → 141.5 | 15 816 → 13 828 | 4 572 → 4 452 | 128 800 → 130 029 | 144 616 → 143 857 |
| planner | Core | 92 → 87 | 142.6 → 142.0 | 15 629 → 13 864 | 4 604 → 4 472 | 129 131 → 130 024 | 144 689 → 143 785 |
| polar | Gui | 98 → 94 | 158.3 → 157.8 | 17 332 → 16 770 | 5 064 → 4 984 | 127 616 → 127 996 | 144 948 → 144 886 |
| sequencer | Core | 93 → 88 | 145.6 → 145.0 | 16 375 → 15 133 | 5 208 → 5 076 | 128 596 → 129 689 | 145 148 → 144 822 |
| stacker | Core | 418 → 413 | 610.7 → 610.0 | 75 054 → 73 343 | 25 448 → 25 340 | 92 903 → 93 672 | 167 810 → 166 999 |

`all`, each process:

| Process | Libraries | their size on disk, MB | PSS, kB | anonymous, kB | No longer maps |
|---|---|---|---|---|---|
| `ostserver` | 441 → 441 | 679.5 → 679.5 | 86 059 → 86 632 | 40 380 → 39 916 | — |
| `worker:Allsky` | 92 → 88 | 142.7 → 142.2 | 6 666 → 6 813 | 4 600 → 4 532 | the four |
| `worker:BlindPec` | 108 → 104 | 213.1 → 212.6 | 11 014 → 10 825 | 6 700 → 6 492 | the four |
| `worker:Dummy` | 97 → 92 | 157.8 → 157.2 | 8 005 → 7 645 | 5 412 → 5 280 | the four, the plugin |
| `worker:IndiPanel` | 92 → 87 | 142.2 → 141.6 | 9 880 → 9 622 | 7 640 → 7 548 | the four, the plugin |
| `worker:Meteo` | 92 → 87 | 142.4 → 141.7 | 6 437 → 5 997 | 4 600 → 4 292 | the four, the plugin |
| `worker:Stacker` | 418 → 413 | 610.7 → 610.0 | 64 128 → 63 772 | 25 320 → 24 892 | the four, the plugin |
| `worker:d1-Focus` | 103 → 99 | 203.0 → 202.5 | 9 442 → 9 303 | 6 024 → 5 956 | the four |
| `worker:d1-Guider` | 95 → 91 | 149.0 → 148.5 | 7 114 → 7 023 | 5 144 → 4 868 | the four |
| `worker:d1-Inspector` | 99 → 95 | 198.6 → 198.1 | 8 955 → 9 025 | 6 080 → 5 904 | the four |
| `worker:d1-Monitor` | 92 → 87 | 142.4 → 141.8 | 5 735 → 5 270 | 3 856 → 3 624 | the four, the plugin |
| `worker:d1-Navigator` | 97 → 92 | 156.6 → 155.9 | 7 627 → 7 245 | 5 104 → 4 828 | the four, the plugin |
| `worker:d1-Parkmanager` | 92 → 87 | 142.2 → 141.5 | 6 417 → 5 986 | 4 580 → 4 248 | the four, the plugin |
| `worker:d1-Planner` | 92 → 87 | 142.6 → 142.0 | 6 633 → 6 045 | 4 716 → 4 400 | the four, the plugin |
| `worker:d1-Polar` | 98 → 94 | 158.3 → 157.8 | 7 540 → 7 324 | 4 840 → 4 648 | the four |
| `worker:d1-Sequencer` | 93 → 88 | 145.6 → 145.0 | 7 186 → 6 811 | 4 996 → 4 864 | the four, the plugin |
| OST's processes | 441 → 441 (each library once) | 679.5 → 679.5 | 258 174 → 255 462 | | |
| every process, INDI's too | | | 288 376 → 287 191 | | |

`core`: 441 libraries before and after, PSS 138 055 → 137 819, anonymous 31 856 → 31 532. `bare`: 93
libraries, PSS 34 127 → 33 648, anonymous 9 840 → 9 580. The stacker's worker maps 418 → 413 libraries
as the package links: it alone keeps every OpenCV module (`${OpenCV_LIBS}`, L11.6 leaving it).

### What each patch gives

As the bench builds, the worker's PSS (and its anonymous memory), kB; L16.1 alone played between the two
in the same job:

| Module | Before the lot | With L16.1 | With L16.1 and L16.2 |
|---|---|---|---|
| allsky (Gui) | 15 979 (4 792) | 15 292 (4 708) | 15 529 (4 720) |
| blindpec (Gui) | 21 747 (6 672) | 21 974 (6 604) | 21 482 (6 600) |
| dummy (Core) | 17 639 (5 608) | 17 448 (5 536) | 16 300 (5 484) |
| focus (Gui) | 20 057 (6 056) | 19 518 (6 128) | 19 540 (6 136) |
| guider (Gui) | 16 178 (5 060) | 15 926 (5 016) | 15 866 (5 060) |
| indipanel (Core) | 18 853 (7 668) | 18 585 (7 616) | 17 636 (7 492) |
| inspector (Gui) | 19 318 (6 140) | 19 320 (6 144) | 18 889 (5 968) |
| meteo (Core) | 15 229 (4 544) | 15 162 (4 540) | 13 957 (4 456) |
| monitor (Core) | 14 481 (3 628) | 13 885 (3 564) | 13 018 (3 520) |
| navigator (Core) | 16 698 (4 944) | 16 616 (4 868) | 15 867 (5 072) |
| parkmanager (Core) | 15 489 (4 536) | 14 995 (4 504) | 14 117 (4 468) |
| planner (Core) | 15 337 (4 520) | 14 955 (4 532) | 14 058 (4 472) |
| polar (Gui) | 17 291 (4 936) | 16 851 (4 968) | 16 810 (4 868) |
| sequencer (Core) | 16 614 (5 196) | 16 066 (5 120) | 15 010 (5 064) |
| stacker (Core) | 19 835 (6 076) | 19 468 (6 012) | 18 351 (5 976) |
| `all`, OST's processes | 150 162 | 150 264 | 149 360 |

### What the measure says

- **PSS moves from the workers to ostserver.** A worker that stops mapping ostserver's binary and three or
  four of its libraries no longer shares those pages with it; they count for ostserver alone. So a
  worker alone falls by 0.3 to 1.6 MB as the bench builds, ostserver rises by 0.1 to 1.2 MB, and **OST's
  processes together move by −0.8 to +0.4 MB with one module**, as much up as down. **With the fifteen, −0.8
  MB of 150.2** (0.5 %); −2.7 MB of 258.2 (1 %) as the package links.
- **The noise, read in the same job**: L16.2 changes nothing for a module under `QGuiApplication`, and
  between L16.1 and L16.2 such a worker's median moved by −0.5 to +0.2 MB. A difference that small says
  nothing; this trial's summary kept the medians alone, and an earlier M6 spread each process over 0.2 to
  0.8 MB (run 3670).
- **What is really a worker's own, its anonymous memory, barely moves**: −0.2 to +0.1 MB as the bench
  builds, −0.2 to −0.03 MB as the package links.
- **`QCoreApplication` gives more than the host, and it is the only gain above the noise**: as the bench
  builds, L16.1 moves a worker's PSS by −0.7 to +0.2 MB; L16.2 takes 0.7 to 1.2 MB more off each of the nine.
  With the fifteen, L16.1 alone moves OST's processes by +0.1 MB, L16.2 by −0.9 MB. Measured, not diagnosed:
  the platform plugin is the one library L16.2 removes; what else a `QGuiApplication` touches is not
  separated here.
- **What weighs in a worker is not there**: its 86 to 103 libraries, 142 to 212 MB on disk, come from
  `libostbasemodule` and the module's own; the host removes 0.5 to 0.7 MB of it. M6's « splitting OST is a
  matter of what ostserver and `libostbasemodule` link » holds: the thin host alone does not reach it.
  **The figures are the runner's x86-64; the Pi's are the human's to measure.**

The gain is reported as it is: the ticket's criterion is the measure, not a threshold. Beyond memory, a
worker no longer holds the controller's code and resources, and ostserver no longer has a worker mode.

## What is not in the series

- **The controller**: what ostserver links, its `QGuiApplication`: L4's matter, outside this ticket.
- **The guider and BlindPEC under `QCoreApplication`**: they paint shapes on a `QImage`, without text. If
  that is established safe — a reading of Qt's paint engine, or the path played under it —, they join the
  list by one word each, and gain what the nine gained (0.8 to 1.6 MB of a worker's PSS). The guider is the
  worker a Pi runs the longest. Left in doubt, as the ticket asks.
- **A worker's standard channels**: `ModuleProcessProxy` starts it in QProcess's default mode, separate
  channels it never reads, though its comment says they stay attached (L7): what a worker writes to its
  standard error — `ModuleWorker::start()`'s `qCritical()` on a library it cannot load, Qt's fatal messages,
  the font database's above — reaches no log. Found by this lot's proof, measured by it (trial run 4297
  forwards them), left as it is: it is L7's and the protocol's side, outside the ticket's bounds. A crash is
  logged all the same, with its exit code.
- **A worker that fails before registering**: a host that exists and cannot load the module exits, and only
  a registered worker's end is logged as a crash (`ModuleProcessProxy::crashed`): as before the lot, nothing
  says so but the module's absence.
- **`4_Firmware/image/br2-external/package/ostserver/ostserver.mk`**: it builds OST 0.0.16 without the
  series, so without workers.

## The CI run

CI run 4304, on this branch's commit `44dfdfc` (the lot, its part of the bench, the trials removed): every
`CI / *` job green — `ost-bench`, the proof of the series with L16, the build, the tests beside the run and
every part of the bench, `workerhost` included, as `expectations.json` says, 1 690 s of the job's 45
minutes, the bench 1 472 s; and `test`, `stardb`, `corpus`, `pi-camera`, `shc`. The commit after it changes
this README only.
