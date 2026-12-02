// SOURCE: cyclops — 4_Firmware/corpus/tests/jpeg.rs
// AUTHOR: engineer
// DATE: 2026-10-19 (#268: from `cyclops-solve`'s `tests/image.rs` and `tests/witness.rs`)
// STATUS: active

//! How the corpus reads a JPEG: a grey one to its values, a colour one to the sum of its
//! channels, one too large refused before decoding, what is not one refused; and a synthetic sky
//! as an 8-bit grey JPEG, read so and solved by `cyclops-solve` at its default validity
//! parameters, under no time bound.

use cyclops_corpus::jpeg::{JpegError, is_jpeg_name, luminance};
use cyclops_solve::image::ImageError;
use cyclops_solve::solver::{NO_TIME_BOUND, Params, Solver};
use cyclops_solve::synthetic::{self, Pointing, Rendering};

/// A grey JPEG (quality 95) of a luminance image: each value divided by `divisor`, rounded and
/// clipped to 8 bits, as a camera's JPEG would hold it.
fn jpeg_grey(pixels: &[f32], width: u32, height: u32, divisor: f32) -> Vec<u8> {
    let bytes: Vec<u8> = pixels
        .iter()
        .map(|v| (v / divisor).round().clamp(0.0, 255.0) as u8)
        .collect();
    encode(&bytes, width, height, image::ExtendedColorType::L8)
}

fn encode(bytes: &[u8], width: u32, height: u32, color: image::ExtendedColorType) -> Vec<u8> {
    let mut file = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut file, 95)
        .encode(bytes, width, height, color)
        .expect("a JPEG");
    file
}

#[test]
fn a_jpg_or_jpeg_name_is_a_jpeg() {
    for name in ["a.jpg", "b.JPEG", "c.Jpg", "y.jpeg"] {
        assert!(is_jpeg_name(name), "{name}");
    }
    for name in ["a.cyraw", "a.jpg.cyraw", "jpg", "a.png", "a", "a.jpgx"] {
        assert!(!is_jpeg_name(name), "{name}");
    }
}

#[test]
fn a_grey_jpeg_gives_its_values() {
    // A flat image survives JPEG compression to within a level.
    let file = jpeg_grey(&[400.0; 64 * 48], 64, 48, 4.0);
    let image = luminance(&file).unwrap();
    assert_eq!((image.width(), image.height()), (64, 48));
    assert_eq!(image.sensor_timestamp_ns(), None);
    assert!(
        image.pixels().iter().all(|v| (v - 100.0).abs() <= 1.0),
        "{:?}",
        &image.pixels()[..8]
    );
}

#[test]
fn a_colour_jpeg_gives_the_sum_of_its_channels() {
    let rgb: Vec<u8> = [10u8, 20, 30].repeat(32 * 16);
    let image = luminance(&encode(&rgb, 32, 16, image::ExtendedColorType::Rgb8)).unwrap();
    assert_eq!((image.width(), image.height()), (32, 16));
    // The colour is subsampled and rounded by the compression: the sum, 60, within a few levels.
    assert!(
        image.pixels().iter().all(|v| (v - 60.0).abs() <= 3.0),
        "{:?}",
        &image.pixels()[..8]
    );
}

#[test]
fn a_jpeg_larger_than_the_imx477_is_refused_before_decoding() {
    // A small JPEG whose frame header claims 5000 × 4000: the size is read from the header and
    // refused before any pixel is decoded.
    let mut file = jpeg_grey(&[0.0; 64], 8, 8, 1.0);
    let sof = file
        .windows(2)
        .position(|w| w == [0xFF, 0xC0])
        .expect("a baseline frame header");
    file[sof + 5..sof + 7].copy_from_slice(&4000u16.to_be_bytes());
    file[sof + 7..sof + 9].copy_from_slice(&5000u16.to_be_bytes());
    assert_eq!(
        luminance(&file),
        Err(JpegError::Image(ImageError::TooLarge {
            width: 5000,
            height: 4000
        }))
    );
    // The largest frame's size passes. The decoder is lenient: the data of an 8 × 8 image under
    // a 4056 × 3040 header decodes, the rest filled in (the corpus pins every file's SHA-256).
    file[sof + 5..sof + 7].copy_from_slice(&3040u16.to_be_bytes());
    file[sof + 7..sof + 9].copy_from_slice(&4056u16.to_be_bytes());
    let image = luminance(&file).unwrap();
    assert_eq!((image.width(), image.height()), (4056, 3040));
}

#[test]
fn what_is_not_a_jpeg_is_refused() {
    for file in [&b""[..], b"not a jpeg at all", &[0xFF, 0xD8, 0xFF]] {
        assert!(
            matches!(luminance(file), Err(JpegError::Decode(_))),
            "{file:?}"
        );
    }
}

#[test]
fn a_grey_jpeg_of_a_synthetic_sky_is_solved() {
    // A sky of the test database's catalogue, Pegasus across RA 0h (a witness of
    // `cyclops-solve`'s `tests/witness.rs`), as an 8-bit grey JPEG, the format of the corpus: a
    // quarter of the levels (background 50, noise 1.25), its brightest stars clipped at 255, then
    // compressed. It is read as the corpus reads its images and solved at the default validity
    // parameters, under no time bound, as `cyclops-solve`'s own tests that do not prove the time
    // bound (its `tests/common/mod.rs`, `UNREACHED_BUDGET`) and as `CI / corpus` solves the real
    // images (`check::params`): under any bound its verdict would depend on the machine's speed.
    // The bound is proved by `cyclops-solve`'s `tests/processing.rs`.
    let params = Params {
        time_budget: NO_TIME_BOUND,
        ..Params::default()
    };
    let mut solver = Solver::load(&cyclops_stardb::test_base_path(), params)
        .unwrap_or_else(|e| panic!("test base: {e}"));
    let pointing = Pointing {
        ra_deg: 359.6,
        dec_deg: 20.0,
        roll_deg: 300.0,
    };
    let (width, height, field) = (1014, 760, 21.0);
    let pixels = synthetic::star_field(
        solver.database(),
        &pointing,
        field,
        width,
        height,
        &Rendering::default(),
    );
    let image = luminance(&jpeg_grey(&pixels, width, height, 4.0)).unwrap();
    let outcome = solver.process(&image, field);
    let solution = outcome
        .result
        .unwrap_or_else(|failure| panic!("not solved: {failure}"));
    assert_eq!(outcome.sensor_timestamp_ns, None);
    // The tolerances of the witnesses: the centre within 0.01° (36″, under half a pixel of this
    // image), the roll within 0.05°, the field within 0.03°.
    let off_ra = (solution.ra_deg - pointing.ra_deg + 180.0).rem_euclid(360.0) - 180.0;
    let off_dec = solution.dec_deg - pointing.dec_deg;
    let off_deg = (off_ra * pointing.dec_deg.to_radians().cos()).hypot(off_dec);
    let off_roll = (solution.roll_deg - pointing.roll_deg + 180.0).rem_euclid(360.0) - 180.0;
    println!(
        "grey JPEG: {} stars extracted, {} matched, centre off by {:.1}″, roll off by {:.4}°, field {:.4}°",
        outcome.stars_extracted,
        solution.matched_stars,
        off_deg * 3600.0,
        off_roll.abs(),
        solution.field_deg,
    );
    assert!(off_deg < 0.01, "centre {off_deg}° off: {solution:?}");
    assert!(off_roll.abs() < 0.05, "roll {off_roll}° off: {solution:?}");
    assert!((solution.field_deg - field).abs() < 0.03, "{solution:?}");
}
