# OST #264, phases 2 and 3 — `dummy` as a working catalogue, and the `dev-module` documentation

**Date** : 2026-11-08
**Dernière révision** : 2026-11-09
**Statut** : active — two patches for OST's `main` at `05aa1ef0`, on its base as it is, outside our series; their proofs, played by hand
**Référencé par** : `5_App/ost/README.md`

**At stake**: OST has no documentation on building a module. Its issue
[#264](https://gitlab.ostserver.fr/ost/ostserver/-/issues/264) plans to rewrite `dummy` into the
executable reference of that documentation, and `dummy` as it stands cannot be one: its event handler
has no active statement, it declares four roles at once, and its JSON teaches keys nothing reads. This
patch rewrites it: one group of properties per concept to teach, each with real behaviour behind it,
played and read back through OST's protocol.

## The base, and how to apply

The base is OST's `main` at `05aa1ef0` (`0.0.25+git94`), as `upstream.txt` pins it, with its archive's
SHA-256. Every module runs inside `ostserver` at that commit; the patch says nothing of workers or
isolation. **None of our series is needed.** On a clone at that commit:

    git am /path/to/5_App/ost/issue-264/0*.patch

| Patch | Subject | Files |
|---|---|---|
| `0001-…` | Rewrite the dummy module as a working feature catalogue | `src/modules/dummy/` (entirely), the `ostdummy` target of `CMakeLists.txt` (one line, `target_compile_definitions`), and in `src/translations/` one entry per language, the source of the module's log |
| `0002-…` | Document how to build a module, with dummy as the reference | `documentation/content/dev/dev-module/` only: replaces the obsolete stub with the section, in five languages |

The module stays out of `OST_RUNTIME_TARGETS` (`CMakeLists.txt:655`): packaging is the maintainer's
choice and every user would otherwise see it in the module list. It runs from the build tree.

## What the module shows

`CONCEPTS.md` maps each concept to its properties and its C++ functions; every row is checked to
exist. What a copy of `dummy` should take away, on the points that are easy to get wrong:

- **`autoupdate` is taught as it is**: the element flag is inert while the property has the default
  (`autodefault`); a property with `"autoupdate": false` really opts out, and the handler then decides
  (`autooff`, which refuses odd values).
- **The action button**: the base lights it on the click; the module releases it when the operation
  ends, through one helper (`releaseActions`, `releaseButton`); a start is refused while the operation
  runs; no `if (setValue(...))`; `rule` keeps the buttons exclusive, not a hand-written clear, and
  `setElt` is what carries the rule from C++.
- **The INDI callback** is `onUpdateProperty`: it has no chain to forget. It runs on the INDI client's
  own thread (`threadinfo`), so the timer's stop and the end of the capture go through a signal.
- **The constructor declares, `onAfterInit` acts.** The constructor also runs when the server only
  inspects the library: no connection, no file, no thread there.
- **The state** is `giveMeAState` and `setStateEvent`: `"ready"` ends a success and an abort; a failure ends on `"error"`, through `Dummy::endJob`.
- **Two instances**: the communication examples need a peer. Their labels differ, because the
  controller refuses two modules of the same name (`src/controller.cpp:232-241`).
- No `template`: the generic rendering is enough, and no file of the front changes.

## The proof

`prove.sh`, in OST's own CI image (the `container:` of the job `ost-bench` in
`.gitea/workflows/ci.yml`; it installs system packages), from the repository's root:

    docker run --rm -v "$PWD":/cyclops -w /cyclops "$OST_BENCH_IMAGE" bash 5_App/ost/issue-264/prove.sh

It is not a job of our CI, and our series and its bench are untouched. It takes OST at `upstream.txt`'s
commit from a git copy, checks both fingerprints, applies the patches by `git am`, then builds OST
twice in one tree, without the patches then with them: Release, linked as its Debian package links,
with `-Wl,-z,defs`, `ldd -r` on every binary. `prove264.py` then drives both builds through the
WebSocket protocol, with two instances of the module, against the INDI simulators
(`indi_simulator_telescope`, `indi_simulator_ccd`).

**The output is versioned**: `proof-output.txt` is the output of CI run **4656**, on the patch as it
is here (its SHA-256 is in the file's head). Every concept check must pass on the rewritten module and
fail on the original one, or the run exits 1. Most checks fail on the original because the property
does not exist there: the original `dummy` has none of these behaviours, and that is what its failures
show.

**What can be replayed without building**, with git and python3 alone, from the git copy of OST
(`upstream.txt` names it):

    python3 -I 5_App/ost/issue-264/check264.py --bundle /path/to/ostserver-05aa1ef0.bundle

It checks that the patch applies by `git am` on the base and on nothing else, the paths and the hunks
of `CMakeLists.txt` and of the translations, the concept table against the code, the JSON against what
OST's readers read (`libs/utils/propertyfactory.cpp`, `libs/utils/elementfactory.cpp` by element type,
`libs/utils/lovfactory.cpp`, `libs/datastore.cpp` for `p` and `globallov`), no commented-out code, no
redeclared `_image`, and `proof-output.txt` against the patch's fingerprint and against
`prove264.py`: every line must be one of the checks written there, played on the build it says.

`probe264.cpp` builds two modules of the proof only, never part of the catalogue: a bare `Basemodule`
and an `IndiModule`, for what only a deliberately wrong module can show (section 10 of the survey).

## The documentation (`0002`)

The `0002` replaces OST's obsolete `documentation/content/dev/dev-module/` stub with the documentation of how to build a module, in five languages (fr, en, de, es, it), page for page: creating a module and what to add to `CMakeLists.txt`, the module's code and life cycle, declaring properties, reacting to clients, grids, graphs and profiles, devices and INDI, talking to other modules, and the pitfalls at this commit. Every example is an extract of the rewritten `dummy`. It says what the code does where `dev-client` does not (`rule`'s default, `autoupdate`, `ee`): those gaps are in `DEFECTS.md`, and `dev-client` is not changed. The `0002` only touches `dev-module/`; it applies after the `0001`.

**Replay it**, with git and python3 alone, from the git copy of OST (`upstream.txt` names it):

    python3 -I 5_App/ost/issue-264/check264doc.py --bundle /path/to/ostserver-05aa1ef0.bundle

Exit 0, and no difference with `check264doc-output.txt`, means: the two patches apply by `git am`; the `0002` touches only `dev-module/`; every page exists in the five languages with the same headings at the same levels and identical code blocks, no version copying the English; every code block with a `title` is found as is in the file it names, modulo line indentation; every property, element, function or path cited exists in the patched tree; every concept of `CONCEPTS.md` has its section, with its keys and functions, in every language; no vocabulary of our project. Each family of check is also played on a deliberately broken copy and must fail (`[selftest]` in the output).

**The site builds**: `hugo264.sh` builds `documentation/` with the theme vendored in OST's repository, at the Hugo version OST's documentation job uses (`CI/doc.yml`: 0.122.0, taken from its release, checked by SHA-256), and `check264doc-hugo.txt` records the Hugo version, the runner's run and the pages generated for `dev-module` per language. The `0002` does not change the code, so the build of `prove.sh` (which plays the `0001`) is not played again for it.

## The newcomer test (`newcomer/`)

Each tour starts a fresh agent, in a jail that shows it only OST's tree with the two patches, and asks it to build a new trivial module from the documentation. `newcomer/REPORT.md` lists every confusion in the agent's words and what was done with it; four tours were played. `run-tour.sh` launches a tour, `statement.en.txt` and `statement.fr.txt` are its statements, `reads.py` extracts the files read from a trace, `play.sh` and `play.py` build the agent's module with the commands of `new-module` and drive it through the protocol on the runner. Each `newcomer/tour-N/` holds that tour's statement, its file list, its reduced trace, the module, the `CMakeLists.txt` change, and `play-output.txt`.

## What it found

`SECTION10.md` answers the points the survey read but did not run; `DEFECTS.md` lists what was found
wrong in OST, with its proof, none of it corrected here. Two of them take the server down: a miss of
`getProperty` followed by a full dump, and `setStateEvent` on a module without `signals`.

## Files

| File | What |
|---|---|
| `0001-…patch` | the patch, `git format-patch` from `05aa1ef0` |
| `0002-…patch` | the documentation, `git format-patch` on top of the `0001` |
| `upstream.txt` | the base commit, its archive's SHA-256, the git copy of OST and its SHA-256 |
| `CONCEPTS.md` | the concept table: properties and functions |
| `SECTION10.md` | the answers to section 10 of the survey |
| `DEFECTS.md` | what was found wrong in OST, not corrected here |
| `prove.sh` | the proof: OST taken from the copy, `git am`, the two builds, `check264.py`, `prove264.py` |
| `prove264.py` | the runs and their checks; standard library only |
| `check264.py` | the checks of the `0001` that need neither a build nor OST's toolchain |
| `probe264.cpp`, `probe264.json` | the probe modules and their properties |
| `proof-output.txt` | the output of CI run 4656 |
| `check264doc.py` | the checks of the `0002`, with their self-test; git and python3 alone |
| `check264doc-output.txt` | its output, against which a replay is compared |
| `check264doc-hugo.txt` | what Hugo built for `dev-module`, per language, on the runner |
| `hugo264.sh` | that Hugo build |
| `newcomer/` | the newcomer test of the documentation: `REPORT.md`, its scripts, one folder per tour |
