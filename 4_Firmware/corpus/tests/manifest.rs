// SOURCE: cyclops — 4_Firmware/corpus/tests/manifest.rs
// AUTHOR: engineer
// DATE: 2026-10-12
// STATUS: active

//! The manifest: the committed one is whole and consistent, every band follows the centred-band
//! rule, and a manifest the tool cannot rely on is refused with its line.

use cyclops_corpus::manifest::{Band, Manifest};

const HEAD: &str = "base https://example.org/pinned/\nmargin 0.10\n";
const SHA: &str = "8c1f29b49e6e041ded847a9b17a78d9bb7959169c96db0873a62d10ec2d639d9";

#[test]
fn the_committed_manifest_is_whole() {
    let manifest = Manifest::builtin();
    // Every file of cedar-solve's examples/data/medium_fov at the pinned commit.
    assert_eq!(manifest.images.len(), 23);
    assert!(
        manifest
            .base
            .contains("/smroid/cedar-solve/607e3f8da7db0743bb6a26037e21c40b6befe49a/"),
        "{}",
        manifest.base
    );
    // Fields of the order of Cyclops's lenses: 10° to 30°.
    assert!(
        manifest
            .images
            .iter()
            .all(|image| (10.0..=30.0).contains(&image.field_deg))
    );
    let url = manifest.url(&manifest.images[0]);
    assert!(url.starts_with("https://raw.githubusercontent.com/") && url.ends_with(".jpg"));
}

#[test]
fn the_committed_bands_follow_the_rule_with_the_written_margin() {
    let manifest = Manifest::builtin();
    // The margin is the design's default, written before any run under the rule.
    assert_eq!(manifest.margin, 0.10);
    for image in &manifest.images {
        let band = manifest.band(image);
        let f = image.field_deg;
        assert!(
            (band.min_deg - 0.9 * f).abs() <= 5e-7,
            "{image:?}: {band:?}"
        );
        assert!(
            (band.max_deg - 1.1 * f).abs() <= 5e-7,
            "{image:?}: {band:?}"
        );
        // Centred: the field is in the middle of its band.
        assert!(((band.min_deg + band.max_deg) / 2.0 - f).abs() <= 5e-7);
        assert!(manifest.bands().contains(&band));
    }
    // One database per distinct expected field: 11.4, 10.2, 11.5, 15.5, 11.0, 10.9, 10.1, 20.3.
    let bands = manifest.bands();
    assert_eq!(bands.len(), 8, "{bands:?}");
    let names: Vec<&str> = bands.iter().map(|b| b.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "fov-11.4", "fov-10.2", "fov-11.5", "fov-15.5", "fov-11", "fov-10.9", "fov-10.1",
            "fov-20.3"
        ]
    );
}

#[test]
fn the_committed_floor_and_known_failures_account_for_every_image() {
    let manifest = Manifest::builtin();
    let Some(floor) = &manifest.floor else {
        panic!("corpus.txt has no floor: measure it (README.md, Results), then write it");
    };
    // Measured once, on CI run 1682 of commit c350bf7: 20 right of 23.
    assert_eq!(
        (floor.right, floor.date.as_str(), floor.commit.as_str()),
        (20, "2026-10-12", "c350bf7")
    );
    // At the measurement, every image is right or known: none is unaccounted for.
    assert_eq!(
        floor.right + manifest.known.len(),
        manifest.images.len(),
        "{floor:?} {:?}",
        manifest.known
    );
}

#[test]
fn a_centred_band_is_the_field_times_one_plus_or_minus_the_margin() {
    let band = Band::centred(20.0, 0.10);
    assert_eq!(band.name, "fov-20");
    assert_eq!((band.min_deg, band.max_deg), (18.0, 22.0));
    // Rounded to a millionth of a degree: they print as the rule writes them.
    let band = Band::centred(10.2, 0.10);
    assert_eq!(band.name, "fov-10.2");
    assert_eq!(
        (band.min_deg.to_string(), band.max_deg.to_string()),
        ("9.18".into(), "11.22".into())
    );
    let band = Band::centred(10.2, 0.25);
    assert_eq!((band.min_deg, band.max_deg), (7.65, 12.75));
}

#[test]
fn a_well_formed_manifest_is_read() {
    let text = format!(
        "# comment\n\n{HEAD}floor 1 2026-10-12 4464f40\nimage a.jpg 11.4 {SHA}\n\
         image c.JPEG 10 {SHA}\nimage d.jpg 11.4 {SHA}\nknown c.JPEG no-match trees across the field\n"
    );
    let manifest = Manifest::parse(&text).unwrap();
    assert_eq!(manifest.base, "https://example.org/pinned/");
    assert_eq!(manifest.margin, 0.10);
    let floor = manifest.floor.as_ref().unwrap();
    assert_eq!(
        (floor.right, floor.date.as_str(), floor.commit.as_str()),
        (1, "2026-10-12", "4464f40")
    );
    assert_eq!(manifest.images.len(), 3);
    assert_eq!(manifest.images[0].field_deg, 11.4);
    assert_eq!(
        manifest.url(&manifest.images[1]),
        "https://example.org/pinned/c.JPEG"
    );
    // Two images of one field share one band.
    assert_eq!(manifest.bands().len(), 2);
    let known = manifest.known("c.JPEG").unwrap();
    assert_eq!(
        (known.output.as_str(), known.reason.as_str()),
        ("no-match", "trees across the field")
    );
    assert!(manifest.known("a.jpg").is_none());
    // The floor is optional: until it is measured.
    let manifest = Manifest::parse(&format!("{HEAD}image a.jpg 11 {SHA}\n")).unwrap();
    assert!(manifest.floor.is_none() && manifest.known.is_empty());
}

#[test]
fn a_manifest_that_cannot_be_relied_on_is_refused_with_its_line() {
    let image = format!("image a.jpg 11 {SHA}\n");
    let cases = [
        (format!("{HEAD}{image}{image}"), 4, "twice"),
        (format!("{HEAD}image a.jpg -1 {SHA}\n"), 3, "positive"),
        (format!("{HEAD}image a.jpg 120 {SHA}\n"), 3, "finder"),
        (
            format!("{HEAD}image a.jpg 11 {}\n", SHA.to_uppercase()),
            3,
            "SHA-256",
        ),
        (
            format!("{HEAD}image a.jpg 11 {}\n", &SHA[1..]),
            3,
            "SHA-256",
        ),
        (format!("{HEAD}image a.png 11 {SHA}\n"), 3, ".jpg"),
        (format!("{HEAD}image d/a.jpg 11 {SHA}\n"), 3, ".jpg"),
        // The bands are no longer written: the rule makes them.
        (
            format!("{HEAD}band b 10 12\n{image}"),
            3,
            "not a manifest record",
        ),
        (
            format!("{HEAD}image a.jpg b 11 {SHA}\n"),
            3,
            "not a manifest record",
        ),
        (format!("{HEAD}margin 0.2\n{image}"), 3, "second `margin`"),
        (
            format!("base https://example.org/\nmargin 0\n{image}"),
            2,
            "strictly between 0 and 1",
        ),
        (
            format!("base https://example.org/\nmargin 1\n{image}"),
            2,
            "strictly between 0 and 1",
        ),
        (
            format!("base https://example.org/\nmargin 10%\n{image}"),
            2,
            "strictly between 0 and 1",
        ),
        (
            format!("{HEAD}floor 0 2026-10-12 4464f40\n{image}"),
            3,
            "positive",
        ),
        (
            format!("{HEAD}floor 2 2026-10-12 4464f40\n{image}"),
            3,
            "above the 1 images",
        ),
        (
            format!("{HEAD}floor 1 12/10/2026 4464f40\n{image}"),
            3,
            "YYYY-MM-DD",
        ),
        (
            format!("{HEAD}floor 1 2026-10-12 4464F40\n{image}"),
            3,
            "hexadecimal",
        ),
        (
            format!("{HEAD}floor 1 2026-10-12 4464\n{image}"),
            3,
            "hexadecimal",
        ),
        (
            format!("{HEAD}floor 1 2026-10-12 4464f40\nfloor 1 2026-10-12 4464f40\n{image}"),
            4,
            "second `floor`",
        ),
        (
            format!("{HEAD}known a.jpg no-match before\n{image}"),
            3,
            "no image",
        ),
        (
            format!("{HEAD}{image}known a.jpg no-match x\nknown a.jpg no-match y\n"),
            5,
            "twice",
        ),
        (
            format!("{HEAD}{image}known a.jpg NoMatch x\n"),
            4,
            "one word",
        ),
        (
            format!("{HEAD}{image}known a.jpg no-match\n"),
            4,
            "not a manifest record",
        ),
        (format!("{HEAD}picture a.jpg\n"), 3, "not a manifest record"),
        ("base http://example.org/\n".to_string(), 1, "https"),
        ("base https://example.org\n".to_string(), 1, "ending in /"),
        (format!("{HEAD}base https://example.org/b/\n"), 3, "second"),
        (format!("margin 0.1\n{image}"), 0, "no `base`"),
        (
            format!("base https://example.org/\n{image}"),
            0,
            "no `margin`",
        ),
        (HEAD.to_string(), 0, "no image"),
    ];
    for (text, line, reason) in cases {
        let error = Manifest::parse(&text).expect_err(&text);
        assert_eq!(error.line, line, "{text}: {error}");
        assert!(error.reason.contains(reason), "{text}: {error}");
    }
}
