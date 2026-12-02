# cyclops-collector — the record of the liaison's socket

**Date** : 2026-10-19
**Dernière révision** : 2026-11-14
**Statut** : actif — ring 2 of the workshop's `plans/anneaux-noyau.md`, the first process that
wires a frontier of ring 1 (`cyclops-record`); in the product image, started by the supervisor
(`4_Firmware/image/README.md`); the camera is its ticket 2/2
**Référencé par** : `CLAUDE.md` (§ Harness), `4_Firmware/Cargo.toml`, `4_Firmware/image/README.md`,
`7_Docs/contrat-enregistrement.md`

`cyclops-collector` is a client of the liaison's socket (`7_Docs/contrat-socket-liaison.md`). It
subscribes to the liaison's states and events and writes **every line it receives, as it is**,
into the session record of `cyclops-record` (`4_Firmware/record/README.md`, the contract of the
format, of its writer and of its durability), in the files of a directory. **Every loss it sees is
written too**, as a record of its own. The first light records raw nights this way, and the
replay runs on them offline.

- [What it does not do](#what-it-does-not-do)
- [Running it](#running-it)
- [What it writes: the sources](#what-it-writes-the-sources)
- [The connection, and `since`](#the-connection-and-since)
- [The holes](#the-holes)
- [The files](#the-files)
- [The boot's identity](#the-boots-identity)
- [The free-space floor](#the-free-space-floor)
- [Durability](#durability)
- [An I/O error](#an-io-error)
- [Keeping up](#keeping-up)
- [The heartbeat](#the-heartbeat)
- [Dependencies](#dependencies)
- [Limits](#limits)
- [Tests](#tests)

## What it does not do

- **The camera**: ticket 2/2, once the camera's contract (#177) is merged and a camera process
  hands out its frames.
- **Deleting anything**, even at the free-space floor: it stops ([The free-space
  floor](#the-free-space-floor)). Who deletes, and when, is open (`7_Docs/contrat-enregistrement.md`
  § 9).
- **Inspecting a record**: no tool here. `cyclops_record::Reader` reads the files.
- **Asking the liaison anything**: no request, only its `hello` and its subscription.
- It interprets a line only for its type, its date and its number, and never rewrites it.

## Running it

From `4_Firmware/`:

```
cargo run --locked -p cyclops-collector -- --dir PATH [--socket PATH] [--sync-ms N]
    [--max-file-bytes N] [--floor-bytes N] [--boot-id PATH] [--supervisor PATH] [--heartbeat-ms N]
```

| Option | Default | What it sets |
|---|---|---|
| `--dir PATH` | (required) | where the session's files are written; the directory must exist: the collector does not create it, so a directory that is lost shows up as a lost directory, not as a fresh one |
| `--socket PATH` | `/run/cyclops/liaison.sock` | the liaison's socket (contract § 1) |
| `--sync-ms N` | 1000 | how often the records appended are made durable ([Durability](#durability)) |
| `--max-file-bytes N` | 67 108 864 (64 MiB) | a new file before a record would take the current one past N bytes ([The files](#the-files)) |
| `--floor-bytes N` | 67 108 864 (64 MiB) | no write takes the free space of `--dir`'s filesystem below N bytes ([The free-space floor](#the-free-space-floor)); the product image gives its own (`4_Firmware/image/README.md`) |
| `--boot-id PATH` | `/proc/sys/kernel/random/boot_id` | where the kernel's identity of this boot is read, written first in each file ([The boot's identity](#the-boots-identity)); a test gives its own |
| `--supervisor PATH` | none | the supervisor's datagram socket for the heartbeat; without it, no heartbeat |
| `--heartbeat-ms N` | 1000 | the heartbeat's period |

`--supervisor` and `--heartbeat-ms` are the arguments of the liaison's contract § 7. The
collector says on its standard error what it writes, each hole it records, and why it stops. When
it cannot go on ([An I/O error](#an-io-error), a boot's identity it cannot read), it exits with
status 1; **at the free-space floor, or started below it, with status 3**; 2 for a bad command
line.

## The journal

What the collector says on its standard error — what it writes, each connection and each cut,
each hole it records, why it stops — goes through the liaison's journal,
compiled here from its file (`../liaison/src/journal.rs`, `src/lib.rs`; `../liaison/README.md`,
« The journal »): the loop puts the line in a queue bounded at 64 KiB
and returns; a thread of the journal's own writes it. On the product image that stream is a FIFO
read by BusyBox's `logger` (`../image/README.md`, « The start, the users, the UART, the
journal »). **The `logger` dead**: the writes fail (`EPIPE`), the lines are lost and counted, the collector goes on
recording and beating, and its journal stays dead until it is started again. **The `logger`
held**: the pipe fills, then the queue; the lines past it are lost and counted, and the loop never
waits. Once it reads again, the first line written is preceded by `cyclops-collector: journal:
<n> lines lost`. The journal is a copy for the human: the holes are in the record whatever becomes
of it. The exit statuses (1, 2, 3) do not depend on it; the last lines are given 200 ms at most to
leave. Before #383 a dead `logger` made the next line panic, which stopped the record.

## What it writes: the sources

A record has a source, a kind, a date (ns of `CLOCK_BOOTTIME`), a number in its source, and a
payload. In a file, for each source, the date does not go back and the number goes forward: the
writer refuses anything else (`record/README.md`, « The writer »). The collector writes four
sources:

| Source | Kind | Date | Number | Payload |
|---|---|---|---|---|
| `liaison.state` | `state` | its `at_ns` | its `seq` | the line received, byte for byte, without its `\n` |
| `liaison.event` | `event` | its `at_ns` | its `seq` | the line received, the same |
| `liaison` | its `type`: `hello`, `gap`, `goodbye`, `response`…; `unknown` (a type this version does not know); `malformed` (not a message) | **its reception** | **the collector's count**, from 1, for this run of the collector | the line received, the same |
| `collector` | `boot`, the first of the source in each file ([The boot's identity](#the-boots-identity)); else the hole's kind ([The holes](#the-holes)) | **when it is written**: a hole's detection, a file's opening | the collector's count, from 1, for this run of the collector | a JSON object of the collector's |

- **The states and the events** carry their own date and number in the contract (§ 3.1, § 3.2):
  the record keeps them, not the time the line arrived. They are numbered separately by the
  liaison, so they are two sources.
- **The rule for a line that has no date nor number of its own** (`hello`, `gap`, `goodbye`, a
  `response`, a line of a type this version does not know, a line that is not a message): it is
  dated at its reception on `CLOCK_BOOTTIME` and numbered by the collector, in the source
  `liaison`. The `instance` of a `hello` is not a date of the `hello`: it is when the liaison
  started (contract § 2). It stays in the payload.
- **The payload is the line, never re-encoded**: no field reordered, no number rewritten, no
  escape changed. A replay hands out exactly what a client of the socket saw.
- A record is never forced. A line the writer refuses is a hole of its own (`refused`, below),
  and its line is in that hole.

## The connection, and `since`

1. The collector connects to the socket and waits for the liaison's `hello` (the liaison speaks
   first, contract § 2). It answers with its own `hello` (`peer`: `collector`) and subscribes to
   the states and the events.
2. **`since`** (contract § 9):
   - **The first connection** of a run of the collector, and **another run of the liaison** (another
     `instance`): no `since`. The record goes on from the current state.
   - **A connection back to the same run** (the same `instance`): `since` is the last event
     number received. Nothing has been written after that event, so what the liaison still
     keeps comes in order, and the writer takes it.
   - **On a connection that stays open, the collector never asks `since`** [the architect's rule
     of reprise]. The events asked again would arrive after others already written, and the
     writer would refuse them. A jump in the event numbers is only written as a hole.
3. **A liaison of another major version** answers a client's `hello` with a `goodbye` and closes
   (contract § 2). The collector does not send its `hello`: it records the liaison's, writes the
   hole `incompatible`, and waits, connected, for the liaison's next run. It does not try again
   in a loop.
4. A connection lost: the hole `disconnected`. The collector connects again every 250 ms
   (`RETRY`), and says once on its standard error why it cannot.

## The holes

**No silent loss.** Each hole the collector sees is a record of the source `collector`, of a
named kind, dated on `CLOCK_BOOTTIME` when the collector detects it, with a JSON object as its
payload:

| Kind | When | Payload |
|---|---|---|
| `event_gap` | an event whose number is past the next one expected, on a connection: the liaison dropped the events between (a slow subscriber, § 3.3), or they were published before the subscription (from 1, the first event of a fresh subscription) | `instance`, `first` and `last`: the numbers missing |
| `gap` | the liaison's `gap`, its answer to `since` (§ 9): it no longer keeps those events. Its line is also recorded, as it is, in `liaison` | `instance`, `first` (`since` + 1), `last` (`first_kept` − 1) |
| `disconnected` | the connection, after its `hello`, closed or broken | `instance`, `last_event`, `partial_bytes` (an unfinished line, lost), `why` |
| `reconnected` | a `hello` of the same run after a cut | `instance`, `since` (asked), `lost_at_ns` (the cut) |
| `new_instance` | a `hello` of another run of the liaison: the first hole of the new file | `previous`, `last_event` (the last one received from it: those after it are unknown), `instance` |
| `refused` | a line the writer refused (its date goes back, or its number does not go forward, for its source) | `source`, `kind`, `at_ns`, `seq`, `error`, `refused` (how many in this run), `line` (the line, as a JSON string) |
| `line_too_long` | a line past the framing's 1 MiB (`cyclops_messages::framing::MAX_LINE`), skipped whole | `head` (its first 64 bytes), `limit` |
| `io_error` | an I/O error on a file: the first hole of the next file | `file`, `error`, `records` (appended to it), `synced` (of them, made durable by its last `sync`) |
| `incompatible` | a liaison of another major version: nothing of that run is recorded but its `hello` | `instance`, `liaison`, `collector` (the versions) |
| `floor` | the free-space floor reached: written in place of the record that would have taken the free space below it, made durable, **the last record of the run** ([The free-space floor](#the-free-space-floor)) | `floor_bytes`, `free_bytes` (read before it), `needed_bytes` (what the record not written would have taken, with this one's room), `source`, `kind`, `bytes` (that record; `null` when it was a new file of a new run of the liaison) |

**What the holes add up to.** Within a run of the liaison, every event number is either a record
of `liaison.event` or between `first` and `last` of an `event_gap`, a `gap`, or a `refused`
record (its `seq`). The exception is the events after the last one received from a run that
ended: `new_instance` gives that last number, and nobody can know how many came after it. **After a
`floor`**, nothing of any source is recorded until the first `boot` of the next run of the
collector, of the same boot (`7_Docs/contrat-enregistrement.md` § 6): the collector stopped, and
what the liaison published meanwhile is unknown.

**A jump in the state numbers is not a hole.** States are last values (contract § 3.1, § 3.3).
The liaison replaces a state its subscriber has not read yet, so a jump in `seq` means the
collector has the most recent one. No record is written for it.

## The files

- **Names**: `session-<run>-<file>.cyrec`, `<run>` on 8 digits and `<file>` on 6, from 1. A
  **session** is one run of the collector. `<run>` is one more than the largest run already in the
  directory, so it never depends on a clock (the Pi has no real-time clock, and `CLOCK_BOOTTIME`
  starts again at each boot). Sorted by name, a directory's files are in the order they were
  written, run after run, up to 99 999 999 runs.
- **A file is never rewritten**: the writer creates it with `create_new`. If the name is taken
  (another writer in the directory), the creation fails and the collector stops
  ([An I/O error](#an-io-error)). It never writes over the file.
- **Each file starts with the collector's `boot`**, the boot's identity
  ([below](#the-boots-identity)): the first record written in it.
- **A new file** is opened:
  - before a record would take the current file past `--max-file-bytes`. A file with no record
    yet but its `boot` takes any record, so a file is larger than the bound only if it holds one
    record that is;
  - for a new run of the liaison (another `instance`): its numbers start again from 1, and the
    writer refuses them in the same file. The old file is made durable (`sync`) before the new
    one opens;
  - after an I/O error ([An I/O error](#an-io-error)).
- **Reading a session**: its files, sorted by name, to `Reader::open` — for example the run 42,
  `session-00000042-*.cyrec`, sorted. The reader merges them in time order. **Several runs read
  together only if they are of one boot**: the same `boot_id` in their `boot` records. Their dates
  are then on one clock, `CLOCK_BOOTTIME`, and merge. Two runs of two boots never: each boot starts
  `CLOCK_BOOTTIME` again from zero, and the reader would interleave two clocks that have nothing in
  common (`7_Docs/contrat-enregistrement.md` § 2.2).

**Why 64 MiB by default.** At four states a second (§ 3.1), a state of the liaison is a record of
about 4 090 bytes, tracking ([Limits](#limits), measured on the host): 64 MiB holds about
1 h 08 min of the liaison. A record header altered by the card loses the rest of its file to the
reader (`record/README.md`, « Limits »), so that loss is bounded to one file. It is a parameter: the
bound has not been measured on the Pi.

## The boot's identity

**Where it is written**: in **every file**, the record of the source `collector`, kind **`boot`**,
payload `{"boot_id":"<id>"}` — the kernel's `boot_id` of the boot the file is written in, read
once at start from `--boot-id` (`/proc/sys/kernel/random/boot_id`: it changes at each boot, and
any user reads it). It is **the first record written in the file** and the first of its source
there; one per file, never another. A reader finds it by its source and its kind, not by its
place: the reader orders a file by date, and a state the liaison published just before the file
opened (its `at_ns`) is read before the `boot`, which is dated when the file opens.

**What it answers**, from the files alone: **two files are of one boot if their `boot` records
carry the same `boot_id`**, of two boots otherwise. The runs of one boot share `CLOCK_BOOTTIME`:
their files read together, and the time between a run's last record and the next run's `boot` is
time nobody recorded. A `boot_id` the collector cannot read (absent, not 1 to 64 printable
characters): it says so and exits 1, before any file.

The `boot` is not a hole: it says nothing lost. It is numbered in the collector's count like the
holes, so a hole and the `boot` of a file opened just before it keep their order.

## The free-space floor

**No write of the collector takes the free space of `--dir`'s filesystem below `--floor-bytes`**
(`7_Docs/contrat-enregistrement.md` § 9, C4). The other durable writers of the same disk must still
be able to write: in the product image, the fiches, the hand controller's EEPROM, the camera's
frames ([the image's README](../image/README.md), its floor and why).

- **The free space** is what a writer without privilege can still take: `fstatvfs` on the
  directory, held open, `f_bavail` blocks of `f_frsize` bytes. The blocks the filesystem keeps for
  root do not count: the other writers run under their own users, without capability.
- **Each write counts at most** its bytes rounded up to the filesystem's block, and one block more
  (a write across a block's end, an inode, a directory's entry). A record needs that much **and the
  room of a `floor`** above the floor; a new file, its header, its `boot` and the room of a `floor`.
  The free space is read before every record: what the other writers took meanwhile counts.
- **Before a record would take the free space below the floor**, the collector writes **`floor`**
  in its place (the floor, the free space read, what was needed, the record not written:
  [The holes](#the-holes)), makes it durable (`sync`), says it on its standard error (`stopped at
  the free-space floor: …`), and **exits with status 3**. The room each write left for it is what
  makes it fit. It deletes nothing, rewrites nothing.
- **Started below the floor** (a new file would not fit), it **creates no file**, says so
  (`below the free-space floor at start: …`) and exits 3. **The supervisor starts it again** as it
  does any process that dies: after 1 s, doubled at each short run up to 60 s, and marked « does not
  hold » after five (`7_Docs/contrat-superviseur.md`); each start below the floor adds no file and
  a few lines to the journal (the supervisor's, and the collector's own). **Once space comes
  back** — a human frees runs — the next start opens the next run: its first `boot`, of the same
  boot, says when. What the sources published between the `floor` and that `boot` is the hole
  (`7_Docs/contrat-enregistrement.md` § 6).
- **An I/O error at the floor**: the file it poisoned cannot take the `floor`, and a new file must
  fit above the floor before it is opened. If it does not, the collector says so on its standard
  error alone and exits 3: the record ends with the poisoned file ([An I/O error](#an-io-error)).

## Durability

| When | What is durable |
|---|---|
| a file opened | the file, its header and its name in the directory (`Writer::create`: two `fsync`) |
| each record | its bytes are in the kernel when `append` returns: **the death of the process loses nothing** (`SIGKILL` included) |
| every `--sync-ms` (1 s), if records were appended | every record appended before it is on the storage (`fsync` of the data) |
| a file closed (a new file, a new run of the liaison) | its last records, by a `sync` before the next file opens |

**What a power cut loses at most**: the records appended since the last `sync` that returned —
one `--sync-ms` of records (1 s by default) when the loop keeps its cadence, more if a `sync`
blocked the loop longer than that ([Keeping up](#keeping-up)). Nothing before it: the reader reads
each file up to its last whole record that reached the storage (`End::Torn`, or `End::Defect` for
the zeros a filesystem can leave after a cut). The kernel may write back earlier, but nothing
guarantees it.

**The sync at closing** is the `sync` of each file the collector closes. The collector has no end
of its own but a fatal error, and it has no signal handler. A handler takes either `unsafe` (which
the workspace forbids) or a dependency. So `SIGTERM`, like `SIGKILL`, ends the process at once, and
the supervisor kills the processes (architecture, Q8). Nothing appended is lost by that. Only a
power cut that follows within the next `--sync-ms` can lose the records after the last `sync`: the
same bound as above.

## An I/O error

An I/O error poisons the file's writer (`record/README.md`, « The writer »): a write that failed
left part of a record, and a failed `fsync` may have lost pages. The collector then:

1. opens **a new file** of the same run (the next `<file>`), which starts with its `boot`, if the
   free space allows it above the floor ([The free-space floor](#the-free-space-floor));
2. writes there the hole `io_error`: the old file, the error, how many records it has and how
   many of them the last `sync` made durable. A power cut may lose the others, and a torn last
   record is not read;
3. writes there **the record that failed** (or the `sync` that failed is done with), so the line
   is not lost.

**If no new file can be opened** (the disk full, the directory lost or no longer writable, a name
taken), or if the new file fails too, the collector says why on its standard error (`cannot open
a new file …`, `i/o errors on two files in a row …`) and exits with status 1. It does not loop
and does not block: the supervisor decides what comes next.

## Keeping up

**The collector never slows the liaison down.** The liaison never waits for a client
(contract § 3.3): each client has a bounded queue on a non-blocking socket. The collector must keep
up, and **when it does not, the loss shows**:

- a state it has not read yet is replaced by the most recent one: it is a last value, and that is
  no hole;
- an event beyond 64 KiB pending is dropped: the hole `event_gap`, with its numbers;
- the liaison closes a client only when its responses, its `hello`, a `gap` or a `goodbye` pass
  256 KiB unread. The collector asks nothing, so that does not happen to it.

The loop turns as fast as lines come: a read of 64 KiB at most, each whole line parsed once (its
type, date and number), two `write` calls per record (the writer's). **A `sync` blocks the loop**
for as long as the card takes to flush. Meanwhile the socket's buffer and the liaison's 64 KiB
hold the events. A flush longer than they cover drops events, and the record says it. Neither the
collector's throughput nor a flush's duration has been measured on the Pi Zero 2 W's SD card.

## The heartbeat

The collector sends the heartbeat of `cyclops-messages` (`HeartbeatSender`, the liaison's) **from
its main loop**, with publisher `collector`, to `--supervisor PATH`, every `--heartbeat-ms`. The
loop is single-threaded: each `Collector::turn` sends the beat when it is due, and nothing else
sends it. **A frozen loop stops it**, and it comes back with the loop. A `sync` that blocks
longer than the supervisor's tolerance stops it too, as it should. Sending never waits: a
supervisor that is absent or slow loses beats, which are counted by the sender.

## Dependencies

| Crate | Why |
|---|---|
| `cyclops-record` (workspace) | the format and its writer |
| `cyclops-messages` (workspace) | the `hello`, the subscription, the line decoder, the heartbeat |
| `rustix` 1 (Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT) | `CLOCK_BOOTTIME` and `fstatvfs` (the floor), which std does not read, without `unsafe` (its features `time` and `fs`). Already in the lock: the liaison reads the same clock through it |
| `serde_json` 1 (MIT OR Apache-2.0) | the payloads of the collector's own records, JSON objects like the lines beside them, their strings escaped as JSON escapes them. Already in the lock, through `cyclops-messages` |

## Limits

- **A liaison that is alive but frozen** keeps its connection open and sends nothing. The collector
  waits, and writes no hole. The record shows it by the missing states: the liaison publishes one
  every 250 ms (§ 3.1).
- **An unfinished line at a cut** is lost (`partial_bytes`). An event in it is asked for again by
  `since` if the same run comes back, and a state is a last value.
- **The events of a run that ended**, after the last one received, cannot be counted
  (`new_instance`).
- **Two collectors in one directory** are not a case the collector handles. Each takes a run of
  its own, but two that start together can pick the same one: the second's creation then fails
  on a taken name, and it stops without writing over anything.
- **More than 99 999 999 runs** in a directory would break the sorting by name. **More than
  999 999 files** in a run would too.
- **The size of a night, measured on the host: 58 968 903 bytes an hour** (59.0 MB, 56.2 MiB).
  How: the real liaison (`cyclops-liaison --tcp … --relay 127.0.0.1:0 --no-time-origin
  --no-rate-offset-mark`) against the fake mount's bridge (`cyclops-fake-mount-bridge --shc
  127.0.0.1:0 --setup ':S!3#' --setup ':St+45*00:00#' --setup ':Sg+000*00:00#' --settle 2`, at
  `--speed 1`), its session identified, tracking on (`:Te#` sent through its relay, answered `1`;
  the states' `mount.status.tracking` true), the collector on its socket; the growth of its files
  over 600 s, after a minute's warm-up. Nearly all of it is the states: **a state of the liaison is
  a record of about 4 090 bytes** (its line and the record's header, 64), four a second (2 640
  states in 660 s, 3 events). Not in it: a hand controller on the relay, gotos, gestures — each
  adds events, and the hand controller changes values of the state; neither was measured. **A
  night of 10 hours is of the order of 590 MB**: on the product image's root filesystem, with its
  floor, about 12 hours fit ([the image's README](../image/README.md)).
- **Not measured on the Pi**: the throughput, the duration of a `sync` on its SD card.

## Tests

From `4_Firmware/`: `cargo test --locked -p cyclops-collector`. They run in `ci/check.sh`. **The
liaison is played** by a test server (`tests/common/mod.rs`) that speaks the socket's contract
with the types of `cyclops-messages`. It is not the real liaison against the fake mount, because
the cases to prove — event numbers skipped, states replaced, a `gap`, a new run, a line the writer
refuses — are scripted there to the byte. The real liaison makes them only under load or at a
restart, at moments a test does not choose. The collector is its binary, a child process. Its
files are read back by `cyclops_record::Reader`. Every wait is bounded (10 s): a block is a named
failure.

| Test | What it proves |
|---|---|
| `a_scripted_session_is_read_back_line_for_line` | the round trip: each line sent (one written by hand, with spaces, escapes, a non-ASCII letter and `1.50`) is a record, byte for byte without its `\n`, with its date and its number; the `hello`, a type unknown and a line that is not a message in `liaison`, numbered 1, 2, 3; a first connection asks no `since`; no hole but the cut |
| `a_slow_subscriber_s_lost_events_are_a_hole_its_replaced_states_are_not` | events skipped: `event_gap` with the numbers missing (1–2 before the subscription, 6–8, 11–13), each dated at the event that shows it; states skipped: no hole |
| `a_line_too_long_is_a_hole_and_the_next_one_is_read` | a line past 1 MiB: `line_too_long` with its head; the next line recorded |
| `a_message_the_writer_refuses_is_a_hole_that_carries_its_line` | a date that goes back, a number that does not go forward, for a state and for an event: neither forced nor lost — `refused`, counted, its line in it; a refused event is no jump in the numbers |
| `killed_while_writing_its_file_reads_to_the_last_whole_record` | `SIGKILL` while states of 200 kB are written: the file reads `Complete` or `Torn`, every record read a line sent, in order. The kill has landed between two records in every run so far: a file cut inside a record is proven at every byte by `record`'s `damage.rs` |
| `a_socket_cut_and_back_asks_since_the_last_event` | cut, back: `since` 5, the events kept come back, no hole; cut, back: `since` 8, the liaison's `gap` (9–11) recorded as it is and as a hole, between the return and the next cut; one file |
| `a_new_run_of_the_liaison_opens_a_new_file_and_the_old_one_is_complete` | another `instance`: no `since`, a new file that starts with `new_instance` (the previous run, its last event); the old file `Complete`, with all its records; both read together |
| `a_liaison_of_another_major_version_is_a_hole_and_no_subscription` | a `hello` of major 2: recorded, the hole `incompatible`, and nothing sent to the liaison |
| `an_io_error_opens_a_new_file_and_the_record_goes_on` | under `ulimit -f` (`SIGXFSZ` ignored), writes fail with `EFBIG`: a new file each time, each starting with the `io_error` of the one before, every state recorded once |
| `an_io_error_with_no_new_file_possible_ends_the_collector_named` | the same, its directory removed: status non-zero, `cannot open a new file` on its standard error, within the bound |
| `files_change_at_the_size_given_and_the_session_reads_back_whole` | `--max-file-bytes 4096`: at least three files, none past 4 096 bytes, named run 8 (a run 7 file was there, untouched), the session read whole by `Reader::open` |
| `the_heartbeat_goes_to_the_path_given_at_the_period_given` | `--supervisor`, `--heartbeat-ms 100`: beats on that path, numbered from 1, `period_ns` 100 ms, the collector's pid, no faster than the period |
| `the_heartbeat_stops_while_the_loop_is_frozen` | in the process: no `turn`, no beat; the loop turning again, the beats back, none sent meanwhile |
| `every_file_says_its_boot_and_two_boots_are_told_apart` | `--boot-id` given: run 1 in several files (`--max-file-bytes 4096`) and run 2 under one `boot_id`, run 3 under another; in every file one `boot`, the first of the source `collector`; runs 1 and 2 show it equal, run 3 different. The default, the kernel's, in `a_scripted_session_is_read_back_line_for_line` |
| `a_boot_id_that_cannot_be_read_is_named_and_no_file_is_opened` | `--boot-id` absent: status 1, `cannot read the boot's identity`, no file |
| `the_collector_never_takes_free_space_below_its_floor` | in the process, on a disk of a bounded size played by the test (its capacity less the directory's files, in blocks of 4 KiB; the collector's count of a write is never less than what the write takes of it): an old run of 64 KiB, 96 KiB above a floor of 256 KiB, states of 2 kB as fast as the collector takes them — the collector stops on its own, the space left at least the floor and less than 32 KiB above it, every state up to the stop recorded in order |
| `the_stop_at_the_floor_is_in_the_record` | the same: the run's files `Complete`, its last record the one `floor`, its floor, the free space read (at least the floor, short of what was needed), in place of a state; the end said `stopped at the free-space floor`, the `floor` made durable, an end of status 3 |
| `below_the_floor_a_restart_creates_no_file_and_above_it_the_record_resumes` | the same, then started again three times below the floor: refused (`below the free-space floor at start`), no file created; the old run removed, as a human frees space: the next run, its `boot` of the same boot after the `floor`, the liaison recorded again; read together, the `floor` is followed by that `boot`, nothing between |
| `a_collector_started_below_its_floor_says_it_and_creates_no_file` | the binary on the real filesystem (`fstatvfs`), `--floor-bytes` above any disk: status 3, `below the free-space floor at start`, no file |
| `journal::a_dead_journal_neither_kills_the_collector_nor_stops_its_record` (`tests/journal.rs`) | its standard error a pipe read until `writing …`, then closed: two connections cut by the liaison, their events and holes all recorded, the loop beating all along (ten beats at least, none missing; how fast is not judged, #569), the collector alive |
| `journal::a_held_journal_never_holds_the_collector_s_loop` | the pipe full before it starts, never read: the same; read again, its first line comes |
| `files::tests` | a name says its run and its file and sorts in their order; other names are not the session's; a write's count, in blocks and one more, without overflow; the largest `floor` fits the room left for it; `fstatvfs` reads whole blocks; a `boot_id` read as the kernel writes it, refused empty, with a space, too long, absent |
| `collector::tests` | every source and kind is a name the record takes (16 bytes at most) |

**Not proven by a test**: the durability of a `sync` (only a power cut shows it, and
`record/README.md` says the same of its writer), and the throughput on the Pi; the floor on a real
filesystem that fills (the free space of a test's disk moves with every other writer of the
machine: a played disk proves the stop, the binary's start below the floor proves `fstatvfs`).
