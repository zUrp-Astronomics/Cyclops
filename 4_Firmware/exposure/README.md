# cyclops-exposure — the adaptive exposure policy

**Date** : 2026-10-19
**Dernière révision** : 2026-10-19 (#244, the crate)
**Statut** : actif — a brick of the kernel (ring 0); no process wires it yet
**Référencé par** : `CLAUDE.md` (§ Harness), `4_Firmware/Cargo.toml`
**Dérivé de** : the workshop's `plans/anneaux-noyau.md` (the rules of the kernel); `spec.md`, § La mesure
(« La pose est adaptative [H 2026-10-18]. Elle part de 100 ms et monte jusqu'à avoir assez d'étoiles.
Aucune durée n'est figée a priori », and a camera of any kind); `syntheses/2026-10-18-modele-boucle-fermee.md`
§ 2 (the stars per pose at 16 mm); its annex B § 1.2 (the bright stars carry the measurement) and
§ 1.4 (the number of stars and the photon floor)

Cyclops's measurement poses adaptively: it starts at 100 ms and climbs until it has enough stars.
This crate is **the policy, and nothing else**. It receives what each measured frame held and
proposes the pose and the gain of the frames to come, with a state that says why. It never talks
to a camera: ring 2 applies the proposal.

It is pure (ring 0): no I/O, no clock (time is counted in frames), no thread, no global state, no
randomness, `std` only. The same frames give the same proposals, bit for bit. It is total: every
input gives a proposal or a typed `Error`, never a panic. Its memory is the ladder of settings,
built by `Policy::new`; `Policy::observe`, the per-frame path, allocates nothing.

- [Inputs and outputs](#inputs-and-outputs)
- [The ladder, and gain or pose](#the-ladder-and-gain-or-pose)
- [The rules of a frame](#the-rules-of-a-frame)
- [The prediction](#the-prediction)
- [The hysteresis](#the-hysteresis)
- [Frames taken before a proposal applies](#frames-taken-before-a-proposal-applies)
- [Convergence](#convergence)
- [The constants](#the-constants)
- [What it does not do](#what-it-does-not-do)
- [Limits](#limits)
- [What is proved, and by which test](#what-is-proved-and-by-which-test)

## Inputs and outputs

`Policy::new(camera, need)` validates the parameters and builds the ladder; `policy.initial()` is
the setting to start with; `policy.observe(&frame)` takes a measured frame and returns a `Proposal`.

**The parameters**, declared once by ring 2:

| `Camera` | Unit | What |
|---|---|---|
| `exposure_min`, `exposure_max` | s | the camera's poses; finite, > 0, min ≤ max |
| `gain_min`, `gain_max` | linear factor | its analogue gains; finite, > 0, min ≤ max |
| `background_max` | fraction, (0, 1] | the highest sky background the sensor takes while staying linear and leaving the stars their headroom |

| `Need` | Unit | What |
|---|---|---|
| `exposure_max` | s | the longest pose the cadence admits (the relative measurement at 5-10 Hz does not take 2 s); finite, > 0, ≥ the camera's minimum |
| `stars` | stars | the number of usable stars aimed at; ≥ 1 |
| `stars_min` | stars | below it the measurement is useless; ≤ `stars` |
| `snr_threshold` | dimensionless | the SNR from which the extraction counts a star usable; finite, > 0 |
| `saturated_max` | stars | the most saturated stars tolerated in a frame |

**A frame** (`Frame`), each time one is measured:

| Field | Unit | What |
|---|---|---|
| `exposure` | s | the pose the frame was actually taken with; finite, > 0 |
| `gain` | linear factor | the gain it was actually taken with; finite, > 0 |
| `snr` | dimensionless | the SNR of each usable star (a saturated star is not one); their number is the count of usable stars; each finite and ≥ `snr_threshold` |
| `saturated` | stars | the saturated stars |
| `background` | fraction, [0, 1] | the sky background above the black level, as a fraction of the range from the black level to saturation (1: clipped) |

The background's unit is a **named conversion of ring 2**: (mean sky level − black level) /
(saturation level − black level), in ADU. It makes the policy independent of the camera's bit depth
and black level, and linear in t·g.

**The proposal** (`Proposal`): `setting`, the pose (s) and the gain (linear factor) of the frames
to come — always a rung of the ladder — and `state`:

| `State` | « » | Meaning |
|---|---|---|
| `Rising` | monte | fewer usable stars than aimed at: a brighter rung |
| `Stable` | stable | nothing calls for a move: the last proposal stands |
| `Lowering` | redescend | the stars are plentiful: a darker rung still keeps the aim, as predicted |
| `BackingOff(Excess)` | recule sur saturation | too many saturated stars (`SaturatedStars`) or too high a background (`Background`): a darker rung; at the bottom of the ladder, the bottom |
| `Ceiling { limit, starved }` | au plafond, étoiles insuffisantes | fewer stars than aimed at, and the `limit` forbids a brighter rung: the top of the ladder (`Top`), the rung above saturated a short while ago (`SaturatedStars`), or the background (`Background`); `starved`: fewer than `stars_min` |

## The ladder, and gain or pose

The policy proposes only rungs of a ladder built at construction, ordered by brightness t·g:

1. the camera's shortest pose;
2. the poses 0.1 s × √2^k strictly between it and the **ceiling** — the shorter of the camera's
   longest pose and the cadence's;
3. the ceiling;
4. at the ceiling's pose, the gains gain_min × √2^k, then the camera's highest gain, which ends the
   ladder.

Every rung below the ceiling has the lowest gain. A rung of the series closer than a quarter stop
(√√2) to an end of its range is dropped: no rung is a useless step of a few per cent. The one
exception is 0.1 s, kept whenever it lies inside the range: it is where the policy starts. A camera
whose ranges need more than `MAX_RUNGS` (256) rungs is refused.

**Gain or pose — the rule: the pose first, up to the ceiling; the gain only beyond it; on the way
down, the gain first.** The reason:

- **The pose is the only lever that collects photons.** A star's SNR grows with the pose in every
  regime: as √t when the sky dominates, as t when the read noise does.
- **The gain collects none.** It only lowers the read noise referred to the input, which matters only
  where the read noise dominates. And it costs dynamic range by the same factor: the brightest stars
  saturate first, and they are the ones that carry the measurement (annex B § 1.2: the information
  of a star goes as its flux squared in the background regime).
- **What pleads for the short pose — the motion blur, the cadence, and the latency of the date of
  the middle of the pose (ts − E/2) — is what the ceiling expresses**: ring 2 declares the longest
  pose the cadence and the blur admit. Below it the longer pose is better. Beyond it only the gain is
  left, and that is where the read noise pleads for it: short poses on faint fields, where the read
  noise dominates.

## The rules of a frame

The frame is placed on its nearest rung (in log t·g), then the first rule that applies decides:

1. **The background.** Above `background_max`: back off to the brightest rung whose background,
   predicted linear in t·g from the frame's, is at most `BACKGROUND_CLIMB` (0.8) × `background_max`.
   It comes first: on a frame near white, the stars are not even found and their count says nothing.
2. **The saturated stars.** More than `saturated_max`: back off one rung (gain first, by the ladder's
   order), and arm the climb hold on the rung left (below).
3. **Too few stars** (fewer than `stars`): climb, unless a limit forbids the next rung — the top, the
   climb hold, or a background predicted above `BACKGROUND_CLIMB` × `background_max` — in which case
   the state is `Ceiling` with that limit, and the policy searches no further. A climb aims at the
   darkest rung whose brightness reaches the frame's × `stars` / found — the count taken
   proportional to t·g — at least one rung up and at most `MAX_CLIMB` (4); with no star found, 4
   rungs; never past a limit. It arms the descent hold.
4. **Enough stars**: come down, one rung at a time in the scan, as far as the stars predicted at each
   rung (below) number at least `stars` + 2·√`stars`; unless the descent hold is active.
5. Otherwise `Stable`.

A back-off (1, 2) also takes the descent of rule 4 when it goes further: after a cloud, the stars
plentiful and saturated at the top of the ladder, the policy comes down in one frame instead of one
rung per frame.

## The prediction

To come down, the policy predicts the usable stars of a darker rung (t', g') from the frame's
(t, g): the stars whose SNR × min(1, t'/t) × min(1, g'/g) still reaches `snr_threshold`. That factor
is a **lower bound of the ratio of a star's SNR between the two settings, whatever the regime**:

- SNR = F t / √(F t + n (B t + D t + R(g)²)), with F the star's flux, B the sky's and D the dark
  current's per pixel, n the pixels of the star, R(g) the read noise referred to the input;
- at a fixed gain, SNR² = F² t² / (a t + c) increases with t, and for t' < t the ratio is
  (t'/t) · √((a t + c) / (a t' + c)) ≥ t'/t;
- at a fixed pose, R(g)² = R₀² + (R₁/g)² (the noise before and after the gain stage): for g' < g,
  R(g') ≤ (g/g') R(g), so the variance at g' is at most (g/g')² the one at g, and the ratio is at
  least g'/g;
- a brighter setting never lowers the SNR, so the factor is 1 there.

The count predicted is therefore not above the count to expect — exactly so where the read noise
dominates, with room where the sky does (SNR ∝ √t). The hypotheses: that noise model, and a read
noise referred to the input that does not grow with the gain (true of CMOS sensors).

## The hysteresis

**The rule is asymmetric.** The policy climbs as soon as the count is short of the aim; it comes
down only when the conservative prediction keeps the aim with a margin of two standard deviations
of a Poisson count (2·√`stars`). Between the two there is a band: when the count of a rung sits at
the aim, the policy climbs once, the day it dips under, and stays above — from there the prediction
at the rung below falls short of the margin. The background has its own band: back off above
`background_max`, climb only to rungs predicted at or under 0.8 × `background_max`.

**The holds make pumping impossible by construction**, even on a sky that defeats the prediction:

- **the descent hold**: after any climb, no descent for `len` frames;
- **the climb hold**: after a back-off on saturated stars from a rung, no climb to that rung or
  above for `len` frames;
- a **reversal** — a climb that follows a descent (the descent was wrong), or a back-off on
  saturated stars that follows a climb (the climb was) — doubles that hold's `len`, from
  `HOLD_FIRST` (8 frames) up to `HOLD_LONGEST` (1024);
- `HOLD_DECAY` (4096) frames without an arming halve it again, down to 8.

So the k-th reversal waits at least min(8 · 2^k, 1024) frames after the one before: no alternation
from frame to frame, at most 8 reversals in the first 2 032 frames, then at most one per 1024 frames.
On the simulated skies of the tests, where the prediction holds, there is none to double.

## Frames taken before a proposal applies

A camera pipeline applies a new setting a few frames late, and the frames taken meanwhile still
come. Each frame is judged on **its own** setting, never on the last proposal: a frame taken at the
old setting gives the same decision again. A frame never undoes the last proposal by being stale:
a move in the same direction keeps the further of the two, a frame that calls for no move keeps it,
and a stale frame above a back-off does not bring it back. The holds re-arm on those repeated
decisions without doubling.

## Convergence

Each climb takes at least one rung. **From the start, the aim is reached within one frame per rung
climbed — fewer when the shortfall is large (up to 4 rungs per frame) — each taken `delay` frames
late if the proposals apply late.** Without any star, the top is reached within ⌈(top − start) / 4⌉
frames. On the nominal simulated sky of the tests (16 mm f/1.4 on the IMX296, annex B § 1.4),
60 stars aimed at are reached in at most 5 frames (3 or 4 rungs), 150 stars in at most 7.

## The constants

| Constant | Value | Why |
|---|---|---|
| `START_EXPOSURE` | 0.1 s | the spec's start [H 2026-10-18] |
| `RUNG_RATIO` | √2, half a stop | a rung multiplies the count by 1.2 to 1.5 (N ∝ t^α, α from 0.56 to 1.15 between the sky and the read noise regimes, with the counts of annex B § 1.4): a step small against the band of the hysteresis; 9 rungs from 0.1 to 2 s |
| `MAX_CLIMB` | 4 rungs | ×4 in brightness per frame: a cloud or a start without stars crosses the ladder in a few frames, without leaping over the aim on a count of a few stars |
| `BACKGROUND_CLIMB` | 0.8 | a band of ×1.25 for the background, far above the noise of a background estimated over a whole frame (≪ 1 %), and under a rung (×1.41) |
| `HOLD_FIRST` | 8 frames | longer than the few frames a camera pipeline takes to apply a setting, so that a hold outlives the stale frames |
| `HOLD_LONGEST` | 1024 frames | bounds a defeated prediction to one reversal per 1024 frames (1 min 42 s at 10 Hz) |
| `HOLD_DECAY` | 4096 frames | four longest holds: a sky that deceives at least once per 1024 frames keeps the hold at its longest; a quiet sky brings it back to 8 in 7 decays |
| `MAX_RUNGS` | 256 | bounds the ladder, the policy's only memory |

## What it does not do

- It does not talk to a camera, nor know one: ring 2 applies the proposal, converts the background to
  its fraction, and declares the camera's ranges and the cadence's ceiling.
- It does not find stars nor compute SNRs: the extraction does.
- It does not choose the cadence, the binning, the region of interest, nor the focus.
- It does not aim a precision: it aims a count of usable stars. The precision of the measurement is
  the business of the bricks that measure.
- It does not tell a cloud from a dimming of another cause, nor a saturated star from a hot pixel:
  it sees counts.
- It does not read a clock: its holds count frames.

## Limits

- **The holds count frames, not seconds**: at a pose of 2 s, `HOLD_FIRST` is 16 s and `HOLD_LONGEST`
  34 min. The longest only comes after seven reversals, on a sky that defeats the prediction.
- **A back-off on saturated stars with few stars takes one rung per applied frame**: the policy cannot
  predict how far down a saturated star unsaturates.
- **A clipped background** (1.0) is a lower bound of the true one: the back-off it predicts may need a
  second frame.
- **The climb sizes its jump on a count proportional to t·g.** Where the count grows more slowly, the
  next frame climbs again; where it grows faster, the policy may land a rung above the aim and stay
  there (the descent is conservative).
- **The descent is conservative**: after a cloud, the policy comes back to the aim up to two rungs above
  the rung it held before (one in the tests' runs), and stays there until the sky changes.
- **The prediction's bound** assumes the noise model above; a sensor whose read noise referred to the
  input grows with the gain, or a non-linear one under `background_max`, breaks it. The holds still
  bound the pumping then.
- **On the gain rungs** the policy assumes the camera's gains are continuous; a camera with discrete
  gains gets the nearest from ring 2, and the policy judges the frames by the setting they were
  actually taken with.

## What is proved, and by which test

The tests run on a sensor and a sky simulated in `tests/common/mod.rs`, `std` only: a field of stars
whose magnitudes follow the counts of the whole sky (N(<V) ∝ 10^(0.45 V), annex B § 1.4), the flux
of the 16 mm f/1.4 on the IMX296 (1.0·10⁶ e⁻/s at V = 0), a sky background, read noise that falls
with the gain, saturation at the ADC's full scale, a noise of one unit on each measured SNR, the
background's estimate noisy at 0.5 %, and a generator seeded (splitmix64). Ring 2 is played with
proposals applied 0 or 2 frames late. Tolerances are written next to each assertion, with their
reason.

| Property | Test |
|---|---|
| Without history, 0.1 s at the lowest gain, or the nearest pose the camera and the cadence admit; 0.1 s kept as a rung next to an end | `tests/start.rs` |
| The ladder: the camera's ends, steps of a quarter to three quarters of a stop, never a pose above the cadence's | `tests/start.rs` |
| The pose first: a gain above the lowest only at the ceiling's pose, on the ladder and in a climb; a back-off from the top lowers the gain first | `tests/gain.rs` |
| From 100 ms to the aim within the written bound (5 and 7 frames) and within one frame per rung climbed, over 20 seeds; at the rung of the aim (± 1, the count's noise); with proposals applied 2 frames late, the same rung, never overshot | `tests/convergence.rs` |
| The back-off on saturated stars: at once, then nothing saturates beyond the tolerance and the aim is held; one rung at a time when the stars are few | `tests/saturation.rs` |
| At the limit, over 10 seeds × 5000 frames, in the sky and the read noise regimes: at most one move after the aim, never back down, no pumping — with the precondition computed on the truth | `tests/hysteresis.rs` |
| A sky that defeats the prediction, and a saturating rung above a short one: the reversals bounded and spaced by the doubling holds, no pumping; the holds shorten again on a quiet sky | `tests/hysteresis.rs` |
| The prediction never lands a descent on a rung short of the aim, on noise-free skies: sky-limited, read noise along the poses, read noise along the gains | `tests/prediction.rs` |
| A cloud: the policy climbs at once, says `Ceiling` starved under it, comes back within one applied frame per rung, at most two rungs above where it was, and stays | `tests/sky_change.rs` |
| A rising background: the brightness proposed never rises again, a background above the limit lasts no longer than the proposal takes to apply, and the limit is said once the stars run out; a climb never aims into the background | `tests/sky_change.rs` |
| The top reached without stars within ⌈rungs / 4⌉ frames, said `Ceiling { Top, starved }`, and no search further; not starved when the minimum is there | `tests/ceiling.rs` |
| Two executions identical bit for bit; a clone goes on as the original | `tests/determinism.rs` |
| Incoherent bounds, negative or zero poses, NaN and infinities refused by a typed error; a refused frame leaves the policy as it was | `tests/invalid.rs` |
