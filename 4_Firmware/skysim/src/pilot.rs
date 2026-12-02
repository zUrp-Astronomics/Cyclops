// SOURCE: cyclops — 4_Firmware/skysim/src/pilot.rs, a kinematic pilot: sidereal tracking plus a commanded rate offset
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! A kinematic pilot, to drive the simulation without the fake mount: it tracks a target at the
//! sidereal rate, plus a commanded offset of rate, through the **ideal** geometry, and gives the
//! motor angles `reduction · θ`. It is not a model of TeenAstro: no pointing model, no tick, no
//! clipping, no backlash compensation, no slew. A German EQ flips once, from `Flipped` to
//! `Normal`, when the hour angle reaches `flip_hour_angle`, at once.

use crate::geometry::{Model, MountKind, PierSide};
use crate::linalg::{wrap_pi, wrap_tau};
use crate::mechanics::finite;
use crate::{Config, Error, validate_site};

/// What the pilot gives at an instant.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PilotOutput {
    /// rad: the motor shafts' angles, `reduction · θ`.
    pub motor: [f64; 2],
    /// rad: the axes' angles of the ideal mount pointing at the target.
    pub axes: [f64; 2],
    /// rad: the target's `[ra, dec]` now, ra in [0, 2π).
    pub target: [f64; 2],
    pub pier_side: Option<PierSide>,
}

/// The pilot. Its whole state is in it: it is `Copy`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pilot {
    model: Model,
    reduction: [f64; 2],
    /// The target `[ra, dec]` at `t_rate`, ra unwrapped.
    at_rate: [f64; 2],
    /// rad/s, `[d ra/dt, d dec/dt]`.
    rate: [f64; 2],
    t_rate: f64,
    /// −2πk, so that the first hour angle is in (−π, π] and the next ones continuous.
    ha_offset: f64,
    last_t: f64,
    last_theta1: Option<f64>,
    side: Option<PierSide>,
    flip_hour_angle: f64,
}

impl Pilot {
    /// A pilot on `target` (`[ra, dec]`, rad) from `t` (s), with no rate offset. Only the
    /// mount's kind, its reductions and the site are taken from `config`. `flip_hour_angle` (rad,
    /// in (−π, π)) is where a German EQ flips; the others ignore it.
    pub fn new(
        config: &Config,
        target: [f64; 2],
        t: f64,
        flip_hour_angle: f64,
    ) -> Result<Pilot, Error> {
        validate_site(&config.site)?;
        let reduction = [
            config.mount.axes[0].reduction,
            config.mount.axes[1].reduction,
        ];
        for r in reduction {
            finite(r, "mount.axes.reduction")?;
            if r == 0.0 {
                return Err(Error::OutOfDomain {
                    what: "mount.axes.reduction",
                });
            }
        }
        finite(target[0], "target.ra")?;
        finite(target[1], "target.dec")?;
        if target[1].abs() > std::f64::consts::FRAC_PI_2 {
            return Err(Error::OutOfDomain { what: "target.dec" });
        }
        finite(t, "t")?;
        finite(flip_hour_angle, "flip_hour_angle")?;
        if flip_hour_angle.abs() >= std::f64::consts::PI {
            return Err(Error::OutOfDomain {
                what: "flip_hour_angle",
            });
        }
        let model = Model::new(config.mount.kind, &config.site, &crate::Geometry::PERFECT);
        let ha = model.lst(t) - target[0];
        let mut pilot = Pilot {
            model,
            reduction,
            at_rate: target,
            rate: [0.0; 2],
            t_rate: t,
            ha_offset: wrap_pi(ha) - ha,
            last_t: t,
            last_theta1: None,
            side: None,
            flip_hour_angle,
        };
        pilot.side = match config.mount.kind {
            MountKind::AltAz => None,
            MountKind::ForkEq => Some(PierSide::Normal),
            MountKind::GermanEq => Some(if wrap_pi(ha) < flip_hour_angle {
                PierSide::Flipped
            } else {
                PierSide::Normal
            }),
        };
        Ok(pilot)
    }

    fn target(&self, t: f64) -> [f64; 2] {
        let dt = t - self.t_rate;
        [
            self.at_rate[0] + self.rate[0] * dt,
            self.at_rate[1] + self.rate[1] * dt,
        ]
    }

    fn check_time(&self, t: f64) -> Result<(), Error> {
        finite(t, "t")?;
        if t < self.last_t {
            return Err(Error::TimeBackwards {
                last: self.last_t,
                t,
            });
        }
        Ok(())
    }

    /// From `t` (s) on, the target moves at `rate` (rad/s, `[d ra/dt, d dec/dt]`) on the sky,
    /// on top of the sidereal tracking.
    pub fn set_rate(&mut self, t: f64, rate: [f64; 2]) -> Result<(), Error> {
        self.check_time(t)?;
        finite(rate[0], "rate[0]")?;
        finite(rate[1], "rate[1]")?;
        self.at_rate = self.target(t);
        self.rate = rate;
        self.t_rate = t;
        self.last_t = t;
        Ok(())
    }

    /// The motor angles at `t` (s), never before the last instant given.
    pub fn at(&mut self, t: f64) -> Result<PilotOutput, Error> {
        self.check_time(t)?;
        let [ra, dec] = self.target(t);
        if dec.abs() > std::f64::consts::FRAC_PI_2 {
            return Err(Error::OutOfDomain { what: "target.dec" });
        }
        let ha = self.model.lst(t) - ra + self.ha_offset;
        if self.side == Some(PierSide::Flipped) && ha >= self.flip_hour_angle {
            self.side = Some(PierSide::Normal);
        }
        let mut theta = self.model.ideal_angles(ha, dec);
        match self.model.kind {
            MountKind::AltAz => {
                if let Some(prev) = self.last_theta1 {
                    theta[0] = prev + wrap_pi(theta[0] - prev);
                }
            }
            MountKind::ForkEq => {}
            MountKind::GermanEq => {
                if self.side == Some(PierSide::Flipped) {
                    theta = [ha + std::f64::consts::PI, std::f64::consts::PI - dec];
                }
            }
        }
        self.last_theta1 = Some(theta[0]);
        self.last_t = t;
        Ok(PilotOutput {
            motor: [self.reduction[0] * theta[0], self.reduction[1] * theta[1]],
            axes: theta,
            target: [wrap_tau(ra), dec],
            pier_side: self.side,
        })
    }
}
