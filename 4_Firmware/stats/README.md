# cyclops-stats — the consistency tests of a filter

**Date** : 2026-10-19
**Dernière révision** : 2026-10-19 (#242, the first version)
**Statut** : actif — a brick of the core (ring 0); no process calls it yet
**Référencé par** : `CLAUDE.md` (§ Harness), `4_Firmware/Cargo.toml`

The autocalibration stops when the nominal result is **measured**: over two consecutive windows of
5 min, (1) the filter's innovations are white and their normalized square (NIS) stays in its χ²
interval, (2) the RMS is within 20 % of the predicted floor, (3) no significant new harmonic
appears (the workshop's `syntheses/2026-10-18-modele-boucle-fermee.md` § 6, its annex C § 5).
This crate gives **(1) and (2)**. (3) is the search of the lines, `cyclops-pec`.

- [What it does, and does not](#what-it-does-and-does-not)
- [Inputs and outputs](#inputs-and-outputs)
- [The χ² distribution: domain and precision](#the-χ²-distribution-domain-and-precision)
- [The limits](#the-limits)
- [Bounded](#bounded)
- [What is proved, and by which test](#what-is-proved-and-by-which-test)

## What it does, and does not

Four functions, each taking a window and returning a result or a typed `Error`:

- `ljung_box(innovations, lags, alpha)`: the Ljung-Box test of whiteness of a scalar series
  (Ljung & Box, Biometrika 65, 1978): Q, its p-value against χ²(h), and « white or not » at the
  risk α (white when p ≥ α);
- `nis(innovations, covariances, alpha)`: the mean NIS of a window of innovations of dimension 1 to
  4 and of their predicted covariances, its χ² interval at the level 1 − α (Bar-Shalom, Li &
  Kirubarajan 2001, § 5.4.2), and the verdict « consistent », « too optimistic » (above: the
  covariance is too small) or « too pessimistic » (below);
- `rms_against_floor(residuals, floor, margin)`: the RMS, its ratio to the predicted floor, and
  « within `1 + margin` » (0.2 for the criterion's 20 %);
- `ChiSquared`: the χ² distribution function, survival function and quantiles, from 1 to 100 000
  degrees of freedom, which the two tests use and which is public for ring 2.

It is pure and deterministic: no clock, no I/O, no thread, no global state, no randomness, and
every sum runs in the order of the window — the same input gives the same result, bit for bit, on
one platform (across platforms the C library's `exp` and `ln` may differ in their last bit). It is
total: every input gives a result or an `Error`, never a panic.

It does not:
- combine two windows, choose the windows, the lags or the risk: that is ring 2's (the criterion's
  « deux fenêtres consécutives », and the lags 1/(f_c·Δt));
- compute the floor: `σ_m·√(g/(2 − g))` plus the part of the disturbances above f_c is the
  caller's (annex C § 5);
- give a sliding form: a window in, a result out. The brief allowed one; nothing names a use for
  it;
- give the normal distribution: no test of the crate needs it;
- convert units: Ljung-Box and the NIS are dimensionless; the RMS is in the unit of its residuals
  (rad).

## Inputs and outputs

| `ljung_box` | Unit | |
|---|---|---|
| `innovations: &[f64]` | any (Q is scale-free) | finite, not constant, more samples than `lags` |
| `lags: usize` | | h, from 1 to `MAX_DOF` = 100 000, below the window's length |
| `alpha: f64` | probability | the risk, in [`RISK_MIN`, `RISK_MAX`] = [10⁻¹⁰, 0.5] |
| → `LjungBox { q, lags, p_value, white }` | | Q; h; `Pr(χ²(h) > Q)`; `p_value ≥ α` |

The series is centred on its mean, and divided by its largest magnitude before anything is
squared: no square overflows or underflows, whatever the scale. No parameter is subtracted from h:
the innovations of a filter are not the residuals of a fitted ARMA model.

| `nis::<M>` | Unit | |
|---|---|---|
| `innovations: &[[f64; M]]` | rad (or any unit u) | finite; M from 1 to `MAX_DIMENSION` = 4 |
| `covariances: &[[[f64; M]; M]]` | rad² (u²) | one per innovation; finite, exactly symmetric, positive definite |
| `alpha: f64` | probability | in [10⁻¹⁰, 0.5] |
| → `Nis { mean, dof, lower, upper, verdict }` | dimensionless | ε̄; N·M (at most 100 000); `χ²⁻¹(α/2)/N`; `χ²⁻¹(1−α/2)/N`; `Consistency` |

The covariance must be **exactly** symmetric: a filter that rounds it asymmetrically symmetrizes
it first, `(P + Pᵀ)/2`; the crate does not guess which triangle is right. Each NIS is
`|L⁻¹ν|²`, L the Cholesky factor of S, computed on the stack.

| `rms_against_floor` | Unit | |
|---|---|---|
| `residuals: &[f64]` | rad | finite, not empty. Not centred: a bias counts |
| `floor: f64` | rad | finite, > 0 |
| `margin: f64` | fraction | finite, ≥ 0 |
| → `Floor { rms, ratio, within }` | rad; —; — | `√(Σe²/N)`; `rms/floor`; `ratio ≤ 1 + margin` |

| `ChiSquared::new(dof)` | | dof from 1 to `MAX_DOF` = 100 000 |
|---|---|---|
| `.cdf(x)`, `.sf(x)` | | x finite, ≥ 0. `sf` is computed on its own side, not as `1 − cdf` |
| `.quantile(p)` | | p in [`PROBABILITY_MIN`, `PROBABILITY_MAX`] = [10⁻¹², 1 − 10⁻¹²] |

The errors (`Error`): `EmptyWindow`, `NotFinite { index }`, `LengthMismatch`,
`DimensionOutOfDomain`, `NotSymmetric { index }`, `NotPositiveDefinite { index }`,
`Overflow { index }` (a NIS, or their sum, not representable), `ConstantSeries`, `NoLags`,
`LagsNotBelowLength`, `DegreesOfFreedomOutOfDomain`, `ArgumentOutOfDomain`,
`ProbabilityOutOfDomain`, `RiskOutOfDomain`, `FloorOutOfDomain`, `MarginOutOfDomain`,
`RatioOverflow`.

## The χ² distribution: domain and precision

**The domain.** 1 to 100 000 degrees of freedom. The criterion needs χ²(N·m)/N for the mean NIS —
300 samples at 1 Hz to 3 000 at 10 Hz, m from 1 to 4: up to 12 000 — and χ²(h) for Ljung-Box, h of
a few tens to about 600.

**The algorithm.** `P(k/2, x/2)`, the regularized incomplete gamma function: its series for
`x/2 < k/2 + 1`, Legendre's continued fraction for `Q` above (modified Lentz; Numerical Recipes,
3rd ed., § 6.2), each tail on its own side. Their common factor `yᵃe⁻ʸ/Γ(a+1)` is a Poisson term
computed as Loader does (« Fast and accurate computation of binomial probabilities », 2000), with
its deviance by a series near the mode, so that its exponent has no cancellation even at 100 000
degrees; `Γ(a+1)` is an exact product below a = 15 (a is a half-integer), Stirling's series above.
The quantile: Newton's method on the tail on the side of p, safeguarded by a bracket and bisection.
The details are in `src/chi2.rs`.

**The guaranteed precision**, over the whole domain of the degrees of freedom:

| | Guaranteed | Measured (worst) |
|---|---|---|
| `cdf`, `sf`, where the value is ≥ 10⁻¹² | relative 10⁻¹² | 7·10⁻¹⁴ |
| `cdf`, `sf`, where the value is ≥ 10⁻³⁰⁰ | relative 10⁻¹⁰ | 3.3·10⁻¹² (a tail at 32 σ) |
| `cdf`, `sf`, below 10⁻³⁰⁰ | absolute 10⁻³⁰⁰ | |
| `quantile`, p in [10⁻¹², 1 − 10⁻¹²] | relative 10⁻¹² | 3.2·10⁻¹⁵ |

A decision at the risk α therefore errs on α by a relative 10⁻¹² at most, where the brief asks
for 1 %.

**The reference.** The usual tables stop near 100 degrees; beyond, the reference is
**mpmath 1.3.0** at 90 significant digits, an algorithm independent of the crate's (the
hypergeometric series ₁F₁ of `P`, mpmath's upper incomplete gamma for `Q < 10⁻⁶⁰`, the quantile by
300 bisections). `reference/chi2_reference.py` writes `tests/chi2_reference.txt`: 539 points of
`cdf` and `sf` on 20 degrees of freedom from 1 to 100 000 (arguments from 10⁻⁶·k to 20 standard
deviations above k, both sides of the switch between the series and the fraction, and a subnormal
argument), and 180 quantiles on 12 degrees of freedom from 1 to 100 000, p from 10⁻¹² to
1 − 10⁻¹². To reproduce it, from the repository's root (about 30 s):

```
python3 -m venv /tmp/mp && /tmp/mp/bin/pip install mpmath==1.3.0
/tmp/mp/bin/python 4_Firmware/stats/reference/chi2_reference.py > 4_Firmware/stats/tests/chi2_reference.txt
```

Up to 100 degrees, the quantiles are also checked against the published table of NIST/SEMATECH
(e-Handbook of Statistical Methods, § 1.3.6.7.4), and at 2 and 4 degrees against the closed forms.

The worst errors of the table are those of the suite (run 2264: 4.8·10⁻¹³ for `cdf`/`sf`,
3.2·10⁻¹⁵ for the quantiles). Those of the second and third rows of the measured column come from a
sweep of 2 500 random points against mpmath, played on a Python transcription of the same
operations (outside the suite), which gives the same worst error as the crate on the table.

## The limits

- **The size of Ljung-Box exceeds α when h/n grows.** Its χ²(h) is asymptotic, n → ∞ at h fixed;
  at a finite n the variance of Q exceeds 2h, the more as h/n grows, and white noise is rejected
  more often than α. Measured by the suite, at α = 0.05 over 4 000 draws (run 2264):

  | n | h | h/n | rejection rate |
  |---|---|---|---|
  | 3 000 | 10 | 0.003 | 4.6 % (5 % ± 1.4 %) |
  | 300 | 20 | 0.067 | 6.1 % |
  | 300 | 60 | 0.2 | 7.9 % |

  The criterion's lags `1/(f_c·Δt)` reach h/n = 0.2 at 10 Hz (3 000 samples, h ≈ 600): there the
  test refuses a white filter about 8 % of the time at α = 5 %, and two consecutive windows must
  pass. This crate computes the test as Ljung and Box define it; choosing h, or correcting the
  threshold, is ring 2's (and the criterion's) decision.
- **The NIS interval assumes independent Gaussian innovations.** Correlated innovations make
  `N·ε̄` more dispersed than χ²(N·m): the interval is then too narrow. That is why it goes with
  Ljung-Box.
- **The precision is proved at points**: 719 of the table, 30 of the NIST table, 21 closed forms.
  Between them it rests on the continuity of the functions and of the algorithm (one switch, at
  `x/2 = k/2 + 1`, checked on both sides), and on the sweep above.
- **A covariance must be exactly symmetric**, and positive definite in floating point: a pivot of
  the Cholesky factorization that is not strictly positive refuses the sample, even if the exact
  matrix is.
- **Ljung-Box on a series that is constant up to its rounding** (all equal after division by its
  largest magnitude) is refused as constant.

## Bounded

No allocation, anywhere: each function reads its window and keeps a few scalars (the Cholesky
factor of one sample, M ≤ 4, on the stack). Time: Ljung-Box n·h products; the NIS N·M³/6; the RMS
2N; the χ² a series or a fraction of at most `MAX_TERMS` = 10 000 terms (1 761 at most in the sweep,
near 100 000 degrees), its quantile at most 1 000 iterations (86 at most over the table).

## What is proved, and by which test

The tolerances are the guarantees, or are derived from the number of draws: a rate measured over
M seeded draws is binomial, and is accepted within 4 of its standard deviations,
`4·√(α(1−α)/M)` (a false failure of probability 6·10⁻⁵ per check). The randomness is SplitMix64
and Box-Muller, seeded (`tests/common/mod.rs`).

| Property | Test |
|---|---|
| `cdf` and `sf` at their guaranteed precision, 1 to 100 000 degrees, against mpmath | `chi2::distribution_and_survival_match_mpmath_over_the_domain` |
| The quantiles at 10⁻¹², 1 to 100 000 degrees (1, 10, 100, 1 000, 20 000 among them), against mpmath | `chi2::quantiles_match_mpmath_over_the_domain` |
| The quantiles against the NIST table, 1, 10 and 100 degrees | `chi2::quantiles_match_the_nist_table` |
| The closed forms at 2 and 4 degrees | `chi2::closed_forms_at_two_and_four_degrees` |
| `sf` at 10⁻⁸⁰ where `1 − cdf` is 0 | `chi2::the_tails_are_each_computed_on_their_own_side` |
| Q and its p-value on two series computed by hand | `ljung_box::statistic_of_a_ramp_by_hand`, `…_of_an_irregular_series_by_hand` |
| Q independent of the scale, bit for bit, at 2⁹⁰⁰ and 2⁻⁹⁰⁰ | `ljung_box::statistic_is_scale_free_without_overflow` |
| White noise rejected at the rate α (0.01, 0.05, 0.10), n = 3 000, h = 10, 4 000 draws | `ljung_box::white_noise_is_rejected_at_the_rate_alpha` |
| An AR(1) of 0.5 rejected in ≥ 99 % of 1 000 draws at n = 300, h = 20, α = 0.05 (1 000 measured) | `ljung_box::an_ar1_of_one_half_is_rejected_at_the_criterion_window` |
| The oversize at h/n = 0.2 (the limit above) | `ljung_box::the_size_exceeds_alpha_when_the_lags_are_a_fifth_of_the_window` |
| The NIS on samples computed by hand, dimensions 1, 2, 4 | `nis::two_samples_of_dimension_two_by_hand`, `nis::single_samples_by_hand` |
| Consistent innovations: each side crossed at α/2, consistent at 1 − α, m = 1 to 4, N = 300, 2 000 draws each | `nis::consistent_innovations_are_consistent_at_the_rate_one_minus_alpha` |
| The same at 10 Hz: N = 3 000, m = 4, 12 000 degrees, 1 000 draws | `nis::consistent_innovations_at_ten_hertz_over_twelve_thousand_degrees` |
| A covariance under-estimated by 2 « too optimistic », over-estimated by 2 « too pessimistic », in ≥ 99 % of 1 000 draws, m = 1 to 4, N = 300 (1 000 measured each) | `nis::a_covariance_off_by_a_factor_two_is_detected` |
| The RMS and its ratio by hand; noise of known σ against its floor; no overflow at 10²⁰⁰ nor underflow at 10⁻²⁰⁰ | `floor::rms_and_ratio_by_hand`, `floor::noise_of_known_sigma_against_its_floor`, `floor::rms_at_any_scale` |
| Every refusal: empty window, NaN, infinity, lags of 0 or not below the window, constant series, covariance not symmetric or not positive definite, dimension 0 or 5, lengths that differ, overflow, degrees of freedom out of the domain (0, 100 001, N·m = 100 004), argument, probability, risk, floor or margin out of their domain | `chi2::degrees_of_freedom_outside_the_domain_are_refused`, `chi2::arguments_and_probabilities_outside_the_domain_are_refused`, `ljung_box::invalid_inputs_are_refused`, `nis::invalid_inputs_are_refused`, `floor::invalid_inputs_are_refused` |
