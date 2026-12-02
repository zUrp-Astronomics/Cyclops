# L2 — the INDI client of each module

**Date** : 2026-10-29
**Dernière révision** : 2026-11-23
**Statut** : actif — le lot L2 de la série d'OST : le client INDI de chaque module (`IndiModule`), neuf patchs (L2.11, le chien de garde d'une pose, depuis #613 ; L2.9, le client du bus du contrôleur, depuis #546 ; L2.10, les listes d'appareils, depuis #547 ; L2.6 retiré en #613, l'amont reconnectant de lui-même un appareil dont le driver revient, L2.3 réduit à son journal)
**Référencé par** : `5_App/ost/README.md`, `5_App/ost/upstream-patches/index.txt`

**Its base**: `2579a243`, OST's `main` of 2026-11-22, since #613 ([the move](../../README.md#the-move-to-2579a243)). On `2579a243`: L2.5, L2.8 and L2.9 apply without change, L2.10 by 3-way. **L2.1, conflict resolved** (`libs/indimodule.cpp`, `libs/indimodule.h`): the base rewrote `connectAllDevices()` (`249f184d`), whose `B_ALSO` on each camera is removed as it was from the former code, and declares `mIndiConnectFailureLogged` and `mIndiManualDisconnect` where `mCaptureBlobs` is. **L2.3, reduced**: the base reconnects a module to a restarted indiserver itself, by the same `disconnectServer()` deferred on -1 in `serverDisconnected()` (`4bc4f301`, `indimodule.cpp:583-601`); what is left of L2.3 is the warning « Indi server connection lost, reconnecting », `serveractions` shown disconnected, and the declaration in the public section, which L14.2's override calls; its subject says so. **L2.4, conflict resolved**: the base's `mIndiManualDisconnect` (`249f184d`) beside `mIndiUsed`, in `connectIndiTimer()` and `connectIndi()`. **L2.6 is retired**: in every module's `newProperty()`, the base connects a device whose `CONNECTION` is defined disconnected (`indimodule.cpp:610-615` of `2579a243`, `2e1736d0`, « Move the auto-connect-on-discovery retry to when CONNECTION actually exists »), which a driver that comes back defines again: its matter. Proved: the series without L2.6, the drop of the mount's driver gives the mount connected again, the goto and the shot, with no remedy (`drops.driver`, trial run 5929, job `l26`). Its identifier is not used again, and L17.4's dependency on it is removed. **L2.11, added** (#613): the base's watchdog of a capture (`ad8ed08b`) outlived a capture the camera refused, and ended the module's next one as a timeout before it had started (the part `plandelays`, trial run 5930); written on the base alone; the series without it is red there (trial run 5930). **L2.7, extended**: the module the base added, dofassistant (`71099784`), opened the reception of its camera's images itself before its runs; its two calls are removed too.

**From #545 to #612**, its base was `e2f899ba`, OST's `main` of 2026-11-11 ([that move](../../README.md#the-move-to-e2f899ba)); the lot was written and measured on `869b8783`, and its measures below say so. On `e2f899ba`: L2.1, L2.4, L2.5, L2.6, L2.7 and L2.8 apply without change. **L2.3, conflict resolved** (`libs/indimodule.cpp`, `libs/indimodule.h`, a conflict of matter, not of text): the base gave `IndiModule` a `serverDisconnected()` of its own (`542a8b19`, « Stop trusting GlobalDatastore's own INDI LOV for the wizard », #273), private, which empties the module's lists of devices. Applied as it was, L2.3 defined it a second time. It now writes its reconnection into the base's function — the lists emptied first, on every code, as upstream does; on -1 the client put back in its disconnected state, queued on the module's thread, as before — and moves its declaration to the public section beside `connectIndi()`, where L2.3 had it and where the GlobalDatastore's override (L14.2) calls it. **L2.9, added on `e2f899ba`** (#546): the base gave the controller a client of the INDI bus of its own (`IndiBusClient`, `13d54d53`), which had the same defect as the modules' clients before L2.3 — after indiserver's death it never joined the next one —, written on the base alone and proved red there ([below](#validation)). **L2.10, added on `e2f899ba`** (#547): since that bus client connects each device 300 ms after its driver registers, a module can discover a device already connected; the base refreshes a module's lists of devices before the device has any property and on a `CONNECTION` that changes, never on one defined, so such a device was listed only by a later refresh, and the GlobalDatastore's camera lists stayed empty when the camera came late; written on the base alone and proved red there ([below](#validation)).

**At stake**: each module's INDI client receives only what the module asks for, and keeps or gets
back the connections it needs — to indiserver, and to its devices — without a hand on the front.

## What changes for the user

- **A capture's image goes to the module that asked for it, and to no other** (L2.1). With the
  inspector, the focus module and the navigator loaded, one 3.5 MB image went three times through
  indiserver; it now goes once.
- **A module receives a camera's images only for its own captures** (L2.7): the navigator no longer
  receives every capture of its camera taken while it slews, nor the sequencer every image of the
  focus run it asks for before its own exposures. The modules no longer open the reception
  themselves; their captures do (L2.1).
- **A capture whose exposure the camera refuses or fails closes its reception** (L2.8): the next
  image of the camera, another module's capture, no longer goes to it too — where the inspector,
  still waiting for its shot, published the other module's frame as its own.
- **After indiserver dies and is started again, the modules connect to it by themselves** (L2.3),
  every 2 s as they do at the start, **and so does the controller's own client of the INDI bus**
  (L2.9), which follows the drivers and connects the devices `YK` starts: the front's `YA` then
  `YK <configuration>` bring everything back: drivers, connections, devices; the whole unit no
  longer has to be restarted.
- **A module that has no device opens no INDI client** (the monitor), **and a profile whose
  `startup.indiatstart` is false is no longer connected by the 2 s timer** (L2.4).
- **A device whose driver comes back is connected again** (L2.6; retired at the move to `2579a243`, the base does it, `2e1736d0`): the mount's driver started again
  after a crash (by indiserver on `869b8783`; on `e2f899ba`, whose indiserver no longer does, `-r 0`,
  `4bc7849c`, by whoever starts it, the bench through indiserver's FIFO), or the drivers of a
  restarted indiserver. No `YC` needed.
- **A device connected before a module discovers it is in the module's lists of devices** (L2.10):
  the GlobalDatastore's `DRIVER_INTERFACE-CCD_INTERFACE` and `-FILTER_INTERFACE`, and the pickers that
  read them, no longer stay empty with the camera connected, when the camera's driver answers late
  (it loads its saved configuration, which the controller asks of every device it connects).
- **A capture the camera refuses no longer ends the module's next one** (L2.11, on `2579a243`): the base's
  watchdog of a capture (`ad8ed08b`, the exposure and 5 s more) ends when the camera refuses or fails the
  exposure (`CCD_EXPOSURE` in alert); left running, it fired during the module's next capture, before that
  one had started, as an « exposure timeout » of it.
- **An element's value is no longer read while libindi's thread writes it** (L2.5): a dump read
  on the main thread (a module's event, a client's DU) gets a value whole — an image's URLs, a
  string — never one half rewritten, the hazard that made !273's crashes.

## Zones touched, and the risk

`libs/indimodule.cpp` and `libs/indimodule.h` (L2.1, L2.3, L2.4, L2.6, L2.8, L2.10), `src/indibusclient.cpp`
(L2.9), the element templates
(`libs/model/element/elementtemplate.h`, `elementstring.cpp`, L2.5); the modules that open the
reception of images themselves (L2.7: the navigator, the inspector, the focus module, the guider, the
sequencer, allsky, and `IndiModule::requestCapture()`).

| Patch | Where | Risk |
|---|---|---|
| L2.1 | `connectAllDevices()` (no `setBLOBMode` any more), `sendModNewNumber()` (opens on `CCD_EXPOSURE`), `updateProperty()` (closes on the image) | a module that receives images without sending `CCD_EXPOSURE` through `sendModNewNumber()` turns the reception on itself, as the INDI panel and the modules' `initIndi()` do; what it turns on stays on until the image of its next capture. A capture whose exposure fails leaves the reception open until the next image of that camera |
| L2.3 | `serverDisconnected()`, new | relies on libindi 2.x calling it with -1 on a lost connection (`BaseClientPrivate`'s socket error handler, read in libindi 2.2.4) |
| L2.9 | `IndiBusClient::serverDisconnected()`, the controller's client of the bus (`13d54d53`) | the same reliance as L2.3, on libindi 2.x's -1 for a lost connection (`BaseClientPrivate`'s socket error handler, read in libindi 2.2.4); the client's `disconnectServer()`, queued on the controller's thread, calls `serverDisconnected(0)` again, and `Controller::onIndiBusDisconnected()` runs a second time on lists already empty |
| L2.10 | `newDevice()`: libindi's `watchProperty()` on the device's `CONNECTION` (defined) and `DRIVER_INFO` (defined or changed), each refreshing the lists | two refreshes more per device at its discovery, on libindi's thread as the others; with L10.1 a list is written only when it changes. Relies on libindi 2.x's `BaseDevice::watchProperty()`, built and measured against libindi 2.2.4; no module of OST watches a property itself |
| L2.5 | `ElementTemplate<T>` (`value()`, a `QMutex` beside `mValue`), the `setValue()` of `ElementTemplateNumeric` and `ElementTemplateNotNumeric`, `ElementString::setValue()` | every element gets a mutex (its size grows by a pointer); `value()` and `setValue()` lock it, without contention but between libindi's thread and the main thread; the lock is released before any emit, so a slot connected directly cannot deadlock on it. A layout change of a header-only template: every library that includes it is rebuilt (!273 met a stale object on an incremental build) |
| L2.4 | `connectIndiTimer()`, `onAfterInit()`, `connectIndi()` | a module that uses INDI but has no `devices` property is kept connected only once it connected itself (the INDI panel and meteo do, in their constructors) |
| L2.6 | `newProperty()`, `updateProperty()`, `followDeviceConnection()`, new | every module that had the device connected asks for it again (as every module connects every device at its start) |
| L2.7 | `setBLOBMode(B_ALSO)` removed from `Navigator::initIndi()`, `Inspector::initIndi()`, `Focus::startCoarse()` and `startLoop()`, `Guider::SMInitInit()`, the sequencer's `startsequence` (`onExternalEvent()`), `Allsky::startLoop()`, `IndiModule::requestCapture()` | a capture of these modules that does not go through `sendModNewNumber()` would get no image: none found — each of their captures is `requestCapture()`, which ends in `sendModNewNumber()` on `CCD_EXPOSURE`, or the focus module's direct `sendModNewNumber()` on it; each of the six receives its own on the bench (`poses`) |
| L2.8 | `updateProperty()`, on `CCD_EXPOSURE` in alert | an alert ends every capture of the module noted on that camera: a module whose exposure runs while another module's is refused (refused before the running one is touched, INDI's `CCD::ISNewNumber()`) loses its image — the case where the sequencer and the focus module, which end their capture on any alert of their camera, already abandon it |

## Active by default, or on option

All active by default; none adds an option. L2.4 makes `startup.indiatstart` mean what the profile
already says.

## The patches

| Patch | File | Subject | Depends on |
|---|---|---|---|
| L2.1 | `01-blobs-on-capture-only.patch` | indimodule: send a camera's images only to the module that asked for the capture | — |
| L2.3 | `03-reconnect-restarted-indiserver.patch` | indimodule: say when the connection to indiserver is lost (on `e2f899ba`: « indimodule: reconnect to a restarted indiserver ») | — |
| L2.4 | `04-indi-client-for-device-modules.patch` | indimodule: keep an INDI connection only for the modules that use INDI, as their startup says | — |
| L2.5 | `05-element-value-mutex.patch` | Protect the elements' values with a mutex against cross-thread access | — |
| L2.6 | `06-reconnect-returning-device.patch`, retired in #613: no file | indimodule: connect again a device whose driver comes back | — |
| L2.7 | `07-images-only-through-own-captures.patch` | modules: receive a camera's images only through their own captures | L2.1 |
| L2.8 | `08-close-reception-on-failed-exposure.patch` | indimodule: close a capture's reception of images when its exposure fails | L2.1 |
| L2.9 | `09-reconnect-bus-client-to-restarted-indiserver.patch` | indibusclient: reconnect to a restarted indiserver | — |
| L2.10 | `10-device-lists-on-definition.patch` | indimodule: list a device discovered already connected | — |
| L2.11 | `11-capture-watchdog-on-failed-exposure.patch` | indimodule: end a capture's watchdog when its exposure fails | — |

Each applies alone on the base and at every position of the series (`series.py prove`); L2.7 and
L2.8 on the base with L2.1, which they need (the capture that opens the reception and notes it), and
stacked, at the end of the series as right after L2.1 (both applied, the rest of the series after
them). The
identifiers are those of the study of the series (#429, § 4.1), kept so that the registry and the
study still name them; L2.2 is not written yet (below). L2.5 is not the study's form (the callbacks
put back on the Qt loop, which #431 found does not hold, below): it takes upstream's road, !273's.

### What upstream has, searched on 2026-10-29

On OST's forge (its issues, merge requests and branches) and on `github.com/gehelem/OST`:

- **L2.5** — upstream's !273 (« Fix intermittent SIGSEGV on startup with multiple modules loaded »,
  merged in the base on 2026-10-22, commits `6b4aac93` and `1536fe23`) puts a `QMutex` on
  `LovSingle::mLov` and on `Datastore::mStore`, released before any emit, rules out
  `INDI::BaseClientQt` (not shipped by `libindi-dev`), and names `ElementTemplate<T>`'s value, «
  `ElementImg` in particular », as « the most likely next candidate » (its « Known residual
  risk »). L2.5 is that next pass, the same way. No other issue, merge request or branch touches
  the elements' storage (the branch `GoQt6`, of June, changes `elementtemplate.h` without a lock).
  The other risk !273 names, a `PropertyMulti*` read then deleted, stays out of L2.5 (below).
- **L2.1, L2.3, L2.4, L2.6**: searched by #431, nothing upstream.
- **L2.7, L2.8** (searched on 2026-11-02, OST's forge, its issues and merge requests on
  `setBLOBMode` and `B_NEVER`): nothing.
- **L2.9**: the defect is the base's own, `13d54d53` (the persistent bus client, merged with #272's
  branch, `63c1ac1a`); its fix is not upstream's (read at `e2f899ba`: `Controller::onIndiBusRetryTimer()` calls
  `connectServer()` only while `isServerConnected()` is false, and nothing else resets it).
- **L2.10**: the defect is the base's own, made visible by `13d54d53` (the bus client that connects
  the devices first); read at `e2f899ba`, the refreshes of `refreshDeviceslovs()` are `newDevice()`,
  `removeDevice()`, `serverDisconnected()`, a `CONNECTION` updated and `OnAfterIndiConnectIndiTimer()`;
  the comment of `updateProperty()` says why: « a freshly-registered device is necessarily not
  connected yet at that point », which the bus client makes false.

### The sites of O-047 and O-049, read at the base and on the series

**O-047, the modules that open the reception themselves** (`grep setBLOBMode` at the base `869b8783`;
the same sites on the series, moved by L9.28 to L9.30, which centralised the resident image in
`IndiModule` and left every site; the stacker's comes with L9.4):

| Site at the base | Suite |
|---|---|
| `Navigator::initIndi()`, `navigator.cpp:408` (the goto's start) | removed, L2.7: the inspector's shot during the slew no longer goes to the navigator (`poses`, case `slew`) |
| the sequencer's `startsequence`, `sequencer.cpp:137` | removed, L2.7: the focus run it asks for no longer goes to it (`poses`, case `sequencer_focus`) |
| `Inspector::initIndi()`, `inspector.cpp:374`; `Focus::startCoarse()` and `startLoop()`, `focus.cpp:257` and `:343`; `Guider::SMInitInit()`, `guider.cpp:505`; `Allsky::startLoop()`, `allsky.cpp:242` | removed, L2.7: each opened just before its own capture, which opens and notes it (L2.1); each of these modules still receives its own images on the bench (`poses.own`) |
| `IndiModule::requestCapture()`, `indimodule.cpp:607` | removed, L2.7: the exposure at its end opens and notes it (`sendModNewNumber()`, L2.1); a `requestCapture()` that returned between the two left it open, unnoted |
| `Polar`, `polar.cpp:64`; `BlindPec::SMInitInit()`, `blindpec.cpp:396` | **kept**: neither module is built by the bench's job, and a patch the bench cannot run is not proved. Both capture through `requestCapture()` (`polar.cpp:358`, `blindpec.cpp:480`): L2.7's removal applies to them as it is, once the bench builds and runs them |
| the INDI panel, `indipanel.cpp:119` (a CCD's `CCD_EXPOSURE` defined) and `:174` (a BLOB vector defined) | **kept**, decided from its code: the panel mirrors every device's properties, BLOB vectors included, and shows and saves every image it receives (`onNewProperty()` and `onUpdateProperty()`, `indipanel.cpp:171-196` and `:283-305`; its own comment, `:20-28`, « it saves JPEGs from any BLOB property it comes across … several devices' BLOBs at once »). Its exposures go out through `sendNewNumber()` (`indipanel.cpp:411`), not `sendModNewNumber()`: without its own `setBLOBMode`, it would not receive even the images of the exposures sent from it. It is a module the user loads to watch the bus, and receives the images of the cameras it shows by design |
| the stacker, `Stacker::subscribeToCameraBlob()`, `stacker.cpp:439` of the series (L9.4) | **kept**: its input is the images of the captures it does not ask for (L9's README); what it keeps open after a pause or a stop is L9's, below |
| `dummy.cpp:308` | a comment |

**O-049, the modules that override `updateProperty()`**: the six the registry names call
`IndiModule::updateProperty()` first, at the base already — focus (`focus.cpp:109`, the call at `:114`),
the sequencer (`sequencer.cpp:896`, `:902`), polar (`polar.cpp:96`, `:102`), meteo (`meteo.cpp:152`,
`:157`), dummy (`dummy.cpp:464`, `:469`), allsky (`allsky.cpp:520`, `:525`); the stacker's too, on the
series. L2.1's closing, L2.8's and L2.6's following of `CONNECTION` run in `IndiModule` before each
module handles the property, its image included: nothing to patch. Measured for the sequencer, the
focus module and allsky by `poses` (each receives its own images and no other), with the inspector,
the navigator and the guider, which do not override it.

## Validation

**Done** — OST's bench, `CI / ost-bench` (`5_App/ost/README.md`), OST `869b8783` with L7 and this
lot, INDI 2.2.4, the simulators (L2.7 and L2.8: the series built whole, then without the patch and
built again):

| Patch | What the bench measures with it (trial run 3330, job `full`) | Without it (the series without this patch, trial run 3330, jobs `red-*`) |
|---|---|---|
| L2.1 | `blobs.receivers`: the inspector's measured shot goes to the inspector alone, after each module is loaded and used the camera; each module still receives its own capture | the shot goes to every module loaded (`blobs.receivers` fails) |
| L2.3 | after the drop of indiserver, `YA` and `YK bench`: 3 connections of OST, devices connected, goto and shot | 0 connection (`drops.indiserver.remedies` fails) |
| L2.4 | `clients`: the monitor and an inspector whose `indiatstart` is false hold no connection; OST's GlobalDatastore holds its own | one each (`clients.indi_connections` fails) |
| L2.5 (trial run 3374) | `tests/element_race_test.cpp`: an `ElementImg` and an `ElementString` written on one thread, read on another for 5 s: about 1.7 million reads, none torn | a crash within the first second, the heap corrupted (« corrupted double-linked list », « double free or corruption »), six runs out of six (job `red (L2.5 nominal element_race)`) |
| L2.6 | the drop of the mount's driver: the mount comes back connected, the goto works, no remedy | the mount stays disconnected (`drops.driver.after` fails) |
| L2.7 (trial runs 3830 to 3836, job `variants`) | `poses`: over the whole run no module receives an image it did not ask for (`poses.strays` empty); the inspector's shot during the navigator's slew goes to the inspector alone, the focus run the sequencer asks for to the focus module alone; each of the six modules receives its own images | the inspector's shot goes to the navigator too, which takes it for its own capture and never captures after its slew; the focus run's images go to the sequencer and the navigator too (`poses.cases`, `poses.strays`: the sequencer 3, the navigator 8; `poses.own`: the navigator none) |
| L2.8 (the same runs) | `poses`: the inspector's exposure of 0.001 s refused by the CCD simulator (minimum 0.01 s), its `CCD_EXPOSURE` in alert; the focus module's next image goes to the focus module alone | it goes to the inspector too (`poses.cases.refused`, `poses.strays`: the inspector 1) |
| L2.10 (on `e2f899ba`, #547; trial run 4972, job `with`) | `envelope.client_flow`, the simulators' configurations saved before (as earlier parts of the bench leave them): 12 sets of 12 with the CCD Simulator in the GlobalDatastore's `DRIVER_INTERFACE-CCD_INTERFACE` and `-FILTER_INTERFACE`, the dumps `97fa4738c6f0695e` and `c25710a2ae0c4282` each time | the series without L2.10 alone, its line and its file taken out (the same run, job `without`): 11 sets of 12 with both lists empty through the whole sequence, the CCD Simulator connected; in the module's log, the CCD's `newDevice()` comes 0.9 s after the refresh 500 ms after the connection, the device without any property, and its `CONNECTION` and `DRIVER_INFO` defined right after refresh nothing. Without saved configurations the CCD comes in time, and the sets are filled with or without L2.10 (trial runs 4966, 4968, 4971) |
| L2.11 (on `2579a243`, #613; trial run 5934) | `plandelays`: the planner's sequence ended by a camera alert (an exposure of -1 s refused), then the sequencer silenced during the next sequence: the planner ends on its slave's timeout (`plandelays.sequencer_silenced`, `slavetimeout`) | (trial run 5930, the series without it) the next sequence ends 0.7 s after its start on the former capture's watchdog, « requestCapture - exposure timeout on CCD Simulator », before the silence: `sequenceerror` |
| L2.9 (on `e2f899ba`, #546; trial run 4956, job `l29`, its step « head ») | after the drop of indiserver, `YA` and `YK bench`: 4 connections of OST (ostserver 2, the controller's bus client among them), devices connected, goto and shot (`drops.indiserver.remedies`) | the series without L2.9 alone, its line and its file taken out (the same run and job, its step « head without L2.9 »; `drops:indiserver,position`): after `YA` and `YK bench`, 3 connections (ostserver 1), no « Connected to the INDI bus » after `YA` in ostserver's log, `drops.indiserver.remedies[0]` fails; the part `position` stays green without it (`indiserver_back_position_back` included: the GlobalDatastore's own client, L2.3, brings the position back), so none of its expectations is L2.9's |

**To do**: a real camera and a real mount (the simulators only, here); the modules the bench does
not build (polar, BlindPEC, the INDI panel), with L2.1 and L2.7 in particular.

## Not in the lot yet

- **L2.2, each module watches only its devices (`watchDevice`)** — not written: with libindi's
  `watchDevice`, a module no longer knows the devices it does not watch, and its device pickers
  (`devices.camera` and the others, filled from its own client's devices, `refreshDeviceslovs()`)
  would offer only the devices already chosen; a module would no longer connect the other devices
  of the bus either, which OST does on purpose (`OnAfterIndiConnectIndiTimer()`). Doing it needs the
  pickers fed from another client (OST's GlobalDatastore, which sees every device) — a decision of
  direction, beyond this lot.
- **The INDI callbacks put back on the module's Qt loop** (the study's first form of L2.5) — not
  written, and replaced by L2.5 on upstream's road: six modules (focus,
  sequencer, polar, meteo, dummy, allsky) override `updateProperty()` itself, which libindi calls on
  its own thread before `IndiModule` can relay anything, so the patch cannot be held to
  `IndiModule`; relaying a callback hands the module an `INDI::Property` that libindi's thread goes
  on rewriting (a BLOB's buffer at the next image), so the relay needs a copy, or the order of the
  frames given otherwise; and upstream took the other road for the same hazard, mutexes on the
  shared containers (!273, which names `ElementTemplate` as the next candidate), which L2.5 follows.

## Known defects of the zone

- Polar and BlindPEC still open the reception themselves (above: not built by the bench), and it is
  closed only by the image of their next capture.
- **An aborted exposure leaves its capture's reception open** until the next image of the camera,
  another module's then: the sequencer's abort (`CCD_ABORT_EXPOSURE`, on an RMS alert or an
  `abortsequence` during an exposure) puts INDI's `CCD_EXPOSURE` back to Idle (`CCD::ISNewSwitch()`),
  which L2.8 does not read. Not done on purpose: a driver that puts its exposure to Idle before it
  sends the image would lose its image to the module that asked for it, and the bench has only the
  simulators to check drivers by.
- **An exposure refused while another module's capture runs on the same camera ends that capture's
  reception too** (L2.8): the alert is the camera's, not the request's, and INDI's `CCD_EXPOSURE` says
  nothing of who asked. The running exposure still ends, its image lost to the module that asked.
- **The stacker keeps the camera's reception open after a pause or a stop**, and on its former
  camera when its camera changes: `Stacker::subscribeToCameraBlob()` turns it on, nothing turns it
  off (L9.4, Gehelem's branch). A fix to it is a patch of L9's zone, outside this lot.
- The modules still receive, and handle on libindi's thread, every property of every device (L2.2
  above; its traffic is the bench's measure M5).
- A `PropertyMulti*` read from the store, then deleted by another thread before it is used: the
  residual risk !273 names, out of L2.5 too.
- `ElementBase::mIsNull`, read by the dumps beside the value, is written under L2.5's lock but read
  without it: a `bool`, out of L2.5's scope (the value, `mValue`).
