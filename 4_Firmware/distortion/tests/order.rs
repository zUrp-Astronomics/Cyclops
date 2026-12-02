// SOURCE: cyclops — 4_Firmware/distortion/tests/order.rs
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! The criterion of the order (the README, « The order »): the true order where the stars carry
//! it (tests/recovery.rs), a lower one where they are too few, never a higher one on a field
//! without distortion.

mod common;
use common::*;
use cyclops_distortion::Order;

const NONE: Order = Order {
    radial: 0,
    tangential: false,
    centre: false,
};

/// A field without distortion, six skies of 750 stars: the order 0, the centre where it was
/// given, every time. Under the null hypothesis a candidate of k more parameters gains Δχ² ~ χ²(k)
/// and wins when Δχ² > k·ln N (N = 1500 observations, ln N = 7.3): 0.7 % for the one candidate of
/// one parameter, 0.07 % for each of the three of two, less beyond — about 1 % of false orders per
/// sky, so this test fails by chance about once in seventeen draws of six seeds. The seeds are 10
/// to 15, taken once and not chosen.
#[test]
fn a_field_without_distortion_keeps_the_order_zero() {
    for seed in 10..16 {
        let sky = sky(&World::new(Truth::None, seed));
        let cal = fit(&sky);
        assert_eq!(cal.distortion().order(), NONE, "seed {seed}");
        assert_eq!(cal.distortion().coefficients(), [0.0; 5]);
    }
}

/// The barrel (r³ and r⁵, order 2) seen by 15 stars: ten stars per coefficient admit one, not two.
#[test]
fn too_few_stars_give_a_lower_order() {
    let mut world = World::new(Truth::barrel(), 4);
    world.pointings = 1;
    world.stars = 15;
    let cal = fit(&sky(&world));
    assert_eq!(
        cal.distortion().order(),
        Order {
            radial: 1,
            tangential: false,
            centre: false
        }
    );
    // With 25 stars, two are admitted, and the true order is kept.
    world.stars = 25;
    let cal = fit(&sky(&world));
    assert_eq!(
        cal.distortion().order(),
        Order {
            radial: 2,
            tangential: false,
            centre: false
        }
    );
}

/// A dozen stars of a strong distortion of every term (4, 1, 0.3 px radial, 1 and 0.7 px
/// tangential at the edge): a high order is refused — one coefficient at most — and every star is
/// kept: a model too poor for its stars does not take them for false matches (its χ² says so).
#[test]
fn a_high_order_on_a_dozen_stars_is_refused() {
    let full = Truth::full();
    let mut world = World::new(full, 4);
    world.pointings = 1;
    world.stars = 12;
    let cal = fit(&sky(&world));
    assert!(
        cal.distortion().order().parameters() <= 1,
        "{:?}",
        cal.distortion().order()
    );
    assert!(cal.inliers()[0].iter().all(|&k| k), "every star kept");
    assert!(
        cal.chi_square() > 5.0 * cal.degrees_of_freedom() as f64,
        "the χ² says the model is too poor"
    );
}
