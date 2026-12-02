# cyclops-centroid — the centroid without threshold of a star in a window

**Date** : 2026-10-19
**Dernière révision** : 2026-10-21 (#313: the calibration proved by bounds fixed in advance, the flag
`uncalibrated` removed); 2026-10-19 (#277, the first version)
**Statut** : actif — a brick of the core (ring 0), at the sensor's edge; no process calls it yet
**Référencé par** : `CLAUDE.md` (§ Harness), `4_Firmware/Cargo.toml`

The spec (§ La mesure, step 4): « le centroïde et la photométrie, par un estimateur sans seuil
adapté à l'échantillonnage ». This crate measures **one star in a window** of a monochrome frame —
its position, flux, FWHM, local background, the covariance of its position, the uncertainty of its
flux, its SNR and its flags — by fitting a model integrated over each pixel to **every pixel** of
the window with its noise: no pixel is kept or dropped by a threshold. Its matter: the workshop's
`spec.md`, § La mesure; annex B of the synthesis of 2026-10-18 (`agent-B-mesure.md`): § 1.3 (the
phase bias of the barycentre with threshold, the defocus to ≈ 1.5 px), § 2.1 (the relative
registration this centroid feeds), § 2.4 (what PHD2 does around its centroid); and the results of
#255, whose estimator this is.

- [What it does, and does not](#what-it-does-and-does-not)
- [Inputs and outputs](#inputs-and-outputs)
- [The estimator, and why](#the-estimator-and-why)
- [The background and the SNR, after PHD2](#the-background-and-the-snr-after-phd2)
- [The flags](#the-flags)
- [The required domain](#the-required-domain)
- [The calibration, and its proof](#the-calibration-and-its-proof)
- [What δ = 0.10 means for the registration](#what-δ--010-means-for-the-registration)
- [Outside the domain, measured](#outside-the-domain-measured)
- [The widths](#the-widths)
- [The phase bias](#the-phase-bias)
- [The limits](#the-limits)
- [The expected FWHM](#the-expected-fwhm)
- [Bounded, and its time](#bounded-and-its-time)
- [What is proved, and by which test](#what-is-proved-and-by-which-test)
- [Measuring again](#measuring-again)
- [PHD2](#phd2)

## What it does, and does not

- `Centroider::new(Config)`: checks what is known of the sensor (gain, read noise, black and
  saturation levels), the minimal SNR (5 by default) and the largest window, and allocates the
  working memory for that window;
- `Centroider::measure(&Window, &Guess) -> Result<Star, Error>`: the star near the approximate
  position, in the frame's pixels and in ADU, with its flags; it **allocates nothing**;
- `Star::valid()`: no flag raised — the only case where the position is presented as valid.

It is pure and deterministic — no clock, no I/O, no thread, no global state, no randomness; two
identical runs are identical bit for bit (on one platform: [The limits](#the-limits)) — and total:
every input gives a `Star` or a typed `Error`, never a panic, never a NaN position.

It does **not**:
- find the stars: the window and the approximate position come from the detection (ring 2, from
  the predicted positions or the full image);
- measure more than one star a window, nor separate blended stars: a neighbour is flagged, not
  fitted;
- read a Bayer frame: the caller gives superpixels or grey;
- correct the distortion (`distortion`), match or register the stars (`register`, which holds the
  mass check of PHD2), nor decide what to do with a flagged star: the thresholds and policies are
  ring 2's;
- check the sensor's parameters against the frame: they are trusted (a wrong read noise makes a
  wrong covariance);
- check that the optics is set inside the required domain (1.6 to 5 px of true FWHM, SNR 30 to
  500): ring 2's, on a frame ([The required domain](#the-required-domain)).

It depends on no crate, neither of the workspace nor outside it, in its code or in its tests:
`std` alone (an `erf`, a 4 × 4 Cholesky and a Levenberg-Marquardt are a few hundred lines).

## Inputs and outputs

| `Config` | Unit | Domain |
|---|---|---|
| `sensor.gain` | e⁻/ADU | finite, > 0 |
| `sensor.read_noise` | e⁻ RMS | finite, ≥ 0 |
| `sensor.black` | ADU | finite, ≥ 0: subtracted from every pixel |
| `sensor.saturation` | ADU | finite, > `black`: a raw pixel at or above it is saturated |
| `min_snr` | — | finite, > 0; `DEFAULT_MIN_SNR` = 5, under the required domain's bottom (30) and the measured one's (10) |
| `max_width`, `max_height` | px | ≥ `MIN_WINDOW` = 5 |

| `Window` | Unit | |
|---|---|---|
| `pixels: &[u16]` | ADU | pixel (i, j) is `pixels[j·stride + i]`; at least `(height − 1)·stride + width` of them |
| `width`, `height` | px | 5 to the configuration's largest |
| `stride` | px | ≥ `width` |
| `origin: [u32; 2]` | px | the window's first pixel in the frame: only adds to the returned position |

| `Guess` | Unit | |
|---|---|---|
| `position: [f64; 2]` | px, **window's** coordinates | finite, inside `[−0.5, width − 0.5] × [−0.5, height − 0.5]` |
| `fwhm: Option<f64>` | px | finite, > 0: the fit's first σ ([The expected FWHM](#the-expected-fwhm)) |

The pixel convention: pixel (i, j) covers `[i − ½, i + ½] × [j − ½, j + ½]`; its centre is at
`(i, j)` in the window, at `(origin[0] + i, origin[1] + j)` in the frame.

| `Star` | Unit | |
|---|---|---|
| `position: [f64; 2]` | px, **frame's** coordinates | the sub-pixel centre |
| `covariance: [[f64; 2]; 2]` | px² | of the position, the background's uncertainty included; infinite when the fit's normal matrix is not invertible |
| `flux`, `flux_sigma` | ADU | the integral over the plane of the fitted Gaussian, above the background, and its standard deviation |
| `fwhm` | px | the fitted Gaussian's |
| `background` | ADU per pixel | the local sky, above the black level |
| `snr` | — | Simonetti's ([The SNR](#the-background-and-the-snr-after-phd2)) |
| `flags: Flags` | | `saturated`, `edge`, `faint`, `not_converged`, `neighbour` ([The flags](#the-flags)) |

The errors (`Error`): `NotFinite(Input)`, `GainNotPositive`, `Negative(Input)` (read noise, black),
`SaturationNotAboveBlack`, `MinSnrNotPositive`, `MaxWindowTooSmall` at construction;
`EmptyWindow`, `WindowTooSmall`, `WindowTooLarge`, `StrideTooSmall`,
`PixelsTooShort { needed, given }` (an overflowing stride included), `PositionOutsideWindow`,
`FwhmNotPositive` at measurement.

## The estimator, and why

Every pixel `(i, j)` inside the window's frame (its outer ring, which measures the background) is
fitted by

```
μ_ij = B + F·X_i·Y_j,    X_i = Φ((i + ½ − x)/σ) − Φ((i − ½ − x)/σ)    (and Y_j in y)
```

a **round Gaussian integrated exactly over the pixel**, of centre (x, y), flux F and width σ, on
the background B of the frame; Φ is the normal distribution function, through an `erf` written by
hand (`src/erf.rs`: a series and a continued fraction, checked against mpmath at 50 digits, an
absolute error under 2·10⁻¹⁵).

- **Without threshold**: every pixel counts, weighted by its noise; nothing jumps when a pixel
  crosses a level. That is the defect of the barycentre with threshold of tetra3 and PHD2 (annex B
  § 1.3): discontinuous, and biased by 0.015 to 0.07 px even at 2–3 px of FWHM.
- **Integrated over the pixel**, not sampled at its centre: on its own family the model has no
  phase bias at any sampling ([The phase bias](#the-phase-bias): 10⁻⁴ px, the ADC's rounding).
- **Separable**: the `width + height` pixel integrals are computed once per evaluation, a pixel
  costs a product.
- **Four parameters** `(x, y, F, ln σ)`: the log keeps σ positive. A profile the model does not
  suppose (a Moffat) is wrong in its wings, but symmetric: its position stays unbiased to first
  order; the rest is the residual phase bias, measured.

**The weights**: `w = 1/V(μ)`, `V(μ) = max(μ, 0)/g + (σ_r/g)² + 1/12` ADU² — the photons of the
sky and the star, the read noise, the quantization — at the **model's** value, not the data's (the
data's weights bias the flux low). They are recomputed at each iterate and frozen within a step: the
fixed point solves `Σ w·(d − μ)·∂μ/∂p = 0`, the quasi-likelihood score, unbiased at the truth.

**The minimization**: Levenberg-Marquardt with Marquardt's diagonal scaling; a step is accepted
when it lowers the cost under the frozen weights; a step moves the centre by 1 px at most and σ by
a factor e^½. It has converged when the Gauss-Newton decrement `δᵀAδ` (the χ² the step gains) is
under 10⁻¹⁰, within 50 steps. **The start**: the brightest pixel inside, within one pixel of the
guess, refined by the barycentre of the positive excess of its 3 × 3 (clamped to that pixel);
σ from the expected FWHM, else 1 px.

**The covariance**: `A⁻¹`, `A = Σ w·∇μ∇μᵀ` at the solution, plus the background's: an error δB of
the level moves the parameters by `−q·δB`, `q = A⁻¹·Σ w·∂μ/∂p`, so `q·qᵀ·V(B)/n_bg` is added, n_bg
the frame's kept pixels. The noise model is trusted: the covariance is **not** rescaled by the χ²,
and no term of the model's error is added (the arbitration of the brief: such a term, fitted on the
test families, would pass the test by construction).

## The background and the SNR, after PHD2

**The background** is the sigma-clipped mean of the window's frame — PHD2's idea (`Star::Find`: an
annulus around the star, sigma-clipped), which the brief takes. The clipping is this crate's own:
PHD2 clips at 2σ around the mean, σ the sample's, until the mean moves by less than 0.5 ADU. On a
frame of a few dozen pixels, a neighbour of a few bright pixels inflates that σ itself (three pixels
at 100 σ in 32 give a sample σ near 30 σ) and survives the clipping. Here the start is the frame's
**median**, the width **3σ of the noise model** at the current level (known from the sensor, not
measured on the contaminated sample: a clean frame keeps 99.7 % of its pixels), repeated until the
level no longer changes, 9 times at most (PHD2's bound). Fewer than half of the frame kept: the
star is flagged `neighbour` (the frame is not the sky's).

**The SNR** is Simonetti's formula (2004), PHD2's, with its `1/nbg` corrected to `n/nbg` (#255):

```
SNR = F / √(F/g + n·σ_bg²·(1 + n/n_bg))
```

F the fitted flux (ADU), g the gain, σ_bg² the noise model's variance at the background, n_bg the
frame's kept pixels, and n the **noise-equivalent area** of the fitted pixel profile, `(Σ P)²/Σ P²`
(px): the area an optimal measurement counts, where PHD2 counts the pixels above its threshold.
Read with the brief's « `n/nbg` »: the variance of a sum over n pixels whose background is the
mean of n_bg others is `n·σ² + n²·σ²/n_bg`.

## The flags

| Flag | Raised when |
|---|---|
| `saturated` | a raw pixel at or above `sensor.saturation`, its centre within the support's radius plus half a pixel's diagonal of the star (PHD2's test, at the known level) |
| `edge` | the support, a disk of `SUPPORT_FWHM` = 1.5 fitted FWHM, leaves the inside of the window: light truncated, or reaching the frame the background is measured on. At 1.5 FWHM a Gaussian's pixels are under 2·10⁻³ of its peak |
| `faint` | the SNR is under `min_snr` (a flux ≤ 0 included) |
| `not_converged` | no convergence within 50 steps, the centre leaving the window, σ leaving `[0.05 px, window]`, or the normal matrix not invertible |
| `neighbour` | light **rises outwards** around the fitted centre, or the background's frame is more than half rejected |

**The neighbour**, independent of the profile: around the fitted centre the pixels inside the
frame are grouped in 8 sectors of 45° and rings 1 px wide; in a sector, the mean excess of a ring
may not exceed the mean excess of a ring at least three further in by more than 5 standard
deviations of their difference (from the noise model; the background's error is common and
cancels). It holds for any profile that does not increase with the radius — a Gaussian, a Moffat,
an elongated star, the disk of a defocused lens (not the ring of an obstructed aperture, which
rises outwards and would be flagged): every point of a pixel is within `√2/2` of its centre, so a
pixel whose centre is at r carries between `f(r + 0.71)` and `f(r − 0.71)`; two rings three apart
hold centres more than 2 px apart, with 0.29 px to spare for the error of the fitted centre.
A neighbour is seen only where its light exceeds the star's own three rings further in: one inside
the star's bright core merges with it and is not seen (`tests/flags.rs` sees one at 3 FWHM of half
the flux, and at 3.5 FWHM of a fifth).

**It is a test at 5 σ, and an isolated star fails it now and then.** R rings make
`8·(R − 3)·(R − 2)/2` comparisons, each a false alarm with the probability Q(5) = 2.87·10⁻⁷ under
Gaussian noise; by the union bound, a star's rate is at most 1.5·10⁻⁴ in an 11 × 11 window,
3.5·10⁻⁴ in 15 × 15, 1.6·10⁻³ in 29 × 29. Measured on the calibration's 270 000 isolated stars: 1
(`tests/calibration.rs`, which bounds each cell by that rate). So the flag says « maybe in the
way », not « wrong »: the star's numbers are returned as for any other, and the calibration keeps
an isolated star so flagged (the architect's decision 4, #313). The test is not weakened for the
calibration to pass.

**A flagged star is not presented as valid**: `Star::valid()` is false; its numbers are still
returned, finite where they can be. What ring 2 does with it is ring 2's.

**No flag says « outside the calibrated domain ».** #277 had one, `uncalibrated`, raised under a
fitted FWHM of 1.5 px; #313 removed it, because it could not keep its promise: the fitted FWHM is
the Gaussian's, and a profile of heavier wings is fitted wider than it is. A Moffat β = 2.5 of true
FWHM 1.5 px — outside the domain — is fitted 1.86 to 2.16 px wide; a Moffat β = 4 of 1.6 px —
inside — 1.82 to 1.98 px ([The widths](#the-widths)). No bound on the fitted width of one star
separates the two. The true FWHM is a property of the optics and its focus, the same for every
star of a frame: ring 2 checks it on the frame's population.

## The required domain

**From 1.6 to 5 px of true FWHM, and SNR 30 to 500** (the architect's decision 1, #313), on the
model's family and on two profiles it does not suppose. **That domain is a property of the optical
setting** — the focus, the defocus the spec aims at (annex B § 1.3: ≈ 1.5 px), the seeing, the
exposure — not of one star: a frame of an optic set inside it gives stars inside it, but for the
faintest. The crate does not check it; ring 2 does, on a frame, with [the widths](#the-widths).

Under 1.6 px and under SNR 30, the variance is measured and written
([Outside the domain](#outside-the-domain-measured)), not required.

## The calibration, and its proof

`tests/calibration.rs`, in the suite. **The cells**: the three families × FWHM 1.6, 2.5 and 5 px ×
SNR 30, 100 and 500 — 27 cells, the corners and the middle of the domain. Each draws **10 000
stars**, each centred uniformly within half a pixel of its window's centre, with its own Poisson,
read and quantization noise, on the tests' sensor (4 e⁻/ADU, 3 e⁻, black 100 ADU, 16 bits) and sky
(50 ADU a pixel), in a window built for it (`common::side`: inside, unsaturated, isolated). The SNR
of a cell is the true one — Simonetti's formula with the profile's own noise-equivalent area, not
the model's. The Moffat profiles are integrated over the pixels by Gauss-Legendre in the tests,
never by the crate's erf: no « inverse crime ».

**The statistic**: the whitened position errors `L⁻¹·(x̂ − x)`, two a star, **of every star
drawn**: N = 20 000 a cell, always. A star flagged `neighbour` counts, with its returned position;
any other flag on a star of the domain fails the test. Under a true covariance they follow
N(0, 1).

**The bound of a cell, fixed before any measure**: the variance in `[1 − (δ + s), 1 + (δ + s)]`.
- **δ = 0.10**, the margin of model bias admitted on the variance (the architect's decision 2): a σ
  announced too small by 5 % at most. [What it means for the registration](#what-δ--010-means-for-the-registration).
- **s = k·√(2/N)**, the sampling tolerance: the sample variance of N values of N(0, v) has the
  standard deviation v·√(2/N).
- **k = 4.748**, from the number of checks: the suite makes 63 — the position's variance in the 27
  cells, the flux's in the 9 cells of the model's family (one error a star), the count of false
  neighbours in the 27 cells — and its false alarm is held at α = 10⁻³ by Bonferroni, α/63 a
  check. Two-sided, z = Φ⁻¹(1 − α/126) = 4.316; at the margin's top, v = 1 + δ, the sample variance
  spreads 1.1 times wider: k = (1 + δ)·z. The χ²'s skew, by Wilson–Hilferty, leaves the exact tail
  of a check at 1.03·10⁻⁵ (position) and 1.14·10⁻⁵ (flux), under α/63 = 1.59·10⁻⁵.
- **N**: s ≤ 0.05 needs N ≥ 2·(k/0.05)² = 18 034; 10 000 stars, N = 20 000, **s = 0.0475**: the
  band is **[0.8525, 1.1475]**. (The flux: N = 10 000, s = 0.067, [0.833, 1.167].)
- **The false neighbours**, a cell's count at most the smallest b with
  `P(Binomial(10 000, p) > b) ≤ α/63`, p the union bound above: 9 in 11 × 11, 14 in 15 × 15,
  19 in 19 × 19, 21 in 21 × 21, 35 in 29 × 29.
- **The mean** of the whitened errors is written, without a bound: the phase bias bounds it
  ([The phase bias](#the-phase-bias)). So is the excess kurtosis, which the tolerance's √(2/N)
  supposes near 0.

The test computes k, s and the neighbours' bounds itself, checks Q against Abramowitz & Stegun,
and asserts s ≤ 0.05 and the χ² tails within their budget. **It can fail**: a cell outside its band,
or a star of the domain with a flag other than `neighbour`, fails the suite; nothing in it is taken
from a measure of this crate.

**The result** (the test's own output, `cargo test -p cyclops-centroid --test calibration --
--nocapture`):

| Profile | FWHM (px) | SNR | window | variance | mean | kurtosis | neighbours / bound | other flags | flux variance | F̂/F | time (s, 12 cells at once) |
|---|---|---|---|---|---|---|---|---|---|---|---|
| Gaussian | 1.6 | 30 | 11 × 11 | 1.0176 | +0.0072 | +0.037 | 0 / 9 | 0/0/0/0 | 0.9962 | 1.0014 | 2.9 |
| Gaussian | 1.6 | 100 | 11 × 11 | 0.9899 | -0.0048 | +0.002 | 0 / 9 | 0/0/0/0 | 0.9958 | 1.0002 | 1.6 |
| Gaussian | 1.6 | 500 | 11 × 11 | 1.0051 | -0.0032 | +0.046 | 0 / 9 | 0/0/0/0 | 1.0037 | 1.0000 | 2.5 |
| Gaussian | 2.5 | 30 | 15 × 15 | 1.0079 | +0.0079 | +0.005 | 0 / 14 | 0/0/0/0 | 1.0223 | 1.0013 | 2.8 |
| Gaussian | 2.5 | 100 | 15 × 15 | 0.9873 | -0.0107 | +0.034 | 0 / 14 | 0/0/0/0 | 1.0116 | 1.0002 | 2.3 |
| Gaussian | 2.5 | 500 | 15 × 15 | 0.9933 | +0.0018 | -0.040 | 0 / 14 | 0/0/0/0 | 1.0185 | 1.0000 | 2.5 |
| Gaussian | 5 | 30 | 21 × 21 | 1.0241 | +0.0023 | +0.001 | 0 / 21 | 0/0/0/0 | 1.0355 | 1.0034 | 5.1 |
| Gaussian | 5 | 100 | 21 × 21 | 0.9955 | +0.0030 | -0.006 | 0 / 21 | 0/0/0/0 | 1.0009 | 1.0004 | 5.2 |
| Gaussian | 5 | 500 | 21 × 21 | 1.0079 | +0.0009 | -0.010 | 0 / 21 | 0/0/0/0 | 1.0187 | 1.0000 | 4.4 |
| Moffat β=2.5 | 1.6 | 30 | 15 × 15 | 1.0171 | +0.0083 | +0.049 | 0 / 14 | 0/0/0/0 | 1.4297 (not asserted) | 0.8737 | 6.4 |
| Moffat β=2.5 | 1.6 | 100 | 15 × 15 | 1.0365 | -0.0092 | +0.052 | 0 / 14 | 0/0/0/0 | 1.3012 (not asserted) | 0.8957 | 4.8 |
| Moffat β=2.5 | 1.6 | 500 | 15 × 15 | 1.0626 | +0.0164 | -0.002 | 0 / 14 | 0/0/0/0 | 1.1222 (not asserted) | 0.9393 | 4.1 |
| Moffat β=2.5 | 2.5 | 30 | 19 × 19 | 1.0242 | -0.0002 | +0.002 | 0 / 19 | 0/0/0/0 | 1.5854 (not asserted) | 0.8574 | 4.6 |
| Moffat β=2.5 | 2.5 | 100 | 19 × 19 | 1.0246 | +0.0010 | -0.021 | 0 / 19 | 0/0/0/0 | 1.4205 (not asserted) | 0.8755 | 5.6 |
| Moffat β=2.5 | 2.5 | 500 | 19 × 19 | 1.0701 | -0.0003 | +0.036 | 0 / 19 | 0/0/0/0 | 1.1891 (not asserted) | 0.9213 | 5.8 |
| Moffat β=2.5 | 5 | 30 | 29 × 29 | 0.9959 | -0.0002 | +0.002 | 0 / 35 | 0/0/0/0 | 1.8050 (not asserted) | 0.8413 | 9.1 |
| Moffat β=2.5 | 5 | 100 | 29 × 29 | 1.0035 | +0.0023 | -0.008 | 0 / 35 | 0/0/0/0 | 1.6421 (not asserted) | 0.8526 | 9.0 |
| Moffat β=2.5 | 5 | 500 | 29 × 29 | 1.0281 | -0.0026 | -0.006 | 0 / 35 | 0/0/0/0 | 1.3667 (not asserted) | 0.8905 | 9.9 |
| Moffat β=4 | 1.6 | 30 | 15 × 15 | 1.0207 | +0.0125 | +0.072 | 1 / 14 | 0/0/0/0 | 1.1881 (not asserted) | 0.9424 | 2.8 |
| Moffat β=4 | 1.6 | 100 | 15 × 15 | 1.0202 | -0.0076 | +0.005 | 0 / 14 | 0/0/0/0 | 1.1348 (not asserted) | 0.9549 | 4.0 |
| Moffat β=4 | 1.6 | 500 | 15 × 15 | 1.0534 | +0.0013 | +0.015 | 0 / 14 | 0/0/0/0 | 1.0459 (not asserted) | 0.9788 | 3.1 |
| Moffat β=4 | 2.5 | 30 | 19 × 19 | 1.0285 | -0.0125 | +0.016 | 0 / 19 | 0/0/0/0 | 1.2833 (not asserted) | 0.9322 | 2.3 |
| Moffat β=4 | 2.5 | 100 | 19 × 19 | 1.0243 | -0.0036 | +0.026 | 0 / 19 | 0/0/0/0 | 1.1700 (not asserted) | 0.9432 | 3.2 |
| Moffat β=4 | 2.5 | 500 | 19 × 19 | 1.0446 | +0.0028 | +0.016 | 0 / 19 | 0/0/0/0 | 1.0916 (not asserted) | 0.9703 | 2.2 |
| Moffat β=4 | 5 | 30 | 29 × 29 | 1.0120 | -0.0024 | +0.109 | 0 / 35 | 0/0/0/0 | 1.3337 (not asserted) | 0.9250 | 4.8 |
| Moffat β=4 | 5 | 100 | 29 × 29 | 1.0057 | -0.0043 | +0.032 | 0 / 35 | 0/0/0/0 | 1.2335 (not asserted) | 0.9308 | 5.2 |
| Moffat β=4 | 5 | 500 | 29 × 29 | 1.0208 | +0.0059 | -0.006 | 0 / 35 | 0/0/0/0 | 1.1065 (not asserted) | 0.9554 | 5.0 |

What it says:
- **Every cell is inside its band**, and with room: the variance is 0.99 to 1.07, the band's top
  1.1475. The highest are on the Moffat profiles at SNR 500 (1.04 to 1.07 at 1.6 and 2.5 px): the
  residual phase bias of a profile the model does not suppose, which does not shrink with the
  SNR while σ does ([The phase bias](#the-phase-bias)).
- **No star of the domain raised a flag** but one `neighbour`, in 270 000 (Moffat β = 4, 1.6 px,
  SNR 30): a rate of 4·10⁻⁶, against the 1.5·10⁻⁴ to 1.6·10⁻³ of the union bound.
- **The mean** is within ±0.017 of 0 everywhere; **the kurtosis** within ±0.11.
- **The flux** of the model's family: its variance 0.996 to 1.036, F̂/F 1.000 to 1.003. On the
  Moffat profiles the flux is the fitted Gaussian's, 84 to 98 % of the true one, its variance up to
  1.8 times the announced one: a photometry consistent from star to star of one profile, not an absolute one;
  not asserted.

**Its time**: 27 cells, 270 000 stars rendered and fitted, about 55 s of CPU on the host, 6 to 13 s on its
12 threads, each cell its own test (alone, from 0.5 s, a Gaussian of 1.6 px, to 6 s, a Moffat of 5 px
in 29 × 29). The suite plays it in the dev profile (at opt-level 1, `ci/check.sh`), where it would
take about 8 minutes of CPU unoptimised: this package alone is optimised there, at opt-level 3
(`[profile.dev.package.cyclops-centroid]` in `4_Firmware/Cargo.toml`, the architect's decision 6).

## What δ = 0.10 means for the registration

The registration (`register`; annex B § 2.1, step 4) fits a similarity or an affine to the stars of
a frame by weighted least squares, with the weights `wⱼ = 1/(σⱼ² + σ_atm²)`: σⱼ the star's σ this
crate announces, σ_atm the floor of the turbulence (≈ 0.5 to 1″ a star), which keeps a bright star
from carrying everything. Suppose the announced variance is short by the whole margin: the true
variance of star j is `(1 + εⱼ)·σⱼ² + σ_atm²`, |εⱼ| ≤ δ.

1. **The estimate stays unbiased.** The weights come from the announced σ, not from the errors: a
   linear estimator with fixed weights is unbiased when the errors are (their mean: the phase
   bias).
2. **A common scale does not move it** (all εⱼ equal, σ_atm negligible): the weights are the
   optimal ones up to a common factor, and weighted least squares is invariant to it. Only the
   covariance the registration announces changes.
3. **Unequal errors cost efficiency, little.** The weight given over the optimal one is
   `rⱼ = ((1 + εⱼ)·σⱼ² + σ_atm²)/(σⱼ² + σ_atm²)`, within [1 − δ, 1 + δ] — closer to 1 the more
   σ_atm dominates. By the Kantorovich inequality (in its matrix form, for any linear combination
   of the fitted parameters), the variance of the registration over the optimal one is at most
   `(1 + R)²/(4R)`, R the ratio of the largest rⱼ to the smallest: R ≤ 1.1/0.9 = 1.22 gives
   **1.010** — 1 % in variance, 0.5 % in σ, in the worst case; R ≤ 1.1 (every εⱼ of one sign)
   gives 1.0023.
4. **The covariance the registration announces**, from its normal matrix `(Σ wⱼ gⱼ gⱼᵀ)⁻¹`, is
   short by the factor of its stars' errors: for one star, the announced variance over the true
   one is `(σⱼ² + σ_atm²)/((1 + εⱼ)·σⱼ² + σ_atm²)` ≥ 1/(1 + δ). **At most 10 % in variance, 5 % in
   σ**, reached when σⱼ ≫ σ_atm (the faint stars); 5 % in variance when σⱼ = σ_atm; nothing when the
   floor dominates. The rescaling by χ²/ddl that annex B § 2.1 (step 5) applies absorbs a common
   part of it.

So δ = 0.10 costs the registration at most 1 % of variance, and its announced covariance at most
5 % of σ: what the architect's decision 2 accepted.

## Outside the domain, measured

The measure (`tests/measure.rs`, `calibration_table`, by hand): 3000 stars a cell, the same
construction, FWHM 0.7 to 5 px, SNR 10 to 500 — inside and outside the domain. « measured » counts
the stars without a flag other than `neighbour`, on which every number is taken (outside the domain
the other flags are raised, and a star not converged has no position to whiten); « flags » counts
saturated / edge / faint / not converged / neighbour. The fitted FWHM is its mean ± its standard
deviation; F̂/F the mean of the flux's ratio.

| Profile | FWHM (px) | SNR | measured / 3000 | flags sat/edge/faint/nc/nb | mean | variance | kurtosis | fitted FWHM (px) | F̂/F | flux variance |
|---|---|---|---|---|---|---|---|---|---|---|
| Gaussian | 0.7 | 10 | 2655 | 0/5/11/343/0 | -0.005 | 1.421 | +7.08 | 0.664 ± 0.310 | 1.056 | 0.744 |
| Gaussian | 0.7 | 30 | 2736 | 0/0/0/264/0 | -0.034 | 1.091 | +2.04 | 0.681 ± 0.143 | 1.005 | 0.933 |
| Gaussian | 0.7 | 100 | 2929 | 0/0/0/71/0 | -0.010 | 0.990 | +0.12 | 0.699 ± 0.032 | 1.000 | 1.035 |
| Gaussian | 0.7 | 500 | 3000 | 0/0/0/0/0 | +0.012 | 0.998 | +0.03 | 0.700 ± 0.002 | 1.000 | 1.003 |
| Gaussian | 1 | 10 | 2904 | 0/2/0/94/0 | +0.010 | 1.492 | +5.55 | 0.924 ± 0.300 | 1.027 | 0.908 |
| Gaussian | 1 | 30 | 2993 | 0/0/0/7/0 | +0.008 | 1.057 | +0.62 | 0.989 ± 0.093 | 1.001 | 0.994 |
| Gaussian | 1 | 100 | 3000 | 0/0/0/0/0 | +0.014 | 1.004 | -0.05 | 1.000 ± 0.011 | 1.000 | 0.964 |
| Gaussian | 1 | 500 | 3000 | 0/0/0/0/0 | +0.006 | 1.010 | +0.11 | 1.000 ± 0.002 | 1.000 | 1.005 |
| Gaussian | 1.3 | 10 | 2988 | 0/0/0/12/0 | -0.012 | 1.290 | +7.93 | 1.265 ± 0.246 | 1.012 | 1.025 |
| Gaussian | 1.3 | 30 | 3000 | 0/0/0/0/0 | -0.007 | 1.007 | +0.09 | 1.298 ± 0.054 | 1.001 | 1.039 |
| Gaussian | 1.3 | 100 | 3000 | 0/0/0/0/0 | +0.024 | 1.017 | +0.02 | 1.300 ± 0.012 | 1.000 | 1.011 |
| Gaussian | 1.3 | 500 | 3000 | 0/0/0/0/0 | +0.012 | 1.009 | -0.02 | 1.300 ± 0.002 | 1.000 | 0.967 |
| Gaussian | 1.4 | 10 | 2995 | 0/0/0/5/0 | +0.014 | 1.187 | +2.50 | 1.379 ± 0.226 | 1.010 | 1.046 |
| Gaussian | 1.4 | 30 | 3000 | 0/0/0/0/0 | -0.013 | 0.991 | +0.00 | 1.399 ± 0.054 | 1.001 | 0.967 |
| Gaussian | 1.4 | 100 | 3000 | 0/0/0/0/0 | -0.001 | 1.014 | -0.07 | 1.400 ± 0.012 | 1.000 | 0.975 |
| Gaussian | 1.4 | 500 | 3000 | 0/0/0/0/0 | +0.004 | 1.003 | -0.04 | 1.400 ± 0.002 | 1.000 | 1.010 |
| Gaussian | 1.5 | 10 | 2996 | 0/0/0/4/0 | -0.004 | 1.244 | +12.62 | 1.486 ± 0.224 | 1.010 | 1.093 |
| Gaussian | 1.5 | 30 | 3000 | 0/0/0/0/0 | +0.004 | 0.972 | +0.04 | 1.498 ± 0.056 | 1.002 | 1.025 |
| Gaussian | 1.5 | 100 | 3000 | 0/0/0/0/0 | +0.010 | 1.020 | +0.04 | 1.500 ± 0.013 | 1.000 | 1.003 |
| Gaussian | 1.5 | 500 | 3000 | 0/0/0/0/0 | +0.020 | 0.968 | +0.01 | 1.500 ± 0.002 | 1.000 | 1.030 |
| Gaussian | 1.6 | 10 | 2997 | 0/1/0/2/0 | +0.005 | 1.113 | +1.49 | 1.597 ± 0.206 | 1.018 | 1.058 |
| Gaussian | 1.6 | 30 | 3000 | 0/0/0/0/0 | -0.000 | 0.982 | -0.03 | 1.598 ± 0.058 | 1.002 | 1.039 |
| Gaussian | 1.6 | 100 | 3000 | 0/0/0/0/0 | +0.010 | 0.985 | +0.00 | 1.600 ± 0.014 | 1.000 | 0.992 |
| Gaussian | 1.6 | 500 | 3000 | 0/0/0/0/0 | -0.019 | 1.009 | +0.01 | 1.600 ± 0.002 | 1.000 | 0.978 |
| Gaussian | 2.5 | 10 | 2996 | 0/4/0/2/0 | +0.002 | 1.060 | +0.16 | 2.496 ± 0.288 | 1.013 | 1.091 |
| Gaussian | 2.5 | 30 | 3000 | 0/0/0/0/0 | -0.004 | 0.984 | -0.00 | 2.500 ± 0.086 | 1.002 | 1.037 |
| Gaussian | 2.5 | 100 | 3000 | 0/0/0/0/0 | -0.011 | 0.961 | +0.01 | 2.500 ± 0.022 | 1.001 | 0.996 |
| Gaussian | 2.5 | 500 | 3000 | 0/0/0/0/0 | +0.020 | 1.014 | +0.06 | 2.500 ± 0.003 | 1.000 | 0.995 |
| Gaussian | 5 | 10 | 2835 | 0/164/0/1/0 | +0.021 | 1.102 | +0.21 | 4.958 ± 0.470 | 1.001 | 0.970 |
| Gaussian | 5 | 30 | 3000 | 0/0/0/0/0 | +0.003 | 1.024 | +0.07 | 5.005 ± 0.169 | 1.003 | 0.996 |
| Gaussian | 5 | 100 | 3000 | 0/0/0/0/0 | +0.002 | 1.017 | +0.03 | 5.000 ± 0.049 | 1.000 | 1.012 |
| Gaussian | 5 | 500 | 3000 | 0/0/0/0/0 | +0.010 | 0.951 | +0.03 | 5.000 ± 0.008 | 1.000 | 0.979 |
| Moffat β=2.5 | 0.7 | 10 | 2896 | 0/1/1/104/0 | -0.001 | 1.355 | +3.64 | 0.921 ± 0.313 | 0.964 | 1.039 |
| Moffat β=2.5 | 0.7 | 30 | 2998 | 0/0/0/2/0 | +0.032 | 1.862 | -0.33 | 0.999 ± 0.084 | 0.943 | 1.192 |
| Moffat β=2.5 | 0.7 | 100 | 3000 | 0/0/0/0/0 | +0.089 | 18.524 | -1.31 | 1.021 ± 0.054 | 0.948 | 1.485 |
| Moffat β=2.5 | 0.7 | 500 | 3000 | 0/0/0/0/0 | +0.549 | 340.139 | -1.47 | 1.094 ± 0.054 | 0.967 | 7.398 |
| Moffat β=2.5 | 1 | 10 | 2986 | 0/1/0/13/0 | +0.004 | 1.222 | +2.47 | 1.274 ± 0.266 | 0.920 | 1.296 |
| Moffat β=2.5 | 1 | 30 | 3000 | 0/0/0/0/0 | +0.005 | 1.428 | -0.18 | 1.305 ± 0.077 | 0.906 | 1.288 |
| Moffat β=2.5 | 1 | 100 | 3000 | 0/0/0/0/0 | +0.015 | 3.385 | -0.77 | 1.359 ± 0.047 | 0.921 | 2.144 |
| Moffat β=2.5 | 1 | 500 | 3000 | 0/0/0/0/0 | -0.009 | 16.357 | -1.29 | 1.500 ± 0.013 | 0.956 | 1.184 |
| Moffat β=2.5 | 1.3 | 10 | 2996 | 0/1/0/3/0 | -0.000 | 1.121 | +0.62 | 1.605 ± 0.255 | 0.893 | 1.466 |
| Moffat β=2.5 | 1.3 | 30 | 3000 | 0/0/0/0/0 | -0.010 | 1.082 | +0.04 | 1.635 ± 0.081 | 0.885 | 1.429 |
| Moffat β=2.5 | 1.3 | 100 | 3000 | 0/0/0/0/0 | -0.009 | 1.068 | -0.04 | 1.715 ± 0.025 | 0.906 | 1.354 |
| Moffat β=2.5 | 1.3 | 500 | 3000 | 0/0/0/0/0 | -0.008 | 2.007 | -0.33 | 1.899 ± 0.008 | 0.946 | 1.244 |
| Moffat β=2.5 | 1.4 | 10 | 2997 | 0/0/0/3/0 | -0.000 | 1.064 | +0.13 | 1.719 ± 0.259 | 0.887 | 1.497 |
| Moffat β=2.5 | 1.4 | 30 | 3000 | 0/0/0/0/0 | +0.014 | 1.048 | -0.02 | 1.749 ± 0.085 | 0.880 | 1.514 |
| Moffat β=2.5 | 1.4 | 100 | 3000 | 0/0/0/0/0 | -0.001 | 1.029 | +0.01 | 1.833 ± 0.023 | 0.902 | 1.277 |
| Moffat β=2.5 | 1.4 | 500 | 3000 | 0/0/0/0/0 | -0.012 | 1.216 | +0.02 | 2.029 ± 0.006 | 0.943 | 1.122 |
| Moffat β=2.5 | 1.5 | 10 | 2996 | 0/2/0/2/0 | +0.024 | 1.103 | +0.13 | 1.833 ± 0.275 | 0.885 | 1.585 |
| Moffat β=2.5 | 1.5 | 30 | 3000 | 0/0/0/0/0 | -0.013 | 1.043 | -0.12 | 1.862 ± 0.087 | 0.877 | 1.424 |
| Moffat β=2.5 | 1.5 | 100 | 3000 | 0/0/0/0/0 | -0.001 | 1.012 | -0.00 | 1.951 ± 0.023 | 0.898 | 1.258 |
| Moffat β=2.5 | 1.5 | 500 | 3000 | 0/0/0/0/0 | +0.023 | 1.060 | -0.09 | 2.156 ± 0.005 | 0.940 | 1.144 |
| Moffat β=2.5 | 1.6 | 10 | 2996 | 0/1/0/4/0 | +0.001 | 1.071 | -0.04 | 1.952 ± 0.287 | 0.881 | 1.610 |
| Moffat β=2.5 | 1.6 | 30 | 3000 | 0/0/0/0/0 | +0.000 | 1.014 | +0.02 | 1.981 ± 0.088 | 0.875 | 1.443 |
| Moffat β=2.5 | 1.6 | 100 | 3000 | 0/0/0/0/0 | +0.036 | 1.020 | -0.08 | 2.070 ± 0.024 | 0.896 | 1.270 |
| Moffat β=2.5 | 1.6 | 500 | 3000 | 0/0/0/0/0 | -0.001 | 1.056 | +0.03 | 2.294 ± 0.005 | 0.939 | 1.128 |
| Moffat β=2.5 | 2.5 | 10 | 2997 | 0/1/0/2/0 | -0.018 | 1.105 | +0.03 | 2.989 ± 0.422 | 0.866 | 1.845 |
| Moffat β=2.5 | 2.5 | 30 | 3000 | 0/0/0/0/0 | -0.011 | 1.022 | -0.02 | 3.021 ± 0.132 | 0.859 | 1.564 |
| Moffat β=2.5 | 2.5 | 100 | 3000 | 0/0/0/0/0 | +0.028 | 0.983 | -0.00 | 3.130 ± 0.038 | 0.876 | 1.326 |
| Moffat β=2.5 | 2.5 | 500 | 3000 | 0/0/0/0/0 | -0.006 | 1.033 | +0.05 | 3.445 ± 0.007 | 0.921 | 1.143 |
| Moffat β=2.5 | 5 | 10 | 2968 | 0/31/0/5/0 | -0.011 | 1.072 | -0.08 | 5.915 ± 0.778 | 0.858 | 1.878 |
| Moffat β=2.5 | 5 | 30 | 3000 | 0/0/0/0/0 | +0.005 | 0.998 | -0.02 | 5.905 ± 0.254 | 0.841 | 1.813 |
| Moffat β=2.5 | 5 | 100 | 3000 | 0/0/0/0/0 | -0.005 | 1.038 | +0.04 | 6.046 ± 0.080 | 0.852 | 1.658 |
| Moffat β=2.5 | 5 | 500 | 3000 | 0/0/0/0/0 | -0.001 | 1.057 | +0.01 | 6.504 ± 0.016 | 0.890 | 1.328 |
| Moffat β=4 | 0.7 | 10 | 2820 | 0/1/7/176/0 | -0.001 | 1.484 | +4.55 | 0.789 ± 0.313 | 1.020 | 0.894 |
| Moffat β=4 | 0.7 | 30 | 2983 | 0/0/0/17/0 | +0.011 | 1.379 | +0.11 | 0.870 ± 0.100 | 0.985 | 0.955 |
| Moffat β=4 | 0.7 | 100 | 3000 | 0/0/0/0/0 | -0.026 | 10.328 | -1.13 | 0.890 ± 0.037 | 0.986 | 1.100 |
| Moffat β=4 | 0.7 | 500 | 3000 | 0/0/0/0/0 | +0.167 | 341.933 | -1.48 | 0.914 ± 0.036 | 0.992 | 1.486 |
| Moffat β=4 | 1 | 10 | 2963 | 0/2/0/35/0 | +0.007 | 1.277 | +3.42 | 1.133 ± 0.271 | 0.975 | 1.093 |
| Moffat β=4 | 1 | 30 | 3000 | 0/0/0/0/0 | +0.023 | 1.196 | -0.14 | 1.183 ± 0.065 | 0.965 | 1.106 |
| Moffat β=4 | 1 | 100 | 3000 | 0/0/0/0/0 | +0.040 | 3.213 | -0.73 | 1.205 ± 0.033 | 0.971 | 1.256 |
| Moffat β=4 | 1 | 500 | 3000 | 0/0/0/0/0 | -0.019 | 14.153 | -1.28 | 1.264 ± 0.018 | 0.986 | 1.673 |
| Moffat β=4 | 1.3 | 10 | 2998 | 0/1/0/1/0 | -0.006 | 1.149 | +5.41 | 1.473 ± 0.232 | 0.959 | 1.199 |
| Moffat β=4 | 1.3 | 30 | 3000 | 0/0/0/0/0 | -0.015 | 1.077 | -0.09 | 1.494 ± 0.067 | 0.950 | 1.175 |
| Moffat β=4 | 1.3 | 100 | 3000 | 0/0/0/0/0 | -0.002 | 1.104 | +0.06 | 1.534 ± 0.022 | 0.961 | 1.204 |
| Moffat β=4 | 1.3 | 500 | 3000 | 0/0/0/0/0 | +0.019 | 2.150 | -0.43 | 1.622 ± 0.004 | 0.982 | 1.010 |
| Moffat β=4 | 1.4 | 10 | 2994 | 0/0/0/6/0 | -0.001 | 1.113 | +0.45 | 1.578 ± 0.231 | 0.952 | 1.258 |
| Moffat β=4 | 1.4 | 30 | 3000 | 0/0/0/0/0 | +0.007 | 1.050 | +0.01 | 1.599 ± 0.070 | 0.947 | 1.162 |
| Moffat β=4 | 1.4 | 100 | 3000 | 0/0/0/0/0 | -0.013 | 1.039 | -0.05 | 1.646 ± 0.019 | 0.959 | 1.091 |
| Moffat β=4 | 1.4 | 500 | 3000 | 0/0/0/0/0 | -0.035 | 1.599 | -0.26 | 1.740 ± 0.004 | 0.981 | 1.012 |
| Moffat β=4 | 1.5 | 10 | 2998 | 0/1/0/1/0 | +0.002 | 1.088 | +0.26 | 1.689 ± 0.234 | 0.953 | 1.244 |
| Moffat β=4 | 1.5 | 30 | 3000 | 0/0/0/0/0 | -0.007 | 1.009 | -0.05 | 1.709 ± 0.072 | 0.945 | 1.203 |
| Moffat β=4 | 1.5 | 100 | 3000 | 0/0/0/0/0 | -0.001 | 1.006 | +0.00 | 1.757 ± 0.018 | 0.957 | 1.108 |
| Moffat β=4 | 1.5 | 500 | 3000 | 0/0/0/0/0 | +0.015 | 1.163 | -0.01 | 1.858 ± 0.004 | 0.980 | 1.056 |
| Moffat β=4 | 1.6 | 10 | 2996 | 0/0/0/4/0 | +0.003 | 1.089 | +0.10 | 1.800 ± 0.244 | 0.953 | 1.313 |
| Moffat β=4 | 1.6 | 30 | 3000 | 0/0/0/0/0 | -0.009 | 1.029 | -0.03 | 1.817 ± 0.075 | 0.942 | 1.196 |
| Moffat β=4 | 1.6 | 100 | 3000 | 0/0/0/0/0 | -0.000 | 1.000 | -0.12 | 1.868 ± 0.019 | 0.955 | 1.133 |
| Moffat β=4 | 1.6 | 500 | 3000 | 0/0/0/0/0 | +0.001 | 1.061 | -0.03 | 1.976 ± 0.004 | 0.979 | 1.079 |
| Moffat β=4 | 2.5 | 10 | 2999 | 0/0/0/1/0 | +0.006 | 1.064 | +0.12 | 2.780 ± 0.359 | 0.942 | 1.422 |
| Moffat β=4 | 2.5 | 30 | 3000 | 0/0/0/0/0 | -0.002 | 1.037 | -0.08 | 2.800 ± 0.110 | 0.932 | 1.239 |
| Moffat β=4 | 2.5 | 100 | 3000 | 0/0/0/0/0 | +0.014 | 1.014 | -0.03 | 2.861 ± 0.031 | 0.943 | 1.177 |
| Moffat β=4 | 2.5 | 500 | 3000 | 0/0/0/0/0 | -0.006 | 1.044 | +0.12 | 3.027 ± 0.005 | 0.970 | 1.051 |
| Moffat β=4 | 5 | 10 | 2984 | 0/12/0/7/1 | -0.032 | 1.060 | +0.10 | 5.525 ± 0.681 | 0.937 | 1.438 |
| Moffat β=4 | 5 | 30 | 3000 | 0/0/0/0/1 | +0.002 | 1.013 | +0.01 | 5.538 ± 0.216 | 0.925 | 1.358 |
| Moffat β=4 | 5 | 100 | 3000 | 0/0/0/0/0 | -0.030 | 1.031 | +0.01 | 5.614 ± 0.066 | 0.931 | 1.301 |
| Moffat β=4 | 5 | 500 | 3000 | 0/0/0/0/0 | -0.020 | 1.022 | +0.03 | 5.876 ± 0.012 | 0.955 | 1.109 |

What it says:
- **Under SNR 30** (SNR 10, every family and width): the variance is 1.06 to 1.11 from 2.5 to 5 px,
  1.06 to 1.29 from 1.3 to 1.6 px, 1.22 to 1.49 at 0.7 and 1 px, with heavy tails (kurtosis up to
  13): the nonlinearity of a fit at low SNR, where the inverse of the information understates the
  spread; and stars not converged (up to 11 % at 0.7 px).
- **Under 1.6 px, on the model's family**, the covariance stays true from SNR 30 (0.97 to 1.09,
  0.7 to 1.5 px): integrated over the pixel, the model has no phase bias of its own.
- **Under 1.6 px, on the Moffat profiles, it does not tell the truth** as the SNR grows: at 1.3 px
  and SNR 500, 2.0 (β = 2.5) and 2.15 (β = 4); at 1.0 px, 3.2 to 3.4 at SNR 100, 14 to 16 at 500;
  at 0.7 px, up to 340. The residual phase bias of a fixed model on an undersampled profile it does
  not suppose, which does not shrink with the SNR. At 1.4 and 1.5 px it is 1.01 to 1.05 at SNR 30 and
  100, 1.06 to 1.6 at 500.
- **The neighbour test**: 2 false alarms in these 288 000 stars (the Moffat β = 4 at 5 px, SNR 10
  and 30 — the same stars as #277's table, its seeds unchanged).

## The widths

The fitted FWHM, mean ± standard deviation over the measured stars (the table above), by family,
true FWHM and SNR. **Ring 2 uses it to judge the optical setting of a frame**: the fitted FWHM of a
frame's stars, against this table, tells whether the optics is inside the required domain — a
population, where one star cannot tell ([The flags](#the-flags)).

| Profile | true FWHM (px) | SNR 10 | SNR 30 | SNR 100 | SNR 500 |
|---|---|---|---|---|---|
| Gaussian | 0.7 | 0.664 ± 0.310 | 0.681 ± 0.143 | 0.699 ± 0.032 | 0.700 ± 0.002 |
| Gaussian | 1 | 0.924 ± 0.300 | 0.989 ± 0.093 | 1.000 ± 0.011 | 1.000 ± 0.002 |
| Gaussian | 1.3 | 1.265 ± 0.246 | 1.298 ± 0.054 | 1.300 ± 0.012 | 1.300 ± 0.002 |
| Gaussian | 1.4 | 1.379 ± 0.226 | 1.399 ± 0.054 | 1.400 ± 0.012 | 1.400 ± 0.002 |
| Gaussian | 1.5 | 1.486 ± 0.224 | 1.498 ± 0.056 | 1.500 ± 0.013 | 1.500 ± 0.002 |
| Gaussian | 1.6 | 1.597 ± 0.206 | 1.598 ± 0.058 | 1.600 ± 0.014 | 1.600 ± 0.002 |
| Gaussian | 2.5 | 2.496 ± 0.288 | 2.500 ± 0.086 | 2.500 ± 0.022 | 2.500 ± 0.003 |
| Gaussian | 5 | 4.958 ± 0.470 | 5.005 ± 0.169 | 5.000 ± 0.049 | 5.000 ± 0.008 |
| Moffat β=2.5 | 0.7 | 0.921 ± 0.313 | 0.999 ± 0.084 | 1.021 ± 0.054 | 1.094 ± 0.054 |
| Moffat β=2.5 | 1 | 1.274 ± 0.266 | 1.305 ± 0.077 | 1.359 ± 0.047 | 1.500 ± 0.013 |
| Moffat β=2.5 | 1.3 | 1.605 ± 0.255 | 1.635 ± 0.081 | 1.715 ± 0.025 | 1.899 ± 0.008 |
| Moffat β=2.5 | 1.4 | 1.719 ± 0.259 | 1.749 ± 0.085 | 1.833 ± 0.023 | 2.029 ± 0.006 |
| Moffat β=2.5 | 1.5 | 1.833 ± 0.275 | 1.862 ± 0.087 | 1.951 ± 0.023 | 2.156 ± 0.005 |
| Moffat β=2.5 | 1.6 | 1.952 ± 0.287 | 1.981 ± 0.088 | 2.070 ± 0.024 | 2.294 ± 0.005 |
| Moffat β=2.5 | 2.5 | 2.989 ± 0.422 | 3.021 ± 0.132 | 3.130 ± 0.038 | 3.445 ± 0.007 |
| Moffat β=2.5 | 5 | 5.915 ± 0.778 | 5.905 ± 0.254 | 6.046 ± 0.080 | 6.504 ± 0.016 |
| Moffat β=4 | 0.7 | 0.789 ± 0.313 | 0.870 ± 0.100 | 0.890 ± 0.037 | 0.914 ± 0.036 |
| Moffat β=4 | 1 | 1.133 ± 0.271 | 1.183 ± 0.065 | 1.205 ± 0.033 | 1.264 ± 0.018 |
| Moffat β=4 | 1.3 | 1.473 ± 0.232 | 1.494 ± 0.067 | 1.534 ± 0.022 | 1.622 ± 0.004 |
| Moffat β=4 | 1.4 | 1.578 ± 0.231 | 1.599 ± 0.070 | 1.646 ± 0.019 | 1.740 ± 0.004 |
| Moffat β=4 | 1.5 | 1.689 ± 0.234 | 1.709 ± 0.072 | 1.757 ± 0.018 | 1.858 ± 0.004 |
| Moffat β=4 | 1.6 | 1.800 ± 0.244 | 1.817 ± 0.075 | 1.868 ± 0.019 | 1.976 ± 0.004 |
| Moffat β=4 | 2.5 | 2.780 ± 0.359 | 2.800 ± 0.110 | 2.861 ± 0.031 | 3.027 ± 0.005 |
| Moffat β=4 | 5 | 5.525 ± 0.681 | 5.538 ± 0.216 | 5.614 ± 0.066 | 5.876 ± 0.012 |

On the model's family the fitted FWHM is the true one: within 0.2 % over the domain; under it, up
to 3 % short at SNR 30 (0.7 px). On the Moffat profiles it is wider, and grows with the SNR, the
fit leaning more on the core as the noise falls: over the domain, 1.18 to 1.43 times the true
FWHM (β = 2.5), 1.11 to 1.24 (β = 4). The
ranges of a Moffat outside the domain and of one inside overlap: 1.5 px of β = 2.5 is fitted 1.86 to
2.16 px wide, 1.6 px of β = 4 1.82 to 1.98 px.

## The phase bias

The error of a star as a function of where its centre falls within a pixel. Measured
(`tests/measure.rs`, `phase_table`) on a grid of **16 × 16 phases**, in x, at the flux of SNR 100
— **without noise** (the expected values rounded to the ADC's codes), then **with noise** (256
images a phase, the bias of a phase its mean error, its square estimated without the noise of the
mean: `mean² − variance/256`; the floor, σ/16, is the noise left in a phase's mean) — and without
noise at SNR 500. σ is the crate's statistical standard deviation at that SNR. **The reference**:
PHD2's barycentre with threshold (`Star::Find`, v2.6.14), written in the tests
(`common::threshold_barycentre`): the pixels at or above `background + 3σ`, weighted by their
excess, the background the frame's mean, σ the noise model's at that level — on the same images.
The gain is its RMS bias over the fit's.

| Profile | FWHM (px) | SNR | noise | bias RMS (px) | bias max (px) | σ (px) | RMS/σ | max/σ | floor/σ | threshold RMS (px) | threshold max (px) | gain RMS | total RMS, fit / threshold (px) | left out |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| Gaussian | 0.7 | 100 | none | 3.3e-4 | 1.1e-3 | 7.2e-3 | 0.045 | 0.149 | — | 3.8e-2 | 5.7e-2 | 115.2 | — | 0 |
| Gaussian | 0.7 | 100 | 256 a phase | 7.1e-4 | 4.5e-3 | 7.2e-3 | 0.099 | 0.627 | 0.062 | 3.8e-2 | 5.5e-2 | 53.4 | 7.2e-3 / 3.9e-2 | 1373 |
| Gaussian | 0.7 | 500 | none | 2.0e-5 | 4.9e-5 | 9.1e-4 | 0.022 | 0.054 | — | 3.9e-2 | 5.5e-2 | 2009.9 | — | 0 |
| Gaussian | 1 | 100 | none | 1.9e-4 | 4.3e-4 | 5.8e-3 | 0.032 | 0.073 | — | 8.6e-3 | 1.6e-2 | 45.7 | — | 0 |
| Gaussian | 1 | 100 | 256 a phase | < 3.7e-4 | 1.0e-3 | 5.8e-3 | < 0.062 | 0.176 | 0.062 | 8.1e-3 | 1.4e-2 | > 22.2 | 5.9e-3 / 1.1e-2 | 0 |
| Gaussian | 1 | 500 | none | 1.4e-5 | 3.4e-5 | 1.0e-3 | 0.013 | 0.033 | — | 6.4e-3 | 9.2e-3 | 469.3 | — | 0 |
| Gaussian | 1.5 | 100 | none | 2.9e-4 | 7.8e-4 | 8.0e-3 | 0.036 | 0.097 | — | 5.1e-3 | 1.5e-2 | 17.8 | — | 0 |
| Gaussian | 1.5 | 100 | 256 a phase | < 5.0e-4 | 1.5e-3 | 8.0e-3 | < 0.062 | 0.189 | 0.062 | 2.5e-3 | 5.8e-3 | > 4.9 | 8.0e-3 / 1.2e-2 | 0 |
| Gaussian | 1.5 | 500 | none | 2.3e-5 | 6.1e-5 | 1.4e-3 | 0.016 | 0.043 | — | 4.1e-4 | 8.5e-4 | 17.5 | — | 0 |
| Gaussian | 1.6 | 100 | none | 2.9e-4 | 7.7e-4 | 8.5e-3 | 0.034 | 0.091 | — | 6.0e-3 | 1.4e-2 | 20.3 | — | 0 |
| Gaussian | 1.6 | 100 | 256 a phase | < 5.3e-4 | 2.1e-3 | 8.5e-3 | < 0.062 | 0.246 | 0.062 | 3.8e-3 | 9.2e-3 | > 7.2 | 8.5e-3 / 1.3e-2 | 0 |
| Gaussian | 1.6 | 500 | none | 2.6e-5 | 6.0e-5 | 1.5e-3 | 0.017 | 0.039 | — | 3.6e-4 | 8.6e-4 | 13.5 | — | 0 |
| Gaussian | 2.5 | 100 | none | 6.3e-4 | 1.7e-3 | 1.3e-2 | 0.049 | 0.134 | — | 7.6e-3 | 1.6e-2 | 11.9 | — | 0 |
| Gaussian | 2.5 | 100 | 256 a phase | < 8.1e-4 | 2.4e-3 | 1.3e-2 | < 0.062 | 0.180 | 0.062 | 2.1e-3 | 6.2e-3 | > 2.6 | 1.3e-2 / 2.0e-2 | 0 |
| Gaussian | 2.5 | 500 | none | 4.8e-5 | 1.1e-4 | 2.3e-3 | 0.021 | 0.046 | — | 5.7e-4 | 1.3e-3 | 11.8 | — | 0 |
| Gaussian | 5 | 100 | none | 1.3e-3 | 3.1e-3 | 2.5e-2 | 0.052 | 0.125 | — | 1.5e-2 | 3.2e-2 | 11.6 | — | 0 |
| Gaussian | 5 | 100 | 256 a phase | < 1.5e-3 | 5.7e-3 | 2.5e-2 | < 0.062 | 0.233 | 0.062 | unresolved | 8.1e-3 | — | 2.5e-2 / 3.7e-2 | 0 |
| Gaussian | 5 | 500 | none | 1.3e-4 | 4.0e-4 | 4.6e-3 | 0.029 | 0.088 | — | 1.3e-3 | 2.7e-3 | 10.0 | — | 0 |
| Moffat β=2.5 | 0.7 | 100 | none | 2.6e-2 | 4.3e-2 | 6.2e-3 | 4.234 | 6.980 | — | 2.2e-2 | 3.9e-2 | 0.9 | — | 0 |
| Moffat β=2.5 | 0.7 | 100 | 256 a phase | 2.6e-2 | 4.4e-2 | 6.2e-3 | 4.227 | 7.165 | 0.062 | 2.3e-2 | 3.5e-2 | 0.9 | 2.7e-2 / 2.7e-2 | 0 |
| Moffat β=2.5 | 0.7 | 500 | none | 2.1e-2 | 3.0e-2 | 1.1e-3 | 18.343 | 26.272 | — | 2.3e-2 | 3.3e-2 | 1.1 | — | 0 |
| Moffat β=2.5 | 1 | 100 | none | 1.2e-2 | 1.8e-2 | 7.7e-3 | 1.522 | 2.263 | — | 5.9e-3 | 1.6e-2 | 0.5 | — | 0 |
| Moffat β=2.5 | 1 | 100 | 256 a phase | 1.2e-2 | 1.8e-2 | 7.7e-3 | 1.537 | 2.344 | 0.062 | 4.8e-3 | 9.3e-3 | 0.4 | 1.4e-2 / 1.7e-2 | 0 |
| Moffat β=2.5 | 1 | 500 | none | 5.8e-3 | 8.3e-3 | 1.5e-3 | 3.962 | 5.652 | — | 5.1e-3 | 7.5e-3 | 0.9 | — | 0 |
| Moffat β=2.5 | 1.5 | 100 | none | 5.7e-4 | 1.5e-3 | 1.1e-2 | 0.053 | 0.141 | — | 7.3e-3 | 1.9e-2 | 12.8 | — | 0 |
| Moffat β=2.5 | 1.5 | 100 | 256 a phase | < 6.8e-4 | 2.5e-3 | 1.1e-2 | < 0.062 | 0.229 | 0.062 | 1.5e-3 | 5.6e-3 | > 2.1 | 1.1e-2 / 2.4e-2 | 0 |
| Moffat β=2.5 | 1.5 | 500 | none | 2.6e-4 | 4.0e-4 | 2.1e-3 | 0.128 | 0.196 | — | 8.4e-4 | 2.1e-3 | 3.2 | — | 0 |
| Moffat β=2.5 | 1.6 | 100 | none | 6.2e-4 | 1.5e-3 | 1.1e-2 | 0.054 | 0.131 | — | 9.4e-3 | 2.0e-2 | 15.2 | — | 0 |
| Moffat β=2.5 | 1.6 | 100 | 256 a phase | < 7.2e-4 | 2.6e-3 | 1.1e-2 | < 0.062 | 0.228 | 0.062 | 7.4e-4 | 5.7e-3 | > 1.0 | 1.2e-2 / 2.6e-2 | 0 |
| Moffat β=2.5 | 1.6 | 500 | none | 2.2e-4 | 4.1e-4 | 2.2e-3 | 0.100 | 0.190 | — | 1.4e-3 | 2.8e-3 | 6.4 | — | 0 |
| Moffat β=2.5 | 2.5 | 100 | none | 8.5e-4 | 1.7e-3 | 1.7e-2 | 0.050 | 0.101 | — | 1.1e-2 | 2.6e-2 | 13.0 | — | 0 |
| Moffat β=2.5 | 2.5 | 100 | 256 a phase | < 1.1e-3 | 3.1e-3 | 1.7e-2 | < 0.062 | 0.180 | 0.062 | 1.5e-3 | 8.8e-3 | > 1.4 | 1.7e-2 / 3.8e-2 | 0 |
| Moffat β=2.5 | 2.5 | 500 | none | 8.9e-5 | 2.4e-4 | 3.3e-3 | 0.027 | 0.072 | — | 2.2e-3 | 6.7e-3 | 24.3 | — | 0 |
| Moffat β=2.5 | 5 | 100 | none | 1.9e-3 | 4.4e-3 | 3.0e-2 | 0.061 | 0.145 | — | 1.4e-2 | 3.4e-2 | 7.5 | — | 0 |
| Moffat β=2.5 | 5 | 100 | 256 a phase | < 1.9e-3 | 7.4e-3 | 3.0e-2 | < 0.062 | 0.244 | 0.062 | 1.8e-3 | 1.6e-2 | > 1.0 | 3.0e-2 / 6.1e-2 | 0 |
| Moffat β=2.5 | 5 | 500 | none | 2.5e-4 | 5.2e-4 | 6.5e-3 | 0.039 | 0.081 | — | 1.8e-3 | 5.9e-3 | 7.0 | — | 0 |
| Moffat β=4 | 0.7 | 100 | none | 1.8e-2 | 3.1e-2 | 5.7e-3 | 3.206 | 5.465 | — | 3.2e-2 | 4.9e-2 | 1.7 | — | 0 |
| Moffat β=4 | 0.7 | 100 | 256 a phase | 1.8e-2 | 3.1e-2 | 5.7e-3 | 3.215 | 5.563 | 0.062 | 3.1e-2 | 4.6e-2 | 1.7 | 1.9e-2 / 3.3e-2 | 0 |
| Moffat β=4 | 0.7 | 500 | none | 1.8e-2 | 2.8e-2 | 9.9e-4 | 18.547 | 28.477 | — | 2.8e-2 | 4.0e-2 | 1.5 | — | 0 |
| Moffat β=4 | 1 | 100 | none | 1.0e-2 | 1.5e-2 | 6.8e-3 | 1.501 | 2.256 | — | 5.8e-3 | 1.5e-2 | 0.6 | — | 0 |
| Moffat β=4 | 1 | 100 | 256 a phase | 1.0e-2 | 1.6e-2 | 6.8e-3 | 1.501 | 2.356 | 0.062 | 5.5e-3 | 1.1e-2 | 0.5 | 1.2e-2 / 1.4e-2 | 0 |
| Moffat β=4 | 1 | 500 | none | 4.6e-3 | 6.7e-3 | 1.3e-3 | 3.641 | 5.367 | — | 5.9e-3 | 8.7e-3 | 1.3 | — | 0 |
| Moffat β=4 | 1.5 | 100 | none | 4.3e-4 | 1.2e-3 | 9.5e-3 | 0.045 | 0.121 | — | 8.9e-3 | 2.6e-2 | 20.7 | — | 0 |
| Moffat β=4 | 1.5 | 100 | 256 a phase | < 6.0e-4 | 1.8e-3 | 9.5e-3 | < 0.062 | 0.193 | 0.062 | 3.3e-3 | 9.1e-3 | > 5.6 | 9.6e-3 / 1.8e-2 | 0 |
| Moffat β=4 | 1.5 | 500 | none | 7.1e-4 | 1.0e-3 | 1.7e-3 | 0.405 | 0.593 | — | 5.7e-4 | 1.6e-3 | 0.8 | — | 0 |
| Moffat β=4 | 1.6 | 100 | none | 5.1e-4 | 1.4e-3 | 1.0e-2 | 0.050 | 0.136 | — | 8.1e-3 | 1.7e-2 | 15.9 | — | 0 |
| Moffat β=4 | 1.6 | 100 | 256 a phase | < 6.3e-4 | 2.0e-3 | 1.0e-2 | < 0.062 | 0.197 | 0.062 | 4.0e-3 | 9.7e-3 | > 6.3 | 1.0e-2 / 2.1e-2 | 0 |
| Moffat β=4 | 1.6 | 500 | none | 2.1e-4 | 3.6e-4 | 1.9e-3 | 0.114 | 0.195 | — | 6.9e-4 | 1.6e-3 | 3.3 | — | 0 |
| Moffat β=4 | 2.5 | 100 | none | 7.8e-4 | 1.7e-3 | 1.5e-2 | 0.051 | 0.109 | — | 1.1e-2 | 2.7e-2 | 14.7 | — | 0 |
| Moffat β=4 | 2.5 | 100 | 256 a phase | < 9.6e-4 | 2.9e-3 | 1.5e-2 | < 0.062 | 0.191 | 0.062 | 1.9e-3 | 6.6e-3 | > 1.9 | 1.6e-2 / 3.1e-2 | 0 |
| Moffat β=4 | 2.5 | 500 | none | 7.2e-5 | 1.8e-4 | 2.8e-3 | 0.026 | 0.065 | — | 1.0e-3 | 3.0e-3 | 14.5 | — | 0 |
| Moffat β=4 | 5 | 100 | none | 1.7e-3 | 3.8e-3 | 2.8e-2 | 0.059 | 0.137 | — | 1.5e-2 | 3.6e-2 | 8.9 | — | 0 |
| Moffat β=4 | 5 | 100 | 256 a phase | < 1.8e-3 | 4.8e-3 | 2.8e-2 | < 0.062 | 0.171 | 0.062 | unresolved | 1.0e-2 | — | 2.8e-2 / 5.3e-2 | 0 |
| Moffat β=4 | 5 | 500 | none | 1.9e-4 | 4.3e-4 | 5.6e-3 | 0.033 | 0.076 | — | 1.7e-3 | 3.5e-3 | 9.0 | — | 0 |

What it says:
- **At 1.6 px, the bottom of the required domain, the residual bias is small before the
  statistical uncertainty at SNR 100**, on the three families: without noise, RMS 0.034 to
  0.054 σ, the worst phase 0.09 to 0.14 σ; with noise, below the floor of 256 images a phase
  (0.062 σ). The suite holds it (`tests/phase_bias.rs`): RMS under 0.2 σ, the worst under 0.3 σ —
  an RMS bias b adds `b²/σ²` to the calibration's variance, so 0.2 σ adds 0.04, under half of
  δ = 0.10. At SNR 500 it is 0.10 (β = 2.5) and 0.11 σ (β = 4) RMS: 0.01 of variance, part of the
  1.05 and 1.06 the calibration finds there.
- **On the model's family, the noiseless bias is the ADC's rounding** (10⁻⁴ to 10⁻³ px at SNR
  100, ten times less at 500): with noise, which dithers the rounding, it is below the floor at
  every sampling from 1.0 px.
- **On the Moffat profiles, the bias does not shrink with the SNR**: a fixed model fitted on an
  undersampled profile it does not suppose leaves 2 to 7·10⁻⁴ px at 1.5 and 1.6 px, 5 to
  12·10⁻³ px at 1.0 px, 2·10⁻² px at 0.7 px, with noise or without (#255 found it depends neither
  on the window nor on the start, and that a core and halo model does not reduce it). Against a σ
  that does shrink, it is 0.13 (β = 2.5) and 0.41 σ (β = 4) at 1.5 px and SNR 500, 0.10 and
  0.11 σ at 1.6 px, and dominates under 1.5 px — [Outside the domain](#outside-the-domain-measured).
- **The gain over the barycentre with threshold**, without noise: at 1.6 px and SNR 100, 20
  (Gaussian), 15 (β = 2.5), 16 (β = 4); at 1.5 px, 18, 13 and 21; 7 to 24 from 2.5 to 5 px. It
  falls where the threshold sits so low in the wings that the barycentre is almost without one
  (SNR 500: at 1.6 px 14, 6.4 and 3.3; at 1.5 px 17, 3.2 and 0.8), and under 1.5 px on the Moffat
  profiles, where both are dominated by the profile (0.4 to 1.7). **With noise**, the threshold's
  bias turns into noise as well (annex B § 1.3: the noise moves the threshold from one image to
  the next), so its bias alone understates its cost: the **total** RMS error over the same images
  is the comparison that remains — at 1.6 px and SNR 100, 8.5·10⁻³ against 1.3·10⁻² px
  (Gaussian), 1.2·10⁻² against 2.6·10⁻² (β = 2.5), 1.0·10⁻² against 2.1·10⁻² (β = 4): the fit's
  error is 1.5 to 2.2 times smaller, as at 1.5 px and from 2.5 to 5 px.

## The limits

- **The domain is not checked here.** A star of an optic set outside it — under 1.6 px, of a
  profile with heavier wings than the model's, at a high SNR — is returned with a covariance up to
  several times too small (a variance of 2 at 1.3 px and SNR 500, 16 at 1.0 px:
  [Outside the domain](#outside-the-domain-measured)), and no flag says so: one star's fitted
  FWHM cannot tell ([The flags](#the-flags)). Ring 2 checks the setting on a frame's widths.
- **Within the domain, the covariance is proved within the margin δ, not exactly**: the variance
  of the Moffat profiles at SNR 500 is 1.02 to 1.07 — a σ short by up to 3.5 %, the residual
  phase bias. What that costs the registration: [What δ = 0.10 means](#what-δ--010-means-for-the-registration).
  No correction of the covariance is applied for it, and none is asked for (the architect's
  decision 5: « on supprime plutôt qu'on corrige »).
- **At SNR 10 to 30**, the variance is up to 1.11 from 2.5 px, 1.29 from 1.3 to 1.6 px, 1.49
  under, with heavy tails: the low-SNR nonlinearity. Measured, not required.
- **The flux** of a profile the model does not suppose is the fitted Gaussian's (84–98 % of the
  true one), its variance up to 1.8 times the announced one: proved on the model's family only.
- **A flat sky**: no gradient is modelled; a strong one rejects the frame, and is flagged.
- **One sensitivity across the pixel**: the variation inside a pixel (microlenses) is not modelled
  (annex B § 1.3, [E]).
- **A round model**: an elongated star is fitted by a round Gaussian; its position stays unbiased
  by symmetry, its covariance is not proved there.
- **The bit-for-bit reproduction** holds on one platform: `exp` (in the pixel integrals, through
  the hand-written `erf`) and `atan2` (the neighbour's sectors) come from the C library and may
  differ in their last bit across platforms; the arithmetic and `sqrt` are IEEE 754 exact.

## The expected FWHM

The brief's optional input, the fit's first σ (else 1 px, a FWHM of 2.35 px). The fit converges to
the same star from it, without it or from a wrong one (a factor of 3 either way): the positions
within 10⁻³ σ (`tests/hint.rs`; measured, within 2·10⁻⁴ σ). Measured on 3000 stars at SNR 10, it
changes almost nothing to the convergence either:

| Profile | FWHM (px) | SNR | not converged, without | with the right FWHM | largest difference (σ) |
|---|---|---|---|---|---|
| Gaussian | 0.7 | 10 | 329 | 347 | 1.7e-3 |
| Gaussian | 5 | 10 | 3 | 2 | 8.2e-6 |
| Moffat β=2.5 | 5 | 10 | 9 | 8 | 1.5e-5 |
| Gaussian | 1.5 | 10 | 4 | 3 | 2.3e-5 |

It is kept because the brief names it; nothing measured here shows it earns its place.

## Bounded, and its time

`Centroider::new` allocates the working memory of its largest window — the frame's values, the
pixel integrals, the weights (8 bytes a pixel), the rings of the neighbour test: 6.4 kB for
15 × 15. `measure` takes `&mut self` and allocates nothing: it only indexes that memory, and its
errors carry no string. Its loops are bounded: 9 clippings, 50 steps of 40 trials, the window's
pixels and rings.

The time per star on the host (release, `tests/measure.rs`, `timing`; the images rendered before,
2000 stars × 10, a Gaussian centred within half a pixel):

| Window | FWHM (px) | SNR | time per star |
|---|---|---|---|
| 9 × 9 | 1.5 | 100 | 16 µs |
| 9 × 9 | 1.5 | 10 | 25 µs |
| 15 × 15 | 3 | 100 | 30 µs |
| 15 × 15 | 3 | 10 | 46 µs |

Measured again at #313 on another host, shared with other work: 19 to 56 µs, and 25 to 80 µs on a
second run — the same order; the table is #277's, on a quiet host. #255 measured about 60 µs in
9 × 9 and 110 µs in 15 × 15, unoptimized; this fit, separable, does 2 to 4 times better. Not measured on the Pi Zero 2 W. On this host already, the 300 windows of
15 × 15 that annex B § 2.2 budgets at 3 to 7 ms on the Pi take 9 ms on one core at SNR 100: that
budget, set for a simpler estimator, is to be measured again there.

## What is proved, and by which test

The physics of the tests is written apart from the crate (`tests/common/mod.rs`): the Gaussian and
the Moffat profiles integrated over the pixel by composite Gauss-Legendre, the Poisson electrons
(Knuth, Hörmann's PTRS), the read noise, the ADC's rounding and clipping; the reference barycentre
with threshold; every seed fixed. Each tolerance is derived in its test.

| Test | Proves |
|---|---|
| `calibration.rs` | over the required domain — 1.6 to 5 px, SNR 30 to 500, the Gaussian and the Moffat β = 2.5 and 4, 27 cells of 10 000 stars — the variance of the whitened position errors of every star drawn within `[1 − (δ + s), 1 + (δ + s)]`, δ = 0.10 and s = k·√(2/N) fixed by the calculation (k = 4.748 for a suite false alarm of 10⁻³, s = 0.0475); no flag but `neighbour` on any star; the false neighbours under their computed binomial bound; the flux of the model's family to the same rule; the calculation itself (Q against A&S, s ≤ 0.05, the χ² tails) |
| `phase_bias.rs` | at 1.6 px and SNR 100, on 16 × 16 phases without noise, the bias under 0.2 σ RMS and 0.3 σ at its worst, on the three families; 5 times better than the barycentre with threshold at least |
| `flags.rs` | a clean star has no flag; one test a hard case — saturated (and at the sensor's level), at the edge (near the border, too wide), too faint (and the minimal SNR configurable), not converged, beside a neighbour (four placements), a frame not of the sky — each flag raised and the star not valid; a bright neighbour on the frame does not move the background |
| `invalid.rs` | every `Error` on its input, both sides of each boundary; extreme pixels (all zero, all at the top, a checkerboard) never panic and give no valid star |
| `determinism.rs` | two runs identical bit for bit, the working memory reused after other windows or fresh; a window cut by stride and origin from a larger frame gives its compact copy's star, moved by the origin exactly |
| `hint.rs` | the expected FWHM, right or wrong by a factor of 3, gives the same star within 10⁻³ σ |
| `truth.rs` | the tests' physics: the pixel integration converged (10⁻⁹ of the flux), the profiles of unit flux and of their FWHM, the Poisson generator's mean and variance |
| `measure.rs` | (ignored, by hand) the README's tables: outside the domain and the widths, the phase bias, the time, the expected FWHM |
| `src/` unit tests | `erf` against mpmath at 50 digits (`reference/erf_reference.txt`, written by `reference/erf_reference.py`, its command inside), odd and monotonic across its switches; the pixel integrals' derivatives against finite differences; the 4 × 4 Cholesky and inverse |

## Measuring again

From `4_Firmware/`, a few minutes:

```
cargo test --locked --release -p cyclops-centroid --test measure -- --ignored --nocapture --test-threads 1
```

It prints the tables of this README as they are: outside the domain and the widths, the phase
bias, the time, the expected FWHM. The calibration's table is the suite's own output, a few seconds
(its cells run in parallel):

```
cargo test --locked -p cyclops-centroid --test calibration -- --nocapture
```

## PHD2

The background in a ring sigma-clipped, Simonetti's SNR and the saturation at the known level are
PHD2's ideas (`src/star.cpp`, v2.6.14), re-implemented here, not translated; the barycentre with
threshold of the tests is its algorithm. Its notice, kept as the brief asks:

```
 *  PHD Guiding
 *
 *  Created by Craig Stark.
 *  Refactored by Bret McKee
 *  Copyright (c) 2006-2010 Craig Stark.
 *  Copyright (c) 2012 Bret McKee
 *  All rights reserved.
 *
 *  This source code is distributed under the following "BSD" license
 *  Redistribution and use in source and binary forms, with or without
 *  modification, are permitted provided that the following conditions are met:
 *    Redistributions of source code must retain the above copyright notice,
 *     this list of conditions and the following disclaimer.
 *    Redistributions in binary form must reproduce the above copyright notice,
 *     this list of conditions and the following disclaimer in the
 *     documentation and/or other materials provided with the distribution.
 *    Neither the name of Bret McKee, Dad Dog Development,
 *     Craig Stark, Stark Labs nor the names of its
 *     contributors may be used to endorse or promote products derived from
 *     this software without specific prior written permission.
 *
 *  THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS"
 *  AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE
 *  IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE
 *  ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT HOLDER OR CONTRIBUTORS BE
 *  LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR
 *  CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF
 *  SUBSTITUTE GOODS OR SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS
 *  INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN
 *  CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE)
 *  ARISING IN ANY WAY OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE
 *  POSSIBILITY OF SUCH DAMAGE.
```
