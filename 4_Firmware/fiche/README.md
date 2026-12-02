# cyclops-fiche — the fiche of the mount

**Date** : 2026-10-24
**Dernière révision** : 2026-10-24
**Statut** : actif — ring 1 (the workshop's `plans/architecture-fonctionnelle.md` § 6); the format is `7_Docs/contrat-fiche.md`, which this crate holds
**Référencé par** : `7_Docs/contrat-fiche.md` (§ 15), `4_Firmware/Cargo.toml`, `CLAUDE.md` (§ Harness)

The fiche is the model of the mount held as data: for each axis its chain of stages and its terms,
with their value, uncertainty, provenance, status, effect and domain; the prescriptions to the user
and the settings proposed for the board. One writer, the characterisation; five readers, the loop,
the pointing, the watch, the rendering and the characterisation itself. Its format is the contract
`7_Docs/contrat-fiche.md`; this crate is the one place that reads and writes it, so that the six do
not each decode and validate it their own way (§ 15 of the contract).

It is ring 1, like `cyclops-record` (its README, at the top): it encodes, decodes and validates,
with no policy, and **reads and writes the files it is named, nothing else**: no socket, no clock,
no thread — the characterisation must stay a pure function of its input (§ 10.3).

- [What it does not do](#what-it-does-not-do)
- [The API](#the-api)
- [Bytes](#bytes)
- [Reading a version](#reading-a-version)
- [What is validated](#what-is-validated)
- [The domain and the phase](#the-domain-and-the-phase)
- [The store](#the-store)
- [What the contract leaves open](#what-the-contract-leaves-open)
- [Tests](#tests)
- [Dependencies](#dependencies)

## What it does not do

- **It computes nothing the characterisation computes**: no effect, no verdict, no pixel, no
  `expected_k`, no torque. It carries them and checks that they are consistent with what the fiche
  says elsewhere (a verdict `judged` if and only if its budget is given, `above` for a term that
  entered the model) — never their arithmetic.
- **It is no reader's policy**: what the loop, the pointing, the watch or the rendering do with a
  term out of its domain, or without a fiche, is theirs (§ 9). It gives them the judgement (§ 5.5)
  and the refusal with its reason (§ 11).
- **It does not interpolate** a geometric residual, nor judge a posture against its nodes: that is
  the pointing's (§ 6.7), at a posture this crate does not know.
- **It does not publish the reasons** in the single table of `4_Firmware/messages/`: that comes with
  the first reader that publishes them (§ 11).
- **It keeps the current version only**: how many versions to keep, and who removes them, is not
  decided (§ 13). It never removes a version.
- **It reads no version but the current one**: a reanalysis that reads a parent is the
  characterisation's, when it comes.

## The API

The rule of `cyclops-record` (the architect's, 2026-10-19, #287): public is what serves outside —
the characterisation builds a `Fiche` and writes it, the readers read it — or what a test of
`tests/` names.

| Path | What |
|---|---|
| `Fiche` and every type of its fields (`Mount`, `Lineage`, `Axes`, `Term`, `Status`, `TermValue`, `Effect`, `Validity`, `Prescription`, `Setting`…) | the fiche in memory: one type per object of the contract, its fields in the order of the tables; an open list has an `Unknown(name)` value, a closed one none; a value of a form the reader does not read is `Unread` |
| `encode(&Fiche) -> Result<Vec<u8>, Refusal>` | its bytes (§ 10.3), read back and checked: a fiche a reader would refuse is refused, with the same refusal |
| `decode(&[u8]) -> Result<Reading, Refusal>` | a version's bytes read with the conduct of § 10.4 |
| `Reading` — `fiche`, `minor`, `kinds_after_its_format`, `kind_on` | what was read, at which minor; the kinds the fiche's minor did not know, `not_measured` for the reader |
| `write(dir, &Fiche) -> Result<Written, WriteError>` | the five steps of § 11 |
| `read_current(dir, &MountId) -> Result<(Sha256, Reading), Refusal>` | the current version, or why there is none |
| `Refusal` — `reason`, `rule`, `at`, `detail`; `Reason` — `as_str`; `Rule` | the motive a reader publishes (`fiche_absent`, `fiche_corrupt`, `fiche_incompatible`, `fiche_invalid`), the rule broken, the path of the field |
| `Term::judge(&Configuration) -> Judgement`; `Configuration`, `Departure` | the domain of a term (§ 5.5) |
| `PhaseOrigin::applies(&Lineage, AngleOrigin)` | whether a phase may be applied to a reader's motor angle (§ 6.2) |
| `Sha256` — `parse`, `of`, `as_str`; `MountId` — `new`, `as_str` | the name of a version; the name of a mount's directory, `[a-z0-9-]{1,64}`, never a path |
| `FORMAT`, `FORMAT_VERSION`, `POINTER_FORMAT` | `cyclops-fiche`, `1.0`, `cyclops-fiche-current` |

## Bytes

What § 10.3 asks, and how it is held:

- **The keys in the order of the contract's tables**: the encoder writes each object's fields in the
  order of its table (§ 1 for the root, § 5.1 for a term…), a discriminant (`state`, `kind`) first.
- **`terms`, `prescriptions`, `settings` sorted by `id`, `lineage.recordings` by `name`**: the encoder
  sorts them, whatever the order it is given (by bytes).
- **The numbers in their shortest form that reads back exactly.** A field the contract types as an
  integer (`bytes`, `teeth`, `harmonic`, the board's values: `reduction`, `low_ma`…) is written as an
  integer. A real is written with the fewest significant digits that read back to the same `f64`
  (Rust's shortest representation), laid out in the shortest of the plain form and the exponent
  forms (`d.ddde-N`, `dddde-N`); on a tie, the plain form, then the exponent form with the fewest
  digits before the point. So `300.0` is `300`, `2.424068e-6` stays `2.424068e-6`, `0.002` is
  `2e-3`, `3.0e4` is `3e4`, `1.5e-5` is `15e-6`. This does not come out of `serde_json` as it is:
  `serde_json` writes the shortest digits, but `300.0` for 300 and `30000.0` for 3e4, which are not
  the shortest forms; the crate writes its own JSON (`src/json.rs`, `real_text`), tested on
  200 000 values (each reads back to its bits, none longer than Rust's `{}` or `{:e}`).
- **One encoding**: UTF-8, no BOM, no whitespace; `"` and `\` escaped, the control characters as
  their short escape or `\u00xx`, every other character as itself.

Hence the same value gives the same bytes, from one call to the next and from one process to
another (`the_same_inputs_give_the_same_bytes` runs its own executable again to compare). There is
no `HashMap` in the crate. From one platform to another, Rust's float formatting is its own code,
not the C library's: the bytes do not depend on the platform's maths — the characterisation's
numbers may (§ 10.3, « Sur une même plateforme »).

**The reader** is the crate's too (`src/json.rs`): RFC 8259, strict — a key twice in one object, a
lone surrogate, a BOM, content after the document make the JSON unreadable (`fiche_corrupt`) rather
than read one way or another; nesting is bounded (64).

## Reading a version

`decode` follows § 10.4, in this order:

1. **The JSON does not read** → `fiche_corrupt`.
2. **`format` is not `cyclops-fiche`, `format_version` is not `<major>.<minor>`, or the major is not
   1** → `fiche_incompatible`, refused whole, before any rule: a major may change a meaning.
3. **A `null` anywhere, or a number that is not finite** (`1e999`: JSON has no NaN) → `fiche_invalid`,
   rule 1 or rule 3 — over the whole document, the fields no reader knows included.
4. **The forms**, field by field, then **the rules** (below) → `fiche_invalid`, with the rule and
   the path of the field.

**A later minor** (`1.4` read by this `1.0`): its fields this crate does not know are ignored; a
term of a kind it does not know is kept as such — `Kind::Unknown("torsion")`, its value
`TermValue::Unread`, distinct from the seven kinds, which no reader takes for a term it knows; a
value of an open list it does not know (a need, a source, an action, a setting's kind, a stage's
type…) is kept as `Unknown`; a variable it does not know in `depends_on` puts its term out of its
domain. What it did not read, it cannot write: `encode` refuses a fiche that holds an `Unread`.

**The reader's own minor, or an older one**: a field the format does not have is a defect of the
writer (`fiche_invalid`, `Rule::Form("§ 10.4")`), and so is a value of an open list it does not
know (rule 6). The contract says what a later minor may carry; at its own minor, the single writer
writes nothing else.

**An older minor**: read; a kind the reader knows that the fiche's minor did not is
`not_measured` for it on every axis (`Reading::kind_on` → `KindOnAxis::NotMeasured`), and its
absence is no defect. The format 1.0 is the first, so no fiche is older than this crate: the
conduct is coded on a table of the minor each kind appeared in (all 1.0 today), and proven by a
reader that plays a 1.1 (`an_older_minor_is_read_and_a_kind_it_did_not_know_is_not_measured`).

## What is validated

The rules of § 2, each with its `Rule`:

| Rule | `Rule` | What breaks it |
|---|---|---|
| 1, not measured is never zero | `NoNumberWhenNotMeasured` | `value`, `effect`, `remaining` or `validity` under `not_measured` or `not_identifiable` |
| 1, `null` nowhere | `NoNull` | a `null`, anywhere |
| 1, absence is not a value | `NoAbsentTerm` | an axis without a term of one of the seven kinds; a known chain without the line of the input shaft of each stage (its first harmonic) or the wave of a harmonic drive (§ 6.2) |
| 1, no default | `NoDefault` | a required field absent (`remaining` under `compensated`, `provenance` under `not_identifiable`, the attachment of a line…) |
| 2, a measure has its uncertainty | `MeasureHasUncertainty` | `sigma` ≤ 0 or absent; a bare number where a `Mesure` is |
| 3, finite numbers | `FiniteNumbers` | a number out of the range of an `f64` |
| 4, identifiers | `Identifiers` | a term's id that does not begin with its axis; an id twice (terms, prescriptions, settings) |
| 5, references resolve | `ReferencesResolve` | a recording, a stage, a setting, a prescription, a term, a phase's origin cited that is not in the version |
| 6, open and closed lists | `Lists` | a value of a closed list it does not know, at any minor; of an open list, at its own minor |

The forms of the tables (`Rule::Form("§ …")`): the types; a mount id; a variant in `altaz` only;
the recordings at least one, sorted by name, their ids `r1`, `r2`… in that order, their UTC times
ISO 8601; the budgets and the scale strictly positive; the roles of the family; the stages present
if and only if the chain is known, never empty, `s1`, `s2`… in order; the domain each kind fixes;
which kinds are attached to a stage; `provenance` absent under `not_measured`, `remaining` under
`compensated` only; the lists that may not be empty (`needs`, `confounded_with`, `points`,
`harmonics`, `justification.terms`, `history`…); a phase in (−π, π]; a grid's nodes strictly
increasing and a measure at each node; the side of the meridian of the family; `0 ≤ sky_rms_rad ≤
sky_peak_rad`; a verdict `judged` if and only if its budget is given, against the pointing for the
geometric residual and the holding for the rest; pixels `computed` if and only if the scale is
given; a variable's axis present if and only if it is per axis; one form in `at_measure`, the form
of its variable, a range for a number only; the dependencies each kind declares at least (§ 5.5);
a setting's value in the form of its kind; the last entry of a history its state;
`previous_restored` under `refused` only, and then present; the terms, prescriptions and settings
sorted by id (§ 10.3).

And the links of § 5.2, checked, not recomputed: a term `compensated` by the board cites a setting
`validated`, by a prescription a prescription `applied`; a term `prescribed` cites a prescription
`proposed`; `compensated` and `prescribed` are `above` their budget, `reported` for `below_budget`
`within` (when the budget is given).

A list the contract marks neither open nor closed (the `state` of the objects, `sensor`, `level`)
is read as closed: only a list marked open may grow in a minor (rule 6).

## The domain and the phase

`Term::judge(&Configuration)` is the judgement of § 5.5, « Ce qu'un lecteur juge », the same for
every reader. The `Configuration` holds the current values as their sources publish them
(`ConfigValue`, the forms of the table of § 5.5; the equality is exact, on that form). For each
dependency: `unknown` at the measure → not verified (`Judgement::unverified`), not a departure;
known, and no current value → out (`Departure::CurrentUnknown`, it is not supposed unchanged);
known, and the current value not `equals`, not in `one_of`, not in the `range` (bounds included) →
out (`Departure::Changed`, with the current value); a variable this reader does not know, or a
value it does not read → out (`Departure::CannotVerify`).

`PhaseOrigin::applies(&Lineage, AngleOrigin)` is § 6.2: a `session` phase applies only to the
motor angle of its own recording (`AngleOrigin::Recording(sha256)`, the recording's sum, resolved
through the lineage), never to a live session (`Elsewhere`) nor another recording; an `electrical`
phase only to an electrical angle. Otherwise the reader keeps k and the amplitude, and holds the
phase unknown.

## The store

```
<dir>/<mount.id>/
    versions/<sha256>.json     a version: its bytes, named by their SHA-256 sum
    current.json               {"format":"cyclops-fiche-current","format_version":"1.0","sha256":…}
```

`write(dir, &fiche)` plays § 11, steps 1 to 5:

0. the missing directories made, each synced into its parent; the `.tmp` files an interrupted
   write left (`versions/.<sha256>.json.tmp`, `.current.json.tmp`) removed;
1. `encode`: serialised, read back, checked — a refused fiche writes nothing (`WriteError::Refused`);
2. its sum; if `versions/<sha256>.json` exists, nothing new is written (`Written::created` false);
3. `versions/.<sha256>.json.tmp`, written and synced, renamed;
4. `versions/` synced — **its failure stops the write** (`WriteError::Io { step: SyncVersions }`):
   the pointer never designates a version whose name is not durable (the liaison's `write_atomic`
   ignores that failure; the fiche does not);
5. the pointer, unless it designates this version already: `.current.json.tmp`, synced, renamed,
   the mount's directory synced.

`read_current(dir, &mount)` reads the pointer, opens the version it designates, compares the sum of
its bytes with its name, then decodes it. Its motives: `fiche_absent` (no pointer); `fiche_corrupt`
(the sum does not match, a file does not read, the designated version is not there); the pointer
read with the same conduct as a version (`fiche_incompatible` for another format or major,
`fiche_invalid` for a sum that is not one); `fiche_invalid` too for a version of another mount under
this one's directory. In every case the reader does as without a fiche (§ 9).

The default directory, `/var/lib/cyclops/fiche/` (§ 11), is the caller's to give: the crate takes
the directory it is named.

## What the contract leaves open

Written in the contract's § 14 (écarts 4 and 5) and § 15:

- **The form of `chopper`** (§ 5.5) and of a `sidereal_clock` setting (§ 8) is « to be fixed »: in
  1.0 the crate refuses a `chopper` known at the measure and a setting of those kinds
  (`fiche_invalid`); the characterisation writes `chopper` `unknown`, as the example does. In a
  later minor, their value is `Unread` and the term out of its domain.
- **A `coverage` need** says « a region of the sky or a side of the meridian »; only the side has a
  form (`pier_side`). The crate reads the side.

## Tests

`cargo test --locked -p cyclops-fiche`, from `4_Firmware/`, in the suite (`ci/check.sh`).

**The example is the contract's**: the tests read the first `json` block of § 12 in
`7_Docs/contrat-fiche.md` — not a copy —, so they break if the example and the code part. A
mutation run plays the tests in a copy of `4_Firmware/` alone, without `7_Docs/`: give it the
contract by `CYCLOPS_FICHE_CONTRACT=<path of contrat-fiche.md>` (from the repository's root,
`CYCLOPS_FICHE_CONTRACT=$PWD/7_Docs/contrat-fiche.md bash 4_Firmware/ci/mutants.sh fiche`).

| Test | Where | What |
|---|---|---|
| `the_example_of_the_contract_reads_without_defect`, `the_example_reencoded_gives_the_same_bytes` | `tests/example.rs` | § 12: read without defect; read, written, read again, written again: the same bytes |
| `the_bytes_are_those_of_the_contract`, `the_same_inputs_give_the_same_bytes` | `tests/example.rs` | § 10.3: the keys, the sorts, the numbers, the encoding; from call to call, whatever the order given, from process to process |
| `a_not_measured_term_that_carries_a_value_is_refused`, `an_axis_without_a_kind_is_refused`, and one test per other rule of § 2 | `tests/rules.rs` | § 2: each rule broken by a variant of the example, refused `fiche_invalid` with its rule; the forms of the tables |
| `an_unknown_major_is_refused_and_the_reader_runs_without_fiche`, `a_later_minor_is_read_its_unknown_fields_ignored` | `tests/versions.rs` | § 10.4, points 1, 2 and 4 |
| `an_older_minor_is_read_and_a_kind_it_did_not_know_is_not_measured` | `src/lib.rs` | § 10.4, point 3, by a reader that plays a 1.1 |
| `a_change_of_current_takes_out_only_the_terms_that_depend_on_it`, `a_change_of_camera_leaves_the_worm_line_in_its_domain`, `a_session_phase_from_another_recording_is_not_applied` | `tests/domain.rs` | §§ 5.5, 6.2 |
| `a_reanalysis_of_the_same_inputs_creates_no_new_version`, and the reasons of a reader | `tests/store.rs` | § 11 on the disk |
| `a_power_cut_never_leaves_a_half_written_version` | `src/store.rs` | § 11: a cut at every operation of steps 1 to 5 |

**The power cut** is played on a model of a disk (`src/store.rs`, `Model`): each directory and each
file has what is durable (synced) apart from what is not yet; a cut stops the write before any
operation — a write cut in its first byte, at 4 096 bytes, or before its sync —, and every state a
disk may then show is read: each directory keeps its synced names or the ones it had, each file its
synced bytes or the ones it had, in every combination. In every one the pointer designates the old
version or the new one (or no fiche, before the first), never a partial file; a write that
completed is durable; the next write removes the `.tmp` left and completes. Without the sync of
`versions/`, it fails, and so does `a_failed_sync_of_versions_stops_the_write_before_the_pointer`.
The `Disk` itself (`File::sync_all`) is not modelled: that the kernel keeps what it synced is
assumed.

`out_of_domain_the_loop_gives_the_term_no_weight` is not here: it is the loop's (§ 9), in its
contract.

## What the tests bite

**Each rule taken out** (#352): each check below deleted alone from the code, the suite played
(`cargo test -p cyclops-fiche`), at least one test fails.

| Taken out | Fails |
|---|---|
| § 2, rule 1: no number under `not_measured` / `not_identifiable` | `a_not_measured_term_that_carries_a_value_is_refused`, `the_writer_refuses_what_a_reader_would_refuse`, two more |
| § 2, rule 1: no `null` | `a_null_is_refused_wherever_it_is`, `a_later_minor_still_keeps_the_rules_of_its_major` |
| § 2, rule 1: every kind on every axis | `an_axis_without_a_kind_is_refused`, `a_fiche_a_reader_would_refuse_is_not_written`, three more |
| § 2, rule 1: every line the chain expects | `an_axis_without_a_kind_is_refused` |
| § 2, rule 1: no default under a measured status | `a_required_field_absent_is_not_given_a_default` |
| § 2, rule 2: `sigma` strictly positive | `a_measure_without_its_uncertainty_is_refused` |
| § 2, rule 3: finite numbers | `a_number_that_is_not_finite_is_refused` |
| § 2, rule 4: a term's id begins with its axis; an id is unique | `an_identifier_twice_or_without_its_axis_is_refused` (each) |
| § 2, rule 5: a recording, a term, a stage, a setting, a prescription resolves | `a_reference_that_does_not_resolve_is_refused` (each) |
| § 2, rule 6: an open list at the reader's own minor | `a_value_out_of_its_list_is_refused`, `every_value_of_a_list_out_of_it_is_refused_where_its_list_is_closed`, one more |
| § 11: the sum against the name | `a_reader_says_why_it_has_no_fiche` |
| § 11: the sync of `versions/` | `a_power_cut_never_leaves_a_half_written_version`, `a_failed_sync_of_versions_stops_the_write_before_the_pointer`, `the_writer_makes_its_directories_durable` |

A closed list (rule 6) cannot be taken out this way: its values are a Rust `enum` with no other
variant, and a value out of it has nowhere to go; `every_value_of_a_list_out_of_it_is_refused…`
puts `"bogus"` in each of the 300-odd places of the example that hold one, one at a time.

**The mutation tool** (`ci/mutants.sh`, cargo-mutants 27.1.0, six jobs, on a workstation, at the
commit `66151e8`; `CYCLOPS_FICHE_CONTRACT` given, [Tests](#tests)): 838 mutants, 680 caught, 10
timeouts (a parser that no longer advances: caught), 145 unviable, **3 missed**, each decided:

| Survivor | Class |
|---|---|
| `store.rs`: `Disk::sync_dir` → `Ok(())` | suite blind, admitted: no test on a running kernel sees a sync that does not happen. The order of the syncs is proven on the model (`a_power_cut…`); that `File::sync_all` on a directory syncs it is the kernel's |
| `store.rs`: the pointer's read error taken for « no pointer » when writing | equivalent: the only read error left (the pointer is a directory) makes the write fail at the rename all the same, at step 5 |
| `validate.rs`: `sorted`, `>` → `>=` | equivalent: two equal ids are refused before, by rule 4 |

The first pass (the tests as first written) left 145; the faulty variants of the forms, the
example's other forms (`every_other_form_reads_and_writes_back`), every list's value out of it and
the UTC times closed them.

## Dependencies

`sha2` (the sum of a version, MIT OR Apache-2.0), already in the lock through `cyclops-stardb`.
For the tests only, `serde_json` (MIT OR Apache-2.0): they forge the faulty variants of the example
as a JSON tree. The crate's own JSON reader and writer use neither `serde` nor `serde_json`.
