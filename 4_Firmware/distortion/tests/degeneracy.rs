// SOURCE: cyclops — 4_Firmware/distortion/tests/degeneracy.rs
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! No degenerate direction (the README, « The degeneracy, lifted »).
//!
//! **The recovery** (tests/recovery.rs): from attitudes 14 px off and a focal length 2 % long,
//! every parameter — three angles per pointing, the focal length, up to five coefficients, the
//! optical centre — comes back within 4 σ of the truth, with σ small (0.05 px on a focal length of
//! 4 638): a direction the data did not fix would stay where the initial value put it, or wander.
//!
//! **The conditioning**, here: the condition number of the normal equations scaled to a unit
//! diagonal stays below 10⁸ — the solve keeps eight of its sixteen digits — for every order, the
//! centre fitted or not, from five pointings or one, over the whole sensor or a disk of 300 px. A
//! parameter doubling another (a translation in the model beside the attitudes, a linear term
//! beside the focal length, the distortion's centre apart from the projection's beside the
//! tangential terms) would make it infinite. The values measured on these skies: 1.5 for the order
//! 0, 25 for one radial coefficient, 4·10² for two, 1.4·10⁴ for all five; 10⁵ to 10⁶ with the
//! centre, 5·10⁶ with it on the 300 px disk, where the centre is told from the attitudes by
//! perspective terms of relative size (r/f)², 0.4 %.

mod common;
use common::*;

const BOUND: f64 = 1e8;

#[test]
fn the_conditioning_is_bounded_for_every_order() {
    let mut worlds = vec![
        World::new(Truth::None, 2),
        World::new(Truth::pincushion(), 2),
        World::new(Truth::barrel(), 2),
        World::new(Truth::tangential(), 2),
        World::new(Truth::full(), 2),
    ];
    for (pointings, stars, disk) in [(5, 150, None), (1, 600, None), (5, 150, Some(300.0))] {
        let mut w = World::new(Truth::full(), 2);
        w.pointings = pointings;
        w.stars = stars;
        w.disk = disk;
        w.principal = [20.0, -12.0];
        worlds.push(w);
    }
    let mut one = World::new(Truth::full(), 2);
    one.pointings = 1;
    worlds.push(one);
    let mut most = 0;
    for w in &worlds {
        let cal = fit(&sky(w));
        let c = cal.conditioning();
        let order = cal.distortion().order();
        assert!(
            c.is_finite() && (1.0..BOUND).contains(&c),
            "{order:?}: conditioning {c}"
        );
        most = most.max(order.parameters());
    }
    assert_eq!(most, 7, "the richest order was among them");
}

/// One pointing alone — where the attitude has the most room to trade with the model — still
/// recovers the focal length, the five coefficients and the centre within 4 σ (600 stars).
#[test]
fn one_pointing_alone_is_not_degenerate() {
    let mut w = World::new(Truth::full(), 9);
    w.pointings = 1;
    w.stars = 600;
    w.principal = [20.0, -12.0];
    let sky = sky(&w);
    let cal = fit(&sky);
    let d = cal.distortion();
    assert_eq!(d.order().parameters(), 7);
    for z in coefficient_z(&cal, &Truth::full()) {
        assert!(z.abs() <= 4.0, "a coefficient off by {z} σ");
    }
    let c = d.centre_covariance();
    for k in 0..2 {
        let z = (d.centre()[k] - CENTRE[k] - w.principal[k]) / c[k][k].sqrt();
        assert!(z.abs() <= 4.0, "the centre off by {z} σ on axis {k}");
    }
    let zf = (cal.focal() - FOCAL) / cal.focal_variance().sqrt();
    assert!(zf.abs() <= 4.0, "the focal length off by {zf} σ");
    let a = cal.attitudes()[0];
    let e = rotation_error(&sky.truth[0], &a.rotation);
    for (k, ek) in e.iter().enumerate() {
        assert!(ek.abs() <= 4.0 * a.covariance[k][k].sqrt(), "axis {k}");
    }
}
