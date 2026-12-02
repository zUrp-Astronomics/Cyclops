// SOURCE: cyclops — 4_Firmware/skysim/tests/interface.rs, every mount through one interface, the pilot, the meridian flip
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! An alt-az, a German EQ and a fork EQ go through the same interface (the same calls, the same
//! types); with every effect off, the true sight is the pilot's target, at the sidereal rate and
//! under a commanded rate offset; the German EQ's meridian flip is an event: the side changes
//! once, the frame across it is a typed gap, the relative takes a new reference; the fork does not
//! flip. Tolerance 1e-12 rad: the motor angles carry the axis angles times the reduction (≤ 10³
//! rad), so their rounding is ~10⁻¹³ rad on the axis.

mod common;

use common::*;
use cyclops_skysim::{Config, EARTH_ROTATION_RATE, Gap, MountKind, PierSide, Pilot, Sim};

/// Holds `target` for `steps` steps of 0.1 s under the pilot, through the one interface of every
/// mount; returns the largest distance of the true sight from the target, and the frames measured.
fn hold(config: &Config, target: [f64; 2], steps: usize) -> (f64, usize) {
    let mut pilot = Pilot::new(config, target, 0.0, 0.0).unwrap();
    let mut sim = Sim::new(config.clone()).unwrap();
    let mut worst = 0.0f64;
    let mut measured = 0;
    for i in 0..steps {
        let t = i as f64 * 0.1;
        let p = pilot.at(t).unwrap();
        for i in 0..2 {
            assert_eq!(p.motor[i], config.mount.axes[i].reduction * p.axes[i]);
        }
        let s = sim.step(t, p.motor).unwrap();
        for i in 0..2 {
            // All effects off: the true axes are the pilot's, to the rounding of φ/r.
            assert!((s.truth.axes[i].angle - p.axes[i]).abs() < 1e-12);
        }
        worst = worst.max(separation(p.target, [s.truth.sight.ra, s.truth.sight.dec]));
        for f in s.frames.iter().flatten() {
            let r = f.relative.unwrap();
            assert!(r.x.abs() < 1e-12 && r.y.abs() < 1e-12, "{r:?}");
            measured += 1;
        }
        for a in s.absolutes.iter().flatten() {
            let fix = a.fix.unwrap();
            assert!(separation(target, [fix.ra, fix.dec]) < 1e-12);
        }
    }
    (worst, measured)
}

fn lst(c: &Config, t: f64) -> f64 {
    c.site.gmst_at_zero + c.site.longitude + EARTH_ROTATION_RATE * t
}

#[test]
fn every_mount_goes_through_one_interface_and_its_true_sight_is_the_target() {
    for kind in [MountKind::AltAz, MountKind::GermanEq, MountKind::ForkEq] {
        let c = quiet(kind);
        for (ha, dec) in [(-0.8, 0.6), (0.3, -0.2), (2.0, 1.2)] {
            let target = [lst(&c, 0.0) - ha, dec];
            let (worst, measured) = hold(&c, target, 3000);
            assert!(worst < 1e-12, "{kind:?}: {worst}");
            assert_eq!(measured, 2999);
        }
    }
}

#[test]
fn the_rate_offset_moves_the_target_at_its_rate() {
    for kind in [MountKind::AltAz, MountKind::ForkEq] {
        let c = quiet(kind);
        let target = [lst(&c, 0.0) + 0.4, 0.5];
        let mut pilot = Pilot::new(&c, target, 0.0, 0.0).unwrap();
        let mut sim = Sim::new(c.clone()).unwrap();
        let rate = [10.0 * ARCSEC, -5.0 * ARCSEC];
        for i in 0..2000 {
            let t = i as f64 * 0.1;
            if i == 1000 {
                pilot.set_rate(t, rate).unwrap();
            }
            let p = pilot.at(t).unwrap();
            let dt = (t - 100.0).max(0.0);
            let want = [target[0] + rate[0] * dt, target[1] + rate[1] * dt];
            assert!(separation(p.target, want) < 1e-12);
            let s = sim.step(t, p.motor).unwrap();
            assert!(separation(want, [s.truth.sight.ra, s.truth.sight.dec]) < 1e-12);
        }
    }
}

#[test]
fn the_meridian_flip_of_a_german_eq_is_an_event() {
    let c = quiet(MountKind::GermanEq);
    // East of the meridian by 0.002 rad: it crosses after 0.002 / ω ≈ 27 s.
    let target = [lst(&c, 0.0) + 0.002, 0.7];
    let mut pilot = Pilot::new(&c, target, 0.0, 0.0).unwrap();
    let mut sim = Sim::new(c.clone()).unwrap();
    let mut flips = Vec::new();
    let mut flip_gaps = Vec::new();
    let mut references = Vec::new();
    let mut last_side = None;
    for i in 0..600 {
        let t = i as f64 * 0.1;
        let p = pilot.at(t).unwrap();
        let s = sim.step(t, p.motor).unwrap();
        assert_eq!(s.truth.pier_side, p.pier_side);
        assert!(separation(p.target, [s.truth.sight.ra, s.truth.sight.dec]) < 1e-12);
        if s.flipped {
            assert_eq!(last_side, Some(PierSide::Flipped));
            assert_eq!(s.truth.pier_side, Some(PierSide::Normal));
            flips.push(t);
        }
        last_side = s.truth.pier_side;
        for f in s.frames.iter().flatten() {
            match f.relative {
                Ok(r) => {
                    assert!(r.x.abs() < 1e-12 && r.y.abs() < 1e-12);
                    assert!(r.rotation.abs() < 1e-12);
                    references.push((f.end, r.reference));
                }
                Err(Gap::Flip) => flip_gaps.push(f.end),
                Err(g) => panic!("{g:?}"),
            }
        }
        for a in s.absolutes.iter().flatten() {
            match a.fix {
                Ok(fix) => assert!(separation(target, [fix.ra, fix.dec]) < 1e-12),
                Err(g) => assert_eq!(g, Gap::Flip),
            }
        }
    }
    assert_eq!(flips.len(), 1);
    let flip = flips[0];
    assert!((flip - 0.002 / EARTH_ROTATION_RATE).abs() <= 0.1);
    // The frames whose pose overlaps the step of the flip, and no other, are gaps.
    assert!(
        !flip_gaps.is_empty() && flip_gaps.len() <= 2,
        "{flip_gaps:?}"
    );
    for &end in &flip_gaps {
        assert!(end - 0.1 < flip && end > flip - 0.1 - 1e-9);
    }
    // Before the flip, reference 0; after it, reference 1.
    for &(end, r) in &references {
        assert_eq!(r, u32::from(end > flip), "frame at {end}");
    }
}

#[test]
fn a_fork_eq_crosses_the_meridian_without_flipping() {
    let c = quiet(MountKind::ForkEq);
    let target = [lst(&c, 0.0) + 0.002, 0.7];
    let steps = run(&c, target, 0.0, 0.1, 600);
    assert!(steps.iter().all(|s| !s.flipped));
    assert!(
        steps
            .iter()
            .all(|s| s.truth.pier_side == Some(PierSide::Normal))
    );
    assert!(
        steps
            .iter()
            .flat_map(|s| s.frames.iter().flatten())
            .all(|f| f.relative.unwrap().reference == 0)
    );
}

#[test]
fn a_sight_a_quarter_turn_from_the_reference_is_unregistered_then_retaken() {
    // An alt-az, motors still for 1 s, then the azimuth jumps by 170° at once, and stays: at an
    // altitude of 0.6 rad the sight moves by 110°.
    let c = quiet(MountKind::AltAz);
    let mut sim = Sim::new(c.clone()).unwrap();
    let r = c.mount.axes[0].reduction;
    let mut seen = Vec::new();
    for i in 0..30 {
        let t = i as f64 * 0.1;
        let azimuth = if i < 10 {
            1.0
        } else {
            1.0 + 170f64.to_radians()
        };
        if i == 10 {
            // The jump, as a step of zero length at the last instant.
            sim.step((i - 1) as f64 * 0.1, [r * azimuth, 8.0 * 0.6])
                .unwrap();
        }
        let s = sim.step(t, [r * azimuth, 8.0 * 0.6]).unwrap();
        seen.extend(s.frames.iter().flatten().map(|f| (f.index, f.relative)));
    }
    // Frames 0 to 7 against reference 0; frame 8 holds the jump at its end, still registered;
    // frame 9 is a quarter turn and more away: unregistered; frame 10 takes reference 1.
    for (index, relative) in &seen {
        match index {
            0..=8 => assert_eq!(relative.unwrap().reference, 0, "{index}"),
            9 => assert_eq!(*relative, Err(Gap::Unregistered)),
            _ => {
                let r = relative.unwrap();
                assert_eq!(r.reference, 1);
                // Still motors: the sky drifts by about 15″/s past the new reference.
                assert!(r.x.hypot(r.y) < 20.0 * ARCSEC * 0.1 * (index - 10) as f64 + 1e-12);
            }
        }
    }
    assert_eq!(seen.len(), 29);
}
