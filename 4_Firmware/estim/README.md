# cyclops-estim — the hold filter

**Date** : 2026-10-19
**Dernière révision** : 2026-10-19 (#274, the crate)
**Statut** : actif — a brick of the kernel (ring 0); no process wires it yet
**Référencé par** : `CLAUDE.md` (§ Harness), `4_Firmware/Cargo.toml`
**Dérivé de** : the workshop's `plans/anneaux-noyau.md` (the rules of the kernel);
`syntheses/2026-10-18-modele-boucle-fermee.md` (revision of 2026-10-19) § 3 (the hold filter, « Les
raies trouvées entrent dans le filtre », « Ce que Cyclops ne reconstruit pas ») and § 4 (the law
this filter feeds, the propagation to the instant of action); its annex C § 3.1 and § 3.2 (the
minimal state, mixed cadences, rejection, freezing) and annex D (the state model of Ekos's
HarmonicGuider); `4_Firmware/actuator/README.md` (#232, the spring's convention) and
`4_Firmware/pec/README.md` (#231, k in cycles per motor turn)

Cyclops holds a target by commanding the mount in velocity. This crate is the **filter** between
the measurements and the law: from the measured gaps, the commands applied and the motor shafts'
measured angles, it estimates the gap, the drift and the lines of the periodic error, and it
propagates them to the instant t_a at which the next command will act, which is what the law takes.

It does **not**: identify the mount's response (that is `actuator`; here M, the delays and the
springs are given), search for the lines (`pec`; here their k are given), compute the command
(`law`), fuse the absolute and the relative measurements (`fusion`), judge the filter's consistency
over time (`stats`), nor decide anything about validity: the domain of what is learnt, the
footprint and the shadow mode (synthesis § 3, « Les gardes de ce qui est appris ») are ring 2's, and
so are the freeze flags, the gate's value and the choice of the lines offered. It reads no clock,
does no I/O, uses no thread and no global state (ring 0), `std` only.

- [The model, and its signs](#the-model-and-its-signs)
- [The state](#the-state)
- [Inputs and outputs](#inputs-and-outputs)
- [What the law receives](#what-the-law-receives)
- [The admission of a line](#the-admission-of-a-line)
- [The method](#the-method)
- [Bounds](#bounds)
- [Limits](#limits)
- [What is proved, and by which test](#what-is-proved-and-by-which-test)

## The model, and its signs

In the tangent plane of the sky, two axes (ξ, η), radians and radians per second. **The gap is
target minus aim** (annex C § 3.1). The measurement convention is the architect's (2026-10-19):

  **z = e + p + v**, v ~ N(0, R), R given with each measurement.

- **e, the gap off the periodic error.** It is moved by the drift and by the **whole command
  applied**, feedback and feedforward together — the mount does not tell them apart:

  ė = −(d + u_eff).

  d is the aim's velocity due to the drift: a positive d makes the aim run ahead, the gap shrink.
  A positive command does the same, which is why the law subtracts d̂.
- **d, the drift**: a random walk of density q_d (rad²/s³): d gains the variance q_d·h in h seconds,
  and e = −∫d gains q_d·h³/3, their covariance −q_d·h²/2.
- **u_eff = M·w**, the command through the mount's response, the convention `actuator` identifies:
  column j of the command reaches the axes after its pure delay L_j; a step Δ of it then adds
  Δ·[(1 − κ) + κ(1 − e^(−x/τ))], x the time since its arrival, with the (κ, τ) **of its column and of
  its direction** — rising (Δ > 0) or falling (Δ < 0). The deficits κΔ of one column and one
  direction share their τ, so they add up into one number each: w_j = arrived_j − deficit_j,rising −
  deficit_j,falling (`src/response.rs`). The response carries no noise: it is a known input, as the
  command it comes from. Its integral over a step is exact (exponentials), whatever the arrivals
  inside the step.
- **p = G·θ, the periodic error**: θ_i is the sum of the lines of motor axis i, an angle of the
  axis; G (2×2, dimensionless) carries it to the tangent plane, and is given at each step. It is
  counted once, in p: the filter has neither v_PE nor v̂_PE among its inputs.
- **A line** of axis i and ratio k (cycles per motor turn) is a pair (c, s), c its contribution to
  θ_i. It **turns by α = k·Δφ_i**, Δφ_i the **measured** increment of the motor angle between two
  steps — not with time:

  c ← c·cos α − s·sin α,  s ← c·sin α + s·cos α,  so that dc/dφ_i = −k·s.

  Its process noise is in the shaft's travel: each of c and s gains q_l·k·|Δφ_i| (q_l in rad² per
  radian of the line's phase). A line changes with the stretch of tooth or belt under way, not with
  the clock; a stopped shaft leaves its lines as they are.

**The arbitration of the matter.** The synthesis (revision of 2026-10-19) prevails over annex C
§ 3.2 on two points, and this crate follows it: the lines are states of the filter (annex C kept
them out, for fear of their exchange with the drift — the rule below answers that fear), and the
mount's response carries a spring (κ, τ) by column and direction, not a simple delay τ_m. Annex C's
prediction equation ė = −(d + M̂u + v_PE − v̂_PE), written for a filter without lines, is not used:
the convention above replaces it.

## The state

In this order (`GAP`, `DRIFT`, `line_index` in the crate):

| Index | State | Unit |
|---|---|---|
| 0, 1 | e_ξ, e_η | rad |
| 2, 3 | d_ξ, d_η | rad/s |
| 4 + 2l, 5 + 2l | c, s of the admitted line in slot l, in the order offered | rad of axis angle |

Its dimension is 4 + 2·(lines admitted), at most 4 + 2·`MAX_LINES` = 68. The response (the commands
in transit, the springs' deficits) is not in the covariance: it is deterministic.

## Inputs and outputs

**Construction**, `Filter::new(Capacity, &Model, Prior, Start)`:

| Input | Unit | Domain |
|---|---|---|
| `Capacity::lines` | count | ≤ `MAX_LINES` (32: two axes of `pec`'s 16) |
| `Capacity::delay_depth` | count | the changes of command in transit per column |
| `Model::drift_density` q_d | rad²/s³ | finite, ≥ 0 |
| `Model::noise_density` r | rad²·s | finite, > 0 — nominal, for the admission rule only (below) |
| `Model::gate` | Mahalanobis distance | finite, > 0 |
| `Response::gain` M | — | finite (not inverted: a singular M is accepted) |
| `Response::delay` L_j | s | finite, ≥ 0 |
| `Response::rising`, `falling` (κ, τ) per column | —, s | κ finite (not bound to [0, 1], as `actuator` reports it); τ finite, > 0 |
| `LineSpec { axis, k, rate, density }` | —, cycles per motor turn, rad/s of the shaft, rad² per rad of phase | k finite > 0; the expected \|φ̇_i\| finite ≥ 0; q_l finite ≥ 0 |
| `Prior { gap, drift, line }` | σ: rad, rad/s, rad | finite, > 0. The states start (and a line enters) at zero mean |
| `Start { t, command, geometry }` | s, rad/s, — | finite; the command in force is taken as established (the spring at rest, nothing in transit) |

`Filter::reconfigure(&Model)` changes the model and applies the rule again (below).
`Filter::verdicts()` returns, for each line offered, `Admitted { slot, ratio }` or
`Refused(NotSeparable { ratio })`.

**A step**, `Filter::step(&Input) -> Result<Outcome, Error>`:

| `Input` | Unit | |
|---|---|---|
| `t` | s | after the previous step: the steps may be irregular |
| `command` | rad/s, sky frame | applied from `t` on, until the next step: the measurement of this step does not see it |
| `angle` | rad of the motor shafts | Δφ of each axis since the previous step, measured |
| `geometry` | — | G at `t`, any finite matrix |
| `measurement` | rad, rad² | optional: z and its R, exactly symmetric, positive definite |
| `freeze` | per motor axis | the axis crosses its backlash or is clipped: d is not learnt, nor the lines of that axis; the prediction goes on |

The step predicts from the previous instant to `t` under the commands in force, updates by the
measurement, then applies the command. Its `Outcome`: `NoMeasurement`, `Accepted(Innovation)` or
`Rejected(Innovation)` — the innovation ν = z − (ê + p̂) (rad), its covariance S (rad²) and its NIS
νᵀS⁻¹ν, so that the autocalibration can judge the filter (`stats`). A measurement is rejected when
its NIS exceeds `gate²`: under the model, with the probability e^(−gate²/2).

`Filter::time()`, `dimension()`, `mean()` and `covariance()` (row-major, exactly symmetric) read the
state.

**A prediction**, `Filter::predict(&[Planned]) -> Result<Prediction, Error>`: each `Planned` has an
instant (increasing from the filter's), the command planned from then on, the **expected** Δφ since
the previous one and the **expected** G there — G is not taken constant: the geometry turns during
the latency. The last instant is t_a. The `Prediction` gives e, p = G(t_a)·θ(t_a), d and v̂_PE at
t_a, with the joint covariance of the eight. The filter does not change.

**Errors**, each refused input leaving the filter as it was: `NotFinite(Quantity)` (NaN or an
infinity, in any field — a G not finite among them), `OutOfDomain(Quantity)` (k ≤ 0, r ≤ 0, τ ≤ 0,
a negative delay, density or rate, a gate or a prior ≤ 0), `TimeNotIncreasing` (a step of zero or
negative length), `CovarianceNotSymmetric`, `CovarianceNotPositiveDefinite`, `TooManyLines`,
`CapacityTooLarge`, `DelayFull` (a change of command finds its column's ring full), `EmptyPlan`,
`Overflow` (each input finite, a result not: a step of 10³⁰⁰ s).

## What the law receives

The law of the synthesis § 4 is u = borne(limite_Δu(M̂⁻¹[DZ(ê(t_a))/T_c − d̂ − c·v̂_PE(t_a)])).
`Prediction::law()` returns its three inputs, as it takes them, with their joint 6×6 covariance
(ring 2 passes them without conversion: `estim` does not depend on `law`, rule 5):

- **ê(t_a) = e + p**, the total predicted gap, rad: what the feedback cancels.
- **d̂**, rad/s.
- **v̂_PE(t_a) = −dp/dt at t_a**, rad/s: the aim's velocity due to the periodic error, **at the sign
  of d in ė = −(d + u_eff)**. With p = G·θ,

  v̂_PE = −(Ġ·θ + G·θ̇),  θ̇_i = −Σ_lines k·s·φ̇_i,

  φ̇_i and Ġ taken over the last planned interval (Δφ_i/h, ΔG/h). This sign is wanted, and fixed by
  the architect: it is the one the law expects (annex C § 2.3, u_PE = −M̂⁻¹·v̂_PE). With M̂ = M, c = 1
  and the response established, the law's command gives d(e + p)/dt = −ê/T_c + (d̂ − d) +
  (v̂_PE + dp/dt): the drift and the periodic error cancel, to the uncertainty of d̂ and v̂_PE. With
  +dp/dt instead, the anticipation would double the periodic error instead of cancelling it.

## The admission of a line

A line whose period in time is long against the drift's response time is nearly collinear with it
(annex C § 3.2): in one filter they would hand the error to each other. A line is therefore made a
state only if it is **separable** from the drift. The rule is applied before any measurement, at
construction and at every change of the model; a line refused is returned with its reason and its
ratio.

**The ratio.** Let ω_l = k·|φ̇_i| be the line's angular frequency in time (k in cycles per motor turn,
|φ̇_i| the expected shaft velocity in rad/s), and r a nominal density of the measurement noise (rad²·s:
σ² of a measurement times the nominal interval, (0.3″)²·0.2 s at 5 Hz). The rule is

  **ρ = ω_l / ω_n ≥ 2**, with ω_n = (q_d / r)^(1/4).

ρ is dimensionless and does not change with the unit of angle: q_d and r carry the same one. R, which
comes with each measurement, plays no part in it: the rule holds before any.

**Why ω_n.** Without lines, the steady (e, d) filter is the Kalman-Bucy filter of an integrated random
walk — d driven by white noise of density q_d, e = −∫d, measured in white noise of density r. Its
Riccati equation in steady state, P = [[a, b], [b, c]] with 2b = a²/r, c = ab/r, q_d = b²/r, gives
b = √(q_d·r), the gains K = [√2·ω_n, ω_n²] and the closed loop s² + √2·ω_n·s + ω_n²: a second-order
Butterworth of band ω_n = (q_d/r)^(1/4). This is the bandwidth of the drift's estimate: the (e, d)
pair follows what is slower than ω_n and leaves what is faster. (The steady filter is E11's α-β,
annex C § 3.2.)

**What the drift takes of a line.** Feed this filter a gap A·sin(ω_l·t) it does not model. Its drift
estimate answers with the transfer ω_n²·s/(s² + √2·ω_n·s + ω_n²) from z to d̂; over the line's
velocity A·ω_l, its share is

  |d̂| / (A·ω_l) = 1/|1 − ρ² + j·√2·ρ| = **1/√(1 + ρ⁴)**.

At ρ ≪ 1 the drift takes the whole line: the two are the same thing to the filter. At ρ ≫ 1 it takes
1/ρ²: they are separate. The same number measures the exchange the other way: the (e, d) pair acts
on the line as a nuisance of pseudo-spectrum q_d/ω⁴ beside the noise r, so the information the
measurements carry on the line's amplitude goes as 1/(r + q_d/ω_l⁴) (Whittle's asymptotic, a line of
long memory): the drift costs the line the share 1/(1 + ρ⁴) of its information, its variance
inflated by 1 + ρ⁻⁴, and the correlation of their errors is of the order of 1/√(1 + ρ⁴).

**The threshold, ρ ≥ 2: one octave above the drift's band.** There the drift takes 1/√17 = 0.24 of
an unmodelled residue of the line (−12.3 dB), and the line keeps 16/17 = 94 % of the information it
would have without a drift. One octave lower, at ρ = 1, the drift takes 0.71 of it and half the
information is shared: they exchange. A stricter threshold (ρ ≥ 3, 0.11 of leak) would refuse lines
that the feedback barely touches either (its sensitivity at the line's period P is 2πT_c/P, annex C
§ 2.2), and a refused line is left wholly to the drift and the feedback. The threshold is the
crate's constant `SEPARATION_MIN`; the leak 1/√(1 + ρ⁴) is measured on the filter itself
(`tests/separation.rs`), the information argument is not (it is asymptotic).

Two consequences. A shaft at rest, or a line that does not move in time (ω_l = 0), is refused: it is
a constant, the same thing as e. A constant drift (q_d = 0) separates every line that moves. The rule
takes the **expected** |φ̇_i|: when the shaft's rate changes for long (a change of tracking, a slow
axis near the meridian), ring 2 reconfigures with the new rate, and the rule is applied again.

**A change of the model** (`reconfigure`): an admitted line that was already a state (same axis, same
k, bit for bit) keeps its state and its covariance; a new one enters at the prior, uncorrelated; a
line no longer admitted leaves the state, marginalised. e, d and their covariance are kept. The
changes of command in transit keep the instants they were sent at and arrive after the new delay;
the springs' deficits decay with the new τ.

## The method

A linear Kalman filter on irregular steps.

- **The prediction** over h seconds is exact for the model: e ← e − h·d − M·∫w (the response's
  integral in closed form over the arrivals inside the step), each line turned by k·Δφ, and
  P ← F·P·Fᵀ + Q with the Q above, in O(n²) (F touches two rows per sky axis and turns two per line).
- **The update** is the Joseph form, P ← (I − KH)·P·(I − KH)ᵀ + K·R·Kᵀ, computed as B = P − K·(PHᵀ)ᵀ
  then B − (BHᵀ)·Kᵀ + K·R·Kᵀ, in O(n²); H = [I₂, 0₂, G·(selection of the c's)]. The Joseph form
  holds the covariance symmetric positive definite for any gain, and the gain is not the optimal one
  when an axis is frozen: the rows of K for d and for that axis's lines are zero, and that is all a
  freeze does. P is symmetrised after each operation, so it is exactly symmetric.
- **G is never inverted.** A G that hides an axis makes that axis's columns of H zero: the
  measurement adds nothing to the information on its lines (`tests/geometry.rs`).
- **The propagation to t_a** does not step: the transition over the whole plan is closed — e, d over
  the span, each line turned by its total k·ΣΔφ; the noise of (e, d) over the span; the lines'
  noise isotropic, so the turns in between do not matter, of variance q_l·k·Σ|Δφ|. Only the
  response's integral walks the plan's arrivals. The eight outputs are linear in today's state:
  their covariance is W·P·Wᵀ + J·Q·Jᵀ, computed on the stack.

## Bounds

- **Memory**: allocated once, at construction — the state, its covariance and two scratch matrices
  of (4 + 2·`Capacity::lines`)² doubles, and a ring of `delay_depth` changes per column. At the most
  (32 lines, a state of 68), 111 kB. A step allocates nothing (its buffers are the scratch, the ring
  never grows: `tests/stability.rs` checks the state's buffers keep their address over 10⁶ steps); a
  prediction allocates nothing (its arrays are on the stack, 9 kB). `reconfigure` copies the list of
  lines once — not on the per-sample path.
- **Time**: a step costs O(n²) for a state of n, a prediction O(8·n²). In the debug build of the
  suite, 10⁶ steps of a state of 6, each followed by the test's own Cholesky factorisation, take about
  6 s. Not measured on the Pi Zero 2 W yet.
- **Determinism**: the same inputs give the same state, bit for bit, on one platform (across
  platforms the C library's `sin`, `cos` and `exp` may differ in their last bit).

## Limits

- **The model's inputs are taken as exact.** Δφ, G, R, M, the delays and the springs carry no
  uncertainty here: an error of theirs is a model error the covariance does not see (an error of
  M̂ is a perturbation the drift absorbs; a wrong Δφ dephases the lines). R is the measurement's
  word (synthesis § 3: measured on each frame by the stars' dispersion).
- **Nothing moves e but d and the command.** Wind, stick-slip, a resonance, the turbulence common to
  the field are outside the model; they show in the innovations, which `stats` judges. The gate is
  the only defence against a measurement outside the model.
- **v̂_PE uses the mean rates of the last planned interval** (Δφ_i/h and ΔG/h): for a rate that varies
  inside that interval, it is the rate of its chord, not φ̇(t_a).
- **What « its covariance does not close » means under a singular G.** The information on a hidden
  line (its block of P⁻¹, the inverse of its covariance conditional on the other states) is exactly
  what it would be without the measurement. Its marginal covariance can still fall, early in a run,
  through its correlation with e, which the measurement pins: that is what the earlier measurements
  said, not a measurement of the line. (Seen while writing `tests/geometry.rs`: up to 90 % at the
  first hidden step of a run 20 s old, a few tenths of a percent once the lines are learnt; the test
  asserts the information, not the marginal.)
- **A line enters at zero mean**, with the prior: `pec`'s amplitude and phase are not used as a prior
  — they refer to the absolute shaft angle, of which the filter knows only the increments. Its phase
  is found again in a few periods.
- **Lines are not checked against each other.** Two lines of one axis with close k are nearly
  collinear too; the rule is line against drift only, as the brief asks. `pec` already marks a pair
  under its resolution.
- **The process noise of a line runs with the shaft's travel**, not with time: a stopped shaft keeps
  its lines and their covariance as they are.
- **A command's change finding its ring full is refused** (`DelayFull`), not merged: the depth is the
  caller's sizing (changes within one delay).

## What is proved, and by which test

The truth of the integration tests is `tests/common/mod.rs`, which writes the physics of the
convention independently of the filter (no inverse crime): a mount that integrates its command — the
response as the direct sum, over the steps sent, of each step's definition Δ·[x − κτ(1 − e^(−x/τ))],
not the filter's recursion of deficits; a drift drawn with its integral by the Brownian bridge (the
trapezoid plus a term of variance q·h³/12), not by the filter's Q; shafts turning at their rates,
each line a(t)·cos(kφ) + b(t)·sin(kφ) in a fixed frame, (a, b) a random walk in the shaft's travel,
its velocity the function's derivative; G(t) a parallactic rotation times diag(cos h, 1), with its
analytic derivative; measurements drawn from their own R (σ ±30 %, correlated). Its initial state
is drawn from the filter's prior, so the normalised errors follow their laws from the first step.
The reference scenario: M = [[1.02, 0.03], [−0.04, 0.97]], delays (0.35, 0.2) s, springs (κ, τ) =
(0.3, 1.0 s) rising and (0.15, 2.0 s) falling on ξ, (0.2, 1.5 s) and (0.4, 0.7 s) on η, a drift band
ω_n = 0.05 s⁻¹ for 0.3″ at 5 Hz, three lines (k = 1 and 4 on a shaft at 0.13 rad/s, k = 2 on one at
0.08 rad/s: periods 48, 12 and 39 s, ρ = 2.6, 10 and 3.2), measurements at 5 Hz ± 15 % with 10 %
lost, a closed loop whose law (written in the test: M̂ = M, c = 1, T_c = 2 s, no dead zone) carries
the feedforward −v̂_PE. Each statistical check fails by chance with a probability of 10⁻⁴: χ²
quantiles by Wilson & Hilferty (1931) at the normal point 3.8906 (Abramowitz & Stegun, Table 26.1).

| Property | Test |
|---|---|
| The response's march is the direct sum of the steps, cut anywhere; the ring keeps its order across its end | `src/response.rs`, its two tests |
| Under the model (drift, three lines on two axes, asymmetric springs, delays, a closed loop with anticipation, irregular measurements, a minute on the absolute alone at 1 Hz, a freeze), over 60 seeds of 8 min: the NIS of all 116 000 measurements within its χ² interval (2 ± 0.023); the NEES at the end within χ²(600); each state's normalised error of mean 0 and Σz² within χ²(60); the lines learnt | `tests/consistency.rs` |
| Mixed cadences and a gap of 5 min, the commands going on: the gap's covariance grows at every step of the hole; the first NIS after it follows χ²(2) over 120 seeds; the covariance closes again within 10 % of where it was | `tests/gaps.rs` |
| Outliers (1 in 50, at 30 σ) all rejected; honest measurements rejected at the gate's rate (25 of 25 485 at 10⁻³, a Poisson bound at 10⁻⁴); every NIS returned is its innovation's distance; a rejected measurement leaves the state as a step without it, bit for bit | `tests/rejection.rs` |
| The prediction at t_a, three planned steps whose commands change inside the horizon and G turning: the NEES of (e, p, d, v̂_PE) against the truth played along the plan within χ²(800), that of the law's (ê, d̂, v̂) within χ²(600); the filter unchanged, bit for bit | `tests/propagation.rs`, `the_prediction_at_t_a_…` |
| What the law receives cancels the drift and the periodic error in d(e + p)/dt, its residual's NIS within χ²(200); with v̂_PE of the other sign the residual is beyond 100 times its bound (and the test fails if the crate's sign is flipped: tried) | `what_the_law_receives_…` |
| The ratio and its threshold; refused with its reason; a shaft at rest refused, a constant drift separating everything | `tests/separation.rs`, `the_rule_is_…` |
| The rule does not change with the unit of angle (radians against seconds of arc) | `the_rule_does_not_change_…` |
| A constant drift and a line of 30 min: the line is refused | `a_constant_drift_and_a_long_line_…` |
| A line admitted at the edge (ρ = 2.002): d̂ stays within its uncertainty, over 60 seeds | `a_line_admitted_at_the_edge_…` |
| The computation the threshold rests on: d̂ takes 1/√(1 + ρ⁴) of an unmodelled line, at ρ = 0.5, 1, 2, 4, within (ω·Δt)² (measured within 7·10⁻⁵) | `the_drift_takes_the_share_…` |
| A change of the model applies the rule again: a line refused leaves, the others kept bit for bit; back, it enters at the prior; too many lines refused, nothing changed | `a_change_of_the_model_…` |
| A shaft three times faster halfway: the NIS after the change and the lines' NEES within their laws; a twin given the old rate's Δφ — an oscillator in time — has an NIS mean of about 120 | `tests/phase.rs` |
| A freeze of axis 1 for 20 s: d̂ unchanged bit for bit, axis 1's lines only turn, axis 2's line learns; d̂ learns again after | `tests/freeze.rs` |
| G singular (axis 1's column zero, G zero, cos h = 6·10⁻¹⁷): every step accepted, P positive definite; the information on a hidden line unchanged by the measurement (to 10⁻¹⁴), a seen one gaining 0.6 to 2 % a step; once G is regular, the hidden lines learn | `tests/geometry.rs` |
| 10⁶ steps of inputs far wider than a night's: P exactly symmetric and positive definite at every step (the short form (I − KH)P fails at the 16th step: tried); the buffers never reallocated; a change finding the ring full refused, nothing changed | `tests/stability.rs` |
| The same inputs, the same outcomes and state, bit for bit; a clone fed the same steps stays the same | `tests/determinism.rs` |
| Every invalid input refused by its error, the filter unchanged: NaN and infinities in every field, a step of zero or negative length, R not symmetric or not positive definite, G not finite, k ≤ 0, r ≤ 0, the rest of each domain, an empty or invalid plan, an overflow, a capacity too large | `tests/invalid.rs` |

Run them from `4_Firmware/`: `cargo test --locked -p cyclops-estim` (about 30 s in the debug build,
the 120 seeds of the gap and the million steps taking most of it).
