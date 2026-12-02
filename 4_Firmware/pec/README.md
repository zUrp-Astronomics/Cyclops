# cyclops-pec — the search of the periodic error's lines

**Date** : 2026-10-19
**Dernière révision** : 2026-10-19 (#231 rework: a line of a pair under the resolution is not pruned, the pair in phase is marked; before, the same day, the first version)
**Statut** : actif — a brick of the core (ring 0); no process calls it yet
**Référencé par** : `CLAUDE.md` (§ Harness), `4_Firmware/Cargo.toml`

The periodic error of a mount's axis is a function of its **motor shaft's angle** φ, Δθ(φ). It is
a sum of **lines** `A·sin(k·φ + ψ)`, where **k is in cycles per motor turn**, not an integer in
general. On a 200-step motor the full step gives k = 200, the electrical period (4 full steps, the
micro-stepping's non-linearity) gives k = 50, and a stage after the motor gives a line below 1:
1/16 for an output pulley 16 times slower, or a worm, a wheel, the wave of a harmonic drive at its
own ratio. The board knows only the total reduction, so the lines are **searched**, without
assuming a single period. Sources: the workshop's `syntheses/2026-10-18-modele-boucle-fermee.md`
§ 3 (the table of the slow identifiers; « Les raies trouvées entrent dans le filtre »), its annex C
§ 2.3, § 3.2, § 3.3, and annex E § 2.2 on the full-step error.

This crate does **the search**. Once found, the lines become parameters of the holding filter
(`estim`, another brick), whose types are its own: ring 2 converts (rule 5 of the workshop's
`plans/anneaux-noyau.md`).

- [What it does, and does not](#what-it-does-and-does-not)
- [Inputs and outputs](#inputs-and-outputs)
- [The algorithm, and why](#the-algorithm-and-why)
- [Significance](#significance)
- [The limits](#the-limits)
- [Bounded](#bounded)
- [What is proved, and by which test](#what-is-proved-and-by-which-test)

## What it does, and does not

`cyclops_pec::search(samples, band, false_alarm)` takes the samples of **one axis** and returns
the significant lines in the band, with their uncertainties, and what the data cannot tell. It is
pure and deterministic: it reads no clock, does no I/O, uses no thread and no global state, and
has no randomness. The same samples give the same result, bit for bit, on one platform (across
platforms the C library's `sin`/`cos` may differ in their last bit). It is total: every input
gives a result or a typed `Error`, never a panic.

It does not:
- follow the lines over time. That is the filter's job: a line found becomes an angular
  oscillator there, which follows its amplitude and phase on line;
- choose which samples to give it. Leaving out backlash crossings, the zenith and the stops is the
  caller's job, and so is the trend it knows (annex C § 3.3);
- convert units: everything is in radians, k in cycles per motor turn;
- decide what is real on the sky. A line is significant against white noise of the given σ; a
  systematic of the measurement looks like a line too.

## Inputs and outputs

| Input | Unit | |
|---|---|---|
| `Sample::phi` | rad | the motor shaft's angle, from a continuous counter: it may increase, decrease, stop, jump (gaps); no order is required |
| `Sample::y` | rad | the axis's residual: its uncorrected position minus the trend the caller knows |
| `Sample::sigma` | rad, > 0 | the uncertainty of `y`. Used as relative weights; its scale is measured on the residuals (`sigma_scale`) |
| `band` | cycles per motor turn | `min > 0`, `min < max`, finite |
| `false_alarm` | probability, in (0, 1) | the highest false-alarm probability a line kept may have |

| Output (`Lines`) | Unit | |
|---|---|---|
| `lines` | | the significant lines inside `reported`, by increasing k |
| `Line::k`, `k_sigma` | cycles per motor turn | the wavenumber and its standard uncertainty |
| `Line::amplitude`, `amplitude_sigma` | rad | half the peak-to-peak |
| `Line::phase`, `phase_sigma` | rad, (−π, π] | the line is `amplitude·sin(k·(φ − phi_ref) + phase)` |
| `Line::false_alarm` | probability | an upper bound of the chance that noise alone gives such a line somewhere in `searched` |
| `Line::unresolved` | | another line closer than `resolution` is fitted with this one and not reported (below) |
| `phi_ref` | rad | the weighted mean of φ (weights 1/σ²). The phases refer to it, because there a line's phase and its k are uncorrelated. The phase at φ = 0 is `phase − k·phi_ref` |
| `resolution` | cycles per motor turn | 2π over the span of φ |
| `alias_limit` | cycles per motor turn | π over the median gap between successive distinct φ |
| `searched` | cycles per motor turn | the band scanned: `[max(min, resolution), max]` |
| `reported` | cycles per motor turn | the band whose lines are returned: `[max(min, 2·resolution), min(max, alias_limit)]` |
| `too_long`, `folded` | count | significant lines found below / above `reported`, fitted but not returned (below) |
| `sigma_scale` | | the residual's dispersion over the σ given: 1 if the σ are right |
| `capped` | | the search stopped at its bound (16 lines, or no degree of freedom left) |

The refusals (`Error`): `TooFewSamples` (fewer than 7: the trend's 3 parameters, one line's 3, and
one degree of freedom); `NonFinite` (with the sample's index and field); `NonPositiveSigma`;
`TooFewDistinctPhi` (fewer than 3, a constant φ among them); `InvalidBand`; `InvalidFalseAlarm`;
`BandNotObservable` (`reported` would be empty, with the two limits); `MeshTooLarge` (below);
`Degenerate` (the trend's least squares are singular: the weights leave fewer than 3 distinct φ).

## The algorithm, and why

The model of the residual is a **quadratic trend in φ** (Legendre P0, P1, P2 over the span) plus
**lines** `a·cos(k·(φ − φ_ref)) + b·sin(k·(φ − φ_ref))`, all fitted by weighted least squares
(weights (σ_min/σ)²). The search is **prewhitening**: one line at a time, the strongest first,
every parameter refitted jointly after each addition. Each pass has three steps:

1. **Scan.** The gain in χ² of one more line, at every k of a grid over `searched`, with the trend
   floating. This is the generalised periodogram of Zechmeister & Kürster (2009, A&A 496, 577),
   taken from their floating mean up to degree 2. It is computed in O(N + M·log M) and not
   O(N·M): the weighted sums `Σ g·e^{ik(φ−φ_min)}` are extirpolated onto a regular mesh (6-point
   Lagrange) and transformed by one FFT (Press & Rybicki 1989, ApJ 338, 277). Only the residual's
   sum changes from pass to pass; the sums of the weights and of the trend's basis are computed
   once. The grid oversamples the resolution 4 to 8 times.
2. **Refine.** The scan is approximate: the extirpolation is accurate to about 1e-3, and the lines
   already found are not projected out of the trial. It only places candidates. At its 4 highest
   local maxima, the gain is computed **exactly**: the trial line is projected against the whole
   current linear basis, trend and lines. It is computed at the grid point, at its two neighbours
   and at their parabola's vertex. The best exact gain is kept.
3. **Decide and fit.** If its false-alarm probability (below) is at most the level, the line is
   added and **every** parameter is refitted, every line's k included, by Levenberg-Marquardt.
   Otherwise the search ends. At the end, the covariance gives each line's uncertainties and its
   significance (its Wald statistic). Lines over the level are removed one at a time, the rest
   refitted. A line within the resolution of another is not removed on its own statistic (see
   the limits), nor is a line below the reported band.

Why this and not something else:
- **Prewhitening with a joint refit, not one periodogram read once.** A strong line's sidelobes
  through the irregular sampling's window, and its harmonics, would be read as lines. Fitting it
  removes them. Refitting every k after each addition keeps two nearby lines from pulling each
  other off.
- **The trend fitted jointly, not removed first.** A drift removed by a separate fit leaves what it
  shares with a low line in one or the other, and the low line's uncertainty does not see it.
  Fitted together, the covariance does.
- **The FFT scan.** A direct scan costs N × grid points per pass: 18 000 × 8 000 × 16 lines on the
  Pi, for one hour of the harmonic drive. The FFT does the same pass in M·log M with M = 65 536.
  The exact refinement removes its approximation from everything that is decided.
- **No dependency.** An FFT, a Cholesky and Levenberg-Marquardt are a few hundred lines, each proved
  by its test. A crate would have to be justified, licensed, and trusted at its edges.

## Significance

The statistic of a line is `z = (Δχ²/2) / s²`: the gain in χ² of its two coefficients, over the
residual's variance factor `s² = χ²/ν` of the model that holds it. The σ given are therefore
relative weights, and their scale is **measured** (`sigma_scale`). σ understated by half do not
make lines (test `understated_sigma_are_measured_and_make_no_line`). At one fixed k, under white
noise, z follows Fisher's F(2, ν).

The search looks over the whole band, so a line's false-alarm probability is that of the
**maximum** of the periodogram over `searched`. It is bounded by Davies' bound: the probability at
the band's start, plus the expected number of upcrossings of the level, by Rice's formula for the
envelope of a 2-degree process:

`FAP(z) ≤ (1 + 2z/ν)^{−ν/2} + Δk·√(λ₂·z/π)·(1 + 2z/ν)^{−(ν−1)/2}`

Δk is the searched band's width and λ₂ the weighted variance of φ. This is the bound of Baluev
(2008, MNRAS 385, 1279), whose `W·√z·e^{−z}` it equals with `W = Δf·√(4π·Var t)`, here without
his factor γ_H < 1. It is an upper bound, the closer to exact the rarer the event. Measured on
400 seeds of noise, with ν ≈ 2000: 42, 28 (with a drift) and 38 (σ understated) false detections
at the level 0.1, and 4 at 0.01. The rate announced holds within the binomial's dispersion; the
tests bound it at the mean plus 4 standard deviations.

## The limits

**The resolution: 2π over the span of φ** (`resolution`). Two lines closer than it are not
separated. When the data show that one line does not fit them, the search fits a second line next
to the first, so that its remainder leaks nowhere. Only the stronger is reported, marked
`unresolved`: its parameters describe the pair, not either line. The crate never reports two
lines closer than the resolution.

The two lines of such a pair trade their coefficients. Taken alone, each looks insignificant by its
Wald statistic, and most of all when the pair is in phase at the middle of the data. Pruning one
of them would bring back one line, unmarked, and the misfit with it. So a line within the
resolution of another is not pruned on its own statistic: the pair was significant when the search
found it. If the fit cannot hold the pair apart (its normal matrix singular), the weaker line goes
and the other stays marked `unresolved`. The flag depends on the data showing a misfit. Two lines
of 20″ at 0.3 resolution, in phase, against noise of 3 to 4.8″ over 4000 samples, miss about
2×10² of χ² with one line, and are found and marked (test
`two_lines_under_the_resolution_are_one_line`). A pair whose misfit is under the noise is one line
for these data, and comes out unmarked.

**The long lines.** A line whose period exceeds the span (k below `resolution`) is not searched: it
is the trend's. The quadratic absorbs all of it but a remainder. Below 2·`resolution` (fewer than
two cycles over the span) a line is not told from the trend either. The spectrum of a quadratic
over the span, the spherical Bessel j₂, peaks near one resolution; the remainder of a longer line,
j₃ and above, peaks near 1.4. So **nothing is reported below 2·resolution**. But a remainder is
fitted there: the scan proposes it, from the band's bottom edge when the caller's band starts at
the resolution, and the fit follows its k down to a quarter cycle over the span. It is counted in
`too_long`, so that it leaks into no line above. A line in that zone is the trend's companion: it
is not pruned on its Wald statistic, which trades its coefficients with the trend's.

**The aliasing: π over the median gap between successive distinct φ** (`alias_limit`). Above it,
half the samples are spaced more than half a period apart. Nothing is reported above it. The scan
still goes up to the caller's band top: a line there is found at its own k (which the irregular
sampling favours over its aliases), fitted, and counted in `folded`, instead of folding into false
lines in the band (test `a_line_beyond_the_alias_limit_is_not_reported`). Where its alias peak is
higher than its own, the crate cannot tell them apart. The answer is a band top no higher than
the sampling sees, or a sampling that sees the band: at 5 Hz, on the synthetic samplings of the
timings below, the alias limit is about 15 000 cycles per turn on the demo's motor and 1 600 on
the harmonic drive's.

**The band's edges.** A maximum of the scan at the band's top edge, or at its bottom edge when the
band starts above the resolution, is not taken: it is the slope of a line outside. A line just
outside the caller's band can still show through its sidelobes. The band is the caller's to draw
wide enough.

**The order of magnitude of what is seen.** With one hour at 5 Hz, the demo's motor (reduction 16,
about 16 turns a day, so 0.67 turn in the hour) has a resolution of 1.5 cycles per turn. It reports
from k = 3: the full step and the electrical period, not the pulley (k = 1/16). That needs about a
day of tracking. The harmonic drive's motor (about 150 turns a day) has 0.16 and reports from 0.32.

## Bounded

The memory and the time are bounded by the data's size N and by the band's width, and are known
before anything is computed:
- **The mesh**: `M = 2^⌈log₂(4 · span · 4 · band.max / π)⌉` points (span in rad), at most
  `MAX_MESH` = 2²⁰; beyond it, `MeshTooLarge`. It holds about 36 bytes per point: the FFT's buffers
  and twiddles, and the 4 spectra the scan keeps (to k_max, the weights' to 2·k_max).
- **The samples**: 8 bytes × N × (about 10 + 2 × lines), the current basis included.
- **The lines**: at most `MAX_LINES` = 16, so 3 + 48 parameters. The normal matrix is 51² doubles.
- **The time**: one pass per line, each an FFT of M points, the exact gain at 4 candidates × 4
  points (O(N × parameters) each) and a Levenberg-Marquardt fit, at most 100 iterations of
  O(N × parameters²). No step depends on the data in any other way.

For **one hour at 5 Hz** (N = 18 000) over **0.001 to 250 cycles per turn**, four lines and noise,
measured on a PC (x86-64, release, one thread):

| Motor | span | resolution | M | memory | time |
|---|---|---|---|---|---|
| harmonic drive, ~150 turns a day | 39 rad | 0.16 | 65 536 | about 2.4 MB (mesh) + 2.6 MB (samples) | 0.12 s (noise only: 0.016 s) |
| demo, ~16 turns a day | 4.2 rad | 1.5 | 8 192 | about 0.3 MB + 2.6 MB | 0.09 s (noise only: 0.009 s) |

It has not been measured on the Pi Zero 2 W. If the Pi is an order of magnitude slower on such
loops, that is about a second per axis. The search runs at an identifier's pace, not at the
sample's: the loop of 5 Hz never calls it.

## What is proved, and by which test

Every test is on a synthetic axis whose truth is known by construction (`tests/common/mod.rs`): an
irregular sampling of φ (a speed varying by ±40 %, a stop, a reversal, two gaps where φ runs on
without samples, a counter far from 0), lines, a quadratic drift, and white noise of varying σ,
seeded. Each tolerance comes from the number of draws, not from a fit to what passes.

| Test | What it proves |
|---|---|
| `four_lines::four_lines_are_found_within_their_uncertainties` | 100 seeds of four lines (k = 200, 50, 23.37, 0.45) plus a drift, 8 turns, 4000 samples. Every k is found closer than the resolution. The normalised deviations of k, amplitude and phase, pooled (400) and per line (300), are standard normal: mean, variance and fraction inside ±1, each within 4 of its standard deviations for that count. Extra lines, and true lines marked `unresolved`, stay within the false-alarm rate. `sigma_scale` is 1. `phi_ref` is the weighted mean of φ |
| `noise::pure_noise_gives_no_line_beyond_the_false_alarm_rate` | 400 seeds of white noise at the level 0.1, and 400 others at 0.01: false detections (reported or not) at most the rate announced, plus 4 of the binomial's standard deviations |
| `noise::a_drift_makes_no_line` | the same with a strong quadratic drift: it makes no line |
| `noise::understated_sigma_are_measured_and_make_no_line` | σ given at half the truth: `sigma_scale` is 2, and still no line beyond the rate |
| `limits::two_lines_under_the_resolution_are_one_line` | two lines 0.3 resolution apart, 8 seeds, in quadrature and in phase at `phi_ref`: always one line reported, between them, marked `unresolved` in both phases |
| `limits::two_lines_two_resolutions_apart_are_two_lines` | at 2 resolutions, both found, unmarked, at their k |
| `limits::a_line_longer_than_the_data_is_not_a_line` | lines of period 3.3, 2 and 1.25 spans, strong: none reported, `reported` starts at 2·resolution, and nothing of them remains in the residual (`sigma_scale` is 1) |
| `limits::a_line_beyond_the_alias_limit_is_not_reported` | a line at k = 200 on a sampling that sees up to 105: not reported, `folded` is 1, no alias in the band |
| `limits::the_search_stops_at_its_bound_and_says_so` | 18 lines: 16 found, the strongest, `capped` |
| `limits::the_mesh_is_bounded` | a band whose top needs a mesh beyond `MAX_MESH`: refused, with the mesh it would need |
| `contract::*` | each refusal by its typed error: fewer samples than parameters, a constant φ (and two values only), NaN and infinities with their place, σ ≤ 0, an empty or invalid band, a level outside (0, 1), a band outside what the data report. The same input gives the same result bit for bit. Extreme inputs (a residual of zeros, near f64's top, σ over 300 orders of magnitude, a counter at 1e9) and 500 random small inputs give a result or an error, never a panic |
| `fft::tests::matches_the_direct_sum` (unit) | the FFT is the direct sum, to its rounding bound |
| `scan::tests::spreading_matches_the_direct_sums` (unit) | the extirpolated sums are the direct ones, within the Lagrange remainder's bound (1.6e-3 of Σ\|g\| at the band's top) |
| `fap::tests::is_the_asymptotic_bound_and_decreases` (unit) | the false-alarm bound is its formula for large ν, is 1 at z = 0, and decreases |

The suite runs in about 40 s unoptimised (`cargo test -p cyclops-pec`, from `4_Firmware/`); each
statistical test spreads its seeds over four threads, and each seed's result depends on its seed
alone.
