// SOURCE: cyclops — 4_Firmware/solve/tests/quality.rs
// AUTHOR: engineer
// DATE: 2026-10-21
// STATUS: active

//! The quality of a solution, in arcseconds: tetra3 gives its residuals and the covariance of the
//! pointing in radians, and the solution carries them in arcseconds (#321). Read against tetra3's
//! own values for the same stars and the same configuration: the residuals' RMS, 90th percentile
//! and maximum, and the pointing's 1σ, `hypot(σ_ξ, σ_η)` (tetra3's `Solution::attitude_sigma_rad`).

mod common;

use cyclops_solve::synthetic::{self, Rendering};
use cyclops_solve::validity::Validity;
use tetra3::SolveConfig;

/// Arcseconds in a radian: the 648 000″ of a half turn over π, evaluated to the 17 significant
/// digits of a binary64, written out rather than computed.
const ARCSEC_PER_RAD: f64 = 206_264.806_247_096_36;

#[test]
fn the_quality_is_tetra3s_radians_in_arcseconds() {
    assert!((ARCSEC_PER_RAD / (648_000.0 / std::f64::consts::PI) - 1.0).abs() < 1e-15);

    let mut solver = common::solver_unreached_budget();
    let (pointing, rendered_deg, declared_deg) = common::WITNESSES[0];
    let pixels = synthetic::star_field(
        solver.database(),
        &pointing,
        rendered_deg,
        common::WIDTH,
        common::HEIGHT,
        &Rendering::default(),
    );
    let image = common::image(pixels);
    let solution = solver.process(&image, declared_deg).result.expect("solved");

    // tetra3 on the same stars, configured as the processing configures it (`solver.rs`, `run`),
    // under a time bound that does not bind: its search is deterministic, the same solution.
    let validity = Validity::default();
    let stars = solver.extract(&image).expect("an extraction");
    let expected_rad = declared_deg.to_radians();
    let mut config = SolveConfig::new(expected_rad as f32, common::WIDTH, common::HEIGHT);
    config.fov_max_error_rad = Some((expected_rad * f64::from(validity.field_tolerance)) as f32);
    config.match_threshold = validity.match_threshold;
    config.solve_timeout_ms = Some(60_000);
    let found = solver
        .database()
        .solve_from_centroids(&stars, &config)
        .expect("tetra3 solves the witness");
    assert_eq!(
        solution.matched_stars, found.num_matches,
        "the same solution"
    );
    assert_eq!(
        solution.field_deg,
        f64::from(found.fov_rad).to_degrees(),
        "the same solution"
    );

    // One rounding of binary64 apart at most: the product, and the constant's last digit.
    let in_arcsec = |rad: f64| rad * ARCSEC_PER_RAD;
    let close = |name: &str, value: f64, rad: f64| {
        let expected = in_arcsec(rad);
        assert!(
            expected > 0.0 && expected.is_finite() && (value / expected - 1.0).abs() < 1e-12,
            "{name}: {value}″, tetra3 {rad} rad = {expected}″"
        );
    };
    let quality = solution.quality;
    close("rmse", quality.rmse_arcsec, f64::from(found.rmse_rad));
    close("p90", quality.p90_arcsec, f64::from(found.p90e_rad));
    close("max", quality.max_arcsec, f64::from(found.max_err_rad));
    let [_, sigma_xi, sigma_eta] = found.attitude_sigma_rad();
    close(
        "pointing sigma",
        quality.pointing_sigma_arcsec,
        sigma_xi.hypot(sigma_eta),
    );
    assert_eq!(
        quality.false_match_probability, found.prob,
        "the probability, as tetra3 gives it"
    );

    // What the numbers mean on a synthetic field rendered at the stars' places: residuals under
    // a pixel (22° over 1014 pixels: 78.1″), ordered.
    let pixel_arcsec = declared_deg * 3600.0 / f64::from(common::WIDTH);
    println!(
        "Orion: rmse {:.2}″, p90 {:.2}″, max {:.2}″, pointing σ {:.3}″ (pixel {pixel_arcsec:.1}″)",
        quality.rmse_arcsec, quality.p90_arcsec, quality.max_arcsec, quality.pointing_sigma_arcsec
    );
    assert!(quality.rmse_arcsec <= quality.max_arcsec);
    assert!(quality.p90_arcsec <= quality.max_arcsec);
    assert!(quality.max_arcsec < pixel_arcsec, "{quality:?}");
    assert!(
        quality.pointing_sigma_arcsec < quality.rmse_arcsec,
        "{quality:?}"
    );
}
