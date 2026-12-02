# L4 — indiserver and ostserver under systemd

**Date** : 2026-11-18
**Dernière révision** : 2026-11-27
**Statut** : actif — le lot L4 de la série d'OST : indiserver dans son unité systemd, que pilote ostserver ; ostserver en `Type=notify`, son watchdog, sa relance avec recul ; onze patchs (T9a, #588 ; L4.7, la FIFO d'indiserver tenue ouverte, #617 ; T9b, L4.8 à L4.11, #622 ; L4.12, les drop-ins retirés au retrait final du paquet, #634), L4.4 retiré en #613 (l'amont a la même garde)
**Référencé par** : `5_App/ost/README.md`, `5_App/ost/upstream-patches/index.txt`

**Its base**: `2579a243`, OST's `main` of 2026-11-22, since #613 ([the move](../../README.md#the-move-to-2579a243)). On `2579a243`: L4.5 applies without change, its dependency on L4.4 removed. **L4.1, conflict resolved and extended** (`src/controller.cpp`): `startInheritingNothing()` after the base's readings of the USB and serial devices (`80e4dd6e` and #282's); the zip of the webroot's export the base added (`7032e649`) is started the same way. **L4.2, conflict resolved** (`src/controller.h`, beside `scanUsbDevices()` and what follows, `2ef52865`, `80e4dd6e`, `f3cb53a3`). **L4.3, reduced**: the base logs `connectIndi()`'s failure once per outage (`b09b8590`, `mIndiConnectFailureLogged`, `indimodule.cpp:855-862`); what is left is the probe by a plain socket, which spares libindi's line on stderr at each attempt, on the base's flag, which `serverDisconnected()` sets with the loss it logs. **L4.4 is retired**: the base has the same guard (`scanIndiOsProcesses()` in `startIndiDriver()`, `controller.cpp:1706-1721`, `a0c97bde`); applied by 3-way, L4.4 doubled it; its identifier is not used again. **L4.6, conflict resolved and rewritten**: the base writes ostserver.service's user in a drop-in, `/etc/systemd/system/ostserver.service.d/local.conf`, no longer by `sed` on the shipped unit (`5c23a681`); indiserver's unit gets a drop-in of its own, the same way, the polkit rule (which has none) still written by `sed`; the dependencies keep the base's `zip` (`7032e649`). **L4.7, added** (#617): the starts that lost a driver since the move
to `2579a243`, written on the stacked series, the last patch of the index ([below](#the-starts-that-lost-a-driver-the-fifo-held-open-l47)).

**From #545 to #612**, its base was `e2f899ba`, OST's `main` of 2026-11-11 ([that move](../../README.md#the-move-to-e2f899ba)), and the series
before it in the index: the lot's patches come after L11.10, before L23.

**At stake**: installed by its package, OST no longer starts indiserver as a child nobody supervises. indiserver runs
in a systemd unit of its own, systemd starts it again when it dies, and the front's gestures on indiserver drive that
unit. Out of the package — the bench, a run by hand — ostserver keeps its modes, with four defects of theirs closed:
O-043, O-044, O-046 and O-087 (the workshop's `backlog-ost.md`). And ostserver itself (T9b, #622, L4.8 to L4.11):
systemd knows when it is ready, ends it and starts it again when its event loop is frozen, waits longer at each fall,
and keeps its unit running when the kernel kills one of its workers for the memory.

- [What changes for the user](#what-changes-for-the-user)
- [The patches](#the-patches)
- [How it is made, and why](#how-it-is-made-and-why)
- [What the bench proves](#what-the-bench-proves)
- [The starts that lost a driver: the FIFO held open (L4.7)](#the-starts-that-lost-a-driver-the-fifo-held-open-l47)
- [ostserver under systemd: ready, its watchdog, its backoff (L4.8 to L4.11)](#ostserver-under-systemd-ready-its-watchdog-its-backoff-l48-to-l411)
- [The drop-ins at the removal (L4.12)](#the-drop-ins-at-the-removal-l412)
- [The proof on a real machine: linbench](#the-proof-on-a-real-machine-linbench)
- [What it does not do](#what-it-does-not-do)

## What changes for the user

**Installed by the package** (Debian, CPack, RPM, Arch):

- **indiserver is a unit of its own, `ostserver-indiserver.service`**, run as ostserver's user, with `-r 0` and the
  FIFO through which ostserver starts the drivers. `ostserver.service` wants it and starts after it. An indiserver
  that dies is started again by systemd within 2 s (`Restart=always`, `RestartSec=2`); the drivers it ran are not:
  the front's « load the configuration » (`YK`) starts them, as after a `YA` today ([below](#what-it-does-not-do)).
- **indiserver survives every restart of ostserver** (its crash, `Restart=on-failure`, its watchdog, `systemctl
  restart ostserver`): ostserver started again finds it, and its drivers, and starts none of them a second time (the
  base's own guard, `a0c97bde`, since L4.4's retirement).
  Stopping ostserver no longer stops indiserver: `systemctl stop ostserver-indiserver` does.
- **The front's gestures on indiserver drive the unit** (the human's decision of 2026-11-15, « Ils pilotent
  l'unité »): start (`YA`) restarts the unit — it starts it when it is stopped —, stop (`YZ`) stops it, the kill of an
  INDI process in the processes' list (`YT`) restarts the unit with every one of its processes killed first, indiserver
  and its drivers; ostserver kills no process by its PID. Their meaning for the user does not change; what each did
  is in ostserver's log (« indiserver's unit: systemctl … done », or « failed » with what systemctl said).
- **A polkit rule** (`/usr/share/polkit-1/rules.d/50-ostserver-indiserver.rules`) lets ostserver's user start, stop,
  restart and signal that unit, and no other unit; the package's scripts write that user into it, as they write
  `User=` of the two units. The packages depend on indiserver (`indi-bin` on Debian; `libindi` on RPM and Arch, which
  they required already) and on polkit (`polkitd | policykit-1`, `polkit`).
- **ostserver.service is `Type=notify`** (L4.8, L4.11): the unit is « activating » until ostserver serves its clients,
  then « active »; an ostserver whose event loop is held 30 s (`WatchdogSec=`) is ended by systemd (`Result=watchdog`)
  and started again; the restarts wait 5 s, then 10, 20 and 40 s at each fall after it (systemd 254 and later; 5 s each
  time on an older one, as before); a worker the kernel kills for the memory leaves the unit running, and the
  controller restarts the worker as after any fall (`OOMPolicy=continue`). `ostserver.parms` and the drop-in the
  scripts write (`User=`, `WorkingDirectory=`) are as they were.
- **`--indiserver` in `ostserver.parms` is no longer applied to the packaged service**, whatever it says: an
  `ostserver.parms` kept across an upgrade, which says `Y`, gives a line in the log (« (--indiserver=Y not applied) »)
  and nothing else. The skeleton of new installs comments the option out. OST's documentation of the service
  (`documentation/content/install/service.*.md`, which shows `--indiserver=Y` in its example and its table) is not
  changed by the lot: what it says there is now true of a run by hand only.
- **A purged package leaves no drop-in of its units** (L4.12, #634): the two files the scripts write under
  `/etc/systemd/system/` — `ostserver.service.d/local.conf` (`User=`, `WorkingDirectory=`) and
  `ostserver-indiserver.service.d/local.conf` (`User=`) — go at the package's final removal: `apt purge` (a plain
  `apt remove` keeps them, as Debian keeps a package's configuration until the purge), `rpm -e` / `dnf remove`,
  `pacman -R`; their directories too, when nothing else is left in them. A file of the administrator's there (an
  `override.conf`) stays, and its directory; `~/.ost`, its `ostserver.parms` and `/var/lib/osterix` are never
  touched. A switch between `ostserver` and `ostserver-complete`, either way, and an upgrade keep the drop-ins of the
  package then installed, written by its scripts with its user, the purge of the one left behind included
  ([below](#the-drop-ins-at-the-removal-l412)).

**In every mode** (L4.10, #622): a client's `MR` (the rescan of the module libraries) no longer holds ostserver while
the probes run: its other messages are answered meanwhile, and `controllerdata.libraries` comes once the rescan ends
([below](#what-a-client-sees-of-an-mr-l410)).

**In every mode** (L4.7, #617): every driver of the configuration is started when ostserver starts. ostserver holds
indiserver's FIFO open for writing from the moment it finds indiserver reading it, and writes every start and stop
through it; until then, now and then, one driver of a burst was refused (« Cannot start driver …: FIFO not available
(No such device or address) » in the log), its device never came, and no module could connect it.

**Run by hand, or by the bench** (no `OST_INDI_UNIT` in ostserver's environment): `--indiserver=Y` and `N` as before,
but:

- indiserver, `pgrep` and `iw`, which ostserver starts, inherit nothing of ostserver but their standard channels; the
  FIFO is made again without starting `rm` nor `mkfifo` (L4.1, O-043);
- an indiserver adopted as an orphan (« Reusing orphaned indiserver ») is watched: its end is logged (« The adopted
  indiserver (PID n) is gone »), the state the front reads is « D » and the PID forgotten, so that a `YZ` signals no
  process that has taken its PID since; ostserver's own indiserver's PID is forgotten at its end too (L4.2, O-044);
- ostserver started again on an indiserver that runs — the orphan — starts no driver of its configuration a second
  time (O-087: the base's guard, `a0c97bde`, L4.4 retired).

**Everywhere**: while indiserver is away, an INDI module logs its loss once (« Indi server connection lost,
reconnecting »), then its return once (« Indi server connected »), and nothing in between, where it logged an error,
and libindi a line on stderr that a worker's output carries into ostserver's log, every 2 s (L4.3, O-046).

## The patches

| Patch | Constat | What it does | Depends on |
|---|---|---|---|
| L4.1 `01-processes-without-inherited-descriptors.patch` | O-043 | the controller starts indiserver, `pgrep` and `iw` through `startInheritingNothing()`, L6.6's child-process modifier (`ModuleProcessProxy::inheritNothing()`, public since L5.4); the FIFO removed and made by `QFile::remove()` and `mkfifo()` | L5.4 |
| L4.2 `02-adopted-indiserver-watched.patch` | O-044 | an adopted indiserver watched by a pidfd (`pidfd_open()`, Linux 5.3) under a `QSocketNotifier`: its end logged, the state « D », the PID forgotten; `stopIndi()` forgets the watch of what it stops; `processFinished()` forgets ostserver's own indiserver's PID | — |
| L4.3 `03-indiserver-absence-logged-once.patch` | O-046 | once the absence is logged (by `serverDisconnected()`, or a `connectIndi()` that failed), `connectIndiTimer()` calls `connectIndi()` only when the server accepts a connection, asked by a plain socket; `connectIndi()` itself unchanged | L2.3, L2.4 |
| L4.4 `04-no-second-driver-on-a-running-server.patch`, retired in #613: no file, the base's `a0c97bde` guards the same | O-087 | `startIndiDriver()` skips a driver whose binary runs, not a zombie, as a child of an indiserver (`/proc`) | — |
| L4.5 `05-indiserver-unit.patch` | (T9a) | with `OST_INDI_UNIT` and `OST_INDI_FIFO` in its environment, ostserver starts no indiserver whatever `--indiserver` says, `YA`, `YZ`, `YT` run `systemctl` on the unit (`pilotIndiUnit()`); the FIFO's path defined once in the controller, wherever it is opened | L4.1 |
| L4.6 `06-indiserver-unit-package.patch` | (T9a) | the unit, the environment file, the polkit rule, `ostserver.service` (`Wants=`, `After=`, `EnvironmentFile=`), their installation by CMake (Runtime and Complete), the Debian install lists, the dependencies, the scripts that write the user and stop the units, the skeleton | L4.5 |
| L4.7 `07-fifo-held-open.patch` | (#617) | the controller holds one end of indiserver's FIFO open for writing from the moment a probe finds indiserver reading it (its start, an orphan's adoption, the unit's FIFO) or from its first command, and writes every start and stop through it (`writeIndiFifo()`): indiserver no longer reads an end of file after each command; the end dropped when the FIFO is made again and when indiserver is stopped, opened again for a FIFO that names another file or lost its reader (`EPIPE`, its `SIGPIPE` blocked and taken back), not inherited | L4.2, L4.5 |
| L4.8 `08-ready-and-watchdog.patch` | (T9b) | systemd's notification protocol by hand, in `main()` (`SystemdNotifier`): with `NOTIFY_SOCKET`, `READY=1` from the event loop's first turn, and with `WATCHDOG_USEC` too, `WATCHDOG=1` from a timer of the loop every quarter of it; `NOTIFY_SOCKET`, `WATCHDOG_USEC`, `WATCHDOG_PID` taken out of the environment before the controller starts any process; `WATCHDOG_PID` not compared; without `NOTIFY_SOCKET`, nothing read, changed nor sent | — |
| L4.9 `09-hook-held-event-loop.patch` | (T9b) | a test hook, `OST_TEST_HOLD_LOOP_MS=<after>:<for>`: the event loop held `<for>` ms by a sleep, `<after>` ms after it starts; unset, no timer | L4.8 |
| L4.10 `10-rescan-off-the-loop.patch` | (T9b) | `checkModules()` in three steps, planned and applied on ostserver's thread, probed on any; at an `MR` (`rescanModules()`) the probes on a thread of their own, the loop free, the libraries published at the end, one rescan per `MR` received meanwhile | L5.4, L11.8 |
| L4.11 `11-ostserver-unit-notify.patch` | (T9b) | `ostserver.service`: `Type=notify`, `NotifyAccess=all`, `TimeoutStartSec=120`, `WatchdogSec=30`, `RestartSec=5` with `RestartSteps=3` and `RestartMaxDelaySec=40`, `OOMPolicy=continue`; `ExecStart=` unchanged | L4.6, L4.8 |
| L4.12 `12-dropins-removed-at-final-removal.patch` | O-106 | the two `local.conf` the installing scripts write (`ostserver.service.d/`, the base's; `ostserver-indiserver.service.d/`, L4.6's) removed at the final removal, then each directory if empty, never while either unit file is on disk: Debian's `postrm` at `purge` (`cmake/cpack/postrm`, both packages: CPack's `CONTROL_EXTRA`, `debian/rules`' copies), RPM's `postun` (`cmake/cpack/rpm/postun`, both: `CPACK_RPM_*_POST_UNINSTALL_SCRIPT_FILE`), Arch's `post_remove` (both `.install`) | L4.6 |

L4.5 depends on L4.1 for the function that starts `systemctl`; it depended on L4.4 because the unit's indiserver outlives
every restart of ostserver, and without that guard each restart would start the configuration's drivers again on it: on
`2579a243` the guard is the base's (`a0c97bde`), and L4.4 is retired. L4.3 takes
L2.3's handler and L2.4's timer, which it changes. L4.2 applies alone on the base and at every position. L4.7
takes L4.5's FIFO path (`_indiFifo`) and its probe of the unit's FIFO, and L4.2's `stopIndi()`, which it changes; it
came after every patch that changed `src/controller.cpp` then, so that the blobs of no patch after it move. L4.8 to
L4.11 come after it and after L1.10, at the end of the index, for the same reason (`src/controller.cpp`,
`ostserver.service`): L4.8 applies alone on the base and at every position; L4.9 sits beside it in `main()`; L4.10 takes
L5.4's probe and `checkModules()`, and L11.8's `libosttools`, which the scan leaves out; L4.11 takes L4.6's
`ostserver.service` and L4.8's notifications, which its `Type=notify` waits for. L4.12 takes L4.6's second drop-in,
indiserver's, which it removes, and L4.6's lines beside its own in `DebianPackage.cmake` (the Runtime's dependencies, a
dependency's text, which the rules let it take); written on the base and L4.6's closure, it is the last of the index, no
patch after it touching its files.

## How it is made, and why

- **How ostserver knows it runs under the unit**: its environment, not `--indiserver`. `ostserver.service` reads
  `/usr/share/ostserver/ostserver-indiserver.env` (`EnvironmentFile=`), which `ostserver-indiserver.service` reads too:
  `OST_INDI_UNIT=ostserver-indiserver.service`, `OST_INDI_FIFO=/tmp/ostserverIndiFIFO`. This is **the FIFO's one
  definition** for both units: the unit's `ExecStartPre=` and `ExecStart=` take `${OST_INDI_FIFO}`, ostserver reads it
  from its environment (and logs an error, starting no driver, when the unit is named without its FIFO). A mode of
  `--indiserver` would not have held across an upgrade: `ostserver.parms` is copied from its skeleton only when it does
  not exist (`postinst`), and every upgraded machine keeps `--indiserver=Y`; ostserver would go on starting
  indiserver, and killing by its PID one that systemd supervises. The file lives under `/usr/share`, the package's,
  replaced at each upgrade: it is not a configuration file. Out of the unit, the controller's own path is the FIFO's,
  defined once in the controller (`_indiFifo`) where it was written six times.
- **Wanted, not required**: with `Requires=` (or `BindsTo=`), systemd stops or restarts a unit when the unit it
  requires is explicitly stopped or restarted (systemd.unit(5), `Requires=`): `YZ` would stop ostserver itself, and
  `YA` restart it. `Wants=` and `After=` start indiserver's unit with ostserver's and before it, and propagate neither.
  No `PartOf=` on indiserver's unit either: ostserver's restart would take indiserver with it, the case O-087 is
  about.
- **The gestures**: `YA` is `systemctl restart` — what the front's start meant (start an indiserver, the one there
  killed first), and a stopped unit is started by it; `YZ` is `systemctl stop`; `YT`, the kill of a process the front
  names, is `systemctl kill --signal=SIGKILL` then `systemctl restart`: the unit's processes, indiserver and its
  drivers, killed by systemd, and the unit back; the PID the front gave is checked to be an INDI process, as before,
  and not signalled by ostserver. Each step is a `systemctl` started inheriting nothing, with `--no-ask-password`, and
  `--user` when ostserver runs under a user's manager (its cgroup, `/proc/self/cgroup`, is under `user@<uid>.service`).
  The state the front reads (« U », « D ») follows the bus: what the unit's indiserver is, ostserver learns by
  connecting to it.
- **The rule**: polkit's action `org.freedesktop.systemd1.manage-units`, with the details systemd gives it (`unit`,
  `verb`): the unit `ostserver-indiserver.service`, the verbs `start`, `stop`, `restart` and `kill`, the subject
  ostserver's user. The narrowest that lets the three gestures work: one unit, one user.
- **The orphan's end**: a pidfd, rather than the bus's disconnection: the socket of a process that ends is closed
  before the process becomes a zombie, so its state read at the disconnection can still be « running »; a pidfd
  becomes readable once the process has ended, whoever reaps it (here the bench, which plays init).
- **No second driver**: the controller's lists of active drivers hold what its bus client has been told, and
  `loadConf()` starts the drivers in the constructor, right after the bus client connects, before indiserver has
  replayed its devices. The processes of the system say it at once: a process of the driver's binary whose parent is
  an indiserver.
- **The FIFO held open** (L4.7): indiserver reads its FIFO until its last writer closes it, then closes its end and
  opens it again (`Fifo::read()`); a writer that holds the FIFO open is all it takes for indiserver never to read that
  end of file. The end held is the one the probe that found indiserver reading the FIFO opened — the start of
  ostserver's own indiserver, an orphan's adoption, the unit's FIFO —, or the first command's when no probe came first
  (`--indiserver=N`). Not `O_RDWR`, which Linux allows on a FIFO and which never fails: a command written while no
  indiserver reads would wait in the pipe for the next one on the same file (the unit's FIFO outlives indiserver), and
  the front would no longer be told that its start was not sent; with `O_WRONLY`, a command to a FIFO nobody reads
  fails as it did. A write to a FIFO whose reader is gone raises `SIGPIPE`, which would end ostserver: it is blocked
  around the write and taken back (`sigtimedwait()`), the end dropped, the FIFO opened once more. No delay, no retry
  but that one: the open that fails is the open that failed before.
- **One line per absence**: `connectIndi()` is classified API on the contract of a module (L5.12), and a module that
  calls it itself gets what it got. The timer is internal: it no longer calls `connectIndi()` while the server refuses
  connections, which it asks with a socket of its own (connected and closed at once: indiserver sees a client come and
  go, which it logs only in its verbose modes).

## What the bench proves

The bench plays systemd, as it does for ostserver's unit ([the drops](../../README.md#the-drops)). Each patch's
expectation, the part that holds it, and what the series without the lot gives (trial run 5688, job `without-lot`:
the six parts, each red on its expectation alone; the same parts green with the lot, job `green`, 136 s of bench). Each
patch alone, with what depends on it in the lot, below.

| Patch | The part | Its expectation | Without the patch |
|---|---|---|---|
| L4.1 | `nominal` | `nominal.indiserver_inherited`: indiserver's descriptors above 2 that ostserver holds too (the same socket, pipe or file in `/proc/<pid>/fd` of both), none | indiserver holds four of ostserver's sockets, its descriptors 7 to 10 (`socket:[…]`, the same inodes in ostserver's table); linbench saw two pairs of Unix sockets, its 11 to 14 |
| L4.2 | `orphan` | `orphan.after_death`: the adopted indiserver's end logged, the state « D », no « Orphaned indiserver stopped (PID n) » at the `YZ` that follows | `{'logged': False, 'state': 'U', 'yz_signals_its_pid': True}`: nothing logged in 60 s, the state still « U » 20 s later, and the `YZ` sends SIGKILL to the dead indiserver's PID (« Orphaned indiserver stopped (PID n) ») |
| L4.3 | `absence` | `absence.expected`: each INDI module (GlobalDatastore, Inspector, Navigator) logs its loss once, nothing about its connection in between (its errors, its worker's output), its return once, over 35 s without indiserver | over 35.8 s, between the loss and the return, 18 lines of the GlobalDatastore (« Couldn't connect to Indi server », every 2 s), 54 of each worker (that error, and libindi's « INDI::BaseClient::disconnectServer: Already disconnected. » and « INDI::BaseClient::connectServer: creating new connection... », its output); ostserver's stderr 54 lines, 18 with the patch (the controller's bus client) |
| L4.4 | `drops:ostserver` | `drops.ostserver.drivers`: one process of each driver of `bench` once ostserver is back | two processes of each driver, `{'indi_simulator_ccd': 2, 'indi_simulator_telescope': 2}`; everything else of the drop as before |
| L4.5 | `indiunit` | `indiunit.*`: ostserver started with the package's environment and `--indiserver=Y`, under strace: the unit's indiserver its own at the start and after its kill and restart, one process of each driver; `YA`, `YZ`, `YT` each give their `systemctl` calls and their effect; no signal of ostserver's processes to a process of the unit; nothing inherited by `systemctl` | ostserver takes the unit's indiserver for an orphan (« Reusing orphaned indiserver »): no `systemctl` for `YA`, `YZ` nor `YT`, the unit not restarted; `YZ` and `YT` send SIGKILL by PID (`signals_to_the_unit`: `kill(<indiserver>, SIGKILL)`); after ostserver's restart two processes of each driver (L4.4 out with it) |
| L4.6 | `package` | `package.expected`: the files the build's install script gives the components Runtime and Complete, copied as the packages install them; the units' lines, the environment file, the rule; the packages' dependencies and install lists; the scripts' lines that write the user, played on the copies; the scripts that stop the unit | none of the three files installed, the dependencies, the install lists, the scripts' lines and the stops absent |
| L4.7 | `fifo` | `fifo.*`: ostserver on `masters`, indiserver's openings of its FIFO after the first delayed 300 ms: every device of d1 connected within 90 s, no « FIFO not available », indiserver never opens its FIFO again | the eight starts refused (« FIFO not available (No such device or address) »), the eight devices absent after 90 s, the FIFO opened again once (trial run 6031) |
| L4.12 | `package` | `package.removal` (`wiring`, `sequences`): the postrm, postun and post_remove wired on the four packagings; each manager's sequences played on a root of the bench's ([below](#what-the-bench-plays)): no drop-in nor empty directory left by a final removal, both kept by a Debian `remove`, the installed variant's (its user) after an upgrade and a switch, the administrator's `override.conf` and the user's data kept, no script failed | the wiring without them; each final removal (purge, erase, `pacman -R`, twelve sequences of the 36) leaves both `local.conf` with the first user, and their directories (trial run 6701, job `without-l412`) |

**Each patch red alone** (trial run 5690, one job per patch, each the series without the patch and what depends on it
in the lot, only the part of its proof played, red on its expectation and on no other line of the bench's failures):

| Job | Taken out | Part | Red on |
|---|---|---|---|
| `red-l41` | L4.1, L4.5, L4.6 | `nominal` | `nominal.indiserver_inherited`: four of ostserver's sockets, indiserver's descriptors 7 to 10 |
| `red-l42` | L4.2 | `orphan` | `orphan.after_death`: `{'logged': False, 'state': 'U', 'yz_signals_its_pid': True}` |
| `red-l43` | L4.3 | `absence` | `absence.modules`: 18, 54 and 54 lines between the loss and the return |
| `red-l44` | L4.4, L4.5, L4.6 | `drops:ostserver` | `drops.ostserver.drivers`: two of each driver |
| `red-l45` | L4.5, L4.6 | `indiunit` | `indiunit.YA`, `YZ`, `YT` (no `systemctl`), `signals_to_the_unit` (`kill(<indiserver>, SIGKILL)`) |
| `red-l46` | L4.6 | `package` | `package.Runtime`, `Complete`, `depends`, `scripts`, `stopping_scripts` |
| `red-l412` (trial run 6701, job `without-l412`) | L4.12 | `package` | `package.removal`: the wiring of the four packagings, the twelve sequences of final removal |

## The starts that lost a driver: the FIFO held open (L4.7)

**What the job saw** (#617). From the move to `2579a243` (#613), `CI / ost-bench` went red about one run in two, OST's
tree the same blob for blob between a red run and a green one: red, the runs 5940 and 5950 (PR #614), 5981, 5984, 5991
and 5994 (PR #616); green, 5955, 5968, 5978 and 5997. Two symptoms, never the same start twice:

- **S1**, a start of OST where a device is not connected within the bench's 90 s: on d1, `start_masters()`
  (`5_App/ost/ost_bench.py:3964-3967`), « on `stars`, not connected: ['GPS Simulator'] » (5984), « on `park` …
  GPS Simulator » and « on `poses` … Dome Simulator » (5991); on `bench`, `start_bench()` and its `wait_ready()`
  (`ost_bench.py:1764-1771`, `:1590`), « OST on `bench` did not reach its nominal state (drop-indiserver): Telescope
  Simulator not connected; no position of the navigator's mount » (5981; 5950 the same on `drop-driver`);
- **S2**, the drop of indiserver, its second remedy, the mount not connected (`mount_connected` false, 5994).

**One cause for both.** S2's remedy, `restart-unit`, is a start of OST too: `remedy()` kills everything and starts
ostserver on `bench` again (`ost_bench.py:1893-1900`), then waits for the nominal state (`wait_ready()`, 60 s, and 60 s
more before `health()` reads the mount); the mount still absent after both is S1 on `bench`. And in each of these starts
a driver of the configuration is never started, so that its device never comes on the bus, whatever waits: its
`CONNECTION` is not « not yet On », it does not exist (`indi_getprop` answers nothing for the device).

**Measured.** Trial run 6020: 600 starts of OST on `masters` (d1's eight drivers), the series as `main` has it, the
runner loaded by one busy loop per core, indiserver in its verbose mode (`-vvv`, to a file of its own), each start's
devices timed. 599 starts: every device connected, the last
within 0.6 to 4.5 s of the start (the median 0.9 s). One start, the 234th: Guide Simulator never came, absent from
indiserver 90 s later, and ostserver's log, among the eight starts it sent:

    [17:26:52.048] [INFO] Sent start command for driver: indi_simulator_gps
    [17:26:52.048] [ERROR] Cannot start driver indi_simulator_guide: FIFO not available (No such device or address)
    [17:26:52.050] [INFO] Sent start command for driver: indi_simulator_telescope

Before it, trial runs 6011 and 6014: 105 starts (45 on an idle runner, 60 on a loaded one), none lost. One start in
some hundreds, on a bench that starts OST more than a hundred times per run, is the one red in two.

**The mechanism**, in OST and in indiserver:

1. ostserver writes each command to indiserver's FIFO by opening it, `O_WRONLY | O_NONBLOCK`, writing and closing it:
   `startIndiDriver()` (`src/controller.cpp:1724-1733` of `2579a243`; `:2090-2098` with the series), `stopIndiDriver()`
   (`:1780` of `2579a243`; `:2146`); it probes the FIFO the same way, opened and closed, before the drivers: the start
   of its indiserver (`startIndi()`, `:1648`; `:2008`), an orphan's adoption (`:1594`; `:1951`), the unit's FIFO (L4.5,
   `:224` with the series).
2. indiserver, each time it reads an end of file on its FIFO — its last writer gone —, closes its end and opens it
   again: `Fifo::read()`, `indiserver/Fifo.cpp:206-217` of INDI 2.2.4 (`478d34a`, the version of the job's image).
   Between the two the FIFO has no reader, and a writer's non-blocking open fails there with `ENXIO` (fifo(7)); a
   command written after indiserver's end of file and before its close is discarded with the pipe.
3. `loadIndiConfiguration()` (`controller.cpp:776-792` with the series) starts the configuration's drivers one after
   the other, eight on d1 within some 25 ms, each start preceded by the base's guard that reads every process of
   `/proc` (`scanIndiOsProcesses()`, `a0c97bde`). The probe's close and each start's close give indiserver an end of
   file; a start whose open falls in the gap the previous one opened is refused: the controller logs the error and goes
   on, the driver never runs, and nothing starts it again. Each start after the first is such a chance: one on
   `bench`, seven on d1; a loaded runner, where indiserver can be descheduled between its close and its open, widens
   the gap (not measured apart).

What made it frequent from `2579a243` on is not established here: the writes and the probes are the same on `e2f899ba`
(four opens of the FIFO, and L4.4's read of `/proc` before each start), and this ticket measured on `2579a243` only.
What the series did measure is that a start lost to the FIFO is the starts' red, and that holding the FIFO removes it.

**On a real machine**: the same. A Pi, a configuration of several drivers, a busy start: a device that does not
appear, until the user loads the configuration again (`YK`). Not a delay of 90 s to connect a device: a device that
was never started.

**The fix, in OST** (L4.7, [the patch](07-fifo-held-open.patch)): [how it is made](#how-it-is-made-and-why). The bench
is unchanged but for the part that proves it: no delay of its lengthened (the 90 s of `start_masters()` and of
`wait_ready()`, the 60 s of the drops, as they were), no start retried, no red turned into a warning.

**The reproduction**, the part `fifo` ([the bench's README](../../README.md#indiserver-under-systemd)): the gap that
lasts microseconds held open 300 ms, by a library preloaded into indiserver (`5_App/ost/tests/fifo_reopen_delay.c`)
that delays each opening of the FIFO but the first. Trial run 6031, one job, one build: the series without L4.7, the
eight starts refused (« FIFO not available (No such device or address) » eight times), the eight devices absent after
90 s, indiserver's FIFO opened again once (after the probe that found it ready); then ostserver built again with L4.7,
the eight connected at the first dump read, no error, the FIFO never opened again. On the delivered tree, trial run 6047 (commit `60ac228`, `OST_BENCH_ONLY=fifo`, two jobs of `bench.sh`): job
`without-l47`, L4.7's line taken out of the index and its file removed, red on the part's three expectations alone
(`fifo.not_connected` the eight devices, `fifo.fifo_unavailable` 8, `fifo.reopened` 1); job `with-l47`, the series as
delivered, green, the devices connected 0.05 s after the first dump, no error, no reopening.

**Its expectations** (`expectations.json`, `fifo`): a part of its own, its values what the patch claims (every device,
no refused command, no reopening); no other expectation moves: L4.7 changes nothing the other parts observe but their
starts no longer losing a driver. The nominal run's `indiserver_inherited` sets the FIFO apart, which ostserver now
holds open as indiserver does.

**The job's stability.** `CI / ost-bench` played again and again on the tree of L4.7 (`c54f26e`, then `2d034ca`
and `4cc346e`, the same tree, the CI played again), each run `ci.yml` on the branch: 6050 green; 6064 red at its first
step, before OST (« Unable to connect to lcars-apt-cache:3142 », then « Package 'ninja-build' has no installation
candidate »: the runner's apt cache down); 6066, 6069, 6075 and 6076 green; then 6082 red on another part,
`slavegone` (`navigator_killed` `navigatorerror`, where `slavelost` is expected), every other part green, `fifo`
and the starts of `start_masters()` and `start_bench()` among them. 6082's red is a third defect, of the navigator and not of the starts: a position the mount sent at rest,
read after the goto, ended the navigator's goto at once (`a64ff7d8`), fixed by L1.10 in the same ticket
([L1's README](../01-isolated-fixes/README.md#the-end-of-a-goto-l110)). The five consecutive runs of the delivered
tree are in [the bench's README](../../README.md#the-job-its-values-at-delivery).

## ostserver under systemd: ready, its watchdog, its backoff (L4.8 to L4.11)

**What was** (T9b, #622, the plan of the framework's § 3.2, item 5). `ostserver.service` was `Type=simple`,
`Restart=on-failure`, `RestartSec=5`: systemd saw only an ostserver that had died. One whose event loop was held for
good (a call that blocks, a wait without end) stayed « active », its clients without an answer, and nothing started it
again; the unit was « active » from the fork on, before ostserver listened; a fall at each start was started again
every 5 s, without a backoff; and under the default `OOMPolicy=stop`, a worker the kernel killed for the memory
stopped the whole unit (linbench, `essais/2026-11-15-linbench-t9.md`, Q3: the unit ended `oom-kill`), the contrary of
L6.7, which restarts a worker that fell. T9a (#588) put indiserver in a unit of its own, so that a restart of ostserver
no longer touches the drivers: the restarts below are safe for them.

### L4.8: READY=1 and the watchdog's beat

- **The protocol by hand** (L4.8, `SystemdNotifier` in `src/ost.cpp`): one datagram per state to the socket
  `NOTIFY_SOCKET` names, a path or an abstract name (sd_notify(3)). ostserver takes **no new dependency**: neither
  libsystemd nor anything else, and the packages' lists of dependencies (Debian, RPM, Arch) are unchanged. Without
  `NOTIFY_SOCKET` — the bench, a script, a run by hand, every install without the unit — nothing is read, nothing is
  taken out of the environment, nothing is sent.
- **`READY=1` from the event loop's first turn**, a timer of 0 ms armed once the controller is constructed. Not at the
  `listen()` of the WebSocket server: it listens in the controller's constructor (`new WShandler`,
  `src/controller.cpp:86` of `2579a243`, its `listen()` at `src/wshandler.cpp:84`), before the module libraries' scan
  (`checkModules()`, `:152`, 30 s for each library whose probe hangs) and indiserver's start, and the loop runs only at
  `QGuiApplication::exec()` (`src/ost.cpp:228`). Between the two a client's TCP connection succeeds (the kernel's
  queue), but its WebSocket handshake is not answered; sent at the loop's first turn, `READY=1` says what the unit's
  « active » should: a client is served.
- **`WATCHDOG=1` from a timer of the loop**, every quarter of `WATCHDOG_USEC` (7.5 s under `WatchdogSec=30`), within
  the half sd_watchdog_enabled(3) asks for. The beat is the loop's own: a loop held longer than `WatchdogSec=` sends
  none, and systemd ends ostserver. A thread that beat on its own would beat for a frozen ostserver.
- **systemd's variables kept from the children**: `NOTIFY_SOCKET`, `WATCHDOG_USEC` and `WATCHDOG_PID` are taken out of
  ostserver's environment in `main()`, before the controller starts anything. Every process ostserver starts —
  indiserver, the workers, the probes, `systemctl` — would inherit them, and under `NotifyAccess=all` systemd takes a
  message from any process of the unit: a child that sent `WATCHDOG=1` would hide a frozen ostserver.
- **`WATCHDOG_PID` not compared** with ostserver's PID. systemd gives it its main process's PID, which is the shell's:
  the unit starts ostserver through `/bin/sh -c '… | xargs … /usr/bin/ostserver'`. libsystemd's
  `sd_watchdog_enabled()` answers « no watchdog » to a process whose PID is not `WATCHDOG_PID`: an ostserver relying on
  it would never beat, and fall at each `WatchdogSec=` (the scoper's verdict of #622, correction 2). The bench sets it
  to the shell's, as systemd does, and the beats come all the same.

### L4.9: the test hook that holds the loop

`OST_TEST_HOLD_LOOP_MS=<after>:<for>`, as the hooks of the lot L5 (L5.6, L5.8): an environment variable read once in
`main()`, never set but by the bench; set, a single-shot timer of the loop sleeps `<for>` ms `<after>` ms after the
loop starts, and logs it as a warning; unset, no timer, nothing changes. It is the bench's only way to hold the loop
on purpose, which is what proves that the beat is the loop's: a beat sent from a thread of its own would go on through
the hold. It comes after L4.8, beside it in `main()`, and proves nothing without it.

### L4.10: an MR off the loop

Its probes on a thread of their own (`rescanModules()`). A probe blocks its caller until it answers, ends
or reaches its bound (`OST::Probe::BOUND_MS`, 30 s, `05-core-module-boundary/04-probe-in-a-worker.patch:371-372`,
`:482`), and `MR` called `checkModules(true)` on the loop (`src/controller.cpp:935-937` of `2579a243`): under the
watchdog, a client's `MR` and one library whose probe hangs would be a missed beat for a legitimate gesture. The scan
is planned on ostserver's thread (the libraries found, the base's rows), probed on the thread, applied on ostserver's
thread once the thread ends (the log, the base, `controllerdata.libraries`). The start's scan is as it was, in the
controller's constructor, before the loop runs: it is no beat missed but a longer start, which `TimeoutStartSec=`
covers, and the watchdog starts only once the start is over (systemd.service(5), `WatchdogSec=`: « The watchdog is
activated when the start-up is completed »).

### What a client sees of an MR (L4.10)

- **Before**: from its `MR` to the publication of `controllerdata.libraries`, nothing from ostserver, to it nor to any
  other client: the loop waited for each probe in turn, 30 s for one that hangs. What it sent meanwhile was answered
  after, in its order.
- **After**: its other messages are answered meanwhile, the modules' events go on, and `controllerdata.libraries` comes
  once the rescan ends, as before, the libraries it read and no other. An `MR` received during a rescan is one more
  rescan after it, one per `MR` (the bench's `probe.mr_twice`: two `MR` in a row, each library probed twice). A
  module loaded (`ML`) during a rescan is created from the libraries' descriptions published before it. The lines the
  scan logs (« found library … », « Module library … not read ») come together at its end, not one per probe.

### L4.11: the unit's values

**`NotifyAccess=all`, not an `exec`**. linbench measured that, under `/bin/sh -c`, a `READY=1` sent by the
process at the end of the line is refused for `NotifyAccess=` unset, `main` and `exec`, accepted for `all`
(`essais/2026-11-15-linbench-t9.md`, Q1; the refusal shows only at systemd's debug level). An `exec` that made
ostserver the main process would take the options out of `xargs`, and write in the unit's shell what `grep` and
`xargs` do today: `ostserver.parms` keeps its meaning as it is (one option per line, the comments and the empty lines
skipped), and the drop-in the scripts write (`/etc/systemd/system/ostserver.service.d/local.conf`, `User=`,
`WorkingDirectory=`) is untouched by the lot. `all` opens the socket to every process of the unit, which is why
ostserver keeps it from its children.

Each directive, its value, why, and the version of systemd that introduced it: systemd.service(5) of systemd 259
(`/usr/share/man/man5/systemd.service.5.gz`, its « Added in version »), and systemd's `NEWS` (`/usr/share/doc/systemd/
NEWS.gz`, its sections « CHANGES WITH n »). Debian 12 has systemd 252, Ubuntu 26.04 259.

| Directive | Value | Why | systemd | An older systemd |
|---|---|---|---|---|
| `Type=` | `notify` | the unit « activating » until `READY=1` (L4.8), then « active » | older than every systemd a distribution of the series ships: systemd.service(5) dates none of `Type=`'s first values, and `NEWS`, from 38 on, does not introduce it | — |
| `NotifyAccess=` | `all` | the notifications come from ostserver, behind `/bin/sh` and `xargs`, refused under `main` and `exec` (Q1, above) | the same (`exec` added in 233, `NEWS`) | — |
| `TimeoutStartSec=` | `120` | from the start to `READY=1`, with a library whose probe hangs: linbench measured 30.3 s to the loop's first turn (Q4, `essais/2026-11-15-linbench-t9.md`), 1.56 s cold without it, on an x86-64; the bound of a hanging probe is 30 s, and the unit's FIFO is awaited 3 s at most; 120 s holds that start four times over, a Pi Zero 2 W's slower probes and a second library that hangs among them. The default would be 90 s (`DefaultTimeoutStartSec=`) | 188 (« Added in version 188 ») | — |
| `WatchdogSec=` | `30` | the longest block of the loop measured in steady running is 0.12 s (Q9, `essais/2026-11-15-linbench-t9-suite.md`, `YA` 88 to 122 ms); the longest bounded wait left on the loop under the unit is 1 s (`iw`'s `waitForFinished(1000)` of the system's watch); the `MR`, which held it 30 s per hanging probe, no longer does (L4.10). 30 s is 250 times Q9's 0.12 s for a Pi slower than linbench's i7, and ends a frozen ostserver within 30 s; ostserver beats every 7.5 s | older than the man page's dating; « usable » from 42 (`NEWS`) | — |
| `Restart=` | `on-failure` | the base's, unchanged: it covers the watchdog (systemd.service(5), `Restart=`: « Timeouts include missing the watchdog "keep-alive ping" deadline ») | older than the man page's dating | — |
| `RestartSec=` | `5` | the base's, unchanged, so that a systemd without the backoff does what the unit did; linbench saw the restart at +5.1 s, clean, one process of each driver (Q7) | older than the man page's dating | — |
| `RestartSteps=` | `3` | 5 s, 10 s, 20 s, then 40 s: the ratio (40 / 5)^(1/3) = 2, the formula of systemd.service(5); linbench measured the backoff's steps, 2, 4, 8, 16 then 32 s with `RestartSec=2`, `RestartSteps=4`, `RestartMaxDelaySec=32` (Q2) | 254 (« Added in version 254 »; `NEWS`, « CHANGES WITH 254 ») | ignored, as a key it does not know (« Unknown key name 'RestartSteps' in section 'Service', ignoring. » in the journal at the load; the scoper's reading, not measured on a 252): 5 s each time, the unit as it was |
| `RestartMaxDelaySec=` | `40` | the longest wait after repeated falls: a user's ostserver back within a minute, and a fall at each start no more than one start in 40 s. The steps follow the restarts systemd counts (`NRestarts`); systemd 258 lets a service reset them (`RESTART_RESET=1`, `NEWS`, « CHANGES WITH 258 »), which ostserver does not send ([below](#what-it-does-not-do)) | 254 (as `RestartSteps=`) | ignored, the same |
| `OOMPolicy=` | `continue` | the kernel kills the worker alone, and under `stop`, the default, systemd stops the unit (`oom-kill`); `continue` kept it running (Q3); the controller restarts the worker that fell (L6.7). No limit is set here: `MemoryMax=` is a class of service (T10) | 243 (« Added in version 243 »; `NEWS`, « CHANGES WITH 243 »: « PID 1 will now listen to Out-Of-Memory (OOM) events ») | ignored; before 243, PID 1 does not act on the kernel's OOM kills at all, and the unit runs on |

With `RestartSec=5`, the restarts never reach systemd's default limit of starts (`StartLimitBurst=5` in
`StartLimitIntervalSec=10s`): no unit of the lot sets one.

### What the bench proves

The bench has no systemd ([the bench's README](../../README.md#indiserver-under-systemd), the part `notify`): it plays
the socket systemd gives the unit, starts ostserver by the unit's own `ExecStart=` line read from the tree, and judges
the protocol; the unit under systemd is linbench's ([below](#the-proof-on-a-real-machine-linbench), steps 9 to 14).

| Patch | The part | Its expectation | Without the patch |
|---|---|---|---|
| L4.8 | `notify` | `notify.start`, `beats`, `sender`, `without`: `READY=1` once, 30.26 s after the launch, the handshake that waited since the port opened (0.05 s) answered at 30.29 s; `WATCHDOG=1` every 750 ms (a quarter of 3 s), from ostserver's PID, not the shell's; no child holding systemd's variables; without `NOTIFY_SOCKET`, nothing sent (strace) and nothing logged (trial run 6240, job `with`) | no `READY=1` within 90 s, no beat (trial run 6240, job `without-l48`, L4.8, L4.9 and L4.11 out) |
| L4.9 | `notify` | `notify.beats.none_while_held`: one gap of 6.22 to 6.75 s while the hook holds the loop 6 s, beyond the 3 s deadline, 8 or 9 beats after it (trial runs 6240 and 6244, job `with`) | no gap over 0.755 s, 24 beats in a row at their period: the hook's variable set and nothing held (trial run 6244, job `without-l49`) |
| L4.10 | `notify` | `notify.mr`: the `MR`'s scan 30.1 s, a `DU` sent 2 s after it answered at once, the longest gap between beats 0.75 s, the inspector published and not the library that hangs (trial run 6240, job `with`); and the part `probe` green as before (the same job of run 6240), its two `MR` in a row two scans | the `DU` not answered within 10 s, a gap of 30.49 s between beats (trial run 6240, job `without-l410`) |
| L4.11 | `package` | `package.Runtime.ostserver_service`, `package.Complete.ostserver_service`: the unit's ten lines, `ExecStart=` as it was | `Type`, `NotifyAccess`, `TimeoutStartSec`, `WatchdogSec`, `RestartSteps`, `RestartMaxDelaySec`, `OOMPolicy` absent (trial run 6240, job `without-l48`) |

**Each patch red alone, and the series green** (trial runs 6240 and 6244, `trial-622-notify.yml`, one build per job,
the part `notify`, and in 6240 `probe` and `package` with it; each job but `with` the series without the patch and
what depends on it in the lot, red on its expectations and on no other line of the bench's failures):

| Job | Taken out | Red on |
|---|---|---|
| `with` (6244) | nothing | green: `READY=1` 30.25 s after the launch, the handshake answered at 30.27 s; the beats 0.749 to 0.788 s apart but the 6.218 s of the hold; the `MR`'s `DU` answered at once, the longest gap between beats over the scan 0.75 s |
| `without-l48` (6240) | L4.8, L4.9, L4.11 | `notify.start` (no `READY=1` within 90 s, the handshake answered at 30.28 s), the rest of the part not reached; `package.Runtime`, `package.Complete` (the unit's seven new lines absent) |
| `without-l49` (6244) | L4.9 | `notify.beats.none_while_held` |
| `without-l410` (6244) | L4.10 | `notify.mr.answers_meanwhile`, `notify.mr.beats_kept`: the `DU` not answered within 10 s, a gap of 30.09 s between beats |

The first `with` (6240) was red on `notify.beats.never_faster`: right after the hold the beat due during it came, and
the timer fired once more at once (a gap of 0.0 s), catching up. Two beats, not one missed: the gap right after the
hold is set apart since (`notify()`), the others still judged, and 6244 green.

## The drop-ins at the removal (L4.12)

**What was** (#634, O-106). linbench purged OST's CPack package on 2026-11-27 (`essais/2026-11-27-linbench-t9b-12.md`,
C3): after `apt-get purge`, `/etc/systemd/system/ostserver.service.d/local.conf` and
`/etc/systemd/system/ostserver-indiserver.service.d/local.conf` were still there, and were removed by hand. The scripts
that install the package write them (`cmake/cpack/postinst:23-24` and `complete/postinst:39-40` of `2579a243`,
`rpm/post-runtime:14-15`, `rpm/post-complete:20-21`, `arch/ostserver.install:34-35`,
`arch/ostserver-complete.install:37-38`; L4.6 the second the same way), no package declares them, so no manager
removes them, and no script did: the Debian packages had no `postrm` (`DebianPackage.cmake`'s `CONTROL_EXTRA`, a
`postinst` and a `prerm`), the Runtime RPM no script at its removal (`POST_INSTALL` alone), the Arch packages no
`post_remove`. A purged machine kept a configuration of systemd that names a user for units that no longer exist, and
the next package found it written by no one. The defect is the base's (`5c23a681`, the first drop-in); L4.6 copied it
for indiserver's unit.

**How it is made** (L4.12, [the patch](12-dropins-removed-at-final-removal.patch)):

- **One script per manager, the same for both packages**: Debian's `cmake/cpack/postrm`, wired in the
  `CONTROL_EXTRA` of the Runtime and of the Complete, and copied by `debian/rules` (`execute_before_dh_installdeb`)
  as `debian/ostserver.postrm` and `debian/ostserver-complete.postrm`; RPM's `cmake/cpack/rpm/postun`, the
  `POST_UNINSTALL_SCRIPT_FILE` of both (not the Debian script: rpm's arguments are not dpkg's,
  `RpmPackage.cmake:9-16`); Arch's `post_remove()` in both `.install` files, which cannot share one. Each removes
  both `local.conf`, then each of their two directories with `rmdir`, which leaves a directory that is not empty.
- **At the final removal only**: on Debian at `postrm purge`, not at `remove`: the drop-ins are configuration, and a
  removal keeps a package's configuration until its purge, as dpkg keeps its conffiles. On RPM and Arch, which have no
  purge, at the removal itself.
- **Never while a variant is installed**: `ostserver` and `ostserver-complete` ship the same units (the build's install
  rules, `debian/ostserver.install` and `debian/ostserver-complete.install`) and exclude each other (Debian's
  `Conflicts:`/`Replaces:`, RPM's `Obsoletes:`, Arch's `conflicts=`, all three declared by the Complete). The variant
  switched from can run its removal with the other installed: dpkg's purge of the one left in « config-files »,
  days later perhaps; rpm's `postun` of the package the other obsoletes, which in the order of an upgrade runs after
  the new one's `post`, at `$1 = 0` ([below](#the-order-of-the-scripts)). Then the units are on disk, owned by the variant installed, and
  the drop-ins are that variant's: the script removes nothing when either `/usr/lib/systemd/system/ostserver.service`
  or `ostserver-indiserver.service` exists. It is what tells the final removal on RPM, where `$1` does not: 0 at the
  obsoleted package's erasure too. On Arch no sequence reaches it (pacman removes the conflicting package first,
  [below](#the-order-of-the-scripts)); it is there so that the three scripts keep the same rule whatever the order.
- **Nothing of the user's**: `~/.ost`, its `ostserver.parms` and `/var/lib/osterix` are his settings and his images,
  and no package owns them: no script touches them, even at the purge.
- **`systemctl daemon-reload`** after the removal, under systemd only (`[ -d /run/systemd/system ]`, as the `prerm`),
  `|| true`: a failed reload does not fail the purge.

### The order of the scripts

What each manager runs, in what order and with what arguments, from its documentation and, for pacman, its code:

- **dpkg** (Debian Policy Manual, ch. 6, « Package maintainer scripts and installation procedure »; deb-postrm(5) of
  dpkg 1.23.7). Removal (6.8, « Details of removal and/or configuration purging »): `prerm remove`, the files removed,
  `postrm remove`; « If we aren't purging the package we stop here »; at the purge, `postrm purge`. « Note that
  packages which have no postrm and no conffiles are automatically purged when removed »: with L4.12's `postrm`, a
  removed variant stays in « config-files » until its purge. Upgrade (6.6, « Details of unpack phase of installation
  or upgrade »): `old-prerm upgrade new-version`, `new-preinst upgrade old-version new-version`, the files unpacked,
  `old-postrm upgrade new-version`, then `postinst configure` (6.7). A conflicting package the new one `Replaces:`
  (6.6, and 7.4, « Conflicting binary packages », which says that dpkg removes it then): `conflictor's-prerm remove
  in-favour package new-version`, the new package's files unpacked over its own, which leave its file list, then its
  removal actions, starting with its files, those the new package has excepted, and its `postrm remove`. A package
  `Conflicts:` names, removed first when the one installed does not replace it (7.4, « the other must be removed
  first »): the reverse switch, `ostserver-complete` removed, then `ostserver` installed; a package in « config-files »
  conflicts with nothing (7.4). A package all of whose files another overwrote « disappears » (6.6: `postrm disappear`,
  no purge after): not the case of `ostserver`, whose Runtime installs its changelog (`share/doc/ostserver`), which the
  Complete does not.
- **rpm** (Fedora's packaging guidelines, « Scriptlets »): `$1` « is the number of packages of this name which will be
  left on the system when the action completes »: `%preun` and `%postun` at 0 at an erasure, at 1 at an upgrade. The
  order of an upgrade (« Ordering »): `%pre` of the new package, its installation, `%post` of the new package, …,
  `%preun` of the old package, its removal, `%postun` of the old package. An obsoleted package is erased in the
  transaction that installs the one that obsoletes it, and no package of its name is left: `$1` is 0; the bench plays
  its erasure in the order of an upgrade, and in the other order too, the erasure first, and `dnf swap` (or
  `--allowerasing`) the same both ways: the result must not depend on it.
- **pacman** (PKGBUILD(5), « INSTALL/UPGRADE/REMOVE SCRIPTING »): `pre_remove` « right before files are removed »,
  `post_remove` « right after », with the old version; at an upgrade `pre_upgrade` and `post_upgrade` (new, old), and
  « during an upgrade operation, none of the install or remove functions will be called ». The order of a
  conflicting package's removal and the other's installation is not in the manual; it is in libalpm (pacman's
  `master`, `a6f7467d`, of 2026-01-25): `_alpm_trans_commit()` (`lib/libalpm/trans.c:211-227`) commits a transaction
  that installs anything through `_alpm_sync_commit()` (`sync.c:1336-1359`), which removes « conflicting and
  to-be-replaced packages » (`_alpm_remove_packages()`) before it installs (`_alpm_upgrade_packages()`); a package
  removed so runs its `pre_remove` and `post_remove` (`_alpm_remove_single_package()` without a new package,
  `remove.c:685-734`); a function the `.install` does not define is not run (`_alpm_runscriptlet()`, `trans.c`). The
  bench plays that order, and the other, the installation first.

### What the bench plays

The part `package`, `package.removal` ([the bench's README](../../README.md#indiserver-under-systemd)): no package is
built and no manager runs. `wiring` reads which script each packaging runs at each step, where it is wired: CPack
Debian's `CONTROL_EXTRA` (the script's name is its file's), `debian/rules`' copies, CPack RPM's `*_SCRIPT_FILE`,
`arch/PKGBUILD`'s `install=` and the functions its file defines. `sequences` plays, for each of the four packagings
(`cpack-deb`, `dh`, `cpack-rpm`, `arch`), each sequence of its manager on a root of its own: a variant's files copied as
the build's install script installs them (its units among them), its scripts as `wiring` found them, run whole by `sh`
with their manager's arguments and in its order (above), `/usr/`, `/etc/`, `/var/` and `/run/systemd/system` rewritten
into the root, and a `getent` (the users' homes in the root), a `chown` and a `systemctl` of the bench's first on their
`PATH`. The user's `~/.ost` (its `ostserver.parms`, a database) and an image under `/var/lib/osterix/media/` are there
before the package. Two users: `bench-first` installs, `bench-second` upgrades or installs the other variant. The
sequences, nine of dpkg's (each played for `cpack-deb` and `dh`), nine of rpm's, nine of pacman's:

| Criterion | dpkg | rpm | pacman | What it leaves |
|---|---|---|---|---|
| the final removal of each variant | `purge` | erase at 0 | `pacman -R` | no `local.conf`, no directory |
| a removal without the purge | `remove` | — | — | both `local.conf`, `bench-first`'s |
| an upgrade of each variant | `upgrade` | `-U`, 2 then 1 | `pre_upgrade`, `post_upgrade` | both, `bench-second`'s |
| `ostserver` to `ostserver-complete` | in favour (`Replaces:`), then the purge of `ostserver` | `Obsoletes:`, both orders | `conflicts=`, both orders | both, `bench-second`'s |
| `ostserver-complete` to `ostserver` | `ostserver-complete` removed first, then its purge | `dnf swap`, both orders | `conflicts=`, both orders | both, `bench-second`'s |
| a file of the administrator's | `override.conf`, then the purge | then the erasure | then `pacman -R` | `ostserver.service.d/override.conf` and its directory; indiserver's directory gone |

And after each of the 36: the user's data as it was (`user_data`, none lost nor changed) and no script failed
(`failed`). The guard on the units is bitten on dpkg and rpm by the switches in their managers' order, on pacman by the
switches in the other order: taken out, ten sequences go red (by hand, on a copy of the scripts). The purge alone: taken
out, the four Debian `remove` sequences; `rmdir` taken out, the twelve final removals; `rm -rf` for `rmdir`, the four
sequences with the administrator's file; a removal of `/var/lib/osterix` or of `~/.ost` added, sixteen sequences on
`user_data`.

**Without the patch** (trial run 6701, job `without-l412`: L4.12's line taken out of the index and its file removed,
`OST_BENCH_ONLY=package`, the build and the proof of the series as the job plays them): `package.removal` alone red: the
wiring has no `postrm`, `postun` nor `post_remove`, and each final removal leaves both `local.conf`, `bench-first`'s, in
their directories; the upgrades, the switches and the Debian `remove` leave what they leave with it. **With it** (trial
run 6701, job `with`, the series as delivered): green.

## The proof on a real machine: linbench

To be played on linbench (Ubuntu 26.04, systemd 259), after the merge; not played by this ticket. Steps 1 to 8: T9a,
#588, played at `c19651a9`, `essais/2026-11-23-linbench-t9a.md`. Steps 9 to 14: T9b, #622, played on 2026-11-27 at
`4cacb5a5` under the system manager, `essais/2026-11-27-linbench-t9b.md`: 9, 10, 11, 13 and 14 passed; 12 diverged as
it was written, and is written again below (O-104), **not played yet** in its new form; the points that report found
wrong in the procedure are corrected where they stand, each citing it. OST built from the series as the bench builds
it, or its Debian package built by CPack (`cpack -G DEB`) from that build.

**Under the system manager** (the package installed; every step of the rule is proved here only):

1. Install: `sudo OST_INSTALL_USER=$USER apt install ./ostserver_<version>.deb`. Expected: `systemctl status
   ostserver ostserver-indiserver` both `active (running)`; `systemctl show -p User ostserver-indiserver` the user;
   `grep subject.user /usr/share/polkit-1/rules.d/50-ostserver-indiserver.rules` the user; `systemd-analyze verify
   /usr/lib/systemd/system/ostserver-indiserver.service /usr/lib/systemd/system/ostserver.service` silent; in
   ostserver's log « indiserver is the systemd unit ostserver-indiserver.service (systemctl --no-ask-password), its
   FIFO /tmp/ostserverIndiFIFO: ostserver starts no indiserver »; `ps -o pid,ppid,cmd -C indiserver` one indiserver,
   its parent PID 1 (systemd), not ostserver; `systemd-cgls -u ostserver-indiserver.service` indiserver and the drivers
   of the configuration, `systemd-cgls -u ostserver.service` ostserver and its workers.
2. As ostserver's user, the rule: `systemctl --no-ask-password restart ostserver-indiserver` succeeds;
   `systemctl --no-ask-password restart ssh` (another unit) is refused (« Access denied » / « Interactive
   authentication required »); `sudo -u nobody systemctl --no-ask-password restart ostserver-indiserver` is refused.
3. Kill indiserver: `sudo kill -9 $(pidof indiserver)`. Expected: `journalctl -u ostserver-indiserver` shows the
   failure and the restart 2 s later (`NRestarts=1` in `systemctl show -p NRestarts ostserver-indiserver`), a new
   indiserver PID; ostserver.service untouched (its PID unchanged); in ostserver's log each INDI module's « Indi
   server connection lost, reconnecting » once, then « Indi server connected » once, nothing in between; the drivers
   not running until the front's « load the configuration » (`YK`).
4. The front's start (`YA`): ostserver's log « indiserver's unit: systemctl --no-ask-password restart
   ostserver-indiserver.service done »; a new indiserver PID, the old one gone; ostserver's PID unchanged.
5. The front's stop (`YZ`): « … stop … done »; `systemctl is-active ostserver-indiserver` `inactive`, no indiserver
   nor `indi_*` process; the front shows indiserver stopped (« D »); ostserver still `active`. Then `YA` again: the
   unit `active`.
6. `YK` of the configuration, then the kill of a driver in the front's processes' list (`YT`): « … kill
   --signal=SIGKILL … done », then « … restart … done »; every process of the unit's cgroup before it gone (the driver
   named and the others, indiserver), a new indiserver, no driver; `journalctl -u ostserver-indiserver` the kill by
   systemd; ostserver's PID unchanged.
7. ostserver killed alone (criterion 7): `YK` of the configuration, then `sudo kill -9 $(pidof ostserver)`. Expected:
   systemd starts ostserver again after `RestartSec=`, 5 s at its first fall since it was started by hand
   (`systemctl show -p NRestarts ostserver` 0 before; the falls after it wait longer, step 11); indiserver's PID
   unchanged; ostserver's log « Driver already running at OS level, skipping: <driver> » for each driver of the
   configuration (the base's guard, `scanIndiOsProcesses()` in `startIndiDriver()`, `src/controller.cpp:1706-1721` of
   `2579a243`, `a0c97bde`; at `c19651a9`, « Driver already running at OS level, skipping: indi_simulator_ccd »);
   `pidof indi_simulator_ccd | wc -w` (or each driver of the configuration) 1 — not `pgrep -c indi_simulator_ccd`,
   which counts 0 whatever runs: pgrep matches a pattern against the process name, « limited to the 15 characters
   present in the output of /proc/pid/stat » (pgrep(1), NOTES), `indi_simulator_` here, and the pattern's 18 never
   match it (linbench, `essais/2026-11-27-linbench-t9b.md`, écart 4: always 0 on Ubuntu 26.04's procps; `pidof`
   counted); the modules and the front find their devices again (a goto, a shot).
8. Upgrade (criterion 1 after an upgrade): with `--indiserver=Y` uncommented in `~/.ost/ostserver.parms`, install the
   package again. Expected: the parms kept, ostserver's log « (--indiserver=Y not applied) », still one indiserver,
   the unit's.

ostserver under the unit's notifications, its watchdog and its backoff (T9b, L4.8 to L4.11, #622). Before them:
`systemctl show -p Type,NotifyAccess,WatchdogUSec,TimeoutStartUSec,RestartUSec,RestartSteps,RestartMaxDelayUSec,OOMPolicy
ostserver` gives `notify`, `all`, `30s`, `2min`, `5s`, `3`, `40s`, `continue`; `pidof indiserver` noted, for step 14.

9. Ready (criterion 1): `sudo systemctl restart ostserver &`, then `systemctl show -p ActiveState,SubState ostserver`
   every half second. Expected: `activating`/`start` until ostserver's log « systemd: READY=1 sent to NOTIFY_SOCKET
   /run/systemd/notify, WATCHDOG=1 every 7500 ms (WATCHDOG_USEC 30000000) », then `active`/`running`; a client
   connected meanwhile (the front) has its page once the unit is `active`. Then with a library whose probe hangs: the
   bench's `libostbenchhang.so` (built by `5_App/ost/tests/run.sh` into `<build>/ost-bench-tests/`) copied into
   `/usr/lib/ost/`, `sudo systemctl restart ostserver`: `activating` some 30 s (ostserver's log « Module library
   /usr/lib/ost/libostbenchhang.so not read: its probe did not describe it within 30 s »), then `active`, and no
   `Result=watchdog` nor `timeout` (`journalctl -u ostserver`): the watchdog starts at `READY=1`, the start is
   `TimeoutStartSec=`'s. Leave the library there for step 10's `MR`.
10. An `MR` with that library (criterion 4): the front's rescan of the libraries (or a client's `{"MR": {}}`). Expected:
    the front still answers during the 30 s of the probe; ostserver's PID unchanged, `NRestarts` unchanged, no
    « Watchdog timeout » in `journalctl -u ostserver`; the libraries published at the end, without
    `libostbenchhang`. Then `sudo rm /usr/lib/ost/libostbenchhang.so`.
11. Frozen, then the backoff (criterion 2): `sudo kill -STOP $(pidof ostserver)`. Expected: within 30 s, `journalctl -u
    ostserver` « Watchdog timeout (limit 30s)! », the unit killed by `SIGABRT` (its processes dumping a core: the
    same journal's « Main process exited, code=dumped, status=6/ABRT », which needs nothing else; `coredumpctl list`
    only where systemd-coredump is installed, which it was not on linbench, `essais/2026-11-27-linbench-t9b.md`,
    écart 5), « Failed with result 'watchdog' », then « Scheduled restart job, restart counter is at 1 » and a new
    ostserver 5 s later; `systemd-cgls -u ostserver.service` no process of the old one. Then four falls in a row, each
    `sudo kill -9 $(pidof ostserver)` once the unit is `active` again: the delays between each fall and the next start
    (`journalctl -u ostserver -o short-precise`, from « Failed with result » to « Scheduled restart job ») 10, 20, 40
    and 40 s, `NRestarts` 2 to 5 (linbench: 10.09, 20.04, 40.02, 40.06 s). Each such fall ends the unit
    `exit-code`, not `signal` (« Main process exited, code=exited, status=125/n/a », « Failed with result
    'exit-code' »): the unit's main process is the shell, whose last command, `xargs`, exits 125 « if the command is
    killed by a signal » (xargs(1), EXIT STATUS; linbench, the same report, step 11 and its step 12b). Then
    `sudo systemctl restart ostserver` and one more `kill -9`: `NRestarts` 5 before the restart, 0 after it, 1 after
    the fall, and the restart 5 s after the fall (linbench: 5.05 s): **a start by hand brings the steps back to 5 s**.
    Time alone does not: the next fall, more than 70 s after that one, still waits the second step, 10 s (both
    measured on systemd 259, the same report, step 11).
12. A worker killed for the memory (criterion 5, `OOMPolicy=continue`) — **not played yet** in this form (#630,
    after linbench's campaign of 2026-11-27; linbench plays it next). A module of the configuration running, its
    worker `w=$(pgrep -f '^/usr/bin/ost-worker .*--module-worker-name=<module>( |$)')`, one PID: the pattern anchored
    on the worker's binary (the package's; the build's path under a user's manager) and on the end of the module's
    name, so that it matches the worker alone — unanchored (`pgrep -f -- --module-worker-name=<module>`), it caught
    linbench's own shell, whose command line holds the pattern (`essais/2026-11-27-linbench-t9b.md`, écart 7, the
    same anchored pattern played there). The worker made the kernel's choice within the unit
    (`echo 1000 | sudo tee /proc/$w/oom_score_adj`); nothing else of the unit is touched, ostserver, `sh` and `xargs`
    at their `oom_score_adj` (the architect's decision of 2026-11-27: protecting ostserver would hide O-103, [below](#what-it-does-not-do)).
    Then the unit's swap closed and a `MemoryMax=` under the unit's memory, both posed by drop-ins of test
    (`systemctl set-property --runtime`, under `/run/systemd/system.control/ostserver.service.d/`), and both lifted
    once the worker is killed, before L6.7 restarts it (1 s):

    ```
    cg=/sys/fs/cgroup/system.slice/ostserver.service
    sudo systemctl set-property --runtime ostserver.service MemorySwapMax=0
    r=$(awk '/^RssAnon:/ {printf "%d", $2 * 1024}' /proc/$w/status); echo "$r"
    sudo sh -c "f=\$(awk '/^(active_file|inactive_file|slab_reclaimable) / {s += \$2} END {printf \"%d\", s}' $cg/memory.stat); systemctl set-property --runtime ostserver.service MemoryMax=\$((\$(cat $cg/memory.current) - f - $r / 2)); while kill -0 $w 2>/dev/null; do sleep 0.05; done; systemctl set-property --runtime ostserver.service MemoryMax=infinity MemorySwapMax=infinity"
    ```

    `r` is the worker's resident anonymous memory in bytes (`RssAnon`, proc_pid_status(5)), not 0; the limit is
    `memory.current` less what the kernel can reclaim of the unit without swap (`f`) less half of `r`; writing it is
    what makes the kernel reclaim, then kill. Should no kill come within a few seconds (the loop waiting on), `Ctrl-C`
    and lift both by hand, `sudo systemctl set-property --runtime ostserver.service MemoryMax=infinity
    MemorySwapMax=infinity`, before the removal below: the step has not been played. Expected: `journalctl -k` one « Memory cgroup
    out of memory: Killed process <w> (ost-worker) », and no other « Killed process » after it; `journalctl -u
    ostserver` the unit's line on a process killed by the OOM killer, and the unit `active (running)`, ostserver's PID
    unchanged; ostserver's log the module's fall and its restart (« Module <label> crashed (…) », « restarts in 1 s »,
    then back, L6.7). Then the drop-ins of test removed, they alone: `sudo rm` of the two files the gesture wrote in
    `/run/systemd/system.control/ostserver.service.d/` (`50-MemoryMax.conf`, as linbench's `revert` listed it, and
    `50-MemorySwapMax.conf`; `ls` the directory first), `sudo systemctl daemon-reload`; `systemctl show -p
    DropInPaths,User ostserver` names `/etc/systemd/system/ostserver.service.d/local.conf` and no file under
    `/run/systemd/system.control/`, and the user. The same without the lot (`OOMPolicy=` the default, `stop`) stops
    the unit, `Result=oom-kill` (Q3; linbench again on 2026-11-27, « Failed with result 'oom-kill' », the same
    report, step 12): `OOMPolicy=stop` posed by a drop-in of runtime written by hand
    (`/run/systemd/system/ostserver.service.d/90-oom-stop.conf`, `[Service]` and `OOMPolicy=stop`), `sudo systemctl
    daemon-reload`, `systemctl show -p OOMPolicy ostserver` `stop` before the gesture; then that file removed alone,
    and `daemon-reload` again.

    **Not `systemctl revert ostserver`**, which the step said before: it removes every `ostserver.service.d/` « with
    all their contained files », below `/etc/systemd/system` and `/run/systemd/system` (systemctl(1), `revert`),
    and with them the package's drop-in, `/etc/systemd/system/ostserver.service.d/local.conf` (`User=`,
    `WorkingDirectory=`), which the scripts write: linbench saw « Removed
    '/etc/systemd/system/ostserver.service.d/local.conf' », and the unit back to `User=ostserver` and
    `WorkingDirectory=/home/ostserver/.ost`, the drop-in written again by hand (the same report, écart 2, C1).

    **One victim, with swap or without.** As it was written, the step reclaimed the unit first
    (`echo 1G > $cg/memory.reclaim`) and set the limit 1 MiB under the `memory.current` left. On linbench, which has
    swap, the reclaim moved the unit's anonymous memory to swap (the same report, écart 3, C2, and step 12b, the
    kernel's lines): « memory: usage 1888kB, limit 1760kB », « swap: usage 18352kB », the Inspector's worker at
    `rss_anon` 0 with 1467 pages in swap (`swapents`). Its kill gave back almost nothing of what `memory.current`
    counts: « memory: usage 1784kB, limit 1760kB », still over, and the kernel killed a second process 10 ms later
    (« Killed process » at 08:27:33.126 for the worker, at .137 for the second), ostserver, the largest of the unit at
    `oom_score_adj` 0 (O-103); the unit fell, `exit-code`. Now:
    - `MemorySwapMax=0` comes first: it sets the cgroup's `memory.swap.max` (systemd.resource-control(5),
      `MemorySwapMax=`, « Added in version 232 »), and at 0 the cgroup's swap is at its limit from the start: « If a
      cgroup's swap usage reaches this limit, anonymous memory of the cgroup will not be swapped out » (the kernel's
      cgroup v2 documentation, `Documentation/admin-guide/cgroup-v2.rst`, `memory.swap.max`).
      The worker's anonymous memory stays in what `memory.current` counts, and its kill gives it back. On a machine
      without swap it changes nothing.
    - No reclaim, and the limit below what the kernel can take without swap: the unit's page cache, `active_file` and
      `inactive_file` of `memory.stat` (the kernel's lists of reclaim, where shmem is not: « shmem pages are on anon
      memory management lists », the same documentation, `memory.stat`), and its reclaimable slab
      (`slab_reclaimable`). All of it dropped, the unit is still half of `r` over the limit, which only an OOM kill
      meets, and the kernel takes the worker (`oom_score_adj` 1000). Once it has given back its `r`, the unit's memory
      that the kernel cannot reclaim is half of `r` under the limit: what the unit reads again of its files meanwhile
      is cache, which the kernel reclaims, and no second victim is needed.
    - What the step judges does not change: one worker killed by the kernel, the unit running, the module back.
13. Without systemd (criterion 3): after `sudo systemctl stop ostserver`, ostserver run by hand out of the unit, as
    ostserver's user, with the two variables of the unit's environment: its `EnvironmentFile=` and its
    `Environment=QT_QPA_PLATFORM=offscreen`, `cd ~/.ost && env $(grep -v '^#' /usr/share/ostserver/ostserver-indiserver.env)
    QT_QPA_PLATFORM=offscreen /usr/bin/ostserver $(grep -v '^#' ~/.ost/ostserver.parms)`: no « systemd: » line in its
    log; then `sudo systemctl start ostserver`. The environment file is what keeps a second indiserver away: without
    `OST_INDI_UNIT`, ostserver applies `--indiserver`, and step 8 left `--indiserver=Y` uncommented in
    `ostserver.parms`, so it would start an indiserver of its own beside the unit's (linbench ran it with both
    variables, `essais/2026-11-27-linbench-t9b.md`, écart 6; with the skeleton's parms, the option commented, none
    would start). What the step judges does not depend on it: the « systemd: » lines are L4.8's, sent only with
    `NOTIFY_SOCKET` in the environment, which neither variable is nor brings.
14. indiserver across each restart of ostserver (T9a's `Wants=`, no `PartOf=`): in steps 9, 11 and 12, `pidof indiserver` as
    noted before step 9, `systemctl show -p NRestarts ostserver-indiserver` unchanged, `pidof indi_simulator_ccd | wc
    -w` (each driver of the configuration) 1 after each start of ostserver (not `pgrep -c`, which counts 0: step 7).

On a systemd older than 254 (Debian 12's 252), if one is at hand: `systemd-analyze verify` of the unit, and the
journal at `systemctl daemon-reload`, name `RestartSteps=` and `RestartMaxDelaySec=` as unknown and ignored; step 11's
delays are 5 s each.

**Under a user's manager** (linbench's choice so far): units copied to `~/.config/systemd/user/` without `User=`
(and `ostserver.service`'s `ExecStart=` and `WorkingDirectory=` as the bench's build needs them), the environment file
where `EnvironmentFile=` names it, then `systemctl --user daemon-reload` and `systemctl --user start ostserver`.
Steps 3 to 7 and 9 to 11 play the same, `systemctl --user` everywhere, and ostserver's log says `systemctl --user
--no-ask-password …` and `NOTIFY_SOCKET /run/user/<uid>/systemd/notify`; step 12's cgroup is under
`user@<uid>.service`. polkit and `User=` are not used by a user's manager: step 2, and the rule's user in step 1,
prove nothing there.

## What it does not do

- **The drivers after a restart of indiserver by systemd**: not started again, as after a `YA` today; the front's
  `YK` does it. ostserver could load its configuration's drivers again when its bus connects to a new indiserver (L4.4
  makes it idempotent): not done here, a behaviour of its own to decide.
- **The controller's own bus client** (`IndiBusClient`, 13d54d53) still calls libindi's `connectServer()` every 2 s
  while indiserver is away, and libindi writes its line to ostserver's stderr (journald under systemd) at each one: L4.3
  is the modules', as O-046 says. The part `absence` prints those lines (`absence.stderr_lines`), not judged.
- **The controller under `QCoreApplication`**: T9c. **A memory limit** (`MemoryMax=`) and the classes of service: T10,
  a decision that depends on the machine (a Pi Zero 2 W has 512 MiB); `OOMPolicy=continue` limits nothing.
- **The start's scan of the libraries is still on the start's path**, before the loop: a library whose probe hangs
  holds the start 30 s, which `TimeoutStartSec=` covers (T9b moved only the `MR`'s off the loop). The unit's « active »
  comes later then, not wrongly.
- **The backoff's count**: systemd counts the restarts the steps follow (`NRestarts`); a start by hand
  (`systemctl restart`) brings it back to 0 and the steps to 5 s, and time alone does not (measured on systemd 259,
  step 11, `essais/2026-11-27-linbench-t9b.md`). ostserver does not send `RESTART_RESET=1` (systemd 258) after a run
  that holds: a decision of its own, which `RestartMaxDelaySec=40` keeps cheap.
- **ostserver is not protected from the OOM in its own unit** (O-103): ostserver, `sh`, `xargs` and the workers are
  all at `oom_score_adj` 0, and at an equal score the kernel kills the largest: on linbench, once the worker the test
  aimed at was killed, the kernel chose ostserver (8 050 pages resident) before the Navigator's worker (6 929), and the
  unit fell (`essais/2026-11-27-linbench-t9b.md`, step 12b, the kernel's lines). The test's gesture caused that
  OOM, but the order holds for any OOM of the cgroup, under the `MemoryMax=` of a class of service in particular.
  Step 12 does not protect ostserver to get its one victim (no negative `oom_score_adj` set by hand), so as not to
  hide it. A worker chosen before ostserver: T10, the classes of service and their order of shedding.
- **The other files the scripts write, at the removal** (L4.12 removes the two drop-ins only): the nginx files of
  `cmake/cpack/complete/postinst` (`/etc/nginx/pilost-local.conf`, the site `/etc/nginx/sites-available/pilost` and
  its link, of which the Complete's `prerm` removes the link alone) and the example
  `/usr/share/doc/ostserver-complete/pilost.conf.example` of the RPM and Arch scripts: other leftovers, framed apart.
  Nor the `prerm` that the dh build's `ostserver` lacks (`debian/rules`, its comment « issue #229 »): an upstream gap
  already known; its `postrm` is wired, the same as the CPack package's.
- **No `STOPPING=1`, no `STATUS=`**: ostserver has no handler of `SIGTERM` (linbench, Q8: it dies of it in 3 ms, the
  unit stopped in 15 ms), and says nothing of its state to `systemctl status` but through its log.
- **The packages built and installed**: the bench reads what the build's install script installs and plays the
  scripts' lines that write the user on copies; no `.deb`, `.rpm` nor Arch package is built, nor any unit run under
  systemd: the procedure above does it on linbench. That RPM's and Arch's `libindi` carry indiserver is what their
  distributions ship (Fedora's `libindi`, Arch's `libindi`), not checked here.
