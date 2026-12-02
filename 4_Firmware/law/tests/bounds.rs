// SOURCE: cyclops — 4_Firmware/law/tests/bounds.rs, the bounds of value and of step
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! The bounds are held exactly, in floating point; under a large error the command saturates,
//! its steps stay bounded, and the loop comes back without overshoot beyond the computed
//! tolerance; the first step is bounded against the initial command.

// The two axes are indexed together across several arrays: a range reads plainer than zips.
#![allow(clippy::needless_range_loop)]

mod common;

use common::*;
use cyclops_law::{Bounds, Input, Law, Outcome, Vector};

fn input(date: f64, deviation: Vector, drift: Vector, periodic: Vector) -> Input {
    Input {
        date,
        deviation,
        drift,
        periodic,
        confidence: 1.0,
        response: eq_response(40.0_f64.to_radians()),
        time_constant: 2.0,
        dead_zone: 0.0,
    }
}

fn command(outcome: Outcome) -> cyclops_law::Command {
    match outcome {
        Outcome::Command(c) => c,
        Outcome::Wait { next } => panic!("a wait until {next}"),
    }
}

/// 20 000 calls on random inputs, bounds and previous commands, many of them binding, and many
/// where `u_previous ± step`, rounded, is more than `step` away from `u_previous` (counted): every
/// component holds `|u| ≤ value` and
/// `|u − u_previous| ≤ step` as computed in floating point, not only in the reals; a component
/// held by a bound is at that bound (exactly at ±value; within two ulps of the step, the rounding
/// of `u_previous + step` pulled back); a free one is the formula, `M̂⁻¹·bracket` written
/// independently, within 10⁻¹³ of its scale.
#[test]
fn the_bounds_are_held_exactly() {
    let mut rng = Rng::new(20);
    let mut binding = [0usize; 2];
    let mut rounded = 0usize;
    for k in 0..20_000 {
        let value = [rng.uniform() * 1e-4, rng.uniform() * 1e-4];
        let step = [rng.uniform() * 3e-5, rng.uniform() * 3e-5];
        let previous = [
            (2.0 * rng.uniform() - 1.0) * value[0],
            (2.0 * rng.uniform() - 1.0) * value[1],
        ];
        let bounds = Bounds {
            value,
            step,
            period: 1.0,
        };
        let mut law = Law::from_command(bounds, previous).unwrap();
        let mut r = || (2.0 * rng.uniform() - 1.0) * 2e-4;
        let x = input(k as f64, [r(), r()], [r(), r()], [r(), r()]);
        let c = command(law.step(&x).unwrap());
        let inv = inverse(&x.response);
        let bracket: Vector =
            std::array::from_fn(|i| x.deviation[i] / x.time_constant - x.drift[i] - x.periodic[i]);
        let raw = apply(&inv, bracket);
        for j in 0..2 {
            if (previous[j] + step[j]) - previous[j] > step[j]
                || previous[j] - (previous[j] - step[j]) > step[j]
            {
                rounded += 1;
            }
            let u = c.command[j];
            assert!(u.abs() <= value[j], "|u| = {u:e} above {:e}", value[j]);
            assert!(
                (u - previous[j]).abs() <= step[j],
                "a step of {:e} above {:e}",
                (u - previous[j]).abs(),
                step[j]
            );
            if c.value_bound[j] {
                assert_eq!(u, value[j].copysign(raw[j]));
                assert!(raw[j].abs() > value[j]);
            }
            if c.step_bound[j] {
                let gap = step[j] - (u - previous[j]).abs();
                let ulp = (previous[j].abs() + step[j]).next_up() - (previous[j].abs() + step[j]);
                assert!(gap <= 2.0 * ulp, "the step is {gap:e} short of its bound");
                assert!((raw[j] - previous[j]).abs() > step[j]);
                assert_eq!((u - previous[j]).signum(), (raw[j] - previous[j]).signum());
            }
            if c.value_bound[j] || c.step_bound[j] {
                binding[j] += 1;
            } else {
                let scale = inv[j][0].abs() * bracket[0].abs() + inv[j][1].abs() * bracket[1].abs();
                assert!(
                    (u - raw[j]).abs() <= 1e-13 * scale,
                    "u = {u:e}, the formula {:e}",
                    raw[j]
                );
            }
        }
    }
    assert!(
        binding.iter().all(|&b| b > 5_000),
        "too few binding: {binding:?}"
    );
    assert!(
        rounded > 1_000,
        "too few roundings above the step: {rounded}"
    );
}

/// Under a large initial error (300″, −200″) with the noise, the drift and the board's bounds: the
/// command saturates at its bound of value (exactly), every step from the null initial command on
/// is within its bound, and the loop comes back.
///
/// The overshoot's tolerance, per axis, computed: once out of saturation (the step bound, 2″/s,
/// is above the linear law's largest step `h/T_c·value`, 0.94″/s: it does not bind on the way
/// back), the loop is linear. Its homogeneous part decays without changing sign
/// (`e ← (1 − h/T_c)·e`); what can overshoot is the observer's lag behind the mount's
/// `d_eff = d + (M − M̂)·u`, which changes as u leaves its bound for its rest `−M⁻¹·d`: a total
/// variation of at most `D_i = Σ_j |(M − M̂)_ij|·(value_j + |u_rest,j|)` on axis i, which moves e by
/// at most `L·D_i` ([`windup_gain`]). Plus the noise, 6σ_e,i. After 200 s the deviation is back
/// within 6σ_e,i.
#[test]
fn a_large_error_saturates_within_its_steps_and_returns_without_overshoot() {
    let s = standard();
    let bounds = loose_bounds(&s);
    assert!(
        (0..2).all(|j| bounds.step[j] > s.h / s.time_constant * bounds.value[j]),
        "the step bound would bind on the way back"
    );
    let initial = [300.0 * ARCSEC, -200.0 * ARCSEC];
    let start = State {
        deviation: initial,
        estimate: initial,
        drift: [0.0, 0.0],
    };
    let mut law = Law::new(bounds).unwrap();
    let trace = run(&s, &mut law, start, 2400, 21, &|_| 1.0);
    let issued = commands(&trace);

    let mut previous = [0.0, 0.0];
    for c in &issued {
        for j in 0..2 {
            assert!(c.command[j].abs() <= bounds.value[j]);
            assert!((c.command[j] - previous[j]).abs() <= bounds.step[j]);
        }
        previous = c.command;
    }
    assert!(
        issued[0].step_bound.iter().all(|&b| b),
        "the first step was not bounded"
    );
    for j in 0..2 {
        assert!(
            issued
                .iter()
                .any(|c| c.value_bound[j] && c.command[j].abs() == bounds.value[j]),
            "column {j} never saturated"
        );
    }

    let sigma = variances(&s)[0];
    let gain = windup_gain(&s);
    let rest = apply(&inverse(&s.truth), s.drift).map(|x| -x);
    for i in 0..2 {
        let d: f64 = (0..2)
            .map(|j| (s.truth[i][j] - s.response[i][j]).abs() * (bounds.value[j] + rest[j].abs()))
            .sum();
        let tolerance = gain * d + 6.0 * sigma[i];
        let side = initial[i].signum();
        let overshoot = trace
            .iter()
            .map(|x| -side * x.deviation[i])
            .fold(0.0, f64::max);
        assert!(
            overshoot <= tolerance,
            "axis {i}: an overshoot of {}″, the tolerance {}″",
            overshoot / ARCSEC,
            tolerance / ARCSEC
        );
        let back = trace[1600..]
            .iter()
            .map(|x| x.deviation[i].abs())
            .fold(0.0, f64::max);
        assert!(
            back <= 6.0 * sigma[i],
            "axis {i}: not back, {}″",
            back / ARCSEC
        );
    }
}

/// The first step is bounded against the initial command: by default null, or the offset the
/// board already carries. Asked for the rest from (0.8·value, −0.5·value), the first command is
/// one step towards it on each column; asked for much, from the default, it is one step from 0.
#[test]
fn the_first_step_is_bounded_against_the_initial_command() {
    let bounds = Bounds {
        value: VALUE,
        step: [0.5 * ARCSEC, 0.25 * ARCSEC],
        period: 1.0,
    };
    let initial = [0.8 * VALUE[0], -0.5 * VALUE[1]];
    let mut law = Law::from_command(bounds, initial).unwrap();
    assert_eq!(law.last(), (initial, None));
    let c = command(law.step(&input(0.0, [0.0; 2], [0.0; 2], [0.0; 2])).unwrap());
    assert_eq!(c.step_bound, [true, true]);
    assert_eq!(c.value_bound, [false, false]);
    for j in 0..2 {
        let towards = -initial[j].signum();
        let step = c.command[j] - initial[j];
        assert_eq!(step.signum(), towards);
        assert!(step.abs() <= bounds.step[j] && bounds.step[j] - step.abs() < 1e-20);
    }
    assert_eq!(law.last(), (c.command, Some(0.0)));

    let mut law = Law::new(bounds).unwrap();
    assert_eq!(law.last(), ([0.0, 0.0], None));
    let big = [100.0 * ARCSEC, -100.0 * ARCSEC];
    let c = command(law.step(&input(0.0, big, [0.0; 2], [0.0; 2])).unwrap());
    assert_eq!(c.command, [bounds.step[0], -bounds.step[1]]);
    assert_eq!(c.step_bound, [true, true]);
}
