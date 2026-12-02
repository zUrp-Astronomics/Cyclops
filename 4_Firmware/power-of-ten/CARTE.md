# Power of Ten map — Cyclops's production code

**Date** : 2026-10-24
**Dernière révision** : 2026-10-24
**Statut** : actif — exploration (#378): measured at `5d7fdc7`, which is `main` at `a177a54` plus this map and its script, nothing else; nothing corrected; the classing of the survival path's deviations is a proposal for the architect, who chooses the corrections
**Référencé par** : `4_Firmware/ci/power-of-ten.sh`, `4_Firmware/ci/power-of-ten.py`, `4_Firmware/power-of-ten/measures.md`

Where the production code stands against the ten rules of *The Power of Ten* (Holzmann, JPL, 2006)
and the rule kept from the JPL's institutional coding standard (tasks communicate by messages,
never by shared data), in their transposition to Rust of the architect's referential (workshop
`plans/referentiel.md` § 3.1). Crate by crate, and for the hand controller's own C++
(`shc_cyclops_teenastro/src/`, `shim/`; never `upstream/`, TeenAstro's, which stands as it is).

**Nothing is corrected here.** Every number is measured by a tool; the bound of a loop and of a
growing collection, which no tool proves, is read, on the survival path only. Every deviation of
the survival path — the liaison, the supervisor, the collector, the messages, the record, the hand
controller's own code — is classed **to fix** or **justified** (with the case it defends and where
that case is shown, `DOCTRINE.md` § 4, « La limite du retrait »); that classing is a proposal.

- [Regenerate it](#regenerate-it)
- [What is production](#what-is-production)
- [The map: one line per rule](#the-map-one-line-per-rule)
- [Rule by rule](#rule-by-rule)
- [What is not measured](#what-is-not-measured)
- [The survival path, deviation by deviation](#the-survival-path-deviation-by-deviation)
- [The lints](#the-lints)

## Regenerate it

```
bash 4_Firmware/ci/power-of-ten.sh
```

from the repository's root, on any machine `ci/check.sh` runs on (the network, a C++ compiler; and
make, nm, python3). About three minutes on a PC. It installs the pinned toolchain
(`ci/rust-env.sh`), builds in `4_Firmware/target/power-of-ten/`, apart from the suite's build,
rewrites [`measures.md`](measures.md) (every number, every location of the survival path, the
tools' exact commands) and, in this file, the two blocks between `power-of-ten:` markers: the
[map](#the-map-one-line-per-rule) and the [lint lists](#the-lints). The rest of this file is
reading, at the commit the map names: a regeneration on a later commit leaves the classing as it
was written, and the locations it cites may have moved.

**Played on the runner too** (trial runs 2879 and 2884, in `CI / test`'s image with an empty HOME,
about two minutes): every Rust number identical. One C++ number depends on the compiler: the
image's g++ 13.3 `-fanalyzer` reports 3 findings where the g++ 15.2 of `measures.md` reports 0
(read below, rule 10).

**It is not a gate.** No job plays it; it exits 0 whatever it measures, and fails only when a tool
fails to run.

The tools (their exact configuration: the head of `ci/power-of-ten.py` and the table « What was
measured » of `measures.md`):

| rule | tool |
|---|---|
| 1 | the call graph of the LLVM IR rustc emits for the production targets (`--emit=llvm-ir`, opt-level 0, so no inlining), each function placed by its debug information; its cycles are the recursions. C++: `g++ -fcallgraph-info` |
| 2, 3 | a lexer of Rust and of C++ (in the script) lists every loop and every growth call; their bound is **read** (survival path) |
| 4 | clippy `too_many_lines` with `too-many-lines-threshold = 60` (the lines of code of the body). C++: the lexer |
| 5, 6, 8, 9, JPL | the lexer, on the production view of each file (below). C++ rule 6: `nm` on the objects (.data, .bss) |
| 7 | clippy `unwrap_used`, `expect_used`, `panic`, `unreachable`, `todo`, `unimplemented`, `get_unwrap`, `indexing_slicing`, `string_slice`, `arithmetic_side_effects`, `unwrap_in_result`, `panic_in_result_fn`, `let_underscore_must_use`, `unused_result_ok`, `print_stdout`, `print_stderr`; rustc `unused_results`; the lexer for the std calls that panic out of their domain. C++: `-D_FORTIFY_SOURCE=2` (glibc's `warn_unused_result`), then reading |
| 10 | clippy's groups `pedantic` and `nursery`; the CI's own clippy (default lints, `-D warnings`). C++: g++ with 20 warnings beyond the Makefile's `-Wall -Wextra -Werror`, and `-fanalyzer` |

Every lint is forced (`--force-warn`): an `allow` in the source does not hide it (there are seven,
none on the survival path's rule 7).

## What is production

**Production is what `cargo build --lib --bins` compiles**, with the default features, of the
crates `actuator`, `capture`, `centroid`, `collector`, `distortion`, `estim`, `exposure`, `fiche`,
`fusion`, `law`, `liaison`, `lx200`, `messages`, `pec`, `record`, `register`, `solve`, `stats`,
`supervisor` — so never `cfg(test)`. The lexer sees the same thing: the module tree of each target
from its root, the items under `#[cfg(test)]` or `#[test]` removed. Checked once against rustc's
own dep-info (the same files, all of them).

**Counted apart**, a number per crate, in the second table of `measures.md`: the tools — `bench`,
`camview-bench`, `corpus`, `fake-mount`, `skysim`, `stardb` — and two binaries of production
crates that are tools, `cyclops-lx200-spy` (run by hand) and `cyclops-supervisor-test-child`.
**Not counted**: the tests (`tests/`, `cfg(test)`), the build scripts, `vendor/`. The lint lists
count the tests and tools only to say where a lint would fire if put in error.

**The hand controller's own code**: `src/*.cpp` and `shim/*.cpp` (the Makefile's `OWN_SOURCES` and
`SHIM_SOURCES`, compiled with its own flags, read from make) and the headers of `src/` and `shim/`.
`hat_sim.cpp`, the simulated HAT, is in the program (chosen at run time by `--hat sim`): it is
counted. Not counted: `upstream/`, `fonts/` (U8g2's fonts, data), `tests/`.

## The map: one line per rule

Each cell is a count in the production code (rule 5: assertions per function). The bound of the
loops (rule 2) and of the growth (rule 3) is read on the survival path only:
[below](#the-survival-path-deviation-by-deviation); elsewhere it is **not measured** — no tool
proves a bound, and the ticket limits the reading to the survival path. The crate-by-crate table,
every column, is `measures.md`.

<!-- power-of-ten:summary -->

Measured at `5d7fdc7c5bc7a6b3edd897a3c6ebdef3b819ddf7` by `bash 4_Firmware/ci/power-of-ten.sh`; every cell: `measures.md`.

| rule | measure | tool | production | liaison | supervisor | collector | messages | record | shc (own C++) | other production crates | tools |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | recursion: cycles of the call graph | LLVM IR call graph; g++ -fcallgraph-info | 4 | 0 | 0 | 0 | 0 | 0 | 0 | fiche 4 | 3 |
| 2 | loops (their bound: read, survival path only) | lexer | 551 | 36 | 6 | 4 | 3 | 12 | 26 | actuator 90, capture 5, centroid 45, distortion 62, estim 70, exposure 5, fiche 47, law 6, lx200 18, pec 52, register 56, solve 19, stats 15 | 164 |
| 2 | loops a lint finds unbounded | clippy infinite_loop, maybe_infinite_iter | 2 | 0 | 0 | 0 | 0 | 0 | – | lx200 2 | 0 |
| 3 | growth calls (their bound: read, survival path only) | lexer | 167 | 27 | 5 | 8 | 9 | 4 | 13 | actuator 4, capture 15, distortion 7, estim 5, exposure 5, fiche 42, lx200 21, pec 8, solve 7 | 149 |
| 4 | functions over 60 lines | clippy too_many_lines = 60; lexer (C++) | 49 | 14 | 1 | 0 | 0 | 0 | 2 | actuator 3, capture 2, centroid 1, distortion 1, estim 3, exposure 1, fiche 13, fusion 1, law 1, lx200 3, pec 2, register 2, solve 1 | 26 |
| 5 | assertions per function | lexer | 0.01 | 0.01 | 0.02 | 0.00 | 0.00 | 0.00 | 0.00 | estim 0.08, fiche 0.00, pec 0.02 | – |
| 6 | mutable statics | lexer; nm (C++) | 0 | 0 | 0 | 0 | 0 | 0 | 27 | 0 | 1 |
| 7 | unwrap, expect, panic, unreachable, todo, unimplemented | clippy | 16 | 13 | 0 | 0 | 1 | 0 | read (below) | fiche 2 | 14 |
| 7 | indexing and slicing that can panic | clippy | 1117 | 57 | 27 | 2 | 1 | 45 | read (below) | actuator 252, capture 5, centroid 69, distortion 103, estim 199, exposure 5, fiche 29, law 18, lx200 38, pec 115, register 120, solve 17, stats 15 | 117 |
| 7 | arithmetic that can overflow or divide by 0 | clippy | 646 | 105 | 7 | 19 | 12 | 17 | read (below) | actuator 51, capture 6, centroid 46, distortion 83, estim 86, exposure 12, fiche 47, fusion 1, lx200 36, pec 68, register 6, solve 40, stats 4 | 190 |
| 7 | results dropped | rustc unused_results, clippy; g++ _FORTIFY_SOURCE | 79 | 27 | 3 | 1 | 3 | 1 | 0 (glibc's) | actuator 5, distortion 7, estim 4, fiche 9, lx200 7, pec 6, register 1, solve 5 | 161 |
| 7 | panics in a fn returning Result | clippy | 3 | 3 | 0 | 0 | 0 | 0 | read (below) | 0 | 0 |
| 7 | print!, eprint! (panic on a failed write) | clippy | 40 | 7 | 4 | 11 | 0 | 0 | read (below) | lx200 11, solve 7 | 89 |
| 7 | other std calls that panic out of their domain | lexer | 55 | 7 | 0 | 0 | 0 | 15 | read (below) | actuator 2, capture 1, centroid 1, distortion 3, estim 6, fiche 2, lx200 2, pec 11, register 1, solve 4 | 24 |
| 8 | macro_rules! definitions (C++: #define) | lexer | 2 | 0 | 0 | 0 | 0 | 0 | 26 #define | fiche 2 | 0 |
| 8 | conditional compilation, cfg outside tests (C++: #if…) | lexer | 0 | 0 | 0 | 0 | 0 | 0 | 6 #if… | 0 | 0 |
| 9 | unsafe | lexer (and `unsafe_code = "forbid"`) | 0 | 0 | 0 | 0 | 0 | 0 | – | 0 | 0 |
| 9 | dyn (C++: virtual) | lexer | 27 | 18 | 0 | 0 | 0 | 0 | 19 virtual | fiche 3, lx200 6 | 3 |
| 9 | fn pointer types, raw pointers (C++: fn pointers, casts) | lexer | 5 | 2 | 0 | 0 | 0 | 0 | 1 fn ptr, 6 casts | fiche 3 | 7 |
| 10 | clippy pedantic (C++: g++ warnings beyond the Makefile's) | clippy; g++ | 814 | 137 | 15 | 14 | 38 | 22 | 28 warnings | actuator 48, capture 23, centroid 55, distortion 40, estim 96, exposure 15, fiche 55, fusion 7, law 16, lx200 90, pec 46, register 20, solve 55, stats 22 | 340 |
| 10 | clippy nursery (C++: the static analyser) | clippy; g++ -fanalyzer | 1482 | 205 | 30 | 7 | 192 | 29 | 0 (-fanalyzer) | actuator 98, capture 56, centroid 58, distortion 142, estim 65, exposure 23, fiche 142, fusion 38, law 31, lx200 94, pec 84, register 66, solve 89, stats 33 | 365 |
| JPL | sockets | lexer | 36 | 13 | 6 | 3 | 3 | 0 | read (below) | lx200 11 | 27 |
| JPL | file calls (fs::, File::, OpenOptions::) | lexer | 43 | 14 | 7 | 1 | 0 | 6 | read (below) | capture 4, fiche 9, solve 2 | 84 |
| JPL | shared memory (mmap, shm_open, memfd) | lexer | 0 | 0 | 0 | 0 | 0 | 0 | read (below) | 0 | 0 |
| JPL | processes spawned | lexer | 1 | 0 | 1 | 0 | 0 | 0 | read (below) | 0 | 13 |

<!-- /power-of-ten:summary -->

## Rule by rule

**1. No recursion.** None on the survival path, none in the hand controller's own code. In
production, four cycles, all in `fiche` (ring 1): its JSON reader is a recursive descent
(`value` → `object` → `array`, `fiche/src/json.rs:84`), bounded by `MAX_DEPTH` = 64
(`json.rs:29`, checked at `:109`); its writer (`json.rs:374`) and `decode::scan`
(`decode.rs:82`, through iterator closures) recurse on the same depth of what they read or write;
`store::make_dirs` (`store.rs:145`) on the depth of a path. The bound exists for the reader; the
other three inherit it, unwritten. Limits of the measure: a call through `dyn` or a function
pointer is not followed (85 indirect calls in production, 25 on the survival path: the liaison's
`ops.rs`, `engine.rs`, `time.rs`); the C++ graph sees the own translation units only, so a cycle
through upstream's code (a callback) is not seen.

**2. Every loop bounded.** 551 loops in production; on the survival path, 61 read and 26 in the
hand controller: each one is bounded, or a main loop meant never to end (rule 2's own exception),
or classed to fix ([below](#the-survival-path-deviation-by-deviation)). clippy finds two loops
without exit, both in `lx200` (not the survival path).

**3. Nothing grows without bound after initialisation.** 167 growth calls in production; on the
survival path 53 read, and the hand controller's 13. Read and classed below. The growth no tool
lists: what grows on disk (the record's session, which nothing caps — collector, finding 4) and a
`read_until` (`messages/src/framing.rs:93`).

**4. A function of 60 lines at most.** 49 functions over, in production: 15 on the survival path
(the liaison's 14, the supervisor's `parse`), 2 in the hand controller (`main`, `SerialLink::open`).

**5. Dense assertions.** 0.01 per function in production (8 assertions for 1 184 functions;
Holzmann asks two per function on average); 0.00 in the hand controller (its four `static_assert`
are compile-time, counted apart). **To fix**, crate by crate, but the form is the architect's: in
Rust `assert!` panics, which rule 7 as transposed forbids, while Holzmann's assertion is a check
whose failure takes an explicit recovery (return an error). The Rust form of that is
`if !invariant { return Err(…) }` — checks the code has in numbers (the record's format, the
supervisor's config, the liaison's replies) but that this lexer does not count, because nothing
tells it from an ordinary branch. Data for the architect: choose the form (a `debug_assert!` for
the invariant and the `Result` for the recovery, a marked check), then it can be counted.

**6. No mutable global state.** None in production Rust: the one static of the survival path,
`record/src/crc.rs:18`, is an immutable table computed at compile time; the only mutable one is a
tool's (`fake-mount/src/lib.rs:287`, an `AtomicU64`). The hand controller's own code has 27 mutable
data of static storage (nm), classed below.

**7. Every return checked, nothing that panics.** **No `unwrap` in production** — not one: the
« more than a hundred `unwrap()` » counted by hand in the survival path's `src/` are all in their
test modules (2 033 in the workspace's tests). What production has: 14 `expect` (the liaison's 13,
the messages' 1), 2 `unreachable!` (`fiche`), 1 117 indexings or slicings, 646 arithmetic
operations that can overflow, 79 results dropped, 3 panics in a function returning `Result`, 40
`print!`/`eprint!` (they panic when the write fails: a stderr piped to a dead `logger` is the
image's case), 55 calls of std that panic out of their domain. In the release build (the product's)
integer overflow wraps silently (no `overflow-checks`), so it is a wrong value rather than a panic;
a division by zero, an `Instant`/`Duration` overflow and an index out of range panic in both
builds. The hand controller: 0 results glibc marks `warn_unused_result` ignored; the rest read.

**8. Macros limited.** Two `macro_rules!` (`fiche/src/model.rs:10`, `:27`), no conditional
compilation outside the tests. Not counted: macro *uses* (`format!`, `json!`) and derives. The hand
controller: 26 `#define` (the Arduino API's constants in `shim/Arduino.h`, the GPIO uAPI's in
`src/gpio_v2.h`), 6 `#if…`.

**9. Pointers limited: no `unsafe`, few `dyn`.** `unsafe`: 0, held by `unsafe_code = "forbid"`
and found nowhere by the lexer. `dyn`: 27 in production, 18 of them in the liaison (classed below).
Function-pointer types: 5. The hand controller: 1 function pointer, 6 `reinterpret_cast` or
`const_cast`, 19 `virtual` (the HAT's backends, the Arduino `Print` API).

**10. All warnings, and static analysis.** Held as the CI plays it: clippy's default lints with
`-D warnings` give 0, as do the hand controller's `-Wall -Wextra -Werror`. Beyond: `pedantic` 814
and `nursery` 1 482 in production, most of them style with no rule of the Power of Ten behind
(`use_self` 780, `suboptimal_flops` 298, `must_use_candidate` 219, the doc lints); the casts that
lose a value (`cast_possible_truncation` 65, `cast_sign_loss` 20, `cast_possible_wrap` 7,
`cast_precision_loss` 70) are the ones that are rule 10's in substance. The hand controller: 28
warnings more with the stricter flags (`-Wold-style-cast` most); 0 findings of `-fanalyzer` with
g++ 15.2, 3 with the CI image's g++ 13.3 (`src/screen_text.cpp:70`, `:96`, `:97`, « use of
uninitialized value »): **justified**, false positives — each dereferences the NUL-terminated string
U8g2's draw functions are given (`latin1`, `utf8`), whose initialisation is the caller's and which
the older analyser, experimental for C++, cannot see; g++ 15.2 does not report them.

**JPL: messages, no shared data.** No shared memory anywhere (no `mmap`, `shm_open`, `memfd`).
The sockets of the survival path carry the `cyclops-messages` protocol or syslog datagrams. The
files: each one read below — the record's files are the one datum one process writes and others
read, offline only. One process spawns others: the supervisor, by design (the reincarnation
server).

### Transposition notes (data for the architect)

- **Rule 5 against rule 7**: above. Holzmann's assertion is a recovery, not an abort.
- **Rule 7, `arithmetic_side_effects`**: it flags an addition whose bound is structural (two lengths
  of live allocations, a constant expression, a `const fn` evaluated at compile time) as it flags
  one fed by a peer (`messages/src/events.rs:72`). Telling them apart is reading. A transposition
  that leaves out const contexts, and the indexing of a `[T; N]` by a constant below `N`, would
  leave only what needs reading (most of the record's 45 indexings are of that kind).
- **Rule 7, results**: `let_underscore_must_use` sees `let _ =`, not the other ways to drop a
  result (`.ok()`, `.is_ok()`, `unwrap_or`). Holzmann allows the explicit cast to `void`: `let _ =`
  is that, so rule 7 asks it to name its case, not to disappear.
- **Rule 7, print**: the deviation is the panic of `print!` on a failed write, not the printing; a
  `writeln!` whose error is handled meets the rule.
- **Rule 3**: the transposition (« nothing grows with time ») is about memory; the record's session
  grows on disk without a cap, which no rule of the table names (the referential's « 25 years »
  row does).
- **Rule 2's exception** fits the main loops in spirit only: they end on a signal or a fatal
  error, they are not « provably non-terminating ».
- **JPL, the record**: by the letter, a file one process writes and others read is shared data.
  The rule's concern — tasks coordinating through mutable shared state — does not apply to a
  single-writer, append-only log read offline; the measurable property is « no product process
  reads a record file live », which the record's contract states (§ 1, rule 1) and which holds.
- **Rule 10**: the pedantic and nursery groups weigh 2 296 occurrences, of which a few lints carry
  substance (the casts, `float_cmp`, `needless_pass_by_value`…); a rule 10 « every warning » read
  literally would make the style lints the bulk of the work.

## What is not measured

| what | why |
|---|---|
| the bound of the loops and of the growth, outside the survival path | no tool proves a bound; the ticket limits the reading to the survival path. Their count is measured (the map) |
| `capture`'s binary, `src/main.rs` and `src/camera.rs` | it requires the feature `camera`, which links libcamera: compiled only in `CI / pi-camera`'s container (`ci/build-pi.sh`), which this ticket does not change. Not on the survival path. To measure it: run the script's clippy with `--features camera --target aarch64-unknown-linux-gnu` in that container |
| recursion through `dyn` and function pointers | the IR's indirect calls are not followed; they are counted (rule 1) |
| the hand controller's cycles through upstream's code | the call graph is of the own units only (`upstream/` is compiled with `-w`, not analysed) |
| rule 7 in the C++, beyond glibc's attributes | no tool here (no clang-tidy, no cppcheck in the pod; not tried on the runner): read, on the whole own code (survival path) |
| static analysis beyond clippy and `-fanalyzer` | no MIRI, Kani or cargo-audit run; not asked by the rule's transposition |
| what the CI's `pi-camera` compiles for aarch64 | the same code; measured on x86-64. The lints do not depend on the target, but a `cfg(target_arch)` would: there is none (rule 8: no `cfg` outside tests) |

## The survival path, deviation by deviation

The locations are those of `measures.md`, at the commit the map names, every one classed; rows that
share a case are grouped. Classes: **to fix**; **to fix (mechanical)** (rule 10: `cargo clippy --fix`
or an edit with no decision); **justified**, with the case and where it is shown; for rules 2 and 3,
**bounded**, with the bound and where it is enforced. A counter of `u64` incremented per event is
**justified** with its rate (« horizon: duration audit »: its overflow over time is the duration
audit's ticket).

### What matters most

The survival path has **no `unwrap` and no panic on the board's replies**: every index into a reply
is proven by a fixed-length check in the same function or by the reply's form check, the record's
reader is proven by its format's bounds, and every `Instant + Duration` is bounded (by the
supervisor's validated config; in the liaison, only by the binary's parsing). What is to fix, by
weight (each row below says where):

1. **`eprintln!` into a pipe kills or freezes the process.** On the image, stderr (and the hand
   controller's stdout) is a FIFO read by BusyBox `logger`. If the logger dies, the next write gets
   EPIPE: Rust's `eprintln!` panics, the hand controller dies of SIGPIPE; if it lags, the write
   blocks the loop. The liaison journals **every event** that way (`liaison/src/engine.rs:785`),
   the collector 7 times in its loop, the hand controller on every log line. A write whose error
   is handled (`let _ = writeln!(io::stderr(), …)`, a SIGPIPE disposition in C++) removes it.
2. **The liaison's socket and relay bound neither the loop's turn nor the memory.** No cap on the
   accepts or the reads per turn (`server.rs:100`, `:199`, `relay.rs:167`, `:210`), none on the
   clients (`server.rs:121`), none on the relay's outbox (`relay.rs:241`), and the work queue does
   not count relayed frames (`engine/handset.rs:106`, `:122`; `relay_pending` is reset at each
   connection and overshot by one read of ACKs). A local client can hold the loop that serves the
   board's line, or grow its memory.
3. **A peer's number overflows the messages' event log.** `messages/src/events.rs:72`, `n + 1`
   with `since` taken from the wire: `u64::MAX` panics in debug, gives a false `Gap` in release.
4. **The supervisor's signals are not checked.** A failed SIGKILL or SIGTERM (EPERM without
   CAP_KILL, `supervisor.rs:530`, `:603`) is silent: a frozen child that ignores SIGTERM stays
   `Stopping` forever and is never restarted. Only the image's CAP_KILL covers it.
5. **Two of the liaison's recoveries are lost on a single failure.** The cancellation of the rate
   offset at the opening is never retried once it fails (`engine/rate.rs:391`); a failed removal of
   the time origin's file is silent and can bring a revoked origin back at the next run
   (`time.rs:331`).
6. **The record grows on disk without a cap**, and the collector's next run number comes from a
   name found in the directory (`collector/src/files.rs:223`, `last + 1`); the names' widths are not
   enforced.
7. **The hand controller's line can hang it**: `RelayLink::flush()` loops while the peer sends
   (`relay_link.cpp:123`), `connect` has no timeout; its GPIO writes to the screen are not checked
   (`hat_linux.cpp:186`); `dtostrf` is an unbounded `sprintf` into upstream's buffers
   (`shim/Arduino.h:81`); an exception (`bad_alloc`, `system_error`) aborts it.
8. **Rule 9 is one decision in the liaison**: the function-pointer table of `ops.rs` (forbidden by
   name in the original rule) forces `dyn Reader`, and hides 21 calls from the call graph;
   `dyn SystemClock` (`time.rs`) is gratuitous, `Liaison` being generic already.
9. **Rule 4**: 12 of the liaison's 14 long functions, the supervisor's `parse`, the hand
   controller's `main` and `SerialLink::open` are to fix; two are justified (a struct literal of
   the board's packet, `gxas.rs:123`; a port row by row of upstream's table, `lx200.rs:34`).

The classes, survival path (rows may group locations; rule 10 by lint):

| crate | bounded | justified | to fix (mechanical) | to fix |
|---|---|---|---|---|
| liaison, the engine (`engine.rs`, `engine/`) | 28 | 103 | — | 16 |
| liaison, the rest; and the crate's rule 10, by lint | 16 | 127, and 4 lints | 19 lints | 44, and 2 lints |
| supervisor | 10 | 49, and 2 lints | 8 lints | 7 |
| collector | 11 | 26, and 1 lint | 6 lints | 12 |
| messages | 11 | 19, and 2 lints | 11 lints | 2 |
| record | 16 | 71, and 2 lints | 4 lints | 0 |
| shc (own C++) | 33 | 103 | 22, and 4 warning flags | 23 |

(Counts of locations, from each reader's summary below; the coverage — every location of
`measures.md`'s survival sections in a row — was checked by a script at the map's commit.)

### liaison: the engine

`liaison/src/engine.rs`, `engine/handset.rs`, `engine/rate.rs`.

#### liaison — R2 loops (to read) (19 in the engine scope)

| where | class | case |
|---|---|---|
| `liaison/src/engine.rs:395` | bounded | Ends at `until` on the CLOCK_BOOTTIME line clock (`wire.rs:52`). Each `step` does one piece of work or waits until `next.min(horizon)`. It is a test entry point: its only callers are tests (`engine/bound.rs:176`, `liaison/tests/*`), and the product calls `run()` (`cyclops-liaison.rs:155`). |
| `liaison/src/engine.rs:402` | justified | The process's main loop, meant never to end (`-> !`). Each turn is one `step`, bounded by `horizon = now + 3600 s` and by waits cut into `service` slices (`engine.rs:537`). |
| `liaison/src/engine.rs:478` | bounded | A literal array of 4 `Option`s. |
| `liaison/src/engine.rs:529` | bounded | Each turn blocks until `slice = min(now + service, until)` (the poll timeout, `wire.rs:184-192`). It returns at `now >= until` (`engine.rs:531`), on bytes, or when idle with work queued. |
| `liaison/src/engine.rs:565` | bounded | A finite `Vec` from `server.poll()`: the accept loop ends at WouldBlock and there is one read per client (`server.rs:100-131`). Its bound per read belongs to the server's reader. |
| `liaison/src/engine.rs:593` | bounded | `replay.events` holds at most the EventLog's capacity, `events_kept` = 256 (ring at `messages/src/events.rs:57-58`; `config.rs:93`, no CLI flag). |
| `liaison/src/engine.rs:806`, `liaison/src/engine.rs:1126`, `liaison/src/engine.rs:1478` | bounded | `TimeEvents` from `time.manual/reading/opening`: each makes at most one `set_origin` call, so at most one push (`time.rs:258, 275, 295, 306`). |
| `liaison/src/engine.rs:868` | bounded | At most `cfg.failures` reconciliations and then the frame. A `continue` only follows a reconciling `:GXAS#` that either clears `reconcile` (`engine.rs:897`) or adds a failure in a row, until `lose_session` (`engine.rs:942-952`). The doc is at `engine.rs:863-866` and the test is `engine/bound.rs`. |
| `liaison/src/engine.rs:960` | bounded | Each turn waits at most `silence`. It leaves on silence (`engine.rs:965`) or once `max_drain` has passed (`engine.rs:969`). |
| `liaison/src/engine.rs:984` | bounded | An empty read returns Timeout (`engine.rs:988`). Each other turn adds at least 1 byte or returns, and `reply.len() > max` returns (`engine.rs:1019`): at most `max + 1` turns. |
| `liaison/src/engine.rs:1008` | bounded | `bytes` is one `wire.read`, at most 256 bytes (`wire.rs:201`). |
| `liaison/src/engine.rs:1168` | bounded | `Change`s of the 4 commissioning points at most (`commissioning.rs:281-299`). |
| `liaison/src/engine.rs:1183` | bounded | `AxisChange`s of the 2 axes at most (`commissioning.rs:150-168`). |
| `liaison/src/engine.rs:1294` | bounded | Drains the queue it pops. Nothing in the body pushes to `self.queue` (`refuse` → `respond` → `emit`/`send` only), so the bound is the queue's length at entry (see R3). |
| `liaison/src/engine.rs:1367` | bounded | Ends on an empty wait, which only happens at `now >= until` (`engine.rs:531-535`), or after a non-empty read once `now >= until` (`engine.rs:1374`): bounded by `delay_max`. |
| `liaison/src/engine/handset.rs:84` | bounded | A finite `Vec` from `relay.poll()`. The non-blocking accept loop (`relay.rs:132, 167-201`) ends at WouldBlock, and each read loop stops at `max_pending` or WouldBlock (`relay.rs:210`). The total across connections is the R3 finding below. |
| `liaison/src/engine/handset.rs:736` | bounded | At most 4 directions: `Direction::ALL` (`handset.rs:688`, `lane.rs:25`), or `moving`, which holds at most 2 (`handset.rs:524-527`). |

#### liaison — R3 growth calls (to read) (12 in the engine scope)

| where | class | case |
|---|---|---|
| `liaison/src/engine.rs:645` | bounded | Persistent queue. Operations are capped at `cfg.queue` = 32 by the check at `engine.rs:638-643` (no CLI flag, `config.rs:94`). That check counts only `Work::Operation`. |
| `liaison/src/engine.rs:784` | bounded | Persistent ring: `EventLog` pops the front at capacity (`messages/src/events.rs:57-58`), capacity `events_kept` = 256 (not configurable). |
| `liaison/src/engine.rs:968` | bounded | Local to `silence`. It grows only while `now - start <= max_drain` (`engine.rs:969`), at most 256 B per read: about 2.9 KB at 57600 baud, plus one read. |
| `liaison/src/engine.rs:1009` | bounded | Local to `read_reply`, at most `max + 1` bytes (`engine.rs:1019`). |
| `liaison/src/engine.rs:1301` | bounded | Local, at most the queue's length at entry. |
| `liaison/src/engine.rs:1371`, `liaison/src/engine.rs:1386` | bounded | Local to `try_open`. Bounded by line throughput times `delay_max + max_drain` (`engine.rs:1366-1377`, `engine.rs:969`): about 15 KB on the 57600-baud serial line. On `--tcp` (the bridge of the tests) only by the peer's rate. |
| `liaison/src/engine/handset.rs:106` | to fix | Relayed frames enter the persistent `self.queue` with no cap across connections. `relay.pending` is reset to 0 at each new connection (`relay.rs:191`) while the old connection's frames stay queued. Within one connection the cap is overshot by one 512-byte read (`relay.rs:210-216`: a lone ACK is a frame, `relay.rs:52-53`). `cfg.queue` counts operations only (`engine.rs:639`). A local client that reconnects in a loop grows the queue for as long as the loop is busy on the line (`service` polls the relay in every wait slice). |
| `liaison/src/engine/handset.rs:122` | to fix | One `HandsetGone` per closed connection, persistent, uncapped. Same cause: connections are accepted on every `service` (`relay.rs:167-201`) and nothing bounds them between two pops of the queue. |
| `liaison/src/engine/handset.rs:527` | bounded | Persistent `handset.moving`, at most 2 entries: the `retain` just before removes the same axis (`handset.rs:524-526`), and there are two axes (`lane.rs:50-55`). |
| `liaison/src/engine/handset.rs:575` | bounded | Local `body`. `more` is a literal object of at most 3 keys from each caller. |
| `liaison/src/engine/handset.rs:727` | bounded | `StopLine.frames` lives for one stop line, at most 4·max(stops,1)+1 entries. Rounds stop at `cfg.stops` (`handset.rs:761`) and `:Q#` is sent once (`handset.rs:763`). `--stops` takes any u32 with no upper bound (`cyclops-liaison.rs:101`); the default is 2. |

#### liaison — R4 functions over 60 lines (8 in the engine scope)

| where | class | case |
|---|---|---|
| `liaison/src/engine.rs:290` | to fix | `new`, lines 290-383. Mostly one ~50-field struct literal. The struct's own comment groups (the line, the session, the relay, the rate…) are natural sub-structs. |
| `liaison/src/engine.rs:413` | to fix | `step`, lines 413-502. The in-session dispatch by deadline and the computation of `next` are two separable pieces. |
| `liaison/src/engine.rs:584` | to fix | `inbound`, lines 584-654. Validating a request could be its own function. |
| `liaison/src/engine.rs:1346` | to fix | `try_open`, lines 1346-1519, the longest. The residue, the versions and hypotheses, and the "session is open" part are three steps already numbered in its comments. |
| `liaison/src/engine/handset.rs:152` | to fix | `run_relayed`, lines 152-265: stop guards, proposition 3, the exchange. |
| `liaison/src/engine/handset.rs:268` | to fix | `after_relayed`, lines 268-373: one block per guard. |
| `liaison/src/engine/handset.rs:389` | to fix | `gesture`, lines 389-521: one arm per `Kind`, each could be a function. |
| `liaison/src/engine/rate.rs:160` | to fix | `set_rate_offset`, lines 160-261: steps 0-3 are numbered in its comments. |

#### liaison — R7 unwrap, expect, panic, unreachable, todo, unimplemented (9 in the engine scope)

| where | class | case |
|---|---|---|
| `liaison/src/engine.rs:772` | justified | `LiaisonState` is derived Serialize with string-keyed structs only. There is no map type in `cyclops-messages`, and the only hand-written Serialize, `Done`, cannot fail (`messages/src/liaison.rs:336-343`). `to_value` maps a non-finite f64 to Null. It is exercised by every published state in `liaison/tests/*`. |
| `liaison/src/engine.rs:1117` | justified | Every caller passes a reply from `exchange(Frame::Gxas)` or the reconciling `out_frame(Frame::Gxas)` (`engine.rs:882`). `read_reply` returns it only after `Frame::check` (`engine.rs:1011-1015`), and for `:GXAS#` that check is `Gxas::parse` itself (`frame.rs:250-253`). (The reply is parsed twice; returning the parsed value would remove the expect.) |
| `liaison/src/engine/handset.rs:203` | justified | `gesture::is_goto` at `handset.rs:196` means `:MS#`/`:MU#`/`:MA#`, the first arms of `classify` (`gesture.rs:71-73`), tested at `gesture.rs:224-226`. |
| `liaison/src/engine/handset.rs:299` | justified | `restarts_board` at `handset.rs:291`. No branch of `classify` before `gesture.rs:134` catches `:$!#`, `:$$#`, `:S!`, `:SXME,`, `:SXEE,`, `:SXOI,` (the only early `None` is `:Sr/:Sd/:Sz/:Sa`, `gesture.rs:115-116`). Tested for `:S!3#` and `:$!#` only (`gesture.rs:260-261`). |
| `liaison/src/engine/rate.rs:192`, `liaison/src/engine/rate.rs:193` | justified | `requested` comes from `ops::rates` (`rate.rs:166`), which refuses non-finite values (`ops.rs:256-260`). `Rate::canonical` fails only on non-finite (`frame.rs:80`). |
| `liaison/src/engine/rate.rs:260`, `liaison/src/engine/rate.rs:294`, `liaison/src/engine/rate.rs:317` | justified | `RateOffset` is a plain derived struct of Options, f64, bool, u8, an enum and `Readback` (`messages/src/liaison.rs:646-672`). `to_value` cannot fail on it (f64 non-finite becomes Null). |

#### liaison — R7 indexing and slicing (22 locations in the engine scope)

| where | class | case |
|---|---|---|
| `liaison/src/engine.rs:992`, `liaison/src/engine.rs:995`, `liaison/src/engine.rs:997`, `liaison/src/engine.rs:1002`, `liaison/src/engine.rs:1006` | justified | `bytes` is non-empty: an empty read returns at `engine.rs:988-990`. |
| `liaison/src/engine.rs:1017` | justified | `i < bytes.len()` from `enumerate`, so `i + 1 <= len` and the range is valid. |
| `liaison/src/engine.rs:1400`, `liaison/src/engine.rs:1401`, `liaison/src/engine.rs:1447` | justified | Replies of `exchange(Frame::Gvp/Gvn/Gtf/Ggf)`. `read_reply` returns only at a `#` (`engine.rs:1010-1017`) and `Frame::check` requires the final `#` (`frame.rs:245-247`), so `len >= 1`. |
| `liaison/src/engine.rs:1431` | justified | `:GXAN#` is checked to be `[0-9]#` (`frame.rs:259`). |
| `liaison/src/engine.rs:1442`, `liaison/src/engine.rs:1443` | justified | `:GXrg#`/`:GXrt#` are checked to be `y#` or `n#` (`frame.rs:257`). |
| `liaison/src/engine.rs:1444` | justified | `:GXEO#` is checked to be `[0-7]#` (`frame.rs:258`). |
| `liaison/src/engine/handset.rs:277` | justified | `i` is a `position` in the 5-element array of `gesture::identification` (`gesture.rs:205-207`), and `ident` is `[bool; 5]` (`engine.rs:249`). |
| `liaison/src/engine/handset.rs:331` | justified | `frame` is `:SmE#` or `:SmW#` (5 bytes) by the `matches!` on the same line's condition (`handset.rs:330`). |
| `liaison/src/engine/handset.rs:413`, `liaison/src/engine/handset.rs:525`, `liaison/src/engine/handset.rs:670` | justified | `handset.moving` starts empty (`engine.rs:361`). Its only push is `d.letter()` (`handset.rs:527`), a one-letter `&'static str` (`lane.rs:38-45`). Nothing else writes it (grep: only take/retain/push in `handset.rs`). |
| `liaison/src/engine/handset.rs:572` | justified | `body` is a `json!({…})` object literal (`handset.rs:562`). `IndexMut<&str>` on an Object inserts and panics only on a non-object. |
| `liaison/src/engine/rate.rs:79` | justified | For an `Expect::OneOf` out, the `Ok` of `exchange_out` is `read_reply`'s `bytes[..1]` (`engine.rs:1006`). Reconciling turns `continue` and never return their reply (`engine.rs:905-912`), so `reply.len() == 1`. |
| `liaison/src/engine/rate.rs:147` | justified | `body` is an object literal (`rate.rs:145`). |
| `liaison/src/engine/rate.rs:343` | justified | `body` is an object literal (`rate.rs:338-341`). |

#### liaison — R7 arithmetic that can overflow or divide by zero (57 in the engine scope)

| where | class | case |
|---|---|---|
| `liaison/src/engine.rs:283`, `liaison/src/engine.rs:284`, `liaison/src/engine.rs:403`, `liaison/src/engine.rs:537`, `liaison/src/engine.rs:961`, `liaison/src/engine.rs:983`, `liaison/src/engine.rs:1026`, `liaison/src/engine.rs:1105`, `liaison/src/engine.rs:1195`, `liaison/src/engine.rs:1275`, `liaison/src/engine.rs:1349`, `liaison/src/engine.rs:1366`, `liaison/src/engine.rs:1507`, `liaison/src/engine.rs:1508`, `liaison/src/engine.rs:1512`, `liaison/src/engine.rs:1518`, `liaison/src/engine.rs:1545`, `liaison/src/engine/handset.rs:139`, `liaison/src/engine/handset.rs:141`, `liaison/src/engine/handset.rs:418`, `liaison/src/engine/handset.rs:428`, `liaison/src/engine/handset.rs:739`, `liaison/src/engine/handset.rs:750`, `liaison/src/engine/handset.rs:769`, `liaison/src/engine/rate.rs:209` | justified | `now`/`read_at` are CLOCK_BOOTTIME, seconds since boot (`wire.rs:52-58`). Every configured Duration is `Duration::from_millis(u64)` (`cyclops-liaison.rs:68-72`), at most 1.8e16 s, or a fixed default (`config.rs:80-101`: service, silence, freeze, max_drain, clock_tolerance have no flag). Duration's limit is 1.8e19 s, so `now + x`, `previous + period` (at most `now + 2·period`) and `delay * 2` cannot overflow. The proof rests on the binary's parse: `Config`'s fields are `pub`, and nothing validates a Config built otherwise. |
| `liaison/src/engine.rs:389` | justified | `run_for(duration)` is a test entry point: its callers are `engine/bound.rs:176-178` and `liaison/tests/*`, all with constants of a few seconds. The product calls `run()` (`cyclops-liaison.rs:155`). |
| `liaison/src/engine.rs:771`, `liaison/src/engine.rs:885`, `liaison/src/engine.rs:887`, `liaison/src/engine.rs:1037`, `liaison/src/engine.rs:1039`, `liaison/src/engine.rs:1040`, `liaison/src/engine.rs:1102`, `liaison/src/engine.rs:1121`, `liaison/src/engine.rs:1347`, `liaison/src/engine.rs:1348`, `liaison/src/engine.rs:1573` | justified | u64 counters (`messages/src/liaison.rs:1090-1112`), +1 per publication, exchange, failure, reading, opening or served operation. Each event costs at least one line exchange or a 250 ms tick, far under 10^6/s, so 2^64 is out of reach. Horizon: the duration audit. |
| `liaison/src/engine.rs:1074` | justified | u64, +1 per received byte, at most the line's rate (5760 B/s at 57600 baud). 2^64 is out of reach. Horizon: the duration audit. |
| `liaison/src/engine.rs:943`, `liaison/src/engine.rs:1046` | to fix | `consecutive_failures` is a u32 (`messages/src/liaison.rs:1098`). In session it is capped by `lose_session` at `cfg.failures`. Out of session it keeps rising: `fail` increments it before its out-of-session return (`engine.rs:1046` then `1053-1055`), about once per failed opening. It is reset only by a session opened (`engine.rs:1462`) or a reset acquired (`engine.rs:926`). It wraps in release and panics in debug; the horizon is about 136 years at 1/s. Horizon: the duration audit. |
| `liaison/src/engine.rs:1576` | justified | A sum of waits in u64 ns. At most `cfg.queue` = 32 operations wait at once (`engine.rs:639`), so it grows by at most 32 ns per ns of run: at least 18 years of a permanently full queue. Horizon: the duration audit. |
| `liaison/src/engine/handset.rs:158` | to fix | The same sum for relayed frames. The number of relayed frames waiting is not capped across connections (R3, `handset.rs:106`). Even at one connection's cap, `relay_pending` + 512 frames, the horizon is about 1.1 years. |
| `liaison/src/engine.rs:1017` | justified | `i < bytes.len() <= 256` (`wire.rs:201`). |
| `liaison/src/engine.rs:1400`, `liaison/src/engine.rs:1401`, `liaison/src/engine.rs:1447` | justified | `len() >= 1`: the reply ends with a checked `#` (`frame.rs:245-247`, `engine.rs:1010-1017`). |
| `liaison/src/engine.rs:1431`, `liaison/src/engine.rs:1444` | justified | The byte is checked as `[0-9]` / `[0-7]` (`frame.rs:258-259`), so `- b'0'` cannot underflow. |
| `liaison/src/engine/handset.rs:87`, `liaison/src/engine/handset.rs:98`, `liaison/src/engine/handset.rs:155`, `liaison/src/engine/handset.rs:184`, `liaison/src/engine/handset.rs:201`, `liaison/src/engine/handset.rs:220`, `liaison/src/engine/handset.rs:247`, `liaison/src/engine/handset.rs:259` | justified | u64 counters (`messages/src/liaison.rs:777-786, 1109`), +1 per loopback connection, refusal or relayed frame. Even at 10^5/s, 2^64 is millions of years away. Horizon: the duration audit. |
| `liaison/src/engine/handset.rs:741` | justified | `rounds` is a u32 incremented only while `rounds < cfg.stops` (`handset.rs:761`), after a first round from 0 (`handset.rs:708, 713`). So `rounds <= max(stops, 1) <= u32::MAX`. |

#### liaison — R7 results dropped (16 in the engine scope)

| where | class | case |
|---|---|---|
| `liaison/src/engine.rs:497` | justified | The `Option<String>` is only the reason for a loss already carried out inside `polluted` (`engine.rs:951`). `step` returns right after. |
| `liaison/src/engine.rs:575` | justified | `beat` returns a copy of the heartbeat. A failed send is counted in `lost` (`messages/src/heartbeat.rs:59-61`). |
| `liaison/src/engine.rs:591`, `liaison/src/engine.rs:594` | justified | `false` means the client is dead. `send` marks it so itself (`server.rs:137-147`) and it gets nothing more. |
| `liaison/src/engine.rs:906`, `liaison/src/engine.rs:1547` | justified | The reading is kept in `self.mount` (`engine.rs:1123`) and passed to every observer inside `take_reading`. The tuple is a convenience for callers that judge. |
| `liaison/src/engine.rs:1203`, `liaison/src/engine.rs:1276`, `liaison/src/engine.rs:1516`, `liaison/src/engine/handset.rs:357`, `liaison/src/engine/handset.rs:358`, `liaison/src/engine/handset.rs:361`, `liaison/src/engine/handset.rs:367` | justified | Each call is made in session (`engine.rs:1515`, `handset.rs:356/360/366`, and the `step` branch for 1203/1276). A failed exchange is counted and said by `fail` (`engine.rs:1037-1069`, event `exchange_failed`). What was read is learned inside the call (`ops.rs:322, 341, 374, 425`). The retry is the next period (`next_commissioning_at`, `next_recheck_at`, set before the call). |
| `liaison/src/engine/handset.rs:725` | to fix | The stop line's behaviour holds without the result: its read back at the deadline decides (`handset.rs:747-777`) and `fail` counts the failure. But `frames.push` (`handset.rs:727`) records the frame whether it was sent or not, so the `move_stop` event can list a `:Q<d>#`/`:Q#` that never left. |
| `liaison/src/engine/rate.rs:337` | justified | The owner change is recorded in the keeper by `observe` and said by the `rate_offset_cancelled` event with the readback (`rate.rs:338-345`). |
| `liaison/src/engine/rate.rs:391` | to fix | At the opening, the lease is closed first (`rate.rs:390`). If the cancellation then fails without losing the session (one failure is below `‹N échecs›`), Cyclops's offset stays on the board and nothing tries again: only the lease's end retries (`rate_lease_ended`, `rate.rs:351-368`), and the lease is gone. Contrast `rate_lease_ended`, which keeps the lease due on failure. |

#### liaison — R7 panics in a fn returning Result (3 in the engine scope)

| where | class | case |
|---|---|---|
| `liaison/src/engine/rate.rs:260`, `liaison/src/engine/rate.rs:294`, `liaison/src/engine/rate.rs:317` | justified | Same as R7 expect: `RateOffset`'s `to_value` cannot fail (`messages/src/liaison.rs:646-672`, derived, no map, f64 non-finite becomes Null). |

#### liaison — R7 print and eprint (1 in the engine scope)

| where | class | case |
|---|---|---|
| `liaison/src/engine.rs:785` | to fix | One `eprintln!` per event. On the image, stderr is a FIFO read by BusyBox `logger` (`image/.../overlay/usr/lib/cyclops/run`, step 2). If the logger ends, the write gets EPIPE and the liaison panics. If the logger lags, the write blocks the loop, against "never waits" (`engine.rs:6-11`) and the heartbeat. On another system, stderr is whatever the starter gave. |

#### liaison — R7 other panicking calls, R9, JPL

No rows in `engine.rs`, `engine/handset.rs` or `engine/rate.rs`.

#### liaison — summary

| rule | justified | bounded | to fix |
|---|---|---|---|
| R2 loops (19) | 1 | 18 | 0 |
| R3 growth (12) | 0 | 10 | 2 |
| R4 (8) | 0 | — | 8 |
| R7 expect (9) | 9 | — | 0 |
| R7 indexing (22 locations) | 22 | — | 0 |
| R7 arithmetic (57) | 54 | — | 3 |
| R7 results dropped (16) | 14 | — | 2 |
| R7 panic in Result fn (3) | 3 | — | 0 |
| R7 print (1) | 0 | — | 1 |

Findings that matter most:
1. **The event journal can kill or freeze the loop** (`engine.rs:785`). Every event is an `eprintln!` into a FIFO read by `logger`. If the logger dies, the liaison panics on EPIPE. If it lags, the loop blocks, and with it the heartbeat and the deadlines of the line.
2. **The work queue is not bounded for the relay** (`handset.rs:106`, `handset.rs:122`). `cfg.queue` counts operations only (`engine.rs:639`). `relay_pending` holds per connection, but it is reset at each connection (`relay.rs:191`) and overshot by one 512-byte read of ACK frames. A local client that reconnects in a loop grows `self.queue` without a cap. This also leaves `relay_stats.wait.total_wait_ns` (`handset.rs:158`) without a horizon.
3. **A failed cancellation of the rate offset at the opening is never retried** (`rate.rs:391`). The lease is closed just before (`rate.rs:390`), so Cyclops's offset can stay on the board for a whole session after one failed exchange.
4. **Config durations are safe only because of the binary's parse.** Every `now + cfg.x` is justified by `Duration::from_millis(u64)` in `cyclops-liaison.rs:70` plus CLOCK_BOOTTIME. `Config` has `pub` fields and no validation, so a validated constructor would make the proof local. The same goes for `--stops` and `--failures`, which take any u32 and set the bounds of R2 (`engine.rs:868`) and R3 (`handset.rs:727`).
5. `consecutive_failures` is a u32 that keeps rising out of session (`engine.rs:1046` before the out-of-session return): this one is for the duration audit. A smaller point: `take_reading`'s expect (`engine.rs:1117`) holds only because each caller's reply was already parsed by `Frame::check`. Returning the parsed `Gxas` from the exchange would remove the double parse and the expect.

#### Transposition notes

- `arithmetic_side_effects` flags `Duration + Duration` and `Duration * u32`. Those can only panic, never wrap, so the question is the bound of the operand. The lint cannot see a bound held by the CLI parser in another file.
- `indexing_slicing` flags `serde_json::Value` `IndexMut<&str>` (`body["x"] = …`). That is a type-dependent panic (non-object), not an out-of-range index.
- `unused_results` matches the original rule 7 (check every non-void return). It also flags returns that are only conveniences (`take_reading`'s tuple, `beat`'s copy). The two real findings in this scope (`rate.rs:391`, `handset.rs:725`) are among them.
- R3's growth candidates do not show which counter a cap actually counts. The tool cannot see that the cap at `engine.rs:639` excludes relayed work, which is finding 2.
- No rule catches a blocking write in a loop claimed to never wait (`eprintln!` into a pipe). Rule 7's print row finds it only through the panic.

### liaison: the rest, and its rule 10

Every other file of the liaison; rule 10 for the whole crate.

#### liaison — R2 loops (to read) (17 of 36, outside `engine*`)

| where | class | case |
|---|---|---|
| `liaison/src/bin/cyclops-liaison.rs:60` | bounded | `i` goes up by at least 1 each turn (`:110`, and `value()` at `:63`), so there are at most `args.len()` turns |
| `liaison/src/gxas.rs:65` | bounded | 34 or 30 groups: the only callers pass 136 chars (length checked at `gxas.rs:88`) or 120 chars (checked at `gxcs.rs:47`) |
| `liaison/src/gxas.rs:67` | bounded | `chunks(4)`: at most 4 per chunk |
| `liaison/src/gxas.rs:97` | bounded | `DOUBLES` is a `[_; 9]` constant (`gxas.rs:48`) |
| `liaison/src/relay.rs:47` | bounded | input ≤ 512 bytes, the read buffer at `relay.rs:209` |
| `liaison/src/relay.rs:167` | to fix | Accepts until `WouldBlock` with no cap per poll. A local client that keeps connecting keeps the main loop here. Each refused connection is also an event (`:174`) |
| `liaison/src/relay.rs:210` | to fix | `pending < max_pending` only counts finished frames. Bytes outside a frame, or a frame never finished, add nothing, so a client that keeps writing them keeps the loop reading until `WouldBlock` |
| `liaison/src/relay.rs:214` | bounded | ≤ 512 frames per read (512-byte buffer at `:209`; at least 1 byte per frame, since an `ACK` alone is a frame, `:52`) |
| `liaison/src/relay.rs:250` | bounded | Every `Ok(n)` drains n > 0 bytes (`Write` contract, `Ok(0)` returns at `:252`). `WouldBlock` and errors return. Only `EINTR` turns without progress |
| `liaison/src/server.rs:100` | to fix | Same as `relay.rs:167`: accepts until `WouldBlock`, no cap per poll |
| `liaison/src/server.rs:128`, `liaison/src/server.rs:155`, `liaison/src/server.rs:163`, `liaison/src/server.rs:178` | to fix | Bounded by `clients.len()`, which has no cap (R3 `server.rs:121`). The only limit is the kernel's fd limit (`EMFILE` → `break` at `:124`) |
| `liaison/src/server.rs:199` | to fix | Reads until `WouldBlock`/EOF with no cap per turn. A client that keeps writing holds the loop. It also keeps reading a client already marked `dead` by `refuse` (`:229`): `line()` returns early, but the read loop does not check `dead` |
| `liaison/src/server.rs:206` | bounded | ≤ 4096 lines per read (buffer at `server.rs:198`) |
| `liaison/src/wire.rs:183` | bounded | Each turn's `poll` timeout is the time left to `until` (`:184-189`). Once `until` is past, `poll` returns 0 at once and the loop returns (`:198`). Only `EINTR` (`:194`, `:211`) turns again |

#### liaison — R3 growth calls (to read) (15 of 27)

| where | class | case |
|---|---|---|
| `liaison/src/rate.rs:240` | to fix | Persistent (`RateKeeper.ra`/`dec`). One value is added per failed `:SXR` exchange with a new value. It is reset only by a `1` reply (`:236`), a `cyclops` reading (`:149-150`) or a board restart (`:198`, `engine.rs:1476`). A session loss does not reset it, and nothing caps it |
| `liaison/src/relay.rs:53`, `liaison/src/relay.rs:65` | bounded | Local `out`: at most one frame per input byte, input ≤ 512 (`relay.rs:209`) |
| `liaison/src/relay.rs:61` | bounded | Persistent `Assembler.frame`, capped at `KEEP_AT_MOST` = 256 by the check at `relay.rs:60` |
| `liaison/src/relay.rs:174`, `liaison/src/relay.rs:192`, `liaison/src/relay.rs:229` | to fix | Local `events`: one per connection accepted, refused or gone in this poll. The accept loop (`relay.rs:167`) has no cap |
| `liaison/src/relay.rs:214` | bounded | `Assembler::push`: persistent buffer capped at 256 (`:60`); returned `Vec` ≤ 512 |
| `liaison/src/relay.rs:216` | bounded | Per connection, ≤ `relay_pending` (8, `config.rs:98`) + 511. The check at `:210` runs per read, not per frame, so one read of 512 `ACK`s pushes 512 frames. The bound is real but soft (see summary) |
| `liaison/src/relay.rs:241` | to fix | Persistent `Connection.outbox`, no cap. A hand controller that never reads its replies makes it grow, once the kernel buffer is full, for as long as it sends frames (each served frame lowers `pending`). The server's outbox has `Limits`; the relay's has none |
| `liaison/src/server.rs:121` | to fix | Persistent `clients`, no cap. Each client holds up to 1 MiB of decoder (`framing.rs:19,70`) plus 256 KiB of outbox (`outbox.rs:36`), against the 512 MB of the Pi Zero 2 W |
| `liaison/src/server.rs:206` | bounded | `LineDecoder` buffer capped at `MAX_LINE` (`messages/src/framing.rs:70`); returned lines ≤ 4096 |
| `liaison/src/server.rs:282`, `liaison/src/server.rs:286` | to fix | Local `inbound`, but fed by the read loop with no cap (`server.rs:199`): one turn can return any number of requests |
| `liaison/src/time.rs:306` | bounded | Local; at most one push per `set_origin` call, and at most one call per `opening`/`reading`/`manual` |

#### liaison — R4 functions over 60 lines (6 of 14)

| where | class | case |
|---|---|---|
| `liaison/src/bin/cyclops-liaison.rs:49` | to fix | `parse`, lines 49–114: a flag match plus closures. Splitting into paths and config is mechanical |
| `liaison/src/commissioning.rs:174` | to fix | `read_points`, lines 174–247: two independent blocks (hardware `:177-219`, configuration `:220-238`) |
| `liaison/src/gesture.rs:67` | to fix | `classify`, lines 67–141: ordered prefix tests. Could become a const table in CT § 13.2 order (needs a decision) |
| `liaison/src/gxas.rs:123` | justified | One struct literal with no branch; each line is one field of CT § 5.3, tested field by field at `gxas.rs:259` |
| `liaison/src/lx200.rs:34` | justified | A line-by-line port of upstream `getReplyType` (`CommandMeta.h` at `efe66bd`), tested row by row at `lx200.rs:125`. Splitting it breaks the comparison with upstream |
| `liaison/src/server.rs:233` | to fix | `line`, lines 233–308: parsing and dispatch can be separated |

#### liaison — R7 unwrap, expect, panic, unreachable, todo, unimplemented (4 of 13)

| where | class | case |
|---|---|---|
| `liaison/src/ops.rs:283` | justified | `to_value` is only called on derived `Serialize` structs of `messages/src/liaison.rs`, whose maps all have string keys. `Done`'s own impl (`liaison.rs:336`) cannot fail. serde_json's value serializer turns a non-finite f64 (the `NAN` of `ops.rs:316`) into `Null`, never an error |
| `liaison/src/ops.rs:407` | justified | The reply was already checked by the same function: `Reader::read` → `exchange` → `check: Some(frame)` (`engine.rs:825`) → `frame.check` (`engine.rs:1012`), which for `Gxcs` is `Gxcs::parse` itself (`frame.rs:270-273`), deterministic on the same bytes |
| `liaison/src/rate.rs:162` | justified | `to_vec` of a `json!` `Value` with string keys cannot fail. The rates are finite, checked at `ops.rs:256` |
| `liaison/src/time.rs:323` | justified | `Stored` is `{TimeOrigin (derived enum), Option<i64>}`, which cannot fail to encode |

#### liaison — R7 indexing and slicing (33 of 57)

| where | class | case |
|---|---|---|
| `liaison/src/bin/cyclops-liaison.rs:61` | justified | `while i < args.len()` at `:60`, re-checked before each read |
| `liaison/src/commissioning.rs:163` | justified | Read-only `Index<&str>` on a `serde_json::Value` returns `Null` for a missing key, never panics (only `IndexMut` can). The keys are checked against the fields in `tests/configuration.rs:128-131` |
| `liaison/src/frame.rs:291`, `liaison/src/frame.rs:292`, `liaison/src/frame.rs:293`, `liaison/src/frame.rs:294`, `liaison/src/frame.rs:297`, `liaison/src/frame.rs:298` | justified | `body.len() == degrees + 7` is checked first and `&&` short-circuits (`frame.rs:290`), so every index ≤ `degrees + 6` |
| `liaison/src/frame.rs:304`, `liaison/src/frame.rs:305` | justified | The first byte is matched as ASCII `+`/`-` (`:303`), so byte 1 is a char boundary |
| `liaison/src/gesture.rs:166`, `liaison/src/gesture.rs:169` | justified | `frame.len() < 3 \|\|` short-circuits before `frame[0]`, and returns before `frame[1]` (`gesture.rs:166`) |
| `liaison/src/gxas.rs:78` | justified | `base64` is `pub(crate)`. Its two callers pass 136→102 (`gxas.rs:92`, after the length check at `:88`) and 120→90 (`gxcs.rs:51`, after `:47`), so `group ≤ 33` and `group*3+3 ≤ raw.len()`. The precondition itself is only a `debug_assert` (`:64`); an `&[u8; N]` parameter would make it a type |
| `liaison/src/gxas.rs:88`, `liaison/src/gxas.rs:92` | justified | `reply.len() != 137 \|\|` short-circuits (`gxas.rs:88`) |
| `liaison/src/gxas.rs:108`, `liaison/src/gxas.rs:114`, `liaison/src/gxas.rs:119` | justified | `raw: [u8; 102]`. Private helpers called only with constant offsets: `f64_at` ≤ 76+8 (`DOUBLES` `:48-58`, `:170-178`), `i32_at` 84 and 88 (`:179`), `bit` bytes 0–5 |
| `liaison/src/gxcs.rs:47`, `liaison/src/gxcs.rs:51` | justified | `reply.len() != 121 \|\|` short-circuits (`gxcs.rs:47`) |
| `liaison/src/gxcs.rs:59`, `liaison/src/gxcs.rs:64`, `liaison/src/gxcs.rs:70`, `liaison/src/gxcs.rs:78` | justified | `raw: [u8; 90]`. `base` ∈ `MOTORS` = [0, 16] (`gxcs.rs:41`) plus constants ≤ 15, so the highest index is 31 |
| `liaison/src/ops.rs:279` | justified | `..len().saturating_sub(1)` is always ≤ len |
| `liaison/src/ops.rs:332`, `liaison/src/ops.rs:333`, `liaison/src/ops.rs:334`, `liaison/src/ops.rs:365` | justified | The reply is checked by `Frame::check` (`engine.rs:1012`, through `engine.rs:825`): exactly one of `y`/`n`, `0-7` or `0-9` before `#` (`frame.rs:257-259`). Note: this holds in the one `Reader` impl (`engine.rs:1633`), not in the trait's type |
| `liaison/src/relay.rs:214`, `liaison/src/server.rs:206`, `liaison/src/wire.rs:210` | justified | `n ≤ buf.len()`, guaranteed by the `io::Read::read` contract |

#### liaison — R7 arithmetic that can overflow or divide by zero (48 of 105)

| where | class | case |
|---|---|---|
| `liaison/src/bin/cyclops-liaison.rs:63`, `liaison/src/bin/cyclops-liaison.rs:110` | justified | `usize` and `i ≤ args.len() + 1` |
| `liaison/src/frame.rs:290`, `liaison/src/frame.rs:293`, `liaison/src/frame.rs:294`, `liaison/src/frame.rs:297`, `liaison/src/frame.rs:298` | justified | `degrees` ∈ {2, 3}: the only callers are `frame.rs:255-256` |
| `liaison/src/gxas.rs:64` | justified | Division by the constant 4; `len/4*3 < len` |
| `liaison/src/gxas.rs:69`, `liaison/src/gxas.rs:70`, `liaison/src/gxas.rs:71` | justified | Each subtraction sits inside its matched byte range, and the result is ≤ 63 |
| `liaison/src/gxas.rs:78`, `liaison/src/gxas.rs:108`, `liaison/src/gxas.rs:114` | justified | `group ≤ 33` and offsets ≤ 88 (same proofs as indexing) |
| `liaison/src/gxcs.rs:59`, `liaison/src/gxcs.rs:64`, `liaison/src/gxcs.rs:70`, `liaison/src/gxcs.rs:73`, `liaison/src/gxcs.rs:74`, `liaison/src/gxcs.rs:77`, `liaison/src/gxcs.rs:78`, `liaison/src/gxcs.rs:82`, `liaison/src/gxcs.rs:83` | justified | `base ≤ 16` (`gxcs.rs:41`) plus a constant ≤ 15 |
| `liaison/src/ops.rs:334`, `liaison/src/ops.rs:365` | justified | The byte is a checked digit (`frame.rs:258-259`, through `engine.rs:1012`), so `- b'0'` cannot go below 0 |
| `liaison/src/relay.rs:184`, `liaison/src/server.rs:117` | justified | `u64`, +1 per connection accepted; 2^64 is out of reach. Horizon: duration audit |
| `liaison/src/relay.rs:215` | justified | `usize`, ≤ `max_pending` + 511, reset per connection (`relay.rs:191`, `:210`) |
| `liaison/src/time.rs:74`, `liaison/src/time.rs:91` | justified | `year2 ≤ 99` and the hour, minute, second and day are checked (`time.rs:84-89`), so year ≤ 2099 and the result is ≈ 4.1e9 |
| `liaison/src/time.rs:101`, `liaison/src/time.rs:103`, `liaison/src/time.rs:104`, `liaison/src/time.rs:105`, `liaison/src/time.rs:106`, `liaison/src/time.rs:107` | justified | Private `days_from_civil`, whose only caller is `unix_seconds` with the bounded inputs above (`time.rs:91`) |
| `liaison/src/time.rs:115`, `liaison/src/time.rs:117`, `liaison/src/time.rs:118`, `liaison/src/time.rs:119`, `liaison/src/time.rs:120`, `liaison/src/time.rs:121`, `liaison/src/time.rs:122`, `liaison/src/time.rs:123` | justified | Safe for every `i64`: `days = unix.div_euclid(86_400)` ≤ 1.07e14. After that `doe` ∈ [0, 146096], `yoe` ≤ 399, `mp` ≤ 11, and `era*400` ≈ 3e11 |
| `liaison/src/wire.rs:164` | justified | bitflags `-=` is a set difference (`a & !b`), not arithmetic |

#### liaison — R7 results dropped (11 of 27)

| where | class | case |
|---|---|---|
| `liaison/src/bin/cyclops-liaison.rs:80` | justified | Only the refusal is wanted here. `Relay::bind` checks again and uses the address (`relay.rs:130`) |
| `liaison/src/ops.rs:404` | justified | The `Ok` value is already stored in `reading.hardware` (`ops.rs:403`); only the error is propagated |
| `liaison/src/relay.rs:182` | to fix | A failed `TCP_NODELAY` is silent: no event, no stat. The relay's latency then changes without anyone seeing it (#82's delayed-ACK finding) |
| `liaison/src/relay.rs:243` | justified | A failed write is seen again at the next poll: `read_connection` calls `flush` and marks the connection gone (`relay.rs:208`) |
| `liaison/src/relay.rs:254` | justified | Dropping the `Drain` is what removes the range |
| `liaison/src/server.rs:118` | justified | First push into an empty outbox. It can only fail if the hello line is over `hard` = 256 KiB (`outbox.rs:135`, `config.rs:95`), and the hello is fixed at bind (`engine.rs:306`): a few hundred bytes |
| `liaison/src/server.rs:156`, `liaison/src/server.rs:164` | justified | `Pushed::Replaced`/`Dropped` is the designed degradation (`outbox.rs:10-13`). The subscriber sees the gap in the event numbers; the outbox counts the drops |
| `liaison/src/server.rs:271` | justified | The client is closed at the next flush either way (`:272`, `:185-186`). A full outbox means it is not reading, so it would not read the goodbye either |
| `liaison/src/time.rs:158` | justified | Directory fsync for files under `/run` (tmpfs, `S41cyclops:69`), which a power loss erases anyway (`time.rs:23`) |
| `liaison/src/time.rs:331` | to fix | A failed removal is silent: it is not in `last_error`, unlike `store`'s error (`time.rs:324-326`). The file left behind can bring back, at the next run, an origin this run revoked (`time.rs:253`, read at `:189`) |

#### liaison — R7 panics in a fn returning Result (0 of 3)

None in this scope (all three are in `engine/rate.rs`).

#### liaison — R7 print and eprint (6 of 7)

On the image, stderr is a FIFO read by BusyBox `logger`, set up by `image/.../usr/lib/cyclops/run` just before the `exec`. The supervisor sets only stdin (`supervisor.rs:403`). An `EPIPE` there makes `eprintln!` panic.

| where | class | case |
|---|---|---|
| `liaison/src/bin/cyclops-liaison.rs:122`, `liaison/src/bin/cyclops-liaison.rs:124`, `liaison/src/bin/cyclops-liaison.rs:139` | justified | The process exits right after (`:125`, `:144`); a panic only changes the exit status |
| `liaison/src/bin/cyclops-liaison.rs:132`, `liaison/src/bin/cyclops-liaison.rs:147`, `liaison/src/bin/cyclops-liaison.rs:153` | to fix | A failed diagnostic kills the liaison before its loop starts (if the logger died, or on another system where stderr is a dead pipe). `let _ = writeln!(io::stderr(), …)` removes it |

#### liaison — R7 other panicking calls (to read) (7 of 7)

| where | class | case |
|---|---|---|
| `liaison/src/gxas.rs:65` | justified | `chunks` panics only on size 0; the size is the constant 4 |
| `liaison/src/gxas.rs:78`, `liaison/src/gxas.rs:108`, `liaison/src/gxas.rs:114`, `liaison/src/gxas.rs:127`, `liaison/src/gxcs.rs:64` | justified | The source is a constant-width range of the same length as the destination array (3, 8, 4, 4, 4), in range by the proofs above |
| `liaison/src/relay.rs:254` | justified | `n ≤ outbox.len()`: `Write::write(&self.outbox)` at `relay.rs:251` returns at most the slice's length |

#### liaison — R9 unsafe, dyn, fn and raw pointers (20)

| where | class | case |
|---|---|---|
| `liaison/src/ops.rs:80`, `liaison/src/ops.rs:83` | to fix | Function pointers (`Run`, `Judge`; `ops.rs:80` is also `dyn Reader`), which the original rule 9 forbids by name. The call graph does not follow them (`measures.md:167`: 21 indirect calls in `ops.rs`). Dispatching by `match` on the 9 operations of `OPERATIONS` (`ops.rs:128`) would make it static (needs a decision) |
| `liaison/src/ops.rs:286`, `liaison/src/ops.rs:294`, `liaison/src/ops.rs:298`, `liaison/src/ops.rs:312`, `liaison/src/ops.rs:326`, `liaison/src/ops.rs:331`, `liaison/src/ops.rs:345`, `liaison/src/ops.rs:351`, `liaison/src/ops.rs:364`, `liaison/src/ops.rs:378`, `liaison/src/ops.rs:398`, `liaison/src/ops.rs:419`, `liaison/src/ops.rs:429` | to fix | `Reader` has one implementation (`engine.rs:1632`). The `dyn` only exists so a const fn-pointer table can ignore `Liaison<W, C>`. The guard worth keeping, operations reach the line only through `Frame` (`ops.rs:57-59`), holds just as well with `R: Reader` |
| `liaison/src/time.rs:217`, `liaison/src/time.rs:224`, `liaison/src/time.rs:237`, `liaison/src/time.rs:270` | to fix | Production uses only `Realtime` (`bin:136`), and `Liaison` is already generic over `C: SystemClock` (`engine.rs:199`). `clock: &impl SystemClock` removes the vtable mechanically |

#### liaison — JPL sockets, files, shared memory, spawns (27)

| where | class | case |
|---|---|---|
| `liaison/src/relay.rs:25`, `liaison/src/relay.rs:88`, `liaison/src/relay.rs:95`, `liaison/src/relay.rs:131` | justified | Message channel: LX200 frames, ended by `#`, to and from the ported hand controller (`shc_cyclops_teenastro`). Loopback only, checked at `relay.rs:113` |
| `liaison/src/server.rs:16`, `liaison/src/server.rs:43`, `liaison/src/server.rs:57`, `liaison/src/server.rs:76` | justified | Message channel: the `cyclops-messages` protocol (`7_Docs/contrat-socket-liaison.md`) |
| `liaison/src/server.rs:70`, `liaison/src/server.rs:72` | justified | The socket's own node, the meeting point; not data |
| `liaison/src/time.rs:30`, `liaison/src/time.rs:149`, `liaison/src/time.rs:152`, `liaison/src/time.rs:156`, `liaison/src/time.rs:157`, `liaison/src/time.rs:189`, `liaison/src/time.rs:331`, `liaison/src/rate.rs:207` | justified | Private to the liaison. The time origin and the « en vol » mark are read back only by the liaison's own next run (`time.rs:189`; the mark only through `exists()`, `rate.rs:91`). No other reader in the workspace or in `image/` (grep). On the image they live in `/run/cyclops-liaison` 0700 (`S41cyclops:69`, `supervisor.json:14-15`, `image/README.md:764`). But the binary's defaults (`cyclops-liaison.rs:55`, `:57`) put them in `/run/cyclops`, the clients' group directory: see summary |
| `liaison/src/wire.rs:16`, `liaison/src/wire.rs:18`, `liaison/src/wire.rs:20`, `liaison/src/wire.rs:83`, `liaison/src/wire.rs:140`, `liaison/src/wire.rs:143`, `liaison/src/wire.rs:149` | justified | The board's line (serial, or TCP to the fake mount's bridge). The liaison is the only process on it (CT § 0) |

#### liaison — R10 pedantic and nursery (342, whole crate, by lint)

| where | class | case |
|---|---|---|
| `use_self` (145) | to fix (mechanical) | `clippy --fix` |
| `must_use_candidate` (63) | to fix (mechanical) | Add `#[must_use]`. It also helps rule 7: a dropped result becomes visible |
| `missing_const_for_fn` (33) | to fix (mechanical) | Add `const`; no safety value |
| `too_long_first_doc_paragraph` (22) | to fix (mechanical) | Give the first sentence its own paragraph |
| `missing_errors_doc` (19) | to fix | Each `# Errors` section has to say which errors; it has to be written |
| `doc_markdown` (14) | to fix (mechanical) | Mostly false positives (`TeenAstro`, `MeS`): add them to `doc-valid-idents`, and backticks around `TC_BOTH` (`commissioning.rs:37`) |
| `needless_pass_by_value` (10) | to fix (mechanical) | Take `&T`/`&str` |
| `cast_possible_truncation` (6) | to fix (mechanical) | Use `try_from` or the existing `ns` (`engine.rs:276`) for queue sizes ≤ 32/8, the client count, and `as_nanos` (`time.rs:340`). Exception: `time.rs:221` (f64→i64 `as` saturates, the offset is ≪ 2^63 ms) |
| `needless_continue` (6) | to fix (mechanical) | Trivial edit |
| `single_match_else` (5) | to fix (mechanical) | Rewrite as `if let … else` |
| `unnecessary_wraps` (3) | justified for `ops.rs:298`, `:302`; to fix (mechanical) for `gesture.rs:56` | The `ops` signatures are imposed by `Run`/`Judge` (`ops.rs:80`, `:83`) and go if R9 goes. `g` always returns `Some` |
| `match_same_arms` (2) | to fix (mechanical) | Merge the arms (`engine.rs:136`, `frame.rs:226`) |
| `struct_excessive_bools` (2) | to fix | `Liaison` (`engine.rs:199`: `in_session`, `opening`, `just_opened`, `first_opening`, `reconcile`, `line_broken`…) and `Client` (`closing`, `dead`) are state machines written as bools. Turning them into enums needs a decision |
| `cast_possible_wrap` (1) | justified | `OFlags::NOCTTY` = 0o400 < 2^31 (`wire.rs:143`) |
| `cast_precision_loss` (1) | justified | `utc` ≤ 4.1e9 < 2^53, bounded by `year2 ≤ 99` (`time.rs:84`) |
| `derive_partial_eq_without_eq` (1) | to fix (mechanical) | `serde_json::Value` is `Eq`, so `AxisChange` can derive it |
| `enum_glob_use` (1) | to fix (mechanical) | `gesture.rs:68` |
| `format_collect` (1) | to fix (mechanical) | `frame.rs:111` |
| `if_not_else` (1) | to fix (mechanical) | `engine.rs:419` |
| `missing_panics_doc` (1) | to fix (mechanical) | `rate.rs:160`. The expect it documents is justified (R7 `rate.rs:162`) |
| `needless_pass_by_ref_mut` (1) | to fix (mechanical) | `time.rs:329`. It goes away if the fix of `time.rs:331` records the error in `last_error` |
| `or_fun_call` (1) | to fix (mechanical) | `time.rs:148` |
| `read_zero_byte_vec` (1) | justified | False positive: `Client::read(&mut Vec<Inbound>)` (`server.rs:194`) is not `io::Read::read`; the `Vec` is the output list |
| `redundant_clone` (1) | to fix (mechanical) | `engine.rs:662` |
| `struct_field_names` (1) | to fix (mechanical) | Rename `Queued::queued_at` (`engine.rs:152`) |

#### liaison — summary

| rule | bounded | justified | to fix (mechanical) | to fix |
|---|---|---|---|---|
| R2 loops (17) | 9 | 0 | – | 8 |
| R3 growth (15) | 7 | 0 | – | 8 |
| R4 (6) | – | 2 | 0 | 4 |
| R7 expect (4) | – | 4 | 0 | 0 |
| R7 indexing (33) | – | 33 | 0 | 0 |
| R7 arithmetic (48) | – | 48 | 0 | 0 |
| R7 results dropped (11) | – | 9 | 0 | 2 |
| R7 print (6) | – | 3 | 0 | 3 |
| R7 other panicking (7) | – | 7 | 0 | 0 |
| R9 (20) | – | 0 | 4 (time.rs) | 16 |
| JPL (27) | – | 27 | 0 | 0 |
| R10 (25 lints) | – | 4 (+ `unnecessary_wraps` in part) | 19 (+ `gesture.rs:56`) | 2 |

What matters for the architect:

1. **The liaison's socket bounds neither its turn nor its memory.** No cap on accepts or reads per turn (`server.rs:100`, `server.rs:199`), and no cap on clients (`server.rs:121`). A member of `cyclops-liaison-clients` that floods, or opens many connections, can hold the main loop, which is the one serving the board's line. Each client can hold 1.25 MiB on a 512 MB Pi. A client marked `dead` is still read until `WouldBlock`.
2. **The relay's bounds are soft or missing.**
   - The outbox has no cap (`relay.rs:241`), unlike the server's `Limits`.
   - The accept loop has no cap (`relay.rs:167`).
   - `max_pending` counts only finished frames, so bytes that make no frame are read without limit (`relay.rs:210`).
   - The check runs per read, not per frame, so one 512-byte read of `ACK`s gives 512 frames against a bound of 8 (`relay.rs:52-53`, `:214-215`). The comment's promise (`relay.rs:99-101`) holds only up to 511 frames per read. The engine's queue does not cap relayed frames either (`handset.rs:106`, to fix, confirmed by the engine's reader), so that overshoot reaches the queue unchecked.
3. **No real panic path in the parsing.** Every index into a reply is proven by a fixed-length check in the same function (`gxas.rs:88`, `gxcs.rs:47`, `frame.rs:290`, `gesture.rs:166`) or by the reply's form check (`engine.rs:1012` via `engine.rs:825`). The last kind (`ops.rs:332-365`, `:407`) is an invariant of the one `Reader` implementation, not of a type. The panics that remain are start-up `eprintln!`s on `EPIPE` (`bin:132`, `:147`, `:153`).
4. **The time origin's file.** A failed removal is silent, and the file left behind can bring a revoked origin back at the next run (`time.rs:331` → `:253`).
   - Neither the time origin nor the rate mark is read by any other process, so both are private.
   - But the binary's defaults (`cyclops-liaison.rs:55`, `:57`) put them in `/run/cyclops`, the clients' group directory. The image moves them to `/run/cyclops-liaison` 0700 for exactly that reason (`image/README.md:764`).
   - The mark's mere presence makes the next opening cancel any rate offset read (`README.md:212-215`). On a hand-installed system with the defaults, a client in that group could create it.
5. **R9 is one decision.** The fn-pointer table of `ops.rs` (forbidden by name in the original rule 9, and invisible to the call graph) forces `dyn Reader`. `dyn SystemClock` is gratuitous, since `Liaison` is already generic over `C`. Smaller: `rate.rs:240` lets the list of possible values grow with each failed exchange, with no cap.

#### Transposition notes

- `arithmetic_side_effects` flags bitflags `-=` (`wire.rs:164`) and subtractions already confined by their match arm (`gxas.rs:69-71`). `indexing_slicing` flags indices proven by a short-circuit just before them. Neither lint sees a check in the same expression. The rows worth reading are those whose guard is in another function (`ops.rs:332-365`).
- `too_many_lines` counts a single struct literal (`gxas.rs:123`) and a port of a table (`lx200.rs:34`). Holzmann's "one page" aims at control flow, which these do not have.
- The original rule 2 does not name the real risk in this crate: "drain until `WouldBlock`" loops (`relay.rs:167`, `:210`, `server.rs:100`, `:199`), whose bound is a peer's sending rate. The measure finds them; the rule needs a policy for them (a cap per turn).
- `unused_results` flags `Vec::drain(..n);` and `x?;`, both idioms. `read_zero_byte_vec` fires on a method that only happens to be called `read`.
- JPL, files: whether a file is shared depends on where it is deployed (directory and permissions), not on the code. The same file is private on the image and reachable by clients at the binary's default path.

### supervisor

#### supervisor: sections with nothing to classify

measures.md lists no rows for R1 recursion, R2 lints, R6 statics, R7 unwrap/expect/panic, R7 panics in a fn returning Result, R7 other panicking calls, R8 or R9. I searched `supervisor/src/` for R9 and found no `dyn`, `unsafe`, `fn(` or raw pointer; the only hit is a doc comment saying the workspace forbids `unsafe`.

#### supervisor — R2 loops (to read) (6)

| where | class | case |
|---|---|---|
| `supervisor/src/bin/cyclops-supervisor.rs:36` | bounded | Runs over a literal array of 2 signals, `[SIGTERM, SIGINT]`. |
| `supervisor/src/config.rs:190` | bounded | One pass per `processes` entry of the config file. The file is read once at start (`cyclops-supervisor.rs:27` → `config.rs:156`), and the empty list is refused at `config.rs:186`. The inner `any` at :194 makes it quadratic, bounded by the same count. Nothing caps the file's size (`fs::read` reads it all), but it is the image's own file. |
| `supervisor/src/supervisor.rs:191` | justified | This is the main loop. It ends only on SIGTERM/SIGINT (the flag registered at `cyclops-supervisor.rs:37`), and only once every slot is `Done` (:221). Each turn is bounded: `turn` never waits (64 datagrams at most, `try_wait`, non-blocking sends), and `wait` waits `TICK` = 50 ms at most (poll timeout, :232-237). |
| `supervisor/src/supervisor.rs:217`, `supervisor/src/supervisor.rs:258` | bounded | Runs over `0..self.slots.len()`. `slots` is built one per configured process at :163-172 and nothing ever pushes to it or removes from it. |
| `supervisor/src/supervisor.rs:290` | bounded | `DATAGRAMS_PER_TURN` = 64, a constant at :45. An EINTR `continue` (:293) uses up one of the 64 turns. |

#### supervisor — R3 growth calls (to read) (5)

| where | class | case |
|---|---|---|
| `supervisor/src/config.rs:68`, `supervisor/src/config.rs:69`, `supervisor/src/config.rs:70`, `supervisor/src/config.rs:71` | bounded | Local to `command_args`. It adds 4 elements to a clone of the configured `args` and returns it; it is called once per start (:402). |
| `supervisor/src/config.rs:217` | bounded | Local to `parse`: one push per entry of `file.processes`, with capacity reserved at :189. The vector becomes `cfg.processes`, a private field of `Supervisor` (`supervisor.rs:104`), and is never grown after that. |

#### supervisor — R4 functions over 60 lines (1)

| where | class | case |
|---|---|---|
| `supervisor/src/config.rs:161` | to fix | `parse` runs 94 lines (162–255), one validation after another. The per-process check (:190-223) and the watchdog check (:224-242) split off with no decision needed. |

#### supervisor — R5 assertions (1)

| where | class | case |
|---|---|---|
| `supervisor/src/watchdog.rs:44` | justified | A `const` assertion, checked when the crate compiles, never at run time. It ties `MIN_TIMEOUT` to 40 turns of `TICK`, as the contract requires (§ 10). |

#### supervisor — R7 indexing and slicing (27)

| where | class | case |
|---|---|---|
| `supervisor/src/supervisor.rs:259`, `supervisor/src/supervisor.rs:260`, `supervisor/src/supervisor.rs:263` | justified | `i` comes from `0..self.slots.len()` (:258). `slots.len() == cfg.processes.len()` because `slots` is built by mapping over `cfg.processes` (:163-172), and neither vector changes afterwards (both are private fields; no push or remove exists). |
| `supervisor/src/supervisor.rs:384`, `supervisor/src/supervisor.rs:385`, `supervisor/src/supervisor.rs:400`, `supervisor/src/supervisor.rs:409`, `supervisor/src/supervisor.rs:421`, `supervisor/src/supervisor.rs:435`, `supervisor/src/supervisor.rs:452`, `supervisor/src/supervisor.rs:453`, `supervisor/src/supervisor.rs:454`, `supervisor/src/supervisor.rs:457`, `supervisor/src/supervisor.rs:467`, `supervisor/src/supervisor.rs:475`, `supervisor/src/supervisor.rs:511`, `supervisor/src/supervisor.rs:526`, `supervisor/src/supervisor.rs:544`, `supervisor/src/supervisor.rs:551`, `supervisor/src/supervisor.rs:557` | justified | `step(i)`, the only caller of `start`, `watch` and `stop`, is called only from `for i in 0..self.slots.len()` (:217). `failed` and `mark` get the same `i`. Both vectors have the same length (:163-172), as in the row above. |
| `supervisor/src/supervisor.rs:331`, `supervisor/src/supervisor.rs:334`, `supervisor/src/supervisor.rs:355`, `supervisor/src/supervisor.rs:362` | justified | `i` comes from `cfg.processes.iter().position(...)` (:323-327), so `i < processes.len() == slots.len()` (:163-172). |
| `supervisor/src/supervisor.rs:300` | justified | `n < RECEIVE_BUFFER == buf.len()` is checked at :296 (`if n >= RECEIVE_BUFFER { … continue }`). `recv` never returns more than the buffer's length anyway. |

#### supervisor — R7 arithmetic that can overflow or divide by zero (7)

| where | class | case |
|---|---|---|
| `supervisor/src/config.rs:78` | justified | `Duration * u32`. `heartbeat` is at most `MAX_MS` = 1 day (validated at `config.rs:164`, :204), so even `u32::MAX` periods stay below `Duration`'s range (86 400 s × 4.3e9 ≈ 3.7e14 s, against 1.8e19 s). The value actually passed is `frozen_after_periods` ≤ 100 (`config.rs:169`). |
| `supervisor/src/journal.rs:34` | justified | Constant expression: `3 * 8 + {3,4,6}` is at most 30, which fits in a `u8`. |
| `supervisor/src/supervisor.rs:174`, `supervisor/src/supervisor.rs:571` | justified | `Instant + cfg.report`, where `report` is in 1..=86 400 000 ms (`config.rs:252` through the check at :164). Adding at most a day to `CLOCK_MONOTONIC` cannot overflow its `i64` seconds. The binary only builds `Config` through `Config::read` → `parse` (`cyclops-supervisor.rs:27`). |
| `supervisor/src/supervisor.rs:444`, `supervisor/src/supervisor.rs:473`, `supervisor/src/supervisor.rs:521` | justified | `Instant + delay`, where `delay = backoff(..)`. It is capped at `.min(restart_max)` (`config.rs:264`, with `saturating_mul` at :263), and `restart_max` ≤ 1 day (`config.rs:179`, checked at :164). |

#### supervisor — R7 results dropped (3)

| where | class | case |
|---|---|---|
| `supervisor/src/supervisor.rs:237` | justified | `poll` only paces the loop; its readiness result is not used, because the non-blocking `recv` (:291) reads whatever is there. Every error just ends the wait early; EINTR, the case written at :236, is the signal wake-up the stop needs. Residual: a lasting ENOMEM would make the loop spin without waiting. The loop would still be bounded and still feed the watchdog. |
| `supervisor/src/supervisor.rs:530` | to fix | A failed SIGKILL (EPERM, i.e. no CAP_KILL over a child running under another uid) is neither journaled nor retried. `killed = true` is set anyway (:531) and the line at :529 says "SIGKILL to pid". A frozen child that ignores SIGTERM then stays in `Stopping` forever and is never restarted; at shutdown the supervisor never reaches `Done`. The image grants CAP_KILL (`S41cyclops:93-94`), but the contract targets any Linux. |
| `supervisor/src/supervisor.rs:603` | to fix | The comment's case (:600-601), "it died meanwhile", returns no error: an unreaped zombie accepts `kill`. The error that can happen, EPERM, has no named case, and it is silent: the "SIGTERM to pid" lines (:264, :480) are journaled anyway. Same CAP_KILL dependency as the row above. |

#### supervisor — R7 print and eprint (4)

| where | class | case |
|---|---|---|
| `supervisor/src/bin/cyclops-supervisor.rs:24`, `supervisor/src/bin/cyclops-supervisor.rs:30`, `supervisor/src/bin/cyclops-supervisor.rs:38`, `supervisor/src/bin/cyclops-supervisor.rs:47` | to fix | In the image, stderr is a FIFO read by `logger` (`usr/lib/cyclops/run:52-53`). If the reader is gone, the write fails with EPIPE (Rust ignores SIGPIPE) and `eprintln!` panics. The process then exits 101 instead of the status 2 of contract § 2 or the status 1 of § 10. A closed fd 2 (EBADF) is swallowed by std, so it is not a panic. Each call is on an exit path, so the fix is mechanical: `let _ = writeln!(io::stderr(), …)`. |

#### supervisor — R9 unsafe, dyn, fn and raw pointers (0)

None. I found none by reading either (see the search above).

#### supervisor — JPL sockets, files, shared memory, spawns (14)

| where | class | case |
|---|---|---|
| `supervisor/src/config.rs:156` | justified | Not shared between processes. This is its configuration (`/etc/cyclops/supervisor.json`), written by the image build (`board/zero2w-ost/overlay/etc/cyclops/supervisor.json`), not by any running process. It is read once at start (`cyclops-supervisor.rs:27`). |
| `supervisor/src/journal.rs:14`, `supervisor/src/journal.rs:46`, `supervisor/src/journal.rs:56` | justified | Message channel: one syslog datagram per line (`<PRI>cyclops-supervisor[PID]: …`, `journal.rs:69`), sent one way, without waiting, to `/dev/log`. The reader is BusyBox's syslogd (contract § 8). |
| `supervisor/src/supervisor.rs:20`, `supervisor/src/supervisor.rs:105`, `supervisor/src/supervisor.rs:132` | justified | Message channel: the heartbeat socket, carrying the `cyclops-messages` `Heartbeat`, decoded by `Message::parse` at :301 (contract § 4). Writers: the processes that beat. In the image that is the liaison only (`supervisor.json`, `heartbeat_ms: 1000`); the shc does not beat. Only the group `cyclops-supervised` can send (`S41cyclops:70`, umask 007). The supervisor is the only reader. |
| `supervisor/src/supervisor.rs:128` | justified | Private to the process: it removes its own socket left by a previous run. `/run/cyclops-supervisor` is `cyclops-supervisor:cyclops-supervised 2750` (`S41cyclops:70`), so only the supervisor can create files there. Note: `remove_file` deletes whatever non-directory sits at the configured path, without checking it is a socket. |
| `supervisor/src/supervisor.rs:401` | justified | This is MINIX 3's reincarnation server, by design. Starting and restarting processes is its whole role (contract § 1, § 7). The children talk to it only through heartbeat datagrams (§ 4) and their exit status. It sends them signals and shares no data with them (stdin null at :403; stdout and stderr are inherited, and the image routes them, § 8). The program and its arguments come only from the validated config (`config.rs:200`, :207-216). |
| `supervisor/src/watchdog.rs:26`, `supervisor/src/watchdog.rs:129` | justified | Not shared between processes: the hardware watchdog device is a kernel interface, not another process. The supervisor is its only opener: `mdev.conf:12` gives it to `cyclops-supervisor`, mode 0600, and the driver refuses a second open, which `arm` treats as a refusal to start (`watchdog.rs:5-7`, contract § 10). It is opened once, from `Supervisor::new` (:137). |
| `supervisor/src/watchdog.rs:28`, `supervisor/src/watchdog.rs:78` | justified | Not shared between processes: `stat` of the configured device to get its major/minor numbers. Line 28 is a trait import (`os::unix::fs::{FileTypeExt, MetadataExt}`) that does no I/O; the pattern matched it by mistake. |
| `supervisor/src/watchdog.rs:84` | justified | Not shared between processes: a sysfs attribute published by the kernel's watchdog driver (`/sys/dev/char/MAJ:MIN/timeout`), which no process writes. It is read once, before arming. |

#### supervisor — R10 pedantic and nursery (45)

| where | class | case |
|---|---|---|
| `missing_const_for_fn` (11) | to fix (mechanical) | Add `const` to the serde default functions, `priority`, `lost`, `ms` and `major_minor`. There is nothing to decide. |
| `use_self` (11) | to fix (mechanical) | `cargo clippy --fix`. |
| `must_use_candidate` (6) | to fix (mechanical) | Add `#[must_use]`. For `disarm` (`watchdog.rs:178`) it is useful: its result decides the exit status (`cyclops-supervisor.rs:52`). |
| `too_long_first_doc_paragraph` (6) | to fix (mechanical) | Split each first doc paragraph after its first sentence. |
| `missing_errors_doc` (5) | to fix (mechanical) | Add a `# Errors` section; the error cases are already in each function's prose. |
| `doc_markdown` (2) | justified | Both hits are "BusyBox", a product name, not a code identifier (`config.rs:28`, `journal.rs:7`). If the lint is kept, add the name to `doc-valid-idents` in `clippy.toml`. |
| `cast_precision_loss` (1) | justified | `h.period_ns as f64` (`supervisor.rs:351`) is used only in the text of two journal lines (:354, :361). The exact comparison that judges the period is done in `u128` at :339. A sender's `u64` can go beyond 2^53, but only the displayed text loses precision. |
| `derive_partial_eq_without_eq` (1) | to fix (mechanical) | Every field of `Process` is `Eq`. |
| `needless_pass_by_value` (1) | to fix (mechanical) | `beat(&Heartbeat)`. |
| `option_if_let_else` (1) | to fix (mechanical) | `map_or_else` at `supervisor.rs:410`. This is style; Power of Ten has no matching rule. |

#### supervisor — summary

| rule | bounded | justified | to fix | to fix (mechanical) |
|---|---|---|---|---|
| R2 loops (6) | 5 | 1 | 0 | — |
| R3 growth (5) | 5 | 0 | 0 | — |
| R4 (1) | — | 0 | 1 | — |
| R5 (1) | — | 1 | 0 | — |
| R7 indexing (27) | — | 27 | 0 | — |
| R7 arithmetic (7) | — | 7 | 0 | — |
| R7 results dropped (3) | — | 1 | 2 | — |
| R7 print (4) | — | 0 | 4 | — |
| JPL (14) | — | 14 | 0 | — |
| R10 (10 lints, 45 hits) | — | 2 lints (3 hits) | 0 | 8 lints (42 hits) |

Findings that matter most for the architect:

1. **Signals sent without checking (`supervisor.rs:530`, `supervisor.rs:603`).** A SIGTERM or SIGKILL that fails (EPERM, without CAP_KILL) is silent, and `killed = true` is set anyway. A frozen child that ignores SIGTERM then stays in `Stopping` forever and is never restarted. At shutdown the supervisor never exits; `S41cyclops` SIGKILLs it after 10 s, the watchdog is still armed, and the board restarts. Only the image's CAP_KILL (`S41cyclops:93-94`) covers this, but the contract targets any Linux.
2. **`eprintln!` in `main` (4 rows).** On EPIPE from the logger FIFO the process panics, and the exit status the contract promises (2, or 1) becomes 101. The fix is mechanical.
3. **No `Instant + Duration` can panic.** Every duration is capped at 1 day by `MAX_MS` (`config.rs:151`, :164), `frozen_after_periods` ≤ 100 (:169), and the backoff is capped by `restart_max` (:264). The only way in is a `Config` built without `parse`, since its fields are `pub`; the binary never does that.
4. **26 of the 27 indexing rows rest on one invariant, `slots.len() == cfg.processes.len()`,** which comes from how `slots` is built (:163-172) and which no lint can see. Merging the two vectors into one per-process record (`Vec<(Process, Slot)>`, or a `process` field on `Slot`) would remove those rows by construction rather than by argument.
5. **Minor.** `Supervisor::new` removes whatever file sits at the configured socket path without checking it is a socket (`supervisor.rs:128`). A lasting `poll` ENOMEM would turn the loop into a spin (still bounded, still feeding the watchdog).

#### Transposition notes

- JPL pattern: `fs::{` catches `std::os::unix::fs::{FileTypeExt, MetadataExt}` (`watchdog.rs:28`), a trait import that does no I/O. `use` lines (`journal.rs:14`, `supervisor.rs:20`, `watchdog.rs:26`) are counted separately from the calls they serve, so one channel shows up as several rows.
- `arithmetic_side_effects` flags a constant expression (`journal.rs:34`, `3 * 8`) that a const context would prove.
- `let_underscore_must_use` sees `let _ =` but not the other ways a result can be dropped, such as `.ok()`, `.is_ok()` or `unwrap_or` (`journal.rs:58`, `journal.rs:71`, `supervisor.rs:234`). Here each of those is handled, by counting or by a constant that fits, but the measure would not show it if one were not.
- R2: the main loop at `supervisor.rs:191` is not "meant never to terminate". It ends on an outside signal. Rule 2's exception fits it only in spirit; the bound is "until the stop flag".
- R10: most of the pedantic and nursery hits (`use_self`, `missing_const_for_fn`, `must_use_candidate`, the doc lints, `option_if_let_else`) have no matching Power of Ten rule. They count only because rule 10 says to turn every warning on.

### collector and record

#### collector — R2 loops (to read) (4)

| where | class | case |
|---|---|---|
| `collector/src/bin/cyclops-collector.rs:39` | bounded | Bounded by `args.len()`, the process's argv. Every turn advances `i`: `value()` at `cyclops-collector.rs:42` once per arm, and `cyclops-collector.rs:67`. Every other arm returns. The loop runs once, at start. |
| `collector/src/collector.rs:158` | justified | The process's main loop, meant never to end except by a `Fatal` (`collector.rs:159-161`). Each turn waits at most until the next deadline (`collector.rs:182-189`, at least 1 ms). It waits through the socket's read timeout (`collector.rs:234`) or `sleep` (`collector.rs:193`). One read handles at most 64 KiB (`READ_BUFFER`, `collector.rs:69`). Not bounded: the file I/O of `Sink::append`/`sync` blocks for as long as the storage does, and the only guard is the supervisor's heartbeat timeout. |
| `collector/src/collector.rs:251` | bounded | `lines` is what one `LineDecoder::push` returns for `self.buf[..n]`. That is at most `n ≤ 64 KiB` lines (`READ_BUFFER`, `collector.rs:69`), each at most `MAX_LINE` = 1 MiB (`messages/src/framing.rs:19`, `:70`). |
| `collector/src/files.rs:217` | bounded | Bounded by the entries of the session directory. It runs once, in `Sink::open` (`files.rs:106`), at start. Cyclops sets no limit on the entry count; the filesystem holds a finite number. |

#### collector — R2 lints (0)

None.

#### collector — R3 growth calls (to read) (8)

| where | class | case |
|---|---|---|
| `collector/src/collector.rs:238` | bounded | Persistent: the decoder's `buffer` lives across reads. It is capped at `limit` = `MAX_LINE` (1 MiB): at `messages/src/framing.rs:70` a longer line is dropped (`TooLong`, head truncated to 64 bytes) and skipped. The returned `Vec<Line>` is local and bounded as at R2 `collector.rs:251`. |
| `collector/src/collector.rs:380` | bounded | Local: `out` is the collector's own `hello` plus `subscribe`. Both are fixed messages (`collector.rs:372-387`) of a few hundred bytes, built once per connection. |
| `collector/src/collector.rs:436`, `collector/src/collector.rs:460`, `collector/src/collector.rs:476`, `collector/src/collector.rs:482`, `collector/src/collector.rs:508`, `collector/src/files.rs:146` | bounded | Each of these appends to a file, not to a collection in memory. `Writer::append` allocates nothing per record (`record/src/writer.rs:21`, `:169-172`, a fixed source table `writer.rs:36`). Each file is capped at `max_file_bytes` (`files.rs:143`), except a first record that is larger than the cap. A payload is at most 1 MiB (a liaison line) or a hole's JSON (≤ ~6 MiB with escapes), below `MAX_PAYLOAD` (`record/src/format.rs:51`). Not capped: the session's total on disk (see summary). |

#### collector — R4 functions over 60 lines (0)

None.

#### collector — R6 statics (0)

None.

#### collector — R7 unwrap, expect, panic, unreachable, todo, unimplemented (0)

None.

#### collector — R7 indexing and slicing (2)

| where | class | case |
|---|---|---|
| `collector/src/bin/cyclops-collector.rs:40` | justified | `i < args.len()` is checked by the loop condition at `cyclops-collector.rs:39`, immediately before the index. `i` is only incremented after it (`:42`, `:67`). |
| `collector/src/collector.rs:238` | justified | `n` is what `Read::read(&mut self.buf)` returned. std's contract guarantees `n ≤ buf.len()`, and `buf` is `vec![0; READ_BUFFER]` (`collector.rs:152`). |

#### collector — R7 arithmetic that can overflow or divide by zero (19)

| where | class | case |
|---|---|---|
| `collector/src/bin/cyclops-collector.rs:42`, `collector/src/bin/cyclops-collector.rs:67` | justified | `i < args.len()` at `cyclops-collector.rs:39`, with at most two increments per turn, so `i ≤ args.len() + 1`. A slice length is at most `isize::MAX`. |
| `collector/src/collector.rs:280` | justified | Guarded by `event.seq > self.next_event` at `collector.rs:274`, so `event.seq ≥ 1`. |
| `collector/src/collector.rs:295`, `collector/src/collector.rs:296` | justified | Guarded by `gap.first_kept > gap.since.saturating_add(1)` at `collector.rs:290`. That gives `since < u64::MAX` (otherwise the saturated MAX could not be exceeded), and `first_kept ≥ 1`. |
| `collector/src/collector.rs:317`, `collector/src/collector.rs:342`, `collector/src/collector.rs:414` | justified | Invariant `next_event ≥ 1`. It is set to 1 at `collector.rs:143` and `:349`. At `:284` and `:300` it only goes through `max(self.next_event, …)`, which never lowers it. |
| `collector/src/collector.rs:423` | justified | A u64 counter, +1 per liaison line without its own number (`hello`, `gap`, `goodbye`, `response`, unknown, malformed). The rate is at most the socket's line rate: each line is ≥ 1 byte and reads are ≤ 64 KiB per turn. 2^64 is unreachable. Horizon: duration audit. |
| `collector/src/collector.rs:439` | justified | A u64 counter, +1 per message the writer refused, at most one per line received. Horizon: duration audit. |
| `collector/src/collector.rs:457`, `collector/src/collector.rs:505` | justified | A u64 counter, +1 per hole or I/O loss. That is at most one per line received, per connection event (one per `RETRY` = 250 ms, `collector.rs:64`) or per new file. Horizon: duration audit. |
| `collector/src/files.rs:142` | justified | `payload.len() ≤ isize::MAX < 2^63`, so adding `RECORD_HEADER_LEN` (64) cannot overflow a u64. |
| `collector/src/files.rs:143`, `collector/src/files.rs:148` | justified | `bytes` counts the bytes actually appended to the current file (reset at `files.rs:207`), so it is at most the file's size. A file's size is an `off_t` (i64), so `bytes < 2^63`. `len < 2^63 + 64` (`files.rs:142`). The sum stays below 2^64 whatever `--max-file-bytes` is (unvalidated, `cyclops-collector.rs:55`). |
| `collector/src/files.rs:149` | justified | A u64 counter, +1 per record appended to one file. The rate is at most the liaison's line rate. Horizon: duration audit. |
| `collector/src/files.rs:203`, `collector/src/files.rs:204` | justified | A u64 counter, +1 per new file. Each one costs a `create_new` and two fsyncs (`record/src/writer.rs:106-113`), so 2^64 is unreachable. Horizon: duration audit. A separate problem: the name's 6-digit width breaks the name order at 10^6 files (see summary). |
| `collector/src/files.rs:223` | to fix | `last` is the largest run parsed from any `session-<digits>-<digits>.cyrec` name in the directory (`files.rs:219-220`). `parse_name` accepts any u64 (`files.rs:41-46`). A file named `session-18446744073709551615-000001.cyrec` makes `last + 1` panic in debug. In release it wraps to run 0, and the new files sort before the existing ones. Nothing checks for this. |

#### collector — R7 results dropped (1)

| where | class | case |
|---|---|---|
| `collector/src/collector.rs:171` | justified | `beat` returns a copy of the `Heartbeat` it sent, not a status (`messages/src/heartbeat.rs:49-62`). A failed send is counted by the sender (`heartbeat.rs:59-60`). The README ("The heartbeat") says a lost beat is not an error: the supervisor judges the silence. The `lost()` count is never read by the collector (minor). |

#### collector — R7 panics in a fn returning Result (0)

None.

#### collector — R7 print and eprint (11)

| where | class | case |
|---|---|---|
| `collector/src/collector.rs:201`, `collector/src/collector.rs:215`, `collector/src/collector.rs:405`, `collector/src/collector.rs:456`, `collector/src/collector.rs:461`, `collector/src/collector.rs:500`, `collector/src/collector.rs:537` | to fix | These run inside the main loop. The supervisor's planned start (`supervisor/README.md:70`) runs every process through `/usr/lib/cyclops/run` (`image/br2-external/board/zero2w-ost/overlay/usr/lib/cyclops/run`), whose stderr is a FIFO read by BusyBox `logger`. If the logger dies, the next write gets EPIPE (Rust ignores SIGPIPE) and `eprintln!` panics, which stops the recording. A full FIFO blocks the loop instead. `:456` writes the hole's whole body, including a refused line of up to 1 MiB. |
| `collector/src/collector.rs:134`, `collector/src/bin/cyclops-collector.rs:79`, `collector/src/bin/cyclops-collector.rs:81`, `collector/src/bin/cyclops-collector.rs:89` | to fix | At start or exit, so the same panic only turns exit status 2 or 1 into 101. No case defends it. |

#### collector — R7 other panicking calls (to read) (0)

None.

#### collector — R9 unsafe, dyn, fn and raw pointers (0)

None.

#### collector — JPL sockets, files, shared memory, spawns (4)

| where | class | case |
|---|---|---|
| `collector/src/collector.rs:14`, `collector/src/collector.rs:90`, `collector/src/collector.rs:199` | justified | Message channel: the liaison's Unix socket, carrying the `cyclops-messages` protocol (`7_Docs/contrat-socket-liaison.md`). The collector only sends its `hello` and `subscribe` (`collector.rs:368-396`). |
| `collector/src/files.rs:217` | justified | Private to the process (`cyclops-collector`). It lists the session directory only to choose its own next run number. Only the collector writes there: the contract makes it the single recorder (`7_Docs/contrat-enregistrement.md` § 1, rule 2), it writes with `create_new` and never rewrites (`files.rs:14-15`). The record files it writes through `cyclops_record::Writer` are classified under record's JPL. |

#### collector — R10 pedantic and nursery (21)

| where | class | case |
|---|---|---|
| `missing_errors_doc` (6) | to fix (mechanical) | Add an `# Errors` paragraph; the errors are already described in prose. |
| `must_use_candidate` (6) | to fix (mechanical) | Add `#[must_use]`. |
| `use_self` (4) | to fix (mechanical) | `cargo clippy --fix`. |
| `missing_const_for_fn` (2) | to fix (mechanical) | Add `const`. |
| `needless_pass_by_value` (1) | to fix (mechanical) | `body: &Value`; the callers pass `&json!(…)`. |
| `struct_field_names` (1) | justified | `collector_seq` is the number of the record source `collector` (`SOURCE_COLLECTOR`, `collector.rs:37`), paired with `liaison_seq` (`collector.rs:114`). The word names the source, not the struct, so it is not the redundant prefix the lint targets. |
| `too_long_first_doc_paragraph` (1) | to fix (mechanical) | Split the doc comment of `SOURCE_LIAISON` after its first sentence. |

#### collector — summary

| rule | bounded | justified | to fix (mechanical) | to fix |
|---|---|---|---|---|
| R2 loops (4) | 3 | 1 | | |
| R3 growth (8) | 8 | | | |
| R7 indexing (2) | | 2 | | |
| R7 arithmetic (19) | | 18 | | 1 |
| R7 results dropped (1) | | 1 | | |
| R7 print (11) | | | | 11 |
| JPL (4) | | 4 | | |
| R10 lints (7 lints, 21 sites) | | 1 lint (1 site) | 6 lints (20 sites) | |

The findings that matter most:

1. **`eprintln!` in the main loop is a panic path once the collector runs under the supervisor.** That start is planned, not done yet (the README says it is not in the image). Its stderr will be a FIFO to `logger` (`usr/lib/cyclops/run`). A dead logger means EPIPE, which panics the collector at its next hole or connection message. A full FIFO blocks the loop, which stops the heartbeat. There are 7 such sites in the loop, and `collector.rs:456` echoes up to 1 MiB per hole.
2. **The next run's number can overflow (`files.rs:223`).** `last + 1` comes from a name found in the directory. A u64::MAX run panics in debug and wraps to run 0 in release, which silently breaks "sorted by name = written order" (`files.rs:11-12`).
3. **The name widths are not enforced.** Files are named `{run:08}` and `{file:06}` (`files.rs:34`), but nothing stops `file` passing 999 999 or `run` passing 99 999 999. Past that, a name sorts before its predecessors, and `Reader::open` merges by that order. `--max-file-bytes` is not validated (`cyclops-collector.rs:55`): 0 is accepted and means one file per record, which makes 10^6 files reachable.
4. **Nothing caps the disk.** Each file is capped, but the session, the directory and free space are not: nothing deletes files (the contract, line 6) and nothing checks free space. On ENOSPC, the first error opens a new file and the second is `Fatal` (`collector.rs:486`). Under a supervisor that means a crash-restart loop, because `Sink::open` fails the same way.

#### record — R2 loops (to read) (12)

| where | class | case |
|---|---|---|
| `record/src/crc.rs:23`, `record/src/crc.rs:26`, `record/src/crc.rs:34`, `record/src/crc.rs:36` | bounded | Constants 256 and 8, in a `const fn` evaluated at compile time (`crc.rs:18`). They do not run at run time. |
| `record/src/crc.rs:51` | bounded | `data.len() / 8` chunks. In the writer, `data` is the payload (≤ `MAX_PAYLOAD`, checked at `writer.rs:139-142` before the CRC at `writer.rs:167`). In the reader, it is the body (≤ `MAX_PAYLOAD + MAX_EXT`, `format.rs:167`), or a header of 12 or 60 bytes. |
| `record/src/crc.rs:63` | bounded | `rest` from `as_chunks::<8>` has fewer than 8 bytes. |
| `record/src/reader.rs:215` | bounded | Bounded by the caller's `paths` slice. `open` is not called by any production process today. |
| `record/src/reader.rs:222` | bounded | `sources ≤ MAX_SOURCES` (16): `scan` refuses a 17th at `reader.rs:355`. |
| `record/src/reader.rs:296` | bounded | `cursors.len() ≤ paths.len() × MAX_SOURCES`. Cursors are only pushed in `open` (`reader.rs:235`). |
| `record/src/reader.rs:333` | bounded | Each turn breaks or advances `pos` by `64 + body_len ≥ 64` (`reader.rs:368`). `pos ≤ len` holds (`reader.rs:337`, `:358`), so there are at most `(len − 16) / 64` turns. `len` is fixed at `reader.rs:219`. |
| `record/src/reader.rs:390` | bounded | Each turn returns or advances `pos` by at least 64 (`reader.rs:394`), so there are at most `(end − pos) / 64` turns. `end` is fixed by `open` (`reader.rs:230`). |
| `record/src/writer.rs:200` | bounded | A fixed array `[Option<Last>; MAX_SOURCES]` (`writer.rs:36`). |

#### record — R2 lints (0)

None.

#### record — R3 growth calls (to read) (4)

| where | class | case |
|---|---|---|
| `record/src/reader.rs:221` | bounded | Filled only in `open`, one entry per path (`with_capacity(paths.len())`, `reader.rs:213`). It never grows after that. |
| `record/src/reader.rs:235` | bounded | Filled only in `open`, at most `paths.len() × MAX_SOURCES` (`reader.rs:355`). It never grows after that. |
| `record/src/reader.rs:365` | bounded | Local to `scan`, at most `MAX_SOURCES`: refused at `reader.rs:355` before any push (`with_capacity(MAX_SOURCES)`, `reader.rs:331`). |
| `record/src/reader.rs:413` | bounded | Persistent: one body per cursor. `n = body_len ≤ MAX_PAYLOAD + MAX_EXT` = 64 MiB + 64 KiB, enforced by `Header::decode` (`format.rs:167`, constants `format.rs:51`, `:53`). Every `h` reaching `load` comes from `decode` at `reader.rs:395`. Covered by `memory.rs:33` (`reading_a_large_file_does_not_grow_memory_with_it`). The cap is per cursor, not overall (see summary). |

#### record — R4 functions over 60 lines (0)

None.

#### record — R6 statics (1)

| where | class | case |
|---|---|---|
| `record/src/crc.rs:18` | justified | An immutable 8 KiB table (8 × 256 u32) computed at compile time by a `const fn` (`crc.rs:20`). It is module-private, has no interior mutability, and has one address (a `const` would be inlined at each use). Verified against the bit-by-bit definition at every length and alignment (`crc.rs:106`) and against RFC 3720 vectors (`crc.rs:97`). |

#### record — R7 unwrap, expect, panic, unreachable, todo, unimplemented (0)

None.

#### record — R7 indexing and slicing (45)

| where | class | case |
|---|---|---|
| `record/src/crc.rs:30`, `record/src/crc.rs:37`, `record/src/crc.rs:38` | justified | These run in a `const fn` evaluated for a `static` (`crc.rs:18`), so an out-of-range index would fail the build, not panic. The indices are bounded anyway: `i < 256` (`crc.rs:23`, `:34`), `1 ≤ s < 8` (`crc.rs:35-36`), `prev & 0xff < 256`. |
| `record/src/crc.rs:54`, `record/src/crc.rs:55`, `record/src/crc.rs:56`, `record/src/crc.rs:57`, `record/src/crc.rs:58`, `record/src/crc.rs:59`, `record/src/crc.rs:60`, `record/src/crc.rs:61`, `record/src/crc.rs:64` | justified | The first index is a constant 0..7 into `[_; 8]`. The second is `& 0xff`, or `>> 24` of a u32, so it is below 256 = the inner array's length (`crc.rs:18`). |
| `record/src/format.rs:93` | justified | `n = b.len().min(MAGIC.len())` (`format.rs:92`), so `n ≤ b.len()` and `n ≤ 8`. |
| `record/src/format.rs:99`, `record/src/format.rs:102`, `record/src/format.rs:103` | justified | `b.len() ≥ 16`: `format.rs:96` returns `Torn` below `FILE_HEADER_LEN`. The highest index used is 15. |
| `record/src/format.rs:152` | justified | `h: &[u8; 64]` (`format.rs:151`). `u32_at` is called only with 60, 0, 4, 56 (`format.rs:163`, `:166`, `:180`), so the highest index is 63. |
| `record/src/format.rs:155` | justified | `u64_at` is called only with 8 and 16 (`format.rs:176-177`), so the highest index is 23 < 64. |
| `record/src/format.rs:160` | justified | `name_at` is called only with 24 and 40 (`format.rs:170`), so the highest index is 55 < 64. |
| `record/src/name.rs:36` | justified | `b.len() ≤ NAME_MAX` = 16 = `bytes.len()`, checked at `name.rs:29`. |
| `record/src/name.rs:44`, `record/src/name.rs:45` | justified | `len` is the position of a 0 in `field` or `NAME_MAX` (`name.rs:42`), so `len ≤ 16 = field.len()` (`&[u8; NAME_MAX]`). |
| `record/src/name.rs:58` | justified | Same bound: `len ≤ NAME_MAX` (`name.rs:56`) and `bytes: [u8; NAME_MAX]` (`name.rs:19`). |
| `record/src/reader.rs:262` | justified | `delivered` is only set to an `i` returned by `first()` (`reader.rs:275`, `:285`). `first()` returns an `enumerate` index of `cursors` (`reader.rs:296-308`), and `cursors` never shrinks after `open`. |
| `record/src/reader.rs:265` | justified | `i` comes from `first()` (`reader.rs:264`), an `enumerate` index of `self.cursors` (`reader.rs:296`). |
| `record/src/reader.rs:281` | justified | `load` returned `Ok`, so `body.len() = body_len = ext_len + payload_len ≥ ext_len` (`reader.rs:411-414`). `ext_len ≤ MAX_EXT` fits a usize (`format.rs:167`). |
| `record/src/reader.rs:321`, `record/src/reader.rs:322` | justified | `n = len.min(FILE_HEADER_LEN)`, so `n ≤ 16 = head.len()` (`reader.rs:319-320`). |
| `record/src/reader.rs:353`, `record/src/reader.rs:354`, `record/src/reader.rs:364` | justified | `i` comes from `last.iter().position(…)` at `reader.rs:351`, and `last` is not modified between `:351` and `:364`. |
| `record/src/writer.rs:144`, `record/src/writer.rs:177` | justified | `slot` comes from `self.slot()`, which returns only an `enumerate` index of `self.sources` (`writer.rs:200-207`), so it is below `MAX_SOURCES`. |

#### record — R7 arithmetic that can overflow or divide by zero (17)

| where | class | case |
|---|---|---|
| `record/src/crc.rs:28`, `record/src/crc.rs:31`, `record/src/crc.rs:37`, `record/src/crc.rs:39`, `record/src/crc.rs:41` | justified | A `const fn` evaluated at compile time (`crc.rs:18`): an overflow is a build error. The counters are bounded by `< 256` and `< 8`, and `s ≥ 1` (`crc.rs:35`) for `s - 1`. |
| `record/src/format.rs:134` | justified | The sum of two `u32` widened to `u64` is at most 2^33. The types prevent overflow. |
| `record/src/format.rs:152`, `record/src/format.rs:155`, `record/src/format.rs:160` | justified | `i` is a constant ≤ 60 at every call site (`format.rs:163`, `:166`, `:170`, `:176-177`, `:180`), so `i + 3`, `i + 8` and `i + 16` are at most 64. |
| `record/src/reader.rs:337` | justified | Invariant `pos ≤ len`. It starts at 16 (`reader.rs:332`), with `len ≥ 16` because `FileHead::Ok` requires 16 bytes (`format.rs:96`, `reader.rs:320-323`). Each advance stays within `len` (`reader.rs:337`, `:358`). Covered at every byte by `damage.rs:68` and `damage.rs:100`. |
| `record/src/reader.rs:358` | justified | `len - pos ≥ 64` is checked at `reader.rs:337` just before. |
| `record/src/reader.rs:368` | justified | `64 + body_len ≤ len − pos` is checked at `reader.rs:358`, so `pos ≤ len` after the advance. |
| `record/src/reader.rs:394`, `record/src/reader.rs:404`, `record/src/reader.rs:422` | justified | `pos < end` (`reader.rs:390`). `end` is `scan`'s `pos ≤ len`, a file size, so it is below 2^63 (`off_t`). Each step adds 64 or `body_len ≤ MAX_PAYLOAD + MAX_EXT < 2^27` (`format.rs:167`), so `pos` stays below 2^63 + 2^28 even if the file changes under the reader. |

#### record — R7 results dropped (1)

| where | class | case |
|---|---|---|
| `record/src/reader.rs:224` | justified | The error is propagated by `?`. The dropped `Ok` value is the new position, which is `FILE_HEADER_LEN` by `SeekFrom::Start`'s definition and is recorded as `pos: FILE_HEADER_LEN` at `reader.rs:229`. |

#### record — R7 panics in a fn returning Result (0)

None.

#### record — R7 print and eprint (0)

None.

#### record — R7 other panicking calls (to read) (15)

| where | class | case |
|---|---|---|
| `record/src/format.rs:68`, `record/src/format.rs:69`, `record/src/format.rs:70`, `record/src/format.rs:72` | justified | Constant ranges of `h: [u8; 16]` (`format.rs:67`). Each length equals the fixed size of its source: `MAGIC` 8 bytes, `u16::to_le_bytes` 2, `u32::to_le_bytes` 4. Run by every `Writer::create` and by `format.rs` tests. |
| `record/src/format.rs:139`, `record/src/format.rs:140`, `record/src/format.rs:141`, `record/src/format.rs:142`, `record/src/format.rs:143`, `record/src/format.rs:144`, `record/src/format.rs:145`, `record/src/format.rs:147` | justified | Constant ranges of `h: [u8; 64]` (`format.rs:138`). The lengths are 4, 4, 8, 8, 16, 16, 4, 4, equal to the fixed sizes of `u32` and `u64` `to_le_bytes` and of `Name::field() -> &[u8; NAME_MAX]` (`name.rs:50`). Run at every append. |
| `record/src/format.rs:155` | justified | `b: [u8; 8]` and `h[i..i + 8]` have the same length, with `i ∈ {8, 16}` (`format.rs:176-177`). |
| `record/src/format.rs:160` | justified | `b: [u8; NAME_MAX]` and `h[i..i + NAME_MAX]` have the same length, with `i ∈ {24, 40}` (`format.rs:170`). |
| `record/src/name.rs:36` | justified | `bytes[..b.len()]` and `b` have the same length; `b.len() ≤ 16` is checked at `name.rs:29`. |

#### record — R9 unsafe, dyn, fn and raw pointers (0)

None.

#### record — JPL sockets, files, shared memory, spawns (6)

| where | class | case |
|---|---|---|
| `record/src/writer.rs:28`, `record/src/writer.rs:106`, `record/src/reader.rs:30`, `record/src/reader.rs:218`, `record/src/reader.rs:223` | justified | These are data shared between processes, with one writer and offline readers. The writer is `cyclops-collector`, the contract's single recorder (`7_Docs/contrat-enregistrement.md` § 0, "Qui il lie", and § 1, rule 2). The readers are the characterisation pass, the proof and the benches (§ 0). None of them exists in production today: the contract's status line says the pass does not exist, and in the workspace only test binaries (`collector/tests`, `record/tests`) call `Reader::open`. The file is a one-way log, not a coordination channel: `create_new`, append-only, never rewritten (`writer.rs:8-11`, `:106`), CRC-framed. A reader of a live file stops at `End::Torn` (`reader.rs:39-41`) or `ReadError::Changed` (`reader.rs:123-129`). No reader answers the writer. § 1, rule 1 forbids using a recorded value live ("ne se lit jamais en direct … ni dans un fichier de `/run`"). |
| `record/src/writer.rs:113` | justified | Private to the process (the writing process, `cyclops-collector`). It opens the file's parent directory only to `fsync` it, so that the new name is durable. Nothing is read from it. |

#### record — R10 pedantic and nursery (51)

| where | class | case |
|---|---|---|
| `use_self` (28) | to fix (mechanical) | `cargo clippy --fix`. |
| `cast_possible_truncation` (12) | justified | Three cases, none of which can truncate. `crc.rs:24` casts `i < 256` to u32 (`crc.rs:23`). The format, reader `:319`, `:340` and `:392` sites cast the constants `FILE_HEADER_LEN` = 16 and `RECORD_HEADER_LEN` = 64 (`format.rs:44`, `:46`) to usize. `reader.rs:411` casts `body_len ≤ MAX_PAYLOAD + MAX_EXT` = 67 174 400 < 2^32 (`format.rs:167`), which fits even a 32-bit usize. |
| `missing_errors_doc` (5) | to fix (mechanical) | Add an `# Errors` paragraph; the error enums are already documented. |
| `must_use_candidate` (3) | to fix (mechanical) | Add `#[must_use]`. |
| `cast_possible_wrap` (2) | justified | `body_len() as i64` with `body_len ≤ MAX_PAYLOAD + MAX_EXT < 2^27` (`format.rs:167`). Every `Header` reaching these lines comes from `Header::decode` (`reader.rs:346`, `:395`). |
| `missing_const_for_fn` (1) | to fix (mechanical) | Add `const` to `field()`. |

#### record — summary

| rule | bounded | justified | to fix (mechanical) | to fix |
|---|---|---|---|---|
| R2 loops (12) | 12 | | | |
| R3 growth (4) | 4 | | | |
| R6 statics (1) | | 1 | | |
| R7 indexing (45) | | 45 | | |
| R7 arithmetic (17) | | 17 | | |
| R7 results dropped (1) | | 1 | | |
| R7 other panicking calls (15) | | 15 | | |
| JPL (6) | | 6 | | |
| R10 lints (6 lints, 51 sites) | | 2 lints (14 sites) | 4 lints (37 sites) | |

The findings that matter most:

1. **The reader's indexing and arithmetic are all proven by the format's bounds.** The bounds are `format.rs:96` (file header ≥ 16 bytes), `format.rs:167` (`payload_len ≤ MAX_PAYLOAD`, `ext_len ≤ MAX_EXT`) and `reader.rs:337` and `:358` (`pos ≤ len`). `damage.rs:68` and `damage.rs:100` cover them at every cut and at every altered byte. No panic path was found in `record`.
2. **The reader's memory is capped per cursor, not overall.** Each cursor keeps a body up to 64 MiB + 64 KiB (`reader.rs:413`), and there can be up to `files × 16` cursors. A session of many files with large payloads, opened at once, can exceed the RAM of the Pi Zero 2 W. Today the payloads are liaison lines (≤ 1 MiB) and the reader is not in the product.
3. **Nothing in production reads the record files today.** The JPL "shared data" is between the collector and future offline passes. The protections that make it safe (single writer, append-only, `Torn`/`Changed`) are in place and tested.
4. **`writer.rs` holds to "no allocation per record".** It uses a fixed source table (`writer.rs:36`) and builds the header on the stack (`format.rs:138`).

#### Transposition notes

- **R3:** the tool lists `append` calls, which are file writes, as growth. The rule is about heap allocation after initialisation, and `Writer::append` allocates nothing. The real unbounded growth is on disk (the session directory: no cap, no deletion, no free-space check), and no lint sees it.
- **R7 indexing and arithmetic in `const fn`** (`crc.rs` table generation) are evaluated at compile time, so a violation fails the build. Constant ranges into fixed-size arrays (`copy_from_slice` in `format.rs` encode and decode) are the same kind of case. Flagging them is noise. A transposition that excludes const contexts, and indexing a `[T; N]` by a constant below `N`, would leave only the cases that need reading.
- **R7 print:** the deviation that matters is that `print!`/`eprint!` panic on EPIPE, which matters when stderr is a pipe to `logger`, not printing itself. A non-panicking `writeln!(io::stderr(), …)` that ignores the error is enough to satisfy it.
- **JPL:** by the letter, the record files are data shared between processes. The rule's concern is tasks coordinating through mutable shared state, and that does not apply to a single-writer, append-only log read offline. The measurable property would be "no product process reads a record file live", which the contract states (§ 1, rule 1) and which holds today.

### messages

#### messages — R2 loops (to read) (3)

| where | class | case |
|---|---|---|
| `messages/src/framing.rs:58` | bounded | A `for` over the `bytes` argument, so the read buffer bounds it: 4096 bytes in the liaison (`liaison/src/server.rs:198`, `decoder.push(&buf[..n])` at `:206`) and `READ_BUFFER` in the collector (`collector/src/collector.rs:152`, `:238`). |
| `messages/src/framing.rs:91` | to fix | `read_message` repeats for as long as the peer keeps sending lines of an unknown `type` (`:101` `continue`), so the peer decides when it stops. Each `read_until` (`:93`) also grows `line` with no limit, because `MAX_LINE` is not applied here. Its only callers are test code (`collector/tests/common/mod.rs:203`, `:210`). It is still public production code in the crate: bound it or remove it. |
| `messages/src/outbox.rs:147` | bounded | Every turn either returns, or writes `n > 0` bytes (`Ok(0)` is an error at `:149`), or pops the front (`:154`). So the turns are bounded by `bytes` ≤ the hard limit (checked at `outbox.rs:135`, 256 KiB by default at `:36`, the liaison uses that default at `liaison/src/config.rs:95`). The `Interrupted` retry at `:159` does not happen on the non-blocking `UnixStream` the liaison passes (`server.rs:145`, `:182`): a non-blocking send never blocks, so no signal can interrupt it. |

#### messages — R3 growth calls (to read) (9)

| where | class | case |
|---|---|---|
| `messages/src/events.rs:60` | bounded | Persistent (`EventLog::kept`). It is a ring capped at `capacity`: the oldest event is popped when `len == capacity` (`events.rs:57-58`), and `capacity ≥ 1` (`:42`). The liaison sets it to the constant `events_kept: 256` (`liaison/src/config.rs:93`, `engine.rs:323`). Nothing in the crate sets an upper limit on `capacity`; only the caller's constant does. |
| `messages/src/framing.rs:63`, `messages/src/framing.rs:73` | bounded | Local to one call (`lines`). There is at most one `Line` per byte of `bytes`, so the caller's read buffer bounds it (4096 at `liaison/src/server.rs:198`, `READ_BUFFER` at `collector/src/collector.rs:152`). A `Whole` holds at most `limit` bytes (`:70`), and a `TooLong` holds 64 bytes (`:72`). |
| `messages/src/framing.rs:77` | bounded | Persistent (`LineDecoder::buffer`, one per connection). It is capped at `limit` by the check `len == limit` just before the push (`framing.rs:70`), which takes the buffer and skips the rest of the line. The cap is `MAX_LINE` = 1 MiB (`framing.rs:19`), used by both callers (`liaison/src/server.rs:109`, `collector/src/collector.rs:208`). |
| `messages/src/message.rs:90` | bounded | Local: one byte is added to a freshly encoded line. |
| `messages/src/outbox.rs:117`, `messages/src/outbox.rs:122`, `messages/src/outbox.rs:128`, `messages/src/outbox.rs:140` | bounded | Persistent (`Outbox::queue`, one per client). **The cap is enforced at `outbox.rs:135`**: `bytes + line.len() > limit` drops the line, with soft = 64 KiB for states and events and hard = 256 KiB for essential messages (`outbox.rs:35-36`; the liaison uses the default at `liaison/src/config.rs:95`). An `Overflow` closes the client (`liaison/src/server.rs:140`, `:228`). Three caveats. (1) Replacing a state in place (`:112`) skips that check, but it adds no item, and at most one not-started state exists (`:105-110`). So `bytes` can exceed the limit by at most one state line's growth. (2) The item count is bounded only by bytes. An empty line would add items for 0 bytes. Every production line comes from `to_line` and so holds at least its `\n` (`message.rs:90`; `server.rs:120`, `:140`, `:154`, `:162`, `:228`, `:271`). The crate itself does not reject an empty line. (3) `soft ≤ hard` is not checked (`Limits` has public fields). |

#### messages — R7 unwrap, expect, panic, unreachable, todo, unimplemented (1)

| where | class | case |
|---|---|---|
| `messages/src/message.rs:89` | justified | `serde_json::to_vec` cannot fail here. It writes into a `Vec`, which has no I/O errors. Its serialisation errors cannot occur either: (a) no map has non-string keys, since the only maps are `Value`'s `Map<String, _>`; (b) every variant of the internally tagged `Message` (`#[serde(tag = "type")]`, `message.rs:38-48`) holds a struct, never a primitive; (c) `Version` serialises through `into = "String"`, which cannot fail (`version.rs:39`, `:84-88`); (d) no `f64` field, and a `Value` cannot hold NaN. `serde_json` is built without `arbitrary_precision` (`messages/Cargo.toml:27`). Every variant is shown by `every_message_goes_through_a_line_and_back` (`message.rs:276`). |

#### messages — R7 indexing and slicing (1)

| where | class | case |
|---|---|---|
| `messages/src/outbox.rs:148` | justified | `written ≤ front.line.len()` always holds. `written` is 0 for a new front (`:94`, `:155`), grows by `n` ≤ the remaining slice (the `Write` contract, `n <= buf.len()`, which the liaison's `UnixStream` honours, `server.rs:145`, `:182`), and returns to 0 when it reaches the length (`:153-155`). `push_state` never replaces the front once it is started (`skip(started)`, `:104`, `:108`). This is covered by `a_line_partly_written_is_never_replaced` (`outbox.rs:262`). The guarantee rests on the writer's contract: a `Write` that reported `n > buf.len()` would cause a panic. |

#### messages — R7 arithmetic that can overflow or divide by zero (12)

| where | class | case |
|---|---|---|
| `messages/src/events.rs:56` | justified | A `u64` incremented once per event the liaison publishes. Events come at most once per loop turn, so 2^64 is out of reach; horizon: duration audit. |
| `messages/src/events.rs:66` | justified | `next ≥ 1`: it starts at 1 (`events.rs:43`) and is only ever incremented (`:56`). |
| `messages/src/events.rs:72` | to fix | `n` is the client's `since`, taken from the wire with no check (`message.rs:148`, passed straight through at `liaison/src/engine.rs:588-589`). With `since = u64::MAX`, `n + 1` panics in debug. In release it wraps to 0, and the client is sent a false `Gap { since: u64::MAX, … }` (`engine.rs:590-591`). Any socket client can trigger it. Use `n < first_kept.saturating_sub(1)` or a checked add. |
| `messages/src/heartbeat.rs:50` | justified | A `u64` incremented once per beat. The liaison beats at most once per heartbeat period (`liaison/src/engine.rs:573-577`); even at one beat per ns, 2^64 takes 584 years. Horizon: duration audit. |
| `messages/src/heartbeat.rs:60` | justified | `lost ≤ seq`: at most one per beat, and `seq` is justified above. Horizon: duration audit. |
| `messages/src/outbox.rs:112` | justified | Subtraction: the replaced item has not been started (`skip(started)`, `:108`), so its whole length is counted in `bytes` (`:139`, `:112`) and there is no underflow. Addition: both terms are lengths of live allocations, each ≤ `isize::MAX`, so their sum is below `usize::MAX`. |
| `messages/src/outbox.rs:114`, `messages/src/outbox.rs:136` | justified | `u64` counters incremented once per push. Pushes come at most once per state publication or event (`liaison/src/server.rs:154-165`), so 2^64 is out of reach; horizon: duration audit. |
| `messages/src/outbox.rs:135` | justified | `bytes` is the sum of the lengths of live lines and `line.len()` is the length of another live `Vec`. All are allocations in one address space, so their sum is at most `isize::MAX` plus `isize::MAX`, below `usize::MAX`. |
| `messages/src/outbox.rs:139` | justified | It runs only after `bytes + line.len() ≤ limit` (`outbox.rs:135`). |
| `messages/src/outbox.rs:151` | justified | `n` ≤ the remaining length of `front.line[written..]` (the `Write` contract), so `written + n ≤ front.line.len()`. Same argument as the R7 indexing row. |
| `messages/src/outbox.rs:152` | justified | `bytes` includes the unwritten part of the front (`:139`, `:112`), and `n` is at most that part. |

#### messages — R7 results dropped (3)

| where | class | case |
|---|---|---|
| `messages/src/events.rs:58` | justified | Evicting the oldest event is the purpose of the ring. The result is `Some` because `len == capacity ≥ 1` (`events.rs:57`, `:42`). |
| `messages/src/framing.rs:97` | justified | It drops the `\n`, which the check just before has confirmed is the last byte (`framing.rs:96`). |
| `messages/src/outbox.rs:154` | justified | The front exists (`while let Some(front)`, `:147`) and has been fully written (`:153`), so removing it is the goal. |

#### messages — JPL sockets, files, shared memory, spawns (3)

| where | class | case |
|---|---|---|
| `messages/src/heartbeat.rs:17`, `messages/src/heartbeat.rs:25`, `messages/src/heartbeat.rs:36` | justified | Message channel. An unbound, non-blocking `UnixDatagram` (`:36-37`) sends one `Message::Heartbeat` line per datagram (`:58-59`), in the `cyclops-messages` protocol. The senders are cyclops-liaison (`liaison/src/engine.rs:308`, `:574`) and cyclops-collector (`collector/src/collector.rs:129`). The reader is cyclops-supervisor, which binds the socket (`supervisor/src/supervisor.rs:132`) and parses each datagram (`:301-302`). The supervisor passes the path to each process (`--supervisor PATH`, `7_Docs/contrat-superviseur.md:62`). The path is only an address; no state is shared. The supervisor ignores datagrams of 1024 bytes or more (contract `:186`), and nothing in `HeartbeatSender` limits the length of `publisher`; the publishers pass constant names. |

#### messages — R10 pedantic and nursery (230)

| where | class | case |
|---|---|---|
| `use_self` (150) | to fix (mechanical) | `cargo clippy --fix` writes `Self` in place of the type name, with no change in behaviour. |
| `must_use_candidate` (21) | to fix (mechanical) | Each is a pure function or getter with no side effect, so adding `#[must_use]` needs no decision. |
| `too_long_first_doc_paragraph` (21) | to fix (mechanical) | A trivial edit: split the first sentence into a paragraph of its own. Doc only. |
| `missing_const_for_fn` (14) | to fix (mechanical) | Add `const`. The crate has only workspace callers, so this makes no outside API commitment. |
| `derive_partial_eq_without_eq` (7) | to fix (mechanical) | Add `Eq` to the derive. Every field is already `Eq`, `serde_json::Value` included. |
| `missing_errors_doc` (5) | to fix (mechanical) | The errors are already described in prose (`framing.rs:88-89`, `outbox.rs:144-145`). Move that text under a `# Errors` heading. |
| `doc_markdown` (3) | to fix (mechanical) | Add backticks. |
| `struct_excessive_bools` (3) | justified | Each `bool` is one independent bit of the board's `:GXAS#` packet, named field by field (`MountStatus`, CT § 5.3; `GnssFlags`, CT H7; `GestureReadback`, CT § 13.2). The structs are the wire form of the liaison's state (`7_Docs/contrat-socket-liaison.md`). Changing them to enums would change that form, which the protocol counts as a major version (`version.rs:11-14`). |
| `needless_continue` (2) | to fix (mechanical) | Remove the `continue` in the last match arm, which changes nothing. |
| `bool_to_int_with_if` (1) | to fix (mechanical) | Write `usize::from(self.written > 0)`. |
| `items_after_statements` (1) | to fix (mechanical) | Move `const KNOWN` to the top of `parse`. |
| `match_same_arms` (1) | justified | One arm per reason is the form of the single table (`reason.rs:7-13`). Two reasons share "—" on purpose, because E9 gives them no HAT text (`reason.rs:165-166`). Each text is pinned by `every_text_of_the_hat_and_of_the_panel_is_pinned_to_the_table` (`reason.rs:321`). |
| `missing_panics_doc` (1) | to fix (mechanical) | Write the case of the R7 row (`message.rs:89`) as the `# Panics` section: "never, because…". That is where the proof should live. |

#### messages — summary

| rule | bounded | justified | to fix (mechanical) | to fix |
|---|---|---|---|---|
| R2 loops (3) | 2 | 0 | 0 | 1 |
| R3 growth (9) | 9 | 0 | 0 | 0 |
| R7 expect (1) | — | 1 | 0 | 0 |
| R7 indexing (1) | — | 1 | 0 | 0 |
| R7 arithmetic (12) | — | 11 | 0 | 1 |
| R7 results dropped (3) | — | 3 | 0 | 0 |
| JPL (3) | — | 3 | 0 | 0 |
| R10 (13 lints, 230 occurrences) | — | 2 lints (4 occurrences) | 11 lints (226 occurrences) | 0 |

R1, R4, R5, R6, R8 and R9 list nothing for this crate.

Findings for the architect:

1. **Any socket client can trigger this: `events.rs:72`, `n + 1`.** `since` comes from the wire unchecked (`liaison/src/engine.rs:588-589`). `since = u64::MAX` panics in debug, and in release it sends the client a false `Gap`. This is the only real path to a panic or wrong output from peer input in this crate.
2. **The outbox is bounded at `outbox.rs:135`**: soft 64 KiB, hard 256 KiB, and an overflow closes the client (`liaison/src/server.rs:140`). Three gaps in that bound:
   - The item count is bounded only through bytes, so the crate itself would accept unlimited empty lines. Today every line comes from `to_line` and holds at least its `\n`.
   - Replacing a state in place (`:112`) skips the limit check, by at most one state line's growth.
   - `soft ≤ hard` is not validated.
3. **`read_message` (`framing.rs:90-106`) has no limit**: on line length (`read_until`, not `MAX_LINE`) or on loop turns (unknown types are skipped forever). Only test code calls it (`collector/tests/common/mod.rs`). Bound it or take it out of the production API.
4. **The heartbeat is a conforming message channel.** One `Message::Heartbeat` per datagram, non-blocking, beats lost and counted. Sent by the liaison and the collector, read by the supervisor (`supervisor/src/supervisor.rs:301`).
5. **The `expect` at `message.rs:89` cannot fire**, given the types (struct-only tagged variants, `Version` serialised as a `String`, `Value` maps keyed by `String`), and every variant is tested (`message.rs:276`). The case should be written in its `# Panics` doc.

#### Transposition notes

- The R3 tool lists `push` and `push_back`, and misses growth through `read_until` (`framing.rs:93`). Here that unlisted growth is the only unbounded one.
- `too_long_first_doc_paragraph`, `doc_markdown`, `use_self`, `missing_const_for_fn` and `must_use_candidate` match no Power of Ten rule. Together they are 209 of the 230 R10 occurrences and inflate the measure without any safety content.
- `arithmetic_side_effects` flags additions whose bound is structural (lengths of live allocations, `outbox.rs:135`, `:112`) the same way it flags additions that depend on peer input (`events.rs:72`). Telling the two apart needs a data-flow read.
- Some proofs rest on contracts that no code checks: the `Write` rule `n <= buf.len()` (`outbox.rs:148`, `:151`) and the rule "lines are never empty" (`outbox.rs:135`, the item count). Power of Ten would want each of these as an assertion, which ties into R5.

### shc: the hand controller's own C++

Rule 7 here is a reading of the whole own code (no tool beyond glibc's attributes).

#### shc — R2 loops (for, while, do) (26)

| where | class | case |
|---|---|---|
| `shc_cyclops_teenastro/shim/Print.h:24` | bounded | Runs `len` times over the caller's buffer. U8g2 overrides `write(buf, len)` itself (`U8x8lib.h:328`), and the hand controller prints nothing through `Print` (`Print.h:7-8`). |
| `shc_cyclops_teenastro/shim/arduino.cpp:62` | bounded | `nanosleep(&ts, &ts)` writes the remaining time back into `ts`, so each EINTR turn sleeps less. The total is at most `ms`. No signal handler is installed anyway (no `signal`/`sigaction` in `src/` or `shim/`). |
| `shc_cyclops_teenastro/src/hat.cpp:17`, `shc_cyclops_teenastro/src/main.cpp:100` | bounded | `k < 7` over the arrays of 7: `hat.h:63`, `hat.h:66`, `main.cpp:99`. |
| `shc_cyclops_teenastro/src/main.cpp:102`, `shc_cyclops_teenastro/src/hat_linux.cpp:132` | bounded | Over `hat::lines()`: DC, RST and the 5 `SHC_PINS` that are not `NONE`, so 7 entries (`hat.cpp:16-21`). `table` is built once (`hat_linux.cpp:131`). |
| `shc_cyclops_teenastro/src/hat_linux.cpp:43` | bounded | Over `m_lines`, one entry per GPIO passed to `request()` (`hat_linux.cpp:174`). The callers are `pinMode` (OneButton with `SHC_PINS`, `arduino.cpp:80-87`) and `writeLine` (DC, RST): at most 7. It runs only in the destructor, which no exit path reaches. |
| `shc_cyclops_teenastro/src/hat_linux.cpp:92` | bounded | `count -= n` with `n >= 1` on every turn (`hat_linux.cpp:94, 106`). `count` is one U8g2 run of at most 255 bytes (R3, `u8x8_hat.cpp:68`). |
| `shc_cyclops_teenastro/src/hat_sim.cpp:186` | bounded | `count` of the same run (see above). |
| `shc_cyclops_teenastro/src/hat_sim.cpp:260` | bounded | `attempt < 100`, with a 100 ms sleep each (`hat_sim.cpp:273`). |
| `shc_cyclops_teenastro/src/hat_sim.cpp:283` | justified | The simulated HAT's control server is meant to run forever. Each turn blocks in `accept4`. However, an `accept4` error `continue`s with no wait, so a persistent EMFILE spins a core (R7). Sim backend only. |
| `shc_cyclops_teenastro/src/hat_sim.cpp:296` | justified | One session loop per test connection, ending when the peer closes (`n <= 0`, `hat_sim.cpp:299-300`). Each turn is one blocking `recv`. |
| `shc_cyclops_teenastro/src/hat_sim.cpp:303` | bounded | Each turn erases `eol + 1 >= 1` characters from `buffer` (`hat_sim.cpp:306`). Bounded by its length, which is itself uncapped (R3 `hat_sim.cpp:301`). |
| `shc_cyclops_teenastro/src/hat_sim.cpp:416` | bounded | Over `m_shown`, a copy of `m_pending` (R3 `hat_sim.cpp:233`, which has no cap of its own). |
| `shc_cyclops_teenastro/src/hat_sim.cpp:420`, `shc_cyclops_teenastro/src/hat_sim.cpp:423` | bounded | Fixed limits: 64 and 128. |
| `shc_cyclops_teenastro/src/main.cpp:144`, `shc_cyclops_teenastro/src/main.cpp:158`, `shc_cyclops_teenastro/src/main.cpp:168` | bounded | Over `argc` (`g_argv` holds exactly `argc` entries, filled once at `main.cpp:158-159`). At 168, `value()` also advances `i` (`main.cpp:178`). |
| `shc_cyclops_teenastro/src/main.cpp:260` | justified | The program's main loop, meant to run forever (`TeenAstroSHC.ino:65-68`'s `loop()`). Each turn is one `HdCrtlr.update()`, whose frames each end at LX200Client's delay (`LX200Client.cpp:83-125`, `timeOutMs`, `SHC_TIMEOUT_MS` / `LX200_GXAS_TIMEOUT`). |
| `shc_cyclops_teenastro/src/relay_link.cpp:123` | to fix | `while (fill(0))` stops only when the socket has nothing pending. A relay that keeps sending holds `flush()` (and so the hand controller) indefinitely. There is no count or deadline. |
| `shc_cyclops_teenastro/src/relay_link.cpp:138` | bounded | `done < len`, and blocking `send` returns `n > 0` or `-1`. On `-1` it either returns or retries EINTR, which needs a handler, and none is installed. A turn can block while the send buffer is full, but frames go one at a time, each followed by its reply wait (`LX200Client.cpp:71-125`). |
| `shc_cyclops_teenastro/src/screen_text.cpp:71`, `shc_cyclops_teenastro/src/screen_text.cpp:78` | bounded | Run to the string's NUL. The strings are U8g2's draw arguments (NUL-terminated by U8g2's API). |
| `shc_cyclops_teenastro/src/screen_text.cpp:84` | bounded | `more <= 3` (`screen_text.cpp:80`). A NUL fails the continuation test at 85, so the walk never passes the end. |
| `shc_cyclops_teenastro/src/serial_link.cpp:208` | bounded | `done < len`. A turn either writes `n >= 1`, or on EAGAIN waits `WRITE_WAIT_MS` (1 s, `serial_link.cpp:25`) and gives up (`lost`, 222) unless POLLOUT, which on a tty means room for at least one byte. EINTR needs a handler (none). |

#### shc — R3 allocation and growth calls (new, malloc, push_back…) (13)

| where | class | case |
|---|---|---|
| `shc_cyclops_teenastro/shim/u8x8_hat.cpp:68` | bounded | Persistent (`g_transfer`, `u8x8_hat.cpp:31`) but cleared at every START (63), SET_DC (`flushTransfer`, 59, 39) and END (72). It holds one same-DC run of a U8g2 transfer. `arg_int` is `uint8_t`, so at most 255 bytes per SEND. The SH1106 draw tile sends one page of 16 tiles × 8 = 128 bytes (`u8x8_d_ssd1306_128x64_noname.c:310-324`). |
| `shc_cyclops_teenastro/src/hat.cpp:19` | bounded | Local to `lines()`, at most 2 + 7 entries. |
| `shc_cyclops_teenastro/src/hat_linux.cpp:220`, `shc_cyclops_teenastro/src/hat_sim.cpp:450` | bounded | One backend per process, made once at `main.cpp:221` / `main.cpp:223` and held by `g_backend`. |
| `shc_cyclops_teenastro/src/hat_sim.cpp:233` | to fix | `m_pending` is persistent and cleared only at `frameStart()` (`hat_sim.cpp:227`, from the wrapped `u8g2_ClearBuffer` / `FirstPage`, `screen_text.cpp:156-166`). Nothing shows that every draw falls inside such a frame, and there is no cap. Sim backend only. |
| `shc_cyclops_teenastro/src/hat_sim.cpp:301` | to fix | Session-local `buffer`, appended until a `\n` arrives. A client that sends no newline grows it without limit. Sim backend only. |
| `shc_cyclops_teenastro/src/main.cpp:145`, `shc_cyclops_teenastro/src/main.cpp:146` | bounded | Local to `restart()`: `argc + 1` pointers. |
| `shc_cyclops_teenastro/src/main.cpp:159` | bounded | `g_argv` is persistent but filled once at start with `argc` entries. |
| `shc_cyclops_teenastro/src/main.cpp:239`, `shc_cyclops_teenastro/src/main.cpp:241` | bounded | One line per process (the branch at `main.cpp:238`). It lives until exec or `_Exit`. |
| `shc_cyclops_teenastro/src/relay_link.cpp:114` | bounded | Persistent `m_rx`, but `fill` is reached only when everything has been consumed: `available()` returns buffered bytes first (155-156), and `flush()` clears before each `fill` (120-127). So the clear at 109-113 precedes every insert, and `m_rx` holds at most 512 bytes (`buf[512]`, 98). |
| `shc_cyclops_teenastro/src/serial_link.cpp:186` | bounded | Same structure: clear at 181-185, `available()` at 235-236, `buf[512]` at 172. At most 512 bytes. |

#### shc — R4 function bodies over 60 lines of code (2)

| where | class | case |
|---|---|---|
| `shc_cyclops_teenastro/src/main.cpp:154` | to fix | `main`, 97 lines: option parsing (168-228), line set-up, `setup()` and the restart all in one body. Parsing can be split from running. |
| `shc_cyclops_teenastro/src/serial_link.cpp:59` | to fix | `SerialLink::open`, 72 lines: open, configure (`cfmakeraw` + flags) and read-back are three steps that can be split. |

#### shc — R6 mutable data with static storage (27)

| where | class | case |
|---|---|---|
| `shc_cyclops_teenastro/shim/TeenAstroWifi_stub.cpp` `TeenAstroWifi::masterPassword`, `TeenAstroWifi::s_client` | justified | Static members declared by upstream's `TeenAstroWifi.h:132, :135`. The stub must define them (`TeenAstroWifi_stub.cpp:21-22`). `s_client` is set by `main.cpp:246`. |
| `shc_cyclops_teenastro/shim/arduino.cpp` `EEPROM`, `ESP`, `Serial` | justified | Globals of the Arduino/ESP8266 API that upstream's code names: `EEPROM.begin/length` (`SmartController.cpp:23-27`), `ESP.reset/restart` (`SmartController.cpp:378-396`), `Serial.end()` (`Settings_Mount.cpp:138`, and `Ser` = `Serial` at `SmartController.h:10`). |
| `shc_cyclops_teenastro/shim/arduino.cpp` `(anonymous namespace)::start()::s` | justified | `static const` (`arduino.cpp:41`), never written after its one dynamic initialisation. It is a function static to dodge the static-init order (upstream's globals call `millis()` in their initialisers, `arduino.cpp:36-38`). |
| `shc_cyclops_teenastro/shim/u8x8_hat.cpp` `(anonymous namespace)::g_transfer` | to fix | U8g2 on unix does carry a context: `U8X8_WITH_USER_PTR` is defined (`u8x8.h:201-205`), so the buffer can hang off `u8x8->user_ptr` instead of a global. |
| `shc_cyclops_teenastro/shim/u8x8_hat.cpp` `noI2c()::said` | to fix | A log-once flag with no case. The path is dead (`OLED_SH1106` is passed at `main.cpp:248`). |
| `shc_cyclops_teenastro/src/hat.cpp` `hat::(anonymous namespace)::g_backend` | justified | Reached from Arduino's free functions `pinMode` / `digitalRead` (`arduino.cpp:80-90`), which carry no object. Set once before `setup()` (`main.cpp:220-228`). |
| `shc_cyclops_teenastro/src/hat_linux.cpp` `LinuxHat::allowed(int, bool, bool)::table` | justified | `static const` (`hat_linux.cpp:131`), never written after its initialisation. |
| `shc_cyclops_teenastro/src/hat_linux.cpp` typeinfo and vtable for `LinuxHat`; `shc_cyclops_teenastro/src/hat_sim.cpp` typeinfo and vtable for `SimHat`, typeinfo ×2 and vtable ×2 for `std::thread::_State_impl<…>` | justified | Emitted by the compiler (`d`, `.data.rel.ro` under PIE: read-only after relocation). The program never writes them. |
| `shc_cyclops_teenastro/src/hat_sim.cpp` `hat::(anonymous namespace)::KEYS` | justified | `const std::map` (`hat_sim.cpp:66`), `b` only because its initialisation is dynamic. Never written. |
| `shc_cyclops_teenastro/src/main.cpp` `ta_MountStatus` | justified | Upstream names it: `extern TeenAstroMountStatus ta_MountStatus` (`TeenAstroMountStatus.h:634`), and the `.ino` defines it so (`TeenAstroSHC.ino:32-38`). |
| `shc_cyclops_teenastro/src/main.cpp` `HdCrtlr` | to fix | No upstream file outside the uncompiled `.ino` names it (grep over `upstream/**/*.cpp,*.h`). It could be a local of `main`, which never returns past 260. Keeping it global only mirrors the `.ino`, which is a choice. |
| `shc_cyclops_teenastro/src/main.cpp` `(anonymous namespace)::g_argv` | justified | Needed by `program::restart` (`main.cpp:143-147`), which `ESP.reset()` reaches with no context (Arduino API, `arduino.cpp:105-113`). Written once (`main.cpp:158-159`). |
| `shc_cyclops_teenastro/src/main.cpp` `(anonymous namespace)::g_link` | justified | Reached by `Serial.end()` (`arduino.cpp:99-103`), Arduino's API with no context. Written once (`main.cpp:239/241`). |
| `shc_cyclops_teenastro/src/main.cpp` `main::lx200` | to fix (mechanical) | `static` is not needed. Its users (`ta_MountStatus`, `TeenAstroWifi::s_client`, `HdCrtlr`) only run while `main` loops forever (260), and every exit path is `_Exit` or `execv`. A local of `main` would do. |
| `shc_cyclops_teenastro/src/main.cpp` `(anonymous namespace)::printConfig()::names` | to fix (mechanical) | `static const char *names[7]` (`main.cpp:99`): the pointers themselves are mutable. Make it `const char *const`. |
| `shc_cyclops_teenastro/src/relay_link.cpp` `RelayLink::write(…)::trace`, `shc_cyclops_teenastro/src/serial_link.cpp` `SerialLink::write(…)::trace` | justified | `static const bool` (`relay_link.cpp:132`, `serial_link.cpp:202`), read from the environment once, never written. |

#### shc — R7 results glibc marks warn_unused_result, ignored (0; by reading: the rows below)

These locations come from reading every line of `src/*.cpp` and `shim/*.cpp|h`. There is no `std::stoi`, `std::vector::at` or `throw` in the own code.

| where | class | case |
|---|---|---|
| `shc_cyclops_teenastro/src/main.cpp:112`, `shc_cyclops_teenastro/src/main.cpp:200` | to fix | `std::atoi` detects no error (`4031x` is taken as 4031), and an out-of-range value is undefined behaviour. The range test at 113 / 222 comes after the UB. Use `strtol` with an end check. |
| `shc_cyclops_teenastro/src/main.cpp:129`, `shc_cyclops_teenastro/src/hat_sim.cpp:155` | to fix | `atoi` of the inherited `CYCLOPS_SHC_RESTARTS` (the same UB). Also, `n + 1` on an `int` (`main.cpp:134`) overflows at `INT_MAX` restarts. That is about one restart every 7 s with a mute mount in serial mode (README), so the horizon belongs to the duration audit, but an `int` is narrower than `u64`. |
| `shc_cyclops_teenastro/src/main.cpp:142` | justified | A failed `setenv` costs only the restart count, which only labels the log (`main.cpp:135, 236`) and the sim's status (`hat_sim.cpp:155, 324`). |
| `shc_cyclops_teenastro/src/main.cpp:157` | justified | `setvbuf` with the constant `_IOLBF` and a NULL buffer, as the first statement of `main`, before any output. glibc fails only on an invalid mode. |
| every `std::printf` / `std::fprintf` / `std::fflush` (e.g. `shc_cyclops_teenastro/src/main.cpp:135`, `shc_cyclops_teenastro/src/relay_link.cpp:61`, `shc_cyclops_teenastro/src/serial_link.cpp:131`) | to fix | Ignoring the count is harmless. The danger is SIGPIPE. stdout and stderr are a FIFO or pipe to `logger` (`image/br2-external/board/zero2w-ost/overlay/usr/lib/cyclops/run`: `exec >"$dir/out"`; `zero2w-shc/overlay/usr/lib/cyclops-shc/shc-run`: `\| "$LOGGER"`), and no SIGPIPE disposition is set (no `signal`/`sigaction` in `src/` or `shim/`). If the logger goes away, the next log line kills the program. It is restarted, but `setup()` runs again and uncommitted EEPROM is lost. |
| `shc_cyclops_teenastro/src/relay_link.cpp:47`, `shc_cyclops_teenastro/src/relay_link.cpp:50` | to fix | Checked, but `getaddrinfo` and `connect` block with no timeout. 127.0.0.1 (the images' relay) refuses at once, but a `--relay HOST` that does not answer freezes the main loop (keys, screen) for the kernel's SYN retries (about 2 min), or for DNS on a name. |
| `shc_cyclops_teenastro/src/relay_link.cpp:67` | justified | `TCP_NODELAY` on the fresh `AF_INET` / `SOCK_STREAM` socket made at `relay_link.cpp:44-49`. It fails only on a bad descriptor or a non-TCP socket. |
| `shc_cyclops_teenastro/src/relay_link.cpp:52`, `shc_cyclops_teenastro/src/relay_link.cpp:81`, `shc_cyclops_teenastro/src/serial_link.cpp:123`, `shc_cyclops_teenastro/src/serial_link.cpp:140`, `shc_cyclops_teenastro/src/hat_sim.cpp:271`, `shc_cyclops_teenastro/src/hat_sim.cpp:311`, `shc_cyclops_teenastro/src/hat_linux.cpp:45`, `shc_cyclops_teenastro/src/hat_linux.cpp:47`, `shc_cyclops_teenastro/src/hat_linux.cpp:49` | justified | `close`: Linux frees the descriptor whatever it returns (not to be retried). No user-space data is pending, because the writes are synchronous (`relay_link.cpp:136-149`, `serial_link.cpp:208-230`). The `hat_linux` ones are in the destructor, which no exit path runs (`_Exit` / `execv`, `main.cpp:147-149`). |
| `shc_cyclops_teenastro/src/relay_link.cpp:140` | justified | Checked. Blocking `send`, but frames go one at a time, each followed by its reply wait (`LX200Client.cpp:71-125`), so the send buffer cannot fill. |
| `shc_cyclops_teenastro/src/serial_link.cpp:104`, `shc_cyclops_teenastro/src/serial_link.cpp:105` | justified | `cfset*speed` results are re-checked by the read-back at `serial_link.cpp:113-114`. A rate that was not taken refuses the line. |
| `shc_cyclops_teenastro/src/serial_link.cpp:126`, `shc_cyclops_teenastro/src/serial_link.cpp:197` | justified | `tcflush`: before every frame, `LX200Client::sendReceive` reads away what is available (`flushInput`, `LX200Client.cpp:67`, `:52-55`). |
| `shc_cyclops_teenastro/src/serial_link.cpp:196` | justified | `tcdrain` drains the previous frame before the next one is written. A lost device is caught by the next `write` (`serial_link.cpp:225`) or `poll` (166-171). EINTR needs a handler (none). |
| `shc_cyclops_teenastro/src/hat_linux.cpp:70`, `shc_cyclops_teenastro/src/hat_linux.cpp:71` | to fix | SPI set-up failure is only logged, and `spiOpen` returns true (74). Speed and word size are given again per transfer (98-99), but the SPI mode is not, so the screen is driven in whatever mode the device was left in. |
| `shc_cyclops_teenastro/src/hat_linux.cpp:186` | to fix | The GPIO `SET_VALUES` result is ignored, not even logged once (compare the SPI write at 100-104). If DC or RST is not driven, the SH1106 takes commands as data and the screen garbles silently. |
| `shc_cyclops_teenastro/src/hat_linux.cpp:100` | justified | Checked and logged once (`m_spiFailed`). The screen is output only; the line and the keys keep working. |
| `shc_cyclops_teenastro/src/hat_linux.cpp:123` | justified | A failed read reads as released (comment at `hat_linux.cpp:118`): no phantom press. |
| `shc_cyclops_teenastro/src/hat_linux.cpp:154` | justified | The `snprintf` literal `"cyclops-shc"` is 12 bytes with its NUL, within `GPIO_MAX_NAME_SIZE` (32, `gpio_v2.h:37` or the kernel's). No truncation. |
| `shc_cyclops_teenastro/shim/arduino.cpp:32` | justified | `clock_gettime(CLOCK_MONOTONIC)`: the clock always exists on Linux (EINVAL is only for an unknown clock), and `ts` is local (no EFAULT). |
| `shc_cyclops_teenastro/shim/arduino.cpp:72`, `shc_cyclops_teenastro/shim/u8x8_hat.cpp:47` | justified | `nanosleep` result: no signal handler is installed, so no EINTR shortens the sleep. |
| `shc_cyclops_teenastro/shim/arduino.cpp:131` | justified | A short `fread` is logged with its count (133), and the rest stays zero (`memset`, 120). A short file cannot come from `commit()`, which writes the whole size and renames atomically (147-149). |
| `shc_cyclops_teenastro/shim/arduino.cpp:132`, `shc_cyclops_teenastro/shim/arduino.cpp:148` | justified | `fclose`: 132 closes a read-only stream; 148 comes after `fflush` and `fsync`, both checked at 147. |
| `shc_cyclops_teenastro/shim/arduino.cpp:149` | to fix | `rename` is checked, but the directory is not fsynced. The commit is atomic but not durable: a power cut can bring the old EEPROM back. |
| `shc_cyclops_teenastro/shim/Arduino.h:81` | to fix | `dtostrf` uses an unbounded `sprintf` (Arduino's signature carries no size). Upstream's callers' buffers are not proven: `char mfs[8]` for any float magnitude (`u8g2_ext_catalog.cpp:200-202`). |
| `shc_cyclops_teenastro/shim/Print.h:31`, `shc_cyclops_teenastro/shim/Print.h:32`, `shc_cyclops_teenastro/shim/Print.h:33`, `shc_cyclops_teenastro/shim/Print.h:34` | justified | `snprintf` buffers of 16 and 24 hold `INT_MIN` (11 + 1) and `LONG_MIN` (20 + 1). No truncation. |
| `shc_cyclops_teenastro/shim/Print.h:35` | to fix (mechanical) | `print(double)` with an unbounded `digits` truncates silently at 47 characters. It is unused (`Print.h:7-8`), so drop it. |
| `shc_cyclops_teenastro/src/hat_sim.cpp:262`, `shc_cyclops_teenastro/src/hat_sim.cpp:264` | justified | A failed `socket` or `setsockopt` shows up at `bind` / `listen` (269), which is retried 100 × 100 ms (260, 273). |
| `shc_cyclops_teenastro/src/hat_sim.cpp:308` | justified | Blocking `send` with no handler: it sends everything or fails once the test is gone, and the session then ends at the next `recv` (298-300). |
| `shc_cyclops_teenastro/src/hat_sim.cpp:285` | to fix | An `accept4` error `continue`s at once. EMFILE is reachable because there is one detached thread and descriptor per session (288), uncapped, and it then spins a core. Sim only. |
| `shc_cyclops_teenastro/src/relay_link.cpp:171`, `shc_cyclops_teenastro/src/serial_link.cpp:251` | justified | Index `m_rx[m_rxPos++]`, checked at 169 / 249. |
| `shc_cyclops_teenastro/src/main.cpp:101`, `shc_cyclops_teenastro/src/hat.cpp:18` | justified | `k < 7` over arrays of 7 (`main.cpp:99`, `hat.h:63, 66`). |
| `shc_cyclops_teenastro/src/hat_linux.cpp:152`, `shc_cyclops_teenastro/src/hat_linux.cpp:160` | justified | The constant index 0 into `offsets[64]` and `attrs[10]` (`gpio_v2.h:40, 42`). |
| `shc_cyclops_teenastro/src/hat_sim.cpp:121` | justified | `column < 132` is checked at 120. `page` is 0..7 by `& 0x07` (99). |
| `shc_cyclops_teenastro/src/hat_sim.cpp:122` | justified | `++column` on an `int`: U8g2's driver sets the column before every data run (`u8x8_d_ssd1306_128x64_noname.c:305-306`), and a run is at most 255 bytes, so it never comes near overflow. |
| `shc_cyclops_teenastro/src/hat_sim.cpp:136` | justified | The only caller is 424, inside x < 128 and y < 64 (420, 423), so c is in [2, 129] and row/8 is at most 7. |
| `shc_cyclops_teenastro/src/hat_sim.cpp:425` | justified | x < 128 into the 128-byte `row` (422). |
| `shc_cyclops_teenastro/shim/EEPROM.h:49`, `shc_cyclops_teenastro/shim/EEPROM.h:53`, `shc_cyclops_teenastro/shim/EEPROM.h:60`, `shc_cyclops_teenastro/shim/EEPROM.h:66` | justified | `0 <= address < m_size` (or `+ sizeof(T) <= m_size`) is checked on the same line, and `m_size` is at most `CAPACITY` (`arduino.cpp:119`). |
| `shc_cyclops_teenastro/shim/EEPROM.h:70` | to fix | `operator[]` does not check its index. No caller exists (grep `EEPROM\[` over upstream finds none): remove it or check it. |
| `shc_cyclops_teenastro/shim/arduino.cpp:126` | justified | `m_data[CONTRAST_ADDRESS]` is guarded at 125. |
| `shc_cyclops_teenastro/shim/TeenAstroWifi_stub.cpp:48`, `shc_cyclops_teenastro/shim/TeenAstroWifi_stub.cpp:68` | justified | These write into the callers' buffers: `uint8_t ip[4]` (`Settings_Wifi.cpp:38`) and `char out[40]` (`:59`). |
| `shc_cyclops_teenastro/src/screen_text.cpp:85` | justified | The pointer walk stops at the NUL, because a NUL fails the continuation test. |
| `shc_cyclops_teenastro/shim/u8x8_hat.cpp:68` | justified | `bytes + arg_int`: U8g2's `U8X8_MSG_BYTE_SEND` contract is `arg_int` bytes at `arg_ptr`. |
| `shc_cyclops_teenastro/src/hat.cpp:33` | justified | `abort` with no backend: `hat::use` (`main.cpp:220-228`) runs before every caller. The callers are reached only from `HdCrtlr.setup()` / `update()` (248, 261), and the OneButtons and the display are created inside `setup()` (`TeenAstroPad.cpp:246`, `SmartController.cpp:48`). |
| `shc_cyclops_teenastro/src/main.cpp:149` | justified | `_Exit(75)` after a failed exec, as documented (`program.h:281-282`). `shc-run` and the supervisor start it again. |
| `shc_cyclops_teenastro/src/main.cpp:176`, `shc_cyclops_teenastro/src/main.cpp:205`, `shc_cyclops_teenastro/src/main.cpp:211`, `shc_cyclops_teenastro/src/main.cpp:218`, `shc_cyclops_teenastro/src/main.cpp:227` | justified | Usage errors at start, before any device or socket is opened. |
| uncaught exceptions: `shc_cyclops_teenastro/src/hat_sim.cpp:156`, `shc_cyclops_teenastro/src/hat_sim.cpp:288` (`std::thread` → `std::system_error`), and `std::bad_alloc` from any allocation (e.g. `std::to_string` on every connect attempt, `relay_link.cpp:47`) | to fix | No `try` in `main` and no `-fno-exceptions`, so any of these ends in `std::terminate` and SIGABRT. Decide: a catch that logs and restarts, or build without exceptions. |

#### shc — R8 #define; #if, #ifdef, #ifndef, #elif (26; 6)

| where | class | case |
|---|---|---|
| `shc_cyclops_teenastro/shim/Arduino.h:50`, `shc_cyclops_teenastro/shim/Arduino.h:51`, `shc_cyclops_teenastro/shim/Arduino.h:52`, `shc_cyclops_teenastro/shim/Arduino.h:53`, `shc_cyclops_teenastro/shim/Arduino.h:54` | to fix (mechanical) | `HIGH` … `INPUT_PULLUP` are used only as values. No upstream `#if` / `#ifdef` tests them (grep over `TeenAstroSHC` and `libraries`), so `constexpr int` works. |
| `shc_cyclops_teenastro/shim/Arduino.h:56` | justified | `PROGMEM` must expand to nothing in upstream's declarators (`const … PROGMEM = …`). No C++ construct does that. |
| `shc_cyclops_teenastro/shim/Arduino.h:57`, `shc_cyclops_teenastro/shim/Arduino.h:58`, `shc_cyclops_teenastro/shim/Arduino.h:59`, `shc_cyclops_teenastro/shim/Arduino.h:60`, `shc_cyclops_teenastro/shim/Arduino.h:61`, `shc_cyclops_teenastro/shim/Arduino.h:62`, `shc_cyclops_teenastro/shim/Arduino.h:63`, `shc_cyclops_teenastro/shim/Arduino.h:64`, `shc_cyclops_teenastro/shim/Arduino.h:65`, `shc_cyclops_teenastro/shim/Arduino.h:66`, `shc_cyclops_teenastro/shim/Arduino.h:67` | to fix (mechanical) | `PSTR`, `F` (identity), `pgm_read_*` (a dereference of `const void *`) and the `*_P` aliases are all expressible as inline functions. |
| `shc_cyclops_teenastro/shim/Arduino.h:117`, `shc_cyclops_teenastro/shim/Arduino.h:118`, `shc_cyclops_teenastro/shim/Arduino.h:120`, `shc_cyclops_teenastro/shim/Arduino.h:121` | justified | Upstream calls unqualified `min` / `max` with Arduino's macro semantics (`TeenAstroMountStatus.h:514`, `u8g2_ext_catalog.cpp:456`, `u8g2_ext_input.cpp:51`). `std::min` would refuse mixed argument types. The `#ifndef` avoids redefinition, and they come after the STL (`Arduino.h:32-41`). |
| `shc_cyclops_teenastro/src/gpio_v2.h:29`, `shc_cyclops_teenastro/src/gpio_v2.h:31`, `shc_cyclops_teenastro/src/gpio_v2.h:32`, `shc_cyclops_teenastro/src/gpio_v2.h:36`, `shc_cyclops_teenastro/src/gpio_v2.h:37`, `shc_cyclops_teenastro/src/gpio_v2.h:40`, `shc_cyclops_teenastro/src/gpio_v2.h:42`, `shc_cyclops_teenastro/src/gpio_v2.h:105`, `shc_cyclops_teenastro/src/gpio_v2.h:106`, `shc_cyclops_teenastro/src/gpio_v2.h:107` | justified | The kernel UAPI, copied verbatim for the images' toolchain, which has Linux 5.4 headers (`gpio_v2.h:5-16`, README "The toolchain's headers"). The layout is held by `static_assert` at 113-115, and nothing is compiled when the headers have v2. |
| `shc_cyclops_teenastro/src/main.cpp:58` | justified | The delay comes from the build, in two programs (`make` / `make serial`, Makefile). The `#error` refuses a build without it. |

#### shc — R9 function pointer declarators; reinterpret_cast, const_cast; virtual (1; 6; 19)

| where | class | case |
|---|---|---|
| `shc_cyclops_teenastro/src/screen_text.cpp:72` | justified (false positive) | Not a declarator: this is the call `appendUtf8(out, static_cast<unsigned char>(*s))`. The real function pointers are U8g2's callback API, which the lexer missed (`shim/u8g2_ext_hat.h:39`, `:42`). |
| `shc_cyclops_teenastro/src/hat_linux.cpp:96` | justified | spidev's ABI: `spi_ioc_transfer.tx_buf` is a `__u64` holding the user address (`<linux/spi/spidev.h>`). |
| `shc_cyclops_teenastro/src/hat_sim.cpp:269` | justified | `sockaddr_in *` to `sockaddr *` is the sockets API's own convention for `bind`. |
| `shc_cyclops_teenastro/src/main.cpp:145` | justified | `execv` takes `char *const argv[]`, and POSIX says it does not modify the strings. |
| `shc_cyclops_teenastro/src/relay_link.cpp:134`, `shc_cyclops_teenastro/src/serial_link.cpp:204`, `shc_cyclops_teenastro/src/screen_text.cpp:78` | justified | Between `uint8_t` / `char` / `unsigned char`, which alias by the standard. Used for printing (`%.*s`) and for reading UTF-8 bytes. |
| `shc_cyclops_teenastro/shim/Arduino.h:90`, `shc_cyclops_teenastro/shim/Arduino.h:91`, `shc_cyclops_teenastro/shim/Arduino.h:92` | to fix (mechanical) | `Stream`'s pure virtuals serve nothing. With `TEENASTRO_NATIVE_BUILD`, `LX200Client`'s `Stream&` constructor is compiled out (`LX200Client.h:20-23, 54-57`), and no compiled upstream file names `Stream`. `HardwareSerial` can derive from `Print` or nothing. |
| `shc_cyclops_teenastro/shim/Print.h:19`, `shc_cyclops_teenastro/shim/Print.h:20`, `shc_cyclops_teenastro/shim/Print.h:21` | justified | U8g2's classes derive from `Print` and override `write(uint8_t)` and `write(buf, size)` (`U8x8lib.h:319-328`, `U8g2lib.h:318-356`). |
| `shc_cyclops_teenastro/src/hat.h:85`, `shc_cyclops_teenastro/src/hat.h:86`, `shc_cyclops_teenastro/src/hat.h:90`, `shc_cyclops_teenastro/src/hat.h:91`, `shc_cyclops_teenastro/src/hat.h:92`, `shc_cyclops_teenastro/src/hat.h:93`, `shc_cyclops_teenastro/src/hat.h:96`, `shc_cyclops_teenastro/src/hat.h:97`, `shc_cyclops_teenastro/src/hat.h:101`, `shc_cyclops_teenastro/src/hat.h:106`, `shc_cyclops_teenastro/src/hat.h:112`, `shc_cyclops_teenastro/src/hat.h:119` | justified | Two backends chosen at run time in the shipped binary (`main.cpp:220-223`). The case: the suites test the product binary itself (`build/shc_cyclops_teenastro --hat sim`, Makefile `RUN_LIAISON`, README Tests), not a test build. |
| `shc_cyclops_teenastro/src/line.h:21` | justified | Two production lines chosen at run time (`main.cpp:238-241`): the relay in the `ost` image (`supervisor.json`, `--relay`) and the UART in the `shc` image (`shc-run`, `--serial`). Both are `IX200Transport`, upstream's own abstraction. |

#### shc — R10 warnings beyond the Makefile's -Wall -Wextra -Werror (28)

| where | class | case |
|---|---|---|
| `-Wold-style-cast`: `shc_cyclops_teenastro/shim/EEPROM.h:49`, `shc_cyclops_teenastro/shim/EEPROM.h:53`, `shc_cyclops_teenastro/shim/EEPROM.h:60`, `shc_cyclops_teenastro/shim/EEPROM.h:66`, `shc_cyclops_teenastro/shim/Print.h:28`, `shc_cyclops_teenastro/shim/Print.h:30`, `shc_cyclops_teenastro/shim/Print.h:36`, `shc_cyclops_teenastro/shim/arduino.cpp:33`, `shc_cyclops_teenastro/shim/arduino.cpp:49`, `shc_cyclops_teenastro/shim/arduino.cpp:54`, `shc_cyclops_teenastro/shim/arduino.cpp:60`, `shc_cyclops_teenastro/shim/arduino.cpp:61`, `shc_cyclops_teenastro/shim/arduino.cpp:70`, `shc_cyclops_teenastro/shim/arduino.cpp:71`, `shc_cyclops_teenastro/shim/arduino.cpp:125`, `shc_cyclops_teenastro/shim/arduino.cpp:128`, `shc_cyclops_teenastro/shim/u8x8_hat.cpp:45`, `shc_cyclops_teenastro/shim/u8x8_hat.cpp:46` | to fix (mechanical) | All are inside function bodies, none in an API that must look like Arduino's: each becomes a `static_cast`. The Arduino-shaped casts are the `pgm_read_*` macros (R8), which are not in this list. |
| `-Wuseless-cast`: `shc_cyclops_teenastro/src/main.cpp:89`, `shc_cyclops_teenastro/src/main.cpp:90`, `shc_cyclops_teenastro/src/main.cpp:235`, `shc_cyclops_teenastro/src/main.cpp:236` | to fix (mechanical) | `(int)SHC_TIMEOUT_MS` guards `%d` against a `-D` of another type. A `constexpr int` taken from the macro once does it. |
| `-Wuseless-cast`: `shc_cyclops_teenastro/shim/arduino.cpp:49` | justified | `uint64_t` to `unsigned long` is useless only on LP64. On ILP32 (Cyclops runs "whatever the architecture", CLAUDE.md Stack) it is the 32-bit wrap of Arduino's `micros()`. |
| `-Wmissing-declarations`: `shc_cyclops_teenastro/shim/u8x8_hat.cpp:52`, `shc_cyclops_teenastro/shim/u8x8_hat.cpp:79`, `shc_cyclops_teenastro/shim/u8x8_hat.cpp:112` | to fix (mechanical) | They are declared in `shim/u8g2_ext_hat.h:28-30`, which `u8x8_hat.cpp` does not include: include it. |
| `-Wsign-conversion`: `shc_cyclops_teenastro/src/hat_sim.cpp:425`, `shc_cyclops_teenastro/src/serial_link.cpp:101` | to fix (mechanical) | `row[x]` with `int x` in [0, 128): use `std::size_t`. `~(IXON \| IXOFF \| IXANY)`: cast to `tcflag_t`. |

#### shc — JPL: tasks communicate by messages, not shared data

| where | class | case |
|---|---|---|
| `shc_cyclops_teenastro/src/relay_link.cpp:35` (the TCP line to the liaison's relay, 127.0.0.1:4031) | justified | Message channel: LX200 frames on one connection to the liaison's relay (`7_Docs/contrat-socket-liaison.md` § 10). The liaison alone holds the board's wire. |
| `shc_cyclops_teenastro/src/serial_link.cpp:59` (the board's port, `/dev/ttyAMA0`) | justified | Message channel: LX200 frames on the line. It is not opened exclusively (`serial_link.h:14-16`). The `shc` image runs nothing else on the port (`S35shc` header), and the `ost` image runs the program on `--relay` (`supervisor.json`), with the liaison holding the UART. |
| `shc_cyclops_teenastro/src/hat_linux.cpp:138` (GPIO character device, `/dev/gpiochip0`) | justified | A kernel device interface. A requested line is held by this process alone (the kernel refuses it to any other requester, EBUSY), and only the lines of `hat::lines()` are requested (129-136). |
| `shc_cyclops_teenastro/src/hat_linux.cpp:57` (spidev, `/dev/spidev0.0`) | justified | spidev does not exclude other openers, but no other program of the tree opens it (grep: only `hat_linux.cpp` and the image checks). README: "The HAT belongs to the hand controller for now: the OPM mode, which will share it, is the OPM ticket's". The OPM ticket will make it shared data. |
| `shc_cyclops_teenastro/shim/arduino.cpp:117` (the EEPROM file, `--eeprom /var/lib/cyclops-shc/eeprom.bin`) | justified | Private to the process: read by `begin()` and replaced by `commit()` of the same program or its re-exec (same pid). No other process of either image reads it. The test rig writes it only before starting the program. |
| `shc_cyclops_teenastro/src/main.cpp:142` (`CYCLOPS_SHC_RESTARTS` across `execv`) | justified | Private to the process: passed to its own re-exec (same pid). |
| stdout/stderr to `logger` (FIFO or pipe, the image scripts) | justified | Message channel (log lines). Its SIGPIPE hazard is in R7. |
| `shc_cyclops_teenastro/src/hat_sim.cpp:149` (the `SimHat` threads: the program's main thread, the server and one detached thread per session) | to fix (sim only) | Real shared data between threads, under `m_mutex` (172-241, 323-410), plus a `condition_variable`. Only `--hat sim` uses it, and no image chooses it (`supervisor.json`, `shc-run`). It is still in the product binary. |

#### shc — summary

| rule | bounded | justified | to fix (mechanical) | to fix |
|---|---|---|---|---|
| R2 (26) | 22 | 3 | 0 | 1 |
| R3 (13) | 11 | 0 | 0 | 2 (sim) |
| R4 (2) | — | 0 | 0 | 2 |
| R6 (27) | — | 22 | 2 | 3 |
| R7 (by reading, 46 rows) | — | 31 | 1 | 14 |
| R8 (32) | — | 16 | 16 | 0 |
| R9 (26) | — | 23 | 3 | 0 |
| R10 (4 flags) | — | 1 (arduino.cpp:49) | 4 | 0 |
| JPL (8) | — | 7 | 0 | 1 (sim) |

Findings that matter most:

1. **SIGPIPE kills the hand controller when its logger goes away.** Both images give it a pipe or FIFO to `logger` as stdout and stderr, and no SIGPIPE disposition is set (`send` uses `MSG_NOSIGNAL`, but `printf` cannot). The next `shc: …` line terminates it: `setup()` runs again and uncommitted EEPROM is lost.
2. **The relay line can hang the whole program.** `RelayLink::flush()` loops while the peer has bytes pending (`relay_link.cpp:123`, no bound). `getaddrinfo` and `connect` have no timeout (`relay_link.cpp:47-50`): fine on 127.0.0.1, but any other `--relay HOST` can freeze keys and screen for about 2 min.
3. **The screen can fail silently.** The GPIO `SET_VALUES` for DC and RST is ignored (`hat_linux.cpp:186`), and an SPI set-up failure is logged but the screen is still driven in whatever mode the device was left in (`hat_linux.cpp:70-74`).
4. **Unbounded writes and parsing in the shims.** `dtostrf` is an unbounded `sprintf` into upstream's buffers (`Arduino.h:81`, e.g. `char mfs[8]`). `EEPROM::operator[]` is unchecked and unused (`EEPROM.h:70`). `atoi` with UB on overflow parses the port, the sim port and the restart counter (`main.cpp:112, 129, 200`), which is an `int`.
5. **Uncaught exceptions and the sim backend.** No exception handling: `bad_alloc` or `system_error` aborts. The sim backend (shipped in the product binary) has an unbounded session buffer, a per-frame text list with no cap, uncapped detached threads, and an `accept4` busy loop on error.

#### shc — Transposition notes

- **R3:** the lexer misses `std::map::operator[]` inserts (`hat_linux.cpp:174` `m_lines[gpio]`, `hat_sim.cpp` `m_keys[gpio]`, both capped by the pins actually used), `std::string +=` growth, and thread creation (`hat_sim.cpp:288`: one detached thread per connection, uncapped).
- **R9:** the function-pointer count flagged a call (`screen_text.cpp:72`) and missed the real ones (U8g2 callbacks, `u8g2_ext_hat.h:39, 42`). The "indirect calls in the call graph: 27" measure is the more faithful one. R1's "0 cycles" does not see through those indirect calls either.
- **R6:** `nm` counts compiler-emitted vtables and typeinfo (`d`, really `.data.rel.ro`) and `static const` locals with dynamic initialisation (`b`) as mutable. 13 of the 27 are such. Filtering `.data.rel.ro` and const-qualified objects would sharpen the measure.
- **R7 in C++:** `warn_unused_result` covers almost none of the calls that matter (`close`, `ioctl`, `tcflush`, `tcdrain`, `setsockopt`, `nanosleep`, `setenv`). A checker with an explicit list (e.g. clang-tidy `bugprone-unused-return-value` with `CheckedFunctions`) would mechanise this reading. Two hazards are specific to C++: termination by uncaught exception (not covered by -fno-exceptions) and SIGPIPE on stdio. They belong in the transposition, as panics do in Rust.

## The lints

The proposal for the next ticket, which puts the lints that can be held in error. Each list is
generated (counts at the map's commit). The scope matters: `[workspace.lints]` applies to every
target, the tests included, and `ci/check.sh` plays clippy on `--all-targets`; a lint held in
production only is put at the root of each production target (`#![cfg_attr(not(test), deny(…))]`),
which leaves out the unit tests (`cfg(test)`) and the integration tests (other crates). clippy's
allowances for tests (`allow-unwrap-in-tests` and its siblings) do not cover the integration tests'
helpers, which is why the last column of list 2 is not zero.

<!-- power-of-ten:lints -->

**1. In error now, nothing to correct** — at 0 in production, tools and tests: `[workspace.lints]` at `deny` holds under `ci/check.sh` as it is. Of the Power of Ten lints: `clippy::maybe_infinite_iter` (rule 2), `clippy::todo` (rule 7), `clippy::unimplemented` (rule 7), `clippy::get_unwrap` (rule 7), `clippy::unused_result_ok` (rule 7); of pedantic and nursery, 121: `clippy::as_ptr_cast_mut`, `clippy::borrow_as_ptr`, `clippy::cast_ptr_alignment`, `clippy::checked_conversions`, `clippy::clear_with_drain`, `clippy::cloned_instead_of_copied`, `clippy::coerce_container_to_any`, `clippy::collapsible_else_if`, `clippy::collection_is_never_read`, `clippy::comparison_chain`, `clippy::copy_iterator`, `clippy::debug_assert_with_mut_call`, `clippy::decimal_bitwise_operands`, `clippy::doc_broken_link`, `clippy::doc_comment_double_space_linebreaks`, `clippy::doc_link_with_quotes`, `clippy::elidable_lifetime_names`, `clippy::empty_enums`, `clippy::expl_impl_clone_on_copy`, `clippy::explicit_deref_methods`, `clippy::explicit_into_iter_loop`, `clippy::fallible_impl_from`, `clippy::filter_map_next`, `clippy::flat_map_option`, `clippy::fn_params_excessive_bools`, `clippy::future_not_send`, `clippy::ignored_unit_patterns`, `clippy::implicit_clone`, `clippy::implicit_hasher`, `clippy::inconsistent_struct_constructor`, `clippy::index_refutable_slice`, `clippy::inefficient_to_string`, `clippy::inline_always`, `clippy::into_iter_without_iter`, `clippy::invalid_upcast_comparisons`, `clippy::ip_constant`, `clippy::iter_filter_is_ok`, `clippy::iter_filter_is_some`, `clippy::iter_not_returning_iterator`, `clippy::iter_on_empty_collections`, `clippy::iter_on_single_items`, `clippy::iter_with_drain`, `clippy::iter_without_into_iter`, `clippy::large_digit_groups`, `clippy::large_futures`, `clippy::large_stack_frames`, `clippy::linkedlist`, `clippy::macro_use_imports`, `clippy::manual_assert`, `clippy::manual_assert_eq`, `clippy::manual_bit_width`, `clippy::manual_ilog2`, `clippy::manual_instant_elapsed`, `clippy::manual_is_power_of_two`, `clippy::manual_is_variant_and`, `clippy::manual_let_else`, `clippy::manual_string_new`, `clippy::match_bool`, `clippy::match_wild_err_arm`, `clippy::mismatching_type_param_order`, `clippy::missing_fields_in_debug`, `clippy::mut_mut`, `clippy::needless_bitwise_bool`, `clippy::needless_raw_string_hashes`, `clippy::needless_type_cast`, `clippy::no_effect_underscore_binding`, `clippy::no_mangle_with_rust_abi`, `clippy::non_send_fields_in_send_ty`, `clippy::non_std_lazy_statics`, `clippy::nonminimal_bool`, `clippy::option_as_ref_cloned`, `clippy::option_option`, `clippy::overly_complex_bool_expr`, `clippy::path_buf_push_overwrite`, `clippy::ptr_as_ptr`, `clippy::ptr_cast_constness`, `clippy::ptr_offset_by_literal`, `clippy::pub_underscore_fields`, `clippy::range_minus_one`, `clippy::range_plus_one`, `clippy::redundant_else`, `clippy::ref_as_ptr`, `clippy::ref_binding_to_reference`, `clippy::ref_option`, `clippy::ref_option_ref`, `clippy::same_functions_in_if_condition`, `clippy::same_length_and_capacity`, `clippy::search_is_some`, `clippy::self_only_used_in_recursion`, `clippy::set_contains_or_insert`, `clippy::should_panic_without_expect`, `clippy::single_char_pattern`, `clippy::single_option_map`, `clippy::str_split_at_newline`, `clippy::string_add_assign`, `clippy::string_lit_as_bytes`, `clippy::trailing_empty_array`, `clippy::trait_duplication_in_bounds`, `clippy::transmute_ptr_to_ptr`, `clippy::transmute_undefined_repr`, `clippy::trivial_regex`, `clippy::type_repetition_in_bounds`, `clippy::unicode_not_nfc`, `clippy::uninhabited_references`, `clippy::uninlined_format_args`, `clippy::unnecessary_box_returns`, `clippy::unnecessary_join`, `clippy::unnecessary_literal_bound`, `clippy::unnecessary_semicolon`, `clippy::unnecessary_trailing_comma`, `clippy::unsafe_derive_deserialize`, `clippy::unused_async`, `clippy::unused_async_trait_impl`, `clippy::unused_peekable`, `clippy::unused_rounding`, `clippy::used_underscore_binding`, `clippy::used_underscore_items`, `clippy::verbose_bit_mask`, `clippy::volatile_composites`, `clippy::with_capacity_zero`, `clippy::zero_sized_map_values`.

**2. In error now for production only** — at 0 in production, not in the tests or the tools: they hold where `cfg(test)` is off, at the root of each production target (`#![cfg_attr(not(test), deny(…))]`, which leaves the unit tests and the integration tests out), or in `[workspace.lints]` once the tests and tools are corrected or allowed:

| lint | rule or group | tools | tests | tests with clippy's allowances |
|---|---|---|---|---|
| `clippy::unwrap_used` | rule 7 | 0 | 2033 | 401 |
| `clippy::panic` | rule 7 | 3 | 180 | 75 |
| `clippy::panic_in_result_fn` | rule 7 | 0 | 3 | 3 |
| `clippy::assert_is_empty` | pedantic | 0 | 47 | 47 |
| `clippy::explicit_iter_loop` | pedantic | 0 | 9 | 9 |
| `clippy::match_wildcard_for_single_variants` | pedantic | 0 | 9 | 9 |
| `clippy::duration_suboptimal_units` | pedantic | 4 | 5 | 5 |
| `clippy::ignore_without_reason` | pedantic | 0 | 4 | 4 |
| `clippy::needless_collect` | nursery | 1 | 4 | 4 |
| `clippy::tuple_array_conversions` | nursery | 0 | 4 | 4 |
| `clippy::case_sensitive_file_extension_comparisons` | pedantic | 0 | 3 | 3 |
| `clippy::large_stack_arrays` | pedantic | 0 | 2 | 2 |
| `clippy::large_types_passed_by_value` | pedantic | 0 | 2 | 2 |
| `clippy::naive_bytecount` | pedantic | 0 | 2 | 2 |
| `clippy::significant_drop_in_scrutinee` | nursery | 0 | 2 | 2 |
| `clippy::stable_sort_primitive` | pedantic | 0 | 2 | 2 |
| `clippy::default_trait_access` | pedantic | 0 | 1 | 1 |
| `clippy::equatable_if_let` | nursery | 0 | 1 | 1 |
| `clippy::literal_string_with_formatting_args` | nursery | 0 | 1 | 1 |
| `clippy::unnecessary_struct_initialization` | nursery | 0 | 1 | 1 |
| `clippy::assigning_clones` | pedantic | 2 | 0 | 0 |

**3. After corrections** — they fire in production; the count is what the corrections must remove first (the survival path's, then the rest):

| lint | rule or group | threshold | production | survival path | tools | tests |
|---|---|---|---|---|---|---|
| `clippy::indexing_slicing` | rule 7 |  | 1109 | 130 | 101 | 1555 |
| `clippy::arithmetic_side_effects` | rule 7 |  | 646 | 160 | 195 | 296 |
| `clippy::too_many_lines` | rule 4 (pedantic) | 60 lines (`too-many-lines-threshold`) | 49 | 15 | 26 | 73 |
| `unused_results` | rule 7 |  | 49 | 17 | 24 | 300 |
| `clippy::let_underscore_must_use` | rule 7 |  | 30 | 18 | 138 | 85 |
| `clippy::print_stderr` | rule 7 |  | 27 | 22 | 60 | 18 |
| `clippy::expect_used` | rule 7 |  | 14 | 14 | 11 | 240 |
| `clippy::print_stdout` | rule 7 |  | 13 | 0 | 37 | 48 |
| `clippy::string_slice` | rule 7 |  | 8 | 2 | 16 | 39 |
| `clippy::unwrap_in_result` | rule 7 |  | 3 | 3 | 0 | 18 |
| `clippy::infinite_loop` | rule 2 |  | 2 | 0 | 0 | 0 |
| `clippy::unreachable` | rule 7 |  | 2 | 0 | 0 | 9 |
| `clippy::use_self` | nursery |  | 780 | 338 | 199 | 136 |
| `clippy::suboptimal_flops` | nursery |  | 298 | 0 | 43 | 388 |
| `clippy::must_use_candidate` | pedantic |  | 219 | 99 | 128 | 0 |
| `clippy::doc_markdown` | pedantic |  | 169 | 19 | 22 | 136 |
| `clippy::missing_const_for_fn` | nursery |  | 139 | 61 | 28 | 76 |
| `clippy::redundant_pub_crate` | nursery |  | 107 | 0 | 25 | 4 |
| `clippy::missing_errors_doc` | pedantic |  | 94 | 40 | 60 | 0 |
| `clippy::too_long_first_doc_paragraph` | nursery |  | 93 | 50 | 25 | 0 |
| `clippy::cast_precision_loss` | pedantic |  | 70 | 2 | 37 | 238 |
| `clippy::cast_possible_truncation` | pedantic |  | 65 | 18 | 16 | 115 |
| `clippy::many_single_char_names` | pedantic |  | 41 | 0 | 4 | 42 |
| `clippy::derive_partial_eq_without_eq` | nursery |  | 25 | 9 | 10 | 0 |
| `clippy::cast_sign_loss` | pedantic |  | 20 | 0 | 7 | 34 |
| `clippy::float_cmp` | pedantic |  | 15 | 0 | 1 | 18 |
| `clippy::needless_pass_by_value` | pedantic |  | 15 | 12 | 6 | 3 |
| `clippy::manual_midpoint` | pedantic |  | 11 | 0 | 4 | 9 |
| `clippy::option_if_let_else` | nursery |  | 11 | 1 | 13 | 4 |
| `clippy::similar_names` | pedantic |  | 9 | 0 | 3 | 5 |
| `clippy::needless_continue` | pedantic |  | 8 | 8 | 2 | 0 |
| `clippy::cast_possible_wrap` | pedantic |  | 7 | 3 | 4 | 17 |
| `clippy::single_match_else` | pedantic |  | 7 | 5 | 4 | 3 |
| `clippy::struct_excessive_bools` | pedantic |  | 7 | 5 | 0 | 0 |
| `clippy::imprecise_flops` | nursery |  | 5 | 0 | 1 | 7 |
| `clippy::match_same_arms` | pedantic |  | 5 | 3 | 0 | 0 |
| `clippy::or_fun_call` | nursery |  | 5 | 1 | 8 | 0 |
| `clippy::redundant_closure_for_method_calls` | pedantic |  | 5 | 0 | 9 | 9 |
| `clippy::suspicious_operation_groupings` | nursery |  | 5 | 0 | 1 | 5 |
| `clippy::unreadable_literal` | pedantic |  | 5 | 0 | 0 | 47 |
| `clippy::trivially_copy_pass_by_ref` | pedantic |  | 4 | 0 | 0 | 0 |
| `clippy::unnecessary_wraps` | pedantic |  | 4 | 3 | 1 | 0 |
| `clippy::unused_self` | pedantic |  | 4 | 0 | 0 | 1 |
| `clippy::while_float` | nursery |  | 4 | 0 | 0 | 4 |
| `clippy::wildcard_imports` | pedantic |  | 4 | 0 | 0 | 0 |
| `clippy::needless_for_each` | pedantic |  | 3 | 0 | 0 | 0 |
| `clippy::needless_pass_by_ref_mut` | nursery |  | 3 | 1 | 0 | 0 |
| `clippy::semicolon_if_nothing_returned` | pedantic |  | 3 | 0 | 1 | 4 |
| `clippy::bool_to_int_with_if` | pedantic |  | 2 | 1 | 0 | 3 |
| `clippy::cast_lossless` | pedantic |  | 2 | 0 | 0 | 47 |
| `clippy::format_push_string` | pedantic |  | 2 | 0 | 15 | 5 |
| `clippy::items_after_statements` | pedantic |  | 2 | 1 | 0 | 8 |
| `clippy::missing_panics_doc` | pedantic |  | 2 | 2 | 3 | 0 |
| `clippy::redundant_clone` | nursery |  | 2 | 1 | 2 | 15 |
| `clippy::struct_field_names` | pedantic |  | 2 | 2 | 0 | 1 |
| `clippy::branches_sharing_code` | nursery |  | 1 | 0 | 2 | 0 |
| `clippy::doc_link_code` | nursery |  | 1 | 0 | 0 | 0 |
| `clippy::enum_glob_use` | pedantic |  | 1 | 1 | 0 | 0 |
| `clippy::format_collect` | pedantic |  | 1 | 1 | 1 | 5 |
| `clippy::if_not_else` | pedantic |  | 1 | 1 | 1 | 1 |
| `clippy::map_unwrap_or` | pedantic |  | 1 | 0 | 2 | 2 |
| `clippy::read_zero_byte_vec` | nursery |  | 1 | 1 | 0 | 0 |
| `clippy::return_self_not_must_use` | pedantic |  | 1 | 0 | 0 | 0 |
| `clippy::significant_drop_tightening` | nursery |  | 1 | 0 | 6 | 3 |
| `clippy::unchecked_time_subtraction` | pedantic |  | 1 | 0 | 1 | 64 |
| `clippy::unnecessary_debug_formatting` | pedantic |  | 1 | 0 | 2 | 3 |
| `clippy::unnested_or_patterns` | pedantic |  | 1 | 0 | 0 | 2 |
| `clippy::useless_let_if_seq` | nursery |  | 1 | 0 | 1 | 0 |

<!-- /power-of-ten:lints -->
