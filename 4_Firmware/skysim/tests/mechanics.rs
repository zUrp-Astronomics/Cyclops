// SOURCE: cyclops — 4_Firmware/skysim/tests/mechanics.rs, each mechanical effect alone against its formula
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! Each mechanical effect, alone, gives what its formula says: the line its sinusoid in the motor
//! angle, the backlash its lost motion at each reversal, the spring its first order to a step, by
//! direction, the stick-slip its sawtooth. The tolerances are rounding: every formula here is exact
//! for the inputs given (the spring's update is exact for a drive linear across a step).

mod common;

use common::*;
use cyclops_skysim::{Axis, AxisTruth, Config, Line, MountKind, Sim, Spring, StickSlip};

/// A simulation whose azimuth axis is `axis`, the rest quiet.
fn sim(axis: Axis) -> Sim {
    let mut c: Config = quiet(MountKind::AltAz);
    c.mount.axes[0] = axis;
    c.measure.first_frame_end = 1e6;
    c.measure.frame_period = 1e6;
    c.measure.exposure = 1.0;
    Sim::new(c).unwrap()
}

fn axis_at(sim: &mut Sim, t: f64, phi: f64) -> AxisTruth {
    sim.step(t, [phi, 0.0]).unwrap().truth.axes[0]
}

fn sum(a: &AxisTruth) -> f64 {
    a.nominal + a.periodic + a.backlash + a.spring + a.stick_slip
}

#[test]
fn a_line_alone_is_its_sinusoid_in_the_motor_angle() {
    let (k, amplitude, phase) = (23.37, 40.0 * ARCSEC, 0.9);
    let mut axis = Axis::rigid(16.0);
    axis.lines.push(Line {
        k,
        amplitude,
        phase,
    });
    let mut s = sim(axis);
    // Forwards, backwards, still, jumps: the line depends on φ only, not on the path.
    let phis = [0.0, 0.3, 1.7, 1.2, 1.2, -4.0, 25.0, 24.999, 1000.5];
    for (i, &phi) in phis.iter().enumerate() {
        let a = axis_at(&mut s, i as f64, phi);
        let expected = amplitude * (k * phi + phase).sin();
        assert!((a.periodic - expected).abs() < 1e-18, "φ = {phi}");
        assert_eq!(a.nominal, phi / 16.0);
        assert_eq!([a.backlash, a.spring, a.stick_slip], [0.0; 3]);
        assert!((a.angle - phi / 16.0 - expected).abs() < 1e-15);
    }
}

#[test]
fn with_every_effect_off_the_axis_is_the_motor_over_the_reduction() {
    let mut s = sim(Axis::rigid(-16.0));
    for i in 0..50 {
        let phi = (i as f64 * 0.37).sin() * 30.0;
        let a = axis_at(&mut s, i as f64 * 0.01, phi);
        assert_eq!(a.angle, phi / -16.0);
        assert_eq!(a.angle, sum(&a));
    }
}

#[test]
fn the_backlash_alone_loses_its_width_at_each_reversal() {
    let j = 60.0 * ARCSEC;
    let r = 16.0;
    let mut axis = Axis::rigid(r);
    axis.backlash = j;
    let mut s = sim(axis);
    // The play starts centred: the first motion loses j/2.
    let a = axis_at(&mut s, 0.0, 0.0);
    assert_eq!(a.angle, 0.0);
    let dphi = 1e-4;
    let mut t = 0.0;
    let mut phi = 0.0;
    let mut go = |s: &mut Sim, n: usize, d: f64, phi: &mut f64| -> Vec<AxisTruth> {
        (0..n)
            .map(|_| {
                *phi += d;
                t += 0.01;
                axis_at(s, t, *phi)
            })
            .collect()
    };
    let fwd = go(&mut s, 2000, dphi, &mut phi);
    let top = fwd.last().unwrap().angle;
    assert!((top - (phi / r - j / 2.0)).abs() < 1e-15);
    // Reverse: the axis stands still while the motor crosses the play, j·r of motor angle.
    let back = go(&mut s, 2000, -dphi, &mut phi);
    let still = (j * r / dphi).floor() as usize;
    for a in &back[..still] {
        assert_eq!(a.angle, top);
        assert!(a.backlash.abs() <= j / 2.0 + 1e-18);
    }
    // Then it follows, the motion lost being j: on the way back the axis is at φ/r + j/2.
    let end = back.last().unwrap();
    assert!((end.angle - (phi / r + j / 2.0)).abs() < 1e-15);
    let travelled = top - end.angle;
    let motor_travel = 2000.0 * dphi / r;
    assert!((motor_travel - travelled - j).abs() < 1e-15);
    // And again forwards: j lost again.
    let fwd2 = go(&mut s, 2000, dphi, &mut phi);
    assert!((fwd2.last().unwrap().angle - end.angle - (motor_travel - j)).abs() < 1e-15);
}

#[test]
fn the_spring_alone_answers_a_step_with_its_first_order_by_direction() {
    let up = Spring {
        kappa: 0.2,
        tau: 1.5,
    };
    let down = Spring {
        kappa: 0.35,
        tau: 0.4,
    };
    let r = 250.0;
    let mut axis = Axis::rigid(r);
    axis.spring = [up, down];
    let mut s = sim(axis);
    axis_at(&mut s, 0.0, 0.0);
    // A step of the motor at t = 0 (a zero-length step), then the motor stands still.
    let delta = 20.0 * ARCSEC;
    for (sign, spring, t0) in [(1.0, up, 0.0), (-1.0, down, 120.0)] {
        let x0 = if sign > 0.0 { 0.0 } else { delta };
        let target = x0 + sign * delta;
        // Still until t0: the last step's wind-up is e^(−100/τ) of itself, nothing.
        axis_at(&mut s, t0, x0 * r);
        let a = axis_at(&mut s, t0, target * r);
        // At once, 1 − κ of it.
        assert!((a.angle - (x0 + sign * delta * (1.0 - spring.kappa))).abs() < 1e-17);
        for i in 1..=200 {
            let t = i as f64 * 0.1;
            let a = axis_at(&mut s, t0 + t, target * r);
            let expected = x0
                + sign
                    * delta
                    * ((1.0 - spring.kappa) + spring.kappa * (1.0 - (-t / spring.tau).exp()));
            assert!(
                (a.angle - expected).abs() < 1e-17,
                "t = {t}: {} vs {expected}",
                a.angle
            );
            assert!((a.spring - (a.angle - target)).abs() < 1e-18);
        }
    }
}

#[test]
fn the_spring_is_exact_whatever_the_step_on_a_ramp() {
    // A ramp of the drive at v from rest: the wind-up is κ·v·τ·(1 − e^(−t/τ)), whatever the
    // steps that sample it.
    let spring = Spring {
        kappa: 0.2,
        tau: 1.5,
    };
    let v = 15.0 * ARCSEC;
    let r = 250.0;
    for dt in [0.01, 0.1, 0.7] {
        let mut axis = Axis::rigid(r);
        axis.spring = [spring; 2];
        let mut s = sim(axis);
        axis_at(&mut s, 0.0, 0.0);
        let n = (10.0 / dt) as usize;
        for i in 1..=n {
            let t = i as f64 * dt;
            let a = axis_at(&mut s, t, r * v * t);
            let windup = spring.kappa * v * spring.tau * (1.0 - (-t / spring.tau).exp());
            assert!((a.spring + windup).abs() < 1e-17, "dt = {dt}, t = {t}");
        }
    }
}

#[test]
fn the_stick_slip_alone_is_a_sawtooth() {
    let (breakaway, residual) = (2.0 * ARCSEC, 0.5 * ARCSEC);
    let r = 16.0;
    let mut axis = Axis::rigid(r);
    axis.stick_slip = StickSlip {
        breakaway,
        residual,
    };
    let mut s = sim(axis);
    axis_at(&mut s, 0.0, 0.0);
    let v = 15.0 * ARCSEC; // rad/s on the axis
    let dt = 0.001;
    let mut slips = Vec::new();
    let mut last = 0.0;
    for i in 1..=20_000 {
        let t = i as f64 * dt;
        let a = axis_at(&mut s, t, r * v * t);
        let stress = -a.stick_slip;
        assert!(stress <= breakaway + 1e-18 && stress >= -1e-18);
        if a.angle != last {
            // A slip leaves the residual stress.
            assert!((stress - residual).abs() < 1e-18);
            slips.push(t);
            last = a.angle;
        }
    }
    // Period (breakaway − residual)/v, after a first stick of breakaway/v.
    let period = (breakaway - residual) / v;
    assert!((slips[0] - breakaway / v).abs() <= dt);
    for w in slips.windows(2) {
        assert!((w[1] - w[0] - period).abs() <= dt + 1e-9, "{}", w[1] - w[0]);
    }
    assert!(slips.len() > 100);
}

#[test]
fn the_contributions_add_up_to_the_angle() {
    let c = Config::demo_altaz();
    let mut s = Sim::new(c).unwrap();
    for i in 0..3000 {
        let t = i as f64 * 0.01;
        let phi = [(t * 0.7).sin() * 0.05 + t * 0.002, -(t * 0.3).cos() * 0.02];
        let step = s.step(t, phi).unwrap();
        for a in step.truth.axes {
            assert!((sum(&a) - a.angle).abs() < 1e-15);
        }
    }
}
