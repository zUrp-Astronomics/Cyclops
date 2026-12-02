// SOURCE: cyclops — 4_Firmware/skysim/tests/night.rs, a night of 8 h at 10 Hz, bounded
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! A night of 8 h at 10 Hz on both presets, every effect on, under the pilot: every output is
//! finite, every frame comes out once, the German EQ flips once at the meridian, and the state
//! keeps its fixed size. It prints the time it took: the README's figure is this test run with
//! `--release`.

mod common;

use cyclops_skysim::{Config, EARTH_ROTATION_RATE, Interval, Pilot, Sim, State};

#[test]
fn a_night_of_eight_hours_at_ten_hertz_is_bounded() {
    for (name, mut c) in [
        ("demo_altaz", Config::demo_altaz()),
        ("harmonic_gem", Config::harmonic_gem()),
    ] {
        c.seed = 2026;
        c.measure.gaps.loss = 0.01;
        c.measure.gaps.solve_failure = 0.05;
        c.measure.gaps.clouds = vec![Interval {
            start: 3600.0,
            end: 4200.0,
        }];
        let steps = 8 * 3600 * 10;
        // From 4 h east of the meridian to 4 h west of it, at δ = 30°.
        let lst0 = c.site.gmst_at_zero + c.site.longitude;
        let target = [
            lst0 + 4.0 * 3600.0 * EARTH_ROTATION_RATE,
            30f64.to_radians(),
        ];
        let mut pilot = Pilot::new(&c, target, 0.0, 0.0).unwrap();
        let mut sim = Sim::new(c).unwrap();
        let start = std::time::Instant::now();
        let (mut frames, mut absolutes, mut flips) = (0u64, 0u64, 0);
        for i in 0..=steps {
            let t = i as f64 * 0.1;
            let p = pilot.at(t).unwrap();
            let s = sim.step(t, p.motor).unwrap();
            let v = s.truth.sight;
            assert!(
                [v.ra, v.dec, v.azimuth, v.altitude, v.position_angle]
                    .iter()
                    .all(|x| x.is_finite())
            );
            for f in s.frames.iter().flatten() {
                assert_eq!(f.index, frames);
                if let Ok(r) = f.relative {
                    assert!(r.x.is_finite() && r.y.is_finite() && r.rotation.is_finite());
                }
                frames += 1;
            }
            absolutes += s.absolutes.iter().flatten().count() as u64;
            flips += usize::from(s.flipped);
        }
        let elapsed = start.elapsed();
        eprintln!(
            "{name}: {} steps of 0.1 s in {:.2} s; State is {} bytes",
            steps + 1,
            elapsed.as_secs_f64(),
            std::mem::size_of::<State>()
        );
        assert!(frames >= steps as u64 - 1);
        assert!(absolutes >= frames / 10 - 1);
        assert_eq!(flips, usize::from(name == "harmonic_gem"));
    }
}
