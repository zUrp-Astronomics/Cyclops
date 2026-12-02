# L15 — the front on demand

**Date** : 2026-11-06
**Dernière révision** : 2026-11-23
**Statut** : actif — le lot L15 de la série d'OST : une page ne charge que sa coquille, puis chaque écran de module et ses bibliothèques à leur première ouverture, sans qu'aucun écran change ; sept patchs, leur preuve dans un navigateur, la mesure M9
**Référencé par** : `5_App/ost/README.md`, `5_App/ost/upstream-patches/index.txt`

**Its base**: `2579a243`, OST's `main` of 2026-11-22, since #613 ([the move](../../README.md#the-move-to-2579a243)). On `2579a243`: L15.4, L15.5 and L15.7 apply without change, L15.6 by 3-way (`front/js/views.js`). **L15.1, conflict resolved** (`front/js/app.js`, `renderContentNow()`: the notice removed with the base's logs panels, `7edbf9ac`). **L15.2, conflict resolved**: the same functions moved into `js/sky-screen.js` as the base has them now (`aa1a7f63` among others), with the same imports and the same comment changed, the move played by a script on the base's `navigator.js` that gives L15.2 again on `e2f899ba`'s. **L15.3, conflict resolved** (`front/js/templates/focus.js`, the base's import of `buildFocusControlsPanel`, `a9d427ce`, kept first).

**From #545 to #612**, its base was `e2f899ba`, OST's `main` of 2026-11-11 ([that move](../../README.md#the-move-to-e2f899ba)); the lot was written and measured on `869b8783`, and its measures below say so. On `e2f899ba`: L15.4 and L15.5 apply without change, L15.3 and L15.7 by 3-way. **L15.1, conflict resolved** (`front/js/app.js`, `front/js/templates/index.js`): the screen is awaited on the focused backend's client of the base (#256, `ab151ede`; `getDisableTemplates(backendId, …)` and the layouts by backend, `fb564129`), and the GlobalDatastore's screen (`cc6b6565`) is a loader of the registry like the others; its dependency on L9.23 removed (the stacker's screen is the base's, `9d195676`). **L15.2, conflict resolved** (`front/js/templates/navigator.js`, `front/js/sky-screen.js`): the planetarium moved as `fb564129` left it — its display and mosaic settings by backend and module, `perInstanceKey()` exported for the search's catalogues, which stay in `navigator.js` — and the sensor's image read at `client.mediaBaseUrl` (#256), `render.js`'s `getMediaBaseUrl()` gone. **L15.6, conflict resolved** (`front/js/views.js`): the cards of #256 kept (their backend's id, `onSelect(backendId, name)`), their width known before their screen.

**At stake**: at each page, the Pi serves 1 837 374 bytes, among them 667 257 of planetarium that serve
nobody who does not open it, and each construction of the sky transfers and parses 5.4 MB again (the
workshop's study A2, `etudes/2026-10-31-atomisation-ost-front-distribution.md`, § 4.4 and § 5). This lot is also
what L14 (the planetarium without a navigator) and L18 (a core without its face) need.

## What changes for the user

- **Nothing on screen.** The same screens, the same panels at the same places, the same cards on the home
  page, the same defaults: the sky's default depth stays `deep` although `light` would weigh 4 MB less, a
  question left to Gehelem (below).
- **A page opens with less**: 832 436 bytes instead of 1 837 374, 516 311 instead of
  883 209 after gzip ([M9](#m9-before-and-after)). A screen comes at its first opening.
- **A sky opened again asks for nothing**, whatever rebuilt it, and a depth already seen neither.
- **One thing is new, and only when something is wrong**: a screen that cannot be loaded shows the generic
  view with a message, where a page used to stay blank when any file of the front was missing.
- While a screen is on its way, a module's view is empty: on the Pi's Wi-Fi the navigator's 670 KB take a moment
  at their first opening. There is no spinner: a change on screen, which this lot does not make.

## The patches

| Patch | File | Subject | Depends on | Its proof red |
|---|---|---|---|---|
| L15.1 | `01-screens-on-demand.patch` | front: load each module screen on demand | — (L9.23, the stacker's screen, in the registry (on `869b8783`; in the base on `e2f899ba`, `9d195676`)) | criterion 2, run 4555, head `e4ab63b` |
| L15.2 | `02-sky-screen.patch` | front: move the planetarium into a screen module of its own | — | criterion 7, run 4555, head `e4ab63b` |
| L15.3 | `03-chart-libraries-on-demand.patch` | front: load Chart.js with what draws a chart | — | criterion 8, run 4555, head `e4ab63b` |
| L15.4 | `04-sky-catalog-kept.patch` | front: keep the sky's catalogue in the page | — | criterion 9, run 4555, head `e4ab63b` |
| L15.5 | `05-gzip-static-files.patch` | packaging: compress the front's text files in the site nginx serves | — | criterion 11, run 4555, head `e4ab63b` |
| L15.6 | `06-home-cards-from-screens.patch` | front: take the home cards from their screens on demand | L15.1 (the registry's `load()`) | criterion 1, run 4555, head `e4ab63b` |
| L15.7 | `07-zeroconf-native-only.patch` | front: leave Capacitor and zeroconf to the native app | — | criterion 10, run 4555, head `e4ab63b` |

Each patch applies alone on the base and the closure of its dependencies, stacked with the series and, those
without a dependency, at every position (`series.py prove`). L15.3, L15.4, L15.5 and L15.7 work without L15.1; they
bring their gain only with it, L15.2 and L15.6, since a screen in the page's static closure pulls all it imports.
The proof red: the proof plays the criterion a patch holds on the series without that patch (L15.1's without L15.6
too, which needs it), in the same run, against the same nginx and the same ostserver.

Five criteria hold no patch of their own, or more than the patch can show: the proof breaks a line of the lot, on the
whole series, and the criterion has to turn red (same run 4555, head `e4ab63b`): the render's token (`token === contentToken`,
criterion 4, « an older screen built the inspector's view again »), the module's switch (`!getDisableTemplates`, criterion 3),
the failure's notice (criterion 5), a card's width (`HOME_HORIZONTAL_COLUMNS`, criterion 6), a dynamic import M9 cannot
follow (criterion 12).

**How it is made.**

- **The registry** (`templates/index.js`) is a table of `import()` with `has()`, `loaded()` and `load()`.
  `renderContentNow()` (`app.js`) reads a screen's `DOCKED`, `PANEL_LAYOUT` and `mount` before anything is mounted:
  a screen that has not arrived makes it wait, and return, and it runs again when the screen arrives. Each render has
  a token, and only the last one's screen renders: that is what keeps a fast switch from mixing two screens.
- **The sky** (`js/sky-screen.js`) holds `buildSkyDome()`, the display settings and the mosaic definition, moved as
  they are. It still reads a navigator's properties (`mountposition`, `location`, `image`), through the module name it
  is given: L14's. Against the synthesis (L15.2, « when a source of position exists »): that source is L14; here the sky
  stays on the navigator's screen, in a module apart, ready for it (the architect's decision 4).
- **Chart.js** (`js/chart-libs.js`) remains two classic scripts, in their order, added once. The focus, guider and
  monitor screens wait for them at their load (a top-level `await`), before their conditional registrations:
  **the browsers this asks for are Chrome and Android's WebView 89, Firefox 89, Safari 15, all of 2021.**
  `imagelayer.js`, reached from the shell, asks for them when a histogram has values *and* is on screen.
- **Native or not** (`js/platform.js`) reads what Capacitor itself reads, the bridge the native shell injects before any
  script, so that `isAvailable()` needs no import. Proved against Capacitor's own answer, in both cases.
- **The catalogue** (`sky-catalog.js`) is kept by file; a file that failed is forgotten, and asked for at the next
  construction. `mw.json` is no longer part of `loadCatalog()`: the first render that shows it asks for it.
- **gzip**: in the `location /` of the site `cmake/cpack/complete/postinst` writes, the one that is installed
  (the architect's decision 5), for CSS, JavaScript and JSON at nginx's default level, index.html with them
  (nginx's `text/html`, always). **`ostserver.nginx`, that nothing installs, and the examples
  `arch/ostserver-complete.install:54` and `cmake/cpack/rpm/post-complete:35` stay without gzip** (out of the lot).

## What the shell keeps

Criterion 1: what a first page asks for of `js/templates/`, and what was left in the shell by the decision « the
split follows the screens, no finer »:

| File | Bytes | Why it stays |
|---|---:|---|
| `js/templates/index.js` | 2 189 | the registry: the only file of `js/templates/` the shell needs |
| `js/wizard.js` | 34 708 | imported by `views.js` for the setup wizard: not split (decision 3) |
| `js/credits.js` | 6 748 | imported by `app.js` for the credits' dialog: not split (decision 3) |
| `js/chart-libs.js` | 1 166 | the histogram of `imagelayer.js` is reached from the shell |
| `js/platform.js` | 590 | `app.js` asks it at load whether to offer Discover |

## M9, before and after

`measures:m9` ([the bench's README](../../README.md#m9-what-the-front-serves)), run 4555, head `e4ab63b`, on the tree
the build prepares for the package. Before is the series without the lot, by the same function, in the same run.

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

**The gap with A2.** A2 gives 782 743 bytes after the lot, the scoper recalculated about 822 803, 40 060 more, without
finding why. **Its cause: A2's « 13 remaining files » (`etudes/…-front-distribution.md`, line 793, « 362 260 octets de
JS ») leave out `js/wizard.js` (34 708) and `js/credits.js` (6 748), and count `js/templates/index.js` (1 396)**:
34 708 + 6 748 − 1 396 = 40 060. Among the 39 files of the closure, with those that have to be there, this is the only set
of 13 that gives 362 260 and makes sense (the six other arithmetical solutions, with the seven files that have to be there, name screens
or `sky-*`). `views.js:23` and `app.js:12` import both statically: they are in the closure, and this lot does not split them
(decision 3). The scoper's 822 803 leaves out the registry, which a page does need.

From 822 803 + 1 396 to the 832 436 measured: the 8 237 bytes of the lot's own code in the files the page keeps, measured file by file by the proof: `js/app.js` + 2 064 (the wait for a screen, its token, the notice), `js/i18n.js` + 2 036 (the lot's messages, in five languages), `js/imagelayer.js` + 1 368 (the histogram asking for Chart.js), `js/chart-libs.js` + 1 166 and `js/platform.js` + 590 (new), `js/templates/index.js` + 793 (the table of `import()`), `js/views.js` + 606, `css/panels.css` + 336, `index.html` − 722 (two `<script>` less). Their sum is the gap, to the byte: A2 computes on the tree before the lot, and counts neither these lines nor the scripts' removal.

**A2 is a calculation on the tree, without a browser; this measure is compared with one.** The proof's criterion 12
checks that the files M9 counts for a page are exactly those a real page asks for, and that what nginx sends for
them is within 3 % of what M9 computes with `zlib` at level 1 (run 4555: 516 336 bytes against 516 311).

## The proof

    docker run --rm -v "$PWD":/cyclops -w /cyclops "$OST_BENCH_IMAGE" bash 5_App/ost/tests/front_proof.sh

(`OST_BENCH_IMAGE`, the `container:` of `ost-bench` in `.gitea/workflows/ci.yml`; on the forge, a trial: a workflow that
runs this script, `on: workflow_dispatch`, in that image; never a job of `ci.yml`.) It builds OST as the bench does, the
fifteen modules and the front as the package installs it included; installs nginx, Playwright 1.64.1 and its
headless Chromium; plays `front/package.json`'s `prepare-www`; then:

1. **a real nginx on the site**: `tests/front_proof.py` extracts from `cmake/cpack/complete/postinst` the heredoc that
   writes `/etc/nginx/sites-available/pilost` and installs it as it is, on the tree proved, checked identical to
   the tree the package installs;
2. **a real ostserver**, by the bench's own `Bench`: the configurations `m6-all` (the fifteen modules, on OST's eight
   simulators), `m6-core` (none), `m6-navigator`;
3. **the screens before the lot**, recorded on the series without L15: each screen's panels, positions, quick navigation,
   docked state, the home's cards. The lot is compared with that, not with an idea of it;
4. **the twelve browser criteria**; each assertion names its own;
5. **each patch out and each line broken**, as said above: the proof fails if one of those does not turn its criterion red.

**Simulated, and only that**: the values of the charts' grids, on top of the page's real WebSocket (`Session.inject`:
the simulators reach no V-curve in the time of a proof; the modules, their properties and the histogram of the shot are
real); the CDS behind nginx (a local TLS server under the name `proxy_pass` names, so that nginx's real proxy and cache
are played); the native bridge of criterion 10. **Not played**: a real Android, [below](#what-is-not-played).

**The result by criterion**, run 4555, head `e4ab63b`, Chromium headless shell 156.0.8078.4 on the runner's x86-64:

| Criterion | Result | What it saw |
|---|---|---|
| 1. The first page | PASS | 23 files asked for; of `js/templates/`, only `index.js`; no sky, no Chart.js, no Capacitor, no zeroconf |
| 2. Each screen at its opening | PASS | the twelve screens, each asked for once at its opening and not at the second; panels, positions and quick navigation equal to the baseline's; `indipanel` docked, 0 panels |
| 3. The fallback | PASS | `meteo`, 6 generic panels; `focus` switched off, 9 generic panels; neither asks for anything; the switch released, `focus.js` arrives and shows. Red: the switch's test out of `wanted` |
| 4. Fast switches | PASS | navigator and guider held, the inspector chosen, then the two released in the worse order: its three panels (`actions`, `image-stats`, `maps`) are the same nodes, no sky; the last one chosen still on its way shows when it arrives. Red: the render's token removed |
| 5. A screen that does not load | PASS | `guider.js`, `scaffold.js` (inspector), `chart.min.js` (focus) really moved away: the generic view with its message, no exception; served again: next opening, next opening, reload. Red: the notice removed |
| 6. The home's cards | PASS | the 17 cards equal to the baseline's: focus 2 columns and its chart, guider 3 columns and 2 charts, inspector 4 images, monitor its chart, sequencer its ring; `guider.js` missing leaves the card; with the navigator alone, no screen asked for. Red: a card's width changed |
| 7. The planetarium | PASS | imported alone without `templates/navigator.js`; the mount's position, the search for Vega, a setting saved; HiPS: 40 tiles through `/hips-proxy/`, 40 reaching the simulated CDS, Aladin's own two calls refused or simulated; no other request out |
| 8. The libraries | PASS | focus `lineWithErrorBars`, guider `line`, monitor `scatter`, the histogram `bar`, each with its chart object and its pixels; Chart.js refused, the oracle finds nothing and the panel says so; the sequencer asks for neither library |
| 9. The catalogue | PASS | the first sky asks for 6 files, once each; opened again, none; `Light`, `stars.6.json` alone; back to `Deep`, none; `mw.json` absent with the Milky Way off, asked for when it is switched on |
| 10. Android's path | PASS | in a simulated native page, Discover finds `ostpi` by the real `capacitor-zeroconf` (`ZeroConf.watch` on `_ostserver_ws._tcp.`, then `close`); in a web page, `isAvailable()` false, nothing asked for, as Capacitor itself says |
| 11. Gzip | PASS | `/js/app.js` 43 781 → 17 363, `/css/base.css` 4 533 → 2 218, `/celestial-data/mw.json` 534 254 → 206 039, `/index.html` 13 695 → 5 525, each decompressing to the file; the font, `/ostmedia/` and `/hips-proxy/` as they were |
| 12. M9 | PASS | M9's 23 files are exactly those a real page asks for; nginx sends 516 336 bytes for them, M9 says 516 311. Red: a dynamic import M9 cannot follow |
| 13. The series | `CI / ost-bench` | the patches' proof red, above, run 4555, head `e4ab63b`; `series.py selftest` and `prove`, played by `CI / ost-bench` at the head of the PR, which the PR's status gives (a README cannot cite the run of the commit that writes it) |

**Criterion 8, the histogram**: `imagelayer.js` used to hide the histogram in silence without `window.Chart`, so
that a load error went unseen. The oracle is the chart object Chart.js holds for that canvas, and its pixels; the same
oracle is played with `lib/chart.min.js` refused, where it has to find nothing, and the panel has to say so.

**Criterion 5, in Chromium**: `js/templates/guider.js` and `js/templates/scaffold.js`, taken away then served again, come back **at the next opening** of the module, without a reload: Chromium fetches again a dynamic import that failed. `lib/chart.min.js`, which `focus.js` waits for at its evaluation, comes back **by reloading the page**, which is the button of the message. Both are what the message says: asked for again at the next opening, and if it does not come, reload.

## What is not played

- **A real Android**: criterion 10 simulates its bridge (`window.androidBridge`, `Capacitor.PluginHeaders`,
  `nativeCallback`, `nativePromise`) under the real `lib/capacitor-core.js` and `lib/capacitor-zeroconf.js`. Neither the
  APK, nor the native plugin, nor real multicast DNS have been played. `prepare-www` is played, and leaves the new files
  in `www/`, what the APK is made from.
- **Firefox and Safari**: the proof runs in Chromium only.
- **The time of a page on the Pi**: bytes, not seconds. A5's, on the human's machines.
- **The chart values' origin**: the grids are the proof's; a real focus loop feeding the same chart is not played.

## What is not in the lot

L14 (the position out of the navigator); the subscription per client (A2 F1, question Q11); L19 (the packages and the data,
three nginx blocks); a catalogue read progressively (CD1 then CD2 with the zoom); `UI1`, `UI2`, `front/android`;
`ostserver.nginx` and the Arch and RPM examples.

**A question left for the file**: the sky's default depth. `light` weighs 1 746 940 bytes where `deep` weighs 5 977 502,
which gzip brings to 420 511 and 1 098 901 (M9): Gehelem's call, and it would be seen on screen.
