// SOURCE: cyclops — 4_Firmware/skysim/src/mechanics.rs, from a motor shaft's angle to its axis's angle
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! One axis's mechanics, from the motor shaft's angle φ to the axis's angle θ, in four elements in
//! series, each of which turns off on its own:
//!
//! 1. the drive: `x₁ = φ / reduction + Σ A·sin(k·φ + ψ)` (the reduction, the periodic error's lines);
//! 2. the backlash, a play of width J: `x₂` stays put while `x₁` moves within ±J/2 of it;
//! 3. the spring: `x₃ = x₂ − w`, where the wind-up w takes κ of every motion of `x₂` and releases it
//!    with the time constant τ — (κ, τ) chosen by the direction of that motion;
//! 4. the stick-slip: θ stays put while the stress `x₃ − θ` is within the breakaway, then slips to
//!    the residual stress.

use crate::Error;

/// One line of the periodic error: `amplitude · sin(k·φ + phase)` on the axis, φ the motor shaft's
/// angle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Line {
    /// Cycles per motor turn (radians of phase per radian of φ); any finite value, not an integer
    /// in general: 200 for the full step of a 200-step motor, 50 for its electrical period, below
    /// 1 for a stage after the motor.
    pub k: f64,
    /// rad, on the axis.
    pub amplitude: f64,
    /// rad, at φ = 0.
    pub phase: f64,
}

/// The first order of the transmission's elasticity, for one direction of motion: κ of a motion
/// arrives with the time constant τ, the rest at once. A step Δ of the drive gives the axis
/// `Δ·[(1 − κ) + κ·(1 − e^(−t/τ))]`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spring {
    /// The fraction that lags, in [0, 1). 0 turns the spring off.
    pub kappa: f64,
    /// s, > 0.
    pub tau: f64,
}

/// The stick-slip of the axis's bearing: the axis sticks while the stress of the train on it is
/// within `breakaway`, then slips at once to the stress `residual`. At a constant drive rate v it
/// is a sawtooth of amplitude `breakaway − residual` and period `(breakaway − residual)/v`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StickSlip {
    /// rad, ≥ 0. 0 turns it off.
    pub breakaway: f64,
    /// rad, in [0, breakaway].
    pub residual: f64,
}

/// One axis's mechanics.
#[derive(Clone, Debug, PartialEq)]
pub struct Axis {
    /// Motor turns per axis turn: finite, non-zero; its sign is the motor's sense.
    pub reduction: f64,
    /// The periodic error's lines. None turns the periodic error off.
    pub lines: Vec<Line>,
    /// rad, on the axis, ≥ 0: the lost motion at each reversal. 0 turns it off.
    pub backlash: f64,
    /// `[towards increasing θ, towards decreasing θ]`.
    pub spring: [Spring; 2],
    pub stick_slip: StickSlip,
}

impl Axis {
    /// An axis with its reduction and every effect off.
    pub fn rigid(reduction: f64) -> Self {
        Axis {
            reduction,
            lines: Vec::new(),
            backlash: 0.0,
            spring: [Spring {
                kappa: 0.0,
                tau: 1.0,
            }; 2],
            stick_slip: StickSlip {
                breakaway: 0.0,
                residual: 0.0,
            },
        }
    }

    pub(crate) fn validate(&self, which: &'static [&'static str; 6]) -> Result<(), Error> {
        let [reduction, line, backlash, kappa, tau, stick] = *which;
        finite(self.reduction, reduction)?;
        if self.reduction == 0.0 {
            return Err(Error::OutOfDomain { what: reduction });
        }
        for l in &self.lines {
            finite(l.k, line)?;
            finite(l.amplitude, line)?;
            finite(l.phase, line)?;
        }
        finite(self.backlash, backlash)?;
        if self.backlash < 0.0 {
            return Err(Error::OutOfDomain { what: backlash });
        }
        for s in &self.spring {
            finite(s.kappa, kappa)?;
            finite(s.tau, tau)?;
            if !(0.0..1.0).contains(&s.kappa) {
                return Err(Error::OutOfDomain { what: kappa });
            }
            if s.tau <= 0.0 {
                return Err(Error::OutOfDomain { what: tau });
            }
        }
        let ss = self.stick_slip;
        finite(ss.breakaway, stick)?;
        finite(ss.residual, stick)?;
        if ss.residual < 0.0 || ss.residual > ss.breakaway {
            return Err(Error::OutOfDomain { what: stick });
        }
        Ok(())
    }
}

pub(crate) fn finite(x: f64, what: &'static str) -> Result<(), Error> {
    if x.is_finite() {
        Ok(())
    } else {
        Err(Error::NotFinite { what })
    }
}

/// One axis's truth at one instant: its angle, and each element's contribution to it, so that
/// `angle = nominal + periodic + backlash + spring + stick_slip` (to the rounding of the sums).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AxisTruth {
    /// rad, the motor shaft's angle given.
    pub motor: f64,
    /// rad, `motor / reduction`.
    pub nominal: f64,
    /// rad, the lines' sum.
    pub periodic: f64,
    /// rad, `x₂ − x₁`, within ±backlash/2.
    pub backlash: f64,
    /// rad, `x₃ − x₂`, minus the wind-up.
    pub spring: f64,
    /// rad, `θ − x₃`.
    pub stick_slip: f64,
    /// rad, the axis's true angle θ.
    pub angle: f64,
}

/// The state of one axis's mechanics between two steps.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct AxisState {
    /// x₂, the output of the backlash.
    played: f64,
    /// w, the spring's wind-up.
    windup: f64,
    /// 0 while the drive has moved towards increasing θ last, 1 towards decreasing.
    direction: usize,
    /// θ, the output of the stick-slip.
    angle: f64,
}

impl AxisState {
    /// The state at the first step: the play centred, the spring relaxed, no stress.
    pub(crate) fn start(axis: &Axis, phi: f64) -> (Self, AxisTruth) {
        let (nominal, periodic) = drive(axis, phi);
        let x1 = nominal + periodic;
        let state = AxisState {
            played: x1,
            windup: 0.0,
            direction: 0,
            angle: x1,
        };
        let truth = AxisTruth {
            motor: phi,
            nominal,
            periodic,
            backlash: 0.0,
            spring: 0.0,
            stick_slip: 0.0,
            angle: x1,
        };
        (state, truth)
    }

    /// Moves the axis to the motor angle `phi`, `dt` seconds (≥ 0) after the last step. The motion
    /// of the drive is taken as linear in time across the step: the spring's update is exact for
    /// it.
    pub(crate) fn step(&mut self, axis: &Axis, phi: f64, dt: f64) -> AxisTruth {
        let (nominal, periodic) = drive(axis, phi);
        let x1 = nominal + periodic;

        let half = axis.backlash / 2.0;
        let before = self.played;
        if x1 - self.played > half {
            self.played = x1 - half;
        } else if x1 - self.played < -half {
            self.played = x1 + half;
        }
        let x2 = self.played;

        let dx2 = x2 - before;
        if dx2 > 0.0 {
            self.direction = 0;
        } else if dx2 < 0.0 {
            self.direction = 1;
        }
        let s = axis.spring[self.direction];
        // dw/dt = κ·dx₂/dt − w/τ with dx₂/dt constant over the step:
        // w₁ = w₀·e^(−dt/τ) + κ·dx₂·(τ/dt)·(1 − e^(−dt/τ)), the last factor → 1 as dt → 0.
        let u = dt / s.tau;
        let gain = if u > 0.0 { -(-u).exp_m1() / u } else { 1.0 };
        self.windup = self.windup * (-u).exp() + s.kappa * dx2 * gain;
        let x3 = x2 - self.windup;

        let stress = x3 - self.angle;
        let ss = axis.stick_slip;
        if stress.abs() > ss.breakaway {
            self.angle = x3 - ss.residual.copysign(stress);
        }

        AxisTruth {
            motor: phi,
            nominal,
            periodic,
            backlash: x2 - x1,
            spring: x3 - x2,
            stick_slip: self.angle - x3,
            angle: self.angle,
        }
    }
}

fn drive(axis: &Axis, phi: f64) -> (f64, f64) {
    let periodic = axis
        .lines
        .iter()
        .map(|l| l.amplitude * (l.k * phi + l.phase).sin())
        .sum();
    (phi / axis.reduction, periodic)
}
