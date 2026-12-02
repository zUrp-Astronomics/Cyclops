# cyclops-corpus — the real-sky corpus

**Date** : 2026-10-12
**Dernière révision** : 2026-11-14
**Statut** : actif — job `CI / corpus`: no false solution, and at least the floor of 20 images right of 23 (see [Results](#results))
**Référencé par** : `CLAUDE.md`, `4_Firmware/README.md`, `4_Firmware/solve/README.md`, `4_Firmware/ci/real-corpus.sh`

The witnesses of `cyclops-solve` are synthetic: they prove that the database and the parameters
can solve, not that a real sky is solved right — real optics, distortion, stars missing from the
catalogue, a real background, an image compressed by its camera. This corpus is that proof, on a
few real images: each is solved by `cyclops-solve` **at its default parameters but the time bound**,
which it runs without (`NO_TIME_BOUND`, `src/check.rs`, `params`), and the solution is judged
against a **reference solution independent of tetra3**. It does not measure performance: that is
the measurement campaign's, on the frames of Cyclops's own camera. The CI judges the solutions, not
the machine's speed: under the product's 5 s, an image a loaded runner slowed past the bound would
count as not right, and the count could fall under the floor on a code that is right. The time of
each image stays in the report, as information; no verdict depends on it. The other defaults are
the product's, not tuned to pass the corpus.

- [The images](#the-images)
- [From a JPEG to the stars](#from-a-jpeg-to-the-stars)
- [Expected field and bands](#expected-field-and-bands)
- [The reference](#the-reference)
- [When a solution is right](#when-a-solution-is-right)
- [The job](#the-job)
- [Results](#results)
- [Limits](#limits)

## The images

**Where they come from.** Every file of `examples/data/medium_fov/` of
[cedar-solve](https://github.com/smroid/cedar-solve) (Steven Rosenthal's fork of tetra3) at commit
`607e3f8da7db0743bb6a26037e21c40b6befe49a` — 23 JPEG images, **none left out**. The rule was fixed,
and the manifest committed, before `cyclops-solve` ran on any of them: no image is in the corpus,
or out of it, because of how it solves.

**How they are pinned.** `corpus.txt` gives each file's SHA-256; the job downloads them from that
commit (`raw.githubusercontent.com`) and `cyclops-corpus check` refuses any file whose fingerprint
differs. **They are not in this repository**: the licence of most of them does not say they may be
redistributed outside tetra3 (below).

**Their licences**, as cedar-solve states them in `examples/data/credits.txt`, verbatim:

> The 2019-07-29*.jpg files are copies of the test data files from the Tetra3 project
> (https://github.com/esa/tetra3). Used with permission under license terms "ESA/Gustav Pettersson
> CC BY-SA 3.0 IGO".
>
> The other images are provided by various parties with release to be used and published as
> Tetra3 test images.

- **The eight `2019-07-29T204726_*` images**: © ESA/Gustav Pettersson, CC BY-SA 3.0 IGO, the test
  images of ESA's tetra3 (whose repository holds two of them as 16-bit TIFFs, in `examples/data/`).
  ESA's README describes the camera: a FLIR Blackfly S BFS-U3-31S4M-C (Sony IMX265, binned 2 × 2)
  behind a Fujifilm HF35XA-5M 35 mm f/1.9 lens, **11.4°** of field; eight pointings of one night,
  at altitudes 40° and 60° and four azimuths.
- **The fifteen others**: released by their authors to be used and published as tetra3 test
  images; no author or licence is named per file. Cyclops uses them as test images of a tetra3
  solver and does not redistribute them.

**What they cover.** Fields of 10.1° to 20.3° — the order of Cyclops's lenses (14.4° and 22.2°),
nearer the narrow one — over both hemispheres, from Cassiopeia and Ursa Major to Scorpius:

| Image | Size | Field | Where | What |
|---|---|---|---|---|
| `2019-07-29T204726_Alt40_Azi-135_Try1.jpg` | 1024 × 768 | 11.4° | Serpens, Boötes | ESA, grey |
| `2019-07-29T204726_Alt40_Azi-45_Try1.jpg` | 1024 × 768 | 11.4° | Ursa Major | ESA; high galactic latitude, poor: 144 stars |
| `2019-07-29T204726_Alt40_Azi135_Try1.jpg` | 1024 × 768 | 11.4° | Aquila | ESA; Milky Way, dense |
| `2019-07-29T204726_Alt40_Azi45_Try1.jpg` | 1024 × 768 | 11.4° | Cassiopeia | ESA; Milky Way, dense |
| `2019-07-29T204726_Alt60_Azi-135_Try1.jpg` | 1024 × 768 | 11.4° | Corona Borealis, Hercules | ESA |
| `2019-07-29T204726_Alt60_Azi-45_Try1.jpg` | 1024 × 768 | 11.4° | Draco | ESA |
| `2019-07-29T204726_Alt60_Azi135_Try1.jpg` | 1024 × 768 | 11.4° | Lyra, Cygnus | ESA; Milky Way, densest: 768 stars |
| `2019-07-29T204726_Alt60_Azi45_Try1.jpg` | 1024 × 768 | 11.4° | Cepheus, Cygnus | ESA; Milky Way |
| `crappy.jpg` | 507 × 507 | 10.2° | Perseus | colour, 72″ a pixel |
| `discord_seoul3.jpg` | 1080 × 1920 | 11.5° | Scorpius | colour, portrait, city sky: 24 stars |
| `discord_seoul4.jpg` | 1080 × 1701 | 11.4° | Sagittarius | colour, portrait, city sky: 30 stars |
| `hale_bopp.jpg` | 917 × 600 | 15.5° | Perseus | colour, named for comet Hale-Bopp |
| `jan1_g90_e100ms.jpg` | 1280 × 960 | 11.0° | Taurus | grey, 100 ms |
| `jan1_g90_e50ms.jpg` | 1280 × 960 | 11.0° | Taurus | grey, the same field at 50 ms |
| `orion2.jpg` | 507 × 507 | 10.2° | Orion | colour, 72″ a pixel |
| `orion_belt.jpg` | 512 × 512 | 10.2° | Orion | colour, 72″ a pixel |
| `orion_trees.jpg` | 507 × 507 | 10.2° | Orion | colour, trees across the field |
| `pleiades.jpg` | 512 × 512 | 10.2° | Taurus, the Pleiades | colour |
| `roof.jpg` | 507 × 507 | 10.2° | Camelopardalis | colour, a roof across the field: 47 stars |
| `test2_g100_e50ms.jpg` | 1280 × 960 | 10.9° | Hercules, Vulpecula | grey |
| `test_5mp_g100_e50ms.jpg` | 1280 × 960 | 11.0° | Aquila | grey |
| `tree.jpg` | 512 × 512 | 10.1° | Ophiuchus, Serpens | colour, a tree across the field |
| `virgo.jpg` | 1920 × 1080 | 20.3° | Virgo | colour; galactic pole, poor |

The size, field and position are the reference's; the numbers of stars, `cyclops-solve`'s
extraction.

## From a JPEG to the stars

`cyclops-solve` reads the camera's frames only: the product never receives a JPEG, and a decoder
of a format it never receives would be an input to prove, for nothing (#268). The corpus decodes
its images itself, with the `image` crate's JPEG decoder (zune-jpeg) — the only codec built in —
into the luminance image `cyclops-solve` solves (`Image::from_luminance`, then `Solver::process`;
`src/jpeg.rs`):

- **a grey JPEG**: each pixel is its value, 0 to 255;
- **a colour JPEG**: each pixel is the **sum of its red, green and blue values**, 0 to 765, for
  the reason `cyclops-solve`'s superpixel sums its four sites: no weighting, a star's colour
  changes its brightness as little as a sum can, and the image keeps its size and grid;
- **the values as stored**: no gamma is undone. A JPEG's values are usually not linear in the
  light; the extraction thresholds against the background's own noise, so a monotonic encoding
  moves its detections little, but it weighs a centroid's pixels differently;
- **the pixel grid as stored**: no EXIF orientation is applied, so the image's up direction (its
  roll) is that of its first stored line;
- the size is read from the file's header and checked against the IMX477's full frame
  (`cyclops-solve`'s bound) before any pixel is decoded. The decoder is lenient: a file cut short
  decodes, the missing part filled in — the corpus pins every file's SHA-256.

There is no superpixel: a JPEG is already one value per pixel per channel, at its own resolution.
The decoding counts in the extraction time, as it did when `cyclops-solve` decoded the JPEGs
itself: the times below are comparable across #268. A file that does not decode is an `ERROR` of
the run, not judged.

`tests/jpeg.rs` proves it: a grey JPEG to its values, a colour one to the sum of its channels, one
too large refused before decoding, what is not one refused, and a synthetic sky of the test
database (Pegasus across 0h, 21°, a witness of `cyclops-solve`) as an 8-bit grey JPEG — a quarter
of the levels, its brightest stars clipped, compressed at quality 95 — read so and solved at the
default validity parameters, under no time bound, as the real images of the corpus are (any bound
would make its verdict depend on the machine's speed), undated, within the witnesses' tolerances
(measured:
0.5″ off, 72 stars matched).

## Expected field and bands

`cyclops-solve` is given each image's **expected horizontal field**, as Cyclops is given its
lens's: it centres the field gate (default ± 5 %) and the solver's field search. For the eight ESA
images it is the field their source states, 11.4°; the other images come with no camera
description, so it is the horizontal field the reference measured, rounded to 0.1° (`corpus.txt`).
The gate then checks a solution's scale against a field known to about 0.5 %.

**The band rule.** Each image is solved with a database generated in the job by `cyclops-stardb`,
at tetra3's default parameters, for a band **centred on its expected field**: from
`field × (1 − m)` to `field × (1 + m)`. The margin `m` is written once in `corpus.txt`
(`margin 0.10`, **± 10 %**, the design's default for the band of a database), and was committed
before any run under the rule; it is not adjusted after one. **No band is chosen by hand**:
`cyclops-corpus plan` derives them, one per distinct expected field — eight databases, from
`fov-10.1` (9.09° to 11.11°) to `fov-20.3` (18.27° to 22.33°), each named `fov-<field>`.

Why the rule: with bands drawn by hand to hold the fields (`10-12` for 21 images, `14-17`,
`19-23`), the first run left three 10.2° images unsolved at the lower edge of `10-12`, which
solve with a band centred on their field ([Results](#results), history). Where a field sits in
its database's band matters to tetra3; the rule takes that choice away from the corpus.

## The reference

**astrometry.net**, `solve-field`, from Debian trixie's `main`: `astrometry.net` **0.97+dfsg-2**,
with the Tycho-2 index files of `astrometry-data-tycho2-10-19-littleendian` **2-5** (quads of 60′
to 2000′). Both versions are pinned in `corpus/paquets-ci`. The index files' licence is
BSD-2-Clause, by the written agreement of Tycho-2's author that Debian records in the package's
`copyright` file; they are installed in the job, not distributed with Cyclops.

It is independent of tetra3 at every step: its own star extraction (from the image file), its own
catalogue (Tycho-2, where tetra3's databases come from Gaia DR3), its own algorithm (quads, then a
verification and a SIP distortion fit). Its options:

```
solve-field --overwrite --no-plots --new-fits none --crpix-center
            --scale-units degwidth --scale-low 5 --scale-high 40 --cpulimit 120
```

The scale range, 5° to 40° of width, owes nothing to the expected field. `--crpix-center` puts the
tangent point at the image centre.

**What is read from it** (`src/reference.rs`), through astrometry.net's own tools (`wcsinfo`,
`wcs-xy2rd`), so that no WCS is evaluated by this code:

- `solve-field` reads a JPEG as stored, first line first: its pixel `(x, y)`, 1-based, is the
  centre of column `x − 1`, line `y − 1`, with `y` growing downwards. tetra3's image centre,
  `((W − 1)/2, (H − 1)/2)` in 0-based pixel centres, is `((W + 1)/2, (H + 1)/2)` there.
- **Centre**: the sky position of that pixel.
- **Roll**: the position angle at the centre of the point a quarter of the height above it — the
  very definition `cyclops-solve` uses for its own roll (`4_Firmware/solve/src/solver.rs`). Checked
  against `solve-field`'s own printout on `hale_bopp.jpg`: its "up is −105.83° E of N" is for the
  last line's direction (FITS +y); the first line's is 74.17°, and this reading gives 74.13°.
- **Field**: the angle between the middles of the left and right edges (`x = 0.5` and
  `x = W + 0.5`): `2 atan(W / 2f)` for a gnomonic image, tetra3's definition. It equals
  `solve-field`'s printed field size (15.4558° on `hale_bopp.jpg`).
- **Parity**: the image is mirrored when its right edge lies East of its up direction. Every
  reference of the corpus is direct (right edge 270° from up, West).
- **Its own precision**: the RMS distance, over the stars it matched, between where its solution
  places each star and the star's catalogue position, read from its `.corr` table.

## When a solution is right

A solution is right when it agrees with the reference on all four (`src/judge.rs`):

| What | Tolerance | Why |
|---|---|---|
| centre | 2 pixels of the image + the reference's RMS | two fits of the same stars agree to a fraction of a pixel; the rest covers their different distortion models at the centre. The reference's RMS per star is added whole: it bounds its centre's own error, which is about RMS/√N |
| roll | 0.5° | 5.6 pixels at the corner of a 1024 × 768 image |
| field | 1 % | 5 pixels at the edges of a 1024-pixel image; tetra3 takes the field from the pattern it matched, which a lens's distortion shifts, where the reference measures it edge to edge |
| parity | the same | |

On the corpus, 2 pixels are 61″ to 145″, and the centre tolerances run from 67″ to 289″.
A false solution lands degrees away, at another scale or another orientation: these tolerances are
one to two orders of magnitude tighter. They tell right from false; **they are not the measure of
the solver's precision**, which is the campaign's.

**Verdicts.** For each image: `right`; `FALSE`, a valid solution outside a tolerance (it lists
what it misses); `MISSING`, no valid solution where the reference has one (a solution turned down
by validity is reported with its offsets); `NO-REFERENCE`, the reference did not solve the image;
`ERROR`, the image or its database could not be used. What the job asserts on these verdicts:
[The job](#the-job).

## The job

`CI / corpus` (`.gitea/workflows/ci.yml`) runs `4_Firmware/ci/real-corpus.sh` in a fresh
`debian:trixie` container: system packages (astrometry.net and its index pinned), the build, the
catalogue (pinned, checked by SHA-256), one database per band, the images, the reference, then
`cyclops-corpus check`. In the job, the steps of its chains pose the tools from the runner's cache
(the pinned Rust, and the apt set of `corpus/paquets-ci`: the linker, netpbm, astrometry.net and
its index), and the catalogue and the images are downloaded once per SHA-256, then read from the
same cache (`ci/pinned.sh`): a warm run downloads none of them. It takes a few minutes.

**What it asserts** (`src/check.rs`, `assess`):

- **no false solution, in hard**: a single `FALSE` fails the job, whatever else;
- **a floor of images right**: the number of `right` must not fall under the `floor` of
  `corpus.txt`. The floor is the count measured once under the band rule, written with the date
  and the commit of that measurement; it is not tuned afterwards. A manifest without a floor
  fails the job: that run is the floor's measurement.

The images still not right at the measurement are listed in `corpus.txt` as **known failures**
(`known`: the image, what `cyclops-solve` returned, the reason), with their output below
([Results](#results)): they are to be taken up in the measurement campaign, on the raw frames of
Cyclops's camera. A known failure that starts to solve right is good news, not a fault: the report
says so. An image neither right nor known is listed apart in the report; it fails the job only
through the floor.

**Replay**, from the repository's root (the script installs system packages: in a container only):

```
docker run --rm -v "$PWD":/cyclops -w /cyclops debian:trixie bash 4_Firmware/ci/real-corpus.sh
```

**The report**, at the end of the job's log: one `key=value` line per image — its band, the
verdict, whether it is a known failure;
`cyclops-solve`'s result, stars extracted, extraction and solve times, solution, matched stars and
false-match probability, or its failure and reason; the reference's centre, roll, field, parity,
matched stars and RMS; the centre tolerance and the offsets — then a table:

```
verdict      image          fov  centre off (tol)          result    roll  field matched  stars   extract     solve
right        hale_bopp.jpg 15.5    12.8" (130")            solved   0.06°  0.03%      72    892   24.1 ms    1.1 ms
corpus images=23 right=17 false=0 missing=6 unjudged=0
```

`cyclops-corpus plan` prints what the job downloads and generates; `cyclops-corpus help`, the
command line.

## Results

### Under the band rule: the floor

Run `CI / corpus` of 2026-10-12 (Gitea run 1682), commit `c350bf7`: the band rule, margin ± 10 %,
written before the run; `cyclops-solve` at its default parameters, unchanged. **20 right, 0 false,
3 missing.** That is the **floor**, written in `corpus.txt` (`floor 20 2026-10-12 c350bf7`). It was
measured under the product's 5 s bound, which the corpus ran under then; no image came near it (the
slowest, 50 ms), so running without a bound, as the corpus does since, changes none of its verdicts.

| Verdict | Image | Band | Centre off (tol) | Roll off | Field off | Matched | Stars | Extraction | Solve |
|---|---|---|---|---|---|---|---|---|---|
| right | `…Alt40_Azi-135…` | 10.26°–12.54° | 6.7″ (85″) | 0.01° | 0.06 % | 61 | 344 | 8.0 ms | 0.4 ms |
| right | `…Alt40_Azi-45…` | 10.26°–12.54° | 11.2″ (85″) | 0.02° | 0.01 % | 53 | 144 | 5.6 ms | 0.2 ms |
| right | `…Alt40_Azi135…` | 10.26°–12.54° | 3.2″ (89″) | 0.00° | 0.04 % | 94 | 408 | 4.6 ms | 0.5 ms |
| right | `…Alt40_Azi45…` | 10.26°–12.54° | 3.3″ (91″) | 0.00° | 0.02 % | 96 | 477 | 4.4 ms | 0.5 ms |
| right | `…Alt60_Azi-135…` | 10.26°–12.54° | 3.2″ (85″) | 0.02° | 0.04 % | 47 | 531 | 4.6 ms | 0.6 ms |
| right | `…Alt60_Azi-45…` | 10.26°–12.54° | 2.5″ (87″) | 0.02° | 0.01 % | 52 | 429 | 4.8 ms | 0.2 ms |
| right | `…Alt60_Azi135…` | 10.26°–12.54° | 1.8″ (86″) | 0.01° | 0.01 % | 70 | 768 | 4.9 ms | 1.3 ms |
| right | `…Alt60_Azi45…` | 10.26°–12.54° | 2.9″ (88″) | 0.02° | 0.04 % | 60 | 671 | 4.9 ms | 0.6 ms |
| right | `crappy.jpg` | 9.18°–11.22° | 45.0″ (156″) | 0.07° | 0.10 % | 76 | 347 | 3.1 ms | 0.6 ms |
| right | `discord_seoul3.jpg` | 10.35°–12.65° | 94.2″ (133″) | 0.11° | 0.04 % | 14 | 24 | 22.5 ms | 0.2 ms |
| right | `discord_seoul4.jpg` | 10.26°–12.54° | 54.7″ (109″) | 0.06° | 0.21 % | 20 | 30 | 19.5 ms | 0.4 ms |
| right | `hale_bopp.jpg` | 13.95°–17.05° | 12.7″ (130″) | 0.06° | 0.03 % | 73 | 892 | 10.0 ms | 0.7 ms |
| right | `jan1_g90_e100ms.jpg` | 9.9°–12.1° | 2.0″ (67″) | 0.00° | 0.04 % | 58 | 101 | 12.2 ms | 0.2 ms |
| right | `jan1_g90_e50ms.jpg` | 9.9°–12.1° | 3.8″ (76″) | 0.00° | 0.04 % | 33 | 54 | 8.4 ms | 0.1 ms |
| **MISSING, known** | `orion2.jpg` | 9.18°–11.22° | — (178″) | | | | 513 | 2.5 ms | 8.5 ms, no match |
| right | `orion_belt.jpg` | 9.18°–11.22° | 5.3″ (242″) | 0.06° | 0.27 % | 116 | 226 | 2.7 ms | 0.6 ms |
| **MISSING, known** | `orion_trees.jpg` | 9.18°–11.22° | — (214″) | | | | 269 | 2.1 ms | 8.7 ms, no match |
| right | `pleiades.jpg` | 9.18°–11.22° | 14.1″ (175″) | 0.01° | 0.01 % | 77 | 158 | 1.9 ms | 4.5 ms |
| right | `roof.jpg` | 9.18°–11.22° | 45.4″ (289″) | 0.02° | 0.34 % | 32 | 47 | 1.8 ms | 0.4 ms |
| right | `test2_g100_e50ms.jpg` | 9.81°–11.99° | 4.2″ (79″) | 0.01° | 0.51 % | 101 | 144 | 13.2 ms | 0.4 ms |
| right | `test_5mp_g100_e50ms.jpg` | 9.9°–12.1° | 2.7″ (69″) | 0.01° | 0.03 % | 56 | 73 | 9.5 ms | 0.2 ms |
| right | `tree.jpg` | 9.09°–11.11° | 23.3″ (200″) | 0.18° | 0.49 % | 33 | 138 | 2.6 ms | 8.6 ms |
| **MISSING, known** | `virgo.jpg` | 18.27°–22.33° | — (129″) | | | | 280 | 29.7 ms | 19.9 ms, no match |

Times are of the CI machine (x86_64), not of the Pi.

**What it shows.**

- **Still no false solution.** The 17 images right before are right again, within a few
  arcseconds of where they were.
- **The three band-edge images now solve right**: `crappy.jpg`, `pleiades.jpg` and `roof.jpg`,
  10.2° fields that sat at the lower edge of the hand-drawn `10-12` band, solve with the band
  centred on them (9.18° to 11.22°), as the diagnosis of the first run found off CI ([History](#history-bands-drawn-by-hand)). Nothing else changed:
  not the defaults, not the extraction, not the corpus.
- **Three known failures remain**, listed in `corpus.txt` (`known`) and to be taken up in the
  measurement campaign, on the raw frames of Cyclops's camera. All three are `no-match`: the
  solver tried every pattern, well within the 5 s bound it then ran under, and accepted none; no
  timeout, no validity rejection.

| Image | Output at the measurement | Why it is thought to fail |
|---|---|---|
| `orion2.jpg` | `no-match`, 513 stars, extraction 2.5 ms, solve 8.5 ms | a JPEG processed by a third party's camera, 507 × 507 at 72″ a pixel; fails with any band and any colour conversion |
| `orion_trees.jpg` | `no-match`, 269 stars, extraction 2.1 ms, solve 8.7 ms | a JPEG processed by a third party's camera, trees across the field; fails with any band and any colour conversion |
| `virgo.jpg` | `no-match`, 280 stars, extraction 29.7 ms, solve 19.9 ms | a JPEG processed by a third party's camera, galactic pole, a poor field; fails with an 18° to 22° band as with 18.27° to 22.33°, and with any colour conversion |

### History: bands drawn by hand

Run `CI / corpus` of 2026-10-11 (Gitea run 1621), commit `429a593`, on the corpus as committed
before `cyclops-solve` first ran on it. **17 right, 0 false, 6 missing.**

| Verdict | Image | Field | Centre off (tol) | Roll off | Field off | Matched | Stars | Extraction | Solve |
|---|---|---|---|---|---|---|---|---|---|
| right | `…Alt40_Azi-135…` | 11.4° | 6.7″ (85″) | 0.01° | 0.06 % | 61 | 344 | 21.0 ms | 0.9 ms |
| right | `…Alt40_Azi-45…` | 11.4° | 11.3″ (85″) | 0.02° | 0.01 % | 54 | 144 | 13.4 ms | 0.6 ms |
| right | `…Alt40_Azi135…` | 11.4° | 3.1″ (89″) | 0.00° | 0.04 % | 95 | 408 | 15.7 ms | 1.4 ms |
| right | `…Alt40_Azi45…` | 11.4° | 3.3″ (91″) | 0.00° | 0.02 % | 96 | 477 | 14.7 ms | 1.4 ms |
| right | `…Alt60_Azi-135…` | 11.4° | 3.2″ (85″) | 0.02° | 0.04 % | 47 | 531 | 14.1 ms | 1.4 ms |
| right | `…Alt60_Azi-45…` | 11.4° | 2.5″ (87″) | 0.02° | 0.01 % | 54 | 429 | 15.3 ms | 1.0 ms |
| right | `…Alt60_Azi135…` | 11.4° | 1.8″ (86″) | 0.01° | 0.01 % | 70 | 768 | 19.1 ms | 4.5 ms |
| right | `…Alt60_Azi45…` | 11.4° | 2.9″ (88″) | 0.02° | 0.04 % | 60 | 671 | 12.5 ms | 3.5 ms |
| **MISSING** | `crappy.jpg` | 10.2° | — (156″) | | | | 347 | 7.3 ms | 22.0 ms, no match |
| right | `discord_seoul3.jpg` | 11.5° | 94.2″ (133″) | 0.11° | 0.04 % | 14 | 24 | 91.3 ms | 0.5 ms |
| right | `discord_seoul4.jpg` | 11.4° | 54.7″ (109″) | 0.06° | 0.21 % | 20 | 30 | 40.2 ms | 1.6 ms |
| right | `hale_bopp.jpg` | 15.5° | 12.8″ (130″) | 0.06° | 0.03 % | 72 | 892 | 24.1 ms | 1.1 ms |
| right | `jan1_g90_e100ms.jpg` | 11.0° | 2.1″ (67″) | 0.00° | 0.04 % | 57 | 101 | 24.9 ms | 0.5 ms |
| right | `jan1_g90_e50ms.jpg` | 11.0° | 3.8″ (76″) | 0.00° | 0.04 % | 33 | 54 | 22.4 ms | 0.3 ms |
| **MISSING** | `orion2.jpg` | 10.2° | — (178″) | | | | 513 | 5.5 ms | 31.6 ms, no match |
| right | `orion_belt.jpg` | 10.2° | 5.8″ (242″) | 0.05° | 0.27 % | 115 | 226 | 5.8 ms | 1.2 ms |
| **MISSING** | `orion_trees.jpg` | 10.2° | — (214″) | | | | 269 | 7.2 ms | 25.9 ms, no match |
| **MISSING** | `pleiades.jpg` | 10.2° | — (175″) | | | | 158 | 4.7 ms | 24.2 ms, no match |
| **MISSING** | `roof.jpg` | 10.2° | — (289″) | | | | 47 | 4.6 ms | 24.7 ms, no match |
| right | `test2_g100_e50ms.jpg` | 10.9° | 5.3″ (79″) | 0.00° | 0.51 % | 99 | 144 | 24.3 ms | 0.9 ms |
| right | `test_5mp_g100_e50ms.jpg` | 11.0° | 2.7″ (69″) | 0.01° | 0.03 % | 56 | 73 | 24.0 ms | 0.5 ms |
| right | `tree.jpg` | 10.1° | 23.0″ (200″) | 0.18° | 0.49 % | 32 | 138 | 6.9 ms | 22.0 ms |
| **MISSING** | `virgo.jpg` | 20.3° | — (129″) | | | | 280 | 66.2 ms | 45.2 ms, no match |

Times are of the CI machine (x86_64), not of the Pi.

**What it shows.**

- **No false solution.** Every solution `cyclops-solve` accepted is within a few arcseconds of the
  reference on the good images (1.8″ to 11.3″ on the ESA set, 3 % to 13 % of the tolerance), and
  within the tolerance on the hardest (`discord_seoul3.jpg`, a city sky with 24 stars: 94″ of
  133″, where the reference itself fits its stars to 57″).
- **Six real images are not solved** under the default parameters. Every one is `no-match`: the
  solver tried every pattern within the time bound (22 to 45 ms) and accepted none — no timeout,
  no validity rejection, and the extraction found 47 to 513 stars. Five are the 507 or 512-pixel
  colour images at 72″ a pixel; the sixth, `virgo.jpg`, the only image of the 16 mm lens's band.
- **Diagnosis, outside CI** (on a PC, databases generated there; not part of the job): with
  databases whose band is centred on the field — 9° to 11°, or 9.5° to 11°, instead of 10° to 12°
  for the 10.1° and 10.2° images — `crappy.jpg`, `pleiades.jpg` and `roof.jpg` solve; `orion2.jpg`
  and `orion_trees.jpg` still do not, nor does `virgo.jpg` with an 18° to 22° band. Converting the
  colour images to grey by weighted luminance, or taking their green channel, instead of summing
  the channels, changes none of the three. So: the place of a field in its database's band matters
  for tetra3 (a field at the band's lower edge failed where a centred band solves it); and three
  images fail whatever the band and the conversion.

What to change — the bands of Cyclops's databases, the extraction, the solver's parameters, or the
corpus's expectations — was a design decision, not this corpus's. It was taken: the band rule
([Expected field and bands](#expected-field-and-bands)), and the floor measured under it (above).
The defaults are not tuned here and no image is taken out.

## Limits

- **Few images, mostly near 11°.** One image at 15.5°, one at 20.3°, none between 22° and 30°:
  the 16 mm lens's band (20° to 24°) is covered by `virgo.jpg` alone. Real-sky images of 20° to 30°
  with a licence that allows this use were not found within this ticket.
- **JPEGs, not raw frames.** Every image went through a camera's processing — demosaicing, a
  tone curve, compression — and some through more (crops, resizing, a phone's pipeline). Cyclops's
  frames are raw: the campaign is on those.
- **The margin is the default, not a measure.** ± 10 % is the design's default for a database's
  band, not a measured value: the measurement campaign sets the final one.
- **The reference is one tool.** A false reference would make a right solution look false — never
  the other way round silently: the job would fail on it, and the image would be looked at.
