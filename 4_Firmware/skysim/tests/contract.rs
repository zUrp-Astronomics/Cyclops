// SOURCE: cyclops — 4_Firmware/skysim/tests/contract.rs, determinism, the state, the refusals, the totality
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! The simulation's contract with its caller (the rules of the core, the workshop's
//! `plans/anneaux-noyau.md`): two runs of the same seed are identical bit for bit, two seeds give
//! other noises; the state returned is the whole state (a simulation resumed from it goes on bit
//! for bit) and holds no heap; each source of noise has its own stream; every invalid input is
//! refused by its typed error and leaves the simulation as it was; extreme inputs give a result
//! or an error, never a panic.

mod common;

use common::*;
use cyclops_skysim::{Config, Error, Interval, MountKind, Pilot, Sim, State, Step};

/// The demo mount with every effect, noise and gap on, under the pilot, irregular steps.
fn busy(seed: u64) -> Config {
    let mut c = Config::demo_altaz();
    c.seed = seed;
    c.measure.gaps.clouds = vec![Interval {
        start: 30.0,
        end: 45.0,
    }];
    c.measure.gaps.loss = 0.05;
    c.measure.gaps.solve_failure = 0.2;
    c
}

fn times(n: usize) -> Vec<f64> {
    let mut t = 0.0;
    (0..n)
        .map(|i| {
            let now = t;
            t += 0.1 * (0.2 + 0.8 * ((i * 7919 % 97) as f64 / 96.0));
            now
        })
        .collect()
}

fn drive(c: &Config, n: usize) -> (Vec<[f64; 2]>, Vec<f64>) {
    let mut pilot = Pilot::new(c, [1.0, 0.8], 0.0, 0.0).unwrap();
    let ts = times(n);
    let motors = ts
        .iter()
        .enumerate()
        .map(|(i, &t)| {
            if i == n / 3 {
                pilot.set_rate(t, [3.0 * ARCSEC, -2.0 * ARCSEC]).unwrap();
            }
            pilot.at(t).unwrap().motor
        })
        .collect();
    (motors, ts)
}

fn play(sim: &mut Sim, motors: &[[f64; 2]], ts: &[f64]) -> Vec<Step> {
    ts.iter()
        .zip(motors)
        .map(|(&t, &m)| sim.step(t, m).unwrap())
        .collect()
}

/// Bit for bit: the debug form prints every f64 to the bit (−0.0 included).
fn bits(steps: &[Step]) -> Vec<String> {
    steps.iter().map(|s| format!("{s:?}")).collect()
}

#[test]
fn two_runs_of_the_same_seed_are_identical_bit_for_bit() {
    let c = busy(42);
    let (m, t) = drive(&c, 4000);
    let a = play(&mut Sim::new(c.clone()).unwrap(), &m, &t);
    let b = play(&mut Sim::new(c).unwrap(), &m, &t);
    assert_eq!(bits(&a), bits(&b));
    // Something was measured, and something was not.
    let frames: Vec<_> = a.iter().flat_map(|s| s.frames.iter().flatten()).collect();
    assert!(frames.iter().filter(|f| f.relative.is_ok()).count() > 1000);
    assert!(frames.iter().filter(|f| f.relative.is_err()).count() > 100);
}

#[test]
fn two_seeds_give_other_noises() {
    let (m, t) = drive(&busy(1), 2000);
    let mut c1 = busy(1);
    let mut c2 = busy(2);
    // No gaps, so that every frame is compared.
    for c in [&mut c1, &mut c2] {
        c.measure.gaps.loss = 0.0;
        c.measure.gaps.solve_failure = 0.0;
        c.measure.gaps.clouds.clear();
    }
    let a = play(&mut Sim::new(c1).unwrap(), &m, &t);
    let b = play(&mut Sim::new(c2).unwrap(), &m, &t);
    let fa: Vec<_> = a.iter().flat_map(|s| s.frames.iter().flatten()).collect();
    let fb: Vec<_> = b.iter().flat_map(|s| s.frames.iter().flatten()).collect();
    assert_eq!(fa.len(), fb.len());
    for (x, y) in fa.iter().zip(&fb) {
        let (x, y) = (x.relative.unwrap(), y.relative.unwrap());
        assert_ne!(x.x, y.x);
        assert_ne!(x.y, y.y);
    }
    // The truth does not depend on the seed.
    for (x, y) in a.iter().zip(&b) {
        assert_eq!(x.truth, y.truth);
    }
}

#[test]
fn a_simulation_resumed_from_its_state_goes_on_bit_for_bit() {
    fn no_heap<T: Copy>() {}
    no_heap::<State>();
    let c = busy(9);
    let (m, t) = drive(&c, 3000);
    let whole = play(&mut Sim::new(c.clone()).unwrap(), &m, &t);
    let mut first = Sim::new(c.clone()).unwrap();
    play(&mut first, &m[..1700], &t[..1700]);
    let mut second = Sim::resume(c, first.state()).unwrap();
    let rest = play(&mut second, &m[1700..], &t[1700..]);
    assert_eq!(bits(&whole[1700..]), bits(&rest));
}

#[test]
fn each_source_of_noise_has_its_own_stream() {
    // The losses and the clouds take frames away, and leave the others' noise as it was.
    let quiet_gaps = {
        let mut c = busy(4);
        c.measure.gaps.loss = 0.0;
        c.measure.gaps.solve_failure = 0.0;
        c.measure.gaps.clouds.clear();
        c
    };
    let (m, t) = drive(&quiet_gaps, 3000);
    let a = play(&mut Sim::new(busy(4)).unwrap(), &m, &t);
    let b = play(&mut Sim::new(quiet_gaps).unwrap(), &m, &t);
    let fa: Vec<_> = a.iter().flat_map(|s| s.frames.iter().flatten()).collect();
    let fb: Vec<_> = b.iter().flat_map(|s| s.frames.iter().flatten()).collect();
    let mut same = 0;
    for (x, y) in fa.iter().zip(&fb) {
        assert_eq!(x.index, y.index);
        if let Ok(r) = x.relative {
            assert_eq!(Ok(r), y.relative);
            same += 1;
        }
    }
    assert!(same > 1000);
}

fn refused(c: Config) -> Error {
    Sim::new(c).unwrap_err()
}

#[test]
fn every_invalid_configuration_is_refused_by_its_typed_error() {
    let base = quiet(MountKind::AltAz);
    type Edit = fn(&mut Config);
    let not_finite: &[(Edit, &str)] = &[
        (|c| c.site.latitude = f64::NAN, "site.latitude"),
        (|c| c.site.longitude = f64::INFINITY, "site.longitude"),
        (|c| c.site.gmst_at_zero = f64::NAN, "site.gmst_at_zero"),
        (
            |c| c.mount.axes[0].reduction = f64::NAN,
            "mount.axes[0].reduction",
        ),
        (
            |c| {
                c.mount.axes[1].lines.push(cyclops_skysim::Line {
                    k: f64::NAN,
                    amplitude: 1.0,
                    phase: 0.0,
                })
            },
            "mount.axes[1].lines",
        ),
        (
            |c| c.mount.axes[0].backlash = f64::NAN,
            "mount.axes[0].backlash",
        ),
        (
            |c| c.mount.axes[1].spring[1].tau = f64::INFINITY,
            "mount.axes[1].spring.tau",
        ),
        (|c| c.mount.geometry.cone = f64::NAN, "mount.geometry.cone"),
        (
            |c| c.mount.geometry.flexure = f64::NAN,
            "mount.geometry.flexure",
        ),
        (|c| c.measure.exposure = f64::NAN, "measure.exposure"),
        (
            |c| c.measure.relative.covariance[1] = f64::NAN,
            "measure.relative.covariance",
        ),
        (
            |c| c.measure.absolute.latency = f64::NAN,
            "measure.absolute.latency",
        ),
        (
            |c| c.measure.turbulence.sigma = f64::NAN,
            "measure.turbulence.sigma",
        ),
        (|c| c.measure.gaps.loss = f64::NAN, "measure.gaps.loss"),
    ];
    for (edit, what) in not_finite {
        let mut c = base.clone();
        edit(&mut c);
        assert_eq!(refused(c), Error::NotFinite { what }, "{what}");
    }
    let out_of_domain: &[(Edit, &str)] = &[
        (|c| c.site.latitude = 1.6, "site.latitude"),
        (
            |c| c.mount.axes[1].reduction = 0.0,
            "mount.axes[1].reduction",
        ),
        (
            |c| c.mount.axes[0].backlash = -1e-6,
            "mount.axes[0].backlash",
        ),
        (
            |c| c.mount.axes[0].spring[0].kappa = 1.0,
            "mount.axes[0].spring.kappa",
        ),
        (
            |c| c.mount.axes[0].spring[1].kappa = -0.1,
            "mount.axes[0].spring.kappa",
        ),
        (
            |c| c.mount.axes[0].spring[0].tau = 0.0,
            "mount.axes[0].spring.tau",
        ),
        (
            |c| {
                c.mount.axes[0].stick_slip = cyclops_skysim::StickSlip {
                    breakaway: 1e-6,
                    residual: 2e-6,
                }
            },
            "mount.axes[0].stick_slip",
        ),
        (|c| c.measure.frame_period = 0.0, "measure.frame_period"),
        (|c| c.measure.exposure = 0.0, "measure.exposure"),
        (|c| c.measure.exposure = 0.11, "measure.exposure"),
        (
            |c| c.measure.relative.covariance = [1.0, 2.0, 1.0],
            "measure.relative.covariance",
        ),
        (
            |c| c.measure.relative.covariance[0] = -1.0,
            "measure.relative.covariance",
        ),
        (
            |c| c.measure.relative.rotation_sigma = -1.0,
            "measure.relative.rotation_sigma",
        ),
        (|c| c.measure.absolute.every = 0, "measure.absolute.every"),
        (
            |c| c.measure.absolute.sigma = -1.0,
            "measure.absolute.sigma",
        ),
        (
            |c| c.measure.absolute.latency = 0.91,
            "measure.absolute.latency",
        ),
        (
            |c| c.measure.absolute.latency = -0.1,
            "measure.absolute.latency",
        ),
        (
            |c| c.measure.absolute.bias_sigma = -1.0,
            "measure.absolute.bias_sigma",
        ),
        (
            |c| c.measure.absolute.bias_time = 0.0,
            "measure.absolute.bias_time",
        ),
        (
            |c| c.measure.turbulence.sigma = -1.0,
            "measure.turbulence.sigma",
        ),
        (|c| c.measure.turbulence.low = 0.0, "measure.turbulence.low"),
        (
            |c| c.measure.turbulence.high = 0.4,
            "measure.turbulence.high",
        ),
        (
            |c| {
                c.measure.gaps.clouds.push(Interval {
                    start: 2.0,
                    end: 2.0,
                })
            },
            "measure.gaps.clouds",
        ),
        (|c| c.measure.gaps.loss = 1.5, "measure.gaps.loss"),
        (
            |c| c.measure.gaps.solve_failure = -0.1,
            "measure.gaps.solve_failure",
        ),
    ];
    for (edit, what) in out_of_domain {
        let mut c = base.clone();
        edit(&mut c);
        assert_eq!(refused(c.clone()), Error::OutOfDomain { what }, "{what}");
        // The same error on resuming.
        let state = Sim::new(base.clone()).unwrap().state();
        assert_eq!(
            Sim::resume(c, state).unwrap_err(),
            Error::OutOfDomain { what }
        );
    }
    // The edges of the domains pass.
    let mut c = base.clone();
    c.measure.exposure = c.measure.frame_period;
    c.measure.absolute.latency = 0.9;
    c.measure.gaps.loss = 1.0;
    c.mount.axes[0].stick_slip.breakaway = 1e-6;
    c.mount.axes[0].stick_slip.residual = 1e-6;
    c.site.latitude = std::f64::consts::FRAC_PI_2;
    assert!(Sim::new(c).is_ok());
}

#[test]
fn every_invalid_step_is_refused_and_leaves_the_simulation_as_it_was() {
    let c = quiet(MountKind::GermanEq);
    let mut sim = Sim::new(c.clone()).unwrap();
    assert_eq!(
        sim.step(0.01, [0.0; 2]).unwrap_err(),
        Error::StartsAfterFirstPose {
            t: 0.01,
            pose_start: 0.0
        }
    );
    sim.step(-1.0, [0.0; 2]).unwrap();
    sim.step(0.05, [1.0, 2.0]).unwrap();
    let before = sim.state();
    let refusals = [
        (f64::NAN, [0.0; 2], Error::NotFinite { what: "t" }),
        (
            0.1,
            [f64::INFINITY, 0.0],
            Error::NotFinite { what: "motor[0]" },
        ),
        (0.1, [0.0, f64::NAN], Error::NotFinite { what: "motor[1]" }),
        (
            0.04,
            [0.0; 2],
            Error::TimeBackwards {
                last: 0.05,
                t: 0.04,
            },
        ),
        (
            // Frames 0 and 1 end at 0.1 and 0.2: a step to 0.31 would finish frame 2 too.
            0.31,
            [0.0; 2],
            Error::StepTooLong {
                t: 0.31,
                limit: 0.1 + 2.0 * 0.1,
            },
        ),
    ];
    for (t, m, e) in refusals {
        assert_eq!(sim.step(t, m).unwrap_err(), e);
        assert_eq!(sim.state(), before);
    }
    // A step to just under the third end passes, and finishes two frames.
    let s = sim.step(0.29, [1.0, 2.0]).unwrap();
    assert_eq!(s.frames.iter().flatten().count(), 2);
    // A step of zero length is an instantaneous motion.
    assert!(sim.step(0.29, [1.1, 2.0]).is_ok());
}

#[test]
fn every_invalid_pilot_input_is_refused() {
    let c = quiet(MountKind::GermanEq);
    assert_eq!(
        Pilot::new(&c, [0.0, 1.6], 0.0, 0.0).unwrap_err(),
        Error::OutOfDomain { what: "target.dec" }
    );
    assert_eq!(
        Pilot::new(&c, [f64::NAN, 0.0], 0.0, 0.0).unwrap_err(),
        Error::NotFinite { what: "target.ra" }
    );
    assert_eq!(
        Pilot::new(&c, [0.0, 0.0], 0.0, std::f64::consts::PI).unwrap_err(),
        Error::OutOfDomain {
            what: "flip_hour_angle"
        }
    );
    let mut bad = c.clone();
    bad.mount.axes[0].reduction = 0.0;
    assert_eq!(
        Pilot::new(&bad, [0.0, 0.0], 0.0, 0.0).unwrap_err(),
        Error::OutOfDomain {
            what: "mount.axes.reduction"
        }
    );
    let mut p = Pilot::new(&c, [0.0, 1.5], 10.0, 0.0).unwrap();
    assert_eq!(
        p.at(9.0).unwrap_err(),
        Error::TimeBackwards { last: 10.0, t: 9.0 }
    );
    assert_eq!(
        p.set_rate(11.0, [0.0, f64::NAN]).unwrap_err(),
        Error::NotFinite { what: "rate[1]" }
    );
    // Driven past the pole: refused, not wrapped.
    p.set_rate(11.0, [0.0, 0.01]).unwrap();
    assert!(p.at(15.0).is_ok());
    assert_eq!(
        p.at(20.0).unwrap_err(),
        Error::OutOfDomain { what: "target.dec" }
    );
}

#[test]
fn extreme_inputs_give_a_result_never_a_panic() {
    for kind in [MountKind::AltAz, MountKind::GermanEq, MountKind::ForkEq] {
        let mut c = Config::demo_altaz();
        c.mount.kind = kind;
        c.measure.first_frame_end = 1e9;
        let mut sim = Sim::new(c).unwrap();
        let mut refused = 0;
        for (i, m) in [
            [0.0, 0.0],
            [1e300, -1e300],
            [f64::MAX, f64::MIN_POSITIVE],
            [-f64::MAX, 0.0],
            [1e-320, 1e15],
        ]
        .into_iter()
        .enumerate()
        {
            let before = sim.state();
            match sim.step(1e9 - 1.0 + i as f64 * 1e-3, m) {
                Ok(s) => {
                    let v = s.truth.sight;
                    for x in [
                        v.ra,
                        v.dec,
                        v.azimuth,
                        v.altitude,
                        v.hour_angle,
                        v.position_angle,
                    ] {
                        assert!(x.is_finite(), "{m:?}");
                    }
                }
                // A line's phase k·φ overflows: the angle is out of the domain.
                Err(e) => {
                    assert!(m.iter().any(|x| x.abs() > 1e307), "{m:?}");
                    assert!(matches!(e, Error::OutOfDomain { what: "motor[0]" }));
                    assert_eq!(sim.state(), before);
                    refused += 1;
                }
            }
        }
        assert_eq!(refused, 2);
    }
}

#[test]
fn every_error_says_what_and_why() {
    let errors = [
        (Error::NotFinite { what: "t" }, "t is not finite"),
        (
            Error::OutOfDomain {
                what: "measure.exposure",
            },
            "measure.exposure is out of its domain",
        ),
        (
            Error::TimeBackwards { last: 2.0, t: 1.0 },
            "t = 1 s comes before 2 s",
        ),
        (
            Error::StepTooLong { t: 0.5, limit: 0.3 },
            "a step to 0.5 s reaches 0.3 s and would finish three frames",
        ),
        (
            Error::StartsAfterFirstPose {
                t: 1.0,
                pose_start: 0.0,
            },
            "the first step, at 1 s, comes after the first pose began, at 0 s",
        ),
    ];
    for (e, text) in errors {
        assert_eq!(e.to_string(), text);
    }
}
