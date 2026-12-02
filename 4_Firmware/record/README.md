# cyclops-record — the session record

**Date** : 2026-10-19
**Dernière révision** : 2026-10-19 (#287, the public surface narrowed to what is used — [The API](#the-api))
**Statut** : actif — ring 1 of the workshop's `plans/anneaux-noyau.md`; the collector (`4_Firmware/collector/`, ring 2) writes the liaison into it
**Référencé par** : `CLAUDE.md`, `4_Firmware/Cargo.toml`, `4_Firmware/collector/`

A Cyclops session is made of **sources**: the camera (its frames, a few MB each), the liaison (its
states and events), the commands sent; later the measure and the pointing. This crate is **the
format of a session's record and its tools**: a writer that appends records to a file and survives
a power cut at any byte, a reader that merges the sources of one or several files in time order in
bounded memory, and the **replay**, which hands out the records under a virtual clock, the same bit
for bit every time (the spec's « La tenue »: a first light records raw nights, and a deterministic
replay runs the estimator on them offline; annex E § 2.4 of the synthesis).

It is ring 1: it encodes, decodes and validates, with no policy. Its one exception to the rules of
the kernel is that **it reads and writes the files it is named**, and nothing else: no socket, no
clock read (the dates are the records'), no thread. Dependencies: none, `std` only.

- [What it does not do](#what-it-does-not-do)
- [The API](#the-api)
- [A record](#a-record)
- [The format](#the-format)
- [Versions](#versions)
- [The writer](#the-writer)
- [Durability](#durability)
- [A power cut, an altered byte](#a-power-cut-an-altered-byte)
- [The reader and its order](#the-reader-and-its-order)
- [The replay](#the-replay)
- [Limits](#limits)
- [Tests](#tests)

## What it does not do

- **It does not interpret the payloads.** A payload is the bytes of its source's own contract (a
  message of `cyclops-messages`, a `.cyraw` frame); the crate depends on neither.
- **It collects nothing.** Subscribing to the liaison, receiving the frames, choosing when to make
  them durable, naming files, starting a new file: the collector's (ring 2).
- **It decides nothing for a source.** A source whose numbers start again (the liaison numbers its
  events from 1 at each run) is refused in the same file: the collector names the run in the
  source (`liaison.2`) or opens a new file.

## The API

What the crate makes public, and nothing else. **The rule** (the architect's, 2026-10-19, #287):
an item stays public only if it is used outside the crate (today, by the collector) or named at
its public path by a test of `tests/`; a type that is the type of a public field or return stays
public, its methods following the rule. Everything else — the magic, the versions, the longest
name, the largest extension, the header's encoder and decoder and its defects — is the crate's own:
[the format](#the-format) below is the contract of the files, written whole, not an API.

| Path | Public because |
|---|---|
| `Writer` — `create`, `append`, `sync` | the collector writes its files with it |
| `AppendError` and its variants | `append`'s and `sync`'s error; the collector matches `Io` and `Poisoned`, the tests the others |
| `Reader` — `open`, `next`, `ends`, `next_until` | the collector's tests read its files with `open`, `next`, `ends`; the tests replay with `next_until` |
| `Record` and its fields | what `next` hands out; named by the tests |
| `End`, `Defect` | what `ends` says (`Defect` is `End::Defect`'s field); the collector and the tests match them |
| `OpenError`, `ReadError` | `open`'s and `next`'s errors; the tests match them |
| `Name` — `new`, `as_str` | the type of `Record`'s source and kind; the collector checks its names with `new`, it and the tests read them with `as_str` |
| `NameError` | `AppendError::Source`'s and `Kind`'s field; the tests match it |
| `crc32c` | the tests forge, by hand, the files of other versions and files the writer refuses to write |
| `format::FILE_HEADER_LEN`, `format::RECORD_HEADER_LEN` | the collector counts a file's bytes with them |
| `format::MAX_PAYLOAD`, `format::MAX_SOURCES` | the bounds a writer must keep (`AppendError::PayloadTooLarge`, `TooManySources`); the tests name them |

**The bounds a user has**, at those paths: the largest payload (`cyclops_record::format::MAX_PAYLOAD`,
64 MiB), the most sources in one file (`cyclops_record::format::MAX_SOURCES`, 16), and the lengths of
the file header and of a record's header (`cyclops_record::format::FILE_HEADER_LEN`, 16 bytes;
`cyclops_record::format::RECORD_HEADER_LEN`, 64 bytes). The longest name (16 bytes) is not a
constant of the API: no user names it, and `Name::new` says whether a text is one.

## A record

| Field | What | Bounds |
|---|---|---|
| source | a short identifier: `camera`, `liaison`, `commands`… | 1 to 16 bytes of printable ASCII, no space (0x21 to 0x7E) |
| kind | a short label: `frame`, `state`, `event`, `cmd`… | the same |
| date | ns of `CLOCK_BOOTTIME`, the one clock that dates in Cyclops (`plans/architecture-processus.md`; libcamera's `SensorTimestamp`) | `u64` |
| number | its sequence number in its source | `u64` |
| payload | opaque bytes | 0 to 64 MiB (`MAX_PAYLOAD`), 2.6 × a raw full IMX477 frame |

At most 16 sources in one file (`MAX_SOURCES`): the writer and the reader keep each one's last
date and number in a table of that size.

## The format

Every integer is little-endian. CRCs are **CRC-32C** (Castagnoli: polynomial 0x1EDC6F41, reflected,
initial value and final XOR 0xFFFFFFFF — CRC-32/ISCSI in Greg Cook's catalogue, check value
`0xE3069283`; RFC 3720 § B.4).

**The file header**, 16 bytes:

| Offset | Size | Field |
|---|---|---|
| 0 | 8 | magic, `CYRECORD` (ASCII) |
| 8 | 2 | major version, `u16` — 1 |
| 10 | 2 | minor version, `u16` — 0 |
| 12 | 4 | CRC-32C of bytes 0 to 11 |

**Then the records**, append only, one after the other, each a 64-byte header and its body:

| Offset | Size | Field |
|---|---|---|
| 0 | 4 | payload length, bytes, `u32` (≤ 64 MiB) |
| 4 | 4 | extension length, bytes, `u32` (≤ 64 KiB; 0 in 1.0) |
| 8 | 8 | date, ns of `CLOCK_BOOTTIME`, `u64` |
| 16 | 8 | number in the source, `u64` |
| 24 | 16 | source, ASCII, padded with zero bytes |
| 40 | 16 | kind, ASCII, padded with zero bytes |
| 56 | 4 | CRC-32C of the body |
| 60 | 4 | CRC-32C of bytes 0 to 59 of this header |
| 64 | ext. length | the extension (none in 1.0) |
| 64 + ext. | payload length | the payload |

The header carries its own CRC, apart from the body's: a length is trusted only once the header
that holds it is proven intact, so an altered length can never pass for a cut file (below). The
fields that the merge needs (source, date, number) are in the header, so the reader finds them
without reading the bodies. The 8-byte fields sit at 8-byte offsets.

## Versions

- A file of **another major** version is refused (`OpenError::UnknownMajor`).
- A file of **any minor** of major 1 is read, older or newer. **The rule**: a minor version may
  only put new fields in each record's **extension**, which every reader of major 1 checks (it is
  under the body's CRC) and skips. Everything else — a field moved, a meaning changed, a field the
  reader must understand — is a new major.
- This crate writes 1.0: no extension. The test `a_later_minor_is_read_its_extensions_skipped`
  reads a forged 1.5 file whose records carry extensions.

## The writer

`Writer::create(path)` then `append(source, kind, date, number, payload)`, `sync()`.

- **It never rewrites what is written.** The file is created (an existing file is refused, it is
  not touched), written in sequence, never sought nor truncated. A writer never reopens a file:
  after a restart the session goes on in a new file, and the reader reads several. So a torn
  record can only be the last of a file, by construction.
- **For each source, the date does not go back and the number goes forward** — equal dates are
  allowed, equal numbers are not, so that a source and a number name one record of a file. The
  first record of a source may carry any date and number. A record that breaks it is refused with
  a typed error (`AppendError::TimeBackwards`, `AppendError::SeqNotAfter`) **before any byte is
  written**: the file is unchanged, the writer goes on. Names, the payload's size and the table of
  sources are checked the same way.
- **An I/O error poisons it.** A failed write leaves part of a record in the file; a failed
  `fsync` may have dropped pages the kernel will not write again. Every later call is refused
  (`AppendError::Poisoned`): the collector opens a new file. Appending after a half record would
  hide every later record from the reader.
- **No allocation per record**: the header is built on the stack, the table of sources has a fixed
  size, the payload is written from the caller's slice.

## Durability

When bytes become durable is **a choice of the caller, written here**, not a cadence of the writer.

| When | What it guarantees | What it costs |
|---|---|---|
| `create` | the file, its header and its name in its directory are durable: an `fsync` of the file, then of the directory (the one other thing the writer opens) | two flushes, once per file |
| each `append` | its bytes are in the kernel when it returns — no buffer of its own: they **survive the death of the process** | two `write` calls; no flush |
| `sync` | every record appended before it is on the storage when it returns (`fsync` of the data): they **survive a power cut** | one flush of the storage, which blocks the caller for as long as the card takes; not measured on the Pi's SD card |

Between two `sync`, a power cut loses what the kernel had not written back yet (with Linux's
defaults, ext4 commits every 5 s and dirty pages are written back once about 30 s old), **and nothing
before**: the reader reads the file up to the last whole record that reached the storage.
Syncing after every record makes each one durable at once and puts a flush in front of every frame;
the collector picks its cadence (for example once a second, and at the end) knowing that what it
loses at a cut is bounded by it.

## A power cut, an altered byte

- **A file cut at any byte** reads: every whole record before the cut is handed out, and the torn
  one is reported (`End::Torn { offset }`, the offset of the record — or 0 when the cut is inside
  the file header), never read as a record. A file cut exactly between two records is a complete
  file: nothing tells them apart.
- **An altered byte** is detected — a CRC-32C detects every burst of 32 bits or fewer, so one
  altered byte is always seen, not probably — and reported:
  - in the file header: the file is refused (`NotARecordFile` for the magic, `HeaderChecksum`
    otherwise);
  - in a record's header: the reading of that file **stops there** (`End::Defect { offset,
    Checksum }`), every record before it handed out. Past an untrusted length there is no next
    record to find; the crate does not search for one (scanning tens of GB for a header whose CRC
    happens to match would find false ones);
  - in a record's body: that record alone is reported (`ReadError::BodyChecksum`), at its place in
    the order, with its source, date and number — its header is sound, so the next record is found
    and the reading goes on.
- A record whose header is intact but breaks the format or the order (a field out of bounds, a date
  or number that goes back, a 17th source) can only come from another writer: the file stops there
  too (`End::Defect` with `Field`, `TimeBackwards`, `SeqNotAfter`, `TooManySources`), so that the
  merge's rule always holds.
- **A real power cut** may leave more than a cut file: a filesystem can record a longer file
  before its data, leaving zeros or old bytes at the end. The last record then reads as a defect
  (`End::Defect`) instead of a torn one — and still, every record before it is handed out.

## The reader and its order

`Reader::open(&[paths])`, then `next()` until `None`; `ends()` says where each file stopped being
readable and why (`Complete`, `Torn`, `Defect`). A file that cannot be read at all is an error that
names it (`OpenError`, with its place in the list).

**The order** — the merge's rule, total and deterministic: by **date**, then by **source** (its
bytes), then by **number**, then by **the file's place in the list** given to `open`. In one file a
source's numbers strictly increase, so two records tie on the first three keys only if they are the
same source and number in two files; the list decides. The same files in the same order give the
same records in the same order.

**How, in bounded memory.** A file is in order for each of its sources, not across them (a frame
dated at its exposure is written after a state dated later). So `open` first walks each file's
headers, seeking over the bodies, to find its end and its sources; then one cursor per file and
source walks the file again, keeping its own source's records, and the merge takes the smallest key
among the cursors' next headers. What the reader holds: per cursor, one header, an 8 KiB read
buffer and one payload buffer that grows to its source's largest payload — never the files. A
night's file of tens of GB reads in a few MB. The cost: each header is read once by the walk and
once per source of its file (64 bytes each; the bodies are sought over).

**Without copying.** A record's payload is a slice of its cursor's buffer, valid until the next
call: no copy, and no allocation unless the payload is the largest of its source so far.

## The replay

`next_until(t)` hands out the next record **dated at or before `t`**, in the order above, or `None`
when there is none left up to `t`; the record after it waits for a later `t`. Stepping a virtual
clock and asking each time for « everything up to t » hands out every record once, at the first
tick at or after its date. It reads no clock: two replays of the same files with the same ticks
hand out the same records, bit for bit. `next()` is `next_until(u64::MAX)`.

## Limits

- **A record's header altered**: the rest of that file is lost to the reader (above). The records
  before it are not.
- **16 sources per file, 16-byte names, 64 MiB payloads**: the bounds of the format, each with its
  reason above.
- **The CRC's throughput on the Pi** is not measured. It runs over every payload, written and read
  (eight bytes per step; a raw IMX296 frame is 3.2 MB).
- **A file being written** while it is read is read as `open` found it: what is appended after
  `open` is not read.
- **The durability of `sync`** is the storage's: a card that acknowledges a flush it has not done
  breaks it, and no software sees it.

## Tests

From `4_Firmware/`: `cargo test --locked -p cyclops-record`; they run in `ci/check.sh`.

| Test | What it proves |
|---|---|
| `crc::tests` | the CRC-32C gives the catalogue's check value and RFC 3720's vectors, and the sliced loop equals the bit-by-bit definition at every length and alignment |
| `name::tests` | names: their bounds, their order, a header field read as a name only when zero-padded after printable bytes |
| `format::tests` | a header decoded to what was encoded, the bounds of the lengths, the file header judged in order (torn, not a record file, checksum, unknown major, later minor) |
| `writer.rs` `round_trip_is_exact_from_zero_bytes_to_several_megabytes` | payloads of 0 bytes to an IMX477 frame (24.7 MB) read back byte for byte |
| `writer.rs` `the_bytes_are_those_of_the_readme` | the writer's bytes are those of the tables above, forged by hand from them |
| `writer.rs` `the_file_only_grows_each_state_a_prefix_of_the_next` | the writer never rewrites: after each record, the file before is a prefix of the file after |
| `writer.rs` `create_refuses_an_existing_file_and_leaves_it_untouched` | an existing file is refused, not touched |
| `writer.rs` `a_date_or_number_that_goes_back_is_refused_and_writes_nothing` | a date back, a number equal or back, for its source, refused with its typed error, the file unchanged, the writer going on; equal dates accepted; sources independent |
| `writer.rs` `names_payload_size_and_the_table_of_sources_are_bounded` | names, payload size and the 17th source refused before writing |
| `damage.rs` `a_file_cut_at_any_byte_gives_every_whole_record_and_reports_the_torn_one` | a file of three sources cut at each of its 648 positions (0 to 647 bytes): exactly the whole records, in order, and the torn one at its offset |
| `damage.rs` `an_altered_byte_anywhere_is_detected_and_reported` | each byte of the same file altered by three masks (1 941 files): the file refused, or stopped at the record, or that record alone reported at its place — exactly |
| `merge.rs` `three_interleaved_sources_in_one_file_merge_in_the_known_order`, `three_sources_in_three_files_…` | three sources interleaved, with equal dates across sources, merged in an order written by hand, from one file written source by source or from three files in any list order |
| `merge.rs` `the_same_source_and_number_in_two_files_follow_the_list` | the last key of the order |
| `merge.rs` `the_replay_hands_out_everything_dated_up_to_t_in_order_and_twice_the_same` | two replays identical; each record at the first tick at or after its date; a clock held or set back hands out nothing more |
| `merge.rs` `an_unknown_major_is_refused`, `a_later_minor_is_read_its_extensions_skipped` | the versions' rule |
| `merge.rs` `a_foreign_file_that_breaks_the_order_or_the_format_stops_there` | a CRC-valid record that goes back, repeats a number, has a bad name or kind, or a 17th source: the file stops there, the records before it handed out |
| `merge.rs` `a_file_with_no_record_and_no_file_at_all` | an empty file, no file, a missing file named, a text file refused |
| `memory.rs` `reading_a_large_file_does_not_grow_memory_with_it` | a 128 MiB file (128 frames of 1 MiB, 768 small records) read to the end: the process's peak resident memory grows by less than 4 MiB |

**The memory, measured** (2026-10-19, on the engineer's x86-64 workstation, debug and release
builds alike): the peak resident memory (`VmHWM`, reset through `/proc/self/clear_refs` just before
reading) grew by **1 060 to 1 064 KiB** reading the 128 MiB file — the 1 MiB payload buffer of the
camera's cursor, the read buffers and the small payloads, as predicted (about 1.05 MiB). The bound
of 4 MiB leaves room for the allocator and the pages of code first touched. The test fails as it
should when the reader keeps every payload: made to leak them, it measured 132 260 KiB.
