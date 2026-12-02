// SOURCE: cyclops — 4_Firmware/solve/tests/common/mod.rs
// AUTHOR: engineer
// DATE: 2026-10-11 (revised 2026-10-19, #228: the witnesses, from `witness.rs`; #260: the
// negative corpus at any image size, for the guide scope's; #268: the JPEG writers, to the corpus)
// STATUS: active

//! What the solve tests share: the solver on the committed test database, the image size, and
//! the pieces of the synthetic negative corpus.

#![allow(dead_code)] // each test file uses part of it

use std::time::Duration;

use cyclops_solve::image::Image;
use cyclops_solve::solver::{Clock, Params, Solver};
use cyclops_solve::synthetic::{self, Pointing, Random};

/// The image size of the tests: the luminance image of a 2×2 binned IMX477 frame (2028 × 1520),
/// by superpixel.
pub const WIDTH: u32 = 1014;
pub const HEIGHT: u32 = 760;

/// The fields the test images are declared with: the test database's band, 20° to 24°, its two
/// ends and its middle.
pub const FIELDS_DEG: [f64; 3] = [20.0, 22.0, 24.0];

/// The solver on the test database, every parameter at its default.
pub fn solver() -> Solver {
    Solver::load(&cyclops_stardb::test_base_path(), Params::default())
        .unwrap_or_else(|e| panic!("test base: {e}"))
}

/// The solver on the test database, validity at its defaults, under another time bound.
pub fn solver_with_budget(time_budget: Duration) -> Solver {
    let params = Params {
        time_budget,
        ..Params::default()
    };
    Solver::load(&cyclops_stardb::test_base_path(), params)
        .unwrap_or_else(|e| panic!("test base: {e}"))
}

/// The time bound of the tests whose property is not the time bound: none
/// ([`NO_TIME_BOUND`](cyclops_solve::solver::NO_TIME_BOUND)), so that their verdict does not
/// depend on the machine's speed. Under the product's 5 s, the IMX477's full frame took 6.1 s to
/// extract on 1 thread, in the suite's debug build, on a loaded runner (CI run 3256), and its
/// test failed on a timeout; a minute only moved the edge. The time bound itself is proved by
/// `processing.rs`, on a clock of its own ([`scripted_clock`]).
pub const UNREACHED_BUDGET: Duration = cyclops_solve::solver::NO_TIME_BOUND;

/// The solver on the test database, validity at its defaults, under [`UNREACHED_BUDGET`].
pub fn solver_unreached_budget() -> Solver {
    solver_with_budget(UNREACHED_BUDGET)
}

/// A clock that gives `readings` in turn, then its last one for ever: a solver reads it at the
/// start of an image, at the end of its extraction, at the start and at the end of its search
/// (`cyclops_solve::solver::Clock`). What it says of the time is the test's, whatever the
/// machine's speed.
pub fn scripted_clock(readings: &[Duration]) -> Clock {
    let readings = readings.to_vec();
    let mut next = 0;
    Box::new(move || {
        let reading = readings[next.min(readings.len() - 1)];
        next += 1;
        reading
    })
}

/// The witnesses of `witness.rs` and `threads.rs`: pointing, the field the image is rendered
/// with, the field it is declared with. Orion near the equator; the Pole, where right ascension turns fast; the Southern Cross,
/// upside down; Pegasus across RA 0h; and an image declared 3 % off its true field, as a lens
/// whose focal length differs from its marking would give.
pub const WITNESSES: [(Pointing, f64, f64); 5] = [
    (
        Pointing {
            ra_deg: 83.8,
            dec_deg: -1.2,
            roll_deg: 0.0,
        },
        22.0,
        22.0,
    ),
    (
        Pointing {
            ra_deg: 40.0,
            dec_deg: 86.5,
            roll_deg: 75.0,
        },
        20.5,
        20.5,
    ),
    (
        Pointing {
            ra_deg: 187.5,
            dec_deg: -60.0,
            roll_deg: 180.0,
        },
        23.5,
        23.5,
    ),
    (
        Pointing {
            ra_deg: 359.6,
            dec_deg: 20.0,
            roll_deg: 300.0,
        },
        21.0,
        21.0,
    ),
    (
        Pointing {
            ra_deg: 250.0,
            dec_deg: 35.0,
            roll_deg: 30.0,
        },
        22.0,
        22.66,
    ),
];

pub fn image(pixels: Vec<f32>) -> Image {
    Image::from_luminance(WIDTH, HEIGHT, pixels).expect("a test image")
}

pub fn flat(level: f32) -> Vec<f32> {
    flat_of(WIDTH, HEIGHT, level)
}

/// A flat sky of level 200 with Gaussian noise.
pub fn noise(sigma: f32, seed: u64) -> Vec<f32> {
    noise_of(WIDTH, HEIGHT, sigma, seed)
}

/// [`clouds_of`] at the size of the tests.
pub fn clouds(seed: u64) -> Vec<f32> {
    clouds_of(WIDTH, HEIGHT, seed)
}

/// [`random_stars_of`] at the size of the tests.
pub fn random_stars(count: usize, seed: u64, background: Vec<f32>) -> Vec<f32> {
    random_stars_of(WIDTH, HEIGHT, count, seed, background)
}

/// [`hot_pixels_of`] at the size of the tests.
pub fn hot_pixels(count: usize, seed: u64) -> Vec<f32> {
    hot_pixels_of(WIDTH, HEIGHT, count, seed)
}

/// The pieces of the negative corpus at any image size (`width × height`): the functions above
/// are these at [`WIDTH`] × [`HEIGHT`], the same draws, the same pixels.
pub fn flat_of(width: u32, height: u32, level: f32) -> Vec<f32> {
    vec![level; (width * height) as usize]
}

/// A flat sky of level 200 with Gaussian noise.
pub fn noise_of(width: u32, height: u32, sigma: f32, seed: u64) -> Vec<f32> {
    let mut pixels = flat_of(width, height, 200.0);
    synthetic::add_noise(&mut pixels, sigma, seed);
    pixels
}

/// A cloudy sky: a sum of Gaussian lumps at every scale, from banks of tens of pixels down to
/// knots of 2 to 6 pixels, which are the size of a star; a lit cloud is brighter than the sky
/// it hides. Then the noise of the sky.
pub fn clouds_of(width: u32, height: u32, seed: u64) -> Vec<f32> {
    let mut random = Random::new(seed);
    let mut pixels = flat_of(width, height, 200.0);
    let lumps = [
        (12, 60.0..250.0, 200.0..3000.0),
        (40, 15.0..60.0, 50.0..800.0),
        (150, 2.0..6.0, 20.0..300.0),
    ];
    for (count, sigma, amplitude) in lumps {
        for _ in 0..count {
            let column = random.uniform() * f64::from(width);
            let line = random.uniform() * f64::from(height);
            let sigma = sigma.start + random.uniform() * (sigma.end - sigma.start);
            let amplitude = amplitude.start + random.uniform() * (amplitude.end - amplitude.start);
            // add_star takes a total flux: a lump of peak `amplitude` has 2πσ² × amplitude.
            let flux = amplitude * 2.0 * std::f64::consts::PI * sigma * sigma;
            synthetic::add_star(&mut pixels, width, column, line, flux as f32, sigma as f32);
        }
    }
    synthetic::add_noise(&mut pixels, 5.0, seed ^ 0x5EED);
    pixels
}

/// `count` stars at random places, of random magnitudes between 1 and 6.6 (the test
/// database's limit), drawn like the stars of the synthetic witnesses, over `background`.
///
/// Their brightness against the noise is that of a database's stars rendered at its limit
/// (`Rendering::for_limit_magnitude`): a star at the limit peaks about 17σ over the background,
/// the brightest 5.6 magnitudes above it. So the same draws serve any database.
pub fn random_stars_of(
    width: u32,
    height: u32,
    count: usize,
    seed: u64,
    mut background: Vec<f32>,
) -> Vec<f32> {
    let mut random = Random::new(seed);
    let rendering = synthetic::Rendering::default();
    for _ in 0..count {
        let column = random.uniform() * f64::from(width - 1);
        let line = random.uniform() * f64::from(height - 1);
        let magnitude = 1.0 + 5.6 * random.uniform() as f32;
        let flux = rendering.flux_mag0 * 10f32.powf(-0.4 * magnitude);
        synthetic::add_star(
            &mut background,
            width,
            column,
            line,
            flux,
            rendering.psf_sigma_px,
        );
    }
    background
}

/// Single hot pixels, as a warm sensor shows them, over a noisy sky.
pub fn hot_pixels_of(width: u32, height: u32, count: usize, seed: u64) -> Vec<f32> {
    let mut random = Random::new(seed);
    let mut pixels = noise_of(width, height, 5.0, seed);
    for _ in 0..count {
        let index = (random.uniform() * f64::from(width * height)) as usize;
        pixels[index] += 500.0 + 3000.0 * random.uniform() as f32;
    }
    pixels
}

/// Angular distance between two directions, degrees.
pub fn separation_deg(ra1: f64, dec1: f64, ra2: f64, dec2: f64) -> f64 {
    let (ra1, dec1, ra2, dec2) = (
        ra1.to_radians(),
        dec1.to_radians(),
        ra2.to_radians(),
        dec2.to_radians(),
    );
    // Haversine: exact at small angles.
    let a = ((dec2 - dec1) / 2.0).sin().powi(2)
        + dec1.cos() * dec2.cos() * ((ra2 - ra1) / 2.0).sin().powi(2);
    (2.0 * a.sqrt().asin()).to_degrees()
}

/// Difference of two angles, degrees in [0, 180].
pub fn angle_difference_deg(a: f64, b: f64) -> f64 {
    let d = (a - b).rem_euclid(360.0);
    d.min(360.0 - d)
}
