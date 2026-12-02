// SOURCE: cyclops — 4_Firmware/fusion/src/lib.rs, the fusion of the absolute and the relative aim
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! `cyclops-fusion`: the fusion of the absolute and the relative aim on the same frame (#245).
//!
//! A frame gives a **relative** aim `r_k` (the held point's displacement against a fixed reference,
//! almost always) and sometimes an **absolute** one `a_k` (a plate solution of the same frame, so
//! at the same date). Both are positions in the tangent plane (ξ, η), in radians, each with its
//! 2×2 covariance. Their difference `a_k − r_k = b` is the bias between the relative reference and
//! the sky, independent of the mount's motion and of the latency (the workshop's
//! `syntheses/2026-10-18-modele-boucle-fermee.md` § 2, point 4; its annex C § 3.1).
//!
//! [`Fusion`] keeps the estimate b̂ of b and its covariance, and returns for each frame the fused
//! aim `r_k + b̂` with its covariance — the only aim the holding filter receives:
//! - **the fusion**: a complementary filter of time constant `T_b`,
//!   `b̂ ← b̂ + α(a_k − r_k − b̂)`, `α = 1 − e^(−Δt/T_b)`, its covariance propagated exactly for
//!   that gain under a random walk of b of declared density;
//! - **the guards**: a pair whose `a_k − r_k − b̂` is beyond a Mahalanobis distance designates a
//!   faulty way — the absolute when the disagreement is isolated, the relative when it persists
//!   (the rule is on [`Verdict`]); neither enters b̂;
//! - **the change of reference** ([`Fusion::rereference`]): the new reference is anchored on the
//!   last aim returned, so that the aim stays continuous;
//! - **the fallback**: without a usable relative, the absolute alone, marked as such, with its
//!   latency.
//!
//! A brick of the core, ring 0 (the workshop's `plans/anneaux-noyau.md`): pure and deterministic
//! (the dates are arguments, no clock, no I/O, no thread, no global state, no randomness), total
//! (every input gives a result or a typed [`Error`], never a panic, and a refused input leaves the
//! state as it was), bounded (a [`Fusion`] is a few dozen scalars, fixed at construction; nothing
//! allocates). SI inside: radians, seconds, radians², radians² per second.

mod sym;

use std::fmt;

/// A position in the tangent plane, `[ξ, η]`, in radians.
pub type Vector = [f64; 2];

/// A 2×2 covariance of a [`Vector`], in rad². It must be exactly symmetric (`c[0][1] == c[1][0]`):
/// a caller that rounds it asymmetrically symmetrizes it first, `(C + Cᵀ)/2`.
pub type Covariance = [[f64; 2]; 2];

/// The tuning of a [`Fusion`]. Every field is checked by [`Fusion::new`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Config {
    /// `T_b`, in s: the time constant of b̂, finite and > 0 (30 to 100 s in the matter, annex C
    /// § 3.1). A pair after a time Δt since the last update of b̂ enters it with the weight
    /// `α = 1 − e^(−Δt/T_b)`.
    pub time_constant: f64,
    /// `q_b`, in rad²/s: the density of the random walk of b, on each axis, finite and ≥ 0. It
    /// does not change the gain; it is what makes the covariance of b̂ honest between updates:
    /// `P(t) = P + q_b·(t − t_b)·I`.
    pub drift_density: f64,
    /// `k`, dimensionless: the Mahalanobis distance beyond which a pair disagrees with b̂, finite
    /// and > 0. Under a consistent filter, a pair is beyond it with the probability `e^(−k²/2)`
    /// (the χ² of two degrees of freedom).
    pub gate: f64,
    /// `N`: the number of consecutive disagreeing pairs, mutually consistent, that designate the
    /// relative as faulty; at least 2 (with 1 the absolute would never be blamed).
    pub confirmations: u32,
}

/// One aim of a frame: its date, its position and its covariance.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Measure {
    /// The frame's date, in s, on the clock of the commands (the middle of the exposure). Any
    /// origin; finite.
    pub date: f64,
    /// The position, in rad; finite.
    pub position: Vector,
    /// Its covariance, in rad²: finite, exactly symmetric, positive definite (positive
    /// semi-definite for an anchor, [`Fusion::rereference`]).
    pub covariance: Covariance,
}

/// An absolute aim: a plate solution of the frame, and its latency.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Absolute {
    /// The solution, at the frame's date.
    pub measure: Measure,
    /// The time from the frame's date to the solution, in s; finite and ≥ 0. The fusion does not
    /// use it: it is returned with the absolute in fallback, for the filter that receives it.
    pub latency: f64,
}

/// Where a returned aim comes from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Source {
    /// `r_k + b̂`: the relative of the frame, carried into the sky by b̂.
    Fused,
    /// The absolute alone, the fallback: it is available `latency` seconds after its date.
    Absolute { latency: f64 },
}

/// What the fusion did with a frame. `distance` is the Mahalanobis distance of
/// `a_k − r_k − b̂` under `P(t_k) + Σ_a + Σ_r`, dimensionless.
///
/// **The rule that designates the faulty way.** A single frame cannot tell: `a − r − b̂` is all it
/// has, and either term may be wrong. The history can. A plate solution stands alone, solved anew
/// on each frame: its gross errors (a false match, a bad extraction) are isolated. A registration
/// is made against a fixed reference: when it goes wrong (a shifted reference, a mismatch, a shock
/// that moved the stars against it) it stays wrong, frame after frame, by the same amount. So:
/// - a disagreeing pair is first blamed on the **absolute** ([`Verdict::AbsoluteRejected`]);
/// - when `N` consecutive pairs disagree with b̂ and agree with each other — each candidate
///   `a − r` within the gate of the first one of the run, under the sum of their covariances and
///   of the drift between them — the **relative** is designated ([`Verdict::RelativeFaulty`]): the
///   absolutes agree on another bias, the reference has moved;
/// - a pair that agrees with b̂ ends the run; so does a change of reference.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Verdict {
    /// A relative alone: the fused aim with b̂ as it is, not updated.
    Relative,
    /// The first pair, with no b̂ yet: b̂ is set to `a − r`, unchecked, and the aim is the
    /// absolute's position (that is `r + b̂`), returned as fused.
    Anchored,
    /// The pair agrees with b̂ (`distance ≤ k`): b̂ is updated, and the fused aim uses it.
    Agreed { distance: f64 },
    /// The pair disagrees, and the absolute is blamed: it does not enter b̂, and the fused aim
    /// uses b̂ as it was.
    AbsoluteRejected { distance: f64 },
    /// The pair disagrees for the `N`-th time in a row, consistently: the relative is designated
    /// faulty. The aim is the absolute alone; b̂ is not touched; the relative is ignored from now
    /// on, until ring 2 changes the reference ([`Fusion::rereference`]).
    RelativeFaulty { distance: f64 },
    /// No usable relative (absent, or designated faulty and not yet replaced): the absolute alone.
    Fallback,
}

/// The aim returned for a frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Aim {
    /// The frame's date, in s.
    pub date: f64,
    /// The aim in the sky's tangent plane, in rad.
    pub position: Vector,
    /// Its covariance, in rad², exactly symmetric.
    pub covariance: Covariance,
    /// Fused, or the absolute alone with its latency.
    pub source: Source,
    /// What the guards and the fusion did with the frame.
    pub verdict: Verdict,
}

/// The estimate of b, the bias between the relative reference and the sky.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bias {
    /// The date of its last update or anchoring, `t_b`, in s.
    pub date: f64,
    /// b̂, in rad.
    pub position: Vector,
    /// Its covariance at `date`, in rad². At a later date t it is
    /// `covariance + q_b·(t − date)·I`.
    pub covariance: Covariance,
}

/// Which input a refusal is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Input {
    Relative,
    Absolute,
    Anchor,
}

/// Why an input is refused. A refused input leaves the [`Fusion`] as it was.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Error {
    /// `time_constant` is not finite and > 0.
    TimeConstantOutOfDomain,
    /// `drift_density` is not finite and ≥ 0.
    DriftDensityOutOfDomain,
    /// `gate` is not finite and > 0.
    GateOutOfDomain,
    /// `confirmations` is below 2.
    ConfirmationsOutOfDomain,
    /// A frame with neither a relative nor an absolute.
    EmptyFrame,
    /// A date or a position of the input is NaN or infinite.
    NotFinite { input: Input },
    /// The covariance of the input has a term that is NaN or infinite.
    CovarianceNotFinite { input: Input },
    /// The covariance of the input is not exactly symmetric.
    NotSymmetric { input: Input },
    /// The covariance of the input is not positive definite (semi-definite for an anchor).
    NotPositiveDefinite { input: Input },
    /// The latency of the absolute is not finite and ≥ 0.
    LatencyOutOfDomain,
    /// The relative and the absolute of a frame do not have the same date: they are not of the
    /// same frame.
    DateMismatch { relative: f64, absolute: f64 },
    /// The frame is not later than the last frame returned.
    DateNotIncreasing { previous: f64, date: f64 },
    /// A relative alone, and no b̂ yet: it has no place in the sky. A pair, or an absolute then
    /// a change of reference, anchors it.
    NotAnchored,
    /// A relative alone, while the relative is designated faulty: ring 2 changes the reference.
    RelativeFaulty,
    /// A change of reference before any aim was returned: there is nothing to anchor it on.
    NoAimToAnchor,
    /// The anchor is not at the date of the last aim returned.
    AnchorNotLastFrame { last: f64, anchor: f64 },
    /// A computed quantity is not representable: a sum overflows, or a sum of covariances is no
    /// longer positive definite after rounding.
    NotRepresentable,
}

impl fmt::Display for Input {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Input::Relative => "the relative",
            Input::Absolute => "the absolute",
            Input::Anchor => "the anchor",
        })
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Error::TimeConstantOutOfDomain => {
                write!(f, "the time constant must be finite and > 0 s")
            }
            Error::DriftDensityOutOfDomain => {
                write!(f, "the drift density must be finite and ≥ 0 rad²/s")
            }
            Error::GateOutOfDomain => write!(f, "the gate must be finite and > 0"),
            Error::ConfirmationsOutOfDomain => write!(f, "the confirmations must be at least 2"),
            Error::EmptyFrame => write!(f, "a frame needs a relative, an absolute, or both"),
            Error::NotFinite { input } => write!(f, "{input}: a date or a position is not finite"),
            Error::CovarianceNotFinite { input } => {
                write!(f, "{input}: a term of the covariance is not finite")
            }
            Error::NotSymmetric { input } => {
                write!(f, "{input}: the covariance is not exactly symmetric")
            }
            Error::NotPositiveDefinite { input } => {
                write!(f, "{input}: the covariance is not positive definite")
            }
            Error::LatencyOutOfDomain => write!(f, "the latency must be finite and ≥ 0 s"),
            Error::DateMismatch { relative, absolute } => write!(
                f,
                "the relative is dated {relative} s and the absolute {absolute} s: not one frame"
            ),
            Error::DateNotIncreasing { previous, date } => write!(
                f,
                "a frame at {date} s after the frame at {previous} s: the dates must increase"
            ),
            Error::NotAnchored => write!(f, "a relative alone before any bias is anchored"),
            Error::RelativeFaulty => {
                write!(f, "the relative is designated faulty: change the reference")
            }
            Error::NoAimToAnchor => write!(f, "a change of reference before any aim"),
            Error::AnchorNotLastFrame { last, anchor } => write!(
                f,
                "the anchor is dated {anchor} s, the last aim {last} s: they must be one frame"
            ),
            Error::NotRepresentable => write!(f, "a computed quantity is not representable"),
        }
    }
}

impl std::error::Error for Error {}

/// A run of disagreeing pairs that agree with each other: its first candidate `a − r`, the sum of
/// its two covariances, its date, and its length.
#[derive(Clone, Copy, Debug)]
struct Run {
    date: f64,
    candidate: Vector,
    covariance: Covariance,
    count: u32,
}

/// The fusion: b̂, the last aim returned, the run of disagreements, and whether the relative is
/// designated faulty.
#[derive(Clone, Debug)]
pub struct Fusion {
    config: Config,
    bias: Option<Bias>,
    last: Option<Aim>,
    run: Option<Run>,
    relative_faulty: bool,
}

/// The inputs of a frame, checked, as the three cases the fusion knows.
enum Frame<'a> {
    Relative(&'a Measure),
    Absolute(&'a Absolute),
    Pair(&'a Measure, &'a Absolute),
}

/// What a frame changes, computed before anything is committed.
struct Next {
    aim: Aim,
    bias: Option<Bias>,
    run: Option<Run>,
    relative_faulty: bool,
}

fn check_measure(m: &Measure, input: Input, semi: bool) -> Result<(), Error> {
    if !m.date.is_finite() || !m.position.iter().all(|v| v.is_finite()) {
        return Err(Error::NotFinite { input });
    }
    sym::check(&m.covariance, semi).map_err(|fault| match fault {
        sym::Fault::Infinite => Error::CovarianceNotFinite { input },
        sym::Fault::Asymmetric => Error::NotSymmetric { input },
        sym::Fault::Indefinite => Error::NotPositiveDefinite { input },
    })
}

fn add(x: &Vector, y: &Vector) -> Vector {
    [x[0] + y[0], x[1] + y[1]]
}

fn sub(x: &Vector, y: &Vector) -> Vector {
    [x[0] - y[0], x[1] - y[1]]
}

fn finite(v: &Vector) -> bool {
    v.iter().all(|x| x.is_finite())
}

impl Fusion {
    /// A fusion with no b̂ yet. Refuses a [`Config`] outside its domain.
    pub fn new(config: Config) -> Result<Self, Error> {
        if !(config.time_constant.is_finite() && config.time_constant > 0.0) {
            return Err(Error::TimeConstantOutOfDomain);
        }
        if !(config.drift_density.is_finite() && config.drift_density >= 0.0) {
            return Err(Error::DriftDensityOutOfDomain);
        }
        if !(config.gate.is_finite() && config.gate > 0.0) {
            return Err(Error::GateOutOfDomain);
        }
        if config.confirmations < 2 {
            return Err(Error::ConfirmationsOutOfDomain);
        }
        Ok(Fusion {
            config,
            bias: None,
            last: None,
            run: None,
            relative_faulty: false,
        })
    }

    /// The estimate of b, once anchored.
    pub fn bias(&self) -> Option<Bias> {
        self.bias
    }

    /// Fuses one frame: its relative, its absolute, or both (then at the same date). Returns the
    /// aim the holding filter receives, or why the frame is refused — and then nothing changes.
    pub fn frame(
        &mut self,
        relative: Option<&Measure>,
        absolute: Option<&Absolute>,
    ) -> Result<Aim, Error> {
        if let Some(r) = relative {
            check_measure(r, Input::Relative, false)?;
        }
        if let Some(a) = absolute {
            check_measure(&a.measure, Input::Absolute, false)?;
            if !(a.latency.is_finite() && a.latency >= 0.0) {
                return Err(Error::LatencyOutOfDomain);
            }
        }
        let frame = match (relative, absolute) {
            (None, None) => return Err(Error::EmptyFrame),
            (Some(r), None) => Frame::Relative(r),
            (None, Some(a)) => Frame::Absolute(a),
            (Some(r), Some(a)) => {
                if r.date != a.measure.date {
                    return Err(Error::DateMismatch {
                        relative: r.date,
                        absolute: a.measure.date,
                    });
                }
                Frame::Pair(r, a)
            }
        };
        let date = match frame {
            Frame::Relative(r) | Frame::Pair(r, _) => r.date,
            Frame::Absolute(a) => a.measure.date,
        };
        if let Some(last) = &self.last
            && date <= last.date
        {
            return Err(Error::DateNotIncreasing {
                previous: last.date,
                date,
            });
        }
        let next = match frame {
            Frame::Relative(_) if self.relative_faulty => return Err(Error::RelativeFaulty),
            Frame::Relative(r) => self.relative(r)?,
            Frame::Pair(_, a) if self.relative_faulty => self.fallback(a, Verdict::Fallback),
            Frame::Absolute(a) => self.fallback(a, Verdict::Fallback),
            Frame::Pair(r, a) => self.pair(r, a)?,
        };
        let aim = next.aim;
        if !finite(&aim.position) || !sym::finite(&aim.covariance) {
            return Err(Error::NotRepresentable);
        }
        if let Some(b) = &next.bias
            && (!finite(&b.position) || !sym::finite(&b.covariance))
        {
            return Err(Error::NotRepresentable);
        }
        self.bias = next.bias;
        self.run = next.run;
        self.relative_faulty = next.relative_faulty;
        self.last = Some(aim);
        Ok(aim)
    }

    /// Changes the relative reference (ring 2 does so on a rotation beyond its threshold, a loss
    /// of stars, or a relative designated faulty). `anchor` is the position, **in the new
    /// reference**, of the frame of the last aim returned, at its date, with its covariance
    /// (positive semi-definite: zero is accepted). The new b̂ is `last aim − anchor`, of
    /// covariance `Σ_last + Σ_anchor`: the last aim, re-expressed in the new reference, is
    /// unchanged, and the aims after it are continuous with it.
    ///
    /// That covariance assumes the anchor's error independent of the last aim's — exact when the
    /// last frame is measured against a new reference made of other frames. When the new reference
    /// is made of the last frame itself (anchor 0, covariance 0), the frame's own registration
    /// noise is common to both: with a fused last aim it cancels, and `Σ_last` overstates b̂'s
    /// covariance by `Σ_r`; with an absolute alone, it is missing, and `Σ_last = Σ_a` understates
    /// it by `Σ_r` (`README.md`, « The change of reference »).
    pub fn rereference(&mut self, anchor: &Measure) -> Result<(), Error> {
        check_measure(anchor, Input::Anchor, true)?;
        let last = self.last.ok_or(Error::NoAimToAnchor)?;
        if anchor.date != last.date {
            return Err(Error::AnchorNotLastFrame {
                last: last.date,
                anchor: anchor.date,
            });
        }
        let bias = Bias {
            date: last.date,
            position: sub(&last.position, &anchor.position),
            covariance: sym::add(&last.covariance, &anchor.covariance),
        };
        if !finite(&bias.position) || !sym::finite(&bias.covariance) {
            return Err(Error::NotRepresentable);
        }
        self.bias = Some(bias);
        self.run = None;
        self.relative_faulty = false;
        Ok(())
    }

    /// The covariance of b̂ at `date`: `P + q_b·(date − t_b)·I`.
    fn predicted(&self, bias: &Bias, date: f64) -> Covariance {
        sym::add_isotropic(
            &bias.covariance,
            self.config.drift_density * (date - bias.date),
        )
    }

    fn relative(&self, r: &Measure) -> Result<Next, Error> {
        let bias = self.bias.ok_or(Error::NotAnchored)?;
        let p = self.predicted(&bias, r.date);
        Ok(Next {
            aim: Aim {
                date: r.date,
                position: add(&r.position, &bias.position),
                covariance: sym::add(&r.covariance, &p),
                source: Source::Fused,
                verdict: Verdict::Relative,
            },
            bias: Some(bias),
            run: self.run,
            relative_faulty: false,
        })
    }

    fn fallback(&self, a: &Absolute, verdict: Verdict) -> Next {
        Next {
            aim: Aim {
                date: a.measure.date,
                position: a.measure.position,
                covariance: a.measure.covariance,
                source: Source::Absolute { latency: a.latency },
                verdict,
            },
            bias: self.bias,
            run: self.run,
            relative_faulty: self.relative_faulty,
        }
    }

    fn pair(&self, r: &Measure, a: &Absolute) -> Result<Next, Error> {
        let date = r.date;
        let am = &a.measure;
        let noise = sym::add(&am.covariance, &r.covariance);
        let candidate = sub(&am.position, &r.position);
        let Some(bias) = self.bias else {
            // No b̂ yet: α = 1. b̂ = a − r, of covariance Σ_a + Σ_r; the aim r + b̂ is a.
            return Ok(Next {
                aim: Aim {
                    date,
                    position: am.position,
                    covariance: am.covariance,
                    source: Source::Fused,
                    verdict: Verdict::Anchored,
                },
                bias: Some(Bias {
                    date,
                    position: candidate,
                    covariance: noise,
                }),
                run: None,
                relative_faulty: false,
            });
        };
        let p = self.predicted(&bias, date);
        let innovation = sub(&candidate, &bias.position);
        let distance =
            sym::distance(&innovation, &sym::add(&p, &noise)).ok_or(Error::NotRepresentable)?;

        if distance <= self.config.gate {
            // α = 1 − e^(−Δt/T_b), and 1 − α = e^(−Δt/T_b), each computed on its own side.
            let x = (date - bias.date) / self.config.time_constant;
            let keep = (-x).exp();
            let alpha = -(-x).exp_m1();
            let position = [
                bias.position[0] + alpha * innovation[0],
                bias.position[1] + alpha * innovation[1],
            ];
            // b̂⁺ − b = (1−α)(b̂ − b) + α(n_a − n_r): the Joseph form of a scalar gain.
            let covariance = sym::add(
                &sym::scale(keep * keep, &p),
                &sym::scale(alpha * alpha, &noise),
            );
            // r + b̂⁺ − aim = (1−α)(n_r + b̂ − b) + α·n_a.
            let aim_covariance = sym::add(
                &sym::scale(keep * keep, &sym::add(&r.covariance, &p)),
                &sym::scale(alpha * alpha, &am.covariance),
            );
            return Ok(Next {
                aim: Aim {
                    date,
                    position: add(&r.position, &position),
                    covariance: aim_covariance,
                    source: Source::Fused,
                    verdict: Verdict::Agreed { distance },
                },
                bias: Some(Bias {
                    date,
                    position,
                    covariance,
                }),
                run: None,
                relative_faulty: false,
            });
        }

        // A disagreement: does it continue a run of disagreements that agree with each other?
        let continued = match self.run {
            Some(run) => {
                let between = sym::add_isotropic(
                    &sym::add(&noise, &run.covariance),
                    self.config.drift_density * (date - run.date),
                );
                let gap = sym::distance(&sub(&candidate, &run.candidate), &between)
                    .ok_or(Error::NotRepresentable)?;
                (gap <= self.config.gate).then_some(run)
            }
            None => None,
        };
        let run = match continued {
            Some(run) => Run {
                count: run.count + 1,
                ..run
            },
            None => Run {
                date,
                candidate,
                covariance: noise,
                count: 1,
            },
        };
        if run.count >= self.config.confirmations {
            let mut next = self.fallback(a, Verdict::RelativeFaulty { distance });
            next.run = None;
            next.relative_faulty = true;
            return Ok(next);
        }
        Ok(Next {
            aim: Aim {
                date,
                position: add(&r.position, &bias.position),
                covariance: sym::add(&r.covariance, &p),
                source: Source::Fused,
                verdict: Verdict::AbsoluteRejected { distance },
            },
            bias: Some(bias),
            run: Some(run),
            relative_faulty: false,
        })
    }
}
