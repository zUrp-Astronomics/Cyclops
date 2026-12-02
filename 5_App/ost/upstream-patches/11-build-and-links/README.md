# L11 — the build and the links

**Date** : 2026-11-02
**Dernière révision** : 2026-11-23
**Statut** : actif — le lot L11 de la série d'OST : ostserver et chaque worker ne chargent plus les tiers qu'aucun de leurs atomes n'appelle, ni le code d'un outil qu'ils n'utilisent pas (L11.8 à L11.10, #604) ; huit patchs, trois changements de la synthèse mesurés sans effet et laissés hors de la série
**Référencé par** : `5_App/ost/README.md`, `5_App/ost/upstream-patches/index.txt`

**Its base**: `2579a243`, OST's `main` of 2026-11-22, since #613 ([the move](../../README.md#the-move-to-2579a243)). On `2579a243`: L11.1, L11.2, L11.3, L11.5, L11.6 and L11.9 apply without change. **L11.8, conflict resolved and rewritten** on the base's image (`03256253`): `_image` is a `QSharedPointer<fileio>`, which the image members create by the table's `create()`, its `destroy()` the pointer's deleter, so that the core names no constructor nor destructor of `fileio`; `onStretchModeChanged()` reads `currentImage()`'s snapshot; `findStars()` and `solveField()` read the frame's pixels through a new entry of the table, `imageBuffer()` (`getImageBuffer()` is out of line, `fileio.h:99`); `ostsolverhost` reads its pixels from `/dev/shm` and links no tool. The module the base added, dofassistant (`71099784`), calls `fileio`'s methods on its frames: its host loads `libosttools.so` before it, as for every such module. **L11.10**: the page says that `findStars()` and `solveField()` read the pixels through `libosttools.so`.

**From #545 to #612**, its base was `e2f899ba`, OST's `main` of 2026-11-11 ([that move](../../README.md#the-move-to-e2f899ba)); the lot was written and measured on `869b8783`, and its measures below say so. On `e2f899ba`: L11.1, L11.2, L11.5 and L11.6 apply without change (L11.2's message now says that `${INDI_LIBRARIES}` is linked by `ostindimodule` alone, since `74d2dafb`). **L11.3, conflict resolved** (`CMakeLists.txt`): the base moved `libs/fileio.cpp` from `ostbasemodule` to `ostindimodule` (`74d2dafb`, « Move fileio.cpp/.h from ostbasemodule to ostindimodule »), next to the lines L11.3 removes; only `imagequality`'s lines leave. **L11.7 is retired**: BlindPEC, whose OpenCV components it named, left OST's tree for ost/ostmodules (`25ad450c`, « Remove blindpec, migrated to ost/ostmodules »), and its target with it. Its identifier is not used again.

**At stake**: what OST costs on a small target before any module does anything. Each of OST's
processes — ostserver, and each module's worker, which is ostserver again — loads every third party
its base libraries link, whether one of its atoms calls it or not: libindi's driver libraries, OpenCV
and its closure, avahi. The synthesis of the atomisation (A4, § 4.5 and § 4.6, § 5 « L11 ») lists
what none of them calls; this lot takes it out of the links, and is the precondition of the thin worker
(L16).

## What changes for the user

- **Every module's worker is lighter**, as the bench builds OST (Ubuntu's `--as-needed`): 96 to 110
  libraries mapped instead of 122 to 129, 1.2 to 2.6 MB of anonymous memory less each (the
  relocations of the libraries gone), 1.5 to 5.7 MB of PSS less; with the fifteen modules, OST's processes take
  152.0 MB of PSS instead of 188.5 (M6, trial run 3962).
- **As the Debian package links OST** (`debian/rules`: `--no-as-needed`), every process loaded every
  OpenCV module and its closure — Qt 5, VTK, GDAL, HDF5, ffmpeg, Tesseract —, 428 libraries for a
  worker; now 97 for a module that does not call OpenCV, and 22 MB of anonymous memory less in each
  worker. With the fifteen modules, OST's processes take 305.4 MB of PSS instead of 569.4 (M6, trial
  run 3962).
- **A build without a type is a Release build** (`buildme.sh`'s `cmake ..`): the inspector spends
  75 to 77 ms of CPU per shot instead of 125 to 135 ms (M7, trial run 3938).
- **ostserver can be built without avahi** (`-DOST_ZEROCONF=OFF`); by default it announces itself as
  before, which OST's Android application needs.
- **OST's tools out of its core** (L11.8 to L11.10, #604, [below](#l118-to-l1110-osts-tools-out-of-its-core)):
  ostserver and the workers of the modules without a tool load no code of `fileio`, stretch, the debayer, `dms` nor
  the guide logs; the API is unchanged and a module that calls only it links nothing more.
- Nothing else: every module loads, every part of the bench stays as `expectations.json` says.

## The patches

| Patch | File | Subject | Depends on |
|---|---|---|---|
| L11.1 | `01-release-without-build-type.patch` | cmake: build a configuration without a type as Release | none |
| L11.2 | `02-indi-client-only.patch` | cmake: link libindi as a client only | none |
| L11.3 | `03-imagequality-out-of-the-base.patch` | cmake: link OpenCV only to the modules that measure sharpness | none |
| L11.5 | `05-zeroconf-option.patch` | cmake: put zeroconf behind an option, on by default | none |

The identifiers are the synthesis's (A4, § 5, L11). **L11.4 is not in the series**, nor two of the
changes the synthesis puts in L11.2 and L11.4, nor the half of L11.5 that loads one language: each was
written and measured, [below](#what-is-not-in-the-series). Each patch applies on the base, stacked and
at every position (`series.py prove`), and alone first with the whole series after it.

## Zones touched, and the risk

| Patch | Where | Risk |
|---|---|---|
| L11.1 | `CMakeLists.txt`, after `project()`: an empty `CMAKE_BUILD_TYPE` set to `Release` in the cache, when the generator has one configuration | `-DNDEBUG` and `-O3` where `-O1` compiled before: OST's own code, outside StellarSolver's tree, has no `assert` and two `Q_ASSERT` (`libs/stretch.cpp:326-327`), which `QT_NO_DEBUG` disables. A type given on the command line is kept |
| L11.2 | `CMakeLists.txt`, `find_package(INDI COMPONENTS client REQUIRED)` | a call into libindi's driver or alignment library would no longer link; none: OST builds with `-Wl,-z,defs` (below), polar's `INDI::J2000toObserved` is in `libindiclient` |
| L11.3 | `CMakeLists.txt`: `libs/imagequality.cpp` out of `ostbasemodule` into a static library, `ostimagequality`, linked with OpenCV's core and imgproc by focus and the inspector; `ostbasemodule` no longer links `${OpenCV_LIBS}` nor installs `imagequality.h` | a module outside OST's tree that called `laplacianVarianceSharpness()` through `libostbasemodule` no longer finds it (`ostserver-dev` installed the header): it compiles `imagequality.cpp` or links OpenCV itself. Static, so that ostserver never takes it for a module: it loads every `libost*.so` it finds, and would keep OpenCV mapped |
| L11.5 | `CMakeLists.txt` (the option, avahi looked for and QtZeroConf compiled under it), `src/controller.h` and `.cpp` (`QZeroConf` and `startPublish()`'s body under `OST_ZEROCONF`) | on by default: the build and the announcement are as before; off, no announcement, and OST's Android application does not find the server by itself |

`debian/` does not move: the package builds as before (the option on), and nothing installed is added
or removed but `imagequality.h` from `ostserver-dev`.

## Active by default, or on option

- L11.1, L11.2, L11.3: by default, nothing to set.
- L11.5: the option `OST_ZEROCONF`, **on by default** (the architect's decision, #476: the Android
  application needs the announcement). `cmake -DOST_ZEROCONF=OFF` builds ostserver without avahi,
  for the targets that do without it, Cyclops's Pi among them.

## Validation

Each patch is proved red by the series without it (its line taken out of the index), built and
measured in the same run as the series with the lot. Two link modes, since the gain depends on them:
**as the bench builds** (Ubuntu 26.04's gcc passes `--as-needed` to the linker: a library none of a
binary's own code calls is not kept), and **as the Debian package links** (`debian/rules`,
`-Wl,--no-as-needed`, on purpose: the modules are loaded by `dlopen`); the trial's scripts
(`trial-476/variants.sh` and `summary.py`, in this branch's commit `6d4f93a`, removed from the tree
since) build each variant, read the `NEEDED` of OST's ELF files and the closure the loader gives each
(`ldd`), and play M6 on it.

**Every library links what it calls**: the series with the lot builds with
`-DCMAKE_SHARED_LINKER_FLAGS=-Wl,-z,defs` — a library that calls a symbol none of the libraries on its
own link line defines does not link — and `ldd -r` finds no undefined symbol in ostserver nor in any
`libost*.so`, in both link modes (trial run 3944). That is criterion 4: each module keeps, in what it
links, what it calls. The first attempt at L11.3 did not, and this check saw it ([the bench's
README](../../README.md#placing-a-patch), `CMakeLists.txt`).

**`nominal.libraries`**, the watched libraries each of OST's processes maps once the nominal run is
reached (the bench's README, « The nominal run and its client »), trial run 3962:

| | With L11 | Without L11.2 | Without L11.3 | Without L11 |
|---|---|---|---|---|
| ostserver | OpenCV's core and imgproc, avahi | **+ libindidriver, libindiAlignmentDriver** | the same as with | + libindi's two |
| `worker:Navigator` | avahi | **+ libindidriver, libindiAlignmentDriver** | **+ OpenCV's core and imgproc** | + libindi's two and OpenCV's two |
| `worker:Inspector` | OpenCV's core and imgproc, avahi | **+ libindidriver, libindiAlignmentDriver** | the same as with | + libindi's two |

ostserver maps OpenCV with the lot too: at its start it loads every module installed beside it to read
its description, and never unloads it (`Controller::checkModules()`), the inspector's and the stacker's
among them, which link OpenCV themselves.

**What each patch removes**, M6 `bare` (ostserver with no module installed, 3 starts; trial run 3944,
both link modes in one run):

| | As the bench builds | As the Debian package links |
|---|---|---|
| Without L11 | 123 libraries, 218.4 MB on disk; PSS 43.3 MB, anonymous 12.7 MB | 429 libraries, 623.8 MB; PSS 134.1 MB, anonymous 32.0 MB |
| Without L11.2 | 116 (165.0 MB); 36.4 MB, 10.6 MB | 117 (165.0 MB); 36.8 MB, 10.3 MB |
| Without L11.3 | 104 (209.1 MB); 42.4 MB, 12.1 MB | 424 (618.4 MB); 134.4 MB, 31.7 MB |
| L11 (the option on) | **97 (155.7 MB); 35.7 MB, 10.1 MB** | **98 (155.7 MB); 36.0 MB, 10.2 MB** |
| L11, `-DOST_ZEROCONF=OFF` | 95 (155.5 MB); 35.6 MB, 9.9 MB | — |
| L11 without L11.5, `-DOST_ZEROCONF=OFF` | 97 (155.7 MB): the option does nothing | — |

- **L11.2** removes 19 libraries (9.3 MB on disk) from every process: `libindidriver`,
  `libindiAlignmentDriver`, and what only they link — libusb, libudev, libfftw3, libjpeg, libtheora,
  libogg, XISF, pugixml, cairo, pixman, lz4, xxhash and X's render extensions.
- **L11.3** removes, as the bench builds, OpenCV's core and imgproc and what they pull in: OpenBLAS
  (38.6 MB on disk), gfortran, TBB, libmvec — 7 libraries, 53.4 MB; as the package links, every OpenCV
  module (55 in `NEEDED`) and its closure, 326 libraries, 462.7 MB. Focus now links OpenCV's two itself
  (its `NEEDED`), the inspector as before.
- **L11.5**, the option off: `libavahi-client` and `libavahi-common` gone. On, as without the patch.
- The figures of PSS move between runs on the shared runner (M6 `bare` with the lot: 20.7 MB in trial
  run 3938, 35.7 and 36.0 MB in run 3944): compare within a run, as A4 asks of M6.

**M6, before and after the lot**, every configuration the bench measures (`core`, `bare`, the fifteen
modules alone, `all`), each started 3 times from nothing, medians; both builds in one run, trial run
3962. In MB. For ostserver and the module's worker, each process on its own: the libraries it maps
and their size on disk in brackets; its PSS; its anonymous memory. With `all`, one row per worker,
each its own process.

As the bench builds:

| Configuration | OST's processes, PSS | libraries mapped by OST's processes (on disk) | ostserver | the module's worker |
|---|---|---|---|---|
| `bare` | 43.5 → 36.3 | 123 (218.4) → 97 (155.7) | 123 (218.4) → 97 (155.7); 43.5 → 36.3; 12.7 → 9.9 | — |
| `core` | 51.8 → 50.1 | 146 (280.7) → 127 (271.6) | 146 (280.7) → 127 (271.6); 51.8 → 50.1; 14.0 → 12.5 | — |
| `allsky` | 62.4 → 57.7 | 146 (280.7) → 127 (271.6) | 146 (280.7) → 127 (271.6); 39.8 → 40.5; 13.8 → 13.1 | 122 (221.1) → 96 (158.3); 22.5 → 17.1; 7.7 → 5.1 |
| `blindpec` | 63.1 → 60.4 | 146 (280.7) → 127 (271.6) | 146 (280.7) → 127 (271.6); 38.1 → 37.4; 14.0 → 13.3 | 129 (234.5) → 110 (224.9); 25.0 → 23.0; 8.2 → 7.0 |
| `dummy` | 62.1 → 58.5 | 146 (280.7) → 127 (271.6) | 146 (280.7) → 127 (271.6); 39.4 → 40.9; 13.8 → 13.1 | 122 (220.6) → 96 (157.8); 22.8 → 17.6; 8.2 → 5.6 |
| `focus` | 62.5 → 59.4 | 146 (280.7) → 127 (271.6) | 146 (280.7) → 127 (271.6); 39.5 → 38.2; 13.8 → 13.1 | 123 (222.3) → 104 (213.0); 22.9 → 21.2; 7.7 → 6.5 |
| `guider` | 62.3 → 57.9 | 146 (280.7) → 127 (271.6) | 146 (280.7) → 127 (271.6); 39.6 → 40.3; 14.1 → 12.9 | 123 (221.9) → 97 (159.1); 22.6 → 17.6; 8.0 → 5.4 |
| `indipanel` | 65.2 → 62.0 | 146 (280.7) → 127 (271.6) | 146 (280.7) → 127 (271.6); 40.4 → 41.7; 14.5 → 14.0 | 122 (220.6) → 96 (157.8); 25.0 → 20.3; 10.5 → 8.0 |
| `inspector` | 62.3 → 59.5 | 146 (280.7) → 127 (271.6) | 146 (280.7) → 127 (271.6); 39.8 → 38.8; 13.9 → 13.1 | 122 (221.8) → 103 (212.3); 22.3 → 20.8; 7.7 → 6.5 |
| `meteo` | 61.9 → 57.9 | 146 (280.7) → 127 (271.6) | 146 (280.7) → 127 (271.6); 39.9 → 40.7; 13.6 → 12.9 | 122 (220.7) → 96 (158.0); 22.0 → 17.2; 7.5 → 5.0 |
| `monitor` | 59.9 → 56.7 | 146 (280.7) → 127 (271.6) | 146 (280.7) → 127 (271.6); 39.2 → 40.8; 13.4 → 12.7 | 122 (220.8) → 96 (158.0); 20.7 → 15.6; 6.5 → 4.0 |
| `navigator` | 62.4 → 57.5 | 146 (280.7) → 127 (271.6) | 146 (280.7) → 127 (271.6); 39.6 → 40.5; 13.7 → 13.0 | 122 (220.5) → 96 (157.7); 22.7 → 17.0; 7.6 → 5.1 |
| `parkmanager` | 61.9 → 57.0 | 146 (280.7) → 127 (271.6) | 146 (280.7) → 127 (271.6); 39.6 → 40.5; 13.6 → 12.9 | 122 (220.5) → 96 (157.7); 22.1 → 16.6; 7.5 → 4.9 |
| `planner` | 61.7 → 57.7 | 146 (280.7) → 127 (271.6) | 146 (280.7) → 127 (271.6); 39.6 → 40.6; 13.6 → 12.9 | 122 (220.9) → 96 (158.2); 22.1 → 17.1; 7.5 → 4.9 |
| `polar` | 61.6 → 57.4 | 146 (280.7) → 127 (271.6) | 146 (280.7) → 127 (271.6); 39.2 → 40.2; 13.6 → 13.0 | 123 (221.0) → 97 (158.3); 22.4 → 17.2; 7.6 → 5.0 |
| `sequencer` | 62.8 → 58.4 | 146 (280.7) → 127 (271.6) | 146 (280.7) → 127 (271.6); 39.7 → 40.3; 13.9 → 13.1 | 123 (222.1) → 97 (159.4); 22.9 → 18.1; 8.0 → 5.5 |
| `stacker` | 61.9 → 59.3 | 146 (280.7) → 127 (271.6) | 146 (280.7) → 127 (271.6); 39.1 → 38.2; 13.5 → 12.8 | 125 (228.4) → 106 (218.8); 22.8 → 21.1; 7.9 → 6.4 |
| `all` | **188.5 → 152.0** | 146 (280.7) → 127 (271.6) | 146 (280.7) → 127 (271.6); 31.7 → 31.3; 21.9 → 21.0 | each worker below |
| `all`, allsky's worker | | | | 122 (221.1) → 96 (158.3); 10.1 → 7.3; 7.5 → 5.1 |
| `all`, blindpec's worker | | | | 129 (234.5) → 110 (224.9); 12.2 → 11.6; 8.0 → 6.8 |
| `all`, dummy's worker | | | | 122 (220.6) → 96 (157.8); 10.7 → 7.4; 8.1 → 5.4 |
| `all`, focus's worker | | | | 123 (222.3) → 104 (213.0); 10.2 → 9.8; 7.5 → 6.4 |
| `all`, guider's worker | | | | 123 (221.9) → 97 (159.1); 10.6 → 7.4; 7.8 → 5.3 |
| `all`, indipanel's worker | | | | 122 (220.6) → 96 (157.8); 13.2 → 10.3; 10.4 → 7.9 |
| `all`, inspector's worker | | | | 122 (221.8) → 103 (212.3); 10.1 → 9.6; 7.6 → 6.5 |
| `all`, meteo's worker | | | | 122 (220.7) → 96 (158.0); 9.7 → 6.9; 7.3 → 4.9 |
| `all`, monitor's worker | | | | 122 (220.8) → 96 (158.0); 9.0 → 6.0; 6.6 → 4.1 |
| `all`, navigator's worker | | | | 122 (220.5) → 96 (157.7); 10.2 → 6.9; 7.5 → 5.0 |
| `all`, parkmanager's worker | | | | 122 (220.5) → 96 (157.7); 9.7 → 6.9; 7.3 → 4.9 |
| `all`, planner's worker | | | | 122 (220.9) → 96 (158.2); 9.9 → 6.9; 7.4 → 4.9 |
| `all`, polar's worker | | | | 123 (221.0) → 97 (158.3); 10.0 → 6.9; 7.4 → 4.8 |
| `all`, sequencer's worker | | | | 123 (222.1) → 97 (159.4); 10.7 → 7.8; 8.0 → 5.3 |
| `all`, stacker's worker | | | | 125 (228.4) → 106 (218.8); 10.5 → 9.6; 7.7 → 6.3 |

As the Debian package links:

| Configuration | OST's processes, PSS | libraries mapped by OST's processes (on disk) | ostserver | the module's worker |
|---|---|---|---|---|
| `bare` | 134.7 → 36.0 | 429 (623.8) → 98 (155.7) | 429 (623.8) → 98 (155.7); 134.7 → 36.0; 32.1 → 10.0 | — |
| `core` | 139.6 → 144.2 | 446 (673.7) → 441 (668.4) | 446 (673.7) → 441 (668.4); 139.6 → 144.2; 32.9 → 30.8 | — |
| `allsky` | 170.7 → 145.3 | 446 (673.7) → 441 (668.4) | 446 (673.7) → 441 (668.4); 92.0 → 128.0; 32.4 → 32.2 | 428 (626.4) → 97 (158.3); 78.8 → 17.3; 27.0 → 5.1 |
| `blindpec` | 173.9 → 171.5 | 446 (673.7) → 441 (668.4) | 446 (673.7) → 441 (668.4); 93.0 → 92.2; 32.4 → 31.8 | 429 (627.4) → 424 (621.8); 80.9 → 79.2; 27.2 → 25.9 |
| `dummy` | 168.9 → 146.0 | 446 (673.7) → 441 (668.4) | 446 (673.7) → 441 (668.4); 91.0 → 128.4; 32.6 → 32.3 | 428 (625.9) → 97 (157.8); 77.9 → 17.7; 27.5 → 5.6 |
| `focus` | 171.5 → 147.5 | 446 (673.7) → 441 (668.4) | 446 (673.7) → 441 (668.4); 91.6 → 126.1; 32.2 → 32.2 | 430 (628.1) → 106 (213.5); 79.9 → 21.3; 27.2 → 6.6 |
| `guider` | 170.8 → 145.9 | 446 (673.7) → 441 (668.4) | 446 (673.7) → 441 (668.4); 91.8 → 128.3; 32.4 → 32.5 | 429 (627.2) → 98 (159.1); 79.1 → 17.4; 27.4 → 5.2 |
| `indipanel` | 174.4 → 149.9 | 446 (673.7) → 441 (668.4) | 446 (673.7) → 441 (668.4); 92.9 → 129.5; 32.4 → 33.2 | 428 (625.9) → 97 (157.8); 81.5 → 20.3; 29.7 → 8.1 |
| `inspector` | 169.0 → 169.3 | 446 (673.7) → 441 (668.4) | 446 (673.7) → 441 (668.4); 90.9 → 92.2; 32.2 → 31.8 | 428 (627.1) → 423 (621.6); 78.1 → 77.8; 27.2 → 26.0 |
| `meteo` | 172.3 → 144.9 | 446 (673.7) → 441 (668.4) | 446 (673.7) → 441 (668.4); 92.4 → 128.3; 32.3 → 32.0 | 428 (626.1) → 97 (158.0); 79.5 → 16.6; 26.9 → 4.9 |
| `monitor` | 172.5 → 143.4 | 446 (673.7) → 441 (668.4) | 446 (673.7) → 441 (668.4); 93.9 → 127.9; 32.2 → 31.9 | 428 (626.1) → 97 (158.0); 78.3 → 15.5; 25.9 → 4.0 |
| `navigator` | 172.2 → 146.0 | 446 (673.7) → 441 (668.4) | 446 (673.7) → 441 (668.4); 93.1 → 128.7; 32.4 → 32.0 | 428 (625.8) → 97 (157.7); 79.0 → 17.3; 27.0 → 5.1 |
| `parkmanager` | 172.4 → 145.6 | 446 (673.7) → 441 (668.4) | 446 (673.7) → 441 (668.4); 93.3 → 128.9; 32.4 → 32.1 | 428 (625.9) → 97 (157.8); 79.1 → 16.8; 26.9 → 4.9 |
| `planner` | 169.1 → 144.6 | 446 (673.7) → 441 (668.4) | 446 (673.7) → 441 (668.4); 91.2 → 128.2; 32.3 → 32.0 | 428 (626.3) → 97 (158.2); 77.6 → 16.5; 26.9 → 4.8 |
| `polar` | 173.0 → 145.5 | 446 (673.7) → 441 (668.4) | 446 (673.7) → 441 (668.4); 92.3 → 128.4; 32.3 → 32.1 | 429 (626.4) → 98 (158.3); 80.6 → 17.1; 26.9 → 5.0 |
| `sequencer` | 168.8 → 146.0 | 446 (673.7) → 441 (668.4) | 446 (673.7) → 441 (668.4); 90.8 → 128.0; 32.4 → 32.4 | 429 (627.5) → 98 (159.4); 78.0 → 17.9; 27.3 → 5.4 |
| `stacker` | 172.4 → 171.0 | 446 (673.7) → 441 (668.4) | 446 (673.7) → 441 (668.4); 92.8 → 92.2; 32.3 → 31.8 | 428 (630.1) → 423 (624.5); 79.5 → 78.4; 27.2 → 25.8 |
| `all` | **569.4 → 305.4** | 446 (673.7) → 441 (668.4) | 446 (673.7) → 441 (668.4); 47.1 → 67.5; 34.1 → 39.5 | each worker below |
| `all`, allsky's worker | | | | 428 (626.4) → 97 (158.3); 34.9 → 7.5; 27.1 → 5.1 |
| `all`, blindpec's worker | | | | 429 (627.4) → 424 (621.8); 34.7 → 48.6; 27.2 → 26.1 |
| `all`, dummy's worker | | | | 428 (625.9) → 97 (157.8); 34.8 → 7.6; 27.5 → 5.6 |
| `all`, focus's worker | | | | 430 (628.1) → 106 (213.5); 34.6 → 9.9; 27.2 → 6.5 |
| `all`, guider's worker | | | | 429 (627.2) → 98 (159.1); 35.0 → 7.6; 27.4 → 5.5 |
| `all`, indipanel's worker | | | | 428 (625.9) → 97 (157.8); 38.1 → 10.3; 30.1 → 7.9 |
| `all`, inspector's worker | | | | 428 (627.1) → 423 (621.6); 34.8 → 48.2; 27.2 → 26.1 |
| `all`, meteo's worker | | | | 428 (626.1) → 97 (158.0); 34.3 → 7.0; 26.9 → 5.0 |
| `all`, monitor's worker | | | | 428 (626.1) → 97 (158.0); 33.3 → 6.1; 25.9 → 4.2 |
| `all`, navigator's worker | | | | 428 (625.8) → 97 (157.7); 34.6 → 7.2; 27.1 → 5.2 |
| `all`, parkmanager's worker | | | | 428 (625.9) → 97 (157.8); 34.2 → 7.0; 26.9 → 4.9 |
| `all`, planner's worker | | | | 428 (626.3) → 97 (158.2); 34.1 → 7.1; 27.0 → 5.1 |
| `all`, polar's worker | | | | 429 (626.4) → 98 (158.3); 34.3 → 7.2; 27.0 → 5.0 |
| `all`, sequencer's worker | | | | 429 (627.5) → 98 (159.4); 35.2 → 7.9; 27.5 → 5.6 |
| `all`, stacker's worker | | | | 428 (630.1) → 423 (624.5); 34.6 → 47.5; 27.2 → 25.8 |

What it says:

- **The sums compare, a process alone does not**: PSS divides a shared page between the processes
  that map it. As the package links, ostserver's own PSS rises from about 92 to 128 MB with one
  module (`allsky`…): it still maps every OpenCV module, through the inspector's, BlindPEC's and the
  stacker's libraries it loads at start, and no worker shares those pages with it any more; OST's
  processes together fall by 23 to 29 MB with a module that does not call OpenCV, by 0 to 2.4 MB with
  one of the three that link it themselves.
- **The worker of a module that does not call OpenCV** maps, as the package links, 97 libraries
  instead of 428, its PSS 15.5–20.3 MB instead of 77.6–81.5, and **22 MB less anonymous memory**
  (26–30 MB → 4–8 MB): the relocations of 331 libraries, private to each process. As the bench
  builds, 2.5 to 2.6 MB less anonymous memory and 4.7 to 5.7 MB less PSS each.
- **On disk**, that worker's libraries come to 157.7–159.4 MB instead of 625.8–627.5 as the package
  links, and instead of 220.5–222.1 as the bench builds. The workers of the four modules that call
  OpenCV keep it: 212.3–224.9 MB as the bench builds; as the package links, focus's 213.5 MB (OpenCV's
  two), the other three's 621.6–624.5 MB (every module). ostserver's own libraries lose 5.3 MB on disk as the
  package links, 9.1 MB as the bench builds, once a module is installed; 468.1 and 62.7 MB in `bare`.
- **`core` does not fall as the package links**: ostserver there loads the fifteen modules
  installed, OpenCV's whole closure through the three that link `${OpenCV_LIBS}`; `bare`, nothing
  installed, falls from 429 libraries to 98. The modules not used but installed are paid in
  ostserver (M6's README), and the three still link every OpenCV module (below).
- **What the lot leaves**: the inspector, BlindPEC and the stacker link `${OpenCV_LIBS}`, every
  OpenCV module, themselves (`CMakeLists.txt`, unchanged): as the package links, their workers and
  ostserver still map 423 to 441 libraries. Linking each the OpenCV components it calls is the same
  change as L11.3's, for those three modules; not in this lot, whose subject is the base (A4, § 5).

**L11.1, the type of build** (trial run 3938): configured without a type, `src/controller.cpp` and
`libs/fileio.cpp` compile with `-O1 -g` without the patch and `-g -O3 -DNDEBUG` with it
(`compile_commands.json`; the series with the lot but L11.1, then with it). M7, a build without a type
(the series without the lot: `-O1`) against a Release build, in the same run, ms of CPU per pose net
of idle:

| | The inspector, a client | The inspector, no client | The stacker playing, a client | The stacker playing, no client |
|---|---|---|---|---|
| `worker:Inspector`, no type / Release | 135 / 76 | 126 / 77 | 126 / 77 | 125 / 75 |
| `worker:Stacker`, no type / Release | — | — | 79 / 70 | 68 / 63 |
| ostserver, no type / Release | 4 / 3 | 4 / 4 | 4 / 6 | 4 / 3 |

**The Debian package keeps `-O1`**: debhelper's cmake build system passes `-DCMAKE_BUILD_TYPE=None`
(Ubuntu 26.04's debhelper, `Debian/Debhelper/Buildsystem/cmake.pm`, read in trial run 3938), which L11.1
leaves as it is — a type is given —, and CMakeCommon appends its `-O1` after dpkg's `-O2`, which the
compiler takes last. A4 § 4.6 left « the type the PPA passes » to check: it is `None`, the PPA is
compiled at `-O1` (in the tree; a Launchpad build log was not read). `RelWithDebInfo` gets the same
`-O1` (CMakeCommon tests `MATCHES "Release"`, which it does not contain). A question for Gehelem
([below](#questions)), not a change of this lot.

**L11.5, the announcement** (trial run 3944), a system D-Bus and avahi-daemon started in the job's
container, ostserver started alone, then `avahi-browse -tpr _ostserver_ws._tcp`:

| | ostserver answers on 9624 | avahi mapped | avahi-browse |
|---|---|---|---|
| Without L11 | yes | `libavahi-client`, `libavahi-common` | `_ostserver_ws._tcp`, port 9624, `"OstServer=Observatoire Sans Tete"`, on `eth0` and `lo` |
| L11, the option on (default) | yes | the same | the same |
| L11, `-DOST_ZEROCONF=OFF` | yes | none | nothing |
| L11 without L11.5, `-DOST_ZEROCONF=OFF` | yes | the same as on | the same as on |

**The bench**: every part green with the lot, `nominal.libraries` among them ([the CI run](#the-ci-run)).

## What is not in the series

Three changes of the synthesis were written, built and measured on the series with the lot (trial run
3944, both link modes; their patches in this branch's commit `6d4f93a`, `trial-476/cand-*.patch`):
**none moves what a process maps**, and #476 (« Si ça coince ») keeps them out:

| Change (A4) | What it changes | Why nothing moves |
|---|---|---|
| **L11.4**, libnova out of the base, linked by its five users (navigator, allsky, planner, polar, parkmanager) | `libostbasemodule`'s, ostserver's and each other module's `NEEDED` lose `libnova`, as the package links | `libindiclient` itself links libnova (its `libastro`, `readelf -d`): every process that maps the INDI client maps libnova. ostserver's closure 92 libraries before and after, M6 `bare` 98 libraries both, in both modes |
| **L11.2's Qt Widgets**, removed from every OST target's link list | nothing: neither `NEEDED` nor closure | StellarSolver links Qt Widgets publicly (`libs/stellarsolver/CMakeLists.txt`, `target_link_libraries(stellarsolver PUBLIC … Qt::Widgets …)`; `stellarsolver.cpp` includes `QApplication`), and every OST target links StellarSolver through the base. It moves with L13 |
| **L11.4's gsl**, the PHD2 log analysis (`libs/phd2loganalyzer.cpp`) out of the base, in a static library for the guider and BlindPEC | `libostbasemodule`'s `NEEDED` loses `libgsl`, as the bench builds | StellarSolver links gsl publicly too: every process still maps it. It moves with L13 (A4: « L11, L13 ») |

**The one language of `--lng`** (L11.5's second half) is not in the lot either, as #476 decides when
« la seule langue chargée casse un changement de langue à l'exécution »: **the front changes it**. A
page asks for its language at its connection (`front/core/connection.js:49`, `DU` with `language`,
whatever ostserver's `--lng`), and again when the user picks a flag (`front/js/app.js:525`,
`client.setLanguage()`, an `IL` event, `connection.js:101`); ostserver translates every label and every
log for each client in that client's language (`src/wshandler.cpp:228-236`, `setClientLanguage()`;
`translateJson()`, `logToClient()`). With only the language of `--lng` loaded, a page in another
language would receive English labels. The five translations stay loaded (`src/ost.cpp:122`).

## L11.6 and L11.7, the inspector's and BlindPEC's OpenCV components

Added to the lot by #481: the inspector and BlindPEC link the OpenCV components their code calls,
instead of `${OpenCV_LIBS}`, every OpenCV module (what [the lot left](#validation), « What the lot
leaves »). The stacker is left as it is, its code and its link (`${OpenCV_LIBS}`): the human's
decision (#481).

**L11.7 is retired** since #545: BlindPEC left OST's tree for ost/ostmodules (`25ad450c`, « Remove
blindpec, migrated to ost/ostmodules »), and with it the target `ostblindpec` whose link list L11.7
changed; its file is gone, its identifier not used again. What follows of BlindPEC is its record on
`869b8783`.

| Patch | File | Subject | Depends on |
|---|---|---|---|
| L11.6 | `06-inspector-opencv-components.patch` | cmake: link the inspector to the OpenCV components it calls | L13.7 |
| L11.7 | `07-blindpec-opencv-components.patch`, retired in #545: no file | cmake: link BlindPEC to the OpenCV components it calls | L13.7 |

**The components, read in the code** (OST's tree with the series):

- **the inspector** (`src/modules/inspector/inspector.cpp`, `inspector.h`): core (`cv::Mat`,
  `cv::solve()`, `convertTo()`) and imgproc (`adaptiveThreshold()`, `morphologyEx()`,
  `getStructuringElement()`, `findContours()`, `contourArea()`, `boundingRect()`, `threshold()`,
  `drawContours()`); and **geometry where OpenCV has it**, the 5.x module where `contourArea()` and
  `boundingRect()` moved, which `inspector.cpp` already includes under its own version guard
  (`CV_VERSION_MAJOR >= 5`): `$<TARGET_NAME_IF_EXISTS:opencv_geometry>`, nothing on OpenCV 4. Not
  built against OpenCV 5 here: the image has 4.10;
- **BlindPEC** (`src/modules/blindpec/pecmeter.cpp`, `blindpec.cpp`): core (`cv::Mat`, `dft()`,
  `idft()`, `mulSpectrums()`, `solve()`, `gemm()`, `meanStdDev()`, `minMaxLoc()`, `split()`,
  `merge()`, `magnitude()`), imgproc (`phaseCorrelate()`, `createHanningWindow()`, `GaussianBlur()`,
  `cvtColor()`) and **video** (`findTransformECC()`). `pecmeter1d.cpp` is in the tree but in no
  target. Whether these stay in the same modules on OpenCV 5 was not checked.

Upstream's estimate (ost/ostserver#258: core, imgproc, features2d and calib3d) covers the stacker
too; neither module here calls features2d nor calib3d itself. **What video loads stays**:
`libopencv_video` loads calib3d, features2d, flann and dnn (its closure; its CMake target names them
too, so that they are in BlindPEC's `NEEDED` as the package links), so BlindPEC's worker maps them, in
both link modes; only another call than `findTransformECC()` would take them away.

**The headers do not move**: both modules still include `opencv2/opencv.hpp`, which declares every
module; a declaration links nothing, and `-Wl,-z,defs` shows that neither library calls a symbol of
a component it no longer links. `find_package(OpenCV REQUIRED)` does not move either: its imported
targets (`opencv_core`…) are defined whatever the components asked, and `${OpenCV_LIBS}` stays every
module, for the stacker.

**Where the hunks are**: each replaces `${OpenCV_LIBS}` in its own module's link list, in place,
so that the line after the list, `target_compile_definitions(<target> …)`, names the target in the
context ([the rule of `CMakeLists.txt`](../../README.md#placing-a-patch)). The lines before it are
L13.7's (Qt Widgets taken out two lines above), which each patch therefore declares; neither needs
the other.

**What it changes**, M6 before and after, both link modes in one run (trial run 4109: the series
without L11.6 and L11.7, then with them; the configurations `inspector`, `blindpec`, `stacker`,
`core`, `all`, 3 starts each, medians). For each process: the libraries it maps (on disk), its PSS,
its anonymous memory, in MB.

As the Debian package links (`--no-as-needed`):

| Configuration | OST's processes, PSS | ostserver | the inspector's worker | BlindPEC's worker | the stacker's worker |
|---|---|---|---|---|---|
| `inspector` | 168.9 → 149.8 | 441 (679.4) → 441 (679.4); 92.9 → 130.5; 31.9 → 32.3 | **418 (607.7) → 99 (198.5); 76.1 → 19.5; 25.7 → 6.1** | — | — |
| `blindpec` | 173.5 → 150.9 | 441 (679.4) → 441 (679.4); 94.9 → 129.1; 31.8 → 32.5 | — | **421 (609.8) → 108 (213.0); 78.9 → 21.9; 25.8 → 6.7** | — |
| `stacker` | 170.6 → 172.5 | 441 (679.4) → 441 (679.4); 93.7 → 95.0; 31.8 → 31.7 | — | — | 418 (610.6) → 418 (610.6); 76.8 → 77.7; 25.4 → 25.5 |
| `core` | 140.6 → 140.6 | 441 (679.4) → 441 (679.4); 140.6 → 140.6; 31.7 → 31.5 | — | — | — |
| `all` | **303.4 → 262.1** | 441 (679.4) → 441 (679.4); 69.5 → 87.7; 39.1 → 40.2 | 418 (607.7) → 99 (198.5); 48.4 → 8.9; 25.5 → 6.0 | 421 (609.8) → 108 (213.0); 49.4 → 11.0; 25.6 → 6.6 | 418 (610.6) → 418 (610.6); 48.6 → 67.0; 25.5 → 25.2 |

As the bench builds (Ubuntu's `--as-needed`):

| Configuration | OST's processes, PSS | ostserver | the inspector's worker | BlindPEC's worker | the stacker's worker |
|---|---|---|---|---|---|
| `inspector` | 60.2 → 59.8 | 127 (282.6) → 127 (282.6); 40.5 → 40.6; 13.2 → 13.2 | 98 (198.5) → 98 (198.5); 19.6 → 19.2; 6.1 → 6.2 | — | — |
| `blindpec` | 61.0 → 60.9 | 127 (282.6) → 127 (282.6); 38.9 → 39.0; 13.3 → 13.4 | — | 107 (213.0) → 107 (213.0); 22.1 → 22.0; 6.7 → 6.7 | — |
| `stacker` | 59.4 → 59.5 | 127 (282.6) → 127 (282.6); 39.7 → 39.8; 12.9 → 12.8 | — | — | 101 (205.0) → 101 (205.0); 19.7 → 19.8; 6.1 → 6.0 |
| `core` | 50.6 → 50.7 | 127 (282.6) → 127 (282.6); 50.6 → 50.7; 12.4 → 12.5 | — | — | — |
| `all` | 147.4 → 148.8 | 127 (282.6) → 127 (282.6); 30.8 → 32.7; 19.6 → 21.5 | 98 (198.5) → 98 (198.5); 9.1 → 8.9; 6.1 → 6.0 | 107 (213.0) → 107 (213.0); 11.1 → 11.1; 6.5 → 6.5 | 101 (205.0) → 101 (205.0); 9.2 → 9.3; 5.8 → 5.9 |

What it says:

- **As the package links, the two workers lose 319 and 313 libraries** — Qt 5, VTK, GDAL, HDF5,
  ffmpeg, Tesseract, abseil… —, 409.2 and 396.8 MB on disk, and 19.6 and 19.1 MB of anonymous memory
  each, the relocations of those libraries. The inspector's worker maps OpenCV's core and imgproc,
  BlindPEC's core, imgproc and video and what video loads (above): their components and their
  closure, nothing else.
- **No process gains a library**, in either mode and any configuration (the libraries of each
  process before and after compared one by one), and **the stacker's worker maps exactly the same
  libraries** — 418 as the package links, 101 as the bench builds. Its PSS rises in `all` (48.6 →
  67.0 MB), and ostserver's in every configuration with one of the two: PSS divides a shared page
  between the processes that map it, and two workers no longer share OpenCV's pages with them. The
  sums compare: OST's processes take 41.3 MB of PSS less with the fifteen modules, 19.1 and 22.6 MB
  less with the inspector or BlindPEC alone.
- **ostserver keeps every OpenCV module** as the package links (441 libraries): at its start it
  loads every module installed beside it and never unloads it (`Controller::checkModules()`), the
  stacker's among them, which still links `${OpenCV_LIBS}`. With the stacker not installed, it would
  map what the inspector and BlindPEC link.
- **As the bench builds, nothing moves**: Ubuntu's `--as-needed` already dropped what neither
  module calls. The gain is the Debian package's, which links with `--no-as-needed` (`debian/rules`)
  and does not move.

**Every library links what it calls**: the series with both patches builds with
`-DCMAKE_SHARED_LINKER_FLAGS=-Wl,-z,defs`, as the bench builds and with `-Wl,--no-as-needed`, and
`ldd -r` finds no undefined symbol in ostserver nor in any `libost*.so` (`libostinspector.so` and
`libostblindpec.so` among them), in every build of trial run 4109.

**The guard**: the part `links` of the bench (`links.linked`) reads the link line of each module in
`build.ninja`, BlindPEC's too, which the job does not build — `build.ninja` holds the link line of
every target, built or not — and watches OpenCV's video and highgui besides core and imgproc. With
the series, the inspector's names core and imgproc, BlindPEC's core, imgproc and video (and gsl, its
PHD2 log analysis), the stacker's all four. Without L11.6, the inspector's names video and highgui
too; without L11.7, BlindPEC's names highgui (trial run 4116, built as the job builds). The process
maps (`links.libraries`, `nominal.libraries`) do not move, as the bench builds; and since ostserver
loads every module installed, it maps `libopencv_video` once BlindPEC is built beside it (trial run
4109, which built the five modules of the measures), not in the job, which does not build it.

## L11.8 to L11.10, OST's tools out of its core

Added to the lot by #604 (the plan of the framework, § 3.4, point 9; the map of the core and its tools,
`etudes/2026-11-15-noyau-outils-carte.md` of the workshop): a process that uses no tool loads the code of none,
and the API of a module, as the contract's page classifies it (L5.12), does not change. The human's option (c),
2026-11-18: the image members stay declared where they are and do what they did, their code leaves the core and is
loaded at its first use; neither removed nor moved (a break), nor deprecated with `fileio` kept in the core.

| Patch | File | Subject | Depends on |
|---|---|---|---|
| L11.8 | `08-image-code-out-of-the-core.patch` | cmake: move fileio and the tools it calls out of the core libraries | L12.2, L16.1, L5.4, L13.8 |
| L11.9 | `09-guide-logs-out-of-the-base.patch` | cmake: move the guider's logs out of the base library | L11.8 |
| L11.10 | `10-core-and-tools-documented.patch` | documentation: say what the core is, and where OST's tools are | L5.12, L11.8, L11.9 |

Placed after L6.14, before L23 (`index.txt`). L11.8's dependencies are the code it changes — L12.2's
`loadImageFromBlob()`, L16.1's host, L5.4's probe — and L13.8, whose lines its hunks take as context: the link
lists as the lot L13 leaves them (the modules' and the base's, Qt Widgets out of them, L13.7), and `ostindimodule`'s
sources and headers, StellarSolver's `parameters.cpp` and `solverprofiles.h` among them (L13.8, #615; L13.7 before
it). Its code is unchanged: only its context and that line of its message moved.

**The core**, in this lot: `Datastore`, `DBManager`, `Basemodule`, `model/` and `utils/` (`libostbasemodule.so`),
and `IndiModule` (`libostindimodule.so`). **The tools** that were in it: `fileio`, `stretch`, `bayer`, `dms`,
`nan.h` and the guider's three logs, now in **`libosttools.so`**: a shared library, installed beside the core's two
(`OST_RUNTIME_TARGETS`, `/usr/lib`), its headers where they were (`PUBLIC_HEADER`, `/usr/include/ost`).

### How the image code is loaded at its first use

- **`IndiModule`'s image members** (`loadImageFromBlob()`, `loadImageFromFits()`, `onStretchModeChanged()`) keep
  their declarations and what they do; each call they made on `_image` goes through a table of `libosttools`
  (`OST::Tools::ImageCode`, `libs/toolslibrary.h`, filled by `libs/imagecode.cpp`), read at the first call of one
  of them: `libosttools` loaded then, `RTLD_GLOBAL`, from the directory of the core's own library first. The core
  references no symbol of `fileio`: `libostindimodule` neither defines nor needs one, and ostserver, which links it,
  links as before. `_image` stays `QPointer<fileio>`, `indimodule.h` and `fileio.h` unchanged.
- **A module library whose own code calls `fileio`'s methods on `_image`** (`_image->ImgStats()`,
  `getImageBuffer()`, `saveAsFITS()`...: the API, per the contract) names their symbols. OST links every library
  with `-z now` (`cmake_modules/CMakeCommon.cmake`, read in the build: `BIND_NOW` on every module, trial run 5663),
  so the dynamic linker refuses such a library until they are defined. Its host, refused it, loads `libosttools`,
  then the library again (`OST::Tools::loadModule()`, in the module's worker and in a probe). It is the case of the
  seven modules of OST's tree that take images (allsky, focus, the guider, the inspector, the navigator, polar, the
  sequencer): their worker maps `libosttools` from its start, and their link lists do not change. Not on the
  refusal's text: QLibrary tries a name without its path under several file names and keeps the dynamic linker's
  last word, a file not found (the first trial, run 5666: no module loaded).
- **A module that calls a tool itself** links `libosttools`: the INDI panel and dummy (their own `fileio`), the
  stacker (`fileio` on the stack, `stretchModeFromInt()`), the guider (its logs, L11.9). Their `#include`s do not
  change: OST's include directories are every target's.
- **`atomicSaveJpeg()`** (`Basemodule`) keeps its code in the core: it calls `QImage` alone, none of the tools.
  `giveMeAnImage()`, `giveMeAPreviewSwitch()` and `refreshPreview()` are the core's own code, unchanged.
- **Without `libosttools.so`**, a module's first image ends its worker (`qFatal`), the log naming what could not
  be loaded: a fall, which L6.7 restarts.
- **Not a module**: `Controller::checkModules()` leaves `libosttools` out of the libraries it probes, as it leaves
  the core's (`src/controller.cpp`); the bench's readers of the names do too (`NOT_MODULES`).

### What it proves, and how

**Criterion 1, the core holds no tool**, the command on the libraries built (trial run 5668, the series with the
lot, as the job builds it):

    $ nm -DC --defined-only libostbasemodule.so libostindimodule.so | grep -E 'fileio|Stretch::|for Stretch$|stretchModeFromInt|(^| )dms::|for dms$|dc1394_|PHD2GuideLog|OSTGuideLog'
    (no output, exit 1)
    $ nm -DC --defined-only libosttools.so | grep -cE '<the same>'
    422
    $ nm -DC --undefined-only libostbasemodule.so libostindimodule.so | grep -E '<the same>'
    (no output, exit 1)

The second says the pattern finds the tools where they are; the third, that the core does not even name them.
The bench's part `tools` reads the
same, `nm` on each of OST's libraries that is no module, a pattern per tool (`tools.symbols`), at every run of the
job: `libostbasemodule.so` and `libostindimodule.so` none, `libosttools.so` all five (`defined`). `nan.h` defines
none: its constants are `constexpr`.

**Criterion 2, a process without a tool loads none**: the part `tools`, OST on `tools` (meteo, the monitor, the
planner, each in its worker, d1's eight simulators), then ostserver with no module installed; the libraries of
ostserver and of each worker read every 0.25 s from ostserver's launch to the end of the wait (every module in the
dump and 10 s more), each read with `nm`: none defines a symbol of a tool (`processes`, `bare`). The same reading
before the lot names `libostbasemodule.so` and `libostindimodule.so` in each of the four processes.

**Criterion 3, the API**: no patch of the lot touches a header of the contract's four classes
(`grep -E '^\+\+\+ b/libs/(indimodule|basemodule|datastore|dbmanager)\.h'` on the three patches: nothing); L11.10
adds to the contract's page and removes nothing (`grep -c '^-[^-]'` on it: 0), no row of its API tables changes;
`module_contract_doc.py` finds the 195 members classified, as before. What the members do: every part of the job
as `expectations.json` says, the preview, the stars and the poses (the modules' images) among them.

**Criterion 4, the modules' links**: no patch touches `src/modules/`. Four link lists gain `osttools`, the modules
that call a tool themselves: the INDI panel and dummy (their own `fileio`), the stacker (`fileio` on the stack,
`stretchModeFromInt()`), the guider (its logs). allsky, focus, the inspector, the navigator, polar and the sequencer,
which take their images through the API, `fileio`'s methods on `_image` included, link what they linked; their
worker maps `libosttools` from its start (the part `links`).

**Criterion 7, the package**: `debian/` does not move: `usr/lib/libost*.so*` installs `libosttools.so` with the
others, `usr/include/ost/*` the headers. Installed by `cmake --install` (component `Development`) before and after
the lot (trial run 5671, job `measures`, both link modes): the same 117 files, the same 47 headers under
`usr/include/ost`; the component `Runtime` installs one file more, `usr/lib/libosttools.so`.

### The red proofs

Trial run 5671, each job the series without the patch and those that need it, built as the job builds it, then
the part that proves the patch alone; L11.8's and L11.9's played again on the part as delivered, its three modules
installed beside ostserver (trial run 5677), red the same:

| Without | Played | Red on |
|---|---|---|
| L11.8 (and L11.9, L11.10) | `tools` | `defined`: `libostbasemodule.so` defines `bayer`, `dms`, the guide logs and `stretch`, `libostindimodule.so` `fileio`, no `libosttools.so`; `processes`: ostserver and the workers of meteo, the monitor and the planner each map both; `bare`: ostserver with no module installed maps both |
| L11.9 (and L11.10) | `tools` | `defined`: `libostbasemodule.so` defines the guide logs, `libosttools.so` the four others; `processes` and `bare`: each process maps `libostbasemodule.so`, for the guide logs |
| L11.10 | the series (`bench.sh source`) | `module_contract_doc: …/contract.<language>.md: libostbasemodule.so, libostindimodule.so, libosttools.so not named`, in each of the five languages |

Without L11.10, the check of the contract still asks for the three names: the jobs without L11.8 or L11.9 give it
its list as before L11.10 (`CORE_AND_TOOLS` empty), so that they fail on their part, not on the series. With the
lot, the same parts green: trial run 5668, `tools`, `links`, `nominal`, `probe`, `workerhost`, `preview`, `stars`,
`poses` and `blobs`, and the tests beside the run (the guide logs' test linked to `libosttools`).

**The floor of the check of the contract** (O-094, criterion 7): `module_contract_doc.py` reads at least 42
members of `Datastore`, 23 of `DBManager`, 60 of `Basemodule`, 70 of `IndiModule` (`FLOORS`, their counts as
the series leaves them, 195 in all). Its parser given nothing to read of `IndiModule` (a mutation, locally), the
check fails: « libs/indimodule.h: 0 members of IndiModule read, fewer than its floor, 70 »; without the floor, the
same mutation passed, every member it read being classified.

## M6, before and after L11.8 to L11.10

Job `measures` of trial run 5671, after the red jobs (PSS divides a page between all who map it): the series
without the three patches, then with them, each in the bench's link mode then the Debian package's, each
configuration 3 times from nothing, medians; `bare`, the monitor, dummy, focus and `all`. **Before → after**; kB
of PSS and anonymous memory, as M6 reads them (the bench's README, « M6, OST's footprint per configuration »).
No configuration takes an image: the modules that take images map `libosttools` from their worker's start (their
library names `fileio`'s code, above), the others never.

**On disk**: `libostbasemodule.so` 26.5 → 23.4 MB, `libostindimodule.so` 7.9 → 3.7 MB, `libosttools.so` 9.0 MB, not
stripped; ostserver and the host as they were. **What moves in a process**: a worker whose module takes images or
calls a tool maps one library more, `libosttools.so` (9.0 MB on disk, the core's two 7.3 MB smaller: 1.6 MB more in
all); ostserver and the workers of the modules without a tool map the core's two smaller libraries, 7.3 MB less on
disk, and, as the bench builds, no longer `libcfitsio` either (8.9 MB less): once stretch has left the base library,
nothing there calls cfitsio, and Ubuntu's `--as-needed` drops it. As the
package links, the core still names cfitsio, libnova and Qt Gui (`--no-as-needed`): the third parties the modules
reach through the core's links are left as they are, the registry's (the map, § 3.2).

### As the bench builds

| Module | Its host | The worker's libraries | their size on disk, MB | its PSS, kB | its anonymous, kB | ostserver's PSS, kB | OST's processes, PSS, kB |
|---|---|---|---|---|---|---|---|
| monitor | Core | 86 → 85 | 142.9 → 134.0 | 13 388 → 13 131 | 3 532 → 3 504 | 29 102 → 28 555 | 42 523 → 41 638 |
| dummy | Core | 91 → 92 | 158.4 → 160.1 | 17 911 → 18 116 | 5 480 → 5 512 | 29 195 → 28 854 | 47 106 → 46 970 |
| focus | Gui | 97 → 98 | 203.3 → 204.9 | 22 266 → 22 432 | 6 136 → 6 256 | 28 205 → 28 075 | 50 430 → 50 507 |

`bare`, ostserver with no module installed: 92 → 91 libraries, 141.3 → 132.3 MB on disk, PSS 36 174 → 35 600,
anonymous 10 948 → 10 920; `libcfitsio` gone.

`all`, each process:

| Process | Libraries | their size on disk, MB | PSS, kB | anonymous, kB | Maps no longer, or more |
|---|---|---|---|---|---|
| `ostserver` | 92 → 91 | 141.3 → 132.3 | 31 413 → 30 555 | 23 828 → 22 832 | `libcfitsio` no longer |
| `worker:Allsky` | 87 → 88 | 143.4 → 145.0 | 7 144 → 7 036 | 4 676 → 4 540 | `libosttools` |
| `worker:Dummy` | 91 → 92 | 158.4 → 160.1 | 8 128 → 8 109 | 5 316 → 5 292 | `libosttools` |
| `worker:IndiPanel` | 86 → 87 | 142.8 → 144.4 | 10 314 → 10 573 | 8 120 → 8 244 | `libosttools` |
| `worker:Meteo` | 86 → 85 | 142.9 → 133.9 | 6 399 → 6 117 | 4 532 → 4 252 | `libcfitsio` no longer |
| `worker:Stacker` | 96 → 97 | 204.9 → 206.5 | 10 573 → 10 279 | 5 888 → 5 820 | `libosttools` |
| `worker:d1-Focus` | 97 → 98 | 203.3 → 204.9 | 10 378 → 10 545 | 6 020 → 6 000 | `libosttools` |
| `worker:d1-Guider` | 90 → 91 | 150.1 → 151.8 | 7 623 → 7 588 | 4 960 → 4 932 | `libosttools` |
| `worker:d1-Inspector` | 94 → 95 | 199.2 → 200.9 | 10 215 → 9 796 | 6 072 → 5 876 | `libosttools` |
| `worker:d1-Monitor` | 86 → 85 | 142.9 → 134.0 | 5 527 → 5 554 | 3 624 → 3 612 | `libcfitsio` no longer |
| `worker:d1-Navigator` | 91 → 92 | 157.1 → 158.8 | 7 592 → 7 632 | 4 792 → 4 844 | `libosttools` |
| `worker:d1-Parkmanager` | 86 → 85 | 142.7 → 133.7 | 6 244 → 6 178 | 4 300 → 4 276 | `libcfitsio` no longer |
| `worker:d1-Planner` | 86 → 85 | 143.1 → 134.2 | 6 296 → 6 396 | 4 400 → 4 444 | `libcfitsio` no longer |
| `worker:d1-Polar` | 93 → 94 | 159.0 → 160.6 | 8 215 → 8 070 | 4 864 → 4 804 | `libosttools` |
| `worker:d1-Sequencer` | 87 → 88 | 146.2 → 147.8 | 7 465 → 7 507 | 5 012 → 5 176 | `libosttools` |
| OST's processes | 123 → 124 (each library once) | 270.7 → 272.4 | 143 169 → 141 767 | | |
| every process, INDI's too | | | 175 911 → 176 247 | | |

### As the Debian package links

| Module | Its host | The worker's libraries | their size on disk, MB | its PSS, kB | its anonymous, kB | ostserver's PSS, kB | OST's processes, PSS, kB |
|---|---|---|---|---|---|---|---|
| monitor | Core | 87 → 87 | 143.0 → 135.7 | 13 379 → 13 388 | 3 548 → 3 536 | 29 040 → 28 791 | 42 419 → 42 003 |
| dummy | Core | 92 → 93 | 158.4 → 160.1 | 17 807 → 18 049 | 5 484 → 5 528 | 28 994 → 28 883 | 46 730 → 46 942 |
| focus | Gui | 99 → 100 | 203.7 → 205.3 | 22 517 → 22 628 | 6 228 → 6 156 | 28 229 → 28 154 | 50 759 → 50 770 |

`bare`: 93 libraries before and after, 141.3 → 134.0 MB on disk, PSS 36 071 → 35 426, anonymous 10 928 → 10 508.

`all`, each process:

| Process | Libraries | their size on disk, MB | PSS, kB | anonymous, kB | Maps more |
|---|---|---|---|---|---|
| `ostserver` | 93 → 93 | 141.3 → 134.0 | 30 260 → 31 636 | 22 552 → 24 044 | — |
| `worker:Allsky` | 88 → 89 | 143.4 → 145.1 | 7 052 → 7 200 | 4 496 → 4 560 | `libosttools` |
| `worker:Dummy` | 92 → 93 | 158.4 → 160.1 | 8 030 → 8 073 | 5 312 → 5 260 | `libosttools` |
| `worker:IndiPanel` | 87 → 88 | 142.8 → 144.5 | 10 440 → 10 696 | 8 108 → 8 388 | `libosttools` |
| `worker:Meteo` | 87 → 87 | 142.9 → 135.7 | 6 281 → 6 150 | 4 472 → 4 276 | — |
| `worker:Stacker` | 413 → 414 | 610.5 → 612.2 | 103 973 → 103 787 | 25 088 → 25 140 | `libosttools` |
| `worker:d1-Focus` | 99 → 100 | 203.7 → 205.3 | 10 709 → 10 585 | 6 080 → 6 140 | `libosttools` |
| `worker:d1-Guider` | 91 → 92 | 150.1 → 151.8 | 7 525 → 7 451 | 4 904 → 4 888 | `libosttools` |
| `worker:d1-Inspector` | 95 → 96 | 199.3 → 200.9 | 10 109 → 9 975 | 6 148 → 5 864 | `libosttools` |
| `worker:d1-Monitor` | 87 → 87 | 143.0 → 135.7 | 5 598 → 5 607 | 3 752 → 3 732 | — |
| `worker:d1-Navigator` | 92 → 93 | 157.1 → 158.8 | 7 597 → 7 680 | 4 772 → 4 884 | `libosttools` |
| `worker:d1-Parkmanager` | 87 → 87 | 142.7 → 135.4 | 6 163 → 6 285 | 4 316 → 4 368 | — |
| `worker:d1-Planner` | 87 → 87 | 143.2 → 135.9 | 6 474 → 6 370 | 4 448 → 4 484 | — |
| `worker:d1-Polar` | 94 → 95 | 159.0 → 160.7 | 8 248 → 7 878 | 4 976 → 4 760 | `libosttools` |
| `worker:d1-Sequencer` | 88 → 89 | 146.2 → 147.8 | 7 625 → 7 505 | 5 132 → 5 092 | `libosttools` |
| OST's processes | 440 → 441 (each library once) | 676.4 → 678.1 | 236 133 → 236 965 | | |
| every process, INDI's too | | | 268 864 → 271 056 | | |

**What it says**: a thin gain, and not everywhere. What leaves a process without a tool is code it never ran:
its pages were mapped, rarely touched, so its PSS moves by less than the noise of three starts — the monitor's worker
13 388 → 13 131 kB as the bench builds, 13 379 → 13 388 as the package links; ostserver with no module 0.6 MB less.
The worker of a module that takes images maps one library more, as many pages of it as it touches. With the fifteen
modules, OST's processes take 1.4 MB less as the bench builds, 0.8 MB more as the package links, ostserver's PSS
there up by 1.4 MB: pages it no longer shares with the workers that no longer map them. Written as measured: the lot's
object is what a process without a tool loads, criteria 1 and 2, not a figure; on the Pi, the human's to measure.
`BlindPec` is missing from `all`, before and after: BlindPEC left OST's tree (`25ad450c`).

## Questions

- **The PPA's type of build** (A4 § 9, Q10): debhelper passes `None`, and CMakeCommon then compiles at
  `-O1`, after dpkg's `-O2`. Should CMakeCommon add its `-O1` only when no optimisation is given at
  all, or should `debian/rules` pass `Release`? (`RelWithDebInfo` has the same `-O1`.)
- **The three modules that link every OpenCV module** (the inspector, BlindPEC, the stacker): may each
  link only the components it calls, as focus now does through `ostimagequality`? As the package
  links, it is 326 libraries in each of their workers, and in ostserver whenever they are installed.

## The CI run

CI run 3969, on this lot's commit `71794ed`: `CI / ost-bench` green — the proof of the series, the
build, the tests beside the run and every part of the bench, the masters, the stacker and `relay`
included, with `nominal.libraries` as `expectations.json` says —, and `stardb`, `corpus`,
`pi-camera`, `shc` green. `CI / test` red there on `cyclops-lx200`'s test
`a_spy_that_cannot_reach_its_server_says_so_and_closes`, outside this lot (it touches only
`5_App/ost/`): the port the test releases as unreachable was taken again by the spy's own listener,
which then relayed to itself (« note relayed to 127.0.0.1:34783 », twenty thousand connections in
7 s); the PR's CI plays it again.
