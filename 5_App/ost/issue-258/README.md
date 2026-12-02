# OST #258 — OpenCV linked module by module

**Date** : 2026-11-08
**Dernière révision** : 2026-11-08
**Statut** : active — three patches for OST's issue #258, on the head of its `main` as it is, apart from every other patch of this repository; their proof, played by hand
**Référencé par** : `5_App/ost/README.md`

**At stake**: at the head of OST, `find_package(OpenCV REQUIRED)` is bare, so `${OpenCV_LIBS}` is every OpenCV module, and `ostbasemodule`, `ostblindpec`, `ostinspector` and `oststacker` link it. As OST's Debian package links (`--no-as-needed`, `debian/rules`), every library that links the base carries OpenCV and everything it pulls in, Qt 5, VTK, GDAL, HDF5, ffmpeg and Tesseract among them, called or not. OST's issue [#258](https://gitlab.ostserver.fr/ost/ostserver/-/issues/258) asks for this to be scoped. These three patches answer it module by module. They reach OST's forge by hand, from whoever sends them; nothing here pushes them.

## The base, and how to apply

The base is the head of OST's `main`, `05aa1ef0` (0.0.25+git94), as `upstream.txt` pins it, with its archive's SHA-256. Nothing else is needed: the patches touch `CMakeLists.txt` only. At this head OST still runs every module inside ostserver, which is what is measured below.

    git clone https://gitlab.ostserver.fr/ost/ostserver.git && cd ostserver
    git checkout 05aa1ef0ba8d4b099bff054c4e8bc847061e2af8
    git am /path/to/5_App/ost/issue-258/0*.patch

| Patch | Subject |
|---|---|
| `0001-…` | Stop linking OpenCV into the base module library (#258) |
| `0002-…` | Link the inspector to the OpenCV components it calls (#258) |
| `0003-…` | Link BlindPEC to the OpenCV components it calls (#258) |

They follow OST's own way: the subject and body of the recent commits of `main`, a `Changelog:` trailer, `CMakeLists.txt` laid out as it is around them. They touch neither `debian/`, nor the version, nor OST's CI. Their `From:` line holds a project name and no address: whoever sends them sets their own (`git am`, then `git commit --amend --reset-author` on each, or the line edited by hand).

## What they change

- **The base no longer links OpenCV.** `libs/imagequality.cpp`, the only code of the base that calls OpenCV, moves to a static library, `ostimagequality`, linked with OpenCV's `core` and `imgproc` and linked by `ostfocus` and `ostinspector`, the two modules that call it. Static, because ostserver loads every `libost*.so` it finds as a module. `ostbasemodule` drops `${OpenCV_LIBS}` and its OpenCV include directories, and no longer installs `imagequality.h`: the function has left `libostbasemodule`, so a module outside OST's tree that called it compiles `imagequality.cpp` itself or links its own copy of OpenCV.
- **The inspector links what it calls**, one by one: `opencv_core`, `opencv_imgproc`, and `opencv_geometry` where OpenCV has one (OpenCV 5, where `contourArea()` and `boundingRect()` moved, as `inspector.cpp`'s own version guard says; none of the images here has OpenCV 5, so that line is not built).
- **BlindPEC links what it calls**: `opencv_core`, `opencv_imgproc`, `opencv_video` — `findTransformECC()`, in `pecmeter.cpp`. Its link line also names what OpenCV's own CMake files give `video` (`calib3d`, `features2d`, `flann`, `dnn`).

## The limit, and what #258 proposed

**The stacker still links all of OpenCV, by decision.** Its sources and its target are not touched, its link line is still `${OpenCV_LIBS}`, and `find_package(OpenCV REQUIRED)` stays without `COMPONENTS`: that module is left as its author wrote it, for now. This is why the answer is module by module rather than a single `COMPONENTS` list, and why it reads as half an answer to #258, which names the stacker too.

**What #258 proposed**, `find_package(OpenCV REQUIRED COMPONENTS core imgproc features2d calib3d)`, was tried at this head (`prove.sh`, the step « what the proposal of #258 gives »):

- `ostblindpec` does not link under `-Wl,-z,defs`: `undefined reference to cv::findTransformECC(...)`, which is in `video`, absent from that list. Without `-z defs` it links, and `ldd -r` reports the symbol undefined in `libostblindpec.so`.
- The stacker's OpenCV shrinks from 55 libraries in `NEEDED` to 5: that proposal changes the stacker's link, which this answer deliberately does not.
- `ostbasemodule` keeps linking the listed components, so every module and ostserver still carry OpenCV.

**What this answer brings instead**: the base, ostserver and the modules that call nothing of OpenCV are free of it; the inspector and BlindPEC name what they call, `video` included; the stacker is untouched, and the same at load.

## Where the gain shows, and where it does not

Measured with `prove258.py` on ostserver built as the Debian package links (`-Wl,--no-as-needed -fPIC`), no INDI server, median (lowest–highest) of 3 starts each read 5 s after the first dump, in OST's CI image (`ci-build@sha256:16067664…`, 26.04: INDI 2.2.4, Qt 6.10.2, OpenCV 4.10.0, the runner's x86-64). Cold: no description of a library kept in `ost.db`, the first start after an install or a change. Warm: the descriptions kept (#257, in this head).

Run 4590:

| ostserver | Configured | Cache | Libraries mapped | of which OpenCV | On disk, MB | PSS, kB | anonymous, kB |
|---|---|---|---|---|---|---|---|
| without the patches | none | cold | 445 | 55 | 672 | 123 547 (122 885–123 638) | 31 880 |
| without the patches | none | warm | 429 | 55 | 624 | 119 941 (119 159–119 954) | 31 208 |
| without the patches | inspector | cold | 445 | 55 | 672 | 124 377 (124 096–124 879) | 32 320 |
| without the patches | inspector | warm | 430 | 55 | 628 | 120 898 (120 284–121 381) | 31 780 |
| without the patches | BlindPEC | cold | 445 | 55 | 672 | 126 549 (124 289–127 121) | 32 600 |
| without the patches | BlindPEC | warm | 431 | 55 | 629 | 121 154 (120 703–122 715) | 32 032 |
| without the patches | stacker | cold | 445 | 55 | 672 | 121 886 (121 857–121 962) | 32 336 |
| without the patches | stacker | warm | 430 | 55 | 631 | 118 960 (118 451–118 987) | 31 876 |
| with the patches | none | cold | 445 | 55 | 672 | 148 774 (124 565–149 019) | 30 636 |
| with the patches | none | warm | **117** | **0** | **166** | **23 677** (23 040–24 333) | **9 588** |
| with the patches | inspector | cold | 445 | 55 | 672 | 125 027 (125 014–125 268) | 30 928 |
| with the patches | inspector | warm | **125** | **2** | **223** | **29 384** (25 536–29 632) | **11 472** |
| with the patches | BlindPEC | cold | 445 | 55 | 672 | 121 501 (120 942–121 785) | 31 292 |
| with the patches | BlindPEC | warm | **132** | **7** | **235** | **28 976** (28 849–29 259) | **12 092** |
| with the patches | stacker | cold | 445 | 55 | 672 | 122 188 (120 582–124 187) | 30 852 |
| with the patches | stacker | warm | 430 | 55 | 631 | 118 991 (117 798–121 211) | 30 552 |

- **Where it shows: a warm start without the stacker.** No module configured: 429 libraries become 117, no OpenCV at all, 624 MB on disk become 166, the anonymous memory falls from 31.2 MB to 9.6. With the inspector: 125 libraries, OpenCV's `core` and `imgproc`. With BlindPEC: 132, OpenCV's `core`, `imgproc`, `video` and what `video` loads. That is 312, 305 and 299 libraries fewer than without the patches; without them the same start maps, by the prefixes of `/proc`, 5 of Qt 5, 49 of VTK, 1 of GDAL, 2 of HDF5, ffmpeg and Tesseract.
- **Where it does not: a cold start**, whatever is configured. It reads the description of every installed library and keeps them mapped, the stacker's and all OpenCV among them: 445 libraries, the same files, with and without the patches. The reason is not re-measured here; it was on the branch of #257, `../issue-257/README.md`, « The cold start ».
- **Where it does not either, by decision: the stacker configured.** The same 430 libraries, same files, with and without the patches, warm and cold.

PSS is the least stable figure of the table: it splits the pages shared with the runner's other processes, and moves with them (the same build, no module, warm, without the patches: 145 773 kB in run 4549, 122 144 kB in run 4579, 119 941 kB here; and the cold row with no module above spans 124 565 to 149 019 kB over its three starts). The counts of libraries, their size on disk and the anonymous memory hold from run to run.

## The proof

`prove.sh`, from the repository's root, in OST's own CI image (`ci-build@sha256:16067664…`, 26.04), which it completes with system packages (never on a workstation):

    docker run --rm -v "$PWD":/cyclops -w /cyclops gitlab.ostserver.fr:5050/ost/ostserver/ci-build@sha256:16067664078b373d1e3f79bb1d9f73cc3331cac773904d4d2e56e4add662b6f7 bash 5_App/ost/issue-258/prove.sh

It takes OST from a git copy pinned by SHA-256 (`upstream.txt`; `../source.sh`, `OST_BENCH_BUNDLE` for a local copy), checks it, applies the patches by `git am`, then builds OST twice in one tree, without then with them, Release, each under `-Wl,-z,defs` in both link modes, `ldd -r` on every binary, and plays `prove258.py` (standard library only; `../ost_client.py` speaks OST's protocol). `prove.sh image`, in any of OST's `ci-build` images, plays the four builds and their links, without Python.

The numbers below are the checks `prove258.py` prints.

1. **It applies alone.** `git am` of the three patches on `05aa1ef0`, no conflict, `CMakeLists.txt` the only file touched: run 4590.
2. **The links.** `ostbasemodule`: no OpenCV in its link line (`link.txt`), none in `NEEDED`, no `${OpenCV_LIBS}`. `ostinspector`: `core`, `imgproc`, exactly. `ostblindpec`: `core`, `imgproc`, `video`, and what OpenCV's own CMake gives `video` (`calib3d`, `features2d`, `flann`, `dnn`); neither target's `target_link_libraries` has `${OpenCV_LIBS}`, both name their components one by one. Built `--as-needed`, BlindPEC keeps `video`, and the base keeps nothing of OpenCV: run 4590.
3. **The stacker stays stock.** Its `add_library` and `target_link_libraries` blocks unchanged, `${OpenCV_LIBS}` there, `find_package(OpenCV REQUIRED)` bare, the built link line and `NEEDED` the same 55 OpenCV modules, and, loaded, ostserver maps the same libraries with and without the patches, cold and warm: run 4590.
4. **Nothing is lost.** The head builds in full (the default target) with and without the patches, under `-Wl,-z,defs`, in `--as-needed` and in `-Wl,--no-as-needed -fPIC`, `ldd -r` clean on `ostserver` and every `libost*.so` (18 binaries): in OST's CI image, run 4590; and with `prove.sh image` in each `ci-build` image its `.gitlab-ci.yml` names: 22.04 (Qt 6.2.4, OpenCV 4.5.4), run 4579; 24.04 (Qt 6.4.2, OpenCV 4.6.0) and 26.04 (Qt 6.10.2, OpenCV 4.10.0), run 4549. The head builds in all three, with and without the patches. In `.gitlab-ci.yml`, the 22.04 jobs are suspended (`rules: when: never`, SUSPENDED 2026-09-17); the 24.04 and 26.04 ones are not.
5. **The behaviour.** The fifteen modules load, the fourteen OST's packages install and the dummy; `libraries` is the same with and without the patches, cold and warm, but for `startdatetime` and the order of `families`, a `QSet` whose order changes from one process to the next: run 4590.
6. **The measure.** The table above, where the gain shows and where not, checked as: fewer libraries and less PSS, warm, with no module, the inspector and BlindPEC: run 4590.
7. **The proof bites.** Without the patches, the checks of the links fail (13 of them), the same gain against the same build fails (8), and those of the stacker pass: run 4590.

## Files

| File | What |
|---|---|
| `0001-…patch` to `0003-…patch` | the patches, `git format-patch` from `05aa1ef0` |
| `upstream.txt` | the git copy of OST, the commit, their SHA-256 |
| `prove.sh` | the proof: the copy checked, `git am`, the builds, `ldd -r`, #258's proposal, then `prove258.py` |
| `prove258.py` | the links, the stacker, the identity, the measures; standard library only |
