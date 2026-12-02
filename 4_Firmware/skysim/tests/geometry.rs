// SOURCE: cyclops — 4_Firmware/skysim/tests/geometry.rs, the geometry against its pointing formulas
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! The geometry gives the pointing formulas: the ideal mount points where its axes say, its
//! horizontal and equatorial coordinates obey the spherical triangle (Meeus, « Astronomical
//! Algorithms », 2nd ed., eq. 13.5 and 13.6, azimuth here from the north), the errors move the
//! sight as their first-order formulas say (README, Geometry), with a second-order remainder
//! bounded by 10·ε²/cos²θ₂; the tilt and the flexure are checked exactly where they have a closed
//! form; the camera's position angle on an alt-az is the parallactic angle (Meeus eq. 14.1).

mod common;

use common::*;
use cyclops_skysim::{Config, Geometry, MountKind, PierSide, Sim, Truth};
use std::f64::consts::{FRAC_PI_2, PI};

/// The truth of `config`'s mount with its axes at `theta`, at t = 0.
fn point(config: &Config, theta: [f64; 2]) -> Truth {
    let mut c = config.clone();
    c.measure.first_frame_end = 1.0;
    let r = [c.mount.axes[0].reduction, c.mount.axes[1].reduction];
    let mut sim = Sim::new(c).unwrap();
    sim.step(0.0, [r[0] * theta[0], r[1] * theta[1]])
        .unwrap()
        .truth
}

fn lst(c: &Config) -> f64 {
    c.site.gmst_at_zero + c.site.longitude
}

/// The sight's coordinates in the mount's own ideal frame: (A, h) or (H, δ).
fn coords(kind: MountKind, t: &Truth) -> [f64; 2] {
    match kind {
        MountKind::AltAz => [t.sight.azimuth, t.sight.altitude],
        _ => [t.sight.hour_angle, t.sight.dec],
    }
}

#[test]
fn the_ideal_mount_points_where_its_axes_say() {
    let c = quiet(MountKind::AltAz);
    for a in [0.0, 0.5, 2.0, 3.5, 5.9] {
        for h in [-0.3, 0.1, 0.7, 1.3, 1.55] {
            let t = point(&c, [a, h]);
            assert!(wrap_pi(t.sight.azimuth - a).abs() < 1e-14);
            assert!((t.sight.altitude - h).abs() < 1e-14);
            assert_eq!(t.pier_side, None);
            assert_eq!(t.sight, t.rigid);
        }
    }
    for kind in [MountKind::GermanEq, MountKind::ForkEq] {
        let c = quiet(kind);
        for ha in [-3.0, -1.0, 0.0, 0.4, 2.9] {
            for dec in [-1.2, -0.3, 0.0, 0.8, 1.5] {
                let t = point(&c, [ha, dec]);
                assert!(wrap_pi(t.sight.hour_angle - ha).abs() < 1e-14);
                assert!((t.sight.dec - dec).abs() < 1e-14);
                assert!(wrap_pi(t.sight.ra - (lst(&c) - ha)).abs() < 1e-14);
                assert_eq!(t.pier_side, Some(PierSide::Normal));
                assert!(t.sight.position_angle.abs() < 1e-12);
                // The other side: the same sight, the camera upside down.
                let f = point(&c, [ha + PI, PI - dec]);
                assert!(wrap_pi(f.sight.hour_angle - ha).abs() < 1e-14);
                assert!((f.sight.dec - dec).abs() < 1e-14);
                assert_eq!(f.pier_side, Some(PierSide::Flipped));
                assert!((wrap_pi(f.sight.position_angle - PI)).abs() < 1e-12);
            }
        }
    }
}

#[test]
fn the_horizontal_and_equatorial_coordinates_obey_the_spherical_triangle() {
    let c = quiet(MountKind::AltAz);
    let phi = c.site.latitude;
    for a in [0.1, 1.0, 2.2, 3.3, 4.4, 5.5] {
        for h in [0.05, 0.4, 0.9, 1.4] {
            let s = point(&c, [a, h]).sight;
            let (hh, d) = (s.hour_angle, s.dec);
            let sin_h = phi.sin() * d.sin() + phi.cos() * d.cos() * hh.cos();
            assert!((sin_h - h.sin()).abs() < 1e-14);
            // Meeus 13.5, the azimuth from the south: tan A_s = sin H / (cos H sin φ − tan δ cos φ).
            let a_south = hh.sin().atan2(hh.cos() * phi.sin() - d.tan() * phi.cos());
            assert!(wrap_pi(a_south + PI - a).abs() < 1e-12);
        }
    }
}

#[test]
fn the_position_angle_on_an_alt_az_is_the_parallactic_angle() {
    let c = quiet(MountKind::AltAz);
    let phi = c.site.latitude;
    for a in [0.3, 1.2, 2.5, 4.0, 5.2] {
        for h in [0.2, 0.6, 1.1] {
            let s = point(&c, [a, h]).sight;
            let (hh, d) = (s.hour_angle, s.dec);
            let q = hh.sin().atan2(phi.tan() * d.cos() - d.sin() * hh.cos());
            assert!(
                wrap_pi(s.position_angle - q).abs() < 1e-12,
                "{} vs {q}",
                s.position_angle
            );
        }
    }
}

/// The sight's first-order displacement `[Δ1, Δ2]` for an error of size ε on the mount's ideal
/// coordinates `[c1, c2]` (README, Geometry).
type Formula = fn(f64, [f64; 2]) -> [f64; 2];

fn check_first_order(kind: MountKind, set: fn(&mut Geometry, f64), formula: Formula, name: &str) {
    let eps = 1e-4;
    let mut c = quiet(kind);
    set(&mut c.mount.geometry, eps);
    let ideal = quiet(kind);
    let seconds: &[f64] = match kind {
        MountKind::AltAz => &[0.1, 0.4, 0.8, 1.2],
        _ => &[-1.1, -0.5, 0.0, 0.35, 0.8, 1.2],
    };
    let mut largest = 0.0f64;
    for &c1 in &[-2.5, -1.0, 0.0, 0.6, 1.8, 3.0] {
        for &c2 in seconds {
            let truth = point(&c, [c1, c2]);
            let base = coords(kind, &point(&ideal, [c1, c2]));
            let got = coords(kind, &truth);
            let want = formula(eps, base);
            let bound = 10.0 * eps * eps / (c2.cos() * c2.cos());
            for i in 0..2 {
                let d = wrap_pi(got[i] - base[i]);
                assert!(
                    (d - want[i]).abs() < bound,
                    "{name} at ({c1}, {c2}), coordinate {i}: {d} vs {}",
                    want[i]
                );
                largest = largest.max(want[i].abs());
            }
            // The rigid sight ignores the geometry's errors.
            assert_eq!(truth.rigid, point(&ideal, [c1, c2]).sight);
        }
    }
    // The test sees the effect: the first order is far above the remainder's bound.
    assert!(largest > 100.0 * 10.0 * eps * eps, "{name}");
}

#[test]
fn the_cone_and_the_non_perpendicularity_follow_their_first_order_formulas() {
    for kind in [MountKind::AltAz, MountKind::GermanEq, MountKind::ForkEq] {
        check_first_order(
            kind,
            |g, e| g.cone = e,
            |e, [_, c2]| [e / c2.cos(), 0.0],
            "cone",
        );
        check_first_order(
            kind,
            |g, e| g.non_perpendicularity = e,
            |e, [_, c2]| [-e * c2.tan(), 0.0],
            "non-perpendicularity",
        );
    }
}

#[test]
fn the_tilt_follows_its_first_order_formulas() {
    // Alt-az: the azimuth axis leaning north by a, east by e.
    check_first_order(
        MountKind::AltAz,
        |g, x| g.tilt[0] = x,
        |a, [az, h]| [-a * az.sin() * h.tan(), -a * az.cos()],
        "alt-az tilt north",
    );
    check_first_order(
        MountKind::AltAz,
        |g, x| g.tilt[1] = x,
        |e, [az, h]| [e * az.cos() * h.tan(), -e * az.sin()],
        "alt-az tilt east",
    );
    // EQ: the polar axis above the pole by a, east of it by m: TPOINT's ME and MA forms.
    for kind in [MountKind::GermanEq, MountKind::ForkEq] {
        check_first_order(
            kind,
            |g, x| g.tilt[0] = x,
            |a, [ha, d]| [-a * ha.sin() * d.tan(), -a * ha.cos()],
            "polar axis high",
        );
        check_first_order(
            kind,
            |g, x| g.tilt[1] = x,
            |m, [ha, d]| [-m * ha.cos() * d.tan(), m * ha.sin()],
            "polar axis east",
        );
    }
}

#[test]
fn the_tilted_primary_axis_is_where_the_tilt_puts_it() {
    // Along the primary axis (θ₂ = 90°) the sight is the axis itself, at a closed form.
    let (n, e) = (0.03, -0.02);
    let mut c = quiet(MountKind::AltAz);
    c.mount.geometry.tilt = [n, e];
    let s = point(&c, [0.7, FRAC_PI_2]).sight;
    assert!((s.altitude.sin() - n.cos() * e.cos()).abs() < 1e-15);
    // Leaning north and west: its top towards azimuth atan2(east, north).
    assert!(wrap_pi(s.azimuth - (n.cos() * e.sin()).atan2(n.sin())).abs() < 1e-12);
    for kind in [MountKind::GermanEq, MountKind::ForkEq] {
        let (a, m) = (0.002, 0.003);
        let mut c = quiet(kind);
        c.mount.geometry.tilt = [a, m];
        let s = point(&c, [1.3, FRAC_PI_2]).sight;
        // Compared as sines: asin is ill-conditioned this close to 1.
        assert!((s.dec.sin() - a.cos() * m.cos()).abs() < 1e-15);
    }
}

#[test]
fn the_flexure_lowers_the_sight_by_its_cosine() {
    let f = 600.0 * ARCSEC;
    let mut c = quiet(MountKind::AltAz);
    c.mount.geometry.flexure = f;
    for a in [0.0, 1.0, 4.0] {
        for h in [0.0, 0.3, 0.9, 1.5] {
            let t = point(&c, [a, h]);
            let want = -f * h.cos();
            // The altitudes go through asin: 1e-14 covers its conditioning up to h = 1.5.
            assert!((t.flexure - want).abs() < 1e-14);
            assert!((t.sight.altitude - (h + want)).abs() < 1e-14);
            assert!(wrap_pi(t.sight.azimuth - a).abs() < 1e-14);
            assert!((t.rigid.altitude - h).abs() < 1e-14);
        }
    }
    // At the zenith there is no lever: nothing moves.
    let t = point(&c, [0.0, FRAC_PI_2]);
    assert!(t.flexure.abs() < 1e-14);
}
