// SOURCE: cyclops — 4_Firmware/corpus/tests/reference.rs
// AUTHOR: engineer
// DATE: 2026-10-12
// STATUS: active

//! The reading of the reference: the outputs of astrometry.net's tools, the reference pixels, and
//! the quantities derived from them. The samples are what astrometry.net 0.97 (Debian
//! 0.97+dfsg-2) printed in CI for `hale_bopp.jpg` of the corpus, 917 × 600 pixels.

mod common;

use cyclops_corpus::reference::{
    Reference, parse_wcsinfo, parse_xy2rd, reference_pixels, residuals_arcsec,
};

const WCSINFO: &str = "crpix0 459\ncrpix1 300.5\nimagew 917\nimageh 600\nparity 1\n\
pixscale 61.0203120826\norientation -105.83158\nra_center 42.4583178226\n\
dec_center 45.8019223217\nfieldw 15.46\n";

/// `wcs-xy2rd` at the four reference pixels of hale_bopp.jpg.
const HALE_BOPP: [(f64, f64); 4] = [
    (42.4583178226, 45.8019223217),
    (46.0020596137, 46.4417414915),
    (45.1299996301, 38.3278471147),
    (38.9525113831, 53.1854769493),
];

#[test]
fn the_size_is_read_from_wcsinfo() {
    assert_eq!(parse_wcsinfo(WCSINFO), Ok((917, 600)));
    assert_eq!(
        parse_wcsinfo("imagew 1920.000000\nimageh 1080\n"),
        Ok((1920, 1080))
    );
    for bad in [
        "imageh 600\n",
        "imagew 917\n",
        "imagew 9.5\nimageh 2\n",
        "imagew x\nimageh 2\n",
    ] {
        assert!(parse_wcsinfo(bad).is_err(), "{bad:?}");
    }
}

#[test]
fn the_sky_position_is_read_from_wcs_xy2rd() {
    assert_eq!(
        parse_xy2rd(
            "Pixel (459.0000000000, 300.5000000000) -> RA,Dec (42.4583178226, 45.8019223217)\n"
        ),
        Ok((42.4583178226, 45.8019223217))
    );
    // Right ascension is brought into [0, 360).
    assert_eq!(
        parse_xy2rd("Pixel (1, 1) -> RA,Dec (-0.5, -10)"),
        Ok((359.5, -10.0))
    );
    for bad in [
        "",
        "Pixel (1, 1) -> RA,Dec (12.0)",
        "Pixel (1, 1) -> RA,Dec (nan, 3)",
        "Pixel (1, 1) -> RA,Dec (10, 95)",
    ] {
        assert!(parse_xy2rd(bad).is_err(), "{bad:?}");
    }
}

#[test]
fn the_reference_pixels_are_the_centre_above_it_and_the_edges() {
    // As solve-field counts them: 1-based, y down; the centre is tetra3's.
    assert_eq!(
        reference_pixels(917, 600),
        [(459.0, 300.5), (459.0, 150.5), (0.5, 300.5), (917.5, 300.5)]
    );
    assert_eq!(reference_pixels(2, 4)[0], (1.5, 2.5));
}

#[test]
fn centre_roll_field_and_parity_come_from_the_four_points() {
    let reference = Reference::from_points(917, 600, HALE_BOPP, &[3.0, 4.0]);
    assert_eq!((reference.ra_deg, reference.dec_deg), HALE_BOPP[0]);
    // solve-field printed "Field size: 15.4558 x 10.139 degrees" for this image, measured on the
    // same edges.
    assert!(
        (reference.field_deg - 15.4558).abs() < 1e-4,
        "{reference:?}"
    );
    // It printed "up is -105.832 degrees E of N", its up being the last line (FITS +y): the
    // first line's direction is 180° from it, 74.17°. The roll here is taken a quarter of the
    // image above the centre, not at the centre: they agree to 0.05°.
    assert!((reference.roll_deg - 74.168).abs() < 0.05, "{reference:?}");
    assert!(!reference.mirrored);
    assert_eq!(reference.matched_stars, 2);
    // RMS of 3″ and 4″.
    assert!((reference.residual_rms_arcsec - 12.5f64.sqrt()).abs() < 1e-12);
}

#[test]
fn a_mirrored_image_is_seen_as_mirrored() {
    // The same image flipped left to right: its left and right edges swap.
    let [centre, up, left, right] = HALE_BOPP;
    let reference = Reference::from_points(917, 600, [centre, up, right, left], &[1.0]);
    assert!(reference.mirrored);
    assert!((reference.field_deg - 15.4558).abs() < 1e-4);
}

#[test]
fn the_residuals_are_read_from_the_corr_table() {
    // Two matched stars: one placed 1″ North of its catalogue position, one exactly on it.
    let corr = common::fits_table(&[
        ("field_x", "D", vec![1.0, 2.0]),
        ("field_ra", "D", vec![10.0, 200.0]),
        ("field_dec", "D", vec![20.0 + 1.0 / 3600.0, -5.0]),
        ("index_id", "J", vec![7.0, 8.0]),
        ("index_ra", "D", vec![10.0, 200.0]),
        ("index_dec", "D", vec![20.0, -5.0]),
    ]);
    let residuals = residuals_arcsec(&corr).unwrap();
    assert_eq!(residuals.len(), 2);
    assert!((residuals[0] - 1.0).abs() < 1e-6, "{residuals:?}");
    assert!(residuals[1].abs() < 1e-9, "{residuals:?}");

    let without = common::fits_table(&[("field_ra", "D", vec![1.0])]);
    assert!(
        residuals_arcsec(&without)
            .unwrap_err()
            .contains("field_dec")
    );
}
