// SOURCE: cyclops — 4_Firmware/solve/tests/synthetic.rs
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! The cut of a synthetic field to its brightest stars, and the brightness scaled to a
//! database's limit (#260), on the committed test database: the cut keeps the `N` brightest
//! stars of the field and no other; without a cut the rendering is the one before it, pixel for
//! pixel; the brightness follows the limit; and a field cut to its brightest stars is extracted
//! star for star and solved where it was rendered.

mod common;

use common::{HEIGHT, WIDTH, angle_difference_deg, separation_deg};
use cyclops_solve::synthetic::{self, DEFAULT_LIMIT_MAGNITUDE, Pointing, Rendering};

/// Orion near the equator, the first witness: about 140 stars of the test database in 22°.
const ORION: Pointing = Pointing {
    ra_deg: 83.8,
    dec_deg: -1.2,
    roll_deg: 0.0,
};

#[test]
fn the_cut_keeps_the_brightest_stars_of_the_field_and_no_other() {
    let solver = common::solver();
    let database = solver.database();
    let all = synthetic::rendered_stars(database, &ORION, 22.0, WIDTH, HEIGHT, None);
    assert_eq!(
        all,
        synthetic::project_stars(database, &ORION, 22.0, WIDTH, HEIGHT),
        "without a cut, every star of the field"
    );
    assert!(all.len() > 50, "{} stars in the field", all.len());
    for count in [1, 10, 25, all.len(), all.len() + 5] {
        let cut = synthetic::rendered_stars(database, &ORION, 22.0, WIDTH, HEIGHT, Some(count));
        assert_eq!(cut.len(), count.min(all.len()), "cut at {count}");
        assert!(
            cut.windows(2).all(|pair| pair[0].2 <= pair[1].2),
            "brightest first"
        );
        assert!(
            cut.iter().all(|star| all.contains(star)),
            "stars of the field"
        );
        let faintest_kept = cut.last().unwrap().2;
        let left_out = all.iter().filter(|star| !cut.contains(star));
        assert!(
            left_out.clone().all(|star| star.2 >= faintest_kept),
            "cut at {count}: a star left out is brighter than one kept"
        );
    }
}

#[test]
fn a_cut_that_keeps_every_star_renders_the_field_as_without_a_cut() {
    // tetra3 stores its catalogue brightest first, and the cut sorts stably: keeping every star
    // keeps the catalogue's order, so the pixels are the same, to the bit. It also shows that the
    // brightest stars of a field are its first in the catalogue.
    let solver = common::solver();
    let full = synthetic::star_field(
        solver.database(),
        &ORION,
        22.0,
        WIDTH,
        HEIGHT,
        &Rendering::default(),
    );
    let cut = synthetic::star_field(
        solver.database(),
        &ORION,
        22.0,
        WIDTH,
        HEIGHT,
        &Rendering {
            max_stars: Some(usize::MAX),
            ..Rendering::default()
        },
    );
    assert!(full == cut, "the same pixels");
}

#[test]
fn the_brightness_follows_the_databases_limit() {
    assert_eq!(
        Rendering::for_limit_magnitude(DEFAULT_LIMIT_MAGNITUDE),
        Rendering::default()
    );
    // A star at the guide database's limit (10.0) gets the flux a star at the default's limit
    // (6.6) gets by default: 1 part in 10⁵ (f32 powers).
    let default = Rendering::default();
    let guide = Rendering::for_limit_magnitude(10.0);
    let at_limit = guide.flux_mag0 * 10f32.powf(-0.4 * 10.0);
    let default_at_limit = default.flux_mag0 * 10f32.powf(-0.4 * DEFAULT_LIMIT_MAGNITUDE);
    assert!(
        (at_limit / default_at_limit - 1.0).abs() < 1e-5,
        "{at_limit} {default_at_limit}"
    );
    // Only the brightness moves.
    assert_eq!(
        Rendering {
            flux_mag0: default.flux_mag0,
            ..guide
        },
        default
    );
}

#[test]
fn a_field_cut_to_its_brightest_stars_is_extracted_star_for_star_and_solved() {
    // Orion cut to 15 stars, at the brightness of the test database's limit: the extraction
    // finds the 15, and the solver places them where they were rendered, within the witnesses'
    // tolerances (`witness.rs`).
    let mut solver = common::solver_unreached_budget();
    let rendering = Rendering {
        max_stars: Some(15),
        ..Rendering::for_limit_magnitude(solver.database().props.star_max_magnitude)
    };
    let pixels = synthetic::star_field(solver.database(), &ORION, 22.0, WIDTH, HEIGHT, &rendering);
    let image = common::image(pixels);
    let stars = solver.extract(&image).expect("an extraction");
    assert_eq!(stars.len(), 15, "the 15 stars and no other");
    let outcome = solver.process(&image, 22.0);
    let solution = outcome.result.expect("solved");
    let off = separation_deg(
        solution.ra_deg,
        solution.dec_deg,
        ORION.ra_deg,
        ORION.dec_deg,
    );
    println!(
        "Orion cut to 15: {} matched, centre {:.2}″ off, roll {:.4}° off, field {:.4}°",
        solution.matched_stars,
        off * 3600.0,
        angle_difference_deg(solution.roll_deg, ORION.roll_deg),
        solution.field_deg
    );
    assert!(off < 0.01, "centre {off}° off");
    assert!(angle_difference_deg(solution.roll_deg, ORION.roll_deg) < 0.05);
    assert!((solution.field_deg - 22.0).abs() < 0.03);
    assert!(solution.matched_stars <= 15);
}
