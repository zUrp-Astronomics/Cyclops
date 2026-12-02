# cyclops-distortion — the distortion of an optic on its sensor

**Date** : 2026-10-19
**Dernière révision** : 2026-10-19 (#263, the first version)
**Statut** : actif — a brick of the core (ring 0), at the sensor's edge; no process calls it yet
**Référencé par** : `CLAUDE.md` (§ Harness), `4_Firmware/Cargo.toml`

tetra3 0.14 models a pinhole: without a distortion model the edges of the finder's field are wrong
by a few seconds of arc (the workshop's `syntheses/2026-10-18-modele-boucle-fermee.md` § 2, « La
distorsion, pour l'absolu »). The spec (§ La mesure): « la distorsion de chaque optique s'étalonne
une fois, et s'applique avant les résolveurs ». This crate **fits** the distortion of an optic on
its sensor from star pairs seen from several pointings, and **applies** it to a pixel. Its matter:
the synthesis § 2; the spec, § La mesure; annex E § 2.3 (the distortion varies with the
temperature, it is in the slow bias b); study E14 § 4.2 (a SIP of order 3 on a dozen stars missed
fields, over-fitting the probable cause); tetra3's `src/distortion/`.

- [What it does, and does not](#what-it-does-and-does-not)
- [The frame](#the-frame)
- [Inputs and outputs](#inputs-and-outputs)
- [The model, and why](#the-model-and-why)
- [The degeneracy, lifted](#the-degeneracy-lifted)
- [The fit](#the-fit)
- [The false matches](#the-false-matches)
- [The order](#the-order)
- [The domain](#the-domain)
- [The round trip](#the-round-trip)
- [The limits](#the-limits)
- [Bounded](#bounded)
- [What is proved, and by which test](#what-is-proved-and-by-which-test)

## What it does, and does not

- `calibrate(optical_centre, focal, pointings)`: from star pairs grouped by pointing, each group
  with an initial attitude (a solution's centre and roll), and an initial focal length, the
  `Calibration`: the `Distortion`, the re-estimated attitude of each pointing, the common focal
  length, which pairs were kept, the χ² and its degrees of freedom, the conditioning;
- `Distortion::ideal(observed, covariance)`: the **direct** application, before the solvers;
- `Distortion::observed(ideal, covariance)`: the **inverse**;
- `Calibration::project(pointing, direction)`: where the fit predicts a star, with the covariance
  of that prediction — to check stars that were not fitted;
- `Distortion::brown_conrady()`: the same model in tetra3's `RadialDistortion` form;
- `initial_rotation(centre, roll)`: the convention of an initial attitude.

It is pure and deterministic: no clock, no I/O, no thread, no global state, no randomness — the
same inputs give the same bits, on one platform ([The limits](#the-limits)). It is total: every input gives a result or a typed error, never a
panic.

It does **not**:
- match stars, nor solve: the pairs come from a solution (ring 2), the solvers are processes of
  their own;
- choose the pointings, nor decide when to calibrate again (the distortion moves with the
  temperature: annex E § 2.3);
- correct the catalogue's directions: they are **apparent** (aberration, refraction: the
  caller's), or the differential refraction of a low field would be fitted as distortion;
- store a calibration: there is no constructor from stored parameters yet (ring 1's, when a
  calibration is recorded);
- judge a calibration: its χ², its conditioning and its domain are returned; the thresholds are
  ring 2's.

## The frame

The model lives in the **sensor's frame**, in pixels, independent of the pointing: it is a
property of an optic on a sensor, not of the sky. The **direct application** takes an observed
position (px) with its 2×2 covariance (px²) and returns the **ideal** position — where a pinhole
of the same principal point and focal length, without distortion, would have imaged the star —
with its covariance and a flag of extrapolation. It takes no solution: it is what runs before
the solvers. The **inverse** goes the other way.

The pixel frame is the caller's (x along the rows, y down the columns, say), the same for every
input and output; the camera frame of the attitudes has x along the sensor's x, y along its y, z
along the line of sight.

## Inputs and outputs

| `calibrate` | Unit | Domain |
|---|---|---|
| `optical_centre: Point` | px | finite: the sensor's centre, unless the caller knows better ([The degeneracy](#the-degeneracy-lifted)) |
| `focal: f64` | px | finite, > 0: the initial focal length (pixels per radian at the centre), common to every pointing |
| `pointings: &[Pointing]` | | at least one |
| `Pointing { centre, roll, pairs }` | unit vector, rad | the initial attitude: the direction imaged at the optical centre, the roll from the image's up (−y) to the north, counterclockwise on the displayed image; at least two pairs |
| `Pair { observed, covariance, catalogue }` | px, px², unit vector | the covariance finite, **exactly** symmetric, positive definite (its second Cholesky pivot above the rounding of its computation, `4ε·c₁₁`); the direction apparent, `|‖v‖ − 1| ≤ 10⁻⁹`, in front of the initial attitude |

| `Calibration` | Unit | |
|---|---|---|
| `distortion()` | | the `Distortion` |
| `attitudes()` | rotation (catalogue → camera), rad² | each pointing's, with the covariance of a small rotation δ (camera frame), truth = `exp([δ]×)·rotation` |
| `focal()`, `focal_variance()` | px, px² | the common focal length |
| `inliers()` | | per pointing, per pair: kept or rejected |
| `chi_square()`, `degrees_of_freedom()` | — | `Σ rᵀC⁻¹r` of the kept pairs; `2·kept − parameters` |
| `conditioning()` | — | the condition number of the normal equations scaled to a unit diagonal |
| `project(pointing, direction)` | px, px² | → `Mapped`: the predicted observed position, the covariance from the parameters alone (attitude, focal length, model, correlated), the flag |

| `Distortion` | Unit | |
|---|---|---|
| `ideal(observed, covariance)` | px, px² | → `Mapped { position, covariance, extrapolated }`: `J⁻¹CJ⁻ᵀ + GΣGᵀ`, `G` the derivatives in the model's parameters |
| `observed(ideal, covariance)` | px, px² | → `Mapped`: `JCJᵀ + GΣGᵀ`; the flag on the observed position it returns |
| `order()` | | `Order { radial: 0..=3, tangential, centre }` |
| `centre()`, `centre_covariance()` | px, px² | the optical centre: given, or fitted when the order frees it |
| `radius()` | px | ρ, the normalization: the farthest observed star from the given centre |
| `coefficients()`, `coefficient_covariance()` | px, px² | `[a1, a2, a3, b1, b2]`, 0 where not fitted |
| `domain()` | px | the convex hull of the kept stars, counterclockwise |
| `brown_conrady()` | px⁻², px⁻⁴, px⁻⁶, px⁻¹ | `k1, k2, k3, p1, p2` about `centre` |

The errors. `calibrate`: `NotFinite(Input)`, `FocalNotPositive`, `CovarianceNotSymmetric`,
`CovarianceNotPositiveDefinite`, `NotUnit { input, norm }`, `NoPointing`, `PointingTooFewPairs`
(fewer than two: an attitude has three parameters), `TooFewPairs` (fewer pairs than the parameters
of the smallest model, `3·pointings + 1`), `BehindCamera`, `PointingTooFewInliers` and
`TooFewInliers` (the same, after the rejection), `Singular` (no candidate's normal equations
invertible in f64). The applications: `NotFinite`, `CovarianceNotFinite`,
`CovarianceNotSymmetric`, `CovarianceNotPositiveDefinite`, `NotInvertible` (the model folds
there, far outside its domain); `project`: `UnknownPointing`, `NotUnit`, `BehindCamera`.

## The model, and why

With `s` the ideal position relative to the optical centre c, `t = s/ρ`, `r² = |t|²`:

```
observed = c + D(s)
D(s) = s + [ t_x·g + 2·b1·t_x·t_y + b2·(r² + 2·t_x²) ,
             t_y·g + b1·(r² + 2·t_y²) + 2·b2·t_x·t_y ]      g = a1·r² + a2·r⁴ + a3·r⁶
s    = f·(q_x, q_y)/q_z,  q = R·v                            (the pinhole of the pointing)
```

**Brown-Conrady** (Conrady 1919, Brown 1966), radial `a1..a3` and tangential (decentring)
`b1, b2`:
- it is what a lens does: a radial distortion symmetric about its axis, and the decentring of its
  elements; five parameters, where a SIP of order 3 has fourteen — the over-fitting E14 § 4.2 saw
  on a dozen stars is the reason to start from the physics, not from a general polynomial;
- it is **tetra3's `RadialDistortion`**, the same form exactly: `k_j = a_j/ρ^(2j+1)`,
  `p_j = b_j/ρ²` (`brown_conrady()`, checked against tetra3's own `distort`/`undistort`). `solve`
  could consume it later (`SolveConfig::distortion`), in tetra3's frame, about the image's centre:
  ring 2 subtracts it;
- the coefficients are in **pixels at ρ**: `a1 + a2 + a3` is the radial displacement at the
  farthest star. The normalization makes the basis `t·r²ʲ` the same on any field: a 300 px disk
  is no worse conditioned than the full sensor.

The model is written from the ideal to the observed (as tetra3's): the fit compares predictions
in the **observed** space, where the covariances of the pairs are; the direct application inverts
it by Newton's method ([The round trip](#the-round-trip)).

## The degeneracy, lifted

The parametrization has no degenerate direction: no parameter, nor combination, does what another
already does.

- **The model has no constant and no linear term**: its terms start at the order 2 (tangential)
  and 3 (radial). The translation and the rotation of an image are the **attitude's** (its two
  tilts and its roll, one attitude per pointing), the scale is the **focal length's** (one for
  every pointing). Nothing else carries them.
- **One centre, for the distortion and the projection.** Moving the distortion's centre alone by
  δ is, to first order, the tangential terms: `(s−δ)(1 + k1|s−δ|²) = s(1 + k1|s|²) − k1(δ|s|² +
  2(s·δ)s) + O(δ²)`, which is `p2(r² + 2x²) + 2p1xy` with `p2 = −k1δ_x`, `p1 = −k1δ_y`. Two
  centres beside `b1, b2` would be degenerate; one centre, the principal point and the
  distortion's together (a lens decentred on its board moves both), is not.
- **The centre against the attitudes.** Moving that one centre translates every image, `∂/∂c = I`;
  tilting a pointing by ε translates its image **and** distorts it by perspective, `f·ε·(1 + u_x²,
  u_x·u_y)` in the normalized coordinates u. The perspective terms, of relative size `(r/f)²`
  (4 % at the corner of the 16 mm finder, 0.4 % on a 300 px disk), tell them apart.
- **The rule for the centre**: it stays where the caller puts it (the sensor's centre) **unless the
  criterion of the order frees it**: the centre is a candidate of two parameters, like the others,
  admitted with ten stars per parameter and kept when its BIC is the least. On the tests' skies
  (five pointings of 150 stars, σ ≈ 0.09 px) it is identified to 0.2–0.6 px — an optical centre
  5 px off was found on the one sky it was measured on, 23 px off is the test's —, and on a field
  without decentring it stays where it was given.
- **What is not modelled**: a pixel aspect ratio or a skew (a linear map beyond the similarity):
  the IMX296's pixels are square.

`conditioning()` measures it: 1.5 for the order 0, 25 for one radial coefficient, 4·10² for two,
1.4·10⁴ for all five; 10⁵ to 10⁶ with the centre, 5·10⁶ with it on a 300 px disk. A degenerate
direction would make it infinite; a candidate is refused only when it is not invertible in f64
(`conditioning·ε ≥ 1`).

## The fit

The parameters: a small rotation `δ_g` per pointing (3 each, rad, camera frame:
`R_g ← exp([δ_g]×)·R_g`), the common focal length f (px), the active coefficients (px) and, when
freed, the centre (px). The attitude of each pointing is a **nuisance re-estimated** with the
model: a solution's scale is biased by the distortion (tetra3 says it, `calibrate.rs`), its
centre and roll are only starting values. The focal length is **common**: one optic during a
session; per-pointing scales would let each pointing absorb the radial terms' mean.

Each pair contributes its residual `o − (c + D(f·π(R_g·v)))`, whitened by the Cholesky factor of its
covariance: the fit is **weighted by the covariances**, anisotropic and correlated as given. The
normal equations are accumulated pair by pair (no Jacobian stored) and solved by
Levenberg-Marquardt (Marquardt's diagonal scaling), until a step gains less than 10⁻¹⁰ of the
cost. The parameters' covariance is the inverse of the normal matrix at the solution: the
covariances given are trusted, and `chi_square()` says whether they hold.

## The false matches

1. **Reweighting** under a Cauchy loss (constant 2.3849, 95 % efficiency; Holland & Welsch 1977),
   its scale the robust scale of the residuals: the median Mahalanobis distance over the median
   of a unit Rayleigh, `√(2·ln 2)`, never below 1 (the covariances as given). From the initial
   values, where every residual is large, the scale is large and the loss nearly quadratic; it
   tightens as the fit converges.
2. **The gate**: a pair is kept when `d² ≤ −2·ln(10⁻⁴)·scale² = 18.42·scale²` — the χ²(2)
   quantile 1 − 10⁻⁴: a good pair is lost once in 10⁴. Refitted on the kept pairs until they are
   stable.

The model this is done with is the richest of a nested chain admissible for the number of pairs
(ten per parameter): none; `r³`; `r³ r⁵`; `r³` and the tangential terms; `r³ r⁵` and them; all
five; all five and the centre (0, 1, 2, 3, 4, 5, 7 parameters). Every candidate of the criterion is then fitted on **the same kept
pairs**, so that their χ² compare.

Why the gate is in units of the robust scale and not of the covariances alone: a model too poor
for its stars (the order the stars admit is low, the distortion strong) leaves them all a little
off; with the covariances alone, the gate would take them for false matches and keep only the few
the model happens to fit. With the scale, it keeps them, and the χ² says the model is too poor (a dozen
stars of a strong distortion: χ²/dof ≈ 39, every star kept: `tests/order.rs`). When the bulk is
explained (the scale is 1), it is the χ²(2) quantile.

## The order

**The candidates**: every radial order 0 to 3, with or without the tangential terms, with or
without the centre — sixteen.

**Admissible**: a candidate of k parameters of the model needs **ten stars per parameter**, kept,
all pointings together. A dozen stars admit one coefficient; 50 the five; 70 the five and the
centre. Why ten: the mean leverage of the model's parameters is then `k/(2n) ≤ 5 %`, so a false
match moves the model by about 5 % of its own error and keeps 95 % of its residual for the gate
to see — the failure E14 § 4.2 describes (a polynomial of fourteen terms on ten stars, false ones
among them, adopting a wrong solution) is what this refuses.

**The criterion** among the admissible: the least **BIC** (Schwarz 1978),
`χ² + P·ln N` — χ² of the kept pairs, P every parameter (attitudes, focal length, model), N the
observations, twice the kept pairs. It counts the stars twice: through the admissibility, which
caps the order, and through `ln N`, the price of a parameter. On a tie, the fewer parameters.
Under no distortion, a candidate of k more parameters wins with the probability
`P(χ²(k) > k·ln N)`: 0.7 % for one parameter at N = 1500, 0.07 % for two — about 1 % of false
orders per sky of 750 stars.

## The domain

The **convex hull** of the observed positions of the kept pairs, all pointings together. A position
outside it is marked `extrapolated`: the model is not presented as valid there (the guard of the
domain of validity of the synthesis, § 3). The direct application tests the observed position it
is given; the inverse, the observed position it returns; `project`, its prediction. Inside the
hull, holes between stars are interpolated (the model is a low-order polynomial, smooth). Fewer
than three non-collinear stars have no inside: everything is outside.

## The round trip

The direct application solves `D(s) = observed − c` by Newton's method from `s = observed − c`,
until `|D(s) − y|∞ ≤ 64·ε·(|y|∞ + ρ)` — 3·10⁻¹¹ px for a sensor of 2000 px: far above the rounding
of one evaluation (a few ulps), far below any centroid uncertainty. It refuses (`NotInvertible`)
where the Jacobian is not positive (the model folds) or after 50 iterations (it takes 3 to 6).
Direct then inverse, and inverse then direct, come back within **10⁻⁹ px** over the domain: the
Newton tolerance through `J⁻¹` (within a few % of 1 there) plus one evaluation's rounding, with a
margin of thirty; 10⁻⁷ of the smallest centroid uncertainty.

## The limits

- **A local fit**: the initial attitudes and focal length must be close enough for Gauss-Newton;
  the tests start 14 px and 2 % off. A solution gives that.
- **A pointing of mostly false pairs is not cleaned**: two pairs are fitted exactly by an
  attitude, whatever their directions, by tilting the camera far off its initial value (the
  gnomonic projection stretches off-axis). The robustness holds for a minority of false pairs in
  each pointing, and needs three pairs or more in a pointing to check one.
- **The covariances are trusted**: the parameters' covariance and the gate assume them right; the
  χ² says when they are not (and the robust scale widens the gate).
- **The temperature**: one calibration is one state of the optic (annex E § 2.3); what it does with
  the temperature is ring 2's, by calibrating again.
- **The order caps at r⁷**: a lens beyond is fitted by the orders the stars carry (an equidistant
  lens, every odd order, leaves no trace in the residuals' law at 16 mm: `tests/residuals.rs`).
- **The bit-for-bit reproduction** holds on one platform: `sin`, `cos` and `ln` come from the C
  library and may differ in their last bit across platforms (the arithmetic and `sqrt` are exact
  IEEE 754).

## Bounded

`calibrate` allocates once, in proportion to its input: the pairs (`n`), the normal matrix of
`P = 3·pointings + 1 + 7` parameters at most (`P²`), the hull. Each iteration costs `O(n·11² +
P³)`; the loops are bounded (200 Levenberg-Marquardt iterations, 50 reweightings, 20 rejections,
50 Newton iterations, 64 Jacobi sweeps) and none is reached in the tests. The applications
**allocate nothing**: a Newton inversion or an evaluation, a 7 × 7 covariance, and the hull test
(`O(hull vertices)`).

## What is proved, and by which test

The skies (`tests/common/mod.rs`): the finder of the matter, an IMX296 (1456 × 1088 px) behind a
16 mm lens, f = 4637.7 px; five pointings of 150 stars spread over the sky, each star with its own
covariance (σ 0.03 to 0.15 px, anisotropic, correlated) and its Gaussian noise; initial attitudes
14 px off and a focal length 2 % long. The physics is written in the tests, apart from the crate:
the truths in tetra3's form in pixels, and an **equidistant lens** (`f·atan(r/f)`, every odd order),
outside the model's hypotheses. Every seed is fixed. Each tolerance is derived in its test.

| Test | Proves |
|---|---|
| `recovery.rs` | a barrel, a pincushion, a decentred lens, all five terms, and an optical centre 23 px off: the true order kept, the coefficients, the centre, the focal length and every attitude within 4 σ of the truth, from initial values 500 σ off |
| `residuals.rs` | the residuals of 500 stars **outside the fit** follow χ²(2) (mean, tail), for two truths of the model, a decentred centre and the equidistant lens |
| `order.rs` | no distortion: the order 0 on six skies; 15 stars of an order-2 barrel: order 1, 25 stars: order 2; a dozen stars of a strong five-term distortion: one coefficient at most, every star kept, the χ² telling the model too poor |
| `outliers.rs` | 10 % of false matches: all rejected, at most 2 good pairs lost, the model within 4 σ of the truth and within 4 σ of the difference with the fit without them |
| `weighting.rs` | 300 stars a hundred times noisier, with their covariances, move the fit by less than 0.1 σ (0.006 σ expected) |
| `roundtrip.rs` | direct then inverse, and inverse then direct, within 10⁻⁹ px over the domain (three truths); an extrapolation marked by both applications and by `project`; a model that folds refuses to invert; NaN and bad covariances refused |
| `degeneracy.rs` | the conditioning below 10⁸ for every order, the centre fitted or not, five pointings or one, full field or a 300 px disk; one pointing alone recovers the five coefficients, the centre and the focal length |
| `determinism.rs` | two runs identical bit for bit: the fit, the applications, the predictions |
| `invalid.rs` | every error of `calibrate` and of `project`, on its input |
| `oracle_tetra3.rs` | the model is tetra3 0.14.0's `RadialDistortion`: `observed` is its `distort` within 10⁻⁹ px, `ideal` its `undistort` within 10⁻⁸ px, about a fitted centre (tetra3 is a dependency of the tests only) |
| `attitude.rs` | the convention of `initial_rotation`: north up and east left at roll 0, north left at +90°, a proper rotation, a pole defined |
| `src/` unit tests | the Jacobian of the model against finite differences; the hull; Cholesky, its inverse, Jacobi, Rodrigues |
