// SOURCE: cyclops — 4_Firmware/solve/tests/witness.rs
// AUTHOR: engineer
// DATE: 2026-10-11 (revised 2026-10-19, #228: the witnesses moved to `common`, shared with `threads.rs`;
// #268: the JPEG witness, to the corpus)
// STATUS: active

//! The positive witnesses: synthetic images built from the stars of the test database's own
//! catalogue, at a known pointing and a field of its band, are solved, under the default
//! validity parameters and no time bound (`common::UNREACHED_BUDGET`), to within
//! the tolerances written below. They prove that the database and the validity parameters can
//! solve, not how fast: the time bound is `processing.rs`'s. Without them, the negative corpus
//! (`negative.rs`) could pass with a solver that solves nothing.
//!
//! The pointings are picked, not drawn: the test database does not solve every field (its README
//! measured 191 of 200 random fields), and a witness must not depend on a draw.

mod common;

use common::{HEIGHT, WIDTH, WITNESSES, angle_difference_deg, separation_deg};
use cyclops_capture::frame_file;
use cyclops_solve::outcome::Outcome;
use cyclops_solve::synthetic::{self, Pointing, Rendering};

/// How far the solved image centre may be from the pointing: 0.01° (36″), under half a pixel of
/// these images (a 22° field over 1014 pixels is 78″ a pixel).
const POSITION_TOLERANCE_DEG: f64 = 0.01;
/// How far the solved orientation may be from the pointing's: 0.05°, a third of a pixel at the
/// edge of the image.
const ROLL_TOLERANCE_DEG: f64 = 0.05;
/// How far the solved field may be from the field the image was rendered with: 0.03°, 0.7 pixel
/// at the edges of the image. tetra3's final fit refines the orientation and the centre, not the
/// scale: the field comes from the pattern match, and was measured 0.011° off for the image
/// declared 3 % off its field.
const FIELD_TOLERANCE_DEG: f64 = 0.03;

fn assert_solved_at(outcome: &Outcome, pointing: &Pointing, field_deg: f64, name: &str) {
    let solution = match &outcome.result {
        Ok(solution) => solution,
        Err(failure) => panic!("{name}: not solved: {failure}"),
    };
    let off = separation_deg(
        solution.ra_deg,
        solution.dec_deg,
        pointing.ra_deg,
        pointing.dec_deg,
    );
    println!(
        "{name}: {} stars extracted, {} matched, centre off by {:.1}″, roll off by {:.4}°, \
         field {:.4}°, extraction {:?}, solve {:?}",
        outcome.stars_extracted,
        solution.matched_stars,
        off * 3600.0,
        angle_difference_deg(solution.roll_deg, pointing.roll_deg),
        solution.field_deg,
        outcome.extraction,
        outcome.solve,
    );
    assert!(off < POSITION_TOLERANCE_DEG, "{name}: centre {off}° off");
    let roll_off = angle_difference_deg(solution.roll_deg, pointing.roll_deg);
    assert!(
        roll_off < ROLL_TOLERANCE_DEG,
        "{name}: roll {roll_off}° off"
    );
    let field_off = (solution.field_deg - field_deg).abs();
    assert!(
        field_off < FIELD_TOLERANCE_DEG,
        "{name}: field {field_off}° off"
    );
    assert!(!solution.mirrored, "{name}: the image is not mirrored");
}

#[test]
fn star_fields_of_the_catalogue_are_solved_at_their_pointing() {
    let mut solver = common::solver_unreached_budget();
    for (pointing, field, declared) in WITNESSES {
        let name = format!("{pointing:?} at {field}°, declared {declared}°");
        let pixels = synthetic::star_field(
            solver.database(),
            &pointing,
            field,
            WIDTH,
            HEIGHT,
            &Rendering::default(),
        );
        let outcome = solver.process(&common::image(pixels), declared);
        assert_solved_at(&outcome, &pointing, field, &name);
        assert_eq!(outcome.sensor_timestamp_ns, None);
    }
}

#[test]
fn a_raw_frame_is_solved_and_dated_by_its_sensor_timestamp() {
    // The witness as the camera would write it: a 2028 × 1520 mosaic, 12 bits, CSI-2 packed,
    // through the .cyraw format and its reader.
    let mut solver = common::solver_unreached_budget();
    let (pointing, field, _) = WITNESSES[0];
    let pixels = synthetic::star_field(
        solver.database(),
        &pointing,
        field,
        WIDTH,
        HEIGHT,
        &Rendering::default(),
    );
    let timestamp = 4_271_828_182_845;
    let (header, data) = synthetic::raw_frame(&pixels, WIDTH, HEIGHT, timestamp);
    let mut file = header.encode().expect("header").into_bytes();
    file.extend_from_slice(&data);
    let (header, data) = frame_file::parse(&file).expect("a valid .cyraw");
    assert_eq!((header.width, header.height), (2 * WIDTH, 2 * HEIGHT));

    let outcome = solver.process_frame(&header, data, field);
    assert_solved_at(&outcome, &pointing, field, "raw frame");
    assert_eq!(outcome.sensor_timestamp_ns, Some(timestamp));
    assert!(outcome.solve.is_some());
}

#[test]
fn a_mono_frame_of_the_imx296_is_solved_at_full_resolution() {
    // The witness as InnoMaker's monochrome IMX296 would write it: its only mode, 1456 × 1088,
    // 10 bits, CSI-2 packed (R10_CSI2P), read pixel for pixel. Its field is one of the test
    // database's band: the 16 mm lens gives the IMX296 17.8°, outside it, and the suite commits
    // no other database. At 23.5° the pixel is 58″, the 16 mm lens's 44″ give or take.
    const MONO_WIDTH: u32 = 1456;
    const MONO_HEIGHT: u32 = 1088;
    let mut solver = common::solver_unreached_budget();
    let (pointing, field, _) = WITNESSES[2];
    let pixels = synthetic::star_field(
        solver.database(),
        &pointing,
        field,
        MONO_WIDTH,
        MONO_HEIGHT,
        &Rendering::default(),
    );
    let timestamp = 1_414_213_562_373;
    let (header, data) = synthetic::raw_mono_frame(&pixels, MONO_WIDTH, MONO_HEIGHT, timestamp);
    let mut file = header.encode().expect("header").into_bytes();
    file.extend_from_slice(&data);
    let (header, data) = frame_file::parse(&file).expect("a valid .cyraw");
    assert_eq!(header.pixel_format, "R10_CSI2P");
    assert_eq!((header.width, header.height), (MONO_WIDTH, MONO_HEIGHT));

    let outcome = solver.process_frame(&header, data, field);
    assert_solved_at(&outcome, &pointing, field, "IMX296 mono frame");
    assert_eq!(outcome.sensor_timestamp_ns, Some(timestamp));
}
