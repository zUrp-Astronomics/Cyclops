# cyclops-register — the relative registration of a frame's stars

**Date** : 2026-10-19
**Dernière révision** : 2026-10-19 (#294, the first version)
**Statut** : actif — a brick of the core (ring 0, at the sensor's edge); no process calls it yet
**Référencé par** : `CLAUDE.md` (§ Harness), `4_Firmware/Cargo.toml`

The relative measure of the holding, at 5-10 Hz: a frame's stars registered against a **fixed
reference**, and the output that matters, the displacement of the **held point** — the main
instrument's axis on the sensor, often far from the guide camera's stars. Its matter: the
workshop's `spec.md` § La mesure; `syntheses/2026-10-18-annexes/agent-B-mesure.md` § 2.1, § 2.3,
§ 2.4; `syntheses/2026-10-18-modele-boucle-fermee.md` § 2. Its rules: the workshop's
`plans/anneaux-noyau.md`, and the arbitrations of its brief (#294, architect, 2026-10-19).

- [What it does, and does not](#what-it-does-and-does-not)
- [Inputs and outputs](#inputs-and-outputs)
- [The match](#the-match)
- [The fit](#the-fit)
- [The ladder of the models, and its criterion](#the-ladder-of-the-models-and-its-criterion)
- [The limit of the translation](#the-limit-of-the-translation)
- [The indicators](#the-indicators)
- [What is refused](#what-is-refused)
- [The limits](#the-limits)
- [Bounded, deterministic, and its time](#bounded-deterministic-and-its-time)
- [What is proved, and by which test](#what-is-proved-and-by-which-test)

## What it does, and does not

One call, `Register::register(&Input)`, on a `Register` built by `Register::new(max_reference,
max_frame)`:

1. **matches** the frame's stars to the reference's, through the prediction and its covariance,
   geometrically only, one to one;
2. **fits** a transform reference → frame on the matched pairs — weighted by their covariances,
   robust to intruders — taking the model asked for, or the first below it the stars determine;
3. returns the transform and its covariance, **the held point's displacement and its 2×2
   covariance**, every frame star's status with its reason, the residual, the model retained and
   why the ones above it were refused;
4. returns the **indicators of the frame's validity** — the stars matched, the fraction the fit
   rejected, the mass — and decides nothing with them.

It does not:
- **change or maintain the reference** (annex B § 2.1, step 6: a star adopted, a star retired, a
  star reset after repeated rejections as PHD2 does): that is a state between frames, ring 2's.
  The statuses (`Retained { r2 }`, `Outlier { r2 }`) are what ring 2 counts;
- **decide the frame's validity** (annex B § 2.1, step 7: 20 % of rejections, 15 stars, a stable
  mass): the thresholds are ring 2's;
- **predict**: T̂_k (the previous transform moved by the commanded rates and the field's rotation)
  is an input, with its covariance;
- **convert to the sky**: pixels in, pixels out (rule 4's edge); ring 2 converts;
- gate on the **flux** (arbitration 1): annex B's `|ln(F/Fⱼ)| < 0.7` is not taken. It would censor
  what the mass measures — a cloud halving every flux would throw out half the stars — and it is a
  threshold, ring 2's;
- scale the covariances by the residual: they come from the stars' covariances alone; `chi2/dof`
  is returned for ring 2 to judge them by.

**The convention.** A transform maps a reference pixel to a frame pixel, `x = A·X + t`. The held
point p₀ is given in the reference's pixels; its displacement is `T(p₀) − p₀`.

## Inputs and outputs

| `Input` | Unit | Domain | |
|---|---|---|---|
| `reference` | — | 1 to `max_reference` `Star`s | the fixed reference |
| `frame` | — | 1 to `max_frame` `FrameStar`s | the frame's stars, each with an optional hint |
| `prediction` | — | `Prediction` | T̂_k and its covariance, always |
| `held` | px | finite | p₀, in the reference's pixels |
| `model` | — | `Translation`, `Similarity`, `Affine` | the top of the ladder; `Affine` is "the best the stars allow" |

| `Star` | Unit | Domain | |
|---|---|---|---|
| `position` | px | finite | the centroid |
| `covariance` | px² | positive definite | `{xx, xy, yy}` |
| `flux` | ADU (any unit common to the lists) | finite, negative accepted | |
| `flux_sigma` | the flux's | finite, > 0 | |
| `expected` (frame) | — | an index of the reference, or none | a hint: it passes the same gate |

| `Prediction` | Unit | |
|---|---|---|
| `transform.linear` | — | A, row-major |
| `transform.translation` | px | t |
| `covariance` | 6×6, order `(a₀₀, a₀₁, a₁₀, a₁₁, t₀, t₁)` | exactly symmetric, positive semi-definite (a scale held exact is a null variance) |

| `Registration` | | |
|---|---|---|
| `solution` | `Option<Solution>` | none when no model of the ladder could be fitted |
| `refused` | `[Option<ModelRefusal>; 3]` | the models refused from the one asked for down, each with its `Why` |
| `stars` | `&[Status]` | one per frame star, in the frame's order |
| `indicators` | `Indicators` | |

| `Solution` | Unit | |
|---|---|---|
| `model` | — | the model retained |
| `transform` | — / px | `x = A·X + t` |
| `covariance` | as the prediction's | singular for a similarity or a translation (their linear part is constrained) |
| `held.delta` | px | `T(p₀) − p₀` |
| `held.covariance` | px² | its covariance |
| `residual.chi2`, `residual.dof` | — | `Σ eᵢᵀWᵢeᵢ` over the kept stars, `2·kept − parameters` |
| `unmodelled_rotation` | px | for a translation only: the lever arm `p₀ − c` ([below](#the-limit-of-the-translation)) |

| `Status` | |
|---|---|
| `Retained { reference, r2 }` | matched and kept; r² its squared normalised residual |
| `Rejected(NoReferenceInGate)` | no hint, and no reference star predicted within the gate |
| `Rejected(OutsideGate { reference, d2 })` | its hint's star is predicted outside the gate |
| `Rejected(LostToNearer { reference, winner, d2 })` | another frame star, nearer in the gate's metric, has that reference star |
| `Rejected(Outlier { reference, r2 })` | matched, rejected by the robust fit |
| `Rejected(NoSolution { reference })` | matched, and no model could be fitted |

| `Indicators` | |
|---|---|
| `matched` | the frame stars matched, one to one |
| `outliers` | the matched stars the robust fit rejected; `rejected_fraction()` is `outliers/matched` (none at 0 matched) |
| `mass` | `Ratio { ratio, sigma }`, or `Undefined { reference_sum }` |

## The match

Geometric only, one to one, through the prediction (arbitrations 1 to 3).

- **The prediction carries every star.** Reference star j is predicted at `p̂ⱼ = Â·Xⱼ + t̂`, with
  `Pⱼ = Â·Cⱼ·Âᵀ + Jⱼ·Σ_T·Jⱼᵀ`: its centroid's covariance carried by Â, and the prediction's at Xⱼ
  (`Jⱼ` the Jacobian of `T(Xⱼ)` in the six entries).
- **The gate**: frame star i is within the gate of j when
  `d² = (xᵢ − p̂ⱼ)ᵀ·(Cᵢ + Pⱼ)⁻¹·(xᵢ − p̂ⱼ) ≤ GATE`, `GATE = −2·ln 10⁻⁴ = 18.42`: the χ²₂ quantile
  that loses one true match in 10 000 when the covariances are honest. The prediction's error,
  1 to 1.5 px, dominates the centroid's, 0.1 px; Cᵢ keeps the gate positive definite when the
  prediction is exact.
- **The candidate**: with a hint, only the hinted star — outside the gate, the star is rejected
  with that star named (a hint says which star is expected; it is not believed). Without, the star
  of least d² within the gate (ties: the least reference index).
- **One to one, the tie-break**: a reference star aimed at by several frame stars goes to the one
  of **least d²** (ties: the first in the frame); each other is rejected `LostToNearer`, the
  winner named. A loser does not try its next candidate.
- **The search**: the references sorted by predicted x, the frame star's candidates within
  `|Δx| ≤ √(GATE·(max_j tr Pⱼ + tr Cᵢ))`, and a pair of `|Δ|² > GATE·tr(Cᵢ + Pⱼ)` skipped before
  its d² (`d² ≥ |Δ|²/λ_max ≥ |Δ|²/tr`). Bounds, never a different answer: O(n log n) when the
  gate is small, O(n²) at worst.

## The fit

- **The weights**: a pair's noise is `nᵢ = n_frame − A·n_reference`, of covariance
  `Cᵢ + Â·Cⱼ·Âᵀ`, Â in place of A (they differ by 10⁻³ at most: the weight is fixed per frame, and
  the problem linear). The prediction's covariance gates; it does not weigh — the fit measures the
  transform independently of the prediction (the filter of ring 2 must not count the prediction
  twice). Annex B's floor σ_atm is ring 2's: it adds it to the covariances it gives.
- **The models**, about the weighted centroid o of the kept reference positions:
  - affine, 6 parameters;
  - similarity, `A = [[a, −b], [b, a]]`, 4;
  - translation, `A = I`, 2.

  Normal equations, solved by the Cholesky factorisation of their equilibration. The transform's
  covariance and the held point's are `N⁻¹` carried to them; for the held point,
  `D(p₀ − o)·N⁻¹·D(p₀ − o)ᵀ`.
- **The robust loop** (annex B § 2.1, step 4; PHD2's relative rejection, § 2.4):
  1. fit on the kept pairs (all the matched, at first);
  2. the squared normalised residual of every matched pair, `rᵢ² = eᵢᵀ·Wᵢ·eᵢ`;
  3. the scale `s² = max(1, median(r²)/(2 ln 2))` — 2 ln 2 is χ²₂'s median. It widens the cut while
     a first fit is pulled by intruders, and is 1 once the fit is clean: the covariances are
     trusted, never shrunk;
  4. keep `r² ≤ CLIP·s²`, `CLIP = −2·ln 0.0027 = 11.83` (the one-dimensional 3σ's 0.27 %, for χ²₂).

  Again until the kept set does not change, 10 fits at most; a rejected pair may come back. The
  result is the last fit, and the kept set the one it was fitted on.

## The ladder of the models, and its criterion

From the model asked for, down: **the affine, the similarity, the translation, no solution**
(arbitration 4). A model is retained when the kept stars determine it; the ones above it are
returned in `refused`, each with its `Why`.

The question is only "is this model determined by these stars?". It is answered **by the layout**,
weighed against **the noise of the positions it is made of**: S, the scatter of the kept
reference positions, `Σ(Xᵢ − X̄)(Xᵢ − X̄)ᵀ`; M, the sum of their centroid covariances (the noise
alone scatters by `(n − 1)/n·M` on average). Both in px², the criteria are dimensionless:

| Model | Determined when | Else |
|---|---|---|
| affine | ≥ 3 stars, and `μ_min ≥ MIN_SPREAD`, μ_min the smallest root of `det(S − μ·M) = 0` | `TooFewStars`, `Aligned { spread: μ_min }` |
| similarity | ≥ 2 stars, and `tr S / tr M ≥ MIN_SPREAD` | `TooFewStars`, `Confounded { spread }` |
| translation | ≥ 1 star | `TooFewStars` |
| any | its computation finite, its normal matrix positive definite in f64 | `NotRepresentable` |

**`MIN_SPREAD = 10`**: across its narrowest direction the layout is 9 parts truth to 1 part noise.
The fit takes the measured reference positions as its design; along a direction where the layout
is mostly noise, a fitted parameter is diluted by `λ_true/(λ_true + noise)` (errors in the design)
and fitted on that noise. At the threshold the dilution is 10 %. Stars exactly on a line give
μ ≈ 0, stars on a line measured with their noise μ ≈ 1: both are aligned, and two distinct stars
still determine a similarity. The covariance of what is fitted then says how well.

**Why not the conditioning of the normal matrix.** The brief suggested a criterion drawn from the
parameters' covariance. Its natural forms (the condition number of the equilibrated normal matrix,
the variance inflation of a parameter) are dimensionless but answer another question: they depend
on how the parameters are written (the origin of the translation) and on the **anisotropy of the
weights** — stars of thin, parallel ellipses would make even the translation "ill-conditioned"
while it is determined — and a fixed bound on them calls a layout aligned within its noise
determined. The criterion above is invariant to both, and refuses what is aligned in the only
sense that matters: beyond the noise of the positions. A model whose parameters are poorly
determined but determined is retained, with its large covariance (the core refuses only the
impossible).

## The limit of the translation

Arbitration 5. A translation fitted on a field that turns by θ leaves at the held point an error
that is **not in its covariance**:

```text
truth − fitted ≈ θ·J·(p₀ − c),   J = [[0, −1], [1, 0]] (the rotation by +90°),
c = J⁻¹·(ΣWᵢ)⁻¹·ΣWᵢ·J·Xᵢ
```

c is the weighted barycentre of the kept stars, with the fit's weights: the plain barycentre under
equal isotropic covariances, the generalised point under anisotropic ones. When the model retained
is the translation, `unmodelled_rotation` is `Some(p₀ − c)`, the lever arm in pixels: ring 2, which
knows the field's rotation, draws the bound from it. The relation is first order in θ: the
remainder is `(cos θ − 1)` and `(sin θ − θ)` of the same lever, 10⁻⁶ of it at 5′. An unmodelled
scale `1 + ε` leaves `ε·(p₀ − c')` likewise (c' the weighted barycentre), which the flag does not
cover: a translation models neither.

## The indicators

Arbitration 6 and § 4 of the brief. Returned with every registration, deciding nothing:

- `matched`, the frame stars matched one to one within the gate;
- `outliers` and `rejected_fraction()`, the share of the matched the robust fit rejected;
- **the mass** (PHD2's mass check, applied to the sum of the matched fluxes, annex B § 2.4):
  `R = Σ F_frame / Σ F_reference` over the **matched** pairs — the same stars in both sums, so a
  star missing leaves both — with `σ_R = √(σ_F² + R²·σ_G²)/G` (`σ_F² = Σσ_f²`, `σ_G² = Σσ_g²`, G
  the reference's sum; independent stars, first order). **Undefined**, with the sum, when the
  reference's sum over the matched pairs is ≤ 0 (no pair, or faint stars after the background's
  subtraction): the frame is not refused for it.

What ring 2 decides with them — a frame invalid under 15 stars, beyond 20 % of rejections, on a
fall of mass (a cloud, dew, the Moon) — is not here.

## What is refused

`Error`, each with its own words (`Display`). Nothing else is refused:

| Error | When |
|---|---|
| `EmptyReference`, `EmptyFrame` | a list is empty |
| `TooManyReferenceStars`, `TooManyFrameStars` | beyond the capacity of `Register::new` (the bound of rule 3) |
| `StarNotFinite(Source)` | a star's position, covariance, flux or flux uncertainty NaN or infinite |
| `CentroidCovarianceNotPositiveDefinite(Source)` | `xx > 0`, `yy > 0` and `(xy/xx)·(xy/yy) < 1` not all true, or its Cholesky factor not computing in f64 |
| `FluxSigmaNotPositive(Source)` | a flux uncertainty ≤ 0 |
| `ExpectedOutOfBounds` | a hint beyond the reference |
| `PredictionNotFinite` | the prediction or its covariance NaN or infinite |
| `PredictionCovarianceNotPositiveSemiDefinite` | not exactly symmetric, or a negative direction beyond `PSD_TOLERANCE = 10⁻¹²` of its largest entry (pivoted Cholesky of the scaled matrix: a pivot ≤ the tolerance ends it, and what remains must be within it of zero) |
| `HeldNotFinite` | p₀ NaN or infinite |

Accepted: a negative flux; a semi-definite prediction's covariance, a null one; a hint at any star
of the reference, however far (the gate decides); finite inputs of any magnitude — what overflows
f64 is a model refused `NotRepresentable` down the ladder, and a matched star `NoSolution` when
even the translation does.

## The limits

- **Close pairs under a large prediction error.** The prediction's error is common to the stars:
  when it is comparable to the distance between two reference stars, the frame star of one can be
  nearer the other's prediction than its own. The match is one to one, so nothing is retained
  wrong, but up to two stars are lost per such pair — at a prediction σ of 3 px and 300 stars on the
  IMX296, about 2 % (`matching`). Ring 2's prediction from the previous fit is good to a fraction
  of a pixel at 5-10 Hz; the large errors follow a jump, where the reference is renewed anyway. A
  second match through the first fit would remove them; it is not done (the prediction carries the
  stars, arbitration 2).
- **The design is the measured reference.** The fit is unbiased up to the dilution of the ladder's
  criterion, which the threshold bounds at 10 % where a model is just retained, and which is
  10⁻⁷ on a field of hundreds of pixels.
- **Â in the weights**, not the fitted A: a relative error of 10⁻³ on the reference's share of
  the weight.
- **The robust scale over few stars**: the median of 5 residuals is noisy; with a minimal set
  (dof = 0) every residual is 0 and nothing is rejected — an intruder among 3 stars of an affine
  passes. The translation of one star has nothing to compare with.
- **The covariances are formal**: from the stars' covariances alone. If those are wrong, so are
  these; `chi2/dof` tells it (0.984 when honest, under the cut of the honest 0.27 %: `transform`).

## Bounded, deterministic, and its time

- **Memory**: `Register::new(max_reference, max_frame)` allocates once, in proportion to them (a
  under 200 bytes a star). A registration allocates nothing (its sorts are in place,
  `sort_unstable_by` and `select_nth_unstable_by`); its result borrows the register's buffers.
- **Deterministic**: no clock, no I/O, no thread, no global state, no randomness. Only `+ − × ÷`
  and `sqrt`, correctly rounded by IEEE 754, never contracted into FMAs by Rust; every order is a
  total order on (value, index): the same inputs give the same bits, the order of the rejected
  stars included, on every platform.
- **Time per frame on the host** (`tests/timing.rs`, by hand, in release; Intel Core Ultra 7 265H
  under WSL2, three runs, the affine asked for, 10 % missing, 10 % intruders, 5 % spurious):
  **90 to 130 µs for 300 stars, 4.4 to 5.9 µs for 20**. Annex B § 2.2 budgets < 1 ms for the
  relative without the extraction on the Pi.

## What is proved, and by which test

**The fields** (`tests/common/mod.rs`, written independently of the crate): true positions uniform
on the IMX296's 1456 × 1088 px; the reference measures them, the frame measures their image by the
true transform; each centroid's covariance anisotropic (major σ 0.05 to 0.2 px, axes ratio up to
3, random angle) and its noise drawn from it; the prediction the truth moved by an error drawn
from its own rank-4 covariance (rotation σ 10⁻³ rad about the sensor's origin, scale 3·10⁻⁴,
translation 1.5 px), the covariance given being that one. What goes wrong: 10 % missing; 10 %
intruders (centroid off by 2 to 5 px); 5 % spurious detections. The truth: turned by 5′ (a minute
of an alt-az's field rotation), scaled by 1 + 10⁻⁴, moved by (12.3, −7.8) px; a shear of a few
10⁻⁵ for the affine. SplitMix64 and Box-Muller, seeded. **The tolerances are computed**: each is
written with its derivation in its test.

| Property | Test |
|---|---|
| With a similarity retained, over 300, 40 and 5 stars (1 500 seeds, 300 at 300 stars), the held point's normalised error `eᵀC⁻¹e` follows χ²₂: its mean within 4σ of 2, its fraction above 5.99 within 4σ of 5 % | `held_point::the_similarity_finds_the_held_point_within_its_covariance` |
| The same with an affine on a sheared field | `held_point::the_affine_finds_the_held_point_within_its_covariance` |
| The similarity's rotation, scale and translation within 4σ of the truth over 50 fields of 300 stars and 200 of 20; the scale's σ under 3·10⁻⁵, so 10⁻⁴ is resolved; `Σχ²/Σdof` within 4σ of its computed 0.984 (χ²₂ under the cut) | `transform::the_similarity_is_found_within_its_covariance` |
| A prediction wrong by a few pixels (σ 3 px), with its covariance: no star retained as a star it is not the image of over 4 900; the losses within the gate's 10⁻⁴, the close pairs' swaps (computed: `2·(1 − e^{−πρ|δ|²})`), the honest cut and the spurious; the held point found | `matching::a_prediction_wrong_by_pixels_with_its_covariance_still_matches` |
| A fixed error of 3.9 px: the losses within its non-central χ²₂ tail beyond the gate (computed, ≤ 1.4 %) and the same terms | `matching::a_fixed_error_of_pixels_loses_no_more_than_its_noncentral_tail` |
| The gate carries the prediction's covariance: the same error given as exact matches under 5 % | `matching::the_gate_carries_the_prediction_covariance` |
| A wrong hint (a far star) is rejected `OutsideGate`, that star named, d² > GATE; right hints retained to their star | `matching::a_wrong_hint_is_rejected_by_the_gate` |
| A star near no prediction: `NoReferenceInGate` | `matching::a_star_near_no_prediction_is_in_no_gate` |
| Two stars aiming at one reference: the nearer retained, the other `LostToNearer` naming it, with or without hints, in either order; at equal d², the first in the frame | `matching::two_stars_aiming_at_one_reference_are_not_both_matched` |
| Geometric only: a flux fallen by 99 % or risen 100-fold, matched | `matching::the_match_ignores_the_flux` |
| Aligned stars (exactly, or within their noise), under an affine asked for: a similarity, the affine refused `Aligned` (μ ≈ 0, ≈ 1); its linear part a similarity bit for bit; no rotation invented on a still field, the 5′ found on a turning one, within 4σ, over 50 seeds | `ladder::aligned_stars_under_an_affine_give_a_similarity` |
| One star: the translation, `x − X` and `C_frame + C_reference`, the affine and the similarity refused for too few, the lever arm `p₀ − X` | `ladder::one_star_gives_the_translation` |
| Two stars: a similarity, exactly determined (dof 0, χ² 0) | `ladder::two_stars_give_a_similarity` |
| Positions confounded within their noise (0.01 px apart, σ 0.1 px), or identical: the translation, the similarity refused `Confounded`, the affine `Aligned` | `ladder::confounded_positions_give_the_translation` |
| A translation on a field turned by 5′: flagged; the held point's error (about 3 px) is `θ·J·(p₀ − c)` as the lever arm returned predicts — without noise within its computed second order, with noise within the fit's covariance plus it, over 50 seeds; c the plain barycentre under equal isotropic covariances | `ladder::a_translation_on_a_turning_field_flags_the_rotation_and_its_lever_arm` |
| What f64 cannot represent: positions of 10²⁰⁰ px refuse the similarity `NotRepresentable` and give the translation; covariances of 10⁻³⁰⁷ px² overflow even the translation: no solution, each star `NoSolution` | `ladder::what_f64_cannot_represent_is_refused_down_the_ladder` |
| A fall of 50 % of every flux: 0.5 within 4σ_R on 20 fields, every star still matched (the same as before the fall) | `indicators::a_fall_of_half_the_flux_gives_half_within_its_uncertainty` |
| An unchanged frame: exactly 1, σ `√2·√(Σσ²)/ΣF` | `indicators::an_unchanged_frame_gives_one` |
| 30 % of the stars missing, the fluxes exactly halved: exactly 0.5 | `indicators::missing_stars_do_not_move_the_ratio` |
| A negative flux accepted, matched, summed | `indicators::a_negative_flux_is_accepted` |
| A reference sum ≤ 0: undefined with its sum, the fit there; no star matched: undefined at 0, no fraction, no fit | `indicators::a_reference_sum_not_positive_leaves_the_ratio_undefined` |
| 10 % intruders on 20 fields: every matched intruder an outlier, the true stars rejected within the honest cut's 0.27 %, the fraction `outliers/matched` | `indicators::the_rejected_fraction_counts_the_intruders` |
| Two identical runs, in a fresh register, a reused one, a clone, a larger one: identical bit for bit, through every status, for the three models | `determinism::two_identical_runs_are_identical_bit_for_bit` |
| The rejected stars in the frame's order, the same list twice | `determinism::the_rejected_stars_are_in_the_frames_order` |
| The buffers keep their address over frames of 1 to 400 stars | `determinism::the_buffers_are_never_reallocated` |
| GATE, CLIP and 2 ln 2 are the χ²₂ quantiles they say | `determinism::the_constants_are_their_quantiles` |
| Empty lists, lists beyond the capacity: refused | `invalid::empty_lists_and_lists_beyond_the_capacity_are_refused` |
| NaN, ±∞ in every field of a star, in either list: refused, the star named | `invalid::a_star_not_finite_is_refused` |
| Centroid covariances null, negative, singular (exactly), indefinite: refused, in either list; a correlation of 0.999 999 accepted | `invalid::a_centroid_covariance_not_positive_definite_is_refused` |
| A flux uncertainty of 0, −0, −1 refused; a negative flux, a tiny σ accepted | `invalid::a_flux_uncertainty_not_positive_is_refused_a_negative_flux_is_not` |
| A hint beyond the reference refused; a far one accepted | `invalid::a_hint_out_of_bounds_is_refused` |
| NaN, ±∞ anywhere in the prediction or the held point: refused | `invalid::a_prediction_or_held_point_not_finite_is_refused` |
| Null, rank 1 to 5 as computed in f64 (500), a negative 10⁻¹⁴ along the null space: accepted; a negative 10⁻⁶ there, a negative diagonal, an indefinite block, a correlation of 2, an asymmetry: refused | `invalid::the_prediction_covariance_must_be_semidefinite` |
| Every error says why, each its own words | `invalid::every_error_says_why` |

By hand, when written: dropping the prediction's covariance from the gate, the one-to-one rule,
the robust cut, the robust scale, the check of the prediction's semi-definiteness, or the
anisotropic weights of the lever arm (the weighted centroid in its place) each fails the suite.
