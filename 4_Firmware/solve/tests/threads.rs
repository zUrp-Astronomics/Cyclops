// SOURCE: cyclops — 4_Firmware/solve/tests/threads.rs
// AUTHOR: engineer
// DATE: 2026-10-19 (revised 2026-10-19, #268: no JPEG input)
// STATUS: active

//! The thread count changes nothing but the time: on 1 thread and on N (2 and 4, or the
//! machine's cores if fewer), the same images give the same stars, in the same order, to the
//! bit, and the same outcome, solution to the bit. The images are the suite's synthetic ones:
//! the five witnesses, the IMX477 frames of both modes, the IMX296's full frame, and skies of the negative corpus (their stars only: a search that finds nothing ends by its
//! clock or by its patterns, and the time bound is not what is compared here). The solvers run
//! under no time bound (`common::UNREACHED_BUDGET`), not the product's 5 s: the IMX477's full
//! frame, extracted on 1 thread in the suite's debug build, took 6.1 s on a loaded runner (CI run
//! 3256), and a timeout there says nothing of the threads.

mod common;

use common::{HEIGHT, WIDTH, WITNESSES};
use cyclops_capture::frame_file;
use cyclops_solve::image::Image;
use cyclops_solve::outcome::{Outcome, Solution};
use cyclops_solve::solver::{Params, Solver, max_threads};
use cyclops_solve::synthetic::{self, Rendering};
use tetra3::Centroid;

/// The thread counts compared with 1.
fn counts() -> Vec<usize> {
    let mut counts: Vec<usize> = [2, 4].iter().map(|&n| n.min(max_threads())).collect();
    counts.dedup();
    counts
}

fn solver(threads: usize) -> Solver {
    let params = Params {
        threads,
        time_budget: common::UNREACHED_BUDGET,
        ..Params::default()
    };
    let solver = Solver::load(&cyclops_stardb::test_base_path(), params)
        .unwrap_or_else(|e| panic!("{threads} threads: {e}"));
    assert_eq!(solver.pool_threads(), threads, "the solver's pool");
    solver
}

/// What an image is made from, as the solver receives it.
enum Input {
    Luminance(Image),
    Frame(Vec<u8>),
}

impl Input {
    fn image(&self) -> Image {
        match self {
            Input::Luminance(image) => image.clone(),
            Input::Frame(file) => {
                let (header, data) = frame_file::parse(file).expect("a valid .cyraw");
                Image::from_frame(&header, data).expect("an image")
            }
        }
    }

    fn process(&self, solver: &mut Solver, field_deg: f64) -> Outcome {
        match self {
            Input::Luminance(image) => solver.process(image, field_deg),
            Input::Frame(file) => {
                let (header, data) = frame_file::parse(file).expect("a valid .cyraw");
                solver.process_frame(&header, data, field_deg)
            }
        }
    }
}

fn frame_file((header, data): (cyclops_capture::frame_file::FrameHeader, Vec<u8>)) -> Vec<u8> {
    let mut file = header.encode().expect("header").into_bytes();
    file.extend_from_slice(&data);
    file
}

/// The images that are solved: name, input, declared field.
fn solved_cases(database: &tetra3::SolverDatabase) -> Vec<(String, Input, f64)> {
    let field = |pointing, field, width, height| {
        synthetic::star_field(
            database,
            pointing,
            field,
            width,
            height,
            &Rendering::default(),
        )
    };
    let mut cases = Vec::new();
    for (pointing, rendered, declared) in &WITNESSES {
        let pixels = field(pointing, *rendered, WIDTH, HEIGHT);
        cases.push((
            format!("witness {pointing:?}"),
            Input::Luminance(common::image(pixels)),
            *declared,
        ));
    }
    let (pointing, rendered, _) = &WITNESSES[0];
    let pixels = field(pointing, *rendered, WIDTH, HEIGHT);
    cases.push((
        "IMX477 2×2 binned frame".into(),
        Input::Frame(frame_file(synthetic::raw_frame(&pixels, WIDTH, HEIGHT, 1))),
        *rendered,
    ));
    let pixels = field(pointing, *rendered, 2 * WIDTH, 2 * HEIGHT);
    cases.push((
        "IMX477 full frame".into(),
        Input::Frame(frame_file(synthetic::raw_frame(
            &pixels,
            2 * WIDTH,
            2 * HEIGHT,
            2,
        ))),
        *rendered,
    ));
    // The monochrome IMX296's only mode, 1456 × 1088, as `witness.rs` solves it.
    let (pointing, rendered, _) = &WITNESSES[2];
    let pixels = field(pointing, *rendered, 1456, 1088);
    cases.push((
        "IMX296 full frame".into(),
        Input::Frame(frame_file(synthetic::raw_mono_frame(
            &pixels, 1456, 1088, 3,
        ))),
        *rendered,
    ));
    cases
}

/// Two star lists are the same to the bit: positions, brightness, covariance, order.
fn assert_same_stars(one: &[Centroid], other: &[Centroid], name: &str) {
    assert_eq!(one.len(), other.len(), "{name}: star count");
    for (index, (a, b)) in one.iter().zip(other).enumerate() {
        assert!(
            a.x.to_bits() == b.x.to_bits() && a.y.to_bits() == b.y.to_bits(),
            "{name}: star {index} at ({}, {}) and ({}, {})",
            a.x,
            a.y,
            b.x,
            b.y
        );
        // The brightness and the covariance, by their shortest exact representation.
        assert_eq!(format!("{a:?}"), format!("{b:?}"), "{name}: star {index}");
    }
}

/// Two solutions are the same to the bit.
fn assert_same_solution(one: &Solution, other: &Solution, name: &str) {
    let bits = |s: &Solution| {
        [
            s.ra_deg,
            s.dec_deg,
            s.roll_deg,
            s.field_deg,
            s.quality.false_match_probability,
            s.quality.rmse_arcsec,
            s.quality.p90_arcsec,
            s.quality.max_arcsec,
            s.quality.pointing_sigma_arcsec,
        ]
        .map(f64::to_bits)
    };
    assert_eq!(bits(one), bits(other), "{name}: {one:?} and {other:?}");
    assert_eq!(one.matched_stars, other.matched_stars, "{name}: matched");
    assert_eq!(one.mirrored, other.mirrored, "{name}: mirrored");
}

#[test]
fn the_solved_images_give_the_same_stars_and_solution_on_any_thread_count() {
    let mut single = solver(1);
    let cases = solved_cases(single.database());
    for threads in counts() {
        let mut parallel = solver(threads);
        for (name, input, declared) in &cases {
            let name = format!("{name}, 1 and {threads} threads");
            let image = input.image();
            let one = single.extract(&image).expect("extracted");
            let other = parallel.extract(&image).expect("extracted");
            assert_same_stars(&one, &other, &name);

            let one = input.process(&mut single, *declared);
            let other = input.process(&mut parallel, *declared);
            assert_eq!(one.stars_extracted, other.stars_extracted, "{name}");
            assert_eq!(one.sensor_timestamp_ns, other.sensor_timestamp_ns, "{name}");
            let (Ok(a), Ok(b)) = (&one.result, &other.result) else {
                panic!("{name}: not solved: {:?} / {:?}", one.result, other.result);
            };
            assert_same_solution(a, b, &name);
            println!(
                "{name}: {} stars, {} matched; extraction {:?} and {:?}",
                one.stars_extracted, a.matched_stars, one.extraction, other.extraction
            );
        }
    }
}

#[test]
fn the_skies_of_the_negative_corpus_give_the_same_stars_on_any_thread_count() {
    let skies = [
        ("noise", common::noise(5.0, 11)),
        ("clouds", common::clouds(12)),
        ("hot pixels", common::hot_pixels(400, 13)),
        (
            "300 random stars",
            common::random_stars(300, 14, common::noise(5.0, 15)),
        ),
        (
            "100 random stars behind clouds",
            common::random_stars(100, 16, common::clouds(17)),
        ),
    ];
    let mut single = solver(1);
    for threads in counts() {
        let mut parallel = solver(threads);
        for (name, pixels) in &skies {
            let image = common::image(pixels.clone());
            let name = format!("{name}, 1 and {threads} threads");
            let one = single.extract(&image).expect("extracted");
            let other = parallel.extract(&image).expect("extracted");
            assert_same_stars(&one, &other, &name);
            println!("{name}: {} stars", one.len());
        }
    }
}
