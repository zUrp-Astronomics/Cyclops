# cyclops-actuator — the mount's response to a step of the rate command

**Date** : 2026-10-19
**Dernière révision** : 2026-10-21 (#312: no constant of decision left — the two tests of detection at levels the caller gives, their statistics returned, their rates under the hypothesis measured; the tests of whiteness and `structured` removed, the response to the steps returned with its p and its law; #232, third review: a change of the command before the first measurement refused, « Steps before the first measurement » rewritten; second review: nothing measured is not finite, a column without information on its gains measures nothing of its dynamics; first review: the cross terms of the joint covariance and the threshold of `structured` pinned by tests; before, the crate)
**Statut** : actif — a brick of the kernel (ring 0); no process wires it yet
**Référencé par** : `CLAUDE.md` (§ Harness), `4_Firmware/Cargo.toml`
**Dérivé de** : the workshop's `plans/anneaux-noyau.md` (the rules of the kernel);
`syntheses/2026-10-18-modele-boucle-fermee.md` § 3 (the spring, M̂ « only under excitation ») and
§ 6 (step 2 of the autocalibration, the round trip per column); its annexes C § 1.1 (M = B·(I + O(ε)))
and § 3.3 (the slow identifiers), D (the spring of Ekos's HarmonicGuider, symmetric there)

Cyclops commands the mount in velocity, in the sky frame. This crate **identifies** how the
measured sky position answers that command: the matrix M, the pure delay of each column, the spring
of each column and each direction of step, and the drift — each with its uncertainty, or said not
identifiable with its reason — with the statistic of each test that decided, and the test of what the
steps leave in the residual, its p, for the caller to judge.

It does **not** command anything, choose the steps, convert units, nor keep any state between
calls: it is a pure function of the commands, the measurements and the search domain (ring 0: no
I/O, no clock, no thread, no global state, `std` only). Its results become parameters of the hold
filter (`estim`) and of the law (`law`); ring 2 converts them into those crates' types (rule 5 of the
note).

- [The model](#the-model)
- [Inputs and outputs](#inputs-and-outputs)
- [The method](#the-method)
- [What is not identifiable, and why](#what-is-not-identifiable-and-why)
- [The tests of detection](#the-tests-of-detection)
- [The residual](#the-residual)
- [What the crate leaves to its caller](#what-the-crate-leaves-to-its-caller)
- [Bounds](#bounds)
- [Limits](#limits)
- [What is proved, and by which test](#what-is-proved-and-by-which-test)

## The model

The command is an offset of velocity u = (u_ξ, u_η), rad/s, piecewise constant; the board turns it
into axis rates without a ramp, so every change is a step. The position p = (ξ, η), rad, follows

  ṗ(t) = M·w(t) + d

- **M**, 2×2, dimensionless, close to the identity: column j is the response to u_j, coupling
  included (annex C § 1.1: the board linearises through its own model, M = B·(I + O(ε)); B is what
  ring 2 removes when it converts the board's units to the sky's).
- **w_j**, the effective command of column j. A step Δ at t_k reaches the axis after the **delay
  L_j**, then adds Δ·[(1 − κ) + κ(1 − e^(−x/τ))], x = t − t_k − L_j: a share κ of the step goes
  through the **spring**, a first order of time constant τ. **(κ, τ) belong to the column and to the
  direction of the step** — rising, Δ > 0; falling, Δ < 0 — because a harmonic drive's hysteresis
  depends on it (Ekos has one symmetric pair per axis, annex D).
- **d**, a constant drift, rad/s, fitted jointly.

The position is the integral, written in closed form (`src/model.rs`); the steps superpose
linearly, each with the (κ, τ) of its direction.

**Hypotheses.**
- The command in force at the first command's instant is **established**: the spring at rest,
  w = u. The first command opens the record, and the command does not change before the first
  measurement: every step the model holds is seen from its start (an input that breaks either is
  refused).
- The measurement noise is white and Gaussian, of the covariance each measurement carries. The
  uncertainties the crate returns take those covariances as true.
- Nothing else moves the position: no periodic error, no wind, no clipping at ±16 sidereal, no
  backlash. What the steps leave unexplained is not absorbed silently: the test of the response to
  the steps returns it, with its p (below).
- κ is not constrained to [0, 1]. A value outside is reported as measured: it says the model is not
  the mount's.

## Inputs and outputs

| Input | Unit | Required |
|---|---|---|
| `Command { t, u }` | s, rad/s (sky frame) | at least one; instants strictly increasing; no change of value before the first measurement; \|t\| ≤ 10⁹ s, \|u\| ≤ 1 rad/s |
| `Measurement { t, p, cov }` | s, rad, rad² (ξξ, ξη, ηη) | at least 100 (a floor set for the test of whiteness, five per lag, kept when #312 removed it: what is accepted did not change); dates strictly increasing, none before the first command; \|p\| ≤ 10 rad; the covariance positive definite, its variances ≤ 1 rad², its factor's pivots ≥ 10⁻²⁴ rad² (σ ≥ 10⁻¹² rad) |
| `Domain { delay_max, tau_min, tau_max }` | s | 0 < `delay_max`; 0 < `tau_min` < `tau_max`; all ≤ 10⁶ s |
| `Levels { column, spring }` | probability | each in (0, 1); `Levels::default()` sets both to `Levels::DEFAULT`, 0.0027 |

Both series may be irregular and have gaps. A command after the last measurement excites nothing
and is ignored. **The domain is the caller's physical prior** — the one who chose the steps knows
what delays and time constants the steps can resolve: L is searched in [0, `delay_max`], τ in
[`tau_min`, `tau_max`]. Each bound is a refusal to extrapolate, not a default: an estimate at an
edge is returned as not identifiable.

`identify` returns `Result<Identification, Error>`:

| Output | Unit |
|---|---|
| `estimate(Param::Gain { row, column })` | dimensionless |
| `estimate(Param::Delay(column))` | s |
| `estimate(Param::Kappa(column, direction))` | dimensionless |
| `estimate(Param::Tau(column, direction))` | s |
| `estimate(Param::Drift(row))` | rad/s |
| `covariance(a, b)` | product of the two units; `None` unless both are measured |
| `column_test(column)` | `Option<Test>`: the χ² of the column's gains against zero, its degrees (2, or 1 when a single gain is kept) and its p; `None` when not played |
| `spring_test(column, direction)` | `Option<SpringTest>`: κ/σ_κ (z, signed), its two-sided p, and where it was taken (`SpringStage::TauHeld` or `Optimum`, the last played); `None` when not played |
| `fit.chi2`, `fit.dof`, `fit.chi2_per_dof` | the normalised residual: 1 under the model, σ = √(2/dof) |
| `fit.step_response` | the test of the response to the steps: dof, statistic, p-value — no verdict |
| `fit.measurements`, `fit.iterations` | counts |

An `Estimate` is `Measured { value, sigma }` or `NotIdentifiable(Reason)`; the position at the
first command, a nuisance of the fit, is not returned. Every refusal is an `Error` variant that says
which input and why (`NoCommand`, `NotEnoughMeasurements`, `CommandNotFinite`,
`CommandOutOfRange`, `CommandTimeNotIncreasing`, `MeasurementNotFinite`, `MeasurementOutOfRange`,
`MeasurementTimeNotIncreasing`, `CovarianceNotPositiveDefinite`, `MeasurementBeforeFirstCommand`,
`CommandChangeBeforeFirstMeasurement`,
`InvalidDomain`, `InvalidLevels`); `NotConverged` says the search did not end within its bound.

## The method

**Maximum likelihood**, that is weighted least squares on the exact model: χ² = Σ rᵀR⁻¹r over the
measurements, each residual r whitened by the factor of its own covariance R. The uncertainties are
the inverse of the Fisher information at the optimum. Why this and not a recursive estimator: the
identification is a batch over a calibration (step 2 of the autocalibration, a minute or two), the
model is nonlinear in L, κ and τ, and least squares on the exact model is what gives, with the
same computation, the estimate, its covariance, the information that says what is identifiable, and
a residual whose structure can be tested. A recursive form is `estim`'s business, with these
results as its parameters.

1. **The structure of the excitation**, before any fit: the steps each column receives while
   measurements follow, and their directions. What no step excites is not fitted (next section).
2. **A start**, because the χ² has local minima in L and τ. Fixed L and τ, the model is *linear*
   in (p₀, d, M, c), c = M_·j·κ_js — a relaxation that lets c take any direction. Each evaluation is
   a weighted linear least squares; a coordinate search runs over a grid of 9 points per delay
   (linear in [0, `delay_max`]) and per time constant (logarithmic in [`tau_min`, `tau_max`]), two
   sweeps. κ starts as the projection of c on M_·j. An unknown the relaxed data carry no
   information on stays at zero there.
3. **Levenberg-Marquardt on the exact model**, within the domain (an unknown at a bound that the
   gradient pushes out is held for the step), the damping following the ratio of the actual fall of
   χ² to the predicted one (Nielsen's rule, Madsen, Nielsen & Tingleff, *Methods for non-linear
   least squares problems*, 2004, § 3.2). **First with every τ held at the start's**: each spring is
   then tested — κ against zero at the level `Levels::spring`, τ held. A spring not detected keeps its τ held: without a spring, τ has
   no effect and freeing it would only let the search crawl along the valley κ·τ = constant (it did:
   up to 532 iterations). **Then with the τ of the detected springs freed.** Each pass stops when an
   accepted step lowers χ² by less than 10⁻⁶ (χ² counts in units of the noise's variance: the
   estimates move by a thousandth of their σ), or when no step lowers it any more; at most 200
   iterations per pass, else `NotConverged`.
4. **What the information says** (next section), in a fixed order, each decision conditioning the
   ones after it; the tests of detection at the caller's levels among them.
5. **The test of the response to the steps** at the optimum, returned with its p.

The derivatives are analytic. The integral of each column and its derivatives follow from one
instant to the next by an exact recursion (`src/model.rs`: Z ← e^(−h/τ)Z, Y ← e^(−h/τ)(Y + hZ)), so
an evaluation costs O(commands + measurements), not their product.

## What is not identifiable, and why

| `Reason` | When | What stays measured |
|---|---|---|
| `NoStepOnColumn` | the column's command never changes while measurements follow | the other column; d if the column's command is zero |
| `DriftConfoundedWithCommand { column }` | that column is held at a constant command ≠ 0: at constant command only d + M·u is observable (annex C § 3.2, E11) | the other column |
| `NoStepInDirection` | the column is never stepped in that direction | everything else, the other direction included |
| `DelayAtDomainEdge` | L sits at 0 or at `delay_max` | the rest, conditional on L there |
| `NoInformation` | the data carry nothing on the parameter that the others do not (a pivot of the normalised Fisher information under 10⁻¹⁰, taken in the order p₀, d, M, L, κ, τ: the most derived is the one dropped) — e.g. a step seen by a single measurement. The delay and springs of a column whose gains carry none follow them: their information goes through the gains. And a last guard: an estimate whose value or σ is not finite (an information of 10⁻³⁰⁰ passes a relative pivot and inverts to ∞) is never returned as measured | the rest |
| `ColumnResponseNotDetected` | the column's gains, its delay and springs held, are compatible with zero at the level `Levels::column` (a χ² of 2 degrees, 1 when a single gain is kept): an excitation too weak, or one that moves with another column. Its delay and springs follow. **Without a statistic (`column_test` `None`), the test was not played**: the joint information of the two gains is not positive (a determinant ≤ 0), or a gain carries none of its own | the other column |
| `SpringNotDetected` | κ of that column and direction is compatible with zero at the level `Levels::spring` (its z two-sided, τ held): τ has no effect | κ, with its σ |
| `TimeConstantAtDomainEdge` | τ of a detected spring sits at an edge of the domain: shorter than the data resolve, or longer (the spring is then a change of gain) | not κ: its value depends on where τ was stopped |

The uncertainties of the measured parameters are conditional on the non-identifiable ones at their
fitted values; a parameter of a column not detected stays in the covariance of the others (d
included) and is then marginalised. When a parameter has two reasons, the first found is kept
(the order of the method).

## The tests of detection

Two decisions of the identification are tests, each at a **level in p that the caller passes**,
`Levels { column, spring }`; `Levels::default()` sets both to 0.0027, the two-sided p of 3σ rounded
(a level outside (0, 1) is refused, `InvalidLevels`). A test detects when its p is at or under its
level — its statistic at or above the quantile of its law at that level:

- **a column's response**: its gains against zero, by their joint information, the column's delay
  and springs held — q = gᵀC⁻¹g, a χ² of 2 degrees (p = e^(−q/2)), or of 1 when a single gain is
  kept (p = erfc(√(q/2))). Not detected: `ColumnResponseNotDetected`, and its delay and springs
  follow;
- **a spring**: z = κ/σ_κ at τ held, two-sided (p = erfc(\|z\|/√2)). Played first with every τ held
  at the start's: a spring not detected there keeps its τ held for good (`SpringNotDetected`); one
  detected has its τ freed, and is played again at the optimum, its τ held at its fitted value,
  where it may still be called `SpringNotDetected`.

The statistic that decided is returned: `column_test(column)` (q, its degrees, its p) and
`spring_test(column, direction)` (z, its p, and `SpringStage::TauHeld` or `Optimum`, the last place it
was played, whose verdict stands). `None` says the test was not played: for a column, no step, no
gain with information of its own, or a joint information of its gains not positive (a determinant
≤ 0) — **a `ColumnResponseNotDetected` without a statistic means « not played »**; for a spring, no
step in its direction, or no information on κ at the first pass.

At the default the crate gives what it gave with its constants (3σ, χ²₂ ≥ 11.829) **bit for bit**:
over 1 021 inputs fixed before the comparison was run — 200 draws of the reference, 100 at a tenth of its noise,
the nine scenarios of `tests/identifiability.rs` (100 draws without a spring, 20 of each other), 60
draws with the resonance of `tests/unmodelled.rs` (10 at 7.8 σ, 50 at 3.9 σ), 100 with a null
column, and the 301 inputs of `tests/regression.rs` — every estimate, covariance, statistic of the
fit and error was the same (#312).

**The nominal level is not the rate of false detections.** Each test is taken where the fit is best:
the gains of a column whose response is null are tested at the delay and springs fitted to the
noise, a spring's κ at the τ the start's grid found best — the Davies effect. Measured at the default
and at 10⁻⁴ (`tests/detection.rs`, draws fixed in advance, 400 as #306 measured them):

| Under the hypothesis | Draws | `NotConverged` | False detections at 0.0027 | Rate / nominal | At 10⁻⁴ | Rate / nominal |
|---|---|---|---|---|---|---|
| A null column: η's gains zero, its steps the reference's | 400 | 43 (10.75 %) | 31 of 357 (8.7 %) | 32× | 2 of 357 (0.56 %) | 56× |
| No spring: the four κ zero | 400 (1 600 springs) | 0 | 35 of 1 600 (2.2 %) | 8.1× | 16 of 1 600 (1.0 %) | 100× |

#306 had measured the same orders (about 8× for the spring, 32× for the column, 43 `NotConverged` of
400 with a null column). The excess grows as the level tightens: the tail of a statistic taken at its
best is heavier than its nominal law. A caller who wants a rate chooses the level from this table, not
from the nominal. A stricter level detects less: for the column draw by draw — its level acts after
the fit, which is bit for bit the same at any level, so what 10⁻⁴ detects the default does; for the
spring as a rate — its level decides at the first pass whether τ is fitted, so the fits differ.

Against a true effect, at the default:

| A true effect | Draws | `NotConverged` | Detected |
|---|---|---|---|
| A weak column: η stepped at 0.02″/s, a thousandth of the reference (its gains' χ² about 24 on average, the quantile 11.8) | 100 | 4 | 89 of 96 (93 %) |
| Weak springs: κ = 0.02 on the four, τ the reference's | 100 (400 springs) | 0 | 322 of 400 (80.5 %) |

## The residual

`fit.chi2_per_dof` is the normalised residual: 1 under the model, with a σ of √(2/dof). Above, the
covariances understate the noise, or the model misses something. Its structure is tested once, by
**the response to the steps**: each measurement among the 20 that follow the latest step, of either
column, goes into the bin (column of that step, rank after it); a bin sums Δ·r, the raw residual
weighted by the step, against its covariance Σ Δ²R. Each measurement is in one bin at most, so the
statistic is a χ² of two degrees per bin (an even degree: its upper tail is a finite Poisson sum).
It sees what the steps leave unexplained — a resonance, a stick-slip at the start of motion. 20
measurements span 2 s at 10 Hz, the scale of the spring and of a resonance of the order of a hertz.

`fit.step_response` returns its statistic, its degrees and its p, **and no verdict**: the level at
which the residual is rejected is the caller's.

**Its law under the model**, measured over 1 000 draws of the reference (`tests/step_response.rs`; the
model exact, the noise white): it rejects 3 at 0.0027, 7 at 1 %, 28 at 5 %, 68 at 10 % — at most its
level, which the test holds to n·α plus 3.72 binomial σ. The shares of p under each decile, 0.1 to
0.9, are 0.068, 0.150, 0.222, 0.312, 0.419, 0.511, 0.625, 0.735, 0.869; the mean p is 0.559, the
Kolmogorov distance to the uniform 0.099. The p leans towards 1: **the test is conservative**, the
fit having pulled the residual towards the model — valid at any level, rejecting less than it.

**Its power** against the resonance of `tests/unmodelled.rs` — each step rings at 1.5 Hz, decaying in
1.5 s — over 1 000 draws of the reference for each amplitude (measured once, 2026-10-21):

| Ringing at its first swing | p ≤ 0.0027 | ≤ 1 % | ≤ 5 % | ≤ 10 % |
|---|---|---|---|---|
| none | 3 | 7 | 28 | 68 |
| 1.9 σ | 35 | 76 | 217 | 316 |
| 3.9 σ | 684 | 790 | 920 | 949 |
| 5.8 σ | 984 | 990 | 998 | 999 |
| 7.8 σ | 999 | 999 | 1 000 | 1 000 |

Below a few σ, the delay and the springs absorb the ringing and the p says nothing. Above, the
estimates carry the unmodelled dynamic — the 7.8 σ ringing moves the delays by 10 to 13 of their σ —
and their uncertainties are not to be trusted; the crate does not try to separate them.

**Why the tests of whiteness were removed (#312).** Until then two Ljung-Box tests over 20 lags, one
per whitened component, stood beside this one, and `fit.structured` was true when one of the three
had p < 1/300. #306 measured them under the model, over 2 000 draws of the reference: they rejected
2.35 to 2.55 % at 1 %, 8.2 to 8.75 % at 5 %, 15.4 to 17.0 % at 10 % — beyond the binomial tolerance,
and `structured` 2.3 % of white residuals, not the 1 % this README said. Neither the nonlinearity nor
Ljung-Box itself is the cause — on a white noise of the same length it stays within the tolerance —
but the projection of the 18 parameters fitted, which biases the residual's autocorrelations; the
excess falls as the record lengthens (`stats`, `src/ljung_box.rs`, says that excess at finite n).
Their power against the 3.9 σ ringing was 17.5 % and 27 % at 1 %, where the response to the steps has
79 %. They were removed rather than corrected — a correction for the projection is code, and a
minimum length a rule, for a test that sees little here. A defect only whiteness over the whole
record would see (a periodic error, wind, a stick-slip at random times) is ring 2's, in the hold,
where `stats` plays Ljung-Box on the filter's innovations.

## What the crate leaves to its caller

- **The two levels of detection** (`Levels`), read against the rates of « The tests of detection »,
  not the nominal.
- **What the p of the response to the steps calls for**: at what level the residual is rejected, and
  what then — a calibration taken again, estimates kept with their uncertainties distrusted.
- **The domain** of the search (`Domain`), its physical prior.
- **What a `NotConverged` calls for.**

**The numerical tolerances stay constants**: they say what the computation resolves, not what to
believe of the mount, and none has a use that asks to change it. Each is written with its reason in
the source.

| Tolerance | Value | Where |
|---|---|---|
| Information below this share of its own is none (`NoInformation`) | 10⁻¹⁰ | `src/fit.rs`, `MIN_PIVOT` |
| An estimate this close to an edge of the domain, as a share of it, is at the edge | 10⁻⁹ | `EDGE` |
| The start's grid: points per delay or time constant, sweeps | 9, 2 | `GRID`, `SWEEPS` |
| Levenberg-Marquardt: iterations per pass; the fall of χ² that ends it; the damping's start and ceiling | 200; 10⁻⁶ (or 10⁻¹² of χ²); 10⁻³, 10¹⁶ | `MAX_ITERATIONS`, `CONVERGED`, `CONVERGED_SHARE`, `LAMBDA_START`, `LAMBDA_MAX` |
| The least measurements accepted | 100 | `MIN_MEASUREMENTS` |
| The ranges of the inputs | \|t\| ≤ 10⁹ s, \|u\| ≤ 1 rad/s, \|p\| ≤ 10 rad, variances ≤ 1 rad², pivots ≥ 10⁻²⁴ rad², domain ≤ 10⁶ s | `T_MAX`, `U_MAX`, `P_MAX`, `VAR_MAX`, `PIVOT_SQ_MIN`, `DOMAIN_MAX` |
| The ranks after a step of the response's test | 20 | `src/residual.rs`, `LAGS` |
| erfc: the series below 1, the continued fraction from 1, at a depth of 250 | within 2·10⁻¹⁶ (measured) | `src/tail.rs` |

## Bounds

- **Memory**: O(commands + measurements), allocated once per call — 104 bytes per measurement (the
  measurement prepared, its whitened and raw residuals) and 24 per step; the fixed arrays of at most
  18 unknowns (2.6 kB per 18×18 matrix) on the stack. Ten minutes at 10 Hz: about 0.6 MB.
- **Time**: one evaluation of the model costs O(measurements · 18² + steps); a call makes at most
  1 + 2·6·9 = 109 evaluations of the relaxed model and 2·200 iterations of Levenberg-Marquardt.
  Nothing scales with the product of the two series.
- **Measured** (2026-10-19, one core of an Intel Core Ultra 7 265H, release build): ten minutes at
  10 Hz, 6 001 measurements, take **0.29 s** with 76 commands (round trips held 8 s; 27 to 65
  iterations over 12 draws) and **0.30 s** with 1 191 (a random command every 0.5 s; 60 to 75
  iterations). Not measured on the Pi Zero 2 W yet; it runs once per calibration.

## Limits

- **The joint covariance is first order.** It is the inverse of the Fisher information, exact where
  the model is linear over the spread of the estimates. Along one direction per column — the lasting
  offset a step leaves, L + κτ, far narrower than each of its terms — the second order of the
  product κτ is of the order of that width: over 200 draws of the reference,
  the spread along it is 16 times (η) and 4.5 times (ξ) the variance returned. Each parameter's own
  σ holds (tested), and so does the joint law, cross terms included, at a tenth of the noise
  (tested), where the second order is a tenth of the width. A caller combining several parameters
  at the reference SNR should take the joint covariance for what it is.
- **A spring's detection is a profile.** κ is tested at the τ the start found (and again at the
  optimum when freed): the test is taken at the τ that fits best, so its false detections are above
  the nominal level — 8 times at 0.0027 (« The tests of detection »). Without a spring, κ may then
  land far from zero with a large σ (κ ≈ 1.3 ± 1.2 on one draw, τ held short, where κτ acts as a
  delay): compatible with zero, which is all it says.
- **Steps before the first measurement are refused** (`CommandChangeBeforeFirstMeasurement`), not
  modelled. Nothing sees such a step from its start, and the third review of #249 showed where that
  leads: a column stepped there and held at a command ≠ 0 is constant over the measured range, so
  only d + M·u is observable, yet its steps made it look excited — the gains fell to the pivot and
  the drift came out measured with M·u in it, 10⁴ σ from its truth, the residual white (it also
  ended, on other draws, in `NotConverged`). A record that starts after the commands began is
  given to the crate from the command in force at its first measurement on: that command is then
  taken as established, which is the caller's to know (a spring's tail still running is a residual
  the response to the steps may see).
- **`NotConverged` is met where a column's response is null or weak**: 43 of 400 draws with a null
  column, 4 of 100 with a column stepped at a thousandth of the reference (`tests/detection.rs`,
  which counts them), 2 of 20 at 10⁻⁴ (the corpus of #312); the search crawls along a delay and a
  spring that the noise alone shapes. None in the 1 000 draws of the reference, nor in the 800
  without a spring. The draws of `tests/regression.rs`, anywhere in what `validate` accepts, end in
  it 12 times in 300.
- **The model's hypotheses are its limits**: the first command established, no periodic error, no
  clipping, no backlash. Their effect on the residual is said, not modelled.

## What is proved, and by which test

The truth of the integration tests is built by `tests/common/mod.rs`: the position written from the
model's definition, a direct sum over the steps (not the crate's recursion), the noise drawn from
each measurement's covariance by a seeded SplitMix64. Its reference scenario: round trips 0 → +A →
0 → −A → 0 of 20″/s held 8 s on each column, M = [[1.02, 0.03], [−0.04, 0.97]], L = (0.35, 0.2) s,
(κ, τ) = (0.3, 1.0 s), (0.15, 2.0 s) on ξ rising and falling, (0.2, 1.5 s), (0.4, 0.7 s) on η,
d = (0.05, −0.03)″/s, measurements at 10 Hz ± 30 ms with 10 % lost and a 3 s gap, 0.3″ of noise
with a covariance of its own per measurement. Statistical bounds are drawn at 10⁻⁴ each (two-sided
normal 3.89; χ² quantiles by Wilson & Hilferty).

| Property | Test |
|---|---|
| The recursion is the direct sum, and its derivatives are the finite differences of it | `src/model.rs`, `the_march_is_the_direct_sum_and_its_derivatives` |
| The Cholesky factor, its solve and inverse; a collinear unknown is dropped, the later one in the order | `src/linalg.rs`, both tests |
| The upper tail of an even χ² matches the NIST tables; erfc matches its values on both sides of the switch, to 10⁻¹³; the tails of χ²₁ and of the two-sided normal are the same law | `src/tail.rs`, its three tests |
| The response to the steps passes noise and sees a ringing after the steps | `src/residual.rs`, `the_response_to_the_steps_sees_what_follows_them` |
| Every parameter recovered within 4σ on a draw, the response to the steps not rejected at 1 %, χ² within its law | `tests/identification.rs`, `a_draw_returns_every_parameter_within_its_uncertainty` |
| Over 100 draws, each parameter's normalised error has mean 0 and variance 1; the normalised χ² has mean 0 | `over_many_draws_each_normalised_error_follows_its_law` |
| Where the model is linear over the spread (a tenth of the noise), the joint law, cross terms included: over 100 draws, the error whitened by the covariance returned has the identity for mean of w wᵀ — each diagonal entry within its χ², each of the 120 cross terms within 4.42/√100. (A distance eᵀC⁻¹e would not do: its expectation is the same for C and for its diagonal.) A covariance reduced to its diagonal fails it | `where_the_model_is_linear_over_the_spread_the_joint_law_holds` |
| The same input gives the same result, bit for bit | `the_same_input_gives_the_same_result_bit_for_bit` |
| No spring: κ compatible with 0, τ `SpringNotDetected` with the statistic that decided (at τ held, p above the level), the rest within 4σ, the response to the steps not rejected at 1 % | `tests/identifiability.rs`, `without_a_spring_…` |
| One direction only: `NoStepInDirection`, its spring's test not played (`None`), the other's detecting; the rest within 4σ | `a_direction_never_stepped_is_not_identifiable` |
| A column held at a constant ≠ 0: `NoStepOnColumn`, d `DriftConfoundedWithCommand`; at zero, d measured, nothing tested on that column, the other detected on its two gains | `a_column_held_constant_…`, `a_column_held_at_zero_…` |
| A column stepped too weakly: `ColumnResponseNotDetected`, with its χ² of 2 degrees and a p above the level | `a_column_stepped_too_weakly_is_not_detected` |
| A step seen by one measurement: its spring `NoInformation`, its test not played | `a_step_seen_by_a_single_measurement_…` |
| τ or L outside the domain: `TimeConstantAtDomainEdge` (κ too), `DelayAtDomainEdge`; the response to the steps' p under 10⁻⁶ | `time_constants_outside_the_domain_…`, `delays_outside_the_domain_…` |
| Commands after the last measurement excite nothing | `commands_after_the_last_measurement_excite_nothing` |
| A resonance the model does not contain (7.8 σ) gives the response to the steps a p under 10⁻⁶; the same draw without it is not rejected at 1 % | `tests/unmodelled.rs`, `a_resonance_of_the_response_is_seen_by_the_response_to_the_steps` |
| At the edge of the test (3.9 σ), a rejection at 1 % on a majority of 50 draws (its power, 0.79) | `a_resonance_at_the_edge_of_the_test_is_seen_on_most_draws` |
| Under the model, over 1 000 draws of the reference fixed in advance, the response to the steps rejects at most n·α plus 3.72 binomial σ at α = 1, 5 and 10 % (its law: « The residual ») | `tests/step_response.rs` |
| With a null column (400 draws): the false detections at the default within 3.89 σ of the 8.7 % written, the `NotConverged` of the 10.75 %; at 10⁻⁴ fewer, and each a detection at the default, the fit and the statistic the same bit for bit; every verdict the statistic returned | `tests/detection.rs`, `a_null_column_…` |
| Without springs (400 draws, 1 600 springs): the false detections at the default within 3.89 σ of the 2.2 % written, none `NotConverged`; at 10⁻⁴ fewer; τ `SpringNotDetected` exactly when the p returned is above the level | `without_springs_…` |
| A weak column (10⁻³ of the reference) detected at the 93 % written, weak springs (κ = 0.02) at the 80.5 % | `a_weak_column_response_…`, `a_weak_spring_…` |
| Nothing returned as measured is not finite, its covariance neither, on 300 inputs drawn anywhere in what `validate` accepts (spacings from 10⁻⁶ to 10 s, the first measurement before the second command, σ from 10⁻¹⁰ to 0.8 rad, correlations to 0.99, domains from 10⁻³⁰⁰ s); none panics. Without the last guard it fails | `tests/regression.rs`, `on_any_accepted_input_nothing_measured_is_not_finite` |
| The input of the second review of #249 (κ came out 1.1·10¹⁵⁰ ± ∞): its commands all change before its first measurement, and it is refused. A column whose gains carry no information measuring nothing of its delay and springs is held, within the contract, by the draws above | `the_input_of_the_second_review_is_refused` |
| Every invalid input refused by its error: no command, too few measurements, dates not increasing, NaN and infinities in every field, a covariance not positive definite, out of range, before the first command, an invalid domain, a level outside (0, 1) | `tests/invalid.rs` |
| The scenario of the third review of #249 — ξ stepped before the measurements and held at 20″/s — is refused (the drift came out measured 18 000 σ from its truth); the same record given from the command in force at its first measurement returns the drift `DriftConfoundedWithCommand` | `a_command_changed_before_the_first_measurement_is_refused` |

Run them from `4_Firmware/`: `cargo test --locked -p cyclops-actuator`. The statistical tests draw
in parallel over the machine's cores (`common::per_seed`; each draw a pure function of its seed, the
result does not depend on the sharing). In the debug build on 12 cores of an Intel Core Ultra 7
265H, about 2 minutes: `tests/detection.rs` (2 400 draws) 57 s, `tests/step_response.rs` (1 000)
44 s, `tests/identification.rs` 29 s.
