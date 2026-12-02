# cyclops-solve

**Date** : 2026-10-11
**Dernière révision** : 2026-11-27
**Statut** : actif — proven on PC on synthetic images, Bayer (IMX477) and monochrome (IMX296); confronted with real skies by `4_Firmware/corpus/`; the guide scope's field (2.3°, its own database) measured on the host (#260); not run on a Pi yet
**Référencé par** : `CLAUDE.md`, `4_Firmware/README.md`, `4_Firmware/capture/README.md`, `4_Firmware/corpus/README.md`, `4_Firmware/image/README.md`

The resolution component of Cyclops, the code that tells where the tube really points. It takes
**one image** and returns **either a valid solution** — position, orientation, field, matched
stars, quality indicators — **or a typed failure** with its reason. In both cases it returns the
**extraction and solve times**, measured apart, and the **sensor timestamp** of the image when it
has one: a solution is dated by its image, not by the end of its computation.

It is device code: it runs on the Pi, and builds and is tested on any PC. The solver is
[tetra3](https://github.com/ssmichael1/tetra3rs) (crate `tetra3`, pinned `=0.14.0`, the version of
`cyclops-stardb`), and so is the star extraction (its `image` feature). No other solver, no other
extractor.

- [What it returns](#what-it-returns)
- [From the frame to the stars](#from-the-frame-to-the-stars)
- [The extraction](#the-extraction)
- [Validity](#validity)
- [The time bound](#the-time-bound)
- [The database](#the-database)
- [What the suite proves](#what-the-suite-proves)
- [The program](#the-program)
- [On the Pi](#on-the-pi)
- [The guide scope's field](#the-guide-scopes-field)
- [Limits](#limits)

## What it returns

`Solver::process` (a luminance image) and `Solver::process_frame` (a `.cyraw` frame) return an
`Outcome` (`src/outcome.rs`):

| Field | What |
|---|---|
| `sensor_timestamp_ns` | start of exposure of the frame, ns of `CLOCK_BOOTTIME` (`capture/FORMAT.md`); `None` for an image not from the sensor (a luminance buffer) |
| `extraction` | time from the frame to the star list: raw conversion and extraction |
| `solve` | time in the solver; `None` when it did not run |
| `stars_extracted` | stars the extraction found |
| `result` | `Ok(Solution)` or `Err(Failure)` |

A `Solution` holds the right ascension and declination of the image centre (ICRS, J2000, degrees),
the **roll** — the position angle of the image's up direction (towards its first line), from
celestial North through East — the horizontal field of view, whether the image is mirrored, the
number of matched stars, and the quality indicators tetra3 computes: the false-match probability
bound, the RMS, 90th-percentile and largest residuals, and the 1σ uncertainty of the centre.

A `Failure` is one of:

| Failure | When |
|---|---|
| `Image` | a frame or buffer that cannot be made into an image: pixel format not read, stride or data too short, larger than the IMX477's full frame |
| `FieldOutsideDatabase` | the field the image is expected to have is outside the database's band: the database is for another lens |
| `Extraction` | tetra3's extraction refused the image |
| `Timeout` | the time bound was reached, at the extraction or in the solver |
| `TooFewStars` | fewer stars than a pattern and its check need (five) |
| `NoMatch` | the solver tried every pattern and accepted none |
| `SolverConfig` | the solver refused its configuration |
| `Rejected` | the solver returned a solution that fails validity: the solution, and every condition it fails |

## From the frame to the stars

A `.cyraw` frame is packed CSI-2 (`capture/FORMAT.md`), and **its pixel format chooses how it is
read**, not the camera's model — the IMX296 exists in colour and in monochrome under the same
model name, and the format is what says what the bytes hold (`src/image.rs`):

| Formats | Sensor | Read as |
|---|---|---|
| `SRGGB12_CSI2P`, `SRGGB10_CSI2P` and their kin, in any of the four Bayer orders | IMX477 (and the colour IMX296) | a Bayer mosaic, by 2×2 superpixel |
| `R10_CSI2P`, `R12_CSI2P` | the monochrome IMX296 (`R10_CSI2P`, its only format) | a monochrome frame, at full resolution |

Any other format is an `Image` failure; so is an unpacked one (`R10`, `SRGGB12`), which the Pi's
raw stream does not deliver by default.

### A Bayer frame: the 2×2 superpixel

**The choice: the 2×2 superpixel.** Each 2×2 cell of the mosaic — one red, two green, one blue
site — becomes one pixel, the sum of its four values (`src/image.rs`). The image is half the frame
in each direction and covers the same field: 1014 × 760 for the 2×2 binned mode (2028 × 1520), 2028
× 1520 for the full frame.

- **No interpolation.** A pixel is the sum of four measured values; a star's flux is kept.
- **No mosaic pattern in the image.** A mosaic read as grey shows its two-pixel period wherever
  the sky or a star has a colour: a checkerboard that the background estimate and the extraction's
  matched filter would take for signal or noise.
- **Order-free.** The four Bayer orders, which follow the sensor's flips, give the same sum.
- **A quarter of the pixels** for the extraction, whose cost is proportional to them.
- **The price is resolution:** half the frame's. On a 22° field, a pixel of the 2×2 binned mode's
  image covers 78″, of the full frame's 39″. The suite's witnesses solve their centre to under 1″
  at 78″ a pixel.

An odd last line or column, with no complete cell, is dropped.

### A monochrome frame: full resolution

**The choice: each pixel as it is.** The image is the frame, pixel for pixel, its 10 (or 12) bit
values as read: 1456 × 1088 for the IMX296.

- **Nothing to undo.** The superpixel is there for the mosaic: its pattern, its colours, its
  orders. A monochrome sensor has no colour filter; each pixel already measures all the light that
  reached it.
- **Binning would only cost resolution.** Behind the 16 mm lens, an IMX296 pixel covers 44″ (17.8°
  over 1456 pixels); summed 2×2, 88″ — coarser than the IMX477's 2×2 binned superpixel (78″), the
  coarsest image the suite proves. At full resolution it sits between the IMX477's two modes (39″
  and 78″), where the witnesses solve their centre to under 1″. And a star spread over few pixels
  already, binned, would leave the extraction's 1.5-pixel matched filter little to fit.
- **The cost is bounded.** 1.58 million pixels to extract: twice the IMX477's binned superpixel
  image, half its full-frame one. The Pi measurement (below) says what that takes on the Zero 2 W;
  binning stays the remedy if it is too slow.

### The size bound

The image is bounded at the IMX477's full frame, 4056 × 3040 pixels; larger is refused, because the
size is what bounds the extraction's time and memory (below). Every IMX477 mode's superpixel image
fits, and so does the IMX296's full frame.

It reads the camera's frames and no other format: the product receives nothing else. A host tool
whose images come in another format decodes them to luminance itself and calls
`Solver::process` — the real-sky corpus its JPEGs (`4_Firmware/corpus/README.md`, "From a JPEG to
the stars", #268).

## The extraction

**The extraction** is tetra3's `CentroidExtractor`, at tetra3's default configuration
(`CentroidExtractionConfig::default()`: 5σ threshold over a background estimated on 64-pixel
blocks, 1.5-pixel matched filter, blobs of 3 to 10 000 pixels, elongation under 3, sharpness under
0.9 against hot pixels). It is not tuned: real frames are for that.

### The threads

tetra3 is built with its `parallel` feature (`Cargo.toml`), which spreads the extraction over
threads — its background grid, its detection mask, its run sweep, its measures of each star — and
the check of a database at its loading (the `max_star_index` of tetra3's validation). The search is
not parallel.

- **The setting: `Params::threads`, `--threads <N>` on the command line, 1 by default.** On the Pi
  the solver shares the four cores with the camera, the liaison and the other processes, while
  the relative measurement runs at 5 to 10 Hz: how many it takes is for the measurement of E-2 to
  decide, not for this component to take by default.
- **Its bound: from 1 to the machine's cores**, as `std::thread::available_parallelism` counts them
  (1 if the system does not tell). Outside it, `Solver::load` refuses the parameters, and
  `cyclops-solve` its command line (exit status 2), with a reason that says the bound: `<N> threads: the
  thread count must be from 1 to <cores>, this machine's cores` (4 on the Zero 2 W).
- **The pool is the solver's own.** `Solver::load` builds a rayon pool of that many threads
  (named `cyclops-solve-<i>`), and every call into tetra3 runs inside it (`ThreadPool::install`):
  the database's check at the loading, the extraction and the solve of every image. tetra3 has no
  setting of its own: it reads the size of the pool it runs in, and so does numeris, which sizes
  its parallel threshold on it. So 1 thread is 1 thread, and nothing runs in rayon's global pool.
- **The results do not depend on it**: the same stars, in the same order, and the same solution,
  to the bit, on 1, 2 and 4 threads (`tests/threads.rs`, below), as tetra3 and numeris declare.
- **The feature reaches `cyclops-stardb` too**: Cargo unifies features, so every build that holds
  `cyclops-solve` (the workspace, the corpus, the bench data) compiles the generator's tetra3 with
  `parallel`. A database's bytes do not change: the only parallel step of a generation is its
  self-check, after the bytes are written, a maximum of integers; and the numeris paths that
  compute differently under rayon (`imageproc`, `fft`) are not called by a generation.

**Measured on PC**, 2026-10-19: Intel Core Ultra 7 265H, 12 logical CPUs seen by Linux 6.6 under
WSL2, release build, Rust 1.99.0. The frame: the synthetic IMX296 full frame of `synth` (1456 ×
1088, `R10_CSI2P`) at 187.5°, −60°, roll 180°, 23.5° on the test database; 262 stars extracted,
127 matched, the same solution in every configuration. Each run loads the database and solves the
frame ten times; 60 runs of each configuration, interleaved (600 solves each). **The machine was
shared** — load average 18 to 22 over its 12 CPUs, other jobs running — so the medians carry that
load and the minimums are closer to what the code costs on an idle machine. In milliseconds,
median (minimum):

| Build | Extraction | Database loading (`load_ms`) | Total (`total_ms`) |
|---|---|---|---|
| without `parallel` (the build before #228), the reference | 8.36 (5.42) | 2.69 (2.16) | 9.23 (6.05) |
| `parallel`, 1 thread | 8.56 (6.18) | 2.99 (2.32) | 9.38 (6.77) |
| `parallel`, 2 threads | 7.29 (3.62) | 3.11 (2.37) | 8.02 (4.19) |
| `parallel`, 4 threads | 6.58 (2.84) | 3.30 (2.42) | 7.36 (3.41) |

- **On 1 thread the feature is slower than the reference**: +0.20 ms of extraction at the median
  (+2 %), +0.76 ms at the minimum (+14 %). It compiles other code even on one thread — the run
  sweep in bands of 64 lines, the grain of its tasks — and goes through the pool. This is
  accepted: the product chooses its thread count by the measurement of E-2 on the Pi.
- **The loading costs 0.2 to 0.6 ms more**: `load_ms` now includes the making of the pool (its
  threads started) before the database's check.
- On more threads the extraction falls to about half at the minimum on 2 threads, a little less
  again on 4; under the machine's load, the median gains less.
- `total_ms` is the extraction and the solve (the solve is under 1 ms here), not the loading.

## Validity

A solution is used only if it passes **three** conditions (`src/validity.rs`), each checked on the
solution itself:

| Condition | Default | Why this value |
|---|---|---|
| **the solver's acceptance at its threshold**: false-match probability under the threshold, which is also the one the solver searches with | `1e-5` | tetra3's own default, the one the criterion of zero false solutions is to be measured at; written here so that another tetra3 version cannot move it |
| **enough matched stars** | `10` | twice the five a lost-in-space solve needs at the least |
| **the field gate**: solved horizontal field within `expected × (1 ± tolerance)` | `0.05` | about ±1.1° on the 16 mm lens's 22.2°: a focal length a few percent off its marking passes, a pattern matched at another scale does not |

The **expected field** is the one the lens gives, passed with each image. The solver's field
search starts from it, within the gate's tolerance, but does not stop there: measured, it solves a
24° image declared at 22° at its true field, and only the gate turns that solution down
(`tests/processing.rs`). A solution that fails any condition is a `Rejected` failure that
carries the solution and every condition it fails, so that the measurement campaign can see what
was turned down.

**These defaults are starting values, not measured ones.** The campaign on real frames sets the
final ones. The fourth condition of a correction, the **age** of the solution, is not here: it only
makes sense live.

## The time bound

`Params::time_budget`, **5 s by default** (tetra3's own default solve timeout; the Pi measurement
sets the final value), bounds the processing of one image, extraction and solve included
(`src/solver.rs`):

- the conversion and the extraction have no clock: their time is proportional to the pixel count,
  which the image size bounds. Once they are done, a spent budget is a `Timeout` at the extraction
  stage, and the solver does not run;
- the solver gets what remains as its own wall-clock timeout, which it checks every 256 patterns;
- an outcome reached after the budget is a `Timeout` at the solve stage, whatever it is: a
  solution found late is not returned.

So no solution comes back past its budget, and a call overruns its budget by at most one
extraction of the largest image, or one batch of the solver's clock checks (measured on PC: under
0.3 ms). **The bound holds on the Pi as long as the extraction of the largest frame fits in the
budget:** the Pi measurement says whether it does.

The budget is measured on the solver's clock, the wall clock unless `Solver::with_clock` gives it
another. `NO_TIME_BOUND` (`Duration::MAX`) is a budget that never binds: a search then ends on its
own, or on tetra3's backstop of ten million patterns, a count, the same on every machine. The
suite's tests whose property is not the time bound run under it, and so does the real corpus
(`4_Firmware/corpus/`): their verdict does not depend on the machine's speed.

## The database

`Solver::load` reads the database **from a file**, with its record (the same path, `.record`),
and uses it only if it is the file the record describes — the check of `cyclops-stardb check`:
pinned tetra3 and catalogue, size, SHA-256, properties. A database cut short by a copy, damaged, or
without its record is refused. Nothing is downloaded, ever. The suite uses the committed test
database, `4_Firmware/stardb/bases/test-20-24.t3db` (band 20° to 24°, the 16 mm lens); a database
for real use is generated for its lens's band by `cyclops-stardb` (`4_Firmware/stardb/README.md`).
A database is data under its own licences: `4_Firmware/stardb/DATA-LICENCES.md`.

## What the suite proves

`bash 4_Firmware/ci/check.sh` runs `tests/`, all on the test database and the default validity
parameters.

**The positive witnesses** (`tests/witness.rs`). Synthetic images rendered from the stars of the
test database's own catalogue (`src/synthetic.rs`: pinhole projection, Gaussian stars, flat
background, seeded noise), 1014 × 760 pixels, at five picked pointings — Orion near the equator,
the Pole, the Southern Cross upside down, Pegasus across 0h of right ascension, and a field declared
3 % off its true value — with fields from 20.5° to 23.5°. Each must be solved, under the default
validity parameters and no time bound (`NO_TIME_BOUND`: the product's 5 s, or any bound, would
make their verdict depend on the machine's speed; the time bound is proved by its own tests,
below), to within **0.01° of its centre, 0.05° of its roll and 0.03° of its field**. One of them
goes through a `.cyraw` frame (2028 × 1520 mosaic, 12 bits, packed) and must come back dated
by its sensor timestamp. Another goes through a monochrome `.cyraw` frame of the IMX296's geometry
(1456 × 1088, `R10_CSI2P`, read at full resolution) at 23.5°, a field of the test database's band —
the 16 mm lens gives the IMX296 17.8°, outside it, and the suite commits no other database — and
must come back solved and dated (measured: 0.4″ off, 127 stars matched). Measured: centres within
0.3″ to 0.6″, 78 to 142 stars matched. The witness that went through an 8-bit grey JPEG is the
corpus's since #268 (`4_Firmware/corpus/tests/jpeg.rs`). Without
these witnesses, the negative corpus could pass with a solver that solves nothing.

**The thread count** (`tests/threads.rs`). On 1 thread and on 2 and 4 (or the machine's cores
if fewer), each in its own solver whose pool is checked to have that size: the five witnesses, the
IMX477's frames in both modes (2028 × 1520 and 4056 × 3040), the IMX296's full frame (1456 × 1088) —
the same stars, positions, brightness, covariance and order, to the bit, and the
same solution to the bit (centre, roll, field, matched stars, mirror, quality); and five skies of
the negative corpus (noise, clouds, hot pixels, random stars on noise and behind clouds) — the same
stars. Its solvers run, as the witnesses, under no time bound: under the product's 5 s, the
IMX477's full frame took 6.1 s to extract on 1 thread, in the suite's debug build, on a loaded
runner (CI run 3256), and the test failed on a code that was right. Measured: identical
everywhere. The real corpus is not asked for (`CI / corpus` runs at the
default parameters, so at 1 thread); it was played once on PC (2026-10-19), its databases
generated by the band rule from the pinned catalogue and its images checked by their SHA-256, by
`cyclops-solve` without `parallel`, then with it on 1 and on 4 threads: 20 solved and 3 `no-match`
(the three known failures) each time, and every line the same in every field but the times.

**The negative corpus** (`tests/negative.rs`): images where any solution is false by construction
— black, flat and saturated images; noise; cloudy skies (lumps at every scale, down to the size of
a star); hot pixels; stars placed at random, from 1 to 300 of them, on noise or behind clouds. Each
image is declared at 20°, 22° and 24°. **The assertion: no solution is accepted.** There is no
time bound there, and a timeout — tetra3's backstop of patterns, the only thing left to cut a search
— fails the test: a search cut short has not shown that it accepts nothing. Measured: every search ends in `TooFewStars` or `NoMatch`. Real fields poor in
stars do not belong here; they are for the measurement campaign, against an independent resolution.

**The cut to the brightest stars** (`tests/synthetic.rs`, #260), on the test database: the cut
keeps the `N` brightest stars of the field, brightest first, and no other; a cut that keeps every
star renders the field as without one, to the bit (tetra3's catalogue is in brightness order, so
the cut takes the right stars); the brightness scaled to a limit is the default at 6.6 and gives a
star at the limit the default's flux at 6.6; and Orion cut to 15 stars is extracted as exactly 15
and solved within the witnesses' tolerances. `tests/program.rs` writes the guide scope's frame
(1304 × 976, 10 bits) cut to 15 stars with `synth --stars`, checks that the line without
`--stars` is unchanged, and solves it. `tests/guide.rs` holds the measurement of the guide scope's
field ([below](#the-guide-scopes-field)): two of its tests run in the suite (the galactic frame,
checked against the galactic centre and pole of the Hipparcos catalogue; the geometry and the
tolerances, to the digits written here), the two that need the guide database are ignored.

**The synthetic images themselves** (`tests/rendering.rs`, #321), not only through the solver,
since they make the witnesses **and** the negative corpus: the generator is SplitMix64, its first
outputs those of the reference implementation (Vigna's `splitmix64.c`, cited in the test), its
uniform draws the top 53 bits, its normal draws Box–Muller over two of them; the noise of a flat
field of the tests' size has the mean, the standard deviation and the share within ±σ of a normal
law of σ, each within five standard errors computed in the test, and is added pixel by pixel in
the order of the draws; a star sums to its flux, is centred at its place and spreads as its σ,
within bounds computed from the cut at its reach, is drawn on the square of its reach (ceil(4σ))
and nowhere else, and is cut by the image at a corner; a catalogue star put by the pointing a
tenth of a pixel inside each edge of the image is in it, a tenth outside is not.

**The quality in arcseconds** (`tests/quality.rs`, #321): the residuals' RMS, 90th percentile and
maximum and the pointing's 1σ of a witness are tetra3's radians for the same stars and
configuration, times 648 000/π, to 1e−12.

**The texts** (`tests/texts.rs`, #321): every failure's kind (`result=`, the word the corpus
compares with `corpus.txt`) and text (`reason=`), every refusal of an image, of a condition of
validity, of a database, and the `; ` between the reasons of a rejection, frozen at their value:
a text changes on purpose, its test with it. `tests/program.rs` reads on the binary's line the kind
and the reason of a field outside the database, of a sky without a star and of a solution the
field gate turns down, and `total_ms`, the sum of the extraction's and the solve's.

**The star lists** (`tests/star_list.rs`, #632) run `synth --list` and `solve --list` on the test
database, at Orion turned by 10°, on an IMX296 frame at 22° and an IMX477 `bin2x2` frame at 22.2°.
They read the files back as [Star lists](#star-lists) describes them. The truth is the stars the
projection renders and no other, at the projection's pixels for the monochrome frame and at
`2 c + 1/2` of the superpixel's for the Bayer frame; with `--stars 20`, its 20 stars. The
extraction has as many stars as the `stars=` of `solve`'s line, at tetra3's centroids moved to the
frame's grid. Both expectations are written by hand in the test, not through the library's
conversion. The two lists agree: every extracted star is within 1 px of a star of the truth, or is
a blend (a second star of the truth within eight PSF widths) or a peak of the noise (a flux under
100); at least 95 % are within 1 px; and their median distance is under 0.2 px. A list moved by half a
pixel, or turned upside down in `y`, fails it. So does a Bayer truth left in superpixels. Each of
these mutants was played by hand, one list at a time. A frame whose field is outside the
database's band gets no list.

The other tests cover the time bound, on a clock the test gives the solver, so that no verdict
depends on the machine's speed (`tests/processing.rs`): a spent budget stops before the solver,
an extraction that ends at the budget included; a search is given what is left of the budget,
`budget − extraction`, and cut by the solver, reported as a timeout; a solution found past the
budget is a timeout, one found at it is returned; the outcome's times are read on that clock. The
outcome's timings and
timestamp, the field outside the database's band, the unpacking and summing of 10- and 12-bit
Bayer frames, the unpacking of 10- and 12-bit monochrome frames pixel for pixel, the conditions of validity one by one and applied to what the solver returns, the loading of a database, the command line, and the
program run end to end.

## The program

`cyclops-solve` (`src/main.rs`), for the Pi as for a PC:

```
cyclops-solve solve --db <FILE.t3db> --fov <DEG> [--threads <N>] [--time-bound none]
                    [--list <FILE>] <FRAME.cyraw>...
cyclops-solve synth --db <FILE.t3db> --fov <DEG> --ra <DEG> --dec <DEG> --roll <DEG>
                    --out-dir <DIR> [--sensor imx477|imx296] [--mode full|bin2x2]
                    [--stars <N>] [--list <FILE>]
cyclops-solve help
```

`solve` loads the database once, then solves the frames one after the other, at the default
parameters but for `--threads` — the threads of the extraction and of the database's check, from 1
to the machine's cores, 1 by default ([The threads](#the-threads)) — and `--time-bound none` — no
time bound (`NO_TIME_BOUND`, `time_budget_ms=none` on the `params` line), for the tests of the
program, whose verdict must not depend on the machine's speed; without it, the product's 5 s — and
prints one line per frame, `key=value` fields separated by spaces; the `params` line ends with the
thread count. Every file
is read as a `.cyraw` frame, whatever its name (a JPEG is reported `result=unreadable`, #268):

```
database=test-20-24.t3db load_ms=… stars=13861 patterns=37660 band_deg=20.000..24.000
params match_threshold=1e-5 min_matched_stars=10 field_tolerance=0.05 time_budget_ms=5000 fov_deg=22.2 threads=1
frame=… sensor_timestamp_ns=… stars=… extraction_ms=… solve_ms=… total_ms=… result=solved ra_deg=… dec_deg=… roll_deg=… fov_deg=… matched=… mirrored=false prob=… rmse_arcsec=… pointing_sigma_arcsec=…
frame=… sensor_timestamp_ns=… stars=0 extraction_ms=… solve_ms=… total_ms=… result=too-few-stars reason="too few stars to solve (0 extracted)"
```

`synth` writes a synthetic frame — the stars of the database at the given pointing, rendered as
above — of the sensor asked for, named as the camera program names its frames:

| `--sensor` | Frame | `--mode` |
|---|---|---|
| `imx477` (default) | a raw 12-bit Bayer mosaic, `SRGGB12_CSI2P` (a grey one: the four sites of a cell are equal) | `bin2x2` (default, 2028 × 1520) or `full` (4056 × 3040) |
| `imx296` | a raw 10-bit monochrome frame, `R10_CSI2P`, the monochrome IMX296's | `full` (default, 1456 × 1088), its only mode |

`full` and `bin2x2` are resolved as `cyclops-capture` resolves them for that sensor; an explicit
`WIDTHxHEIGHT:BITS` is also taken, at the sensor's bit depth. Its timestamp is the wall clock: a
synthetic frame has no sensor.

`--stars <N>` (#260) renders only the `N` brightest stars of the field — fewer if it holds fewer —
and adds ` stars=<rendered>` to the line `synth` prints. The brightness then follows the
database's magnitude limit (`Rendering::for_limit_magnitude`): a star at the limit peaks as a
star at the test database's limit (6.6) does by default, about 17σ over the background, so every
star rendered is extracted. Without `--stars`, the frame and the line are those of before: the
measurement image's frames (`ci/bench-data.sh`) are made that way. Why the cut, and what it is
for: [The guide scope's field](#the-guide-scopes-field).

### Star lists

`--list <FILE>` writes **the stars of a frame** to a text file, for a solver that takes a list of
stars instead of a frame, or to compare two of them (`src/star_list.rs`, #632). Two kinds:

- **the truth**, from `synth … --list <FILE>`: every star rendered in the frame, and only those —
  the stars of the database the projection puts inside the image (and, with `--stars`, its `N`
  brightest) — with the flux each was rendered with and its catalogue magnitude;
- **the extraction**, from `solve … --list <FILE> <FRAME.cyraw>`, of one frame only, synthetic or
  not: the stars tetra3's extraction finds in it, at its default configuration, which are the
  stars `solve` then hands to tetra3's search, in the same order. There are as many as the
  `stars=` of its line. The frame is extracted a second time for the list, after its solve, so its
  times on the line are those of a run without `--list`. If the frame cannot be read, or its field
  is outside the database's band (`stars=0`, nothing extracted), no list is written and the exit
  status is 1.

Without `--list`, `solve` and `synth` print and write the same as before, byte for byte, apart
from the fields that come from the clock.

**The format.** Plain ASCII text, lines ended by a line feed. The first line is
`# cyclops-solve star list 1`, which names the format and its version. Then come header lines
`# <key>=<value>`, where neither the key nor the value contains a space. The last two are
`# stars=<N>` and `# columns=<names>`, the names separated by commas. Then come exactly `N` lines,
one per star, their columns separated by a single space, and no comment after them. A reader goes
by the keys, not by the order of the lines. The truth of a frame of InnoMaker's IMX296 starts like
this:

```
# cyclops-solve star list 1
# kind=truth
# sensor=imx296
# pixel_format=R10_CSI2P
# width=1456
# height=1088
# rendered_on=pixels
# ra_deg=83.8
# dec_deg=-1.2
# roll_deg=0
# fov_deg=17.84
# flux_mag0=350000
# background=200
# noise_sigma=5
# psf_sigma_px=1.2
# seed=1
# max_stars=none
# database=imx296-16mm.t3db
# database_sha256=20bd4e7efec2993906f12f21ebfd96005f263337c41adb1492df5c5bac808b67
# catalog_package=gaia-catalog
# catalog_version=0.1.2
# stars=218
# columns=x_px,y_px,flux,mag
706.9906 543.6566 75535.562 1.6648
615.0311 603.6631 71295.453 1.7275
```

The header keys:

| Key | In | What it says |
|---|---|---|
| `kind` | both | `truth` or `extraction` |
| `sensor` | truth | `imx296` or `imx477`, as `--sensor` |
| `camera_model` | extraction | the frame's camera model, as its `.cyraw` header gives it (`synthetic` for a frame of `synth`) |
| `pixel_format` | both | the frame's pixel format (`R10_CSI2P`, `SRGGB12_CSI2P`, …) |
| `width`, `height` | both | the frame's size in pixels, as its `.cyraw` header gives it; for a Bayer frame, not that of the image the solver extracts from |
| `rendered_on`, `extracted_on` | truth, extraction | `pixels`: the image is the frame (a monochrome frame); `superpixels-2x2`: the image is the frame's 2×2 superpixels, half its size (a Bayer frame, [A Bayer frame](#a-bayer-frame-the-22-superpixel)). The positions are on the frame's grid either way |
| `ra_deg`, `dec_deg` | truth | the pointing, the centre of the frame, degrees ICRS, as given to `synth` |
| `roll_deg` | truth | the position angle of the frame's up direction (towards its first line, `−y`), from North through East, degrees: the `roll_deg` of `7_Docs/contrat-camera-solveur.md` § 4.5 and of `solve`'s line. 0: North up, East on the left; 180: North down |
| `fov_deg` | both | the horizontal field, across `width`, degrees: the one rendered (truth), the one `solve` was given (extraction) |
| `flux_mag0`, `background`, `noise_sigma`, `psf_sigma_px`, `seed`, `max_stars` | truth | the rendering (`Rendering`, `src/synthetic.rs`): the flux of a magnitude-0 star, the flat background, the Gaussian noise's σ, the Gaussian PSF's σ in pixels of the rendered image, the seed of the noise, and the cut (`none`, or `N` of `--stars`) |
| `extractor`, `extractor_config` | extraction | `tetra3-<version>` and `default`: tetra3's extraction, at its default configuration |
| `database`, `database_sha256` | both | the database's file name and its SHA-256, as its record gives it, checked at its loading. The extraction does not depend on the database; it is written to say which `solve` it comes from |
| `catalog_package`, `catalog_version` | both | the catalogue the database was generated from (its record): `gaia-catalog` `0.1.2` |
| `stars` | both | the number of star lines |
| `columns` | both | `x_px,y_px,flux,mag` (truth), `x_px,y_px,flux` (extraction) |

The columns:

- **`x_px`, `y_px`**: the star's position in pixels **of the frame**, under the convention of
  `7_Docs/contrat-camera-solveur.md` § 4.5. `x` is the column and `y` the line. The centre of the
  file's first pixel is `(0, 0)`. `x` grows along a line, `y` from one line to the next, downwards.
  The frame's centre is `((width − 1)/2, (height − 1)/2)`. A star of the truth lies within
  `[−0.5, width − 0.5) × [−0.5, height − 0.5)`. Four decimals.
  - These are not tetra3's centroids, whose origin is the centre of the image extracted. For a
    monochrome frame, `x = x_tetra3 + (width − 1)/2`.
  - For a Bayer frame, the image is the 2×2 superpixels, and `x = 2 x_tetra3 + ⌊width/2⌋ − 1/2`;
    superpixel `c` of the rendering is at `x = 2 c + 1/2`, the centre of its cell. The same holds
    for `y` with `height`.
- **`flux`**: in the units of the frame's pixel values, summed over the star's pixels. Three
  decimals.
  - The truth gives the total flux the star was rendered with, `flux_mag0 × 10^(−0.4 mag)`, before
    the noise, the rounding and the clipping. A star that saturates the frame has a truth flux
    larger than the frame holds of it. For a Bayer frame, each of the four sites of a cell holds a
    quarter of its superpixel, so the sum over the frame's pixels is the same.
  - The extraction gives tetra3's `mass`: the sum, over the pixels of the star's blob (those above
    the detection threshold), of their value minus the local background, which is the median of an
    annulus around the blob. For a Bayer frame, it is computed on superpixels, each the sum of its
    four sites. It is smaller than the truth's flux: the wings under the threshold are left out, and
    a saturated star is clipped.
- **`mag`** (truth only): the star's magnitude as the database holds it, from the catalogue. Four
  decimals.

**The order.** The truth follows the database's catalogue, which tetra3 stores brightest first;
with `--stars`, its `N` brightest, by magnitude. The extraction follows tetra3's order, by
decreasing `mass`, which is the order `solve` hands the stars to the search.

**What a list is not.** The truth is that of the ideal rendering ([Limits](#limits)): no
distortion, no false star, nothing but the database's stars. The extraction is what the extractor
finds in it. Most of its stars lie on a star of the truth, a fraction of a pixel away, but not all
of them:

- two stars rendered a few pixels apart can come out as one blob, whose centroid lies between them;
- a peak of the noise can be extracted where there is no star (a `flux` of a few tens).

On the committed test database, at Orion turned by 10° (`tests/star_list.rs`):

| Frame | Extracted stars within 1 px of a truth star | Median distance | Blends | Noise peaks |
|---|---|---|---|---|
| IMX296 at 22° | 188 of 193 | 0.06 px | 3 | 2 |
| IMX477 `bin2x2` at 22.2° | 174 of 182 | 0.12 px | 6 | 2 |

**The lists of E-0.** The four lists of the IMX296's two frames of the trial E-0 ([Runs](#runs)),
truth and extraction for each, are in [`star-lists/`](star-lists/README.md), with the commands that
regenerate them and the SHA-256 of their database.

## On the Pi

What this measures: that the component runs on the Zero 2 W, and **how long the extraction and
the solve take there**, with the memory they use, on frames of the size and format of the
connected sensor. The frames are those of the camera trial (`4_Firmware/capture/README.md`, "Trial
on the Pi") and synthetic ones; the measurement campaign on real skies is another step. The IMX296
comes first: it is the sensor Cyclops is to use.

It runs on the project's **hand controller's image**, `cyclops-shc` (`4_Firmware/image/README.md`,
"The hand controller's image"; since #124, the trial E-0, it carries the camera's stack of the
product image, the same), the card of the camera trial: `cyclops-solve`, the databases of both
sensors and GNU `time` are in it. Nothing is installed on the card, nothing is copied to it: no
`apt`, no `scp`. The image also runs TeenAstro's hand controller on the OLED HAT and the mount's
UART: the measurement stops it first (below), so that it does not weigh on its times — the Pi for
the measurement alone.

### The database of the field

`solve` needs a database whose band holds the field the lens gives the sensor (`--fov`):

| Sensor | Field of the 16 mm lens | Database, in the image |
|---|---|---|
| IMX477 | 22.2° (6.29 mm of active width) | the committed test database, `test-20-24` (20° to 24°): `/usr/share/cyclops/db/test-20-24.t3db` |
| IMX296 | **17.8°**: 2 × atan(5.02 mm / 2 / 16 mm) = 17.84° | `imx296-16mm`, band 16.06° to 19.62°: `/usr/share/cyclops/db/imx296-16mm.t3db` |

The IMX296's active width is 1456 pixels (`IMX296_PIXEL_ARRAY_WIDTH` of its kernel driver) of
3.45 µm (Sony's datasheet: the pitch is not in the driver), 5.02 mm; the field is to be confirmed
on the real lens, whose focal length may differ from its marking. The band is the field ± 10 %,
the rule of `4_Firmware/corpus/README.md`. It is outside the test database's band, and no
per-lens database is in the repository (`4_Firmware/stardb/README.md`, "The per-lens databases"):
**the image's build generates it**, with its record beside it (`imx296-16mm.record`), from the
pinned catalogue (`4_Firmware/ci/bench-data.sh`, as for the measurement image), and checks it
against its record; `BUILD-INFO.txt` gives its size and SHA-256. The same procedure, by hand on a
PC with a clone of the repository and the network — for another lens, or to compare — from
`4_Firmware/`:

```
cargo build --locked --release -p cyclops-stardb
tool="$PWD/target/release/cyclops-stardb"
mkdir -p ~/cyclops-db && cd ~/cyclops-db
pin() { "$tool" catalog | sed -n "s/^$1=//p"; }
curl -sSfL -o gaia.tar.gz "$(pin sdist_url)"
echo "$(pin sdist_sha256)  gaia.tar.gz" | sha256sum --check     # must say OK
tar -xzf gaia.tar.gz "$(pin sdist_member)"
"$tool" generate --catalog "$(pin sdist_member)" --min-fov 16.06 --max-fov 19.62 --out imx296-16mm.t3db
"$tool" check imx296-16mm.t3db
```

It writes `imx296-16mm.t3db` and its record, `imx296-16mm.record`, in `~/cyclops-db`. Nothing of it
is copied to the card: a database reaches the Pi through an image's build. Measured on a PC
(2026-10-15): 4 923 200 bytes, 21 421 stars to magnitude 7.0, 177 731 patterns, 0.3 s. The
bytes depend on the machine that generates them (the C library's maths); the record describes the
bytes generated, and `solve` checks the database against it.

### The card

The camera trial's card ([capture's procedure](../capture/README.md#trial-on-the-pi), "The card":
the image of the workflow `image-shc` flashed, ssh as `root@cyclops-shc.local`, the hand
controller stopped), with the frames of the trial still in `/root/trial` if it was run. Then, on
the Pi:

```
/etc/init.d/S35shc stop             # the hand controller: not during the measurement
/etc/init.d/S60camview-bench stop   # the live camera view (#151, a bench tool): not in the memory measured
cat /etc/cyclops-shc/build.txt
sha256sum /usr/bin/cyclops-solve    # must equal the `cyclops-solve sha256` line of BUILD-INFO.txt
ls -l /usr/share/cyclops/db
cyclops-solve help
/usr/bin/time --version             # GNU time, which gives the peak memory
```

After the measurement, `/etc/init.d/S35shc start` and `/etc/init.d/S60camview-bench start` (or a
reboot) start them again.

The SoC's temperature is read from the kernel, `thermal_zone0` (type `cpu-thermal`), in
thousandths of a degree Celsius — the image has no `vcgencmd`:

```
cat /sys/class/thermal/thermal_zone0/type /sys/class/thermal/thermal_zone0/temp
```

### Runs

**IMX296** — synthetic monochrome frames of its only mode (1456 × 1088, `R10_CSI2P`), at the 16 mm
lens's field, 17.84°:

```
db=/usr/share/cyclops/db/imx296-16mm.t3db
mkdir -p /root/synth
cyclops-solve synth --db $db --fov 17.84 --ra 83.8 --dec -1.2 --roll 0 --sensor imx296 --out-dir /root/synth
cyclops-solve synth --db $db --fov 17.84 --ra 187.5 --dec -60 --roll 180 --sensor imx296 --out-dir /root/synth
ls -l /root/synth
```

Then solve them, with the IMX296 frames of the camera trial if they are still there, three times in
a row (the first run reads the files from the card, the next ones from the cache):

```
cat /sys/class/thermal/thermal_zone0/temp
for run in 1 2 3; do
  /usr/bin/time -v cyclops-solve solve --db $db --fov 17.84 /root/synth/1456x1088-*.cyraw /root/trial/1456x1088-*.cyraw
  echo "exit $?"
done 2>&1 | tee /root/solve-runs.txt
cat /sys/class/thermal/thermal_zone0/temp
```

**IMX477** — synthetic Bayer frames, one per mode (16 mm lens field, 22.2°):

```
db=/usr/share/cyclops/db/test-20-24.t3db
mkdir -p /root/synth
cyclops-solve synth --db $db --fov 22.2 --ra 83.8 --dec -1.2 --roll 0 --out-dir /root/synth
cyclops-solve synth --db $db --fov 22.2 --ra 187.5 --dec -60 --roll 180 --out-dir /root/synth
cyclops-solve synth --db $db --fov 22.2 --ra 83.8 --dec -1.2 --roll 0 --out-dir /root/synth --mode full
ls -l /root/synth
```

Then, as above:

```
cat /sys/class/thermal/thermal_zone0/temp
for run in 1 2 3; do
  /usr/bin/time -v cyclops-solve solve --db $db --fov 22.2 /root/synth/2028x1520-*.cyraw /root/synth/4056x3040-*.cyraw /root/trial/2028x1520-*.cyraw /root/trial/4056x3040-*.cyraw
  echo "exit $?"
done 2>&1 | tee /root/solve-runs.txt
cat /sys/class/thermal/thermal_zone0/temp
```

A pattern that matches no file (no trial frames left) comes out as one `result=unreadable` line:
harmless.

The synthetic frames must come out `result=solved`, at their pointing (`ra_deg`, `dec_deg`,
`roll_deg` within a hundredth of a degree of what `synth` printed). On a PC, the IMX296's two
frames solve in 9 to 14 ms of extraction and under 1 ms of solve (release build); the Pi is
expected to be slower, and that is what is measured. The camera trial's frames were taken lens cap
on, or at whatever the camera saw: they are expected to fail (`too-few-stars` most likely), and
still measure the extraction of a real frame.

### What to report

Copy back, as text — from the ssh session, or `scp root@cyclops-shc.local:/root/solve-runs.txt .`:

1. which sensor, the run number of the workflow `image-shc` the card was flashed from, its
   `/etc/cyclops-shc/build.txt`, the `sha256sum` of `cyclops-solve` on the Pi, and
   `ls -l /usr/share/cyclops/db`; whether the hand controller was stopped;
2. the output of the `synth` commands and `ls -l /root/synth`;
3. the whole of `/root/solve-runs.txt`: for each frame, **`extraction_ms` and `solve_ms`**, and the
   result; for each run, `load_ms`, and from `/usr/bin/time -v` the **Maximum resident set size**
   and the elapsed time;
4. the two temperatures (`thermal_zone0`, in thousandths of a degree);
5. anything else: an error, a crash, a `timeout` result, a synthetic frame not solved or solved
   elsewhere than its pointing.

## The guide scope's field

A guide scope sees a narrow field: the IMX224 behind a 30/120 sees 2.33° × 1.75°. The decision
[H 2026-10-19] is to solve it with tetra3 first, with a database of its own, at 2.3° (1° and less
later), measured on the host before the Pi. This section is that measurement (#260): the database,
the frames, how right the solutions are, what they cost, and what the Pi will need. Nothing of it
reaches an image: the measurement image, its data and `bench/` read every frame as one that solves,
and this measurement counts failures too.

### The geometry

The **ZWO ASI224MC**, read on ZWO's product page (`https://www.zwoastro.com/product/asi224mc/`,
2026-10-19): « Sensor: 1/3-inch CMOS IMX224 », « Pixel Array: 1304 x 976 », « Pixel Size: 3.75
microns square ». The same page says « Sensor Size: 4.8 mm x 3.6 mm », which is 1280 × 960 pixels
of 3.75 µm, Sony's recommended recording area; the 1304 × 976 the camera delivers are 4.89 ×
3.66 mm, and those are the frames. Sony's own flyer was not reached (its URLs answered 404). The
focal length is the guide scope's, 120 mm. So:

| | Value | Calculation |
|---|---|---|
| Scale at the centre | **6.4458″ a pixel** | 206 264.8″ × 3.75 µm / 120 mm |
| Horizontal field | **2.3345°** | 2 × atan(1304 × 3.75 µm / 2 / 120 mm) |
| Vertical field | 1.7474° | 2 × atan(976 × 3.75 µm / 2 / 120 mm) |

These are the study's values (E14 § 1.2), now read on the maker's page; `tests/guide.rs` checks
the three numbers.

### The database

The procedure of the 16 mm lens's database ([The database of the field](#the-database-of-the-field)),
with the band 2.07° to 2.53° — the field ± 10 %, the band rule of `4_Firmware/corpus/README.md`,
2.3° being the target — and the oversampling asked for:

```
"$tool" generate --catalog "$(pin sdist_member)" --min-fov 2.07 --max-fov 2.53 --lattice-field-oversampling 10 --out guide-2.3-o10.t3db
"$tool" check guide-2.3-o10.t3db
"$tool" generate --catalog "$(pin sdist_member)" --min-fov 2.07 --max-fov 2.53 --lattice-field-oversampling 30 --out guide-2.3-o30.t3db
"$tool" check guide-2.3-o30.t3db
```

**It is never committed**, and no image carries it. Generated on the machine below (2026-10-19),
from the pinned catalogue (`gaia-catalog` 0.1.2, its SHA-256 checked), both checked by
`cyclops-stardb check`, every other parameter at tetra3's default (`patterns_per_lattice_field=50`,
`verification_stars_per_fov=150`, `pattern_max_error=0.001`):

| Database | Oversampling | Stars, to magnitude | Patterns | Bytes | SHA-256 | Generation, peak RSS |
|---|---|---|---|---|---|---|
| `guide-2.3-o10` | 10 | 482 176, to 10.0 | 3 399 513 | **97 688 310** | `b1bf6a02…bd9e56` | 5.2 s, 305 204 kB |
| `guide-2.3-o30` | 30 | 482 176, to 10.0 | 6 644 908 | **169 898 352** | `0b24157f…be23e2b` | 11.3 s, 527 948 kB |

The study's figures, made with tetra3's Python wheel (98 and 170 MB), are found again by Cyclops's
tool. Its limit is the catalogue's own (G ≤ 10.0): tetra3 keeps every star at this band, so the
catalogue, not the database, bounds a field. The bytes depend on the machine (the C library's
maths); the record says what was generated.

### The frames

Synthetic frames of the geometry above, rendered by `src/synthetic.rs` and written as 10-bit
monochrome frames:

- **Monochrome, under the IMX296's format** (`R10_CSI2P`, `synth --sensor imx296 --mode
  1304x976:10`): the colour of the real sensor is the preprocessing's business, not this
  measurement's. The label does not distort it: a frame is read by its pixel format, pixel for
  pixel ([A monochrome frame](#a-monochrome-frame-full-resolution)); its size is the frame's own,
  its field the one passed with `--fov`; its header says camera `synthetic`. The 10 bits clip the
  brightest stars, as a sensor clips.
- **Cut to the `N` brightest stars of the field** (`Rendering::max_stars`, `synth --stars`): a
  guide scope's short exposure sees few stars, where the database holds every star to 10.0 —
  about 20 at the galactic poles and 95 near the plane in this field (E14 § 4.1). **The choice: the
  `N` brightest**, rather than a magnitude limit. In one field they are the same stars — a
  magnitude limit keeps the `N` brightest, for the `N` it leaves — but the count is what the
  measurement is made against, and what the exposure adapts to (`4_Firmware/exposure/`, #244: « de
  100 ms jusqu'à assez d'étoiles »), so the count is the parameter, exactly.
- **Bright enough to be extracted**: the brightness follows the database's limit
  (`Rendering::for_limit_magnitude`), so a star at 10.0 peaks about 17σ over the background, as a
  star at 6.6 does in the default rendering. A frame cut to 10 stars and one cut to 40 at the same
  pointing render their common stars alike. What is measured is the solver on `N` stars, not the
  detection of faint ones.
- **Where**: pointings drawn uniformly over the area of two regions, their roll uniform — the
  **galactic poles** (|b| ≥ 80°, North and South) and **the plane** (|b| ≤ 5°) — by a seeded
  generator, through the Hipparcos catalogue's galactic frame (vol. 1, § 1.5.3). For each region
  and each `N` (10, 15, 20, 30, 40), the first 100 pointings whose field holds at least `N` stars
  are kept, out of 20 000 drawn at most; how many were drawn is in the tables. Each frame is solved
  at its true field, declared as such, through `Solver::process_frame`, the path of
  `cyclops-solve solve`; every parameter of resolution at its default, 1 thread.

**The extraction finds one or two faint detections more than the stars rendered**: they lie on
the frame's first line (measured on one frame: 10 stars rendered, 12 extracted, the two extra of
mass 44 and 19 against 2 000 for the faintest star, at y = −486.6 and −487.1 of a frame whose
first line is at −487.5). An edge effect of tetra3's extraction on these frames, not stars; they
come last in brightness order.

### What a right solution is: half a pixel

The witnesses' tolerances (`tests/witness.rs`) are justified in pixels at 17° to 22°: their 0.01°
on the centre would be 5.6 pixels here, room for a solution that is not the right one. The rule
they follow — under half a pixel — is carried to 6.4458″ a pixel, wherever each error shows most,
and was written before the measurement:

| Quantity | Tolerance | Calculation |
|---|---|---|
| Centre | **3.22″** (0.000895°) | 0.5 px × 6.4458″ |
| Roll | 0.0439° | half a pixel at the left and right edges, 652 px from the centre: atan(0.5 / 652) |
| Field | 0.00179° | half a pixel at each edge, one pixel over the width: 2.3345° / 1304 |

**The centre is asserted** for every accepted solution (`tests/guide.rs`): it is what a solution is
used for, and what tells the right solution from another. **The roll and the field are measured
against the same half pixel, and the solutions beyond it counted, not refused**: tetra3 0.14 does
not refine the scale of a lost-in-space solution — `finalize_solve_result`, in its `solve.rs`:
« The pixel scale was locked during refinement » — so the field is the pattern match's, from the
largest edge of four stars (`pattern_search.rs`: `fov = cat_largest_edge / image_largest_edge *
fov_estimate`), and it was measured beyond half a pixel (below). Widening the tolerance until it
passes is what rule 7 of the kernel's note forbids; the overruns are written here instead.

### The measurement on the host

**The machine**: Intel Core Ultra 7 265H, 12 logical CPUs seen by Linux 6.6 under WSL2, release
build, Rust 1.99.0, 2026-10-19. **It was shared and heavily loaded**: load average 34 at the start,
46 to 49 at the end, over its 12 CPUs, other jobs running. The times below carry that load: they
are upper bounds of what the code costs on this machine, and the worst times most of all (the same
frames' extraction varied from 7 to 99 ms between frames of equal size in the program's runs
below). The success rates, the extracted counts, the errors and the memory do not depend on it.

**The commands that replay it**, from `4_Firmware/`, the databases generated as above:

```
CYCLOPS_GUIDE_DB=~/cyclops-db/guide-2.3-o10.t3db cargo test --locked --release -p cyclops-solve --test guide -- --ignored --nocapture --test-threads 1
CYCLOPS_GUIDE_DB=~/cyclops-db/guide-2.3-o30.t3db cargo test --locked --release -p cyclops-solve --test guide -- --ignored --nocapture --test-threads 1
```

Each prints a line for every failure and for every success beyond half a pixel, then the table
below; then the negative corpus. They took 10 minutes each here.

**The loading and the memory**, by the program, as the Pi will measure them: twelve frames written
by `synth --stars` (the North and South galactic poles, the galactic centre, Cygnus at 305°, +40°;
10, 20 and 40 stars each), solved three times by

```
/usr/bin/time -v cyclops-solve solve --db guide-2.3-o10.t3db --fov 2.3345 1304x976-*.cyraw
```

| Database | `load_ms`, three runs | Maximum resident set size | Results |
|---|---|---|---|
| `guide-2.3-o10` (97.7 MB) | 1005, 501, 304 | **196 224 kB** (201 MB; within 128 kB on each run) | 10 solved, 2 rejected (10 stars: 9 and 8 matched, 10 needed) |
| `guide-2.3-o30` (169.9 MB) | 581, 667, 936 | **338 176 kB** (346 MB) | the same |

`load_ms` is the reading of the file, its check against its record (SHA-256 of the whole file) and
its decoding; the file was in the page cache, so no cold read is measured. kB are GNU time's,
1 024 bytes; MB are 10⁶ bytes. The peak memory is
about twice the file: `Solver::load` holds the file's bytes and the decoded database together
until it returns (read in `src/solver.rs`; what the memory falls to after the loading is not
measured).

**Per star count**, all frames of both regions (200 for each `N`, 114 at 40): success rate, the
extracted stars, and in milliseconds the median / worst of the total (extraction and solve) and of
the solve alone, for the successes and for the failures:

*Oversampling 10:*

| N | Solved | Extracted, median (min–max) | Success: total | Success: solve | Failure: total | Failure: solve | Failures |
|---|---|---|---|---|---|---|---|
| 10 | **80/200** | 10 (6–13) | 11.07 / 94.53 | 0.12 / 4.15 | 11.91 / 68.58 | 0.15 / 10.72 | 111 rejected, 9 no-match |
| 15 | **189/200** | 15 (11–19) | 14.29 / 71.77 | 0.13 / 6.27 | 17.08 / 43.30 | 0.27 / 5.95 | 6 rejected, 5 no-match |
| 20 | **193/200** | 20 (15–23) | 11.52 / 61.07 | 0.15 / 20.44 | 18.00 / 53.43 | 8.37 / 18.44 | 7 no-match |
| 30 | **196/200** | 30 (23–33) | 16.40 / 95.29 | 0.19 / 40.32 | 93.93 / 115.01 | 66.20 / 99.49 | 4 no-match |
| 40 | **110/114** | 40 (36–44) | 16.66 / 70.76 | 0.26 / 5.10 | 63.79 / 151.07 | 46.58 / 130.90 | 4 no-match |

*Oversampling 30:*

| N | Solved | Extracted, median (min–max) | Success: total | Success: solve | Failure: total | Failure: solve | Failures |
|---|---|---|---|---|---|---|---|
| 10 | **84/200** | 10 (6–13) | 13.17 / 66.42 | 0.11 / 7.47 | 13.95 / 68.39 | 0.13 / 8.53 | 113 rejected, 3 no-match |
| 15 | **190/200** | 15 (11–19) | 10.84 / 77.40 | 0.13 / 15.87 | 9.51 / 17.60 | 0.18 / 2.58 | 7 rejected, 3 no-match |
| 20 | **198/200** | 20 (15–23) | 12.67 / 52.36 | 0.16 / 20.15 | 43.74 / 72.84 | 28.30 / 49.08 | 2 no-match |
| 30 | **197/200** | 30 (23–33) | 10.21 / 42.17 | 0.18 / 20.31 | 78.23 / 100.48 | 71.92 / 84.08 | 3 no-match |
| 40 | **113/114** | 40 (36–44) | 16.32 / 82.17 | 0.26 / 14.11 | 163.89 / 163.89 | 124.63 / 124.63 | 1 no-match |

By region (solved, oversampling 10 → 30):

| N | Poles: fields drawn to find 100 holding N | Poles | Plane | 
|---|---|---|---|
| 10 | 100 | 42 → 45 | 38 → 39 |
| 15 | 115 | 95 → 95 | 94 → 95 |
| 20 | 236 | 98 → 98 | 95 → 100 |
| 30 | 5 497 | 99 → 99 | 97 → 98 |
| 40 | 20 000, **14 found** | 14/14 → 14/14 | 96 → 99 |

What it says:

- **Every centre is right to half a pixel**: the largest centre error of all the successes is
  3.12″ (both databases), under the 3.22″; most are under 1″. **No accepted solution is false.**
- **10 stars do not make a valid solution, by validity, not by the solver**: the solver finds the
  right field in most of them — every rejection (237 on both databases) is for too few matched
  stars, and the rejected solutions' centres were 0.01″ to 2.84″ from the truth —
  but the third condition of validity asks for **10 matched stars** ([Validity](#validity)), and a
  field of 10 stars rarely matches all 10 (a star lost at an edge or in a blend, 6 to 13
  extracted). From 15 stars, 94 to 99 %. Whether 10 matched stars is the right floor for a guide
  scope is the validity's question (a starting value, set by the campaign on real frames): this
  ticket does not change it.
- **Oversampling 30 against 10**: from 15 stars, 1 to 5 more fields in 200 solved, and no
  difference in rightness — the same largest errors, the same overruns below — for 72 MB more on
  disk and 145 MB more of peak memory. Oversampling 10 is right enough by point 4; 30 only adds
  successes.
- **The poles rarely hold 30 stars to magnitude 10 in 2.3° × 1.75°**: 100 of 5 497 fields drawn,
  and 40 stars in 14 of 20 000 — every one of those printed lies in the Coma Berenices cluster
  (Melotte 111, about 186°, +26°, 6° from the North galactic pole). The poles' rows at 30 and 40
  are those of a cluster, not of a typical pole field.
- **Times**: a success costs 0.1 to 0.3 ms of solve at the median, the frame's extraction the rest;
  a failure searches longer, up to 131 ms of solve here at 40 stars. Under 5 s everywhere: no
  search was cut by the time bound.

**The roll and the field against half a pixel** (successes beyond it, oversampling 10 / 30):

| N | Roll beyond 0.0439° | Field beyond 0.00179° | Largest field error |
|---|---|---|---|
| 10 | 0 / 0 | 0 / 0 | 0.00146° / 0.00146° |
| 15 | 0 / 0 | 2 / 1 | 0.00306° / 0.00210° |
| 20 | 0 / 0 | 2 / 3 | 0.00286° / 0.00291° |
| 30 | 1 / 1 | 12 / 12 | 0.00303° / 0.00303° |
| 40 | 0 / 0 | 11 / 11 | 0.00214° / 0.00214° |

- **The field**: up to 0.0031°, 0.13 % of the field — 0.85 pixel at each edge. It is the pattern
  match's scale, which tetra3 does not refine. The same frames rendered without the 10-bit clipping
  gave the same (N = 20, 0.0030°): it is not the saturated stars. Most overruns are in the Coma
  fields. The centre does not depend on it.
- **The roll**: one solution, the same frame on both databases (the plane, `N` = 30, 265.36°,
  −21.35°): roll 0.0529° off (0.6 px at the edges), centre 3.12″ off, its field exactly the
  declared one, 30 stars matched at a false-match probability of 8 × 10⁻⁸⁸ — the right field, badly
  fitted, and its own residual says so: **4.0″ RMS**, where the others are under 1″. Why it was
  fitted so is not found here.

**The negative corpus**: the corpus of `tests/negative.rs`, made again at 1304 × 976 (black, flat
and saturated images; noise; clouds; hot pixels; 1 to 300 stars at random, on noise and behind
clouds — 46 images), each declared at 2.07°, 2.30° and 2.53°, solved with each guide database, the
time bound raised to a minute: **no solution accepted**, 138 searches on each (45 `too-few-stars`,
93 `no-match`), none cut short; the longest search, 176 ms (oversampling 10) and 214 ms (30). It
is a measurement made once on the host, with the commands above — the ignored test
`no_solution_is_accepted_on_the_negative_corpus_at_the_guide_scopes_field` — not part of
`CI / test`: the database is not committed.

### What the Pi will need

Not measured here: the Zero 2 W measurement is another step. What it will take:

- **The database**: `guide-2.3-o10.t3db` (97 688 310 bytes) and its record, generated as above.
  How it reaches the card is that step's to decide: the measurement image's root is 256 MB and
  holds no room for it, and the procedure of [On the Pi](#on-the-pi) copies nothing to a card. The
  30's (169.9 MB) is not worth taking there (below).
- **`cyclops-solve` with `synth --stars`**: an image built after this change.
- **The commands**, on the card, the hand controller stopped as in [The card](#the-card):

  ```
  db=/path/to/guide-2.3-o10.t3db
  mkdir -p /root/guide
  for p in "192.8595 27.1283 0" "12.8595 -27.1283 90" "266.4050 -28.9362 30" "305.0 40.0 200"; do
    set -- $p
    for n in 10 15 20 30 40; do
      cyclops-solve synth --db $db --fov 2.3345 --ra $1 --dec $2 --roll $3 --sensor imx296 --mode 1304x976:10 --stars $n --out-dir /root/guide
    done
  done
  for run in 1 2 3; do
    /usr/bin/time -v cyclops-solve solve --db $db --fov 2.3345 /root/guide/1304x976-*.cyraw
    echo "exit $?"
  done 2>&1 | tee /root/guide-runs.txt
  ```

  The first run reads the database cold from the card, the next ones from the cache: report the
  three `load_ms`, the **Maximum resident set size** and every frame's line. The rates per star
  count are the host's (above): the Pi's job is the times and the memory.
- **What the host's memory lets one expect** [D]: the peak is about twice the file, and the
  database's structures have the same sizes on aarch64 (64 bits) as here, so about **200 MB** at
  oversampling 10. Against the about 350 MB free of the measurement image (E-0) it fits, with
  about 150 MB to spare for the rest of the product; at 30, about 346 MB would take all of it. The Pi
  measurement says whether the peak and the cold loading of 98 MB from the card are acceptable.

### The tracking mode, not here

tetra3's tracking mode (`SolveConfig::attitude_hint`, an ICRS → camera quaternion; with
`hint_uncertainty_rad`, 1° by default, and `strict_hint`) solves from a previous solution without
the pattern search. `cyclops-solve` does not offer it: it would take a hint in `Solver::process*`,
`process_frame` (`None` for a lost-in-space solve), set on the `SolveConfig` of
`run`; a `Solution` that keeps its attitude (today it keeps its centre, roll and field, from which
the quaternion can be rebuilt, mirror aside); and a way to say it on the command line. The study
measured it at 149 of 150 fields with a hint within 0.05° (E14 § 4.1). That is another ticket.

## Limits

- **It has not run on a Pi.** Built for aarch64 in CI, proven on PC: the procedure above is what
  turns its running there, and its times, into facts.
- **The synthetic images are ideal**: no distortion, only catalogue stars, a perfect Gaussian
  point spread, a grey mosaic for the Bayer frames. They prove that the database and the parameters can solve, not that
  a real sky will be solved; that is the real corpus's work (`4_Firmware/corpus/README.md`), which
  finds real images the default parameters do not solve.
- **Validity's defaults and the time budget are starting values**, and the extraction is at
  tetra3's defaults: the measurement on real frames is to set them.
- **The field comes from the pattern match**: tetra3's final fit refines the orientation and the
  centre, not the scale (measured 0.011° off, 0.05 %, on the witness declared 3 % off its field).
- The time bound's overrun is one extraction, which has no clock; see "The time bound".
- **The monochrome reading is proven on synthetic frames only.** Its format, `R10_CSI2P`, is the
  one the IMX296's driver and libcamera's source say the monochrome sensor gives; no IMX296 frame
  has been read yet. Full resolution is a choice the Pi measurement can revisit.
- **The thread count's times on the Pi are not measured**: the setting is there, at 1 by default;
  how many threads the product gives the solver is for the measurement of E-2.
- **Which sensor and which database are not detected here**: the field and the database stay on
  the command line. Choosing them from the connected sensor belongs to the product, later.
- The age of a solution, the fourth condition of a correction, is not checked: it belongs to the
  live loop.
- **The guide scope's field is measured on the host only**, on synthetic frames, its database
  never committed: the Pi, a real guide scope's frames and its distortion are still to come. A
  lost-in-space solution's field is the pattern match's (tetra3 does not refine it): at 2.3° it
  was measured up to 0.13 % off, 0.85 pixel at the edges ([The guide scope's field](#the-guide-scopes-field)).
