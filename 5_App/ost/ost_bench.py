#!/usr/bin/env python3
"""The OST bench: ostserver as built by bench.sh, run with its embedded indiserver and the
INDI simulators, judged through its WebSocket protocol (ost_client.py). README.md says what each
part shows and why.

    ost_bench.py --build DIR --work DIR --bench DIR [--only nominal,drops,blobs,clients,conf,navfail,allsky,logs,stacker,
                                                      masters,seqdelays,plandelays,park,slavegone,slaveabsent,restart,relay,envelope,poses,slaves,links,tools,stars,preview,workerhost,
                                                      orphan,absence,indiunit,package,fifo,gotoend,
                                                      measures,measures:m1..m9,measures:m6:<configuration>,
                                                      measures:m8:<configuration>]

`--only` takes a part, one drop alone (`drops:indiserver`) or one pass of the stacker alone
(`stacker:stop`): the parts not named are not run nor compared (what a trial of one patch's proof plays, README.md, "Proving a patch red").
By default it names every part but the frozen (`FROZEN`, the stacker, #573): those a trial plays on demand.

1. OST's database, seeded by ostserver itself (its first start), then given the bench's profiles and
   configurations (`bench`, `blobs`, `clients`).
2. The nominal run: ostserver on `bench`; the client checks the modules, the mount, a goto and a
   shot; then the case where the client must fail (a module it expects is not in the
   configuration).
3. The drops: in four separate passes, from the nominal state, `kill -9` of ostserver, of
   indiserver, of the mount's driver, of an isolated module's worker process; the bench plays the
   supervisor (it starts again what systemd would) and starts the mount's driver again through
   indiserver's FIFO, as indiserver itself did before 4bc7849c (-r 0); it notes what survived, how long until the
   protocol answers, what comes back alone, each worker as a process among it, and what the remedy
   written in expectations.json gives.
4. The images per module: OST on `blobs`, every module's INDI connection through a proxy of the
   bench that counts the bytes of the images (setBLOBVector) indiserver sends to it and records the
   enableBLOB it sends; 1, 2 then 3 modules loaded that used the camera, one capture measured each
   time.
5. The INDI clients OST opens by itself: OST on `clients`, the monitor (no device) and the inspector
   on a profile whose startup.indiatstart is false, left alone; each process's connections to
   indiserver.
6. A configuration saved, then loaded again (`conf`): a profile loaded (PL), the configuration saved
   (CS), its rows, ostserver started again on it.
7. The navigator's capture that cannot start (`navfail`): a goto on a profile without a focal
   length; the navigator's worker, its goto, the log.
8. Allsky's exposure and delay (`allsky`), set from the protocol, read back.
9. The logs of fixed names (`logs`): the shared solver's fixed path after a shot; the solver logs of
   two navigators.
10. The stacker (`stacker`, in the base since 9d195676, and the lots L20, L21 and L23), in its worker, in fourteen passes (`stacker:camera`...):
   `camera`, on the camera's images: play, then the inspector's shots; what the stacker received,
   stacked and rejected, and the FITS it wrote. `stop`, on a folder of the bench's star fields,
   aligned: a stop while a frame is in pre-processing, then the next session (L20.1). `dark`, on a
   colour camera's images and a master dark of known value: the stack against the camera's raw
   frame (L20.2). `crop`, on the folder, aligned: a frame of the same field, cropped (L20.3).
   `burst`, on the folder: a burst of frames while the save stage is held, then the module's thread
   held while the save catches up, and Stop: the queues' depths, the delay to `idle` (L21.1).
   `raise`, on the folder: a session's first frame one pixel wide, on which OpenCV throws (L21.2).
   `indi`, on the camera's images: indiserver killed and started again, then shots (L21.3). `full`,
   the webroot on /dev/shm, filled: the saves that fail, the worker's descriptors, the space freed
   (L21.4). `detect`, on the folder, aligned: the field among larger, fainter blobs (L23.1). `match`,
   aligned: a field of stars of the same brightness (L23.2). `debayer`, on the folder: a colour frame,
   bilinear, then superpixel (L23.3). `save`: the stack's saves under frames 0.3 s apart, then a stop
   (L23.4). `result`: frames waiting for align+stack, the results it hands down, then a stop (L23.5).
   `poll`: the period of the file size check, by default and set (L23.6).
11. The masters (OST's simulator demo `d1`: the sequencer, the guider, the focus module, the
   navigator, the planner, the inspector; parkmanager apart), each in its worker: `masters`, the
   chains of requests between modules played under isolation (O-019); `seqdelays`, the sequencer's
   delays on WaitGuide and FindingStars (L6.3), the guider's worker frozen, a star detection held by
   ptrace; `plandelays`, the planner's delay on its slaves and their errors (L6.4); `park`,
   parkmanager's mode and phase across the restart of its worker and of ostserver, and a closing on
   a weather alert (L6.9), OST's processes on a faster clock (libfaketime); `slavegone`, a master told
   that a slave it uses disappeared, its worker killed or the module unloaded, in error under its delay
   (L6.1, L6.5); `slaveabsent`, a master answered that the slave it asks is not there, a name no module
   bears or a worker fallen and not back (L6.2); `restart`, a fallen module coming back alone, the
   processes started for it counted by a worker's host of the bench's: its profile, its connection, the
   count forgotten, the cap before and after the registration, and what is not a fall (L6.7).
12. The relay of the modules' events to the workers (`relay`, the lot L10): OST on the masters'
   configuration and the monitor, ostserver under strace; the lists each module sends when a device's CONNECTION is sent again
   unchanged, the lists a client reads; what ostserver writes to each worker, from its start to the
   end of a goto and a shot; and the payload of each other module's event a worker receives, against the
   controller's for the same event (L5.2), the sequencer's filter wheel set again for its `el`.
12 bis. The envelope between ostserver and its workers (`envelope`, T6, the lot L5): on `bench`, inspectors
   loaded by ML, a test hook for each: a worker of another version refused (L5.3); the log of a module's start,
   without a hook, then with the worker's connection delayed (O-040, L5.6, L5.7); a DU answered late, then a
   value set, then the next DU, five times (O-039, L5.8, L5.9); then, on `clients`, what a client receives of a
   scripted sequence, by kind and shape, against the reference recorded without the lot.
13. The images of a shared camera, pose by pose (`poses`, L2.7 and L2.8): the masters' modules that
   capture and allsky on d1, each module's INDI client through a relay of the bench that judges every
   image against the exposures the module asked for; the navigator's slew, the sequencer's focus, a
   refused exposure; the images a module received that it did not ask for, over the whole run.
14. The planner slave of a navigator and a parkmanager on their defaults (`slaves`, L1.8): the
   navigator's target added to the planner, parkmanager's closing stopping the planner.
15. The libraries of each module's worker (`links`, the lots L13 and L11): OST on the ten modules the
   job builds; the watched libraries each of OST's processes maps (StellarSolver and what it loads, gsl,
   OpenCV, libindi's driver libraries, avahi, Qt WebSockets and Qt Xml, Qt's platform plugin, OST's tools), and
   what each of OST's files the job builds names on its link line. OST's tools out of its core (`tools`, the lot
   L11, L11.8 and L11.9): the tools each of OST's libraries that is no module defines (nm); the libraries
   ostserver and the workers of the modules without a tool map from ostserver's launch to the wait's end, then
   ostserver with no module installed: none that defines a tool.
16. The stars of the extraction (`stars`, L13.2 and L13.5): on the bench's field and two frames of the
   simulators' GSC catalogue, the stars StarExtractor finds with each module's parameters against
   StellarSolver's (tests/stars_compare); the inspector, the focus module and the sequencer on the
   same frames, played back by the CCD simulator: what each publishes against StellarSolver's stars.
17. The preview on demand (`preview`, the lot L12): d1's inspector, focus module and navigator on the
   bench's field, played back by the CCD simulator, a pose each with its imgparms.preview on, off, then
   on again, switched between poses: what each publishes the same, and its JPEGs written only with
   the preview; the inspector's switch saved in its profile, the configuration saved, OST started
   again on it.
18. The worker's host (`workerhost`, the lot L16): what the host links (`readelf -d`, its link line) and
   holds (`readelf -s`), judged against what only the controller uses; each worker's executable; the
   inspector drawing its text in the host as delivered, on the bench's field; and, the host removed,
   modules asked for: none starts, the log names the path looked for, ostserver alone runs.
18 bis. indiserver under systemd (the lot L4): `orphan`, ostserver killed and started again adopts the orphaned
   indiserver, which the bench kills: its end logged, the controller's state, a YZ that signals no stale PID
   (L4.2); `absence`, indiserver killed, 35 s without it, then YA: what each INDI module logs of it (L4.3);
   `indiunit`, ostserver as its package runs it, indiserver in its unit, the bench playing systemd for it and
   answering systemctl: its start, its kill and restart, YA, YZ and YT, no signal of ostserver's to the unit,
   nothing inherited by systemctl (L4.5); `package`, what the packages install of the unit, its environment
   file and its polkit rule, their dependencies and scripts (L4.6). The nominal run also reads what indiserver
   holds of ostserver's descriptors (L4.1), and the drop of ostserver each driver's processes (L4.4).
19. The measures M1 to M9 (`measures`, or `measures:m1`...), on demand only, never compared: memory
   and start per process, a DU with a frozen worker, the broadcast's cost, SQLite under concurrent
   access, the INDI traffic each process receives; OST's footprint per configuration of modules
   (M6: the core, each of the fifteen modules alone, all of them, `bench`; one alone by
   `measures:m6:<configuration>`), the cost of a pose (M7), what ostserver holds beyond its core
   per number of modules loaded (M8: 1, 2, 4, 8, 15 modules, installed or loaded, at rest for 10
   minutes, the lists each module sends at the start of the fifteen; one by
   `measures:m8:<configuration>`). M7 has the inspector without a client, its preview off (L12).
   What the front serves (M9, `measures:m9`): the built tree's bytes, the page by its posts, then each
   screen at its first opening, plain and after gzip; no process started (L15).

Everything observed is printed, then compared with expectations.json: a difference fails the run. The end of its
output is the report, read from there (a CI log is read by its last lines): what was observed, as JSON, then, when a
part failed, each failed part with the process its failures came under — its state before the bench's teardown,
`alive`, `exit <code>` or `signal <n>`, and the end of its ostserver-<label>.out and .log — and last the failures,
« FAILED, against expectations.json ». The JSON is also written to <work>/observed.json, the report to
<work>/failures.txt.
"""

import argparse
import array
import calendar
import contextlib
import ctypes
import datetime
import hashlib
import json
import os
import random
import re
import resource
import shlex
import shutil
import signal
import socket
import sqlite3
import struct
import subprocess
import sys
import threading
import time
import traceback
import zlib

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import ost_client  # noqa: E402

OST_PORT = 9624
INDI_PORT = 7624
FIFO = "/tmp/ostserverIndiFIFO"
PROCESSES = ("ostserver", "indiserver", "indi_simulator_telescope", "indi_simulator_ccd")
# The other simulators the masters' configurations start (the part `masters` and those after it):
# processes of the bench too, which its teardown kills.
MASTERS_SIMULATORS = ("indi_simulator_guide", "indi_simulator_dome", "indi_simulator_weather", "indi_simulator_wheel",
                      "indi_simulator_gps", "indi_simulator_focus")
PROCESSES = PROCESSES + MASTERS_SIMULATORS
# A module isolated in its own process (OST's ModuleWorker) runs in its host, ost-worker (the lot L16;
# ostserver again without it, what a trial's measure "before the lot" plays), started by ostserver with
# `--module-worker-name=<module>`: the bench names it `worker:<module>`.
WORKER_HOST = "ost-worker"
# The process of a module's star extraction and plate solving (OST's 7ad7b478): IndiModule starts it from the
# directory of its executable, the worker's host, one per module that extracts or solves.
SOLVER_HOST = "ostsolverhost"
PROCESSES = PROCESSES + (WORKER_HOST,)
WORKER_ARG = "--module-worker-name="
# A module on demand's state as ostserver logs it (the lot L17, ModuleProcessProxy; L6.7's falls, Controller),
# each line `Module <label> <text>`: what the part `ondemand` reads where a process alone does not say it.
STATE_LINES = (("is at rest:", "rest"), ("wakes", "waking"), ("is back:", "back"), ("crashed (", "fallen"),
               ("restarts in ", "fallen"), ("fell ", "fallen"), ("did not come back from its rest within", "fallen"),
               ("frozen:", "fallen"))
# The levels of a line of ostserver's log, as it writes them (`[WARNING]`).
LOG_LEVELS = ("DEBUG", "INFO", "WARNING", "ERROR", "CRITICAL")
# What ostserver logs at its start of its workers' heartbeat (the lot L6, L6.8): its period and its deadline, in ms,
# defined once in OST's envelope (src/moduleenvelope.h). The part `heartbeat` reads them there, never writes them.
HEARTBEAT_LINE = re.compile(r"Worker heartbeat\s*=every (\d+) ms, a worker silent for (\d+) ms killed")
# The test hook of the lot L6 (L6.11) that silences a module, its worker alive: its events and its requests no longer
# relayed once its worker receives SIGUSR1 (seqdelays, plandelays).
SILENCE_HOOK = {"OST_TEST_SILENCE_ON_SIGUSR1": "1"}
# The probe of a module library (the lot L5, L5.4): ost-worker started by ostserver with
# `--module-worker-probe=<the library's path>`, for its description.
PROBE_ARG = "--module-worker-probe="
MOUNT_DRIVER = "indi_simulator_telescope"
MOUNT, CAMERA = "Telescope Simulator", "CCD Simulator"
# Where OST's shared Solver logged, a path written in its code (libs/solver.cpp, before L1.3).
FIXED_SOLVER_LOG = "/home/gilles/projets/OST/solver.log"
# The parts of the bench; the measures (M1 to M5) are played on demand only.
PARTS = ("nominal", "drops", "blobs", "clients", "conf", "navfail", "allsky", "logs", "stacker", "fifo", "gotoend", "masters", "slavegone", "slaveabsent", "restart", "ondemand",
         "seqdelays", "plandelays", "park", "relay", "envelope", "probe", "poses", "slaves", "links", "stars", "preview", "workerhost",
         "position", "heartbeat", "workerlog", "missing", "tools", "orphan", "absence", "indiunit", "package", "notify")
# The parts frozen: the job does not play them, a trial plays them on demand (`--only stacker`,
# OST_BENCH_ONLY=stacker in bench.sh), their code and their expectations kept as they are. The stacker is a
# module, and the core is still under work: frozen, not repaired (#573), after it went red at random on a
# loaded runner, the code unchanged (runs 5159 and 5196, `stacker:raise`, 5171, `stacker:full`: « the
# stacker is not running after play »).
FROZEN = ("stacker",)
# The parts the job plays, the default of `--only`: every part but the frozen (tests/parts_test.py).
JOB_PARTS = tuple(p for p in PARTS if p not in FROZEN)
# The passes of the part `stacker`, each played alone by `--only stacker:<pass>`, all by `stacker`.
STACKER_PASSES = ("camera", "stop", "dark", "crop", "burst", "raise", "indi", "full", "detect", "match", "debayer", "save",
                  "result", "poll")
# The stacker's lines of a frame it did not stack (src/modules/stacker/stacker.cpp): a frame of another
# shape, a frame it could not align, a frame it could not read or pre-process, a frame a stage threw on.
STACKER_REJECTIONS = ("Rejected frame", "Could not align frame", "Could not use frame", "Dropped frame")
# The masters' parts take OST's own simulator demo, the configuration `d1` its database ships
# (src/db.sql): its labels, which its profiles name as each other's slaves, and its drivers.
MASTER_DRIVERS = ("Telescope Simulator", "CCD Simulator", "Guide Simulator", "Dome Simulator", "Weather Simulator",
                  "Filter Simulator", "GPS Simulator", "Focuser Simulator")
SEQUENCER, GUIDER, FOCUS, NAVIGATOR, PLANNER, INSPECTOR, PARKMANAGER = (
    "d1-Sequencer", "d1-Guider", "d1-Focus", "d1-Navigator", "d1-Planner", "d1-Inspector", "d1-Parkmanager")
# The guider's lines after the sequencer's « resetting calibration and restarting » that the part `masters`
# judges (`reset_then_guide`), in the order OST writes them: the reset, the guiding, its calibration first.
MASTERS_RESET_LINES = ("Resetting calibration data", "Starting guiding", "No calibration data found")
# libfaketime, as Ubuntu installs it (bench.sh): the part `park` runs OST's processes on a faster clock.
# In CI, where the apt set of the job's chain poses it out of /usr, OST_BENCH_LIBFAKETIME names it
# (5_App/ost/paquets-ci).
LIBFAKETIME = os.environ.get("OST_BENCH_LIBFAKETIME") or "/usr/lib/x86_64-linux-gnu/faketime/libfaketime.so.1"
# Parkmanager's phases of its closing sequence (src/modules/parkmanager/parkmanager.h).
CLOSING_PHASES = ("StoppingTracking", "GoingHome", "WaitingHome", "ParkingMount", "WaitingPark", "ClosingDome",
                  "WaitingDomeClose")
# The fifteen modules of the series, each loaded alone by the measure M6, as (label, class, profile):
# OST's demo `d1`'s label and profile where `d1` has the module (src/db.sql), so that the sequencer's,
# the planner's and parkmanager's slaves resolve when all are loaded together; otherwise the class
# as label, and a profile OST does not ship (`default`: the module's own defaults, as the part
# `allsky` takes it), but the stacker's, the bench's `bench` (the camera's images as its input).
M6_MODULES = {
    "allsky": ("Allsky", "Allsky", "default"),
    "blindpec": ("BlindPec", "BlindPec", "default"),
    "dummy": ("Dummy", "Dummy", "default"),
    "focus": (FOCUS, "Focus", "SHO"),
    "guider": (GUIDER, "Guider", "guide-1s"),
    "indipanel": ("IndiPanel", "IndiPanel", "default"),
    "inspector": (INSPECTOR, "Inspector", "default"),
    "meteo": ("Meteo", "Meteo", "default"),
    "monitor": ("d1-Monitor", "Monitor", "default"),
    "navigator": (NAVIGATOR, "Navigator", "default"),
    "parkmanager": (PARKMANAGER, "Parkmanager", "default"),
    "planner": (PLANNER, "Planner", "demo-cassiopee"),
    "polar": ("d1-Polar", "Polar", "default"),
    "sequencer": (SEQUENCER, "Sequencer", "SHO"),
    "stacker": ("Stacker", "Stacker", "bench"),
}
# The configurations of M6, each played by `--only measures:m6:<name>`: the core without any module
# loaded (`core`), and without any module installed either (`bare`: ostserver loads every libost*.so
# it finds at its start, Controller::checkModules()), each module alone, every module together, and
# the nominal run's `bench` as it is.
M6_CONFIGURATIONS = ("core", "bare", *M6_MODULES, "all", "bench", "focus-sequencer", "planetarium")
M6_REPEATS = 3  # each configuration started this many times, its memory read each time
M6_SETTLE_S = 10  # from every module in the dump (or the wait's end) to the reading, as M1
M6_ONDEMAND_REST_S = 20  # longer than the settling, so the worker read as held is still there
M6_WAIT_S = 45  # how long a module has to appear in the dump before it is said missing
# The sky without a navigator (the lot L14): M6's `planetarium`, no module, the mount and a location chosen in the
# GlobalDatastore, what the part `position` proves; seeded on the run's own copy of the database.
PLANETARIUM_LOCATION = ("Planetarium", 45.0, 5.0, 200.0)
# M8, ostserver's memory per number of modules loaded: steps of modules, each the one before and
# more (`8b`, the step 1's module and the seven `8` does not load), their configurations `m8-<step>`
# with d1's eight simulators, as M6's.
M8_STEPS = {
    "1": ("navigator",),
    "2": ("navigator", "inspector"),
    "4": ("navigator", "inspector", "focus", "guider"),
    "8": ("navigator", "inspector", "focus", "guider", "sequencer", "planner", "parkmanager", "monitor"),
    "8b": ("navigator", "allsky", "blindpec", "dummy", "indipanel", "meteo", "polar", "stacker"),
    "15": tuple(M6_MODULES),
}
# The configurations of M8, each played by `--only measures:m8:<name>`: the core with every module
# installed and with none, the steps, the step 1's module with only its library installed, the
# fifteen left alone (`idle`), and the fifteen with a client counting the lists each module sends at
# the start (`lc`).
M8_CONFIGURATIONS = ("core", "bare", "1", "1-alone", "2", "4", "8", "8b", "15", "idle", "lc")
# The part `relay`: the masters' configuration and the monitor, three modules that read the other
# modules' events (the sequencer, the planner, the monitor: their onOtherModuleEvent()) and four that
# do not (seed_masters).
MONITOR = "d1-Monitor"
# OST's events, in the order of its OST::EvType (libs/model/element/common.h): the relay to a worker
# carries the number.
EV_TYPES = ("zz", "aa", "ap", "av", "pr", "ee", "ea", "ev", "el", "ps", "gc", "gu", "gd", "gr", "lc", "lu", "ld",
            "dp", "de", "dm", "am", "fs", "fl", "fc", "uc", "qa", "nt", "xx")
# A write of ostserver's, traced by `strace -ttt -yy -xx` on a socket: its time, its descriptor, the
# socket's inode and its peer's, the bytes in hexadecimal, `...` when strace cut them, the count, what
# the write returned.
STRACE_WRITE = re.compile(r'^(\d+\.\d+) write\((\d+)<UNIX-STREAM:\[(\d+)->(\d+)[^\]]*\]>, "((?:\\x[0-9a-f]{2})*)"(\.\.\.)?, '
                          r'(\d+)\) = (-?\d+)')
M8_IDLE_S = 600  # how long `idle` leaves the fifteen alone
M8_IDLE_STEP_S = 60  # a reading every so often
SMAPS_HEADER = re.compile(r"^[0-9a-f]+-[0-9a-f]+ ")
M7_POSES = 10  # the poses of the camera per phase of the measure M7
M7_IDLE_S = 15  # the idle window before each phase's poses, in the same condition
SHARED_LIBRARY = re.compile(r"\.so(\.[0-9]+)*$")
# The libraries the nominal run and the part `links` watch in each of OST's processes
# (`nominal.libraries`, `links.libraries`): libindi's driver and alignment libraries, which an INDI
# client does not call (the lot L11, L11.2), OpenCV's core and imgproc, which only the modules that
# measure sharpness or align frames call (L11.3), OpenCV's video and highgui, both named by a link line
# that names every OpenCV module (${OpenCV_LIBS}, the stacker's; the inspector's without L11.6), avahi's
# client, of the zeroconf
# announcement, on by default (L11.5); StellarSolver, which only the solver's process links since the
# base extracts and solves there (ostsolverhost, OST's 7ad7b478; L13.1, L13.8), and what it loads: wcslib,
# gsl, which the modules that analyse their guiding and focus call too (L13.6), and Qt Widgets, which no
# module calls (L13.7); what only the
# controller calls, Qt WebSockets and Qt Xml, which no worker maps once it runs in its host (L16.1), and
# Qt's platform plugin, which only a QGuiApplication loads: it tells which application a worker's host
# constructed (L16.2). And OST's tools, out of the core (L11.8, L11.9): mapped by the processes that use them, a
# worker whose module takes images or calls a tool, never by ostserver nor the worker of a module without a tool.
WATCHED_LIBRARIES = ("libindidriver", "libindiAlignmentDriver", "libopencv_core", "libopencv_imgproc",
                     "libopencv_video", "libopencv_highgui", "libavahi-client", "libstellarsolver6", "libwcs",
                     "libgsl", "libQt6Widgets", "libQt6WebSockets", "libQt6Xml", "libqoffscreen", "libosttools")
# The part `links` (the lot L13): the modules the job builds (bench.sh, OST_TARGETS), loaded together
# under M6's labels and profiles, d1's eight simulators.
LINKS_MODULES = ("allsky", "focus", "guider", "inspector", "monitor", "navigator", "parkmanager", "planner",
                 "sequencer", "stacker")
# OST's libraries that are no module, though named libost*.so: the core's two, and the tools' (the lot L11,
# L11.8), which Controller::checkModules() does not take for modules either.
NOT_MODULES = ("libostbasemodule.so", "libostindimodule.so", "libosttools.so")
# ... and the link lines of OST's files the job builds (build.ninja): those, the solver's process, which alone
# links StellarSolver (the lot L13, L13.8), dofassistant, which bench.sh builds out of the build directory
# (TOOLS_EXTRA), and dummy, which the job does not build, the one module that holds a Solver of its own and
# links StellarSolver itself (build.ninja names every target, built or not). BlindPEC's is no longer read:
# BlindPEC left OST's tree for ost/ostmodules (25ad450c), and with it its target and its line.
LINKS_TARGETS = ("ostserver", WORKER_HOST, SOLVER_HOST, *NOT_MODULES, *(f"libost{name}.so" for name in LINKS_MODULES),
                 "libostdofassistant.so", "libostdummy.so")
# The part `tools` (the lot L11, L11.8 and L11.9): OST's modules that use no tool, each in its worker, under M6's
# labels and profiles, d1's eight simulators, installed alone beside ostserver (bare_bin()); meteo, which no other
# part loads, is built by bench.sh into TOOLS_EXTRA of the build, a directory ostserver never reads its modules
# from (any other part would publish it among its libraries)...
TOOLS_MODULES = ("meteo", "monitor", "planner")
TOOLS_EXTRA = "tools-modules"
# ... how often the libraries each of OST's processes maps are read, from ostserver's launch to the wait's end,
# and how long the wait goes on once every module is in the dump (or the protocol answers, without a module).
TOOLS_SAMPLE_S = 0.25
TOOLS_SETTLE_S = 10


# The report of a run that failed (Bench.failure_report()), read from the end of the log: the tools that read a CI
# log keep its last 150 lines, and after the bench come bench.sh's last lines and the job's. The lines the ends of
# ostserver's files share, the most of each kept and shown, the least shown; the file it is written to, in the
# work directory, which bench.sh prints again at its end.
REPORT_LINES = 90
REPORT_TAIL_KEEP = 40
REPORT_TAIL_MIN = 4
FAILURES_FILE = "failures.txt"


def say(text):
    print(f"ost-bench: {text}", flush=True)


def died(part, e):
    """The failure of a part that raised `e`, where it was raised (the innermost frame of this file's, and
    the innermost of all when it is elsewhere): its line of the failures, which the end of the log keeps. Its
    whole trace is printed at once, beside the part's own lines."""
    say(f"{part} died:")
    for line in traceback.format_exception(e):
        for row in line.rstrip("\n").splitlines():
            print(f"    {row}", flush=True)
    frames = traceback.extract_tb(e.__traceback__)
    ours = [f for f in frames if os.path.abspath(f.filename) == os.path.abspath(__file__)]
    at = list(dict.fromkeys(f"{os.path.basename(f.filename)}:{f.lineno} in {f.name}" for f in ours[-1:] + frames[-1:]))
    return f"{part}: {e!r}" + (f" at {', '.join(at)}" if at else "")


def notify_start_failure(limit, start, launch):
    """The line of the part notify when its start fails: what it judged (`start`, observed["start"]), then what
    tells a death from a slowness (`launch`, observed["launch"]): the process the bench started, the unit's line,
    alive or ended (its status is xargs's: 123 to 125 when ostserver ended badly, xargs saying how in
    ostserver-notify.out), ostserver among the processes or not, and the instants from the launch, each said
    missing when it did not come."""
    def at(key, what):
        return f"{what} after {launch[key]} s" if key in launch else f"{what} never"
    return (f"no client answered or no READY=1 within {limit} s: {start}; then the unit's line {launch['unit_line']}, "
            f"ostserver {'running' if launch['ostserver_running'] else 'not running'}; from the launch: "
            f"{at('port_open_s', 'the port open')}, {at('answered_s', 'the handshake answered')}, "
            f"{at('ready_s', 'READY=1')}")


def become_subreaper():
    """Orphans (indiserver when ostserver dies) become this process's children, which it reaps, as
    an init or systemd would: the job's container has no init that reaps."""
    libc = ctypes.CDLL(None, use_errno=True)
    PR_SET_CHILD_SUBREAPER = 36
    if libc.prctl(PR_SET_CHILD_SUBREAPER, 1, 0, 0, 0) != 0:
        raise OSError(ctypes.get_errno(), "prctl(PR_SET_CHILD_SUBREAPER)")


# While the bench traces a process (ThreadHolder), the stops of the threads it traces are reported
# to its waits: reaping then would take them from the tracer.
REAP_PAUSED = threading.Event()
# The wait status of each child reap() took, by its PID. reap() takes every child, the Popen's of an ostserver
# the bench started among them, and that Popen's poll() then says 0 (ECHILD), whatever the end of its process:
# exit_state() reads it here.
REAPED = {}


def reap():
    if REAP_PAUSED.is_set():
        return
    while True:
        try:
            pid, status = os.waitpid(-1, os.WNOHANG)
        except ChildProcessError:
            return
        if pid == 0:
            return
        REAPED[pid] = status


def exit_state(proc):
    """How the process of `proc` (a Popen of the bench's) stands: `alive`, `exit <code>` or `signal <n>`. Its
    end is the one reap() noted when reap() took it before the Popen could (REAPED): the Popen's returncode
    would say `exit 0` for a process killed. launched() forgets a former process of the same PID."""
    code = proc.poll()
    if code is None:
        return "alive"
    if proc.pid in REAPED:
        code = os.waitstatus_to_exitcode(REAPED[proc.pid])
    return f"signal {-code}" if code < 0 else f"exit {code}"


def processes(reaping=True):
    """{name: [pid...]} of the bench's processes alive (zombies excluded), by their argv[0]; a
    module's worker, its host's or ostserver's argv[0], is `worker:<module>`; the probe of a library
    (the lot L5, L5.4), `probe:<library>` (`probe:libostinspector`). Not `reaping`, the dead children
    are left to the main thread's waits: a thread of the bench's that reads them (MapsWatch)."""
    if reaping:
        reap()
    found = {}
    for entry in os.listdir("/proc"):
        if not entry.isdigit():
            continue
        try:
            with open(f"/proc/{entry}/cmdline", "rb") as f:
                argv = [a.decode(errors="replace") for a in f.read().split(b"\0")]
            with open(f"/proc/{entry}/stat") as f:
                state = f.read().rsplit(")", 1)[1].split()[0]
        except OSError:
            continue
        name = os.path.basename(argv[0])
        if name not in PROCESSES or state == "Z":
            continue
        if name in ("ostserver", WORKER_HOST):
            worker = [a[len(WORKER_ARG):] for a in argv if a.startswith(WORKER_ARG)]
            probe = [a[len(PROBE_ARG):] for a in argv if a.startswith(PROBE_ARG)]
            if worker:
                name = f"worker:{worker[0]}"
            elif probe:
                name = f"probe:{os.path.basename(probe[0])[:-len('.so')]}"
        found.setdefault(name, []).append(int(entry))
    return found


def ost_processes(alive):
    """The names of OST's own processes among `alive`: ostserver and its modules' workers."""
    return sorted(n for n in alive if n == "ostserver" or n.startswith("worker:"))


def indi_getprop(spec, timeout=2):
    """`indi_getprop` on the bench's indiserver: {property.element: value}, {} if nothing answers."""
    try:
        out = subprocess.run(["indi_getprop", "-t", str(timeout), spec], capture_output=True,
                             text=True, timeout=timeout + 5).stdout
    except subprocess.TimeoutExpired:
        return {}
    values = {}
    for line in out.splitlines():
        if "=" in line:
            key, value = line.split("=", 1)
            values[key.strip()] = value.strip()
    return values


def device_connected(device):
    return indi_getprop(f"{device}.CONNECTION.CONNECT").get(f"{device}.CONNECTION.CONNECT") == "On"


def established(local_port=None, remote_port=None, pid=None):
    """The established TCP connections (IPv4 and IPv6, from /proc/net) with that local or remote
    port, those of process `pid` only if given; their count."""
    inodes = None
    if pid is not None:
        inodes = set()
        try:
            for fd in os.listdir(f"/proc/{pid}/fd"):
                try:
                    link = os.readlink(f"/proc/{pid}/fd/{fd}")
                except OSError:
                    continue
                if link.startswith("socket:["):
                    inodes.add(link[8:-1])
        except OSError:
            return 0
    count = 0
    for table in ("/proc/net/tcp", "/proc/net/tcp6"):
        try:
            with open(table) as f:
                rows = f.read().splitlines()[1:]
        except OSError:
            continue
        for row in rows:
            fields = row.split()
            local, remote, state, inode = fields[1], fields[2], fields[3], fields[9]
            if state != "01":
                continue
            if local_port is not None and int(local.rsplit(":", 1)[1], 16) != local_port:
                continue
            if remote_port is not None and int(remote.rsplit(":", 1)[1], 16) != remote_port:
                continue
            if inodes is not None and inode not in inodes:
                continue
            count += 1
    return count


def unix_read_queue(pid):
    """What the kernel holds unread (bytes) in the Unix sockets of process `pid` (sock_diag, netlink): a
    stopped worker's socket says how much the controller has written to it and it has not read."""
    inodes = {int(inode) for inode in socket_inodes(pid)}
    with socket.socket(socket.AF_NETLINK, socket.SOCK_RAW, 4) as sock:  # NETLINK_SOCK_DIAG
        sock.send(struct.pack("=LHHLL", 16 + 24, 20, 0x301, 1, 0)  # SOCK_DIAG_BY_FAMILY, REQUEST|DUMP
                  + struct.pack("=BBHLLLLL", socket.AF_UNIX, 0, 0, 0xFFFFFFFF, 0, 0x10, 0, 0))  # UDIAG_SHOW_RQLEN
        total = 0
        while True:
            data = sock.recv(65536)
            at = 0
            while at + 16 <= len(data):
                length, kind = struct.unpack_from("=LH", data, at)
                if kind == 3:  # NLMSG_DONE
                    return total
                if kind == 20 and struct.unpack_from("=L", data, at + 20)[0] in inodes:
                    attr = at + 32
                    while attr + 4 <= at + length:
                        attr_length, attr_type = struct.unpack_from("=HH", data, attr)
                        if attr_type == 4:  # UNIX_DIAG_RQLEN: the bytes unread, then those in flight
                            total += struct.unpack_from("=L", data, attr + 4)[0]
                        attr += (attr_length + 3) & ~3
                at += (length + 3) & ~3


def socket_inodes(pid):
    """The inodes of the sockets process `pid` holds."""
    inodes = set()
    try:
        for fd in os.listdir(f"/proc/{pid}/fd"):
            try:
                link = os.readlink(f"/proc/{pid}/fd/{fd}")
            except OSError:
                continue
            if link.startswith("socket:["):
                inodes.add(link[8:-1])
    except OSError:
        pass
    return inodes


def indi_inodes():
    """The inodes of the established connections to indiserver's port."""
    inodes = set()
    for table in ("/proc/net/tcp", "/proc/net/tcp6"):
        try:
            with open(table) as f:
                rows = f.read().splitlines()[1:]
        except OSError:
            continue
        for row in rows:
            fields = row.split()
            if fields[3] == "01" and int(fields[2].rsplit(":", 1)[1], 16) == INDI_PORT:
                inodes.add(fields[9])
    return inodes


def threads_state(pid):
    """Each thread of `pid`: its name, state and what it waits in (wchan), for a process that
    stopped answering."""
    out = []
    try:
        tasks = sorted(os.listdir(f"/proc/{pid}/task"), key=int)
    except OSError:
        return out
    for tid in tasks:
        try:
            with open(f"/proc/{pid}/task/{tid}/stat") as f:
                stat = f.read()
            with open(f"/proc/{pid}/task/{tid}/wchan") as f:
                wchan = f.read().strip() or "-"
        except OSError:
            continue
        name = stat[stat.index("(") + 1:stat.rindex(")")]
        state = stat.rsplit(")", 1)[1].split()[0]
        out.append(f"{name}:{state}:{wchan}")
    return out


class Proxy:
    """A TCP relay on `port` to indiserver, one per module: it counts what indiserver sends to the
    module (all bytes; the bytes, count and declared sizes of setBLOBVector messages) and records
    the enableBLOB messages the module sends. Transparent otherwise: one upstream connection per
    client connection, closed together."""

    START, END = b"<setBLOBVector", b"</setBLOBVector>"
    SIZE = re.compile(rb'<oneBLOB[^>]*?\ssize="(\d+)"')
    ENABLE = re.compile(rb"<enableBLOB([^>]*)>([^<]*)</enableBLOB>")

    def __init__(self, port, label, clock):
        self.port, self.label, self.clock = port, label, clock
        self.lock = threading.Lock()
        self.down_bytes = 0
        self.blob_bytes = 0
        self.blobs = 0
        self.sizes = []
        self.enables = []  # (time, attributes, mode)
        self.connections = 0  # accepted so far
        self.open = 0  # open now
        self.listener = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
        self.listener.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
        self.listener.bind(("127.0.0.1", port))
        self.listener.listen(8)
        threading.Thread(target=self._accept, daemon=True).start()

    def snapshot(self):
        with self.lock:
            return {"blob_bytes": self.blob_bytes, "blobs": self.blobs, "down_bytes": self.down_bytes,
                    "sizes": list(self.sizes), "enables": list(self.enables)}

    def _accept(self):
        while True:
            try:
                client, _ = self.listener.accept()
            except OSError:
                return
            try:
                upstream = socket.create_connection(("127.0.0.1", INDI_PORT), timeout=2)
                upstream.settimeout(None)
            except OSError:
                client.close()
                continue
            with self.lock:
                self.connections += 1
                self.open += 1
            threading.Thread(target=self._down, args=(upstream, client), daemon=True).start()
            threading.Thread(target=self._up, args=(client, upstream), daemon=True).start()

    def _down(self, src, dst):
        # `buf` holds the stream from offset `base`; a message's start is kept until its oneBLOB's
        # header (its declared size) has been read; a tail is kept for a tag split across reads.
        buf, base, inside, start, header = b"", 0, False, 0, False
        tail = max(len(self.START), len(self.END)) - 1
        try:
            while True:
                chunk = src.recv(1 << 20)
                if not chunk:
                    break
                dst.sendall(chunk)
                buf += chunk
                pos = 0
                with self.lock:
                    self.down_bytes += len(chunk)
                    while True:
                        if not inside:
                            i = buf.find(self.START, pos)
                            if i < 0:
                                break
                            inside, start, header, pos = True, base + i, False, i + len(self.START)
                        if not header:
                            m = self.SIZE.search(buf, start - base)
                            if m:
                                self.sizes.append(int(m.group(1)))
                                header = True
                            elif len(buf) - (start - base) > 4096:
                                header = True  # no declared size within the message's start
                        j = buf.find(self.END, pos)
                        if j < 0:
                            break
                        end = j + len(self.END)
                        self.blob_bytes += base + end - start
                        self.blobs += 1
                        inside, pos = False, end
                cut = max(pos, len(buf) - tail)
                if inside and not header:
                    cut = min(cut, start - base)
                buf, base = buf[cut:], base + cut
        except OSError:
            pass
        finally:
            with self.lock:
                self.open -= 1
            for s in (src, dst):
                try:
                    s.shutdown(socket.SHUT_RDWR)
                except OSError:
                    pass
                s.close()

    def _up(self, src, dst):
        buf = b""
        try:
            while True:
                chunk = src.recv(65536)
                if not chunk:
                    break
                dst.sendall(chunk)
                buf += chunk
                for attributes, mode in self.ENABLE.findall(buf):
                    with self.lock:
                        self.enables.append((round(self.clock(), 1), attributes.decode(errors="replace").strip(),
                                             mode.decode(errors="replace").strip()))
                last = buf.rfind(b"</enableBLOB>")
                if last >= 0:
                    buf = buf[last + len(b"</enableBLOB>"):]
                buf = buf[-4096:]
        except OSError:
            pass
        finally:
            for s in (src, dst):
                try:
                    s.shutdown(socket.SHUT_RDWR)
                except OSError:
                    pass
                s.close()


class PoseProxy:
    """A TCP relay on `port` to indiserver, one per module, for the part `poses`: it judges each image
    its client receives against the exposures the client asked for. Per device, an exposure the
    client sends (`newNumberVector` CCD_EXPOSURE) is pending until an image of that device
    (`setBLOBVector`) answers it - the client's own - or the device says the exposure failed
    (`setNumberVector` CCD_EXPOSURE in Alert: the driver refused it, no image will come). An image
    that comes with no exposure of the client's pending is a stray: another client's capture.
    Transparent otherwise: one upstream connection per client connection, closed together."""

    TAG = re.compile(rb"<(setBLOBVector|setNumberVector)(\s[^>]*)?>")
    ASK = re.compile(rb"<newNumberVector(\s[^>]*)?>")
    END = b"</setBLOBVector>"
    ATTR = re.compile(rb"""\s(device|name|state)=["']([^"']*)["']""")

    def __init__(self, port, label, clock):
        self.port, self.label, self.clock = port, label, clock
        self.lock = threading.Lock()
        self.pending = {}  # device -> an exposure asked for and not answered yet
        self.images = []  # (time, device, own)
        self.asked = []  # (time, device)
        self.alerts = []  # (time, device)
        self.open = 0
        self.listener = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
        self.listener.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
        self.listener.bind(("127.0.0.1", port))
        self.listener.listen(8)
        threading.Thread(target=self._accept, daemon=True).start()

    @classmethod
    def attributes(cls, raw):
        return {k.decode(): v.decode(errors="replace") for k, v in cls.ATTR.findall(raw or b"")}

    def snapshot(self):
        with self.lock:
            return {"images": list(self.images), "asked": list(self.asked), "alerts": list(self.alerts)}

    def close(self):
        try:
            self.listener.close()
        except OSError:
            pass

    def _accept(self):
        while True:
            try:
                client, _ = self.listener.accept()
            except OSError:
                return
            try:
                upstream = socket.create_connection(("127.0.0.1", INDI_PORT), timeout=2)
                upstream.settimeout(None)
            except OSError:
                client.close()
                continue
            with self.lock:
                self.open += 1
            threading.Thread(target=self._down, args=(upstream, client), daemon=True).start()
            threading.Thread(target=self._up, args=(client, upstream), daemon=True).start()

    @staticmethod
    def _close(*socks):
        for s in socks:
            try:
                s.shutdown(socket.SHUT_RDWR)
            except OSError:
                pass
            s.close()

    def _down(self, src, dst):
        # Outside an image, the stream is searched for the start tags it judges by; inside one, for
        # its end alone (megabytes of base64, which hold no `<`). What may be a tag cut across two
        # reads is kept for the next.
        buf, inside, device = b"", False, None
        try:
            while True:
                chunk = src.recv(1 << 20)
                if not chunk:
                    break
                dst.sendall(chunk)
                buf += chunk
                pos = 0
                while True:
                    if inside:
                        j = buf.find(self.END, pos)
                        if j < 0:
                            pos = max(pos, len(buf) - len(self.END))
                            break
                        with self.lock:
                            own = bool(self.pending.get(device))
                            self.pending[device] = False
                            self.images.append((self.clock(), device, own))
                        inside, pos = False, j + len(self.END)
                        continue
                    m = self.TAG.search(buf, pos)
                    if m is None:
                        last = buf.rfind(b"<", pos)
                        pos = last if last >= 0 else len(buf)
                        break
                    attrs = self.attributes(m.group(2))
                    pos = m.end()
                    if m.group(1) == b"setBLOBVector":
                        inside, device = True, attrs.get("device")
                    elif attrs.get("name") == "CCD_EXPOSURE" and attrs.get("state") == "Alert":
                        with self.lock:
                            self.pending[attrs.get("device")] = False
                            self.alerts.append((self.clock(), attrs.get("device")))
                buf = buf[pos:]
        except OSError:
            pass
        finally:
            with self.lock:
                self.open -= 1
            self._close(src, dst)

    def _up(self, src, dst):
        buf = b""
        try:
            while True:
                chunk = src.recv(65536)
                if not chunk:
                    break
                buf += chunk
                pos = 0
                for m in self.ASK.finditer(buf):
                    attrs = self.attributes(m.group(1))
                    if attrs.get("name") == "CCD_EXPOSURE":
                        with self.lock:
                            self.pending[attrs.get("device")] = True
                            self.asked.append((self.clock(), attrs.get("device")))
                    pos = m.end()
                # Noted before it is sent on: the answer cannot overtake it.
                dst.sendall(chunk)
                last = buf.rfind(b"<", pos)
                buf = buf[last:] if last >= 0 else b""
                buf = buf[-4096:]
        except OSError:
            pass
        finally:
            self._close(src, dst)


class TrafficProxy:
    """A TCP relay on `port` to indiserver, for the measure M5: it counts what indiserver sends to
    its client, message by message (each top-level element of the INDI stream), per device - the
    messages and their bytes, setBLOBVector apart - and the properties defined (def*Vector)."""

    START = re.compile(rb"<([A-Za-z]+)")
    DEVICE = re.compile(rb"""\sdevice=["']([^"']*)["']""")
    NAME = re.compile(rb"""\sname=["']([^"']*)["']""")

    def __init__(self, port):
        self.lock = threading.Lock()
        self.by_device = {}  # device -> {"messages", "bytes"}
        self.defined = set()  # (device, property)
        self.blobs = 0
        self.blob_bytes = 0
        self.listener = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
        self.listener.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
        self.listener.bind(("127.0.0.1", port))
        self.listener.listen(8)
        threading.Thread(target=self._accept, daemon=True).start()

    @staticmethod
    def empty():
        return {"by_device": {}, "defined": set(), "blobs": 0, "blob_bytes": 0}

    def snapshot(self):
        with self.lock:
            return {"by_device": {d: dict(v) for d, v in self.by_device.items()}, "defined": set(self.defined),
                    "blobs": self.blobs, "blob_bytes": self.blob_bytes}

    @staticmethod
    def diff(now, then):
        by = {}
        for d, v in now["by_device"].items():
            w = then["by_device"].get(d, {"messages": 0, "bytes": 0})
            if v["messages"] - w["messages"]:
                by[d] = {"messages": v["messages"] - w["messages"], "bytes": v["bytes"] - w["bytes"]}
        return {"messages": sum(v["messages"] for v in by.values()), "by_device": by,
                "properties_defined": len(now["defined"] - then["defined"]),
                "blobs": now["blobs"] - then["blobs"], "blob_bytes": now["blob_bytes"] - then["blob_bytes"]}

    def _accept(self):
        while True:
            try:
                client, _ = self.listener.accept()
            except OSError:
                return
            try:
                upstream = socket.create_connection(("127.0.0.1", INDI_PORT), timeout=2)
                upstream.settimeout(None)
            except OSError:
                client.close()
                continue
            threading.Thread(target=self._down, args=(upstream, client), daemon=True).start()
            threading.Thread(target=self._pipe, args=(client, upstream), daemon=True).start()

    @staticmethod
    def _close(*socks):
        for s in socks:
            try:
                s.shutdown(socket.SHUT_RDWR)
            except OSError:
                pass
            s.close()

    def _pipe(self, src, dst):
        try:
            while True:
                chunk = src.recv(65536)
                if not chunk:
                    break
                dst.sendall(chunk)
        except OSError:
            pass
        finally:
            self._close(src, dst)

    def _down(self, src, dst):
        buf = b""
        try:
            while True:
                chunk = src.recv(1 << 20)
                if not chunk:
                    break
                dst.sendall(chunk)
                buf += chunk
                pos = 0
                while True:
                    m = self.START.search(buf, pos)
                    if not m:
                        pos = len(buf)
                        break
                    tag = m.group(1)
                    close = buf.find(b">", m.end())
                    if close < 0:
                        pos = m.start()
                        break
                    if buf[close - 1:close] == b"/":
                        end = close + 1
                    else:
                        j = buf.find(b"</" + tag + b">", close)
                        if j < 0:
                            pos = m.start()
                            break
                        end = j + len(tag) + 3
                    head = buf[m.start():close]
                    dev = self.DEVICE.search(head)
                    device = dev.group(1).decode(errors="replace") if dev else "-"
                    with self.lock:
                        if tag == b"setBLOBVector":
                            self.blobs += 1
                            self.blob_bytes += end - m.start()
                        else:
                            row = self.by_device.setdefault(device, {"messages": 0, "bytes": 0})
                            row["messages"] += 1
                            row["bytes"] += end - m.start()
                            if tag.startswith(b"def"):
                                name = self.NAME.search(head)
                                self.defined.add((device, name.group(1).decode(errors="replace") if name else "-"))
                    pos = end
                buf = buf[pos:]
        except OSError:
            pass
        finally:
            self._close(src, dst)


class ExposureWatch:
    """An INDI client of indiserver's that reads only a camera's CCD_EXPOSURE (no BLOB): `done` counts its
    exposures over, each a state Busy then Ok, the camera having sent its frame. How M7 knows a pose of
    the inspector is over when the inspector writes no JPEG of it (its preview off) and no client of
    OST's protocol is connected to see what it publishes."""

    TAG = re.compile(rb"<(?:set|def)NumberVector\b([^>]*)>")
    ATTR = re.compile(rb"""\s(device|name|state)=["']([^"']*)["']""")

    def __init__(self, device, port=INDI_PORT):
        self.device = device.encode()
        self.done = 0
        self.busy = False
        self.sock = socket.create_connection(("127.0.0.1", port), timeout=10)
        self.sock.sendall(b'<getProperties version="1.7" device="%s" name="CCD_EXPOSURE"/>\n' % self.device)
        self.sock.settimeout(None)
        threading.Thread(target=self._read, daemon=True).start()

    def _read(self):
        pending = b""
        while True:
            try:
                chunk = self.sock.recv(65536)
            except OSError:
                return
            if not chunk:
                return
            pending += chunk
            last = 0
            for m in self.TAG.finditer(pending):
                attrs = dict(self.ATTR.findall(m.group(1)))
                last = m.end()
                if attrs.get(b"device") != self.device or attrs.get(b"name") != b"CCD_EXPOSURE":
                    continue
                if attrs.get(b"state") == b"Busy":
                    self.busy = True
                elif attrs.get(b"state") == b"Ok" and self.busy:
                    self.busy = False
                    self.done += 1
            pending = pending[max(last, len(pending) - 4096):]

    def close(self):
        try:
            self.sock.close()
        except OSError:
            pass


class MapsWatch:
    """The shared libraries each of OST's processes maps (ostserver, each worker), read every `period` s in a
    thread of its own from its start to stop(): {name: {path: size}}, every library seen in any reading. Its
    readings reap nothing (processes(reaping=False)): the bench's main thread waits for its children."""

    def __init__(self, libraries, period):
        self.libraries = libraries
        self.period = period
        self.mapped = {}
        self.readings = 0
        self.done = threading.Event()
        self.thread = threading.Thread(target=self._read, daemon=True)
        self.thread.start()

    def _read(self):
        while True:
            for name, pids in processes(reaping=False).items():
                if name in ost_processes([name]):
                    for pid in pids:
                        self.mapped.setdefault(name, {}).update(self.libraries(pid))
            self.readings += 1
            if self.done.wait(self.period):
                return

    def stop(self):
        self.done.set()
        self.thread.join()
        return self.mapped


def thread_ids(pid, name):
    """The threads of a process whose name (/proc/<pid>/task/<tid>/comm) is `name`: Qt names a
    QThread after its class (QThreadPrivate::start)."""
    found = []
    try:
        tids = os.listdir(f"/proc/{pid}/task")
    except OSError:
        return found
    for tid in tids:
        try:
            with open(f"/proc/{pid}/task/{tid}/comm") as f:
                if f.read().strip() == name:
                    found.append(int(tid))
        except OSError:
            pass
    return sorted(found)


def thread_names(pid):
    names = {}
    try:
        for tid in os.listdir(f"/proc/{pid}/task"):
            with open(f"/proc/{pid}/task/{tid}/comm") as f:
                names[int(tid)] = f.read().strip()
    except OSError:
        pass
    return names


class ThreadHolder:
    """One thread of a running process held stopped (ptrace: PTRACE_SEIZE, then PTRACE_INTERRUPT of
    that thread alone), its process otherwise running: a stage that does not keep up, as a save to
    the Pi's card does. `release()` detaches it, and it goes on where it was. Every ptrace request
    comes from the thread that traces, as the kernel wants; the bench is an ancestor of OST's
    processes (Yama's ptrace_scope 1, seen on the runner, #456)."""

    SEIZE, INTERRUPT, DETACH, WALL = 0x4206, 0x4207, 17, 0x40000000
    holding = 0  # the holders not released yet: the bench's reaping waits for the last

    def __init__(self, tid):
        self.tid = tid
        self.error = None
        self.held = threading.Event()
        self.stop = threading.Event()
        self.libc = ctypes.CDLL(None, use_errno=True)
        self.libc.ptrace.restype = ctypes.c_long
        self.libc.ptrace.argtypes = [ctypes.c_long, ctypes.c_long, ctypes.c_void_p, ctypes.c_void_p]
        ThreadHolder.holding += 1
        REAP_PAUSED.set()
        self.thread = threading.Thread(target=self._hold, daemon=True)
        self.thread.start()
        self.held.wait(5)

    def _ptrace(self, request, data=0):
        return self.libc.ptrace(request, self.tid, None, ctypes.c_void_p(data))

    def _hold(self):
        if self._ptrace(self.SEIZE) != 0 or self._ptrace(self.INTERRUPT) != 0:
            self.error = os.strerror(ctypes.get_errno())
            self.held.set()
            return
        try:
            _, status = os.waitpid(self.tid, self.WALL)
        except ChildProcessError as e:
            self.error = repr(e)
            self.held.set()
            return
        if not os.WIFSTOPPED(status):
            self.error = f"thread {self.tid} ended ({status})"
            self.held.set()
            return
        self.held.set()
        self.stop.wait()
        self._ptrace(self.DETACH)

    def release(self):
        self.stop.set()
        self.thread.join(30)
        ThreadHolder.holding -= 1
        if ThreadHolder.holding == 0:
            REAP_PAUSED.clear()


# The measure M9, what the front serves: the tree as it is served, followed as A2 followed it (§ 5.2).
# The page's posts, and each screen of the registry at its first opening on top of the page.
M9_SCREENS = ("guider", "focus", "sequencer", "navigator", "inspector", "polar", "parkmanager", "monitor", "planner",
              "allsky", "indipanel", "stacker", "sky")
M9_IMPORT = re.compile(r"""^\s*(?:import|export)\s[^;'"]*?from\s+["'](\.[^"']+)["']|^\s*import\s+["'](\.[^"']+)["']""", re.M)
M9_DEPTHS = {"light": "stars.6.json", "deep": "stars.8.json", "full": "stars.hip.json"}
M9_SKY_DATA = ("star-proper-names.json", "messier-orientation.json", "constellations.lines.json", "messier.json", "mw.json")


def m9_closure(root, start, into=None):
    """The static closure of the module `start` (relative to the tree `root`): `import ... from`, relative,
    followed; `import()` is not."""
    seen = {} if into is None else into
    path = os.path.normpath(start)
    if path in seen:
        return seen
    with open(os.path.join(root, path), encoding="utf-8", errors="replace") as f:
        text = f.read()
    seen[path] = text
    for m in M9_IMPORT.finditer(text):
        m9_closure(root, os.path.join(os.path.dirname(path), m.group(1) or m.group(2)), seen)
    return seen


def m9_gzip(root, path):
    """The file's bytes as nginx's gzip sends them at its default level, 1; a font stays as it is."""
    with open(os.path.join(root, path), "rb") as f:
        raw = f.read()
    if path.endswith((".js", ".css", ".json", ".html")):
        compress = zlib.compressobj(1, zlib.DEFLATED, 31)
        return len(compress.compress(raw) + compress.flush())
    return len(raw)


def front_weights(root):
    """The bytes of a page of the front tree `root`, by the posts of A2 § 5.2, then those of each screen at its
    first opening: a screen's closure beyond the page's, with Chart.js and its plugin when it waits for them at
    its load (a screen before L15 is in the page's closure: nothing more). Then the sky's data, by depth."""
    size = lambda path: os.path.getsize(os.path.join(root, path))
    with open(os.path.join(root, "index.html"), encoding="utf-8") as f:
        html = re.sub(r"<!--.*?-->", "", f.read(), flags=re.S)
    css = re.findall(r'<link rel="stylesheet" href="([^"]+)"', html)
    scripts = re.findall(r'<script src="([^"]+)"', html)
    closure = m9_closure(root, "js/app.js")
    fonts = []
    for sheet in css:
        with open(os.path.join(root, sheet), encoding="utf-8", errors="replace") as f:
            for url in re.findall(r'url\(["\']?([^"\')]+\.woff2)', f.read()):
                fonts.append(os.path.normpath(os.path.join(os.path.dirname(sheet), url)))
    posts = {"index.html": ["index.html"], "css": css, "script": scripts, "closure": sorted(closure), "font": sorted(set(fonts))}
    page_files = [path for files in posts.values() for path in files]
    out = {
        "posts": {k: {"files": len(v), "bytes": sum(map(size, v)), "gzip": sum(m9_gzip(root, p) for p in v)} for k, v in posts.items()},
        "page": sum(map(size, page_files)),
        "page_gzip": sum(m9_gzip(root, p) for p in page_files),
        "page_files": sorted(page_files),
        "closure_files": sorted(closure),
        "screens": {},
    }
    for name in M9_SCREENS:
        path = f"js/templates/{name}.js"
        if not os.path.exists(os.path.join(root, path)):  # a screen of a later lot, on a tree before it
            continue
        screen = m9_closure(root, path)
        files = set(screen) - set(page_files)
        # A screen that was already in the page's closure waits for nothing more.
        if any(re.search(r"^await loadChartLibs\(\)", screen[f], re.M) for f in files):
            files |= {"lib/chart.min.js", "lib/chart-error-bars.min.js"}
        out["screens"][name] = {"files": sorted(files), "bytes": sum(map(size, files)), "gzip": sum(m9_gzip(root, p) for p in files)}
    data = "celestial-data"
    shared = [os.path.join(data, f) for f in M9_SKY_DATA]
    out["sky_data"] = {depth: {"bytes": sum(map(size, [*shared, os.path.join(data, f)])),
                               "gzip": sum(m9_gzip(root, p) for p in [*shared, os.path.join(data, f)])}
                       for depth, f in M9_DEPTHS.items()}
    return out


def descriptors(pid):
    """{descriptor: what it points to} of process `pid` (/proc/<pid>/fd), {} when it is gone."""
    found = {}
    try:
        for fd in os.listdir(f"/proc/{pid}/fd"):
            try:
                found[int(fd)] = os.readlink(f"/proc/{pid}/fd/{fd}")
            except OSError:
                continue
    except OSError:
        pass
    return found


def inherited(child, parent, ignore=()):
    """The descriptors above 2 of `child` that `parent` holds too (the lot L4, L4.1, O-043): the same socket or
    pipe (its inode), or the same file (its path), but `ignore` and /dev/; an anon_inode (an eventfd, an epoll)
    names no instance and is not read. Each as `<fd> <target>`, sorted."""
    held = set(descriptors(parent).values())
    return sorted(f"{fd} {target}" for fd, target in descriptors(child).items()
                  if fd > 2 and target in held and target not in ignore and not target.startswith("/dev/")
                  and not target.startswith("anon_inode:"))


def parent_of(pid):
    """The parent's PID of `pid`, None when it is gone or a zombie."""
    try:
        with open(f"/proc/{pid}/stat") as f:
            fields = f.read().rsplit(")", 1)[1].split()
    except OSError:
        return None
    return None if fields[0] == "Z" else int(fields[1])


def descendants(pid):
    """`pid` and every process alive that descends from it, as a cgroup would hold them."""
    children = {}
    for entry in os.listdir("/proc"):
        if entry.isdigit():
            parent = parent_of(int(entry))
            if parent is not None:
                children.setdefault(parent, []).append(int(entry))
    found, todo = [], [pid]
    while todo:
        p = todo.pop()
        if parent_of(p) is None and p != pid:
            continue
        found.append(p)
        todo += children.get(p, [])
    return [p for p in found if parent_of(p) is not None]


# indiserver's unit as OST's package installs it (the lot L4, L4.6): its name, which ostserver's environment
# gives it with the FIFO (OST_INDI_UNIT, OST_INDI_FIFO), and what the bench's systemctl records of each call.
INDI_UNIT = "ostserver-indiserver.service"
# A signal sent by one of the processes strace follows (`strace -f -e trace=kill,tkill,tgkill,pidfd_send_signal`,
# the part indiunit): its kind, its arguments.
STRACE_SIGNAL = re.compile(r"^(\d+)\s+(kill|tkill|tgkill|pidfd_send_signal)\((.*)\)\s+=")
# The bench's systemctl (the part indiunit), on ostserver's PATH: what it is asked and the descriptors it
# inherited, sent to the bench, which plays systemd and answers its exit code and what it says.
FAKE_SYSTEMCTL = """#!{python} -I
# The bench's systemctl (5_App/ost/ost_bench.py, the part indiunit): what ostserver asks of systemd, sent to
# the bench, which plays systemd for indiserver's unit; with the descriptors this process inherited.
import json, os, socket, sys
inherited = {{}}
for fd in os.listdir("/proc/self/fd"):
    try:
        inherited[fd] = os.readlink("/proc/self/fd/" + fd)
    except OSError:  # the descriptor listdir() read the directory with, closed since
        pass
inherited = {{fd: t for fd, t in inherited.items() if int(fd) > 2 and t != os.path.realpath(__file__)}}
s = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
s.connect(os.environ["OST_BENCH_SYSTEMCTL"])
s.sendall((json.dumps({{"argv": sys.argv[1:], "inherited": inherited}}) + "\\n").encode())
answer = json.loads(s.makefile().readline())
sys.stdout.write(answer["said"])
sys.exit(answer["code"])
"""


# ostserver under systemd's notification protocol (the lot L4, L4.8 to L4.11): the test hook that holds its event
# loop (L4.9), and the line ostserver logs once READY=1 is sent, with the period of its WATCHDOG=1.
HOLD_HOOK = "OST_TEST_HOLD_LOOP_MS"
NOTIFY_LINE = re.compile(r"systemd: READY=1 sent to NOTIFY_SOCKET \S+, WATCHDOG=1 every (\d+) ms")


class NotifySocket:
    """The socket systemd gives a service in NOTIFY_SOCKET, played by the bench (the part notify): a datagram socket
    of its own, read on a thread, each datagram kept with the time it came, its sender's PID (SO_PASSCRED, as
    systemd reads it to decide whether the sender may notify) and its text."""

    def __init__(self, path):
        self.path = path
        self.sock = socket.socket(socket.AF_UNIX, socket.SOCK_DGRAM)
        self.sock.setsockopt(socket.SOL_SOCKET, socket.SO_PASSCRED, 1)
        self.sock.bind(path)
        self.sock.settimeout(0.2)
        self.received = []  # (time.monotonic(), the sender's PID, the text)
        self.lock = threading.Lock()
        self.stopping = threading.Event()
        self.thread = threading.Thread(target=self.run, daemon=True)
        self.thread.start()

    def run(self):
        space = socket.CMSG_SPACE(struct.calcsize("3i"))
        while not self.stopping.is_set():
            try:
                data, ancillary, _, _ = self.sock.recvmsg(4096, space)
            except socket.timeout:
                continue
            except OSError:
                return
            pid = None
            for level, kind, payload in ancillary:
                if level == socket.SOL_SOCKET and kind == socket.SCM_CREDENTIALS:
                    pid = struct.unpack("3i", payload[:struct.calcsize("3i")])[0]
            with self.lock:
                self.received.append((time.monotonic(), pid, data.decode(errors="replace")))

    def messages(self, text=None):
        with self.lock:
            return [m for m in self.received if text is None or m[2] == text]

    def close(self):
        self.stopping.set()
        self.thread.join(2)
        self.sock.close()
        try:
            os.unlink(self.path)
        except FileNotFoundError:
            pass


# The drop-ins the packages' installing scripts write under /etc/systemd/system/, which no package declares (the base's
# for ostserver.service, 5c23a681; L4.6's for indiserver's unit), and what the bench plays of their removal (the part
# package, package.removal, L4.12): each packaging's scripts as its package manager runs them, whole, with its
# arguments and in its order, on a root of the bench's (removal_sequences()).
DROPIN_DIRS = ("ostserver.service.d", f"{INDI_UNIT}.d")
# The two users of a sequence: the one who installs first, the one of the upgrade or of the other variant.
REMOVAL_USERS = ("bench-first", "bench-second")
# The versions the manager passes: the package's, and the old one at an upgrade.
REMOVAL_VERSION, REMOVAL_OLD_VERSION = "1.0-1", "0.9-1"
# The commands a script calls that act beyond the root: the user's entry (its home in the root), chown (the
# bench's users do not exist), systemctl (no systemd: what it is asked is written in the root, done by no one).
REMOVAL_FAKES = {
    "getent": '#!/bin/sh\n[ "$1" = passwd ] && [ -n "$2" ] || exit 2\necho "$2:x:1000:1000::{root}/home/$2:/bin/sh"\n',
    "chown": "#!/bin/sh\nexit 0\n",
    "systemctl": '#!/bin/sh\necho "$*" >> "{root}/systemctl.log"\nexit 0\n',
}
# The paths of a script that name the system, rewritten into the root: /usr, /etc, /var, and the directory whose
# presence says that systemd runs, which the root has not.
REMOVAL_SYSTEM_PATHS = re.compile(r"/(?:usr|etc|var)/|/run/systemd/system")


def removal_wiring(read):
    """Which script each packaging runs at each step of its package manager, read where each wires it: CPack
    Debian's CONTROL_EXTRA (the script's name is its file's), debian/rules' copies for the dh build, CPack RPM's
    *_SCRIPT_FILE, the install= of each package function of arch/PKGBUILD and the functions its file defines.
    {packaging: {package: {step: script}}}, the scripts relative to OST's tree."""
    deb = {}
    for comp, items in re.findall(r"set\(CPACK_DEBIAN_(\w+)_PACKAGE_CONTROL_EXTRA\s+([^)]*)\)",
                                  read("cmake/cpack/DebianPackage.cmake")):
        deb[comp] = {os.path.basename(p): "cmake/cpack/" + p
                     for p in re.findall(r'"\$\{CMAKE_CURRENT_LIST_DIR\}/([^"]+)"', items)}
    dh = {}
    for src, package, step in re.findall(r"^\tcp (\S+) debian/([\w.+-]+)\.(preinst|postinst|prerm|postrm)$",
                                         read("debian/rules"), re.M):
        dh.setdefault(package, {})[step] = src
    rpm = {}
    steps = {"PRE_INSTALL": "pre", "POST_INSTALL": "post", "PRE_UNINSTALL": "preun", "POST_UNINSTALL": "postun"}
    for comp, step, path in re.findall(r'set\(CPACK_RPM_(\w+?)_(PRE_INSTALL|POST_INSTALL|PRE_UNINSTALL|POST_UNINSTALL)'
                                       r'_SCRIPT_FILE\s+"\$\{CMAKE_CURRENT_LIST_DIR\}/([^"]+)"\)',
                                       read("cmake/cpack/RpmPackage.cmake")):
        rpm.setdefault(comp, {})[steps[step]] = "cmake/cpack/" + path
    arch = {}
    for package, body in re.findall(r"^package_([\w-]+)\(\)\s*\{\n(.*?)^\}", read("arch/PKGBUILD"), re.M | re.S):
        m = re.search(r"^\s*install=['\"]?([^'\"\s]+)", body, re.M)
        if m:
            script = "arch/" + m.group(1)
            arch[package] = {f: script for f in re.findall(r"^(\w+)\(\)\s*\{", read(script), re.M)
                             if f in ("pre_install", "post_install", "pre_upgrade", "post_upgrade", "pre_remove",
                                      "post_remove")}
    return {"DebianPackage.cmake": deb, "debian/rules": dh, "RpmPackage.cmake": rpm, "arch/PKGBUILD": arch}


def removal_sequences(source, rules, work):
    """L4.12: each packaging's package manager played on a root of the bench's, one per sequence: the variant's
    files copied as the build's install script installs them (`rules`, the part package's), its scripts as
    removal_wiring() reads them, each run whole by `sh` with the arguments its manager passes and in the order
    its manager runs them (the lot L4's README, « The order of the scripts »), the system's paths rewritten into
    the root. What each sequence leaves: each drop-in directory's files and their User= (None: no directory),
    the user's data lost or changed (his ~/.ost and its ostserver.parms, /var/lib/osterix), the scripts that
    failed. {"wiring": ..., "sequences": {packaging: {sequence: what it leaves}}}."""
    work = os.path.abspath(work)

    def read(rel):
        with open(os.path.join(source, rel)) as f:
            return f.read()
    wiring = removal_wiring(read)
    files = {comp: [(destination, rename or os.path.basename(path), path) for c, destination, rename, path in rules
                    if c == comp] for comp in ("Runtime", "Complete")}
    first, second = REMOVAL_USERS
    new, old = REMOVAL_VERSION, REMOVAL_OLD_VERSION
    # Each packaging: its manager, and per variant (R, the package ostserver; C, ostserver-complete) its files
    # and its scripts.
    packagings = {
        "cpack-deb": ("dpkg", {"R": ("Runtime", wiring["DebianPackage.cmake"].get("RUNTIME", {})),
                               "C": ("Complete", wiring["DebianPackage.cmake"].get("COMPLETE", {}))}),
        "dh": ("dpkg", {"R": ("Runtime", wiring["debian/rules"].get("ostserver", {})),
                        "C": ("Complete", wiring["debian/rules"].get("ostserver-complete", {}))}),
        "cpack-rpm": ("rpm", {"R": ("Runtime", wiring["RpmPackage.cmake"].get("RUNTIME", {})),
                              "C": ("Complete", wiring["RpmPackage.cmake"].get("COMPLETE", {}))}),
        "arch": ("pacman", {"R": ("Runtime", wiring["arch/PKGBUILD"].get("ostserver", {})),
                            "C": ("Complete", wiring["arch/PKGBUILD"].get("ostserver-complete", {}))}),
    }
    name = {"R": "ostserver", "C": "ostserver-complete"}
    # The sequences, each a list of steps: ("files", v) the variant's files installed, ("unfiles", v, keep) its
    # files removed but those the variant `keep` installs too, ("run", v, step, args, user) its script of that
    # step, ("admin",) a file of the administrator's in ostserver.service.d/. Each manager's, in its order.
    def dpkg_install(v, user):
        return [("run", v, "preinst", ["install"], user), ("files", v), ("run", v, "postinst", ["configure"], user)]

    def dpkg_upgrade(v):
        return [("run", v, "prerm", ["upgrade", new], first), ("run", v, "preinst", ["upgrade", old, new], second),
                ("files", v), ("run", v, "postrm", ["upgrade", new], first),
                ("run", v, "postinst", ["configure", old], second)]

    def dpkg_remove(v):
        return [("run", v, "prerm", ["remove"], first), ("unfiles", v, None), ("run", v, "postrm", ["remove"], first)]

    def rpm_install(v, user):
        return [("run", v, "pre", ["1"], user), ("files", v), ("run", v, "post", ["1"], user)]

    def rpm_erase(v, keep=None):
        return [("run", v, "preun", ["0"], first), ("unfiles", v, keep), ("run", v, "postun", ["0"], first)]

    def pacman_install(v, user, version=new):
        return [("run", v, "pre_install", [version], user), ("files", v), ("run", v, "post_install", [version], user)]

    def pacman_upgrade(v):
        return [("run", v, "pre_upgrade", [new, old], second), ("files", v),
                ("run", v, "post_upgrade", [new, old], second)]

    def pacman_remove(v, keep=None):
        # The removed package's version, the one installed.
        return [("run", v, "pre_remove", [new], first), ("unfiles", v, keep), ("run", v, "post_remove", [new], first)]

    sequences = {
        "dpkg": {
            # dpkg --purge: the removal, then the purge (Debian Policy, 6.8).
            "purge ostserver": dpkg_install("R", first) + dpkg_remove("R") + [("run", "R", "postrm", ["purge"], first)],
            "purge ostserver-complete": dpkg_install("C", first) + dpkg_remove("C")
            + [("run", "C", "postrm", ["purge"], first)],
            "remove ostserver": dpkg_install("R", first) + dpkg_remove("R"),
            "remove ostserver-complete": dpkg_install("C", first) + dpkg_remove("C"),
            # An upgrade (Debian Policy, 6.6 and 6.7).
            "upgrade ostserver": dpkg_install("R", first) + dpkg_upgrade("R"),
            "upgrade ostserver-complete": dpkg_install("C", first) + dpkg_upgrade("C"),
            # ostserver-complete Conflicts with and Replaces ostserver: ostserver removed in its favour while it
            # is unpacked (Debian Policy, 6.6, and 7.6.2), its files that ostserver-complete has its own, then left
            # in « config-files », purged after ostserver-complete is configured.
            "ostserver to ostserver-complete, then the purge of ostserver": dpkg_install("R", first) + [
                ("run", "R", "prerm", ["remove", "in-favour", name["C"], new], first),
                ("run", "C", "preinst", ["install"], second), ("files", "C"), ("unfiles", "R", "C"),
                ("run", "R", "postrm", ["remove"], first), ("run", "C", "postinst", ["configure"], second),
                ("run", "R", "postrm", ["purge"], first)],
            # ostserver Replaces nothing: apt removes ostserver-complete, whose Conflicts names ostserver, before
            # it installs ostserver; ostserver-complete left in « config-files », purged after.
            "ostserver-complete to ostserver, then the purge of ostserver-complete": dpkg_install("C", first)
            + dpkg_remove("C") + dpkg_install("R", second) + [("run", "C", "postrm", ["purge"], first)],
            "purge ostserver, a file of the administrator's": dpkg_install("R", first) + [("admin",)]
            + dpkg_remove("R") + [("run", "R", "postrm", ["purge"], first)],
        },
        "rpm": {
            # rpm -e: preun and postun at 0 (Fedora's packaging guidelines, Scriptlets).
            "erase ostserver": rpm_install("R", first) + rpm_erase("R"),
            "erase ostserver-complete": rpm_install("C", first) + rpm_erase("C"),
            # rpm -U: the new package's pre and post at 2, then the old one's preun and postun at 1 (the same, its
            # Ordering).
            "upgrade ostserver": rpm_install("R", first) + [
                ("run", "R", "pre", ["2"], second), ("files", "R"), ("run", "R", "post", ["2"], second),
                ("run", "R", "preun", ["1"], first), ("run", "R", "postun", ["1"], first)],
            "upgrade ostserver-complete": rpm_install("C", first) + [
                ("run", "C", "pre", ["2"], second), ("files", "C"), ("run", "C", "post", ["2"], second),
                ("run", "C", "preun", ["1"], first), ("run", "C", "postun", ["1"], first)],
            # ostserver-complete Obsoletes ostserver: one transaction, the new package installed then the
            # obsoleted one erased at 0, in the order of an upgrade; its files that the other has stay.
            "ostserver to ostserver-complete": rpm_install("R", first) + rpm_install("C", second)
            + rpm_erase("R", keep="C"),
            # dnf swap (or --allowerasing): ostserver-complete erased in the transaction that installs ostserver.
            "ostserver-complete to ostserver": rpm_install("C", first) + rpm_install("R", second)
            + rpm_erase("C", keep="R"),
            # The other order, the erasure first: the scripts must not depend on it.
            "ostserver to ostserver-complete, the erasure first": rpm_install("R", first) + rpm_erase("R")
            + rpm_install("C", second),
            "ostserver-complete to ostserver, the erasure first": rpm_install("C", first) + rpm_erase("C")
            + rpm_install("R", second),
            "erase ostserver, a file of the administrator's": rpm_install("R", first) + [("admin",)] + rpm_erase("R"),
        },
        "pacman": {
            # pacman -R: pre_remove, the files, post_remove (PKGBUILD(5)).
            "remove ostserver": pacman_install("R", first) + pacman_remove("R"),
            "remove ostserver-complete": pacman_install("C", first) + pacman_remove("C"),
            # pacman -U of a newer version: pre_upgrade and post_upgrade, no removal function (PKGBUILD(5)).
            "upgrade ostserver": pacman_install("R", first, old) + pacman_upgrade("R"),
            "upgrade ostserver-complete": pacman_install("C", first, old) + pacman_upgrade("C"),
            # conflicts=: libalpm removes the conflicting package, its removal functions run, before it installs
            # the other (the lot L4's README, « The order of the scripts »).
            "ostserver to ostserver-complete": pacman_install("R", first) + pacman_remove("R")
            + pacman_install("C", second),
            "ostserver-complete to ostserver": pacman_install("C", first) + pacman_remove("C")
            + pacman_install("R", second),
            # The other order, the installation first: the scripts must not depend on it.
            "ostserver to ostserver-complete, the installation first": pacman_install("R", first)
            + pacman_install("C", second) + pacman_remove("R", keep="C"),
            "ostserver-complete to ostserver, the installation first": pacman_install("C", first)
            + pacman_install("R", second) + pacman_remove("C", keep="R"),
            "remove ostserver, a file of the administrator's": pacman_install("R", first) + [("admin",)]
            + pacman_remove("R"),
        },
    }
    played = {}
    for packaging, (manager, variants) in packagings.items():
        played[packaging] = {}
        for n, (label, steps) in enumerate(sequences[manager].items()):
            root = os.path.join(work, packaging, str(n))
            played[packaging][label] = play_removal(source, root, manager, variants, files, steps)
    return {"wiring": wiring, "sequences": played}


def removal_differences(got, want):
    """What package.removal observed that expectations.json does not say, one item per packaging's wiring and per
    sequence: `<where>: <observed> (expected <expected>)`."""
    found = []
    for packaging in sorted(set(got["wiring"]) | set(want["wiring"])):
        if got["wiring"].get(packaging) != want["wiring"].get(packaging):
            found.append(f"the wiring of {packaging}: {got['wiring'].get(packaging)} "
                         f"(expected {want['wiring'].get(packaging)})")
    for packaging in sorted(set(got["sequences"]) | set(want["sequences"])):
        ours, theirs = got["sequences"].get(packaging, {}), want["sequences"].get(packaging, {})
        for label in sorted(set(ours) | set(theirs)):
            if ours.get(label) != theirs.get(label):
                found.append(f"{packaging}, « {label} »: {ours.get(label)} (expected {theirs.get(label)})")
    return "; ".join(found)


def play_removal(source, root, manager, variants, files, steps):
    """One sequence of removal_sequences() on its root: what it leaves (its docstring)."""
    shutil.rmtree(root, ignore_errors=True)
    bindir = os.path.join(root, "bin")
    for d in ("bin", "etc/nginx/sites-available", "etc/nginx/sites-enabled", "scripts"):
        os.makedirs(os.path.join(root, d))
    for fake, text in REMOVAL_FAKES.items():
        with open(os.path.join(bindir, fake), "w") as f:
            f.write(text.replace("{root}", root))
        os.chmod(os.path.join(bindir, fake), 0o755)
    # The user's data, there before the package: his ~/.ost, its ostserver.parms, OST's media.
    first = REMOVAL_USERS[0]
    for rel, text in ((f"home/{first}/.ost/ostserver.parms", "--webroot=/var/lib/osterix/media\n"),
                      (f"home/{first}/.ost/ost.db", "the user's database\n"),
                      ("var/lib/osterix/media/an-image.fits", "the user's image\n")):
        os.makedirs(os.path.dirname(os.path.join(root, rel)), exist_ok=True)
        with open(os.path.join(root, rel), "w") as f:
            f.write(text)

    def data():
        found = {}
        for top in ("home", "var/lib/osterix"):
            for d, _, names in os.walk(os.path.join(root, top)):
                for n in names:
                    with open(os.path.join(d, n), "rb") as f:
                        found[os.path.relpath(os.path.join(d, n), root)] = f.read()
        return found

    def installed(v):
        return {os.path.join(root, "usr", destination, name) for destination, name, _ in files[variants[v][0]]}

    seen = data()
    failed = []
    for step in steps:
        if step[0] == "files":
            for destination, name, path in files[variants[step[1]][0]]:
                os.makedirs(os.path.join(root, "usr", destination), exist_ok=True)
                shutil.copy(path, os.path.join(root, "usr", destination, name))
        elif step[0] == "unfiles":
            keep = installed(step[2]) if step[2] else set()
            for path in installed(step[1]) - keep:
                if os.path.exists(path):
                    os.unlink(path)
        elif step[0] == "admin":
            target = os.path.join(root, "etc/systemd/system", DROPIN_DIRS[0], "override.conf")
            os.makedirs(os.path.dirname(target), exist_ok=True)
            with open(target, "w") as f:
                f.write("[Service]\nNice=5\n")
        else:
            _, v, kind, args, user = step
            script = variants[v][1].get(kind)
            if script is None:
                continue  # the manager runs only the scripts the package has
            with open(os.path.join(source, script)) as f:
                text = f.read()
            text = REMOVAL_SYSTEM_PATHS.sub(lambda m: root + m.group(0), text)
            copy = os.path.join(root, "scripts", f"{len(os.listdir(os.path.join(root, 'scripts')))}-"
                                f"{os.path.basename(script)}")
            with open(copy, "w") as f:
                f.write(text)
            # pacman runs a function of the package's .install, `. <file>; <function> <args>`; dpkg and rpm the
            # script itself, `sh <script> <args>`.
            argv = (["sh", "-c", f'. "$0"; {kind} "$@"', copy] if manager == "pacman" else ["sh", copy]) + args
            env = {"PATH": f"{bindir}:/usr/bin:/bin", "HOME": os.path.join(root, "root"), "USER": user,
                   "SUDO_USER": user, "OST_INSTALL_USER": user, "LANG": "C"}
            done = subprocess.run(argv, env=env, cwd=root, capture_output=True, text=True)
            if done.returncode != 0:
                failed.append(f"{os.path.basename(script)} {kind} {' '.join(args)}: exit {done.returncode}, "
                              f"{(done.stdout + done.stderr).strip()[-300:]}")
        now = data()
        for rel, content in now.items():
            seen.setdefault(rel, content)
    after = data()
    left = {}
    for d in DROPIN_DIRS:
        path = os.path.join(root, "etc/systemd/system", d)
        if not os.path.isdir(path):
            left[d] = None
            continue
        left[d] = {}
        for n in sorted(os.listdir(path)):
            with open(os.path.join(path, n)) as f:
                users = re.findall(r"^User=(.*)$", f.read(), re.M)
            left[d][n] = users[-1] if users else ""
    left["user_data"] = sorted(rel for rel, content in seen.items() if after.get(rel) != content)
    left["failed"] = failed
    return left


class IndiUnit:
    """indiserver's systemd unit as the bench plays systemd for it (the part indiunit): its start as the unit's
    lines say (the FIFO made again, then `indiserver -f FIFO -m 1000 -r 0`, in a session of its own, no child of
    ostserver's), its stop (SIGTERM to every process of the unit, SIGKILL to those left after 10 s), a signal to
    every one (`kill`). Its processes are indiserver and what descends from it, as its cgroup would hold them;
    every PID it held is kept in `pids`, the processes no signal of ostserver's may reach."""

    def __init__(self, log):
        self.log = log
        self.main = None
        self.pids = set()
        self.lock = threading.Lock()

    def processes(self):
        procs = descendants(self.main) if self.main is not None else []
        self.pids |= set(procs)
        return procs

    def active(self):
        return bool(self.processes())

    def start(self):
        if self.active():
            return
        try:
            os.unlink(FIFO)
        except FileNotFoundError:
            pass
        os.mkfifo(FIFO)
        with open(self.log, "ab") as out:
            self.main = subprocess.Popen(["indiserver", "-f", FIFO, "-m", "1000", "-r", "0"], stdout=out,
                                         stderr=subprocess.STDOUT, stdin=subprocess.DEVNULL,
                                         start_new_session=True).pid
        self.pids.add(self.main)
        Bench.poll(Bench.indi_listening, 10)

    def stop(self):
        procs = self.processes()
        self.signal(procs, signal.SIGTERM)
        if not Bench.poll(lambda: not any(parent_of(p) is not None for p in procs), 10):
            self.signal(procs, signal.SIGKILL)
            Bench.poll(lambda: not any(parent_of(p) is not None for p in procs), 10)
        self.main = None

    @staticmethod
    def signal(procs, sig):
        for pid in procs:
            try:
                os.kill(pid, sig)
            except ProcessLookupError:
                pass

    def systemctl(self, argv):
        """One call of the bench's systemctl: (exit code, what it says), as systemd would for the unit."""
        with self.lock:
            args = [a for a in argv if not a.startswith("--") or a.startswith("--signal=")]
            if len(args) < 2 or args[-1] != INDI_UNIT:
                return 1, f"Unit {args[-1] if args else '?'} not found.\n"
            verb = args[0]
            if verb == "start":
                self.start()
            elif verb == "stop":
                self.stop()
            elif verb == "restart":
                self.stop()
                self.start()
            elif verb == "kill":
                procs = self.processes()
                if not procs:
                    return 1, f"Failed to kill unit {INDI_UNIT}: No main process to kill\n"
                sig = next((a.split("=", 1)[1] for a in args if a.startswith("--signal=")), "SIGTERM")
                self.signal(procs, getattr(signal, sig if sig.startswith("SIG") else f"SIG{sig}"))
                Bench.poll(lambda: not any(parent_of(p) is not None for p in procs), 10)
                self.main = None
            else:
                return 1, f"Unknown command verb '{verb}'.\n"
            return 0, ""


class SystemctlServer:
    """The bench's side of its systemctl (FAKE_SYSTEMCTL): a Unix socket, each call recorded (`calls`: its
    arguments, the descriptors it inherited) and played on the unit (IndiUnit.systemctl()), in a thread."""

    def __init__(self, path, unit):
        self.path, self.unit = path, unit
        self.calls = []
        try:
            os.unlink(path)
        except FileNotFoundError:
            pass
        self.sock = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
        self.sock.bind(path)
        self.sock.listen(8)
        threading.Thread(target=self._serve, daemon=True).start()

    def _serve(self):
        while True:
            try:
                conn, _ = self.sock.accept()
            except OSError:
                return
            with conn:
                try:
                    call = json.loads(conn.makefile().readline())
                    code, said = self.unit.systemctl(call["argv"])
                    self.calls.append({"argv": call["argv"], "inherited": call["inherited"], "code": code})
                    say(f"indiunit: systemctl {' '.join(call['argv'])} -> {code}"
                        + (f", inherited {call['inherited']}" if call["inherited"] else ""))
                    conn.sendall((json.dumps({"code": code, "said": said}) + "\n").encode())
                except (OSError, ValueError, KeyError) as e:
                    say(f"indiunit: a call of the bench's systemctl broke: {e!r}")

    def close(self):
        self.sock.close()


class Bench:
    def __init__(self, args):
        self.build = os.path.abspath(args.build)
        self.work = os.path.abspath(args.work)
        self.bench = os.path.abspath(args.bench)
        with open(os.path.join(self.bench, "expectations.json")) as f:
            self.expect = json.load(f)
        # The build first, then what the job's environment had: in CI the apt set of the job's chain
        # (5_App/ost/paquets-ci) puts there what the image lacks, strace's libunwind among it, as
        # tests/run.sh does.
        inherited = os.environ.get("LD_LIBRARY_PATH")
        self.env = dict(os.environ, QT_QPA_PLATFORM="offscreen",
                        LD_LIBRARY_PATH=f"{self.build}:{self.build}/libs/stellarsolver"
                        + (f":{inherited}" if inherited else ""))
        self.seed_db = os.path.join(self.work, "seed", "ost.db")
        self.run_dir = None
        self.ost = None  # the Popen of the ostserver the bench started last
        self.t0 = time.monotonic()
        self.observed = {}
        self.failures = []
        self.waits = []  # the attentes of events journaled by timed(): (part, what, seconds, limit, seen)
        self.passes = []  # the labels of the ostserver logs of the current run, in order (run_log)
        self.part = None  # the part run() plays (playing())
        self.launches = []  # the ostservers the bench started, in order (launched())
        self.failed_parts = []  # the parts that failed: (part, index of its first failure, of the one after its last)

    def clock(self):
        return time.monotonic() - self.t0

    # -- OST's processes -------------------------------------------------------------------

    def start_ostserver(self, configuration, label, prefix=(), bindir=None, webroot=None, extra=()):
        """ostserver on `configuration`, its log ostserver-<label>.log; `prefix` before its command (a
        tracer, for a measure); `bindir`, another directory of ostserver's binary and modules (the
        measure M6's `bare`); `webroot`, another than the run's `media` (the stacker's pass `full`);
        `extra`, more of its arguments (the delay of the lot L17)."""
        bindir = bindir or self.build
        out = open(os.path.join(self.run_dir, f"ostserver-{label}.out"), "ab")
        self.ost = subprocess.Popen(
            [*prefix, os.path.join(bindir, "ostserver"), *self.ostserver_options(configuration, label, bindir, webroot, extra)],
            cwd=self.run_dir, env=self.env, stdout=out, stderr=subprocess.STDOUT, stdin=subprocess.DEVNULL)
        out.close()
        self.launched(label, os.path.basename(prefix[0]) if prefix else "ostserver")

    def launched(self, label, what):
        """Notes the process the bench just started, self.ost: `what` it is (ostserver itself, or the command it
        runs under), the label of its files ostserver-<label>.out and .log, the failures counted so far (the
        failures that follow are appended while it is the last started). The report of a failed part
        (failure_report()) says its state and the end of its files."""
        REAPED.pop(self.ost.pid, None)  # a former child of the same PID's end
        self.launches.append({"part": self.part, "label": label, "what": what, "run_dir": self.run_dir,
                              "proc": self.ost, "failures": len(self.failures), "state": None})

    def note_state(self, launch=None):
        """The state of `launch`, by default the last process the bench started, noted once, before anything of the
        bench's kills it: teardown() notes it first, and the end of a part that left it running (playing())."""
        launch = launch or (self.launches[-1] if self.launches else None)
        if launch is None or launch["state"] is not None:
            return
        launch["state"] = exit_state(launch["proc"])
        launch["ostserver"] = processes().get("ostserver", [])

    def ostserver_options(self, configuration, label, bindir, webroot=None, extra=()):
        """ostserver's options as start_ostserver() gives them (the part notify writes them in an ostserver.parms)."""
        webroot = webroot or os.path.join(self.run_dir, "media")
        os.makedirs(webroot, exist_ok=True)
        return [f"--dbpath={self.run_dir}/", f"--webroot={webroot}", f"--libpath={bindir}",
                f"--configuration={configuration}", "--indiserver=Y", "--grant=0", "--lng=en",
                "--loglevel=1", f"--logfile={self.run_dir}/ostserver-{label}.log",
                "--systemwatchinterval=0", *extra]

    def teardown(self):
        """Everything of the bench killed, as a stop of the whole unit would: no process left, no
        FIFO, nothing on the ports. The state of the last process the bench started noted first (note_state())."""
        self.note_state()
        for _ in range(50):
            alive = processes()
            if not alive:
                break
            for pids in alive.values():
                for pid in pids:
                    try:
                        os.kill(pid, signal.SIGKILL)
                    except ProcessLookupError:
                        pass
            time.sleep(0.1)
        else:
            raise RuntimeError(f"processes left after teardown: {processes()}")
        try:
            os.unlink(FIFO)
        except FileNotFoundError:
            pass
        self.wait_port_free(OST_PORT)
        self.wait_port_free(INDI_PORT)

    @staticmethod
    def wait_port_free(port, seconds=30):
        deadline = time.monotonic() + seconds
        while time.monotonic() < deadline:
            s = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
            # As the servers bind (indiserver, Qt): connections left in TIME_WAIT do not count.
            s.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
            try:
                s.bind(("0.0.0.0", port))
                return
            except OSError:
                time.sleep(0.2)
            finally:
                s.close()
        raise RuntimeError(f"port {port} still taken after {seconds} s")

    def fresh_run(self, name):
        self.run_dir = os.path.join(self.work, name)
        shutil.rmtree(self.run_dir, ignore_errors=True)
        os.makedirs(self.run_dir)
        shutil.copy(self.seed_db, os.path.join(self.run_dir, "ost.db"))

    def show_logs(self, lines):
        """The end of each of the run's ostserver logs (its own lines, not indiserver's)."""
        for name in sorted(os.listdir(self.run_dir)):
            if name.startswith("ostserver-") and name.endswith(".log"):
                with open(os.path.join(self.run_dir, name), errors="replace") as f:
                    own = [line for line in f if "[indiserver]" not in line]
                say(f"--- the end of {name}:")
                for line in own[-lines:]:
                    print(f"    {line.rstrip()}", flush=True)

    def show_log(self, label, lines=40):
        for name in (f"ostserver-{label}.log", f"ostserver-{label}.out"):
            path = os.path.join(self.run_dir, name)
            if os.path.exists(path):
                with open(path, errors="replace") as f:
                    tail = f.readlines()[-lines:]
                say(f"--- the end of {name}:")
                for line in tail:
                    print(f"    {line.rstrip()}", flush=True)

    # -- the protocol ----------------------------------------------------------------------

    def connect(self, seconds=60, dump_s=None):
        """A client connected and answered its full dump, or None after `seconds`: connect_kept(), for
        every part. It gave up on a client whose dump was late (`dump_s`, 2 s by default, now unused) and
        opened another, and on a slow machine the leaving of the first, read after the second's coming,
        dropped the second's grant: its orders refused (#559's park and envelope, run 4895; probe, trial run
        5367)."""
        return self.connect_kept(seconds)

    def connect_kept(self, seconds):
        """As connect(), but a client ostserver may hold is never closed for another: OST keeps a
        client's grant by its address and forgets it when any client of that address leaves (WShandler,
        socketDisconnected()). connect() closes a client whose dump is late (2 s) and opens another, and a
        slow ostserver that reads the first one's leaving after the second's coming refuses the second's
        orders (« Client not granted for updates », to that client only): parkmanager's `auto` and the
        envelope's ML were lost so (run 4895). Here a refused connection is tried again (nothing reached
        ostserver), an accepted one is kept until its dump comes, the handshake and the dump given what is
        left of `seconds`. The client, or None."""
        deadline = time.monotonic() + seconds
        while time.monotonic() < deadline:
            try:
                ost = ost_client.Ost(port=OST_PORT, timeout=max(0.1, deadline - time.monotonic()), log=say)
            except ConnectionRefusedError:
                time.sleep(0.2)
                continue
            except TimeoutError:
                return None
            except OSError:  # the server closed the connection during the handshake: nothing kept
                time.sleep(0.2)
                continue
            ost.ws.sock.settimeout(1.0)
            try:
                while time.monotonic() < deadline:
                    if ost.dump(min(5.0, max(0.1, deadline - time.monotonic()))) is not None:
                        return ost
            except (OSError, ConnectionError):  # the server closed it: nothing kept
                ost.close()
                time.sleep(0.2)
                continue
            ost.close()
        return None

    def timed(self, part, what, limit, wait):
        """`wait()`, an attente of an event bounded by `limit` seconds: its duration journaled, in the log
        and in self.waits (part, what, seconds, limit, seen); returns what it returned."""
        t = time.monotonic()
        result = wait()
        took = time.monotonic() - t
        seen = result is not None and result is not False
        self.waits.append((part, what, round(took, 2), limit, seen))
        say(f"{part}: waited {took:.2f} s of {limit} s for {what}{'' if seen else ' - NOT SEEN'}")
        return result

    def show_waits(self, part):
        """The attentes of `part` journaled by timed(), the longest of each kind first: its kind is its
        `what` without what follows a comma or a parenthesis (the pass, the repetition)."""
        rows = {}
        for p, what, took, limit, seen in self.waits:
            if p != part:
                continue
            kind = re.split(r"[,(]", what, 1)[0].strip()
            got = rows.setdefault(kind, [0.0, limit, 0, True])
            got[0], got[1], got[2], got[3] = max(got[0], took), limit, got[2] + 1, got[3] and seen
        say(f"{part}: the attentes of events, the longest of each kind (seconds, of its limit):")
        for kind, (took, limit, n, seen) in sorted(rows.items(), key=lambda r: -r[1][0] / r[1][1]):
            say(f"{part}:   {took:7.2f} of {limit:4} s ({took / limit:4.0%}), {n}x, {kind}{'' if seen else ' - one NOT SEEN'}")

    def protocol_delay(self, since, seconds=120):
        """Seconds from `since` until a new client gets its full dump, or None; the client is kept
        (connect_kept(): none given up on, whose leaving would drop the grant of the one that answered)."""
        ost = self.connect_kept(seconds)
        if ost is None:
            return None, None
        return round(self.clock() - since, 1), ost

    def ost_pid(self):
        pids = processes().get("ostserver", [])
        return pids[0] if len(pids) == 1 else None

    def indi_connections_by_process(self):
        """The established connections to indiserver of each of OST's processes (ostserver and
        each module's worker), counted by the kernel, not as OST says: one per INDI module (the
        navigator, the inspector, OST's GlobalDatastore), in the process the module runs in, and
        the controller's client of the INDI bus in ostserver (IndiBusClient, 13d54d53)."""
        alive = processes()
        by = {}
        for name in ost_processes(alive):
            if len(alive[name]) == 1:
                by[name] = established(remote_port=INDI_PORT, pid=alive[name][0])
        # A connection counted in two processes is one socket both hold (a descriptor inherited
        # by a child): said, for what it shows of the count.
        holders = {}
        for name in ost_processes(alive):
            for pid in alive[name]:
                for inode in socket_inodes(pid) & indi_inodes():
                    holders.setdefault(inode, []).append(name)
        for inode, names in sorted(holders.items()):
            if len(names) > 1:
                say(f"the connection to indiserver of socket {inode} is held by {', '.join(names)}: one "
                    "socket, counted in each")
        return by

    def ost_indi_connections(self):
        """OST's established connections to indiserver, all its processes together."""
        return sum(self.indi_connections_by_process().values())

    def wait_ready(self, ost, seconds=90):
        """The nominal state: every INDI module connected to indiserver, and the controller's own
        client of the INDI bus (IndiBusClient, 13d54d53), the mount and the camera connected, the
        navigator seeing the mount."""
        deadline = time.monotonic() + seconds
        while time.monotonic() < deadline:
            if self.nominal_state(ost):
                return True
            ost.pump(1.0)
        return False

    def nominal_state(self, ost):
        """wait_ready()'s state, now, `ost`'s values as its last dump and events left them."""
        want = self.expect["indi_modules"] + self.expect["controller_indi_clients"]
        return (self.ost_indi_connections() == want and device_connected(MOUNT)
                and device_connected(CAMERA) and ost.mount_position("Navigator") is not None)

    def nominal_missing(self, ost):
        """What nominal_state() lacks, now: said in the failure, which the end of the job's log keeps."""
        want = self.expect["indi_modules"] + self.expect["controller_indi_clients"]
        got = self.ost_indi_connections()
        missing = [] if got == want else [f"{got} INDI connections of OST, {want} expected"]
        missing += [f"{d} not connected" for d in (MOUNT, CAMERA) if not device_connected(d)]
        if ost.mount_position("Navigator") is None:
            mount = ost.value("Navigator", "devices", "mount")
            missing.append(f"no position of the navigator's mount ({mount!r}: "
                           + ("no mirror" if not isinstance(mount, str) or f"{mount}EQUATORIAL_EOD_COORD"
                              not in ost.values.get("Navigator", {}) else "its mirror at 0, 0") + ")")
        return "; ".join(missing) or "none missing now"

    def control(self, ost, event, data):
        ost.send({event: data})
        ost.pump(1.0)

    # -- 1. the database -------------------------------------------------------------------

    def seed(self):
        """ostserver creates its database at its first start (OST's own profiles and
        configurations, its catalogues); asked for a configuration that does not exist, it logs so
        as the last step of its start. The bench's profiles and configurations are added then."""
        seed_dir = os.path.dirname(self.seed_db)
        shutil.rmtree(seed_dir, ignore_errors=True)
        os.makedirs(seed_dir)
        self.run_dir = seed_dir
        self.teardown()
        self.start_ostserver("ost-bench-seed-none", "seed")
        log = os.path.join(seed_dir, "ostserver-seed.log")

        def refused():
            try:
                with open(log, errors="replace") as f:
                    return any("ost-bench-seed-none" in line and ("not found" in line or "failed" in line)
                               for line in f)
            except OSError:
                return False

        deadline = time.monotonic() + 120
        while time.monotonic() < deadline and not refused() and "ostserver" in processes():
            time.sleep(0.5)
        found = refused()
        self.teardown()
        if not found or not os.path.exists(self.seed_db):
            self.show_log("seed")
            raise RuntimeError("ostserver did not seed its database")

        db = sqlite3.connect(self.seed_db)
        cur = db.cursor()

        def profile(moduletype, name):
            row = cur.execute("SELECT ALLVALUES FROM PROFILES WHERE MODULETYPE=? AND PROFILENAME=?",
                              (moduletype, name)).fetchone()
            if row is None:
                raise RuntimeError(f"no profile {moduletype}/{name} in OST's database")
            return json.loads(row[0])

        def put(moduletype, name, values):
            cur.execute("DELETE FROM PROFILES WHERE MODULETYPE=? AND PROFILENAME=?", (moduletype, name))
            cur.execute("INSERT INTO PROFILES VALUES (?, ?, ?)",
                        (moduletype, name, json.dumps(values, separators=(",", ":"))))

        def element(values, prop, elt):
            return values["p"][prop]["e"][elt]

        bases = {"Navigator": ("default", {"mount": MOUNT, "camera": CAMERA}),
                 "Inspector": ("default", {"camera": CAMERA}),
                 "Focus": ("LRGB", {"camera": CAMERA})}
        for moduletype, (base, devices) in bases.items():
            values = profile(moduletype, base)
            for device, name in devices.items():
                got = element(values, "devices", device)["value"]
                if got != name:
                    raise RuntimeError(f"{moduletype}/{base}'s {device} is {got!r}, not {name!r}")
            put(moduletype, "bench", values)
            # The `blobs` profiles: the same, the module's INDI server on its proxy.
            values = json.loads(json.dumps(values))
            element(values, "server", "port")["value"] = self.expect["blobs"]["ports"][moduletype]
            element(values, "server", "host")["value"] = "127.0.0.1"
            put(moduletype, "blobs", values)
            if moduletype == "Inspector":
                # `noindi`: the same, but no connection to indiserver at the module's start.
                values = json.loads(json.dumps(values))
                values["p"]["server"]["e"]["port"]["value"] = INDI_PORT
                values["p"]["server"]["e"]["host"]["value"] = "localhost"
                element(values, "startup", "indiatstart")["value"] = False
                put(moduletype, "noindi", values)

        # `other`: the inspector's `bench` with another exposure, which a PL loads (the part conf).
        values = profile("Inspector", "bench")
        element(values, "parms", "exposure")["value"] = self.expect["conf"]["other_exposure"]
        put("Inspector", "other", values)
        # `nofl`: the navigator's `bench` without a focal length (the part navfail).
        values = profile("Navigator", "bench")
        del values["p"]["optic"]["e"]["fl"]
        put("Navigator", "nofl", values)
        # The stacker's `bench` (the part stacker): OST has no profile of it; its INDI server and
        # startup as the inspector's `bench`, the camera, and its input on the camera's images alone.
        inspector = profile("Inspector", "bench")
        values = {"p": {key: inspector["p"][key] for key in ("server", "startup") if key in inspector["p"]}}
        values["p"]["devices"] = {"e": {"camera": {"value": CAMERA}}}
        values["p"]["input"] = {"e": {"folder": {"value": False}, "blob": {"value": True}, "path": {"value": ""}}}
        put("Stacker", "bench", values)
        # `folder` (the passes stop and crop): the same, its input the bench's folder of star fields, aligned
        # (SEP, the module's default backend).
        folder = json.loads(json.dumps(values))
        folder["p"]["input"] = {"e": {"folder": {"value": True}, "blob": {"value": False},
                                      "path": {"value": self.stacker_frames()}}}
        folder["p"]["alignment"] = {"e": {"enabled": {"value": True}}}
        folder["p"]["alignmentbackend"] = {"e": {"sep": {"value": True}, "opencv": {"value": False}}}
        put("Stacker", "folder", folder)
        # `dark` (the pass dark): `bench`, the master dark of the bench subtracted, no hot pixel removed.
        dark = json.loads(json.dumps(values))
        dark["p"]["preprocess"] = {"e": {"hotpixelremoval": {"value": False}, "usemasterdark": {"value": True},
                                         "masterdarkpath": {"value": self.stacker_dark()}}}
        put("Stacker", "dark", dark)
        # `plain` (the passes burst, raise and full): the bench's folder, not aligned (the module's default).
        plain = json.loads(json.dumps(folder))
        plain["p"]["alignment"] = {"e": {"enabled": {"value": False}}}
        put("Stacker", "plain", plain)

        profile(*self.expect["clients"]["monitor_profile"])  # OST's own, as it is
        self.seed_masters(cur, profile, put)
        self.seed_m6(cur)
        # Each configuration: its modules, (label, class, profile).
        for conf, modules in (("bench", (("Navigator", "Navigator", "bench"), ("Inspector", "Inspector", "bench"))),
                              ("blobs", (("Inspector", "Inspector", "blobs"),)),
                              ("clients", (("Monitor", "Monitor", self.expect["clients"]["monitor_profile"][1]),
                                           ("Inspector", "Inspector", "noindi"))),
                              ("navfail", (("Navigator", "Navigator", "nofl"),)),
                              ("allsky", (("Allsky", "Allsky", "default"),)),
                              ("logs", (("Navigator", "Navigator", "bench"), ("Navigator2", "Navigator", "bench"),
                                        ("Inspector", "Inspector", "bench"))),
                              ("traffic", (("Navigator", "Navigator", "blobs"), ("Inspector", "Inspector", "blobs"))),
                              ("stacker", (("Stacker", "Stacker", "bench"), ("Inspector", "Inspector", "bench"))),
                              ("stackfolder", (("Stacker", "Stacker", "folder"),)),
                              ("stackplain", (("Stacker", "Stacker", "plain"),)),
                              ("stackdark", (("Stacker", "Stacker", "dark"), ("Inspector", "Inspector", "bench")))):
            cur.execute("DELETE FROM CONFIGURATIONS WHERE CONFIGNAME=?", (conf,))
            cur.execute("DELETE FROM INDICONFIGURATIONS WHERE CONFIGNAME=?", (conf,))
            for label, moduletype, prof in modules:
                cur.execute("INSERT INTO CONFIGURATIONS VALUES (?, ?, ?, ?)", (conf, label, moduletype, prof))
            for driver in (MOUNT, CAMERA):
                cur.execute("INSERT INTO INDICONFIGURATIONS VALUES (?, ?)", (conf, driver))
        db.commit()
        say("OST's database seeded by ostserver: %d profiles, %d catalogue entries; configurations "
            "bench (Navigator, Inspector), blobs (Inspector), clients (Monitor, Inspector on noindi), navfail "
            "(Navigator on nofl), allsky (Allsky), logs (Navigator, Navigator2, Inspector), traffic "
            "(Navigator, Inspector on blobs), stacker (Stacker, Inspector), stackfolder (Stacker on folder), stackplain "
            "(Stacker on plain) and stackdark (Stacker on dark, Inspector), each with %s and %s" % (
                cur.execute("SELECT COUNT(*) FROM PROFILES").fetchone()[0],
                cur.execute("SELECT COUNT(*) FROM CATALOGS").fetchone()[0], MOUNT, CAMERA))
        db.close()

    # -- 2. the nominal run ----------------------------------------------------------------

    def start_bench(self, label):
        """ostserver on `bench`, until the nominal state; returns a connected client."""
        self.start_ostserver("bench", label)
        ost = self.connect(60)
        if ost is None or not self.wait_ready(ost):
            self.show_log(label)
            raise RuntimeError(f"OST on `bench` did not reach its nominal state ({label}): "
                               + ("no client" if ost is None else self.nominal_missing(ost)))
        return ost

    def client(self, *args):
        command = [sys.executable, os.path.join(self.bench, "ost_client.py"), "--port", str(OST_PORT), *args]
        say("$ " + " ".join(command[1:]))
        result = subprocess.run(command, capture_output=True, text=True, timeout=600)
        for line in (result.stdout + result.stderr).splitlines():
            print(f"    {line}", flush=True)
        return result.returncode

    def nominal(self):
        say("== the nominal run")
        self.fresh_run("nominal")
        self.teardown()
        start = self.clock()
        ost = self.start_bench("nominal")
        alive = sorted(processes())
        by = self.indi_connections_by_process()
        say(f"nominal state after {self.clock() - start:.1f} s: processes {alive}; the connections to "
            f"indiserver of OST's processes {by}")
        # The lists of devices a page reads (the lot L10 must not change them).
        ost.dump(10.0)
        lists = self.device_lists(ost.lovs, ost.modules or [])
        say(f"nominal: the lists of devices in the dump {lists}")
        # What OST's processes load that they need not (the lot L11): the watched libraries each maps.
        libraries = {}
        for name, pids in sorted(processes().items()):
            if name in ost_processes([name]) and len(pids) == 1:
                mapped = {os.path.basename(p) for p in self.libraries(pids[0])}
                libraries[name] = [w for w in WATCHED_LIBRARIES if any(m.startswith(w + ".so") for m in mapped)]
        say(f"nominal: the watched libraries each of OST's processes maps {libraries}")
        # What indiserver, which ostserver started, holds of ostserver's (the lot L4, L4.1, O-043): its descriptors
        # above 2 that ostserver holds too, the FIFO they both open apart.
        now = processes()
        indi, ost_ = now.get("indiserver", []), now.get("ostserver", [])
        held = inherited(indi[0], ost_[0], ignore=(FIFO,)) if len(indi) == 1 and len(ost_) == 1 else None
        say(f"nominal: indiserver's descriptors above 2 that ostserver holds too {held}; indiserver's "
            f"{descriptors(indi[0]) if len(indi) == 1 else None}")
        self.observed["nominal"] = {"processes": alive, "indi_connections": by, "device_lists": lists,
                                    "libraries": libraries, "indiserver_inherited": held}
        # The bench's client is kept open while the client runs: its leaving, read by a slow ostserver after the
        # client's coming, would drop the client's grant and its goto be refused (connect_kept()).
        code = self.client("--expect-modules", "Navigator,Inspector", "--navigator", "Navigator", "--goto",
                           "--shoot", "Inspector", "--webroot", os.path.join(self.run_dir, "media"))
        self.observed["nominal_client_exit"] = code
        say(f"the client: exit {code} (0 expected)")
        # The client must bite: a module it expects that the configuration does not load.
        code = self.client("--expect-modules", "Navigator,Inspector,Focus")
        self.observed["client_must_fail_exit"] = code
        say(f"the client expecting Focus, absent from `bench`: exit {code} (1 expected)")
        ost.close()
        self.teardown()

    # -- 3. the drops ----------------------------------------------------------------------

    def health(self, label):
        """What has come back: whether the protocol answers a new client now, ostserver's
        connections to indiserver, the devices' connections (passive), then a goto and a shot (by
        use), each its own value. Returns (result, the client or None), the client kept by the caller
        until its pass ends: its leaving would drop the grant of any other client of the bench
        (connect_kept()). Each attente is an event's, bounded by `drops_wait_s` and journaled
        (timed()): the client's dump, the goto's end (the mount stopped at its target,
        ost_client.goto()) and the end of what follows it, the shot's image and its end."""
        result = {}
        limit = self.expect["drops_wait_s"]
        ost = self.timed("drops", f"a client's dump ({label})", limit, lambda: self.connect_kept(limit))
        result["protocol"] = ost is not None
        result["modules"] = sorted(ost.modules) if ost is not None else None
        # A module in the dump can be anything's report: its worker is read in the processes.
        result["workers"] = sorted(n for n in processes() if n.startswith("worker:"))
        result["ost_indi_connections"] = self.ost_indi_connections()
        result["mount_connected"] = device_connected(MOUNT)
        result["camera_connected"] = device_connected(CAMERA)
        say(f"{label}: the protocol answers {result['protocol']}, modules {result['modules']}, "
            f"workers {result['workers']}; OST's "
            f"connections to indiserver {self.indi_connections_by_process()} "
            f"({result['ost_indi_connections']}); {MOUNT} connected {result['mount_connected']}, "
            f"{CAMERA} connected {result['camera_connected']}")
        result["goto"] = result["shot"] = False
        if ost is None:
            pid = self.ost_pid()
            say(f"{label}: ostserver (pid {pid}) does not answer; its threads (name:state:wchan): "
                f"{' '.join(threads_state(pid)) if pid else 'no process'}")
            return result, None
        try:
            reached, start, end, target = ost.goto("Navigator", limit)
            self.timed("drops", f"the navigator's goto over ({label})", limit,
                       lambda: ost.wait_idle("Navigator", "gototarget", limit))
            result["goto"] = bool(reached)
            far = f", {ost_client.separation(*end, *target):.2f} deg from it" if end and target else ""
            say(f"{label}: the goto brought the mount to its target: {result['goto']} (from {start} to {end}, "
                f"target {target}{far})")
        except (OSError, ConnectionError, TypeError) as e:
            say(f"{label}: the goto: {e!r}")
        try:
            shot = {}
            self.timed("drops", f"the shot's image ({label})", limit,
                       lambda: shot.setdefault("r", ost.shoot("Inspector", limit, os.path.join(self.run_dir, "media")))[0])
            url, why = shot["r"]
            self.timed("drops", f"the shot over ({label})", limit, lambda: ost.wait_idle("Inspector", "shoot", limit))
            result["shot"] = url is not None
            say(f"{label}: the inspector's shot published its image: {result['shot']}" + (f" ({why})" if why else ""))
        except (OSError, ConnectionError) as e:
            say(f"{label}: the shot: {e!r}")
        return result, ost

    def remedy(self, steps, label, held=None):
        """A remedy by hand: each step what OST's front sends (its INDI panel), or `restart-unit`,
        what `systemctl restart` of OST's unit does (every process of the unit killed, ostserver
        started again). Every step on one client, kept (connect_kept(); appended to `held`, closed by
        the caller when its pass ends: a client that leaves drops the grant of the others), each step sent
        once the previous one has taken effect, the event bounded by `drops_wait_s` and journaled:
        `YA`, indiserver listening and one of OST's processes connected to it; `MK`, the module out of a fresh dump and its worker gone; `ML`, the
        module in a fresh dump and its worker started; `restart-unit`, the nominal state (wait_ready()).
        After `YK` nothing: what it brings back is what health() reads, once the caller has waited for
        it. Returns the client, or None."""
        limit = self.expect["drops_wait_s"]
        held = [] if held is None else held
        ost = None
        for step in steps:
            say(f"remedy: {step}")
            if step == "restart-unit":
                self.teardown()
                self.start_ostserver("bench", label)
                ost = self.timed("drops", f"a client's dump ({label})", limit, lambda: self.connect_kept(limit))
                if ost is not None:
                    held.append(ost)
                    self.timed("drops", f"the nominal state ({label})", limit, lambda: self.wait_ready(ost, limit))
                continue
            if ost is None:
                ost = self.timed("drops", f"a client's dump ({label})", limit, lambda: self.connect_kept(limit))
                if ost is None:
                    say("remedy: the protocol does not answer, step not sent")
                    continue
                held.append(ost)
            event, _, arg = step.partition(" ")
            data = {}
            if event == "ML":  # ML <library> <label> <profile>, as the front loads a module
                lib, label_, profile = arg.split()
                data = {"lib": lib, "label": label_, "profile": profile}
            elif event in ("YK", "CL", "MK"):
                data = {"name": arg}
            elif event in ("YL", "YS", "YR", "YC", "YD"):
                data = {"driver": arg}
            ost.send({event: data})
            if event == "YA":
                self.timed("drops", f"indiserver listening, OST connected to it ({label})", limit,
                           lambda: self.poll(lambda: "indiserver" in processes() and self.indi_listening()
                                             and self.ost_indi_connections() >= 1, limit))
            elif event == "MK":
                self.timed("drops", f"{arg} unloaded ({label})", limit, lambda: self.wait_dump(
                    ost, lambda: ost.modules is not None and arg not in ost.modules
                    and not processes().get(f"worker:{arg}"), limit))
            elif event == "ML":
                self.timed("drops", f"{data['label']} loaded ({label})", limit, lambda: self.wait_dump(
                    ost, lambda: data["label"] in (ost.modules or []) and processes().get(f"worker:{data['label']}"),
                    limit))
            elif event != "YK":  # no part sends another step: its effect has no event read here
                ost.pump(2.0)
        return ost

    @staticmethod
    def indi_listening():
        """Whether indiserver accepts a connection on its port (the connection closed at once)."""
        try:
            socket.create_connection(("127.0.0.1", INDI_PORT), timeout=1.0).close()
            return True
        except OSError:
            return False

    def drop(self, target):
        expect = self.expect["drops"][target]
        victim = expect.get("victim") or (MOUNT_DRIVER if target == "driver" else target)
        say(f"== drop: kill -9 {target} ({victim})")
        self.fresh_run(f"drop-{target}")
        self.teardown()
        ost = self.start_bench(f"drop-{target}")
        # A module's worker: a client stays connected over the kill, to see what OST tells its
        # clients of the module's loss. Every client of the pass is kept until its end (`held`): one that
        # leaves drops the grant of the others (connect_kept()), and the goto of health() would be refused.
        watcher = ost if victim.startswith("worker:") else None
        held = [ost]
        limit = self.expect["drops_wait_s"]
        # Out of OST's start: 500 ms after it connects, each INDI module (OST's GlobalDatastore
        # last, 2.5 s after the start) asks every device it knows to connect. A kill in that window
        # races those requests (runs 3249 and 3250 disagreed so); the bench kills after it. A window
        # after the nominal state, on OST's own timers: fixed.
        ost.pump(self.expect["settle_before_kill_s"])
        before = processes()
        pids = before.get(victim, [])
        if len(pids) != 1:
            raise RuntimeError(f"{victim}: {len(pids)} processes before the kill ({before})")
        killed_at = self.clock()
        os.kill(pids[0], signal.SIGKILL)
        # The mount's driver: started again by the bench, as indiserver did before 4bc7849c (restart_driver()).
        if victim == MOUNT_DRIVER:
            self.restart_driver(victim, pids)
        seen = len(watcher.events) if watcher is not None else 0
        lost = []

        def effects():
            """The kill's effects as they are now: (survivors, new processes, the removals (dm) the client
            connected over it was told, whether ostserver logged the worker's crash). A survivor is a process
            alive before the kill and still alive (the same pid); a new process is one that did not exist
            before (started again by someone)."""
            alive = processes()
            survivors = sorted(n for n in before if set(alive.get(n, [])) & set(before[n]))
            new = sorted(n for n in alive if set(alive[n]) - set(before.get(n, [])))
            if watcher is None:
                return survivors, new, None, None
            # OST names the event "dm-delete/remove module" (EvToString, libs/model/element/common.h).
            removed = sorted({m for event, modules in watcher.events[seen:] if event.split("-", 1)[0] == "dm"
                              for m in modules})
            return survivors, new, removed, self.logged(f"drop-{target}", "[CRITICAL]", "crashed (isolated worker process")

        want = (expect.get("survivors"), expect.get("new_processes"), expect.get("removed_broadcast"),
                expect.get("crash_logged"))

        def settled():
            """The kill's effects once they are those expectations.json says (the dead gone, the restarted
            started, the client told), read again after `drops_wait_s` when they never are: what a fixed 2 s
            read before, on a calm runner."""
            if watcher is not None and not lost:
                try:
                    watcher.pump(0.2)
                except (OSError, ConnectionError) as e:
                    say(f"the client connected over the kill: {e!r}")
                    lost.append(e)
            else:
                time.sleep(0.1)
            return effects() == want
        self.timed("drops", f"the kill's effects ({target})", limit, lambda: self.poll(settled, limit, 0))
        survivors, new, removed, crash_logged = effects()
        if watcher is not None:
            say(f"the client connected over the kill was told the removal (dm) of: {removed or 'nothing'}")
        say(f"{target} killed (pid {pids[0]}); {self.clock() - killed_at:.1f} s later, survivors {survivors}, "
            f"new processes {new}")
        # The supervisor: systemd's unit of OST watches ostserver alone (Restart=on-failure); it
        # starts it again when it is dead, and does nothing else.
        supervisor = []
        if "ostserver" not in processes():
            self.start_ostserver("bench", f"drop-{target}-restarted")
            supervisor.append("ostserver")
        say(f"the supervisor started again: {supervisor or 'nothing'}")
        delay, ost = self.protocol_delay(killed_at)
        say(f"the protocol answers a new client {delay} s after the kill")
        if ost is not None:
            held.append(ost)
        observed = {"survivors": survivors, "new_processes": new, "supervisor_restarted": supervisor}
        if removed is not None:
            observed["removed_broadcast"] = removed
            observed["crash_logged"] = crash_logged
            say(f"ostserver logged the crash of the worker at the critical level: {observed['crash_logged']}")

        def back(after, label):
            """Before health(): what comes back, once it has. When expectations.json says everything comes
            back (the nominal state's connections, both devices), the nominal state awaited on a kept client,
            bounded by `drops_wait_s`; when it says something does not, the window `window_s`, fixed: what
            OST does not bring back by itself within it is what is measured."""
            nominal = (after.get("ost_indi_connections") == self.expect["indi_modules"] + self.expect["controller_indi_clients"]
                       and after.get("mount_connected") and after.get("camera_connected"))
            if not nominal:
                time.sleep(self.expect["window_s"])
                return
            client = self.timed("drops", f"a client's dump ({label})", limit, lambda: self.connect_kept(limit))
            if client is not None:
                held.append(client)
                self.timed("drops", f"the nominal state ({label})", limit, lambda: self.wait_ready(client, limit))

        back(expect["after"], "alone")
        observed["after"], ost = self.health("alone")
        held.append(ost)
        observed["remedies"] = []
        for i, remedy in enumerate(expect.get("remedies", []), 1):
            self.remedy(remedy["steps"], f"drop-{target}-remedy-{i}", held)
            label = f"after the remedy {' + '.join(remedy['steps'])}"
            back(remedy["after"], label)
            result, ost = self.health(label)
            held.append(ost)
            observed["remedies"].append({"steps": remedy["steps"], "after": result})
        # The processes of each driver of `bench` once everything is back (the lot L4, L4.4, O-087): an ostserver
        # started again on the orphaned indiserver starts the configuration's drivers once more.
        if "drivers" in expect:
            alive = processes()
            observed["drivers"] = {d: len(alive.get(d, [])) for d in sorted(expect["drivers"])}
            say(f"the processes of each driver of `bench` at the end of the pass: {observed['drivers']}")
        for client in held:
            if client is not None:
                client.close()
        say(f"at the end of the pass, alive: {sorted(processes())}")
        self.show_logs(12)
        self.show_waits("drops")
        self.observed.setdefault("drops", {})[target] = dict(observed, protocol_delay_s=delay)
        self.compare(f"drop {target}", expect, observed, delay)
        self.teardown()

    @staticmethod
    def restart_driver(driver, killed, seconds=30):
        """A driver the bench killed started again as OST starts its drivers: the line `start <driver>` written into
        indiserver's FIFO. indiserver no longer starts a driver that dies, since OST starts it with `-r 0` (4bc7849c,
        « Disable indiserver's own driver auto-restart »): this start takes the place of the restart indiserver made
        before, in the drop of the mount's driver, in the part `position` and in `plandelays`. None of OST's processes is started: the
        bench's supervisor, which starts ostserver alone, stays out of it. Written once every process killed is reaped,
        not only dead: a process closes its files before its parent can reap it, so indiserver has by then read the end
        of the dead driver's output and told its clients the device is gone (its delProperty). Written before, it could
        run two drivers of the same device side by side (indiserver does not refuse a second start), and the dead one's
        delProperty reach the clients after the new one's definitions."""
        deadline = time.monotonic() + seconds
        while any(os.path.exists(f"/proc/{pid}") for pid in killed):
            if time.monotonic() > deadline:
                raise RuntimeError(f"{driver} ({killed}) not reaped {seconds} s after its kill")
            time.sleep(0.1)
        time.sleep(0.5)
        fd = os.open(FIFO, os.O_WRONLY | os.O_NONBLOCK)
        try:
            os.write(fd, f"start {driver}\n".encode())
        finally:
            os.close(fd)
        say(f"{driver} ({killed}) reaped; the bench started it again through indiserver's FIFO (start {driver})")

    def logged(self, label, *texts):
        """Whether ostserver's log of the pass has a line with each of `texts`."""
        try:
            with open(os.path.join(self.run_dir, f"ostserver-{label}.log"), errors="replace") as f:
                return any(all(text in line for text in texts) for line in f)
        except OSError:
            return False

    def compare(self, label, expect, observed, delay):
        for key in ("survivors", "new_processes", "supervisor_restarted", "removed_broadcast", "crash_logged",
                    "after", "drivers"):
            if expect.get(key) != observed.get(key):
                self.failures.append(f"{label}: {key} is {observed.get(key)}, expectations.json says {expect.get(key)}")
        want = [r["after"] for r in expect.get("remedies", [])]
        got = [r["after"] for r in observed["remedies"]]
        if want != got:
            self.failures.append(f"{label}: after the remedies {got}, expectations.json says {want}")
        bound = expect["protocol_within_s"]
        if delay is None or delay > bound:
            self.failures.append(f"{label}: the protocol answered after {delay} s, expectations.json says within {bound} s")

    # -- 4. the images per module ----------------------------------------------------------

    def blobs(self):
        cfg = self.expect["blobs"]
        say("== the images per module")
        self.fresh_run("blobs")
        self.teardown()
        # OST's GlobalDatastore is an INDI client too, on its one profile, `default`: in this run's
        # copy of the database, it goes through its proxy as well.
        db = sqlite3.connect(os.path.join(self.run_dir, "ost.db"))
        row = db.execute("SELECT ALLVALUES FROM PROFILES WHERE MODULETYPE='GlobalDatastore' AND "
                         "PROFILENAME='default'").fetchone()
        values = json.loads(row[0])
        values["p"]["server"]["e"]["port"]["value"] = cfg["ports"]["GlobalDatastore"]
        values["p"]["server"]["e"]["host"]["value"] = "127.0.0.1"
        db.execute("UPDATE PROFILES SET ALLVALUES=? WHERE MODULETYPE='GlobalDatastore' AND PROFILENAME='default'",
                   (json.dumps(values, separators=(",", ":")),))
        db.commit()
        db.close()
        proxies = {m: Proxy(port, m, self.clock) for m, port in cfg["ports"].items()}
        steps = cfg["steps"]
        phases = []

        def mark(phase):
            phases.append((phase, round(self.clock(), 1) + 0.05))

        def quiet(seconds=3.0, limit=60.0):
            """Until no image has gone to any module for `seconds`."""
            deadline = time.monotonic() + limit
            last = None
            stable_since = time.monotonic()
            while time.monotonic() < deadline:
                now = tuple(p.snapshot()["blobs"] for p in proxies.values())
                if now != last:
                    last, stable_since = now, time.monotonic()
                elif time.monotonic() - stable_since >= seconds:
                    return True
                time.sleep(0.2)
            return False

        mark("start")
        self.start_ostserver("blobs", "blobs")
        ost = self.connect(60)
        if ost is None:
            self.show_log("blobs")
            raise RuntimeError("OST on `blobs` does not answer")
        loaded = []
        report = []
        def measure(k, when):
            """One capture, the first module's single shot: what each client received of it."""
            before = {m: p.snapshot() for m, p in proxies.items()}
            url, why = ost.shoot(steps[0]["module"], 60)
            if url is None:
                self.failures.append(f"images: the shot measured {when}: {why}")
            quiet()
            after = {m: p.snapshot() for m, p in proxies.items()}
            mark(f"capture measured {when}")
            row = {m: {"blobs": after[m]["blobs"] - before[m]["blobs"],
                       "bytes": after[m]["blob_bytes"] - before[m]["blob_bytes"],
                       "sizes": after[m]["sizes"][len(before[m]["sizes"]):]} for m in proxies}
            clients = self.indiserver_clients()
            receivers = sorted(m for m in row if row[m]["blobs"] > 0)
            report.append({"when": when, "modules": list(loaded), "per_module": row,
                           "indiserver_clients": clients, "receivers": receivers})
            say(f"{when} ({k} module(s) loaded: {', '.join(loaded)}): one capture went to "
                f"{len(receivers)} of indiserver's clients ({', '.join(receivers) or 'none'}); indiserver "
                f"had {clients} client connection(s), {sum(p.open for p in proxies.values())} of them "
                f"through the bench's proxies")
            for m in proxies:
                say(f"    {m}: {row[m]['blobs']} image(s), {row[m]['bytes']} bytes "
                    f"(declared sizes {row[m]['sizes']})")

        for k, step in enumerate(steps, 1):
            module = step["module"]
            if module not in (ost.modules or []):
                self.control(ost, "ML", {"lib": module.lower(), "label": module, "profile": "blobs"})
            loaded.append(module)
            if not ost.pump(30, lambda: proxies[module].open > 0):
                self.failures.append(f"images: {module} never connected to indiserver")
            ost.pump(3.0)
            quiet()
            mark(f"{module} loaded")
            if k > 1:  # the first module's own shot is the measure: it has no `loaded only` state
                measure(k, f"after loading {module}, before it used the camera")
            # The module uses the camera, its own way.
            used_from = proxies[module].snapshot()["blobs"]
            for prop, elt, value in step.get("set", []):
                ost.set_value(module, prop, elt, value)
            ost.pump(1.0)
            use = step["use"]
            ost.set_value(module, "actions", use, True)
            got = ost.pump(90, lambda: proxies[module].snapshot()["blobs"] > used_from)
            if step.get("stop"):
                ost.set_value(module, "actions", step["stop"], True)
            if step.get("wait_idle"):
                ost.wait_idle(module, step["wait_idle"], 90)
            quiet()
            if not got:
                self.failures.append(f"images: {module}'s {use} brought it no image")
            mark(f"{module} used the camera ({use})")
            measure(k, f"after {module} used the camera")
        ost.close()
        self.teardown()

        # What turned each module's reception on: each enableBLOB it sent, and the phase it was sent
        # in — the phase is named by the mark that ends it.
        say("what turned the images on, per module (each enableBLOB it sent, and during what):")
        enables = {}
        for m, p in proxies.items():
            for when, attributes, mode in p.snapshot()["enables"]:
                phase = next((name for name, at in phases if at >= when), "after the last mark")
                enables.setdefault(m, []).append({"at_s": when, "attributes": attributes, "mode": mode,
                                                  "phase": phase})
                say(f"    {m}: <enableBLOB {attributes}>{mode}</enableBLOB> at {when} s, phase: {phase}")
        self.observed["blobs"] = {"steps": report, "enables": enables}
        receivers = {step["when"]: step["receivers"] for step in report}
        if receivers != cfg["receivers"]:
            self.failures.append(f"images: the clients that received each measured capture were {receivers}, "
                                 f"expectations.json says {cfg['receivers']}")

    # -- 5. the INDI clients OST opens by itself --------------------------------------------

    def clients(self):
        """OST on `clients`: the monitor, which has no device, and the inspector on `noindi`, whose
        startup.indiatstart is false; once both are loaded, left alone for `wait_s` (the modules'
        timer reconnects every 2 s, OST's GlobalDatastore connects 2.5 s after the start); then the
        connections to indiserver of each of OST's processes."""
        cfg = self.expect["clients"]
        say("== the INDI clients OST opens by itself")
        self.fresh_run("clients")
        self.teardown()
        self.start_ostserver("clients", "clients")
        ost = self.connect(60)
        if ost is None:
            self.show_log("clients")
            raise RuntimeError("OST on `clients` does not answer")
        deadline = time.monotonic() + 30
        while set(cfg["modules"]) - set(ost.modules or []) and time.monotonic() < deadline:
            time.sleep(1)
            ost.dump(2.0)
        modules = sorted(ost.modules or [])
        ost.close()
        time.sleep(cfg["wait_s"])
        by = self.indi_connections_by_process()
        say(f"OST on `clients`, modules {modules}, {cfg['wait_s']} s later: processes {sorted(processes())}; "
            f"the connections to indiserver of OST's processes {by}")
        self.observed["clients"] = {"modules": modules, "indi_connections": by}
        for key, got in (("modules", modules), ("indi_connections", by)):
            if got != cfg[key]:
                self.failures.append(f"clients: {key} is {got}, expectations.json says {cfg[key]}")
        self.teardown()

    def indiserver_clients(self):
        """indiserver's clients: the established connections on its port."""
        return established(local_port=INDI_PORT)

    # -- 6. a configuration saved, then loaded again (CS) -----------------------------------

    def dumped(self, ost, module, prop, elt, seconds=10.0, fresh=True):
        """An element's value in a fresh dump (its answer awaited `seconds`; `fresh` False: the last dump
        `ost` received), None when the dump has no such module or element."""
        if fresh and ost.dump(seconds) is None:
            return None
        body = ost.last_dump.get("m", {}).get(module) if isinstance(ost.last_dump, dict) else None
        try:
            value = body["p"][prop]["e"][elt]
        except (KeyError, TypeError):
            return None
        return value.get("value") if isinstance(value, dict) else value

    def wait_dump(self, ost, until, seconds):
        """A fresh dump every second until `until()` holds, up to `seconds`; returns until()."""
        deadline = time.monotonic() + seconds
        while time.monotonic() < deadline:
            if ost.dump(5.0) is not None and until():
                return True
            ost.pump(1.0)
        return until()

    def conf(self):
        """OST on `bench`; the inspector given the profile `other` (PL); the configuration saved under
        a new name (CS), its rows read in the database; then ostserver started again on it: its
        modules, and the inspector's exposure, `other`'s."""
        cfg = self.expect["conf"]
        say("== a configuration saved (CS), then loaded again")
        self.fresh_run("conf")
        self.teardown()
        ost = self.start_bench("conf")
        other = cfg["other_exposure"]
        ost.send({"PL": {"m": {"Inspector": {"profile": "other"}}}})
        loaded = self.wait_dump(ost, lambda: self.dumped(ost, "Inspector", "parms", "exposure") == other, 20)
        say(f"PL of the inspector's profile `other`: its exposure is {other} in the dump: {loaded}")
        ost.send({"CS": {"name": cfg["saved"]}})

        def saved():
            """The saved configuration's rows in the base (label, class, profile)."""
            db = sqlite3.connect(os.path.join(self.run_dir, "ost.db"), timeout=5.0)
            try:
                return [list(r) for r in db.execute(
                    "SELECT MODULELABEL, MODULETYPE, PROFILENAME FROM CONFIGURATIONS WHERE CONFIGNAME=? "
                    "ORDER BY MODULELABEL", (cfg["saved"],))]
            except sqlite3.OperationalError:
                return []
            finally:
                db.close()
        # Read once the CS has written its rows (as many as the modules it saves), or after the bound.
        self.timed("conf", "the CS's rows", cfg["wait_s"],
                   lambda: ost.pump(cfg["wait_s"], lambda: len(saved()) >= len(cfg["rows"])))
        ost.pump(0.5)
        ost.close()
        rows = saved()
        say(f"CS {cfg['saved']}: its rows in CONFIGURATIONS (label, class, profile) {rows}")
        self.teardown()
        self.start_ostserver(cfg["saved"], "conf-reload")
        ost = self.connect(60)
        modules, exposure = None, None
        if ost is None:
            self.show_log("conf-reload")
        else:
            want = set(cfg["reload_modules"])
            self.wait_dump(ost, lambda: want <= set(ost.modules or []), 30)
            modules = sorted(ost.modules or [])
            if "Inspector" in modules:
                self.wait_dump(ost, lambda: self.dumped(ost, "Inspector", "parms", "exposure") == other, 15)
                exposure = self.dumped(ost, "Inspector", "parms", "exposure")
            ost.close()
        say(f"ostserver started again on {cfg['saved']}: modules {modules}, the inspector's exposure {exposure}")
        observed = {"pl_applied": loaded, "rows": rows, "reload_modules": modules,
                    "reload_inspector_exposure": exposure}
        self.observed["conf"] = observed
        for key in ("pl_applied", "rows", "reload_modules", "reload_inspector_exposure"):
            if observed[key] != cfg[key]:
                self.failures.append(f"conf: {key} is {observed[key]}, expectations.json says {cfg[key]}")
        self.teardown()

    # -- 7. the navigator whose capture cannot start -----------------------------------------

    def navfail(self):
        """OST on `navfail`: the navigator on a profile without a focal length; a goto. After the slew,
        the navigator's capture cannot start (it cannot give the camera its focal length): what
        becomes of the navigator's worker and of its goto."""
        cfg = self.expect["navfail"]
        say("== the navigator's capture that cannot start")
        # The failure as OST logs it: since 18950bcd (OST's #287, which retired the patch L1.1), the navigator ends
        # its goto in error, the reason in its line, a capture without its optics or one the camera refuses.
        failed = lambda: any(self.logged("navfail", line) for line in (
            "Invalid optic focal length/diameter - capture aborted", "Capture request failed - centering aborted"))
        self.fresh_run("navfail")
        self.teardown()
        self.start_ostserver("navfail", "navfail")
        ost = self.connect(60)
        if ost is None or not self.wait_dump(ost, lambda: ost.mount_position("Navigator") is not None, 90):
            self.show_log("navfail")
            raise RuntimeError("the navigator on `navfail` never saw the mount")
        time.sleep(self.expect["settle_before_kill_s"])
        before = processes().get("worker:Navigator", [])
        reached, start, end, _ = ost.goto("Navigator", 60)
        slewed = bool(start and end and ost_client.separation(*start, *end) > 1.0)
        # Read once the capture after the slew has ended, failed (its line) or crashed, and the goto is over
        # (gototarget false, or the navigator gone), each bounded by `wait_s`.
        self.timed("navfail", "the capture's end", cfg["wait_s"], lambda: ost.pump(cfg["wait_s"], lambda: (
            failed() or self.logged("navfail", "crashed (isolated worker process"))))
        self.timed("navfail", "the goto over", cfg["wait_s"], lambda: self.wait_dump(
            ost, lambda: "Navigator" not in (ost.modules or [])
            or self.dumped(ost, "Navigator", "actions", "gototarget", fresh=False) is False, cfg["wait_s"]))
        alive = processes().get("worker:Navigator", [])
        gototarget = self.dumped(ost, "Navigator", "actions", "gototarget")
        modules = sorted(ost.modules or [])
        ost.close()
        observed = {"slewed": slewed, "worker_same_pid": bool(before) and before == alive, "modules": modules,
                    "gototarget": gototarget, "capture_failed_logged": failed(),
                    "crash_logged": self.logged("navfail", "crashed (isolated worker process")}
        say(f"the goto without a focal length: the mount slewed {slewed} (from {start} to {end}); "
            f"worker:Navigator before {before}, after {alive}; modules {modules}; gototarget {gototarget}; "
            f"logged: the capture's failure {observed['capture_failed_logged']}, a crash {observed['crash_logged']}")
        self.show_logs(8)
        self.observed["navfail"] = observed
        for key, want in cfg.items():
            if key != "wait_s" and observed.get(key) != want:
                self.failures.append(f"navfail: {key} is {observed.get(key)}, expectations.json says {want}")
        self.teardown()

    # -- 8. allsky's exposure and delay ---------------------------------------------------------

    def allsky(self):
        """OST on `allsky`: the allsky module's parms.exposure, then parms.delay, set by SV as the
        front sends them, each read back in a fresh dump. Both are set by Basemodule already (the
        property updates itself); what the module adds is its rule between them, on the value it
        reads: an exposure longer than the delay lengthens the delay, a delay shorter than the
        exposure shortens the exposure (95 % of the delay)."""
        cfg = self.expect["allsky"]
        say("== allsky's exposure and delay, set from the protocol")
        self.fresh_run("allsky")
        self.teardown()
        self.start_ostserver("allsky", "allsky")
        ost = self.connect(60)
        if ost is None or not self.wait_dump(ost, lambda: "Allsky" in (ost.modules or []), 30):
            self.show_log("allsky")
            raise RuntimeError("the allsky module is not in the dump")
        read = lambda: {e: self.dumped(ost, "Allsky", "parms", e) for e in ("exposure", "delay")}  # noqa: E731
        before = read()
        after = []
        for elt, value in cfg["set"]:
            ost.set_value("Allsky", "parms", elt, value)
            # Read once the module has taken the value sent, or after the bound.
            self.timed("allsky", f"parms.{elt} set", cfg["wait_s"], lambda: self.wait_dump(
                ost, lambda: self.dumped(ost, "Allsky", "parms", elt, fresh=False) == value, cfg["wait_s"]))
            ost.pump(0.5)
            after.append(read())
            say(f"allsky: parms.{elt} set to {value}: the dump has {after[-1]}")
        ost.close()
        self.observed["allsky"] = {"before": before, "after": after}
        say(f"allsky: before {before}")
        if after != cfg["after"]:
            self.failures.append(f"allsky: after each SV {after}, expectations.json says {cfg['after']}")
        self.teardown()

    # -- 9. the logs of fixed names ----------------------------------------------------------------

    def logs(self):
        """OST on `logs`: two navigators and the inspector. A file left at the path the shared solver
        once logged to, then the inspector's shot (its star extraction): is the file still there? Then
        a goto of each navigator, each followed by its capture and its plate solving: the solver logs
        in OST's webroot."""
        cfg = self.expect["logs"]
        say("== the logs of fixed names")
        self.fresh_run("logs")
        self.teardown()
        created = [d for d in (os.path.dirname(FIXED_SOLVER_LOG), "/home/gilles/projets", "/home/gilles")
                   if not os.path.exists(d)]
        os.makedirs(os.path.dirname(FIXED_SOLVER_LOG), exist_ok=True)
        with open(FIXED_SOLVER_LOG, "w") as f:
            f.write("ost-bench: a file left here\n")
        try:
            self.start_ostserver("logs", "logs")
            ost = self.connect(60)
            navigators = ("Navigator", "Navigator2")
            if ost is None or not self.wait_dump(
                    ost, lambda: all(ost.mount_position(n) is not None for n in navigators), 90):
                self.show_log("logs")
                raise RuntimeError("the navigators on `logs` never saw the mount")
            time.sleep(self.expect["settle_before_kill_s"])
            url, why = ost.shoot("Inspector", 60)
            ost.wait_idle("Inspector", "shoot", 30)
            ost.pump(3.0)
            kept = os.path.exists(FIXED_SOLVER_LOG)
            say(f"the inspector's shot: {url or why}; {FIXED_SOLVER_LOG} still there: {kept}")
            media = os.path.join(self.run_dir, "media")
            for navigator in navigators:
                reached, _, _, _ = ost.goto(navigator, 60)
                ost.wait_idle(navigator, "gototarget", 60)
                say(f"{navigator}'s goto: reached {reached}; the solver logs in the webroot now: "
                    f"{sorted(n for n in os.listdir(media) if 'solver' in n)}")
            ost.close()
            solver_logs = sorted(n for n in os.listdir(media) if n.endswith("solver.log"))
            for name in solver_logs:
                say(f"    {name}: {os.path.getsize(os.path.join(media, name))} bytes")
        finally:
            self.teardown()
            try:
                os.unlink(FIXED_SOLVER_LOG)
            except FileNotFoundError:
                pass
            for d in created:
                try:
                    os.rmdir(d)
                except OSError:
                    pass
        observed = {"fixed_solver_log_kept": kept, "navigator_solver_logs": solver_logs}
        self.observed["logs"] = observed
        for key in observed:
            if observed[key] != cfg[key]:
                self.failures.append(f"logs: {key} is {observed[key]}, expectations.json says {cfg[key]}")

    # -- 10. the stacker, on the camera's images, in its worker --------------------------------------

    @staticmethod
    def fits_header(path):
        """The keywords of a FITS file's primary header that say what it holds, or None when the file
        is no FITS."""
        try:
            with open(path, "rb") as f:
                head = f.read(2880 * 4)
        except OSError:
            return None
        if not head.startswith(b"SIMPLE  ="):
            return None
        cards = {}
        for at in range(0, len(head) - 79, 80):
            card = head[at:at + 80].decode("ascii", errors="replace")
            key = card[:8].strip()
            if key == "END":
                break
            if card[8:10] == "= ":
                cards[key] = card[10:].split("/")[0].strip()
        return {key: cards.get(key) for key in ("SIMPLE", "BITPIX", "NAXIS", "NAXIS1", "NAXIS2")}

    def log_lines(self, label, text):
        """The lines of ostserver's log of the pass that have `text`."""
        try:
            with open(os.path.join(self.run_dir, f"ostserver-{label}.log"), errors="replace") as f:
                return [line.rstrip() for line in f if text in line]
        except OSError:
            return []

    def stacker_camera(self):
        """OST on `stacker`: the stacker (in the base since 9d195676), in a worker of its own, on its profile `bench` — its
        input the camera's images, not a folder —, and the inspector. Play, then the inspector's
        shots: the stacker takes the images of a capture it did not ask for, as a declared
        subscriber. What it received, stacked and rejected, and the FITS it wrote. A frame received
        and not stacked is rejected, whatever its line says (STACKER_REJECTIONS, shown)."""
        cfg = self.expect["stacker"]
        say("== the stacker, on the camera's images, in its worker")
        self.fresh_run("stacker")
        self.teardown()
        self.start_ostserver("stacker", "stacker")
        ost = self.connect(60)
        want = {"Stacker", "Inspector"}
        if ost is None or not self.wait_dump(ost, lambda: want <= set(ost.modules or []), 30):
            self.show_log("stacker")
            raise RuntimeError(f"the dump has {sorted(ost.modules or []) if ost else None}, without "
                               f"{sorted(want - set(ost.modules or [])) if ost else sorted(want)}")
        if not self.wait_dump(ost, lambda: device_connected(CAMERA), 60):
            self.show_log("stacker")
            raise RuntimeError("the camera never connected on `stacker`")
        time.sleep(self.expect["settle_before_kill_s"])
        before = processes().get("worker:Stacker", [])
        inputs = {e: self.dumped(ost, "Stacker", "input", e) for e in ("folder", "blob")}
        ost.set_value("Stacker", "actions", "play", True)
        self.wait_dump(ost, lambda: self.dumped(ost, "Stacker", "status", "state") == "running", 10)
        state = self.dumped(ost, "Stacker", "status", "state")
        say(f"the stacker: worker {before}, its input {inputs}; play: its state {state}")
        shots = 0
        for n in range(cfg["shots"]):
            url, why = ost.shoot("Inspector", 60)
            ost.wait_idle("Inspector", "shoot", 30)
            shots += bool(url)
            say(f"the inspector's shot {n + 1}: {url or why}")
        size = lambda: self.dumped(ost, "Stacker", "stack", "size")  # noqa: E731
        self.wait_dump(ost, lambda: (size() or 0) >= cfg["shots"], 30)
        media = os.path.join(self.run_dir, "media")
        stack = os.path.join(media, "Stacker_stack.fits")
        # The stack is saved, then read again for its preview, after its size is published.
        self.wait_dump(ost, lambda: len(self.log_lines("stacker", "Re-read saved stack")) >= (size() or 0) > 0, 30)
        stacked = size()
        image = ost.value("Stacker", "image", "image") if ost.dump(10.0) is not None else None
        alive = processes().get("worker:Stacker", [])
        modules = sorted(ost.modules or [])
        ost.close()
        incoming = os.path.join(media, "Stacker", "incoming")
        received = len([n for n in os.listdir(incoming) if n.endswith(".fits")]) if os.path.isdir(incoming) else 0
        rejected = [line for text in STACKER_REJECTIONS for line in self.log_lines("stacker", text)]
        observed = {
            "modules": modules,
            "worker": len(before) == 1,
            "worker_same_pid": bool(before) and before == alive,
            "input": inputs,
            "state": state,
            "subscribed_logged": self.logged("stacker", "Subscribed to camera BLOB: " + CAMERA),
            "shots": shots,
            "received": received,
            "stacked": stacked,
            "rejected": received - (stacked or 0),
            "stack_fits": self.fits_header(stack),
            "stack_published": image.get("urlfits") if isinstance(image, dict) else None,
        }
        say(f"the stacker after {shots} shot(s): received {received} image(s) (files in {incoming}), stacked "
            f"{stacked}, rejected {observed['rejected']} ({len(rejected)} line(s) of rejection); its stack {stack}: "
            f"{observed['stack_fits']}, published as {observed['stack_published']}; worker:Stacker before {before}, after {alive}; modules {modules}")
        for line in rejected:
            say(f"    {line}")
        self.show_logs(12)
        self.observed["stacker"] = observed
        for key, value in observed.items():
            if value != cfg[key]:
                self.failures.append(f"stacker: {key} is {value}, expectations.json says {cfg[key]}")
        self.teardown()

    # -- the stacker's own data: star fields, a master dark, FITS read and written ----------------

    def stacker_frames(self):
        """The folder the stacker's profile `folder` watches."""
        return os.path.join(self.work, "stacker-frames")

    def stacker_dark(self):
        """The master dark the stacker's profile `dark` names."""
        return os.path.join(self.work, "stacker-dark.fits")

    @staticmethod
    def fits_bytes(width, height, pixels, keywords=()):
        """A FITS file of unsigned 16-bit pixels (BITPIX 16, BZERO 32768), as cameras write them:
        `pixels` row by row, `keywords` (key, value written as it is) after the mandatory ones."""
        cards = [("SIMPLE", "T"), ("BITPIX", "16"), ("NAXIS", "2"), ("NAXIS1", str(width)),
                 ("NAXIS2", str(height)), ("BZERO", "32768"), ("BSCALE", "1"), *keywords]
        head = "".join(f"{k:<8}= {v:>20}".ljust(80) for k, v in cards) + "END".ljust(80)
        head = head.ljust(-(-len(head) // 2880) * 2880).encode("ascii")
        data = array.array("h", (v - 32768 for v in pixels))
        if sys.byteorder == "little":
            data.byteswap()
        body = data.tobytes()
        return head + body + b"\0" * (-len(body) % 2880)

    @staticmethod
    def fits_read(path):
        """A FITS file's primary header (its keywords, their values without quotes) and its pixels,
        plane after plane, row by row, as numbers (BZERO applied); None when it is no FITS."""
        try:
            with open(path, "rb") as f:
                raw = f.read()
        except OSError:
            return None, None
        if not raw.startswith(b"SIMPLE  ="):
            return None, None
        cards, at = {}, 0
        while at + 80 <= len(raw):
            card = raw[at:at + 80].decode("ascii", errors="replace")
            at += 80
            if card[:8].strip() == "END":
                break
            if card[8:10] == "= ":
                cards[card[:8].strip()] = card[10:].split("/")[0].strip().strip("'").strip()
        at = -(-at // 2880) * 2880
        kind = {"16": "h", "-32": "f", "8": "B"}.get(cards.get("BITPIX"))
        if kind is None:
            return cards, None
        count = 1
        for n in range(1, int(cards.get("NAXIS", "0")) + 1):
            count *= int(cards[f"NAXIS{n}"])
        data = array.array(kind)
        data.frombytes(raw[at:at + count * data.itemsize])
        if sys.byteorder == "little" and data.itemsize > 1:
            data.byteswap()
        zero = float(cards.get("BZERO", "0"))
        return cards, (array.array("d", (v + zero for v in data)) if zero else data)

    @staticmethod
    def star_field(seed, count, width, height):
        """`count` stars of a field `width` × `height`, the same for the same seed: (x, y, flux)."""
        rng = random.Random(seed)
        return [(rng.uniform(20, width - 20), rng.uniform(20, height - 20), rng.uniform(3e4, 3e5))
                for _ in range(count)]

    @staticmethod
    def star_frame(stars, width, height, dx, dy, seed, sky=1000.0, noise=12.0, sigma=1.6):
        """The pixels of a frame `width` × `height` of the field `stars`, moved by (dx, dy): a sky, its
        noise (its own seed), each star a gaussian of its flux."""
        rng = random.Random(seed)
        frame = [sky + rng.gauss(0.0, noise) for _ in range(width * height)]
        norm = 2 * 3.141592653589793 * sigma * sigma
        for x, y, flux in stars:
            x, y = x + dx, y + dy
            for py in range(max(0, int(y) - 7), min(height, int(y) + 8)):
                for px in range(max(0, int(x) - 7), min(width, int(x) + 8)):
                    r2 = (px - x) ** 2 + (py - y) ** 2
                    frame[py * width + px] += flux / norm * 2.718281828459045 ** (-r2 / (2 * sigma * sigma))
        return [min(65535, max(0, int(round(v)))) for v in frame]

    def stacker_folder_frame(self, name, dx, dy, seed, crop=None):
        """The bytes of a frame of the bench's field (expectations.json, `stacker.field`), moved by
        (dx, dy); `crop` (x, y, width, height), the same field seen through a region of interest."""
        field = self.expect["stacker"]["field"]
        width, height = field["size"]
        stars = self.star_field(field["seed"], field["stars"], width, height)
        if crop is not None:
            x0, y0, width, height = crop
            stars = [(x - x0, y - y0, flux) for x, y, flux in stars]
        return self.fits_bytes(width, height, self.star_frame(stars, width, height, dx, dy, seed),
                               (("OBJECT", f"'{name}'"),))

    def stacker_start(self, configuration, label, want):
        """OST on a configuration of the stacker, until its modules are in the dump; returns a client."""
        self.fresh_run(label)
        self.teardown()
        self.passes = [label]
        self.start_ostserver(configuration, label)
        ost = self.connect(60)
        if ost is None or not self.wait_dump(ost, lambda: want <= set(ost.modules or []), 30):
            self.show_log(label)
            raise RuntimeError(f"the dump has {sorted(ost.modules or []) if ost else None}, without "
                               f"{sorted(want - set(ost.modules or [])) if ost else sorted(want)}")
        return ost

    def stacker_play(self, ost, label):
        ost.set_value("Stacker", "actions", "play", True)
        if not self.wait_dump(ost, lambda: self.dumped(ost, "Stacker", "status", "state") == "running", 10):
            self.show_log(label)
            raise RuntimeError("the stacker is not running after play")

    def stacker_drop(self, ost, label, name, content, seconds=30):
        """A frame put in the watched folder whole (written beside it, then renamed), and the stacker's
        answer: its stack saved and read again once more, or a line of rejection of it. Returns
        `stack.size` then."""
        path = os.path.join(self.stacker_frames(), name)
        saved = len(self.log_lines(label, "Re-read saved stack"))
        with open(path + ".part", "wb") as f:
            f.write(content)
        os.rename(path + ".part", path)

        def answered():
            return (len(self.log_lines(label, "Re-read saved stack")) > saved
                    or any(path in line for text in STACKER_REJECTIONS for line in self.log_lines(label, text)))
        if not self.wait_dump(ost, answered, seconds):
            say(f"the stacker did not answer {name} within {seconds} s")
        return self.dumped(ost, "Stacker", "stack", "size")

    def stacker_lines_for(self, label, text, path):
        return [line for line in self.log_lines(label, text) if path in line]

    def stacker_compare(self, name, observed):
        cfg = self.expect["stacker"][name]
        self.observed[f"stacker:{name}"] = observed
        for key, value in observed.items():
            if key in cfg and value != cfg[key]:
                self.failures.append(f"stacker:{name}: {key} is {value}, expectations.json says {cfg[key]}")

    @staticmethod
    def stack_identity(path):
        """What says a stack file is the same: its content's SHA-256 and its date, or None."""
        try:
            with open(path, "rb") as f:
                return hashlib.sha256(f.read()).hexdigest(), os.stat(path).st_mtime_ns
        except OSError:
            return None

    # -- 10b. a stop while a frame is in pre-processing (L20.1) ------------------------------------

    def stacker_stop(self):
        """OST on `stackfolder`: the stacker on the bench's folder, aligned. Two frames of the field
        stacked; then a third, written slowly, so that the stacker sees it and waits for its last
        bytes in its pre-processing (IngestWorker waits for a file's size to stop growing); a stop
        meanwhile, then the file finished. After the stop: `stack.size`, the stack file, the stack's
        updates. Then play again, and a frame of the same field: the first of the new session."""
        label = "stacker-stop"
        say("== the stacker: a stop while a frame is in pre-processing")
        frames = self.stacker_frames()
        shutil.rmtree(frames, ignore_errors=True)
        os.makedirs(frames)
        data = {n: self.stacker_folder_frame(n, dx, dy, seed) for n, dx, dy, seed in
                (("a.fits", 0, 0, 1), ("b.fits", 6, -4, 2), ("c.fits", -3, 5, 3), ("d.fits", 4, 3, 4))}
        ost = self.stacker_start("stackfolder", label, {"Stacker"})
        self.stacker_play(ost, label)
        self.wait_dump(ost, lambda: self.logged(label, "Watching folder for new frames"), 10)
        sizes = [self.stacker_drop(ost, label, n, data[n]) for n in ("a.fits", "b.fits")]
        stack = os.path.join(self.run_dir, "media", "Stacker_stack.fits")
        before = self.stack_identity(stack)

        # c.fits: its header and a first part at once, then a little more every 30 ms (IngestWorker
        # reads the size every 100 ms), until the stop is logged and half a second more, then the rest.
        path = os.path.join(frames, "c.fits")
        finish = threading.Event()
        content = data["c.fits"]

        def write_slowly():
            with open(path, "wb") as f:
                at = 2880 * 2
                f.write(content[:at])
                f.flush()
                while at < len(content) and not finish.wait(0.03):
                    f.write(content[at:at + 512])
                    f.flush()
                    at += 512
                f.write(content[at:])
        writer = threading.Thread(target=write_slowly, daemon=True)
        writer.start()
        detected = self.wait_log_quiet(None, 0, "New frame detected: " + path, seconds=10) is not None
        time.sleep(0.3)
        ost.set_value("Stacker", "actions", "stop", True)
        stopped = self.wait_log_quiet(None, 0, "Stacker stopped", seconds=10) is not None
        time.sleep(0.5)
        finish.set()
        writer.join(10)
        checked = self.wait_dump(ost, lambda: self.stacker_lines_for(label, "Pre-process check for", path), 20)
        time.sleep(3)  # what the frame would give after its pre-processing: its stack, its save
        lines = self.run_lines(label)
        at_stop = self.index(lines, "Stacker stopped")
        at_check = self.index(lines, "Pre-process check for " + path)
        after_stop = lines[at_stop:] if at_stop is not None else []
        size_after_stop = self.dumped(ost, "Stacker", "stack", "size")
        after = self.stack_identity(stack)

        # The next session: play, a frame of the same field.
        self.stacker_play(ost, label)
        d = os.path.join(frames, "d.fits")
        size_next = self.stacker_drop(ost, label, "d.fits", data["d.fits"])
        time.sleep(2)
        size_next = self.dumped(ost, "Stacker", "stack", "size")
        ost.close()
        observed = {
            "session": {"stacked": sizes, "aligned": len(self.stacker_lines_for(label, "Alignment check",
                                                                                  os.path.join(frames, "b.fits")))},
            "in_flight_at_stop": bool(detected and stopped and checked and at_check is not None
                                      and at_stop is not None and at_check > at_stop),
            "after_stop": {
                "stack_size": size_after_stop,
                "stack_updates": len([line for line in after_stop if "Stack updated" in line]),
                "stack_file_unchanged": before is not None and before == after,
            },
            "next_session": {
                "stack_size": size_next,
                "alignment_checks": len(self.stacker_lines_for(label, "Alignment check", d)),
            },
        }
        say(f"the stacker: session {observed['session']}; c.fits detected {detected}, stop logged {stopped}, "
            f"its pre-processing at line {at_check}, the stop at line {at_stop}; after the stop {observed['after_stop']} "
            f"(the stack before {before}, after {after}); the next session {observed['next_session']}")
        for line in after_stop:
            if "Stacker" in line or "frame" in line:
                say(f"    {line}")
        self.show_logs(20)
        self.stacker_compare("stop", observed)
        self.teardown()

    def run_lines(self, label):
        """OST's own lines of ostserver's log of the pass, in order."""
        try:
            with open(os.path.join(self.run_dir, f"ostserver-{label}.log"), errors="replace") as f:
                return [line.rstrip() for line in f if "[indiserver]" not in line]
        except OSError:
            return []

    # -- 10c. a colour camera's frame and a master dark (L20.2) -------------------------------------

    def stacker_dark_pass(self):
        """OST on `stackdark`: the stacker on the camera's images, the master dark of the bench
        subtracted (a constant), and the inspector. The CCD simulator made a colour camera (its
        SIM_TESTS.BAYER) that also writes each frame where the bench reads it (UPLOAD_BOTH). Play, one
        shot: the stack, against the camera's raw frame — per colour of its mosaic, the mean of
        max(raw − dark, 0) — away from the edges, where the debayer (bilinear, ALS's, L23.3) has
        neighbours on one side only."""
        cfg = self.expect["stacker"]["dark"]
        label = "stacker-dark"
        say("== the stacker: a colour camera's frame and a master dark")
        width, height = cfg["frame"]
        level = cfg["dark_value"]
        with open(self.stacker_dark(), "wb") as f:
            f.write(self.fits_bytes(width, height, [level] * (width * height)))
        ost = self.stacker_start("stackdark", label, {"Stacker", "Inspector"})
        if not self.wait_dump(ost, lambda: device_connected(CAMERA), 60):
            self.show_log(label)
            raise RuntimeError("the camera never connected on `stackdark`")
        time.sleep(self.expect["settle_before_kill_s"])
        raws = os.path.join(self.run_dir, "camera")
        os.makedirs(raws)
        for spec in (f"{CAMERA}.SIM_TESTS.BAYER=On", f"{CAMERA}.UPLOAD_MODE.UPLOAD_BOTH=On",
                     f"{CAMERA}.UPLOAD_SETTINGS.UPLOAD_DIR;UPLOAD_PREFIX={raws};raw_XXX"):
            subprocess.run(["indi_setprop", spec], capture_output=True, timeout=10)
        time.sleep(1)
        everything = indi_getprop(f"{CAMERA}.*.*")
        say(f"the camera's properties: {sorted({k.split('.')[1] for k in everything})}")
        camera = {k.split(".", 1)[1]: v for k, v in everything.items()
                  if any(w in k for w in ("BAYER", "UPLOAD", "CCD_CFA", "CCD_INFO", "SIMULATOR"))}
        say(f"the camera: {camera}")
        self.stacker_play(ost, label)
        url, why = ost.shoot("Inspector", 60)
        ost.wait_idle("Inspector", "shoot", 30)
        say(f"the inspector's shot: {url or why}")
        self.wait_dump(ost, lambda: len(self.log_lines(label, "Re-read saved stack")) >= 1, 30)
        stacked = self.dumped(ost, "Stacker", "stack", "size")
        ost.close()
        media = os.path.join(self.run_dir, "media")
        incoming = os.path.join(media, "Stacker", "incoming")
        received = sorted(os.listdir(incoming)) if os.path.isdir(incoming) else []
        written = sorted(n for n in os.listdir(raws) if n.endswith(".fits"))
        in_cards, _ = self.fits_read(os.path.join(incoming, received[0])) if received else (None, None)
        raw_cards, raw = self.fits_read(os.path.join(raws, written[-1])) if written else (None, None)
        st_cards, st = self.fits_read(os.path.join(media, "Stacker_stack.fits"))
        means = None
        if raw is not None and st is not None and st_cards.get("NAXIS") == "3":
            means = self.stacker_dark_means(raw_cards, raw, st, level, cfg["border"])
        keep = ("NAXIS", "NAXIS1", "NAXIS2", "NAXIS3", "BAYERPAT")
        observed = {
            "camera_raw": {k: raw_cards.get(k) for k in keep} if raw_cards else None,
            "stacked": stacked,
            "incoming": {k: in_cards.get(k) for k in keep} if in_cards else None,
            "preprocessed": [line.split("Pre-process check for ", 1)[1].split(" - ", 1)[-1]
                             for line in self.log_lines(label, "Pre-process check for")],
            "stack_fits": {k: st_cards.get(k) for k in ("BITPIX", *keep[:4])} if st_cards else None,
            "dark_subtracted": means is not None and all(abs(m["stack"] - m["expected"]) <= cfg["tolerance_adu"]
                                                         for m in means.values()),
        }
        say(f"the stacker: {received} received, {stacked} stacked; the camera's frame {written}; "
            f"per colour (stack, expected, without the dark): {means}")
        say(f"observed: {observed}")
        self.show_logs(20)
        self.observed["stacker:dark:means"] = means
        self.stacker_compare("dark", observed)
        self.teardown()

    @staticmethod
    def stacker_dark_means(cards, raw, stack, level, border):
        """Per colour of the mosaic (BAYERPAT, XBAYROFF, YBAYROFF): the stack's plane's mean, and over
        the raw sensels of that colour the mean of max(raw − level, 0) and of raw, `border` pixels
        away from the edges."""
        width, height = int(cards["NAXIS1"]), int(cards["NAXIS2"])
        pattern = cards.get("BAYERPAT", "RGGB")
        ox, oy = int(float(cards.get("XBAYROFF", "0"))), int(float(cards.get("YBAYROFF", "0")))
        sums = {c: [0.0, 0.0, 0] for c in "RGB"}
        for y in range(border, height - border):
            row = raw[y * width:(y + 1) * width]
            for parity in (0, 1):
                colour = pattern[((y + oy) % 2) * 2 + ((border + parity + ox) % 2)]
                values = row[border + parity:width - border:2]
                s = sums[colour]
                s[0] += sum(v - level if v > level else 0.0 for v in values)
                s[1] += sum(values)
                s[2] += len(values)
        plane = width * height
        means = {}
        for n, colour in enumerate("RGB"):
            total = 0.0
            for y in range(border, height - border):
                total += sum(stack[n * plane + y * width + border:n * plane + (y + 1) * width - border])
            means[colour] = {"stack": round(total / ((width - 2 * border) * (height - 2 * border)), 3),
                             "expected": round(sums[colour][0] / sums[colour][2], 3),
                             "without_dark": round(sums[colour][1] / sums[colour][2], 3)}
        return means

    # -- 10d. a frame of the same field, cropped (L20.3) -------------------------------------------

    def stacker_crop(self):
        """OST on `stackfolder`: the stacker on the bench's folder, aligned. Two frames of the field
        stacked (the second aligned); a frame of the same field through a region of interest; a
        fourth of the field. `stack.size` after each, the lines of rejection and of alignment of the
        cropped one."""
        cfg = self.expect["stacker"]["crop"]
        label = "stacker-crop"
        say("== the stacker: a frame of the same field, cropped")
        frames = self.stacker_frames()
        shutil.rmtree(frames, ignore_errors=True)
        os.makedirs(frames)
        ost = self.stacker_start("stackfolder", label, {"Stacker"})
        self.stacker_play(ost, label)
        self.wait_dump(ost, lambda: self.logged(label, "Watching folder for new frames"), 10)
        sizes = []
        for name, dx, dy, seed, crop in (("a.fits", 0, 0, 1, None), ("b.fits", 6, -4, 2, None),
                                         ("e.fits", 2, 1, 5, tuple(cfg["crop"])), ("f.fits", -5, 3, 6, None)):
            sizes.append(self.stacker_drop(ost, label, name, self.stacker_folder_frame(name, dx, dy, seed, crop)))
        time.sleep(2)
        ost.close()
        e = os.path.join(frames, "e.fits")
        observed = {
            "stacked": sizes,
            "cropped_rejected": [line.split(e + " : ", 1)[-1] for line in self.stacker_lines_for(label, "Rejected frame", e)],
            "cropped_alignment_checks": len(self.stacker_lines_for(label, "Alignment check", e)),
            "rejections_logged": len([line for text in STACKER_REJECTIONS for line in self.log_lines(label, text)]),
        }
        say(f"the stacker: {observed}")
        for line in self.log_lines(label, "Alignment check") + [line for text in STACKER_REJECTIONS
                                                                 for line in self.log_lines(label, text)]:
            say(f"    {line}")
        self.show_logs(16)
        self.stacker_compare("crop", observed)
        self.teardown()

    # -- the stacker that does not freeze nor fall behind (L21) -------------------------------------

    def stacker_put(self, ost, label, name, content, answers, seconds=30):
        """A frame put in the watched folder whole, and the stacker's answer: one more line of one of
        `answers` in the pass's log, or a line of rejection that names the frame. Returns `stack.size`
        then."""
        path = os.path.join(self.stacker_frames(), name)
        counts = [len(self.log_lines(label, text)) for text in answers]
        with open(path + ".part", "wb") as f:
            f.write(content)
        os.rename(path + ".part", path)

        def answered():
            return (any(len(self.log_lines(label, text)) > n for text, n in zip(answers, counts))
                    or any(path in line for text in STACKER_REJECTIONS for line in self.log_lines(label, text)))
        if not self.wait_dump(ost, answered, seconds):
            say(f"the stacker did not answer {name} within {seconds} s")
        return self.dumped(ost, "Stacker", "stack", "size")

    def stacker_worker_pid(self):
        pids = processes().get("worker:Stacker", [])
        return pids[0] if len(pids) == 1 else None

    @staticmethod
    def descriptors(pid):
        try:
            return len(os.listdir(f"/proc/{pid}/fd"))
        except OSError:
            return None

    def stacker_burst(self):
        """OST on `stackplain`: the stacker on the bench's folder, not aligned. A burst of frames comes
        while the stacker's save stage is held (the thread of its SaveWorker stopped: a save to the
        Pi's card that does not keep up). Once every frame is stacked, the module's own thread is held
        (the worker's main thread, where the module re-reads each saved stack for its preview: a
        re-read on the Pi, slower than the saves) while the save stage is let go and catches up; then
        the module's thread is let go and Stop sent at once. The highest depth of the post-processing
        and save queues, the delay from the stop to `idle`, and the stack's size the module published
        last before the stop."""
        cfg = self.expect["stacker"]["burst"]
        label = "stacker-burst"
        say("== the stacker: a burst of frames faster than its post-processing")
        frames = self.stacker_frames()
        shutil.rmtree(frames, ignore_errors=True)
        os.makedirs(frames)
        width, height = cfg["frame"]
        field = self.expect["stacker"]["field"]
        stars = self.star_field(field["seed"], field["stars"], width, height)
        started = time.monotonic()
        content = self.fits_bytes(width, height, self.star_frame(stars, width, height, 0, 0, 1), (("OBJECT", "'burst'"),))
        say(f"the burst's frame, {width} x {height}, {len(content)} bytes, made in {time.monotonic() - started:.1f} s")
        ost = self.stacker_start("stackplain", label, {"Stacker"})
        for element in ("prequeue", "alignqueue", "postqueue", "savequeue", "state"):
            ost.watch("Stacker", "status", element)
        ost.watch("Stacker", "stack", "size")
        self.stacker_play(ost, label)
        self.wait_dump(ost, lambda: self.logged(label, "Watching folder for new frames"), 10)
        pid = self.stacker_worker_pid()
        say(f"worker:Stacker {pid}, its threads {sorted(set(thread_names(pid).values())) if pid else None}")
        tids = thread_ids(pid, "SaveWorker") if pid else []
        if len(tids) != 1:
            raise RuntimeError(f"worker:Stacker {pid}: {len(tids)} thread(s) named SaveWorker")
        names = []

        def put(n):
            name = f"burst-{n:03d}.fits"
            path = os.path.join(frames, name)
            with open(path + ".part", "wb") as f:
                f.write(content)
            os.rename(path + ".part", path)
            names.append(path)
            ost.pump(cfg["interval_s"])

        holder = ThreadHolder(tids[0])
        if holder.error:
            raise RuntimeError(f"the save stage could not be held: {holder.error}")
        module = None
        try:
            for n in range(cfg["frames"]):
                put(n)
            self.wait_dump(ost, lambda: self.dumped(ost, "Stacker", "stack", "size") == cfg["frames"], 30)
            ost.pump(cfg["settle_s"])
            rss_held = self.rss_kib(pid)
            rereads_before = len(self.log_lines(label, "Re-read saved stack"))
            module = ThreadHolder(pid)
            if module.error:
                raise RuntimeError(f"the module's thread could not be held: {module.error}")
        finally:
            holder.release()
        say(f"the save stage held for {cfg['frames']} frame(s): the worker's resident memory {rss_held} KiB; "
            f"the module's thread held, the save stage let go for {cfg['catch_up_s']} s")
        try:
            time.sleep(cfg["catch_up_s"])
        finally:
            module.release()
        stop_at = time.monotonic()
        ost.set_value("Stacker", "actions", "stop", True)
        state = ost.history[("Stacker", "status", "state")]
        seen = len(state)
        idle = None
        deadline = stop_at + cfg["wait_idle_s"]
        while idle is None and time.monotonic() < deadline:
            ost.pump(0.5)
            idle = next((t for t, v in state[seen:] if v == "idle"), None)
            if idle is None:
                ost.send({"DU": {"language": "en"}})
        delay = round(idle - stop_at, 2) if idle is not None else None
        ost.pump(2.0)
        ost.close()
        depth = {e: max([v for _, v in ost.history[("Stacker", "status", e)] if isinstance(v, int)] or [None])
                 for e in ("prequeue", "alignqueue", "postqueue", "savequeue")}
        lines = self.run_lines(label)
        at_stop = self.index(lines, "Stacker stopped")
        before = lines[:at_stop] if at_stop is not None else lines
        updates = [int(m.group(1)) for line in before for m in [re.search(r"Stack updated: (\d+) frame", line)] if m]
        accepted = len([p for p in names if any("Pre-process check for " + p in line for line in before)
                        and not any(p in line for text in STACKER_REJECTIONS for line in self.log_lines(label, text))])
        rereads = len(self.log_lines(label, "Re-read saved stack")) - rereads_before
        bound = cfg["queue_bound"]
        observed = {
            "frames": len(names),
            "accepted": accepted,
            "stack_size_before_stop": updates[-1] if updates else None,
            "queues_within_bound": depth["postqueue"] is not None and depth["savequeue"] is not None
            and max(depth["postqueue"], depth["savequeue"]) <= bound,
            "stop_to_idle_within_bound": delay is not None and delay <= cfg["stop_bound_s"],
        }
        self.observed["stacker:burst:measured"] = {"queue_depths": depth, "stop_to_idle_s": delay,
                                                   "rss_kib_held": rss_held, "rereads_module_held": rereads}
        say(f"the stacker: {observed}; the highest depths {depth}; stop to idle {delay} s; "
            f"{rereads} re-read(s) of the stack after the module's thread was held; the worker's memory with "
            f"the save held {rss_held} KiB")
        self.show_logs(30)
        self.stacker_compare("burst", observed)
        self.teardown()
        shutil.rmtree(frames, ignore_errors=True)

    @staticmethod
    def rss_kib(pid):
        try:
            with open(f"/proc/{pid}/status") as f:
                for line in f:
                    if line.startswith("VmRSS:"):
                        return int(line.split()[1])
        except (OSError, TypeError):
            pass
        return None

    def stacker_raise(self):
        """OST on `stackplain`: a session whose first frame is one pixel wide — its pyramid's fifth level
        is 0 pixels wide, and OpenCV's ORB, which caches the session's reference whatever the
        alignment, throws (cv::resize's assertion). Then two frames of the field. The stacker's worker,
        the lines that name the frame, `stack.size` after each frame."""
        cfg = self.expect["stacker"]["raise"]
        label = "stacker-raise"
        say("== the stacker: a frame that makes a stage throw")
        frames = self.stacker_frames()
        shutil.rmtree(frames, ignore_errors=True)
        os.makedirs(frames)
        ost = self.stacker_start("stackplain", label, {"Stacker"})
        self.stacker_play(ost, label)
        self.wait_dump(ost, lambda: self.logged(label, "Watching folder for new frames"), 10)
        before = processes().get("worker:Stacker", [])
        width, height = cfg["frame"]
        thin = self.fits_bytes(width, height, [1000 + (n % 7) * 50 for n in range(width * height)], (("OBJECT", "'thin'"),))
        answers = ("Stack updated", "crashed (isolated worker process")
        sizes = [self.stacker_put(ost, label, "thin.fits", thin, answers)]
        time.sleep(2)
        for name, dx, dy, seed in (("a.fits", 0, 0, 1), ("b.fits", 6, -4, 2)):
            sizes.append(self.stacker_put(ost, label, name, self.stacker_folder_frame(name, dx, dy, seed), answers))
        time.sleep(1)
        alive = processes().get("worker:Stacker", [])
        modules = sorted(ost.modules or []) if ost.dump(10.0) is not None else None
        ost.close()
        thin_path = os.path.join(frames, "thin.fits")
        observed = {
            "worker_same_pid": bool(before) and before == alive,
            "crash_logged": self.logged(label, "crashed (isolated worker process"),
            "thin_dropped_logged": len(self.stacker_lines_for(label, "Dropped frame", thin_path)),
            "stacked": sizes,
            "modules": modules,
        }
        say(f"the stacker: {observed}; worker:Stacker before {before}, after {alive}")
        for line in self.run_lines(label):
            if "thin.fits" in line or "crash" in line or "terminate" in line or "Stack updated" in line:
                say(f"    {line}")
        try:
            with open(os.path.join(self.run_dir, f"ostserver-{label}.out"), errors="replace") as f:
                for line in f:
                    if any(t in line for t in ("terminate", "what()", "OpenCV", "Assertion", "exception")):
                        say(f"    out: {line.rstrip()}")
        except OSError:
            pass
        self.show_log(label, 30)
        self.stacker_compare("raise", observed)
        self.teardown()

    def stacker_indi(self):
        """OST on `stacker`: the stacker on the camera's images, and the inspector. Play, a shot; then
        indiserver killed, and started again as the front does (`YA`, then `YK` of the
        configuration); once the modules are connected to it again, shots of the inspector. What the
        stacker received and stacked, before and after, and its state."""
        cfg = self.expect["stacker"]["indi"]
        label = "stacker-indi"
        say("== the stacker on the camera's images, across a restart of indiserver")
        ost = self.stacker_start("stacker", label, {"Stacker", "Inspector"})
        if not self.wait_dump(ost, lambda: device_connected(CAMERA), 60):
            self.show_log(label)
            raise RuntimeError("the camera never connected on `stacker`")
        time.sleep(self.expect["settle_before_kill_s"])
        self.stacker_play(ost, label)
        media = os.path.join(self.run_dir, "media")
        incoming = os.path.join(media, "Stacker", "incoming")
        size = lambda: self.dumped(ost, "Stacker", "stack", "size")  # noqa: E731
        received = lambda: len([n for n in os.listdir(incoming) if n.endswith(".fits")]) if os.path.isdir(incoming) else 0  # noqa: E731

        def shoot(n):
            for _ in range(n):
                url, why = ost.shoot("Inspector", 60)
                ost.wait_idle("Inspector", "shoot", 30)
                say(f"the inspector's shot: {url or why}")
            time.sleep(3)
        shoot(1)
        self.wait_dump(ost, lambda: (size() or 0) >= 1, 20)
        first = {"received": received(), "stacked": size()}
        ost.close()
        pids = processes().get("indiserver", [])
        if len(pids) != 1:
            raise RuntimeError(f"indiserver: {len(pids)} processes")
        os.kill(pids[0], signal.SIGKILL)
        say(f"indiserver killed (pid {pids[0]})")
        time.sleep(self.expect["settle_s"])
        self.remedy(["YA", "YK stacker"], label)
        connected = lambda: len(self.log_lines(label, "Indi server connected"))  # noqa: E731
        ost = self.connect(30)
        if ost is None:
            raise RuntimeError("the protocol does not answer after indiserver's restart")
        back = self.wait_dump(ost, lambda: device_connected(CAMERA), 60)
        time.sleep(self.expect["window_s"])
        say(f"after indiserver's restart: the camera connected {back}; OST's connections to indiserver "
            f"{self.indi_connections_by_process()}; 'Indi server connected' logged {connected()} time(s)")
        before = (received(), size())
        shoot(cfg["shots_after"])
        self.wait_dump(ost, lambda: (size() or 0) >= before[1] + cfg["shots_after"], 15)
        state = self.dumped(ost, "Stacker", "status", "state")
        after = {"received": received() - before[0], "stacked": size()}
        ost.close()
        observed = {
            "before": first,
            "camera_back": back,
            "state_after": state,
            "after": after,
            "renewed_logged": len(self.log_lines(label, "BLOB subscription renewed")),
        }
        say(f"the stacker: {observed}")
        for line in self.run_lines(label):
            if "Stacker" in line and ("BLOB" in line or "Indi server" in line or "Stack updated" in line):
                say(f"    {line}")
        self.show_logs(20)
        self.stacker_compare("indi", observed)
        self.teardown()

    @staticmethod
    def small_filesystem():
        """A small file system of its own for the stacker's webroot: the container's /dev/shm, a tmpfs
        (64 MiB in the job's container, which refuses the bench a mount of its own). Returns (its
        directory, what it is, a function that undoes it)."""
        target = os.path.join("/dev/shm", "ost-bench-webroot")
        shutil.rmtree(target, ignore_errors=True)
        os.makedirs(target)
        st = os.statvfs(target)
        return target, (f"/dev/shm, {st.f_blocks * st.f_frsize // 1048576} MiB, "
                        f"{st.f_bavail * st.f_frsize // 1048576} MiB free"), lambda: shutil.rmtree(target, ignore_errors=True)

    @staticmethod
    def fill(directory):
        """Every byte of the file system of `directory` taken by a file of the bench; returns its path."""
        path = os.path.join(directory, "filler")
        with open(path, "wb", buffering=0) as f:
            for chunk in (1 << 20, 1 << 12, 1):
                block = b"\0" * chunk
                while True:
                    try:
                        f.write(block)
                    except OSError:
                        break
        return path

    def stacker_full(self):
        """OST on `stackplain`, its webroot on a small file system of its own. A frame stacked and its
        stack written; then the worker's descriptors counted, its limit of descriptors lowered to
        them and a few more (`headroom`: what 1024 failed writes would reach on a Pi), the file system
        filled, and frames that cannot be saved. Then the space freed, and one more frame."""
        cfg = self.expect["stacker"]["full"]
        label = "stacker-full"
        say("== the stacker: its webroot full")
        frames = self.stacker_frames()
        shutil.rmtree(frames, ignore_errors=True)
        os.makedirs(frames)
        self.fresh_run(label)
        self.teardown()
        self.passes = [label]
        webroot, what, undo = self.small_filesystem()
        try:
            say(f"the stacker's webroot: {what}")
            self.start_ostserver("stackplain", label, webroot=webroot)
            ost = self.connect(60)
            if ost is None or not self.wait_dump(ost, lambda: "Stacker" in (ost.modules or []), 30):
                self.show_log(label)
                raise RuntimeError("the stacker is not in the dump")
            self.stacker_play(ost, label)
            self.wait_dump(ost, lambda: self.logged(label, "Watching folder for new frames"), 10)
            answers = ("Re-read saved stack", "Could not save stack to")
            stack = os.path.join(webroot, "Stacker_stack.fits")
            first = self.stacker_put(ost, label, "a.fits", self.stacker_folder_frame("a.fits", 0, 0, 1), answers)
            time.sleep(2)
            pid = self.stacker_worker_pid()
            kept = self.stack_identity(stack)
            fds_before = self.descriptors(pid)
            limit = None
            if pid and fds_before:
                hard = resource.prlimit(pid, resource.RLIMIT_NOFILE)[1]
                limit = fds_before + cfg["headroom"]
                resource.prlimit(pid, resource.RLIMIT_NOFILE, (limit, hard))
            filler = self.fill(webroot)
            st = os.statvfs(webroot)
            say(f"a.fits stacked ({first}); worker:Stacker {pid}: {fds_before} descriptors, its limit now {limit}; "
                f"the file system filled ({st.f_bavail * st.f_frsize} bytes free)")
            failed_before = len(self.log_lines(label, "Could not save stack to"))
            sizes = []
            for n in range(cfg["failures"]):
                name = f"full-{n:02d}.fits"
                sizes.append(self.stacker_put(ost, label, name, self.stacker_folder_frame(name, n, -n, 10 + n), answers))
            time.sleep(2)
            fds_after = self.descriptors(pid)
            failed = len(self.log_lines(label, "Could not save stack to")) - failed_before
            readable = self.fits_header(stack)
            unchanged = kept is not None and kept == self.stack_identity(stack)
            os.unlink(filler)
            freed = self.stacker_put(ost, label, "z.fits", self.stacker_folder_frame("z.fits", 3, 3, 99), answers)
            time.sleep(2)
            written = self.stack_identity(stack)
            alive = processes().get("worker:Stacker", [])
            ost.close()
            observed = {
                "first": first,
                "save_failures_logged": failed,
                "previous_stack_kept": unchanged and readable is not None,
                "descriptors_back": fds_before is not None and fds_after == fds_before,
                "after_freeing": {"stack_size": freed,
                                  "written": written is not None and written != kept and self.fits_header(stack) is not None},
                "worker_same_pid": alive == ([pid] if pid else []),
            }
            self.observed["stacker:full:measured"] = {"descriptors": [fds_before, fds_after], "limit": limit,
                                                      "stacked": sizes, "filesystem": what}
            say(f"the stacker: {observed}; descriptors before {fds_before}, after the failures {fds_after}; "
                f"stack.size during them {sizes}")
            for line in self.run_lines(label):
                if any(t in line for t in ("Could not", "Stack updated", "crash", "Re-read")):
                    say(f"    {line}")
            self.show_logs(16)
            self.stacker_compare("full", observed)
        finally:
            self.teardown()
            undo()

    # -- the stacker as ALS (L23) -------------------------------------------------------------------

    @staticmethod
    def add_gaussians(frame, width, height, sources):
        """`frame` (pixels as numbers, row by row) with gaussians added: (x, y, flux, sigma) each, out to
        3.5 sigma; returned clipped to 16 bits."""
        frame = list(frame)
        for x, y, flux, sigma in sources:
            reach = int(3.5 * sigma) + 1
            norm = 2 * 3.141592653589793 * sigma * sigma
            for py in range(max(0, int(y) - reach), min(height, int(y) + reach + 1)):
                for px in range(max(0, int(x) - reach), min(width, int(x) + reach + 1)):
                    r2 = (px - x) ** 2 + (py - y) ** 2
                    frame[py * width + px] += flux / norm * 2.718281828459045 ** (-r2 / (2 * sigma * sigma))
        return [min(65535, max(0, int(round(v)))) for v in frame]

    @staticmethod
    def fits_constant(width, height, value, name):
        """A FITS file of unsigned 16-bit pixels, every one `value`: as fits_bytes(), made at once."""
        head = "".join(f"{k:<8}= {v:>20}".ljust(80) for k, v in (
            ("SIMPLE", "T"), ("BITPIX", "16"), ("NAXIS", "2"), ("NAXIS1", str(width)), ("NAXIS2", str(height)),
            ("BZERO", "32768"), ("BSCALE", "1"), ("OBJECT", f"'{name}'"))) + "END".ljust(80)
        head = head.ljust(-(-len(head) // 2880) * 2880).encode("ascii")
        body = (value - 32768).to_bytes(2, "big", signed=True) * (width * height)
        return head + body + b"\0" * (-len(body) % 2880)

    def stacker_session_pass(self, configuration, label, title):
        """A pass on a configuration of the stacker: its folder emptied, OST started, the stacker playing."""
        say(f"== the stacker: {title}")
        frames = self.stacker_frames()
        shutil.rmtree(frames, ignore_errors=True)
        os.makedirs(frames)
        ost = self.stacker_start(configuration, label, {"Stacker"})
        self.stacker_play(ost, label)
        self.wait_dump(ost, lambda: self.logged(label, "Watching folder for new frames"), 10)
        return ost, frames

    def stacker_restart_session(self, ost, label):
        """Stop, then play: a new session, its accumulator reset."""
        ost.set_value("Stacker", "actions", "stop", True)
        self.wait_dump(ost, lambda: self.dumped(ost, "Stacker", "status", "state") == "idle", 10)
        self.stacker_play(ost, label)

    def stacker_alignment_of(self, label, path):
        """How the alignment check of a frame matched it, read from its line: `point match` (the
        triangles reported as the subset's ratio against 1), `astroalign` (against 0), `triangles`
        (the triangles of either side), None without a line."""
        lines = self.stacker_lines_for(label, "Alignment check", path)
        if not lines:
            return None
        found = re.search(r"triangles (\d+) vs ref (\d+),", lines[-1])
        if found is None:
            return None
        return {"1": "point match", "0": "astroalign"}.get(found.group(2), "triangles")

    def stacker_detect(self):
        """OST on `stackfolder`: the stacker on the bench's folder, aligned (SEP). Two frames of the
        bench's field among diffuse blobs larger than its stars and fainter, placed anew in each frame
        (`stacker.detect`): the stars brightest by flux are the field's, the largest ovals the blobs'.
        `stack.size` after each, and the second frame's alignment."""
        cfg = self.expect["stacker"]["detect"]
        label = "stacker-detect"
        ost, frames = self.stacker_session_pass("stackfolder", label, "stars among larger, fainter blobs")
        field = self.expect["stacker"]["field"]
        width, height = field["size"]
        stars = self.star_field(field["seed"], field["stars"], width, height)
        sizes = []
        for name, dx, dy, seed in (("a.fits", 0, 0, 1), ("b.fits", 6, -4, 2)):
            rng = random.Random(1000 + seed)
            blobs = [(rng.uniform(20, width - 20), rng.uniform(20, height - 20), cfg["blob_flux"], cfg["blob_sigma"])
                     for _ in range(cfg["blobs"])]
            pixels = self.add_gaussians(self.star_frame(stars, width, height, dx, dy, seed), width, height, blobs)
            content = self.fits_bytes(width, height, pixels, (("OBJECT", f"'{name}'"),))
            sizes.append(self.stacker_put(ost, label, name, content, ("Stack updated",)))
        time.sleep(1)
        ost.close()
        b = os.path.join(frames, "b.fits")
        observed = {
            "stacked": sizes,
            "not_aligned": len(self.stacker_lines_for(label, "Could not align frame", b)),
            "aligned_by": self.stacker_alignment_of(label, b),
        }
        say(f"the stacker: {observed}")
        for line in self.stacker_lines_for(label, "Alignment check", b) + self.stacker_lines_for(label, "Could not align", b):
            say(f"    {line}")
        self.show_logs(12)
        self.stacker_compare("detect", observed)
        self.teardown()

    def stacker_match(self):
        """OST on `stackfolder`: the stacker on the bench's folder, aligned (SEP). Two frames of a field of
        stars of the same brightness, each star's flux drawn again in each frame (`stacker.match`): the
        ten brightest of a frame are not those of the other. `stack.size` after each, and how the
        second frame's alignment matched it."""
        cfg = self.expect["stacker"]["match"]
        label = "stacker-match"
        ost, frames = self.stacker_session_pass("stackfolder", label, "a field of stars of the same brightness")
        width, height = cfg["size"]
        rng = random.Random(cfg["seed"])
        places = [(rng.uniform(20, width - 20), rng.uniform(20, height - 20)) for _ in range(cfg["stars"])]
        sizes = []
        for name, dx, dy, seed in (("a.fits", 0, 0, 1), ("b.fits", 6, -4, 2)):
            draw = random.Random(2000 + seed)
            stars = [(x, y, cfg["flux"] * (1 + draw.gauss(0.0, cfg["flux_scatter"]))) for x, y in places]
            content = self.fits_bytes(width, height, self.star_frame(stars, width, height, dx, dy, seed),
                                      (("OBJECT", f"'{name}'"),))
            sizes.append(self.stacker_put(ost, label, name, content, ("Stack updated",)))
        time.sleep(1)
        ost.close()
        b = os.path.join(frames, "b.fits")
        observed = {
            "stacked": sizes,
            "not_aligned": len(self.stacker_lines_for(label, "Could not align frame", b)),
            "aligned_by": self.stacker_alignment_of(label, b),
        }
        say(f"the stacker: {observed}")
        for line in self.stacker_lines_for(label, "Alignment check", b) + self.stacker_lines_for(label, "Could not align", b):
            say(f"    {line}")
        self.show_logs(12)
        self.stacker_compare("match", observed)
        self.teardown()

    @staticmethod
    def bilinear_errors(pattern, width, height, raw, stack, border):
        """The largest gap, `border` pixels away from the edges, between each plane of `stack` (R, G, B)
        and the bilinear demosaic of the mosaic `raw` (`pattern`, its BAYERPAT): a sensel of the plane's
        colour as it is, the plane's colour elsewhere the mean of its nearest sensels of that colour
        (two, beside or above and below; four, around or across)."""
        def colour(x, y):
            return pattern[(y % 2) * 2 + (x % 2)]

        def at(x, y):
            return raw[y * width + x]
        plane = width * height
        worst = {}
        for n, c in enumerate("RGB"):
            gap = 0.0
            for y in range(border, height - border):
                for x in range(border, width - border):
                    site = colour(x, y)
                    if site == c:
                        want = at(x, y)
                    elif c == "G":
                        want = (at(x - 1, y) + at(x + 1, y) + at(x, y - 1) + at(x, y + 1)) / 4
                    elif site == "G":
                        if colour(x + 1, y) == c:
                            want = (at(x - 1, y) + at(x + 1, y)) / 2
                        else:
                            want = (at(x, y - 1) + at(x, y + 1)) / 2
                    else:
                        want = (at(x - 1, y - 1) + at(x + 1, y - 1) + at(x - 1, y + 1) + at(x + 1, y + 1)) / 4
                    gap = max(gap, abs(stack[n * plane + y * width + x] - want))
            worst[c] = round(gap, 3)
        return worst

    @staticmethod
    def superpixel_errors(pattern, width, height, raw, stack):
        """The largest gap between each plane of `stack`, half the mosaic's size, and the superpixel of
        the mosaic `raw`: per 2 × 2 block, its R, the mean of its two G, its B."""
        half_w, half_h = width // 2, height // 2
        plane = half_w * half_h
        worst = {}
        for n, c in enumerate("RGB"):
            gap = 0.0
            for y in range(half_h):
                for x in range(half_w):
                    values = [raw[(2 * y + i // 2) * width + 2 * x + i % 2] for i in range(4) if pattern[i] == c]
                    gap = max(gap, abs(stack[n * plane + y * half_w + x] - sum(values) / len(values)))
            worst[c] = round(gap, 4)
        return worst

    def stacker_debayer(self):
        """OST on `stackplain`: the stacker on the bench's folder, not aligned. A colour frame of the bench
        (`stacker.debayer`: its BAYERPAT, its sensels drawn at random) stacked alone: the stack against
        the bilinear demosaic of its mosaic. Then a new session with the property debayer.superpixel set:
        the stack against its superpixel."""
        cfg = self.expect["stacker"]["debayer"]
        label = "stacker-debayer"
        ost, frames = self.stacker_session_pass("stackplain", label, "a colour frame, bilinear then superpixel")
        width, height = cfg["frame"]
        pattern = cfg["pattern"]
        rng = random.Random(cfg["seed"])
        raw = [rng.randint(500, 40000) for _ in range(width * height)]
        content = self.fits_bytes(width, height, raw, (("OBJECT", "'colour'"), ("BAYERPAT", f"'{pattern}'")))
        property_before = {e: self.dumped(ost, "Stacker", "debayer", e) for e in ("bilinear", "superpixel")}
        stack = os.path.join(self.run_dir, "media", "Stacker_stack.fits")

        def stacked(name):
            saved = len(self.log_lines(label, "Re-read saved stack"))
            size = self.stacker_put(ost, label, name, content, ("Stack updated",))
            self.wait_dump(ost, lambda: len(self.log_lines(label, "Re-read saved stack")) > saved, 30)
            return size, self.fits_read(stack)

        size_bilinear, (cards, data) = stacked("colour-1.fits")
        bilinear = None
        if cards and cards.get("NAXIS") == "3" and data is not None and int(cards["NAXIS1"]) == width:
            bilinear = self.bilinear_errors(pattern, width, height, raw, data, cfg["border"])
        shape_bilinear = [cards.get(k) for k in ("NAXIS1", "NAXIS2", "NAXIS3")] if cards else None
        ost.set_value("Stacker", "actions", "stop", True)
        self.wait_dump(ost, lambda: self.dumped(ost, "Stacker", "status", "state") == "idle", 10)
        ost.set_value("Stacker", "debayer", "superpixel", True)
        set_superpixel = self.wait_dump(ost, lambda: self.dumped(ost, "Stacker", "debayer", "superpixel") is True, 10)
        self.stacker_play(ost, label)
        size_superpixel, (cards, data) = stacked("colour-2.fits")
        superpixel = None
        if cards and cards.get("NAXIS") == "3" and data is not None and int(cards["NAXIS1"]) == width // 2:
            superpixel = self.superpixel_errors(pattern, width, height, raw, data)
        shape_superpixel = [cards.get(k) for k in ("NAXIS1", "NAXIS2", "NAXIS3")] if cards else None
        ost.close()
        tolerance = cfg["tolerance_adu"]
        observed = {
            "property": property_before,
            "bilinear": {"stacked": size_bilinear, "shape": shape_bilinear,
                         "as_bilinear": bilinear is not None and max(bilinear.values()) <= tolerance},
            "superpixel": {"set": set_superpixel, "stacked": size_superpixel, "shape": shape_superpixel,
                           "as_superpixel": superpixel is not None and max(superpixel.values()) <= tolerance},
        }
        self.observed["stacker:debayer:gaps"] = {"bilinear": bilinear, "superpixel": superpixel}
        say(f"the stacker: {observed}; the largest gaps per plane, bilinear {bilinear}, superpixel {superpixel}")
        self.show_logs(12)
        self.stacker_compare("debayer", observed)
        self.teardown()

    def stack_watcher(self, path):
        """A thread that notes each new stack file at `path` (its inode and date) with the bench's time,
        every 10 ms; returns (the list of notes, a function that stops it)."""
        seen, stop = [], threading.Event()

        def look():
            last = None
            while not stop.wait(0.01):
                try:
                    st = os.stat(path)
                except OSError:
                    continue
                now = (st.st_ino, st.st_mtime_ns)
                if now != last:
                    seen.append(time.monotonic())
                    last = now
        thread = threading.Thread(target=look, daemon=True)
        thread.start()

        def end():
            stop.set()
            thread.join(5)
        return seen, end

    def stacker_frames_in(self, path, step):
        """How many frames of values step, 2 × step... a stack of constant frames holds: its mean
        is step × (n + 1) / 2. None when it is no such stack."""
        cards, data = self.fits_read(path)
        if not cards or data is None or not len(data):
            return None
        return int(round(2 * data[0] / step - 1))

    def stacker_save(self):
        """OST on `stackplain`: the stacker on the bench's folder, not aligned. Frames of the same
        constant value each, faster than 1.5 s apart (`stacker.save`): the stack's saves, noted by the
        bench as the file changes, and the delay of the last after the last frame stacked. Then two
        frames more, and Stop as soon as they are stacked: the stack file, once saved, holds every
        frame (frame n of value n × step: the stack's mean says how many)."""
        cfg = self.expect["stacker"]["save"]
        label = "stacker-save"
        ost, frames = self.stacker_session_pass("stackplain", label, "a few frames, then a stop")
        width, height = cfg["frame"]
        step = cfg["step"]
        ost.watch("Stacker", "stack", "size")
        stack = os.path.join(self.run_dir, "media", "Stacker_stack.fits")
        seen, end = self.stack_watcher(stack)
        sizes = ost.history[("Stacker", "stack", "size")]

        def put(n):
            path = os.path.join(frames, f"save-{n:02d}.fits")
            with open(path + ".part", "wb") as f:
                f.write(self.fits_constant(width, height, n * step, f"save-{n}"))
            os.rename(path + ".part", path)

        def stacked_at(count):
            return next((t for t, v in sizes if v == count), None)
        try:
            first = cfg["frames"]
            for n in range(1, first + 1):
                put(n)
                ost.pump(cfg["interval_s"])
            ost.pump(30, lambda: stacked_at(first) is not None)
            ost.pump(cfg["quiet_wait_s"])
            last_stacked = stacked_at(first)
            saves = list(seen)
            # Two frames more, and Stop once they are stacked, before the stage's quiet delay.
            for n in range(first + 1, first + 3):
                put(n)
                ost.pump(cfg["interval_s"])
            ost.pump(30, lambda: stacked_at(first + 2) is not None)
            ost.set_value("Stacker", "actions", "stop", True)
            stopped_at = time.monotonic()
            ost.pump(cfg["quiet_wait_s"])
        finally:
            end()
        ost.close()
        delay = round(saves[-1] - last_stacked, 2) if saves and last_stacked is not None else None
        low, high = cfg["quiet_bound_s"]
        in_file = self.stacker_frames_in(stack, step)
        observed = {
            "saves": len(saves),
            "quiet_save_within_bound": delay is not None and low <= delay <= high,
            "saved_after_stop": any(t > stopped_at for t in seen),
            "frames_in_file_after_stop": in_file,
        }
        self.observed["stacker:save:measured"] = {"save_times": [round(t - saves[0], 2) for t in seen] if saves else [],
                                                  "quiet_delay_s": delay}
        say(f"the stacker: {observed}; the last save {delay} s after the last frame stacked; "
            f"the saves at {self.observed['stacker:save:measured']['save_times']} s")
        self.show_logs(16)
        self.stacker_compare("save", observed)
        self.teardown()

    def stacker_result(self):
        """OST on `stackplain`: the stacker on the bench's folder, not aligned. The align+stack stage held
        (the thread of its StackWorker stopped) while frames wait for it, then let go: the results it
        hands to the post-processing (`status.postqueue` going up, in its events). Then a new session,
        frames waiting the same way, and Stop as soon as a few are stacked: the stack file, once saved,
        holds every frame stacked (frame n of value n × step)."""
        cfg = self.expect["stacker"]["result"]
        label = "stacker-result"
        ost, frames = self.stacker_session_pass("stackplain", label, "frames waiting for align+stack")
        width, height = cfg["frame"]
        step = cfg["step"]
        count = cfg["frames"]
        for element in ("alignqueue", "postqueue"):
            ost.watch("Stacker", "status", element)
        ost.watch("Stacker", "stack", "size")
        pid = self.stacker_worker_pid()
        tids = thread_ids(pid, "StackWorker") if pid else []
        if len(tids) != 1:
            raise RuntimeError(f"worker:Stacker {pid}: {len(tids)} thread(s) named StackWorker")
        history = ost.history
        stack = os.path.join(self.run_dir, "media", "Stacker_stack.fits")

        def queued_then_released(prefix):
            """Frames 1..count put while the stage is held, until they all wait; then the stage let go."""
            holder = ThreadHolder(tids[0])
            if holder.error:
                raise RuntimeError(f"the align+stack stage could not be held: {holder.error}")
            try:
                for n in range(1, count + 1):
                    path = os.path.join(frames, f"{prefix}-{n:02d}.fits")
                    with open(path + ".part", "wb") as f:
                        f.write(self.fits_constant(width, height, n * step, f"{prefix}-{n}"))
                    os.rename(path + ".part", path)
                ost.pump(30, lambda: any(v == count for _, v in history[("Stacker", "status", "alignqueue")]))
            finally:
                holder.release()
            return time.monotonic()

        def rises(element, since):
            values = [v for t, v in history[("Stacker", "status", element)] if t >= since]
            return sum(1 for a, b in zip([0] + values, values) if isinstance(b, int) and b > 0 and not (isinstance(a, int) and a > 0))

        released = queued_then_released("held")
        ost.pump(30, lambda: any(v == count for t, v in history[("Stacker", "stack", "size")] if t >= released))
        ost.pump(2.0)
        results = rises("postqueue", released)
        stacked = max([v for t, v in history[("Stacker", "stack", "size")] if t >= released] or [None])

        # A new session, frames waiting, Stop as soon as a few are stacked.
        self.stacker_restart_session(ost, label)
        ost.pump(cfg["quiet_wait_s"])
        released = queued_then_released("stop")
        ost.pump(30, lambda: any(isinstance(v, int) and v >= cfg["stop_after"]
                                 for t, v in history[("Stacker", "stack", "size")] if t >= released))
        ost.set_value("Stacker", "actions", "stop", True)
        ost.pump(cfg["quiet_wait_s"])
        ost.close()
        after = [v for t, v in history[("Stacker", "stack", "size")] if t >= released]
        before_reset = after[:after.index(0)] if 0 in after else after
        last_size = max(before_reset or [None], key=lambda v: v or 0)
        in_file = self.stacker_frames_in(stack, step)
        observed = {
            "stacked": stacked,
            "results_within_bound": results <= cfg["results_bound"],
            "stop": {"every_stacked_frame_in_file": last_size is not None and in_file == last_size},
        }
        self.observed["stacker:result:measured"] = {"results": results, "stacked_at_stop": last_size,
                                                    "frames_in_file": in_file}
        say(f"the stacker: {observed}; {results} result(s) handed to the post-processing for {stacked} frame(s) "
            f"stacked back to back; at the stop {last_size} frame(s) stacked, {in_file} in the stack file")
        self.show_logs(16)
        self.stacker_compare("result", observed)
        self.teardown()

    def stacker_poll(self):
        """OST on `stackplain`: the stacker on the bench's folder, not aligned. The property input.pollms
        (the period of the file size check) as the dump gives it; three frames of the field stacked;
        then a new session with input.pollms at `stacker.poll.set_ms`, the same three frames: the same
        stack, pixel for pixel."""
        cfg = self.expect["stacker"]["poll"]
        label = "stacker-poll"
        ost, frames = self.stacker_session_pass("stackplain", label, "the period of the file size check")
        stack = os.path.join(self.run_dir, "media", "Stacker_stack.fits")
        default = self.dumped(ost, "Stacker", "input", "pollms")
        contents = [self.stacker_folder_frame(f"p{n}.fits", dx, dy, seed)
                    for n, (dx, dy, seed) in enumerate(((0, 0, 1), (6, -4, 2), (-3, 5, 3)))]

        def session(prefix):
            saved = len(self.log_lines(label, "Re-read saved stack"))
            sizes = [self.stacker_put(ost, label, f"{prefix}-{n}.fits", c, ("Stack updated",)) for n, c in enumerate(contents)]
            self.wait_dump(ost, lambda: len(self.log_lines(label, "Re-read saved stack")) > saved, 30)
            ost.pump(cfg["quiet_wait_s"])
            return sizes, self.fits_read(stack)[1]

        sizes_default, pixels_default = session("default")
        ost.set_value("Stacker", "actions", "stop", True)
        self.wait_dump(ost, lambda: self.dumped(ost, "Stacker", "status", "state") == "idle", 10)
        ost.set_value("Stacker", "input", "pollms", cfg["set_ms"])
        self.wait_dump(ost, lambda: self.dumped(ost, "Stacker", "input", "pollms") == cfg["set_ms"], 10)
        set_ms = self.dumped(ost, "Stacker", "input", "pollms")
        self.stacker_play(ost, label)
        sizes_set, pixels_set = session("set")
        ost.close()
        observed = {
            "default_ms": default,
            "set_ms": set_ms,
            "stacked": [sizes_default, sizes_set],
            "same_stack": pixels_default is not None and pixels_set is not None and list(pixels_default) == list(pixels_set),
        }
        say(f"the stacker: {observed}")
        self.show_logs(12)
        self.stacker_compare("poll", observed)
        self.teardown()

    def stacker(self, passes):
        for name in passes:
            try:
                {"camera": self.stacker_camera, "stop": self.stacker_stop, "dark": self.stacker_dark_pass,
                 "crop": self.stacker_crop, "burst": self.stacker_burst, "raise": self.stacker_raise,
                 "indi": self.stacker_indi, "full": self.stacker_full, "detect": self.stacker_detect,
                 "match": self.stacker_match, "debayer": self.stacker_debayer, "save": self.stacker_save,
                 "result": self.stacker_result, "poll": self.stacker_poll}[name]()
            except Exception as e:  # a pass that breaks is a failure, the others still run
                self.failures.append(f"stacker:{name}: {e!r}")
                self.show_log(f"stacker-{name}" if name != "camera" else "stacker")
                self.teardown()

    # -- 11. the masters, each in its worker, and their delays (#456) ------------------------------

    def seed_masters(self, cur, profile, put):
        """The masters' configurations, from OST's own simulator demo `d1` (src/db.sql): `masters`, the
        sequencer, the guider, the focus module, the navigator, the planner and the inspector, under
        `d1`'s labels and with its eight simulators (the planner's delay keeps its default there: the
        part `plandelays` sets the bench's); `park`, parkmanager alone, with the mount, the dome,
        the weather and the GPS. OST's profiles are taken as they are, but the bench's own: the
        sequencer's (one per thing played, from OST's `SHO`), the planner's (from `demo-cassiopee`, every
        target visible, an empty planning) and parkmanager's (from `default`, its rules set)."""

        def element(values, prop, elt, value):
            values["p"].setdefault(prop, {}).setdefault("e", {}).setdefault(elt, {})["value"] = value

        delays = self.expect["masters"]["bench_delays"]
        # The sequencer's profiles, each OST's `SHO` with: no cooling, no settle, no refocus on the HFR,
        # and what it plays. Its sequence's rows are (count, exposure, filter).
        common = {("parameters", "enablecooling"): False, ("guideparameters", "guidingsettletime"): 0,
                  ("focusparameters", "hfrthreshold"): 0, ("focusparameters", "autofocusonfilterchange"): False,
                  ("guideparameters", "useguiding"): False, ("guideparameters", "rmsthreshold"): 0}
        sequencer = {
            # the focus on the first line: the profile `LRGB` loaded on the focus module, then autofocus
            "bfocus": ({("focusparameters", "autofocusonfilterchange"): True}, (1, 2, 1)),
            # guiding: the profile `guide-1s` loaded on the guider, then guide; an RMS threshold any
            # guiding exceeds, for the guider's abort and the sequencer's reset then guide
            "bguide": ({("guideparameters", "useguiding"): True, ("guideparameters", "rmsthreshold"): 0.01},
                       (3, 5, 1)),
            # guiding with the bench's delay on WaitGuide (L6.3)
            "bwait": ({("guideparameters", "useguiding"): True,
                       ("guideparameters", "guidetimeout"): delays["guidetimeout"]}, (1, 5, 1)),
            # guiding without a delay on WaitGuide (0 waits for ever): the part `heartbeat`, whose sequence ends only on
            # its guider's disappearance once killed as frozen (L6.8, L6.5)
            "bbeat": ({("guideparameters", "useguiding"): True, ("guideparameters", "guidetimeout"): 0}, (1, 5, 1)),
            # a Light frame, its stars detected, with the bench's delay on FindingStars (L6.3)
            "bstars": ({("parameters", "findstarstimeout"): delays["findstarstimeout"]}, (1, 1, 1)),
            # what the planner's line starts: three exposures of 5 s
            "bplan": ({}, (3, 5, 1)),
            # the part `ondemand`: an autofocus the simulators can finish (the focus profile `bsharp`, its
            # sharpness in place of the stars, which too few of the simulator's survive defocus), then poses
            # long enough that the focus rests while the sequence still runs: 6 of 3 s, the part puts the
            # simulator's time factor at 1 once the focus has done
            "bodfocus": ({("focusparameters", "autofocusonfilterchange"): True, ("focusparameters", "focusprofile"): "bsharp"},
                         (6, 3, 1)),
        }
        for name, (settings, row) in sequencer.items():
            values = profile("Sequencer", "SHO")
            for (prop, elt), value in {**common, **settings}.items():
                element(values, prop, elt, value)
            headers = values["p"]["sequence"]["gridheaders"]
            values["p"]["sequence"]["grid"] = [[dict(zip(("count", "exposure", "filter"), row))[h] for h in headers]]
            put("Sequencer", name, values)
        values = profile("Focus", "LRGB")
        element(values, "parameters", "usesharpness", True)
        put("Focus", "bsharp", values)
        values = profile("Planner", "demo-cassiopee")
        element(values, "visibility", "minelevation", -90)
        element(values, "visibility", "moonilluminationthreshold", 100)
        values["p"]["planning"]["grid"] = []
        put("Planner", "bench", values)
        values = profile("Parkmanager", "default")
        for prop, elt, value in (("timerules", "fixed", False), ("timerules", "duskdawn", False),
                                 ("timerules", "anytime", True), ("weatherrules", "mustbeok", True),
                                 ("weatherrules", "disabled", False)):
            element(values, prop, elt, value)
        put("Parkmanager", "bench", values)
        # The part `poses`: allsky on the CCD simulator, with the inspector's optic (the focal length its
        # capture gives the camera); OST has no profile of it.
        values = {"p": {"devices": {"e": {"camera": {"value": CAMERA}}}, "optic": profile("Inspector", "default")["p"]["optic"]}}
        put("Allsky", "poses", values)
        # The part `slaves`: the navigator's and parkmanager's `bench` without their slaves, which their
        # defaults then give (L1.8).
        for moduletype in ("Navigator", "Parkmanager"):
            values = profile(moduletype, "bench")
            values["p"].pop("slaves", None)
            put(moduletype, "noslaves", values)
        masters = ((SEQUENCER, "Sequencer", "bplan"), (GUIDER, "Guider", "guide-3s"), (FOCUS, "Focus", "SHO"),
                   (NAVIGATOR, "Navigator", "default"), (PLANNER, "Planner", "bench"), (INSPECTOR, "Inspector", "default"))
        poses = ((SEQUENCER, "Sequencer", "bstars"), (GUIDER, "Guider", "guide-3s"), (FOCUS, "Focus", "SHO"),
                 (NAVIGATOR, "Navigator", "default"), (INSPECTOR, "Inspector", "default"),
                 (self.expect["poses"]["allsky"], "Allsky", "poses"))
        for conf, modules, drivers in (
                ("poses", poses, MASTER_DRIVERS),
                ("slaves", (("Navigator", "Navigator", "noslaves"), ("Parkmanager", "Parkmanager", "noslaves"),
                            ("Planner", "Planner", "bench")), ()),
                ("masters", masters, MASTER_DRIVERS),
                # the part `stars`: the modules that extract stars from the CCD's frames
                ("stars", ((SEQUENCER, "Sequencer", "bstars"), (FOCUS, "Focus", "SHO"),
                           (INSPECTOR, "Inspector", "default")), MASTER_DRIVERS),
                # the part `preview`: the modules that decode their frames without their preview
                # when it is off (the lot L12)
                ("preview", ((FOCUS, "Focus", "SHO"), (NAVIGATOR, "Navigator", "default"),
                             (INSPECTOR, "Inspector", "default")), MASTER_DRIVERS),
                # the part `relay`: the same and the monitor, on OST's own profile
                ("relay", masters + ((MONITOR, "Monitor", "default"),), MASTER_DRIVERS),
                ("park", ((PARKMANAGER, "Parkmanager", "bench"),),
                 ("Telescope Simulator", "Dome Simulator", "Weather Simulator", "GPS Simulator"))):
            cur.execute("DELETE FROM CONFIGURATIONS WHERE CONFIGNAME=?", (conf,))
            cur.execute("DELETE FROM INDICONFIGURATIONS WHERE CONFIGNAME=?", (conf,))
            for label, moduletype, prof in modules:
                cur.execute("INSERT INTO CONFIGURATIONS VALUES (?, ?, ?, ?)", (conf, label, moduletype, prof))
            for driver in drivers:
                cur.execute("INSERT INTO INDICONFIGURATIONS VALUES (?, ?)", (conf, driver))

    @staticmethod
    def seed_m6(cur):
        """The configurations of the measure M6, each with the eight simulators of OST's demo `d1`, so
        that every configuration has the same INDI side: `m6-<module>`, one module alone; `m6-all`,
        the fifteen; `m6-core`, no module, its drivers only (OST finds no module in it and loads no
        driver: the measure loads them by `YK`, as the front's INDI panel does); M8's `m8-<step>`,
        the modules of each step of M8_STEPS; `links`, the modules the job builds (LINKS_MODULES)."""
        for conf, modules in ((f"m6-{name}", (M6_MODULES[name],)) for name in M6_MODULES):
            cur.execute("DELETE FROM CONFIGURATIONS WHERE CONFIGNAME=?", (conf,))
            for label, moduletype, prof in modules:
                cur.execute("INSERT INTO CONFIGURATIONS VALUES (?, ?, ?, ?)", (conf, label, moduletype, prof))
        # The configuration `focus-sequencer` of M6, a sequencer and a focus, the one marked by M6 itself.
        cur.execute("DELETE FROM CONFIGURATIONS WHERE CONFIGNAME='m6-focus-sequencer'")
        for row in ((SEQUENCER, "Sequencer", "bstars"), (FOCUS, "Focus", "SHO")):
            cur.execute("INSERT INTO CONFIGURATIONS VALUES (?, ?, ?, ?)", ("m6-focus-sequencer", *row))
        cur.execute("DELETE FROM CONFIGURATIONS WHERE CONFIGNAME IN ('m6-all', 'm6-core')")
        for label, moduletype, prof in M6_MODULES.values():
            cur.execute("INSERT INTO CONFIGURATIONS VALUES (?, ?, ?, ?)", ("m6-all", label, moduletype, prof))
        for step, names in M8_STEPS.items():
            cur.execute("DELETE FROM CONFIGURATIONS WHERE CONFIGNAME=?", (f"m8-{step}",))
            for name in names:
                cur.execute("INSERT INTO CONFIGURATIONS VALUES (?, ?, ?, ?)", (f"m8-{step}", *M6_MODULES[name]))
        cur.execute("DELETE FROM CONFIGURATIONS WHERE CONFIGNAME='links'")
        for name in LINKS_MODULES:
            cur.execute("INSERT INTO CONFIGURATIONS VALUES (?, ?, ?, ?)", ("links", *M6_MODULES[name]))
        for conf in ("m6-core", "m6-all", "m6-focus-sequencer", *(f"m6-{name}" for name in M6_MODULES),
                     *(f"m8-{step}" for step in M8_STEPS), "links"):
            cur.execute("DELETE FROM INDICONFIGURATIONS WHERE CONFIGNAME=?", (conf,))
            for driver in MASTER_DRIVERS:
                cur.execute("INSERT INTO INDICONFIGURATIONS VALUES (?, ?)", (conf, driver))

    def run_log(self, mark=0):
        """OST's own lines of the run's ostserver logs, every pass of the run in the order it started
        (`self.passes`), from line `mark` on; the lines of an isolated module carry its label."""
        lines = []
        for label in self.passes:
            try:
                with open(os.path.join(self.run_dir, f"ostserver-{label}.log"), errors="replace") as f:
                    lines += [line.rstrip() for line in f if "[indiserver]" not in line]
            except OSError:
                pass
        return lines[mark:]

    def wait_log(self, ost, mark, *texts, seconds=60):
        """Pumps `ost` until a line after `mark` has each of `texts`, up to `seconds`; returns it or None."""
        def found():
            return next((line for line in self.run_log(mark) if all(t in line for t in texts)), None)
        self.wait_dump(ost, lambda: found() is not None, seconds) if ost is not None else None
        return found()

    def wait_log_quiet(self, ost, mark, *texts, seconds=60):
        """As wait_log, but reading the log every 20 ms, nothing sent to OST (the client `ost` is left
        unread meanwhile: its messages wait in its socket)."""
        deadline = time.monotonic() + seconds
        while time.monotonic() < deadline:
            line = next((line for line in self.run_log(mark) if all(t in line for t in texts)), None)
            if line is not None:
                return line
            time.sleep(0.02)
        return None

    @staticmethod
    def index(lines, *texts):
        return next((i for i, line in enumerate(lines) if all(t in line for t in texts)), None)

    def start_masters(self, conf, label, prefix=(), bindir=None, extra=(), part=None):
        """ostserver on a masters' configuration, until each of its modules is in the dump and each of
        its devices connected; returns a connected client. `part` given (`park`): its client kept
        (connect_kept()), each attente journaled, its limit the part's `wait_s`, and no settle after:
        the part waits for what its next order needs."""
        self.passes = [label]
        self.start_ostserver(conf, label, prefix, bindir, extra=extra)
        if part is None:
            ost = self.connect(60)
            wait = lambda what, limit, until: until()  # noqa: E731
        else:
            limit = self.expect[part]["wait_s"]
            ost = self.timed(part, f"a client's dump ({label})", limit, lambda: self.connect_kept(limit))
            wait = lambda what, _, until: self.timed(part, f"{what} ({label})", limit, until)  # noqa: E731
        want = set(self.expect[conf if conf in self.expect else "masters"]["modules"]) - {"GlobalDatastore"}
        if ost is None or not wait("the modules in the dump", 90,
                                   lambda: self.wait_dump(ost, lambda: want <= set(ost.modules or []), 90 if part is None else limit)):
            self.show_log(label)
            raise RuntimeError(f"OST on `{conf}` lacks {sorted(want - set(ost.modules or [])) if ost else want}")
        devices = MASTER_DRIVERS if conf in ("masters", "poses", "stars", "preview") else self.expect["park"]["devices"]
        if not wait("the devices connected", 90,
                    lambda: self.wait_dump(ost, lambda: all(device_connected(d) for d in devices), 90 if part is None else limit)):
            self.show_log(label)
            raise RuntimeError(f"on `{conf}`, not connected: {[d for d in devices if not device_connected(d)]}")
        if part is None:
            time.sleep(self.expect["settle_before_kill_s"])
        return ost

    def load_profile(self, ost, module, name, prop, elt, value):
        """PL of `module`'s profile `name`, as the front loads one, until its `prop.elt` is `value`."""
        ost.send({"PL": {"m": {module: {"profile": name}}}})
        if not self.wait_dump(ost, lambda: self.dumped(ost, module, prop, elt) == value, 20):
            raise RuntimeError(f"{module}'s profile {name} not applied ({prop}.{elt} is "
                               f"{self.dumped(ost, module, prop, elt)}, not {value})")

    def signals(self, ost, module):
        ost.dump(10.0)
        body = ost.last_dump.get("m", {}).get(module, {}) if isinstance(ost.last_dump, dict) else {}
        try:
            return {e: v.get("value") for e, v in body["p"]["signals"]["e"].items()}
        except (KeyError, TypeError, AttributeError):
            return {}

    def stop_sequence(self, ost):
        ost.set_value(SEQUENCER, "actions", "abortsequence", True)
        self.wait_dump(ost, lambda: self.signals(ost, SEQUENCER).get("statedescription") in ("ready", "error"), 30)
        ost.pump(2.0)

    def fifo(self):
        """OST on `masters` (d1's eight simulators), indiserver delaying each opening of its FIFO but the first
        by `reopen_ms` (tests/fifo_reopen_delay.c, preloaded by an `indiserver` first on ostserver's PATH, which
        runs the system's). indiserver closes its FIFO and opens it again each time it reads an end of file there,
        each time its last writer closes it; in between the FIFO has no reader, for microseconds, which the delay
        holds open (the lot L4, L4.7, #617). Read: the devices not connected within `wait_s` (start_masters()'s
        90 s), the commands ostserver could not write (« FIFO not available »), the times indiserver opened its
        FIFO again."""
        cfg = self.expect["fifo"]
        say("== indiserver's FIFO, the gap after each of its ends of file held open")
        self.fresh_run("fifo")
        self.teardown()
        shim = os.path.join(self.run_dir, "fifo_reopen_delay.so")
        subprocess.run(["cc", "-shared", "-fPIC", "-o", shim, os.path.join(self.bench, "tests", "fifo_reopen_delay.c"),
                        "-ldl"], check=True)
        real = shutil.which("indiserver", path=self.env.get("PATH"))
        wrap = os.path.join(self.run_dir, "fifo-bin")
        os.makedirs(wrap)
        with open(os.path.join(wrap, "indiserver"), "w") as f:
            f.write(f"#!/bin/sh\nLD_PRELOAD={shim} OST_BENCH_FIFO={FIFO} OST_BENCH_FIFO_REOPEN_MS={cfg['reopen_ms']} "
                    f"exec {real} \"$@\"\n")
        os.chmod(os.path.join(wrap, "indiserver"), 0o755)
        env = self.env
        self.env = dict(env, PATH=f"{wrap}:{env.get('PATH', '')}")
        try:
            self.start_ostserver("masters", "fifo")
        finally:
            self.env = env
        ost = self.connect(60)
        if ost is not None:
            self.timed("fifo", "the devices connected", cfg["wait_s"], lambda: self.wait_dump(
                ost, lambda: all(device_connected(d) for d in MASTER_DRIVERS), cfg["wait_s"]))
        observed = {"protocol": ost is not None,
                    "not_connected": [d for d in MASTER_DRIVERS if not device_connected(d)],
                    "fifo_unavailable": self.logged_count("fifo", "FIFO not available"),
                    "reopened": self.logged_count("fifo", "ost-bench-fifo: indiserver opens its FIFO again")}
        say(f"fifo: indiserver's openings of its FIFO after the first delayed {cfg['reopen_ms']} ms: the devices not "
            f"connected {observed['not_connected']}; « FIFO not available » {observed['fifo_unavailable']} times; "
            f"indiserver opened its FIFO again {observed['reopened']} times")
        if observed["not_connected"] or observed["fifo_unavailable"]:
            self.show_log("fifo")
        if ost is not None:
            ost.close()
        self.observed["fifo"] = observed
        for key, want in cfg.items():
            if key not in ("reopen_ms", "wait_s") and observed.get(key) != want:
                self.failures.append(f"fifo: {key} is {observed.get(key)}, expectations.json says {want}")
        self.teardown()

    def gotoend(self):
        """OST on `masters` (d1's eight simulators), the telescope's driver behind a relay of the bench
        (tests/stale_position.py, an `indi_simulator_telescope` first on ostserver's PATH, which indiserver
        inherits): before each goto it hands the driver, the relay sends again the driver's last position, the
        mount at rest, as one the driver sent on its period between the goto and its reading of it (the lot
        L1, L1.10, #617). The navigator's goto 3 h and 20 degrees away; read: whether the copy was sent, whether
        the mount was seen Busy, whether the navigator logged its « Slew finished », and how many of the
        driver's Busy positions came after that line, its end of the goto."""
        cfg = self.expect["gotoend"]
        say("== the navigator's goto, the mount's position at rest sent again after it")
        self.fresh_run("gotoend")
        self.teardown()
        record = os.path.join(self.run_dir, "stale_position.record")
        real = shutil.which(MOUNT_DRIVER, path=self.env.get("PATH"))
        wrap = os.path.join(self.run_dir, "gotoend-bin")
        os.makedirs(wrap)
        with open(os.path.join(wrap, MOUNT_DRIVER), "w") as f:
            f.write(f"#!/bin/sh\nexec python3 -I {os.path.join(self.bench, 'tests', 'stale_position.py')} {record} {real} "
                    f"\"$@\"\n")
        os.chmod(os.path.join(wrap, MOUNT_DRIVER), 0o755)
        env = self.env
        self.env = dict(env, PATH=f"{wrap}:{env.get('PATH', '')}")
        try:
            ost = self.start_masters("masters", "gotoend")
        finally:
            self.env = env
        start = ost.wait_mount(NAVIGATOR, 30)
        ra, dec = ((start[0] + 3.0) % 24.0, start[1] + 20.0 if start[1] < 50.0 else start[1] - 20.0) if start else (3.0, 40.0)
        for elt, value in (("targetname", "ost-bench-gotoend"), ("targetra", ra), ("targetde", dec)):
            ost.set_value(NAVIGATOR, "target", elt, value)
        ost.pump(2.0)
        mark = len(self.run_log())
        ost.set_value(NAVIGATOR, "actions", "gototarget", True)
        finished = self.wait_log(ost, mark, f"[{NAVIGATOR}]", "Slew finished", seconds=cfg["wait_s"])
        ost.wait_idle(NAVIGATOR, "gototarget", cfg["wait_s"])
        stamp = re.search(r"\[(\d{4}-\d\d-\d\d \d\d:\d\d:\d\d\.\d+)\]", finished or "")
        finished_at = datetime.datetime.strptime(stamp[1], "%Y-%m-%d %H:%M:%S.%f").timestamp() if stamp else None
        events = []
        try:
            with open(record) as f:
                events = [line.split() for line in f if line.strip()]
        except OSError:
            pass
        busy = [float(e[0]) for e in events if e[1:] == ["set", "Busy"]]
        stale = [e[2] for e in events if e[1] == "stale"]
        observed = {"protocol": ost is not None, "stale_sent": bool(stale), "busy_seen": bool(busy),
                    "finished": finished is not None,
                    "busy_after_finished": sum(t > finished_at for t in busy) if finished_at is not None else None}
        say(f"gotoend: the goto from {start} to {(ra, dec)}; the copies of the position at rest sent before it, their "
            f"states {stale}; the driver's Busy positions {len(busy)}, {observed['busy_after_finished']} after the "
            f"navigator's « {finished} »")
        if observed["busy_after_finished"] or not observed["finished"]:
            self.show_log("gotoend")
        ost.close()
        self.observed["gotoend"] = dict(observed, stale_states=stale)
        for key, want in cfg.items():
            if key != "wait_s" and observed.get(key) != want:
                self.failures.append(f"gotoend: {key} is {observed.get(key)}, expectations.json says {want}")
        self.teardown()

    def logged_count(self, label, text):
        """How many lines of ostserver's log of the pass have `text`."""
        try:
            with open(os.path.join(self.run_dir, f"ostserver-{label}.log"), errors="replace") as f:
                return sum(text in line for line in f)
        except OSError:
            return 0

    def masters(self):
        """OST on `masters` (OST's demo d1): each module in a worker of its own; the delays L6.3 and L6.4
        add, in the dump; then the chains between modules the base delivered in the sender's stack
        (O-019), each played with its slave in its worker and judged by a value."""
        cfg = self.expect["masters"]
        say("== the masters, each in its worker, and their chains of requests (O-019)")
        self.fresh_run("masters")
        self.teardown()
        ost = self.start_masters("masters", "masters")
        alive = processes()
        observed = {"modules": sorted(ost.modules or []),
                    "workers": sorted(n for n in alive if n.startswith("worker:")),
                    "delays": {"guidetimeout": self.dumped(ost, SEQUENCER, "guideparameters", "guidetimeout"),
                               "findstarstimeout": self.dumped(ost, SEQUENCER, "parameters", "findstarstimeout"),
                               "slavetimeout": self.dumped(ost, PLANNER, "slaves", "slavetimeout")}}
        say(f"masters: modules {observed['modules']}, workers {observed['workers']}; the delays in the dump "
            f"{observed['delays']}")

        # planner.cpp, proceedToSlew: the navigator's target (RA, DEC, name) set, the sequencer's profile
        # and object, then the navigator's goto. Played first: it takes the mount off the pole, where it
        # starts and where guiding cannot hold its stars (the guider's RA compensation, 1/cos(DEC)).
        start = ost.wait_mount(NAVIGATOR, 30)
        ra, dec = ((start[0] + 3.0) % 24.0, start[1] + 20.0 if start[1] < 50.0 else start[1] - 20.0) if start else (3.0, 40.0)
        ost.send({"GC": {"m": {PLANNER: {"p": {"planning": {"e": {"object": cfg["target"], "ra": ra, "dec": dec,
                                                                   "profile": "bplan"}}}}}}})
        ost.pump(2.0)
        mark = len(self.run_log())
        ost.set_value(PLANNER, "actions", "start", True)
        slewing = self.wait_log(ost, mark, f"[{NAVIGATOR}]", f"Slewing to {cfg['target']}", seconds=60)
        reached = self.wait_dump(ost, lambda: (ost.mount_position(NAVIGATOR) is not None and
                                               ost_client.separation(*ost.mount_position(NAVIGATOR), ra, dec)
                                               <= ost_client.GOTO_TOLERANCE_DEG), 90)
        # The sequencer's line, from its own worker, may come after the navigator's: awaited as the navigator's is.
        profile_loaded = self.wait_log(ost, mark, f"[{SEQUENCER}]", "Profile bplan loaded", seconds=60)
        observed["planner_values_then_goto"] = {
            "goto_named": slewing is not None,
            "target": [self.dumped(ost, NAVIGATOR, "target", e) == v
                       for e, v in (("targetra", ra), ("targetde", dec), ("targetname", cfg["target"]))],
            "mount_reached": bool(reached),
            "sequencer_object": self.dumped(ost, SEQUENCER, "object", "label"),
            "sequencer_profile_loaded": profile_loaded is not None}
        say(f"the planner's goto: {observed['planner_values_then_goto']} (target RA {ra:.4f} h, DEC {dec:.4f} deg)")
        ost.set_value(PLANNER, "actions", "stop", True)
        ost.pump(3.0)
        # sequencer.cpp, SMFocusing: the focus profile loaded on the focus module, then autofocus.
        self.load_profile(ost, SEQUENCER, "bfocus", "focusparameters", "autofocusonfilterchange", True)
        mark = len(self.run_log())
        ost.set_value(SEQUENCER, "actions", "startsequence", True)
        self.wait_log(ost, mark, f"[{FOCUS}]", "Start focus", seconds=60)
        lines = self.run_log(mark)
        loaded, started = self.index(lines, f"[{FOCUS}]", "Profile LRGB loaded"), self.index(lines, f"[{FOCUS}]", "Start focus")
        exposure = self.dumped(ost, FOCUS, "parms", "exposure")
        observed["focus_profile_then_autofocus"] = {
            "profile_loaded": loaded is not None, "autofocus_started": started is not None,
            "in_order": loaded is not None and started is not None and loaded < started, "exposure": exposure}
        say(f"the sequencer's focus: {observed['focus_profile_then_autofocus']}")
        self.stop_sequence(ost)
        ost.set_value(FOCUS, "actions", "abortfocus", True)
        ost.pump(3.0)

        # sequencer.cpp, SMGuideStarting: the guide profile loaded on the guider, then guide; then, an
        # RMS alert during the exposure, the guider aborted, and its abort confirmed in WaitGuide:
        # resetcalibration, then guide (the site of onOtherModuleEvent; SMRecalibrating's is dead).
        self.load_profile(ost, SEQUENCER, "bguide", "guideparameters", "useguiding", True)
        mark = len(self.run_log())
        ost.set_value(SEQUENCER, "actions", "startsequence", True)
        self.wait_log(ost, mark, f"[{GUIDER}]", "Starting guiding", seconds=60)
        lines = self.run_log(mark)
        loaded = self.index(lines, f"[{GUIDER}]", "Profile guide-1s loaded")
        started = self.index(lines, f"[{GUIDER}]", "Starting guiding")
        observed["guide_profile_then_guide"] = {
            "profile_loaded": loaded is not None, "guide_started": started is not None,
            "in_order": loaded is not None and started is not None and loaded < started,
            "exposure": self.dumped(ost, GUIDER, "parms", "exposure")}
        say(f"the sequencer's guide: {observed['guide_profile_then_guide']}")
        reset_line = self.wait_log(ost, mark, f"[{SEQUENCER}]", "resetting calibration and restarting",
                                   seconds=cfg["recalibration_s"])
        at = self.index(self.run_log(mark), f"[{SEQUENCER}]", "resetting calibration and restarting")
        # The guider's lines come from its own worker, beside the sequencer's in ostserver's log: each may be
        # written after the sequencer's line. Each is awaited from that line on (the first « Starting guiding »
        # is before it), up to `recalibration_s`; one absent at the bound is a red that names it.
        if at is not None:
            for text in MASTERS_RESET_LINES:
                if self.wait_log(ost, mark + at, f"[{GUIDER}]", text, seconds=cfg["recalibration_s"]) is None:
                    self.failures.append(f"masters: reset_then_guide: the guider's « {text} » not logged within "
                                         f"{cfg['recalibration_s']} s of the sequencer's « resetting calibration and "
                                         f"restarting »")
        lines = self.run_log(mark)
        after = lines[at:] if at is not None else []
        reset, guide, calibrating = (self.index(after, f"[{GUIDER}]", text) for text in MASTERS_RESET_LINES)
        calibrated = False
        if calibrating is not None:
            calibrated = self.wait_dump(ost, lambda: (self.dumped(ost, GUIDER, "calibrationvalues", "calPulseRA") or 0) != 0,
                                        cfg["recalibration_s"])
        alert = next((l for l in lines if f"[{SEQUENCER}]" in l and "exceeded threshold" in l), None)
        units = re.search(r"RMS \S+ (\S+) exceeded threshold \S+ (\S+)", alert or "")
        observed["reset_then_guide"] = {
            "rms_alert": alert is not None,
            "logged_unit": (units.group(1) if units.group(1) == units.group(2) else "/".join(units.groups()))
            if units else None,
            "abort_confirmed": reset_line is not None,
            "in_order": reset is not None and guide is not None and reset < guide,
            "calibration_started": calibrating is not None and guide is not None and calibrating > guide,
            "calibration_done": bool(calibrated)}
        say(f"the reset then guide: {observed['reset_then_guide']}")
        for line in [l for l in lines if f"[{GUIDER}]" in l or f"[{SEQUENCER}]" in l][-30:]:
            print(f"    {line}", flush=True)
        self.stop_sequence(ost)
        ost.set_value(GUIDER, "actions", "abortguider", True)
        ost.pump(3.0)

        ost.close()
        self.show_logs(15)
        self.observed["masters"] = observed
        for key, value in observed.items():
            if value != cfg[key]:
                self.failures.append(f"masters: {key} is {value}, expectations.json says {cfg[key]}")
        self.teardown()

    def kill_out_of_du(self, ost, pid):
        """kill -9 of a module's worker while no DU waits for it, and none until its death is seen: a
        worker that dies while the controller waits for the workers' dumps takes ostserver down with it
        (README.md, the masters' parts), which is not what these parts measure. Returns the clock of
        the kill."""
        ost.pump(1.5)  # reads only: the last DU long answered
        os.kill(pid, signal.SIGKILL)
        killed_at = self.clock()
        ost.pump(1.5)
        return killed_at

    def sequence_error(self, ost, mark, seconds):
        """The sequencer's error after `mark`: (its cause, the clock when seen) or (None, None)."""
        line = self.wait_log(ost, mark, f"[{SEQUENCER}]", "Sequence error - cause:", seconds=seconds)
        if line is None:
            return None, None
        return line.rsplit("cause:", 1)[1].strip(), self.clock()

    def slave_alive(self, module, pids, mark):
        """Whether `module`'s worker is still the one process `pids` names, and no line after `mark` says it frozen
        or fallen: a slave silenced, alive (L6.11), never taken for frozen by the heartbeat (L6.8)."""
        lines = self.run_log(mark)
        return (len(pids) == 1 and processes().get(f"worker:{module}", []) == pids
                and self.index(lines, f"Module {module} frozen") is None and self.index(lines, f"Module {module} crashed (") is None)

    def seqdelays(self):
        """L6.3, on `masters`: the guider silenced, its worker alive (L6.11's hook: SIGUSR1, its events no longer
        relayed; a worker stopped is killed as frozen, L6.8, the part `heartbeat`, and one killed is seen at once,
        L6.5, the part `slavegone`) while the sequence waits for its guiding (WaitGuide); then, on a fresh start of
        OST, a star detection that never answers (FindingStars): the solver's process the sequencer's worker starts
        (ostsolverhost, OST's 7ad7b478, where its findStars() extracts) a script of the bench that reads its requests
        and answers none, the worker's event loop free (before 7ad7b478, every thread the worker started was held by
        ptrace). Each must end the sequence in error within its delay, the slave's worker the
        same process throughout. Each case has its own start: once the guider's worker has been killed and loaded
        again (`ML`), the sequencer's worker applied neither a `PL` nor an `abortsequence` (trial runs 3512 and
        3523, with and without L6.3; L6's README, « Known defects »)."""
        cfg = self.expect["seqdelays"]
        delays = self.expect["masters"]["bench_delays"]
        say("== the sequencer's delays (L6.3)")
        self.fresh_run("seqdelays")
        self.teardown()
        bindir, _ = self.counted_host("seqdelays-bin")
        self.envelope_env(bindir, GUIDER, SILENCE_HOOK)
        ost = self.start_masters("masters", "seqdelays", bindir=bindir)
        observed = {}

        self.load_profile(ost, SEQUENCER, "bwait", "guideparameters", "useguiding", True)
        mark = len(self.run_log())
        ost.set_value(SEQUENCER, "actions", "startsequence", True)
        # The guider confirms guiding about 1 s after its `guide` (the profile guide-1s holds a
        # calibration): it is silenced as soon as the sequencer starts it, the log read without a DU.
        pids = processes().get(f"worker:{GUIDER}", [])
        started = self.wait_log_quiet(ost, mark, f"[{SEQUENCER}]", f"Starting guider on {GUIDER}", seconds=60)
        silenced_at = None
        if started and len(pids) == 1:
            os.kill(pids[0], signal.SIGUSR1)
            silenced_at = self.clock()
            ost.pump(1.5)
        cause, at = self.sequence_error(ost, mark, cfg["wait_s"])
        observed["waitguide"] = {
            "guider_silenced": silenced_at is not None, "cause": cause,
            "within_delay": at is not None and at - silenced_at <= delays["guidetimeout"] + cfg["margin_s"],
            "logged": self.index(self.run_log(mark), f"[{SEQUENCER}]", "No guiding confirmed by") is not None,
            "guider_alive": self.slave_alive(GUIDER, pids, mark)}
        say(f"WaitGuide, the guider silenced, its worker alive: {observed['waitguide']}"
            + (f", the error {at - silenced_at:.1f} s after the silence" if at and silenced_at else ""))
        ost.close()
        self.show_logs(20)
        self.teardown()

        bindir = self.bare_bin("seqdelays-stars-bin")
        started = os.path.join(bindir, "solver-started")
        with open(os.path.join(bindir, SOLVER_HOST), "w") as f:
            f.write(f"""#!/bin/sh
# A star detection that never answers: the solver's process of a module (its --logfile names it) reads the
# module's requests and answers none.
echo "$@" >> "{started}"
exec cat > /dev/null
""")
        os.chmod(os.path.join(bindir, SOLVER_HOST), 0o755)
        ost = self.start_masters("masters", "seqdelays-stars", bindir=bindir)
        self.load_profile(ost, SEQUENCER, "bstars", "guideparameters", "useguiding", False)
        mark = len(self.run_log())
        ost.set_value(SEQUENCER, "actions", "startsequence", True)
        started_at = self.clock()
        cause, at = self.sequence_error(ost, mark, cfg["wait_s"])
        held = 0
        if os.path.exists(started):
            with open(started) as f:
                held = sum(f"/{SEQUENCER}_solver.log" in line for line in f)
        observed["findingstars"] = {
            "detection_held": held > 0, "cause": cause,
            "within_delay": at is not None and at - started_at <= delays["findstarstimeout"] + cfg["margin_s"],
            "logged": self.index(self.run_log(mark), f"[{SEQUENCER}]", "Star detection not ended within") is not None}
        say(f"FindingStars, {held} solver process(es) of the sequencer's that never answer: {observed['findingstars']}"
            + (f", the error {at - started_at:.1f} s after the start" if at else ""))
        ost.close()
        self.show_logs(20)
        self.observed["seqdelays"] = observed
        for key in ("waitguide", "findingstars"):
            if observed[key] != cfg[key]:
                self.failures.append(f"seqdelays: {key} is {observed[key]}, expectations.json says {cfg[key]}")
        self.teardown()

    def planner_case(self, ost, navigator, before_start=None, during=None, during_goto=None):
        """One planner run on a one-line planning: `before_start()` just before its start; once its
        sequence runs (when `during` is given), `during()`, or once its goto is asked for (`during_goto`,
        `during_goto()`), which may return the clock of the fault; then its end, read within the wait.
        `self.planner_delay`, the seconds from the start or the fault to the error."""
        cfg = self.expect["plandelays"]
        ost.set_value(PLANNER, "actions", "stop", True)
        ost.pump(2.0)
        ost.set_value(PLANNER, "slaves", "navigatormodule", navigator)
        self.wait_dump(ost, lambda: self.dumped(ost, PLANNER, "slaves", "navigatormodule") == navigator, 10)
        mark = len(self.run_log())
        if before_start:
            before_start()
        ost.set_value(PLANNER, "actions", "start", True)
        t0 = self.clock()
        if during is not None:
            # The navigator's stand-in ends its "goto" Ok/ready: the inspector's shot.
            self.wait_log(ost, mark, f"[{PLANNER}]", "Navigator is slewing to target", seconds=60)
            ost.set_value(INSPECTOR, "actions", "shoot", True)
            running = self.wait_dump(ost, lambda: self.signals(ost, SEQUENCER).get("statedescription") == "running", 60)
            ost.pump(3.0)
            say(f"the planner's sequence runs: {running}")
            t0 = during() or self.clock()
        if during_goto is not None:
            self.wait_log(ost, mark, f"[{PLANNER}]", "Navigator is slewing to target", seconds=60)
            t0 = during_goto() or self.clock()
        error = self.wait_dump(ost, lambda: self.signals(ost, PLANNER).get("state") == 3, cfg["wait_s"])
        self.planner_delay = self.clock() - t0
        sig = self.signals(ost, PLANNER)
        line = None
        if ost.dump(10.0) is not None:
            try:
                grid = ost.last_dump["m"][PLANNER]["p"]["liveplanning"]
                line = grid.get("grid", [[]])[0]
            except (KeyError, TypeError, IndexError):
                line = None
        result = {"planner_error": bool(error), "event": sig.get("event") if error else None,
                  "within_delay": bool(error) and self.clock() - t0 <= cfg["within_s"]}
        say(f"the planner: {result}; its signals {sig}; its line {line}; "
            f"{self.clock() - t0:.1f} s from the start or the fault")
        return result

    def plandelays(self):
        """L6.4, on `masters`: the planner whose navigator's goto fails (the mount's driver killed
        just before its start, started again by the bench once the planner's error is read); whose sequencer ends in error (a camera alert); whose sequencer
        is silenced during the shooting, its worker alive (L6.11's hook, SIGUSR1: a worker stopped is killed as frozen,
        L6.8, the part `heartbeat`, and one killed is seen at once, L6.5, the part `slavegone`). Each must end the
        planner in error within its delay; the sequencer silenced, its worker the same process throughout."""
        cfg = self.expect["plandelays"]
        say("== the planner's delays and its slaves' errors (L6.4)")
        self.fresh_run("plandelays")
        self.teardown()
        bindir, _ = self.counted_host("plandelays-bin")
        self.envelope_env(bindir, SEQUENCER, SILENCE_HOOK)
        ost = self.start_masters("masters", "plandelays", bindir=bindir)
        ost.send({"GC": {"m": {PLANNER: {"p": {"planning": {"e": {"object": self.expect["masters"]["target"],
                                                                   "ra": 3.0, "dec": 40.0, "profile": "bplan"}}}}}}})
        ost.pump(2.0)
        ost.set_value(PLANNER, "slaves", "slavetimeout", self.expect["masters"]["bench_delays"]["slavetimeout"])
        ost.pump(2.0)
        observed = {}
        killed = []

        def kill_mount():
            killed.extend(processes().get(MOUNT_DRIVER, []))
            for pid in killed:
                os.kill(pid, signal.SIGKILL)
            say(f"the mount's driver killed ({killed})")
        observed["goto_failed"] = self.planner_case(ost, NAVIGATOR, before_start=kill_mount)
        # The planner's error read, the bench starts the mount's driver again, as indiserver did before 4bc7849c
        # (restart_driver()); not before: the goto could then succeed. The next cases need the mount connected.
        if killed:
            self.restart_driver(MOUNT_DRIVER, killed)
        back = self.wait_dump(ost, lambda: device_connected(MOUNT), 60)
        say(f"plandelays: the mount connected again after its driver's start: {back}")

        def camera_alert():
            # An exposure out of the camera's bounds: its driver refuses it, its CCD_EXPOSURE in alert.
            out = subprocess.run(["indi_setprop", f"{CAMERA}.CCD_EXPOSURE.CCD_EXPOSURE_VALUE=-1"],
                                 capture_output=True, text=True)
            say(f"a camera alert: indi_setprop {out.returncode} {out.stderr.strip()}")
        observed["sequence_error"] = self.planner_case(ost, INSPECTOR, during=camera_alert)
        ost.set_value(SEQUENCER, "actions", "abortsequence", True)
        ost.pump(3.0)

        silenced = {}

        def silence_sequencer():
            silenced["pids"] = processes().get(f"worker:{SEQUENCER}", [])
            silenced["mark"] = len(self.run_log())
            for pid in silenced["pids"]:
                os.kill(pid, signal.SIGUSR1)
            say(f"the sequencer silenced, its worker alive ({silenced['pids']})")
        observed["sequencer_silenced"] = self.planner_case(ost, INSPECTOR, during=silence_sequencer)
        observed["sequencer_silenced"]["sequencer_alive"] = bool(silenced) and self.slave_alive(
            SEQUENCER, silenced["pids"], silenced["mark"])
        say(f"the planner on its sequencer silenced: {observed['sequencer_silenced']}")
        ost.close()
        self.show_logs(20)
        self.observed["plandelays"] = observed
        for key in ("goto_failed", "sequence_error", "sequencer_silenced"):
            if observed[key] != cfg[key]:
                self.failures.append(f"plandelays: {key} is {observed[key]}, expectations.json says {cfg[key]}")
        self.teardown()

    def sequence_loses_guider(self, ost, fault, logged):
        """The sequence of `bwait` in WaitGuide, `fault()` as soon as the sequencer starts its guider (the log
        read without a DU); the sequence's end, from its log and its signals, and whether that came before
        half the delay of L6.3: that delay runs from the entry in WaitGuide, a moment before the fault, so
        that a sequence ended by the delay itself can read under the whole delay (19.6 s of 20, trial run
        4353, its job red-l65)."""
        cfg = self.expect["slavegone"]
        self.load_profile(ost, SEQUENCER, "bwait", "guideparameters", "useguiding", True)
        mark = len(self.run_log())
        ost.set_value(SEQUENCER, "actions", "startsequence", True)
        started = self.wait_log_quiet(ost, mark, f"[{SEQUENCER}]", f"Starting guider on {GUIDER}", seconds=60)
        at_fault = None
        if started:
            fault()
            at_fault = self.clock()
            ost.pump(1.5)
        cause, at = self.sequence_error(ost, mark, cfg["wait_s"])
        delay = at - at_fault if at is not None and at_fault is not None else None
        result = {"fault": at_fault is not None, "cause": cause, "state": self.signals(ost, SEQUENCER).get("state"),
                  "before_delay": delay is not None and delay < self.expect["masters"]["bench_delays"]["guidetimeout"] / 2,
                  "logged": self.index(self.run_log(mark), f"[{SEQUENCER}]", logged) is not None}
        say(f"the sequence: {result}" + (f", its error {delay:.1f} s after the fault" if delay is not None else ""))
        return result

    def slavegone(self):
        """L6.1 and L6.5, on `masters`: a master told a slave it uses disappeared, under its delay. The
        sequence in WaitGuide, the guider's worker killed, then, on a start of its own, the guider unloaded
        (`MK`); on a third start, the planner, its navigator's worker killed during the goto, then its
        sequencer's during the shooting. No DU waits at the kill (kill_out_of_du())."""
        cfg = self.expect["slavegone"]
        say("== the masters on a slave that disappears (L6.1, L6.5)")
        self.fresh_run("slavegone")
        self.teardown()
        observed = {}

        ost = self.start_masters("masters", "slavegone")
        pids = processes().get(f"worker:{GUIDER}", [])
        observed["guider_killed"] = self.sequence_loses_guider(ost, lambda: os.kill(pids[0], signal.SIGKILL),
                                                               f"Slave {GUIDER} is gone")
        # What a master does next: the known defect of L6's README, a sequencer that took no client's
        # command once its guider's worker had been killed and loaded again, read here. A new sequence,
        # without a guider.
        try:
            self.load_profile(ost, SEQUENCER, "bstars", "guideparameters", "useguiding", False)
            mark = len(self.run_log())
            ost.set_value(SEQUENCER, "actions", "startsequence", True)
            done = self.wait_log(ost, mark, f"[{SEQUENCER}]", "Sequence completed", seconds=cfg["wait_s"])
            observed["guider_killed"]["then_a_sequence"] = done is not None
        except RuntimeError as e:
            say(f"after the error: {e}")
            observed["guider_killed"]["then_a_sequence"] = False
        say(f"then a new sequence: {observed['guider_killed']['then_a_sequence']}")
        ost.close()
        self.show_logs(20)
        self.teardown()

        ost = self.start_masters("masters", "slavegone-mk")
        observed["guider_unloaded"] = self.sequence_loses_guider(ost, lambda: ost.send({"MK": {"name": GUIDER}}),
                                                                 f"Slave {GUIDER} is gone")
        ost.close()
        self.show_logs(20)
        self.teardown()

        ost = self.start_masters("masters", "slavegone-planner")
        ost.send({"GC": {"m": {PLANNER: {"p": {"planning": {"e": {"object": self.expect["masters"]["target"],
                                                                   "ra": 3.0, "dec": 40.0, "profile": "bplan"}}}}}}})
        ost.pump(2.0)
        slavetimeout = self.expect["masters"]["bench_delays"]["slavetimeout"]
        ost.set_value(PLANNER, "slaves", "slavetimeout", slavetimeout)
        ost.pump(2.0)

        def kill(name):
            def killer():
                pids = processes().get(f"worker:{name}", [])
                killed_at = self.kill_out_of_du(ost, pids[0])
                say(f"the worker of {name} killed ({pids})")
                return killed_at
            return killer

        def before_delay(result):
            say(f"the planner's error {self.planner_delay:.1f} s after the kill; its delay {slavetimeout} s")
            return {"planner_error": result["planner_error"], "event": result["event"],
                    "before_delay": result["planner_error"] and self.planner_delay < slavetimeout}
        observed["navigator_killed"] = before_delay(self.planner_case(ost, NAVIGATOR, during_goto=kill(NAVIGATOR)))
        observed["sequencer_killed"] = before_delay(self.planner_case(ost, INSPECTOR, during=kill(SEQUENCER)))
        ost.close()
        self.show_logs(20)
        self.observed["slavegone"] = observed
        for key in ("guider_killed", "guider_unloaded", "navigator_killed", "sequencer_killed"):
            if observed[key] != cfg[key]:
                self.failures.append(f"slavegone: {key} is {observed[key]}, expectations.json says {cfg[key]}")
        self.teardown()

    def slaveabsent(self):
        """L6.2, on `masters`: a master asks something of a slave that is not there; it learns it, and ends
        in error under its delay, on what it says itself (its signals). The sequence on a guider no module
        names; the planner on a sequencer, then a navigator, no module names; then, on a start of its own, a
        worker's host of the bench's, the sequence on a guider whose worker fell and whose new worker has
        not registered yet. Under L7 every module but GlobalDatastore is isolated, and GlobalDatastore
        cannot go: an absent target is always one of these."""
        cfg = self.expect["slaveabsent"]
        delays = self.expect["masters"]["bench_delays"]
        absent = cfg["no_such_module"]
        say("== the masters on a slave that is not there (L6.2)")
        self.fresh_run("slaveabsent")
        self.teardown()
        observed = {}

        def sequence(ost):
            mark = len(self.run_log())
            ost.set_value(SEQUENCER, "actions", "startsequence", True)
            start = self.clock()
            cause, at = self.sequence_error(ost, mark, cfg["wait_s"])
            result = {"cause": cause, "state": self.signals(ost, SEQUENCER).get("state"),
                      "before_delay": at is not None and at - start < delays["guidetimeout"],
                      "logged": self.index(self.run_log(mark), f"[{SEQUENCER}]", "to take") is not None}
            say(f"the sequence: {result}" + (f", its error {at - start:.1f} s after its start" if at else ""))
            return result

        ost = self.start_masters("masters", "slaveabsent")
        self.load_profile(ost, SEQUENCER, "bwait", "guideparameters", "useguiding", True)
        ost.set_value(SEQUENCER, "slaves", "guidermodule", absent)
        self.wait_dump(ost, lambda: self.dumped(ost, SEQUENCER, "slaves", "guidermodule") == absent, 10)
        observed["sequence_no_module"] = sequence(ost)
        ost.send({"GC": {"m": {PLANNER: {"p": {"planning": {"e": {"object": self.expect["masters"]["target"],
                                                                   "ra": 3.0, "dec": 40.0, "profile": "bplan"}}}}}}})
        ost.pump(2.0)
        ost.set_value(PLANNER, "slaves", "slavetimeout", delays["slavetimeout"])
        ost.pump(2.0)

        def planner(navigator):
            result = self.planner_case(ost, navigator)
            say(f"the planner's error {self.planner_delay:.1f} s after its start; its delay {delays['slavetimeout']} s")
            return {"planner_error": result["planner_error"], "event": result["event"],
                    "before_delay": result["planner_error"] and self.planner_delay < delays["slavetimeout"]}
        ost.set_value(PLANNER, "slaves", "sequencemodule", absent)
        self.wait_dump(ost, lambda: self.dumped(ost, PLANNER, "slaves", "sequencemodule") == absent, 10)
        observed["planner_no_sequencer"] = planner(NAVIGATOR)
        ost.set_value(PLANNER, "slaves", "sequencemodule", SEQUENCER)
        self.wait_dump(ost, lambda: self.dumped(ost, PLANNER, "slaves", "sequencemodule") == SEQUENCER, 10)
        observed["planner_no_navigator"] = planner(absent)
        ost.close()
        self.show_logs(20)
        self.teardown()

        # The guider fallen and not back: its new worker held before it registers.
        bindir, launches = self.counted_host("slaveabsent-bin")
        hold = os.path.join(bindir, f"hold-{GUIDER}")
        ost = self.start_masters("masters", "slaveabsent-fallen", bindir=bindir)
        try:
            self.load_profile(ost, SEQUENCER, "bwait", "guideparameters", "useguiding", True)
            first = launches(GUIDER)
            open(hold, "w").close()
            pids = processes().get(f"worker:{GUIDER}", [])
            self.kill_out_of_du(ost, pids[0])
            held = ost.pump(15.0, lambda: launches(GUIDER) > first)
            result = sequence(ost)
            os.unlink(hold)
            back = self.wait_dump(ost, lambda: GUIDER in (ost.modules or []), 30)
            observed["sequence_fallen"] = dict(result, restarting=bool(held), then_back=bool(back))
        finally:
            if os.path.exists(hold):
                os.unlink(hold)
        say(f"the guider fallen and not back: {observed['sequence_fallen']}")
        ost.close()
        self.show_logs(20)
        self.observed["slaveabsent"] = observed
        for key in ("sequence_no_module", "planner_no_sequencer", "planner_no_navigator", "sequence_fallen"):
            if observed[key] != cfg[key]:
                self.failures.append(f"slaveabsent: {key} is {observed[key]}, expectations.json says {cfg[key]}")
        self.teardown()

    def heartbeat_values(self, mark=0):
        """The heartbeat's period and deadline, in seconds, as ostserver logs them at its start (L6.8: both defined
        once, in its envelope, src/moduleenvelope.h; HEARTBEAT_LINE): (period, deadline), or (None, None) when no
        line says them (the series without L6.8)."""
        for line in self.run_log(mark):
            found = HEARTBEAT_LINE.search(line)
            if found:
                return int(found[1]) / 1000, int(found[2]) / 1000
        return None, None

    def restart_lines(self, mark, module):
        """Each restart the log announces for `module` after `mark` (L6.7): [its delay, its rank]."""
        found = [re.search(r"Module (\S+) restarts in (\d+) s on its profile (\S+) \(restart (\d+) of (\d+)", line)
                 for line in self.run_log(mark)]
        return [[int(m[2]), int(m[4])] for m in found if m and m[1] == module]

    @staticmethod
    def gone(pid):
        """Whether process `pid` has ended (no longer there, or a zombie its parent has not reaped yet)."""
        try:
            with open(f"/proc/{pid}/stat") as f:
                return f.read().rsplit(")", 1)[1].split()[0] == "Z"
        except (OSError, IndexError):
            return True

    def heartbeat(self):
        """L6.8, on `masters`, a worker's host of the bench's that counts the processes started (counted_host()), the
        delay of a rest short (--restdelay). The heartbeat's period and deadline are read where ostserver says them
        (heartbeat_values()), never written here: every wait below is a bound past them. 1. The inspector's worker
        stopped (SIGSTOP) for half the deadline, then sent on: not killed, after a whole deadline more, and it takes
        an order. 2. The guider's worker stopped while a sequence waits for its guiding, the sequence's own delay off
        (its profile `bbeat`): killed past the deadline, a critical line, restarted by L6.7, the sequence in error on
        its slave's disappearance (L6.5). 3. The inspector's worker stopped, stopped again, killed three times, then
        stopped: L6.7's backoff, and its cap at the sixth fall, on the one count of falls. 4. The focus module marked
        on demand, at rest longer than the deadline: never counted frozen, nothing started, and an order wakes it."""
        cfg = self.expect["heartbeat"]
        say("== the heartbeat of the workers (L6.8)")
        self.fresh_run("heartbeat")
        self.teardown()
        bindir, launches = self.counted_host("heartbeat-bin")
        ost = self.start_masters("masters", "heartbeat", bindir=bindir, extra=(f"--restdelay={cfg['rest_s']}",))
        observed = {}
        period, deadline = self.heartbeat_values()
        observed["values_logged"] = deadline is not None
        say(f"heartbeat: the period {period} s, the deadline {deadline} s, as ostserver logs them")
        # Without a deadline said (the series without L6.8), the part's own bound: then what is judged is that
        # nothing was seen within it.
        hold = deadline / 2 if deadline else cfg["wait_s"] / 4
        past = deadline + 2 * period + cfg["margin_s"] if deadline else cfg["wait_s"]

        def worker(module):
            pids = processes().get(f"worker:{module}", [])
            return pids[0] if len(pids) == 1 else None

        def frozen_lines(module, mark):
            return sum(f"Module {module} frozen" in line and "[CRITICAL]" in line for line in self.run_log(mark))

        def fell(module, mark):
            return self.index(self.run_log(mark), f"Module {module} crashed (") is not None

        def back(module, pid, seconds):
            """Until `module` is in a fresh dump and has a worker other than `pid`."""
            return bool(self.wait_dump(ost, lambda: module in (ost.modules or []) and worker(module) not in (None, pid), seconds))

        # 1. stopped for half the deadline, then sent on
        pid = worker(INSPECTOR)
        mark = len(self.run_log())
        if pid is not None:
            os.kill(pid, signal.SIGSTOP)
            ost.pump(hold)
            os.kill(pid, signal.SIGCONT)
            ost.pump(past)
        value = cfg["short_exposure"]
        ost.set_value(INSPECTOR, "parms", "exposure", value)
        took = self.wait_dump(ost, lambda: self.dumped(ost, INSPECTOR, "parms", "exposure") == value, cfg["order_within_s"])
        observed["short"] = {"stopped": pid is not None, "same_process": pid is not None and worker(INSPECTOR) == pid,
                             "frozen_logged": frozen_lines(INSPECTOR, mark) > 0, "fell": fell(INSPECTOR, mark),
                             "takes_orders": bool(took)}
        say(f"heartbeat: the inspector stopped {hold:.0f} s, then sent on: {observed['short']}")

        # 2. a slave stopped: killed, restarted, its master in error by L6.5
        self.load_profile(ost, SEQUENCER, "bbeat", "guideparameters", "guidetimeout", 0)
        mark = len(self.run_log())
        ost.set_value(SEQUENCER, "actions", "startsequence", True)
        pid = worker(GUIDER)
        started = self.wait_log_quiet(ost, mark, f"[{SEQUENCER}]", f"Starting guider on {GUIDER}", seconds=60)
        stopped_at = None
        if started and pid is not None:
            os.kill(pid, signal.SIGSTOP)
            stopped_at = self.clock()
            ost.pump(1.5)
        cause, at = self.sequence_error(ost, mark, past)
        returned = back(GUIDER, pid, cfg["back_within_s"])
        observed["slave"] = {
            "stopped": stopped_at is not None, "killed": pid is not None and self.gone(pid),
            "frozen_logged": frozen_lines(GUIDER, mark), "restarts": self.restart_lines(mark, GUIDER), "back": returned,
            "cause": cause, "logged": self.index(self.run_log(mark), f"[{SEQUENCER}]", f"Slave {GUIDER} is gone") is not None,
            # the kill comes once the last beat is a deadline old: at the earliest a period less after the stop
            "not_before_deadline": at is not None and stopped_at is not None and deadline is not None
            and at - stopped_at >= deadline - period}
        say(f"heartbeat: the guider stopped while the sequence waits for it: {observed['slave']}"
            + (f", the sequence's error {at - stopped_at:.1f} s after the stop" if at and stopped_at else ""))
        self.stop_sequence(ost)

        # 3. the backoff and the cap: the faults in a row on one module, stops and kills on one count
        mark = len(self.run_log())
        started = launches(INSPECTOR)
        done = []
        seen = len(ost.events)
        for fault in cfg["count_faults"]:
            # Each fault on a worker registered (its announce `aa` read): the heartbeat is watched from the
            # registration on, and a worker stopped before it would be a stop no one watches.
            if done and not ost.pump(cfg["back_within_s"], lambda: any(
                    e.split("-", 1)[0] == "aa" and INSPECTOR in m for e, m in ost.events[seen:])):
                break
            pid = worker(INSPECTOR)
            if pid is None:
                break
            seen = len(ost.events)
            if fault == "stop":
                os.kill(pid, signal.SIGSTOP)
                ended = ost.pump(past, lambda: self.gone(pid))
            else:
                self.kill_out_of_du(ost, pid)
                ended = ost.pump(cfg["back_within_s"], lambda: self.gone(pid))
            if not ended:
                say(f"heartbeat: the inspector's worker {pid} not ended after its {fault}")
                break
            done.append(fault)
        set_aside = self.wait_log(ost, mark, "[CRITICAL]", f"Module {INSPECTOR} fell", "set aside", seconds=cfg["back_within_s"])
        processes_then = launches(INSPECTOR) - started
        ost.pump(cfg["quiet_s"])
        observed["count"] = {"faults": done, "frozen_logged": frozen_lines(INSPECTOR, mark),
                             "restarts": self.restart_lines(mark, INSPECTOR), "set_aside": set_aside is not None,
                             "processes": processes_then, "processes_after": launches(INSPECTOR) - started - processes_then,
                             "worker": worker(INSPECTOR) is not None}
        say(f"heartbeat: the backoff and the cap: {observed['count']}")

        # 4. a module at rest longer than the deadline
        ost.send({"MK": {"name": FOCUS}})
        self.wait_dump(ost, lambda: FOCUS not in (ost.modules or [FOCUS]) and worker(FOCUS) is None, cfg["back_within_s"])
        ost.send({"ML": {"lib": "focus", "label": FOCUS, "profile": "SHO", "ondemand": True}})
        mark = len(self.run_log())
        rested = self.wait_log(ost, mark, f"Module {FOCUS} is at rest", seconds=cfg["wait_s"])
        ost.pump(1.0)
        started = launches(FOCUS)
        at_rest = worker(FOCUS) is None
        ost.pump(past)
        processes_at_rest = launches(FOCUS) - started
        value = cfg["rest_exposure"]
        ost.set_value(FOCUS, "parms", "exposure", value)
        woke = self.wait_log(ost, mark, f"Module {FOCUS} is back", seconds=cfg["back_within_s"])
        took = self.wait_dump(ost, lambda: self.dumped(ost, FOCUS, "parms", "exposure") == value, cfg["order_within_s"])
        observed["rest"] = {"rested": rested is not None and at_rest, "processes_at_rest": processes_at_rest,
                            "frozen_logged": frozen_lines(FOCUS, mark), "fell": fell(FOCUS, mark),
                            "woke": woke is not None, "takes_orders": bool(took)}
        say(f"heartbeat: {FOCUS} at rest {past:.0f} s: {observed['rest']}")
        ost.close()
        self.show_logs(30)
        self.observed["heartbeat"] = observed
        for key in ("values_logged", "short", "slave", "count", "rest"):
            if observed[key] != cfg[key]:
                self.failures.append(f"heartbeat: {key} is {observed[key]}, expectations.json says {cfg[key]}")
        self.teardown()

    def restart(self):
        """L6.7, on `bench`, a worker's host of the bench's that counts the processes started for each
        module (counted_host()). The inspector killed: it comes back alone, on the profile it runs on (a
        `PL`), one connection of its own, and its shot works; killed again; the count forgotten after a
        worker's 60 s. Then the cap, two modules together: the inspector, loaded again by `ML`, killed
        each time it registers; a module whose library does not exist, whose worker never registers. Then
        what is not a fall: `MK`, a configuration loaded again (`CL`), `MK` during a restart's wait, the host
        gone when a restart is due, ostserver stopped and started again. No DU reaches a worker's death
        (kill(), as kill_out_of_du(): the module crash-looping only reads events). A worker the part must
        kill or read, or ostserver it must stop, that is not one process is a value, `not_one` (each such
        read, where, and how many processes), compared as the others, never an exception (#610)."""
        cfg = self.expect["restart"]
        say("== the restart of a module whose worker fell (L6.7)")
        self.fresh_run("restart")
        self.teardown()
        bindir, launches = self.counted_host("restart-bin")
        self.passes = ["restart"]
        self.start_ostserver("bench", "restart", bindir=bindir)
        ost = self.connect(60)
        if ost is None or not self.wait_ready(ost):
            self.show_log("restart")
            raise RuntimeError("OST on `bench` did not reach its nominal state (restart)")
        ost.pump(self.expect["settle_before_kill_s"])
        observed = {}

        restarts = self.restart_lines

        def worker(module):
            pids = processes().get(f"worker:{module}", [])
            return pids[0] if len(pids) == 1 else None

        # Each read of a worker (or of ostserver) the part needs that was not one process: where, the name and
        # how many processes; [] in expectations.json. The processes then, said at once, are its cause's proof.
        not_one = observed["not_one"] = []

        def one(name, where):
            """The one process of `name` (`worker:<module>`, `ostserver`) the part needs at `where`, or None,
            the read noted in `not_one`."""
            alive = processes()
            pids = alive.get(name, [])
            if len(pids) == 1:
                return pids[0]
            not_one.append(f"{where}: {name}, {len(pids)} processes")

            def stat(pid):  # its state and its parent
                try:
                    with open(f"/proc/{pid}/stat") as f:
                        fields = f.read().rsplit(")", 1)[1].split()
                    return f"{pid} {fields[0]} of {fields[1]}"
                except (OSError, IndexError):
                    return f"{pid} gone"
            seen = {n: [stat(p) for p in ps] for n, ps in sorted(alive.items()) if n == "ostserver" or n.startswith("worker:")}
            say(f"restart: {where}: {name} is {len(pids)} processes, not one; OST's processes then: {seen}")
            return None

        def kill(module, where, out_of_du=True):
            """SIGKILL of `module`'s worker, read at the moment of the kill; `out_of_du`, as kill_out_of_du()
            does (events read 1.5 s before and after). Returns the clock of the kill; None when there was no
            one worker to kill (noted in `not_one`, nothing killed)."""
            if out_of_du:
                ost.pump(1.5)  # reads only: the last DU long answered
            pid = one(f"worker:{module}", where)
            if pid is None:
                return None
            try:
                os.kill(pid, signal.SIGKILL)
            except ProcessLookupError:  # ended and reaped between the read and the kill
                not_one.append(f"{where}: worker:{module}, ended before its kill")
                say(f"restart: {where}: {module}'s worker {pid} ended before its kill")
                return None
            killed_at = self.clock()
            if out_of_du:
                ost.pump(1.5)
            return killed_at

        def back(module, seconds):
            return self.wait_dump(ost, lambda: module in (ost.modules or []) and worker(module), seconds)

        def usable(module):
            """Its worker back: until it holds its connection to indiserver and has asked its devices to
            connect (500 ms after, as at OST's start)."""
            ost.pump(20.0, lambda: self.indi_connections_by_process().get(f"worker:{module}") == 1)
            ost.pump(self.expect["settle_before_kill_s"])

        def steady(*modules, seconds=cfg["quiet_s"]):
            """Nothing started for `modules` for `seconds`, events read and no DU: how many were."""
            before = [launches(m) for m in modules]
            ost.pump(seconds)
            return sum(launches(m) for m in modules) - sum(before)

        # 1. killed: back alone, on the profile it runs on
        other = self.expect["conf"]["other_exposure"]
        self.load_profile(ost, "Inspector", "other", "parms", "exposure", other)
        mark = len(self.run_log())
        started = launches("Inspector")
        killed_at = kill("Inspector", "back, the kill")
        returned = back("Inspector", cfg["back_within_s"])
        back_s = self.clock() - killed_at if killed_at is not None else None
        pid = one("worker:Inspector", "back, its worker back") if returned else None
        arguments = None
        if pid is not None:
            try:
                with open(f"/proc/{pid}/cmdline", "rb") as f:
                    arguments = [a.decode(errors="replace") for a in f.read().split(b"\0")]
            except OSError:  # ended between the read and its arguments'
                not_one.append("back, its arguments: worker:Inspector, ended before they were read")
        if not returned or arguments is None:
            # Nothing came back: the rest of the part has nothing to play on.
            observed["back"] = {"in_time": False, "processes": launches("Inspector") - started}
            say(f"the inspector killed: not back within {cfg['back_within_s']} s: {observed['back']}")
            self.observed["restart"] = observed
            self.failures.append(f"restart: back is {observed['back']}, expectations.json says {cfg['back']}")
            if not_one != cfg["not_one"]:
                self.failures.append(f"restart: not_one is {not_one}, expectations.json says {cfg['not_one']}")
            ost.close()
            self.show_logs(30)
            self.teardown()
            return
        usable("Inspector")
        by = self.indi_connections_by_process()
        url, why = ost.shoot("Inspector", 30, os.path.join(self.run_dir, "media"))
        ost.wait_idle("Inspector", "shoot", 15)
        observed["back"] = {
            "in_time": bool(returned), "processes": launches("Inspector") - started,
            "profile": next((a.split("=", 1)[1] for a in arguments if a.startswith("--module-worker-profile=")), None),
            "exposure": self.dumped(ost, "Inspector", "parms", "exposure"),
            "its_indi_connections": by.get("worker:Inspector"), "ost_indi_connections": sum(by.values()),
            "shot": url is not None}
        said = f"back {back_s:.1f} s later" if back_s is not None else "not killed (no one worker), a worker there"
        say(f"the inspector killed: {said}: {observed['back']}" + (f" ({why})" if why else ""))

        # 2. the count: killed again at once, then after 60 s of a worker
        kill("Inspector", "count, killed again at once")
        back("Inspector", cfg["back_within_s"])
        ost.pump(cfg["reset_after_s"])
        kill("Inspector", f"count, killed after {cfg['reset_after_s']} s")
        back("Inspector", cfg["back_within_s"])
        observed["count"] = restarts(mark, "Inspector")
        say(f"killed again at once, then after {cfg['reset_after_s']} s of a worker: restarts [delay, rank] {observed['count']}")

        # 3. the cap, after and before the registration, and ML
        ost.send({"MK": {"name": "Inspector"}})
        ost.pump(2.0)
        mark = len(self.run_log())
        started = launches("Inspector")
        ost.send({"ML": {"lib": "inspector", "label": "Inspector", "profile": "bench"}})
        ghost = cfg["no_library"]
        ost.send({"ML": {"lib": ghost.lower(), "label": ghost, "profile": "bench"}})

        def set_aside(module):
            return self.index(self.run_log(mark), "[CRITICAL]", f"Module {module} fell", "set aside") is not None
        seen = len(ost.events)
        deadline = time.monotonic() + cfg["cap_within_s"]
        while time.monotonic() < deadline and not (set_aside("Inspector") and set_aside(ghost)):
            ost.pump(0.1)
            registered = any(e.split("-", 1)[0] == "aa" and "Inspector" in m for e, m in ost.events[seen:])
            seen = len(ost.events)
            # One read: no worker (between two of its processes, the cap's normal) is no kill, and one ended
            # meanwhile no exception, its process counted all the same.
            pid = worker("Inspector") if registered else None
            if pid is not None:
                try:
                    os.kill(pid, signal.SIGKILL)
                except ProcessLookupError:
                    pass
        inspector_processes = launches("Inspector") - started
        ghost_processes = launches(ghost)
        more = steady("Inspector", ghost, seconds=cfg["after_cap_s"])
        observed["cap"] = {"inspector_processes": inspector_processes, "no_library_processes": ghost_processes,
                           "inspector_set_aside": set_aside("Inspector"), "no_library_set_aside": set_aside(ghost),
                           "inspector_delays": restarts(mark, "Inspector"), "no_library_delays": restarts(mark, ghost),
                           "processes_after": more, "inspector_worker": worker("Inspector") is not None}
        say(f"the cap: {observed['cap']}")
        ost.send({"ML": {"lib": "inspector", "label": "Inspector", "profile": "bench"}})
        loaded = back("Inspector", cfg["back_within_s"])
        usable("Inspector")
        observed["ml_after_cap"] = {"back": bool(loaded), "processes": launches("Inspector") - started - inspector_processes,
                                    "shot": ost.shoot("Inspector", 30, os.path.join(self.run_dir, "media"))[0] is not None}
        ost.wait_idle("Inspector", "shoot", 15)
        say(f"ML after the cap: {observed['ml_after_cap']}")

        # 4. what is not a fall
        ost.send({"MK": {"name": "Navigator"}})
        started = launches("Navigator")
        steady_mk = steady("Navigator")
        observed["mk"] = {"processes": steady_mk, "worker": worker("Navigator") is not None}
        say(f"MK: {observed['mk']}")
        inspector = one("worker:Inspector", "cl, the inspector before")
        ost.send({"CL": {"name": "bench"}})
        loaded = back("Navigator", cfg["back_within_s"])
        ost.pump(cfg["quiet_s"])
        observed["cl"] = {"navigator_loaded": bool(loaded), "navigator_processes": launches("Navigator") - started,
                          "inspector_same_pid": inspector is not None and worker("Inspector") == inspector}
        say(f"a configuration loaded again: {observed['cl']}")
        # MK during a restart's wait: the second restart waits 2 s
        mark = len(self.run_log())
        kill("Navigator", "mk_in_wait, the first kill")
        back("Navigator", cfg["back_within_s"])
        ost.pump(1.5)
        kill("Navigator", "mk_in_wait, the second kill", out_of_du=False)
        waiting = self.wait_log_quiet(ost, mark, "Module Navigator restarts in 2 s", seconds=5)
        ost.send({"MK": {"name": "Navigator"}})
        observed["mk_in_wait"] = {"waiting": waiting is not None, "processes": steady("Navigator"),
                                  "cancelled": self.index(self.run_log(mark), "Module Navigator: its restart is cancelled") is not None,
                                  "worker": worker("Navigator") is not None}
        say(f"MK during a restart's wait: {observed['mk_in_wait']}")
        # the host gone when a restart is due: logged once, nothing started, nothing tried again
        ost.send({"ML": {"lib": "navigator", "label": "Navigator", "profile": "bench"}})
        back("Navigator", cfg["back_within_s"])
        mark = len(self.run_log())
        host = os.path.join(bindir, WORKER_HOST)
        os.rename(host, host + ".away")
        started = launches("Navigator")
        kill("Navigator", "host_gone, the kill")
        ost.pump(cfg["quiet_s"])
        observed["host_gone"] = {"processes": launches("Navigator") - started,
                                 "logged": sum(host in line and "Module Navigator not loaded" in line for line in self.run_log(mark)),
                                 "worker": worker("Navigator") is not None}
        os.rename(host + ".away", host)
        say(f"the host gone when the restart is due: {observed['host_gone']}")
        # ostserver stopped, then started again
        started = {m: launches(m) for m in ("Inspector", "Navigator")}
        pid = one("ostserver", "stopped, ostserver")
        ost.close()
        if pid is not None:
            try:
                os.kill(pid, signal.SIGTERM)
            except ProcessLookupError:
                not_one.append("stopped, ostserver: ended before its SIGTERM")
        time.sleep(cfg["quiet_s"])
        alive = processes()
        observed["stopped"] = {"ostserver": "ostserver" in alive,
                               "workers": sorted(n for n in alive if n.startswith("worker:")),
                               "processes": sum(launches(m) - n for m, n in started.items())}
        say(f"ostserver stopped: {observed['stopped']}")
        self.passes.append("restart-again")
        self.start_ostserver("bench", "restart-again", bindir=bindir)
        ost = self.connect(60)
        ready = ost is not None and self.wait_ready(ost, 60)
        if ost is not None:
            ost.pump(cfg["quiet_s"])
        observed["started_again"] = {"ready": bool(ready), "processes": {m: launches(m) - n for m, n in started.items()},
                                     "workers": sorted(n for n in processes() if n.startswith("worker:"))}
        say(f"ostserver started again: {observed['started_again']}")
        if ost is not None:
            ost.close()
        self.show_logs(30)
        self.observed["restart"] = observed
        for key in ("back", "count", "cap", "ml_after_cap", "mk", "cl", "mk_in_wait", "host_gone", "stopped", "started_again",
                    "not_one"):
            if observed[key] != cfg[key]:
                self.failures.append(f"restart: {key} is {observed[key]}, expectations.json says {cfg[key]}")
        self.teardown()

    def ondemand(self):
        """L17, a module marked on demand: no process when it does nothing, back on an order. On `masters`,
        started with a short delay (--restdelay) and a worker's host that counts the processes started
        (counted_host()), the sequencer's d1-Focus and d1-Inspector loaded again with the mark. Then, each on a
        value read in the processes, the dump and the log: the rest (a process gone, its connection to
        indiserver closed), what stays visible, a DU that wakes nothing, CS at rest and CL, an order from a
        page and from a master, a value posed, a long job not cut, a device value left alone, the failures of
        a wake, MK at rest, the falls, an order and a DU held in the moment the worker stops, a worker falling
        under a DU."""
        cfg = self.expect["ondemand"]
        say("== the workers on demand (L17)")
        observed = {}
        try:
            self.ondemand_steps(cfg, observed)
        except RuntimeError as e:  # an expectation the steps after it depend on: what was observed still judged
            say(f"ondemand: stopped: {e}")
            self.failures.append(f"ondemand: the part stopped: {e}")
        # A worker on demand ending by itself, exit code 0: no kill of the bench's (9), no fall of its host's
        # (1, `fall-<module>`), and the host that holds a worker's end (`holdexit-<module>`) exits with the
        # worker's own status: no step of the part ends a worker with code 0 but its rest. Each one ostserver
        # logs as a fall is thus a rest accepted read as a fall, which L17.8 ends (README.md, « The machine's
        # speed »). Judged on the whole part, every pass of its run, even when the part stopped: a fall read
        # on a rest no verdict needs turns no other verdict red, and only this count says it.
        taken = [l for l in self.run_log() if "crashed (isolated worker process, exit code 0)" in l]
        observed["rests_read_as_falls"] = len(taken)
        say(f"ondemand: {len(taken)} end(s) of a worker with exit code 0 read by ostserver as a fall")
        for line in taken:
            print(f"    {line}", flush=True)
        self.show_logs(20)
        self.show_waits("ondemand")
        self.observed["ondemand"] = observed
        for key, value in observed.items():
            if value != cfg[key]:
                self.failures.append(f"ondemand: {key} is {value}, expectations.json says {cfg[key]}")
        self.teardown()

    def ondemand_steps(self, cfg, observed):
        """The steps of the part `ondemand`, each filling `observed`."""
        self.fresh_run("ondemand")
        self.teardown()
        db_before = sqlite3.connect(os.path.join(self.run_dir, "ost.db"))
        table_before = db_before.execute("SELECT COUNT(*) FROM sqlite_master WHERE name='CONFIGURATIONS_ONDEMAND'").fetchone()[0]
        db_before.close()
        bindir, launches = self.counted_host("ondemand-bin")
        # A red proof takes out the patch that brings the option: ostserver still starts, and the part judges.
        with open(os.path.join(bindir, "ostserver"), "rb") as f:
            knows_delay = b"restdelay" in f.read()
        ost = self.start_masters("masters", "ondemand", bindir=bindir, extra=(f"--restdelay={cfg['rest_s']}",) if knows_delay else ())
        rest_s = cfg["rest_s"]
        rest_within = rest_s + cfg["rest_margin_s"]
        doubles = set()
        indi_baseline = established(local_port=INDI_PORT)

        def worker(module):
            """The module's process, or None; two processes of one module are noted (`one_process_each`)."""
            pids = processes().get(f"worker:{module}", [])
            if len(pids) > 1:
                doubles.add(module)
            return pids[0] if pids else None

        def state(module, mark=0):
            """The module's state as OST's log last said it after `mark` (ModuleProcessProxy, Controller):
            `rest`, `waking`, `back`, `fallen` (crashed, a restart to come, set aside, a wake past its
            bound), or None when no such line came. A worker's process alone does not say it: absent, it
            may be between a fall and its restart (L6.7, 1 s and more); present, a host not yet registered."""
            for line in reversed(self.run_log(mark)):
                if f"Module {module} " not in line:
                    continue
                for text, said in STATE_LINES:
                    if f"Module {module} {text}" in line:
                        return said
            return None

        def every(predicate, period=0.25):
            """`predicate`, read at most every `period` seconds (its last value between): pump() asks its
            `until` after each message, and a predicate that reads the log and /proc at each one leaves the
            client's messages unread behind the moment it reads."""
            last = [float("-inf"), False]

            def throttled():
                if time.monotonic() - last[0] >= period:
                    last[0], last[1] = time.monotonic(), predicate()
                return last[1]
            return throttled

        def events_now():
            """The client's count of events once it has read what ostserver sent so far (a DU answered: its
            dump comes after every message before it); a count taken behind would put an older event after it."""
            ost.dump(10.0)
            return len(ost.events)

        def wait_rest(module, seconds=rest_within, mark=0):
            """Until the module's rest is the last state OST said after `mark` and its worker is gone,
            bounded by `seconds` (journaled)."""
            return self.timed("ondemand", f"{module} at rest", seconds, lambda: ost.pump(
                seconds, every(lambda: worker(module) is None and state(module, mark) == "rest")))

        def wait_awake(module, seconds=20.0):
            return ost.pump(seconds, lambda: worker(module) is not None)

        def wait_back(module, mark, seconds=None):
            """Until OST says the module back from its rest after `mark` (« is back »: registered, its devices
            there, the orders held delivered), bounded by `seconds` (`back_within_s`; journaled)."""
            seconds = cfg["back_within_s"] if seconds is None else seconds
            return self.timed("ondemand", f"{module} back", seconds, lambda: ost.pump(
                seconds, every(lambda: log_has(mark, f"Module {module} is back"))))

        def unloaded(label, what):
            """After an MK: until the module is out of a fresh dump and its worker gone, bounded by
            `back_within_s` (journaled); an ML or a CL that names it before would find it still loaded."""
            return self.timed("ondemand", f"{label} unloaded ({what})", cfg["back_within_s"], lambda: self.wait_dump(
                ost, lambda: label not in (ost.modules or [label]) and worker(label) is None, cfg["back_within_s"]))

        def load_marked(lib, label, profile):
            ost.send({"MK": {"name": label}})
            unloaded(label, "before its ML with the mark")
            ost.send({"ML": {"lib": lib, "label": label, "profile": profile, "ondemand": True}})
            if not wait_awake(label, 30.0):
                raise RuntimeError(f"{label}: no worker after ML with the mark")

        def indi_clients(module):
            return self.indi_connections_by_process().get(f"worker:{module}", 0)

        def lovs_hold(module, lovs):
            dump = ost.last_dump.get("lovs", {}) if isinstance(ost.last_dump, dict) else {}
            return all(module in (dump.get(lov, {}).get("values") or dump.get(lov, {}) or {}) for lov in lovs)

        def log_has(mark, *texts):
            return self.index(self.run_log(mark), *texts) is not None

        # 1. rien ne change sans marque
        markstart = len(self.run_log())
        ost.dump(10.0)
        observed["no_mark"] = {
            "table_in_the_old_base": table_before,
            "errors": sum("getDbOnDemandModules - ERROR" in l for l in self.run_log()),
            "unmarked_keep_their_workers": sorted(m for m in (GUIDER, NAVIGATOR, SEQUENCER, PLANNER) if worker(m) is not None)}
        say(f"no mark: {observed['no_mark']}")

        # 2. la marque, le repos, ce qui reste visible
        load_marked("focus", FOCUS, "SHO")
        load_marked("inspector", INSPECTOR, "default")
        rested = {m: bool(wait_rest(m, rest_within + 30)) for m in (FOCUS, INSPECTOR)}
        marks_seen = events_now()
        ost.pump(1.0)
        ost.dump(10.0)
        started_at_rest = launches(FOCUS)
        observed["rest"] = {
            "focus_rested": rested[FOCUS], "inspector_rested": rested[INSPECTOR],
            "focus_indi_connections": indi_clients(FOCUS), "inspector_indi_connections": indi_clients(INSPECTOR),
            # read on indiserver's side, whatever the modules' processes say: the two connections are gone
            "indiserver_clients_lost": indi_baseline - established(local_port=INDI_PORT),
            "indiserver_clients_accounted": established(local_port=INDI_PORT) == self.ost_indi_connections()}
        say(f"at rest: {observed['rest']}")
        exposure_at_rest = self.dumped(ost, FOCUS, "parms", "exposure")
        for _ in range(3):
            ost.dump(5.0)
            ost.pump(0.3)
        ost.pump(2.0)
        same_label = f"Module {FOCUS} already loaded"
        rest_mark = len(self.run_log())
        ost.send({"ML": {"lib": "focus", "label": FOCUS, "profile": "SHO"}})
        # Its refusal, read once logged, or after `back_within_s` (1 s, fixed, before #590).
        self.timed("ondemand", "the ML of a module at rest refused", cfg["back_within_s"], lambda: ost.pump(
            cfg["back_within_s"], lambda: log_has(rest_mark, same_label)))
        observed["visible"] = {
            "in_the_dump": FOCUS in (ost.modules or []), "exposure_kept": exposure_at_rest is not None,
            "in_lists": lovs_hold(FOCUS, ("loadedModules-focus",)),
            "in_families": lovs_hold(FOCUS, ("loadedFamilies-focus",)),
            "du_woke_nothing": launches(FOCUS) == started_at_rest,
            "dm_events": sum(1 for e, m in ost.events[marks_seen:] if e.startswith("dm") and FOCUS in m),
            "ml_refused": log_has(rest_mark, same_label),
            "no_process": worker(FOCUS) is None}
        say(f"visible at rest: {observed['visible']}")

        # 3. CS au repos, puis CL après MK : le profil courant (changé après le chargement) et la marque
        profile_mark = len(self.run_log())
        ost.send({"PL": {"m": {FOCUS: {"profile": "LRGB"}}}})
        self.timed("ondemand", "the profile asked at rest", cfg["back_within_s"], lambda: ost.pump(
            cfg["back_within_s"], lambda: log_has(profile_mark, f"[{FOCUS}]", "Profile LRGB loaded")))
        wait_rest(FOCUS, rest_within + 20, profile_mark)  # without the lot, nothing rests: `mark` below says so
        saved = cfg["saved"]
        ost.send({"CS": {"name": saved}})

        def saved_rows():
            """The focus module's row of the saved configuration, and the configuration's marks."""
            db = sqlite3.connect(os.path.join(self.run_dir, "ost.db"), timeout=5.0)
            try:
                try:
                    row = db.execute("SELECT MODULETYPE, PROFILENAME FROM CONFIGURATIONS WHERE CONFIGNAME=? AND MODULELABEL=?",
                                     (saved, FOCUS)).fetchone()
                except sqlite3.OperationalError:
                    row = None
                try:
                    found = sorted(r[0] for r in db.execute(
                        "SELECT MODULELABEL FROM CONFIGURATIONS_ONDEMAND WHERE CONFIGNAME=?", (saved,)))
                except sqlite3.OperationalError:  # no table: no mark
                    found = []
                return row, found
            finally:
                db.close()
        # Read once the CS has written the focus module's row and as many marks as the modules marked, or after
        # `back_within_s`: read 2 s after the CS, a slow ostserver had written one mark of two (trial run 5413).
        self.timed("ondemand", "the CS's rows", cfg["back_within_s"], lambda: ost.pump(cfg["back_within_s"], lambda: (
            lambda got: got[0] is not None and len(got[1]) >= len(cfg["mark"]["saved_marks"]))(saved_rows())))
        ost.pump(0.5)
        profile_row, marks = saved_rows()
        ost.send({"MK": {"name": FOCUS}})
        unloaded(FOCUS, "before the CL")
        cl_mark = len(self.run_log())
        ost.send({"CL": {"name": saved}})
        came_back = self.timed("ondemand", f"{FOCUS} back by the CL", cfg["back_within_s"],
                               lambda: wait_awake(FOCUS, cfg["back_within_s"]))
        worker_profile = None
        if worker(FOCUS):
            with open(f"/proc/{worker(FOCUS)}/cmdline", "rb") as f:
                arguments = [a.decode(errors="replace") for a in f.read().split(b"\0")]
            worker_profile = next((a.split("=", 1)[1] for a in arguments if a.startswith("--module-worker-profile=")), None)
        rested_again = bool(wait_rest(FOCUS, rest_within + 20, cl_mark))
        observed["mark"] = {"saved_row": list(profile_row) if profile_row else None, "saved_marks": marks,
                            "profile_after_cl": worker_profile,
                            "came_back_by_cl": bool(came_back), "rested_again": rested_again}
        say(f"the mark: {observed['mark']}")

        # 3b. ce qui ne peut pas être au repos le dit
        mark = len(self.run_log())
        ost.send({"ML": {"lib": "monitor", "label": cfg["listener"], "profile": "default", "ondemand": True}})
        ost.send({"ML": {"lib": "stacker", "label": cfg["silent"], "profile": "bench", "ondemand": True}})
        ost.pump(rest_within + 2.0)
        lines = self.run_log(mark)
        observed["will_not_rest"] = {
            "listener_runs": worker(cfg["listener"]) is not None, "silent_runs": worker(cfg["silent"]) is not None,
            "listener_says": any(f"Module {cfg['listener']}" in l and "listens to the other modules" in l for l in lines),
            "silent_says": any(f"Module {cfg['silent']}" in l and "does not say when it works" in l for l in lines)}
        say(f"a module that cannot rest: {observed['will_not_rest']}")
        ost.send({"MK": {"name": cfg["listener"]}})
        ost.send({"MK": {"name": cfg["silent"]}})
        ost.pump(1.0)

        # 4. un ordre de page réveille, une valeur posée survit
        # A page's order to a module at rest: the inspector's rest awaited first (since its rest in 2, a
        # fall taken for a rest, L6.7's restart, may have woken it).
        if not wait_rest(INSPECTOR):
            raise RuntimeError("the inspector does not rest (a page's order)")
        exposure = cfg["posed_exposure"]
        posed_mark = len(self.run_log())
        ost.send({"SV": {"m": {INSPECTOR: {"p": {"parms": {"e": {"exposure": exposure}}}}}}})
        posed_awake = wait_back(INSPECTOR, posed_mark)
        self.timed("ondemand", "the value posed in the dump", cfg["back_within_s"], lambda: self.wait_dump(
            ost, lambda: self.dumped(ost, INSPECTOR, "parms", "exposure", fresh=False) == exposure, cfg["back_within_s"]))
        back_rest = bool(wait_rest(INSPECTOR, rest_within, posed_mark))
        ost.dump(5.0)
        value_kept_at_rest = self.dumped(ost, INSPECTOR, "parms", "exposure") == exposure
        mark = len(self.run_log())
        pid_before_shot = worker(INSPECTOR)
        url, why = ost.shoot(INSPECTOR, cfg["shot_within_s"], os.path.join(self.run_dir, "media"))
        shot_pid = worker(INSPECTOR)
        ost.wait_idle(INSPECTOR, "shoot", 15)
        ost.dump(5.0)
        observed["page_order"] = {"woke": posed_awake and pid_before_shot is None and shot_pid is not None,
                                  "shot": url is not None, "why": why,
                                  "exposure_after_wake": self.dumped(ost, INSPECTOR, "parms", "exposure")}
        observed["values"] = {"rested": back_rest, "value_in_the_dump_at_rest": value_kept_at_rest,
                              "value_after_wake": self.dumped(ost, INSPECTOR, "parms", "exposure") == exposure}
        say(f"a page's order and a value posed: {observed['page_order']}, {observed['values']}")

        # 5. un retour de repos ne touche pas aux appareils des autres (confsatstart)
        # A setting the camera's configuration file holds, and that its CONFIG_LOAD sets back.
        def camera(value=None):
            spec = f"{CAMERA}.UPLOAD_SETTINGS.UPLOAD_PREFIX"
            if value is None:
                return indi_getprop(spec).get(spec)
            subprocess.run(["indi_setprop", f"{spec}={value}"], capture_output=True, timeout=10)
        def camera_is(value, what):
            """Until the camera's setting reads `value` (indi_getprop), bounded by `back_within_s` (journaled;
            1 s, or 3 s for the control, before #590)."""
            return self.timed("ondemand", f"the camera's setting {value} ({what})", cfg["back_within_s"],
                              lambda: ost.pump(cfg["back_within_s"], lambda: camera() == value))
        if not wait_rest(INSPECTOR):
            raise RuntimeError("the inspector does not rest (device values)")
        camera(cfg["device_value_saved"])
        camera_is(cfg["device_value_saved"], "set")
        subprocess.run(["indi_setprop", f"{CAMERA}.CONFIG_PROCESS.CONFIG_SAVE=On"], capture_output=True, timeout=10)
        config_file = os.path.join(self.env.get("HOME") or os.path.expanduser("~"), ".indi", f"{CAMERA}_config.xml")
        self.timed("ondemand", "the camera's configuration saved", cfg["back_within_s"], lambda: ost.pump(
            cfg["back_within_s"], lambda: os.path.exists(config_file)))
        camera(cfg["device_value_now"])
        camera_is(cfg["device_value_now"], "set")
        # The control: the camera's own CONFIG_LOAD does bring the saved value back, so the wake's
        # absence of it is what the check reads.
        subprocess.run(["indi_setprop", f"{CAMERA}.CONFIG_PROCESS.CONFIG_LOAD=On"], capture_output=True, timeout=10)
        reloaded = camera_is(cfg["device_value_saved"], "the control, its CONFIG_LOAD")
        camera(cfg["device_value_now"])
        camera_is(cfg["device_value_now"], "set again")
        shoot_mark = len(self.run_log())
        url, _ = ost.shoot(INSPECTOR, cfg["shot_within_s"], os.path.join(self.run_dir, "media"))
        ost.wait_idle(INSPECTOR, "shoot", 15)
        # The window `after_wake_s`, fixed: a reload of the devices' configurations by the wake would show in it.
        ost.pump(cfg["after_wake_s"])
        value_read = camera()
        # The line IndiModule::loadDevicesConfs() logs for each device, as the log file writes it
        # ("[<label>] loadDevicesConfs - Loading device conf for <device>").
        reloads = sum(f"[{INSPECTOR}] loadDevicesConfs - Loading device conf for " in l
                      for l in self.run_log(shoot_mark))
        observed["device_values"] = {"config_saved": os.path.exists(config_file), "control_reloaded": bool(reloaded),
                                     "shot": url is not None, "value_after_wake": value_read == cfg["device_value_now"],
                                     "wake_reloaded_confs": reloads > 0}
        say(f"a device value set by another client during the rest: {observed['device_values']} (read {value_read})")

        # 6. un long travail n'est pas coupé (exposition plus longue que le délai)
        if not wait_rest(INSPECTOR):
            raise RuntimeError("the inspector does not rest (long shoot)")
        long_mark = len(self.run_log())
        ost.send({"SV": {"m": {INSPECTOR: {"p": {"parms": {"e": {"exposure": cfg["long_exposure"]}}}}}}})
        wait_back(INSPECTOR, long_mark)
        self.timed("ondemand", "the long exposure in the dump", cfg["back_within_s"], lambda: self.wait_dump(
            ost, lambda: self.dumped(ost, INSPECTOR, "parms", "exposure", fresh=False) == cfg["long_exposure"],
            cfg["back_within_s"]))
        started = launches(INSPECTOR)
        pid_start = worker(INSPECTOR)
        before = len(ost.seen)
        ost.set_value(INSPECTOR, "actions", "shoot", True)
        exposure_used = self.dumped(ost, INSPECTOR, "parms", "exposure")
        # The window `rest_s` + 3 s, fixed: longer than the delay of rest, the worker must stay in it.
        ost.pump(rest_s + 3.0)
        pid_mid = worker(INSPECTOR)
        # The inspector sets the simulator's time factor to 0.01 (inspector.cpp, initIndi): a pose of
        # `long_exposure` lasts `long_exposure_real_s` of real time, longer than the delay of rest.
        ost.pump(cfg["long_exposure_real_s"] + cfg["shot_within_s"],
                 lambda: any(p == "image" for _, m, p in ost.seen[before:] if m == INSPECTOR))
        finished = any(p == "image" for _, m, p in ost.seen[before:] if m == INSPECTOR)
        pid_end = worker(INSPECTOR)
        observed["long_work"] = {"same_worker": pid_start is not None and pid_start == pid_mid == pid_end,
                                 "no_process_started": launches(INSPECTOR) == started,
                                 "finished": finished}
        say(f"a shoot longer than the delay (exposure {exposure_used}, pids {pid_start} {pid_mid} {pid_end}): {observed['long_work']}")

        # 7. un ordre de maître réveille : l'autofocus d'une séquence
        ost.send({"SV": {"m": {INSPECTOR: {"p": {"parms": {"e": {"exposure": 1.0}}}}}}})
        if not (wait_rest(FOCUS) and self.dumped(ost, FOCUS, "parms", "exposure") is not None):
            raise RuntimeError("d1-Focus does not rest before the sequence")
        self.load_profile(ost, SEQUENCER, "bodfocus", "focusparameters", "focusprofile", "bsharp")
        focus_launches = launches(FOCUS)
        mark = len(self.run_log())
        sequence_seen = events_now()
        ost.set_value(SEQUENCER, "actions", "startsequence", True)
        wait_back(FOCUS, mark, 30.0)
        pid = worker(FOCUS)
        self.wait_log(ost, mark, f"[{FOCUS}]", "Start focus", seconds=60)
        lines = self.run_log(mark)
        loaded = self.index(lines, f"[{FOCUS}]", "Profile bsharp loaded")
        start = self.index(lines, f"[{FOCUS}]", "Start focus")
        done = self.wait_log(ost, mark, f"[{SEQUENCER}]", "Focus completed", seconds=cfg["focus_done_within_s"])
        pid_after = worker(FOCUS)
        back_line = self.index(self.run_log(mark), f"Module {FOCUS} is back")
        # The focus's job done, the sequence goes on with its poses (bodfocus), in real time: the focus rests
        # meanwhile.
        subprocess.run(["indi_setprop", f"{CAMERA}.SIMULATOR_SETTINGS.SIM_TIME_FACTOR=1.0"], capture_output=True, timeout=10)
        rested_during = bool(wait_rest(FOCUS, rest_within, mark))
        still_running = (self.index(self.run_log(mark), f"[{SEQUENCER}]", "Sequence completed") is None
                         and self.index(self.run_log(mark), f"[{SEQUENCER}]", "Sequence error") is None)

        def stamp(text):
            line = next((l for l in self.run_log(mark) if text in l), "")
            found = re.search(r"\[(\d{4}-\d\d-\d\d \d\d:\d\d:\d\d\.\d+)\]", line)
            return datetime.datetime.strptime(found[1], "%Y-%m-%d %H:%M:%S.%f") if found else None
        began, ended = stamp(f"[{FOCUS}] Start focus"), stamp(f"[{SEQUENCER}] Focus completed")
        autofocus_s = (ended - began).total_seconds() if began and ended else 0.0
        observed["master_order"] = {
            "longer_than_the_delay": autofocus_s > rest_s,
            "woke": launches(FOCUS) == focus_launches + 1, "same_worker": pid is not None and pid == pid_after,
            "profile_then_autofocus": loaded is not None and start is not None and loaded < start,
            "autofocus_finished": done is not None,
            "sequence_continues": self.wait_log(ost, mark, f"[{SEQUENCER}]", "Sequence completed",
                                                seconds=cfg["sequence_done_within_s"]) is not None}
        lines = self.run_log(mark)
        observed["rest_during_sequence"] = {
            "rested": rested_during, "sequence_still_running": still_running,
            "no_slave_lost": not any(f"Slave {FOCUS}" in l and "is gone" in l for l in lines),
            "no_error": self.index(lines, f"[{SEQUENCER}]", "Sequence error") is None,
            "no_dm": not any(e.startswith("dm") and FOCUS in m for e, m in ost.events[sequence_seen:])}
        say(f"the focus at rest during its sequence: {observed['rest_during_sequence']}")
        say(f"the sequencer's autofocus on a focus at rest: {observed['master_order']}, line {back_line}")
        for line in [l for l in self.run_log(mark) if FOCUS in l][-30:]:
            print(f"    {line}", flush=True)
        self.stop_sequence(ost)
        ost.pump(2.0)

        # 8. MK au repos : retiré, annoncé, rien ne relance
        if not wait_rest(INSPECTOR):
            raise RuntimeError("the inspector does not rest (MK at rest)")
        started = launches(INSPECTOR)
        seen = events_now()
        ost.send({"MK": {"name": INSPECTOR}})
        # The window `quiet_s`, fixed: nothing must start the module again within it. Then, the removal (dm)
        # not yet received, until it is, bounded by `back_within_s`.
        ost.pump(cfg["quiet_s"])
        self.timed("ondemand", f"{INSPECTOR}'s removal (MK at rest)", cfg["back_within_s"], lambda: ost.pump(
            cfg["back_within_s"], lambda: any(e.startswith("dm") and INSPECTOR in m for e, m in ost.events[seen:])))
        dumped = ost.dump(5.0)
        # A DU without an answer is no module removed: gone only from a dump that came.
        observed["mk_at_rest"] = {"dm": any(e.startswith("dm") and INSPECTOR in m for e, m in ost.events[seen:]),
                                  "no_process": launches(INSPECTOR) == started and worker(INSPECTOR) is None,
                                  "gone_from_the_dump": dumped is not None and INSPECTOR not in dumped}
        say(f"MK at rest: {observed['mk_at_rest']}; events {[e for e, m in ost.events[seen:] if e not in ('ee', 'ea', 'es', 'd', 'lc')][:20]}")

        # 10. les courses : ordres et DU pendant le retour, puis autour de l'arrêt
        hold = os.path.join(bindir, f"hold-{FOCUS}")
        if not wait_rest(FOCUS):
            raise RuntimeError("d1-Focus does not rest (races)")
        started = launches(FOCUS)
        open(hold, "w").close()
        mark = len(self.run_log())
        ost.send({"SV": {"m": {FOCUS: {"p": {"parms": {"e": {"exposure": cfg["race_exposure"]}}}}}}})
        # Its wake started (its host held), then a DU, a PL and a DU during it (1 s, fixed, before #590).
        self.timed("ondemand", f"{FOCUS} waking (held)", cfg["back_within_s"], lambda: ost.pump(
            cfg["back_within_s"], lambda: log_has(mark, f"Module {FOCUS} wakes")))
        ost.dump(5.0)
        ost.send({"PL": {"m": {FOCUS: {"profile": "LRGB"}}}})
        ost.send({"DU": {"language": "en"}})
        ost.pump(1.5)  # fixed: the PL and the DU read by ostserver while the host is held
        os.remove(hold)
        back = wait_back(FOCUS, mark)
        # The profile asked during the wake, read once loaded, or after `back_within_s` (2 s, fixed, before #581).
        self.timed("ondemand", "the profile asked during the wake", cfg["back_within_s"], lambda: ost.pump(
            cfg["back_within_s"], lambda: log_has(mark, f"[{FOCUS}]", "Profile LRGB loaded")))
        loaded = self.index(self.run_log(mark), f"[{FOCUS}]", "Profile LRGB loaded")
        ost.dump(5.0)
        observed["waking_race"] = {"one_worker": launches(FOCUS) == started + 1, "ostserver_alive": self.ost.poll() is None,
                                    "back": bool(back), "profile_loaded": loaded is not None,
                                    "dump_answered": FOCUS in (ost.modules or [])}
        say(f"orders and a DU during the wake: {observed['waking_race']}")
        ost.send({"ML": {"lib": "inspector", "label": cfg["racer"], "profile": "default", "ondemand": True}})
        wait_awake(cfg["racer"], 30.0)
        racer = cfg["racer"]
        back_lines = lambda m: sum(f"Module {racer} is back" in l for l in self.run_log(m))
        rest_line = json.dumps({"afterMs": rest_s * 1000, "cmd": "rest"}, separators=(",", ":")) + "\n"

        def racer_exposure():
            return self.dumped(ost, racer, "parms", "exposure")

        def set_exposure(value):
            ost.send({"SV": {"m": {racer: {"p": {"parms": {"e": {"exposure": value}}}}}}})

        def du_entry():
            """The racer's entry in a DU sent now, or the string `absent`: a DU that reads a null must not pass."""
            ost.dump(5.0)
            return ost.last_dump.get("m", {}).get(racer, "absent") if isinstance(ost.last_dump, dict) else "no dump"

        def rest_then_wake(mark):
            """After `mark`, the racer's rest that follows its return, then its wake (`wakes`) and its return
            after that rest, each awaited, bounded by `back_within_s` (journaled): read from its return, not
            from the bench's release, which OST's own end of a held worker (4 s after its answer, the proxy's
            kill) may precede. Returns (rested, woke, the rest's line before the wake's)."""
            def found():
                lines = self.run_log(mark)
                back = self.index(lines, f"Module {racer} is back")
                rest = None if back is None else self.index(lines[back:], f"Module {racer} is at rest")
                rest = None if rest is None else back + rest
                wake = None if rest is None else self.index(lines[rest:], f"Module {racer} wakes")
                again = None if wake is None else self.index(lines[rest + wake:], f"Module {racer} is back")
                return rest, wake, again
            rested = self.timed("ondemand", f"{racer} at rest (held)", cfg["back_within_s"], lambda: ost.pump(
                cfg["back_within_s"], lambda: found()[0] is not None))
            back = self.timed("ondemand", f"{racer} back (held)", cfg["back_within_s"], lambda: ost.pump(
                cfg["back_within_s"], lambda: found()[2] is not None))
            rest, wake, _ = found()
            return bool(rested), bool(back), rest is not None and wake is not None

        def racer_exposure_is(value):
            """Until a fresh dump has the racer's exposure `value` (its order executed), bounded by
            `back_within_s` (journaled; 2 s, fixed, before #590); returns the value then read."""
            self.timed("ondemand", f"{racer}'s exposure {value}", cfg["back_within_s"], lambda: self.wait_dump(
                ost, lambda: self.dumped(ost, racer, "parms", "exposure", fresh=False) == value, cfg["back_within_s"]))
            return racer_exposure() == value

        # 10a. the rest asked, not yet answered: the worker stopped (SIGSTOP) keeps the `rest` unread in its socket
        if not wait_rest(racer, rest_within + 10):
            raise RuntimeError("the racer does not rest (stopping, before the answer)")
        mark = len(self.run_log())
        started = launches(racer)
        set_exposure(2.25)
        wait_back(racer, mark)
        # Its order read, the socket drained (0.5 s, fixed, before #590): the order executed in a fresh dump,
        # nothing unread in the worker's socket.
        pid = worker(racer)
        if pid is None:
            raise RuntimeError(f"{racer} did not wake (its order lost?)")
        self.timed("ondemand", f"{racer}'s order read, its socket drained", cfg["back_within_s"], lambda: self.wait_dump(
            ost, lambda: self.dumped(ost, racer, "parms", "exposure", fresh=False) == 2.25 and unix_read_queue(pid) == 0,
            cfg["back_within_s"]))
        os.kill(pid, signal.SIGSTOP)
        asked = bool(self.timed("ondemand", f"{racer}'s rest asked (stopped)", rest_s + cfg["stopping_margin_s"],
                                lambda: ost.pump(rest_s + cfg["stopping_margin_s"], lambda: unix_read_queue(pid) == len(rest_line))))
        queue_asked = unix_read_queue(pid)
        set_exposure(2.5)  # arrives in Stopping: held by the proxy, the worker's queue does not grow
        entry_stopping = du_entry()
        order_held = unix_read_queue(pid) == queue_asked
        alive = self.ost.poll() is None
        os.kill(pid, signal.SIGCONT)
        rested_after, back_after, in_order = rest_then_wake(mark)
        executed = racer_exposure_is(2.5)
        observed["stopping_before_answer"] = {
            "rest_asked": asked and queue_asked == len(rest_line), "order_held": order_held,
            "du_not_null": entry_stopping is not None, "ostserver_alive": alive and self.ost.poll() is None,
            "rested_then_woke": rested_after and back_after and in_order,
            "order_executed": executed, "processes": launches(racer) - started}
        say(f"an order and a DU in Stopping, the worker not answered: {observed['stopping_before_answer']}; "
            f"unread {queue_asked} of {len(rest_line)}, entry {type(entry_stopping).__name__}")

        # 10b. the rest accepted, the process not yet ended: the host holds it alive, the worker's end written
        if not wait_rest(racer, rest_within + 10):
            raise RuntimeError("the racer does not rest (stopping, after the answer)")
        holdexit = os.path.join(bindir, f"holdexit-{racer}")
        exited = os.path.join(bindir, f"exited-{racer}")
        for path in (holdexit, exited):
            if os.path.exists(path):
                os.remove(path)
        open(holdexit, "w").close()
        mark = len(self.run_log())
        started = launches(racer)
        set_exposure(2.75)
        wait_back(racer, mark)
        # The worker's end written, its answer long read: seen within 20 ms (the client left unread meanwhile),
        # the order and the DU sent at once, inside the proxy's 4 s before it ends the host itself.
        ended = bool(self.timed("ondemand", f"{racer}'s worker ended (held)", rest_within, lambda: self.poll(
            lambda: os.path.exists(exited), rest_within, every=0.02)))
        not_yet = not log_has(mark, f"Module {racer} is at rest")
        set_exposure(3.0)
        entry_stopping = du_entry()
        alive = self.ost.poll() is None
        released = len(self.run_log())
        os.remove(holdexit)
        rested_after, back_after, in_order = rest_then_wake(mark)
        executed = racer_exposure_is(3.0)
        say(f"10b: the rest {'after' if self.index(self.run_log(released), f'Module {racer} is at rest') is not None else 'before'} "
            "the bench's release")
        observed["stopping_after_answer"] = {
            "worker_ended": ended, "not_yet_at_rest": not_yet, "ostserver_alive": alive and self.ost.poll() is None,
            "du_has_last_values": isinstance(entry_stopping, dict) and racer in (ost.modules or []),
            "rested_then_woke": rested_after and back_after and in_order,
            "order_executed": executed, "processes": launches(racer) - started}
        say(f"an order and a DU in Stopping, the worker's answer read, its process not ended: {observed['stopping_after_answer']}")

        # 11. ce qui ne revient pas répond ; les chutes gardent leur politique
        # A sequencer that has not focused yet: its first line asks the focus module, which it would not
        # after an autofocus already done on that filter, or asked for and failed.
        def fresh_sequencer():
            ost.send({"MK": {"name": SEQUENCER}})
            unloaded(SEQUENCER, "before its ML")
            mark = len(self.run_log())
            ost.send({"ML": {"lib": "sequencer", "label": SEQUENCER, "profile": "bfocus"}})
            # Started: in a fresh dump, connected to indiserver (its worker's process alone, before #590);
            # then `after_wake_s`, fixed, its devices' configurations loaded before a sequence starts.
            self.timed("ondemand", f"{SEQUENCER} started", 30.0, lambda: self.wait_dump(
                ost, lambda: SEQUENCER in (ost.modules or []) and log_has(mark, f"[{SEQUENCER}]", "Indi server connected"),
                30.0))
            ost.pump(cfg["after_wake_s"])

        def show_sequencer(mark, count=10):
            for line in [l for l in self.run_log(mark) if f"{SEQUENCER}]" in l][-count:]:
                print(f"    {line}", flush=True)

        fresh_sequencer()
        host = os.path.join(bindir, WORKER_HOST)
        if not (wait_rest(FOCUS) and wait_rest(cfg["racer"])):
            raise RuntimeError("d1-Focus or the racer does not rest (failures)")
        os.rename(host, host + ".gone")
        mark = len(self.run_log())
        started = launches(FOCUS)
        ost.send({"SV": {"m": {cfg["racer"]: {"p": {"parms": {"e": {"exposure": 2.5}}}}}}})
        racer_logged = self.timed("ondemand", "the racer's order lost (no host)", cfg["back_within_s"], lambda: ost.pump(
            cfg["back_within_s"], lambda: log_has(
                mark, f"Module {cfg['racer']} did not come back from its rest: the order SV parms.exposure is lost")))
        ost.set_value(SEQUENCER, "actions", "startsequence", True)
        lost = self.wait_log(ost, mark, f"[{SEQUENCER}]", "Sequence error", seconds=cfg["back_within_s"] + 30)
        # The restart L6.7 tries 1 s after the fall finds no host: nothing comes back. Awaited before the host is
        # put back (`after_wake_s`, fixed, before #590: a slow restart then found the host back).
        self.timed("ondemand", f"{FOCUS}'s restart without a host", cfg["back_within_s"], lambda: ost.pump(
            cfg["back_within_s"], lambda: log_has(mark, f"Module {FOCUS} not loaded: no executable worker host")))
        lines = self.run_log(mark)
        os.rename(host + ".gone", host)
        ost.pump(1.0)
        dumped = ost.dump(5.0)
        # A DU without an answer is no module removed: gone only from a dump that came.
        observed["host_gone"] = {
            "page_order_logged": bool(racer_logged),
            "sequence_error": lost is not None, "no_process": launches(FOCUS) == started,
            "focus_removed": dumped is not None and FOCUS not in dumped}
        say(f"the host gone at a wake: {observed['host_gone']}")
        for line in [l for l in lines if f"{SEQUENCER}]" in l][-8:]:
            print(f"    {line}", flush=True)
        self.stop_sequence(ost)

        def reload_focus():
            mark = len(self.run_log())
            ost.send({"ML": {"lib": "focus", "label": FOCUS, "profile": "SHO", "ondemand": True}})
            if not wait_awake(FOCUS, 30.0) or not wait_rest(FOCUS, rest_within + 30, mark):
                raise RuntimeError("d1-Focus does not come back then rest")

        def wake_focus_page(exposure):
            ost.send({"SV": {"m": {FOCUS: {"p": {"parms": {"e": {"exposure": exposure}}}}}}})

        def focus_waking(mark, what):
            """Until OST says the focus waking after `mark` (its host held), bounded by `back_within_s` (10 s
            before #590; journaled)."""
            return self.timed("ondemand", f"{FOCUS} waking ({what})", cfg["back_within_s"], lambda: ost.pump(
                cfg["back_within_s"], lambda: log_has(mark, f"Module {FOCUS} wakes")))

        def master_asking(mark, what):
            """Until the sequencer has asked the focus its profile and its autofocus after `mark` (its two
            requests, waiting in the proxy while the focus wakes), bounded by `back_within_s` (journaled;
            1.5 s, fixed, before #590)."""
            return self.timed("ondemand", f"the sequencer's requests to {FOCUS} ({what})", cfg["back_within_s"],
                              lambda: ost.pump(cfg["back_within_s"], lambda: log_has(
                                  mark, f"[{SEQUENCER}]", f"Requesting autofocus from {FOCUS}") and log_has(
                                  mark, f"[{SEQUENCER}]", "Requesting focus profile")))

        hold_focus = os.path.join(bindir, f"hold-{FOCUS}")
        fall_focus = os.path.join(bindir, f"fall-{FOCUS}")
        lost_order = f"Module {FOCUS} did not come back from its rest: the order SV parms.exposure is lost"

        # 11b. a worker that falls before it registers: the page's order and the master's request, both waiting
        reload_focus()
        fresh_sequencer()
        if not wait_rest(FOCUS):
            raise RuntimeError("d1-Focus does not rest (a fall before registration)")
        mark = len(self.run_log())
        started = launches(FOCUS)
        open(hold_focus, "w").close()
        open(fall_focus, "w").close()
        wake_focus_page(2.0)
        focus_waking(mark, "a fall before registration")
        ost.set_value(SEQUENCER, "actions", "startsequence", True)
        master_asking(mark, "a fall before registration")
        os.remove(hold_focus)
        page_logged = bool(self.timed("ondemand", "the page's order lost (a fall before registration)", cfg["back_within_s"],
                                      lambda: ost.pump(cfg["back_within_s"], lambda: log_has(mark, lost_order))))
        os.remove(fall_focus)
        lost = self.wait_log(ost, mark, f"[{SEQUENCER}]", "Sequence error", seconds=cfg["back_within_s"])
        lines = self.run_log(mark)
        back_alone = bool(wait_awake(FOCUS, cfg["back_within_s"]))
        observed["fall_before_registration"] = {
            "page_order_logged": page_logged,
            "sequence_error": lost is not None, "one_process_failed": launches(FOCUS) >= started + 1, "restarted": back_alone,
            "ostserver_alive": self.ost.poll() is None}
        say(f"a worker falling before it registers: {observed['fall_before_registration']}")
        show_sequencer(mark)
        self.stop_sequence(ost)
        if not wait_rest(FOCUS, rest_within + 30):
            raise RuntimeError("d1-Focus does not rest (after the fall before registration)")

        # 11c. a worker held past the wake's bound (30 s): the page's order lost and said, the worker killed
        mark = len(self.run_log())
        started = launches(FOCUS)
        open(hold_focus, "w").close()
        wake_focus_page(2.1)
        focus_waking(mark, "the wake's bound")
        bound_logged = bool(self.timed("ondemand", "the wake's bound", cfg["wake_bound_s"] + 10, lambda: ost.pump(
            cfg["wake_bound_s"] + 10, lambda: log_has(mark, f"Module {FOCUS} did not come back from its rest within"))))
        os.remove(hold_focus)
        page_logged = bool(self.timed("ondemand", "the page's order lost (the wake's bound)", cfg["back_within_s"], lambda: ost.pump(
            cfg["back_within_s"], lambda: log_has(mark, lost_order))))
        observed["wake_bound"] = {"bound_logged": bound_logged, "page_order_logged": page_logged,
                                  "ostserver_alive": self.ost.poll() is None}
        say(f"a wake past its bound: {observed['wake_bound']}")
        wait_awake(FOCUS, cfg["back_within_s"])
        if not wait_rest(FOCUS, rest_within + 30):
            raise RuntimeError("d1-Focus does not rest (after the wake's bound)")

        # 11d. MK during a wake: the controller answers the master first (no dm has ended its sequence yet)
        fresh_sequencer()
        if not wait_rest(FOCUS):
            raise RuntimeError("d1-Focus does not rest (MK during a wake)")
        mark = len(self.run_log())
        open(hold_focus, "w").close()
        ost.set_value(SEQUENCER, "actions", "startsequence", True)
        woke = bool(focus_waking(mark, "MK during a wake"))
        master_asking(mark, "MK during a wake")  # 1 s, fixed, before #590
        ost.send({"MK": {"name": FOCUS}})
        lost = self.wait_log(ost, mark, f"[{SEQUENCER}]", "Sequence error", seconds=cfg["back_within_s"])
        lines = self.run_log(mark)
        observed["mk_while_waking"] = {
            "woke": woke, "master_told_by_nt": any(f"No module {FOCUS} to take" in l for l in lines),
            "sequence_error": lost is not None, "ostserver_alive": self.ost.poll() is None}
        say(f"MK during a wake, a master waiting: {observed['mk_while_waking']}")
        show_sequencer(mark)
        os.remove(hold_focus)
        self.stop_sequence(ost)
        ost.pump(2.0, lambda: worker(FOCUS) is None)

        # 12. the falls of a woken worker: the policy of L6.7, its back-off and its cap
        reload_focus()
        mark = len(self.run_log())
        events_mark = events_now()
        wake_focus_page(2.0)
        if not wait_back(FOCUS, mark):  # woken (its process alone, before #590)
            raise RuntimeError("d1-Focus does not wake (falls)")
        self.kill_out_of_du(ost, worker(FOCUS))
        ost.pump(cfg["back_within_s"], lambda: worker(FOCUS) is not None)

        def restarts(from_mark):
            found = [re.search(r"restarts in (\d+) s .*\(restart (\d+) of", l) for l in self.run_log(from_mark) if f"Module {FOCUS}" in l]
            return [[int(m[1]), int(m[2])] for m in found if m]
        lines = self.run_log(mark)
        first = restarts(mark)
        rested_after_fall = bool(wait_rest(FOCUS, rest_within + 30, mark))
        # A rest ends the count of falls in a row: the next fall is a first one again.
        mark = len(self.run_log())
        wake_focus_page(2.2)
        if not wait_back(FOCUS, mark):
            raise RuntimeError("d1-Focus does not wake (falls, after a rest)")
        self.kill_out_of_du(ost, worker(FOCUS))
        ost.pump(cfg["back_within_s"], lambda: worker(FOCUS) is not None)
        after_rest = restarts(mark)

        def set_aside():
            return self.index(self.run_log(mark), "[CRITICAL]", f"Module {FOCUS} fell", "set aside") is not None
        # The woken worker killed as soon as it has registered, again and again: the back-off, then the cap.
        seen = len(ost.events)
        deadline = time.monotonic() + cfg["cap_within_s"]
        os.kill(worker(FOCUS), signal.SIGKILL)  # the one back from the fall above has already registered
        while time.monotonic() < deadline and not set_aside():
            ost.pump(0.1)
            registered = any(e.split("-", 1)[0] == "aa" and FOCUS in m for e, m in ost.events[seen:])
            seen = len(ost.events)
            if registered and worker(FOCUS):
                os.kill(worker(FOCUS), signal.SIGKILL)
        started = launches(FOCUS)
        ost.pump(cfg["quiet_s"])
        dm_in_chain = any(e.startswith("dm") and FOCUS in m for e, m in ost.events[events_mark:])
        observed["falls"] = {"crash_logged": any(f"Module {FOCUS} crashed" in l for l in lines),
                             "restart_rank": first[0][1] if first else None,
                             "dm": dm_in_chain,
                             "came_back_marked": rested_after_fall,
                             "rank_after_rest": after_rest[0][1] if after_rest else None,
                             "delays": restarts(mark),
                             "set_aside": set_aside(),
                             "processes_after": launches(FOCUS) - started,
                             "no_worker_after": worker(FOCUS) is None}
        say(f"a woken worker falling: {observed['falls']}")

        # 12b. a master asking a module set aside: nt, and the module absent, no dm to tell it
        fresh_sequencer()
        mark = len(self.run_log())
        ost.set_value(SEQUENCER, "actions", "startsequence", True)
        lost = self.wait_log(ost, mark, f"[{SEQUENCER}]", "Sequence error", seconds=cfg["back_within_s"])
        lines = self.run_log(mark)
        observed["set_aside_answers"] = {"master_told_by_nt": any(f"No module {FOCUS} to take" in l for l in lines),
                                         "sequence_error": lost is not None}
        say(f"a master asking a module set aside: {observed['set_aside_answers']}")
        show_sequencer(mark)
        self.stop_sequence(ost)
        reload_focus()

        # 7b. un autofocus abandonné ne laisse pas le module « occupé » (L17.7)
        if not wait_rest(FOCUS):
            raise RuntimeError("d1-Focus does not rest (abort)")
        abort_mark = len(self.run_log())
        ost.send({"SV": {"m": {FOCUS: {"p": {"actions": {"e": {"autofocus": True}}}}}}})
        # In its autofocus (« Start focus »; 3 s after its process, fixed, before #590), then aborted.
        self.timed("ondemand", f"{FOCUS}'s autofocus started (abort)", cfg["back_within_s"], lambda: ost.pump(
            cfg["back_within_s"], lambda: log_has(abort_mark, f"[{FOCUS}]", "Start focus")))
        aborted_worker = worker(FOCUS)
        ost.send({"SV": {"m": {FOCUS: {"p": {"actions": {"e": {"abortfocus": True}}}}}}})
        observed["abort_rests"] = {"worker_was_there": aborted_worker is not None,
                                   "rested": bool(wait_rest(FOCUS, rest_within + 10, abort_mark))}
        say(f"a focus aborted during its autofocus: {observed['abort_rests']}")

        # 12. un DU pendant une chute ne fait pas tomber ostserver (L17.1)
        survived = []
        answered = False
        try:
            fall_mark = len(self.run_log())
            for round_ in range(cfg["fall_rounds"]):
                # Back from its last fall: within the delay L6.7 announced for its restart, plus `back_within_s`
                # (`back_within_s` alone before #590, short of the fifth restart's 16 s on a slow machine).
                found = [re.search(r"restarts in (\d+) s", l) for l in self.run_log(fall_mark) if f"Module {GUIDER} restarts in" in l]
                limit = (int(found[-1][1]) if found and found[-1] else 0) + cfg["back_within_s"]
                self.timed("ondemand", f"{GUIDER} back (a DU during a fall, round {round_ + 1})", limit, lambda: ost.pump(
                    limit, lambda: worker(GUIDER) is not None))
                pid = worker(GUIDER)
                if pid is None:
                    break
                ost.send({"DU": {"language": "en"}})
                time.sleep(0.002)
                os.kill(pid, signal.SIGKILL)
                ost.pump(0.5)  # fixed: ostserver must not fall within it
                survived.append(self.ost.poll() is None)
                ost.pump(3.0, lambda: self.ost.poll() is not None or worker(GUIDER) is not None)
            ost.dump(5.0)
            answered = ost.modules is not None
        except (ConnectionError, OSError) as e:  # ostserver gone: the verdict, not an accident of the part
            say(f"the connection to ostserver ended: {e!r}")
            survived.append(False)
        observed["du_during_fall"] = {"survived": len(survived) == cfg["fall_rounds"] and all(survived) and self.ost.poll() is None,
                                      "dump_answered": answered}
        say(f"a worker falling under a DU: {observed['du_during_fall']}")

        observed["one_process_each"] = sorted(doubles)
        ost.close()

    def devices_state(self):
        values = {}
        for spec in ("Dome Simulator.DOME_SHUTTER.*", f"{MOUNT}.TELESCOPE_PARK.*", f"{MOUNT}.TELESCOPE_TRACK_STATE.*"):
            values.update(indi_getprop(spec))
        return {"dome_open": values.get("Dome Simulator.DOME_SHUTTER.SHUTTER_OPEN") == "On",
                "mount_parked": values.get(f"{MOUNT}.TELESCOPE_PARK.PARK") == "On",
                "tracking": values.get(f"{MOUNT}.TELESCOPE_TRACK_STATE.TRACK_ON") == "On"}

    def automation(self, ost, fresh=True):
        """parkmanager's mode and phase, in a fresh dump (`fresh` False: in the last one `ost` received)."""
        limit = self.expect["park"]["wait_s"]
        return {"mode": self.dumped(ost, PARKMANAGER, "automation", "mode", limit, fresh),
                "phase": self.dumped(ost, PARKMANAGER, "automation", "phase", limit, fresh=False)}

    def park_state(self, ost, label, what, expected, devices=True):
        """Until parkmanager's mode and phase in the dump, and the devices' state (`devices`), are what
        `expected` says (a dict of some of their keys, or a predicate on them), up to the part's `wait_s`;
        journaled. Returns them as they are then."""
        limit = self.expect["park"]["wait_s"]
        accept = expected if callable(expected) else (lambda got: all(got.get(k) == v for k, v in expected.items()))

        def state():
            return dict(self.devices_state() if devices else {}, **self.automation(ost, fresh=False))
        self.timed("park", f"{what} ({label})", limit, lambda: self.wait_dump(ost, lambda: accept(state()), limit))
        return state()

    def park_ready(self, ost, label):
        """Before `auto`: parkmanager's start (its onAfterInit(), « Indi server connected »), and the controller's
        load of the weather station's configuration sent. Not parkmanager's own loads (`startup`'s confsatstart):
        they come only if its list of devices is there 500 ms (of its clock) after its start
        (IndiModule::OnStartupConnectDevices()), and on a slow machine it may not be (trial run 5151)."""
        limit = self.expect["park"]["wait_s"]
        self.timed("park", f"parkmanager's start (« Indi server connected », {label})", limit,
                   lambda: self.wait_log(ost, 0, f"[{PARKMANAGER}]", "Indi server connected", seconds=limit))
        self.timed("park", f"the controller's load of the weather station's configuration ({label})", limit,
                   lambda: self.wait_log(ost, 0, "Sent config load command for device: Weather Simulator", seconds=limit))

    def weather_alert(self, ost, mark):
        """The weather simulator's alert, held until the closing starts: a load of the station's configuration
        that comes after it puts its control back to the saved value (#547), as a station's own alert would
        not be; the line of parkmanager's log that starts the closing, or None."""
        cfg = self.expect["park"]
        # The simulator's forecast, the only light parkmanager reads (WEATHER_STATUS.WEATHER_FORECAST):
        # its control `Weather` takes 0 or 1 (2 is refused, the control left at 0: trial run 3507).
        control = "Weather Simulator.WEATHER_CONTROL.Weather"
        out = subprocess.run(["indi_setprop", f"{control}=1"], capture_output=True, text=True)
        say(f"the weather alert: indi_setprop {out.returncode} {out.stderr.strip()}")
        again = []

        def reset():
            try:
                return float(indi_getprop(control)[control]) != 1
            except (KeyError, ValueError):  # nothing read: nothing known
                return False

        def started():
            line = next((l for l in self.run_log(mark) if f"[{PARKMANAGER}]" in l and "triggering close sequence" in l), None)
            if line is None and reset():
                again.append(subprocess.run(["indi_setprop", f"{control}=1"], capture_output=True, text=True).returncode)
            return line
        self.timed("park", "the closing started (« triggering close sequence »)", cfg["wait_s"],
                   lambda: self.wait_dump(ost, lambda: started() is not None, cfg["wait_s"]))
        closing = started()
        say(f"after the alert: the simulator's status {indi_getprop('Weather Simulator.WEATHER_STATUS.*')}; "
            f"parkmanager's weather state {self.dumped(ost, PARKMANAGER, 'weatherstate', 'global', cfg['wait_s'])}; "
            f"the alert set again {len(again)} time(s), its control put back by a load; the closing started: {closing is not None}")
        return closing

    def kill_worker(self, label):
        """parkmanager's worker killed (SIGKILL); until the controller has started it again (another process)."""
        limit = self.expect["park"]["wait_s"]
        pids = processes().get(f"worker:{PARKMANAGER}", [])
        os.kill(pids[0], signal.SIGKILL)

        def again():
            now = processes().get(f"worker:{PARKMANAGER}", [])
            return bool(now) and pids[0] not in now
        self.timed("park", f"its worker started again ({label})", limit, lambda: self.poll(again, limit))

    @staticmethod
    def poll(until, seconds, every=0.1):
        """until() every `every` seconds, up to `seconds`; returns until()."""
        deadline = time.monotonic() + seconds
        while time.monotonic() < deadline:
            if until():
                return True
            time.sleep(every)
        return until()

    def park(self):
        """L6.9, on `park`, OST's processes on a clock `speed` times faster (libfaketime; the
        simulators on the real one): parkmanager steps once a minute. Auto, the opening until the
        weather watch (OpenMonitoring); its worker killed, which comes back alone (L6.7); ostserver
        killed, then started again; a weather alert, which must start the closing. Then, from a fresh
        start of its own (so that the closing is cut by its restart alone, the restarts above aside):
        Auto, the opening, a weather alert, the closing; its worker killed while it waits for the mount's
        home; the end of the closing. Then park_parking(), from a start of its own: the worker killed once the
        order to park is sent. The mode and the phase must survive each restart, and the closing end.

        Nothing waits for a duration but where the duration is what is judged (the 3 s in which the worker
        is killed in `kill_in_phase`): each order waits for the event that says OST can take it, each reading
        for the event or the state it reads, each up to `wait_s` (an absence is a red), each journaled with
        its duration; the client is never closed for another while it gives orders (connect_kept()). So the
        verdicts do not depend on the machine's speed (trial runs of #559, 5_App/ost/README.md)."""
        cfg = self.expect["park"]
        limit = cfg["wait_s"]
        say(f"== parkmanager's mode and phase across restarts (L6.9), OST at {cfg['speed']}x")
        self.fresh_run("park")
        self.teardown()
        fake = ("env", f"LD_PRELOAD={LIBFAKETIME}", f"FAKETIME=+0 x{cfg['speed']}", f"FAKETIME_ONLY_CMDS=ostserver,{WORKER_HOST}",
                "FAKETIME_DONT_RESET=1")
        ost = self.start_masters("park", "park", fake, part="park")
        observed = {}
        self.park_ready(ost, "park")
        ost.set_value(PARKMANAGER, "actions", "auto", True)
        opened = self.timed("park", "the opening (« Open sequence complete », park)", limit,
                            lambda: self.wait_log(ost, 0, f"[{PARKMANAGER}]", "Open sequence complete", seconds=limit))
        state = self.park_state(ost, "park", "the opening's state, in the dump and the devices",
                                {k: v for k, v in cfg["opened"].items() if k != "opened"})
        observed["opened"] = dict(state, opened=opened is not None)
        say(f"Auto, the opening: {observed['opened']}")
        ost.close()

        def restarted(label, expected):
            ost = self.timed("park", f"a client's dump ({label})", limit, lambda: self.connect_kept(limit))
            if ost is None or not self.timed("park", f"parkmanager in the dump ({label})", limit, lambda: self.wait_dump(
                    ost, lambda: PARKMANAGER in (ost.modules or []), limit)):
                return ost, {"mode": None, "phase": None}
            return ost, self.park_state(ost, label, "its mode and phase restored", expected, devices=False)

        # its worker killed: it comes back alone
        self.kill_worker("park")
        ost, observed["after_worker_restart"] = restarted("park", cfg["after_worker_restart"])
        say(f"its worker killed: {observed['after_worker_restart']}")
        ost.close()
        # ostserver killed, then started again (as systemd does)
        os.kill(self.ost_pid(), signal.SIGKILL)
        self.timed("park", "ostserver and its workers gone", limit,
                   lambda: self.poll(lambda: not [n for n in processes() if n == "ostserver" or n.startswith("worker:")], limit))
        self.passes.append("park-restarted")
        loads = len(self.run_log())
        self.start_ostserver("park", "park-restarted", fake)
        ost, observed["after_ostserver_restart"] = restarted("park-restarted", cfg["after_ostserver_restart"])
        say(f"ostserver killed, then started again: {observed['after_ostserver_restart']}")
        # The restarted OST loads the weather station's saved configuration twice: the controller at the device's
        # connection (CONFIG_LOAD), parkmanager at its start (startup.confsatstart). A load that reaches the
        # simulator after the alert puts its WEATHER_CONTROL back to the saved value, and the alert is lost (trial
        # run 4977, eight passes of eight: Weather=1, then 2 to 4 ms later « Loading device configuration... » twice,
        # Weather=0; the closing never started). The alert waits for the controller's load to be sent, and is held
        # (weather_alert()): parkmanager's own load may come later, or not at all (park_ready()).
        controller = self.timed("park", "the controller's load of the weather station's configuration (park-restarted)", limit,
                                lambda: self.wait_log(ost, loads, "Sent config load command for device: Weather Simulator",
                                                      seconds=limit))
        module = next((l for l in self.run_log(loads) if f"[{PARKMANAGER}]" in l
                       and "Loading device conf for Weather Simulator" in l), None)
        say(f"the weather station's configuration loaded again by the restart: by the controller {controller is not None}, "
            f"by parkmanager {module is not None} (so far)")
        # the weather alert, after both restarts: the watch they kept must start the closing
        mark = len(self.run_log())
        closing = self.weather_alert(ost, mark)
        observed["closing_started"] = closing is not None
        ost.close()
        self.show_waits("park")
        self.teardown()

        # the closing cut by a restart, from a fresh start of its own
        self.fresh_run("park-closing")
        ost = self.start_masters("park", "park-closing", fake, part="park")
        self.park_ready(ost, "park-closing")
        ost.set_value(PARKMANAGER, "actions", "auto", True)
        self.timed("park", "the opening (« Open sequence complete », park-closing)", limit,
                   lambda: self.wait_log(ost, 0, f"[{PARKMANAGER}]", "Open sequence complete", seconds=limit))
        mark = len(self.run_log())
        closing = self.weather_alert(ost, mark)
        # Killed once the mount is sent home, while the closing waits for it: the moment read in the
        # log (what the module says with or without L6.9), then its phase, for at most 3 s (30 s of
        # its clock, half a step): a window kept narrow on purpose, not an attente of an event.
        home = self.timed("park", "the mount sent home (« Sending mount to home position »)", limit,
                          lambda: self.wait_log(ost, mark, f"[{PARKMANAGER}]", "Sending mount to home position", seconds=limit))
        self.wait_dump(ost, lambda: self.automation(ost, fresh=False)["phase"] == cfg["kill_in_phase"], 3)
        killed_in = self.automation(ost)
        ost.close()
        say(f"the closing started: {closing is not None}; the mount sent home: {home is not None} ({killed_in})")
        observed["after_closing_restart"] = None
        if home is not None:
            self.kill_worker("park-closing")
            ost, state = restarted("park-closing", lambda got: got["mode"] == cfg["after_closing_restart"]["mode"]
                                   and (got["phase"] in CLOSING_PHASES) == cfg["after_closing_restart"]["closing"])
            observed["after_closing_restart"] = {"mode": state["mode"], "closing": state["phase"] in CLOSING_PHASES}
            say(f"its worker killed during the closing: {observed['after_closing_restart']}")
        else:
            ost = self.timed("park", "a client's dump (park-closing)", limit, lambda: self.connect_kept(limit))
        done = self.timed("park", "the end of the closing (« Close sequence complete »)", limit, lambda: self.wait_log(
            ost, mark, f"[{PARKMANAGER}]", "Close sequence complete", seconds=limit)) if ost else None
        if ost is not None:
            state = self.park_state(ost, "park-closing", "the closing's state, in the dump and the devices",
                                    {k: v for k, v in cfg["closed"].items() if k != "closed"})
        else:
            state = dict(self.devices_state(), mode=None, phase=None)
        observed["closed"] = dict(state, closed=done is not None)
        say(f"the end of the closing: {observed['closed']}")
        for line in [l for l in self.run_log() if f"[{PARKMANAGER}]" in l and "conf for" not in l][-40:]:
            print(f"    {line}", flush=True)
        if ost is not None:
            ost.close()
        self.teardown()

        self.park_parking(fake, observed)
        self.show_waits("park")
        self.observed["park"] = observed
        for key in ("opened", "after_worker_restart", "after_ostserver_restart", "closing_started",
                    "after_closing_restart", "closed", "parking_restart", "parking_closed"):
            if observed[key] != cfg[key]:
                self.failures.append(f"park: {key} is {observed[key]}, expectations.json says {cfg[key]}")
        self.teardown()

    def park_parking(self, fake, observed):
        """The case of #640, from a fresh start of its own: Auto, the opening, a weather alert, the closing;
        parkmanager's worker killed once its order to park is sent, while the mount parks (`WaitingPark`).
        Killed on the event, not in a window: the phase `WaitingPark` in the module's own file of its mode and
        phase (written after the order is sent, L6.9) and the mount's TELESCOPE_PARK busy, read every 0.1 s,
        no client open meanwhile. Then the restored module's first step (its first line on the phase after the
        restart: « Parking mount », the order sent again, or « Phase WaitingPark … resumed ») and the state of
        the mount's parking read at once: the case is played only if the parking is still under way then
        (`parking_restart`), INDI's telescope aborting a parking that receives a second PARK. And the end of
        the closing (`parking_closed`): the mount parked, the dome closed, the module Idle."""
        cfg = self.expect["park"]
        limit = cfg["wait_s"]
        self.fresh_run("park-parking")
        ost = self.start_masters("park", "park-parking", fake, part="park")
        self.park_ready(ost, "park-parking")
        ost.set_value(PARKMANAGER, "actions", "auto", True)
        self.timed("park", "the opening (« Open sequence complete », park-parking)", limit,
                   lambda: self.wait_log(ost, 0, f"[{PARKMANAGER}]", "Open sequence complete", seconds=limit))
        mark = len(self.run_log())
        closing = self.weather_alert(ost, mark)
        ost.close()
        saved = os.path.join(self.run_dir, "media", PARKMANAGER, "parkmanager-state.json")
        park_state = f"{MOUNT}.TELESCOPE_PARK._STATE"

        def parking():
            try:
                with open(saved) as f:
                    phase = json.load(f).get("phase")
            except (OSError, ValueError):
                return False
            return phase == "WaitingPark" and indi_getprop(park_state).get(park_state) == "Busy"
        sent = closing is not None and self.timed(
            "park", "the order to park sent (« WaitingPark » saved, the mount's TELESCOPE_PARK busy)", limit,
            lambda: self.poll(parking, limit))
        observed["parking_restart"] = {"killed_parking": bool(sent), "parking_at_first_step": False}
        ost = None
        if sent:
            restart = len(self.run_log())
            t = time.monotonic()
            self.kill_worker("park-parking")

            def first_step():
                return next((l for l in self.run_log(restart) if f"[{PARKMANAGER}]" in l and (
                    "Parking mount" in l or ("Phase WaitingPark" in l and "resumed" in l))), None)
            step = self.timed("park", "the restored module's first step on its phase", limit,
                              lambda: self.poll(first_step, limit, every=0.02) and first_step())
            mount = indi_getprop(park_state).get(park_state) if step else None
            say(f"its worker killed while the mount parks: its first step {time.monotonic() - t:.1f} s after the kill, "
                f"« {step} », the mount's parking then {mount}")
            observed["parking_restart"]["parking_at_first_step"] = mount in ("Busy", "Alert")
            ost = self.timed("park", "a client's dump (park-parking)", limit, lambda: self.connect_kept(limit))
        else:
            say(f"the closing started: {closing is not None}; the order to park sent: {bool(sent)}")
        done = self.timed("park", "the end of the closing (« Close sequence complete », park-parking)", limit,
                          lambda: self.wait_log(ost, mark, f"[{PARKMANAGER}]", "Close sequence complete",
                                                seconds=limit)) if ost else None
        if ost is not None:
            state = self.park_state(ost, "park-parking", "the closing's state, in the dump and the devices",
                                    {k: v for k, v in cfg["parking_closed"].items() if k != "closed"})
        else:
            state = dict(self.devices_state(), mode=None, phase=None)
        observed["parking_closed"] = dict(state, closed=done is not None)
        say(f"the parking cut by a restart: {observed['parking_restart']}; the end of the closing: {observed['parking_closed']}")
        for line in [l for l in self.run_log() if f"[{PARKMANAGER}]" in l and "conf for" not in l][-40:]:
            print(f"    {line}", flush=True)
        if ost is not None:
            ost.close()

    # -- 12. the relay of the modules' events to the workers (the lot L10) -----------------------

    @staticmethod
    def device_lists(lovs, modules):
        """The lists of devices (`DRIVER_INTERFACE-*`) of `modules` in `lovs` (ost_client's
        module -> list -> values): {"lists": {list: [devices]}, the same in every module that has
        them, "modules": [those modules], "differ": {module: its lists} for a module whose lists are
        not the others'}."""
        per = {}
        for module in sorted(modules):
            got = {k: sorted(v) for k, v in (lovs.get(module) or {}).items() if k.startswith("DRIVER_INTERFACE-")}
            if got:
                per[module] = got
        first = per[min(per)] if per else {}
        return {"lists": first, "modules": sorted(per),
                "differ": {m: v for m, v in per.items() if v != first}}

    @staticmethod
    def worker_messages(trace, holders):
        """What ostserver wrote to each worker's socket, from the trace of its writes (`strace -ttt
        -yy -xx`, STRACE_WRITE): [(worker, the time of the write that ended the message, the message
        as JSON or None)], in order, and the number of writes strace cut."""
        streams, out, cut = {}, [], 0
        with open(trace, errors="replace") as f:
            for line in f:
                m = STRACE_WRITE.match(line)
                if not m or m.group(4) not in holders:
                    continue
                if m.group(6):
                    cut += 1
                data = bytes.fromhex(m.group(5).replace("\\x", ""))[:max(0, int(m.group(8)))]
                *whole, streams[m.group(4)] = (streams.get(m.group(4), b"") + data).split(b"\n")
                for raw in whole:
                    try:
                        message = json.loads(raw)
                    except ValueError:
                        message = None
                    out.append((holders[m.group(4)], float(m.group(1)), message))
        return out, cut

    @staticmethod
    def controller_payload(name, inner, prp):
        """The payload Controller::onModuleEvent()'s switch gives the other modules for an event `name`
        (`el`...) of a module whose client message body is `inner` (ModuleJsonDumper()'s), on property
        `prp`: the module's name for dm, the property's state for ps, nothing for dp, the bare property
        for the property's events (PropertyJsonDumper()'s, which ModuleJsonDumper() wraps in {"p": ...}),
        the whole body otherwise. A KeyError when the body does not hold it."""
        if name == "dm":
            raise KeyError("dm: its payload is the module's name")
        if name == "dp":
            return None
        if name in ("ps",):
            return inner["p"][prp]["status"]
        if name in ("de", "ee", "gc", "gu", "gd", "gr", "aa", "ev", "el", "ap", "ea"):
            if not prp:
                return None  # a module's own aa names no property
            return inner["p"][prp]
        return inner

    def relayed_payloads(self, messages, client_messages, window):
        """For each type of event, the other modules' events ostserver wrote to its workers (`messages`,
        worker_messages()) within `window` (the watcher's, with a margin), each payload against the one the
        controller's switch gives for the same event as the watcher received it: {type: {"relayed": n,
        "same": n, "differ": n, "unmatched": n}}; `unmatched` is an event the watcher has no message of."""
        start, end = window[0] + 0.5, window[1] - 0.5
        expected = {}  # (type, module, prp) -> [canonical expected payloads]
        for _, message in client_messages:
            if not isinstance(message, dict):
                continue
            for event, body in message.items():
                name = event.split("-", 1)[0].strip()
                if not isinstance(body, dict):
                    continue
                for module, inner in body.items():
                    if name == "dm":
                        expected.setdefault((name, module, ""), []).append(json.dumps(module, sort_keys=True))
                        continue
                    if not isinstance(inner, dict):
                        continue
                    props = list((inner.get("p") or {}).keys()) if isinstance(inner.get("p"), dict) else []
                    for prp in props + [""]:
                        try:
                            value = self.controller_payload(name, inner, prp)
                        except (KeyError, TypeError):
                            continue
                        expected.setdefault((name, module, prp), []).append(json.dumps(value, sort_keys=True))
        out = {}
        for _, at, message in messages:
            if not isinstance(message, dict) or message.get("cmd") != "otherModuleEvent" or not start <= at <= end:
                continue
            evt = message.get("evt")
            name = EV_TYPES[evt] if isinstance(evt, int) and evt < len(EV_TYPES) else str(evt)
            row = out.setdefault(name, {"relayed": 0, "same": 0, "differ": 0, "unmatched": 0})
            row["relayed"] += 1
            key = (name, message.get("mod", ""), message.get("prp", "") if name != "dp" else "")
            candidates = expected.get(key)
            if not candidates:
                row["unmatched"] += 1
            elif json.dumps(message.get("data"), sort_keys=True) in candidates:
                row["same"] += 1
            else:
                row["differ"] += 1
                if row["differ"] <= 2:
                    say(f"relay: {name} of {key[1]}.{key[2]}: relayed {json.dumps(message.get('data'))[:300]}; "
                        f"the controller's {candidates[0][:300]}")
        return out

    @staticmethod
    def relay_lists_story(watcher, ost, asked, dumped):
        """When the watcher's lists of devices are not a fresh dump's: for each list that differs, what the
        watcher was given of it, in order, from its connection (`asked`; its dump read at `dumped`): the time,
        the event (`d` its dump, `lc` a list's change, `aa` a module's announce), the values."""
        say(f"relay: the watcher connected from 0, its dump read at +{dumped - asked:.3f} s")
        for module in sorted(ost.modules or []):
            for key in sorted((ost.lovs.get(module) or {}).keys()):
                if not key.startswith("DRIVER_INTERFACE-"):
                    continue
                fresh = sorted((ost.lovs.get(module) or {}).get(key, {}).values())
                held = sorted((watcher.lovs.get(module) or {}).get(key, {}).values())
                if fresh == held:
                    continue
                story = watcher.lov_history.get((module, key), [])
                say(f"relay: {module}.{key}: in a fresh dump {fresh}, followed by the watcher {held}; "
                    f"what the watcher was given of it ({len(story)}, the last 12):")
                for at, event, values in story[-12:]:
                    say(f"relay:   +{at - asked:.3f} s {event.split('-', 1)[0]}: {sorted(values.values())}")

    @staticmethod
    def relay_when(messages, window, set_at):
        """When ostserver wrote the other modules' `el` and `fc` to the workers (`messages`, worker_messages()):
        before the window relayed_payloads() judges (from the watcher's dump read, 0.5 s more), in it before the sequencer's filter wheel is set again (`set_at`), after; and when the SV was
        written to the sequencer's worker. Returns how many of the sequencer's `el` came after the SV."""
        start = window[0] + 0.5
        rows = {}
        orders = []
        for worker, at, message in messages:
            if (worker == f"worker:{SEQUENCER}" and at >= set_at and isinstance(message, dict)
                    and (message.get("cmd") or message.get("ev")) == "SV"):
                orders.append(round(at - set_at, 3))
            if not isinstance(message, dict) or message.get("cmd") != "otherModuleEvent":
                continue
            evt = message.get("evt")
            name = EV_TYPES[evt] if isinstance(evt, int) and evt < len(EV_TYPES) else str(evt)
            if name not in ("el", "fc"):
                continue
            row = rows.setdefault(f"{name} of {message.get('mod', '')}", [0, 0, 0])
            row[0 if at < start else 1 if at < set_at else 2] += 1
        say(f"relay: the el and fc written to the workers, before the judged window, in it before the SV, after "
            f"the SV (the window from +{start - set_at:.3f} s of the SV): "
            f"{ {k: tuple(v) for k, v in sorted(rows.items())} }; the SV written to {SEQUENCER}'s worker at "
            f"+{orders} s")
        return rows.get(f"el of {SEQUENCER}", [0, 0, 0])[2]

    def relay(self):
        """OST on `relay` (the masters' modules and the monitor: the sequencer, the planner and the
        monitor read the other modules' events, the four others do not), ostserver under strace (its writes, not its
        workers'). Once every module is loaded and every device connected: the mount asked to
        connect while it is connected, its driver sending its CONNECTION again, unchanged, and the
        lists (`lc`) each module sends then (L10.1); the lists of devices a client reads in a dump,
        and those a client that read one dump then only the events holds (L10.1 must not change
        them); a goto of the navigator and the inspector's shot. Then what ostserver wrote to each
        worker from its start: the lists relayed (L10.2), the workers the other modules' events
        reached (L10.3), those that heard the navigator during its goto."""
        cfg = self.expect["relay"]
        say("== the relay of the modules' events to the workers (L10)")
        self.fresh_run("relay")
        self.teardown()
        self.passes = ["relay"]
        trace = os.path.join(self.run_dir, "strace.txt")
        self.start_ostserver("relay", "relay", prefix=("strace", "-qq", "-ttt", "-yy", "-xx", "-s", "1048576", "-e",
                                                       "trace=write", "-e", "signal=none", "-o", trace))
        # A DU waits for each worker's dump, 1 s at most each: seven starting take more than the 2 s
        # connect() gives it by default.
        asked = time.time()
        watcher = self.connect(90, 15.0)  # one dump, then only the events: the lists as a page follows them
        dumped = time.time()
        if watcher is not None:
            watcher.raw = []  # every message, for the payloads the workers receive (L5.2)
        ost = self.connect(90, 15.0)
        want = set(cfg["modules"]) - {"GlobalDatastore"}
        follow = lambda: watcher.pump(0.2)  # noqa: E731  (never let the watcher's events pile up)
        if (watcher is None or ost is None
                or not self.wait_dump(ost, lambda: follow() or want <= set(ost.modules or []), 90)):
            self.show_log("relay")
            raise RuntimeError(f"OST on `relay` lacks {sorted(want - set(ost.modules or [])) if ost else want}")
        if not self.wait_dump(ost, lambda: follow() or all(device_connected(d) for d in MASTER_DRIVERS), 90):
            self.show_log("relay")
            raise RuntimeError(f"on `relay`, not connected: {[d for d in MASTER_DRIVERS if not device_connected(d)]}")
        # The mount unparked: the telescope simulator starts as it was left (its park data), and the
        # part `park`, before this one, leaves it parked - a goto would be refused.
        subprocess.run(["indi_setprop", f"{MOUNT}.TELESCOPE_PARK.UNPARK=On"], capture_output=True, text=True)
        unparked = self.wait_dump(ost, lambda: follow() or indi_getprop(f"{MOUNT}.TELESCOPE_PARK.PARK").get(
            f"{MOUNT}.TELESCOPE_PARK.PARK") == "Off", 30)
        say(f"relay: {MOUNT} unparked: {unparked}")
        watcher.pump(self.expect["settle_before_kill_s"])
        observed = {}

        # The mount's CONNECTION sent again, unchanged: what each module's lists send.
        mark = len(watcher.events)
        out = subprocess.run(["indi_setprop", f"{MOUNT}.CONNECTION.CONNECT=On"], capture_output=True, text=True)
        watcher.pump(cfg["unchanged_wait_s"])
        lc = {m: 0 for m in cfg["modules"]}
        for event, mods in watcher.events[mark:]:
            if event.split("-", 1)[0] == "lc":  # OST names its events "lc-lov create" (EvToString)
                for m in mods:
                    lc[m] = lc.get(m, 0) + 1
        observed["lc_on_unchanged_connection"] = lc
        say(f"relay: {MOUNT} asked to connect, connected already (indi_setprop {out.returncode}"
            f"{' ' + out.stderr.strip() if out.stderr.strip() else ''}): the lists each module sent in "
            f"{cfg['unchanged_wait_s']} s {lc}")

        # The lists of devices: a fresh dump's, and the watcher's.
        watcher.pump(1.0)
        ost.dump(10.0)
        observed["device_lists"] = self.device_lists(ost.lovs, ost.modules or [])
        followed = self.device_lists(watcher.lovs, ost.modules or [])
        observed["followed_equal_dump"] = followed == observed["device_lists"]
        say(f"relay: the lists of devices in a dump {observed['device_lists']}")
        if not observed["followed_equal_dump"]:
            say(f"relay: the lists the watcher followed by the events {followed}")
            self.relay_lists_story(watcher, ost, asked, dumped)
        counts = {}
        for event, _ in watcher.events:
            counts[event] = counts.get(event, 0) + 1
        say(f"relay: what the watcher received, by event {dict(sorted(counts.items()))}")
        # The watcher stays connected until the shot is over: OST keeps a client's grant by its
        # address and forgets it when any client of that address leaves (WShandler,
        # socketDisconnected()), after which the other client's SV are refused (« Client not granted
        # for updates »).

        # The sequencer's filter wheel set again, to the same device: refreshFilterLov() clears and fills
        # its elements' lists of filters, an `el` for each change (PropertyMulti::OnLovChanged()), which the
        # workers that listen receive (L5.2).
        filter_device = ost.value(SEQUENCER, "devices", "filter")
        mark = len(watcher.events)
        log_mark = len(self.run_log())
        set_at = time.time()
        ost.send({"SV": {"m": {SEQUENCER: {"p": {"devices": {"e": {"filter": filter_device}}}}}}})
        # Until the watcher has received the sequencer's `el` (its lists of filters filled again), bounded.
        self.timed("relay", "the sequencer's el", cfg["el_wait_s"], lambda: watcher.pump(cfg["el_wait_s"], lambda: any(
            event.split("-", 1)[0] == "el" and SEQUENCER in mods for event, mods in watcher.events[mark:])))
        ost.pump(0.2)
        say(f"relay: {SEQUENCER}'s filter wheel set again to {filter_device!r}")
        els = [at for at, m in watcher.raw if at >= set_at and isinstance(m, dict)
               and any(k.split("-", 1)[0] == "el" and isinstance(b, dict) and SEQUENCER in b for k, b in m.items())]
        say(f"relay: the watcher received {len(els)} el of {SEQUENCER} after the SV"
            f"{f', the first {els[0] - set_at:.3f} s after it' if els else ''}")

        # A goto, then the inspector's shot.
        marks = {}
        t = time.time()
        reached, start, end, _ = ost.goto(NAVIGATOR, 60)
        ost.wait_idle(NAVIGATOR, "gototarget", 60)
        marks["goto"] = (t, time.time())
        t = time.time()
        url, why = ost.shoot(INSPECTOR, 60)
        ost.wait_idle(INSPECTOR, "shoot", 30)
        marks["shot"] = (t, time.time())
        watcher.pump(1.0)
        # From the watcher's dump, not from its first message after it: a watcher that receives nothing more
        # before the SV (its dump the last of the start's messages) would have its window open after the SV,
        # the sequencer's `el` outside it (#607).
        watched = (dumped, time.time())
        client_messages = watcher.raw
        watcher.close()
        observed["goto_reached"] = reached
        observed["shot"] = url is not None
        say(f"relay: the goto of {NAVIGATOR} from {start} to {end}: reached {reached}; the shot of {INSPECTOR}: "
            f"{url or why}")
        if not reached or url is None:
            for line in [l for l in self.run_log() if any(f"[{m}]" in l for m in (NAVIGATOR, INSPECTOR, PARKMANAGER))][-40:]:
                print(f"    {line}", flush=True)
        ost.close()
        holders = {}
        for name, pids in processes().items():
            if name.startswith("worker:") and len(pids) == 1:
                for inode in socket_inodes(pids[0]):
                    holders[str(inode)] = name
        self.teardown()
        time.sleep(1)

        # What ostserver wrote to each worker.
        messages, cut = self.worker_messages(trace, holders)
        per = {w: {"messages": 0, "other_module_events": 0, "lc": 0, "by_phase": {}, "kinds": {}}
               for w in sorted(set(holders.values()))}
        heard = set()
        for worker, at, message in messages:
            row = per[worker]
            row["messages"] += 1
            kind = (message.get("cmd") or message.get("ev") or "?") if isinstance(message, dict) else "unreadable"
            row["kinds"][kind] = row["kinds"].get(kind, 0) + 1
            if not isinstance(message, dict) or message.get("cmd") != "otherModuleEvent":
                continue
            phase = next((k for k, (a, b) in marks.items() if a <= at <= b), "start" if at < marks["goto"][0] else "after")
            evt = message.get("evt")
            row["other_module_events"] += 1
            row["by_phase"][phase] = row["by_phase"].get(phase, 0) + 1
            if isinstance(evt, int) and evt < len(EV_TYPES) and EV_TYPES[evt] == "lc":
                row["lc"] += 1
            if phase == "goto" and message.get("mod") == NAVIGATOR:
                heard.add(worker)
        for worker, row in per.items():
            say(f"relay: ostserver to {worker}: {row['messages']} messages, of which {row['other_module_events']} "
                f"other modules' events ({row['lc']} lc), by phase {row['by_phase']}; by kind {row['kinds']}")
        observed["payloads"] = self.relayed_payloads(messages, client_messages, watched)
        observed["payloads_differ"] = {k: v for k, v in observed["payloads"].items() if v["differ"]}
        observed["el_checked"] = observed["payloads"].get("el", {}).get("same", 0) > 0
        if not self.relay_when(messages, watched, set_at):
            say(f"relay: no el of {SEQUENCER} written to the workers after the SV; its log from the SV on:")
            for line in [l for l in self.run_log(log_mark) if f"[{SEQUENCER}]" in l][:40]:
                print(f"    {line}", flush=True)
        say(f"relay: the payloads the workers received of the other modules' events, against the controller's: "
            f"{observed['payloads']}")
        observed["writes_cut"] = cut
        observed["to_workers"] = per
        observed["phases_s"] = {k: round(b - a, 1) for k, (a, b) in marks.items()}
        observed["lc_to_workers"] = sum(r["lc"] for r in per.values())
        observed["receivers"] = sorted(w for w, r in per.items() if r["other_module_events"])
        observed["heard_navigator_during_goto"] = sorted(heard)
        self.observed["relay"] = observed
        if not per or not any(r["messages"] for r in per.values()):
            self.failures.append("relay: nothing read of what ostserver wrote to its workers (strace)")
        for key in ("lc_on_unchanged_connection", "device_lists", "followed_equal_dump", "goto_reached", "shot",
                    "lc_to_workers", "receivers", "heard_navigator_during_goto", "payloads_differ", "el_checked"):
            if observed[key] != cfg[key]:
                self.failures.append(f"relay: {key} is {observed[key]}, expectations.json says {cfg[key]}")

    # -- 12 bis. the envelope between ostserver and its workers (T6, the lot L5) ----------------

    @staticmethod
    def envelope_env(bindir, label, env):
        """The variables of `label`'s workers (counted_host()'s file env-<label>): its test hooks."""
        with open(os.path.join(bindir, f"env-{label}"), "w") as f:
            f.write("".join(f"{k}={v}\n" for k, v in env.items()))

    @staticmethod
    def started_at(pid):
        """When process `pid` started, in time.time()'s seconds (its starttime in /proc, 10 ms)."""
        with open(f"/proc/{pid}/stat") as f:
            ticks = int(f.read().rsplit(")", 1)[1].split()[19])
        with open("/proc/uptime") as f:  # not /proc/stat's btime, whole seconds
            boot = time.time() - float(f.read().split()[0])
        return boot + ticks / os.sysconf("SC_CLK_TCK")

    def envelope(self):
        """The lot L5's envelope (T6), OST on `bench` with a worker's host of the bench's (counted_host()),
        each module an inspector loaded by ML under a label of its own, its test hooks set for its workers
        alone (the file env-<label>). `version`: a worker that announces another version of the envelope
        (L5.3), on demand. `natural`: the log of a module's start (onAfterInit(), « Indi server connected »)
        at a start and at a reload, no hook (O-040's measure). `connection_delayed` and `early_log`: the
        same with the worker's connection delayed (L5.6, L5.7). `dump_late` and `dump_fresh`: a DU whose
        answer comes late, a value set, the next DU, a new worker each time (L5.8, L5.9). Before them, on
        `clients`, played first, `client_flow`: what a client receives of a scripted sequence, against the reference
        recorded on the series without the lot (criterion 7 of T6).

        Every order waits for the event that says OST can take it, every reading for the event it reads, each
        up to `event_wait_s` (an absence is a red) and journaled with its duration, the client never closed for
        another (connect_kept()); what stays a duration is what is measured: the restarts that must not come
        within `no_restart_wait_s`, the delay `connect_delay_s` and its 0.8, the DU the hook delays (1 s) and the
        SV it must follow, the window of the client flow. So the verdicts do not depend on the machine's
        speed (trial runs of #559, 5_App/ost/README.md)."""
        cfg = self.expect["envelope"]
        say("== the envelope between ostserver and its workers (L5)")
        observed = {}
        self.observed["envelope"] = observed
        # First: the client flow needs nothing but the protocol, and a defect of the protocol must not stop
        # the part before it is judged.
        try:
            self.envelope_client_flow(cfg, observed)
        except RuntimeError as e:
            say(f"envelope: the client flow stopped: {e}")
            self.failures.append(f"envelope: the client flow stopped: {e}")
        self.teardown()
        self.fresh_run("envelope")
        self.teardown()
        bindir, launches = self.counted_host("envelope-bin")
        self.passes = ["envelope"]
        self.start_ostserver("bench", "envelope", bindir=bindir)
        limit = cfg["event_wait_s"]
        ost = self.timed("envelope", "a client's dump (envelope)", limit, lambda: self.connect_kept(limit))
        steps = (self.envelope_version, self.envelope_start_logs, self.envelope_slow_dump)
        # The nominal state read in fresh dumps: the navigator sends the mount's position on a change of its
        # declination only (ost_client.goto()), and a dump that came before it was known is not followed by one.
        if ost is None or not self.timed("envelope", "the nominal state (wait_ready)", limit,
                                         lambda: self.wait_dump(ost, lambda: self.nominal_state(ost), limit)):
            self.show_log("envelope")
            self.failures.append("envelope: OST on `bench` did not reach its nominal state")
            steps = ()  # what was observed before is still judged
        for step in steps:
            try:
                step(ost, cfg, observed, bindir, launches)
            except RuntimeError as e:
                say(f"envelope: {step.__name__} stopped: {e}")
                self.failures.append(f"envelope: {step.__name__} stopped: {e}")
        if ost is not None:
            ost.close()
        self.show_logs(15)
        self.show_waits("envelope")
        self.teardown()
        for key in cfg["judged"]:
            if observed.get(key) != cfg[key]:
                self.failures.append(f"envelope: {key} is {observed.get(key)}, expectations.json says {cfg[key]}")

    def envelope_version(self, ost, cfg, observed, bindir, launches):
        """A module on demand whose worker announces the version `forced_version`: refused, logged as an
        error with both versions, not in the DU, started once: neither the restart of a fall nor an order
        starts it again; a CS saves it, its profile and its mark; ostserver goes on answering."""
        label = "Refused"
        self.envelope_env(bindir, label, {"OST_TEST_ENVELOPE_VERSION": cfg["forced_version"]})
        mark = len(self.run_log())
        ost.send({"ML": {"lib": "inspector", "label": label, "profile": "bench", "ondemand": True}})

        def refusal():
            return next((line for line in self.run_log(mark) if f"[{label}]" in line and "envelope version" in line), None)

        def registered():
            return isinstance((ost.last_dump or {}).get("m", {}).get(label), dict)
        self.timed("envelope", f"{label}'s refusal in the log, or its registration", cfg["event_wait_s"],
                   lambda: self.wait_dump(ost, lambda: refusal() is not None or registered(), cfg["event_wait_s"]))
        ost.pump(cfg["no_restart_wait_s"])  # a fall's restart comes 1 s after it, the next 2 s later
        after_wait = launches(label)
        ost.send({"SV": {"m": {label: {"p": {"parms": {"e": {"exposure": cfg["order_exposure"]}}}}}}})
        ost.pump(cfg["no_restart_wait_s"])
        after_order = launches(label)
        left = processes().get(f"worker:{label}")
        ost.send({"CS": {"name": cfg["saved"]}})
        limit = cfg["event_wait_s"]

        def saved():
            db = sqlite3.connect(os.path.join(self.run_dir, "ost.db"), timeout=limit)
            try:
                row = db.execute("SELECT MODULETYPE, PROFILENAME FROM CONFIGURATIONS WHERE CONFIGNAME=? AND MODULELABEL=?",
                                 (cfg["saved"], label)).fetchone()
                try:
                    marks = [r[0] for r in db.execute("SELECT MODULELABEL FROM CONFIGURATIONS_ONDEMAND WHERE CONFIGNAME=?",
                                                      (cfg["saved"],))]
                except sqlite3.OperationalError:
                    marks = []
            finally:
                db.close()
            return row, marks
        # The configuration written, Refused's row and its mark: read once they are there, or at the limit.
        def written():
            try:
                row, marks = saved()
            except sqlite3.OperationalError:  # its tables locked by the writer
                return False
            return row is not None and label in marks
        self.timed("envelope", "the configuration saved (CS), Refused's row and its mark", limit,
                   lambda: self.poll(lambda: not ost.pump(0.2) and written(), limit, 0))
        row, marks = saved()
        dumped = self.timed("envelope", "a dump after the CS", limit, lambda: ost.dump(limit))
        line = refusal()
        versions = re.search(r"envelope version (-?\d+), ostserver speaks version (-?\d+)", line or "")
        observed["version"] = {
            "refused_as_error": bool(line) and "[ERROR]" in line,
            "versions": [int(versions.group(1)), int(versions.group(2))] if versions else None,
            "in_the_dump": dumped is not None and label in dumped,
            "processes_after_restart_delay": after_wait,
            "processes_after_an_order": after_order,
            "worker_left": bool(left),
            "saved": {"profile": row[1] if row else None, "ondemand": label in marks},
            "ostserver_answers": self.ost.poll() is None and dumped is not None}
        say(f"envelope: a worker of the envelope version {cfg['forced_version']}: {observed['version']}; "
            f"logged: {line}; saved as {row}")
        ost.send({"MK": {"name": label}})
        self.envelope_gone(ost, label, "MK")

    def envelope_gone(self, ost, label, why):
        """After the MK of `label`: until its worker is gone and it is out of the dump, up to `event_wait_s`
        each; journaled. The next ML of the same label needs both."""
        limit = self.expect["envelope"]["event_wait_s"]
        self.timed("envelope", f"{label}'s worker gone ({why})", limit,
                   lambda: self.poll(lambda: not ost.pump(0.2) and not processes().get(f"worker:{label}"), limit, 0))
        self.timed("envelope", f"{label} out of the dump ({why})", limit,
                   lambda: self.wait_dump(ost, lambda: ost.modules is not None and label not in ost.modules, limit))

    def envelope_start(self, ost, label, phase, delay_s):
        """`label` loaded by ML; its worker's start, then its connection (the module's announce, its aa,
        received); whether the log of its start (onAfterInit()) reached the controller's log. Then MK, its
        worker gone. Returns (seconds from the process's start to the announce, the log came)."""
        limit = self.expect["envelope"]["event_wait_s"]
        mark = len(self.run_log())
        ost.raw = []
        ost.send({"ML": {"lib": "inspector", "label": label, "profile": "bench"}})
        # Its process read at once (every 20 ms, nothing else done): its start is the measure's origin.
        self.timed("envelope", f"{label}'s worker started ({phase})", limit,
                   lambda: self.poll(lambda: bool(processes().get(f"worker:{label}")), limit, 0.02))
        pids = processes().get(f"worker:{label}")
        started = self.started_at(pids[0]) if pids else None

        def announced():
            return next((at for at, m in ost.raw if isinstance(m, dict) and any(
                k.startswith("aa") and isinstance(b, dict) and label in b for k, b in m.items())), None)
        self.timed("envelope", f"{label}'s announce ({phase})", limit + delay_s,
                   lambda: ost.pump(limit + delay_s, lambda: announced() is not None))
        at = announced()
        logged = self.timed("envelope", f"the log of {label}'s start (« Indi server connected », {phase})", limit,
                            lambda: self.wait_log(ost, mark, f"[{label}]", "Indi server connected", seconds=limit)) is not None
        ost.raw = None
        ost.send({"MK": {"name": label}})
        self.envelope_gone(ost, label, f"MK, {phase}")
        after = round(at - started, 2) if at is not None and started is not None else None
        say(f"envelope: {label}, {phase}: its announce {after} s after its process started; the log of its start "
            f"came: {logged}")
        return after, logged

    def envelope_start_logs(self, ost, cfg, observed, bindir, launches):
        """O-040: the log of a module's start (« Indi server connected », written by onAfterInit()), at a start
        and at a reload: without a hook (the measure), then with the worker's connection delayed (L5.6) by
        `connect_delay_s`, after the module's start."""
        natural, after, delayed, early = {}, {}, {}, {}
        self.envelope_env(bindir, "Early", {})
        for phase in ("start", "reload"):
            after[f"natural {phase}"], natural[phase] = self.envelope_start(ost, "Early", phase, 0)
        delay = cfg["connect_delay_s"]
        self.envelope_env(bindir, "Late", {"OST_TEST_CONNECT_DELAY_MS": int(delay * 1000)})
        for phase in ("start", "reload"):
            after[f"delayed {phase}"], early[phase] = self.envelope_start(ost, "Late", phase, delay)
            # The hook counts from the module's start, after its library's load: the announce comes later than
            # the delay after the process's start; 0.8 of it, against the 0.4 to 0.8 s of a worker without it.
            delayed[phase] = after[f"delayed {phase}"] is not None and after[f"delayed {phase}"] >= 0.8 * delay
        observed["natural"] = natural
        observed["connection_delayed"] = delayed
        observed["early_log"] = early
        observed["announced_after_s"] = after

    def envelope_slow_dump(self, ost, cfg, observed, bindir, launches):
        """O-039: a worker whose first answer to a DU comes late (L5.8's hook), alone, after the DU stopped
        waiting; a value of its module set; the next DU, which that late answer reaches first. The DU after
        the value must give it (L5.9). A new worker each repetition, its first DU the one delayed."""
        label = "Slow"
        self.envelope_env(bindir, label, {"OST_TEST_DELAY_FIRST_DUMP_ANSWER": 1})
        late, fresh, seen = [], [], []
        for rep, value in enumerate(cfg["slow_exposures"]):
            ost.values.pop(label, None)
            limit = cfg["event_wait_s"]
            mark = len(self.run_log())
            ost.send({"ML": {"lib": "inspector", "label": label, "profile": "bench"}})
            # Registered once its announce comes: no DU before the first of the pair, the one the hook delays.
            if not self.timed("envelope", f"{label}'s announce (repetition {rep + 1})", limit,
                              lambda: ost.pump(limit, lambda: label in ost.values)):
                raise RuntimeError(f"{label} does not register (repetition {rep + 1})")
            # Its start over (startup.confsatstart's last load, after its announce), read in the log alone:
            # a DU now would be the one the hook delays.
            self.timed("envelope", f"{label}'s start over (« Loading device conf for Telescope Simulator », repetition {rep + 1})",
                       limit, lambda: self.wait_log_quiet(ost, mark, f"[{label}]", "Loading device conf for Telescope Simulator",
                                                          seconds=limit))
            t = time.monotonic()
            first = ost.last_dump.get("m", {}).get(label, "absent") if ost.dump(limit) is not None else "no dump"
            took = time.monotonic() - t
            ost.send({"SV": {"m": {label: {"p": {"parms": {"e": {"exposure": value}}}}}}})
            ost.pump(0.2)
            second = self.dumped(ost, label, "parms", "exposure", cfg["event_wait_s"])
            late.append(first is None and took >= 1.0)
            fresh.append(second == value)
            seen.append(second)
            say(f"envelope: {label}, repetition {rep + 1}: the first DU in {took:.2f} s, its entry "
                f"{'a dump' if isinstance(first, dict) else first}; exposure set to {value}, the next DU gives {second}")
            ost.send({"MK": {"name": label}})
            self.envelope_gone(ost, label, f"MK, repetition {rep + 1}")
        observed["dump_late"] = late
        observed["dump_fresh"] = fresh
        observed["dump_seen"] = seen

    @classmethod
    def shape(cls, value, key=None):
        """A value's shape: its keys and the type of each value, through the dicts; a list, the shapes of
        its items, each once; the `values` of a list of values (LovJsonDumper's), whose keys are data (the
        devices indiserver has, the profiles...), the shapes of its values, each once."""
        if isinstance(value, dict) and key == "values":
            return {"<values>": sorted({json.dumps(cls.shape(v), sort_keys=True) for v in value.values()})}
        if isinstance(value, dict):
            return {k: cls.shape(v, k) for k, v in value.items()}
        if isinstance(value, list):
            return ["list", sorted({json.dumps(cls.shape(v), sort_keys=True) for v in value})]
        if isinstance(value, bool):
            return "bool"
        if isinstance(value, (int, float)):
            return "number"
        if isinstance(value, str):
            return "string"
        return "null"

    @classmethod
    def flow_kinds(cls, raw):
        """The messages a client received (ost_client's raw), by kind: their event, the modules they name
        and their properties, or the controller's key; for each kind, the shapes of its messages, each a
        SHA-256 (its first 16 digits) of its canonical JSON. Returns (kinds, {hash: canonical shape})."""
        kinds, shapes = {}, {}
        for _, message in raw:
            # The GlobalDatastore's lists of devices follow indiserver's drivers, which come when they come
            # (it connects 2.5 s after the start, O-045): not the client flow of what the sequence asks.
            if (isinstance(message, dict) and len(message) == 1 and next(iter(message)).startswith("lc")
                    and isinstance(next(iter(message.values())), dict)
                    and set(next(iter(message.values()))) <= {"GlobalDatastore"}):
                continue
            if not isinstance(message, dict):
                kinds.setdefault("not an object", set()).add("-")
                continue
            parts = []
            for event, body in sorted(message.items()):
                name = event.split("-", 1)[0].strip()
                if name == "d" or not isinstance(body, dict):
                    parts.append(name)
                    continue
                for module, inner in sorted(body.items()):
                    props = sorted(inner["p"]) if isinstance(inner, dict) and isinstance(inner.get("p"), dict) else []
                    parts.append(f"{name} {module} {','.join(props)}".strip())
            canonical = json.dumps(cls.shape(message), sort_keys=True, separators=(",", ":"))
            digest = hashlib.sha256(canonical.encode()).hexdigest()[:16]
            shapes[digest] = canonical
            kinds.setdefault(" + ".join(parts), set()).add(digest)
        return {k: sorted(v) for k, v in sorted(kinds.items())}, shapes

    def envelope_client_flow(self, cfg, observed):
        """OST on `clients` (the monitor, the inspector without INDI: nothing moves but what the client asks),
        a scripted sequence: a DU, a value set on the inspector, a monitor loaded by ML, a DU, the monitor
        unloaded (MK), a DU. What the client receives, by kind and shape (flow_kinds()), against
        `client_flow`, recorded on the series without the lot; and the values the sequence sets."""
        self.fresh_run("envelope-flow")
        self.teardown()
        self.passes = ["envelope-flow"]
        self.start_ostserver("clients", "envelope-flow")
        limit = cfg["event_wait_s"]
        ost = self.timed("envelope", "a client's dump (envelope-flow)", limit, lambda: self.connect_kept(limit))
        want = set(self.expect["clients"]["modules"])
        if ost is None or not self.timed("envelope", "the modules of `clients` in the dump", limit, lambda: self.wait_dump(
                ost, lambda: want <= {m for m, b in ((ost.last_dump or {}).get("m") or {}).items() if isinstance(b, dict)}, limit)):
            self.show_log("envelope-flow")
            raise RuntimeError("OST on `clients` lacks its modules")
        # The flow's window, as when the reference was recorded: it opens `flow_settle_s` after the modules are
        # there, the DU after the ML comes 2 s after Watcher's announce, the last DU 3 s after Watcher's removal,
        # and it closes 1 s after the last DU's answer; and each order waits first for what the one before it gives.
        ost.pump(cfg["flow_settle_s"])
        ost.raw = []
        self.timed("envelope", "the first DU of the flow", limit, lambda: ost.dump(limit))
        ost.values.get("Inspector", {}).get("parms", {}).pop("exposure", None)
        ost.send({"SV": {"m": {"Inspector": {"p": {"parms": {"e": {"exposure": cfg["flow_exposure"]}}}}}}})
        self.timed("envelope", "the exposure set, in an event", limit, lambda: ost.pump(
            limit, lambda: ost.value("Inspector", "parms", "exposure") is not None))
        monitor = self.expect["clients"]["monitor_profile"][1]
        ost.send({"ML": {"lib": "monitor", "label": "Watcher", "profile": monitor}})
        self.timed("envelope", "Watcher's announce (ML)", limit, lambda: ost.pump(limit, lambda: "Watcher" in ost.values))
        ost.pump(2.0)
        self.timed("envelope", "Watcher in the dump (ML)", limit, lambda: self.wait_dump(
            ost, lambda: "Watcher" in (ost.modules or []), limit))
        exposure_in_dump = self.dumped(ost, "Inspector", "parms", "exposure", fresh=False)
        mark = len(ost.events)
        ost.send({"MK": {"name": "Watcher"}})
        self.timed("envelope", "Watcher's removal (dm, MK)", limit, lambda: ost.pump(limit, lambda: any(
            e.split("-", 1)[0].strip() == "dm" and "Watcher" in mods for e, mods in ost.events[mark:])))
        ost.pump(3.0)
        self.timed("envelope", "the last DU of the flow", limit, lambda: ost.dump(limit))
        ost.pump(1.0)
        raw, ost.raw = ost.raw, None
        ost.close()
        events = [m for _, m in raw if isinstance(m, dict) and "d" not in m]
        def exposure(body):
            try:
                value = body["Inspector"]["p"]["parms"]["e"]["exposure"]
            except (KeyError, TypeError):
                return None
            return value.get("value") if isinstance(value, dict) else value
        exposure_in_event = any(exposure(b) == cfg["flow_exposure"] for m in events for b in m.values())
        kinds, shapes = self.flow_kinds(raw)
        observed["client_flow"] = kinds
        observed["client_flow_values"] = {"in_an_event": exposure_in_event, "in_the_dump": exposure_in_dump == cfg["flow_exposure"]}
        say(f"envelope: the client flow, {len(raw)} messages, {len(kinds)} kinds; the values {observed['client_flow_values']}")
        for kind, digests in kinds.items():
            say(f"envelope: flow | {kind} | {' '.join(digests)}")
        reference = cfg["client_flow"]
        for kind in sorted(set(kinds) | set(reference)):
            if kinds.get(kind) != reference.get(kind):
                say(f"envelope: flow differs on {kind}: here {kinds.get(kind)}, the reference {reference.get(kind)}")
                for digest in kinds.get(kind, []):
                    if digest not in reference.get(kind, []):
                        say(f"envelope: flow shape {digest} {shapes[digest][:1500]}")

    # -- 12 ter. the probe of a module library, in ost-worker (the lot L5, L5.4) -----------------

    @staticmethod
    def qds_variant(data, at):
        """One QVariant of a QDataStream (version Qt_6_0) at offset `at` of `data`: ((its type's name, its
        value), the offset after it). Its value is a typed tree: a map's or a list's items each a (type,
        value) again. The types a module's description holds; another one raises, by its id."""
        def u32(at):
            return struct.unpack_from(">I", data, at)[0], at + 4

        def qstring(at):
            n, at = u32(at)
            if n == 0xFFFFFFFF:
                return None, at
            return data[at:at + n].decode("utf-16-be"), at + n

        type_id, at = u32(at)
        at += 1  # its null flag
        if type_id == 0:
            return ("invalid", None), at
        if type_id == 1:
            return ("bool", data[at] != 0), at + 1
        if type_id in (2, 3):
            return ("int" if type_id == 2 else "uint", struct.unpack_from(">i" if type_id == 2 else ">I", data, at)[0]), at + 4
        if type_id in (4, 5):
            return ("qlonglong" if type_id == 4 else "qulonglong", struct.unpack_from(">q" if type_id == 4 else ">Q", data, at)[0]), at + 8
        if type_id == 6:
            return ("double", struct.unpack_from(">d", data, at)[0]), at + 8
        if type_id == 38:
            return ("float", struct.unpack_from(">f", data, at)[0]), at + 4
        if type_id == 10:
            value, at = qstring(at)
            return ("QString", value), at
        if type_id == 11:
            n, at = u32(at)
            items = []
            for _ in range(n):
                item, at = qstring(at)
                items.append(item)
            return ("QStringList", items), at
        if type_id == 12:
            n, at = u32(at)
            if n == 0xFFFFFFFF:
                return ("QByteArray", None), at
            return ("QByteArray", data[at:at + n].hex()), at + n
        if type_id == 9:
            n, at = u32(at)
            items = []
            for _ in range(n):
                item, at = Bench.qds_variant(data, at)
                items.append(item)
            return ("QVariantList", items), at
        if type_id in (8, 28):
            n, at = u32(at)
            items = {}
            for _ in range(n):
                key, at = qstring(at)
                items[key], at = Bench.qds_variant(data, at)
            return ("QVariantMap" if type_id == 8 else "QVariantHash", items), at
        if type_id == 16:
            day, msecs, spec = struct.unpack_from(">qIb", data, at)
            at += 13
            if spec == 2:  # Qt::OffsetFromUTC
                at += 4
            elif spec == 3:
                raise ValueError("a QDateTime of a time zone")
            return ("QDateTime", [day, msecs, spec]), at
        raise ValueError(f"a QVariant of type {type_id}")

    @classmethod
    def qds_map(cls, blob):
        """A QVariantMap written by QDataStream (Qt_6_0), as MODULELIBS's INFOS keeps it: {key: (type, value)}."""
        data = bytes(blob)
        n, at = struct.unpack_from(">I", data, 0)[0], 4
        items = {}
        for _ in range(n):
            size = struct.unpack_from(">I", data, at)[0]
            key = data[at + 4:at + 4 + size].decode("utf-16-be")
            items[key], at = cls.qds_variant(data, at + 4 + size)
        if at != len(data):
            raise ValueError(f"{len(data) - at} bytes after the map")
        return items

    def probe_rows(self):
        """MODULELIBS of the run's base: {library: {"types": {column: SQLite's type}, "infos": (type, value) by key
        or the reason it cannot be read}}, the library by its file's name without `.so`."""
        db = sqlite3.connect(os.path.join(self.run_dir, "ost.db"))
        try:
            rows = db.execute("SELECT PATH, typeof(PATH), typeof(SIZE), typeof(MTIME), typeof(OSTVERSION), typeof(INFOS), "
                              "INFOS FROM MODULELIBS").fetchall()
        except sqlite3.OperationalError as e:
            return {"no table": str(e)}
        finally:
            db.close()
        found = {}
        for path, *types, infos in rows:
            try:
                decoded = self.qds_map(infos)
            except (ValueError, struct.error, UnicodeDecodeError) as e:
                decoded = f"unreadable: {e}"
            found[os.path.basename(path)[:-len(".so")]] = {
                "types": dict(zip(("PATH", "SIZE", "MTIME", "OSTVERSION", "INFOS"), types)), "infos": decoded}
        return found

    def probe_clear_rows(self):
        """The run's base without any description: the cold start of a first start."""
        db = sqlite3.connect(os.path.join(self.run_dir, "ost.db"))
        try:
            db.execute("DELETE FROM MODULELIBS")
            db.commit()
        except sqlite3.OperationalError:
            pass  # a base without the table (the series without the import): nothing to clear
        db.close()

    @staticmethod
    def probe_typed(infos, volatile):
        """A description as the bench compares it: each key's type, and its value but for the keys `volatile`
        matches (a pattern: the time of the module's creation, the git and the version of the build, which
        differ from a tree of the series to another), whose value is None."""
        if not isinstance(infos, dict):
            return infos
        return {key: [kind, None if re.search(volatile, key) else value] for key, (kind, value) in sorted(infos.items())}

    def ostserver_maps(self):
        """What ostserver maps of the modules: the module libraries (libost*.so but the core's two and the
        tools', NOT_MODULES), and the watched libraries (WATCHED_LIBRARIES)."""
        pid = self.ost_pid()
        if pid is None:
            return None, None
        libs = {os.path.basename(p) for p in self.libraries(pid)}
        modules = sorted(l[:-len(".so")] for l in libs if l.startswith("libost") and l.endswith(".so")
                         and l not in NOT_MODULES)
        watched = [w for w in WATCHED_LIBRARIES if any(m.startswith(w + ".so") for m in libs)]
        return modules, watched

    def probe_scans(self, libraries):
        """How many times the run's log says each of `libraries` read (« found library », not « (known) ») or not
        read (« not read »): {library: count}. Counted over the whole log, never from a mark: ostserver writes
        its log late, and a line of the start can come after a mark taken once it answers."""
        lines = [l for l in self.run_log() if ("found library" in l and "(known)" not in l) or "not read" in l]
        return {lib: sum(f"/{lib}" in l for l in lines) for lib in libraries}

    def probe_wait_scan(self, ost, before, seconds, times=1):
        """Pumps `ost` until each library of `before` ({library: its probe_scans() before}) is said `times` more,
        or `seconds`; returns whether they all were."""
        def done():
            now = self.probe_scans(before)
            return all(now[lib] >= before[lib] + times for lib in before)
        if ost is not None:
            ost.pump(seconds, done)
        return done()

    @staticmethod
    def probe_libraries(ost):
        """controllerdata.libraries as the client's last dump gives it, or None."""
        body = ost.last_dump if ost is not None and isinstance(ost.last_dump, dict) else {}
        libraries = body.get("controllerdata", {}).get("libraries")
        return libraries if isinstance(libraries, dict) else None

    @staticmethod
    def probe_differs(found, reference, volatile, typed=False):
        """What of `found` ({library: its description}, `controllerdata.libraries` or, `typed`, the decoded rows
        of MODULELIBS) is not `reference` (expectations.json's `libraries` or `descriptions`, the values of the
        keys `volatile` matches left out): {library: what was found, or None where it is missing}, {} when every
        library of `reference` is found as it is and no other is."""
        if not isinstance(found, dict):
            return {"*": found}
        seen = {}
        for lib, d in found.items():
            if typed:
                seen[lib] = Bench.probe_typed(d["infos"], volatile) if isinstance(d, dict) else d
            else:
                seen[lib] = ({k: (None if re.search(volatile, k) else v) for k, v in sorted(d.items())}
                             if isinstance(d, dict) else d)
        return {lib: seen.get(lib) for lib in sorted(set(seen) | set(reference)) if seen.get(lib) != reference.get(lib)}

    def probe_reference(self, cfg, key, without=()):
        """expectations.json's reference `key` (`libraries`, `descriptions`), but for the libraries `without`."""
        return {lib: d for lib, d in cfg[key].items() if lib not in without}

    def probe(self):
        """The lot L5, L5.4: a library's description read by a probe, ost-worker in a process of its own, never
        by ostserver. `cold`: ostserver on `bench`, every module the job builds installed beside it but one
        (`added`), its base without a description (a first start): what ostserver maps, each library probed
        once, published and written, as the reference recorded on the series without L5.4 (`descriptions`,
        `libraries`), the slowest probe against the bound. `added`: that library copied beside ostserver while it
        runs, unpublished until an MR, then probed, published and written as the reference. `mr`: an MR, two
        modules running and one at rest; then two MR in a row. `warm`: ostserver started again on the base
        those wrote: no probe, every library known from the base and published as the reference. Then a probe
        that fails, each case in starts of ostserver of its own (`crash`, `hang`, `version`): ostserver goes on,
        the library unpublished and unwritten, said as an error, read again at the MR and at the next start.
        The cost of a cold and of a warm start is measured (`measures`), and ostserver's exit status when it is
        dead (`exits`), neither judged."""
        cfg = self.expect["probe"]
        say("== the probe of a module library, in ost-worker (L5.4)")
        observed = {}
        self.observed["probe"] = observed
        try:
            ost = self.probe_cold(cfg, observed)
            self.probe_added(ost, cfg, observed)
            self.probe_mr(ost, cfg, observed)
        except RuntimeError as e:
            say(f"probe: stopped: {e}")
            self.failures.append(f"probe: the cold start or the MR stopped: {e}")
        self.show_logs(15)
        self.teardown()
        for case in ("crash", "hang", "version"):
            try:
                self.probe_failure(case, cfg, observed)
            except RuntimeError as e:
                say(f"probe: {case} stopped: {e}")
                self.failures.append(f"probe: {case} stopped: {e}")
            self.show_logs(10)
            self.teardown()
        self.show_waits("probe")
        for key in cfg["judged"]:
            if observed.get(key) != cfg[key]:
                self.failures.append(f"probe: {key} is {observed.get(key)}, expectations.json says {cfg[key]}")

    def probe_cold(self, cfg, observed):
        """A first start, every library the job builds installed but `added`; returns its client."""
        added = cfg["added_library"]
        installed = [name for name in LINKS_MODULES if f"libost{name}" != added]
        modules = [f"libost{name}" for name in installed]
        self.fresh_run("probe")
        self.teardown()
        self.probe_clear_rows()
        bindir, launches = self.counted_host("probe-bin", installed)
        self.probe_bindir, self.probe_launches = bindir, launches
        self.passes = ["probe-cold"]
        start = self.clock()
        self.start_ostserver("bench", "probe-cold", bindir=bindir, extra=(f"--restdelay={cfg['rest_s']}",))
        # A client kept (connect_kept()): one given up on while a slow cold start reads its libraries would, by
        # its leaving, drop the grant of the one that answered, and its ML and MR be refused (trial run 5367).
        ost = self.timed("probe", "a client's dump (the cold start)", cfg["answer_within_s"],
                         lambda: self.connect_kept(cfg["answer_within_s"]))
        cold_s = round(self.clock() - start, 1)
        if ost is None:
            observed["cold"] = {"ostserver_answers": False, "ostserver_alive": self.ost.poll() is None}
            raise RuntimeError(f"ostserver did not answer within {cfg['answer_within_s']} s of a cold start")
        mapped, watched = self.ostserver_maps()
        times = {}
        for line in self.run_log():
            found = re.search(r"found library \S*/(libost\w+) \(probed in (\d+) ms\)", line)
            if found:
                times[found.group(1)] = int(found.group(2))
        ost.dump(10.0)
        libraries = self.probe_libraries(ost) or {}
        rows = self.probe_rows()
        slowest = max(times.values()) if times else None
        observed["cold"] = {
            "ostserver_answers": True,
            "ostserver_module_libraries": mapped,
            "ostserver_watched": watched,
            "probes": {lib: launches(lib) for lib in modules},
            "published": sorted(libraries),
            "rows": sorted(rows),
            "row_types": sorted({json.dumps(r["types"], sort_keys=True) for r in rows.values()
                                 if isinstance(r, dict)}),
            "bound_holds": slowest is not None and 10 * slowest <= cfg["bound_ms"],
            "descriptions_differ": self.probe_differs(rows, self.probe_reference(cfg, "descriptions", (added,)),
                                                      cfg["volatile"], typed=True),
            "libraries_differ": self.probe_differs(libraries, self.probe_reference(cfg, "libraries", (added,)),
                                                   cfg["volatile"])}
        observed["measures"] = {"cold_start_s": cold_s, "slowest_probe_ms": slowest, "probes_ms": times,
                                "cold_module_libraries": len(mapped) if mapped is not None else None}
        say(f"probe: a cold start: ostserver answers after {cold_s} s; it maps {mapped} of the modules, the watched "
            f"{watched}; the probes in ms {times}; {observed['cold']}")
        if not self.wait_ready(ost):
            raise RuntimeError("OST on `bench` did not reach its nominal state after a cold start")
        return ost

    def probe_added(self, ost, cfg, observed):
        """`added` copied beside ostserver while it runs: not published nor written before an MR, which probes
        it once (and every other library once more), publishes it and writes it, as the reference."""
        added = cfg["added_library"]
        modules = [f"libost{name}" for name in LINKS_MODULES]
        launches = self.probe_launches
        shutil.copy2(os.path.join(self.build, f"{added}.so"), self.probe_bindir)
        ost.pump(2.0)
        ost.dump(10.0)
        libraries = self.probe_libraries(ost)
        before = {"published": libraries is None or added in libraries, "written": added in self.probe_rows(),
                  "probes": launches(added)}
        scans = self.probe_scans(modules)
        ost.send({"MR": {}})
        scanned = self.timed("probe", "the MR's scan (added)", cfg["answer_within_s"],
                             lambda: self.probe_wait_scan(ost, scans, cfg["answer_within_s"]))
        # Read once the MR has published and written the library, or after the bound.
        self.timed("probe", "the added library published and written", cfg["answer_within_s"], lambda: self.wait_dump(
            ost, lambda: added in (self.probe_libraries(ost) or {}) and added in self.probe_rows(), cfg["answer_within_s"]))
        mapped, _ = self.ostserver_maps()
        libraries = self.probe_libraries(ost) or {}
        rows = self.probe_rows()
        observed["added"] = {
            "before_mr": before,
            "after_mr": {"scanned": scanned, "published": added in libraries, "written": added in rows,
                         "probes": launches(added), "ostserver_module_libraries": mapped},
            "descriptions_differ": self.probe_differs(rows, cfg["descriptions"], cfg["volatile"], typed=True),
            "libraries_differ": self.probe_differs(libraries, cfg["libraries"], cfg["volatile"])}
        say(f"probe: {added} added while ostserver runs, then an MR: {observed['added']}")

    def probe_mr(self, ost, cfg, observed):
        """MR with the navigator and the inspector running, an inspector on demand at rest: neither changes,
        nothing of a module comes into ostserver; each library probed once more. Then two MR in a row: the
        second, sent while the first scan runs, is read after it, and scans again."""
        modules = [f"libost{name}" for name in LINKS_MODULES]
        launches = self.probe_launches
        label = "Resting"
        limit = cfg["answer_within_s"]
        ost.send({"ML": {"lib": "inspector", "label": label, "profile": "bench", "ondemand": True}})
        if not self.timed("probe", f"{label}'s worker", limit,
                          lambda: ost.pump(limit, lambda: processes().get(f"worker:{label}") is not None)):
            raise RuntimeError(f"{label}: no worker after ML with the mark")
        if not self.timed("probe", f"{label} at rest", cfg["rest_s"] + limit,
                          lambda: ost.pump(cfg["rest_s"] + limit, lambda: processes().get(f"worker:{label}") is None)):
            raise RuntimeError(f"{label} did not rest")
        ost.set_value("Inspector", "parms", "exposure", cfg["mr_exposure"])
        self.timed("probe", "the inspector's exposure set", limit, lambda: self.wait_dump(
            ost, lambda: self.dumped(ost, "Inspector", "parms", "exposure", fresh=False) == cfg["mr_exposure"], limit))
        workers = {m: processes().get(f"worker:{m}") for m in ("Navigator", "Inspector")}
        resting_launches = launches(label)
        before = {lib: launches(lib) for lib in modules}
        scans = self.probe_scans(modules)
        ost.send({"MR": {}})
        scanned = self.timed("probe", "the MR's scan (mr)", limit, lambda: self.probe_wait_scan(ost, scans, limit))
        # Read once the MR has published every library, or after the bound.
        self.timed("probe", "every library published (mr)", limit, lambda: self.wait_dump(
            ost, lambda: all(lib in (self.probe_libraries(ost) or {}) for lib in modules), limit))
        dumped = ost.dump(10.0)
        mapped, watched = self.ostserver_maps()
        libraries = self.probe_libraries(ost) or {}
        observed["mr"] = {
            "scanned": scanned,
            "ostserver_module_libraries": mapped,
            "ostserver_watched": watched,
            "probes": {lib: launches(lib) - before[lib] for lib in modules},
            "published": sorted(libraries),
            "workers_unchanged": {m: processes().get(f"worker:{m}") == pids and pids is not None
                                  for m, pids in workers.items()},
            "resting_stays": processes().get(f"worker:{label}") is None and launches(label) == resting_launches,
            "value_kept": self.dumped(ost, "Inspector", "parms", "exposure") == cfg["mr_exposure"],
            "in_the_dump": sorted(m for m in (dumped or []) if m != "GlobalDatastore"),
            "libraries_differ": self.probe_differs(libraries, cfg["libraries"], cfg["volatile"])}
        say(f"probe: an MR, two modules running and {label} at rest: {observed['mr']}")
        before = {lib: launches(lib) for lib in modules}
        scans = self.probe_scans(modules)
        ost.send({"MR": {}})
        ost.send({"MR": {}})
        self.timed("probe", "the two MR's scans", 2 * limit, lambda: self.probe_wait_scan(ost, scans, 2 * limit, times=2))
        ost.pump(2.0)
        observed["mr_twice"] = {"probes": {lib: launches(lib) - before[lib] for lib in modules},
                                "ostserver_answers": ost.dump(10.0) is not None}
        say(f"probe: two MR in a row: {observed['mr_twice']}")
        ost.close()
        # A warm start: ostserver started again on the base the cold start and the MR wrote.
        self.teardown()
        self.passes = ["probe-warm"]
        before = {lib: launches(lib) for lib in modules}
        start = self.clock()
        self.start_ostserver("bench", "probe-warm", bindir=self.probe_bindir)
        warm = self.timed("probe", "a client's dump (the warm start)", limit, lambda: self.connect_kept(limit))
        observed["measures"]["warm_start_s"] = round(self.clock() - start, 1) if warm is not None else None
        if warm is None:
            observed["warm"] = {"ostserver_answers": False, "ostserver_alive": self.ost.poll() is None}
            raise RuntimeError(f"ostserver did not answer within {cfg['answer_within_s']} s of a warm start")
        mapped, watched = self.ostserver_maps()
        warm.dump(10.0)
        libraries = self.probe_libraries(warm) or {}
        def known():  # the start's lines, written late (probe_scans())
            return [l for l in self.run_log() if "found library" in l and "(known)" in l]
        self.timed("probe", "the warm start's lines", limit, lambda: warm.pump(limit, lambda: len(known()) >= len(modules)))
        known = known()
        observed["warm"] = {
            "ostserver_answers": True,
            "ostserver_module_libraries": mapped,
            "ostserver_watched": watched,
            "probes": {lib: launches(lib) - before[lib] for lib in modules},
            "known": {lib: sum(l.endswith(f"/{lib} (known)") for l in known) for lib in modules},
            "libraries_differ": self.probe_differs(libraries, cfg["libraries"], cfg["volatile"])}
        observed["measures"]["warm_module_libraries"] = len(mapped) if mapped is not None else None
        say(f"probe: a warm start: ostserver answers after {observed['measures']['warm_start_s']} s: {observed['warm']}")
        warm.close()

    def probe_failure(self, case, cfg, observed):
        """A probe that fails, `case`: `crash`, a library whose module crashes as it is created; `hang`, one whose
        module is never created; `version`, the monitor's probe announcing the envelope version `forced_version`
        (OST_TEST_ENVELOPE_VERSION). Beside it, the inspector's library, sound. ostserver started, then an MR,
        then ostserver started again on the same base: each time it answers, the inspector published, the
        library not (nor written), an error naming it and its cause, and its probe started again."""
        target = {"crash": "libostbenchcrash", "hang": "libostbenchhang", "version": "libostmonitor"}[case]
        sound = ["libostinspector"]
        self.fresh_run(f"probe-{case}")
        self.teardown()
        self.probe_clear_rows()
        bindir, launches = self.counted_host(f"probe-{case}-bin", ("inspector",) if case != "version" else ("inspector", "monitor"))
        if case != "version":
            shutil.copy2(os.path.join(self.build, "ost-bench-tests", f"{target}.so"), bindir)
        else:
            self.envelope_env(bindir, target, {"OST_TEST_ENVELOPE_VERSION": cfg["forced_version"]})
        found = {"ostserver_answers": [], "inspector_published": [], "published": [], "written": [],
                 "error_logged": [], "cause_named": [], "probes": [], "probe_left": []}
        said = [0]  # the lines that say the target not read, judged so far (the log is read whole: probe_scans())

        def judge(ost, step):
            dumped = ost.dump(10.0) if ost is not None else None
            libraries = self.probe_libraries(ost) if dumped is not None else None
            rows = self.probe_rows()
            lines = [l for l in self.run_log() if f"/{target}" in l and "not read" in l]
            line = lines[said[0]] if len(lines) > said[0] else None
            said[0] = len(lines)
            found["ostserver_answers"].append(self.ost.poll() is None and dumped is not None)
            found["inspector_published"].append(libraries is not None and all(s in libraries for s in sound))
            found["published"].append(libraries is not None and target in libraries)
            found["written"].append(target in rows)
            found["error_logged"].append(line is not None and "[ERROR]" in line)
            found["cause_named"].append(line is not None and cfg["causes"][case] in line)
            found["probes"].append(launches(target))
            found["probe_left"].append(bool(processes().get(f"probe:{target}")))
            observed.setdefault("exits", {}).setdefault(case, []).append(self.ost.poll())
            say(f"probe: {case}, {step}: answers {found['ostserver_answers'][-1]}, ostserver's exit status "
                f"{self.ost.poll()}, logged: {line}")

        self.passes = [f"probe-{case}"]
        self.start_ostserver("probe-none", f"probe-{case}", bindir=bindir)
        # A client kept (connect_kept()), the only one: a connection given up on while ostserver is held in its start
        # (`hang`) would be read with the one that answered, and its end drop that one's grant — WShandler keeps the
        # grants by the peer's address, a defect of the base: its MR would be refused.
        limit = cfg["answer_within_s"]
        ost = self.timed("probe", f"a client's dump ({case}, a start)", limit, lambda: self.connect_kept(limit))
        if ost is not None:  # the start's lines, written late
            self.timed("probe", f"the start's lines ({case})", limit,
                       lambda: self.probe_wait_scan(ost, {lib: 0 for lib in (target, *sound)}, limit))
        judge(ost, "a start")
        if ost is not None:
            scans = self.probe_scans([target, *sound])
            ost.send({"MR": {}})
            self.timed("probe", f"the MR's scan ({case})", limit, lambda: self.probe_wait_scan(ost, scans, limit))
            judge(ost, "an MR")
            ost.close()
        else:
            for key in found:
                found[key].append(None)
            observed["exits"][case].append(self.ost.poll())
        self.teardown()
        self.passes.append(f"probe-{case}-again")
        scans = self.probe_scans([target, *sound])
        self.start_ostserver("probe-none", f"probe-{case}-again", bindir=bindir)
        ost = self.timed("probe", f"a client's dump ({case}, the next start)", limit, lambda: self.connect_kept(limit))
        if ost is not None:
            self.timed("probe", f"the next start's lines ({case})", limit,
                       lambda: self.probe_wait_scan(ost, {target: scans[target]}, limit))
        judge(ost, "the next start")
        if ost is not None:
            ost.close()
        observed[case] = found

    # -- 12 quater. an author's mistakes the core survives (O-074, O-075, the lot L5, L5.15) ----------

    def missing(self):
        """O-074 and O-075, the lot L5, L5.15: two mistakes of a module's author that made its worker fall. The
        modules of tests/missing_module.cpp, installed alone beside ostserver (counted_host(): each process started
        for a module counted), ostserver on no configuration, with a short delay of rest. `probed`: the module that
        calls setStateEvent() without `signals` in its constructor, its library read by its probe and published, and
        its worker loaded. `dump`, `ps`, `rest`: a module asks its store for a key it does not hold (getProperty()),
        then a DU, a profile's save, a rest and the order that wakes it; its worker takes an order after each, the
        same process, no fall, the miss said as a warning, getProperty() giving nullptr and the store without the key
        after it. `state`: a module without `signals` calls setStateEvent() on an order, twice: the same worker takes
        both, and each is said as a warning. No DU but `dump`'s and `probed`'s: a client's DU would walk the store of
        every module, and each case must fall, without the patch, on what it plays alone."""
        cfg = self.expect["missing"]
        say("== a key the store does not hold, a state the module did not declare (O-074, O-075, L5.15)")
        observed = {}
        self.observed["missing"] = observed
        self.fresh_run("missing")
        self.teardown()
        bindir, launches = self.counted_host("missing-bin")
        libraries = cfg["libraries"]
        for library in libraries.values():
            shutil.copy2(os.path.join(self.build, "ost-bench-tests", f"{library}.so"), bindir)
        env = self.env
        # Its workers find the bench's modules beside ostserver (bare_bin()), the core's libraries in the build.
        self.env = dict(env, LD_LIBRARY_PATH=f"{bindir}:{env['LD_LIBRARY_PATH']}")
        try:
            self.passes = ["missing"]
            self.start_ostserver("missing-none", "missing", bindir=bindir, extra=(f"--restdelay={cfg['rest_s']}",))
            ost = self.connect(60)
            if ost is None:
                raise RuntimeError("OST on no configuration does not answer (missing)")
            self.missing_cases(ost, cfg, observed, launches)
            ost.close()
        except RuntimeError as e:  # what was observed before it still judged
            say(f"missing: stopped: {e}")
            self.failures.append(f"missing: the part stopped: {e}")
        finally:
            self.env = env
        self.show_logs(20)
        self.show_waits("missing")
        for key in cfg["judged"]:
            if observed.get(key) != cfg[key]:
                self.failures.append(f"missing: {key} is {observed.get(key)}, expectations.json says {cfg[key]}")
        self.teardown()

    def missing_cases(self, ost, cfg, observed, launches):
        """The cases of the part `missing`, each filling `observed`."""
        limit = cfg["event_wait_s"]
        libraries = cfg["libraries"]

        def worker(label):
            pids = processes().get(f"worker:{label}", [])
            return pids[0] if len(pids) == 1 else None

        def every(predicate, period=0.25):
            """`predicate`, read at most every `period` s: a predicate that reads the log at each message pump()
            reads leaves the client's messages unread behind it."""
            last = [float("-inf"), False]

            def throttled():
                if time.monotonic() - last[0] >= period:
                    last[0], last[1] = time.monotonic(), predicate()
                return last[1]
            return throttled

        def found(mark, *texts):
            return [line for line in self.run_log(mark) if all(t in line for t in texts)]

        def falls(label, mark):
            """The lines after `mark` that say `label`'s worker fell (STATE_LINES' « fallen »): a fall writes two, its
            « crashed (» and its « restarts in »."""
            return [line for line in self.run_log(mark)
                    if any(f"Module {label} {text}" in line for text, said in STATE_LINES if said == "fallen")]

        def load(lib, label, ondemand=False):
            """An ML, until the module's worker announces it (its `aa`), events read only."""
            seen = len(ost.events)
            ml = {"lib": lib, "label": label, "profile": cfg["profile"]}
            if ondemand:
                ml["ondemand"] = True
            ost.send({"ML": ml})
            return bool(self.timed("missing", f"{label}'s announce", limit, lambda: ost.pump(limit, lambda: any(
                e.split("-", 1)[0] == "aa" and label in m for e, m in ost.events[seen:]))))

        def order(label, element):
            """`orders.<element>` set, until the module says it done (an event of its `seen`, not an announce),
            events read only: whether it came."""
            seen = len(ost.prop_events)
            ost.set_value(label, "orders", element, True)
            return bool(self.timed("missing", f"{label}'s order {element}", limit, lambda: ost.pump(limit, lambda: any(
                e.split("-", 1)[0] not in ("aa", "am") and m == label and p == "seen"
                for e, m, p in ost.prop_events[seen:]))))

        def missed(label, mark):
            """What the module said of its misses after `mark`: what getProperty() gave and whether the store holds
            the key after it (its `seen`), how many warnings the log has, and at which levels."""
            lines = found(mark, f"[{label}]", f"getProperty - property {cfg['missing_key']} not found")
            return {"returned_null": ost.value(label, "seen", "returnednull"), "kept": ost.value(label, "seen", "kept"),
                    "warnings": len(lines), "levels": sorted({lvl for lvl in LOG_LEVELS for l in lines if f"[{lvl}]" in l})}

        # probed: setStateEvent() in the constructor, which its probe runs
        built = libraries["state_in_constructor"]
        self.timed("missing", "the start's lines", limit,
                   lambda: self.probe_wait_scan(ost, {lib: 0 for lib in libraries.values()}, limit))
        ost.dump(limit)
        published = self.probe_libraries(ost) or {}
        label = cfg["labels"]["state_in_constructor"]
        mark = len(self.run_log())
        loaded = load(built[len("libost"):], label)
        observed["probed"] = {
            "published": sorted(lib for lib in libraries.values() if lib in published),
            "not_read": sorted(lib for lib in libraries.values() if found(0, f"/{lib}", "not read")),
            "loaded": loaded, "worker": worker(label) is not None, "fall_lines": len(falls(label, mark))}
        say(f"missing: the libraries published, setStateEvent() in a constructor loaded: {observed['probed']}")

        # dump, ps: a key missed, then a DU, then a profile's save, each followed by an order
        label = cfg["labels"]["miss"]
        lib = libraries["miss"][len("libost"):]
        if not load(lib, label):
            raise RuntimeError(f"{label}: no announce after its ML")
        pid, started, mark = worker(label), launches(label), len(self.run_log())
        taken = order(label, "miss")
        dumped = ost.dump(limit)
        entry = ost.last_dump.get("m", {}).get(label) if dumped is not None and isinstance(ost.last_dump, dict) else None
        after = order(label, "miss")
        observed["dump"] = {
            "order_taken": taken, "dump_answered": isinstance(entry, dict) and isinstance(entry.get("p"), dict),
            "order_after": after, "same_worker": pid is not None and worker(label) == pid,
            "processes": launches(label) - started, "fall_lines": len(falls(label, mark)), **missed(label, mark)}
        say(f"missing: a key missed, then a DU: {observed['dump']}")
        pid, started, mark = worker(label), launches(label), len(self.run_log())
        taken = order(label, "miss")
        ost.send({"PS": {"m": {label: {"profile": cfg["saved_profile"]}}}})
        saved = self.timed("missing", f"{label}'s profile saved", limit, lambda: ost.pump(limit, every(
            lambda: bool(found(mark, f"[{label}]", f"Profile {cfg['saved_profile']} saved")))))
        after = order(label, "miss")
        observed["ps"] = {
            "order_taken": taken, "saved": bool(saved), "order_after": after,
            "same_worker": pid is not None and worker(label) == pid, "processes": launches(label) - started,
            "fall_lines": len(falls(label, mark)), **missed(label, mark)}
        say(f"missing: a key missed, then a PS: {observed['ps']}")

        # rest: a key missed by a module on demand, its rest, the order that wakes it
        label = cfg["labels"]["miss_on_demand"]
        if not load(lib, label, ondemand=True):
            raise RuntimeError(f"{label}: no announce after its ML with the mark")
        started, mark = launches(label), len(self.run_log())
        taken = order(label, "miss")
        rest_within = cfg["rest_s"] + limit
        rested = self.timed("missing", f"{label} at rest", rest_within, lambda: ost.pump(rest_within, every(
            lambda: worker(label) is None and bool(found(mark, f"Module {label} is at rest:")))))
        woke = order(label, "miss")
        back = self.timed("missing", f"{label} back", limit, lambda: ost.pump(limit, every(
            lambda: bool(found(mark, f"Module {label} is back")))))
        observed["rest"] = {
            "order_taken": taken, "rested": bool(rested), "order_wakes": woke, "back": bool(back),
            "processes": launches(label) - started, "fall_lines": len(falls(label, mark)), **missed(label, mark)}
        say(f"missing: a key missed, then a rest and a wake: {observed['rest']}")

        # state: setStateEvent() on an order, by a module without `signals`
        label = cfg["labels"]["state"]
        if not load(libraries["state"][len("libost"):], label):
            raise RuntimeError(f"{label}: no announce after its ML")
        pid, started, mark = worker(label), launches(label), len(self.run_log())
        taken = order(label, "state")
        after = order(label, "state")
        lines = found(mark, f"[{label}]", "setStateEvent - no property signals")
        observed["state"] = {
            "order_taken": taken, "order_after": after, "same_worker": pid is not None and worker(label) == pid,
            "processes": launches(label) - started, "fall_lines": len(falls(label, mark)), "warnings": len(lines),
            "levels": sorted({lvl for lvl in LOG_LEVELS for l in lines if f"[{lvl}]" in l})}
        say(f"missing: setStateEvent() without signals, twice: {observed['state']}")

    # -- 13. the images of a shared camera, pose by pose --------------------------------------------

    def poses(self):
        """OST on `poses` (OST's demo d1's sequencer, guider, focus module, navigator and inspector,
        and allsky; d1's eight simulators), each module's INDI client through a PoseProxy, OST's
        GlobalDatastore's too: every image judged against the exposures the module asked for. Each
        module poses its own way, and three cases where an image could reach a module that did not ask
        for it: `slew`, the inspector's shot while the navigator's goto slews (the navigator opened its
        reception at the goto's start: O-047, L2.7); `sequencer_focus`, the focus run the sequencer
        asks for (the sequencer opened its at the sequence's start: O-047, L2.7); `refused`, the
        inspector's exposure refused by the camera, then the focus module's loop (O-048, L2.8). Over the
        whole run: the images each module received that answered none of its exposures (strays), and
        whether it received its own."""
        cfg = self.expect["poses"]
        delays = self.expect["masters"]["bench_delays"]
        say("== the images of a shared camera, pose by pose (L2.7, L2.8)")
        self.fresh_run("poses")
        self.teardown()
        # In this run's copy of the database, every profile of each module type (and OST's
        # GlobalDatastore's) has its INDI server on the type's proxy: a profile loaded during the run
        # (a PL, the sequencer's of its slaves) keeps it there.
        db = sqlite3.connect(os.path.join(self.run_dir, "ost.db"))
        for moduletype, name, allvalues in db.execute("SELECT MODULETYPE, PROFILENAME, ALLVALUES FROM PROFILES").fetchall():
            if moduletype not in cfg["ports"]:
                continue
            values = json.loads(allvalues)
            server = values.setdefault("p", {}).setdefault("server", {}).setdefault("e", {})
            server.setdefault("port", {})["value"] = cfg["ports"][moduletype]
            server.setdefault("host", {})["value"] = "127.0.0.1"
            db.execute("UPDATE PROFILES SET ALLVALUES=? WHERE MODULETYPE=? AND PROFILENAME=?",
                       (json.dumps(values, separators=(",", ":")), moduletype, name))
        db.commit()
        db.close()
        proxies = {m: PoseProxy(port, m, self.clock) for m, port in cfg["ports"].items()}
        try:
            self.poses_run(cfg, delays, proxies)
        finally:
            for p in proxies.values():
                p.close()

    def poses_run(self, cfg, delays, proxies):
        allsky = cfg["allsky"]
        ost = self.start_masters("poses", "poses")
        subprocess.run(["indi_setprop", f"{MOUNT}.TELESCOPE_PARK.UNPARK=On"], capture_output=True, text=True)
        self.wait_dump(ost, lambda: indi_getprop(f"{MOUNT}.TELESCOPE_PARK.PARK").get(f"{MOUNT}.TELESCOPE_PARK.PARK")
                       == "Off", 30)

        def images(module, since=0.0, until=None):
            return [(t, d, own) for t, d, own in proxies[module].snapshot()["images"]
                    if t >= since and (until is None or t <= until)]

        def own(module, since):
            return sum(1 for _, _, o in images(module, since) if o)

        def receivers(since, until):
            return sorted(m for m in proxies if images(m, since, until))

        def quiet(seconds=3.0, limit=60.0):
            """Until no image has come to any module for `seconds`."""
            deadline = time.monotonic() + limit
            last, stable = None, time.monotonic()
            while time.monotonic() < deadline:
                now = sum(len(p.snapshot()["images"]) for p in proxies.values())
                if now != last:
                    last, stable = now, time.monotonic()
                elif time.monotonic() - stable >= seconds:
                    return True
                ost.pump(0.2)
            return False

        cases, poses = {}, {}

        # The navigator's goto, and the inspector's shot while it slews.
        start = ost.wait_mount(NAVIGATOR, 30)
        ra, dec = ((start[0] + 3.0) % 24.0, start[1] + 20.0 if start[1] < 50.0 else start[1] - 20.0) if start else (3.0, 40.0)
        for elt, value in (("targetname", cfg["target"]), ("targetra", ra), ("targetde", dec)):
            ost.set_value(NAVIGATOR, "target", elt, value)
        ost.pump(2.0)
        mark = len(self.run_log())
        ost.set_value(NAVIGATOR, "actions", "gototarget", True)
        slewing = self.wait_log(ost, mark, f"[{NAVIGATOR}]", f"Slewing to {cfg['target']}", seconds=60)
        t0 = self.clock()
        ost.set_value(INSPECTOR, "actions", "shoot", True)
        shot = ost.pump(60, lambda: own("Inspector", t0) >= 1)
        ost.pump(1.0)
        t1 = self.clock()
        ost.wait_idle(NAVIGATOR, "gototarget", 120)
        quiet()
        navigator_own = [t for t, _, o in images("Navigator", t0) if o]
        cases["slew"] = {"slewing": slewing is not None, "shot": shot,
                         "during_slew": bool(navigator_own) and navigator_own[0] > t1, "receivers": receivers(t0, t1)}
        poses["navigator"] = own("Navigator", t0)
        say(f"poses: the inspector's shot during the navigator's slew: {cases['slew']}; the navigator's own "
            f"images after its goto {poses['navigator']}")

        # The sequencer's focus: the focus run it asks for.
        self.load_profile(ost, SEQUENCER, "bfocus", "focusparameters", "autofocusonfilterchange", True)
        t0 = self.clock()
        ost.set_value(SEQUENCER, "actions", "startsequence", True)
        focus = ost.pump(cfg["wait_s"], lambda: own("Focus", t0) >= cfg["focus_images"])
        t1 = self.clock()
        self.stop_sequence(ost)
        ost.set_value(FOCUS, "actions", "abortfocus", True)
        quiet()
        cases["sequencer_focus"] = {"focus_images": focus, "receivers": receivers(t0, t1)}
        say(f"poses: the focus run of the sequencer: {cases['sequencer_focus']} ({own('Focus', t0)} images of the "
            f"focus module's own)")

        # The sequencer's own exposure.
        self.load_profile(ost, SEQUENCER, "bstars", "parameters", "findstarstimeout", delays["findstarstimeout"])
        t0 = self.clock()
        ost.set_value(SEQUENCER, "actions", "startsequence", True)
        ost.pump(cfg["wait_s"], lambda: own("Sequencer", t0) >= 1)
        self.stop_sequence(ost)
        quiet()
        poses["sequencer"] = own("Sequencer", t0)

        # The guider's frames, on its own camera.
        t0 = self.clock()
        ost.set_value(GUIDER, "actions", "guide", True)
        ost.pump(cfg["wait_s"], lambda: own("Guider", t0) >= 2)
        ost.set_value(GUIDER, "actions", "abortguider", True)
        quiet()
        poses["guider"] = own("Guider", t0)

        # The inspector's exposure refused by the camera, then the focus module's loop.
        ost.set_value(INSPECTOR, "parms", "exposure", cfg["refused_exposure"])
        self.wait_dump(ost, lambda: self.dumped(ost, INSPECTOR, "parms", "exposure") == cfg["refused_exposure"], 10)
        t0 = self.clock()
        ost.set_value(INSPECTOR, "actions", "shoot", True)
        alert = ost.pump(20, lambda: any(t >= t0 for t, _ in proxies["Inspector"].snapshot()["alerts"]))
        ost.pump(2.0)
        t1 = self.clock()
        ost.set_value(FOCUS, "actions", "loop", True)
        looped = ost.pump(cfg["wait_s"], lambda: own("Focus", t1) >= 1)
        ost.set_value(FOCUS, "actions", "abortfocus", True)
        quiet()
        t2 = self.clock()
        cases["refused"] = {"alert": alert, "focus_image": looped, "receivers": receivers(t1, t2)}
        say(f"poses: the inspector's exposure of {cfg['refused_exposure']} s, then the focus module's loop: "
            f"{cases['refused']} (from {t0:.2f} s, the loop from {t1:.2f} s)")

        # Allsky's loop: its schedule, checked every 5 s (OnScheduleTimer()), set to manual first (`type`,
        # not directedit, set whole as the front does: SA), while `actions.abort` holds it, as it does
        # from the module's start; then the front's `loop`, which clears `abort` (the actions are one of
        # many) and locks `type`; `abort` stops it (stopLoop()), and the schedule goes back to its
        # default, a fixed time whose begin and end are equal, which never starts.
        def schedule(manual):
            ost.send({"SA": {"m": {allsky: {"p": {"type": {"e": {"manual": manual, "fixed": not manual,
                                                                     "sunset": False}}}}}}})
            ost.pump(1.0)
        t0 = self.clock()
        schedule(True)
        ost.set_value(allsky, "actions", "loop", True)
        ost.pump(cfg["wait_s"], lambda: own("Allsky", t0) >= 1)
        ost.set_value(allsky, "actions", "abort", True)
        ost.pump(2.0)
        schedule(False)
        quiet()
        if not own("Allsky", t0):
            for line in [l for l in self.run_log() if f"[{allsky}]" in l][-20:]:
                print(f"    {line}", flush=True)
        poses["allsky"] = own("Allsky", t0)

        ost.close()

        observed = {"cases": cases, "strays": {}, "own": {}}
        for m, p in proxies.items():
            snap = p.snapshot()
            strays = [(round(t, 2), d) for t, d, o in snap["images"] if not o]
            if strays:
                observed["strays"][m] = len(strays)
            observed["own"][m] = any(o for _, _, o in snap["images"])
            say(f"poses: {m}: {len(snap['asked'])} exposure(s) asked {[round(t, 2) for t, _ in snap['asked']][:12]}, "
                f"{len(snap['images']) - len(strays)} image(s) of its own, {len(strays)} not asked for "
                f"{strays[:12]}; the camera's refusals it was told {[(round(t, 2), d) for t, d in snap['alerts']][:6]}")
        self.show_logs(15)
        self.observed["poses"] = dict(observed, poses=poses)
        for key in ("cases", "strays", "own"):
            if observed[key] != cfg[key]:
                self.failures.append(f"poses: {key} is {observed[key]}, expectations.json says {cfg[key]}")
        self.teardown()

    # -- 14. the planner slave of a module on its defaults -------------------------------------------

    def slaves(self):
        """OST on `slaves`: a navigator and a parkmanager on profiles without slaves (their defaults),
        a planner labelled Planner (L1.8). Their default planner slave in the dump; the navigator's
        "add to planner" (its target as a line of the planner's planning); parkmanager's "close" (its
        stop to the planner, which sets its actions.stop)."""
        cfg = self.expect["slaves"]
        say("== the planner slave of a navigator and a parkmanager on their defaults (L1.8)")
        self.fresh_run("slaves")
        self.teardown()
        self.passes = ["slaves"]
        self.start_ostserver("slaves", "slaves")
        ost = self.connect(60, 15.0)
        want = {"Navigator", "Parkmanager", "Planner"}
        if ost is None or not self.wait_dump(ost, lambda: want <= set(ost.modules or []), 60):
            self.show_log("slaves")
            raise RuntimeError(f"OST on `slaves` lacks {sorted(want - set(ost.modules or [])) if ost else want}")
        ost.pump(3.0)
        observed = {"defaults": {m: self.dumped(ost, m, "slaves", "plannermodule") for m in ("Navigator", "Parkmanager")}}

        def planner(prop):
            try:
                return ost.last_dump["m"]["Planner"]["p"][prop]
            except (KeyError, TypeError):
                return None

        for elt, value in (("targetname", cfg["target"]), ("targetra", 3.0), ("targetde", 40.0)):
            ost.set_value("Navigator", "target", elt, value)
        ost.pump(2.0)
        ost.set_value("Navigator", "actions", "addtoplanner", True)
        observed["navigator_target_in_planner"] = self.wait_dump(
            ost, lambda: cfg["target"] in json.dumps(planner("planning") or {}), cfg["wait_s"])
        before = self.dumped(ost, "Planner", "actions", "stop")
        ost.set_value("Parkmanager", "actions", "close", True)
        observed["planner_stopped_by_parkmanager"] = before is False and self.wait_dump(
            ost, lambda: (planner("actions") or {}).get("e", {}).get("stop", {}).get("value") is True, cfg["wait_s"])
        say(f"slaves: {observed}")
        ost.close()
        for line in [l for l in self.run_log() if "plannermodule" in l or "planning" in l or "not found" in l][-10:]:
            print(f"    {line}", flush=True)
        self.observed["slaves"] = observed
        for key in ("defaults", "navigator_target_in_planner", "planner_stopped_by_parkmanager"):
            if observed[key] != cfg[key]:
                self.failures.append(f"slaves: {key} is {observed[key]}, expectations.json says {cfg[key]}")
        self.teardown()

    # -- 15. the libraries each module's worker maps -------------------------------------------

    def linked(self, targets):
        """What the link line of each of `targets` names among the watched libraries, as the build
        gives it to the linker (build.ninja's LINK_LIBRARIES): what a binary maps when nothing drops
        what it does not call, as the Debian package links (`--no-as-needed`, debian/rules), whatever
        Ubuntu's `--as-needed` keeps here."""
        lines = self.link_lines(targets)
        if lines is None:
            return None
        return {name: [w for w in WATCHED_LIBRARIES
                       if any(x.startswith(w + ".so") or x == "-l" + w[3:] for x in words)]
                for name, words in lines.items()}

    def link_lines(self, targets):
        """The words of the link line of each of `targets` (build.ninja's LINK_LIBRARIES), each path's
        base name."""
        try:
            with open(os.path.join(self.build, "build.ninja")) as f:
                text = f.read()
        except OSError:
            return None
        found = {}
        for block in text.split("\nbuild ")[1:]:
            output = block.split(":", 1)[0].strip()
            name = os.path.basename(output)
            if name not in targets:
                continue
            line = next((l for l in block.splitlines() if l.strip().startswith("LINK_LIBRARIES =")), "")
            found[name] = [os.path.basename(w) for w in line.split("=", 1)[-1].split()]
        return found

    @staticmethod
    def solver_hosts():
        """{module: [pid...]} of the solver's processes alive (ostsolverhost, OST's 7ad7b478), each named by
        the module whose IndiModule started it, from its `--logfile=<webroot>/<module>_solver.log`."""
        found = {}
        for entry in os.listdir("/proc"):
            if not entry.isdigit():
                continue
            try:
                with open(f"/proc/{entry}/cmdline", "rb") as f:
                    argv = [a.decode(errors="replace") for a in f.read().split(b"\0")]
                with open(f"/proc/{entry}/stat") as f:
                    state = f.read().rsplit(")", 1)[1].split()[0]
            except OSError:
                continue
            if os.path.basename(argv[0]) != SOLVER_HOST or state == "Z":
                continue
            log = next((a.split("=", 1)[1] for a in argv if a.startswith("--logfile=")), "")
            module = os.path.basename(log)[:-len("_solver.log")] if log.endswith("_solver.log") else log
            found.setdefault(module, []).append(int(entry))
        return found

    def links(self):
        """The lot L13: once the modules the job builds are loaded together, as M6 loads them, the
        watched libraries each of OST's processes maps: StellarSolver, and what it loads (wcslib, gsl,
        Qt Widgets), in none of them, the solver's process alone linking it (L13.8); gsl where a module
        calls it. The solver's processes then alive: none, IndiModule starting a module's at its first
        findStars() or solveField(), never at its start (OST's 7ad7b478). The lot L11 (L11.6, L11.7):
        OpenCV's components each link line names, every one only for the stacker."""
        say("== the libraries each module's worker maps (L13)")
        self.fresh_run("links")
        self.teardown()
        labels = [M6_MODULES[name][0] for name in LINKS_MODULES]
        _, in_dump, _, _, _ = self.m6_start("links", "links", labels)
        time.sleep(5)
        mapped = {}
        for name, pids in sorted(processes().items()):
            if name in ost_processes([name]) and len(pids) == 1:
                libs = {os.path.basename(p) for p in self.libraries(pids[0])}
                mapped[name] = [w for w in WATCHED_LIBRARIES if any(m.startswith(w + ".so") for m in libs)]
        hosts = self.solver_hosts()
        observed = {"missing": sorted(set(labels) - set(in_dump)), "libraries": mapped,
                    "linked": self.linked(LINKS_TARGETS), "solver_hosts": sorted(hosts)}
        for target, libs in observed["linked"].items():
            say(f"links: {target}'s link line names {libs}")
        for name, libs in mapped.items():
            say(f"links: {name} maps {libs}")
        say(f"links: the solver's processes alive, the modules loaded and no star asked for {hosts or 'none'}")
        if observed["missing"]:
            say(f"links: not in the dump {observed['missing']}: {self.missing_why(observed['missing'])}")
        self.observed["links"] = observed
        want = self.expect["links"]
        for key in ("missing", "libraries", "linked", "solver_hosts"):
            if observed[key] != want[key]:
                self.failures.append(f"links: {key} is {observed[key]}, expectations.json says {want[key]}")
        self.teardown()

    # -- 15 bis. OST's tools, out of its core ------------------------------------------------

    def tools_defined(self, path, patterns, cache):
        """The tools whose symbols the shared library `path` defines among its dynamic symbols (`nm -DC
        --defined-only`, demangled), each tool's pattern of `patterns` searched in each symbol's name; None if
        `nm` cannot read it."""
        if path not in cache:
            result = subprocess.run(["nm", "-DC", "--defined-only", path], capture_output=True, text=True)
            if result.returncode != 0:
                cache[path] = None
            else:
                names = [line.split(None, 2)[-1] for line in result.stdout.splitlines() if len(line.split(None, 2)) == 3]
                cache[path] = sorted(tool for tool, pattern in patterns.items()
                                     if any(re.search(pattern, name) for name in names))
        return cache[path]

    def tools_watch(self, label, db_conf, labels, bindir, patterns, cache):
        """OST started on `db_conf` from `bindir`, its processes' libraries read from the launch
        (MapsWatch) until every module of `labels` is in the dump, or the protocol answers when there is none,
        and TOOLS_SETTLE_S more; returns the modules missing, and for each of OST's processes the libraries it
        mapped that define a symbol of a tool, each with those tools."""
        env = self.env
        # Its workers find the modules installed beside ostserver first (bare_bin()), the core's libraries in the build.
        self.env = dict(env, LD_LIBRARY_PATH=f"{bindir}:{env['LD_LIBRARY_PATH']}")
        watch = MapsWatch(self.libraries, TOOLS_SAMPLE_S)
        try:
            _, in_dump, _, _, _ = self.m6_start(label, db_conf, labels, bindir)
            time.sleep(TOOLS_SETTLE_S)
        finally:
            mapped = watch.stop()
            self.env = env
        say(f"tools: {label}, {watch.readings} readings of the maps of {sorted(mapped)}")
        found = {}
        for name, libs in sorted(mapped.items()):
            found[name] = {}
            for path in sorted(libs):
                defined = self.tools_defined(path, patterns, cache)
                if defined:
                    found[name][os.path.basename(path)] = defined
        self.teardown()
        return sorted(set(labels) - set(in_dump)), found

    def tools(self):
        """The lot L11 (L11.8, L11.9): OST's tools out of its core. As files: which of the core's two libraries
        and the tools' defines a symbol of each tool (`tools.symbols`, nm), the tools' included, so that a check
        that finds nothing proves nothing. Running: OST on `tools` (the modules without a tool, TOOLS_MODULES,
        installed alone beside ostserver, d1's eight simulators), then ostserver with no module installed (`bare`),
        each process's libraries read
        from ostserver's launch to the end of the wait, and among them those that define a symbol of a tool."""
        cfg = self.expect["tools"]
        patterns = cfg["symbols"]
        say("== OST's tools, out of its core (L11)")
        cache = {}
        observed = {"defined": {}}
        for name in NOT_MODULES:
            path = os.path.join(self.build, name)
            observed["defined"][name] = self.tools_defined(path, patterns, cache) if os.path.exists(path) else None
        say(f"tools: the tools each of OST's libraries that is no module defines {observed['defined']}")
        self.fresh_run("tools")
        self.teardown()
        # The configuration `tools`, in this run's base alone: one more in the seed would be one more in every other
        # part's dump (`controllerdata.availableconfs`, which the part `envelope` compares by its keys).
        db = sqlite3.connect(os.path.join(self.run_dir, "ost.db"))
        for name in TOOLS_MODULES:
            db.execute("INSERT INTO CONFIGURATIONS VALUES (?, ?, ?, ?)", ("tools", *M6_MODULES[name]))
        for driver in MASTER_DRIVERS:
            db.execute("INSERT INTO INDICONFIGURATIONS VALUES (?, ?)", ("tools", driver))
        db.commit()
        db.close()
        labels = [M6_MODULES[name][0] for name in TOOLS_MODULES]
        bindir = self.bare_bin("tools-bin", TOOLS_MODULES, extra=os.path.join(self.build, TOOLS_EXTRA))
        observed["missing"], processes_found = self.tools_watch("tools", "tools", labels, bindir, patterns, cache)
        observed["processes"] = processes_found
        if observed["missing"]:
            say(f"tools: not in the dump {observed['missing']}: {self.missing_why(observed['missing'])}")
        self.fresh_run("tools-bare")
        self.teardown()
        bindir = self.bare_bin("tools-bare-bin")
        _, observed["bare"] = self.tools_watch("tools-bare", "m6-core", [], bindir, patterns, cache)
        for key in ("processes", "bare"):
            for name, libs in observed[key].items():
                say(f"tools: {key}, {name} maps, of the libraries that define a tool, {libs or 'none'}")
        self.observed["tools"] = observed
        for key in ("defined", "missing", "processes", "bare"):
            if observed[key] != cfg[key]:
                self.failures.append(f"tools: {key} is {observed[key]}, expectations.json says {cfg[key]}")
        self.teardown()

    # -- 16. the stars of the extraction -----------------------------------------------------

    def stars_frames(self):
        """The part `stars`'s frames: `field`, the bench's field (`stacker.field`, its frame of seed
        `stars.field_seed`), and `ccd` and `guide`, what the CCD and the guide simulators draw of OST's
        image's GSC catalogue where the mount points, given a focal length, each written by its driver
        (UPLOAD_LOCAL). In <run>/frames, or kept in the directory OST_BENCH_STARS_FRAMES names once
        written there: a trial that plays two builds on the same frames."""
        cfg = self.expect["stars"]
        frames = os.environ.get("OST_BENCH_STARS_FRAMES") or os.path.join(self.run_dir, "frames")
        os.makedirs(frames, exist_ok=True)
        paths = {name: os.path.join(frames, f"{name}.fits") for name in cfg["frames"]}
        if all(os.path.exists(p) for p in paths.values()):
            say(f"stars: the frames of {frames}, written before")
            return paths
        for name, device in (("ccd", CAMERA), ("guide", "Guide Simulator")):
            shots = os.path.join(self.run_dir, f"shots-{name}")
            os.makedirs(shots, exist_ok=True)
            for spec in (f"{device}.SCOPE_INFO.FOCAL_LENGTH;APERTURE={cfg['focal_length']};{cfg['aperture']}",
                         f"{device}.UPLOAD_MODE.UPLOAD_LOCAL=On",
                         f"{device}.UPLOAD_SETTINGS.UPLOAD_DIR;UPLOAD_PREFIX={shots};shot_XXX",
                         f"{device}.CCD_EXPOSURE.CCD_EXPOSURE_VALUE={cfg['exposure']}"):
                subprocess.run(["indi_setprop", spec], capture_output=True, timeout=10)
                time.sleep(0.5)
            deadline = time.monotonic() + 30
            while time.monotonic() < deadline and not [n for n in os.listdir(shots) if n.endswith(".fits")]:
                time.sleep(0.5)
            time.sleep(1.0)  # the file written whole
            written = sorted(n for n in os.listdir(shots) if n.endswith(".fits"))
            subprocess.run(["indi_setprop", f"{device}.UPLOAD_MODE.UPLOAD_CLIENT=On"], capture_output=True, timeout=10)
            if not written:
                raise RuntimeError(f"stars: {device} wrote no frame in {shots}")
            shutil.copy(os.path.join(shots, written[0]), paths[name])
        self.field_frame(paths["field"])
        for name, path in paths.items():
            cards, _ = self.fits_read(path)
            say(f"stars: the frame {name}: {path}, " + ", ".join(
                f"{k} {cards.get(k)}" for k in ("BITPIX", "NAXIS1", "NAXIS2", "FOCALLEN", "OBJCTRA", "OBJCTDEC")))
        return paths

    def field_frame(self, path):
        """The bench's field (`stacker.field`, its frame of seed `stars.field_seed`) written to `path`, with
        the keywords of a camera's frame that the CCD simulator reads back when it plays a frame (its
        pixel size, its binning, its exposure), the CCD's own values."""
        cfg = self.expect["stars"]
        field = self.expect["stacker"]["field"]
        width, height = field["size"]
        stars = self.star_field(field["seed"], field["stars"], width, height)
        keywords = (("EXPTIME", "1.0"), ("PIXSIZE1", "5.2"), ("PIXSIZE2", "5.2"), ("XPIXSZ", "5.2"), ("YPIXSZ", "5.2"),
                    ("XBINNING", "1"), ("YBINNING", "1"), ("FOCALLEN", str(cfg["focal_length"])),
                    ("FRAME", "'Light'"), ("IMAGETYP", "'Light Frame'"), ("OBJECT", "'field'"))
        with open(path, "wb") as f:
            f.write(self.fits_bytes(width, height, self.star_frame(stars, width, height, 0, 0, cfg["field_seed"]),
                                    keywords))

    def stars_modules(self, ost, name, path):
        """The frame `path` given to the inspector, the focus module and the sequencer by the CCD
        simulator, which plays it back from a directory of its own (CCD_DIRECTORY_LOCATION,
        CCD_DIRECTORY_TOGGLE): what each module publishes of it (the image's HFR and stars, the focus
        module's HFR), and what it computes its sampling from (getSampling(): the camera's pixel size,
        its optic's focal length and reducer)."""
        cfg = self.expect["stars"]
        playback = os.path.join(self.run_dir, "playback", name)
        os.makedirs(playback)
        shutil.copy(path, playback)
        for spec in (f"{CAMERA}.CCD_DIRECTORY_LOCATION.LOCATION={playback}", f"{CAMERA}.CCD_DIRECTORY_TOGGLE.INDI_ENABLED=On"):
            subprocess.run(["indi_setprop", spec], capture_output=True, timeout=10)
            time.sleep(0.5)
        say(f"stars: {name}, the camera plays back {path}: " + ", ".join(
            f"{k.split('.', 1)[1]} {v}" for k, v in sorted(indi_getprop(f"{CAMERA}.*.*").items())
            if any(w in k for w in ("DIRECTORY", "CCD_FRAME.", "CCD_INFO.", "CCD_BINNING"))))
        published = {}
        mark = len(self.run_log())

        def after(module, prop, elt, t0, ok):
            """The first value of the element after `t0` that `ok` accepts, within the part's wait."""
            ost.watch(module, prop, elt)

            def found():
                return next((v for t, v in ost.history[(module, prop, elt)] if t >= t0 and ok(v)), None)
            ost.pump(cfg["wait_s"], lambda: found() is not None)
            return found()

        def image_ok(v):
            return isinstance(v, dict) and (v.get("stars") or 0) > 0

        t0 = time.monotonic()
        ost.set_value(INSPECTOR, "actions", "shoot", True)
        value = after(INSPECTOR, "image", "image", t0, image_ok)
        ost.wait_idle(INSPECTOR, "shoot", 30)
        published["inspector"] = {"hfravg": value.get("hfravg"), "stars": value.get("stars")} if value else None

        t0 = time.monotonic()
        ost.set_value(FOCUS, "actions", "loop", True)
        value = after(FOCUS, "results", "hfr", t0, lambda v: isinstance(v, (int, float)))
        ost.set_value(FOCUS, "actions", "abortfocus", True)
        ost.pump(3.0)
        published["focus"] = {"hfr": value} if value is not None else None

        self.load_profile(ost, SEQUENCER, "bstars", "parameters", "findstarstimeout",
                          self.expect["masters"]["bench_delays"]["findstarstimeout"])
        t0 = time.monotonic()
        ost.set_value(SEQUENCER, "actions", "startsequence", True)
        value = after(SEQUENCER, "image", "image", t0, image_ok)
        self.stop_sequence(ost)
        published["sequencer"] = {"hfravg": value.get("hfravg"), "stars": value.get("stars")} if value else None

        subprocess.run(["indi_setprop", f"{CAMERA}.CCD_DIRECTORY_TOGGLE.INDI_DISABLED=On"], capture_output=True, timeout=10)
        pixel = indi_getprop(f"{CAMERA}.CCD_INFO.CCD_PIXEL_SIZE").get(f"{CAMERA}.CCD_INFO.CCD_PIXEL_SIZE")
        sampling = {}
        for module, label in (("inspector", INSPECTOR), ("focus", FOCUS), ("sequencer", SEQUENCER)):
            fl, red = self.dumped(ost, label, "optic", "fl"), self.dumped(ost, label, "optic", "red")
            try:
                sampling[module] = 206 * float(pixel) / (float(fl) * float(red))
            except (TypeError, ValueError, ZeroDivisionError):
                sampling[module] = None
        say(f"stars: {name}, what the modules published {published}; their sampling {sampling} "
            f"(the camera's pixel {pixel})")
        if not all(published.values()):
            for line in [l for l in self.run_log(mark) if any(f"[{m}]" in l for m in (INSPECTOR, FOCUS, SEQUENCER))][-30:]:
                print(f"    {line}", flush=True)
        return published, sampling

    def stars_compare(self, paths, focus):
        """tests/stars_compare (built by tests/run.sh) on the frames: per frame and parameters, the
        stars of StellarSolver's extraction and StarExtractor's, and their mean HFR."""
        tool = os.path.join(self.build, "ost-bench-tests", "stars_compare")
        if not os.path.exists(tool):
            raise RuntimeError(f"stars: {tool} is not built (tests/run.sh)")
        run = subprocess.run([tool, "--focus", ",".join(str(v) for v in focus), *paths.values()],
                             capture_output=True, text=True, timeout=300,
                             env=dict(os.environ, LD_LIBRARY_PATH=f"{self.build}:{self.build}/libs/stellarsolver",
                                      QT_QPA_PLATFORM="offscreen"))
        if run.returncode != 0:
            say(f"stars_compare: exit {run.returncode}: {run.stderr[-2000:]}")
        names = {p: n for n, p in paths.items()}
        lines, profile = {}, None
        for row in run.stdout.splitlines():
            try:
                line = json.loads(row)
            except ValueError:
                continue
            if "profile_equal" in line:
                profile = line["profile_equal"]
            elif line.get("frame") in names:
                lines.setdefault(names[line["frame"]], {})[line["params"]] = line
        return lines, profile

    @staticmethod
    def stars_same(reference, extractor, tolerance):
        """Whether two lists of stars are the same: as many stars, and each star's x, y, flux and HFR
        within `tolerance` of relative difference; the largest difference of each field."""
        if extractor is None:
            return None, None
        if len(reference) != len(extractor):
            return False, {"count": [len(reference), len(extractor)]}
        worst = {}
        for i, field in enumerate(("x", "y", "flux", "HFR", "a", "b", "theta", "mag", "peak", "npix")):
            worst[field] = max((abs(r[i] - e[i]) / max(abs(r[i]), 1e-12) for r, e in zip(reference, extractor)),
                               default=0.0)
        return all(worst[f] <= tolerance for f in ("x", "y", "flux", "HFR")), worst

    def stars(self):
        """L13.2 and L13.5, the extraction of the modules that only extract: on the bench's field and
        two frames of the simulators' GSC catalogue, the stars StarExtractor finds are StellarSolver's,
        with the parameters of each module (stars_compare); and what the inspector, the focus module
        and the sequencer publish of each frame (the CCD simulator playing it back) is what
        StellarSolver's stars give, at their sampling. On `stars`: d1's inspector, focus module and
        sequencer, d1's eight simulators."""
        cfg = self.expect["stars"]
        tol = cfg["tolerance"]
        say("== the stars of the extraction (L13)")
        self.fresh_run("stars")
        self.teardown()
        ost = self.start_masters("stars", "stars")
        # The inspector extracts with the StellarSolver profile its parameters name since OST's b3a39ac1
        # (`sepprofile`, « 7-MidSizedStars » by default): set to the first, « 1-Default », the parameters the
        # comparison reads for it (stars_compare's `default`), as the inspector extracted before.
        ost.set_value(INSPECTOR, "parameters", "sepprofile", 0)
        ost.pump(1.0)
        subprocess.run(["indi_setprop", f"{MOUNT}.TELESCOPE_PARK.UNPARK=On"], capture_output=True, text=True)
        time.sleep(2.0)
        paths = self.stars_frames()
        published, sampling = {}, {}
        for name, path in paths.items():
            published[name], sampling[name] = self.stars_modules(ost, name, path)
        focus = [self.dumped(ost, FOCUS, "parameters", e)
                 for e in ("detthreshold", "detminarea", "deblendcontrast", "detminradius")]
        ost.close()
        self.show_logs(15)
        self.teardown()
        lines, profile = self.stars_compare(paths, focus)
        same, agree, worst, counts = {}, {}, {}, {}
        for name in paths:
            same[name], worst[name], counts[name] = {}, {}, {}
            for params in ("default", "focus", "stacker"):
                line = lines.get(name, {}).get(params, {})
                ref = line.get("reference") or []
                same[name][params], worst[name][params] = self.stars_same(ref, line.get("extractor"), tol)
                counts[name][params] = {"reference": len(ref), "reference_hfravg": line.get("reference_hfravg"),
                                        "extractor": None if line.get("extractor") is None else len(line["extractor"]),
                                        "extractor_hfravg": line.get("extractor_hfravg")}
            agree[name] = {}
            for module, params in (("inspector", "default"), ("focus", "focus"), ("sequencer", "default")):
                got, ech = published[name].get(module), sampling[name].get(module)
                ref = lines.get(name, {}).get(params, {})
                if not got or ech is None or ref.get("reference_hfravg") is None:
                    agree[name][module] = None
                    continue
                want_hfr = ref["reference_hfravg"] * ech
                hfr = got.get("hfravg", got.get("hfr"))
                ok = hfr is not None and abs(hfr - want_hfr) <= tol * max(abs(want_hfr), 1e-12)
                if "stars" in got:
                    ok = ok and got["stars"] == len(ref["reference"])
                agree[name][module] = ok
            say(f"stars: {name}: StarExtractor's stars against StellarSolver's {same[name]}, their counts "
                f"{counts[name]}, the largest relative differences {worst[name]}; the modules against "
                f"StellarSolver's stars at their sampling {agree[name]}")
        observed = {"profile_equal": profile, "same": same, "agree": agree,
                    "field_modules": published.get("field")}
        self.observed["stars"] = dict(observed, counts=counts, worst=worst, published=published, sampling=sampling)
        for key in ("profile_equal", "same", "agree"):
            if observed[key] != cfg[key]:
                self.failures.append(f"stars: {key} is {observed[key]}, expectations.json says {cfg[key]}")
        want = cfg["field_modules"]
        got = observed["field_modules"] or {}
        for module, values in want.items():
            for key, value in values.items():
                v = (got.get(module) or {}).get(key)
                if v is None or abs(v - value) > tol * max(abs(value), 1e-12):
                    self.failures.append(f"stars: the field, {module}'s {key} is {v}, expectations.json says {value}")

    # -- 17. the preview on demand (the lot L12) ------------------------------------------------

    PREVIEW_ASIDE = ("urljpeg", "histogram")  # what a module publishes of its preview, not of the frame

    @classmethod
    def preview_same(cls, a, b, tolerance):
        """Whether two values a module published of the same frame are the same, its preview's URL and
        histogram aside, each number within `tolerance` of relative difference."""
        if isinstance(a, dict) and isinstance(b, dict):
            keys = (set(a) | set(b)) - set(cls.PREVIEW_ASIDE)
            return all(cls.preview_same(a.get(k), b.get(k), tolerance) for k in keys)
        if isinstance(a, list) and isinstance(b, list):
            return len(a) == len(b) and all(cls.preview_same(x, y, tolerance) for x, y in zip(a, b))
        if isinstance(a, bool) or isinstance(b, bool):
            return a is b
        if isinstance(a, (int, float)) and isinstance(b, (int, float)):
            return abs(a - b) <= tolerance * max(abs(a), abs(b), 1e-12)
        return a == b

    def preview_pose(self, ost, module, webroot):
        """One pose of `module` (the inspector's single shot, focus's loop until its first HFR, the
        navigator's goto and the capture after it): what it published of the frame, the switch
        imgparms.preview as the dump said it before the pose, and the JPEGs of the module the pose wrote
        or rewrote in the webroot."""
        cfg = self.expect["preview"]

        def jpegs():
            try:
                names = [n for n in os.listdir(webroot) if n.startswith(module) and n.endswith(".jpeg")]
            except OSError:
                return {}
            return {n: os.stat(os.path.join(webroot, n)).st_mtime_ns for n in names}

        def after(prop, elt, t0, ok):
            """The first value of the element after `t0` that `ok` accepts and that is not the one it had
            before the pose (a dump during the pose says that one again); the switch, alternated between
            poses, changes the image's URL from one pose to the next. The element is watched from before
            the pose: the navigator publishes its image while ost.goto() still waits for the mount."""

            def found():
                return next((v for t, v in ost.history[(module, prop, elt)] if t >= t0 and ok(v) and v != prior),
                            None)
            ost.pump(cfg["wait_s"], lambda: found() is not None)
            return found()

        switch = self.dumped(ost, module, "imgparms", "preview")
        prior = self.dumped(ost, module, "image", "image")
        ost.watch(module, "image", "image")
        before = jpegs()
        published = {}
        t0 = time.monotonic()
        if module == INSPECTOR:
            ost.set_value(module, "actions", "shoot", True)
            published["image"] = after("image", "image", t0, lambda v: isinstance(v, dict) and (v.get("stars") or 0) > 0)
            self.wait_dump(ost, lambda: self.dumped(ost, module, "actions", "shoot") is False, 30)
        elif module == FOCUS:
            ost.set_value(module, "actions", "loop", True)
            after("image", "image", t0, lambda v: isinstance(v, dict) and (v.get("hfravg") or 0) > 0)
            ost.set_value(module, "actions", "abortfocus", True)
            ost.pump(3.0)
            published["hfr"] = self.dumped(ost, module, "results", "hfr")
            published["image"] = self.dumped(ost, module, "image", "image")
        else:
            ost.goto(module, 60)
            published["image"] = after("image", "image", t0, lambda v: isinstance(v, dict) and (v.get("width") or 0) > 0)
            self.wait_dump(ost, lambda: self.dumped(ost, module, "actions", "gototarget") is False, 60)
        ost.pump(1.0)
        now = jpegs()
        written = sorted(n for n, t in now.items() if before.get(n) != t)
        # The histogram, the preview's, is not kept: compared by nobody, it would fill the observed JSON.
        published = {k: ({e: x for e, x in v.items() if e != "histogram"} if isinstance(v, dict) else v)
                     for k, v in published.items()}
        return {"switch": switch, "published": published, "written": written}

    def preview(self):
        """The lot L12, the preview on demand: OST on `preview` (d1's inspector, focus module and
        navigator, d1's eight simulators), the CCD simulator playing back the bench's field. Each module
        poses three times, its imgparms.preview switched by SV before each pose while it runs - on, off,
        then on again (`switches`): what it publishes of the frame (its image's values, the focus
        module's HFR) the same at each pose, the preview's URL and histogram aside, and the JPEGs it
        writes in the webroot, none with the preview off. Then the inspector's switch off saved in a
        profile of its own (PS), the configuration saved (CS), and ostserver started again on it, its
        INDI drivers those of `preview`: the switch read back off, and the inspector's pose publishing
        the same and writing no JPEG."""
        cfg = self.expect["preview"]
        tol = cfg["tolerance"]
        say("== the preview on demand (L12)")
        self.fresh_run("preview")
        self.teardown()
        ost = self.start_masters("preview", "preview")
        subprocess.run(["indi_setprop", f"{MOUNT}.TELESCOPE_PARK.UNPARK=On"], capture_output=True, text=True)
        time.sleep(2.0)
        playback = os.path.join(self.run_dir, "playback")
        os.makedirs(playback)
        self.field_frame(os.path.join(playback, "field.fits"))
        for spec in (f"{CAMERA}.CCD_DIRECTORY_LOCATION.LOCATION={playback}", f"{CAMERA}.CCD_DIRECTORY_TOGGLE.INDI_ENABLED=On"):
            subprocess.run(["indi_setprop", spec], capture_output=True, timeout=10)
            time.sleep(0.5)
        webroot = os.path.join(self.run_dir, "media")
        poses = {}
        for name, module in (("inspector", INSPECTOR), ("focus", FOCUS), ("navigator", NAVIGATOR)):
            poses[name] = []
            for value in cfg["switches"]:
                ost.set_value(module, "imgparms", "preview", value)
                self.wait_dump(ost, lambda: self.dumped(ost, module, "imgparms", "preview") == value, 10)
                pose = self.preview_pose(ost, module, webroot)
                poses[name].append(pose)
                say(f"preview: {name}, imgparms.preview {pose['switch']}: published {pose['published']}; "
                    f"JPEGs written {pose['written']}")
        # The inspector's switch off, saved in a profile, the configuration saved, OST started again on it.
        ost.set_value(INSPECTOR, "imgparms", "preview", False)
        self.wait_dump(ost, lambda: self.dumped(ost, INSPECTOR, "imgparms", "preview") is False, 10)
        ost.send({"PS": {"m": {INSPECTOR: {"profile": cfg["profile"]}}}})
        ost.pump(3.0)
        ost.send({"CS": {"name": cfg["saved"]}})
        ost.pump(3.0)
        ost.close()
        self.teardown()
        db = sqlite3.connect(os.path.join(self.run_dir, "ost.db"))
        rows = [list(r) for r in db.execute("SELECT MODULELABEL, MODULETYPE, PROFILENAME FROM CONFIGURATIONS "
                                            "WHERE CONFIGNAME=? ORDER BY MODULELABEL", (cfg["saved"],))]
        db.execute("DELETE FROM INDICONFIGURATIONS WHERE CONFIGNAME=?", (cfg["saved"],))
        for driver in MASTER_DRIVERS:
            db.execute("INSERT INTO INDICONFIGURATIONS VALUES (?, ?)", (cfg["saved"], driver))
        db.commit()
        db.close()
        say(f"preview: CS {cfg['saved']}: its rows (label, class, profile) {rows}")
        self.passes.append("preview-reload")
        self.start_ostserver(cfg["saved"], "preview-reload")
        ost = self.connect(60)
        reload = {"rows": rows, "switch": None, "published": None, "written": None}
        if ost is None or not self.wait_dump(ost, lambda: INSPECTOR in (ost.modules or []), 60) \
                or not self.wait_dump(ost, lambda: device_connected(CAMERA), 60):
            self.show_log("preview-reload")
        else:
            time.sleep(self.expect["settle_before_kill_s"])
            for spec in (f"{CAMERA}.CCD_DIRECTORY_LOCATION.LOCATION={playback}",
                         f"{CAMERA}.CCD_DIRECTORY_TOGGLE.INDI_ENABLED=On"):
                subprocess.run(["indi_setprop", spec], capture_output=True, timeout=10)
                time.sleep(0.5)
            pose = self.preview_pose(ost, INSPECTOR, webroot)
            reload.update(pose)
            ost.close()
        say(f"preview: OST started again on {cfg['saved']}: the inspector's imgparms.preview {reload['switch']}, "
            f"published {reload['published']}, JPEGs written {reload['written']}")
        self.show_logs(10)
        self.teardown()
        observed = {
            "switch": {n: [p["switch"] for p in ps] for n, ps in poses.items()},
            "written": {n: [bool(p["written"]) for p in ps] for n, ps in poses.items()},
            "same": {n: all(p["published"].get("image") is not None and
                            all(self.preview_same(p["published"].get(k), ps[0]["published"].get(k), tol)
                                for k in ps[0]["published"]) for p in ps)
                     for n, ps in poses.items()},
            "reload": {"profile": next((r[2] for r in rows if r[0] == INSPECTOR), None), "switch": reload["switch"],
                       "written": None if reload["written"] is None else bool(reload["written"]),
                       "same": reload["published"] is not None and reload["published"].get("image") is not None
                       and self.preview_same(reload["published"]["image"],
                                             poses["inspector"][0]["published"].get("image"), tol)},
        }
        self.observed["preview"] = dict(observed, poses=poses, rows=rows)
        for key in ("switch", "written", "same", "reload"):
            if observed[key] != cfg[key]:
                self.failures.append(f"preview: {key} is {observed[key]}, expectations.json says {cfg[key]}")

    # -- 18. the worker's host (the lot L16) --------------------------------------------------------

    def host_file(self):
        """What the host links and holds, as files: its NEEDED (`readelf -d`), which the bench's
        `--as-needed` can hide a link from, so its link line too (build.ninja), and the controller's
        compiled resources among its symbols (`readelf -s`), ostserver's beside them: a check that
        finds nothing in ostserver would prove nothing of the host."""
        cfg = self.expect["workerhost"]

        def readelf(flag, name):
            return subprocess.run(["readelf", flag, os.path.join(self.build, name)], capture_output=True,
                                  text=True, timeout=120).stdout

        def forbidden(libs):
            return sorted(lib for lib in libs if re.match(cfg["forbidden"], lib))

        def resources(name):
            return sorted(set(re.findall(r"qInitResources_(%s)" % "|".join(cfg["controller_resources"]),
                                         readelf("-sW", name))))

        needed = re.findall(r"\(NEEDED\)\s+Shared library: \[([^\]]+)\]", readelf("-d", WORKER_HOST))
        words = (self.link_lines([WORKER_HOST]) or {}).get(WORKER_HOST, [])
        words = ["lib" + w[2:] if w.startswith("-l") else w for w in words]
        say(f"workerhost: {WORKER_HOST}'s NEEDED {needed}; its link line {words}")
        return {"needed_missing": sorted(set(cfg["needed"]) - set(needed)),
                "needed_forbidden": forbidden(needed),
                "linked_forbidden": forbidden(words),
                "resources": resources(WORKER_HOST),
                "controller_resources": resources("ostserver")}

    def workerhost(self):
        """The lot L16: a module's worker runs in a host of its own. The host as a file (host_file());
        then OST on `preview` (the part's d1 inspector, focus module and navigator, its eight
        simulators), the CCD simulator playing back the bench's field: the executable of each worker, and
        a shot of the inspector, which draws its text (Inspector::OnSucessSEP(), QPainter::drawText())
        before it writes its HFR map: the map written, its worker alive, no crash in the log. Then the host removed: ostserver alone in a directory, on `bench`,
        a module asked for by ML too: no module loaded, the log naming the path, no process started in
        the host's place."""
        cfg = self.expect["workerhost"]
        say("== the worker's host (L16)")
        self.fresh_run("workerhost")
        self.teardown()
        observed = self.host_file()
        ost = self.start_masters("preview", "workerhost")
        subprocess.run(["indi_setprop", f"{MOUNT}.TELESCOPE_PARK.UNPARK=On"], capture_output=True, text=True)
        time.sleep(2.0)
        executables = {}
        for name, pids in sorted(processes().items()):
            if name.startswith("worker:") and len(pids) == 1:
                executables[name] = os.path.basename(os.readlink(f"/proc/{pids[0]}/exe"))
        observed["executables"] = executables
        say(f"workerhost: the workers' executables {executables}")
        playback = os.path.join(self.run_dir, "playback")
        os.makedirs(playback)
        self.field_frame(os.path.join(playback, "field.fits"))
        for spec in (f"{CAMERA}.CCD_DIRECTORY_LOCATION.LOCATION={playback}", f"{CAMERA}.CCD_DIRECTORY_TOGGLE.INDI_ENABLED=On"):
            subprocess.run(["indi_setprop", spec], capture_output=True, timeout=10)
            time.sleep(0.5)
        try:
            pose = self.preview_pose(ost, INSPECTOR, os.path.join(self.run_dir, "media"))
            written = pose["written"]
        except Exception as e:  # its worker dead, the pose says nothing more than what is read below
            say(f"workerhost: the inspector's pose: {e!r}")
            written = []
        ost.pump(1.0)
        crashed = self.log_lines("workerhost", f"Module {INSPECTOR} crashed")
        observed["draws"] = {"map_written": f"{INSPECTOR}HFR.jpeg" in written,
                             "worker_alive": f"worker:{INSPECTOR}" in processes(), "crashed": bool(crashed)}
        for line in crashed:
            say(f"workerhost: {line}")
        say(f"workerhost: the inspector draws its text in its host: {observed['draws']}; JPEGs written {written}")
        ost.close()

        self.fresh_run("workerhost-absent")
        self.teardown()
        bindir = self.bare_bin("workerhost-absent-bin", host=False)
        self.start_ostserver("bench", "absent", bindir=bindir)
        ost = self.connect(60)
        modules = None
        if ost is not None:
            self.control(ost, "ML", {"lib": "monitor", "label": "Monitor", "profile": "default"})
            ost.pump(2.0)
            ost.dump(10.0)
            modules = sorted(ost.modules or [])
            ost.close()
        path = os.path.join(bindir, WORKER_HOST)
        alive = processes()
        logged = {}
        for module in cfg["absent"]["logged"]:
            lines = [line for line in self.log_lines("absent", path) if f"Module {module} " in line]
            logged[module] = bool(lines)
            for line in lines:
                say(f"workerhost, the host removed: {line}")
        observed["absent"] = {"modules": modules, "logged": logged, "ostserver": len(alive.get("ostserver", [])),
                              "workers": sorted(n for n in alive if n.startswith("worker:"))}
        say(f"workerhost, the host removed: {observed['absent']}")
        self.observed["workerhost"] = observed
        for key in ("needed_missing", "needed_forbidden", "linked_forbidden", "resources", "controller_resources",
                    "executables", "draws", "absent"):
            if observed[key] != cfg[key]:
                self.failures.append(f"workerhost: {key} is {observed[key]}, expectations.json says {cfg[key]}")
        if self.failures:
            self.show_log("absent")
        self.teardown()

    def workerlog(self):
        """The lot L6, O-060 and O-061: what happens to a worker before its registration reaches ostserver's log. On
        `bench`, a module whose library does not exist (ML): the line its worker writes to its standard error
        (« failed to load library »), in ostserver's log under its name, at the error level, before the line of its
        fall (L6.12); the module then unloaded (MK). Then ostserver alone in a directory whose worker's host is a
        file that is executable but whose exec fails (a script whose interpreter does not exist): each module's
        worker does not start, and a line names each module (L6.13); no worker runs."""
        cfg = self.expect["workerlog"]
        say("== what happens to a worker before its registration, in the log (O-060, O-061)")
        self.fresh_run("workerlog")
        self.teardown()
        self.passes = ["workerlog"]
        self.start_ostserver("bench", "workerlog")
        ost = self.connect(60)
        if ost is None:
            self.show_log("workerlog")
            raise RuntimeError("OST on `bench` does not answer (workerlog)")
        observed = {}
        ghost = cfg["no_library"]
        mark = len(self.run_log())
        ost.send({"ML": {"lib": ghost.lower(), "label": ghost, "profile": "bench"}})
        fell = self.wait_log(ost, mark, f"Module {ghost} crashed (", seconds=cfg["wait_s"])
        ost.send({"MK": {"name": ghost}})
        ost.pump(2.0)
        lines = self.run_log(mark)
        output = self.index(lines, f"[{ghost}]", "Worker's output:", "failed to load library")
        fall = self.index(lines, f"Module {ghost} crashed (")
        observed["output"] = {
            "fell": fell is not None, "logged": output is not None,
            "level": next((lvl for lvl in ("DEBUG", "INFO", "WARNING", "ERROR", "CRITICAL")
                           if output is not None and f"[{lvl}]" in lines[output]), None),
            "before_the_fall": output is not None and fall is not None and output < fall}
        if output is not None:
            say(f"workerlog: {lines[output]}")
        say(f"workerlog: a library that does not exist: {observed['output']}")
        ost.close()
        self.teardown()

        self.fresh_run("workerlog-noexec")
        self.teardown()
        bindir = self.bare_bin("workerlog-noexec-bin")
        host = os.path.join(bindir, WORKER_HOST)
        with open(host, "w") as f:
            f.write("#!/nonexistent/ost-bench-interpreter\n")
        os.chmod(host, 0o755)
        self.passes = ["noexec"]
        self.start_ostserver("bench", "noexec", bindir=bindir)
        ost = self.connect(60)
        logged = {}
        if ost is not None:
            for module in cfg["not_started"]["logged"]:
                logged[module] = self.wait_log(ost, 0, f"Module {module}: its worker did not start",
                                               seconds=cfg["wait_s"]) is not None
            ost.close()
        else:
            logged = {module: bool(self.log_lines("noexec", f"Module {module}: its worker did not start"))
                      for module in cfg["not_started"]["logged"]}
        for line in self.log_lines("noexec", "its worker did not start"):
            say(f"workerlog: {line}")
        alive = processes()
        observed["not_started"] = {"logged": logged, "ostserver": len(alive.get("ostserver", [])),
                                   "workers": sorted(n for n in alive if n.startswith("worker:"))}
        say(f"workerlog: a host whose exec fails: {observed['not_started']}")
        self.observed["workerlog"] = observed
        for key in ("output", "not_started"):
            if observed[key] != cfg[key]:
                self.failures.append(f"workerlog: {key} is {observed[key]}, expectations.json says {cfg[key]}")
        if self.failures:
            self.show_log("noexec")
        self.teardown()

    # -- 18 bis. indiserver under systemd (the lot L4) -------------------------------------------------

    def controller_value(self, ost, key):
        """A value of the controller's data (`controllerdata`) in a fresh dump, None without it."""
        if ost is None or ost.dump(10.0) is None or not isinstance(ost.last_dump, dict):
            return None
        return ost.last_dump.get("controllerdata", {}).get(key)

    def kill_ostserver(self):
        """ostserver killed (kill -9), as a crash would, once its processes are gone (its workers end with it)."""
        pid = self.ost_pid()
        if pid is None:
            raise RuntimeError(f"no single ostserver to kill: {processes()}")
        os.kill(pid, signal.SIGKILL)
        if not self.poll(lambda: "ostserver" not in processes() and not any(n.startswith("worker:") for n in processes()),
                         self.expect["drops_wait_s"]):
            raise RuntimeError(f"ostserver or its workers left after its kill: {processes()}")

    def orphan(self):
        """L4.2 (O-044): ostserver killed and started again adopts the orphaned indiserver (« Reusing orphaned
        indiserver »), which the bench then kills: its end logged, the controller's state `indiserver` "D", and a
        YZ that sends no signal to the PID it held."""
        cfg = self.expect["orphan"]
        limit = cfg["wait_s"]
        say("== the orphaned indiserver, adopted, then dead")
        self.fresh_run("orphan")
        self.teardown()
        self.passes = ["orphan-restarted"]
        ost = self.start_bench("orphan")
        held = [ost]
        ost.pump(self.expect["settle_before_kill_s"])
        indi = processes().get("indiserver", [])
        self.kill_ostserver()
        self.start_ostserver("bench", "orphan-restarted")
        client = self.timed("orphan", "a client's dump (restarted)", limit, lambda: self.connect_kept(limit))
        if client is None:
            raise RuntimeError("ostserver started again does not answer")
        held.append(client)
        self.timed("orphan", "the nominal state (restarted)", limit, lambda: self.wait_ready(client, limit))
        observed = {"adopted": self.index(self.run_log(), "Reusing orphaned indiserver") is not None
                    and processes().get("indiserver") == indi,
                    "before": {"state": self.controller_value(client, "indiserver")}}
        mark = len(self.run_log())
        os.kill(indi[0], signal.SIGKILL)
        gone = self.timed("orphan", "the adopted indiserver's end logged", limit,
                          lambda: self.wait_log(client, mark, f"indiserver (PID {indi[0]})", "is gone", seconds=limit))
        state = self.timed("orphan", "the state D", cfg["state_wait_s"], lambda: self.wait_dump(
            client, lambda: client.last_dump.get("controllerdata", {}).get("indiserver") == "D", cfg["state_wait_s"]))
        after = {"logged": gone is not None, "state": self.controller_value(client, "indiserver")}
        mark = len(self.run_log())
        client.send({"YZ": {}})
        client.pump(cfg["after_yz_s"])
        after["yz_signals_its_pid"] = self.index(self.run_log(mark), "Orphaned indiserver stopped (PID") is not None
        observed["after_death"] = after
        say(f"orphan: {observed} (the adopted indiserver, pid {indi}; the state D seen {state})")
        for c in held:
            c.close()
        self.show_waits("orphan")
        self.observed["orphan"] = observed
        for key in ("adopted", "before", "after_death"):
            if observed[key] != cfg[key]:
                self.failures.append(f"orphan: {key} is {observed[key]}, expectations.json says {cfg[key]}")
        if self.failures:
            self.show_log("orphan-restarted")
        self.teardown()

    def absence(self):
        """L4.3 (O-046): indiserver killed, ostserver left without it `absent_s` seconds, then YA: what each INDI
        module logs of the absence - its loss, every line about its connection in between, its return - from
        its log lines (the module's label, the worker's output among them)."""
        cfg = self.expect["absence"]
        limit = self.expect["drops_wait_s"]
        say("== indiserver away, then back")
        self.fresh_run("absence")
        self.teardown()
        self.passes = ["absence"]
        ost = self.start_bench("absence")
        ost.pump(self.expect["settle_before_kill_s"])
        mark = len(self.run_log())
        out = os.path.join(self.run_dir, "ostserver-absence.out")
        out_mark = os.path.getsize(out)
        os.kill(processes()["indiserver"][0], signal.SIGKILL)
        killed = time.monotonic()
        lost = lambda m: self.index(self.run_log(mark), f"[{m}]", "Indi server connection lost") is not None
        self.timed("absence", "each module's loss logged", limit,
                   lambda: self.wait_dump(ost, lambda: all(lost(m) for m in cfg["modules"]), limit))
        ost.pump(max(0.0, cfg["absent_s"] - (time.monotonic() - killed)))
        away = time.monotonic() - killed
        ya_mark = len(self.run_log())
        with open(out, "rb") as f:
            f.seek(out_mark)
            stderr = [line for line in f.read().decode(errors="replace").splitlines() if not line.startswith("[")]
        ost.send({"YA": {}})
        back = lambda m: self.index(self.run_log(ya_mark), f"[{m}]", "Indi server connected") is not None
        self.timed("absence", "each module's return logged", limit,
                   lambda: self.wait_dump(ost, lambda: all(back(m) for m in cfg["modules"]), limit))
        ost.pump(cfg["after_return_s"])
        lines = self.run_log(mark)
        during, after = lines[:ya_mark - mark], lines[ya_mark - mark:]
        about = ("Indi server", "Couldn't connect", "Worker's output")
        modules = {}
        for m in cfg["modules"]:
            mine = [line for line in during if f"[{m}]" in line and any(a in line for a in about)]
            loss = [line for line in mine if "Indi server connection lost" in line]
            modules[m] = {"lost": len(loss), "between": len(mine) - len(loss),
                          "back": sum(1 for line in after if f"[{m}]" in line and "Indi server connected" in line)}
            for line in [line for line in mine if line not in loss][:4]:
                say(f"absence: {m} in between: {line}")
        say(f"absence: {away:.1f} s without indiserver; per module {modules}; ostserver's own stderr meanwhile, not "
            f"the log's lines: {len(stderr)} line(s){(', the first ' + repr(stderr[0])) if stderr else ''} (not judged)")
        observed = {"modules": modules, "away_s": round(away, 1), "stderr_lines": len(stderr)}
        self.observed["absence"] = observed
        if modules != cfg["expected"]:
            self.failures.append(f"absence: modules is {modules}, expectations.json says {cfg['expected']}")
        if away < cfg["absent_s"]:
            self.failures.append(f"absence: indiserver away {away:.1f} s, expectations.json says at least {cfg['absent_s']} s")
        if self.failures:
            self.show_log("absence")
        ost.close()
        self.teardown()

    def start_unit_ostserver(self, label, bindir, sock):
        """ostserver as its package's unit starts it (the part indiunit): the environment of
        ostserver-indiserver.env (OST_INDI_UNIT, OST_INDI_FIFO), the bench's systemctl first on its PATH, and
        --indiserver=Y, as an ostserver.parms kept across an upgrade says; under strace, which follows every
        process it starts and records every signal one of them sends."""
        env = self.env
        self.env = dict(env, OST_INDI_UNIT=INDI_UNIT, OST_INDI_FIFO=FIFO, OST_BENCH_SYSTEMCTL=sock,
                        PATH=f"{bindir}:{env.get('PATH', '/usr/bin:/bin')}")
        try:
            self.start_ostserver("bench", label, prefix=(
                "strace", "-f", "-qq", "--seccomp-bpf", "-e", "trace=kill,tkill,tgkill,pidfd_send_signal",
                "-e", "signal=none", "-o", os.path.join(self.run_dir, f"signals-{label}.txt")))
        finally:
            self.env = env

    def unit_signals(self, unit):
        """The signals one of ostserver's processes sent to a process of indiserver's unit (or to a group, or
        through a pidfd), read in the traces of the part: each `<sender> <call>(<arguments>)`."""
        found = []
        for name in sorted(os.listdir(self.run_dir)):
            if not (name.startswith("signals-") and name.endswith(".txt")):
                continue
            with open(os.path.join(self.run_dir, name), errors="replace") as f:
                for line in f:
                    m = STRACE_SIGNAL.match(line)
                    if not m:
                        continue
                    sender, call, args = m.group(1), m.group(2), [a.strip() for a in m.group(3).split(",")]
                    sig = args[1] if call in ("kill", "tkill", "pidfd_send_signal") else args[2] if len(args) > 2 else "?"
                    if sig in ("0", "SIG_0"):
                        continue
                    target = int(args[0]) if args[0].lstrip("-").isdigit() else None
                    if call == "pidfd_send_signal" or target is None or target <= 0 or target in unit.pids:
                        found.append(f"{sender} {call}({', '.join(args)})")
        return found

    def indiunit(self):
        """L4.5: ostserver as its package runs it, indiserver in its unit, for which the bench plays systemd
        (IndiUnit) and answers systemctl (SystemctlServer): at its start, after its kill and its restart (the
        unit's indiserver found again, one process of each driver), then YA, YZ, YT: the systemctl calls each
        gives and what they did to the unit; no signal of ostserver's to a process of the unit; nothing
        inherited by systemctl."""
        cfg = self.expect["indiunit"]
        limit = cfg["wait_s"]
        want_connections = self.expect["indi_modules"] + self.expect["controller_indi_clients"]
        say("== indiserver in its systemd unit, driven by ostserver")
        self.fresh_run("indiunit")
        self.teardown()
        bindir = os.path.join(self.run_dir, "bin")
        os.makedirs(bindir)
        with open(os.path.join(bindir, "systemctl"), "w") as f:
            f.write(FAKE_SYSTEMCTL.format(python=sys.executable))
        os.chmod(os.path.join(bindir, "systemctl"), 0o755)
        unit = IndiUnit(os.path.join(self.run_dir, "indiserver-unit.out"))
        sock = os.path.join(self.run_dir, "systemctl.sock")
        server = SystemctlServer(sock, unit)
        self.passes = ["indiunit", "indiunit-restarted"]
        held = []
        observed = {}

        def drivers():
            alive = processes()
            return {d: len(alive.get(d, [])) for d in sorted(cfg["start"]["drivers"])}

        def units_indiserver():
            return processes().get("indiserver", []) == [unit.main] and unit.main is not None

        def calls_since(mark):
            return [c["argv"] for c in server.calls[mark:]]

        def connected(ost):
            return lambda: self.ost_indi_connections() == want_connections
        try:
            unit.start()
            self.start_unit_ostserver("indiunit", bindir, sock)
            ost = self.timed("indiunit", "a client's dump", limit, lambda: self.connect_kept(limit))
            if ost is None:
                raise RuntimeError("ostserver under the unit does not answer")
            held.append(ost)
            self.timed("indiunit", "the nominal state", limit, lambda: self.wait_ready(ost, limit))
            observed["start"] = {"indiserver_is_the_units": units_indiserver(), "drivers": drivers(),
                                 "state": self.controller_value(ost, "indiserver")}
            # ostserver killed, then started again as its unit's Restart= would: the unit's indiserver lives on.
            before = unit.main
            ost.pump(self.expect["settle_before_kill_s"])
            self.kill_ostserver()
            self.start_unit_ostserver("indiunit-restarted", bindir, sock)
            ost = self.timed("indiunit", "a client's dump (restarted)", limit, lambda: self.connect_kept(limit))
            if ost is None:
                raise RuntimeError("ostserver under the unit, started again, does not answer")
            held.append(ost)
            self.timed("indiunit", "the nominal state (restarted)", limit, lambda: self.wait_ready(ost, limit))
            ost.pump(cfg["settle_s"])
            observed["restart"] = {"indiserver_is_the_units": units_indiserver(), "same_indiserver": unit.main == before,
                                   "drivers": drivers()}
            # YA: the unit restarted; OST's processes connect to the new indiserver by themselves.
            mark, before = len(server.calls), unit.main
            ost.send({"YA": {}})
            self.timed("indiunit", "YA's systemctl", limit, lambda: self.poll(
                lambda: len(server.calls) > mark and unit.main not in (None, before), limit))
            self.timed("indiunit", "OST connected to the unit's new indiserver", limit,
                       lambda: self.poll(connected(ost), limit))
            observed["YA"] = {"systemctl": calls_since(mark), "restarted": unit.main not in (None, before),
                              "ost_connected": connected(ost)()}
            # YZ: the unit stopped; the state D.
            mark = len(server.calls)
            ost.send({"YZ": {}})
            self.timed("indiunit", "YZ's systemctl", limit, lambda: self.poll(
                lambda: len(server.calls) > mark and "indiserver" not in processes(), limit))
            self.timed("indiunit", "the state D", limit, lambda: self.wait_dump(
                ost, lambda: ost.last_dump.get("controllerdata", {}).get("indiserver") == "D", limit))
            observed["YZ"] = {"systemctl": calls_since(mark), "stopped": "indiserver" not in processes(),
                              "state": self.controller_value(ost, "indiserver")}
            # YA again, then YK: the unit and its drivers back, for YT to kill them.
            mark = len(server.calls)
            ost.send({"YA": {}})
            self.timed("indiunit", "YA's systemctl, again", limit, lambda: self.poll(
                lambda: len(server.calls) > mark and unit.active(), limit))
            self.timed("indiunit", "OST connected again", limit, lambda: self.poll(connected(ost), limit))
            ost.send({"YK": {"name": "bench"}})
            self.timed("indiunit", "the drivers started by YK", limit, lambda: self.poll(
                lambda: drivers() == cfg["start"]["drivers"] and device_connected(CAMERA), limit))
            # YT on the camera's driver: the unit restarted, every one of its processes killed first.
            mark, before = len(server.calls), unit.main
            victims = unit.processes()
            camera = processes().get("indi_simulator_ccd", [None])[0]
            ost.send({"YT": {"pid": camera}})
            self.timed("indiunit", "YT's systemctl", limit, lambda: self.poll(
                lambda: len(server.calls) > mark + 1 and unit.main not in (None, before), limit))
            observed["YT"] = {"systemctl": calls_since(mark),
                              "killed": not any(parent_of(p) is not None for p in victims),
                              "restarted": unit.main not in (None, before)}
            ost.pump(1.0)
        finally:
            for c in held:
                c.close()
            self.teardown()
            server.close()
        observed["signals_to_the_unit"] = self.unit_signals(unit)
        observed["inherited"] = sorted({f"{fd} {t}" for c in server.calls for fd, t in c["inherited"].items()})
        say(f"indiunit: {observed}")
        self.show_waits("indiunit")
        self.observed["indiunit"] = observed
        for key in ("start", "restart", "YA", "YZ", "YT", "signals_to_the_unit", "inherited"):
            if observed.get(key) != cfg[key]:
                self.failures.append(f"indiunit: {key} is {observed.get(key)}, expectations.json says {cfg[key]}")
        if any(f.startswith("indiunit") for f in self.failures):
            self.show_log("indiunit")
            self.show_log("indiunit-restarted")

    @staticmethod
    def unit_lines(path):
        """{key: [values]} of a systemd unit's lines (`Key=value`), comments and sections apart."""
        found = {}
        with open(path) as f:
            for line in f:
                line = line.strip()
                if line and not line.startswith(("#", ";", "[")) and "=" in line:
                    key, value = line.split("=", 1)
                    found.setdefault(key.strip(), []).append(value.strip())
        return found

    def package(self):
        """L4.6: what OST's packages install of indiserver's unit, read from the build's install script
        (cmake_install.cmake: the files of each component, Runtime and Complete, where they go), copied there
        under the run's directory as the packages would install them; then each unit's lines, the environment
        file, the polkit rule, the packages' dependencies, and the scripts that write the user: their lines
        played on the copies, the drop-in they write for indiserver's unit under the run's etc/ (OST writes
        ostserver.service's user in a drop-in since 5c23a681, the patch L4.6 indiserver's the same way). L4.12:
        the two drop-ins at the removal, each packaging's sequences played whole (removal_sequences())."""
        cfg = self.expect["package"]
        say("== indiserver's unit, as OST's packages install it")
        self.fresh_run("package")
        with open(os.path.join(self.build, "CMakeCache.txt")) as f:
            source = next(line.split("=", 1)[1].strip() for line in f if line.startswith("CMAKE_HOME_DIRECTORY:"))
        rules = []
        with open(os.path.join(self.build, "cmake_install.cmake")) as f:
            component = None
            for line in f:
                m = re.match(r'\s*if\(CMAKE_INSTALL_COMPONENT STREQUAL "(\w+)"', line)
                if m:
                    component = m.group(1)
                m = re.search(r'file\(INSTALL DESTINATION "\$\{CMAKE_INSTALL_PREFIX\}/([^"]+)" TYPE FILE'
                              r'(?: RENAME "([^"]+)")? FILES "([^"]+)"\)', line)
                if m:
                    rules.append((component, m.group(1), m.group(2), m.group(3)))
        observed = {}
        roots = {}
        for component in ("Runtime", "Complete"):
            root = os.path.join(self.run_dir, component, "usr")
            roots[component] = root
            for comp, destination, rename, path in rules:
                if comp == component:
                    os.makedirs(os.path.join(root, destination), exist_ok=True)
                    shutil.copy(path, os.path.join(root, destination, rename or os.path.basename(path)))
            unit = os.path.join(root, "lib/systemd/system", INDI_UNIT)
            env = os.path.join(root, "share/ostserver/ostserver-indiserver.env")
            rule = os.path.join(root, "share/polkit-1/rules.d/50-ostserver-indiserver.rules")
            ost_unit = os.path.join(root, "lib/systemd/system/ostserver.service")
            got = {"installed": sorted(os.path.relpath(p, root) for p in (unit, env, rule) if os.path.exists(p))}
            if os.path.exists(unit) and os.path.exists(env) and os.path.exists(rule) and os.path.exists(ost_unit):
                lines, own = self.unit_lines(unit), self.unit_lines(ost_unit)
                with open(env) as f:
                    defined = [line.strip() for line in f if line.strip() and not line.startswith("#")]
                with open(rule) as f:
                    text = f.read()
                envfile = "/usr/share/ostserver/ostserver-indiserver.env"
                start = " ".join(lines.get("ExecStart", []))
                got.update({
                    "env": sorted(d.split("=", 1)[0] for d in defined),
                    "env_unit": [d.split("=", 1)[1] for d in defined if d.startswith("OST_INDI_UNIT=")] == [INDI_UNIT],
                    "unit_reads_env": lines.get("EnvironmentFile") == [envfile],
                    "unit_runs": start.startswith("/usr/bin/indiserver ") and "-f ${OST_INDI_FIFO}" in start
                    and "-r 0" in start,
                    "unit_restarts": lines.get("Restart") == ["always"],
                    "unit_user": lines.get("User"),
                    "ostserver_reads_env": envfile in own.get("EnvironmentFile", []),
                    "ostserver_wants": any(INDI_UNIT in v.split() for v in own.get("Wants", [])),
                    "ostserver_after": any(INDI_UNIT in v.split() for v in own.get("After", [])),
                    "ostserver_bound": sorted(k for k in ("Requires", "BindsTo", "PartOf", "Requisite")
                                              if any(INDI_UNIT in v.split() for v in own.get(k, []))),
                    "rule": all(t in text for t in ("org.freedesktop.systemd1.manage-units", f'"{INDI_UNIT}"',
                                                    'subject.user == "ostserver"')),
                    # ostserver.service under systemd's notification protocol (L4.11), its ExecStart= as it was.
                    "ostserver_service": {k: own.get(k) for k in (
                        "Type", "NotifyAccess", "TimeoutStartSec", "WatchdogSec", "Restart", "RestartSec", "RestartSteps",
                        "RestartMaxDelaySec", "OOMPolicy", "ExecStart")},
                })
            observed[component] = got
        # The packages' dependencies: indiserver and polkit, on each packaging.
        def read(rel):
            with open(os.path.join(source, rel)) as f:
                return f.read()
        control = read("debian/control")
        both = ("indi-bin", "polkitd")
        observed["depends"] = {
            "debian/control": sorted(name for name, depends in re.findall(
                r"^Package: (\S+)\n(?:[^\n]+\n)*?Depends: ([^\n]+)", control, re.M) if all(d in depends for d in both)),
            "DebianPackage.cmake": sorted(name for name, depends in re.findall(
                r'CPACK_DEBIAN_(\w+)_PACKAGE_DEPENDS\s+"([^"]*)"', read("cmake/cpack/DebianPackage.cmake"))
                if all(d in depends for d in both)),
            "RpmPackage.cmake": all(d in re.search(r'set\(_requires_common "([^"]*)"\)', read("cmake/cpack/RpmPackage.cmake")).group(1)
                                    for d in ("libindi", "polkit")),
            "arch/PKGBUILD": all(f"'{d}'" in re.search(r"_depends_common=\(([^)]*)\)", read("arch/PKGBUILD")).group(1)
                                 for d in ("libindi", "polkit")),
            "debian install lists": sorted(name for name in ("ostserver.install", "ostserver-complete.install")
                                           if all(p in read(f"debian/{name}") for p in (
                                               f"usr/lib/systemd/system/{INDI_UNIT}",
                                               "usr/share/ostserver/ostserver-indiserver.env",
                                               "usr/share/polkit-1/rules.d/50-ostserver-indiserver.rules"))),
        }
        # The scripts that write the user: their lines on indiserver's unit and the rule, played on the copies.
        scripts = {}
        for script, component in cfg["scripts"].items():
            text = read(script)
            mine = [line.strip() for line in text.splitlines() if line.strip().startswith("sed -i ")
                    and (INDI_UNIT in line or "50-ostserver-indiserver.rules" in line)]
            # The drop-in of indiserver's unit the script writes (a here-document), and its user, which
            # overrides the unit's.
            dropins = re.findall(r"^\s*cat > (/etc/systemd/system/" + re.escape(INDI_UNIT) + r"\.d/\S+) << EOF\n(.*?)\nEOF$",
                                 text, re.M | re.S)
            root = roots[component]
            etc = os.path.join(os.path.dirname(root), "etc")
            env = dict(os.environ, INSTALL_USER="bench-user")
            for line in mine:
                subprocess.run(["sh", "-c", line.replace("/usr/", root + "/")], env=env, check=False)
            written = []
            for path, body in dropins:
                target = os.path.join(etc, path[len("/etc/"):])
                os.makedirs(os.path.dirname(target), exist_ok=True)
                subprocess.run(["sh", "-c", f'cat > "{target}" << EOF\n{body}\nEOF'], env=env, check=False)
                written.append(target)
            unit = os.path.join(root, "lib/systemd/system", INDI_UNIT)
            rule = os.path.join(root, "share/polkit-1/rules.d/50-ostserver-indiserver.rules")
            user = self.unit_lines(unit).get("User") if os.path.exists(unit) else None
            for target in written:
                if os.path.exists(target) and self.unit_lines(target).get("User"):
                    user = self.unit_lines(target)["User"]
            ruled = None
            if os.path.exists(rule):
                with open(rule) as f:
                    ruled = re.findall(r'subject\.user == "([^"]*)"', f.read())
            scripts[script] = {"lines": len(mine) + len(dropins), "unit_user": user, "rule_user": ruled}
            shutil.rmtree(etc, ignore_errors=True)
            # The copies back as installed, for the next script.
            for comp, destination, rename, path in rules:
                if comp == component and os.path.basename(rename or path) in (INDI_UNIT, "50-ostserver-indiserver.rules"):
                    shutil.copy(path, os.path.join(root, destination, rename or os.path.basename(path)))
        observed["scripts"] = scripts
        stops = sorted(script for script in cfg["stopping_scripts"] if f"systemctl stop {INDI_UNIT}" in read(script))
        observed["stopping_scripts"] = stops
        # The drop-ins at the removal (L4.12): each packaging's scripts played by its package manager's sequences.
        observed["removal"] = removal_sequences(source, rules, os.path.join(self.run_dir, "removal"))
        say(f"package: {json.dumps(observed, sort_keys=True)}")
        self.observed["package"] = observed
        for key in ("Runtime", "Complete", "depends", "scripts", "stopping_scripts", "removal"):
            want = cfg["expected"][key] if key != "stopping_scripts" else sorted(cfg["stopping_scripts"])
            if key == "removal" and observed[key] != want:
                self.failures.append(
                    f"package: removal differs from expectations.json: {removal_differences(observed[key], want)}")
            elif observed[key] != want:
                self.failures.append(f"package: {key} is {observed[key]}, expectations.json says {want}")

    # -- ostserver under systemd's notification protocol ---------------------------------------------------

    def ost_source(self):
        """OST's source tree the build was made from (its CMakeCache.txt)."""
        with open(os.path.join(self.build, "CMakeCache.txt")) as f:
            return next(line.split("=", 1)[1].strip() for line in f if line.startswith("CMAKE_HOME_DIRECTORY:"))

    def notify(self):
        """L4.8 to L4.11: ostserver as ostserver.service starts it — the unit's own ExecStart= line, /bin/sh and
        xargs reading an ostserver.parms of the bench's (one option per line, comments and empty lines among them)
        —, under a NOTIFY_SOCKET the bench reads (NotifySocket), WATCHDOG_USEC set, and WATCHDOG_PID the shell's,
        the main process's, as systemd sets them. Its start held by a library whose probe hangs (the bound,
        30 s). `start`: READY=1 once, not before a WebSocket client that waited since the port opened is
        answered. `beats`: WATCHDOG=1 at the period ostserver logs, never faster, each within WATCHDOG_USEC of the
        one before, none while the test hook holds the loop (L4.9), again after it. `mr`: an MR, the probe that
        hangs taking its bound: the beats go on, a DU is answered meanwhile, the libraries published at its end.
        `sender`: every datagram from ostserver's PID, not the shell's, READY=1 and WATCHDOG=1 alone; no child of
        ostserver's (indiserver, a probe) holds NOTIFY_SOCKET nor the watchdog's variables. `without`: ostserver
        started as every other part starts it, WATCHDOG_USEC set and no NOTIFY_SOCKET, under strace: nothing sent
        that READY=1 or WATCHDOG=1 is in, no line about systemd in its log."""
        cfg = self.expect["notify"]
        say("== ostserver under systemd's notification protocol: READY=1, WATCHDOG=1 (L4.8 to L4.11)")
        observed = {}
        self.observed["notify"] = observed
        listener = None
        try:
            listener = self.notify_unit(cfg, observed)
        except RuntimeError as e:
            say(f"notify: stopped: {e}")
            self.failures.append(f"notify: the start under the unit's line stopped: {e}")
        if listener is not None:
            listener.close()
        self.show_logs(15)
        self.teardown()
        try:
            self.notify_without(cfg, observed)
        except RuntimeError as e:
            say(f"notify: without NOTIFY_SOCKET, stopped: {e}")
            self.failures.append(f"notify: the start without NOTIFY_SOCKET stopped: {e}")
        self.teardown()
        self.show_waits("notify")
        for key in cfg["judged"]:
            if observed.get(key) != cfg[key]:
                self.failures.append(f"notify: {key} is {observed.get(key)}, expectations.json says {cfg[key]}")

    def notify_unit(self, cfg, observed):
        """The start under the unit's line, its beats, its MR (notify()); returns the listener."""
        hang, sound = "libostbenchhang", "libostinspector"
        usec = cfg["watchdog_usec"]
        after_ms, hold_ms = cfg["hold_ms"]
        self.fresh_run("notify")
        self.teardown()
        self.probe_clear_rows()
        bindir, _ = self.counted_host("notify-bin", ("inspector",))
        shutil.copy2(os.path.join(self.build, "ost-bench-tests", f"{hang}.so"), bindir)
        # The unit's ExecStart=, as the series ships it: /bin/sh -c '… | xargs -d "\n" /usr/bin/ostserver'.
        unit = self.unit_lines(os.path.join(self.ost_source(), "ostserver.service"))
        command = shlex.split(unit["ExecStart"][0])
        if command[:2] != ["/bin/sh", "-c"] or "/usr/bin/ostserver" not in command[2]:
            raise RuntimeError(f"ostserver.service's ExecStart= is not /bin/sh -c '… /usr/bin/ostserver': {command}")
        command[2] = command[2].replace("/usr/bin/ostserver", os.path.join(bindir, "ostserver"))
        home = os.path.join(self.run_dir, "home")
        os.makedirs(os.path.join(home, ".ost"))
        options = self.ostserver_options("probe-none", "notify", bindir)
        with open(os.path.join(home, ".ost", "ostserver.parms"), "w") as f:
            f.write("# ostserver.parms of the bench: one option per line\n\n")
            for i, option in enumerate(options):
                f.write(f"{option}\n" if i % 3 else f"   # before {option.split('=')[0]}\n{option}\n   \n")
        listener = NotifySocket(os.path.join(self.run_dir, "notify.sock"))
        env = dict(self.env, HOME=home, NOTIFY_SOCKET=listener.path, WATCHDOG_USEC=str(usec),
                   **{HOLD_HOOK: f"{after_ms}:{hold_ms}"})
        self.passes = ["notify"]
        out = open(os.path.join(self.run_dir, "ostserver-notify.out"), "ab")
        # WATCHDOG_PID the PID of the shell the line runs in, as systemd gives its main process's: `exec` keeps it.
        launched = time.monotonic()
        self.ost = subprocess.Popen(["/bin/sh", "-c", 'export WATCHDOG_PID=$$; exec "$@"', "sh", *command],
                                    cwd=self.run_dir, env=env, stdout=out, stderr=subprocess.STDOUT,
                                    stdin=subprocess.DEVNULL)
        out.close()
        self.launched("notify", "the unit's line, /bin/sh")
        shell = self.ost.pid

        # A client from the moment the port opens: its handshake waits while the start is held.
        limit = cfg["within_s"]
        # `port`: the first attempt the port accepted, its handshake answered or not (observed["launch"]).
        ost, opened, answered, port = None, None, None, None
        while time.monotonic() < launched + limit and self.ost.poll() is None:
            attempt = time.monotonic()
            try:
                ost = ost_client.Ost(port=OST_PORT, timeout=max(0.1, launched + limit - attempt), log=say)
            except ConnectionRefusedError:
                time.sleep(0.05)
                continue
            except TimeoutError:
                port = port or attempt
                break
            except OSError:
                port = port or attempt
                time.sleep(0.05)
                continue
            opened, answered = attempt, time.monotonic()
            port = port or attempt
            break
        ready = self.timed("notify", "READY=1", limit, lambda: self.poll(
            lambda: listener.messages("READY=1"), max(0.1, launched + limit - time.monotonic())))
        ready_at = listener.messages("READY=1")[0][0] if ready else None
        line_state = exit_state(self.ost)  # before ost_pid(), whose processes() reaps
        pid = self.ost_pid()
        def since(t):
            return None if t is None else round(t - launched, 2)
        say(f"notify: from the launch, the port open after {since(opened)} s, the handshake answered after "
            f"{since(answered)} s, READY=1 after {since(ready_at)} s; ostserver {pid}, the shell {shell}")
        observed["start"] = {
            "answered": ost is not None,
            "ready_once": len(listener.messages("READY=1")) == 1,
            "held": opened is not None and answered is not None and answered - opened >= cfg["held_s"],
            "ready_not_before_answer": ready_at is not None and answered is not None
            and ready_at >= answered - cfg["ready_margin_s"]}
        # What tells a death from a slowness, beside `start` (judged as a whole, its keys those of expectations.json):
        # the process the bench started (the unit's line: its status is xargs's, which says ostserver's end in
        # ostserver-notify.out), ostserver among the processes, and the instants from the launch, each absent when
        # it did not come.
        observed["launch"] = {"unit_line": line_state, "ostserver_running": bool(processes().get("ostserver")),
                              **{key: since(t) for key, t in (("port_open_s", port), ("answered_s", answered),
                                                              ("ready_s", ready_at)) if t is not None}}
        if ost is None or ready_at is None:
            raise RuntimeError(notify_start_failure(limit, observed["start"], observed["launch"]))
        ost.ws.sock.settimeout(1.0)

        # The beats, the loop held by the hook (from its start, READY=1's turn), then again.
        until = ready_at + (after_ms + hold_ms) / 1000 + cfg["observe_s"]
        ost.pump(max(0.1, until - time.monotonic()))
        line = self.wait_log(ost, 0, "systemd: READY=1 sent to NOTIFY_SOCKET", seconds=limit)
        period = int(NOTIFY_LINE.search(line).group(1)) if line and NOTIFY_LINE.search(line) else None
        beats = [t for t, _, _ in listener.messages("WATCHDOG=1") if t <= until]
        gaps = [b - a for a, b in zip(beats, beats[1:])]
        held = max(gaps) if gaps else None
        at = gaps.index(held) if gaps else None
        # The gap right after the hold apart: the beat due during the hold comes at its end, and the timer may fire
        # once more at once, catching up (trial run 6240: 0.0 s) - two beats, not one missed.
        caught_up = gaps[at + 1] if at is not None and at + 1 < len(gaps) else None
        rest = [g for i, g in enumerate(gaps) if i not in (at, None if at is None else at + 1)]
        after = beats[at + 1:] if at is not None else []
        say(f"notify: WATCHDOG=1 every {period} ms (logged), {len(beats)} beats; the longest gap "
            f"{round(held, 3) if held else None} s, the one after it {round(caught_up, 3) if caught_up is not None else None} s, "
            f"the others {round(min(rest), 3) if rest else None} to {round(max(rest), 3) if rest else None} s; "
            f"{len(after)} beats after the longest; the gaps {[round(g, 3) for g in gaps]}")
        observed["beats"] = {
            "period_ms": period,
            "never_faster": bool(rest) and period is not None and min(rest) >= 0.9 * period / 1000,
            "within_deadline": bool(rest) and max(rest) < usec / 1e6,
            "none_while_held": held is not None and held >= (hold_ms - (period or 0)) / 1000 and held > usec / 1e6,
            "again_after": len(after) >= 3}

        # An MR, the probe that hangs taking its bound.
        scans = self.probe_scans([hang, sound])
        sent = time.monotonic()
        ost.send({"MR": {}})
        ost.pump(cfg["dump_after_mr_s"])
        asked = time.monotonic()
        dumped = ost.dump(10.0)
        dump_answered = time.monotonic() if dumped is not None else None
        probes = processes().get(f"probe:{hang}", [])
        children = probes + processes().get("indiserver", [])
        inherited = sorted({k for c in children for k in self.environment_keys(c)
                            if k in ("NOTIFY_SOCKET", "WATCHDOG_USEC", "WATCHDOG_PID")})
        scanned = self.timed("notify", "the MR's scan", cfg["within_s"],
                             lambda: self.probe_wait_scan(ost, scans, cfg["within_s"]))
        done = time.monotonic()
        mr_beats = [t for t, _, _ in listener.messages("WATCHDOG=1") if sent <= t <= done]
        mr_gaps = [b - a for a, b in zip([sent, *mr_beats], [*mr_beats, done])]
        ost.dump(10.0)
        libraries = self.probe_libraries(ost) or {}
        say(f"notify: an MR: its scan {done - sent:.1f} s, a DU sent {asked - sent:.1f} s after it answered "
            f"{'after %.2f s' % (dump_answered - asked) if dump_answered else 'not within 10 s'}; the longest gap "
            f"between beats {max(mr_gaps):.2f} s; the probe {probes} alive meanwhile; published {sorted(libraries)}")
        observed["mr"] = {
            "held": scanned and done - sent >= cfg["held_s"],
            "answers_meanwhile": dump_answered is not None and dump_answered < done - 1,
            "beats_kept": max(mr_gaps) < usec / 1e6,
            "published": sound in libraries and hang not in libraries}
        texts = sorted({text for _, _, text in listener.messages()})
        senders = sorted({sender for _, sender, _ in listener.messages()})
        say(f"notify: the datagrams {texts}, from {senders}; ostserver {pid}, the shell {shell}; ostserver's children "
            f"{children} hold {inherited or 'none'} of systemd's variables")
        observed["sender"] = {
            "messages": texts,
            "from_ostserver": pid is not None and senders == [pid],
            "not_the_main_process": shell not in senders,
            "children_watched": bool(probes),
            "children_inherit": inherited}
        ost.close()
        return listener

    @staticmethod
    def environment_keys(pid):
        """The names of the environment `pid` started with (/proc/<pid>/environ); [] when it is gone."""
        try:
            with open(f"/proc/{pid}/environ", "rb") as f:
                return [e.split(b"=", 1)[0].decode(errors="replace") for e in f.read().split(b"\0") if e]
        except OSError:
            return []

    def notify_without(self, cfg, observed):
        """ostserver as every other part starts it, WATCHDOG_USEC set and no NOTIFY_SOCKET, under strace: what it
        and its children send, and its log."""
        self.fresh_run("notify-without")
        self.teardown()
        trace = os.path.join(self.run_dir, "sent.txt")
        env = self.env
        self.env = {k: v for k, v in dict(env, WATCHDOG_USEC=str(cfg["watchdog_usec"])).items() if k != "NOTIFY_SOCKET"}
        self.passes = ["notify-without"]
        try:
            self.start_ostserver("probe-none", "notify-without", prefix=(
                "strace", "-f", "-qq", "-s", "64", "-e", "trace=sendto,sendmsg,write", "-o", trace))
        finally:
            self.env = env
        limit = cfg["within_s"]
        ost = self.timed("notify", "a client's dump (without NOTIFY_SOCKET)", limit, lambda: self.connect_kept(limit))
        if ost is None:
            raise RuntimeError(f"ostserver did not answer within {limit} s")
        ost.pump(4 * cfg["watchdog_usec"] / 1e6)
        ost.close()
        with open(trace, errors="replace") as f:
            sent = [line.strip() for line in f if "READY=1" in line or "WATCHDOG=1" in line]
        logged = [line for line in self.run_log() if "NOTIFY_SOCKET" in line or "systemd:" in line]
        say(f"notify: without NOTIFY_SOCKET, over {4 * cfg['watchdog_usec'] / 1e6:.0f} s after its dump: "
            f"{len(sent)} write(s) of READY=1 or WATCHDOG=1 {sent[:3]}, {len(logged)} line(s) about systemd {logged[:3]}")
        observed["without"] = {"sent": len(sent), "logged": len(logged)}

    # -- 19. the measures (not expectations: numbers to decide on) --------------------------------

    def measures(self, which, m6_configurations=M6_CONFIGURATIONS, m8_configurations=M8_CONFIGURATIONS):
        """The measures M1 to M9 (README.md, "The measures"); `which` is a set of 1..9, M6 on
        `m6_configurations` only, M8 on `m8_configurations`. Never compared with expectations: what
        they give is printed, and kept in the observed JSON."""
        out = self.observed.setdefault("measures", {})
        for n, fn in ((1, self.m1), (2, self.m2), (3, self.m3), (4, self.m4), (5, lambda: {"traffic": self.m5(), "planetarium": self.m5_planetarium()}),
                      (6, lambda: self.m6(m6_configurations)), (7, self.m7),
                      (8, lambda: self.m8(m8_configurations)), (9, self.m9)):
            if n not in which:
                continue
            try:
                out[f"M{n}"] = fn()
            except Exception as e:  # a measure that breaks is said, the others still run
                out[f"M{n}"] = {"error": repr(e)}
                say(f"M{n}: {e!r}")
                self.show_logs(20)
            self.teardown()

    @staticmethod
    def memory_kb(pid):
        """PSS and RSS of `pid`, in kB (smaps_rollup; RSS alone from status when PSS is unreadable)."""
        got = {}
        try:
            with open(f"/proc/{pid}/smaps_rollup") as f:
                for line in f:
                    key, _, rest = line.partition(":")
                    if key in ("Rss", "Pss", "Pss_Anon", "Pss_File", "Private_Dirty", "Shared_Clean"):
                        got[key] = int(rest.split()[0])
        except OSError:
            pass
        if "Rss" not in got:
            try:
                with open(f"/proc/{pid}/status") as f:
                    for line in f:
                        if line.startswith("VmRSS:"):
                            got["Rss"] = int(line.split()[1])
            except OSError:
                pass
        return got

    @staticmethod
    def cpu_ticks(pid):
        try:
            with open(f"/proc/{pid}/stat") as f:
                fields = f.read().rsplit(")", 1)[1].split()
            return int(fields[11]) + int(fields[12])  # utime + stime
        except (OSError, IndexError, ValueError):
            return None

    @staticmethod
    def start_ticks(pid):
        try:
            with open(f"/proc/{pid}/stat") as f:
                return int(f.read().rsplit(")", 1)[1].split()[19])  # starttime
        except (OSError, IndexError, ValueError):
            return None

    def m1(self):
        """M1, memory and start per process: OST on `bench` from its launch: the delay until the
        protocol answers a full dump, until each worker exists (its process' start time), until each
        module is in the dump, until the nominal state; then, 10 s later, PSS and RSS of each."""
        say("== M1: the memory and the start of each process")
        tick = os.sysconf("SC_CLK_TCK")
        self.fresh_run("m1")
        self.teardown()
        t0 = time.monotonic()
        self.start_ostserver("bench", "m1")
        ost_start = self.start_ticks(self.ost.pid)
        ost, protocol = None, None
        while time.monotonic() - t0 < 60 and ost is None:
            try:
                ost = ost_client.Ost(port=OST_PORT, timeout=0.5, log=say)
                if ost.dump(2.0) is None:
                    ost.close()
                    ost = None
            except (OSError, ConnectionError):
                ost = None
                time.sleep(0.05)
        if ost is None:
            raise RuntimeError("the protocol never answered")
        protocol = round(time.monotonic() - t0, 2)
        in_dump = {}
        want = {"Navigator", "Inspector"}
        while time.monotonic() - t0 < 60 and set(in_dump) != want:
            for m in (ost.dump(2.0) or []):
                if m in want and m not in in_dump:
                    in_dump[m] = round(time.monotonic() - t0, 2)
            time.sleep(0.1)
        ready = self.wait_ready(ost)
        nominal = round(time.monotonic() - t0, 2)
        ost.close()
        alive = processes()
        spawned = {n: round((self.start_ticks(p[0]) - ost_start) / tick, 2)
                   for n, p in alive.items() if n.startswith("worker:") and len(p) == 1}
        time.sleep(10)
        memory = {n: self.memory_kb(p[0]) for n, p in sorted(processes().items()) if len(p) == 1}
        result = {"memory_kb": memory, "pss_readable": all("Pss" in m for m in memory.values()),
                  "from_launch_s": {"protocol_answers": protocol, "worker_process_started": spawned,
                                    "module_in_dump": in_dump, "nominal_state": nominal if ready else None},
                  "cpus": os.cpu_count()}
        say(f"M1: from the launch: the protocol answers at {protocol} s; the workers' processes start at "
            f"{spawned} s; each module in the dump at {in_dump} s; the nominal state at {nominal} s ({ready})")
        for n, m in memory.items():
            say(f"M1: {n}: PSS {m.get('Pss')} kB (anon {m.get('Pss_Anon')}, file {m.get('Pss_File')}), RSS {m.get('Rss')} kB")
        return result

    def m2(self):
        """M2, a DU with a frozen worker: the latency of a client's DU on `bench`, nominal; with the
        inspector's worker stopped (SIGSTOP); then from its SIGCONT on. While it is stopped, its
        exposure is set to a new value: each dump after the SIGCONT says whether it carries that value
        or an older one - a late answer taken for the next DU (O-039)."""
        say("== M2: the DU with a frozen worker")
        self.fresh_run("m2")
        self.teardown()
        ost = self.start_bench("m2")
        time.sleep(self.expect["settle_before_kill_s"])
        value = 3.25

        def du():
            t = time.monotonic()
            mods = ost.dump(15.0)
            took = round(time.monotonic() - t, 3)
            exposure = None
            if mods and "Inspector" in mods:
                try:
                    e = ost.last_dump["m"]["Inspector"]["p"]["parms"]["e"]["exposure"]
                    exposure = e.get("value") if isinstance(e, dict) else e
                except (KeyError, TypeError):
                    pass
            return {"s": took, "modules": mods, "inspector_exposure": exposure}

        nominal = []
        for _ in range(10):
            nominal.append(du())
            time.sleep(0.2)
        pid = processes()["worker:Inspector"][0]
        os.kill(pid, signal.SIGSTOP)
        stopped = []
        for _ in range(5):
            stopped.append(du())
        ost.set_value("Inspector", "parms", "exposure", value)
        os.kill(pid, signal.SIGCONT)
        resumed = []
        for i in range(8):
            resumed.append(du())
            if i >= 1:
                time.sleep(0.5)
        ost.close()
        for i, d in enumerate(resumed):
            d["stale"] = d["inspector_exposure"] is not None and d["inspector_exposure"] != value and \
                resumed[-1]["inspector_exposure"] == value
        med = lambda xs: sorted(x["s"] for x in xs)[len(xs) // 2]  # noqa: E731
        result = {"nominal": nominal, "stopped": stopped, "resumed": resumed, "set_while_stopped": value,
                  "median_s": {"nominal": med(nominal), "stopped": med(stopped), "resumed": med(resumed)}}
        say(f"M2: DU median {result['median_s']} s (nominal, inspector's worker stopped, after SIGCONT)")
        for name, xs in (("stopped", stopped), ("resumed", resumed)):
            for d in xs:
                say(f"M2: {name}: {d['s']} s, modules {d['modules']}, inspector's exposure {d['inspector_exposure']}"
                    + (" (stale)" if d.get("stale") else ""))
        return result

    def goto_and_shot(self, ost, navigator="Navigator", inspector="Inspector"):
        """The window of M3 (and of the part `relay`): a goto of the navigator, then the inspector's
        shot; the wall times (epoch) of each phase."""
        marks = {}
        t = time.time()
        ost.goto(navigator, 60)
        ost.wait_idle(navigator, "gototarget", 60)
        marks["goto"] = (t, time.time())
        t = time.time()
        ost.shoot(inspector, 60)
        ost.wait_idle(inspector, "shoot", 30)
        marks["shot"] = (t, time.time())
        return marks

    STRACE = re.compile(r"^(\d+\.\d+) (write|writev|sendmsg|sendto)\((\d+)<UNIX-STREAM:\[(\d+)->(\d+)[^\]]*\]>, (.*)\) = (\d+)$")

    def m3(self):
        """M3, the cost of the broadcast: on `bench`, a goto then the inspector's shot. First run:
        ostserver's CPU time (and each worker's) over each phase. Second run, ostserver under strace
        (its writes only, not its children's): the messages (newline-ended JSON) and bytes it writes
        to each worker's socket, per phase and per second."""
        say("== M3: the cost of the broadcast between modules")
        tick = os.sysconf("SC_CLK_TCK")
        self.fresh_run("m3")
        self.teardown()
        ost = self.start_bench("m3-cpu")
        time.sleep(self.expect["settle_before_kill_s"])
        pids = {n: p[0] for n, p in processes().items() if len(p) == 1 and (n == "ostserver" or n.startswith("worker:"))}
        cpu = {}
        before = {n: self.cpu_ticks(p) for n, p in pids.items()}
        t = time.time()
        marks = self.goto_and_shot(ost)
        ost.close()
        wall = time.time() - t
        cpu = {n: {"cpu_s": round((self.cpu_ticks(p) - before[n]) / tick, 2),
                   "share_of_a_core": round((self.cpu_ticks(p) - before[n]) / tick / wall, 3)} for n, p in pids.items()}
        say(f"M3: over the goto and the shot ({wall:.1f} s): CPU {cpu}")
        self.teardown()
        result = {"cpu": cpu, "window_s": round(wall, 1), "phases_s": {k: round(b - a, 1) for k, (a, b) in marks.items()}}
        if shutil.which("strace") is None:
            result["relayed"] = "strace absent: not measured"
            return result
        trace = os.path.join(self.run_dir, "strace.txt")
        self.start_ostserver("bench", "m3-strace", prefix=("strace", "-qq", "-ttt", "-yy", "-s", "1048576", "-e",
                                                           "trace=write,writev,sendmsg,sendto", "-e", "signal=none",
                                                           "-o", trace))
        ost = self.connect(90)
        if ost is None or not self.wait_ready(ost, 120):
            raise RuntimeError("OST under strace did not reach its nominal state")
        time.sleep(self.expect["settle_before_kill_s"])
        marks = self.goto_and_shot(ost)
        ost.close()
        holders = {}
        for n, p in processes().items():
            if n.startswith("worker:") and len(p) == 1:
                for inode in socket_inodes(p[0]):
                    holders[inode] = n
        self.teardown()
        time.sleep(1)
        relayed = {}
        with open(trace, errors="replace") as f:
            for line in f:
                m = self.STRACE.match(line.rstrip("\n"))
                if not m or m.group(5) not in holders:
                    continue
                at, data, size = float(m.group(1)), m.group(6), int(m.group(7))
                phase = next((k for k, (a, b) in marks.items() if a <= at <= b), None)
                if phase is None:
                    continue
                row = relayed.setdefault(holders[m.group(5)], {}).setdefault(
                    phase, {"messages": 0, "bytes": 0, "writes": 0, "other_module_events": 0})
                row["writes"] += 1
                row["bytes"] += size
                row["messages"] += len(re.findall(r"(?<!\\)\\n", data))
                # of which the other modules' events relayed (Controller::otherModuleEvent)
                row["other_module_events"] += data.count("otherModuleEvent")
        for worker, phases in relayed.items():
            for phase, row in phases.items():
                seconds = marks[phase][1] - marks[phase][0]
                row["seconds"] = round(seconds, 1)
                row["messages_per_s"] = round(row["messages"] / seconds, 1)
                row["bytes_per_s"] = round(row["bytes"] / seconds)
                say(f"M3: ostserver to {worker} during the {phase} ({seconds:.1f} s): {row['messages']} messages "
                    f"({row['other_module_events']} other modules' events), {row['bytes']} bytes, {row['writes']} "
                    f"writes; {row['messages_per_s']} messages/s, {row['bytes_per_s']} bytes/s")
        result["relayed"] = relayed
        return result

    def m4(self):
        """M4, SQLite under concurrent access: on `bench`, rounds of a profile saved by each module
        (PS, each in its worker) and a configuration saved (CS, in ostserver), sent together, each
        round 0.3 s after the last; then the errors of the database in the logs, and what was
        written."""
        say("== M4: SQLite under concurrent access")
        rounds = 30
        self.fresh_run("m4")
        self.teardown()
        ost = self.start_bench("m4")
        time.sleep(self.expect["settle_before_kill_s"])
        t = time.monotonic()
        for r in range(rounds):
            ost.send({"PS": {"m": {"Navigator": {"profile": f"m4-{r}"}}}})
            ost.send({"PS": {"m": {"Inspector": {"profile": f"m4-{r}"}}}})
            ost.send({"CS": {"name": f"m4-{r}"}})
            ost.pump(0.3)
        ost.pump(5.0)
        took = round(time.monotonic() - t, 1)
        ost.close()
        self.teardown()
        pattern = re.compile(r"database is locked|SQLITE_BUSY|locked", re.I)
        db_errors = re.compile(r"(Db|DB|db)\w*.*ERROR|ERROR.*(sql|SQL|database)")
        locked, errors = [], []
        for name in sorted(os.listdir(self.run_dir)):
            if name.startswith("ostserver-") and (name.endswith(".log") or name.endswith(".out")):
                with open(os.path.join(self.run_dir, name), errors="replace") as f:
                    for line in f:
                        if pattern.search(line):
                            locked.append(line.strip()[:300])
                        elif db_errors.search(line):
                            errors.append(line.strip()[:300])
        db = sqlite3.connect(os.path.join(self.run_dir, "ost.db"))
        profiles = dict(db.execute("SELECT MODULETYPE, COUNT(*) FROM PROFILES WHERE PROFILENAME LIKE 'm4-%' "
                                   "GROUP BY MODULETYPE").fetchall())
        confs = db.execute("SELECT COUNT(DISTINCT CONFIGNAME) FROM CONFIGURATIONS WHERE CONFIGNAME LIKE 'm4-%'").fetchone()[0]
        db.close()
        result = {"rounds": rounds, "seconds": took, "locked_lines": len(locked), "locked_first": locked[:5],
                  "db_error_lines": len(errors), "db_errors_first": errors[:5],
                  "profiles_written": profiles, "configurations_written": confs}
        say(f"M4: {rounds} rounds of PS Navigator, PS Inspector and CS in {took} s: {len(locked)} line(s) of a "
            f"locked database, {len(errors)} other line(s) of a database error; written: profiles {profiles}, "
            f"configurations {confs}")
        for line in (locked + errors)[:10]:
            say(f"    {line}")
        return result

    def m5(self):
        """M5, the INDI traffic out of images: OST on `traffic`, each INDI client of OST's (the
        navigator, the inspector, ostserver's GlobalDatastore) through a relay of the bench that
        counts, per device, the messages and bytes indiserver sends it (setBLOBVector apart) and the
        properties defined; three windows: the start (until the nominal state, 5 s more), 30 s idle,
        a goto of the navigator."""
        say("== M5: the INDI traffic each process receives, out of images")
        ports = self.expect["blobs"]["ports"]
        self.fresh_run("m5")
        self.teardown()
        db = sqlite3.connect(os.path.join(self.run_dir, "ost.db"))
        row = db.execute("SELECT ALLVALUES FROM PROFILES WHERE MODULETYPE='GlobalDatastore' AND "
                         "PROFILENAME='default'").fetchone()
        values = json.loads(row[0])
        values["p"]["server"]["e"]["port"]["value"] = ports["GlobalDatastore"]
        values["p"]["server"]["e"]["host"]["value"] = "127.0.0.1"
        db.execute("UPDATE PROFILES SET ALLVALUES=? WHERE MODULETYPE='GlobalDatastore' AND PROFILENAME='default'",
                   (json.dumps(values, separators=(",", ":")),))
        devices = {}
        for m in ("Navigator", "Inspector"):
            v = json.loads(db.execute("SELECT ALLVALUES FROM PROFILES WHERE MODULETYPE=? AND PROFILENAME='blobs'",
                                      (m,)).fetchone()[0])
            devices[m] = sorted({e.get("value") for k, e in v["p"]["devices"]["e"].items()
                                 if isinstance(e, dict) and e.get("value") and k != "equipments"})
        db.commit()
        db.close()
        relays = {m: TrafficProxy(ports[m]) for m in ("GlobalDatastore", "Navigator", "Inspector")}
        windows = {}
        t0 = time.monotonic()
        self.start_ostserver("traffic", "m5")
        ost = self.connect(60)
        if ost is None:
            raise RuntimeError("OST on `traffic` does not answer")
        want = {"Navigator", "Inspector"}
        self.wait_dump(ost, lambda: want <= set(ost.modules or []), 30)
        self.wait_dump(ost, lambda: device_connected(MOUNT) and device_connected(CAMERA)
                       and ost.mount_position("Navigator") is not None, 90)
        ost.pump(5.0)
        windows["start"] = (round(time.monotonic() - t0, 1), {m: r.snapshot() for m, r in relays.items()})
        t = time.monotonic()
        ost.pump(30.0)
        windows["idle"] = (round(time.monotonic() - t, 1), {m: r.snapshot() for m, r in relays.items()})
        t = time.monotonic()
        ost.goto("Navigator", 60)
        windows["goto"] = (round(time.monotonic() - t, 1), {m: r.snapshot() for m, r in relays.items()})
        ost.close()
        self.teardown()
        result = {"profile_devices": devices, "windows": {}}
        last = {m: TrafficProxy.empty() for m in relays}
        for name, (seconds, snap) in windows.items():
            out = result["windows"].setdefault(name, {"seconds": seconds})
            for m, s in snap.items():
                d = TrafficProxy.diff(s, last[m])
                mine = set(devices.get(m, [])) if m in devices else None
                other_bytes = sum(v["bytes"] for dev, v in d["by_device"].items() if mine is not None and dev not in mine)
                total = sum(v["bytes"] for v in d["by_device"].values())
                d["share_from_devices_out_of_profile"] = round(other_bytes / total, 3) if total and mine is not None else None
                d["bytes_per_s"] = round(total / seconds) if seconds else None
                out[m] = d
                say(f"M5: {name} ({seconds} s), {m}: {d['messages']} messages, {total} bytes "
                    f"({d['bytes_per_s']} bytes/s), {d['properties_defined']} properties defined, images "
                    f"{d['blobs']} ({d['blob_bytes']} bytes); by device {d['by_device']}; out of its profile "
                    f"({sorted(mine) if mine is not None else 'every device'}): {d['share_from_devices_out_of_profile']}")
            last = snap
        return result

    def choose_in_datastore(self, run_dir):
        """The lot L14's choice, written in the run's copy of OST's database: the simulated mount and a
        location in the GlobalDatastore's profile, what a client's SV would have left there."""
        db = sqlite3.connect(os.path.join(run_dir, "ost.db"))
        row = db.execute("SELECT ALLVALUES FROM PROFILES WHERE MODULETYPE='GlobalDatastore' AND "
                         "PROFILENAME='default'").fetchone()
        values = json.loads(row[0])
        name, lat, lon, alt = PLANETARIUM_LOCATION
        values["p"]["devices"]["e"]["mount"] = {"value": MOUNT}
        values["p"]["location"] = {"e": {"location": {"value": name}, "lat": {"value": lat},
                                         "lon": {"value": lon}, "alt": {"value": alt}}}
        db.execute("UPDATE PROFILES SET ALLVALUES=? WHERE MODULETYPE='GlobalDatastore' AND PROFILENAME='default'",
                   (json.dumps(values, separators=(",", ":")),))
        db.commit()
        db.close()

    def datastore_prop(self, ost, prop):
        """The GlobalDatastore's property in a fresh dump, None when it is not there."""
        if ost is None or ost.dump(10.0) is None:
            return None
        body = ost.last_dump.get("m", {}).get("GlobalDatastore") if isinstance(ost.last_dump, dict) else None
        props = body.get("p") if isinstance(body, dict) else None
        return props.get(prop) if isinstance(props, dict) else None

    def datastore_values(self, ost, prop):
        """The values of the GlobalDatastore's property in a fresh dump, None when it is not there."""
        p = self.datastore_prop(ost, prop)
        if p is None:
            return None
        return {k: (v.get("value") if isinstance(v, dict) else v) for k, v in (p.get("e") or {}).items()}

    def wait_datastore(self, ost, prop, seconds, until=lambda values: values is not None):
        deadline = time.monotonic() + seconds
        values = None
        while time.monotonic() < deadline:
            values = self.datastore_values(ost, prop)
            if until(values):
                return values
            ost.pump(1.0)
        return values

    @staticmethod
    def simulator_goto(ra_hours, dec_deg):
        """A goto of the mount, sent to INDI itself, as no module of OST's would here."""
        spec = f"{MOUNT}.EQUATORIAL_EOD_COORD.RA;DEC={ra_hours};{dec_deg}"
        return subprocess.run(["indi_setprop", spec], capture_output=True, text=True, timeout=10).returncode

    def position(self):
        """The lot L14: with no module loaded, the mount chosen in the GlobalDatastore, the location, the GPS time:
        published, remembered across a restart of ostserver, and contained when the mount or indiserver falls. The
        criteria 1 to 7 of its README."""
        cfg = self.expect["position"]
        say("== the position, a service of the GlobalDatastore, with no module loaded")
        self.fresh_run("position")
        self.teardown()
        self.start_ostserver("m6-core", "position")
        ost = self.connect(60)
        if ost is None:
            self.show_log("position")
            raise RuntimeError("ostserver on m6-core did not answer")
        observed = {}
        # No driver at all: nothing is pretended.
        observed["no_driver_no_position"] = self.datastore_prop(ost, "mountposition") is None
        observed["no_driver_no_time"] = self.datastore_prop(ost, "gpstime") is None
        # The GPS is chosen by OST's seeded profile; the mount is not: its driver up, still no position. The drivers
        # come after the GlobalDatastore has connected to indiserver (2 s after the start): the device chosen is
        # connected as it appears (L14.2), which no module does here.
        ost.pump(4.0)
        ost.send({"YK": {"name": "m6-core"}})
        self.wait_dump(ost, lambda: device_connected("GPS Simulator"), 40)
        gps = self.wait_datastore(ost, "gpstime", 30)
        observed["gps_time_published"] = gps is not None
        try:
            now = time.gmtime()
            date, moment = gps["date"], gps["time"]
            published = calendar.timegm((date["year"], date["month"], date["day"], moment["hh"], moment["mm"], moment["ss"]))
            observed["gps_time_within_90s"] = abs(published - calendar.timegm(now)) < 90
            observed["gps_offset_is_a_number"] = isinstance(gps["offset"], (int, float))
        except (KeyError, TypeError) as e:
            say(f"the GPS time as published: {gps!r}: {e!r}")
            observed["gps_time_within_90s"] = False
            observed["gps_offset_is_a_number"] = False
        ost.pump(5.0)
        observed["no_mount_chosen_no_position"] = self.datastore_prop(ost, "mountposition") is None
        observed["alive_no_mount"] = self.ost.poll() is None
        # A GPS that does not answer asked for its location: guarded (L14.1), no fall.
        ost.set_value("GlobalDatastore", "devices", "gps", "No such GPS")
        ost.pump(2.0)
        ost.send({"I3": {"m": {"GlobalDatastore": {"p": {"locations": {}}}}}})
        ost.pump(3.0)
        observed["gps_location_of_an_absent_gps_alive"] = self.ost.poll() is None
        if self.ost.poll() is not None:
            self.show_log("position")
            raise RuntimeError("ostserver fell on a GPS location asked for an absent device")
        ost.set_value("GlobalDatastore", "devices", "gps", "GPS Simulator")
        ost.pump(2.0)
        # The mount chosen: its position, in the dump and as events, the RA of date in hours.
        ost.set_value("GlobalDatastore", "devices", "mount", MOUNT)
        position = self.wait_datastore(ost, "mountposition", 20)
        observed["position_published"] = position is not None
        if position is None:
            self.show_log("position")
            raise RuntimeError("no mountposition after the mount was chosen")
        ra0, dec0 = position["RA"], position["DEC"]
        target_ra, target_dec = round((ra0 + 2.0) % 24.0, 3), round(max(min(dec0 - 20.0, 80.0), -80.0), 3)
        mark = len(ost.prop_events)
        code = self.simulator_goto(target_ra, target_dec)
        arrived = self.wait_datastore(ost, "mountposition", 90, lambda v: v is not None and
                                      ost_client.separation(v["RA"], v["DEC"], target_ra, target_dec) < 1.0)
        observed["goto_followed_in_dump"] = (code == 0 and arrived is not None and
                                              ost_client.separation(arrived["RA"], arrived["DEC"], target_ra, target_dec) < 1.0)
        said = indi_getprop(f"{MOUNT}.EQUATORIAL_EOD_COORD.RA").get(f"{MOUNT}.EQUATORIAL_EOD_COORD.RA")
        observed["position_matches_indi"] = (said is not None and arrived is not None
                                             and abs(float(said) - arrived["RA"]) < 0.05)
        events = [e for e in ost.prop_events[mark:] if e == ("ea", "GlobalDatastore", "mountposition")]
        observed["goto_followed_in_events"] = len(events) >= 3
        say(f"position {arrived} ; INDI says RA {said}; {len(events)} events of mountposition during the slew")
        # A location chosen by its name, through the protocol: a row added to the grid, then chosen.
        name, lat, lon, alt = cfg["location"]
        ost.send({"GC": {"m": {"GlobalDatastore": {"p": {"locations": {"e": {"name": name, "lat": lat, "lon": lon, "alt": alt}}}}}}})
        ost.pump(2.0)
        ost.set_value("GlobalDatastore", "location", "location", name)
        located = self.wait_datastore(ost, "location", 15, lambda v: v is not None and v.get("location") == name)
        observed["location_published"] = (located is not None and located.get("location") == name and
                                          [round(located.get(k, 0.0), 3) for k in ("lat", "lon", "alt")] == [lat, lon, alt])
        say(f"the location chosen: {located}")
        # The mount disconnected, its driver alive, what becomes of the position: withdrawn, back with the connection.
        spec = f"{MOUNT}.CONNECTION.DISCONNECT=On"
        subprocess.run(["indi_setprop", spec], capture_output=True, text=True, timeout=10)
        gone = self.wait_datastore(ost, "mountposition", 20, lambda v: v is None)
        observed["disconnected_position_withdrawn"] = gone is None
        subprocess.run(["indi_setprop", f"{MOUNT}.CONNECTION.CONNECT=On"], capture_output=True, text=True, timeout=10)
        back = self.wait_datastore(ost, "mountposition", 30)
        observed["reconnected_position_back"] = back is not None
        # The mount's driver falls and the bench starts it again through indiserver's FIFO, as indiserver did before
        # 4bc7849c (restart_driver()): a new process, the mount connected again with no gesture of OST's client, and a
        # position that follows the mount afterwards (a goto to a new target): the property itself may stay in place
        # through the restart, so nothing but a value that moves with it proves the return.
        killed = processes().get(MOUNT_DRIVER, [])
        for pid_mount in killed:
            os.kill(pid_mount, signal.SIGKILL)
        if killed:
            self.restart_driver(MOUNT_DRIVER, killed)
        deadline = time.monotonic() + 30
        restarted = []
        while time.monotonic() < deadline and not restarted:
            ost.pump(1.0)
            restarted = [p for p in processes().get(MOUNT_DRIVER, []) if p not in killed]
        observed["driver_restarted_new_pid"] = bool(killed) and len(restarted) == 1
        reconnected = self.wait_dump(ost, lambda: device_connected(MOUNT), 30)
        observed["driver_reconnected_without_gesture"] = reconnected
        followed = None
        if reconnected:
            target_ra, target_dec = 7.5, 55.0
            if self.simulator_goto(target_ra, target_dec) == 0:
                followed = self.wait_datastore(ost, "mountposition", 90, lambda v: v is not None and
                                               ost_client.separation(v["RA"], v["DEC"], target_ra, target_dec) < 1.0)
            followed = followed is not None and ost_client.separation(followed["RA"], followed["DEC"], target_ra, target_dec) < 1.0
        observed["driver_back_goto_followed"] = bool(followed)
        # Alive once the driver is back, by a client's answer as well as by the process.
        observed["driver_back_ostserver_alive"] = self.ost.poll() is None and self.datastore_prop(ost, "location") is not None
        # indiserver falls: ostserver lives, the connection comes back with indiserver.
        for pid_indi in processes().get("indiserver", []):
            os.kill(pid_indi, signal.SIGKILL)
        gone = self.wait_datastore(ost, "mountposition", 20, lambda v: v is None)
        observed["indiserver_killed_position_withdrawn"] = gone is None
        observed["indiserver_killed_ostserver_alive"] = self.ost.poll() is None
        ost.send({"YA": {}})
        ost.pump(2.0)
        ost.send({"YK": {"name": "m6-core"}})
        back = self.wait_datastore(ost, "mountposition", 60)
        observed["indiserver_back_position_back"] = back is not None
        # Survives ostserver's restart, INDI left running: nothing asked again.
        pid = self.ost.pid
        os.kill(pid, signal.SIGKILL)
        self.ost.wait()
        ost.close()
        self.start_ostserver("m6-core", "position-restart")
        ost = self.connect(60)
        if ost is None:
            self.show_log("position-restart")
            raise RuntimeError("ostserver did not come back after its restart")
        again = self.wait_datastore(ost, "mountposition", 30)
        observed["position_after_restart"] = again is not None
        place = self.wait_datastore(ost, "location", 10, lambda v: v is not None and v.get("location") == name)
        observed["location_after_restart"] = (place is not None and place.get("location") == name
                                              and [round(place.get(k, 0.0), 3) for k in ("lat", "lon", "alt")] == [lat, lon, alt])
        observed["gps_after_restart"] = self.wait_datastore(ost, "gpstime", 30) is not None
        say(f"after ostserver's restart: position {again}, location {place}")
        ost.close()
        self.teardown()
        self.observed["position"] = observed
        for key, expected in cfg["expected"].items():
            if observed.get(key) != expected:
                self.failures.append(f"position.{key}: {observed.get(key)!r} (expected {expected!r})")
        say(f"the position: {observed}")
        self.show_logs(6)

    def m5_planetarium(self):
        """M5's windows for the sky without a navigator: no module loaded, the GlobalDatastore's INDI connection
        alone through a relay, the mount and a location chosen (choose_in_datastore), `planetarium`."""
        say("== M5: the INDI traffic of the GlobalDatastore, the sky without a navigator")
        ports = self.expect["blobs"]["ports"]
        self.fresh_run("m5-planetarium")
        self.teardown()
        db = sqlite3.connect(os.path.join(self.run_dir, "ost.db"))
        values = json.loads(db.execute("SELECT ALLVALUES FROM PROFILES WHERE MODULETYPE='GlobalDatastore' AND "
                                       "PROFILENAME='default'").fetchone()[0])
        # A port of its own: the relays of the part M5 just before still listen on the others.
        port = ports["GlobalDatastore"] + 1000
        values["p"]["server"]["e"]["port"]["value"] = port
        values["p"]["server"]["e"]["host"]["value"] = "127.0.0.1"
        db.execute("UPDATE PROFILES SET ALLVALUES=? WHERE MODULETYPE='GlobalDatastore' AND PROFILENAME='default'",
                   (json.dumps(values, separators=(",", ":")),))
        db.commit()
        db.close()
        self.choose_in_datastore(self.run_dir)
        relay = TrafficProxy(port)
        windows = {}
        t0 = time.monotonic()
        self.start_ostserver("m6-core", "m5-planetarium")
        ost = self.connect(60)
        if ost is None:
            raise RuntimeError("OST on m6-core does not answer")
        ost.send({"YK": {"name": "m6-core"}})
        self.wait_datastore(ost, "mountposition", 60)
        ost.pump(5.0)
        windows["start"] = (round(time.monotonic() - t0, 1), relay.snapshot())
        t = time.monotonic()
        ost.pump(30.0)
        windows["idle"] = (round(time.monotonic() - t, 1), relay.snapshot())
        t = time.monotonic()
        self.simulator_goto(3.0, 45.0)
        ost.pump(20.0)
        windows["goto"] = (round(time.monotonic() - t, 1), relay.snapshot())
        ost.close()
        self.teardown()
        result = {"windows": {}}
        last = TrafficProxy.empty()
        for name, (seconds, snap) in windows.items():
            d = TrafficProxy.diff(snap, last)
            total = sum(v["bytes"] for v in d["by_device"].values())
            d["bytes_per_s"] = round(total / seconds) if seconds else None
            result["windows"][name] = dict(d, seconds=seconds)
            say(f"M5: planetarium, {name} ({seconds} s), GlobalDatastore: {d['messages']} messages, {total} bytes "
                f"({d['bytes_per_s']} bytes/s), {d['properties_defined']} properties defined; by device {d['by_device']}")
            last = snap
        return result

    # -- M6: the footprint per configuration ---------------------------------------------------

    @staticmethod
    def threads(pid):
        try:
            with open(f"/proc/{pid}/status") as f:
                for line in f:
                    if line.startswith("Threads:"):
                        return int(line.split()[1])
        except (OSError, ValueError):
            pass
        return None

    @staticmethod
    def libraries(pid):
        """The shared libraries `pid` has mapped (/proc/<pid>/maps), each by its real path, with its
        size on disk: {path: bytes}."""
        found = {}
        try:
            with open(f"/proc/{pid}/maps") as f:
                rows = f.read().splitlines()
        except OSError:
            return found
        for row in rows:
            fields = row.split(None, 5)
            if len(fields) < 6 or not fields[5].startswith("/") or fields[5].endswith(" (deleted)"):
                continue
            path = os.path.realpath(fields[5])
            if path in found or not SHARED_LIBRARY.search(os.path.basename(path)):
                continue
            try:
                found[path] = os.path.getsize(path)
            except OSError:
                found[path] = None
        return found

    def disk(self):
        """The weight on disk of what the build gives: ostserver, each libost*.so, StellarSolver."""
        def size(path):
            try:
                return os.path.getsize(path)
            except OSError:
                return None
        own = {"ostserver": size(os.path.join(self.build, "ostserver")),
               WORKER_HOST: size(os.path.join(self.build, WORKER_HOST))}
        for name in sorted(os.listdir(self.build)):
            if name.startswith("libost") and name.endswith(".so"):
                own[name] = size(os.path.join(self.build, name))
        solver_dir = os.path.join(self.build, "libs", "stellarsolver")
        for name in sorted(os.listdir(solver_dir)) if os.path.isdir(solver_dir) else ():
            path = os.path.join(solver_dir, name)
            if name.startswith("libstellarsolver") and ".so" in name and not os.path.islink(path):
                own[name] = size(path)
        return own

    def own_library(self, path):
        """A library of the build (OST's own, StellarSolver), not a third party's."""
        return path.startswith(self.build + os.sep)

    def missing_why(self, labels):
        """The lines of the run's logs that say what became of `labels`' modules: their errors, a
        crash, a library not found."""
        words = ("crash", "rror", "abort", "not found", "annot", "ould not", "failed", "No such", "Abort")
        lines = []
        for name in sorted(os.listdir(self.run_dir)):
            if not name.startswith("ostserver-") or not (name.endswith(".log") or name.endswith(".out")):
                continue
            with open(os.path.join(self.run_dir, name), errors="replace") as f:
                for line in f:
                    if any(w in line for w in words) and (
                            any(label in line for label in labels) or name.endswith(".out")):
                        lines.append(line.strip()[:300])
        return lines[:12]

    def counted_host(self, name, modules=()):
        """A directory for start_ostserver()'s `bindir`, whose worker's host is a script of the bench: it
        writes the module's name in the file `launches` (each process started for a module, whatever becomes
        of it, even one that dies at once), waits while a file `hold-<module>` exists (a worker that does not
        register yet), exits at once if a file `fall-<module>` exists (a worker that falls before it
        registers), then becomes the real host (argv[0] kept, processes() reads it), with the variables
        of a file `env-<module>` if there is one (`NAME=value` lines: the test hooks of the lot L5,
        for that module's workers only). If a file `holdexit-<module>` exists at its start, it runs the host as a child instead and, the worker ended
        (`exited-<module>` written), stays alive until that file is gone: the controller sees the worker's
        answer and its end of connection, but not yet the end of its process. The probe of a library (the
        lot L5, L5.4) is counted and set the same, under the library's name (`libostmonitor`). `modules`,
        the libraries installed beside ostserver (bare_bin()). Returns (directory, the count of a module's
        processes so far)."""
        bindir = self.bare_bin(name, modules)
        host = os.path.join(bindir, WORKER_HOST)
        os.rename(host, host + ".real")
        launches = os.path.join(bindir, "launches")
        with open(host, "w") as f:
            f.write(f"""#!/bin/bash
for arg in "$@"; do
    case "$arg" in
        {WORKER_ARG}*) name="${{arg#{WORKER_ARG}}}" ;;
        {PROBE_ARG}*) name="$(basename "${{arg#{PROBE_ARG}}}" .so)" ;;
    esac
done
echo "$name" >> "{launches}"
while [ -e "{bindir}/hold-$name" ]; do sleep 0.1; done
[ -e "{bindir}/fall-$name" ] && exit 1
if [ -f "{bindir}/env-$name" ]; then set -a; . "{bindir}/env-$name"; set +a; fi
if [ -e "{bindir}/holdexit-$name" ]; then
    trap 'true' TERM  # the proxy's terminate() after 2 s must not end the host before its worker has ended
    ( exec -a "{host}" "{host}.real" "$@" )
    status=$?
    : > "{bindir}/exited-$name"
    while [ -e "{bindir}/holdexit-$name" ]; do sleep 0.02; done
    exit $status
fi
exec -a "{host}" "{host}.real" "$@"
""")
        os.chmod(host, 0o755)

        def count(module):
            try:
                with open(launches) as f:
                    return sum(line.strip() == module for line in f)
            except FileNotFoundError:
                return 0
        return bindir, count

    def bare_bin(self, name, modules=(), host=True, extra=None):
        """A directory `<work>/<name>` holding ostserver's binary, its workers' host unless `host` is
        false (the part `workerhost`), the solver's process beside the host (ostsolverhost, which IndiModule
        starts from its executable's directory since OST's 7ad7b478), and only the libraries of `modules` (`navigator` for
        libostnavigator.so): an ostserver started from it finds those modules installed and no other
        (Controller::checkModules() reads --libpath, its own directory, /usr/lib/ost and /usr/lib); its
        own libraries and its workers' modules are found through LD_LIBRARY_PATH, the build. A module not in the
        build is taken from `extra`."""
        bindir = os.path.join(self.work, name)
        shutil.rmtree(bindir, ignore_errors=True)
        os.makedirs(bindir)
        shutil.copy2(os.path.join(self.build, "ostserver"), bindir)
        worker_host = os.path.join(self.build, WORKER_HOST)
        if host and os.path.exists(worker_host):  # none before the lot L16 (a trial's measure)
            shutil.copy2(worker_host, bindir)
        solver_host = os.path.join(self.build, SOLVER_HOST)
        if os.path.exists(solver_host):  # none before OST's 7ad7b478
            shutil.copy2(solver_host, bindir)
        for module in modules:
            path = os.path.join(self.build, f"libost{module}.so")
            if not os.path.exists(path) and extra:
                path = os.path.join(extra, f"libost{module}.so")
            shutil.copy2(path, bindir)
        return bindir

    def m6_start(self, label, db_conf, labels, bindir=None, prefix=()):
        """ostserver started from nothing on `db_conf` (its log `label`), from `bindir` if given; then
        a client's DU until every module of `labels` is in the dump, or M6_WAIT_S; `YK` of the
        configuration when it loads no module; `prefix` before ostserver's command (a profiler). Returns
        the delays from the launch (the protocol, each module in the dump, every module), when the
        protocol closed the client's connection, and ostserver's start in ticks."""
        t0 = time.monotonic()
        self.start_ostserver(db_conf, label, prefix=prefix, bindir=bindir)
        ost_start = self.start_ticks(self.ost.pid)
        ost = None
        while time.monotonic() - t0 < 60 and ost is None:
            try:
                ost = ost_client.Ost(port=OST_PORT, timeout=0.5, log=say)
                # A DU waits for each worker's dump (1 s at most each): fifteen take longer than one.
                if ost.dump(15.0) is None:
                    ost.close()
                    ost = None
            except (OSError, ConnectionError):
                ost = None
                time.sleep(0.05)
        if ost is None:
            raise RuntimeError(f"`{db_conf}`: the protocol never answered")
        protocol = round(time.monotonic() - t0, 2)
        if not labels:
            ost.send({"YK": {"name": db_conf}})
        in_dump = {}
        closed = []  # when the protocol closed the client's connection, and whether ostserver lived on
        while ost is not None and time.monotonic() - t0 < M6_WAIT_S and len(in_dump) < len(labels):
            try:
                mods = ost.dump(15.0) or []
            except (OSError, ConnectionError) as e:
                closed.append({"at_s": round(time.monotonic() - t0, 2), "error": repr(e),
                               "ostserver_alive": self.ost.poll() is None})
                say(f"M6 {label}: {closed[-1]}")
                ost.close()
                ost = self.connect(10)
                continue
            for m in mods:
                if m in labels and m not in in_dump:
                    in_dump[m] = round(time.monotonic() - t0, 2)
            time.sleep(0.1)
        every = max(in_dump.values()) if labels and len(in_dump) == len(labels) else None
        if ost is not None:
            ost.close()
        return protocol, in_dump, every, closed, ost_start

    def m6_run(self, conf, rep, with_libraries):
        """One start of `conf` for M6: the delays from ostserver's launch, then, M6_SETTLE_S after every
        module is in the dump, each process's memory, threads and (if asked) libraries."""
        tick = os.sysconf("SC_CLK_TCK")
        label = f"m6-{conf}-{rep}"
        self.fresh_run(label)
        self.teardown()
        db_conf = "bench" if conf == "bench" else f"m6-{conf}"
        if conf == "bench":
            labels = ["Navigator", "Inspector"]
        elif conf == "all":
            labels = [m[0] for m in M6_MODULES.values()]
        elif conf in ("core", "bare"):
            labels = []
            db_conf = "m6-core"
        elif conf == "planetarium":
            labels = []
            db_conf = "m6-core"
            self.choose_in_datastore(self.run_dir)
        else:
            labels = [M6_MODULES[conf][0]]
        bindir = None
        if conf == "bare":
            # ostserver's binary alone in a directory: it looks for modules in --libpath, in its own
            # directory (Qt's applicationDirPath), /usr/lib/ost and /usr/lib; its own libraries
            # (libostbasemodule, libostindimodule, StellarSolver) are found through LD_LIBRARY_PATH.
            bindir = self.bare_bin("m6-bare-bin")
        protocol, in_dump, every, closed, ost_start = self.m6_start(label, db_conf, labels, bindir)
        time.sleep(M6_SETTLE_S)
        alive = processes()
        spawned = {n: round((self.start_ticks(p[0]) - ost_start) / tick, 2)
                   for n, p in alive.items() if n.startswith("worker:") and len(p) == 1}
        procs = {}
        for name, pids in sorted(alive.items()):
            if len(pids) != 1:
                procs[name] = {"pids": len(pids)}
                continue
            row = {k: v for k, v in self.memory_kb(pids[0]).items() if k in ("Pss", "Pss_Anon", "Rss")}
            row["Threads"] = self.threads(pids[0])
            if with_libraries:
                row["libraries"] = self.libraries(pids[0])
            procs[name] = row
        devices = {k.split(".")[0]: v for k, v in indi_getprop("*.CONNECTION.CONNECT").items()}
        ost = self.connect(10)
        final = sorted(ost.modules or []) if ost is not None else None
        if ost is not None:
            ost.close()
        missing = sorted(set(labels) - set(final or []))
        run = {"from_launch_s": {"protocol_answers": protocol, "module_in_dump": in_dump, "every_module": every,
                                 "worker_process_started": spawned},
               "protocol_closed": closed, "ostserver_exit": self.ost.poll(),
               "processes": procs, "modules_at_the_end": final, "missing": missing,
               "devices_connected": devices}
        if missing or closed or with_libraries:
            run["logged"] = self.missing_why(labels or ["GlobalDatastore"])
        self.teardown()
        return run

    @staticmethod
    def spread(values):
        values = [v for v in values if isinstance(v, (int, float))]
        if not values:
            return None
        s = sorted(values)
        return {"median": s[len(s) // 2], "min": s[0], "max": s[-1], "n": len(s)}

    def m6_configuration(self, conf):
        runs = [self.m6_run(conf, rep + 1, rep == 0) for rep in range(M6_REPEATS)]
        names = sorted({n for r in runs for n in r["processes"]})
        procs = {}
        for name in names:
            rows = [r["processes"].get(name, {}) for r in runs]
            row = {k: self.spread([x.get(k) for x in rows]) for k in ("Pss", "Pss_Anon", "Rss", "Threads")}
            row["libraries"] = sorted(rows[0].get("libraries", {}))
            procs[name] = row
        sizes = {}
        for row in runs[0]["processes"].values():
            sizes.update(row.get("libraries", {}))
        for r in runs:  # the libraries are kept once, in the configuration's summary
            for row in r["processes"].values():
                row.pop("libraries", None)

        def union(names_):
            paths = {p for n in names_ for p in procs[n]["libraries"]}
            third = {p for p in paths if not self.own_library(p)}
            return {"count": len(paths), "bytes": sum(sizes.get(p) or 0 for p in paths),
                    "third_party_count": len(third), "third_party_bytes": sum(sizes.get(p) or 0 for p in third)}

        ost_names = ost_processes(procs)
        totals = {}
        for key in ("Pss", "Rss"):
            for scope, scope_names in (("ost", ost_names), ("all", names)):
                totals[f"{key}_{scope}"] = self.spread(
                    [sum((r["processes"].get(n, {}).get(key) or 0) for n in scope_names) for r in runs])
        return {"runs": runs, "processes": procs, "library_sizes": sizes, "totals_kb": totals,
                "libraries_ost": union(ost_names), "libraries_all": union(names),
                "start_s": {k: self.spread([r["from_launch_s"][k] for r in runs])
                            for k in ("protocol_answers", "every_module")},
                "missing": sorted({m for r in runs for m in r["missing"]}),
                "protocol_closed": [r["protocol_closed"] for r in runs]}

    def m6(self, configurations):
        """M6, OST's footprint per configuration: each configuration of `configurations` started
        M6_REPEATS times from nothing; each time, from ostserver's launch, the delay until the protocol
        answers and until each module is in the dump; M6_SETTLE_S later, each process's PSS, its
        anonymous part, RSS and threads; the first time, the shared libraries each maps, with their
        size on disk. Then the weight on disk of the build, and what each module pulls in beyond the
        core."""
        say(f"== M6: OST's footprint per configuration ({', '.join(configurations)}), {M6_REPEATS} starts each")
        result = {"repeats": M6_REPEATS, "settle_s": M6_SETTLE_S, "wait_s": M6_WAIT_S, "cpus": os.cpu_count(),
                  "disk_bytes": self.disk(), "configurations": {}}
        for conf in configurations:
            say(f"M6: {conf}")
            try:
                if conf == "focus-sequencer":
                    result["focus_sequencer"] = self.m6_focus_sequencer()
                    continue
                result["configurations"][conf] = self.m6_configuration(conf)
            except Exception as e:  # a configuration that breaks is said, the others still run
                result["configurations"][conf] = {"error": repr(e)}
                say(f"M6: {conf}: {e!r}")
                self.show_logs(20)
            self.teardown()
        self.m6_report(result)
        return result

    def m6_focus_sequencer(self):
        """L17's measure: on one start of `m6-focus-sequencer`, the focus marked on demand; PSS of OST's
        processes (the core and every worker) with the focus at rest, then held awake, and the difference;
        at each of M6_REPEATS wakes, from the order that wakes it (the value it sets), the delays its
        proxy logged (to its registration, to taking orders) and what the client sees: the value set."""
        rest_s = M6_ONDEMAND_REST_S
        label = "m6-focus-sequencer"
        self.fresh_run(label)
        self.teardown()
        self.passes = [label]
        self.start_ostserver(label, label, extra=(f"--restdelay={rest_s}",))
        ost = self.connect(60)
        if ost is None or not self.wait_dump(ost, lambda: FOCUS in (ost.modules or []), M6_WAIT_S):
            raise RuntimeError("no focus in the dump")
        ost.pump(M6_SETTLE_S)
        ost.send({"MK": {"name": FOCUS}})
        ost.pump(2.0)
        ost.send({"ML": {"lib": "focus", "label": FOCUS, "profile": "SHO", "ondemand": True}})
        ost.pump(rest_s + M6_SETTLE_S + 10.0, lambda: f"worker:{FOCUS}" not in processes())

        def pss():
            result = {}
            for name in sorted(n for n in processes() if n == "ostserver" or n.startswith("worker:")):
                for pid in processes().get(name, []):
                    result[name] = self.memory_kb(pid).get("Pss", 0)
            return result
        at_rest = pss()
        ost.send({"SV": {"m": {FOCUS: {"p": {"parms": {"e": {"exposure": 1.25}}}}}}})
        ost.pump(30.0, lambda: f"worker:{FOCUS}" in processes())
        ost.pump(M6_SETTLE_S)
        held = pss()
        wakes = []
        for rep in range(M6_REPEATS):
            ost.pump(rest_s + 25.0, lambda: f"worker:{FOCUS}" not in processes())
            value = round(1.5 + rep * 0.25, 3)
            mark = len(self.run_log())
            t0 = time.monotonic()
            ost.send({"SV": {"m": {FOCUS: {"p": {"parms": {"e": {"exposure": value}}}}}}})
            ost.pump(30.0, lambda: ost.value(FOCUS, "parms", "exposure") == value)
            executed = time.monotonic() - t0
            ost.pump(3.0, lambda: self.index(self.run_log(mark), f"Module {FOCUS} is back") is not None)
            line = next((l for l in self.run_log(mark) if f"Module {FOCUS} is back" in l), "")
            m = re.search(r"is back: (\d+) ms to its registration, (\d+) ms to take its orders", line)
            wakes.append({"registration_ms": int(m[1]) if m else None, "ready_ms": int(m[2]) if m else None,
                          "order_seen_s": round(executed, 3)})
        ost.close()
        self.teardown()
        total_rest, total_held = sum(at_rest.values()), sum(held.values())
        result = {"rest_s": rest_s, "at_rest_pss_kib": at_rest, "held_pss_kib": held,
                  "gain_kib": total_held - total_rest, "wakes": wakes}
        say(f"M6 focus-sequencer: PSS at rest {total_rest} KiB, focus held awake {total_held} KiB, "
            f"gain {total_held - total_rest} KiB, wakes {wakes}")
        return result

    def m6_report(self, result):
        """M6's figures, a line each, after every configuration: median (min-max) over the starts."""
        def kb(s):
            return "-" if not s else f"{s['median']} ({s['min']}-{s['max']})"

        def mb(n):
            return f"{n / 1e6:.1f} MB"

        disk = result["disk_bytes"]
        say("M6: on disk: " + ", ".join(f"{n} {mb(b) if b else b}" for n, b in disk.items())
            + f"; libost*.so together {mb(sum(b or 0 for n, b in disk.items() if n.startswith('libost')))}")
        confs = result["configurations"]
        core_libs = set(confs.get("core", {}).get("processes", {}).get("ostserver", {}).get("libraries", []))
        bare_libs = set(confs.get("bare", {}).get("processes", {}).get("ostserver", {}).get("libraries", []))
        # The emptiest module's worker: what a worker maps for any module, its own library apart.
        dummy = confs.get("dummy", {}).get("processes", {})
        dummy_libs = set(next((p["libraries"] for n, p in dummy.items() if n.startswith("worker:")), []))
        core = confs.get("core", {})
        if core_libs and "library_sizes" in core:
            largest = sorted(core_libs, key=lambda x: -(core["library_sizes"].get(x) or 0))[:20]
            say("M6 core ostserver: its largest libraries: " + ", ".join(
                f"{os.path.basename(x)} {mb(core['library_sizes'].get(x) or 0)}" for x in largest))
        for conf, c in confs.items():
            if "error" in c:
                say(f"M6 {conf}: {c['error']}")
                continue
            if any(c["protocol_closed"]):
                say(f"M6 {conf}: the protocol closed the client's connection: {c['protocol_closed']}")
            say(f"M6 {conf}: the protocol answers at {kb(c['start_s']['protocol_answers'])} s, every module in the "
                f"dump at {kb(c['start_s']['every_module'])} s; missing {c['missing'] or 'none'}; PSS of OST's "
                f"processes {kb(c['totals_kb']['Pss_ost'])} kB, of every process {kb(c['totals_kb']['Pss_all'])} kB; "
                f"libraries mapped by OST's processes {c['libraries_ost']['count']} ({mb(c['libraries_ost']['bytes'])}), "
                f"third parties {c['libraries_ost']['third_party_count']} ({mb(c['libraries_ost']['third_party_bytes'])}); "
                f"by every process, third parties {c['libraries_all']['third_party_count']} "
                f"({mb(c['libraries_all']['third_party_bytes'])})")
            for name, p in c["processes"].items():
                libs = p["libraries"]
                say(f"M6 {conf} {name}: PSS {kb(p['Pss'])} kB, anon {kb(p['Pss_Anon'])} kB, RSS {kb(p['Rss'])} kB, "
                    f"threads {kb(p['Threads'])}; {len(libs)} libraries "
                    f"({mb(sum(c['library_sizes'].get(x) or 0 for x in libs))})")
                # What a module's worker maps beyond the core alone (beyond the emptiest module's
                # worker when `bare` was not measured); what the core maps for the modules installed
                # beside it.
                bases = []
                if name.startswith("worker:"):
                    bases = [("the bare core's ostserver", bare_libs)] if bare_libs else (
                        [("the dummy's worker", dummy_libs)] if conf != "dummy" else [])
                elif name == "ostserver" and conf == "core":
                    bases = [("the bare core's ostserver", bare_libs)]
                for base, base_libs in bases:
                    if base_libs:
                        extra = sorted(set(libs) - base_libs)
                        say(f"M6 {conf} {name}: beyond {base}, {len(extra)} libraries "
                            f"({mb(sum(c['library_sizes'].get(x) or 0 for x in extra))}): "
                            + " ".join(os.path.basename(x) for x in extra))
            for line in (c["runs"][0].get("logged") or [])[:8] if c["missing"] or any(c["protocol_closed"]) else ():
                say(f"M6 {conf}: logged: {line}")

    # -- M8: what ostserver holds beyond its core when modules are loaded ------------------------

    @staticmethod
    def anon_regions(pid):
        """The anonymous memory of `pid` by where it lies (/proc/<pid>/smaps, the `Anonymous:` of each
        mapping), in kB: `heap`, the brk heap (glibc's main arena: the allocations of the main
        thread); `mmap`, the anonymous mappings (the other threads' arenas, the allocations malloc
        maps on their own, the threads' stacks), with their count and the largest; `stack`, the main
        thread's; `files`, the anonymous pages of mapped files (relocations, .data, .bss)."""
        out = {"heap": 0, "mmap": 0, "mmap_count": 0, "mmap_largest": 0, "stack": 0, "files": 0}
        try:
            with open(f"/proc/{pid}/smaps") as f:
                rows = f.read().splitlines()
        except OSError:
            return None
        kind = None
        for row in rows:
            if SMAPS_HEADER.match(row):
                fields = row.split(None, 5)
                path = fields[5].strip() if len(fields) > 5 else ""
                kind = ("heap" if path == "[heap]" else "stack" if path == "[stack]" else "mmap" if not path
                        else None if path.startswith("[") else "files")
                if kind == "mmap":
                    out["mmap_count"] += 1
            elif row.startswith("Anonymous:") and kind:
                kb = int(row.split()[1])
                out[kind] += kb
                if kind == "mmap":
                    out["mmap_largest"] = max(out["mmap_largest"], kb)
        return out

    def m8_read(self, pid):
        row = {k: v for k, v in self.memory_kb(pid).items() if k in ("Pss", "Pss_Anon", "Rss")}
        row["Threads"] = self.threads(pid)
        row["regions"] = self.anon_regions(pid)
        row["cpu_ticks"] = self.cpu_ticks(pid)
        return row

    def m8_setup(self, conf):
        """The database's configuration, the labels and the binary directory of M8's `conf`."""
        if conf in ("core", "bare"):
            return "m6-core", [], self.bare_bin("m8-bare-bin") if conf == "bare" else None
        if conf == "1-alone":
            # the step 1's module loaded, and only its library installed
            return "m8-1", [M6_MODULES[m][0] for m in M8_STEPS["1"]], self.bare_bin("m8-alone-bin", M8_STEPS["1"])
        return f"m8-{conf}", [M6_MODULES[m][0] for m in M8_STEPS[conf]], None

    def m8_run(self, conf, rep):
        """One start of `conf` for M8: M6_SETTLE_S after every module is in the dump (no client
        connected), ostserver's memory, its anonymous part by region, and its workers' PSS."""
        label = f"m8-{conf}-{rep}"
        self.fresh_run(label)
        self.teardown()
        db_conf, labels, bindir = self.m8_setup(conf)
        protocol, in_dump, every, closed, _ = self.m6_start(label, db_conf, labels, bindir)
        time.sleep(M6_SETTLE_S)
        alive = processes()
        pids = alive.get("ostserver", [])
        ostserver = self.m8_read(pids[0]) if len(pids) == 1 else {"pids": len(pids)}
        workers = {n: self.memory_kb(p[0]).get("Pss") for n, p in alive.items() if n.startswith("worker:") and len(p) == 1}
        missing = sorted(set(labels) - set(in_dump))
        run = {"protocol_answers_s": protocol, "every_module_s": every, "protocol_closed": closed,
               "ostserver": ostserver, "workers_pss": workers, "workers": len(workers), "missing": missing}
        if missing or closed:
            run["logged"] = self.missing_why(labels or ["GlobalDatastore"])
        self.teardown()
        return run

    def m8_configuration(self, conf):
        runs = [self.m8_run(conf, rep + 1) for rep in range(M6_REPEATS)]
        osts = [r["ostserver"] for r in runs]
        summary = {k: self.spread([o.get(k) for o in osts]) for k in ("Pss", "Pss_Anon", "Rss", "Threads")}
        for k in ("heap", "mmap", "mmap_count", "mmap_largest", "stack", "files"):
            summary[f"anon_{k}"] = self.spread([(o.get("regions") or {}).get(k) for o in osts])
        summary["workers_pss"] = self.spread([sum(v or 0 for v in r["workers_pss"].values()) for r in runs])
        summary["workers"] = self.spread([r["workers"] for r in runs])
        summary["every_module_s"] = self.spread([r["every_module_s"] for r in runs])
        return {"modules": [M6_MODULES[m][0] for m in M8_STEPS.get(conf if conf != "1-alone" else "1", ())],
                "installed": ("none" if conf == "bare" else "only " + ", ".join(M8_STEPS["1"]) if conf == "1-alone"
                              else "the fifteen"),
                "runs": runs, "ostserver": summary,
                "missing": sorted({m for r in runs for m in r["missing"]}),
                "protocol_closed": [r["protocol_closed"] for r in runs]}

    def m8_idle(self):
        """`15` started once, then left alone, no client: ostserver's memory M6_SETTLE_S after every
        module is in the dump, then every M8_IDLE_STEP_S for M8_IDLE_S."""
        label = "m8-idle"
        self.fresh_run(label)
        self.teardown()
        db_conf, labels, _ = self.m8_setup("15")
        protocol, in_dump, every, closed, _ = self.m6_start(label, db_conf, labels)
        time.sleep(M6_SETTLE_S)
        readings = []
        t0 = time.monotonic()
        while True:
            alive = processes()
            pids = alive.get("ostserver", [])
            row = self.m8_read(pids[0]) if len(pids) == 1 else {"pids": len(pids)}
            row["t_s"] = round(time.monotonic() - t0)
            row["workers"] = len([n for n in alive if n.startswith("worker:")])
            readings.append(row)
            say(f"M8 idle: {row['t_s']} s: ostserver PSS {row.get('Pss')} kB, anon {row.get('Pss_Anon')} kB, "
                f"regions {row.get('regions')}, CPU {row.get('cpu_ticks')} ticks, {row['workers']} workers")
            if row["t_s"] >= M8_IDLE_S:
                break
            time.sleep(M8_IDLE_STEP_S)
        ost = self.connect(15)
        final = sorted(ost.modules or []) if ost is not None else None
        if ost is not None:
            ost.close()
        self.teardown()
        return {"every_module_s": every, "missing": sorted(set(labels) - set(in_dump)), "protocol_closed": closed,
                "readings": readings, "modules_at_the_end": final}

    def m8_lc(self):
        """`15` started once, a client connected from the protocol's first answer and reading every
        event (a DU every second until every module is in the dump, then M6_SETTLE_S more): the lists
        (`lc`) it received from each module - what each module's worker sent, which the controller
        sends to every client - and every event it received, by kind. ostserver's memory read at
        the end, the client still connected."""
        label = "m8-lc"
        self.fresh_run(label)
        self.teardown()
        db_conf, labels, _ = self.m8_setup("15")
        t0 = time.monotonic()
        self.start_ostserver(db_conf, label)
        ost = None
        while time.monotonic() - t0 < 60 and ost is None:
            try:
                ost = ost_client.Ost(port=OST_PORT, timeout=0.5, log=say)
            except (OSError, ConnectionError):
                time.sleep(0.05)
        if ost is None:
            raise RuntimeError(f"`{db_conf}`: the protocol never answered")
        connected = round(time.monotonic() - t0, 2)
        every = None
        while time.monotonic() - t0 < M6_WAIT_S and every is None:
            if set(labels) <= set(ost.dump(15.0) or []):
                every = round(time.monotonic() - t0, 2)
            ost.pump(1.0)
        ost.pump(M6_SETTLE_S)
        lc, kinds = {}, {}
        for event, mods in ost.events:
            kinds[event] = kinds.get(event, 0) + 1
            if event.split("-", 1)[0] == "lc":  # OST names its events "lc-lov create" (EvToString)
                for m in mods:
                    lc[m] = lc.get(m, 0) + 1
        pids = processes().get("ostserver", [])
        ostserver = self.m8_read(pids[0]) if len(pids) == 1 else {"pids": len(pids)}
        ost.close()
        self.teardown()
        return {"client_connected_s": connected, "every_module_s": every, "lc_per_module": dict(sorted(lc.items())),
                "lc_total": sum(lc.values()), "events": dict(sorted(kinds.items())),
                "missing": sorted(set(labels) - set(ost.modules or [])), "ostserver_with_the_client": ostserver}

    def m8(self, configurations):
        """M8, what ostserver holds beyond its core when modules are loaded: the steps of
        M8_STEPS (1, 2, 4, 8 and 15 modules, and another 8), each started M6_REPEATS times; the core
        with every module installed and with none (`core`, `bare`); the step 1's module with only its
        library installed (`1-alone`); then `idle`, the fifteen left alone M8_IDLE_S; and `lc`, the
        lists each module sends at the start of the fifteen, counted by a client."""
        say(f"== M8: ostserver's memory per number of modules loaded ({', '.join(configurations)})")
        result = {"repeats": M6_REPEATS, "settle_s": M6_SETTLE_S, "idle_s": M8_IDLE_S,
                  "steps": {k: [M6_MODULES[m][0] for m in v] for k, v in M8_STEPS.items()}, "configurations": {}}
        for conf in configurations:
            say(f"M8: {conf}")
            try:
                result["configurations"][conf] = (self.m8_idle() if conf == "idle" else self.m8_lc() if conf == "lc"
                                                  else self.m8_configuration(conf))
            except Exception as e:  # a configuration that breaks is said, the others still run
                result["configurations"][conf] = {"error": repr(e)}
                say(f"M8: {conf}: {e!r}")
                self.show_logs(20)
            self.teardown()
        self.m8_report(result)
        return result

    def m8_report(self, result):
        def kb(s):
            return "-" if not s else f"{s['median']} ({s['min']}-{s['max']})"

        for conf, c in result["configurations"].items():
            if "error" in c:
                say(f"M8 {conf}: {c['error']}")
            elif conf == "lc":
                say(f"M8 lc: the client connected at {c['client_connected_s']} s, every module in the dump at "
                    f"{c['every_module_s']} s; the lists (lc) it received, {c['lc_total']} in all, per module "
                    f"{c['lc_per_module']}; every event it received, by kind {c['events']}; ostserver then, the client "
                    f"connected: anon {c['ostserver_with_the_client'].get('Pss_Anon')} kB; missing {c['missing'] or 'none'}")
            elif conf == "idle":
                first, last = c["readings"][0], c["readings"][-1]
                say(f"M8 idle: ostserver anon {first.get('Pss_Anon')} kB at {first['t_s']} s, {last.get('Pss_Anon')} kB "
                    f"at {last['t_s']} s; PSS {first.get('Pss')} then {last.get('Pss')} kB; missing {c['missing'] or 'none'}")
            else:
                o = c["ostserver"]
                say(f"M8 {conf} ({len(c['modules'])} loaded, installed: {c['installed']}): ostserver PSS {kb(o['Pss'])} kB, "
                    f"anon {kb(o['Pss_Anon'])} kB, of which heap {kb(o['anon_heap'])}, anonymous mappings "
                    f"{kb(o['anon_mmap'])} ({kb(o['anon_mmap_count'])} mappings, the largest {kb(o['anon_mmap_largest'])}), "
                    f"files {kb(o['anon_files'])}; threads {kb(o['Threads'])}; its workers {kb(o['workers'])}, "
                    f"PSS {kb(o['workers_pss'])} kB; every module at {kb(o['every_module_s'])} s; "
                    f"missing {c['missing'] or 'none'}"
                    + (f"; the protocol closed the client: {c['protocol_closed']}" if any(c["protocol_closed"]) else ""))

    # -- M7: the cost of a pose ------------------------------------------------------------------

    def m9(self):
        """What the front serves (M9): the tree the build prepares for the package (`frontend_www`), by the posts of
        A2 § 5.2, then each screen at its first opening; no browser, no server, no module started."""
        tree = os.path.join(self.build, "front-www")
        if not os.path.isfile(os.path.join(tree, "index.html")):
            raise RuntimeError(f"no built front in {tree}: the target frontend_www is built with OST_BENCH_ONLY=measures...")
        result = front_weights(tree)
        say("== M9, what the front serves (bytes, then after gzip at nginx's default level):")
        for post, got in result["posts"].items():
            say(f"M9: {post:11} {got['files']:3} file(s) {got['bytes']:>9} {got['gzip']:>9}")
        say(f"M9: the page            {result['page']:>9} {result['page_gzip']:>9}")
        for name, got in result["screens"].items():
            say(f"M9: {name:11} at its opening {got['bytes']:>9} {got['gzip']:>9}  ({len(got['files'])} file(s))")
        for depth, got in result["sky_data"].items():
            say(f"M9: the sky's data, {depth:5} {got['bytes']:>9} {got['gzip']:>9}")
        return result

    def m7(self):
        """M7, the cost of a pose: OST on `stacker` (the stacker and the inspector, the camera
        simulator); four conditions, the stacker stopped then playing, each with a client of the
        protocol connected throughout (reading everything, as a front) then with none (a client
        connects to send the shot and leaves at once), and a fifth after the inspector's without a
        client, the same with its imgparms.preview off (the lot L12); in each, an idle window of
        M7_IDLE_S, then M7_POSES single shots of the inspector, each over when its JPEG is written
        again (and, the stacker playing, the frame stacked) - the preview off, when the camera's
        exposure is over (ExposureWatch) - and its workers have stopped computing. The CPU time of
        each process over the poses, per pose, raw and net of the idle window's rate."""
        say(f"== M7: the cost of a pose, {M7_POSES} poses per condition")
        tick = os.sysconf("SC_CLK_TCK")
        self.fresh_run("m7")
        self.teardown()
        self.passes = ["m7"]
        self.start_ostserver("stacker", "m7")
        ost = self.connect(60)
        want = {"Stacker", "Inspector"}
        if ost is None or not self.wait_dump(ost, lambda: want <= set(ost.modules or []), 30):
            raise RuntimeError("the stacker or the inspector is not in the dump")
        if not self.wait_dump(ost, lambda: device_connected(CAMERA), 60):
            raise RuntimeError("the camera never connected on `stacker`")
        time.sleep(self.expect["settle_before_kill_s"])
        alive = processes()
        watched = ("ostserver", "worker:Inspector", "worker:Stacker", "indiserver", "indi_simulator_ccd",
                   "indi_simulator_telescope")
        pids = {n: alive[n][0] for n in watched if len(alive.get(n, [])) == 1}
        jpeg = os.path.join(self.run_dir, "media", "Inspector.jpeg")
        ticks = lambda: {n: self.cpu_ticks(p) for n, p in pids.items()}  # noqa: E731

        def mtime():
            try:
                return os.stat(jpeg).st_mtime_ns
            except OSError:
                return None

        def wait(seconds, until, client):
            deadline = time.monotonic() + seconds
            while time.monotonic() < deadline and not until():
                if client is not None:
                    client.pump(0.05)
                else:
                    time.sleep(0.05)
            return until()

        def quiet(client, names):
            """The workers named have not computed for 0.5 s (10 s at most)."""
            deadline = time.monotonic() + 10
            last = None
            while time.monotonic() < deadline:
                now = [self.cpu_ticks(pids[n]) for n in names if n in pids]
                if now == last:
                    return True
                last = now
                wait(0.5, lambda: False, client)
            return False

        def condition(name, client, stacking, exposures=None):
            """`exposures`, an ExposureWatch: a pose is over when the camera's exposure is, not when the
            inspector's JPEG is written again (it writes none, its preview off)."""
            before = ticks()
            t = time.monotonic()
            wait(M7_IDLE_S, lambda: False, client)
            idle_s = time.monotonic() - t
            idle = {n: (ticks()[n] - before[n]) / tick / idle_s for n in pids}
            stacked0 = len(self.log_lines("m7", "Re-read saved stack"))
            names = ["worker:Inspector"] + (["worker:Stacker"] if stacking else [])
            before = ticks()
            t = time.monotonic()
            done, rewritten = 0, 0
            for k in range(M7_POSES):
                was = mtime()
                over = exposures.done if exposures is not None else 0
                if client is not None:
                    client.set_value("Inspector", "actions", "shoot", True)
                else:
                    c = ost_client.Ost(port=OST_PORT, timeout=1.0, log=say)
                    c.set_value("Inspector", "actions", "shoot", True)
                    c.close()
                if exposures is not None:
                    if not wait(60, lambda: exposures.done > over, client):
                        say(f"M7 {name}: pose {k + 1}: the camera's exposure not over within 60 s; the condition stops there")
                        break
                elif not wait(60, lambda: mtime() != was, client):
                    say(f"M7 {name}: pose {k + 1}: no new JPEG of the inspector within 60 s; the condition stops there")
                    break
                done += 1
                if stacking:
                    wait(30, lambda: len(self.log_lines("m7", "Re-read saved stack")) - stacked0 >= k + 1, client)
                quiet(client, names)
                rewritten += mtime() != was
            wall = time.monotonic() - t
            after = ticks()
            stacked = len(self.log_lines("m7", "Re-read saved stack")) - stacked0
            rows = {}
            for n in pids:
                cpu = (after[n] - before[n]) / tick
                rows[n] = {"cpu_s": round(cpu, 2), "idle_cpu_per_s": round(idle[n], 4),
                           "per_pose_ms": round(cpu / max(done, 1) * 1000),
                           "per_pose_net_ms": round((cpu - idle[n] * wall) / max(done, 1) * 1000)}
            say(f"M7 {name}: {done} of {M7_POSES} poses in {wall:.1f} s, {stacked} stacked; per pose, net of "
                f"idle (raw): " + ", ".join(f"{n} {r['per_pose_net_ms']} ms ({r['per_pose_ms']})" for n, r in rows.items()))
            say(f"M7 {name}: idle ({idle_s:.0f} s), CPU per second: "
                + ", ".join(f"{n} {r['idle_cpu_per_s']}" for n, r in rows.items()))
            return {"poses": done, "stacked": stacked, "jpeg_rewritten": rewritten, "seconds": round(wall, 1),
                    "idle_s": round(idle_s, 1), "processes": rows}

        def preview(value):
            """The inspector's imgparms.preview set by a client that leaves at once; what the dump says of it."""
            c = ost_client.Ost(port=OST_PORT, timeout=1.0, log=say)
            c.set_value("Inspector", "imgparms", "preview", value)
            self.wait_dump(c, lambda: self.dumped(c, "Inspector", "imgparms", "preview") == value, 10)
            got = self.dumped(c, "Inspector", "imgparms", "preview")
            c.close()
            return got

        result = {"poses_per_condition": M7_POSES, "idle_s": M7_IDLE_S, "processes": sorted(pids),
                  "conditions": {}}
        out = result["conditions"]
        out["inspector, a client"] = condition("inspector, a client", ost, False)
        ost.close()
        out["inspector, no client"] = condition("inspector, no client", None, False)
        result["preview_off"] = preview(False)
        say(f"M7: the inspector's imgparms.preview is {result['preview_off']}")
        exposures = ExposureWatch(CAMERA)
        try:
            out["inspector, no client, preview off"] = condition("inspector, no client, preview off", None, False,
                                                                 exposures)
        finally:
            exposures.close()
        result["preview_on_again"] = preview(True)
        ost = self.connect(30)
        ost.set_value("Stacker", "actions", "play", True)
        if not self.wait_dump(ost, lambda: self.dumped(ost, "Stacker", "status", "state") == "running", 10):
            say("M7: the stacker is not running after play")
        out["stacker playing, a client"] = condition("stacker playing, a client", ost, True)
        ost.close()
        out["stacker playing, no client"] = condition("stacker playing, no client", None, True)
        result["workers_same_pids"] = all(processes().get(n) == [p] for n, p in pids.items())
        self.teardown()
        return result

    # -- the end ---------------------------------------------------------------------------

    @contextlib.contextmanager
    def playing(self, part):
        """`part` played by run(): the failures appended meanwhile are its own in the report (failure_report()).
        At its end, when it failed, the state of each process its failures came under, if nothing of the bench's
        noted it before (a part that left it running, or killed it itself and started another), and the end of its
        files, read now (a later run of the same name would take them away)."""
        self.part, first = part, len(self.failures)
        try:
            yield
        finally:
            self.note_state()
            if len(self.failures) > first:
                self.failed_parts.append((part, first, len(self.failures)))
                for launch in self.under(part, first, len(self.failures)).values():
                    if launch is not None:
                        self.note_state(launch)
                        launch.setdefault("tails", self.tails(launch))
            self.part = None

    def under(self, part, first, end):
        """{index of a failure: the launch it came under, the last the bench started before it, or None when `part`
        had started none before it}, for the failures first..end-1 of `part`."""
        got = {}
        for i in range(first, end):
            before = [launch for launch in self.launches if launch["failures"] <= i]
            got[i] = before[-1] if before and before[-1]["part"] == part else None
        return got

    @staticmethod
    def tails(launch):
        """The end of the files of `launch`, ostserver-<label>.out and .log: per file its last REPORT_TAIL_KEEP
        lines and how many it has, the log without indiserver's lines (counted); None, a file that is not
        there."""
        got = {}
        for kind in ("out", "log"):
            try:
                with open(os.path.join(launch["run_dir"], f"ostserver-{launch['label']}.{kind}"), errors="replace") as f:
                    lines = [line.rstrip("\n") for line in f]
            except OSError:
                got[kind] = None
                continue
            own = [line for line in lines if "[indiserver]" not in line] if kind == "log" else lines
            got[kind] = {"lines": own[-REPORT_TAIL_KEEP:], "count": len(own), "indiserver": len(lines) - len(own)}
        return got

    def failure_report(self):
        """The end of a run that failed, read from its end (the tools that read a CI log keep its last 150 lines):
        each failed part, each process its failures came under — its state, noted before the bench's teardown
        killed it, and the end of its output, ostserver-<label>.out and .log —, or a line that says it started none;
        then the failures, as « FAILED, against expectations.json » always gave them. The files' ends share
        REPORT_LINES; each keeps REPORT_TAIL_MIN lines at least. Its lines, as printed."""
        blocks, files = [], 0
        for part, first, end in self.failed_parts:
            launches = {}
            for i, launch in self.under(part, first, end).items():
                launches.setdefault(id(launch), (launch, []))[1].append(i - first + 1)
            blocks.append((part, end - first, list(launches.values())))
            files += sum(2 for launch, _ in launches.values() if launch is not None)
        fixed = 2 + len(self.failures) + sum(1 + len(ls) + 2 * sum(1 for l, _ in ls if l is not None) for _, _, ls in blocks)
        per_file = max(REPORT_TAIL_MIN, min(REPORT_TAIL_KEEP, (REPORT_LINES - fixed) // files)) if files else 0
        out = [f"ost-bench: == the failed parts: the process each failure came under, its state before the bench's "
               f"teardown, the end of its output (the whole files in {self.work})"]
        for part, count, launches in blocks:
            out.append(f"ost-bench: -- {part}: {count} failure{'s' if count > 1 else ''} (below, « FAILED »)")
            for launch, which in launches:
                failures = f"its failure{'s' if len(which) > 1 else ''} {', '.join(map(str, which))}"
                if launch is None:
                    out.append(f"ost-bench:   {failures}: no ostserver started by {part} before it, no output nor state of one")
                    continue
                state = f"{launch['state']}"
                if launch["what"] != "ostserver":
                    running = launch.get("ostserver") or []
                    state += f", ostserver {'running ' + str(running) if running else 'not running'}"
                out.append(f"ost-bench:   {failures}: ostserver-{launch['label']}, started as {launch['what']}: "
                           f"{state}; in {os.path.relpath(launch['run_dir'], self.work)}/")
                for kind in ("out", "log"):
                    name = f"ostserver-{launch['label']}.{kind}"
                    tail = launch["tails"][kind]
                    if tail is None:
                        out.append(f"ost-bench:     {name}: not there, no output")
                        continue
                    shown = tail["lines"][-per_file:]
                    but = f" but indiserver's ({tail['indiserver']}, not shown)" if tail["indiserver"] else ""
                    out.append(f"ost-bench:     {name}: empty{but}" if not shown else
                               f"ost-bench:     {name}, its last {len(shown)} of {tail['count']} lines{but}:")
                    out += [f"      {line}" for line in shown]
        out.append("ost-bench: == FAILED, against expectations.json:")
        out += [f"ost-bench:   {failure}" for failure in self.failures]
        return out

    def run(self, parts):
        become_subreaper()
        os.makedirs(self.work, exist_ok=True)
        report = os.path.join(self.work, FAILURES_FILE)
        if os.path.exists(report):
            os.unlink(report)
        try:
            self.seed()
            if "nominal" in parts:
                with self.playing("nominal"):
                    self.nominal()
                    want = self.expect["nominal"]
                    got = self.observed["nominal"]
                    for key in ("processes", "indi_connections", "device_lists", "libraries", "indiserver_inherited"):
                        if got[key] != want[key]:
                            self.failures.append(f"nominal: {key} is {got[key]}, expectations.json says {want[key]}")
                    if self.observed["nominal_client_exit"] != 0:
                        self.failures.append("the client failed on the nominal run")
                    if self.observed["client_must_fail_exit"] != 1:
                        self.failures.append("the client did not fail when a module it expects is absent")
            for target in self.expect["drops"]:
                if "drops" not in parts and f"drops:{target}" not in parts:
                    continue
                with self.playing(f"drop {target}"):
                    try:
                        self.drop(target)
                    except Exception as e:  # a pass that breaks is a failure, the others still run
                        self.failures.append(died(f"drop {target}", e))
                        self.show_log(f"drop-{target}")
                        self.teardown()
            if "blobs" in parts:
                with self.playing("images"):
                    try:
                        self.blobs()
                    except Exception as e:
                        self.failures.append(died("images", e))
                        self.show_log("blobs")
                        self.teardown()
            if "clients" in parts:
                with self.playing("clients"):
                    try:
                        self.clients()
                    except Exception as e:
                        self.failures.append(died("clients", e))
                        self.show_log("clients")
            # `restart` waits for the navigator to see the mount (wait_ready()), and `park` leaves the mount
            # parked: it comes before (the first full run, 4359, had it after: « did not reach its nominal
            # state »).
            for part in ("conf", "navfail", "allsky", "logs", "stacker", "fifo", "gotoend", "masters", "seqdelays", "plandelays",
                         "slavegone", "slaveabsent", "heartbeat", "restart", "ondemand", "park",
                         "relay", "envelope", "probe", "poses", "slaves", "links", "tools", "stars", "preview", "workerhost",
                         "workerlog", "missing", "position", "orphan", "absence", "indiunit", "package", "notify"):
                if part == "stacker":
                    passes = [p for p in STACKER_PASSES if "stacker" in parts or f"stacker:{p}" in parts]
                    if passes:
                        with self.playing("stacker"):
                            self.stacker(passes)
                elif part in parts:
                    with self.playing(part):
                        try:
                            getattr(self, part)()
                        except Exception as e:
                            self.failures.append(died(part, e))
                            self.show_log(part)
                            self.teardown()
            which = {int(p.split(":")[1][1:]) for p in parts if p.startswith("measures:m")}
            if "measures" in parts:
                which = {1, 2, 3, 4, 5, 6, 7, 8, 9}
            # M6 and M8 on the configurations named (`measures:m6:<name>`), on every one when none is
            m6_named = [c for c in M6_CONFIGURATIONS if f"measures:m6:{c}" in parts]
            m8_named = [c for c in M8_CONFIGURATIONS if f"measures:m8:{c}" in parts]
            if which:
                self.measures(which, m6_named if m6_named and "measures:m6" not in parts and
                              "measures" not in parts else M6_CONFIGURATIONS,
                              m8_named if m8_named and "measures:m8" not in parts and
                              "measures" not in parts else M8_CONFIGURATIONS)
        finally:
            self.teardown()
        say("== what was observed (JSON):")
        print(json.dumps(self.observed, indent=1, sort_keys=True), flush=True)
        # The same, in a file of the work directory, for a run whose output is not kept (the Pi).
        with open(os.path.join(self.work, "observed.json"), "w") as f:
            json.dump(self.observed, f, indent=1, sort_keys=True)
        say(f"what was observed is also in {os.path.join(self.work, 'observed.json')}")
        if self.failures:
            # Last, where the end of the log is read: what failed, and why when ostserver says it. The same in a
            # file, which bench.sh prints again after its own lines.
            lines = self.failure_report()
            for line in lines:
                print(line, flush=True)
            with open(report, "w") as f:
                f.write("\n".join(lines) + "\n")
            return 1
        say("== every observation as expectations.json says")
        return 0


def arguments():
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--build", required=True, help="OST's build directory (ostserver, libost*.so)")
    parser.add_argument("--work", required=True, help="where the runs go")
    parser.add_argument("--bench", required=True, help="the bench's directory (expectations.json)")
    parser.add_argument("--only", default=",".join(JOB_PARTS),
                        help="the parts to run and compare; by default every part but the frozen (FROZEN)")
    return parser


def main():
    parser = arguments()
    args = parser.parse_args()
    bench = Bench(args)
    parts = set(args.only.split(","))
    known = (set(PARTS) | {f"drops:{t}" for t in bench.expect["drops"]} | {f"stacker:{p}" for p in STACKER_PASSES}
             | {"measures"}
             | {f"measures:m{n}" for n in range(1, 10)} | {f"measures:m6:{c}" for c in M6_CONFIGURATIONS}
             | {f"measures:m8:{c}" for c in M8_CONFIGURATIONS})
    if parts - known:
        parser.error(f"--only: unknown part(s) {sorted(parts - known)}, not among {sorted(known)}")
    return bench.run(parts)


if __name__ == "__main__":
    sys.exit(main())
