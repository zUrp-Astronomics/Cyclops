# cyclops-stardb

**Date** : 2026-10-11
**Dernière révision** : 2026-10-19 (#273: no `--patterns-per-lattice-field`; the record keeps the parameter)
**Statut** : actif — generator and test database checked in CI; the test database is solved by `4_Firmware/solve/`
**Référencé par** : `CLAUDE.md`, `4_Firmware/README.md`

Generates the plate-solving databases of Cyclops: [tetra3](https://github.com/ssmichael1/tetra3rs)
databases (crate `tetra3`, pinned `=0.14.0`), built by tetra3's own generator
(`SolverDatabase::generate_from_gaia`) from one pinned star catalogue, for a **field-of-view band**
given on the command line. Each database is written with a **record** of how it was made, and can
be checked against it.

A host tool: it runs on a PC or in CI, never on the Pi. What runs on the Pi will only read
databases; nothing is downloaded at run time.

- [The catalogue](#the-catalogue)
- [Generate, regenerate, check](#generate-regenerate-check)
- [Parameters](#parameters)
- [The record](#the-record)
- [Reproducibility](#reproducibility)
- [The test database](#the-test-database)
- [The per-lens databases](#the-per-lens-databases)

The catalogue and every database are data under their own licences, not GPL code:
[`DATA-LICENCES.md`](DATA-LICENCES.md). In short, a database holds Gaia DR3 data (CC BY-SA 3.0 IGO)
and 70 Hipparcos 2 stars (ESA, non-commercial clause): it is not redistributable commercially as it
is.

## The catalogue

`gaia_merged.bin` from the PyPI package `gaia-catalog` 0.1.2, the only version published: 482 176
stars to magnitude about 10, Gaia DR3 plus the 70 brightest stars of the sky from Hipparcos 2. It is
pinned twice, in `src/catalog.rs`:

| What | Value |
|---|---|
| source archive | `https://files.pythonhosted.org/packages/3a/46/4484177cc9781eff8c719b629f7f839f774c10d6b79c2cfc4c6935792a8b/gaia_catalog-0.1.2.tar.gz` |
| archive SHA-256 | `ef13382c378c3c239197aba3555f0b3fc164fdfae036f3448dd90ead54ac5673` |
| file in the archive | `gaia_catalog-0.1.2/gaia_catalog/data/gaia_merged.bin` |
| file size | 17 358 352 bytes |
| file SHA-256 | `95ba872e71d56cab92d706320d1e1533956fa108bc93f6b1383345ef0095faca` |

The generator checks the file's size and SHA-256 before generating, and again after (tetra3 reads
the file by its path): **any other file is refused**. `cyclops-stardb catalog` prints these values.
The catalogue is not in the repository (15 MB, and not needed by the tests).

## Generate, regenerate, check

From `4_Firmware/`, with the catalogue downloaded and extracted (see `ci/stardb-test-base.sh` for
the download, checked by SHA-256):

```sh
cargo build --locked --release -p cyclops-stardb
target/release/cyclops-stardb generate --catalog gaia_merged.bin \
    --min-fov 20 --max-fov 24 --out lens-16mm.t3db        # writes lens-16mm.t3db and lens-16mm.record
target/release/cyclops-stardb check lens-16mm.t3db        # the database against its record
target/release/cyclops-stardb regenerate --catalog gaia_merged.bin \
    --record stardb/bases/test-20-24.record --out again.t3db  # every parameter from a record
```

`cyclops-stardb help` lists the options. A database file must end in `.t3db`; its record is the
same path with `.record`.

## Parameters

The band — `--min-fov` and `--max-fov`, the smallest and largest **horizontal** field of view the
database solves, in degrees — is always given. Every other parameter of tetra3's
`GenerateDatabaseConfig` is tetra3's own default, except the lattice field oversampling, which can
be given on the command line. With tetra3 0.14.0:

| Parameter | Value | Command line |
|---|---|---|
| `star_max_magnitude` | auto: tetra3 derives it from the band and `verification_stars_per_fov` | — |
| `pattern_max_error` | 0.001 | — |
| `lattice_field_oversampling` | 100 | `--lattice-field-oversampling` |
| `patterns_per_lattice_field` | 50 | — (#273) |
| `verification_stars_per_fov` | 150 | — |
| `multiscale_step` | 1.5 | — |
| `epoch_proper_motion_year` | 2025 | — |
| `catalog_nside` | 16 | — |

The defaults are read from tetra3 at run time, not copied here: the record of each database writes
every value, so a change of default in another tetra3 version shows there.

`--patterns-per-lattice-field` was an option of `generate` until #273, which removed it: no script,
image, workflow nor test outside this crate passed it. The parameter stays in the record:
`regenerate` reads every value back from it, `patterns_per_lattice_field` included, so a database
made with another value than 50 is regenerated with its own.

## The record

A short text file, `CYCLOPS-STARDB-RECORD 1` then one `key=value` line per key, in a fixed order
(`src/record.rs`). It holds:

- the inputs: the tetra3 version, the catalogue package, version and both fingerprints, and every
  generation parameter;
- the outputs: stars kept, patterns stored, the magnitude limit applied, and the database's size
  and **SHA-256**.

`check` refuses a database whose record names another tetra3 or catalogue, whose size or SHA-256
differs, that tetra3 cannot load, or whose stored properties (band, density parameters, epoch,
magnitude limit, star and pattern counts) differ from the record. The record has one spelling only:
a number written another way than its shortest exact decimal is refused.

## Reproducibility

The same inputs give the same database **on the same platform**: tetra3 sorts its patterns before
building its table, and its generation is single-threaded. The CI job `stardb`
(`ci/stardb-test-base.sh`) generates the test database twice from its committed record and
requires the same bytes from both runs, and the same bytes as the committed file.

The bytes do depend on the platform. Measured on 2026-10-11 with the same tetra3 0.14.0 on the
same inputs: two generations in the CI image (`catthehacker/ubuntu:act-latest`, x86_64, glibc
2.39), one by this tool and one by the `tetra3rs` 0.14.0 Python wheel, gave identical bytes; the
same wheel on another x86_64 machine (glibc 2.43) gave the same size, the same 13 861 stars and
37 660 patterns, and 1 067 different bytes out of 1 462 884. The likely cause is the C library's
floating-point functions (`sinf`, `cosf`, …), which tetra3 calls through Rust's standard library;
it was not isolated further.

So the **reference platform is the CI image**, and the committed test database is its output. A
database regenerated elsewhere may fail `check` against a record written in CI: that is a platform
difference, not a corruption. If the CI image moves and the job reports that both generations
agree but differ from the committed file, regenerate the test database in the new image and commit
it with its record.

## The test database

`bases/test-20-24.t3db` and `bases/test-20-24.record`, committed, for the tests of the solver
(`4_Firmware/solve/`): they load it with `cyclops_stardb::test_base_path()`, and the stardb suite
(`tests/test_base.rs`) checks that it loads and matches its record, offline.

| | |
|---|---|
| band | 20° to 24° horizontal: the 16 mm lens (about 22°, see below) |
| `lattice_field_oversampling` | **10**, instead of tetra3's 100 |
| other parameters | tetra3's defaults (table above) |
| stars | 13 861, to magnitude 6.614, including the 70 Hipparcos stars |
| patterns | 37 660 |
| size | 1 462 884 bytes |
| SHA-256 | `b959c17284ffdb9d32a4497d9b33966e163fb3812ac7c639347ea5265b10edd7` |

The band is the 16 mm lens's own band, so that the test database covers a real field of view.
Within it, tetra3 builds patterns at a single scale (24°): the band's ratio, 1.2, is under
√`multiscale_step`. The lattice oversampling is lowered to keep the file small: at the default (100)
the same band is 3.3 MB, at 30 it is 2.3 MB.

What it solves, measured with tetra3 0.14.0's solver (through its Python wheel) on synthetic star
fields built from the database's own catalogue: 200 random pointings over the whole sky, a random
horizontal field of view in the band, a 1440 × 1080 pinhole image, the brightest 15 or 40 stars as
exact centroids. **191 of 200 solved** to better than 0.05°, with 15 as with 40 stars; the 9 others
were `no_match`. For comparison, oversampling 30 solved 197 and oversampling 100 solved 198 of the
same 200 fields (40 stars). A test that needs a field to solve should pick its pointing, not draw
it.

## The per-lens databases

Generated with the same tool when they are needed, with tetra3's default parameters and the band of
the lens. Two lenses are considered for Cyclops, a 16 mm and a 25 mm; on the IMX477's full active
area (4056 × 3040 pixels of 1.55 µm, 6.29 × 4.71 mm) their horizontal fields of view are:

| Lens | Horizontal field | Example band | Size | Stars | Patterns | Generation (CI, release build) |
|---|---|---|---|---|---|---|
| 16 mm | 22.2° | 20° to 24° | 3 297 740 bytes | 13 861 | 120 125 | 0.2 s |
| 25 mm | 14.4° | 13° to 16° | 13 901 525 bytes | 32 760 | 557 916 | 0.9 s |

The bands are examples around the nominal field, which a crop or binning mode, or the real focal
length, would move: the band of a lens is settled when the lens is, and goes on the command line.

**Where they live: nowhere in this repository, nor as CI artefacts.** At 3.3 MB and 13.9 MB, and
regenerated whenever a band or a tetra3 version changes, they would put a new multi-megabyte copy
in the git history each time, for files that take a second to rebuild from inputs that are pinned.
CI artefacts expire, and would hold bytes of the CI platform only. A per-lens database is generated
from the pinned catalogue by whoever needs it, with its record, and checked with `check`; whatever
puts one on the Pi is to generate it as part of that work. Only the test database, at 1.5 MB and needed
offline by the suite, is committed.
