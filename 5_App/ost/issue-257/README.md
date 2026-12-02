# OST #257 — the module libraries' descriptions kept in the database

**Date** : 2026-11-03
**Dernière révision** : 2026-11-04
**Statut** : actif — deux patchs pour la branche #257 d'OST, sur sa base telle quelle, hors de notre série ; leur preuve, jouée à la main
**Référencé par** : `5_App/ost/README.md`

**At stake**: at every start, ostserver loaded every installed `libost*.so` to read its
description, and never unloaded it (`Controller::checkModules()`): each library, and everything it
links, stayed mapped for the whole life of the process, modules configured or not. OST's issue
[#257](https://gitlab.ostserver.fr/ost/ostserver/-/issues/257) asks for the descriptions to be kept,
and read again only when a library changes or on demand. Gilles (Gehelem) opened a branch for it and
asked for an attempt there: « le boost au démarrage je l'ai depuis longtemps en tête, pour faire le
scan des libs seulement 1 fois, ou à la demande, et les monter en BDD ». These two patches are that
attempt, for him to read and merge as they are. Nobody pushes them to OST's forge but the human.

## The base, and how to apply

The base is the head of OST's branch
`257-cache-discovered-module-library-descriptions-on-disk-instead-of-reloading-every-module-at`,
`d01f60e2` (`main` at 0.0.25), as `upstream.txt` pins it, with its archive's SHA-256. **None of our
series is needed**: the patches apply to OST as upstream ships it, where every module runs inside
ostserver.

    git clone https://gitlab.ostserver.fr/ost/ostserver.git && cd ostserver
    git checkout 257-cache-discovered-module-library-descriptions-on-disk-instead-of-reloading-every-module-at
    git am /path/to/5_App/ost/issue-257/0*.patch

| Patch | Subject | Files |
|---|---|---|
| `0001-…` | Keep module library descriptions in the database, rescan on MR (#257) | `src/controller.cpp`, `src/controller.h`, `libs/dbmanager.cpp`, `libs/dbmanager.h`, `libs/model/element/common.h`, `src/db.sql` |
| `0002-…` | Document MR and the module libraries kept in the database (#257, 5 languages) | `documentation/content/dev/dev-client/client-messages.*.md`, `controller.*.md` |

They follow OST's own way: the subject and body of Gilles' recent commits on `main`, a `Changelog:`
trailer, the code laid out as the files around it (OST has no style file), the documentation in its
five languages as `YK` was (`c5ad29cd`, `d3daf0c9`). They touch neither `debian/`, nor the version,
nor OST's CI: Gilles keeps those himself.

## What they change

- **The descriptions are in `ost.db`**, in a new table `MODULELIBS`: the library's path, size and
  mtime, the server's version (`Githash` and `Gittag`), and the description. At a start, a library
  whose four keys match its row is not loaded: its description comes from the row. A library that is
  new, whose size or mtime moved, or whose row was written by another version of OST, is loaded and
  read as before, and its row written again; a row whose library is gone is removed. The version is in
  the key because a package's files can keep their size and mtime across rebuilds
  (`SOURCE_DATE_EPOCH`), and because a description carries the git fields of `libostbasemodule`,
  which a module's mtime does not see.
- **The database, not a file.** #257, written by an automated account, suggests « a small cache
  file »; Gilles asked for the database, and his word decides. The commit says so.
- **The description is stored with `QDataStream`**, not as JSON, so that it comes back as the very
  `QVariantMap` it was: `startdatetime` stays a `QDateTime`, `families` a `QStringList`. That matters
  for the second consumer #257 points to: `_availableModuleLibs` is also what `loadModule()` gives
  every module it creates.
- **A library read for its description is unloaded** right after (`QLibrary::unload()`); a module
  a configuration loads later loads its own library again, as it did. **But on that start the module
  libraries stay mapped**, measured: the start that reads the descriptions (the first one, or after a
  change) maps them as before, and only the starts after it load none (criterion 7,
  [the cold start](#the-cold-start)). The `unload()` stays: it is right, costs nothing, and frees a
  library the loader agrees to unmap. Unloading is safe for every module of 0.0.25: the stacker starts
  four threads in its constructor, but its destructor stops and joins them; the planner and focus
  register their resources, which their library's own static destructor unregisters.
- **`MR`**, a new client command, `{"MR": {}}`: reads every library again, whatever the database
  says, then publishes `controllerdata.libraries` anew — #257's « reload module list », for a library
  installed or replaced while ostserver runs. It goes through the protocol, like `ML` and `MK`; no
  button in the front: the front is Gilles', and he will say whether he wants one. `MR` is appended at
  the end of `ExtEvType`, so no existing value moves.
- **An existing `ost.db`** (made by 0.0.25 or before) has no `MODULELIBS`: `db.sql` only ever ran on
  a new database. `DBManager::dbInit()` now runs, on an existing database, `db.sql`'s
  `CREATE TABLE IF NOT EXISTS` statements, and only those — never its demo rows. On a 0.0.25
  database it creates `MODULELIBS` and changes nothing else (criterion 8); on an older one it would
  also create any other table added since (`INDICONFIGURATIONS` was added the same way, `275b9a4c`,
  and existing databases never got it).

**What is wanted as it is**: a module that crashes while it is described still takes ostserver
down — in 0.0.25 that is true of every module, all inside ostserver; it is not #257's subject. And
`startdatetime`, in `libraries`, is now the time the description was read, which on a warm start is
an earlier start's: it was the time of the probe before as well, an instance created and deleted at
once, and nothing reads it in `libraries` (the front shows a *loaded* module's own, which does not
change).

## The proof

`prove.sh`, in OST's own CI image (the `container:` of the job `ost-bench` in
`.gitea/workflows/ci.yml`; it installs system packages), from the repository's root:

    docker run --rm -v "$PWD":/cyclops -w /cyclops "$OST_BENCH_IMAGE" bash 5_App/ost/issue-257/prove.sh

It is not a job of our CI, and our series and its bench are untouched: it fetches OST at
`upstream.txt`'s commit and checks it, applies the patches there by `git am`, then builds OST twice
in one tree exported from that commit, without the patches then with them: Release, as OST's CI
builds, and linked as its Debian package links (`debian/rules`: `-Wl,--no-as-needed -fPIC`), with
`-Wl,-z,defs`; `ldd -r` then checks every binary. Both builds carry the same version strings (the
tree is not a git checkout: `generate-version.sh`'s fallback), so that their descriptions can be
compared. Each install holds ostserver and the fourteen modules OST's packages install
(`OST_RUNTIME_TARGETS`); the dummy module, which they do not install, is the library the proof adds
and removes; `probe257.cpp`, a module of the proof only, writes with their types what a module
loaded for real receives. Then `prove257.py` plays both builds side by side, through the protocol
(`../ost_client.py`) and `/proc`, on a database ostserver made without the patches. `OST257_ONLY`
picks parts (`database`, `identity`, `invalidation`, `measures`).

The checks of criteria 3 and 5 are played on both builds: they must pass with the patches **and fail
without them** — the proof bites, or `prove257.py` fails.

## What proved it

**Trial run 4144** (the patches and the proof as they are here, every check passed; OST's image `ci-build@sha256:16067664…`, INDI
2.2.4, Qt 6.10.2, OpenCV 4.10.0; the runner's x86-64), `prove.sh` as above:

1. **They apply**: `git am` of both patches on `d01f60e2`, no conflict.
2. **They build**: OST without them in 120 s, with them in 111 s (the same tree, again), Release,
   `-Wl,--no-as-needed -fPIC -Wl,-z,defs`; `ldd -r` finds no undefined symbol in ostserver, OST's two
   libraries and the fifteen modules, either build.
3. **Warm cache, no module configured**: ostserver maps **no** `libost<module>.so`; without the
   patches it maps all fourteen installed, in the same run.
4. **The same description**: `libraries` is the same with and without the patches, on a cold and a
   warm cache and after `MR`, but for `startdatetime`; what a module loaded for real receives is the
   same map, every value of the same type (`startdatetime` a `QDateTime`); the fourteen modules
   loaded together give the same dump (their properties and infos) with and without the patches,
   cold and warm.
5. **Invalidation**: a second start reads no library; the dummy library added is the only one read,
   a module replaced (a new file, same bytes) the only one, a row of another OST version the only one;
   the dummy removed is no longer published and leaves no row, and no other is read.
6. **`MR`**, while ostserver runs: a library added meanwhile appears, all fifteen are read again, the
   descriptions are the same. Criteria 5 and 6 fail without the patches (8 of their checks): the
   proof bites.
7. **Cold cache**: the fourteen module libraries, and Qt Scxml and Qt StateMachine, which some of
   them link, stay mapped after `unload()`, because each defines `STB_GNU_UNIQUE` symbols:
   [the cold start](#the-cold-start).
8. **A 0.0.25 database**: the patched ostserver adds `MODULELIBS`, one row per library, and nothing
   else — every other table's schema and rows unchanged; ostserver without the patches starts again
   on it and publishes the same libraries.

The measures, median (lowest–highest) of 3 starts, each read 5 s after the first dump; no INDI server
(`--indiserver=N`); built as the Debian package links (`--no-as-needed`, which is why ostserver maps
over 400 libraries with or without modules: `libostindimodule` pulls OpenCV's closure in):

| ostserver | Configured | Cache | `libraries` published | checkModules() | Libraries mapped | of which modules' | On disk, MB | PSS, kB | anonymous, kB |
|---|---|---|---|---|---|---|---|---|---|
| without the patches | none | — | 0.41 (0.40–0.52) s | 0.13 (0.12–0.13) s | 445 | 14 | 671 | 120 619 (120 556–121 483) | 31 860 |
| with the patches | none | cold | 0.42 (0.41–0.56) s | 0.18 (0.17–0.20) s | 445 | 14 | 672 | 123 245 (120 756–123 572) | 31 852 |
| with the patches | none | warm | **0.25** (0.22–0.25) s | **0.00** s | **429** | **0** | **624** | **119 770** (119 496–120 103) | **31 184** |
| without the patches | the navigator | — | 0.44 (0.38–0.45) s | 0.12 (0.12–0.12) s | 445 | 14 | 671 | 121 615 (120 625–121 625) | 32 144 |
| with the patches | the navigator | cold | 0.47 (0.45–0.47) s | 0.18 (0.17–0.18) s | 445 | 14 | 672 | 123 585 (123 569–124 305) | 32 160 |
| with the patches | the navigator | warm | **0.30** (0.29–0.31) s | **0.00** s | **430** | **1** | **627** | **120 047** (119 976–120 127) | **31 556** |

(Without the patches the cache is irrelevant: the table gives its warm starts; its cold ones are the
same within 1 %.) A warm start maps 16 libraries less — the fourteen modules, Qt Scxml and Qt
StateMachine — 47 MB on disk and 0.7 MB of anonymous memory less, and publishes `libraries` 0.16 s
sooner; with the navigator configured, its library alone. The cold start reads the fifteen
descriptions and writes their rows in 0.05 s more than before (`checkModules()`, each `DBManager` call
opening and closing the database as the others do), lost in the noise of the time to `libraries`.
Threads: 12 in every case.

The libraries mapped, the size on disk and the anonymous memory are the same in the earlier trial of
the same code, run 4118; PSS is not: it splits the pages shared with the runner's other processes,
and moves with them. The warm start's PSS gain is 0.8 MB here (1.6 MB with the navigator), 4.0 MB in
run 4118 (147 554 kB against 143 537 kB), and the cold start's latency there was 0.15 s more than
before. The count and the bytes of the libraries are the measure that holds.

### The cold start

What is measured (run 4144, as in run 4118): a cold start maps exactly what a start without the
patches maps — 445 libraries, the fourteen modules among them — although each was unloaded after its
description was read. The warm start after it maps none.

Why, measured in the same run (`unloading`, in the part `measures` of `prove257.py`): glibc marks
NODELETE, and never unmaps, an object that defines an `STB_GNU_UNIQUE` symbol, and GCC gives that
binding to the static members of inline templates, which Qt's metatypes are
(`QtPrivate::QMetaTypeInterfaceWrapper<T>::metaType`, `QMetaTypeForType<T>::name`). Every one of the
fourteen module libraries defines some (`readelf --dyn-syms`: 5 for the INDI panel to 24 for the
stacker), and each stays mapped after a bare `dlopen` then `dlclose` outside OST; libnova, a C
library without any, is unmapped by the same `dlclose`. Qt Scxml and Qt StateMachine follow the
modules that link them. Nothing in OST's code can lift it: only building the modules with
`-fno-gnu-unique`, which is a choice of OST's build, not of #257. So criterion 7 is met by its
second branch: the libraries stay loaded on that start, and this note says why, measure at hand. The
`unload()` stays, for a module built without unique symbols.

## Files

| File | What |
|---|---|
| `0001-…patch`, `0002-…patch` | the patches, `git format-patch` from `d01f60e2` |
| `upstream.txt` | OST's forge, the branch, the base commit, its archive's SHA-256 |
| `prove.sh` | the proof: OST fetched and checked, `git am`, the two builds, `ldd -r`, then `prove257.py` |
| `prove257.py` | the runs and their checks, the measures; standard library only |
| `probe257.cpp` | the probe module: what a module loaded for real receives, with its types |
