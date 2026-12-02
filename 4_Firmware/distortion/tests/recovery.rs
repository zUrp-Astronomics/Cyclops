// SOURCE: cyclops — 4_Firmware/distortion/tests/recovery.rs
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! The model, the attitudes and the focal length are recovered, from wrong initial values, within
//! their uncertainty; the criterion keeps the true order. Five truths of known distortion, each
//! seen from five pointings of 150 stars (common/mod.rs): a barrel (r³ and r⁵), a pincushion (r³),
//! a decentred lens (r³ and the two tangential terms), all five terms at once, and a barrel whose
//! optical centre is 23 px from the sensor's centre given to the fit.
//!
//! Tolerances: each error over its σ is N(0, 1) under a consistent fit, and is accepted within 4
//! (6.3·10⁻⁵ per check two-sided; about 120 checks here, a false failure under 1 %). The initial
//! values are far outside that: the focal length 2 % long (93 px, over 500 σ) and the centres
//! 14 px off.

mod common;
use common::*;
use cyclops_distortion::Order;

const BOUND: f64 = 4.0;

const fn order(radial: u8, tangential: bool, centre: bool) -> Order {
    Order {
        radial,
        tangential,
        centre,
    }
}

fn recovered(world: World, order: Order) {
    let sky = sky(&world);
    let cal = fit(&sky);
    let d = cal.distortion();
    assert_eq!(d.order(), order, "the criterion keeps the true order");
    for z in coefficient_z(&cal, &world.truth) {
        assert!(z.abs() <= BOUND, "a coefficient off by {z} σ");
    }
    let c = d.centre_covariance();
    let truth = [
        CENTRE[0] + world.principal[0],
        CENTRE[1] + world.principal[1],
    ];
    for k in 0..2 {
        if order.centre {
            let z = (d.centre()[k] - truth[k]) / c[k][k].sqrt();
            assert!(z.abs() <= BOUND, "the centre off by {z} σ on axis {k}");
        } else {
            assert_eq!(
                d.centre()[k],
                CENTRE[k],
                "a centre not fitted stays where it was given"
            );
            assert_eq!(c[k][k], 0.0);
        }
    }
    let sf = cal.focal_variance().sqrt();
    assert!(
        (sky.initial_focal() - FOCAL).abs() > 500.0 * sf,
        "the initial focal length is far off"
    );
    let zf = (cal.focal() - FOCAL) / sf;
    assert!(zf.abs() <= BOUND, "the focal length off by {zf} σ");
    for (g, a) in cal.attitudes().iter().enumerate() {
        let e = rotation_error(&sky.truth[g], &a.rotation);
        for (k, ek) in e.iter().enumerate() {
            let z = ek / a.covariance[k][k].sqrt();
            assert!(z.abs() <= BOUND, "pointing {g}, axis {k}: off by {z} σ");
        }
    }
}

#[test]
fn a_barrel_is_recovered() {
    recovered(World::new(Truth::barrel(), 1), order(2, false, false));
}

#[test]
fn a_pincushion_is_recovered() {
    recovered(World::new(Truth::pincushion(), 1), order(1, false, false));
}

#[test]
fn a_tangential_distortion_is_recovered() {
    recovered(World::new(Truth::tangential(), 1), order(1, true, false));
}

#[test]
fn all_five_terms_are_recovered() {
    recovered(World::new(Truth::full(), 2), order(3, true, false));
}

#[test]
fn a_decentred_optical_centre_is_recovered() {
    let mut world = World::new(Truth::barrel(), 1);
    world.principal = [20.0, -12.0];
    recovered(world, order(2, false, true));
}
