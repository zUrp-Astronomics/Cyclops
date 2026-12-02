# L14 — the sky without a navigator

**Date** : 2026-11-09
**Dernière révision** : 2026-11-23
**Statut** : actif — le lot L14 de la série d'OST : la position de la monture, le lieu et l'heure du GPS, un service du GlobalDatastore ; un écran de ciel ouvert sans module navigator ; six patchs, leurs preuves rouges, M5, M6 et M9
**Référencé par** : `5_App/ost/README.md`, `5_App/ost/upstream-patches/index.txt`

**Its base**: `2579a243`, OST's `main` of 2026-11-22, since #613 ([the move](../../README.md#the-move-to-2579a243)). On `2579a243`: L14.1, L14.2, L14.4 and L14.5 apply without change, L14.3 by 3-way (`globaldatastore.json`, its keys renamed by `97602179`). **L14.6, conflict resolved** (`front/js/sky-screen.js`): the base's sky reads a navigator's mount from the mirror of its `EQUATORIAL_EOD_COORD` (`aa1a7f63`, the navigator's `mountposition` removed); the GlobalDatastore's `mountposition` (L14.2) is read beside it, its withdrawal taking away only a position it gave.

**From #545 to #612**, its base was `e2f899ba`, OST's `main` of 2026-11-11 ([that move](../../README.md#the-move-to-e2f899ba)); the lot was written and measured on `869b8783`, and its measures below say so. On `e2f899ba`: L14.1, L14.3, L14.4 and L14.5 apply without change. **L14.2, conflict resolved** (`src/globaldatastore.cpp`): the base gave the GlobalDatastore its template metadata (`01809c1d`) after its GPS device, where L14.2 adds the mount's; both kept. **L14.6, conflict resolved** (`front/js/app.js`, `front/js/sky-screen.js`, `front/js/templates/index.js`, `front/js/views.js`, `front/js/templates/sky.js`): the front of the base has several backends (#256, `ab151ede` and after); the sky is a view of the focused backend, whose GlobalDatastore it reads — `selectView(backendId, "__sky")`, its button in the module bar while a backend is focused, its panels scoped by backend (`fb564129`), its display settings by backend and module, back to Home when that backend drops (the global `client.onStatus()` that sent it to Controller is gone, `ab151ede`), and restored as the last view.

**At stake**: seeing the sky costs a whole navigator today (`worker:Navigator`, an INDI client on the mount), the worker the
OST-lite image (Pi Zero 2 W, 512 MB) wants gone. With this lot, a page opens a sky whose mount marker, site and time come
from the GlobalDatastore, with no module loaded.

## What changes for the user

- The module bar has a **Sky** button, always there, whatever is loaded. It opens a sky without importing the navigator's
  screen: no goto, no search, no sensor frame.
- Two panels on it: the **location** (chosen by name from the Locations grid, the grid itself staying in Global data, which
  the screen says) and **Mount and GPS**, the devices the GlobalDatastore follows. The choices survive a restart (L14.4).
- The orange marker follows the mount and appears only once a real position has been received; the sky is the location's,
  and at the GPS's time when there is one (advancing between its updates), otherwise the browser's; the clock panel says
  which.
- The navigator's own screen does not change (the architect's decision 2): it still reads the navigator's `mountposition`
  and its own `location`.

## The patches

| Patch | File | Subject | Depends on | Its proof red |
|---|---|---|---|---|
| L14.1 | `01-gps-reading-guarded.patch` | globaldatastore: guard the GPS reading against a device that is gone | — | part `position`, `gps_location_of_an_absent_gps_alive`: ostserver falls (`No INumber 'ELEV' in .`, then `the server closed the connection`), run 4672, head `91505e2` |
| L14.2 | `02-mount-position.patch` | globaldatastore: publish the position of the mount chosen | L2.3 | `position_published`: `no mountposition after the mount was chosen`, run 4672 |
| L14.3 | `03-location-chosen.patch` | globaldatastore: publish the location chosen | — | `location_published`, run 4672 |
| L14.4 | `04-choices-kept.patch` | globaldatastore: keep the mount, GPS and location chosen across restarts | L14.2, L14.3 | `position_after_restart`, `location_after_restart`, run 4672 |
| L14.5 | `05-gps-time.patch` | globaldatastore: publish the time of the GPS chosen | L14.2 | `gps_time_published`, run 4672 |
| L14.6 | `06-sky-screen.patch` | front: open the sky from the GlobalDatastore, without a navigator | L15.1, L15.2, L14.2, L14.3, L14.5 | criterion 8 (no entry on the page), run 4674, head `89e4361`; each screen's line broken in the same run: see [the proof](#the-proof) |

**How the reds are proved** (`tests/sky_reds.sh`, a trial after `bench.sh build`, run 4672, its output in [`proof-reds-4672.txt`](proof-reds-4672.txt)): the patch and what depends on it
reversed on the built series, only ostserver rebuilt, the part `position` played, and the failure must name the expectation.
L14.4 and L14.3's reds take L14.5 out too: L14.5's SV handling takes L14.4's line as context, and a hunk cannot be
reversed around a later change. Its proof is its own expectation failing on an ostserver without the patch. **Criterion 6, the mutant**: the return of the mount after its driver's fall has no patch of its own, the mount being connected again both by L2.6 (on `2579a243`, the base's own connection in `IndiModule::newProperty()`, `2e1736d0`, L2.6 retired) and by `connectChosen()`: the same run plays the part `position` with neither (the tree mutated, not a patch out: `tests/sky_reds.sh`), and `driver_reconnected_without_gesture` turns red.

**What the numbers of the messages are for**: L14.1 to L14.5 have been proved by run 4672, L14.6 by run 4674. The messages
(which cite them) were written after, on the same patches: what these runs tested and what is here have the same diffs, by
[the fingerprints](#the-fingerprints).

**A dependency on L15** (L14.6): its hunks take the registry's table and the sky module's lines; L14.6 cannot go without
L15. L14.3 and L14.1 need nothing but the base. L14.2's L2.3 is a real brick: `serverDisconnected()` for the position's
withdrawal. A driver's return is not L2.6's alone (on `2579a243`, the base's, `2e1736d0`): the mount chosen is connected as it appears (`connectChosen()`, in `onNewProperty()`), so L2.6
is not declared: the mutant of `tests/sky_reds.sh` takes out both to show that the return can turn red.

## How it is made

The architect's decisions (the brief #516, 2026-11-09), six, by their numbers:

1. **The position lives in the GlobalDatastore** (a worker would cost what this lot saves: 20.9 to 25.4 MB of PSS,
   synthesis § 4.3). This goes against `src/controller.cpp`'s comment on `isModuleTypeIsolated()`:
   > GlobalDatastore staying un-isolated is a deliberate, confirmed design choice (it's meant to stay a simple store of
   > global values, not grow INDI/hardware-facing logic of its own - a crash there would be structurally different and more
   > disruptive than in any regular module, see the design note's own "GlobalDatastore" section).

   We pass over it, knowing it. **The price**: a defect on the mount or GPS driver now reaches the controller's process. What
   bounds it: every value read from an INDI update is read guarded on libindi's thread (the chosen devices' names through `getString()` there, under the element's own mutex), the store written on the module's
   own (`readFollowed()`, `publishPosition()`), and criterion 6 proves the controller alive through a driver's and
   indiserver's fall. The navigator's own worker keeps its isolation.
2. **The navigator's screen still reads the navigator's properties** (no change for it): only the new screen reads the
   GlobalDatastore.
3. **The new screen is reachable always**, a navigator loaded or not.
4. **The GPS's time wins when there is one, else the browser's**: the question Q13 of the synthesis, confirmed here.
5. **No marker before a real position**, on the new screen. The navigator's screen keeps its behaviour (Q14 stays Gehelem's).
6. **`image` has no equivalent**: no sensor frame without a navigator.

**The form of the properties**: the GlobalDatastore has `mountposition` (`RA` in hours, `DEC` in degrees, of date) and `gpstime`
(`date`, `time`, `offset`), the same shapes as a navigator's, and **`location`** with the module's shape. `mountposition` and
`gpstime` **exist only while a real value is known**: created at the first real reading, deleted when their device or indiserver
goes away (`dp`, `ap` on the protocol, an addition of properties, not of protocol). This is how « no position is pretended »
holds without a validity flag a client would have to read: no property, nothing to misread. **A consequence to know**: a driver
started again (by indiserver on `869b8783`; on `e2f899ba`, whose indiserver no longer does, `-r 0`, `4bc7849c`, by the bench through
indiserver's FIFO) may leave the property in place through the instant of its restart, so its presence says nothing of the
return: the bench proves it by a new process, the mount connected again with no gesture, and a position that follows a goto afterwards
(criterion 6). The position is withdrawn when the device truly leaves (its connection off, indiserver gone).

**The choice of a location goes through `IndiModule`'s own handling**, as it does for a module: the GlobalDatastore is given
itself (`setGlobalDatastore()` in `src/controller.cpp`), so `onExternalEventIndi()` reads its grid and fills `location`. The same
line makes the choice of an equipment work on it, which was inert. A chosen location does not change when its row of the grid
is later edited: the row is read at the choice, as for a module (not changed here; out of the lot).

**A device chosen comes up connected, as it appears** (L14.2): the GlobalDatastore has no `devatstart` of its own and no module
connects a mount it does not use. Its first connection to indiserver, 2 s after the start, finds drivers already running; when a
driver comes later (a configuration with no module starts its drivers by `YK`, or the INDI panel), nothing else connects it. The
bench proves it by starting its drivers after the GlobalDatastore's connection.

**Persistence**: the GlobalDatastore's profile `default` is saved when `devices` or `location` is set (L14.4), the mount, the GPS and
the location therefore being kept without a save button. It saves the whole profile, grids included; a grid edited without its save
is saved with it. The Controller loads that profile at its start and nothing else: nothing else writes it either.

**The time**: the page computes `gpsTime − browserNow` at each `gpstime` event and adds it to the browser's clock, so the sky advances between
updates. A page opened between two GPS updates reads the time of the last one: up to 60 s behind (the simulator's period) until the
next, 0.25° of sky.

**What the screen is made of**: `js/templates/sky.js` (a dynamic `import()`, like a screen of the registry, `templates.load("sky")` in
`renderContentNow()`), `buildSkyDome()` of L15.2 reading the `GlobalDatastore` (`moduleName`, unchanged signature), and panels built on
`renderProperty()`. `buildSkyDome()` clears the marker when its property is absent; the navigator's own never is, so nothing changes there.
`buildSettingsPanel()` takes `{ sensor: false }` to leave the sensor's rows out; the navigator's call is unchanged. `currentSky()` exposes the running
view's engine and clock to the page, for the browser's console and the proof.

## The bench and the proof

- **Criteria 1 to 7** (the bench, `expectations.json`, part `position`, played by `CI / ost-bench`): [the bench's README](../../README.md#the-position-without-a-module). Their expectations:

| Criterion | Expectations of `position` |
|---|---|
| 1. The position without a module | `position_published`, `goto_followed_in_dump`, `goto_followed_in_events`, `position_matches_indi` |
| 2. No mount, nothing pretended | `no_driver_no_position`, `no_mount_chosen_no_position`, `alive_no_mount` |
| 3. The location chosen | `location_published` |
| 4. The choice survives | `position_after_restart`, `location_after_restart`, `gps_after_restart` |
| 5. The GPS's time, none without one | `gps_time_published`, `gps_time_within_90s`, `gps_offset_is_a_number`, `no_driver_no_time` |
| 6. The fall contained | `gps_location_of_an_absent_gps_alive`, `driver_restarted_new_pid`, `driver_reconnected_without_gesture`, `driver_back_goto_followed`, `driver_back_ostserver_alive`, `disconnected_position_withdrawn`, `reconnected_position_back`, `indiserver_killed_position_withdrawn`, `indiserver_killed_ostserver_alive`, `indiserver_back_position_back` |
| 7. Nothing moves for navigator | the existing expectations, unchanged |

- **Criteria 8 to 13** (`tests/sky_proof.py`, `sky_proof.sh`, in a trial, Chromium headless shell 156.0.8078.4): on the site
  nginx serves (L15's `Session`, its `RealServers`), a real `ostserver` with no module.
- **Criterion 13, L15's criteria**: `sky_proof.sh` plays `front_proof.py` too, with the lot in place: its tree is the series with L14 (`front_tree` applies L14 after L15 when no L15 patch is taken out), compared with the built one.

### The proof

    docker run --rm -v "$PWD":/cyclops -w /cyclops "$OST_BENCH_IMAGE" bash 5_App/ost/tests/sky_proof.sh

**Run 4674, head `89e4361`, the output kept in [`proof-browser-4674.txt`](proof-browser-4674.txt)**:

| Criterion | Result | What it saw |
|---|---|---|
| 8. The sky opens without a navigator | PASS | no module loaded; `js/templates/sky.js` and `js/sky-screen.js` asked for, `js/templates/navigator.js` never; the sky drawn |
| 9. The first page does not pay for it | PASS | a page without opening the sky asks for 23 files, none of the sky's nor the catalogue. Red: the sky imported statically in `js/app.js` |
| 10. The marker follows the mount, and is not at 0 h 0° | PASS | no marker before the mount is chosen; then RA 30.07°/15 h, DEC 70°, on the goto sent to the simulator. Red: a marker at 0 h 0° pre-set |
| 11. The location is chosen there, and changes the sky | PASS | two rows chosen through the location field of the page; the published latitude −33.5 follows, and at one frozen instant the canvas's pixels change with the location. Red: a site that stays the same (`engine.setSite(0, 0)`), the pixels unchanged |
| 12. The GPS's time leads the sky, else the browser's | PASS | no GPS: the browser's time within 5 s; a GPS on a clock shifted 6 h (libfaketime): the sky's time 6 h ahead of the browser's and advancing 8.0 s in 8 s. Red: the GPS's offset ignored |
| 13. Nothing dead, nothing broken | PASS | no goto, search nor sensor frame on the screen; the Locations grid still editable in Global data. Red: the sensor's rows offered. L15's twelve criteria, patches out and lines broken as in its README, played on top of this lot in the same run: all green |

**What is simulated**: only the clock, for the GPS: ostserver and its drivers run under libfaketime (`FAKETIME=+6h`), the browser on the true one. No frame on top of the
real WebSocket here: every property read is the real ostserver's.

### The fingerprints

What these runs tested and what the tree holds are the same patches, by their diffs (the messages cite the runs, and were written after): the SHA-256 of each patch's
diff (`sed -n '/^diff --git/,$p' <patch> | sha256sum`), in [`proof-patches.sha256`](proof-patches.sha256), the files here: each run printed the same fingerprints at its start (`proof-browser-4674.txt`, `proof-reds-4672.txt`). M5 and M6 (runs 4663 and 4661, on the same diffs) printed none: their identity with these is declared.

## M6, M5 and M9

**M6** (`measures:m6:planetarium` and `measures:m6:navigator`, run 4661, 3 starts each, `navigator` first, the same INDI side, d1's eight simulators):

| OST's processes | `navigator` (`worker:d1-Navigator` loaded) | `planetarium` (no module, the mount and a location chosen in the GlobalDatastore) | The gain |
|---|---|---|---|
| ostserver, PSS | 32 316 kB | 34 246 kB | — (the worker's shared pages now its alone) |
| `worker:d1-Navigator`, PSS | 11 452 kB | none | |
| **OST's total, PSS** | **43 702 kB** (43 539–51 523) | **34 246 kB** (33 911–50 704) | **9.5 MB, 22 %** |
| all processes, PSS | 73 552 kB | 63 614 kB | 9.9 MB |
| OST's total, RSS | 100 432 kB | 63 660 kB | 36.8 MB |
| ostserver's threads | 2 | 13 | not explained by this lot: read as measured |
| libraries mapped by OST | 127 (282.7 MB) | 127 (282.7 MB) | none |

`worker:Navigator` does not exist on `planetarium`. The gain is the worker's non-shared pages, not its 22.9 MB of PSS in the synthesis's essay (run 3670, before L11 and
L13 thinned it): the runner's OST with the series gives a 11.5 MB worker. ostserver's own PSS rises by 1.9 MB, the pages the navigator's worker shared now its alone.

**M5** (`measures:m5`, run 4663; the GlobalDatastore's relay alone on `planetarium`; `traffic`, as ever, the navigator, the inspector and the GlobalDatastore, each through its relay, the same run). `planetarium`'s side is eight simulators where `traffic`'s is two (mount and camera), so the bytes compare only per process:

| | `traffic`: the GlobalDatastore | `traffic`: `worker:Navigator` | `planetarium`: the GlobalDatastore (8 simulators, no module) |
|---|---|---|---|
| start, 8.3 s (8.9 s) | 390 messages, 161 kB | 747 messages, 319 kB | 436 messages, 168 kB, 257 properties defined |
| idle, 30 s | 360 messages, 94 kB (3.1 kB/s) | 360 messages, 94 kB (3.1 kB/s) | 480 messages, 124 kB (4.1 kB/s) |
| a goto, 17 s (20.5 s) | 261 messages, 70 kB | 253 messages, 69 kB and its image | 692 messages, 243 kB, 11.8 kB/s |

Each client receives every device of the bus whether it follows it or not (`M5`'s own lesson); with no navigator, the bus loses one client of these three, and the GlobalDatastore's own is unchanged — the GlobalDatastore's connection existed before this lot.

**M9** (run 4674, on the built tree, before is the series without L14.6):

| | Before | After | |
|---|---:|---:|---|
| the page | 832 436 B | 834 582 B | + 2 146 (the Sky entry in `js/app.js` and `js/views.js`, the strings of `js/i18n.js`, the registry's line) |
| the page, after gzip | 516 311 B | 517 071 B | + 760 |
| the Sky screen, at its opening | — | 625 943 B, 217 026 after gzip | (`js/templates/sky.js` and the sky's modules, shared with the navigator's) |

The page is 2 146 bytes more (0.26 %): `sky.js` is a dynamic import, only the entry's lines and the strings stay in the shell. The screen, opened, is the navigator's sky
without its 71 698 bytes of `templates/navigator.js`; the data stays the catalogue of `js/sky-catalog.js` (deep by default, L15's question).

## What is not played, and what is not in the lot

- **Real hardware**: the simulators only (`indi_simulator_telescope`, `indi_simulator_gps`); a real GPS and a real mount are not played.
- **A driver that dies for good** (not started again: indiserver's `-r 0` since `4bc7849c`, the bench starting it again itself): the position's withdrawal is proved by a disconnection and by indiserver's fall, not by an exhausted driver.
- **Firefox and Safari**: Chromium headless only.
- **Not in the lot**: the goto or a search without a navigator, the image without a navigator (the decision 6), the OST-lite image's module list, L17, L5.x.
