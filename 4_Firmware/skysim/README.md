# cyclops-skysim — what happens after the motors

**Date** : 2026-10-19
**Dernière révision** : 2026-10-19 (#238, the first version)
**Statut** : actif — a proof tool for the host bench K6, never in the product; no process calls it yet
**Référencé par** : `CLAUDE.md` (§ Harness), `4_Firmware/Cargo.toml`

The host bench K6 (the workshop's `syntheses/2026-10-18-modele-boucle-fermee.md` § 9, point 3)
needs a sky to hold. This crate simulates **what happens after a mount's motors**:

- the mechanics, from each motor shaft to its axis;
- the geometry, from the axes to the sight on the sky;
- the measurements Cyclops would make of that sight.

It is given, at each step, the instant and the angles of the two motor shafts. They can come from
the kinematic pilot of this crate, or later from the steps of the fake mount's firmware (K6b,
another ticket). It returns the truth, each contribution apart, and the measurements.

**It does not simulate the TeenAstro board.** The board's pointing model, its tracking and its
commands are the fake mount's.

It is written under the rules of the core (the workshop's `plans/anneaux-noyau.md`, rules 1 to 8),
because it is the tool that will say whether the holding is right:

- **pure and deterministic**: the time is an argument and the randomness is seeded;
- **total**: every input gives a result or a typed `Error`, never a panic;
- **bounded**: the memory is fixed at construction, and a step does not allocate;
- **no hidden state**: `Sim::state` returns all of it;
- **SI inside**: radians and seconds. Seconds of arc exist only through `arcsec`.
- **std only**: a seeded generator, 3×3 rotations and exact Ornstein-Uhlenbeck steps are a few
  dozen lines each.

- [Inputs and outputs](#inputs-and-outputs)
- [The mechanics](#the-mechanics)
- [The geometry](#the-geometry)
- [The measurements](#the-measurements)
- [The pilot](#the-pilot)
- [The two presets, and where their values come from](#the-two-presets-and-where-their-values-come-from)
- [What is not simulated](#what-is-not-simulated)
- [Bounded](#bounded)
- [What is proved, and by which test](#what-is-proved-and-by-which-test)

## Inputs and outputs

`Sim::new(Config)` builds a simulation; `Sim::step(t, motor)` moves it to the instant `t` (s), the
motor shafts at `motor` (rad). `t` never goes back. A step of zero length is an instantaneous
motion of the motors. A step finishes at most two frames: any step up to the frame period passes,
and the step grid may coincide with the frame grid.

What `step` returns (`Step`):

| Field | Unit | |
|---|---|---|
| `truth.axes[i]` | rad | each axis's angle and each contribution to it: `nominal`, `periodic`, `backlash`, `spring`, `stick_slip`, `angle` (their sum) |
| `truth.sight` | rad | the true sight: right ascension and declination of date, hour angle, azimuth (from the north through the east), altitude, and the camera's position angle |
| `truth.rigid` | rad | the same from the true axes through the **ideal** geometry: the sight without the tilt, the cone, the non-perpendicularity and the flexure |
| `truth.flexure` | rad | the flexure's change of the sight's altitude |
| `truth.pier_side` | | an EQ's side, from its true declination axis; none for an alt-az |
| `flipped` | | the side changed at this step: the meridian flip, as an event |
| `frames` | | the frames whose pose ended within this step (at most two), each with its relative measurement or the typed reason it has none (`Gap`) |
| `absolutes` | | the absolute resolutions that became available within this step (at most two), each with its fix or its `Gap` |

The configuration (`Config`) holds:

- `seed`;
- `site`: the latitude, the longitude, and `gmst_at_zero`, the Greenwich sidereal angle at t = 0,
  which pins the simulation's time on the sky;
- `mount`: the kind, the two axes' mechanics, the geometry's errors;
- `measure`: the camera and what is made of its frames.

Each field says its unit and its domain in its documentation.

`Sim::state()` returns the whole mutable state, a `Copy` value of 928 bytes. `Sim::resume(config,
state)` goes on from it, bit for bit.

## The mechanics

Each axis is four elements in series. Each turns off on its own, and `Axis::rigid(reduction)`
turns them all off.

| Element | Model | Parameters | Off |
|---|---|---|---|
| **reduction and lines** | `x₁ = φ / reduction + Σ A·sin(k·φ + ψ)` | `reduction` (motor turns per axis turn, non-zero, signed); each `Line`: `k` in cycles per motor turn, any finite value (200 the full step of a 200-step motor, 50 its electrical period, below 1 a stage after the motor: never assumed integer), `amplitude` A (rad, on the axis), `phase` ψ (rad, at φ = 0) | no line |
| **backlash** | a play of width J: `x₂` stays put while `x₁` moves within ±J/2 of it, then is dragged at J/2 | `backlash` J (rad, on the axis, ≥ 0) | J = 0 |
| **spring** | `x₃ = x₂ − w`, with `dw/dt = κ·dx₂/dt − w/τ`: κ of each motion arrives with the time constant τ, the rest at once. A step Δ of the drive gives the axis `Δ·[(1 − κ) + κ·(1 − e^(−t/τ))]` | `spring[0]` for motion towards increasing θ, `spring[1]` towards decreasing θ: `kappa` κ in [0, 1), `tau` τ (s, > 0). The direction is that of the last motion of `x₂`, kept while it stands still | κ = 0 |
| **stick-slip** | θ stays put while the stress `x₃ − θ` is within the breakaway; beyond, it slips at once to the residual stress | `stick_slip.breakaway` (rad, ≥ 0), `stick_slip.residual` (rad, in [0, breakaway]) | breakaway = 0 |

**The spring** is the annex D model (Ekos's HarmonicGuider), made per direction, as the synthesis
§ 3 asks. Its update is exact for a drive linear in time across a step:
`w₁ = w₀·e^(−Δt/τ) + κ·Δx₂·(τ/Δt)·(1 − e^(−Δt/τ))`.

**The stick-slip** model is this crate's own; the synthesis names the effect without a model.
It is the simplest one with the signature that matters:

- at a constant drive rate v, a sawtooth of amplitude `breakaway − residual` and period
  `(breakaway − residual)/v`;
- no motion below the breakaway after a reversal.

It has no dynamics of its own: no inertia, and no velocity-dependent friction. The spring before
it is not what drives the slip.

**At the first step** the play is centred (the first motion loses J/2), the spring is relaxed, and
there is no stress.

## The geometry

The local frame is NWU, right-handed: north, west, zenith. One chain serves every kind of mount.
The sight in the mount's frame is

  `R_z(θ₁) · R_x(np) · R_y(−θ₂) · (cos c, sin c, 0)`

placed in NWU by the base, the ideal base B₀ turned by the tilt.

| Kind | θ₁ | θ₂ | B₀ |
|---|---|---|---|
| `AltAz` | azimuth, from the north through the east | altitude | columns N, E, U |
| `GermanEq` | hour angle, westwards | declination on the `Normal` side; `π − δ` on the `Flipped` side, θ₁ then `H + π` | columns Q (H = 0, δ = 0), W (H = 6 h), P (the north celestial pole) |
| `ForkEq` | as the German EQ | as the German EQ, `Normal` side only | as the German EQ |

An EQ is simulated as an alt-az: the same chain, the same interface, only the base and the names
differ. Both EQs have the same geometry. The difference is that the German EQ flips, which is the
pilot's business (below). The side is told by the true declination axis: `Normal` when
`cos θ₂ ≥ 0`.

The errors (`Geometry`, all rad, all 0 for a perfect mount) and their first-order effect on the
sight, in the mount's ideal coordinates (A, h) or (H, δ). These formulas were derived for this
crate and are tested against the exact chain:

| Error | Alt-az | EQ |
|---|---|---|
| `cone` c | ΔA = c / cos h | ΔH = c / cos δ |
| `non_perpendicularity` np | ΔA = −np · tan h | ΔH = −np · tan δ |
| `tilt[0]` | the azimuth axis leans north by a: Δh = −a·cos A, ΔA = −a·sin A·tan h | the polar axis above the pole by a: Δδ = −a·cos H, ΔH = −a·sin H·tan δ |
| `tilt[1]` | the azimuth axis leans east by e: Δh = −e·sin A, ΔA = e·cos A·tan h | the polar axis east of the pole by m, on the sky: Δδ = m·sin H, ΔH = −m·cos H·tan δ |
| `flexure` F | the sight sags towards the horizon by `F · cos h`, exactly (TPOINT's TF form), any kind |  |

The EQ's tilt terms have the form of TPOINT's ME and MA terms. Their signs follow this crate's
definitions, written above, not TPOINT's conventions.

The flexure is applied last, as a rotation of the sight and of the camera's up in the vertical
plane of the sight. At the zenith it has no lever.

**The sky.** The time is UT1 seconds. The local sidereal angle is
`gmst_at_zero + longitude + ω·t`, with ω the rate of the Earth's rotation angle (IERS Conventions
2010, eq. 5.15). Coordinates are of date, with no precession, nutation, aberration or refraction.
The camera's « up » is the direction of increasing θ₂ across the field. Its position angle is
counted from the north through the east: on an alt-az it is the parallactic angle, on a `Normal`
EQ it is 0, on a `Flipped` one it is π.

## The measurements

**The frames.** Frame k ends at `first_frame_end + k·frame_period`, and its pose is
`[end − exposure, end]`. **A frame is dated at the end of its pose.** This is what the Pi's
`SensorTimestamp` marks (the workshop's essay `essais/2026-10-19-date-capteur.md`).

**What a pose sees.** The mean of the sight over the pose, not a sample:

- the sight and the camera's up are integrated over the pose;
- they are taken linear between steps (the trapezoid over the steps);
- they are integrated **in the sky's frame**. The camera sees the stars, which are fixed on the
  sky, so a perfectly tracked target is measured exactly. The local frame would turn under it.

From the mean sight s̄ and the mean up ū (made perpendicular to s̄), the camera's right is
`r̄ = ū × s̄`. It is the east when the up is the north. Every perturbation below is applied in
these camera axes.

**The relative**, at every frame:

- the displacement of the held point (the sight) against a **fixed reference**, the mean sight
  and up of the first frame measured;
- in the reference camera's axes, in gnomonic coordinates: `x` along its right, `y` along its up,
  rad;
- the **rotation of the field**: the change of the camera's position angle since the reference,
  rad;
- its white noise, drawn from `relative.covariance` (`[xx, xy, yy]`, rad², positive
  semi-definite) and `relative.rotation_sigma`, and announced with each measurement.

The reference is retaken, with a new number:

- at the first frame after a meridian flip;
- after a frame that cannot be registered: a sight a quarter turn or more from the reference, or
  a pose whose sight moved half a turn (`Gap::Unregistered`).

The reference itself is the true mean sight of its frame: its own noise is not simulated.

**The absolute**, every `absolute.every` frames (frames 0, every, 2·every…):

- a position (α, δ) of date: the same mean sight, plus the slow bias, plus its white noise
  `absolute.sigma` per axis, announced with it;
- it is dated at the frame's end and **returned at the step where `date + latency` is reached**.
  Its `available_at` says when that was.

**The slow bias of the absolute (the distortion)** is a stationary Ornstein-Uhlenbeck process per
camera axis: `bias_sigma` (rad) and correlation time `bias_time` (s). It is drawn at each absolute
frame. It is in the camera's axes because the distortion is fixed to the sensor.

**The turbulence** is the part common to the field: the ground layer, which moves the main image
too and which no number of stars averages out (annex B § 1.5). It is the same for the relative and
the absolute of a frame. Its model, per camera axis:

- a sum of OU processes, their corner frequencies spaced geometrically from `turbulence.low` to
  `turbulence.high`, one an octave (at most 16, fewer an octave beyond a ratio of 2¹⁵);
- their variances ∝ f^(1/3), summing to `turbulence.sigma²`;
- the sum has a spectrum flat under `low` (the outer scale L₀, corner ≈ v/L₀), close to f^(−2/3)
  between, and f^(−2) above `high` (the knee, ≈ 0.3·v/D). The f^(−2/3) slope and the knee are the
  tilt spectrum annex B § 1.5 gives; it cites Conan, Rousset & Madec (JOSA A 12, 1995) from
  memory, unverified;
- why the sum has that slope (derived here): an OU of corner f_i contributes about `4σ_i²T_i` to
  the spectrum below f_i and little above. With the corners spaced geometrically, the spectrum at
  f is about `Σ_{f_i > f} σ_i²/f_i`, which goes as f^(−β) when σ_i² ∝ f_i^(1−β). Here β = 2/3.
  The sum ripples about the power law between the corners; the crate's unit test bounds its slope.

Each component is drawn **exactly** over a pose: its value at the end and its integral over the
pose, jointly, from their Gaussian law given its value at the start. The pose's mean is the
integral over the exposure.

**The gaps**, typed (`Gap`):

| Gap | When |
|---|---|
| `Flip` | the pose overlaps the step where the side of the pier changed |
| `Cloud` | the pose overlaps one of `gaps.clouds` (`[start, end)`, s) |
| `Lost` | the frame is lost, with probability `gaps.loss`, independently |
| `Unregistered` | above |
| `SolveFailed` | the absolute fails, with probability `gaps.solve_failure`, independently |

The first that applies is given, in the order of the table. A gap of a frame is also the gap of
its absolute.

**The noise streams.** Each source of randomness draws from its own stream, seeded from `seed`:

- the relative's noise;
- the absolute's noise;
- the bias;
- the turbulence;
- the losses;
- the failures.

Each draws whatever the outcome. Turning the gaps on or off leaves the other noises unchanged,
frame by frame. The generator is xoshiro256** (Blackman & Vigna, 2018), seeded by SplitMix64;
normal deviates come by Box-Muller.

## The pilot

`Pilot` is a kinematic pilot, so the simulation can be used without the fake mount.

- **It tracks a target at the sidereal rate**, plus a commanded rate offset:
  `set_rate(t, [dα/dt, dδ/dt])`, rad/s on the sky, from t on.
- **It gives the motor angles** `reduction · θ` of the ideal mount pointing at the target.
- **A German EQ** starts on `Flipped` east of `flip_hour_angle`, and flips once to `Normal` when the
  hour angle reaches it, at once.
- **A fork EQ** stays `Normal`.
- **An alt-az** keeps its azimuth continuous.

**It is not a model of TeenAstro.** It has:

- no pointing model;
- no 10 ms tick, no recalculation every sidereal second;
- no clipping at ±16 times the sidereal rate;
- no backlash compensation, no slew;
- no meridian limits.

Its target leaving the declination's domain is refused, not wrapped.

## The two presets, and where their values come from

`Config::demo_altaz()` and `Config::harmonic_gem()` are the two mounts the synthesis sizes the loop
for, at latitude 45° (annex C § 6.1). [E] marks an order of magnitude that no annex gives: it is
to be measured, and it was chosen here to make the effect visible. The seed is 0. No gap is on
(clouds, losses and failed solves are the bench's to set).

| Value | `demo_altaz` | `harmonic_gem` | Source |
|---|---|---|---|
| kind | alt-az | German EQ | annex C § 6.1, § 6.2 |
| reduction | 16 (azimuth), 8 (altitude) | 250, both axes (a 2.5:1 belt to the wave generator of a 100:1 drive) | annex C § 6.1; [E] for the harmonic's |
| full-step line, k = 200 | 30″ (azimuth), 60″ (altitude) | 1″ | annex E § 2.2: 5 to 15 % of a full step, 20 to 60″ crest on the demo; annex C § 6.2: high harmonics 0.5 to 2″ |
| electrical-period line, k = 50 | 10″, 20″ | 0.5″ (RA) | annex E § 2.2, the split [E]; annex C § 6.2 |
| belt-tooth line, k = 20 (GT2, 20-tooth pulley) | 3″ | — | [E]; annex E fil 2 gives « 3,2″ de dent » as an example of a report |
| wave lines | — | k = 0.8 (2 per wave-generator turn): 12″ RA, 6″ Dec; k = 0.4: 4″ RA | annex C § 6.2: ±10 to 20″, periods of tens to hundreds of seconds (here 430 and 860 s at the sidereal rate) |
| backlash | 30″, 60″ | 0 | [E]; annex C § 6.2: no backlash |
| spring (κ, τ), up / down | 0.1, 0.5 s both ways (the belt) | 0.2, 1.5 s / 0.25, 2.0 s | [E]; annex D: Ekos's defaults κ = 0.2, τ = 1.5 s, the asymmetry [E] |
| stick-slip | 2″ breakaway, 0.5″ residual, azimuth only | none | [E]; annex C § 6.1 and annex E fil 5 name it on the printed base |
| tilt | 2° towards the north | the polar axis 3′ high, 4′ east | annex C § 1.1 (« une base inclinée de 2° »); [E] for the EQ |
| cone, non-perpendicularity | 300″, 120″ | 60″, 30″ | [E] |
| flexure | 20″ | 5″ | [E] |
| frames | 10 Hz, poses of 0.1 s, the first ending at 0.1 s | same | synthesis § 2 |
| relative noise | 0.15″ per axis, uncorrelated; rotation 2″ | same | annex B § 1.4 (16 mm f/1.4, 0.1 s, 270 stars) and § 2.1 step 5 (« ≈ 2″ de roulis par image ») |
| absolute | every 10 frames, 2″, latency 0.2 s | same | annex B § 1.7 (1 to 5″ an image uncalibrated), § 2.2 (extraction 150 ms, solve 14 to 17 ms) |
| absolute bias | 3″, 900 s | same | synthesis § 2 (« quelques secondes d'arc » at the field's edges); the correlation time [E] |
| turbulence | σ = 1.08″, low = 0.4 Hz, high = 263 Hz | same | annex B § 1.5: 1.08″ instantaneous per axis for 2″ of seeing through 11.4 mm; L₀ = 25 m and v = 10 m/s give v/L₀ = 0.4 Hz; 0.3·v/D = 263 Hz |

With these values the turbulence's mean over a pose of 0.1 s is 0.36″ per axis. That is inside
the 0.3 to 0.8″ annex B § 1.7 gives for the ground layer. All of it is taken as common to the
field, an upper bound.

## What is not simulated

- **The board.** TeenAstro's pointing model, tracking, tick, rate clipping, backlash
  compensation, slews and commands are the fake mount's (K6b hooks this crate to its steps). The
  motor angles are taken as given: their quantisation in microsteps is the source's.
- **The sky's astrometry.** No precession, nutation, aberration, refraction or differential
  refraction; no proper motion. Coordinates are of date, and the time is UT1.
- **The images.** No stars, no centroids, no extraction, no tetra3. The measurements are the mean
  sight plus modelled errors. The bias of a thresholded centroid and the pixel phase (annex B
  § 1.3) are not simulated, and neither is the turbulence's part that decorrelates across the
  field: they are in the relative's white noise if the bench puts them there.
- **The reference's own noise**, and its renewal as stars leave the field.
- **A rolling shutter**, a date per line, a host-stamped date and its uncertainty. The frame is
  global-shutter, and its date is exact.
- **The eye-tube offset and the differential flexure**: the camera looks along the sight.
- **Dynamics**: no inertia, no resonance of the mount, no wind. Each element is kinematic or first
  order.
- **The southern hemisphere** is computed, with the EQ's axis towards the north pole, but no test
  covers it.

## Bounded

**Memory.** It is fixed at construction:

- the configuration, the axes' lines and the clouds included, is copied once;
- the state is a `Copy` value of 928 bytes;
- the turbulence has at most `MAX_TURBULENCE_COMPONENTS` = 16 components;
- a step returns fixed arrays, and allocates nothing.

**Time.** A night of 8 h at 10 Hz, 288 001 steps of 0.1 s with every effect on, the pilot
included, takes **0.57 s** on the host in release, on an Intel Core Ultra 7 265H (test `night`,
`cargo test --release -p cyclops-skysim --test night -- --nocapture`). In debug it takes 1.4 s.

**Why a step finishes at most two frames, and returns at most two absolutes.**

- **Frames.** `step` refuses a step that reaches the end of a third frame (`StepTooLong`). Any step
  up to the frame period passes. A step grid that matches the frame grid can, by rounding, see
  two ends in one step.
- **Absolutes.** The latency is bounded by `(every − 1) · frame_period`. Solved frames are
  `every · frame_period` apart, so at most one result waits at the end of a step. Within a step,
  two new ones can be made only when `every = 1`, whose latency is 0, so they leave at once. The
  pending result is released before a new one is made: none is overwritten, and none waits past
  its time (test `every_absolute_comes_once_after_its_latency`).

**Rounding.** A pose may begin, by the rounding of the frames' ends, a few ulps before the last
one ended. The turbulence takes it as starting with it, since poses never overlap.

## What is proved, and by which test

Every test runs in the suite, `bash 4_Firmware/ci/check.sh`. Each tolerance is written next to its
assertion with its reason:

- rounding, for exact formulas;
- the second-order remainder, for the first-order formulas;
- 5 standard deviations of the estimator, for statistics, with the correlated samples counted.

**`tests/mechanics.rs`**

| Test | What it proves |
|---|---|
| `a_line_alone_is_its_sinusoid_in_the_motor_angle` | a line at k = 23.37 gives `A·sin(k·φ + ψ)` on any path of φ, and nothing else moves |
| `with_every_effect_off_the_axis_is_the_motor_over_the_reduction` | all off: θ = φ / reduction, exactly |
| `the_backlash_alone_loses_its_width_at_each_reversal` | the axis stands still while the motor crosses J·reduction, then follows. The motion lost at each reversal is J; J/2 at the start, the play centred |
| `the_spring_alone_answers_a_step_with_its_first_order_by_direction` | a step Δ gives `Δ·[(1 − κ) + κ(1 − e^(−t/τ))]`, with each direction's (κ, τ) |
| `the_spring_is_exact_whatever_the_step_on_a_ramp` | on a ramp the wind-up is `κvτ(1 − e^(−t/τ))` at steps of 0.01, 0.1 and 0.7 s |
| `the_stick_slip_alone_is_a_sawtooth` | the first slip after breakaway/v, then a period of (breakaway − residual)/v; each slip leaves the residual |
| `the_contributions_add_up_to_the_angle` | on the demo with everything on, the contributions sum to the angle |

**`tests/geometry.rs`**

| Test | What it proves |
|---|---|
| `the_ideal_mount_points_where_its_axes_say` | alt-az: (A, h) = (θ₁, θ₂); EQ: (H, δ) = (θ₁, θ₂), α = LST − H; the `Flipped` solution gives the same sight, its camera turned by π |
| `the_horizontal_and_equatorial_coordinates_obey_the_spherical_triangle` | Meeus (Astronomical Algorithms, 2nd ed.) eq. 13.5 and 13.6, by an independent formula |
| `the_position_angle_on_an_alt_az_is_the_parallactic_angle` | Meeus eq. 14.1 |
| `the_cone_and_the_non_perpendicularity_follow_their_first_order_formulas` | the table above, on all three kinds. Each is within 10·ε²/cos²θ₂ at ε = 10⁻⁴, and the effect is 100 times that bound |
| `the_tilt_follows_its_first_order_formulas` | the same for the tilt, both components, alt-az and EQ (TPOINT's ME and MA forms) |
| `the_tilted_primary_axis_is_where_the_tilt_puts_it` | along the primary axis the sight is the tilted axis, in closed form |
| `the_flexure_lowers_the_sight_by_its_cosine` | exactly `−F·cos h` on the altitude, the azimuth unchanged, nothing at the zenith |

**`tests/interface.rs`**

| Test | What it proves |
|---|---|
| `every_mount_goes_through_one_interface_and_its_true_sight_is_the_target` | the three kinds through the same calls. With every effect off, under the pilot, the true axes are the pilot's and the true sight is the target, to 10⁻¹² rad, over 5 min at three places; every relative is 0 and every absolute the target |
| `the_rate_offset_moves_the_target_at_its_rate` | the target, and the true sight, move at the commanded rate from its instant |
| `the_meridian_flip_of_a_german_eq_is_an_event` | exactly one `flipped` step, at the meridian, `Flipped` → `Normal`; the true sight stays the target; the frames across the flip are `Gap::Flip`; the relative's reference is 0 before and 1 after, centred |
| `a_fork_eq_crosses_the_meridian_without_flipping` | no flip, `Normal` throughout, one reference |
| `a_sight_a_quarter_turn_from_the_reference_is_unregistered_then_retaken` | a jump of 110°: `Gap::Unregistered`, then a new reference |

**`tests/measure.rs`**

| Test | What it proves |
|---|---|
| `with_every_effect_off_the_measures_are_centred_on_the_target_with_their_announced_noise` | alt-az and German EQ, 6 000 frames. The relative's mean is 0, and its variances and correlation are the announced covariance's; the rotation is the parallactic angle's change (alt-az) or 0 (EQ), plus its σ; 600 absolutes are centred on the target with their σ |
| `a_measure_dated_t_is_the_mean_of_the_sight_over_the_pose_before_t` | a sight moving at uniform speed on a great circle, at poses of 0.1 and 0.04 s. The relative and the absolute dated t are the sight at t − E/2 to 10⁻¹³ rad, not the sample at t |
| `a_line_whose_period_is_the_pose_is_averaged_out_of_the_measure` | a line of 30″ whose period is the pose. It is in the truth at each frame's date, at its crest, and out of the measure, to its second order |
| `the_turbulence_has_its_variance_and_its_correlation_over_the_pose` | over 20 000 frames, the variance of the pose's mean and its frame-to-frame correlation are those of the model (the sum of OU means over the pose) |
| `the_absolute_bias_is_slow_and_stationary` | over 5 000 absolutes, its variance is `bias_sigma²` and its lag-1 correlation `e^(−Δt/bias_time)`; the relative does not see it |
| `every_absolute_comes_once_after_its_latency` | at `every` = 1, 3 and 10, at the longest latency allowed, on a step grid colliding with the frame grid and on an irregular one: every solved frame's absolute comes once, in order, at the first step after `date + latency` |
| `clouds_losses_and_failed_solves_are_typed_gaps_at_their_rate` | the frames under a cloud, and only those, are `Cloud`; `Lost` and `SolveFailed` come at their probability |

**`tests/contract.rs`**

| Test | What it proves |
|---|---|
| `two_runs_of_the_same_seed_are_identical_bit_for_bit` | everything on, with gaps and irregular steps: identical bits |
| `two_seeds_give_other_noises` | every relative differs; the truth does not |
| `a_simulation_resumed_from_its_state_goes_on_bit_for_bit` | the state is `Copy` (no heap), and resuming from it at step 1 700 reproduces the rest bit for bit: there is no hidden state |
| `each_source_of_noise_has_its_own_stream` | turning the gaps on leaves every surviving frame's noise unchanged |
| `every_invalid_configuration_is_refused_by_its_typed_error` | 14 non-finite fields and 25 values out of their domain, each by its error naming its field, on `new` and on `resume`; the domains' edges pass |
| `every_invalid_step_is_refused_and_leaves_the_simulation_as_it_was` | a NaN time or angle, time going back, a step finishing three frames, a first step after the first pose began: each is refused and leaves the state unchanged. A step finishing two frames passes, and so does a step of zero length |
| `every_invalid_pilot_input_is_refused` | the pilot's refusals, its target driven past the pole included |
| `every_error_says_what_and_why` | each error's message names its field or its instants |
| `extreme_inputs_give_a_result_never_a_panic` | motor angles up to ±f64::MAX on the three kinds give a finite truth, or `OutOfDomain` when a line's phase overflows, the state unchanged |

**`tests/night.rs`**

| Test | What it proves |
|---|---|
| `a_night_of_eight_hours_at_ten_hertz_is_bounded` | both presets with every effect, a cloud, losses and failures, 8 h at 10 Hz. Every output is finite; the frames come once and in order; the absolutes come; the German EQ flips once; the time printed is the figure above |

**`src/noise.rs`**, in the crate:

| Test | What it proves |
|---|---|
| `the_spectrum_falls_as_f_to_the_minus_two_thirds_between_the_corners` | the components' spectrum has a log-slope of −2/3 ± 0.1 over two octaves mid-band, with the presets' corners, and its variances sum to σ² |
| `the_series_and_the_direct_form_meet_at_the_switch` | the window variance's series and direct form agree where one hands over to the other |
