# cyclops-law — the control law of the holding

**Date** : 2026-10-19
**Dernière révision** : 2026-10-19 (#275, the first version)
**Statut** : actif — a brick of the core (ring 0); no process calls it yet
**Référencé par** : `CLAUDE.md` (§ Harness), `4_Firmware/Cargo.toml`

```text
u = bound( limit_Δu( M̂⁻¹ [ DZ(ê(t_a))/T_c − d̂ − c·v̂_PE(t_a) ] ) )
```

The law that turns what the holding filter knows into a command for the board: a feedback on the
deviation through a dead zone, the integral action as a disturbance observer (−d̂), the
anticipation of the periodic error weighted by a confidence, the whole bounded in value and in
step and issued at its own cadence. Its matter: the workshop's
`syntheses/2026-10-18-modele-boucle-fermee.md` § 4 and its revision of 2026-10-19 (the
estimation and the command do not have the same cadence); annex C § 1.1, § 2.3, § 3.2, § 4; annex
E § 2.1. Its rules: the workshop's `plans/anneaux-noyau.md`.

- [What it does, and does not](#what-it-does-and-does-not)
- [The convention of the signs](#the-convention-of-the-signs)
- [The two frames](#the-two-frames)
- [Inputs and outputs](#inputs-and-outputs)
- [The parameters](#the-parameters)
- [The dead zone](#the-dead-zone)
- [The bounds, exactly](#the-bounds-exactly)
- [The limits](#the-limits)
- [Bounded, deterministic](#bounded-deterministic)
- [What is proved, and by which test](#what-is-proved-and-by-which-test)

## What it does, and does not

`Law` holds its bounds, the last command and its date — nothing else. Three calls:

- `Law::new(Bounds)`: a law whose first step is bounded against a null command (the board carries
  no offset: the default);
- `Law::from_command(Bounds, initial)`: the same, against the offset the board already carries,
  which ring 2 reads back;
- `step(&Input)`: one call — a new `Command` when the period has elapsed since the last one (or at
  the first call), else `Wait { next }`; or the `Error` that refuses it;

and `last()` reads the last command and its date.

It does not:
- **estimate** anything: ê(t_a), d̂ and v̂_PE(t_a) are inputs, propagated to the instant the
  command will act by the holding filter (`estim`, another brick) and ring 2. It does not know
  t_a;
- **choose** its bounds, its period, T_c, the width of its dead zone, nor c: they are inputs or
  parameters, ring 2's (the bounds from the board and the measured step response, T_c from the
  wanted band, the width from the predicted axis velocity, c from the innovations);
- **judge** the conditioning of M̂: it returns it, and ring 2 decides (the clipping zone, the
  freeze). There is no threshold in the brick;
- **convert** units: rad, s and rad/s in and out. The conversion of u to ρ (dimensionless) and δ
  (″/s) for `:SXRr` and `:SXRd` is ring 2's, named there;
- hold anything between two commands: the board holds the last command; `Wait` says until when.

## The convention of the signs

[architecte, 2026-10-19] It decides whether the anticipation cancels the periodic error or
doubles it.

- **The deviation is the target minus the aim.** A mount that receives no command sees its
  deviation evolve as `ė = −(d + v_PE)`; under a command u the aim moves by `M·u` more:
  `ė = −(d + v_PE + M·u)` (annex C § 3.2).
- **ê(t_a)**, input: a deviation, target − aim, in that convention; the **total** deviation
  predicted at t_a, periodic error included.
- **d̂**, input: the drift, a velocity of the aim, on the side of d: `−d̂` cancels it.
- **v̂_PE(t_a)**, input: the velocity of the **aim** due to the periodic error, **on the same side
  as d** (annex C § 3.2): `−c·v̂_PE` cancels it. The formula of the synthesis § 4 and of annex C
  § 4.1 stands as written. `estim` (#274) returns it in this convention: in its own, z = e + p, it
  is −dp/dt, and ring 2 passes it as it is. With the other sign the anticipation doubles the error
  (`anticipation::the_anticipation_reduces_the_periodic_residual_by_the_computed_factor` holds it:
  16″ of residual instead of 1″).
- **u**, output: positive on a column moves the aim so that `M·u` is positive, which **decreases**
  a positive deviation. The feedback `ê/T_c` therefore has the sign of ê.

## The two frames

[architecte, 2026-10-19]

- **The bracket lives in the sky's tangent plane (ξ, η)**: ê in rad, d̂ and v̂_PE in rad/s.
- **u lives in the frame of the board's command**: the two columns (ρ, δ) of `:SXRr` and `:SXRd`,
  in rad/s — column 1 is ρ times the sidereal rate, column 2 is δ. The bounds are the board's facts
  in that frame (|ρ| ≤ 1, |δ| ≤ 15″/s; annex C § 4.1 and § 4.6), so they are **constant
  parameters** there; in (ξ, η) they would depend on δ.
- **M̂ maps the command's frame to the tangent plane**, in rad/s of sky per rad/s of command:
  `v_sky = M̂·u`, `M̂[i][j]` the response of sky axis i to column j. It is given at each call, is
  about `B = s·diag(cos δ, 1)` in EQ (annex C § 1.1), and turns with the geometry.
- **An ill-conditioned M̂ is not an error.** Near the pole in EQ, cos δ → 0: column 1's response
  collapses legitimately, the command asked grows, and the bound of value holds it. Only a M̂ not
  finite, or whose computed inverse is not finite, is refused. M̂ is scaled by its largest entry
  before it is inverted, so that a M̂ of tiny or huge entries is judged on its inverse, not on an
  underflowing determinant.

## Inputs and outputs

| `Input` | Unit | Domain | |
|---|---|---|---|
| `date` | s | finite, ≥ the last command's | on the clock of the commands, any origin |
| `deviation` | rad | finite | ê(t_a), (ξ, η) |
| `drift` | rad/s | finite | d̂, (ξ, η) |
| `periodic` | rad/s | finite | v̂_PE(t_a), (ξ, η) |
| `confidence` | — | [0, 1] | c; at 0 the anticipation is null, bit for bit |
| `response` | (rad/s)/(rad/s) | finite, inverse finite | M̂, row-major `[[ξ←col1, ξ←col2], [η←col1, η←col2]]` |
| `time_constant` | s | finite, > 0 | T_c |
| `dead_zone` | rad | finite, ≥ 0 | the zone's full width w |

| `Outcome` | |
|---|---|
| `Command(Command)` | a new command, now the last one |
| `Wait { next }` | the last command holds until `next`, in s; nothing changed |

| `Command` | Unit | |
|---|---|---|
| `date` | s | the input's |
| `command` | rad/s | u, (column 1, column 2) |
| `next` | s | `date + period`: the earliest next command |
| `value_bound` | — | per column: the bound of value held it |
| `step_bound` | — | per column: the bound of step held it (both may, when the two ends coincide) |
| `dead_zone` | — | ê was in the zone (w > 0, \|ê\| ≤ w/2): the feedback was null |
| `condition` | — | σ_max/σ_min of M̂, ≥ 1; +∞ only beyond the range of f64 |

The errors (`Error`), each refusing without changing anything:

| Error | When |
|---|---|
| `ValueBoundOutOfDomain`, `StepBoundOutOfDomain`, `PeriodOutOfDomain` | a bound not finite or not > 0 |
| `InitialCommandOutOfBounds` | the initial command not finite, or beyond the bound of value (the two bounds could not both hold from it) |
| `NotFinite { field }` | the date, ê, d̂, v̂_PE or M̂ NaN or infinite |
| `ConfidenceOutOfDomain` | c not in [0, 1] |
| `TimeConstantOutOfDomain` | T_c not finite or not > 0 |
| `DeadZoneOutOfDomain` | the width not finite or negative |
| `NotInvertible` | M̂'s computed inverse not finite (null, rank 1, or beyond f64) |
| `DateNotIncreasing { previous, date }` | a date before the last command's |
| `NotRepresentable` | the bracket, `M̂⁻¹·bracket` or the next date overflows |

The inputs are all checked at every call, a `Wait` included: an invalid input never passes
silently.

## The parameters

`Bounds`, fixed at construction, in the command's frame. Their values come from the measured step
response, not from this crate (synthesis, revision of 2026-10-19):

| `Bounds` | Unit | Domain | |
|---|---|---|---|
| `value` | rad/s, per column | finite, > 0 | `\|u[j]\| ≤ value[j]`; the board's: the sidereal rate on column 1, 15″/s on column 2 |
| `step` | rad/s, per column | finite, > 0 | `\|u[j] − u_previous[j]\| ≤ step[j]`: each command is a step of velocity for the board, which has no ramp (`applyTrackingRates` sets `fstep` at once) |
| `period` | s | finite, > 0 | no new command less than `period` after the last: the law commands at its own cadence, slower than the estimation's |

The initial command (`from_command`) is within `value`; `new` takes zero.

**Per column**, the bound of step as the bound of value: each column is a separate rate of the
board, a separate step for it.

**The period counts from the last command's date**, `next = date + period`: when the calls come at
the estimation's cadence, a command waits for the first call at or after `next`. Ring 2, which
knows its cadence, calls at the due dates if it wants a regular period.

## The dead zone

**Radial**: a disc of radius w/2 around ê = 0 in the tangent plane.

```text
DZ(ê) = 0                       if |ê| ≤ w/2
DZ(ê) = ê · (|ê| − w/2) / |ê|   otherwise
```

Radial rather than per component, because ξ and η are not the axes of anything mechanical: the
zone must not depend on how the tangent plane is turned. It is continuous: ê is shrunk by w/2
along itself, no step at the edge. At w = 0 it is ê itself, bit for bit. **It acts on the
feedback alone**: −d̂ and −c·v̂_PE pass whole, in the zone or out of it. Its width is an input of
each call: ring 2 widens it as the predicted axis velocity approaches zero (annex C § 4.1).

## The bounds, exactly

The command is the raw `M̂⁻¹·bracket` clamped, per column, to `[max(−value, u_prev − step),
min(value, u_prev + step)]` — the formula's `bound(limit_Δu(·))`, which is that intersection
since the previous command is within the bound of value. **They hold exactly in floating point,
not only in the reals**: `u_prev + step`, rounded, can be more than `step` from `u_prev`
(`0.1 + 0.2`); the end is then stepped down to the largest float that holds (two ulps at most). A
column held by a bound is flagged: by the bound of value when the value's end is the nearer, by
the step's when it is, by both when they coincide.

## The limits

- **t_a is the caller's.** The law uses ê(t_a) and v̂_PE(t_a) as given. The tests hand it, as
  v̂_PE, the mean estimated velocity over the hold of the command — what a propagation to the
  hold gives.
- **The type 2 is d̂'s**: the law is type 2 if d̂ converges to the velocity the mount actually
  has under its command (`d + (M − M̂)·u`, what an observer that knows M̂·u learns). The tests'
  observer does; `estim` must.
- **A saturation leaves the observer's lag**: d̂ learns `(M − M̂)·u` at the bound, and unlearns
  it on the way back. The overshoot that follows is bounded by the calculation of `bounds`; the
  law does not freeze anything itself (ring 2 freezes the learning in the clipping zone).
- **The dead zone does not stop drifting inside**: the feedback is null there, and only −d̂ holds
  e. With noise, e hovers within the zone plus the noise's tolerance (`type2`).
- **NaN is impossible past the checks; +∞ is refused** wherever it would appear (`NotRepresentable`),
  never saturated on: a non-finite raw command has no direction to saturate in.

## Bounded, deterministic

A `Law` is eight scalars and a flag (`Copy`); `step` allocates nothing and runs a fixed number of
operations (the pull-back of a bound's end, two iterations at most). Pure: the dates are arguments,
no clock, no I/O, no thread, no global state, no randomness. The computation uses only `+ − × ÷`
and `sqrt` (the norm of ê is scaled by hand, not the C library's `hypot`), all correctly rounded
by IEEE 754, and Rust does not contract them into FMAs: the same calls give the same bits on every
platform. A refused call leaves the law exactly as it was.

## What is proved, and by which test

**The loop of the tests** (`tests/common/mod.rs`): a mount `ė = −(d + v_PE + M·u)`, M = M̂ with
gains of +3 % and −2 % on its columns then turned by 2°, M̂ = diag(cos 40°, 1); d = (0.5, −0.3)″/s;
the periodic error two harmonics of a shaft of period 40 s (20″ and 8″ on ξ, 2″ on η), integrated
exactly; a white Gaussian noise of σ = 0.3″ per axis, at 8 Hz (h = 0.125 s), seeded (SplitMix64,
Box-Muller); the tests' own observer, an α-β per axis (α = 0.5, β = 0.01) that knows M̂·u and
v̂_PE, its v̂_PE drawn from the true one with an error of amplitude and phase; T_c = 2 s; the
board's bounds of value. No dependency on `estim`.

**The tolerances are computed, not tuned**: with no bound binding and no dead zone, the loop at a
command period of h is linear and time-invariant. The tests solve it in the z-domain
(`common::solve`: the mount's equation, the observer's two and the law's, written there
independently of the crate) for the complex amplitude of every signal under a line of the periodic
error or the noise; from it the periodic steady states, the noise's density at any frequency and
its stationary σ (the trapezoid on 4 096 points of the unit circle), the ℓ1 gain from an offset of
the law's deviation (a dead zone is one), and the observer's error recursion after a step of
velocity (L = 6.6 s). The solve matches the simulation: a run started in its computed steady state
is that steady state within 10⁻¹⁵ rad, sample by sample (in the suite); the computed σ of e,
0.066″, was the empirical one of 200 000 samples within 0.2 % (measured once, outside the suite).

| Property | Test | Margin when written |
|---|---|---|
| Without noise, a constant drift leaves no trail: \|e\| ≤ 10⁻¹⁵ rad after 300 s; the same loop with d̂ withheld ends on its computed trail `−T_c·M̂·M⁻¹·d` within 10⁻⁹ | `type2::a_constant_drift_leaves_no_trailing_error_without_noise` | |
| With noise, the mean of e over 1 000 s is 0 within `4.5·√(S(0)/N)`, S(0) = σ² computed (the loop's DC transfer from the noise is −I) | `type2::a_constant_drift_leaves_no_trailing_error_within_the_noise` | 0.002″ and 0.004″ for 0.015″ |
| With a dead zone of 2″, without noise, \|e\| ≤ w/2 + 10⁻¹⁵ rad over an hour | `type2::with_a_dead_zone_the_deviation_stays_within_its_half_width_without_noise` | |
| With the zone and the noise, `\|e_i\| ≤ Σ_j ‖g_ij‖₁·w/2 + 6σ_e,i` over an hour and over its first and last quarters (`DZ(ê) = ê − o`, \|o\| ≤ w/2: the linear loop plus a bounded offset) | `type2::with_a_dead_zone_the_deviation_stays_within_its_half_width_plus_the_noise` | 0.56″ and 0.40″ for 1.43″ and 1.42″ |
| The loop is its computed periodic steady state at c = 0 and c = 1, within 10⁻¹⁵ rad | `anticipation::the_loop_is_its_computed_steady_state` | |
| The anticipation anticipates: each demodulated residual within 4 rms of its computed noise of the computed one; the factor `R₁/R₀` is the computed 0.133 (1.06″ against 7.95″), the measured one under `(R̂₁ + T)/(R̂₀ − T)`; with v̂_PE's sign inverted the residual is the computed 16.0″, which the check of c = 1 would refuse | `anticipation::the_anticipation_reduces_the_periodic_residual_by_the_computed_factor` | 0.03″ per component |
| On 20 000 random calls (about 30 % of them with `u_prev ± step` rounded past the step, counted) the bounds hold exactly in floating point, a held column is at its bound, a free one is the formula within 10⁻¹³ | `bounds::the_bounds_are_held_exactly` | |
| Under 300″ and −200″ of error with the noise: the command saturates exactly at its bound, every step from the null initial command holds, the overshoot is under `L·D_i + 6σ_e,i` (`D_i` the variation of `(M − M̂)·u` from the bound to the rest), and e is back within 6σ_e,i after 200 s | `bounds::a_large_error_saturates_within_its_steps_and_returns_without_overshoot` | 0.17″ and 0.58″ for 6.2″ and 5.3″ (the windup term is a bound for a step of velocity, pessimistic for the ramp it is) |
| The first step is bounded against the initial command, given or null by default | `bounds::the_first_step_is_bounded_against_the_initial_command` | |
| In the zone (its centre, 1 000 points, its edge) no feedback: the command is `M̂⁻¹(−d̂ − c·v̂_PE)`, the same bits, flagged | `dead_zone::an_error_in_the_zone_gives_no_feedback_but_the_drift_and_the_anticipation_pass` | |
| Out of it, ê shrunk radially by w/2; (0.4w, 0.4w) is out: a disc, not a square | `dead_zone::outside_the_zone_the_feedback_is_shrunk_radially` | |
| At w = 0, no zone: ê/T_c | `dead_zone::a_null_width_is_no_zone` | |
| At c = 0 any v̂_PE gives the bits of v̂_PE = 0; c = 0.5 is the mean of c = 0 and 1 | `confidence::at_c_0_the_anticipation_is_null_and_c_weighs_it_linearly` | |
| c falling from 1 to 0: each step within its bound, flagged, until c = 0's command, reached in `⌈\|Δ\|/step⌉` commands, bit for bit | `confidence::when_c_falls_to_0_the_anticipation_leaves_within_the_step_bound` | |
| No command before `last + period`, a `Wait` saying when; a late call; a date going back refused, the law unchanged | `period::no_new_command_before_its_period` | |
| Estimating at 8 Hz and commanding at 1 Hz: commands only at the whole seconds, held between; the type 2 holds (10⁻¹⁵ rad) | `period::the_loop_commands_at_its_own_cadence_and_holds_the_type_2` | |
| cos δ = 10⁻³: no error, column 1 held at the sidereal rate, conditioning 10³ | `response::a_nearly_singular_response_is_accepted_and_held_by_the_bound_of_value` | |
| The conditioning is s₁/s₂ on 1 000 matrices of known singular values, within 10⁻⁹ | `response::the_conditioning_is_the_ratio_of_the_singular_values` | |
| Null, rank 1, inverse beyond f64 refused (`NotInvertible`); NaN, ±∞ refused (`NotFinite`); entries of 10⁻³⁰⁰ and 10³⁰⁰ and a matrix singular to 2⁻⁵² accepted | `response::only_a_response_without_a_finite_inverse_is_refused` | |
| Two runs through every flag, a wait and a fall of c are identical bit for bit; a copy taken midway continues identically | `determinism::two_identical_runs_are_identical_bit_for_bit` | |
| Bounds, period, initial command out of their domain refused, their edges accepted | `invalid::bounds_out_of_their_domain_are_refused` | |
| NaN and ±∞ in every input refused, the field named, the law unchanged | `invalid::inputs_not_finite_are_refused` | |
| c, T_c, the width out of their domain refused, their edges accepted | `invalid::parameters_out_of_their_domain_are_refused` | |
| A date going back refused; the bracket, `M̂⁻¹·bracket` and the next date overflowing refused | `invalid::dates_going_back_and_overflows_are_refused` | |
| Every error says why, each its own | `invalid::every_error_says_why` | |

By hand, when written: inverting the sign of `c·v̂_PE`, cutting −d̂ or the anticipation in the zone,
dropping the coupling of M̂⁻¹, halving the period, or dropping the pull-back of the step's end each
fails the suite. A zone that cuts −d̂ does not fail `type2` (out of the zone the whole law acts
again, e chatters on the edge without trailing): `dead_zone` catches it.
