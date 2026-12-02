// SOURCE: cyclops — 4_Firmware/skysim/tests/measure.rs, the measurements against their models
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! The measurements: with every effect off they are centred on the target with the noise they
//! announce; a measure dated t is the mean of the sight over [t − E, t]; the field rotation of an
//! alt-az is the change of the parallactic angle; the turbulence has the variance and the frame to
//! frame correlation its model gives over a pose; the absolute's bias is slow and stationary; the
//! absolute comes after its latency, each one once; the gaps are typed, and come at their rate.
//!
//! The statistical tolerances are 5 standard deviations of the estimator (the effective number of
//! samples counted where they are correlated): with the seeds fixed the tests are deterministic,
//! and a seed that failed would be one chance in a few million, not a tuning.

mod common;

use common::*;
use cyclops_skysim::{
    Config, EARTH_ROTATION_RATE, Gap, Interval, Line, MountKind, Pilot, Sim, Step,
};

fn lst(c: &Config, t: f64) -> f64 {
    c.site.gmst_at_zero + c.site.longitude + EARTH_ROTATION_RATE * t
}

fn relatives(steps: &[Step]) -> Vec<(f64, cyclops_skysim::Relative)> {
    steps
        .iter()
        .flat_map(|s| s.frames.iter().flatten())
        .filter_map(|f| f.relative.ok().map(|r| (f.end, r)))
        .collect()
}

#[test]
fn with_every_effect_off_the_measures_are_centred_on_the_target_with_their_announced_noise() {
    let (sx, sy, rho) = (0.15 * ARCSEC, 0.25 * ARCSEC, 0.3);
    let (s_rot, s_abs) = (2.0 * ARCSEC, 2.0 * ARCSEC);
    for kind in [MountKind::AltAz, MountKind::GermanEq] {
        let mut c = quiet(kind);
        c.seed = 7;
        c.measure.relative.covariance = [sx * sx, rho * sx * sy, sy * sy];
        c.measure.relative.rotation_sigma = s_rot;
        c.measure.absolute.sigma = s_abs;
        let target = [lst(&c, 0.0) + 0.7, 0.6];
        let steps = run(&c, target, 0.0, 0.1, 6001);
        let rel = relatives(&steps);
        let n = rel.len() as f64;
        assert_eq!(rel.len(), 6000);
        let x: Vec<f64> = rel.iter().map(|(_, r)| r.x).collect();
        let y: Vec<f64> = rel.iter().map(|(_, r)| r.y).collect();
        assert!(mean(&x).abs() < 5.0 * sx / n.sqrt());
        assert!(mean(&y).abs() < 5.0 * sy / n.sqrt());
        assert!((variance(&x) / (sx * sx) - 1.0).abs() < 5.0 * (2.0 / n).sqrt());
        assert!((variance(&y) / (sy * sy) - 1.0).abs() < 5.0 * (2.0 / n).sqrt());
        let cov = x.iter().zip(&y).map(|(a, b)| a * b).sum::<f64>() / n;
        assert!((cov / (sx * sy) - rho).abs() < 5.0 / n.sqrt());
        assert!(
            rel.iter()
                .all(|(_, r)| r.covariance == c.measure.relative.covariance)
        );

        // The rotation: the change of the camera's position angle since the reference, plus its
        // noise. On the EQ it does not turn; on the alt-az it is the parallactic angle's change,
        // the angle taken at the middle of each pose.
        let phi = c.site.latitude;
        let q = |t: f64| {
            let ha = lst(&c, t) - target[0];
            ha.sin()
                .atan2(phi.tan() * target[1].cos() - target[1].sin() * ha.cos())
        };
        let turn: Vec<f64> = rel
            .iter()
            .map(|(end, r)| match kind {
                MountKind::AltAz => wrap_pi(r.rotation - (q(end - 0.05) - q(0.05))),
                _ => r.rotation,
            })
            .collect();
        assert!(mean(&turn).abs() < 5.0 * s_rot / n.sqrt());
        assert!((variance(&turn) / (s_rot * s_rot) - 1.0).abs() < 5.0 * (2.0 / n).sqrt());
        if kind == MountKind::AltAz {
            // The field did turn, far beyond the noise.
            let total = q(600.0) - q(0.05);
            assert!(total.abs() > 100.0 * s_rot, "{total}");
        }

        let fixes: Vec<[f64; 2]> = steps
            .iter()
            .flat_map(|s| s.absolutes.iter().flatten())
            .map(|a| {
                let f = a.fix.unwrap();
                assert_eq!(f.sigma, s_abs);
                offsets(target, [f.ra, f.dec])
            })
            .collect();
        let m = fixes.len() as f64;
        assert_eq!(fixes.len(), 600);
        for axis in 0..2 {
            let e: Vec<f64> = fixes.iter().map(|o| o[axis]).collect();
            assert!(mean(&e).abs() < 5.0 * s_abs / m.sqrt());
            assert!((variance(&e) / (s_abs * s_abs) - 1.0).abs() < 5.0 * (2.0 / m).sqrt());
        }
    }
}

/// A fork EQ whose target moves north at `v` rad/s, on an hour circle: a great circle, at a
/// uniform speed. The mean of the sight over a pose is then its middle, exactly.
fn moving_north(c: &Config, v: f64, dt: f64, steps: usize) -> Vec<Step> {
    let mut pilot = Pilot::new(c, [lst(c, 0.0) - 0.4, 0.3], 0.0, 0.0).unwrap();
    pilot.set_rate(0.0, [0.0, v]).unwrap();
    let mut sim = Sim::new(c.clone()).unwrap();
    (0..steps)
        .map(|i| {
            let t = i as f64 * dt;
            sim.step(t, pilot.at(t).unwrap().motor).unwrap()
        })
        .collect()
}

#[test]
fn a_measure_dated_t_is_the_mean_of_the_sight_over_the_pose_before_t() {
    let v = 50.0 * ARCSEC;
    for exposure in [0.1, 0.04] {
        let mut c = quiet(MountKind::ForkEq);
        c.measure.exposure = exposure;
        let steps = moving_north(&c, v, 0.001, 3011);
        let middle = |end: f64| 0.3 + v * (end - exposure / 2.0);
        let reference = middle(0.1);
        let rel = relatives(&steps);
        assert_eq!(rel.len(), 30);
        for (end, r) in rel {
            // The camera's up is the north: y is the declination's change, in gnomonic form.
            let want = (middle(end) - reference).tan();
            assert!((r.y - want).abs() < 1e-13, "{end}: {} vs {want}", r.y);
            assert!(r.x.abs() < 1e-13);
            // Not the sample at the date: that one is v·E/2 further.
            let at_end = (0.3 + v * end - reference).tan();
            assert!((r.y - at_end).abs() > 0.49 * v * exposure);
        }
        for a in steps.iter().flat_map(|s| s.absolutes.iter().flatten()) {
            let f = a.fix.unwrap();
            assert!((f.dec - middle(a.date)).abs() < 1e-13);
        }
    }
}

#[test]
fn a_line_whose_period_is_the_pose_is_averaged_out_of_the_measure() {
    // The motor at a constant rate; a line of 30″ whose period in time is the pose, E = 0.1 s:
    // the truth carries it, the measure does not. What remains is second order: the line's
    // amplitude times the motion within a pose, plus its square.
    let amplitude = 30.0 * ARCSEC;
    let r = 250.0;
    let v = 0.001; // rad/s on the axis
    let k = std::f64::consts::TAU / (0.1 * r * v);
    let mut with = quiet(MountKind::ForkEq);
    // At every frame end the line is at its crest: k·r·v·t_end is a whole number of turns.
    with.mount.axes[1].lines.push(Line {
        k,
        amplitude,
        phase: std::f64::consts::FRAC_PI_2 - k * r * 0.2,
    });
    let without = quiet(MountKind::ForkEq);
    let mut a = Sim::new(with).unwrap();
    let mut b = Sim::new(without).unwrap();
    let mut compared = 0;
    for i in 0..3011 {
        let t = i as f64 * 0.001;
        let motor = [r * 0.5, r * (0.2 + v * t)];
        let (sa, sb) = (a.step(t, motor).unwrap(), b.step(t, motor).unwrap());
        if (i % 100) == 0 && i > 0 {
            // The truth at the frame's date differs by the whole amplitude.
            assert!((sa.truth.axes[1].periodic - amplitude).abs() < 1e-9 * amplitude);
        }
        for (fa, fb) in sa.frames.iter().flatten().zip(sb.frames.iter().flatten()) {
            let (ra, rb) = (fa.relative.unwrap(), fb.relative.unwrap());
            let bound = amplitude * v * 0.1 + amplitude * amplitude;
            assert!((ra.y - rb.y).abs() < bound, "{} vs {}", ra.y, rb.y);
            assert!(bound < amplitude / 1000.0);
            compared += 1;
        }
    }
    assert_eq!(compared, 30);
}

/// The stationary variance of the mean over a window E of an OU of σ, T:
/// 2σ²T²·(u − 1 + e^(−u))/E², u = E/T.
fn window_variance(s: f64, t: f64, e: f64) -> f64 {
    let u = e / t;
    2.0 * s * s * t * t * (u - 1.0 + (-u).exp()) / (e * e)
}

#[test]
fn the_turbulence_has_its_variance_and_its_correlation_over_the_pose() {
    let (sigma, low, high) = (1.0 * ARCSEC, 0.4f64, 263.0f64);
    let (e, p) = (0.08, 0.1);
    let mut c = quiet(MountKind::ForkEq);
    c.seed = 11;
    c.measure.exposure = e;
    c.measure.turbulence.sigma = sigma;
    let steps = run(&c, [lst(&c, 0.0) - 0.3, 0.4], 0.0, 0.1, 20_001);
    let rel = relatives(&steps);
    let n = rel.len() as f64;
    // The model (README, Turbulence): one OU an octave from low to high, variances ∝ f^(1/3).
    let count = ((high / low).log2().ceil() as usize + 1).min(16);
    let ratio = (high / low).powf(1.0 / (count - 1) as f64);
    let f: Vec<f64> = (0..count).map(|i| low * ratio.powi(i as i32)).collect();
    let w: f64 = f.iter().map(|f| f.cbrt()).sum();
    let (mut var, mut cov) = (0.0, 0.0);
    for fi in &f {
        let s = sigma * (fi.cbrt() / w).sqrt();
        let t = 1.0 / (std::f64::consts::TAU * fi);
        var += window_variance(s, t, e);
        cov += s * s * t * t * (1.0 - (-e / t).exp()).powi(2) * (-(p - e) / t).exp() / (e * e);
    }
    let rho = cov / var;
    // The slowest component is correlated over ~4 frames: 10 frames per effective sample bounds
    // it from above.
    let n_eff = n / 10.0;
    for axis in 0..2 {
        let x: Vec<f64> = rel.iter().map(|(_, r)| [r.x, r.y][axis]).collect();
        assert!(
            (variance(&x) / var - 1.0).abs() < 5.0 * (2.0 / n_eff).sqrt(),
            "{} vs {var}",
            variance(&x)
        );
        assert!(
            (lag1(&x) - rho).abs() < 5.0 / n_eff.sqrt(),
            "{} vs {rho}",
            lag1(&x)
        );
    }
    // The pose averages: the mean over a pose is well under the instantaneous σ.
    assert!(var.sqrt() < 0.5 * sigma);
}

#[test]
fn the_absolute_bias_is_slow_and_stationary() {
    let (bias, time) = (3.0 * ARCSEC, 2.0);
    let mut c = quiet(MountKind::ForkEq);
    c.seed = 5;
    c.measure.absolute.bias_sigma = bias;
    c.measure.absolute.bias_time = time;
    let target = [lst(&c, 0.0) - 0.3, 0.4];
    let steps = run(&c, target, 0.0, 0.1, 50_001);
    let fixes: Vec<[f64; 2]> = steps
        .iter()
        .flat_map(|s| s.absolutes.iter().flatten())
        .map(|a| {
            let f = a.fix.unwrap();
            offsets(target, [f.ra, f.dec])
        })
        .collect();
    assert_eq!(fixes.len(), 5000);
    // One second apart: the correlation is e^(−1/2).
    let rho = (-1.0f64 / time).exp();
    let n_eff = fixes.len() as f64 * (1.0 - rho) / (1.0 + rho);
    for axis in 0..2 {
        let e: Vec<f64> = fixes.iter().map(|o| o[axis]).collect();
        assert!(mean(&e).abs() < 5.0 * bias / n_eff.sqrt());
        assert!((variance(&e) / (bias * bias) - 1.0).abs() < 5.0 * (2.0 / n_eff).sqrt());
        let se = ((1.0 - rho * rho) / fixes.len() as f64).sqrt();
        assert!((lag1(&e) - rho).abs() < 5.0 * se, "{} vs {rho}", lag1(&e));
    }
    // The relative does not see it.
    assert!(relatives(&steps).iter().all(|(_, r)| r.x.abs() < 1e-12));
}

#[test]
fn every_absolute_comes_once_after_its_latency() {
    // Steps at the frame period (their grid and the frames' collide by rounding), then
    // irregular; every = 1 and every = 3 at the longest latency allowed.
    for (every, latency) in [(1u32, 0.0), (3, 0.2), (10, 0.35)] {
        for irregular in [false, true] {
            let mut c = quiet(MountKind::GermanEq);
            c.measure.absolute.every = every;
            c.measure.absolute.latency = latency;
            let mut pilot = Pilot::new(&c, [lst(&c, 0.0) - 0.3, 0.4], 0.0, 0.0).unwrap();
            let mut sim = Sim::new(c.clone()).unwrap();
            let mut t = 0.0;
            let mut last = 0.0;
            let mut got = Vec::new();
            let mut frames = 0u64;
            for i in 0..3000 {
                let s = sim.step(t, pilot.at(t).unwrap().motor).unwrap();
                frames += s.frames.iter().flatten().count() as u64;
                for a in s.absolutes.iter().flatten() {
                    assert_eq!(a.available_at, a.date + latency);
                    assert!(a.available_at <= t && a.available_at > last);
                    got.push(a.frame);
                }
                last = t;
                t = if irregular {
                    t + 0.1 * (0.3 + 0.7 * ((i * 7919 % 101) as f64 / 100.0))
                } else {
                    (i + 1) as f64 * 0.1
                };
            }
            let want: Vec<u64> = (0..frames)
                .filter(|k| k % u64::from(every) == 0)
                .filter(|k| 0.1 + *k as f64 * 0.1 + latency <= last)
                .collect();
            assert_eq!(got, want, "every {every}, irregular {irregular}");
        }
    }
}

#[test]
fn clouds_losses_and_failed_solves_are_typed_gaps_at_their_rate() {
    let mut c = quiet(MountKind::AltAz);
    c.seed = 3;
    c.measure.gaps.clouds = vec![
        Interval {
            start: 100.0,
            end: 160.05,
        },
        Interval {
            start: 400.0,
            end: 400.01,
        },
    ];
    c.measure.gaps.loss = 0.1;
    c.measure.gaps.solve_failure = 0.3;
    let steps = run(&c, [lst(&c, 0.0) + 0.5, 0.5], 0.0, 0.1, 10_001);
    let (mut lost, mut clear, mut failed, mut solved) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
    let mut cloudy_frames = 0.0;
    for f in steps.iter().flat_map(|s| s.frames.iter().flatten()) {
        let (w0, w1) = (f.end - f.exposure, f.end);
        let cloudy = (w0 < 160.05 && w1 > 100.0) || (w0 < 400.01 && w1 > 400.0);
        match f.relative {
            Err(Gap::Cloud) => {
                assert!(cloudy, "{}", f.end);
                cloudy_frames += 1.0;
            }
            Err(Gap::Lost) => {
                assert!(!cloudy);
                lost += 1.0;
                clear += 1.0;
            }
            Ok(_) => {
                assert!(!cloudy);
                clear += 1.0;
            }
            Err(g) => panic!("{g:?}"),
        }
    }
    for a in steps.iter().flat_map(|s| s.absolutes.iter().flatten()) {
        match a.fix {
            Err(Gap::SolveFailed) => {
                failed += 1.0;
                solved += 1.0;
            }
            Ok(_) => solved += 1.0,
            Err(Gap::Cloud) | Err(Gap::Lost) => {}
            Err(g) => panic!("{g:?}"),
        }
    }
    // About 601 frames under the first cloud (the rounding of the frames' ends decides the
    // edges), one under the second: every frame is one or the other.
    assert!((602.0..=604.0).contains(&cloudy_frames), "{cloudy_frames}");
    let frames = steps.iter().flat_map(|s| s.frames.iter().flatten()).count() as f64;
    assert!(frames >= 9_999.0);
    assert_eq!(clear + cloudy_frames, frames);
    let p = lost / clear;
    assert!((p - 0.1).abs() < 5.0 * (0.1 * 0.9 / clear).sqrt(), "{p}");
    let q = failed / solved;
    assert!((q - 0.3).abs() < 5.0 * (0.3 * 0.7 / solved).sqrt(), "{q}");
}
