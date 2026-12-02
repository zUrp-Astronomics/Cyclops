# L22 — the module libraries' descriptions, upstream's !286

**Date** : 2026-11-11
**Dernière révision** : 2026-11-23
**Statut** : fusionné dans l'amont — le lot L22 de la série d'OST, les deux commits de #257 qu'OST a fusionnés par !286, est dans la base depuis `e2f899ba` (merge `d2a08f4b`), `2579a243` depuis #613 : exclus de la série, ce README reste comme son histoire et ses mesures
**Référencé par** : `5_App/ost/README.md`, `5_App/ost/upstream-patches/index.txt`, `5_App/ost/upstream-patches/05-core-module-boundary/README.md`

ostserver keeps the description of each installed module library (`getModuleInfo()`, published as
`controllerdata.libraries`) in its database, in a new table `MODULELIBS`, and reads a library again
only when it is new or has changed (its size, its modification time, the server's version); a client's
`MR` reads every library again. This lot is **upstream's own**: the two commits of our #257 (OST's
issue 257), which Gehelem merged into OST's `main` by !286, imported as OST has them, on top of the
series — so that L5.4, the probe out of ostserver, is written on the cache as upstream has it. When our
base moves past !286, both are in the base and become two `excluded` lines of the index.

**Merged upstream, in the base since #545.** The series' base is `2579a243`, OST's `main` of
2026-11-22, since #613, `e2f899ba`, OST's `main` of 2026-11-11, before; both hold the merge `d2a08f4b` (!286) and in it `681164ed` and `5a48232c` under their own
ids: the index excludes L22.1 and L22.2 by them, their two files are gone from this directory, the
lot's line stays in the index and its identifiers are reserved. L5.4, written on the cache, now needs
the base's and declares no dependency on L22.1. Below, the import and its measures as they were, on
`869b8783`.

## Origin

| | |
|---|---|
| Forge | `https://gitlab.ostserver.fr/ost/ostserver.git` |
| Merged | into OST's `main` by merge request !286, its merge commit `d2a08f4b9aeffe529a83617e0c72e4c93368f625` (2026-11-06 08:08 UTC), « Merge branch '257-cache-discovered-module-library-descriptions-on-disk-instead-of-reloading-every-module-at' into 'main' » |
| Read from | the workshop's second copy of OST, `ref/ost/amont/ostserver-05aa1ef0.bundle` of the branch `workshop` (OST's `main` to `05aa1ef0`, SHA-256 `8fdb4913…079cfb`; the workshop's `ref/ost/README.md`, « La copie git d'OST »). The bench keeps its own copy, `ostserver-d01f60e2.bundle`, and its base `869b8783` (`upstream.txt`): it holds neither commit, which come only as these two files |
| The two commits | two of the forty !286 merged: the others are Gehelem's branch 257 and a merge of `main` into it, not in this lot |
| The same diffs | `5_App/ost/issue-257/0001-…` and `0002-…`, the package sent to Gehelem, carry the same changes (the same `git patch-id --stable`: `1f714374…` and `482be01e…`) under another author; that package is left as it was sent |

## The commits

| Patch | Upstream | Author | Subject | What the import changed |
|---|---|---|---|---|
| L22.1 `01-module-library-descriptions-in-the-database` | `681164ed` | Ti nicO | Keep module library descriptions in the database, rescan on MR (#257) | nothing |
| L22.2 `02-module-library-descriptions-documented` | `5a48232c` | Ti nicO | Document MR and the module libraries kept in the database (#257, 5 languages) | nothing |

Each file is `git format-patch` of the upstream commit itself (its first line names `681164ed`, `5a48232c`),
its author, its date and its message as OST has them, without `Lot:` nor `Depends on:`: the index holds
its lot and its dependencies (L22.1 none, L22.2 L22.1). Both commits were written on `d01f60e2` (0.0.25);
they apply on our base, alone, at every position of the series and on top of it, without a change, which
`series.py prove` proves at every run. So no note is added to their messages, unlike L9's (`5_App/ost/README.md`,
« An upstream commit, imported »): a message that says nothing was changed would be a message rewritten.

## What changes for the user

- **The later starts read no library**: ostserver publishes the descriptions its database keeps, and no
  module library comes into its memory, nor what they link (OpenCV, StellarSolver, wcslib, gsl, Qt Widgets,
  Qt Scxml...). The first start, a start after a library changed and an `MR` still read every library they
  need — in ostserver itself with this lot alone, by a probe of its own with L5.4.
- **`MR`** (`{"MR": {}}`, `ExtEvType::MR` at the end of the enumeration): every library read again, then
  `controllerdata.libraries` published anew; the one change to the client protocol, upstream's.
- **A base created before** gets the table at its next start: `dbInit()` plays `db.sql`'s `CREATE TABLE IF
  NOT EXISTS` statements on an existing base too, never its rows.

## What the bench measures

The bench's seed is a first start of ostserver on a base it creates (`ost_bench.py`, `seed()`); each part copies
that base (`fresh_run()`). With this lot, that first start writes the `MODULELIBS` rows of the build's libraries,
so **every part of the bench starts warm**, and ostserver no longer loads a module library at any of them. Measured
on the whole bench, the series without L5.4 and L5.11 (trial run 4818, job `import`, 2 593 s): two expectations
move, and only for ostserver, in the commit that adds this lot:

| Expectation | Before the lot (trial run 4872, job `without-l22`) | With it (run 4818, job `import`) |
|---|---|---|
| `nominal.libraries.ostserver` | OpenCV's core and imgproc, avahi's client, StellarSolver, wcslib, gsl, Qt Widgets, Qt WebSockets, Qt Xml, the platform plugin | avahi's client, Qt WebSockets, Qt Xml, the platform plugin |
| `links.libraries.ostserver` | the same ten | the same four |

Every other observation of the bench is as it was (the job's other failures were the part `probe` and
`envelope.version`, which L5.4 moves). The workers map what they mapped.

**The red proof of the import** (trial run 4872, job `without-l22`: the series without L22.1, and so without
L22.2, L5.4 and L5.11, which need it, against the expectations delivered; the parts `nominal`, `links` and
`probe`, the documentation's check kept from stopping the job, its own red proof being the job `red-l222` below): the job is red on **the second start**, the
seed being the first: `nominal.libraries.ostserver` and `links.libraries.ostserver` are the ten libraries of
« Before the lot » above, OpenCV's core and imgproc, StellarSolver, wcslib, gsl and Qt Widgets among them, where
the expectations say four; nothing else of those two parts moves. And `probe.added`: the planner's library,
copied beside ostserver while it runs, is not published after an `MR` (no scan: ostserver reads no `MR`), nor
written (`MODULELIBS` does not exist: « no such table »).

**With the import and without L5.4** (trial run 4872, job `without-l54`: the series without L5.4 and L5.11, the
part `probe`), each of the three things the lot does, observed:

| | Observed |
|---|---|
| a first start writes a row per library | the cold start, nine libraries installed (the planner held back): nine rows in `MODULELIBS`, each the reference's description (`probe.cold.descriptions_differ`: `{}`), read in ostserver, which maps the nine libraries after it |
| a later start maps no module library | the warm start on the base the first wrote: each library said known from the base (« found library <path> (known) », run 4880, job `without-l54`), no module library mapped in ostserver, and of the watched only avahi's, Qt WebSockets, Qt Xml and the platform plugin (`probe.warm`), 0.3 s to answer; `controllerdata.libraries` the reference's |
| a library added while ostserver runs appears after `MR` | the planner's library copied beside it: not published nor written before the `MR`, published and written after it, its description the reference's (`probe.added`) — ostserver then maps the ten |

The first start, with this lot alone, still loads every library in ostserver, and `unload()` unmaps none
(DOSSIER-257, [F9]); and a library whose module crashes as it is created takes ostserver down at each start
(SIGSEGV, run 4872). That is L5.4's ([L5's README](../05-core-module-boundary/README.md#the-probe-out-of-ostserver-l54)).

The import itself is proved by `series.py prove` at every run: the index, each patch alone on the base (L22.1)
and on its dependency (L22.2), each at every position (L22.1 declares none), the series stacked. Its
documentation, L22.2, is checked by `tests/envelope_doc.py` once the series is applied, before the build: `MR`
and `MODULELIBS` named on the client messages' page (`documentation/content/dev/dev-client/client-messages.<language>.md`)
in each of the five languages. Without L22.2 (trial run 4880, job `red-l222`, `bench.sh source` on the series
without it): the job stops there, « MR, MODULELIBS not named » on `client-messages.de.md`, `.en`, `.es`, `.fr`
and `.it`.

## Readers outside the series

- `4_Firmware/image/br2-external/board/zero2w-ostlite/post-build.sh` (lines 18 to 21, 94 to 104) creates the
  image's `ost.db` by running `ostserver` under qemu when the image is built: with this lot, that start writes
  the `MODULELIBS` rows of the image's libraries, keyed by their paths, sizes, modification times and the
  server's version; a card then starts warm as long as those are the image's. Not changed here (outside
  `5_App/ost/`).
