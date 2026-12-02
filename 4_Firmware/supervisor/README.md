# cyclops-supervisor — starts Cyclops's processes, kills the frozen, restarts the dead

**Date** : 2026-10-21
**Dernière révision** : 2026-10-25
**Statut** : actif — ring 2 of the workshop's `plans/anneaux-noyau.md`; tested on the host; in the
product image (`4_Firmware/image/README.md`, « The product image »), feeding the Pi's hardware
watchdog
**Référencé par** : `CLAUDE.md` (§ Harness), `4_Firmware/Cargo.toml`, `7_Docs/contrat-superviseur.md`, `4_Firmware/image/README.md`

`cyclops-supervisor` starts each process of its configuration, reads the heartbeat of those that
beat, stops the one that no longer beats (SIGTERM, a delay, SIGKILL), starts again with a bounded
backoff any that dies, and writes all of it to the system's journal; if its configuration names
one, it feeds the hardware watchdog from its loop, which restarts the board when the supervisor
or the kernel freezes or the supervisor dies. A process that does not hold may be **replaced by its
fallback**, once and for good. **Its contract is
`7_Docs/contrat-superviseur.md`**: the two arguments, the name, what is frozen, the period that
counts, the unknowns, the stop sequence, the backoff and the mark of a process that does not hold,
the fallback, the journal. This README says how it runs and what its tests prove; it does not restate the
contract.

- [What it does not do](#what-it-does-not-do)
- [Running it](#running-it)
- [The configuration](#the-configuration)
- [The fallback](#the-fallback)
- [The signals](#the-signals)
- [The journal](#the-journal)
- [Bounds](#bounds)
- [The hardware watchdog](#the-hardware-watchdog)
- [Dependencies](#dependencies)
- [Limits](#limits)
- [Tests](#tests)

## What it does not do

- **It does not know the processes**: a name, a program, arguments, a period, and a fallback made
  of names. Nothing of their role, their sockets, their dependencies, nor of what a fallback is for.
- **It does not read their states**: it subscribes to no socket.
- **It imposes no start order**: all start at its first turn. A process whose neighbour is missing
  has its conduct written in its own contract.
- It does not carry their output, nor set their rights, priority or cores: the image that runs it
  does.
- **It does not judge its processes by the watchdog**: it feeds it as long as its loop turns; a
  process frozen or dead is its to restart, not the board's (contract § 10).
- **Not here**: its place in the Pi's image and its real configuration (the image's README); the
  heartbeat of the LX200 server and of the hand controller (other tickets).

## Running it

```text
cyclops-supervisor CONFIG
```

It runs until SIGTERM (or SIGINT, at a console), then stops every process — SIGTERM to all, SIGKILL
at `stop_grace_ms` to those still alive —, disarms its watchdog if it has one, and exits 0 (1 if the
disarm failed: the board then restarts). Its stop waits `stop_grace_ms` and 3 s at most
(`STOP_AFTER_KILL`): a process alive then survived — its signals refused, or stuck in the kernel —,
is journaled by name and left running, the watchdog is left armed, and the status is 1. A
configuration refused: its reason on standard error, status 2. Its socket that cannot be bound, or
its watchdog that cannot be armed (that one journaled too): status 1, no process started. Those
statuses do not depend on standard error: a write to it that fails (in the image, the FIFO of a
dead `logger`) is dropped, never a panic and its 101. From `4_Firmware/`:
`cargo run --locked -p cyclops-supervisor -- CONFIG`.

## The configuration

A JSON object, read once, validated as it is read (`src/config.rs`): an unknown field, a value out
of its domain, two processes of one name, a configuration that gives a process `--supervisor` or
`--heartbeat-ms` itself, a fallback that names a process unknown or replaces one by itself —
refused, with the reason. JSON because a derive with
`deny_unknown_fields` refuses field by field what a parser of our own would need its own tests for.

```json
{
  "socket": "/run/cyclops/supervisor.sock",
  "processes": [
    {"name": "liaison", "program": "/usr/bin/cyclops-liaison",
     "args": ["--serial", "/dev/ttyAMA0"], "heartbeat_ms": 1000},
    {"name": "collector", "program": "/usr/bin/cyclops-collector",
     "args": ["--dir", "/data/sessions"], "heartbeat_ms": 1000},
    {"name": "lx200", "program": "/usr/bin/cyclops-lx200", "args": ["--position", "83.8,-5.4", "--site", "45.2,5.7"]}
  ]
}
```

(An example of the form, not the image's configuration.)

| Field | Default | What it sets, and who uses it |
|---|---|---|
| `socket` | — (required) | the supervisor's datagram socket, where the heartbeats arrive; passed as `--supervisor` (a file left there is removed at start) |
| `journal` | `/dev/log` | the system journal's socket: BusyBox's syslogd in the images; a socket the tests bind |
| `frozen_after_periods` | 3 | periods without a heartbeat that make a process frozen (contract § 6, its reason) |
| `stop_grace_ms` | 2000 | between SIGTERM and SIGKILL (contract § 7) |
| `restart_first_ms` | 1000 | the first restart's delay; doubled at each short run in a row |
| `restart_max_ms` | 60000 | the restart's delay at most |
| `stable_ms` | 60000 | a run this long is not short: it resets the backoff, and lifts the mark |
| `unstable_after` | 5 | short runs in a row that mark a process that does not hold |
| `report_ms` | 60000 | the counters' report, when they changed |
| `processes[].name` | — | the `publisher` its heartbeats announce (contract § 4); unique |
| `processes[].program` | — | the program's path |
| `processes[].args` | `[]` | its arguments; the supervisor's two come after them |
| `processes[].heartbeat_ms` | none | its heartbeat's period, passed as `--heartbeat-ms`; none: it does not beat, only its death is watched, and it gets neither argument |
| `processes[].fallback` | none | what replaces it once it does not hold ([below](#the-fallback)); none: it is started again for ever |
| `processes[].fallback.stop` | `[]` | the names of the processes stopped for good with it — not its own, always stopped |
| `processes[].fallback.start` | — (at least one) | the names of its replacements: held in reserve, not started until the fallback is, then once what it stops is dead and reaped |
| `watchdog` | none | the hardware watchdog the loop feeds ([below](#the-hardware-watchdog)); none: no watchdog is opened, and the journal says nothing of one |
| `watchdog.device` | — | its device: `/dev/watchdog0` on the Pi (its driver publishes its timeout for that node, not for the legacy `/dev/watchdog`) |
| `watchdog.timeout_s` | — | the driver's timeout, in whole seconds, 2 to 3 600: read back from the driver at start, never set |

Every duration is in 1 ms to 86 400 000 ms (a day); `frozen_after_periods` in 1 to 100;
`unstable_after` at least 1; `restart_max_ms` not below `restart_first_ms`. The short delays of the
tests are what most of these fields are for besides the image. The image's watchdog:

```json
"watchdog": {"device": "/dev/watchdog0", "timeout_s": 15}
```

## The fallback

`src/supervisor.rs`; its rules are the contract's § 7. A process's `fallback` names, by the names of
the configuration, what is stopped with it and what replaces them:

```json
{"name": "liaison", "program": "/usr/bin/cyclops-liaison", "args": ["--serial", "/dev/ttyAMA0"],
 "heartbeat_ms": 1000, "fallback": {"stop": ["shc"], "start": ["shc-serial"]}},
{"name": "shc", "program": "/usr/bin/shc_cyclops_teenastro", "args": ["--relay", "127.0.0.1:4031"]},
{"name": "shc-serial", "program": "/usr/bin/shc_cyclops_teenastro-serial", "args": ["--serial", "/dev/ttyAMA0"]}
```

- **Its replacements are held in reserve**: a process some fallback starts is not started at the
  first turn; the journal's first line says so.
- **Set off by the mark, by nothing before it**: the run that makes the process not hold (its
  `unstable_after`-th short run in a row, a start that fails included) is its last. A death alone,
  or deaths followed by a run of `stable_ms`, are the backoff's to restart.
- **One writer at a time**: the process is not started again, those of `stop` get the stop
  sequence (SIGTERM, then SIGKILL at `stop_grace_ms`) or, waiting for their restart, are not
  started again; the replacements are started only at the turn that sees **every one of them dead
  and reaped** (`try_wait` gave its status: its pid, its descriptors, its devices are gone).
- **No way back**: nothing replaced is ever started again by this supervisor; only its own restart
  (the board's, or a human's) reads the configuration again from the start.
- **The replacements are processes like any**: restarted with the backoff, marked when they do
  not hold, never given up.
- **Refused at the reading**: a name that is not a process of the configuration, the process in
  its own `start`, a name both in `stop` and `start`, a name twice in a list, an empty `start` (a
  fallback that starts nothing gives up, which the supervisor never does), a replacement started
  by two fallbacks, stopped by one, or declaring one itself — one step, the last.

## The signals

`src/signals.rs`, `src/supervisor.rs`; the rules are the contract's § 7.

- **A process is stopped once reaped**, never once a signal is asked for. A SIGTERM or a SIGKILL the
  kernel refuses (EPERM: no `CAP_KILL`, a child under another uid — the image gives the capability,
  another Linux may not) is journaled (`err`: the process, the signal, the error), counted
  (`signals refused` in the counters), and sent again every second (`SIGNAL_RETRY`) while the
  process lives; only the first refusal of a row is a line, and the signal that is taken at last
  says how many came before. The sequence goes on meanwhile: at `stop_grace_ms` it is SIGKILL that
  is sent, the SIGTERM taken or not.
- **Never two runs, never a replacement before the reaping**: a process that cannot be killed is
  not started again, and a fallback's replacements wait for it — the price of one writer.
- **The sender is a type parameter** of `Supervisor`, `Signals`: the kernel's (`Kernel`, what
  `Supervisor::new` takes) in the product, a substitute in the tests, which make a refusal no host
  makes without a privilege. A parameter, not a `dyn`: the call is static.

## The journal

One syslog datagram per line, `<PRI>cyclops-supervisor[PID]: TEXT`, facility `daemon`, never
waiting (`src/journal.rs`); on the card, `grep cyclops-supervisor /var/log/messages`. What is
written, its severities and how its rate is bounded: contract § 8. For instance:

```text
watchdog armed: /dev/watchdog0, timeout 15 s (the driver's, read back in /sys/dev/char/250:0/timeout); fed at every turn, 50 ms at most apart while the loop runs
supervising 2 processes (liaison, lx200), heartbeats on /run/cyclops/supervisor.sock
liaison started: pid 812, run 1; heartbeat every 1000 ms, frozen after 3000 ms without
lx200 started: pid 813, run 1; no heartbeat, its death watched
liaison beats: pid 812, period announced 1000 ms
liaison frozen: no heartbeat for 3012 ms (3 periods of 1000 ms); SIGTERM to pid 812
liaison stopped: signal: 15 (SIGTERM), 41 ms after SIGTERM; restart in 1000 ms
liaison started: pid 840, run 2; heartbeat every 1000 ms, frozen after 3000 ms without
```

And a fallback, the image's (`liaison` declares it, `shc-serial` in reserve):

```text
supervising 4 processes (liaison, collector, shc, shc-serial), heartbeats on /run/cyclops-supervisor/supervisor.sock; in reserve: shc-serial; fallbacks: liaison replaced by shc-serial (stopping liaison, shc)
liaison exited: signal: 9 (SIGKILL), after 3204 ms; not started again: replaced by shc-serial, its fallback
liaison does not hold: 5 runs in a row shorter than 60000 ms; its fallback: liaison, shc stopped for good, then shc-serial started once every one is reaped
shc replaced by liaison's fallback: SIGTERM to pid 815
shc stopped: signal: 15 (SIGTERM), 38 ms after SIGTERM; replaced, not started again
liaison's fallback: liaison, shc dead and reaped; starting shc-serial
shc-serial started: pid 901, run 1; no heartbeat, its death watched
```

## Bounds

- **Memory**: the configuration's — one slot per process (its child, its instants, its counts, its
  fallback under way), a
  receive buffer of 1 024 bytes (`RECEIVE_BUFFER`), five counters. Nothing grows with its lifetime.
  A heartbeat allocates only what `Message::parse` allocates; a journal line, its text.
- **The loop never blocks** (`src/supervisor.rs`): one thread; each turn takes 64 datagrams at most,
  looks at each process with `try_wait`, sends its signals and its lines without waiting; between
  two turns it waits in `poll` for a datagram or a signal, **50 ms at most** (`TICK`), the resolution
  of every delay. Each turn judges every duration at one instant, the wall clock's
  (`Supervisor::turn`); `Supervisor::turn_at` takes that instant from its caller, for the tests
  only (« Tests »).
- **The journal's rate**: bounded by the backoff for the lines of a process, by `report_ms` for the
  datagrams ignored (contract § 8).

## The hardware watchdog

`src/watchdog.rs`; its rules are the contract's § 10.

- **Fed by the turn, by nothing else.** `Supervisor::turn` writes one byte (`.`, anything but `V`)
  to the device first thing, every turn; `Supervisor::run` turns at least every `TICK` (50 ms) as
  long as its loop runs — as a process's heartbeat goes from its main loop (Q8). No thread, no
  timer: a supervisor frozen or dead stops feeding it, a frozen kernel too, and the board restarts at
  the timeout. A write never waits on the device; one that fails is journaled once (`err`), and
  its recovery once.
- **Armed before any process starts** (`Supervisor::new`): the driver's timeout read back first,
  then the device opened. Named and not armed — the device absent, refused, already open, a timeout
  the driver does not have —, the supervisor journals why and exits 1 without starting anything: a
  watchdog configured that does not work must not pass for one that does.
- **Disarmed by the clean stop alone**: once every process has stopped on SIGTERM or SIGINT, `run`
  writes `V` and closes the device — the Linux driver's « magic close », which stops it. A death
  (SIGKILL, a panic) closes it without the `V`, and the driver keeps counting: the board restarts.
  The type has no `Drop` of its own for that reason. A stop that leaves a process alive is not
  clean: the device is closed without the `V`, « watchdog left armed » (`err`), status 1 — the
  board restarts rather than a process lives on unsupervised.
- **The timeout is the driver's.** Setting it takes an ioctl (`WDIOC_SETTIMEOUT`) the crate cannot
  make ([Dependencies](#dependencies)). The configuration writes the timeout the board runs with;
  at start the supervisor reads the driver's in sysfs, `/sys/dev/char/MAJOR:MINOR/timeout` of the
  device (Linux's `CONFIG_WATCHDOG_SYSFS`, world-readable), and refuses to start if they differ.
  A device whose driver does not publish it (the legacy `/dev/watchdog`, a plain file of the
  tests) is armed all the same, the journal saying its timeout unverified.
- **The margin**: `timeout_s` is at least 2 s, 40 turns of `TICK` — a turn lengthened by a start
  (fork and exec), a burst of datagrams or a loaded Pi stays far below it, and a loop that has not
  turned in 2 s is not running. At most 3 600 s: beyond, a frozen board is not watched.

## Dependencies

GPL-3.0-only, as the workspace; the crate writes no `unsafe` (the workspace's
`unsafe_code = "forbid"` holds). Each has its reason in `Cargo.toml`; `deny.toml` checks the
licences.

| Dependency | Licence | Why |
|---|---|---|
| `cyclops-messages` | GPL-3.0-only (this workspace) | the heartbeat's form, `Message::parse` and `Heartbeat`, never redefined; `HeartbeatSender` for the test child |
| `serde`, `serde_json` | MIT OR Apache-2.0 | the configuration decoded and refused field by field; already in the lock through `cyclops-messages` |
| `rustix` | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT | SIGTERM and SIGKILL to a child, the kernel's refusal returned (std sends only SIGKILL), and `poll` with a deadline; already in the lock through the liaison |
| `signal-hook` (with `signal-hook-registry`, `libc`) | MIT OR Apache-2.0 | catching SIGTERM and SIGINT, and in the test child ignoring SIGTERM. Neither std nor rustix does it safely: rustix 1.1.5's only ways are `unsafe fn kernel_sigaction` and `kernel_sigprocmask` in its hidden `runtime` module, and it has no signalfd; `signal_hook::flag::register` is safe and sets an atomic flag the loop reads |

**The watchdog needs none.** Its feed and its magic close are writes to a `std::fs::File`, its
timeout read back a file of sysfs read by std. Setting the timeout is an ioctl, which no
dependency of the lock makes without `unsafe`: rustix 1.1.5's `ioctl` is an `unsafe fn`, and so are
the functions nix's macros generate (nix is not in the lock). The one crate of the watchdog API,
`watchdog-device` 0.2.0 (MIT), opens nothing but `/dev/watchdog` and `/dev/watchdogN` — never a path
of the configuration, so neither the image's choice of node nor the tests' file — and brings nix
0.27 and log for one ioctl. So, as the ticket (#350) allows when the timeout cannot be set without
`unsafe` or a new dependency: **the driver's own timeout is kept**, written in the configuration,
read back at start. On the Pi it is the `bcm2835_wdt` driver's default (`4_Firmware/image/README.md`,
« The hardware watchdog »).

## Limits

- **A process stuck in the kernel** (state D) after SIGKILL, or whose signals the kernel refuses,
  is never reaped: it is never started again, and the supervisor's stop ends without it,
  `stop_grace_ms` and 3 s after the SIGTERM, the process named a survivor, the watchdog left armed.
- **Its own death** (SIGKILL, a crash) leaves its processes running, unsupervised: the hardware
  watchdog answers for it — the board restarts at its timeout, when the configuration names one;
  without one, nobody does.
- **Its own freeze** the same: a loop that no longer turns no longer feeds the watchdog. A loop
  that turns but misjudges (a fault of its logic) still feeds it: the watchdog says the supervisor
  runs, not that it supervises well.
- **The watchdog's timeout is not set** by the supervisor, only read back (above); a driver that
  does not publish it leaves it unverified, said in the journal.
- **The arguments** are a list, passed as they are: no shell, no expansion.
- **A fallback waits for the reaping**: a process it stops that is stuck in the kernel after
  SIGKILL, or whose signals are refused, is never reaped, and its replacements never start — the
  price of never two writers.
- **A fallback is judged on deaths only**, as the mark: a process that beats and runs, but badly,
  is never replaced (contract § 11).
- **The tick** (50 ms) is the resolution of every judgment: a frozen process is stopped between
  `frozen_after_periods` periods and that plus 50 ms after its last heartbeat, on an idle machine.

## Tests

`cargo test --locked -p cyclops-supervisor`, in the suite (`ci/check.sh`). The cases of
`tests/supervisor.rs` run the supervisor's binary on a configuration of their own, but case 8,
which turns the library's `Supervisor` itself; case 18, which runs the library's `Supervisor::run`
on a thread of the test; and the cases that judge the durations of the supervisor's clock — 2, 12,
13, 14, 16, 17 —, which turn the library's supervisor on the test's clock (below). In cases 16 to
18 its signals are sent by the test's `Refusing`: the kernel's, refused with EPERM while the test
says so — a refusal of the kernel takes, on a host, a process of another uid that a test may not
signal. The processes it
supervises are `cyclops-supervisor-test-child` (`src/bin/`), built by the suite and not a program of
the product: it beats with `HeartbeatSender` from its loop and, on command, stops beating while
alive, exits (unless a file the test writes exists, or as soon as another exists), ignores SIGTERM,
lingers after it before it dies, writes the instants of its start and of its death, announces
another period, and exits with status 3 when the
supervisor's two arguments are not those of its mode. The test binds the journal's socket as
syslogd does and reads the lines as they come; a hardware watchdog is a plain file of the test's,
which it reads (a feed is `.`, the magic close `V`). Every wait is bounded in real time (10 s); a
block is a named failure, with the lines read so far.

**No verdict depends on the machine's speed.** A run of 30 ms that the supervisor sees dead a second
late — a machine under load — is a run that held `stable_ms`, and a test that counted on it being
short goes red on correct code. The cases that judge such durations (a run short or held, a
restart's delay, the lifting of the mark, a grace, a signal's retry) turn the supervisor with
`Supervisor::turn_at` on the test's clock: it moves 10 ms a turn, and stands still while a real
event is due — a process that dies by itself running, a process the kernel took a SIGKILL (or a
SIGTERM it does not ignore) for and not yet reaped, a process the test makes exit by a file. Each
of those durations is then exact, to the turn, on every machine. The cases on the wall clock judge
only what a slower machine cannot redden: an event waited for (10 s), a window in which something
must not happen, a duration that a slower machine only lengthens, measured from an instant before
it starts, and the freeze after three periods of silence, which the supervisor's own lateness does
not set off (each turn takes the heartbeats waiting before it judges): a process the test makes
beat is not starved of 200 ms past its period.

| Test | What it proves |
|---|---|
| `a_process_that_beats_is_left_alone` | a process beating every 100 ms, and one that does not beat, run 2 s (twenty periods) with no stop, no restart, nothing ignored, no watchdog opened nor named in the journal (its configuration names none); each got the two arguments, or none, as its configuration says (the child exits otherwise) |
| `a_dead_process_is_restarted_with_backoff` | on the test's clock: a process that dies after 30 ms is restarted after 100, 200, 400, 400, 400 ms (the cap), each start exactly that delay after its death; marked « does not hold » once, at its third short run; one made to exit after 1.2 s, past `stable_ms` (1 s), is restarted 100 ms after, every time, and never marked; one marked that is then let live: « holds again » exactly when its run reaches `stable_ms`, marked once only |
| `a_frozen_process_is_killed_then_restarted` | a process that beats three times then lives on silent: frozen after at least 3 periods, SIGTERM to its pid, reaped (signal 15), restarted under another pid after the first delay, beating; the old pid gone |
| `an_absent_program_is_journaled_and_retried_at_a_bounded_pace` | a program that is not there: « cannot start » with its path, tried again after 100, 200, then 300 ms (the cap), no faster; marked once at its fifth try; the process configured after it starts and beats, untouched |
| `malformed_and_unknown_heartbeats_are_ignored_and_counted` | three datagrams that are not heartbeats (not JSON, an unknown type, 2 000 bytes), a heartbeat of a publisher not configured, and heartbeats in a process's name from another pid every 50 ms: each kind journaled once, all counted in the report (`malformed 3`, `unknown` 1 + the impostor's), nobody stopped — and the process whose name the impostor used, silent, is frozen all the same; a period announced 250 ms against 100 configured: journaled once, counted, the configured one judging |
| `sigterm_stops_every_process_then_the_supervisor` | SIGTERM to the supervisor: SIGTERM to its three processes, each stopped (signal 15), none started again, « every process stopped », status 0; their pids gone |
| `a_process_that_ignores_sigterm_is_killed_at_the_delay` | `stop_grace_ms` 500: a frozen process that ignores SIGTERM gets SIGKILL no sooner than 500 ms after it (exactly then on the test's clock: case 16), is reaped (signal 9) and restarted; at the supervisor's stop, a beating one that ignores SIGTERM the same; then status 0 |
| `the_watchdog_is_fed_by_the_turn_and_by_nothing_else` | the library's supervisor, turned by the test: armed, nothing written; one byte per turn, five turns five bytes; 600 ms (twelve `TICK`s) without a turn, not one byte more — a feed from a thread or a timer would write; dropped after its processes stopped, not run to its end: no `V` |
| `a_frozen_supervisor_no_longer_feeds_the_watchdog_and_sigterm_disarms_it` | the binary: « watchdog armed » with its timeout, unverified (a plain file); fed while it runs; SIGSTOP, once the kernel says it is stopped: not one byte in 600 ms; SIGCONT: fed again; SIGTERM: « every process stopped », then « watchdog disarmed », status 0, the file's last byte its only `V` |
| `sigint_disarms_the_watchdog_and_sigkill_leaves_it_armed` | SIGINT: disarmed, the `V` last, status 0; SIGKILL after feeds: no `V` |
| `a_watchdog_that_cannot_be_armed_is_a_refusal_to_start` | a watchdog absent, and one that cannot be opened for writing (a directory): « not started: the watchdog … cannot be armed » with the reason, status 1, nothing supervised, no process started |
| `the_fallback_starts_its_replacement_once_what_it_replaces_is_reaped` | on the test's clock, `unstable_after` 3: the process declaring the fallback dies three times, its third exit says « not started again »; one `err` line names it, the one stopped with it and the replacement; the replacement not started before; the one stopped, alive, gets SIGTERM, lingers 500 ms, writes the instant of its death and exits — the replacement starts after it is reaped, the instant of its start after that of the death; then 2 s (five backoffs of the cap): neither started again, the replacement once, the process the fallback does not name (its death watched) untouched; the stop, clean |
| `a_death_alone_or_a_run_that_holds_does_not_set_off_the_fallback` | on the test's clock: a process whose every run lasts past `stable_ms` dies again and again — three deaths waited for, each restarted after the first delay (its count back at zero) —: never marked, its replacement never started; one that dies `unstable_after` − 1 times then holds `stable_ms`: not replaced — and killed young again, it falls back at its third new short run, not its first (its count was reset); the stop ends the reserve never started, clean |
| `the_replacement_is_supervised_like_the_others` | on the test's clock, a replacement that dies at 30 ms: restarted after 100, 200 ms, marked « does not hold » (`err`) with the rate it is started again at, and started again after it, run 6 and on; what it replaced, never |
| `a_refused_signal_is_said_and_sent_again_until_it_is_taken` | on the test's clock, a frozen process that ignores SIGTERM, its signals refused: « SIGTERM to pid … refused: Operation not permitted » (`err`), exactly at the grace « alive 500 ms after its SIGTERM, refused 1 times: SIGKILL », the SIGKILL refused (`err`); sent again twice, each exactly a second after the one before, no line more, `signals refused` in the counters, alive, not started again, not stopped; its signals taken: « SIGKILL … taken, after » three refusals or more, reaped (signal 9), run 2 |
| `a_process_that_cannot_be_killed_is_neither_started_again_nor_replaced` | on the test's clock, a fallback goes off; the process it stops, its SIGTERM and SIGKILL refused (`err` each), alive for 2 s: one run of it, no replacement started, no reaping; its signals taken: killed, reaped, « dead and reaped; starting », then the replacement's start |
| `the_stop_ends_with_a_survivor_said_and_the_watchdog_armed` | the stop, every signal refused: the SIGTERM and SIGKILL refused (`err`), each survivor named with its pid and « SIGKILL refused » (`err`), « stopped, 2 not » (`err`), « watchdog left armed » (`err`), `run` false, no sooner than 3.3 s after the SIGTERM (300 ms of grace and 3 s), no « every process stopped », the watchdog fed and never a `V`; the survivors alive |
| `the_exit_status_holds_when_standard_error_is_closed` | the binary, standard error open and a pipe without its reader: no argument and two arguments 2, a configuration refused 2, its socket that cannot be bound 1, its watchdog absent 1 — each the same both ways, never a panic's 101 |
| `signals::tests` | the kernel's sender reaches a child; the signals' names |
| `config::tests` | the defaults are the contract's, no watchdog among them; the two arguments after a process's own, none for a process that does not beat; the backoff doubles to its cap and never overflows; a watchdog is its device and its timeout, 2 to 3 600 s; a fallback's names resolved, its replacement in reserve, the others not; thirty-seven mistakes refused, each with its reason, thirteen of them a fallback's; the product image's configuration (`image/br2-external/board/zero2w-ost/overlay/etc/cyclops/supervisor.json`) accepted, its watchdog `/dev/watchdog0`, 15 s, its fallback the liaison's — the liaison and `shc` stopped, `shc-serial` in reserve, on `/dev/ttyAMA0` |
| `watchdog::tests` | glibc's numbers of a device; the timeout read back in a sysfs of the test's for `/dev/null`'s numbers, unread for a plain file or a driver that publishes nothing, an error for a device absent or a timeout that is not a number; a timeout the driver does not have refused before the device is opened; a feed one byte, the `V` from the disarm alone, a drop without it; a failed feed said once (`/dev/full`), its recovery once |
| `journal::tests` | a line is one syslog datagram with its priority (`err` 27, `warning` 28, `info` 30), tag and pid; a journal absent counts the line lost, and a line taken is not |

**Not proven by a test**: a process stuck in the kernel after SIGKILL (no test makes one; its stop
takes the survivor's path that a refused SIGKILL proves); the kernel's own refusal of a signal (a
host makes it only on another uid's process; the substitute proves the supervisor's conduct); the
supervisor on the Pi, under the image's syslogd — the image's proof plays it under qemu, its
watchdog a plain file (`4_Firmware/image/README.md`); a real watchdog device, its read-back and the
board's restart, which only the Pi does (the image's README, « What the human checks »).
