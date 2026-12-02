# Mutation map — liaison, messages, lx200, solve

**Date** : 2026-10-18
**Dernière révision** : 2026-11-14
**Statut** : actif — the blind spots of the suite on four crates; liaison at the commit
`d188574f` (#252, run 2295), lx200 at the commit `4ee21637` (#167, run 2057), messages at the
commit `927ed962` (#183, run 2106), solve at the commit `15abc737` (#321, run 2510; its first
pass, run 2338 at `ec280fca`, classed by #307); each survivor is a decision (remove, test,
accept), taken for lx200 by #167, for messages by #183, for the liaison's timeouts by #213, for
its survivors outside the binary, the real line and the time by #252, for those three by the
ticket 3/3, for solve's by #321
**Référencé par** : `CLAUDE.md` (§ Commands), `4_Firmware/ci/mutants.sh`, `.gitea/workflows/mutants.yml`

Mutation testing changes one thing at a time in the code — a function's body replaced by a constant,
an operator swapped, a condition negated, a match arm deleted — and plays the tests against each
change. A mutant the tests catch is a line they watch. A mutant that survives is, in the words of
the workshop's `DOCTRINE.md` § 4, a useless line **or** a blind spot of the suite, and it has to be
decided which, every time. **This file is that decision for every survivor, not a score.**

- [What was played](#what-was-played)
- [The totals](#the-totals)
- [Stability: two runs of the same commit](#stability-two-runs-of-the-same-commit)
- [How to read a row](#how-to-read-a-row)
- [The blind spots, grouped](#the-blind-spots-grouped)
- [Every survivor](#every-survivor)

## What was played

| | |
|---|---|
| commit | **liaison: `d188574f07a96209927d42403d7e9d59ad5d28bc` (#252)** — `main` at `c9227f9` (#213 merged) plus #252's tests, its two removals and its comments, plus a trial workflow since removed; `4_Firmware/liaison` is byte for byte the delivered head's (tree `f34e40c5`). Its pass of run 2199, at `4fb7dc17` (#213), is history: its missed are in `run-2199/`, what closed them in [liaison](#liaison); so is run 2290, at `4f5c19d4`, the same tests before their last two commits (the headers' DATE lines, the reset tests alone in their binary): the same survivors but two, [Stability](#stability-two-runs-of-the-same-commit). Its pass of run 2036, at `b6268f51e6abbd001e64a7fe988378dba92d4bdf` (#158: `main` at `c858134` plus #158's three CI files; `4_Firmware/{liaison,messages,lx200,fake-mount}`, `Cargo.toml` and `Cargo.lock` byte for byte those of `c858134`), is history: [liaison](#liaison). **lx200: `4ee21637ff5e993ab96b951eeec86706455279e2` (#167)** — its tests of the survivors and the removal of the two accessors, plus a trial workflow since removed; `4_Firmware/lx200` is byte for byte the delivered head's. **messages: `927ed962f1c7bdff658d3ecbbab19dcc64310213` (#183)** — its tests of the survivors (the review's `WriteZero` test included) and the removal of `write_message` and `Outbox::is_empty`, plus a trial workflow since removed; `4_Firmware/messages` is byte for byte the delivered head's (tree `2ca52daf`). Its pass of run 2036, at `b6268f51`, is history: [messages](#messages); so is run 2079, at `9ae26f73`, before the review's test (the same outcome: 99, 86 caught, 13 unviable). **solve: `15abc737f278a749912add551bf7edf108da3495` (#321, run 2510)** — `main` at `62da8a2` plus #321's tests and the solve README, plus its trial workflow since removed; `4_Firmware/solve` is byte for byte the delivered head's (tree `1605b590`, printed by each shard), `4_Firmware/corpus` the tree `de7b399a` of `main` since `cbf78cc`. Its pass of run 2338, at `ec280fca` (#289's trial branch, its solve tree `90c3b776`), is history: its lists are in `run-2338/`, what closed its survivors in [solve](#solve); so is run 2500, at `02c6c9d1`, an earlier tree of #321's tests (the same survivors) |
| tool | cargo-mutants **27.1.0** (release of 2026-06-02, MIT), the binary `cargo-mutants-x86_64-unknown-linux-gnu.tar.gz`, SHA-256 `dfe6dc37…6206411e` (`ci/mutants.sh`) |
| compiler | rustc 1.99.0 (`rust-toolchain.toml`), debug information off (`CARGO_PROFILE_{DEV,TEST}_DEBUG=0`) |
| where | the forge's runner, image `catthehacker/ubuntu:act-latest` (that of `CI / test`), 12 processors, 23 GB; four mutants at a time (`--jobs 4`) |
| command | `bash 4_Firmware/ci/mutants.sh messages`, then `liaison`, then `lx200`, one job each (run 2036; the script as it is at that commit — since, only its comments changed); for lx200 again, `bash 4_Firmware/ci/mutants.sh lx200` (run 2057, #167, the script unchanged); for messages again, `bash 4_Firmware/ci/mutants.sh messages` (runs 2101 and 2106, #183, the script unchanged; [Stability](#stability-two-runs-of-the-same-commit)); for the liaison again, `bash 4_Firmware/ci/mutants.sh liaison -- --shard k/8`, k from 0 to 7, eight jobs one after the other on the same runner (run 2199, #213, the script unchanged; run 2170, the same at an earlier tree of #213's tests, gave the same survivors but one, [Stability](#stability-two-runs-of-the-same-commit)); and again so (run 2295, #252, the script unchanged; run 2290 at an earlier tree of #252's tests); for solve, `bash 4_Firmware/ci/mutants.sh solve -- --shard k/8`, k from 0 to 7, eight jobs one after the other on the same runner (run 2338, the script of #289 at `ec280fca`: `--package cyclops-solve`, the tests of `cyclops-corpus,cyclops-solve` as each shard printed, no exclusion — what #307's script plays for `solve`, [solve](#solve)); and again so, #307's script, unchanged since (runs 2500 and 2510, #321) |
| baseline | green for each crate (the tool plays the suite unmutated first): messages 6 s build + 0 s test, liaison 7 s + 8 s, lx200 6 s + 11 s (run 2036); lx200 7 s + 12 s (run 2057); messages 25 s + 1 s (run 2106); liaison 7 to 17 s + 3 to 8 s, one baseline per shard (run 2199); liaison 7 to 15 s + 5 to 11 s (run 2295); solve 5 to 13 s + 19 to 43 s, one baseline per shard (run 2338); solve 5 s + 19 s in each shard (run 2510) |
| timeouts | set by the tool from the baseline: 20 s (messages, runs 2036, 2101 and 2106), 45 s (liaison), 56 s (lx200, run 2036), 62 s (lx200, run 2057), 20 to 44 s (liaison, run 2199: one per shard, from its baseline); 30 to 60 s (liaison, run 2295); 98 to 216 s (solve, run 2338, one per shard); 96 to 99 s (solve, run 2510) |
| duration | 3 min (messages, 194 s), 28 min (liaison, 1 678 s), 19 min (lx200, 1 132 s): **50 min** (run 2036); lx200 in run 2057: 15 min (875 s); messages in run 2106: 7 min (399 s); liaison in run 2199: 34 min (2 028 s, the eight shards' sum, a baseline each); liaison in run 2295: 34 min (2 033 s, the same sum); solve in run 2338: 39 min (2 333 s, the eight shards' sum, a baseline each; 41 min, 2 473 s, with each job's start), on 2026-10-19 from 14:50 to 16:44 UTC, the runner's queue included; solve in run 2510: 22 min (1 319 s, the eight shards' sum as the tool counts it; 68 min, 4 075 s, with each job's install and build), on 2026-10-21 from 16:51 to 18:00 UTC |

**The tests a mutant meets** are those of the suite (`cargo test --workspace`, the fake mount
included) that can see it: a test sees a crate only if it links it. At the commits of the passes
cited here, only the liaison linked the messages, nothing linked the liaison or lx200, and only
corpus linked solve. So a mutant of the messages met the tests of the messages **and** of the
liaison, a mutant of solve those of solve **and** of corpus, a mutant of the liaison or of lx200
those of its crate (`--test-package`, `ci/mutants.sh`). Since #307 the script reads those members
from cargo at each call (`cargo tree --invert`, normal, build and dev edges) and prints them
(`== the tests of: …`): a pass of the messages played today meets the collector's tests too
(#280 links it). The tests outside the suite — the hand controller's in `CI / shc`, which run the
liaison's binary (the job was `CI / indi-driver` until #364, which removed the INDI driver and its
tests with it) — are not played: a mutant
they would catch is still a blind spot **of the suite**, and the rows say so where it applies.

**Nothing excluded, nothing left unplayed.** No file, function or mutant of the four crates is
excluded by configuration (there is no `mutants.toml`, and `ci/mutants.sh` excludes nothing of
them); the whole scope ran, in one job per crate or in shards one after the other (the liaison's,
solve's), none near the runner's limit. The tool does not mutate `#[cfg(test)]` code. The one exclusion of the
script is `capture`'s binary (`src/main.rs`, `src/camera.rs`: the feature `camera`, libcamera,
which the runner does not have; 31 mutants that would compile as the crate unmutated and count as
missed), not played here: capture has no pass yet. **What solve's tests do not play** is said in
[solve](#solve): the guide scope's two tests, ignored, and the real corpus, `CI / corpus`.

## The totals

As the tool gives them (`mutants.out/{caught,missed,timeout,unviable}.txt`; the lists of the missed
and the timeouts, in the tool's words and order, are beside this file, `run-2295/` for liaison
(its timeouts' list empty; the missed shard by shard, each in the tool's order), `run-2057/` for
lx200, `run-2106/` for messages (both its lists empty), copied from the job's log — a trial's
artifacts are not kept; `run-2510/` for solve, its missed and its two timeouts shard by shard, each
in the tool's order, copied from the eight jobs' logs; its caught and unviable have no list, their
counts are the run's). solve's first pass, run 2338 (`ec280fca`: 631 mutants, 521 caught, 79
missed, 2 timeouts, 29 unviable), is in `run-2338/` still (copied by the architect from its jobs'
logs, #307), and what closed its survivors in [solve](#solve). The liaison of run 2036 (`b6268f51`: 1 109 mutants, 772 caught, 219
missed, 42 timeouts, 76 unviable), the lx200 of run 2036 (`b6268f51`: 982 mutants, 821 caught, 122
missed, 4 timeouts, 35 unviable) and the messages of run 2036 (`b6268f51`: 102 mutants, 71 caught,
18 missed, 0 timeouts, 13 unviable) are in `run-2036/` still, and what closed each of their
survivors in [lx200](#lx200) and [messages](#messages), what closed the liaison's timeouts in
[liaison](#liaison); so is the liaison of run 2199 (`4fb7dc17`: 1 254 mutants, 936 caught, 222
missed, 0 timeouts, 96 unviable), in `run-2199/`, what closed its survivors in [liaison](#liaison).

| crate | run, commit | mutants | caught | missed | timeout | unviable |
|---|---|---|---|---|---|---|
| messages | 2106, `927ed962` | 99 | 86 | 0 | 0 | 13 |
| liaison | 2295, `d188574f` | 1 247 | 1 056 | 96 | 0 | 95 |
| lx200 | 2057, `4ee21637` | 978 | 942 | 2 | 0 | 34 |
| solve | 2510, `15abc737` | 631 | 593 | 7 | 2 | 29 |
| **all** | **four commits**: `927ed962`, `d188574f`, `4ee21637`, `15abc737` | **2 955** | **2 677** | **105** | **2** | **171** |

**The row « all » adds up passes played on different commits** — messages at `927ed962`, liaison
at `d188574f`, lx200 at `4ee21637`, solve at `15abc737` — not one pass of one tree. It holds because no crate's mutants
meet another's code but through the tests that link it (lx200 links neither, solve none of the
three, [What was played](#what-was-played)).
The messages' mutants of run 2106 met the liaison's tests as they are at `927ed962` — those of
`main` after K4 (#163), which #183 does not change —, not those of `b6268f51` nor #213's (the
bounds in real time, which would only turn a hang of a messages' mutant into a named failure).
lx200's mutants fell from 982 to 978 with the two accessors removed (three missed, one unviable);
the messages' from 102 to 99 with `write_message` and `Outbox::is_empty` removed (three missed). K4
(#163) added no mutant to the messages (99 = 102 − 3): its four reasons are arms of `id`, `hat` and
`panel`, which the tool mutates whole, one mutant per function body, not per arm, and its other
changes to the crate (`version.rs`, `liaison.rs`) are a constant and types, no function. The
liaison's rose from 1 109 to 1 254 with K4 (`rate.rs`, `engine/rate.rs`, the operations of the rate
offset), #159 and #215; #213 adds none (its code is `#[cfg(test)]`, which the tool does not
mutate); #252 takes seven away with the two functions it removes (1 247), and adds none.

*Unviable*: the mutant does not compile (a type with no default value, say); it says nothing of the
suite. The 107 survivors (missed and timeouts), by class:

| crate | missed | of which inutile / suite aveugle / équivalente | timeout | of which inutile / suite aveugle / équivalente |
|---|---|---|---|---|
| messages | 0 | 0 / 0 / 0 | 0 | 0 / 0 / 0 |
| liaison | 96 | 0 / 75 / 21 | 0 | 0 / 0 / 0 |
| lx200 | 2 | 0 / 1 / 1 | 0 | 0 / 0 / 0 |
| solve | 7 | 0 / 1 / 6 | 2 | 0 / 2 / 0 |
| **all** (four commits) | **105** | **0 / 77 / 28** | **2** | **0 / 2 / 0** |

The liaison's 75 `suite aveugle`: the 65 of the binary, the real line and the time (left to the
ticket 3/3) and 10 of #252's rest admitted; its 21 `équivalente`: 15 of #252's scope and 6 of
`time.rs` and `wire.rs`. The survivor of run 2040 alone (`handset.rs:611:9`,
[Stability](#stability-two-runs-of-the-same-commit)) is caught since #252
(`a_release_whose_guiding_stays_up_is_said`). solve's 3 `suite aveugle` (1 missed, 2 timeouts)
are the rest admitted of #307's classing, each naming its change of production; its 6
`équivalente` are #307's; the 72 others of run 2338 are caught since #321: [solve](#solve), and
group 10 below.

## Stability: two runs of the same commit

The whole scope was played a second time, same commit, same command, same runner (run 2040, at
`b6268f51`; what it says of messages and of the liaison is the history of that commit, before
#183 and #213: messages 220 s, liaison 1 639 s, lx200 1 143 s; the same totals but for messages, 17 missed and 72
caught). Of 2 193 mutants, **three** did not come out the same; each was then played **alone**,
nothing else running, several times (runs 2042 and 2044):

| mutant | run 2036 | run 2040 | alone |
|---|---|---|---|
| `messages/src/outbox.rs:168:9` replace Outbox::bytes -> usize with 1 (at `b6268f51`; caught in run 2106 by a test of the exact count, #183) | missed | caught | missed 4/4 |
| `liaison/src/engine/handset.rs:141:28` replace * with / in relay_delay | missed | caught | missed 6/6 |
| `liaison/src/engine/handset.rs:611:9` replace release_unread with () | caught | missed | missed 6/6 |

Alone, all three survive every time: their « caught » was **another test failing under the load of
four copies of the suite at once**, not the mutant being seen. So some tests of the suite fail
under load, and a few « caught » of a full run can be false — measured here at one or two per run
of 2 193, in the direction that hides a blind spot. The three were survivors (the third added to
run 2036's list, its outcome written as it was; both of the liaison missed in run 2199); since
#252 both are caught by tests made for them (`each_relayed_frame_has_its_delay`,
`a_release_whose_guiding_stays_up_is_said`), whatever the load; lx200's totals are run 2057's, played once, its two
survivors the same as in a pass on the pod's machine at the same tree; messages' are run 2106's,
with no survivor — the mutant of the first row is now caught by an assertion that 1 cannot
satisfy, whatever the load.

**Load turns into timeouts, too.** messages at `927ed962` was played twice, same command, same
runner: run 2101 under a loaded runner (each mutant's build 19 to 37 s, the pass 934 s) ended with
71 caught, **15 timeouts**, no missed, 13 unviable (`run-2101/`); run 2106, 20 minutes later (the pass
399 s), with 86 caught and none. The 15 are mutants only the messages' own tests catch, and the
test command plays the liaison's test binaries first (about 9 s on the pod's machine, its
integration tests): under load they alone exceed the 20 s the tool set, and the messages' test
that would fail never runs. Played by hand on the pod, `bytes → 0` fails four named tests in
0.04 s after the liaison's 9 s — not a hang. So a timeout of the messages' pass is first to be
played again on a quiet runner; the cited pass is run 2106. A pass whose timeouts stay on a quiet
runner is a hang, and the rule of [How to read a row](#how-to-read-a-row) applies. Which tests fail under load is not known: a trial's logs are not
kept, and finding them is a ticket of its own (`--jobs 1` would remove the load at four times the
duration).

**The liaison under #213** (the bounds in real time): three passes of the liaison's whole scope,
three outcomes that differ only where load decides, none a hang.
- Run 2163, `main` at `3ebac67` before #213's tests, four shards: besides the hangs of run 2036,
  four timeouts of load (`lane.rs:51:9` `axis → 0`; `lx200.rs:85:17`, `86:17`, `98:17`, guards →
  `true`), each missed in run 2199 and on the pod. Its shards' baselines took 4 s of tests, the
  tool's delay 22 s: four copies of a suite that takes 4 to 8 s alone go past it.
- The pod's pass of the delivered tree: `engine.rs:514:24` (`delete !` in `wait`) a timeout at the
  tool's 23 s, its suite green in 4.7 s alone — slower, not endless; missed in run 2199.
- Run 2170, an earlier tree of #213 whose watchdog bounded a bench's whole life (10 s) instead of a
  stretch without progress: the same survivors as run 2199 but `engine.rs:599:40` (`delete !` in
  `inbound`), caught there, missed in run 2199 and on the pod. That watchdog, played on the pod,
  stopped `a_slow_subscriber_never_blocks_the_liaison` under load and counted `learn_versions`
  caught: a « caught » of load, which the progress watchdog removed.
So a timeout of the liaison's pass is first a suite slowed by four copies under a delay set from a
baseline of 3 to 8 s; played alone, it is a survivor or a hang, and a hang is now named by its
bound before the delay — run 2199 has no timeout.

**The liaison under #252**: two tests of the suite that failed with no mutation under the load of
four copies are found, and the cause is known — **a close seen late**. A test that closes a
connection to see what the liaison does of it (a client of the socket gone in the middle of its
operation, #142's `a_client_gone_in_the_middle_leaves_the_line_whole`; a connection reset, #252's
first form of the reset test) counts on the close reaching the liaison; it reaches it only once no
process holds the descriptor any more, and a test that starts a board beside it — the fake
mount's firmware is a process — holds a copy of every descriptor between its fork and its exec.
Under load that window is long enough: passes on the pod counted `gxas.rs:79:34` (an
`équivalente`, by the reset test) and `time.rs:114:55` (by #142's test) caught, those tests failing
with nothing of the mutant in them. Both now run in `tests/reset.rs`, one test
at a time (a lock held for each test's whole length): nothing is spawned while a connection
closes; the count of the clients waits for a close in real time. Four copies of the suite at once,
32 rounds on the pod after that: no test failed. Three passes of the liaison's scope at #252's
tests, the same survivors in #252's scope but one:
- the pod's pass of `a82a035` (the resets already alone, #142's test not yet): 96 missed, no
  timeout, `time.rs:114:55` among the caught by #142's test failing (above);
- run 2290, `4f5c19d4` (the same tests, before their headers' DATE lines and the move): 96 missed,
  no timeout, but `time.rs:251:41` (`*` → `/`, `offset_ms`) counted caught, missed in runs 2199
  and 2295;
- run 2295, the cited pass: 96 missed, no timeout, but `relay.rs:256:36` (`==` → `!=`, every write
  error retried for ever) counted caught, missed in run 2290 and on the pod: the race of a reset
  between a frame read and its reply's write, which its row describes, won once under load.
Neither is a detection a test makes on purpose: both rows stay as survivors, `relay.rs:256:36` in
the rest admitted with its outcome written as it was, `time.rs:251:41` among run 2295's missed.

## How to read a row

`location` is `file:line:column` in `4_Firmware/` at the commit above; `mutation` is the tool's own
words. The class is one of three, and a fourth word would be a decision this ticket does not take:

- **inutile** — the line does nothing: it is to be removed. Here, only code no caller reaches at
  all (a public accessor or helper nothing in the workspace calls). **Never a guard.**
- **suite aveugle** — the line does something no test looks at; the reason says which test is
  missing (which case, which property). **A guard that survives is always here** — a bound, a
  freshness check, a refusal, a re-read — with the case it defends named (an invariant of
  `invariants.md`, a situation `S..` of `7_Docs/degradation-sync-teenastro.md`, a section of
  `7_Docs/contrat-teenastro.md` « CT » or of `7_Docs/contrat-socket-liaison.md`): the doctrine's
  « limite du retrait », a guard is not justified by a test breaking without it but by its case.
- **équivalente** — the mutation changes nothing observable; the reason says why. Strict: if the
  socket, the line, the journal or the binary's output could show it, it is not equivalent. Where
  an equivalence holds only at the resolution of what is served (an angle below the second of arc
  the protocol carries) or is argued from the system rather than shown (a non-blocking call that
  does not return `EINTR`), the reason says so (« probable »).

**A timeout** is a mutant under which the suite does not finish: the tool kills it at its delay. It
is not a pass, and in `CI / test` it would end as the job's time limit, unnamed. The 42 of run
2036 (the liaison's; lx200's 4 of that run were closed by #167, messages has none) were classed
like the missed: all `suite aveugle`, the reason saying what hangs — almost always a test, or a test
helper, that waits without a bound of its own (invariant B3 applied to the suite), so that the fault
showed as a hang, never as a named failure; #213 closed them ([liaison](#liaison)), and no pass of
the three crates cited here has a timeout left. solve's two (runs 2338 and 2510) are the rest
admitted, slowness and not a hang, each naming its change of production ([solve](#solve)). **A timeout is not a detection**
[arbitrage de l'architecte, 2026-10-18]: a mutant under which the suite hangs is not detected — in
`CI / test` it would end at the job's time limit, unnamed (invariant B3, every wait is bounded,
applied to the suite). Each timeout is closed by a bound in **real time**, in the test or its
helper, that turns the hang into a named failure; a bound on a virtual clock does not do, since it
is that clock the mutant stops.

**The rest admitted** [arbitrage de l'architecte, 2026-10-18]: a survivor that only a change of the
production code would close — a seam to open (an injectable clock, say), a function to split, a
guard to rewrite — stays `suite aveugle`, and its reason names that change. The ticket closing the
crate's survivors does not make it; the row stays open on purpose until a ticket of its own does.
A guard is never removed because no test sees it (« la limite du retrait »).

**A real defect of the product** [arbitrage de l'architecte, 2026-10-18]: where the test written
for a survivor fails on the code as it is — the product wrong with no mutation at all — the test is
kept, marked `#[ignore = "…"]` with the defect named in its text, and the defect gets a ticket of
its own; the ticket that found it does not correct the code. The row says so, and the crate's
section says how many such tests it holds.

## The blind spots, grouped

Most survivors share a missing test with others. Where the corrections begin, by weight:

1. **The tests' waits were bounded on the virtual clock only** (26 of the 42 liaison timeouts of
   run 2036): the bench's helpers (`Bench::run_until`, `run_until_identified`, `ask`, in
   `liaison/tests/common/`) loop until the board's virtual time passes a bound, and a mutant that
   stops the loop advancing that clock (`run_for`, `run_until`, `step`, `wait`, `poll`…) hung them;
   the same lack in the unit tests of `FdWire` (`wire.rs`, 4 timeouts) and of the relay's accept
   loop (3). **Closed by #213** (one, `try_open`'s guard, by #159 before it: [liaison](#liaison)):
   the unit tests under `real_time::bounded`, the benches under a watchdog of progress, both in
   real time, each hang a named failure. (lx200's codec and journal, 4 timeouts at `b6268f51`:
   closed by #167, their unit tests under 10 s of real time.)
2. **The exchange's reconciliation could loop for ever** (`engine.rs` 704–806 at `b6268f51`, 7
   timeouts), and the server's accept retried `WouldBlock` for ever under two mutants
   (`server.rs:121`, 2 timeouts). **Closed**: #215 bounded an exchange (its polluted exchanges count
   among the failures in a row, B3's test in `engine/bound.rs`), and three of the seven fail a test
   of their own accord, two no longer exist with the code it rewrote; the bounds in real time of
   #213 name the two others and the server's two, and `a_service_turn_gives_the_hand_back` asserts
   that a service turn comes back.
3. **The binaries are not run by the suite.** `cyclops-liaison` (`parse`, `main`, `Liaison::run`:
   10 mutants) runs only in `CI / shc` (`CI / indi-driver` until #364); `cyclops-lx200` ran only `--check`, which returns
   before the server (14 mutants of its arguments: `--site` bounds and the longitude's wrap,
   `--slew-seconds` — where `||` lets a negative value reach `from_secs_f64` and panic —,
   `--minimum-altitude`, `--version`, `--help`; and the system clock of `server.rs`, which only the
   binary's server uses) — closed by #167, `lx200/tests/program.rs`. With `Liaison::run` mutated the loop spins without
   waiting, and `now − 3600 s` panics under one hour of boot clock, as on the Pi just after boot —
   `Liaison::run`, in `engine.rs`, closed by #252 (`the_binarys_loop_runs_on_a_young_clock`); the
   binary's 9, `parse` and `main`, are the ticket 3/3's.
4. **The real line, `FdWire`, is barely tested**: its error paths (`Interrupted`, EIO, a cable
   pulled: S01, S56), `sleep_until`, `reopen`, and `set_raw`, whose termios no test reads back
   (`deg_s33` opens a pseudo-terminal as the serial port but does not check its settings, CT H2).
5. **Published fields no test reads** (run 2199: `exchanges.failed`, `serialization.total_wait_ns`
   and `queued` with several requests waiting, `relay.wait.*`, the `move_stop` directions,
   `handset_gesture.accepted`, the failure texts — `detail`, `last`, `why` —, the state's
   `clients`, the site's longitude sign, `encoder_sync_mode` after the opening, the re-read dates,
   `rate_offset.readback` when the cancellation at the opening fails; in `:GXAS#`, `park`,
   `guide_rate`, `stored_rates`, which the test packet left at zero). **Closed by #252**, each read
   back from the socket as a client reads it (`Bench::published`, or a subscriber's events) —
   K4's `rate_offset` included, which its tests read through `Liaison::state`. Two of them have no
   reader but the tests, `guide_rate` and `stored_rates` (« aucun lecteur nommé », [liaison](#liaison)).
6. **Guards never put to their case** (run 2199, each named in its row: the request queue's bound
   `queue_full`, E3; a line that never falls silent, `max_drain`, B3, S13; the line failing while
   the loop is idle, S56, D4; the pacing of the openings, S01; H1 in session, A5; the exact 27-byte
   frame, A3, CT § 2.1; the identification gate, S58; a restart frame after which `:GVP#` still
   answers, CT § 0; `:AA#` on a board already aligned; the syncs released after a board restart;
   proposition 3's branch where the state cannot be read; the relay's frames read ahead,
   `relay_pending`; a parked board not at home in `reboot_state`, F4; K4's ‹fraîcheur› of a
   cancellation's reading, CT § 6.4, the values forgotten after a board restart, S87, the opening
   without the mark; and #159's residue gathered until ‹délai max›, D5, F6). **Closed by #252**:
   each has the test of its case, against the fake mount, by the bench's new means where the fake
   mount alone could not make it — the writes timed, bytes injected on the line at a chosen
   instant (a reply in pieces, a line that never falls silent), the line failing while the loop
   waits, a request written from inside the loop's wait, a board without the mark. None is removed
   (la limite du retrait), none is rest admitted.
7. **The time** (`liaison/src/time.rs`, 49; **#310 removed the setting of the system's clock** —
   `Realtime::set_utc`, `Realtime::setting`, `TimeKeeper::propagate`, `--set-system-clock`: the rows
   that name them say so, and are not played again): the binary's real clock (`Realtime`, 11: setting on or
   off, the refusal without `CAP_SYS_TIME`, the sub-second set) is never used by the suite; the
   date guards of `unix_seconds` are tested on four dates (missing: a 30-day month, 28 February,
   day 0, `year2` 99 and 100, 23 h, 59 and 60 min and s, 2000-02-29); the middle of the second
   (the time set is the board's second + 0.5) and `offset_ms` are not checked by value; no test
   leaves alone a clock that already agrees, nor plays `setting: false`; the GNSS and manual
   guards (CT H7, proposition 1) miss a reading away from home with the flags still up, a parked
   board with a fix, a reopening after a time relayed alone.
8. **lx200's astronomy was checked against itself** (at `b6268f51`; closed by #167, each function
   against an independent reference, [lx200](#lx200)): `offset_arcsec`, `lst_deg` and `alt_az` are
   tested against values computed with the same function, and `separation_arcsec` — the tests'
   own oracle, with no caller in `src/` — is only bounded from above, which 0 satisfies; one
   independent reference value per function would kill about 30. The date code reads every
   February as January (90, 180 and 8 733 days misdated over 1970–2100 depending on the mutant):
   a round trip over a range of days would kill them all. GMST's t² term (124:70 `-`→`/`) changes
   the last second served in about 0.7 % of reads today, below what the Meeus 12.a test sees; the
   precession at exactly J2000.0 (t = 0) serves NaN under six `*`→`/` mutants.
9. **The socket's paths that are not the nominal one** (run 2199: a writer that fails, a reset, a
   full buffer, an `Interrupted` read or write — `Outbox::flush`, the relay, the server —; a client
   getting only what it subscribed to; an incompatible `hello` followed by another line in the
   same write; the `bad_request` detail naming the kind of message; the mark of the rate offset
   that cannot be removed, or is already gone). (The messages' share closed by #183,
   [messages](#messages).) **Closed by #252** but what no real socket gives: the subscription, the
   `hello` and its line, the kinds a client may not send, the socket's path that cannot be taken
   over, the mark's two paths, and **a reset** — a client of the socket, the hand controller —
   gone in the very turn that reads it (`tests/reset.rs`, alone in its binary,
   [Stability](#stability-two-runs-of-the-same-commit)). **Left, the rest admitted** (11 rows of
   `relay.rs` and `server.rs`): a read or a write that fails for good or is interrupted, and the
   relay's full buffer. A real socket's read fails once on a reset, then ends; an `Interrupted` does
   not come from a non-blocking socket; a write fails only when its peer is gone, which the read of
   the same turn sees first; the loopback takes 2.7 MB before a write blocks. The change that would
   open them to a test, named in each row: the relay's connection and the server's client behind a
   trait (a stream a test writes), or, for the full buffer, a smaller socket buffer set by the test
   (a socket option std does not set: rustix's `net` feature, a change of `liaison/Cargo.toml`).
10. **solve, its first pass** (run 2338, classed by #307): what only the binary's line shows
    — `total_ms`, a failure's kind and reason, the quality in arcseconds, the texts of the errors
    (22 rows); the synthetic images, checked only through the solver — a star's rendering, the
    noise, the generator that also draws the negative corpus (42 rows); five guards never put to
    their case — a synthetic mode with one side under 4, a frame of three lines or more short of
    data, the bound of the threads, the solver's clock given what is left of the budget, an outcome
    reached after the budget — (9 rows); and the field search given to tetra3, whose only witness
    is time (the two timeouts). **Closed by #321** (run 2510) but the rest admitted, by tests
    only, `src/` unchanged: the texts frozen at their value and read on the binary's line, the
    quality against tetra3's radians, the synthetic images themselves (SplitMix64's reference
    outputs, the noise's moments within computed bounds, a star's sum, centre, variance and reach,
    the image's edges), each guard put to its case. **Left, the rest admitted** (3 rows): the
    field search given to tetra3 (`solver.rs:345:51`, the two timeouts: a function of the search's
    configuration that `run` calls and a test reads) and an outcome reached after the budget
    (`solver.rs:359:16` `==`: a clock given to `run`). [solve](#solve).

**The 11 `inutile`** of run 2036 are dead code, not guards: `Server::connected` (liaison, 5
mutants), `write_message`, `Outbox::is_empty` (messages, 3), `Session::client` and
`Session::high_precision` (lx200, 3) — public, with no caller anywhere in the workspace, tests
included. The two accessors of lx200 are **removed** (#167), `write_message` and `Outbox::is_empty`
too (#183), and `Server::connected` with `RateKeeper::last_posed` — K4's (#163), one more — too
(#252), checked again without a caller: **no `inutile` is left** in the three crates.
**The 22 `équivalente`** (21 of the liaison, one of lx200) are bit operations on disjoint bits, branches the values that reach them
cannot take — `try_open`'s empty read since #159 among them —, `No` and `Invalid` reply forms the
relay treats alike, and `board_now`'s « time since
the reading », always 0 at today's calls though the socket contract names it (liaison), and one
condition of lx200's codec that holds for every input. #252 reopened none of the liaison's: none
could be shown on the socket, the line, the journal or the binary's output. lx200's six « angles below the served
resolution » were not equivalent: the socket shows them near a singularity — the pole of the date
for a right ascension, a boundary of the served second for the sidereal time — and #167 closed
them.

## Every survivor

Grouped by crate and file, in the order of the lines.

### messages

Played at `927ed962f1c7bdff658d3ecbbab19dcc64310213` (#183, run 2106), after the survivors of run
2036 were closed. **No survivor, no timeout**: 99 mutants, 86 caught, 13 unviable
(`run-2106/`, both lists empty; run 2101 of the same commit, under load, in
[Stability](#stability-two-runs-of-the-same-commit)).

#### What closed the 18 survivors of run 2036

Run 2036 (commit `b6268f51`) left 18 missed and no timeout in messages. Each is now caught or
removed; by what (the locations are those of `b6268f51`; `liaison.rs:254` is line 381 since K4):

| survivors of run 2036 | class then | closed by |
|---|---|---|
| `framing.rs:110:5`: `write_message` | inutile | removed, with the module comment that named it: the « simple client » it was for does not exist; `read_message`, the reader beside it, stays, kept by the ticket and tested (below) |
| `outbox.rs:172:9` (×2): `Outbox::is_empty` | inutile | removed |
| `framing.rs:95:24` (`==`→`!=`): `read_message` | suite aveugle | `framing::tests::the_blocking_reader_keeps_a_last_line_without_its_newline` |
| `heartbeat.rs:67:9`: `HeartbeatSender::lost` → 1 | suite aveugle | `a_heartbeat_is_one_datagram_one_line_and_an_absent_supervisor_costs_nothing`, now counting: 1 then 2 beats lost while nobody listens, still 2 after a beat the supervisor takes |
| `liaison.rs:254:29` (`\|\|`→`&&`), `254:45` (`!=`→`==`): `GestureReadback::of` | suite aveugle | `liaison::tests::a_gesture_readback_says_a_goto_from_either_byte_and_no_goto_from_neither`: a reading at rest (no goto), `goto_state` alone (the arrival wait), slewing alone |
| `outbox.rs:135:36` (`>`→`>=`): the limit | suite aveugle | `outbox::tests::a_line_that_brings_the_outbox_exactly_to_its_limit_is_queued` (E3) |
| `outbox.rs:152:32` (`-=`→`/=`): the count after a write | suite aveugle | `the_bytes_are_counted_exactly_and_a_flushed_outbox_takes_its_limit_again`: 100 pushed, 45 written, 55 left; flushed, 0; then a line up to the limit is queued |
| `outbox.rs:168:9` (×2): `Outbox::bytes` → 0, → 1 | suite aveugle | the same test and the one at the limit read `bytes()` by value (55, 0, 100); the « caught » of run 2040 under load is no longer needed |
| `outbox.rs:182:9`: `Outbox::replaced` → 1 | suite aveugle | `each_state_pushed_over_one_not_yet_started_is_counted_once`: four states, three replaced |
| `outbox.rs:158:27` (WouldBlock guard → true), `159:27` (Interrupted guard → true), `159:36` (`==`→`!=`) | suite aveugle | `a_writer_that_fails_for_good_ends_the_client_without_a_retry`: EPIPE ends the flush at its first write, the error given to the caller (E3, B3); the test's writer panics if written again, so a retry is a named failure, not a hang |
| `outbox.rs:159:27` (Interrupted guard → false) | suite aveugle | `a_write_interrupted_once_is_tried_again_and_takes_the_line` |
| `reason.rs:144:9`, `175:9`: `Reason::hat`, `Reason::panel` → `"xyzzy"` | suite aveugle | `reason::tests::every_text_of_the_hat_and_of_the_panel_is_pinned_to_the_table`: all 29 reasons, the 15 of E9 § 5.4 pinned to E9's texts, the 14 others (`unknown` included) to their value in `reason.rs`, copied literally — the architect's arbitrage of 2026-10-18, written in the test: `reason.rs` is the reference table, the column « Ce qu'il dit » of the socket contract § 5 a gloss, no text changed towards it |

One error path of `Outbox::flush` has no mutant of its own: `Ok(0)` → `WriteZero` (the `match`
has no wildcard arm for the tool to delete), the path without which a writer that takes nothing
would hold the flush in a loop on the same line. It is tested all the same (#183, review):
`a_writer_that_takes_nothing_ends_the_client_without_a_retry`, the error at the first write, the
line kept.

No survivor needed a change of production beyond the removals (no rest admitted), and no product
defect turned up: no test was written `#[ignore]`.

### liaison

Played at `d188574f07a96209927d42403d7e9d59ad5d28bc` (#252, run 2295, in eight shards), after #252 closed the survivors of
run 2199 outside the binary, the real line and the time. Its liaison is `main` at `c9227f9` with
#252's tests, its two removals (`Server::connected`, `RateKeeper::last_posed`) and the comment of
`engine/rate.rs`; `4_Firmware/liaison` is byte for byte the delivered head's (tree `f34e40c5`).
**96 survivors, no timeout**: 1 247 mutants, 1 056 caught, 96 missed, 95 unviable (`run-2295/`).
The mutants fell from 1 254 to 1 247 with the two functions removed (seven mutants: the five of
`Server::connected`, missed; the two of `last_posed`, one missed, one caught); none was added (#252's other
code is `#[cfg(test)]` or tests).

**The scope of #252** was every `inutile` and `suite aveugle` row outside `bin/cyclops-liaison.rs`,
`wire.rs` and `time.rs` (groups 3, 4 and 7 of [The blind spots, grouped](#the-blind-spots-grouped):
the ticket 3/3): 136 rows of run 2199. 6 are removed, 119 caught by a test put to the case the row
named ([below](#what-closed-the-125-survivors-of-run-2199-252)), and **11 stay, the rest admitted**
— `relay.rs` and `server.rs`, a read or a write that fails for good or is interrupted, which no real
socket gives; each row names the change of production that would open them to a test. One of
them, `relay.rs:256:36`, is counted caught in run 2295 by a race that the load decided, not by a
test made for it: it stays in its table, its outcome written as it was, and is not among run 2295's
96. The 15 `équivalente` rows of that scope stay as they are: none was shown observable. The three
files left to 3/3 keep their 71 rows (9, 49, 13), their classes and reasons, their locations
unchanged (#252 does not touch them). **The published fields are read back from the socket**, as a
client reads them (`Bench::published`, `tests/common/mod.rs`: the state of the turn that reads a new subscription;
or a subscriber's events) — `rate_offset` included, which K4's tests read through
`Liaison::state`.

**The bounds in real time** (the rule of [How to read a row](#how-to-read-a-row)): the unit tests
that drive the liaison's code run under `real_time::bounded` (`liaison/src/real_time.rs`: the
test on a thread of its own, 10 s; #215's two tests of an exchange's bound, the relay's tests that
poll, `FdWire`'s), and every bench of the integration tests holds a `Watchdog`
(`liaison/tests/common/mod.rs`) that ends its binary, named, after 10 s of real time **without
progress** — a `Bench::run` that gives the hand back with the board's clock moved on (#213). Every
wait #252 adds is bounded too — a count of turns, real time, or that watchdog: a first form of
`deg_s13_une_ligne_qui_ne_se_tait_jamais` searched a quiet stretch without a count, and under
`engine.rs:525:20` (`>` → `<`, a freeze said at every turn, a reading at every turn) it never found
one; on the pod that mutant was a timeout of the tool, the watchdog satisfied by a clock that moved.
Bounded by a count, it is caught. **A service turn gives the hand back in finite time**:
`engine::turn::a_service_turn_gives_the_hand_back`, three turns with a client of the socket and a
hand controller on the relay, under the same bound; since #252 it also asserts what its comment
says the turns do — the client has the liaison's `hello`, the hand controller's frame waits whole
in the queue — and still no duration [arbitrage de l'architecte, 2026-10-18]: the contract gives a
turn none, and the « tranche de service, 5 ms » of the socket contract § 6 is the longest wait
without serving the socket, another thing.

A row of run 2199 whose mutant survives keeps its class and reason, its location moved to the
commit above (`server.rs`, five lines up with `Server::connected` gone). No product defect turned
up: the suite unmutated passes under its bounds, no bound fires without a mutation, and no test was
written `#[ignore]`. Two tests did fail with no mutation, under load — a fault of the tests, not of
the liaison: a close seen late, now played one test at a time
([Stability](#stability-two-runs-of-the-same-commit)).

**Aucun lecteur nommé**: of the fields #252 reads back, two have no reader but the tests —
`mount.status.guide_rate` and `mount.status.stored_rates`: the socket contract names them only
within `mount.status`, « décodé en entier » (§ 3.1), CT § 5.3 marks them unused by Cyclops, and no
client of the repository (pointing, LX200, webapp; the INDI driver, until #364 removed it) reads the
liaison's socket. Tested
all the same ([below](#what-closed-the-125-survivors-of-run-2199-252)); removing a field changes
the contract, not #252's to do.

#### `4_Firmware/liaison/src/bin/cyclops-liaison.rs`

| location | outcome | mutation | class | reason |
|---|---|---|---|---|
| `liaison/src/bin/cyclops-liaison.rs:63:13` | missed | replace < with <= in parse | suite aveugle | No test of the suite runs the binary (only `CI / shc`'s `liaison_tests` does, outside the suite; the job was `CI / indi-driver` until #364): missing a test that starts `cyclops-liaison` with its arguments (`--tcp` on the bridge) — here it would panic on any argument. |
| `liaison/src/bin/cyclops-liaison.rs:63:13` | missed | replace < with == in parse | suite aveugle | Same: with this mutant no argument is read and the binary refuses to start; no suite test runs it. |
| `liaison/src/bin/cyclops-liaison.rs:63:13` | missed | replace < with > in parse | suite aveugle | Same: no argument read; no suite test runs the binary. |
| `liaison/src/bin/cyclops-liaison.rs:66:15` | missed | replace += with *= in parse | suite aveugle | Same: a flag's value would be the flag itself; no suite test runs the binary with arguments. |
| `liaison/src/bin/cyclops-liaison.rs:66:15` | missed | replace += with -= in parse | suite aveugle | Same: the argument parsing is never played by the suite (a flag with a value would underflow). |
| `liaison/src/bin/cyclops-liaison.rs:118:11` | missed | replace += with *= in parse | suite aveugle | Same: the loop would never advance; never played by the suite. |
| `liaison/src/bin/cyclops-liaison.rs:118:11` | missed | replace += with -= in parse | suite aveugle | Same: the loop's step, never played by the suite. |
| `liaison/src/bin/cyclops-liaison.rs:128:5` | missed | replace main -> ExitCode with Default::default() | suite aveugle | The program doing nothing and exiting 0 goes unseen: no suite test runs `cyclops-liaison` (`CARGO_BIN_EXE_cyclops-liaison`). |
| `liaison/src/bin/cyclops-liaison.rs:132:16` | missed | delete ! in main | suite aveugle | The error message of a bad argument (and the bare usage of `--help`): missing a test of the binary's refusals, exit 2 and its message. |

#### `4_Firmware/liaison/src/engine.rs`

| location | outcome | mutation | class | reason |
|---|---|---|---|---|
| `liaison/src/engine.rs:1268:30` | missed | replace match guard bytes.is_empty() with false in Liaison<W, C>::try_open | équivalente | A timeout of run 2036, no longer one since #159: in D5's first step an empty `wait` comes only at `until` (`wait` with `idle` false returns nothing before its deadline), and there the other arm leaves the loop too (`self.now() >= until`, #159's guard), so taking an empty read for bytes changes nothing — the residue gains no byte and the loop ends at the same instant. |

#### `4_Firmware/liaison/src/gesture.rs`

| location | outcome | mutation | class | reason |
|---|---|---|---|---|
| `liaison/src/gesture.rs:166:20` | missed | replace < with <= in rereads | équivalente | Same: only a 3-byte frame of those families would differ, and none exists. |
| `liaison/src/gesture.rs:166:20` | missed | replace < with == in rereads | équivalente | Differs only on a 3-byte frame `:X#` whose family is S, W, g, h, T, $, A or C; no such frame exists in CT or in the hand controller's upstream (grep), and the others give `(false, false)` either way. |
| `liaison/src/gesture.rs:166:24` | missed | replace \|\| with && in rereads | équivalente | The relay's assembler only yields the ACK byte (`0x06`, length 1, not `:`) and frames `:…#` (length ≥ 2): for both, the two conditions give the same result, and `rereads` has no other caller (`handset.rs:355`). |

#### `4_Firmware/liaison/src/gxas.rs`

| location | outcome | mutation | class | reason |
|---|---|---|---|---|
| `liaison/src/gxas.rs:79:34` | missed | replace \| with ^ in Gxas::parse | équivalente | `bits << 6` has its six low bits at zero and `v` < 64, so `\|` and `^` give the same bits. |

#### `4_Firmware/liaison/src/lx200.rs`

| location | outcome | mutation | class | reason |
|---|---|---|---|---|
| `liaison/src/lx200.rs:58:17` | missed | replace match guard among(c2, b"+-") with true in reply_form | équivalente | Other `:B?` frames become `No` instead of `Invalid`, and every reader treats the two alike (`Expect::Nothing` in `engine/handset.rs:236`, `accepted` = None at :500). |
| `liaison/src/lx200.rs:60:17` | missed | replace match guard among(c2, b"S") with true in reply_form | équivalente | Other `:C?` frames become `No` instead of `Invalid`, treated alike by the relay (`handset.rs:236`, :500). |
| `liaison/src/lx200.rs:98:17` | missed | replace match guard among(c2, b"#ewns") with true in reply_form | équivalente | Other `:Q?` frames become `No` instead of `Invalid`, treated alike by the relay (`handset.rs:236`, :500). |
| `liaison/src/lx200.rs:99:17` | missed | replace match guard among(c2, b"GCMS01234") with true in reply_form | équivalente | Other `:R?` frames become `No` instead of `Invalid`, treated alike by the relay (`handset.rs:236`, :500). |
| `liaison/src/lx200.rs:110:17` | missed | replace match guard among(c2, b"#") with true in reply_form | équivalente | Other `:U?` frames become `No` instead of `Invalid`, treated alike by the relay (`handset.rs:236`, :500). |

#### `4_Firmware/liaison/src/ops.rs`

| location | outcome | mutation | class | reason |
|---|---|---|---|---|
| `liaison/src/ops.rs:275:5` | missed | replace nothing -> Result<Value, Refusal> with Ok(Default::default()) | équivalente | `Value::default()` is `Value::Null`, exactly what the function returns. |

#### `4_Firmware/liaison/src/relay.rs`

| location | outcome | mutation | class | reason |
|---|---|---|---|---|
| `liaison/src/relay.rs:197:27` | missed | replace match guard e.kind() == io::ErrorKind::Interrupted with false in Relay::poll | équivalente | An `Interrupted` accept ends this round instead of retrying, and the next poll (≤ `service`, 5 ms) accepts the connection: the same behaviour, a few ms later (probable; a non-blocking accept is not expected to return EINTR). |
| `liaison/src/relay.rs:222:31` | missed | replace match guard e.kind() == io::ErrorKind::Interrupted with false in Relay::read_connection | suite aveugle | An `Interrupted` read would drop the hand controller's connection. A read of a non-blocking socket does not sleep and is not expected to return `EINTR`; no real connection can be made to. **Rest admitted** (#252): the case needs the relay's connection behind a trait — a stream a test writes, where `Connection` holds a `TcpStream` today — a change of `relay.rs` #252 does not make. |
| `liaison/src/relay.rs:222:31` | missed | replace match guard e.kind() == io::ErrorKind::Interrupted with true in Relay::read_connection | suite aveugle | A read error retried for ever (B3). A real connection gives no persistent read error: reset, its read fails once (ECONNRESET), the next ends the stream (measured on the pod, #252), so the mutant retries once and finds the end in the same poll, as the code does — the reset itself is caught (`relay.rs:221:31`, `reset.rs`). **Rest admitted**: a stream whose read fails for good needs the relay's connection behind a trait — a stream a test writes, where `Connection` holds a `TcpStream` today — a change of `relay.rs` #252 does not make. |
| `liaison/src/relay.rs:222:40` | missed | replace == with != in Relay::read_connection | suite aveugle | Swaps the two paths: a reset retried (once, then the end of the stream, in the same poll), an `Interrupted` read dropping the connection. Neither differs on a real connection. **Rest admitted**: the same trait. |
| `liaison/src/relay.rs:255:27` | missed | replace match guard e.kind() == io::ErrorKind::WouldBlock with true in Connection::flush | suite aveugle | A write error taken for « later ». On a real connection a write fails because its peer is gone, and the same poll's read sees it gone (`read_connection` flushes, then reads: the reset ends the connection either way). **Rest admitted**: a write that fails while the read does not needs the relay's connection behind a trait — a stream a test writes, where `Connection` holds a `TcpStream` today — a change of `relay.rs` #252 does not make. |
| `liaison/src/relay.rs:255:27` | missed | replace match guard e.kind() == io::ErrorKind::WouldBlock with false in Connection::flush | suite aveugle | A full socket buffer would drop the hand controller, whose replies must wait in the outbox. The loopback takes about 2.7 MB a client does not read before a write blocks (measured on the pod, #252: some 20 000 replies of `:GXAS#`, many minutes of the board): out of a test's reach. **Rest admitted**: a smaller buffer for the test — `SO_RCVBUF`/`SO_SNDBUF`, which std does not set (rustix's `net` feature in the liaison's dev-dependencies, a change of `liaison/Cargo.toml`) — or the relay's connection behind a trait — a stream a test writes, where `Connection` holds a `TcpStream` today — a change of `relay.rs` #252 does not make. |
| `liaison/src/relay.rs:255:36` | missed | replace == with != in Connection::flush | suite aveugle | Swaps `WouldBlock` and the errors: the full buffer above drops the connection, a write error is taken for « later ». **Rest admitted**: the same changes. |
| `liaison/src/relay.rs:256:27` | missed | replace match guard e.kind() == io::ErrorKind::Interrupted with true in Connection::flush | suite aveugle | A write error retried for ever (B3): a peer reset makes every write fail (EPIPE, measured). Reachable only if the reset comes between the read of a frame and the write of its reply, and the loop reads the connection between them at every slice of the exchange: the reset is read first, the connection gone, the reply has nowhere to go. A test would be a race. **Rest admitted**: a stream whose write fails while its read waits, the relay's connection behind a trait — a stream a test writes, where `Connection` holds a `TcpStream` today — a change of `relay.rs` #252 does not make. |
| `liaison/src/relay.rs:256:27` | missed | replace match guard e.kind() == io::ErrorKind::Interrupted with false in Connection::flush | suite aveugle | An `Interrupted` write would drop the connection: not reachable on a real non-blocking socket. **Rest admitted**: the same trait. |
| `liaison/src/relay.rs:256:36` | caught (run 2295); missed in run 2290 and on the pod | replace == with != in Connection::flush | suite aveugle | Every write error but `Interrupted` retried for ever (B3), as `256:27` → true: the race above. Missed in run 2290 and in the pod's pass of the same tests; caught in run 2295 — the race won once under the load of four copies, which the log does not name ([Stability](#stability-two-runs-of-the-same-commit)): not a detection a test makes on purpose. **Rest admitted**: the same trait. |

#### `4_Firmware/liaison/src/server.rs`

| location | outcome | mutation | class | reason |
|---|---|---|---|---|
| `liaison/src/server.rs:123:27` | missed | replace match guard e.kind() == io::ErrorKind::Interrupted with false in Server::poll | équivalente | Probable: `accept` on a non-blocking listener does not sleep, so it does not return `EINTR`; were it to, the client would be accepted at the next turn of the loop. |
| `liaison/src/server.rs:195:22` | missed | replace \|\| with && in Client::read | équivalente | A closing or dead client is removed by the `flush` of the same turn (`server.rs:185-189`, called after `poll` in `engine.rs:546`), and `Client::line` repeats the guard (:234), so nothing read from it is acted on. |
| `liaison/src/server.rs:211:27` | missed | replace match guard e.kind() == io::ErrorKind::Interrupted with false in Client::read | équivalente | Probable: a read on a non-blocking socket does not sleep, so it does not return `EINTR`. |
| `liaison/src/server.rs:211:27` | missed | replace match guard e.kind() == io::ErrorKind::Interrupted with true in Client::read | suite aveugle | A client's read error retried for ever in the main loop (B3). A Unix socket gives no persistent read error: reset, its read fails once (ECONNRESET), the next ends the stream (measured on the pod, #252), so the mutant's retry finds the end in the same turn, as the code does — the reset itself is caught (`server.rs:210:27`, `reset.rs`). **Rest admitted**: the client's stream behind a trait (a `UnixStream` today), a change of `server.rs` #252 does not make. |
| `liaison/src/server.rs:211:36` | missed | replace == with != in Client::read | suite aveugle | Every read error but `Interrupted` retried: the reset, once, then the end of the stream in the same turn. **Rest admitted**: the same trait. |

#### `4_Firmware/liaison/src/time.rs`

| location | outcome | mutation | class | reason |
|---|---|---|---|---|
| `liaison/src/time.rs:61:9` | missed | replace <impl SystemClock for Realtime>::utc -> f64 with -1.0 | suite aveugle | Same as above. |
| `liaison/src/time.rs:61:9` | missed | replace <impl SystemClock for Realtime>::utc -> f64 with 0.0 | suite aveugle | `Realtime` (the binary's `CLOCK_REALTIME`) is used by no test — the suite plays `PiClock`; missing: a run of the binary (or of `Realtime` alone) whose published `system_clock.offset_ms` matches the host clock's distance to the board. |
| `liaison/src/time.rs:61:9` | missed | replace <impl SystemClock for Realtime>::utc -> f64 with 1.0 | suite aveugle | Same: `Realtime::utc` is never read by a test; missing the same test (`Realtime::utc` within a second of `SystemTime::now`, or the binary's published offset). |
| `liaison/src/time.rs:67:9` | missed | replace <impl SystemClock for Realtime>::set_utc -> io::Result<()> with Ok(()) | suite aveugle | Error path of the setting: without `CAP_SYS_TIME` the real `clock_settime` fails and the failure must be published (`system_clock.last_error`, `system_clock` event with `error`, socket contract « L'heure »); missing: the binary run with `--set-system-clock` and no capability, its error read on the socket. **Removed by #310**: `Realtime::set_utc`, the liaison no longer sets the system's clock. |
| `liaison/src/time.rs:67:12` | missed | delete ! in <impl SystemClock for Realtime>::set_utc | suite aveugle | Guard « sans l'option, la liaison ne règle rien » (socket contract « L'heure »), held here a second time behind `propagate`'s `!clock.setting()`; missing: a test of `Realtime { setting: false }.set_utc` refused, and of `setting: true` attempting the call. **Removed by #310**: `Realtime::set_utc`, the liaison no longer sets the system's clock. |
| `liaison/src/time.rs:76:28` | missed | replace - with + in <impl SystemClock for Realtime>::set_utc | suite aveugle | Same: `tv_nsec` is untested (here out of range: `clock_settime` would refuse it). **Removed by #310**: `Realtime::set_utc`, the liaison no longer sets the system's clock. |
| `liaison/src/time.rs:76:28` | missed | replace - with / in <impl SystemClock for Realtime>::set_utc | suite aveugle | Same: `tv_nsec` is untested. **Removed by #310**: `Realtime::set_utc`, the liaison no longer sets the system's clock. |
| `liaison/src/time.rs:76:36` | missed | replace * with + in <impl SystemClock for Realtime>::set_utc | suite aveugle | The sub-second of the time set (the middle of the board's second, CT § 5.3) is computed only inside `Realtime`, which no test reaches (it needs `CAP_SYS_TIME`); missing: the `utc → Timespec` conversion as a testable function, `x.5 → 500 000 000 ns`. **Removed by #310**: `Realtime::set_utc`, the liaison no longer sets the system's clock. |
| `liaison/src/time.rs:76:36` | missed | replace * with / in <impl SystemClock for Realtime>::set_utc | suite aveugle | Same: `tv_nsec` is untested. **Removed by #310**: `Realtime::set_utc`, the liaison no longer sets the system's clock. |
| `liaison/src/time.rs:83:9` | missed | replace <impl SystemClock for Realtime>::setting -> bool with false | suite aveugle | The other side: with the option the binary must try to set the clock; no test runs the binary with `--set-system-clock` and reads `system_clock.setting: true` (or the attempt's error). **Removed by #310**: `Realtime::setting` and `--set-system-clock`. |
| `liaison/src/time.rs:83:9` | missed | replace <impl SystemClock for Realtime>::setting -> bool with true | suite aveugle | Guard of `--set-system-clock`: without the option the liaison publishes the distance and sets nothing, and publishes `system_clock.setting: false` (socket contract « L'heure »); missing: the binary run without the option, its `setting` read false and no `system_clock` event. **Removed by #310**: `Realtime::setting` and `--set-system-clock`. |
| `liaison/src/time.rs:106:9` | missed | delete match arm 4 \| 6 \| 9 \| 11 in unix_seconds | suite aveugle | The unit test reads only October and February: a date in April, June, September or November would read `None` (board time not read, nothing propagated); missing: `unix_seconds` on a 30-day month (30th `Some`, 31st `None`). **#310**: nothing is propagated any more; the board's time is only published. |
| `liaison/src/time.rs:107:37` | missed | replace % with + in unix_seconds | équivalente | Same: `year + 100 != 0` is always true on 2000–2099, and the rule reduces to `year % 4 == 0` as the original does on that range. |
| `liaison/src/time.rs:107:37` | missed | replace % with / in unix_seconds | équivalente | On the domain (year = 2000 + `year2`, `year2` ≤ 99, larger ones refused below) `year / 100` is 20, never 0, so the condition is `year % 4 == 0` as the original is there (2000, the only century, is a leap year both ways). |
| `liaison/src/time.rs:107:56` | missed | replace % with + in unix_seconds | suite aveugle | Same: only 2000-02-29 changes; missing the same test. |
| `liaison/src/time.rs:107:56` | missed | replace % with / in unix_seconds | suite aveugle | Differs only for 2000 (`year2` = 0), whose 29 February the mutant refuses; missing: `unix_seconds` of 2000-02-29 (a board whose clock reads year 00). |
| `liaison/src/time.rs:107:62` | missed | replace == with != in unix_seconds | suite aveugle | Same: only 2000-02-29 changes; missing the same test. |
| `liaison/src/time.rs:108:9` | missed | delete match arm 2 in unix_seconds | suite aveugle | February of a common year is tested only on its 29th (`None` either way); missing: 2026-02-28 reads `Some`. |
| `liaison/src/time.rs:111:18` | missed | replace > with == in unix_seconds | suite aveugle | Same guard; missing: `year2` = 99 reads `Some` and `year2` = 100 reads `None`. |
| `liaison/src/time.rs:111:18` | missed | replace > with >= in unix_seconds | suite aveugle | Same guard; missing: `year2` = 99 (2099) reads `Some`. |
| `liaison/src/time.rs:111:23` | missed | replace \|\| with && in unix_seconds | suite aveugle | Guard: fields that are not a date give `None`, so nothing false is published or propagated (doc of `unix_seconds`, CT § 5.3); no test gives a day 0 or a `year2` above 99; missing: those two cases read `None`. **#310**: nothing is propagated any more; the board's time is only published. |
| `liaison/src/time.rs:111:30` | missed | replace < with <= in unix_seconds | suite aveugle | Same guard; missing: day 1 reads `Some`. |
| `liaison/src/time.rs:111:30` | missed | replace < with == in unix_seconds | suite aveugle | Same guard; missing: day 1 reads `Some`, day 0 reads `None`. |
| `liaison/src/time.rs:114:17` | missed | replace > with >= in unix_seconds | suite aveugle | Same guard; missing: hour 23 reads `Some`. |
| `liaison/src/time.rs:114:36` | missed | replace > with == in unix_seconds | suite aveugle | Same guard; missing: minute 59 `Some`, minute 60 `None`. |
| `liaison/src/time.rs:114:36` | missed | replace > with >= in unix_seconds | suite aveugle | Same guard; missing: minute 59 reads `Some`. |
| `liaison/src/time.rs:114:41` | missed | replace \|\| with && in unix_seconds | suite aveugle | Same guard on the time of day: only `hour: 24` is tested; missing: minute 60 alone and second 60 alone read `None`. |
| `liaison/src/time.rs:114:55` | missed | replace > with == in unix_seconds | suite aveugle | Same guard; missing: second 59 `Some`, second 60 `None`. |
| `liaison/src/time.rs:114:55` | missed | replace > with >= in unix_seconds | suite aveugle | Same guard; missing: second 59 reads `Some`. |
| `liaison/src/time.rs:133:35` | missed | replace - with + in days_from_civil | suite aveugle | On the domain `yoe / 100` is 0 except in January–February 2000 (`y` = 1999, `yoe` = 399): the mutant shifts those dates by 6 days; missing: `unix_seconds` of 2000-01-01 against its known value (946 684 800). |
| `liaison/src/time.rs:145:33` | missed | replace + with - in iso8601 | suite aveugle | `doe / 36_524` is non-zero on the domain only in January–February 2000; missing the same edge test. |
| `liaison/src/time.rs:145:48` | missed | replace - with + in iso8601 | suite aveugle | `doe / 146_096` is non-zero only on 2000-02-29 (the last day of the era 1600–2000), which the mutant renders wrong; missing: `iso8601` on the edges of the domain (2000-01-01, 2000-02-29, 2000-03-01, 2099-12-31). |
| `liaison/src/time.rs:145:48` | missed | replace - with / in iso8601 | suite aveugle | Differs (and divides by `doe`, a panic on 2000-03-01) only around the start of 2000; missing the same edge test of `iso8601`. |
| `liaison/src/time.rs:146:42` | missed | replace - with + in iso8601 | suite aveugle | `yoe / 100` is non-zero on the domain only in January–February 2000 (`yoe` = 399); missing the same edge test. |
| `liaison/src/time.rs:147:23` | missed | replace + with - in iso8601 | suite aveugle | Changes the month of some days (1 May is rendered 30 April); the test renders only 14 October and 29 February; missing: a round trip `unix_seconds → iso8601` over every day of a common and a leap year. |
| `liaison/src/time.rs:149:23` | missed | replace < with <= in iso8601 | suite aveugle | Renders January as month 13; no test renders a January date (`board_utc_text`, the `system_clock` event's `utc`); missing the same round trip. **#310**: the event `system_clock` is removed; `board_utc_text` remains. |
| `liaison/src/time.rs:162:26` | missed | replace == with != in gnss_establishes | suite aveugle | Guard of CT H7 « à la maison ou parquée »: no test reads the GNSS on a parked board (`park` = 2) away from home; missing: parked with a valid fix → origin GNSS (and unparked away → not). |
| `liaison/src/time.rs:162:66` | missed | replace && with \|\| in gnss_establishes | suite aveugle | Guard of CT H7: the GNSS flags say something only at home or parked; within the 2 s after leaving home they are still up (`Command_GNSS.cpp:8, 71-81`), and the mutant takes them; missing: a reading away from home with byte 3 bits 0-2 still at 1 leaves the origin not established. |
| `liaison/src/time.rs:244:41` | missed | replace + with - in TimeKeeper::board_now | suite aveugle | Same rule (middle of the second), shifted by one second here; missing the same exact assertion on the time set. **#310**: no time is set any more; the shift bears only on `offset_ms`. |
| `liaison/src/time.rs:244:47` | missed | replace + with * in TimeKeeper::board_now | suite aveugle | The mutant drops the half second (`0.5 * 0`): the clock is set to the start of the board's second, not its middle (CT § 5.3, socket contract « L'heure »); the tests only check the Pi within 1 s of the board; missing: the time set (`PiClock::sets()`) equals the board's second + 0.5. **#310**: no time is set any more, and `PiClock::sets()` is removed; the half second bears only on `offset_ms`. |
| `liaison/src/time.rs:244:47` | missed | replace + with - in TimeKeeper::board_now | équivalente | `board_now` is only called with the instant of the reading just taken (`opening`, `reading` → `take_reading`, `agrees`, `propagate`, all with the same `at`), so « the time since the reading » is always 0 and its sign changes nothing; the term is dead today though the socket contract (« L'heure ») names it — whether to remove it or to call it away from a reading is the architect's. **#310**: `propagate` is removed; `board_now` is called from `take_reading` and `agrees` only. |
| `liaison/src/time.rs:251:36` | missed | replace - with / in TimeKeeper::take_reading | suite aveugle | Same: the value of `offset_ms` is untested. |
| `liaison/src/time.rs:251:41` | missed | replace * with + in TimeKeeper::take_reading | suite aveugle | The published distance `system_clock.offset_ms` between readings is only checked as « ≤ 1000 » once, right after a setting; missing: with setting off and the Pi a known distance away (the bench's −86 400 s), `offset_ms` equals it. **#310**: the setting is removed (« after a setting », `setting off`). |
| `liaison/src/time.rs:251:41` | missed | replace * with / in TimeKeeper::take_reading | suite aveugle | Same: the value of `offset_ms` is untested. |
| `liaison/src/time.rs:279:36` | missed | replace && with \|\| in TimeKeeper::opening | suite aveugle | Guard of proposition 1 (a time **and** a date since the board's last start): only `manual()` is tested with a time alone; missing: a time alone relayed, then a reopening (session lost, board not restarted) → origin still not established. |
| `liaison/src/time.rs:377:32` | missed | replace - with + in TimeKeeper::propagate | suite aveugle | Guard « réglée seulement si elle s'en écarte de plus d'une seconde » (socket contract « L'heure »): the mutant always sets; no test asserts that a clock already within `clock_tolerance` is left alone; missing: the restart of `deg_s63_demon_redemarre_hors_de_la_maison` (clocks agreeing) adds no entry to `PiClock::sets()`. **Removed by #310**: `TimeKeeper::propagate` and `PiClock::sets()`; nothing is set any more. |
| `liaison/src/time.rs:378:37` | missed | replace * with + in TimeKeeper::propagate | suite aveugle | `offset_ms` when nothing is set (clocks agreeing, or setting off) is untested; missing the `offset_ms` value test above. **Removed by #310**: `TimeKeeper::propagate`; `offset_ms` is computed in `take_reading` alone. |
| `liaison/src/time.rs:378:37` | missed | replace * with / in TimeKeeper::propagate | suite aveugle | Same: the published `offset_ms` value is untested. **Removed by #310**: `TimeKeeper::propagate`; `offset_ms` is computed in `take_reading` alone. |
| `liaison/src/time.rs:379:41` | missed | replace \|\| with && in TimeKeeper::propagate | suite aveugle | Two guards of the socket contract « L'heure » (no setting within a second; no setting without `--set-system-clock`); no test plays `setting: false` (the bench's `PiClock` sets whatever it is told); missing: setting off and the Pi a day away → no entry in `sets()`, the distance published, and the agreeing case above. **Removed by #310**: `TimeKeeper::propagate`, `setting` and `--set-system-clock`. |

#### `4_Firmware/liaison/src/wire.rs`

| location | outcome | mutation | class | reason |
|---|---|---|---|---|
| `liaison/src/wire.rs:166:5` | missed | replace set_raw -> io::Result<()> with Ok(()) | suite aveugle | The serial port raw 8N1 at 57 600, no flow control (CT H2): `deg_s33_tampon_d_emission_jamais_vide` opens a pty as a serial port but only checks what the liaison writes; missing: the termios read back after opening, and a reply without `\n` reaching the liaison (canonical mode would hold it). |
| `liaison/src/wire.rs:169:21` | missed | replace \|= with &= in set_raw | suite aveugle | Would clear every control mode but CLOCAL/CREAD (CS8 among them): the same missing test, the termios read back (CT H2). |
| `liaison/src/wire.rs:169:45` | missed | replace \| with & in set_raw | suite aveugle | CLOCAL and CREAD would not be set: missing the termios read back on a device where they are not set beforehand (CT H2). |
| `liaison/src/wire.rs:169:45` | missed | replace \| with ^ in set_raw | équivalente | CLOCAL and CREAD are distinct bits: `^` and `\|` give the same mask. |
| `liaison/src/wire.rs:170:45` | missed | replace \| with & in set_raw | suite aveugle | CSTOPB would no longer be cleared (`CSTOPB & PARENB` = 0): missing a test on a device set to two stop bits beforehand (CT H2, 8N1). |
| `liaison/src/wire.rs:170:45` | missed | replace \| with ^ in set_raw | équivalente | Distinct bits: `^` and `\|` give the same mask. |
| `liaison/src/wire.rs:170:68` | missed | replace \| with & in set_raw | suite aveugle | CRTSCTS would no longer be cleared (`PARENB & CRTSCTS` = 0; `make_raw` does not clear it): missing a test on a device with hardware flow control set beforehand (CT H2, no flow control). |
| `liaison/src/wire.rs:170:68` | missed | replace \| with ^ in set_raw | équivalente | CSTOPB, PARENB and CRTSCTS are distinct bits: `^` and `\|` give the same mask. |
| `liaison/src/wire.rs:217:27` | missed | replace match guard e.kind() == io::ErrorKind::Interrupted with false in <impl Wire for FdWire>::read | suite aveugle | An `Interrupted` read would break the line and lose the session: no test of an interrupted read on `FdWire` (probable: only reachable with a signal). |
| `liaison/src/wire.rs:217:27` | missed | replace match guard e.kind() == io::ErrorKind::Interrupted with true in <impl Wire for FdWire>::read | suite aveugle | A read error of the real line (EIO: a USB serial adapter unplugged, S01/S56) would loop forever instead of breaking the line: no test makes `FdWire::read` fail other than by EOF. |
| `liaison/src/wire.rs:217:36` | missed | replace == with != in <impl Wire for FdWire>::read | suite aveugle | Swaps the two error paths of the real line's read: no test of a read error other than EOF, nor of an interrupted read (S01/S56). |
| `liaison/src/wire.rs:227:9` | missed | replace <impl Wire for FdWire>::sleep_until with () | suite aveugle | The wait of a broken real line before its reopening: a no-op turns it into a busy loop (all the Pi's CPU) that no test sees; the broken line is only tested on the test wire, never on `FdWire`. |
| `liaison/src/wire.rs:231:9` | missed | replace <impl Wire for FdWire>::reopen -> io::Result<()> with Ok(()) | suite aveugle | The real line would never be opened again after its loss (cable unplugged and back, S01/S56): no test closes `FdWire`'s line and checks the next opening reconnects. |

#### What closed the 125 survivors of run 2199 (#252)

Run 2199 (commit `4fb7dc17`) left 151 missed outside `bin/cyclops-liaison.rs`, `wire.rs` and `time.rs`:
6 `inutile`, 130 `suite aveugle`, 15 `équivalente`. Each `inutile` is removed, each `suite
aveugle` caught but 11 (above: the rest admitted of `relay.rs` and `server.rs`), and the 15
`équivalente` stay, none shown observable. By what (the locations are those of `4fb7dc17`; the
tests are in `liaison/tests/` unless a module is named; « published » means read back as a client
of the socket reads it, `Bench::published` or a subscriber's events):

| survivors of run 2199 | class then | closed by |
|---|---|---|
| `server.rs:99:9` (×2), `99:42`, `99:52`, `99:55`: `Server::connected` | inutile | removed (no caller in the workspace, checked again) |
| `rate.rs:237:9`: `RateKeeper::last_posed` | inutile | removed (no caller; its second mutant, caught, goes with it) |
| `engine.rs:114:9` (×2), `115:41` (×2): `Failure::describe` | suite aveugle | `deg_s02_les_echanges_echoues_disent_pas_de_reponse` (« no reply », the loss's `last`), `deg_s04_une_reponse_incomplete_est_dite_avec_ses_octets` (« an incomplete reply » and its 136 bytes) |
| `engine.rs:998:27`: `exchanges.failed` | suite aveugle | `deg_s02_les_echanges_echoues_disent_pas_de_reponse`: published, three more |
| `engine.rs:257:25`, `258:13`: `next_tick` | suite aveugle | `socket.rs::the_publication_keeps_its_cadence`: a service every 40 ms, a state every 100 ms, 98 to 102 in ten seconds (the cadence that slides loses one in six) |
| `engine.rs:374:43`: `Liaison::run` | suite aveugle | `socket.rs::the_binarys_loop_runs_on_a_young_clock`: the binary's loop on a thread, the board's clock under an hour, the session published on the socket; the test stops it by its line's clock |
| `engine.rs:514:24`: `wait` | suite aveugle | `socket.rs::a_request_to_an_idle_loop_starts_within_a_slice`: written from inside the loop's wait (`Bench::on_quiet_read`), `waited_ns` ≤ ‹tranche de service› |
| `engine.rs:525:20`: the freeze's bound | suite aveugle | `deg_s34_le_gel_commence_au_dela_du_seuil`: frozen exactly ‹gel›, nothing said; 1 ms more, said with its gap |
| `engine.rs:599:40`: `inbound` | suite aveugle | `une_requete_pendant_l_ouverture_attend_sa_fin`: a request written in the opening's wait for the residue, served once the session opens |
| `engine.rs:693:17`, `712:9` (×2): `serialization.queued`, `queue_full` | suite aveugle | `socket.rs::the_queue_is_bounded_and_its_length_published`: 34 requests at once, the two beyond ‹queue› refused `queue_full` « 32 requests wait already », `queued` published 32, then less as they are served, then 0 |
| `engine.rs:700:17`, `701:21`, `720:9` (×2); `handset.rs:158:25`: `relay.wait` | suite aveugle | `relay.rs::the_handsets_frames_waiting_are_published`: eight frames at once, `relay.wait.queued` 8 then less, `total_wait_ns` above `max_wait_ns` |
| `engine.rs:930:49` (×2): `max_drain` | suite aveugle | `deg_s13_une_ligne_qui_ne_se_tait_jamais`: a byte every 5 ms (`Bench::noise`), the frame written past `max_drain`, within a ‹silence› after it (S13, B3) |
| `engine.rs:980:32` (×2): `max_reply` | suite aveugle | `une_reponse_a_la_longueur_de_sa_forme_est_lue_jusqu_a_son_diese`: `:GXrg#` answered `yy#`, judged on its form, its `#` not left as unexpected bytes (D3) |
| `engine.rs:1047:9`: `line_lost` | suite aveugle | `deg_s56_la_ligne_perdue_pendant_l_attente`: every read failing while the loop waits (`Bench::fail_reads`): the session lost « the line: device gone », no exchange said failed, the line opened again (S56, D4) |
| `engine.rs:1192:9`: `refuse_queue` | suite aveugle | `deg_s03_les_requetes_en_attente_sont_refusees_a_la_perte`: four requests, the fourth refused `mount_mute` « not run », without `waited_ns` |
| `engine.rs:1248:40`: the openings' pacing | suite aveugle | `deg_s01_les_ouvertures_sont_espacees`: ‹période de reprise› at 5 s, four or five openings in 20 s (S01) |
| `engine.rs:1273:35`: the residue's wait | suite aveugle | `deg_s10_le_residu_en_deux_morceaux_est_entier`: `1.6.` then `11#` 200 ms later (`Bench::inject_after`), one residue `1.6.11#`, no unexpected bytes (CT § 2.6, F6) |
| `engine.rs:1343:38` (×2): `encoder_sync_mode` | suite aveugle | `deg_s16_le_mode_de_recalage_lu_a_l_ouverture_est_publie`: `:SXEO,2#`, published 2, H6 holding |
| `engine.rs:1350:33`; `ops.rs:293:29`: the longitude's sign | suite aveugle | `deg_s18_la_longitude_du_site_est_publiee_est_positive`: `+002*30:00` published −2.5° east, at the opening and by `mount.read_site` |
| `engine.rs:1405:33`, `1406:36`: the cadences after the opening | suite aveugle | `apres_l_ouverture_la_lecture_et_la_relecture_attendent_leur_periode`: the first `:GXAS#` a ‹lecture de l'état› after `:Ggf#`, the re-reading of a broken H5 a ‹période de reprise› after it (the writes timed) |
| `engine.rs:1468:25`: `serialization.total_wait_ns` | suite aveugle | `socket.rs::the_wait_behind_the_line_is_measured_and_published`: the total equal to the waits summed |
| `engine.rs:1539:56`: H1 in session | suite aveugle | `deg_s12_une_autre_version_lue_en_session_rompt_h1`: `:GVN#` answering `1.6.13#`, `mount.identify`, H1 published broken (A5) |
| `engine.rs:1587:9` (×2): the re-read dates | suite aveugle | `socket.rs::the_settings_and_the_site_read_again_say_when`: their `read_at_ns` published, after the opening's, at the request |
| `handset.rs:138:18`, `139:52`, `141:28`: `relay_delay` | suite aveugle | `relay.rs::each_relayed_frame_has_its_delay` (a reading 45 ms late relayed, `:GXAS#` 70 ms late relayed, a command 50 ms late lost), `relay.rs::a_relayed_gxas_gets_the_longer_of_its_two_delays` (‹délai(c)› 50 ms: 90 ms late relayed) |
| `handset.rs:165:58`: 27 bytes | suite aveugle | `relay.rs::a_frame_of_27_bytes_passes`: on the line, nothing stopped (CT § 2.1) |
| `handset.rs:220:46` (×2): proposition 3, the state unread | suite aveugle | `relay.rs::proposition_03_a_goto_is_not_sent_when_the_state_cannot_be_read`: `:MS#` not sent, `relay_stopped` said, `relay.stopped` published 1 |
| `handset.rs:278:46`: the identification | suite aveugle | `relay.rs::deg_s58_gvp_seul_n_identifie_pas` (S58) |
| `handset.rs:292:51`, `297:16`: the restart's guard | suite aveugle | `relay.rs::deg_s57_une_trame_de_redemarrage_refusee_garde_la_session` (`:S!9#` answered `0`: the session kept, the gesture `restart` relayed, refused, no detail of a restart); `deg_s57_reglage_relaye_redemarre_la_carte` now reads the gesture of the restart that lost the session |
| `handset.rs:356:28`, `360:28`: the re-readings after a relayed frame | suite aveugle | `relay.rs::a_relayed_frame_has_read_again_only_what_it_changes`: `:GVP#` alone on the line; after `:Te#` the settings and the site, not the model (CT § 0) |
| `handset.rs:414:20`, `418:46`: `:Q#` during a move | suite aveugle | `relay.rs::a_q_during_a_move_by_hand_is_a_release_then_a_reframe`: the guiding held at « buttons » for the reading after `:Q#`, then a reframe, frame `:Q#`, directions `["n"]` (CT § 13.2) |
| `handset.rs:447:21`: a refused goto | suite aveugle | `relay.rs::a_goto_the_board_refuses_is_relayed` (below the horizon: `relayed`, `accepted` false) |
| `handset.rs:497:26` (×2), `498:21`, `498:71`, `499:21`, `499:47`: `accepted` | suite aveugle | `relay.rs::a_relayed_gesture_says_whether_it_was_accepted`: `:Te#` `1` true, `:CM#` `N/A#` true, a reply lost null |
| `handset.rs:515:74`; `lane.rs:31:13`, `51:9` (×2); `handset.rs:791:5` (×3): the moves per axis, `s`, the directions | suite aveugle | `relay.rs::proposition_10_a_move_per_axis_and_the_stop_line_of_the_one_left`: `:Mn#`, `:Me#`, `:Ms#` published `["e", "s"]`, `:Qe#` leaves `["s"]`, the stop line sends `:Qs#` alone and says `directions: ["s"]` |
| `handset.rs:578:40`: `:AA#` on an aligned board | suite aveugle | `relay.rs::deg_s19_une_seance_aa_sur_une_carte_deja_alignee_attend_ses_syncs` |
| `handset.rs:611:9`: `release_unread` | suite aveugle | `relay.rs::a_release_whose_guiding_stays_up_is_said` (`nothing`, `stopped` false; socket contract § 10.5) |
| `handset.rs:626:9`: `session_lost_for_the_relay` | suite aveugle | `relay.rs::deg_s56_la_ligne_d_arret_est_interrompue_par_la_perte` (`move_stop` `interrupted`) |
| `handset.rs:635:9`: `board_restarted_for_the_relay` | suite aveugle | `relay.rs::deg_s57_la_carte_redemarree_leve_les_suspensions_de_la_raquette`: `:AA#` and `:SmE#` released `board_restarted` |
| `handset.rs:740:39`: the stop line's reading failed | suite aveugle | `relay.rs::the_stop_line_whose_reading_fails_reads_again_a_period_later`: its reply spoilt once, no round sent at once |
| `handset.rs:759:43`: the delay after `:Q#` | suite aveugle | `relay.rs::the_stop_line_waits_its_delay_after_q`: the guiding held for two readings after `:Q#`, then read at 0: `stopped`, `stop_all` true |
| `engine/rate.rs:116:40`: ‹fraîcheur› | suite aveugle | `deg_s76_l_annulation_juge_sur_une_lecture_fraiche`: a reading older than ‹fraîcheur› read again, another client's offset left (`sent` false); a fresh one trusted, the cancellation's frames first |
| `engine/rate.rs:392:25`: the opening without the mark | suite aveugle | `deg_s87_sans_marque_la_carte_redemarree_laisse_le_bail_a_son_terme` (no `rate_offset_changed`, the lease published running) |
| `frame.rs:228:85`; `frame.rs:266:25` | suite aveugle | `frame::tests::replies_are_checked_against_their_form`: a product or a version with 0x01 or 0x7f refused; a minute of `:Ggf#` with a letter refused |
| `gesture.rs:81:9`, `137:56` | suite aveugle | `gesture::tests::each_path_of_ct_13_2_has_its_gesture`: `:CS#` is `sync`; `:EAx#` and `:$X#` are `settings` |
| `gxas.rs:35:9`: the invalid packet's text | suite aveugle | `deg_s07_la_somme_fausse_est_dite` (`detail` « :GXAS# checksum wrong ») |
| `gxas.rs:89:47`: the domains' tops | suite aveugle | `gxas::tests::a_field_at_the_top_of_its_domain_is_plausible` |
| `gxas.rs:103:9` (×3), `122:24`, `122:29` (×2), `125:30` (×2), `199:26`: `stored_rates`, `park`, `guide_rate`, F4 parked | suite aveugle | `les_champs_du_paquet_parque_sont_publies`: a packet parked away from home, guide rate 5, stored rates 123 456 and −7: published as such, the reboot state true; neither at home nor parked: false. **`guide_rate` and `stored_rates`: aucun lecteur nommé** — the socket contract names them only within `mount.status` « décodé en entier », CT § 5.3 marks them unused by Cyclops, and no client of the repository reads the socket; tested all the same |
| `lx200.rs:61:17`, `65:34`, `67:34`, `67:61`, `84:17`, `85:17`, `86:17`, `100:17`, `112:17`, `114:17` | suite aveugle | `lx200::tests::the_forms_are_upstreams`: a frame of each family the table does not know is `Invalid` (`:Dx#`, `:EMx#`, `:EXS#`, `:EX1#`, `:EW2#`, `:gx#`, `:Gx#`, `:hx#`, `:Sx#`, `:Wx#`, `:$x#`), `:EW0#` `ShortBool` |
| `rate.rs:140:9`: `note` | suite aveugle | `deg_s85_l_annulation_a_l_ouverture_qui_echoue_publie_la_lecture_de_l_ouverture`: the line cut at the opening's `:SXRr` (a trigger), `rate_offset.readback` published, the opening's reading |
| `rate.rs:200:9`: `board_restarted` | suite aveugle | `deg_s87_apres_le_redemarrage_les_valeurs_de_cyclops_posees_par_un_autre_sont_d_un_autre` (published `other`) |
| `rate.rs:211:27` (×2), `211:36`: the mark's removal | suite aveugle | `la_marque_deja_effacee_n_est_pas_une_erreur` (`mark_error` null), `la_marque_qu_on_ne_peut_effacer_est_dite` (a directory in its place: `mark_error` said; a directory, not a permission, which root would pass) |
| `relay.rs:209:41`, `214:42`: `relay_pending` | suite aveugle | `relay.rs::a_handset_that_does_not_wait_fills_the_queue_no_further_than_its_bound`: twelve frames of 512 bytes, one per read, `relay.wait.queued` published 8 |
| `relay.rs:221:31`; `server.rs:215:27`: a reset read | suite aveugle | `reset.rs::a_connection_reset_is_gone_in_the_turn_that_reads_it`: a client of the socket and the hand controller closing with bytes unread, gone in the state of the turn that reads the reset |
| `server.rs:73:23`: the socket's path | suite aveugle | `server::tests::a_path_that_cannot_be_taken_over_is_reported_as_it_is` (a directory: `IsADirectory`, not « address in use ») |
| `server.rs:94:9` (×2), `94:40`: `clients` | suite aveugle | `socket.rs::the_state_counts_the_clients_connected` (3, then 2, published) |
| `server.rs:160:62`, `168:62`: the subscription | suite aveugle | `socket.rs::a_client_gets_only_what_it_subscribed_to` |
| `server.rs:239:25`: after an incompatible `hello` | suite aveugle | `socket.rs::an_incompatible_hello_closes_before_the_line_behind_it` (the goodbye alone) |
| `server.rs:298:21` … `303:21` (6): the kinds a client may not send | suite aveugle | `socket.rs::a_message_a_client_does_not_send_is_refused_by_its_kind` |

K4's tests read `rate_offset` through `Liaison::state`; they read it now as published (the brief of
#252), the mark at a run's start from the first state published, before the opening.

#### What closed the 42 timeouts of run 2036 (#213)

The 42 timeouts of run 2036, played again on `main` at `3ebac67` (#215 merged, #213's bounds not
yet; on the pod, `cargo-mutants -F` on their 42 mutations, which also takes eleven namesakes at
other lines, the tool's delay 36 s; run 2163 on the runner, whose log kept only part of its lists,
agrees where it shows them) and at #213's head (the pod's pass of its delivered tree, the named
failure read in each mutant's log; run 2199 counts every one caught; so does run 2295). « 2036 » is the location at `b6268f51`, « head »
at `4fb7dc17` (#213: `server.rs` five lines lower than at #252's). The 7 of group 2 (the reconciliation) are the rows `engine.rs:704` to `806`: three closed by
#215, two removed with the code #215 rewrote, two by the bound in real time.

| run 2036 | mutation | on `main` at `3ebac67` | at the head | closed by |
|---|---|---|---|---|
| `engine.rs:324:9` | replace Liaison<W, C>::run_for with () | timeout | `engine.rs:360:9`, caught | the real-time bound: `an_exchange_is_bounded_on_a_mute_board` fails, « not ended within 10s of real time » (`real_time::bounded`) |
| `engine.rs:324:37` | replace + with - in Liaison<W, C>::run_for | timeout | `engine.rs:360:37`, caught | the real-time bound: `an_exchange_is_bounded_on_a_mute_board` fails, « not ended within 10s of real time » (`real_time::bounded`) |
| `engine.rs:330:9` | replace Liaison<W, C>::run_until with () | timeout | `engine.rs:366:9`, caught | the real-time bound: `an_exchange_is_bounded_on_a_mute_board` fails, « not ended within 10s of real time » (`real_time::bounded`) |
| `engine.rs:330:31` | replace < with == in Liaison<W, C>::run_until | timeout | `engine.rs:366:31`, caught | the real-time bound: `an_exchange_is_bounded_on_a_line_that_pollutes_every_reply` fails, « not ended within 10s of real time » (`real_time::bounded`) |
| `engine.rs:330:31` | replace < with > in Liaison<W, C>::run_until | timeout | `engine.rs:366:31`, caught | the real-time bound: `an_exchange_is_bounded_on_a_line_that_pollutes_every_reply` fails, « not ended within 10s of real time » (`real_time::bounded`) |
| `engine.rs:330:31` | replace < with <= in Liaison<W, C>::run_until | timeout | `engine.rs:366:31`, caught | the real-time bound: `deg_s06_octets_orphelins` stops its binary, « no progress for 10s of real time » (the bench's `Watchdog`) |
| `engine.rs:344:9` | replace Liaison<W, C>::now -> Duration with Default::default() | timeout | `engine.rs:380:9`, caught | the real-time bound: `an_exchange_is_bounded_on_a_line_that_pollutes_every_reply` fails, « not ended within 10s of real time » (`real_time::bounded`) |
| `engine.rs:349:9` | replace Liaison<W, C>::step with () | timeout | `engine.rs:385:9`, caught | the real-time bound: `an_exchange_is_bounded_on_a_line_that_pollutes_every_reply` fails, « not ended within 10s of real time » (`real_time::bounded`) |
| `engine.rs:354:12` | delete ! in Liaison<W, C>::step | timeout | `engine.rs:390:12`, caught | the real-time bound: `an_exchange_is_bounded_on_a_line_that_pollutes_every_reply` fails, « not ended within 10s of real time » (`real_time::bounded`) |
| `engine.rs:359:20` | replace >= with < in Liaison<W, C>::step | timeout | `engine.rs:395:20`, caught | the real-time bound: `an_exchange_is_bounded_on_a_mute_board` fails, « not ended within 10s of real time » (`real_time::bounded`) |
| `engine.rs:359:44` | delete ! in Liaison<W, C>::step | timeout | `engine.rs:395:44`, caught | the real-time bound: `an_exchange_is_bounded_on_a_mute_board` fails, « not ended within 10s of real time » (`real_time::bounded`) |
| `engine.rs:365:31` | replace \|\| with && in Liaison<W, C>::step | timeout | `engine.rs:401:31`, caught | the real-time bound: `an_exchange_is_bounded_on_a_mute_board` fails, « not ended within 10s of real time » (`real_time::bounded`) |
| `engine.rs:365:38` | replace >= with < in Liaison<W, C>::step | timeout | `engine.rs:401:38`, caught | the real-time bound: `deg_s11_redemarrage_carte_hors_sequence` stops its binary, « no progress for 10s of real time » (the bench's `Watchdog`) |
| `engine.rs:387:44` | replace >= with < in Liaison<W, C>::step | timeout | `engine.rs:429:44`, caught | the real-time bound: `deg_s16_mode_recalage_a_l_ouverture` stops its binary, « no progress for 10s of real time » (the bench's `Watchdog`) |
| `engine.rs:427:9` | replace Liaison<W, C>::wait -> io::Result<Vec<u8>> with Ok(vec![]) | timeout | `engine.rs:496:9`, caught | the real-time bound: `an_exchange_is_bounded_on_a_line_that_pollutes_every_reply` fails, « not ended within 10s of real time » (`real_time::bounded`) |
| `engine.rs:427:9` | replace Liaison<W, C>::wait -> io::Result<Vec<u8>> with Ok(vec![0]) | timeout | `engine.rs:496:9`, caught | the real-time bound: `an_exchange_is_bounded_on_a_line_that_pollutes_every_reply` fails, « not ended within 10s of real time » (`real_time::bounded`) |
| `engine.rs:427:9` | replace Liaison<W, C>::wait -> io::Result<Vec<u8>> with Ok(vec![1]) | timeout | `engine.rs:496:9`, caught | the real-time bound: `an_exchange_is_bounded_on_a_mute_board` fails, « not ended within 10s of real time » (`real_time::bounded`) |
| `engine.rs:429:20` | replace >= with < in Liaison<W, C>::wait | timeout | `engine.rs:498:20`, caught | the real-time bound: `an_exchange_is_bounded_on_a_line_that_pollutes_every_reply` fails, « not ended within 10s of real time » (`real_time::bounded`) |
| `engine.rs:432:30` | replace + with - in Liaison<W, C>::wait | timeout | `engine.rs:504:30`, caught | the real-time bound: `an_exchange_is_bounded_on_a_mute_board` fails, « not ended within 10s of real time » (`real_time::bounded`) |
| `engine.rs:704:25` | replace == with != in Liaison<W, C>::out_frame | timeout | `engine.rs:793:25`, caught | the real-time bound: `deg_s06_octets_orphelins` stops its binary, « no progress for 10s of real time » (the bench's `Watchdog`) |
| `engine.rs:720:16` | delete ! in Liaison<W, C>::exchange_out | no such mutant | — | **#215**: `exchange_out` rewritten, the `!` gone (`if drained.is_empty()`, `if extra.is_empty()` and their branches), no mutant left there |
| `engine.rs:723:47` | replace && with \|\| in Liaison<W, C>::exchange_out | timeout | `engine.rs:842:47`, caught | the real-time bound: `an_exchange_is_bounded_on_a_line_that_pollutes_every_reply` fails, « not ended within 10s of real time » (`real_time::bounded`) |
| `engine.rs:741:24` | delete ! in Liaison<W, C>::exchange_out | no such mutant | — | **#215**: `exchange_out` rewritten, the `!` gone (`if drained.is_empty()`, `if extra.is_empty()` and their branches), no mutant left there |
| `engine.rs:761:9` | replace Liaison<W, C>::silence -> Result<Vec<u8>, Failure> with Ok(vec![0]) | caught | `engine.rs:919:9`, caught: `an_exchange_is_bounded_on_a_line_that_pollutes_every_reply` | **#215**: the exchange bounded (the polluted exchange counts among the failures in a row, the session lost at ‹N échecs›): the mutant fails a test of its own accord |
| `engine.rs:761:9` | replace Liaison<W, C>::silence -> Result<Vec<u8>, Failure> with Ok(vec![1]) | caught | `engine.rs:919:9`, caught: `an_exchange_is_bounded_on_a_mute_board` | **#215**: the exchange bounded (the polluted exchange counts among the failures in a row, the session lost at ‹N échecs›): the mutant fails a test of its own accord |
| `engine.rs:806:47` | replace + with * in Liaison<W, C>::read_reply | caught | `engine.rs:978:47`, caught: `an_exchange_is_bounded_on_a_line_that_pollutes_every_reply` | **#215**: the exchange bounded (the polluted exchange counts among the failures in a row, the session lost at ‹N échecs›): the mutant fails a test of its own accord |
| `engine.rs:993:9` | replace Liaison<W, C>::recheck with () | timeout | `engine.rs:1174:9`, caught | the real-time bound: `deg_s15_refraction_a_l_ouverture` stops its binary, « no progress for 10s of real time » (the bench's `Watchdog`) |
| `engine.rs:1059:9` | replace Liaison<W, C>::open with () | timeout | `engine.rs:1240:9`, caught | the real-time bound: `an_exchange_is_bounded_on_a_line_that_pollutes_every_reply` fails, « not ended within 10s of real time » (`real_time::bounded`) |
| `engine.rs:1065:9` | replace Liaison<W, C>::try_open with () | timeout | `engine.rs:1246:9`, caught | the real-time bound: `an_exchange_is_bounded_on_a_mute_board` fails, « not ended within 10s of real time » (`real_time::bounded`) |
| `engine.rs:1087:30` | replace match guard bytes.is_empty() with false in Liaison<W, C>::try_open | missed | `engine.rs:1268:30`, missed (équivalente) | **#159**: past `until`, the residue's loop leaves; the mutant no longer hangs and changes nothing ([row](#4_firmwareliaisonsrcenginers)) |
| `engine.rs:1245:9` | replace Liaison<W, C>::poll with () | timeout | `engine.rs:1437:9`, caught | the real-time bound: `an_exchange_is_bounded_on_a_mute_board` fails, « not ended within 10s of real time » (`real_time::bounded`) |
| `relay.rs:197:27` | replace match guard e.kind() == io::ErrorKind::Interrupted with true in Relay::poll | timeout | `relay.rs:197:27`, caught | the real-time bound: `a_service_turn_gives_the_hand_back` fails, « not ended within 10s of real time » (`real_time::bounded`) |
| `relay.rs:197:36` | replace == with != in Relay::poll | timeout | `relay.rs:197:36`, caught | the real-time bound: `a_service_turn_gives_the_hand_back` fails, « not ended within 10s of real time » (`real_time::bounded`) |
| `relay.rs:209:25` | replace && with \|\| in Relay::read_connection | timeout | `relay.rs:209:25`, caught | the real-time bound: `one_connection_at_a_time` fails, « not ended within 10s of real time » (`real_time::bounded`) |
| `server.rs:121:27` | replace match guard e.kind() == io::ErrorKind::Interrupted with true in Server::poll | timeout | `server.rs:128:27`, caught | the real-time bound: `an_exchange_is_bounded_on_a_mute_board` fails, « not ended within 10s of real time » (`real_time::bounded`) |
| `server.rs:121:36` | replace == with != in Server::poll | timeout | `server.rs:128:36`, caught | the real-time bound: `an_exchange_is_bounded_on_a_mute_board` fails, « not ended within 10s of real time » (`real_time::bounded`) |
| `wire.rs:104:9` | replace Stream::write_all -> io::Result<()> with Ok(()) | timeout | `wire.rs:106:9`, caught | the real-time bound: `a_unix_line_reads_what_comes_and_times_out_on_silence` fails, « not ended within 10s of real time » (`real_time::bounded`) **#310**: the Unix line is removed; the test is now `a_tcp_line_reads_what_comes_and_times_out_on_silence`. |
| `wire.rs:179:9` | replace <impl Wire for FdWire>::write -> io::Result<()> with Ok(()) | timeout | `wire.rs:181:9`, caught | the real-time bound: `a_unix_line_reads_what_comes_and_times_out_on_silence` fails, « not ended within 10s of real time » (`real_time::bounded`) **#310**: the Unix line is removed; the test is now `a_tcp_line_reads_what_comes_and_times_out_on_silence`. |
| `wire.rs:187:9` | replace <impl Wire for FdWire>::read -> io::Result<Vec<u8>> with Ok(vec![]) | timeout | `wire.rs:189:9`, caught | the real-time bound: `a_unix_line_reads_what_comes_and_times_out_on_silence` fails, « not ended within 10s of real time » (`real_time::bounded`) **#310**: the Unix line is removed; the test is now `a_tcp_line_reads_what_comes_and_times_out_on_silence`. |
| `wire.rs:202:22` | replace == with != in <impl Wire for FdWire>::read | timeout | `wire.rs:204:22`, caught | the real-time bound: `a_unix_line_reads_what_comes_and_times_out_on_silence` fails, « not ended within 10s of real time » (`real_time::bounded`) **#310**: the Unix line is removed; the test is now `a_tcp_line_reads_what_comes_and_times_out_on_silence`. |
| `engine/handset.rs:669:9` | replace Liaison<W, C>::check_orphan with () | timeout | `engine/handset.rs:669:9`, caught | the real-time bound: `deg_s62_deplacement_orphelin_a_l_ouverture` stops its binary, « no progress for 10s of real time » (the bench's `Watchdog`) |
| `engine/handset.rs:738:9` | replace Liaison<W, C>::advance_stop_line with () | timeout | `engine/handset.rs:738:9`, caught | the real-time bound: `the_stop_line_ends_with_q_when_no_goto_is_read` stops its binary, « no progress for 10s of real time » (the bench's `Watchdog`) |
Of the 36 that still hang on `main`, the bound that names them is the first to fire: a unit test
under `bounded` when the hang reaches the liaison's loop before any integration test (the lib's
binary runs first, and `cargo test` stops at the first binary that fails), the bench's watchdog
otherwise. The server's accept (`server.rs:121` in 2036) hangs `Liaison::service`, which #215's
tests reach first; the service turn's test fails beside them (« not ended within 10s »).

#### The missed of run 2036 now caught

Eight survivors of run 2036 are caught at the head, by tests added since — none by #213:

| survivors of run 2036 | class then | caught by |
|---|---|---|
| `engine.rs:1066:29` (`+=`→`*=`): `exchanges.openings` | suite aveugle | `ligne_qui_pollue_chaque_reponse_perd_la_session` (#215), which reads the openings |
| `frame.rs:109:13`: the arm `Frame::Gxas` of `Frame::delay` | suite aveugle | #215's `engine::bound` tests: they assert the defaults' bound of an exchange, 46 200 ms, which counts ‹délai(:GXAS#)› (80 ms) |
| `gxas.rs:121:33`, `121:38` (×2): `tracking_mode` | suite aveugle | `deg_s74_mode_relu` (K4, #163) |
| `gxas.rs:136:41`, `136:46` (×2): `tracking_compensation` | suite aveugle | `deg_s72_sxrd_refuse_sur_equatoriale` (K4, #163) |

### lx200

Played at `4ee21637ff5e993ab96b951eeec86706455279e2` (#167, run 2057), after the survivors of run 2036 were closed. **2
survivors, no timeout**, both kept on purpose:

#### `4_Firmware/lx200/src/codec.rs`

| location | outcome | mutation | class | reason |
|---|---|---|---|---|
| `lx200/src/codec.rs:264:23` | missed | replace != with == in double_to_hms | équivalente | Re-read for #167, it holds for every input, not only at a resolution: `m1 ≠ 0 ∨ h1 ≠ 0` is always true (f1 = \|f\| + 0.000139 > 0, so h1 ≥ 1 or m1 = 60·f1 ≥ 0.0083), so whether the first term is `s1 ≠ 0` or `s1 = 0` the disjunction is true, and the sign depends on `f < 0` alone. Nothing the socket, the journal or the binary shows can differ. The condition is upstream's `doubleToHms`, kept as written (faithful port). |

#### `4_Firmware/lx200/src/journal.rs`

| location | outcome | mutation | class | reason |
|---|---|---|---|---|
| `lx200/src/journal.rs:68:19` | missed | delete - in system_unix_now | suite aveugle | The branch of a system clock set before 1970 (its sign). **Left open on purpose** (the architect's arbitrage of 2026-10-18, « le reste admis »): only an injectable clock in `system_unix_now` would make it testable, a change of production for a branch the product never reaches; the guard stays, it is not removed because no test sees it. |

#### What closed the 126 survivors of run 2036

Run 2036 (commit `b6268f51`) left 122 missed and 4 timeouts in lx200. Each is now caught, but
the two above; by what:

| survivors of run 2036 | class then | closed by |
|---|---|---|
| `server.rs:282:9`, `287:9` (×2): `Session::client`, `Session::high_precision` | inutile | removed (the fields stay, read inside the session) |
| `codec.rs:63:11`; `journal.rs:94:15`, `103:19`, `107:11` | timeout | the codec's and the journal reader's unit tests run under 10 s of real time (`bounded`, in each test module): the hang is a named failure |
| `astro.rs:45:9` … `53:37` (12): `separation_arcsec` | suite aveugle | `astro::tests::separations_of_exact_geometry`: the pole and the equator (324 000″), two points of the equator, of a meridian, opposite points. **Since #284** the function is test code, the tests' oracle (`tests/common/mod.rs`, `Separation`), and its test moved with it (`sequences.rs::separations_of_exact_geometry`): these mutants are no longer in `src/` |
| `astro.rs:61:17`, `62:44`; `70:10`, `70:22` (6): `offset_arcsec`, `wrap180` | suite aveugle | `an_offset_is_the_difference_on_the_sky_the_short_way_round`: an offset by hand (1° × cos 60°), across 0h both ways, `wrap180` at 340°, 180°, −180° |
| `astro.rs:84:28`, `106:33`, `106:48`, `110:49` (6): the dates | suite aveugle | `every_day_of_1600_to_2400_is_dated_as_the_calendar_dates_it` (the calendar walked a day at a time, its rule written in the test) and two February days by their Unix times (`civil_dates_round_trip`) |
| `astro.rs:124:70` (`-`→`/`): GMST's t² term | suite aveugle | Meeus 12.a and 12.b to 1e-6° (the t² term is 6e-6° there; the tolerance was 1e-5°), and Meeus (12.4) evaluated by hand at t = 2 centuries |
| `astro.rs:124:70` (`-`→`+`), `124:74`, `124:78`: GMST's t³ term | équivalente → suite aveugle | Not equivalent: `:GS#` shows them at an instant on a boundary of its second, and a test clock can be set there; closed by `sidereal_time_far_from_j2000_is_meeus_12_4_term_by_term` (t = 2: the t³ term is 2e-7°, binary64 computes it to 2e-9°) |
| `astro.rs:130:5`, `130:19` (5): `lst_deg` | suite aveugle | `local_sidereal_time_is_greenwich_s_plus_the_east_longitude`: Meeus's GMST plus a longitude, east and west |
| `astro.rs:138:55`, `139:52`, `140:56`: the t³ terms of ζ, z, θ | équivalente → suite aveugle | Not equivalent: near the pole of the date the right ascension served magnifies any change of the matrix (within 20″ of the pole, 0.0016″ of θ is a second of RA on `:GR#`); closed by `the_poles_move_by_lieske_s_angles`: the J2000 pole precessed to Dec 90° − θ, RA 180° + z, and the pole of the date to RA −ζ, Lieske's series evaluated by hand at t = 2 |
| `astro.rs:138:66` … `139:71` (6): NaN at t = 0 | suite aveugle | `at_j2000_0_the_precession_is_the_identity` (and Lieske's poles at t = 2) |
| `astro.rs:190:15` … `190:87` (7): the azimuth | suite aveugle | `altitude_and_azimuth_match_meeus_example_13b` (Venus from the USNO: A = 248.0337°) and `on_the_equator_a_star_rises_at_90_minus_its_declination` |
| `bin/cyclops-lx200.rs` (14): the arguments, `--version`, `--help` | suite aveugle | `tests/program.rs`: the `mount` line of `--check` with its defaults, the site's bounds and its longitude above 180°, `--slew-seconds` and `--minimum-altitude` at and past their bounds (exit 2), `--version`, `--help`/`-h`/`help` |
| `server.rs:96:9` (3): `SystemClock`; `journal.rs:66:5` (3): `system_unix_now` | suite aveugle | `program.rs::the_program_serves_its_listen_address_at_the_system_s_time` (the binary on an ephemeral port: its clock line « set », its journal's instants, `:GC#` at today's date); `journal::tests::a_line_s_instant_is_the_system_s_time` |
| `codec.rs:49:13`, `50:11`, `53:10` (6): white space before a number | suite aveugle | `white_space_before_a_number_is_skipped_as_strtol_skips_it`, and the same forms against the board in `codec_vs_board.rs` (the board skips them too; in low precision they are the long form, a listed deviation) |
| `codec.rs:246:11` (2): the unsigned form's low limit | suite aveugle | `the_unsigned_form_takes_0_to_360_degrees` |
| `codec.rs:264:30`, `264:36`, `264:43`, `264:49`: the sign of a negative value | suite aveugle | `a_negative_value_keeps_its_sign_on_a_whole_minute_or_hour` (−0.499861 h is −00:30:00, −1.999861 h is −02:00:00, as upstream) |
| `codec.rs:323:59`, `326:17`: a date's fields, its century | suite aveugle | `a_date_is_checked_field_by_field_and_its_century_pivots_after_11`. **Since #284** `date_to_yyyymmdd` is removed, with no caller (as `char2ra`, `char2az`, `char2dec` and `strtol_at`), and that test with it |
| `journal.rs:195` (4): `is_instant` | suite aveugle | `a_near_instant_in_the_prefix_is_not_taken_for_the_line_s` |
| `journal.rs:263` (3): `streams` | suite aveugle | `a_read_cut_over_lines_is_one_exchange_and_two_reads_are_two` |
| `server.rs:103:10`, `103:45`: `clock_unset` | suite aveugle | `sequences.rs::the_clock_is_set_from_the_floor_s_midnight` |
| `server.rs:260:5` (2), `419:30`, `422:21`, `439:25`, `439:38`, `439:49` | suite aveugle | `a_target_of_mixed_parts_and_epochs_is_said_and_served_converted` (the goto's note with its coordinates, own parts, epochs differ; `:Gr#`/`:Gd#` to each client in its epoch) |
| `server.rs:315:32`, `332:36` (6): the late signs | suite aveugle | `a_sign_after_recognition_is_noted_once_and_changes_nothing` |
| `server.rs:369:24`, `369:27`: no position | suite aveugle | `a_mount_without_a_position_is_said_once`, and the absence of the note when there is one |
| `server.rs:553:38`, `556:21`, `569:26`, `575:48` (5): arrows and speeds | suite aveugle | `every_arrow_and_speed_is_read_and_an_unknown_one_is_not` |
| `server.rs:622:13`: INDI's write-only frames | suite aveugle | `the_recommended_frames_are_served`, now reading their notes |
| `sim.rs:99:25`: the minimum altitude's boundary | suite aveugle | `sim::tests::a_target_exactly_at_the_minimum_altitude_is_accepted` |
| `sim.rs:119:9`: `:Q#` during a goto | suite aveugle | `q_stops_a_goto_under_way_where_it_is` |
| `sim.rs:140:9` (2): `describe` | suite aveugle | `program.rs::the_mount_line_says_the_defaults_and_the_arguments_given` |

No product defect turned up: no test was written `#[ignore]`.

### solve

Played at `15abc737f278a749912add551bf7edf108da3495` (#321, run 2510, in eight shards), its second
pass, after #321 closed the survivors of run 2338. That commit is #321's tests and the solve
README, plus its trial workflow since removed: `4_Firmware/solve` is byte for byte the delivered
head's (tree `1605b5906d3fc0fb299c98f664a102a6294be621`, printed by each shard), and
`4_Firmware/corpus` is the tree `de7b399a` of every commit of `main` since `cbf78cc` (printed too).
**9 survivors, of which 2 timeouts**: 631 mutants, 593 caught, 7 missed, 2 timeouts, 29 unviable
(`run-2510/`, its missed and its timeouts shard by shard, in the tool's order, copied from the
eight jobs' logs). The mutants are those of run 2338, one for one: #321 changes no line of
`src/` (`git diff 62da8a2..<head> -- 4_Firmware/solve/src` is empty), its tests only.

**What is left, each row classed below**: the **3 rest admitted** of run 2338 — the two timeouts
of `solver.rs:345:51` and `solver.rs:359:16` `==` —, each naming the change of production that
would open it; and the **6 `équivalente`** of run 2338, with their reasons. No `suite aveugle`
without its change named, no `inutile`. **No product defect turned up**: every test written for a
survivor passes on the code as it is, and none is `#[ignore]` (the two of `guide.rs` are the
measurements of the guide scope, ignored since #260 for their database, not defects).
**72 survivors of run 2338 are closed** by tests, none by a removal: [What closed the 72 survivors
of run 2338](#what-closed-the-72-survivors-of-run-2338).

**The texts are frozen on purpose** [A 2026-10-18, the rule of the messages' reasons; the
decision of #321's brief]: `Failure::kind`, the `Display` of `Failure`, `ImageError`, `LoadError`
and `Rejection`, and the separator `; ` are copied literally in `tests/texts.rs`. A text that
changes does so deliberately, its test with it. The kind of a failure is the word `corpus`
compares with `corpus.txt`: it is pinned in solve's suite, which `CI / corpus` no longer alone
sees.

**The tests and the clock.** (Since #569 no test of the time bound reads the wall clock to judge:
the solver takes a clock from the test, `Solver::with_clock`, and the test below is
`a_search_given_no_time_left_is_cut_by_the_solver_and_is_a_timeout`; what follows is the state of
#321.) The new tests read no clock to judge a result, but the one that judged a delay already:
`processing.rs`'s
`a_search_longer_than_the_budget_is_cut_by_the_solver_and_is_a_timeout`, which now also judges
the cut against what was left of the budget (`solver.rs:347:28`). Its image had to change for
that: an extraction small against the search (10 ms against 133 at 256 × 192) hides a clock
given `budget + extraction`. Its first form for #321 rendered the image at 1014 × 760 (the
extraction about the search, 140 ms against 133): under the load of four mutants at once its
extraction varied two- to fourfold, no attempt of five was conclusive, and it failed **with no
mutation** — the pod's pass of that tree counted five mutants caught by it, among them the
`équivalente` `synthetic.rs:306:63`, in the direction that hides a survivor
([Stability](#stability-two-runs-of-the-same-commit)). Its form delivered renders 512 × 384 (the
extraction about a quarter of the search), judges the cut against what was left plus `s/8`, and
makes ten attempts: under three copies of solve's tests at once, 15 rounds green, 14 at the first
attempt; the pod's pass of the delivered tree, four jobs, counts it failing under `347:28` alone.
The rule of [How to read a row](#how-to-read-a-row) is kept: **no timeout is counted a
detection**, and the two left are not closed by a bound in real time (below).

**Three passes of #321's trees**, the same survivors:
- run 2500, at `02c6c9d1` (tree `897f745d`, the clock test at 1014 × 760), on the runner, eight
  shards: 593 caught, 7 missed, 2 timeouts, 29 unviable, the 9 survivors below — there the clock
  test's load did not count `306:63` caught, as it did on the pod;
- the pod's pass of the delivered tree (`1605b590`, 12 processors, four jobs, one run of 26 min):
  the same 593 / 7 / 2 / 29 and the same 9;
- run 2510, the cited pass: the same.

**What the tests do not play.** A mutant met the tests of solve and corpus that `cargo test` runs,
on the committed test database (`stardb/bases/test-20-24.t3db`, the 20°–24° band). Not played:
- the guide scope's two tests (`solve/tests/guide.rs`: `guide_frames_are_solved_within_half_a_pixel`,
  `no_solution_is_accepted_on_the_negative_corpus_at_the_guide_scopes_field`), `#[ignore]`: they
  need the guide scope's database (2.07°–2.53°), about 98 MB, generated by hand and never committed
  (`CYCLOPS_GUIDE_DB`, `solve/README.md`, "The guide scope's field"). They are measurements; only
  the frame of the galactic coordinates of that file runs in the suite;
- the real-sky corpus: `CI / corpus` (`ci/real-corpus.sh`) downloads its images and solves them with
  databases it generates, with the network, outside the suite; corpus's tests in the suite are its
  units (manifest, FITS, judge, reference, check) on inputs written by hand, and a synthetic JPEG
  solved on the test database (`jpeg.rs`);
- the generation of the databases (`CI / stardb`), the camera (`CI / pi-camera`): neither runs
  solve's code under a mutant.

**The two timeouts are slowness, not a hang** (played by hand by #307). Both widen the field
search tetra3 is given (`solver.rs:345`, `fov_max_error_rad`: `expected × tolerance` becomes
`expected + tolerance` or `expected / tolerance`: about 0.43 and 7.7 radians at 22°, instead of
0.019). The negative corpus (`negative.rs`) then searches far longer and goes past the tool's
delay; played on the pod, the first mutant by hand: **the seven tests pass**, every image refused
as unmutated, in 230 s against 26 s. Every search is bounded already — by its budget, 60 s an
image in `negative.rs`, and a search cut short fails the test by its name —, so there is no wait to
bound in real time. What would see them is a test of the range itself, which the module
documentation states (`validity.rs`: « The solver's field search is given the same range »), and
`run` builds it inside itself: the rest admitted, the change named in its row.

#### `4_Firmware/solve/src/image.rs`

| location | outcome | mutation | class | reason |
|---|---|---|---|---|
| `solve/src/image.rs:294:33` | missed | replace \| with ^ in unpack_line | équivalente | `(b0 << 4) \| (b2 & 0x0F)`: bits 4–11 and 0–3, disjoint; `\|` and `^` give the same value for every byte. |
| `solve/src/image.rs:296:33` | missed | replace \| with ^ in unpack_line | équivalente | `(b1 << 4) \| (b2 >> 4)`: bits 4–11 and 0–3 (`b2 >> 4` ≤ 0x0F), disjoint. |
| `solve/src/image.rs:304:53` | missed | replace \| with ^ in unpack_line | équivalente | `(byte << 2) \| ((low >> 2i) & 0x03)`: bits 2–9 and 0–1, disjoint. |

#### `4_Firmware/solve/src/solver.rs`

| location | outcome | mutation | class | reason |
|---|---|---|---|---|
| `solve/src/solver.rs:345:51` | timeout | replace * with + in run | suite aveugle | The field search tetra3 is given, `expected × (1 ± field_tolerance)` (`validity.rs`, « the solver's field search is given the same range »), widened to about 0.43 rad: the gate still holds every solution, and tetra3 does not stop at the range it is given (`a_solution_outside_the_field_gate_is_rejected_with_its_reason` solves a 24° image declared at 22°), so the only witness is time — the negative corpus nine times slower, green, past the tool's delay (above, « The two timeouts »). Not a hang: every search is bounded by its budget. **The rest admitted**: a test of the range needs it out of `run`, which builds its `SolveConfig` inside itself; the change that opens it is a function of the search's configuration (expected field, validity, what is left of the budget) that `run` calls and a test reads. A bound on the negative corpus's time would be a measure under load, not a test. |
| `solve/src/solver.rs:345:51` | timeout | replace * with / in run | suite aveugle | Same: `expected / tolerance`, about 7.7 rad, a search without a bound in field; the negative corpus past the tool's delay. Same change named, **the rest admitted**. |
| `solve/src/solver.rs:359:16` | missed | replace > with == in run | suite aveugle | A guard: an outcome reached after the budget is a timeout, whatever it is (module documentation: « the processing never returns a solution past its budget »). Under the mutant a result tetra3 returns late — a solution, no match — is used. The tests reach a late outcome only through tetra3's own timeout (`SolveStatus::Timeout`, a timeout either way); `a_search_longer_…` takes a late `NoMatch` as inconclusive. Missing: a search that ends past the budget with a result of its own. tetra3's clock is wall-clock and checked in batches, so no budget puts a search there every time: **the rest admitted**, the change that opens it a clock given to `run` (the solve step's start and end read from it), which a test sets past the budget. |
| `solve/src/solver.rs:359:16` | missed | replace > with >= in run | équivalente | Differs only when the elapsed time equals the budget to the nanosecond (`Instant` against a `Duration`); no run can be put there, and nothing shows the one nanosecond. Argued from the clock, not shown: probable. |
| `solve/src/solver.rs:406:78` | missed | replace / with * in convert | équivalente | The point that gives the image's up is taken at `−4h` instead of `−h/4` on the vertical through the centre. Cyclops gives tetra3 no camera model (`SolveConfig::new`: centre at the origin, no distortion), so that vertical is a great circle through the centre and the bearing towards any point of it above the centre is the same (the comment of `convert`); `−4h` stays in front of the camera (the gnomonic plane maps every finite point). The roll differs by binary64 rounding only, far below the 0.001° printed. Would stop holding with a distortion model or an off-centre optical axis given to tetra3. |

#### `4_Firmware/solve/src/synthetic.rs`

| location | outcome | mutation | class | reason |
|---|---|---|---|---|
| `solve/src/synthetic.rs:306:63` | missed | replace \| with ^ in raw_frame | équivalente | `(low << 4) \| low`, `low` ≤ 0x0F: bits 4–7 and 0–3, disjoint. (Counted caught by the pod's pass of #321's first tree, by a test failing under load: [above](#solve).) |

#### What closed the 72 survivors of run 2338

Run 2338 (commit `ec280fca`, the solve tree `90c3b776`) left 79 missed and 2 timeouts in solve.
Each but the 9 above is now caught, by a test of #321 (the locations are those of `ec280fca`,
unchanged since: #321 does not touch `src/`). Where several tests fail under a mutant, the one put
to its case is named; in the pod's pass, `cargo test` stopped at the first test binary that
failed, the one its log shows.

| survivors of run 2338 | class then | closed by |
|---|---|---|
| `main.rs:144:36` (`+`→`-`): `total_ms` | suite aveugle | `program.rs`: `total_ms` read as `extraction_ms + solve_ms` to 0.0015 ms (three roundings to the microsecond), on a solved frame (`a_synthetic_frame_written_by_synth_is_solved_by_solve`) and on failed ones (`a_frame_that_does_not_solve_says_its_kind_and_its_reason`) |
| `args.rs:309:19` (×2), `309:23`, `309:38` (×2): the size of a synthetic frame | suite aveugle | `args.rs::a_synthetic_frame_has_4_pixels_a_side_or_more`: `2x8`, `8x2`, `3x8`, `8x3` refused by that guard's own text; `4x4`, `8x4`, `4x8`, `4x5`, `5x4` accepted |
| `image.rs:102:9`: `Display` of `ImageError` | suite aveugle | `texts.rs::each_image_refused_has_its_text`, every variant, literally |
| `image.rs:204:25` (`*`→`/`): the data a frame needs | suite aveugle | `image.rs::a_frame_of_several_lines_one_byte_short_is_refused`: 3, 4, 5 and 6 lines, mono and Bayer, enough at `stride × (height − 1) + line` bytes, `Data` one byte short |
| `outcome.rs:97:9` (×2): `Failure::kind` | suite aveugle | `texts.rs::each_failure_has_its_kind_and_its_text` and `the_kinds_are_one_word_each_and_distinct`; on the binary's line, `program.rs::a_frame_that_does_not_solve_says_its_kind_and_its_reason` (`field-outside-database`, `too-few-stars`, `rejected`) |
| `outcome.rs:112:9`: `Display` of `Failure` | suite aveugle | `texts.rs::each_failure_has_its_kind_and_its_text`; `reason=` on the binary's line, `program.rs` (above) |
| `outcome.rs:145:26` (×3): the separator of a rejection's reasons | suite aveugle | `texts.rs::the_reasons_of_a_rejection_are_separated_by_a_semicolon`: none, two and three reasons |
| `solver.rs:62:5`: `max_threads` → 1 | suite aveugle | `database.rs::the_thread_count_is_one_by_default_and_bounded_by_the_machine_cores`: the bound against `std::thread::available_parallelism` (on a machine of one core the mutant is invisible, the brief's decision) |
| `solver.rs:78:35` (×2), `78:44` (×2): `ARCSEC_PER_RAD`; `417:52`, `418:51`, `419:54`, `420:62` (×2 each): the quality | suite aveugle | `quality.rs::the_quality_is_tetra3s_radians_in_arcseconds`: a witness's RMS, 90th percentile, maximum and pointing 1σ against tetra3's own radians for the same stars and configuration, times 206 264.806 247 096 36 (648 000/π, written out), to 1e−12 |
| `solver.rs:126:9`: `Display` of `LoadError` | suite aveugle | `texts.rs::each_database_refused_has_its_text` |
| `solver.rs:347:28` (`-`→`+`): the solver's clock given what is left | suite aveugle | `processing.rs::a_search_longer_than_the_budget_is_cut_by_the_solver_and_is_a_timeout`, its cut judged against what was left plus `s/8`, its image's extraction a quarter of its search ([above](#solve)); since #569, `a_search_given_no_time_left_is_cut_by_the_solver_and_is_a_timeout`, on a clock the test gives the solver: no wall-clock verdict |
| `synthetic.rs:148:27`, `148:50`, `149:21`, `149:45`: a star in the image | suite aveugle | `rendering.rs::a_star_is_in_the_image_when_its_centre_is_within_the_pixels_edges`: a catalogue star put by the pointing a tenth of a pixel inside, then outside, each of the four edges (and two corners), found at its place to 1e−6 px or not found |
| `synthetic.rs:215:22` (×2), `218:18`, `218:40`, `219:22`, `219:44`: a star's reach | suite aveugle | `rendering.rs::a_star_is_a_gaussian_of_its_flux_at_its_place_of_its_width`: the star drawn on the square of ceil(4σ) around its nearest pixel, every pixel of it and none outside; `a_star_at_the_edge_is_cut_by_the_image` |
| `synthetic.rs:216:32` … `216:70` (7): the normalisation; `221:30` … `221:69` (8): the Gaussian | suite aveugle | `rendering.rs::a_star_is_a_gaussian_of_its_flux_at_its_place_of_its_width`: its sum against its flux, its centre against its place, its variance against σ², at σ = 1.2 and 2, each tolerance computed from the cut at the reach; at a corner, the flux kept against the product of the two axes' shares (`a_star_at_the_edge_is_cut_by_the_image`). (`221:48`, `dl·dl` → `dl/dl`, a NaN at the star's line, failed `quality.rs` first in the pod's pass: the witness's image refused.) |
| `synthetic.rs:229:5`, `231:16`: the noise | suite aveugle | `rendering.rs::the_noise_of_a_flat_field_is_gaussian_of_sigma` (mean, standard deviation and share within ±σ, each within five standard errors computed for N = 770 640) and `the_noise_is_added_in_the_order_of_the_draws` (pixel i gets σ times the i-th normal draw, added) |
| `synthetic.rs:246:9` (×2), `248:16` (×2), `248:21`, `249:16` (×2), `249:21`, `250:11`, `250:16`: SplitMix64 | suite aveugle | `rendering.rs::the_generator_is_splitmix64`: the first five outputs of seeds 0, 1 and 1 234 567, from Vigna's reference `splitmix64.c` (cited in the test, with its SHA-256) |
| `synthetic.rs:255:9`: `uniform` → 0 | suite aveugle | `rendering.rs::a_uniform_draw_is_the_top_53_bits_of_an_output` |
| `synthetic.rs:260:9` (×3), `262:63`: the normal draw | suite aveugle | `rendering.rs::a_normal_draw_is_box_muller_over_two_uniform_draws` (Box–Muller over the reference outputs) and `the_noise_of_a_flat_field_is_gaussian_of_sigma` (the angle `2π/u₂`: a mean of 0.05σ, 44 standard errors) |
| `validity.rs:83:9`: `Display` of `Rejection` | suite aveugle | `texts.rs::each_condition_failed_has_its_text`; the field gate's reason on the binary's line, `program.rs::a_frame_that_does_not_solve_says_its_kind_and_its_reason` |

#### The first pass, run 2338 (#289, classed by #307)

Played at `ec280fca8c199a1ac9d7fd8722504755a361e590`, the commit of #289's trial branch
(`lcars/trial-289-engineer`), never merged: its script and trial workflow, its `4_Firmware/solve`
the tree #268 (`cbf78cc`) left on `main` (tree `90c3b776`, printed by each shard). 631 mutants,
521 caught, 79 missed, 2 timeouts, 29 unviable (`run-2338/`, copied by the architect from the
jobs' logs, `project_ci_log`, jobs 5861 to 5868). #307 classed the 81 survivors — 75 `suite
aveugle` (3 of them the rest admitted), 6 `équivalente` — and closed none; its rows' reasons are
in the history of this file (#307), each one's missing test named; what closed them is the table
above. `4_Firmware/corpus` was the tree `de7b399a` then as now.
