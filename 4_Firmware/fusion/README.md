# cyclops-fusion — the fusion of the absolute and the relative aim

**Date** : 2026-10-19
**Dernière révision** : 2026-10-19 (#245, the first version)
**Statut** : actif — a brick of the core (ring 0); no process calls it yet
**Référencé par** : `CLAUDE.md` (§ Harness), `4_Firmware/Cargo.toml`

Each frame of the camera gives a **relative** aim r_k — the held point's displacement, registered
against a fixed reference of stars, almost always — and sometimes an **absolute** one a_k, a plate
solution of the same frame, so at the same date. Their difference `a_k − r_k = b` is the bias
between the relative reference and the sky: it does not depend on the mount's motion nor on the
latency, and it is slow (the distortion seen by stars that turn on the sensor and changes with
the temperature, the differential refraction, the set of stars that changes). This crate keeps
the estimate b̂ and returns, for each frame, the **fused aim `r_k + b̂`** with its covariance: the
only aim the holding filter (`estim`, another brick) receives. Its matter: the workshop's
`syntheses/2026-10-18-modele-boucle-fermee.md` § 2, point 4, and its revision of 2026-10-19; annex
C § 3.1; annex B § 2.3; annex E § 2.3.

- [What it does, and does not](#what-it-does-and-does-not)
- [Inputs and outputs](#inputs-and-outputs)
- [The fusion](#the-fusion)
- [The guards, and the rule that designates the faulty way](#the-guards-and-the-rule-that-designates-the-faulty-way)
- [The change of reference](#the-change-of-reference)
- [The fallback](#the-fallback)
- [The limits](#the-limits)
- [Bounded](#bounded)
- [What is proved, and by which test](#what-is-proved-and-by-which-test)

## What it does, and does not

`Fusion` holds b̂, its covariance, the last aim it returned, the run of disagreements of the
guards, and whether the relative is designated faulty. Three calls:

- `Fusion::new(Config)`: a fusion with no b̂ yet;
- `frame(relative, absolute)`: one frame — a relative, an absolute, or both at the same date —
  returns its `Aim`, or the `Error` that refuses it;
- `rereference(anchor)`: ring 2 changed the relative reference; the new one is anchored on the last
  aim returned;

and `bias()` reads b̂.

It is pure and deterministic: the dates are arguments, no clock, no I/O, no thread, no global
state, no randomness — the same calls give the same results, bit for bit, on one platform (across
platforms, the C library's `exp` may differ in its last bit). It is total: every input gives a
result or a typed `Error`, never a panic, and **a refused input leaves the fusion exactly as it
was**.

It does not:
- register, solve, or choose when to change the reference: the relative, the absolute and the
  decision to change the reference are ring 2's (the registration is `register`, another brick);
- filter the aim: the holding filter (`estim`) does, on the aims this crate returns. It does not
  predict, nor date anything other than the frame;
- know the target: the deviation `e_k = target − (r_k + b̂)` is the caller's subtraction;
- use the latency of the absolute: it returns it with the absolute in fallback, for the filter;
- see an aberrant relative between two absolutes: alone, a relative has nothing to be compared
  with here (the holding filter's innovation guards it);
- convert units: radians and seconds in, radians and seconds out.

## Inputs and outputs

The positions are in the tangent plane (ξ, η), in **rad**; their covariances 2×2 in **rad²**, each
finite, **exactly** symmetric (`c[0][1] == c[1][0]`: a caller that rounds it asymmetrically
symmetrizes it, `(C + Cᵀ)/2`) and positive definite in floating point (the pivots of its Cholesky
factorization strictly positive). The dates are in **s**, on the clock of the commands, any origin.

| `Config` | Unit | Domain | |
|---|---|---|---|
| `time_constant` | s | finite, > 0 | `T_b`, 30 to 100 s in annex C § 3.1 |
| `drift_density` | rad²/s | finite, ≥ 0 | `q_b`, the density of the random walk of b, per axis |
| `gate` | — | finite, > 0 | `k`, the Mahalanobis distance of a disagreement |
| `confirmations` | — | ≥ 2 | `N`, the disagreements that designate the relative |

| `frame` | Unit | |
|---|---|---|
| `relative: Option<&Measure>` | s, rad, rad² | `{ date, position, covariance }` |
| `absolute: Option<&Absolute>` | s, rad, rad², s | `{ measure, latency }`, latency finite ≥ 0; with a relative, the same `date`, bit for bit |
| → `Aim` | s, rad, rad² | `{ date, position, covariance, source, verdict }` |

`source` is `Fused` (`r_k + b̂`) or `Absolute { latency }` (the absolute alone, available `latency`
seconds after its date). `verdict` says what the fusion did with the frame:

| `Verdict` | The frame | The aim | b̂ |
|---|---|---|---|
| `Relative` | a relative alone | `r + b̂`, `Σ_r + P(t)` | kept |
| `Anchored` | the first pair, no b̂ yet | `a`, `Σ_a` (it is `r + b̂`), fused | `a − r`, `Σ_a + Σ_r` |
| `Agreed { distance }` | a pair within the gate | `r + b̂⁺` | updated |
| `AbsoluteRejected { distance }` | a pair beyond it, the absolute blamed | `r + b̂`, `Σ_r + P(t)` | kept |
| `RelativeFaulty { distance }` | the N-th consistent disagreement | the absolute alone | kept |
| `Fallback` | no usable relative | the absolute alone, `Σ_a` | kept |

`distance` is the Mahalanobis distance of the pair, dimensionless. `P(t) = P + q_b·(t − t_b)·I` is
the covariance of b̂ at the frame's date, `t_b` the date of its last update.

| `rereference` | Unit | |
|---|---|---|
| `anchor: &Measure` | s, rad, rad² | the last aim's frame, in the new reference, at the last aim's date; its covariance positive **semi**-definite (zero accepted) |

The errors (`Error`), each refusing the call without changing anything:

| Error | When |
|---|---|
| `TimeConstantOutOfDomain`, `DriftDensityOutOfDomain`, `GateOutOfDomain`, `ConfirmationsOutOfDomain` | a `Config` outside its domain |
| `EmptyFrame` | neither a relative nor an absolute |
| `NotFinite { input }` | a date or a position NaN or infinite |
| `CovarianceNotFinite { input }`, `NotSymmetric { input }`, `NotPositiveDefinite { input }` | a covariance refused (`input`: relative, absolute, anchor) |
| `LatencyOutOfDomain` | a latency negative, NaN or infinite |
| `DateMismatch { relative, absolute }` | a pair of two dates: not one frame |
| `DateNotIncreasing { previous, date }` | a frame not later than the last aim returned |
| `NotAnchored` | a relative alone with no b̂ yet |
| `RelativeFaulty` | a relative alone while it is designated faulty |
| `NoAimToAnchor` | a change of reference before any aim |
| `AnchorNotLastFrame { last, anchor }` | an anchor at another date than the last aim |
| `NotRepresentable` | a computed sum overflows, or loses its definiteness to rounding |

## The fusion

**A complementary filter of time constant `T_b`, its covariance propagated exactly.** At a pair
(a, r) at the date t, Δt after the last update of b̂:

```
P⁻  = P + q_b·Δt·I                    the covariance of b̂ at t
ν   = a − r − b̂                       the innovation;  S = P⁻ + Σ_a + Σ_r
α   = 1 − e^(−Δt/T_b)                 (and 1 − α = e^(−Δt/T_b), each on its own side)
b̂⁺  = b̂ + α·ν
P⁺  = (1−α)²·P⁻ + α²·(Σ_a + Σ_r)      b̂⁺ − b = (1−α)(b̂ − b) + α(n_a − n_r)
aim = r + b̂⁺,  Σ = (1−α)²·(Σ_r + P⁻) + α²·Σ_a      r + b̂⁺ − aim = (1−α)(n_r + b̂ − b) + α·n_a
```

A frame without an absolute returns `r + b̂` of covariance `Σ_r + P(t)`, and does not touch b̂. The
first pair, with no b̂, is the limit Δt → ∞ (α = 1): b̂ = a − r, P = Σ_a + Σ_r, and the aim is a.

**Why this form, and not a Kalman filter on b.** The matter names the filter
(`b̂ ← b̂ + α(a_k − r_k − b̂)`) and its tuning, a time constant of 30 to 100 s. A Kalman filter
would make the time constant a consequence of `q_b` and of each Σ_a, which vary from 1 to 5″ —
not a setting. Here `T_b` is the setting: **the gain is time, not a count of pairs**, so the
filter's memory is `T_b` seconds whatever the cadence of the absolutes, and after a gap the first
pair weighs what the time elapsed gives it. `q_b` does not touch the gain: it is what keeps the
covariance honest between the updates. For a gain that does not depend on the data, the Joseph
form above is exact: if b is a random walk of density `q_b` and the noises are those the inputs
declare, every error the crate reports a covariance for is Gaussian of that covariance. The price
is the optimality: a Kalman filter would weigh a 1″ solution more than a 5″ one; this filter
weighs them alike, and reports the covariance that results.

**What the time constant gives** (the step and the ramp of the tests): a step of b is followed as
`e^(−t/T_b)`; a ramp of rate v with a lag `v·Δt/(e^(Δt/T_b) − 1) ≈ v·(T_b − Δt/2)` — 0.6″ for
0.01″/s at T_b = 60 s. A deterministic drift is thus a lag outside the covariance, unless `q_b`
covers it. In the tests' sky (σ_a ≈ 2″, σ_r ≈ 0.2″, absolutes at 1 Hz, T_b = 60 s, b drifting
0.3″ a minute), b̂ is known to about 0.3″ per axis: in the steady state of pairs every Δt,
`P = α·R/(2 − α) + (1 − α)²·q_b·Δt/(α(2 − α))`, R = Σ_a + Σ_r.

## The guards, and the rule that designates the faulty way

At a pair, the Mahalanobis distance `d = √(νᵀS⁻¹ν)` (through the Cholesky factor of S: no
determinant to overflow). Under a consistent fusion d² is χ²(2), and `d > k` has the probability
`e^(−k²/2)`: 1.1 % at k = 3, 3.4·10⁻⁴ at 4, 3.7·10⁻⁶ at 5. A pair beyond the gate **enters b̂
in no case**: one of its two ways is faulty.

**Which one.** One frame cannot tell: `a − r − b̂` is all it has, and either term may be wrong. The
history can:
- a plate solution stands alone, solved anew on each frame: its gross errors (a false match, a bad
  extraction) are **isolated**;
- a registration is made against a fixed reference: when it goes wrong (the reference shifted
  against the stars, a mismatch, a shock) it **stays** wrong, frame after frame, by the same
  amount.

So:
1. a disagreeing pair is first blamed on the **absolute** (`AbsoluteRejected`): the aim is `r + b̂`
   as it was;
2. the disagreeing pairs that follow each other form a run, as long as each candidate `a − r` is
   within the gate of the run's first, under the sum of their covariances and of the drift between
   them; a candidate that is not starts a new run;
3. at the N-th pair of a run the **relative** is designated (`RelativeFaulty`): the absolutes agree
   with each other on another bias, the reference has moved. The aim of that frame is the absolute
   alone. From then on the relative is ignored — a relative alone is refused (`RelativeFaulty`), a
   pair returns its absolute alone (`Fallback`) — until ring 2 changes the reference;
4. a pair that agrees with b̂ ends the run; so does a change of reference.

What it costs: an aberrant registration is not seen before the next absolute, and is designated
only at the N-th one — N seconds at 1 Hz, during which the frames are fused with the faulty
relative (only the pairs are corrected, rejected rather than fused). An absolute wrong the same way
N times in a row would be taken for a moved reference.

## The change of reference

Ring 2 changes the relative reference on a rotation beyond its threshold, a loss of stars, or a
relative designated faulty. It passes the **anchor**: the position, in the new reference, of the
frame of the last aim returned, at its date. The new b̂ is `last aim − anchor`: the last aim,
re-expressed in the new reference, is unchanged, and the next fused aim `r' + b̂` is continuous
with it — **the deviation the filter receives does not jump**, by construction; what the reference
change moved is absorbed in b̂ (annex C § 3.1). This is the brief's arbitration over annex B § 2.3,
which reopened b̂ « in large covariance » and reset it from `a − r` — a jump of the size of the
absolute's noise, at the next absolute.

The new covariance is `Σ_last + Σ_anchor`, which assumes the anchor's error independent of the last
aim's. That is exact when the last frame is measured against a new reference made of other frames
(the tests' case). When the new reference **is** the last frame (anchor 0, covariance 0), the
frame's own registration noise is common to both references:
- after a fused aim, it cancels: the true covariance of b̂ is `P⁻`, and `Σ_last = Σ_r + P⁻`
  overstates it by Σ_r (pessimistic);
- after an absolute alone, it is missing: the true covariance is `Σ_a + Σ_r`, and `Σ_last = Σ_a`
  understates it by Σ_r — 1 % with the matter's σ_r ≈ 0.2″ and σ_a ≈ 2″.

The crate does not know how ring 2 made its reference, and does not guess.

## The fallback

Without a usable relative — none on the frame, or one designated faulty — the aim is **the absolute
alone**: its position, its covariance, its date, `Source::Absolute { latency }`, `Verdict::Fallback`.
b̂ does not move while the relative is lost; its covariance grows with `q_b·(t − t_b)`. When the
relative comes back:
- on the same reference, `r + b̂` with b̂ as it was, its covariance grown by the whole gap: the
  step from the last absolute to it is within their two covariances;
- on a new reference, ring 2 anchors it on the last absolute (`rereference`), and the next fused
  aim is continuous with that absolute.

At the start, before any pair, a relative alone is refused (`NotAnchored`): the first pair anchors
b̂, or an absolute alone then a change of reference does.

## The limits

- **The model of b is a random walk.** The covariance is honest when b drifts as declared; a
  deterministic drift faster than `q_b` covers shows as a lag (`v·T_b`), outside the covariance,
  which the gate may then reject. Choosing `q_b` is ring 2's, from the measured drift of b.
- **The first pair is not guarded**: there is nothing to compare it with. Ring 2 starts on a
  solution it trusts, or changes the reference again.
- **The equal weight of the absolutes** (above): a poor solution counts as much as a good one in
  b̂, its covariance reported as such.
- **The dates of a pair must be equal bit for bit**: they are one frame's date. Two clocks that
  round differently are refused, not reconciled.
- **The anchor's independence** (the change of reference, above).
- **An aberrant relative between two absolutes** is invisible here.

## Bounded

A `Fusion` is a few dozen scalars, fixed at construction; no call allocates, and each is a fixed
number of operations (a few dozen floating-point operations, one `exp`, one `exp_m1`, one or two
square roots).

## What is proved, and by which test

The randomness is SplitMix64 and Box-Muller, seeded (`tests/common/mod.rs`). The simulated sky:
a frame every 0.1 s, an absolute every 10 frames, the mount moving (a sine of 30″ and 5″/min), b a
random walk of 0.3″ per minute from (400″, −250″), σ_r ≈ 0.2″ and σ_a ≈ 2″, each correlated and
anisotropic. A normalized error is taken **once per seed**, so that the samples are independent;
over M seeds, its mean is accepted within `4·2/√M` of 2 and its rate above the 95 % quantile of
χ²(2) within `4·√(0.05·0.95/M)` of 5 % — a false failure of probability 6·10⁻⁵ per check. On two sets
of 10 000 seeds, outside the suite, the eight means of the drift test were 1.98 to 2.02 (the
standard deviation of such a mean is 0.02).

| Property | Test |
|---|---|
| A step of b decays as `e^(−t/T_b)`, the pairs at irregular dates, within 10⁻⁹ of the step | `drift::a_step_of_the_bias_decays_with_its_time_constant_at_irregular_dates` |
| A ramp is followed with the lag `v·Δt/(e^(Δt/T_b) − 1)`, within 10⁻⁹ | `drift::a_ramp_of_the_bias_is_followed_with_the_lag_of_its_time_constant` |
| A relative alone returns `r + b̂`, `Σ_r + P + q_b·Δt·I`, b̂ untouched | `drift::a_relative_alone_carries_the_bias_without_updating_it` |
| A drifting bias is tracked within its covariance: b̂ against b, the pair's d², the fused aims with and without an absolute follow χ²(2), 1 000 seeds | `drift::a_drifting_bias_is_tracked_within_its_covariance_over_many_seeds` |
| That law is not blind: a fusion that declares no drift fails it | `drift::the_law_rejects_a_fusion_that_ignores_the_drift` |
| An aberrant solution (30″) is rejected, blamed on the absolute, and every output after it is bit for bit that of the same frame without its absolute | `guards::an_aberrant_solution_is_rejected_and_leaves_the_bias_as_if_it_had_not_come` |
| Ten aberrations in a row that disagree with each other are all blamed on the absolute | `guards::isolated_aberrations_are_always_blamed_on_the_absolute` |
| A registration wrong by 20″ is designated at the N-th pair, b̂ never moved; the relative is then ignored; anchored again, the fusion is right | `guards::an_aberrant_registration_is_designated_after_n_consistent_disagreements` |
| The distance of a pair crosses k = 2 and 3 at `e^(−k²/2)`, and d² follows χ²(2), 4 000 seeds | `guards::the_distance_of_a_pair_crosses_k_at_the_rate_of_its_law` |
| The gate is the tunable threshold: a pair at a distance of 2.5 agrees with k = 2.51 and 3, is rejected by 2 and 2.49 | `guards::the_gate_is_the_tunable_threshold_of_the_distance` |
| Without noise, a change of reference keeps the last aim to the rounding and the next ones at the truth within 10⁻¹⁵ rad; without the change they jump by its 1 000″ | `reference::the_aim_is_continuous_across_a_change_of_reference_without_noise` |
| With noise, the aims before and after the change, after the next pair, and the step across it follow their χ²(2), 1 000 seeds | `reference::the_aim_is_continuous_across_a_change_of_reference_over_many_seeds` |
| Without a relative, the absolute itself, marked, with its latency | `fallback::without_a_relative_the_absolute_alone_is_returned_with_its_latency` |
| A relative before any b̂ is refused; anchored on an absolute, it is fused | `fallback::a_relative_before_any_anchor_is_refused_then_anchored_on_an_absolute` |
| The relative lost 60 s then back on the same reference: the last fallback, the first fused aim and the step between them follow χ²(2), 1 000 seeds | `fallback::the_relative_lost_then_back_returns_without_a_jump` |
| The same, back on a new reference anchored on the last absolute | `fallback::the_relative_back_on_a_new_reference_returns_without_a_jump` |
| Two identical runs through every verdict, a change of reference and a copy taken midway are identical bit for bit | `determinism::two_identical_runs_are_identical_bit_for_bit` |
| A `Config` outside its domain is refused, its edges accepted | `invalid::a_config_outside_its_domain_is_refused` |
| NaN and infinities in dates, positions, covariances, latencies, and a negative latency are refused, the state unchanged | `invalid::not_finite_inputs_are_refused` |
| Covariances not symmetric, not positive definite (semi-definite for an anchor) are refused | `invalid::covariances_not_symmetric_or_not_positive_definite_are_refused` |
| An empty frame, a pair of two dates, a date not increasing are refused, and do not advance the date | `invalid::a_frame_must_be_one_frame_and_later_than_the_last` |
| A relative before the anchor, a change of reference before any aim or at another date are refused | `invalid::the_order_of_the_calls_is_checked` |
| Every sum that overflows is refused | `invalid::quantities_that_overflow_are_refused` |
