// SOURCE: cyclops — 4_Firmware/skysim/src/lib.rs, the simulator of what happens after a mount's motors
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! `cyclops-skysim`: what happens **after the motors** of a mount (#238), for the host bench K6.
//!
//! At each step it is given the instant (s) and the angles of the two motor shafts (rad), from
//! whatever source: the kinematic [`Pilot`] of this crate, or later the steps of the fake mount's
//! firmware. It returns:
//! - **the truth**: each axis's angle and each mechanical contribution to it, the sight on the sky
//!   with and without the geometry's errors, the flexure, the side of the pier ([`Truth`]);
//! - **the measurements** Cyclops would make of that sight: the relative at every frame, the
//!   absolute every few frames, each dated at the **end** of its pose and made of the mean sight
//!   over the pose, with their noises, the turbulence, the absolute's slow bias, and the gaps
//!   ([`Frame`], [`Absolute`]).
//!
//! It does not simulate the TeenAstro board: its pointing model, its tracking and its commands are
//! the fake mount's.
//!
//! A proof tool, never in the product, written under the rules of the core (the workshop's
//! `plans/anneaux-noyau.md`): pure and deterministic (time is an argument, randomness is seeded:
//! two runs of the same seed are identical bit for bit), total (every input gives a result or a
//! typed [`Error`], never a panic), bounded (the memory is fixed at construction, a step does not
//! allocate), and without hidden state ([`Sim::state`] returns all of it, [`Sim::resume`] goes on
//! from it). SI inside: radians, seconds; seconds of arc only through [`arcsec`].
//!
//! The models, their parameters, the sources of the defaults, what is not simulated and what each
//! test proves: `README.md`.

mod geometry;
mod linalg;
mod mechanics;
mod noise;
mod pilot;
mod presets;
mod rng;

pub use geometry::{EARTH_ROTATION_RATE, Geometry, MountKind, PierSide, Sight, Site};
pub use mechanics::{Axis, AxisTruth, Line, Spring, StickSlip};
pub use noise::MAX_TURBULENCE_COMPONENTS;
pub use pilot::{Pilot, PilotOutput};

use geometry::{Model, pier_side};
use linalg::{V3, add, cross, dot, scale, unit};
use mechanics::{AxisState, finite};
use noise::{Components, ou_step, ou_window};
use rng::Rng;

/// Radians per second of arc.
pub const RAD_PER_ARCSEC: f64 = std::f64::consts::PI / 648_000.0;

/// The named conversion at the edge: seconds of arc to radians.
pub fn arcsec(x: f64) -> f64 {
    x * RAD_PER_ARCSEC
}

/// Why an input is refused. `what` names the field.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Error {
    /// A NaN or an infinity.
    NotFinite { what: &'static str },
    /// A finite value outside the field's domain (its documentation says the domain).
    OutOfDomain { what: &'static str },
    /// An instant before the last one given.
    TimeBackwards { last: f64, t: f64 },
    /// A step that reaches `limit`, the end of the third frame to come: a step finishes at most
    /// two frames. Any step no longer than the frame period passes.
    StepTooLong { t: f64, limit: f64 },
    /// The first step comes after the first frame's pose has begun.
    StartsAfterFirstPose { t: f64, pose_start: f64 },
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::NotFinite { what } => write!(f, "{what} is not finite"),
            Error::OutOfDomain { what } => write!(f, "{what} is out of its domain"),
            Error::TimeBackwards { last, t } => write!(f, "t = {t} s comes before {last} s"),
            Error::StepTooLong { t, limit } => write!(
                f,
                "a step to {t} s reaches {limit} s and would finish three frames"
            ),
            Error::StartsAfterFirstPose { t, pose_start } => write!(
                f,
                "the first step, at {t} s, comes after the first pose began, at {pose_start} s"
            ),
        }
    }
}

impl std::error::Error for Error {}

/// Everything the simulation is built from.
#[derive(Clone, Debug, PartialEq)]
pub struct Config {
    /// The seed of every noise and every gap drawn.
    pub seed: u64,
    pub site: Site,
    pub mount: Mount,
    pub measure: Measure,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Mount {
    pub kind: MountKind,
    /// `[primary axis (azimuth, hour angle), secondary axis (altitude, declination)]`.
    pub axes: [Axis; 2],
    pub geometry: Geometry,
}

/// The camera and what is made of its frames.
#[derive(Clone, Debug, PartialEq)]
pub struct Measure {
    /// s: frame k ends at `first_frame_end + k·frame_period`, k ≥ 0. The first step must come no
    /// later than `first_frame_end − exposure`; a step finishes at most one frame.
    pub first_frame_end: f64,
    /// s, > 0.
    pub frame_period: f64,
    /// s, in (0, frame_period]: the pose; a frame is dated at its end.
    pub exposure: f64,
    pub relative: RelativeNoise,
    pub absolute: AbsoluteMeasure,
    pub turbulence: Turbulence,
    pub gaps: Gaps,
}

/// The relative's white noise, drawn at each frame and announced with it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RelativeNoise {
    /// rad²: `[xx, xy, yy]` of (x, y), positive semi-definite.
    pub covariance: [f64; 3],
    /// rad, ≥ 0: the field rotation's.
    pub rotation_sigma: f64,
}

/// The absolute resolution.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AbsoluteMeasure {
    /// ≥ 1: frames 0, every, 2·every… are also solved.
    pub every: u32,
    /// rad, ≥ 0: its white noise per axis, announced with it.
    pub sigma: f64,
    /// s, in [0, (every − 1)·frame_period]: from the frame's end to the result.
    pub latency: f64,
    /// rad, ≥ 0: the slow bias (the distortion), per axis of the camera, stationary.
    pub bias_sigma: f64,
    /// s, > 0: its correlation time.
    pub bias_time: f64,
}

/// The turbulence common to the field (the ground layer), the same for both measurements of a
/// frame: per axis, a sum of OU processes with corners from `low` to `high` (the README).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Turbulence {
    /// rad, ≥ 0: its instantaneous standard deviation per axis. 0 turns it off.
    pub sigma: f64,
    /// Hz, > 0: the flat spectrum's corner, v/L₀.
    pub low: f64,
    /// Hz, > low: the knee, 0.3·v/D.
    pub high: f64,
}

/// The measurements that do not come.
#[derive(Clone, Debug, PartialEq)]
pub struct Gaps {
    /// No measurement from a frame whose pose overlaps one of them.
    pub clouds: Vec<Interval>,
    /// In [0, 1]: the probability that a frame is lost, each independently.
    pub loss: f64,
    /// In [0, 1]: the probability that an absolute resolution fails, each independently.
    pub solve_failure: f64,
}

/// `[start, end)`, s.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Interval {
    pub start: f64,
    pub end: f64,
}

/// The truth at one step.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Truth {
    /// s.
    pub t: f64,
    pub axes: [AxisTruth; 2],
    /// The true sight: the true axes, the geometry's errors and the flexure.
    pub sight: Sight,
    /// The true axes through the ideal geometry: `sight` without the tilt, the cone, the
    /// non-perpendicularity and the flexure.
    pub rigid: Sight,
    /// rad: the flexure's change of the sight's altitude.
    pub flexure: f64,
    /// The side of an EQ, from its true declination axis; none for an alt-az.
    pub pier_side: Option<PierSide>,
}

/// What one step returns.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Step {
    pub truth: Truth,
    /// The side of the pier changed since the last step: the meridian flip, as an event.
    pub flipped: bool,
    /// The frames whose pose ended within this step, in order: at most two, the second only when
    /// a step reaches about a frame period and both ends fall in it (the rounding of a step grid
    /// that matches the frame grid does that).
    pub frames: [Option<Frame>; 2],
    /// The absolute results that became available within this step, in order: at most two
    /// (README, Bounded).
    pub absolutes: [Option<Absolute>; 2],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub index: u64,
    /// s: the end of the pose, the frame's date.
    pub end: f64,
    /// s.
    pub exposure: f64,
    pub relative: Result<Relative, Gap>,
}

/// The relative measurement of a frame: where the held point (the sight) is against the
/// reference frame, in that reference's camera axes, and how the field turned since.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Relative {
    /// The reference's number: it changes at a meridian flip and after a lost registration.
    pub reference: u32,
    /// rad, the gnomonic coordinate along the reference camera's right (the east when its up is
    /// the north).
    pub x: f64,
    /// rad, along the reference camera's up.
    pub y: f64,
    /// rad²: `[xx, xy, yy]`, the noise drawn.
    pub covariance: [f64; 3],
    /// rad, (−π, π]: the change of the camera's position angle since the reference.
    pub rotation: f64,
    /// rad.
    pub rotation_sigma: f64,
}

/// An absolute resolution, returned at the step where it becomes available.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Absolute {
    pub frame: u64,
    /// s: the frame's date, the end of its pose.
    pub date: f64,
    /// s: `date + latency`.
    pub available_at: f64,
    pub fix: Result<Fix, Gap>,
}

/// A position on the sky, in the frame of date.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fix {
    /// rad, [0, 2π).
    pub ra: f64,
    /// rad.
    pub dec: f64,
    /// rad: the white noise drawn, per axis; the slow bias is not in it.
    pub sigma: f64,
}

/// Why a measurement did not come.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gap {
    /// The pose overlapped a cloud.
    Cloud,
    /// The frame was lost.
    Lost,
    /// The pose overlapped a change of the pier's side.
    Flip,
    /// The sight is a quarter turn or more from the reference, or moved half a turn within the
    /// pose: no registration. The next frame takes a new reference.
    Unregistered,
    /// The absolute resolution failed.
    SolveFailed,
}

const RELATIVE: usize = 0;
const ABSOLUTE: usize = 1;
const BIAS: usize = 2;
const TURBULENCE: usize = 3;
const LOSS: usize = 4;
const FAILURE: usize = 5;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Reference {
    s: V3,
    u: V3,
    number: u32,
}

/// The whole mutable state of a simulation: [`Sim::resume`] goes on from it, bit for bit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct State {
    t: f64,
    axes: Option<[AxisState; 2]>,
    /// The last step's sight and up, in the sky's frame (`Model::sky_vector`).
    sight: V3,
    up: V3,
    side: Option<PierSide>,
    /// The last step interval within which the side changed.
    flip: Option<[f64; 2]>,
    /// The frame being integrated.
    frame: u64,
    acc_sight: V3,
    acc_up: V3,
    reference: Option<Reference>,
    next_reference: u32,
    turbulence: [[f64; MAX_TURBULENCE_COMPONENTS]; 2],
    turbulence_t: Option<f64>,
    bias: [f64; 2],
    bias_t: Option<f64>,
    pending: Option<Absolute>,
    rng: [Rng; 6],
}

/// The simulation.
#[derive(Clone, Debug)]
pub struct Sim {
    config: Config,
    model: Model,
    components: Components,
    state: State,
}

impl Sim {
    /// A simulation, before its first step.
    pub fn new(config: Config) -> Result<Sim, Error> {
        validate(&config)?;
        let rng = std::array::from_fn(|i| Rng::new(config.seed, i as u64));
        let state = State {
            t: 0.0,
            axes: None,
            sight: [0.0; 3],
            up: [0.0; 3],
            side: None,
            flip: None,
            frame: 0,
            acc_sight: [0.0; 3],
            acc_up: [0.0; 3],
            reference: None,
            next_reference: 0,
            turbulence: [[0.0; MAX_TURBULENCE_COMPONENTS]; 2],
            turbulence_t: None,
            bias: [0.0; 2],
            bias_t: None,
            pending: None,
            rng,
        };
        Sim::resume(config, state)
    }

    /// A simulation that goes on from `state`, taken from a simulation of the same `config`.
    pub fn resume(config: Config, state: State) -> Result<Sim, Error> {
        validate(&config)?;
        let model = Model::new(config.mount.kind, &config.site, &config.mount.geometry);
        let t = config.measure.turbulence;
        let components = Components::new(t.sigma, t.low, t.high);
        Ok(Sim {
            config,
            model,
            components,
            state,
        })
    }

    /// The whole mutable state.
    pub fn state(&self) -> State {
        self.state
    }

    /// One step: the motor shafts at `motor` (rad) at `t` (s). `t` never goes back; a step
    /// finishes at most two frames (any step up to the frame period does); a step of zero length
    /// is an instantaneous motion. A refused step leaves the simulation as it was.
    pub fn step(&mut self, t: f64, motor: [f64; 2]) -> Result<Step, Error> {
        finite(t, "t")?;
        finite(motor[0], "motor[0]")?;
        finite(motor[1], "motor[1]")?;
        let m = &self.config.measure;
        let axes_cfg = &self.config.mount.axes;
        let (axes, truths) = match self.state.axes {
            Some(mut axes) => {
                if t < self.state.t {
                    return Err(Error::TimeBackwards {
                        last: self.state.t,
                        t,
                    });
                }
                let dt = t - self.state.t;
                // As `integrate` computes the frames' ends, so that the two agree to the bit.
                let limit = m.first_frame_end + (self.state.frame + 2) as f64 * m.frame_period;
                if t >= limit {
                    return Err(Error::StepTooLong { t, limit });
                }
                let a = axes[0].step(&axes_cfg[0], motor[0], dt);
                let b = axes[1].step(&axes_cfg[1], motor[1], dt);
                (axes, [a, b])
            }
            None => {
                let pose_start = m.first_frame_end - m.exposure;
                if t > pose_start {
                    return Err(Error::StartsAfterFirstPose { t, pose_start });
                }
                let (a, ta) = AxisState::start(&axes_cfg[0], motor[0]);
                let (b, tb) = AxisState::start(&axes_cfg[1], motor[1]);
                ([a, b], [ta, tb])
            }
        };
        // A finite motor angle so large that a line's phase overflows gives no angle (and the
        // play's comparisons would hide its NaN): refused before anything is kept.
        for (a, what) in truths.iter().zip(["motor[0]", "motor[1]"]) {
            let parts = [
                a.nominal,
                a.periodic,
                a.backlash,
                a.spring,
                a.stick_slip,
                a.angle,
            ];
            if !parts.iter().all(|x| x.is_finite()) {
                return Err(Error::OutOfDomain { what });
            }
        }
        let theta = [truths[0].angle, truths[1].angle];
        let (sr, ur) = self.model.pointing(theta, false);
        let (sm, um) = self.model.pointing(theta, true);
        let (s, u, flexure) = self.model.flex(sm, um);
        // The camera sees the stars, fixed on the sky: the poses are integrated in the sky's
        // frame, not in the local one, which turns.
        let (s_sky, u_sky) = (self.model.sky_vector(s, t), self.model.sky_vector(u, t));
        let side = pier_side(self.model.kind, theta[1]);
        let truth = Truth {
            t,
            axes: truths,
            sight: self.model.sight(s, u, t),
            rigid: self.model.sight(sr, ur, t),
            flexure,
            pier_side: side,
        };

        let started = self.state.axes.is_some();
        let flipped = started && side != self.state.side;
        if flipped {
            self.state.flip = Some([self.state.t, t]);
            self.state.reference = None;
        }

        let mut frames = [None; 2];
        let mut absolutes = [None; 2];
        self.release(t, &mut absolutes);
        if started {
            let ends = [self.state.t, t];
            let sights = [self.state.sight, s_sky];
            let ups = [self.state.up, u_sky];
            self.integrate(ends, sights, ups, &mut frames, &mut absolutes);
        }

        self.state.t = t;
        self.state.axes = Some(axes);
        self.state.sight = s_sky;
        self.state.up = u_sky;
        self.state.side = side;
        Ok(Step {
            truth,
            flipped,
            frames,
            absolutes,
        })
    }

    /// Moves the pending absolute into `out` if it is available at `t`.
    fn release(&mut self, t: f64, out: &mut [Option<Absolute>; 2]) {
        if let Some(p) = self.state.pending
            && p.available_at <= t
            && let Some(slot) = out.iter_mut().find(|s| s.is_none())
        {
            *slot = self.state.pending.take();
        }
    }

    /// Integrates the sight, linear between the two steps `ends`, into the poses that overlap
    /// them; finishes the frames whose pose ends within, at most two: `step` refuses a step that
    /// reaches the end of a third, so the third pose here only begins.
    fn integrate(
        &mut self,
        [ta, tb]: [f64; 2],
        [sa, sb]: [V3; 2],
        [ua, ub]: [V3; 2],
        frames: &mut [Option<Frame>; 2],
        absolutes: &mut [Option<Absolute>; 2],
    ) {
        let (first, period, exposure) = {
            let m = &self.config.measure;
            (m.first_frame_end, m.frame_period, m.exposure)
        };
        if tb <= ta {
            return;
        }
        for i in 0..3 {
            let w1 = first + self.state.frame as f64 * period;
            let w0 = w1 - exposure;
            let lo = ta.max(w0);
            let hi = tb.min(w1);
            if hi > lo {
                // The integral of the linear interpolant over [lo, hi]: its middle value times
                // the length.
                let f = ((lo + hi) / 2.0 - ta) / (tb - ta);
                let s = add(sa, scale(add(sb, scale(sa, -1.0)), f));
                let u = add(ua, scale(add(ub, scale(ua, -1.0)), f));
                self.state.acc_sight = add(self.state.acc_sight, scale(s, hi - lo));
                self.state.acc_up = add(self.state.acc_up, scale(u, hi - lo));
            }
            if w1 > tb {
                return;
            }
            let frame = self.finish(w0, w1);
            if let Some(slot) = frames.get_mut(i) {
                *slot = Some(frame);
            }
            self.release(tb, absolutes);
        }
    }

    /// Makes the measurements of the frame whose pose is [w0, w1].
    fn finish(&mut self, w0: f64, w1: f64) -> Frame {
        let cfg = &self.config.measure;
        let index = self.state.frame;
        let st = &mut self.state;
        let mean_sight = unit(st.acc_sight);
        let mean_up = st.acc_up;
        st.acc_sight = [0.0; 3];
        st.acc_up = [0.0; 3];
        st.frame += 1;

        // Every draw is made whatever the outcome, so that the gaps leave the noises as they are.
        let lost = st.rng[LOSS].uniform() < cfg.gaps.loss;
        let solved = index.is_multiple_of(u64::from(cfg.absolute.every));
        let failed = solved && st.rng[FAILURE].uniform() < cfg.gaps.solve_failure;
        let turbulence = turbulence_means(
            &self.components,
            &mut st.turbulence,
            &mut st.turbulence_t,
            &mut st.rng[TURBULENCE],
            w0,
            w1,
        );
        let c = cfg.relative.covariance;
        let (n1, n2, n3) = {
            let r = &mut st.rng[RELATIVE];
            (r.normal(), r.normal(), r.normal())
        };
        let l11 = c[0].sqrt();
        let l21 = if l11 > 0.0 { c[1] / l11 } else { 0.0 };
        let l22 = (c[2] - l21 * l21).max(0.0).sqrt();
        let noise = [l11 * n1, l21 * n1 + l22 * n2];
        let rotation_noise = cfg.relative.rotation_sigma * n3;

        let bias_noise = if solved {
            let a = cfg.absolute;
            let r = &mut st.rng[BIAS];
            for b in &mut st.bias {
                *b = match st.bias_t {
                    None => a.bias_sigma * r.normal(),
                    Some(t0) => ou_step(*b, a.bias_sigma, a.bias_time, w1 - t0, r),
                };
            }
            st.bias_t = Some(w1);
            let r = &mut st.rng[ABSOLUTE];
            [
                st.bias[0] + a.sigma * r.normal(),
                st.bias[1] + a.sigma * r.normal(),
            ]
        } else {
            [0.0; 2]
        };

        let flip = st.flip.is_some_and(|[a, b]| w0 < b && w1 > a);
        let cloud = cfg.gaps.clouds.iter().any(|c| w0 < c.end && w1 > c.start);
        let gap = if flip {
            Some(Gap::Flip)
        } else if cloud {
            Some(Gap::Cloud)
        } else if lost {
            Some(Gap::Lost)
        } else {
            None
        };

        // The mean sight, the mean up made perpendicular to it, the camera's right.
        let camera = mean_sight.and_then(|s| {
            let u = add(mean_up, scale(s, -dot(mean_up, s)));
            unit(u).map(|u| (s, u, cross(u, s)))
        });
        let seen = camera.and_then(|(s, u, r)| {
            unit(add(
                s,
                add(scale(r, turbulence[0]), scale(u, turbulence[1])),
            ))
            .map(|v| (v, s, u, r))
        });

        let relative = match (gap, seen) {
            (Some(g), _) => Err(g),
            (None, None) => {
                st.reference = None;
                Err(Gap::Unregistered)
            }
            (None, Some((v, s, u, _))) => {
                let reference = *st.reference.get_or_insert_with(|| {
                    st.next_reference += 1;
                    Reference {
                        s,
                        u,
                        number: st.next_reference - 1,
                    }
                });
                let d = dot(v, reference.s);
                if d <= 0.0 {
                    st.reference = None;
                    Err(Gap::Unregistered)
                } else {
                    let right = cross(reference.u, reference.s);
                    let up_p = add(reference.u, scale(s, -dot(reference.u, s)));
                    let turn = dot(cross(up_p, u), s).atan2(dot(up_p, u));
                    Ok(Relative {
                        reference: reference.number,
                        x: dot(v, right) / d + noise[0],
                        y: dot(v, reference.u) / d + noise[1],
                        covariance: c,
                        rotation: linalg::wrap_pi(-turn + rotation_noise),
                        rotation_sigma: cfg.relative.rotation_sigma,
                    })
                }
            }
        };

        if solved {
            let fix = match (gap, seen) {
                (Some(g), _) => Err(g),
                (None, None) => Err(Gap::Unregistered),
                (None, Some(_)) if failed => Err(Gap::SolveFailed),
                (None, Some((v, _, u, r))) => {
                    let p = add(v, add(scale(r, bias_noise[0]), scale(u, bias_noise[1])));
                    match unit(p) {
                        Some(p) => Ok(Fix {
                            ra: linalg::wrap_tau(p[1].atan2(p[0])),
                            dec: p[2].clamp(-1.0, 1.0).asin(),
                            sigma: cfg.absolute.sigma,
                        }),
                        None => Err(Gap::Unregistered),
                    }
                }
            };
            // The latency's bound keeps the last result from waiting still (README, Bounded).
            self.state.pending = Some(Absolute {
                frame: index,
                date: w1,
                available_at: w1 + cfg.absolute.latency,
                fix,
            });
        }

        Frame {
            index,
            end: w1,
            exposure: cfg.exposure,
            relative,
        }
    }
}

/// The turbulence's mean over the pose [w0, w1], per camera axis: each component advanced to w0,
/// then drawn jointly with its integral to w1.
fn turbulence_means(
    c: &Components,
    x: &mut [[f64; MAX_TURBULENCE_COMPONENTS]; 2],
    last: &mut Option<f64>,
    rng: &mut Rng,
    w0: f64,
    w1: f64,
) -> [f64; 2] {
    let mut mean = [0.0; 2];
    for (axis, m) in x.iter_mut().zip(&mut mean) {
        for ((x, &s), &tc) in axis.iter_mut().zip(&c.sigma).zip(&c.t_corr).take(c.count) {
            let start = match *last {
                None => s * rng.normal(),
                // The poses do not overlap (exposure ≤ frame period): a pose that starts before
                // the last one ended does so by the rounding of their ends, and starts with it.
                Some(t0) => ou_step(*x, s, tc, (w0 - t0).max(0.0), rng),
            };
            let (end, integral) = ou_window(start, s, tc, w1 - w0, rng);
            *x = end;
            *m += integral / (w1 - w0);
        }
    }
    *last = Some(w1);
    mean
}

const AXIS_FIELDS: [[&str; 6]; 2] = [
    [
        "mount.axes[0].reduction",
        "mount.axes[0].lines",
        "mount.axes[0].backlash",
        "mount.axes[0].spring.kappa",
        "mount.axes[0].spring.tau",
        "mount.axes[0].stick_slip",
    ],
    [
        "mount.axes[1].reduction",
        "mount.axes[1].lines",
        "mount.axes[1].backlash",
        "mount.axes[1].spring.kappa",
        "mount.axes[1].spring.tau",
        "mount.axes[1].stick_slip",
    ],
];

pub(crate) fn validate_site(site: &Site) -> Result<(), Error> {
    finite(site.latitude, "site.latitude")?;
    finite(site.longitude, "site.longitude")?;
    finite(site.gmst_at_zero, "site.gmst_at_zero")?;
    if site.latitude.abs() > std::f64::consts::FRAC_PI_2 {
        return Err(Error::OutOfDomain {
            what: "site.latitude",
        });
    }
    Ok(())
}

fn validate(c: &Config) -> Result<(), Error> {
    fn domain(ok: bool, what: &'static str) -> Result<(), Error> {
        if ok {
            Ok(())
        } else {
            Err(Error::OutOfDomain { what })
        }
    }
    validate_site(&c.site)?;
    for (axis, names) in c.mount.axes.iter().zip(&AXIS_FIELDS) {
        axis.validate(names)?;
    }
    let g = &c.mount.geometry;
    finite(g.tilt[0], "mount.geometry.tilt")?;
    finite(g.tilt[1], "mount.geometry.tilt")?;
    finite(g.cone, "mount.geometry.cone")?;
    finite(
        g.non_perpendicularity,
        "mount.geometry.non_perpendicularity",
    )?;
    finite(g.flexure, "mount.geometry.flexure")?;

    let m = &c.measure;
    finite(m.first_frame_end, "measure.first_frame_end")?;
    finite(m.frame_period, "measure.frame_period")?;
    finite(m.exposure, "measure.exposure")?;
    domain(m.frame_period > 0.0, "measure.frame_period")?;
    domain(
        m.exposure > 0.0 && m.exposure <= m.frame_period,
        "measure.exposure",
    )?;

    let r = &m.relative;
    for x in r.covariance {
        finite(x, "measure.relative.covariance")?;
    }
    let [xx, xy, yy] = r.covariance;
    domain(
        xx >= 0.0 && yy >= 0.0 && xy * xy <= xx * yy,
        "measure.relative.covariance",
    )?;
    finite(r.rotation_sigma, "measure.relative.rotation_sigma")?;
    domain(r.rotation_sigma >= 0.0, "measure.relative.rotation_sigma")?;

    let a = &m.absolute;
    domain(a.every >= 1, "measure.absolute.every")?;
    finite(a.sigma, "measure.absolute.sigma")?;
    domain(a.sigma >= 0.0, "measure.absolute.sigma")?;
    finite(a.latency, "measure.absolute.latency")?;
    domain(
        a.latency >= 0.0 && a.latency <= f64::from(a.every - 1) * m.frame_period,
        "measure.absolute.latency",
    )?;
    finite(a.bias_sigma, "measure.absolute.bias_sigma")?;
    domain(a.bias_sigma >= 0.0, "measure.absolute.bias_sigma")?;
    finite(a.bias_time, "measure.absolute.bias_time")?;
    domain(a.bias_time > 0.0, "measure.absolute.bias_time")?;

    let t = &m.turbulence;
    finite(t.sigma, "measure.turbulence.sigma")?;
    finite(t.low, "measure.turbulence.low")?;
    finite(t.high, "measure.turbulence.high")?;
    domain(t.sigma >= 0.0, "measure.turbulence.sigma")?;
    domain(t.low > 0.0, "measure.turbulence.low")?;
    domain(t.high > t.low, "measure.turbulence.high")?;

    let gaps = &m.gaps;
    for cloud in &gaps.clouds {
        finite(cloud.start, "measure.gaps.clouds")?;
        finite(cloud.end, "measure.gaps.clouds")?;
        domain(cloud.start < cloud.end, "measure.gaps.clouds")?;
    }
    finite(gaps.loss, "measure.gaps.loss")?;
    domain((0.0..=1.0).contains(&gaps.loss), "measure.gaps.loss")?;
    finite(gaps.solve_failure, "measure.gaps.solve_failure")?;
    domain(
        (0.0..=1.0).contains(&gaps.solve_failure),
        "measure.gaps.solve_failure",
    )?;
    Ok(())
}
