// SOURCE: cyclops — 4_Firmware/solve/tests/guide.rs
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! The guide scope's field (#260): a 2.3° field, its own database, measured on the host.
//!
//! **The geometry.** The IMX224 of the ZWO ASI224MC — 1304 × 976 pixels of 3.75 µm (ZWO's product
//! page, read 2026-10-19) — behind a 30/120 guide scope, 120 mm of focal length:
//! - the scale at the centre, 206 264.8″ × 3.75 µm / 120 mm = **6.4458″ a pixel**;
//! - the horizontal field, 2 × atan(1304 × 3.75 µm / 2 / 120 mm) = **2.3345°**; the vertical one,
//!   2 × atan(976 × 3.75 µm / 2 / 120 mm) = 1.7474°.
//!
//! The frames are synthetic, rendered by `cyclops_solve::synthetic` and written as 10-bit
//! monochrome frames (`R10_CSI2P`, the IMX296's format: the colour of the real sensor is the
//! preprocessing's business), each cut to its `N` brightest stars, at pointings drawn near the
//! galactic poles and near the galactic plane. They go through `Solver::process_frame`, the path
//! of `cyclops-solve solve`.
//!
//! **What is asserted**, every parameter of resolution at its default:
//! - the centre of every accepted solution is within half a pixel of the truth ([`tolerances`]);
//! - the negative corpus of `negative.rs`, made again at this geometry and declared at the
//!   database's band (2.07°, 2.30°, 2.53°), has no solution accepted.
//!
//! The roll and the field of every accepted solution are measured against the same half pixel,
//! and the solutions beyond it are counted and printed, not refused: tetra3 0.14 does not refine
//! the scale of a lost-in-space solution (`finalize_solve_result`: « The pixel scale was locked
//! during refinement »; it is the pattern match's), and the field was measured beyond half a
//! pixel at the edges (README.md, "The guide scope's field"). The success rate and the times are
//! measured and printed, not asserted: the measurement is the point. The database is about 98 MB and is never committed, so these tests are **ignored**:
//! they run by hand on a host that generated it, as `4_Firmware/solve/README.md`, "The guide
//! scope's field", says (`CYCLOPS_GUIDE_DB=<FILE.t3db> cargo test --locked --release -p
//! cyclops-solve --test guide -- --ignored --nocapture --test-threads 1`). Only the frame of the
//! galactic coordinates runs in the suite.

mod common;

use std::path::PathBuf;
use std::time::{Duration, Instant};

use common::{angle_difference_deg, separation_deg};
use cyclops_solve::image::Image;
use cyclops_solve::outcome::{Failure, Outcome};
use cyclops_solve::solver::{Params, Solver};
use cyclops_solve::synthetic::{self, Pointing, Random, Rendering};

/// The IMX224's active pixels (ZWO ASI224MC, "Pixel Array: 1304 x 976").
const WIDTH: u32 = 1304;
const HEIGHT: u32 = 976;
/// Its pixel pitch, mm ("Pixel Size: 3.75 microns square").
const PIXEL_MM: f64 = 3.75e-3;
/// The guide scope's focal length, mm (a 30/120).
const FOCAL_MM: f64 = 120.0;
/// Arcseconds in a radian.
const ARCSEC_PER_RAD: f64 = 206_264.806_247;

/// The horizontal field of the frames, degrees: 2.3345°.
fn field_deg() -> f64 {
    (2.0 * (f64::from(WIDTH) * PIXEL_MM / 2.0 / FOCAL_MM).atan()).to_degrees()
}

/// The scale at the centre of the frame, arcseconds a pixel: 6.4458″.
fn scale_arcsec() -> f64 {
    ARCSEC_PER_RAD * PIXEL_MM / FOCAL_MM
}

/// How far an accepted solution should be from the truth, written before it was measured:
/// **half a pixel** wherever the error shows most, the witnesses' rule (`witness.rs`: 0.01° is under half a pixel at 78″) carried to
/// 6.4458″ a pixel — the witnesses' 0.01° would be 5.6 pixels here.
/// - the centre: half a pixel at the centre, 0.5 × 6.4458″ = 3.22″ (0.000895°);
/// - the roll: half a pixel at the left and right edges, 652 pixels from the centre:
///   atan(0.5 / 652) = 0.0439°;
/// - the field: half a pixel at each edge, one pixel over the width: 2.3345° / 1304 = 0.00179°.
///
/// Only the centre is asserted (module documentation). Returns (centre, roll, field), degrees.
fn tolerances() -> (f64, f64, f64) {
    let position = 0.5 * scale_arcsec() / 3600.0;
    let roll = (0.5 / (f64::from(WIDTH) / 2.0)).atan().to_degrees();
    let field = field_deg() / f64::from(WIDTH);
    (position, roll, field)
}

/// The fields the negative corpus is declared with: the guide database's band, 2.07° to 2.53°
/// (the field ± 10 %, `4_Firmware/corpus/README.md`), its two ends and its middle.
const NEGATIVE_FIELDS_DEG: [f64; 3] = [2.07, 2.30, 2.53];

/// The star counts the frames are cut to.
const STAR_COUNTS: [usize; 5] = [10, 15, 20, 30, 40];

/// Frames per region and star count.
const FRAMES: usize = 100;

/// Pointings drawn at most per region and star count, to find [`FRAMES`] fields that hold the
/// count: the galactic poles rarely hold 40 stars of the catalogue in 2.3° × 1.7°.
const MAX_DRAWS: usize = 20_000;

/// The ICRS directions of the galactic axes, as the columns of this matrix: the galactic
/// centre, the direction l = 90°, b = 0°, and the North galactic pole; an ICRS vector is
/// `GALACTIC_TO_ICRS × galactic vector`. The matrix of the Hipparcos catalogue (ESA 1997, *The
/// Hipparcos and Tycho Catalogues*, vol. 1, § 1.5.3), its ten digits as printed; the test below
/// checks it against the galactic centre and pole the same section defines.
const GALACTIC_TO_ICRS: [[f64; 3]; 3] = [
    [-0.054_875_560_4, 0.494_109_427_9, -0.867_666_149_0],
    [-0.873_437_090_2, -0.444_829_630_0, -0.198_076_373_4],
    [-0.483_835_015_5, 0.746_982_244_5, 0.455_983_776_2],
];

/// Right ascension and declination (degrees, ICRS) of galactic longitude and latitude (degrees).
fn galactic_to_icrs(l_deg: f64, b_deg: f64) -> (f64, f64) {
    let (l, b) = (l_deg.to_radians(), b_deg.to_radians());
    let galactic = [b.cos() * l.cos(), b.cos() * l.sin(), b.sin()];
    let icrs: [f64; 3] = std::array::from_fn(|row| {
        (0..3)
            .map(|column| GALACTIC_TO_ICRS[row][column] * galactic[column])
            .sum()
    });
    let ra = icrs[1].atan2(icrs[0]).to_degrees().rem_euclid(360.0);
    let dec = icrs[2].clamp(-1.0, 1.0).asin().to_degrees();
    (ra, dec)
}

#[test]
fn the_galactic_frame_is_the_icrs_one_turned() {
    // The galactic centre and the North galactic pole in ICRS (Hipparcos vol. 1, § 1.5.3:
    // α = 266.404 99°, δ = −28.936 17° and α = 192.859 48°, δ = +27.128 25°), to 0.1″.
    let cases = [
        ((0.0, 0.0), (266.404_99, -28.936_17)),
        ((0.0, 90.0), (192.859_48, 27.128_25)),
    ];
    for ((l, b), (ra, dec)) in cases {
        let (got_ra, got_dec) = galactic_to_icrs(l, b);
        let off = separation_deg(got_ra, got_dec, ra, dec);
        assert!(
            off * 3600.0 < 0.1,
            "l={l} b={b}: {got_ra} {got_dec}, {off}° off"
        );
    }
    // The South galactic pole is the North one's antipode.
    let (ra, dec) = galactic_to_icrs(123.0, -90.0);
    assert!(separation_deg(ra, dec, 12.859_48, -27.128_25) * 3600.0 < 0.1);
}

#[test]
fn the_geometry_is_the_guide_scopes() {
    // The numbers the README and the tolerances are written with.
    assert!((field_deg() - 2.3345).abs() < 5e-5, "{}", field_deg());
    assert!((scale_arcsec() - 6.4458).abs() < 5e-5, "{}", scale_arcsec());
    let vertical = (2.0 * (f64::from(HEIGHT) * PIXEL_MM / 2.0 / FOCAL_MM).atan()).to_degrees();
    assert!((vertical - 1.7474).abs() < 5e-5, "{vertical}");
    let (position, roll, field) = tolerances();
    assert!((position * 3600.0 - 3.2229).abs() < 5e-4, "{position}");
    assert!((roll - 0.04394).abs() < 5e-5, "{roll}");
    assert!((field - 0.001_790).abs() < 5e-7, "{field}");
}

/// Where the frames point.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Region {
    /// Galactic latitude 80° and more, North or South: the fewest stars.
    Poles,
    /// Galactic latitude within ±5°: the most stars.
    Plane,
}

impl Region {
    fn name(self) -> &'static str {
        match self {
            Region::Poles => "poles |b|≥80°",
            Region::Plane => "plane |b|≤5°",
        }
    }

    /// A pointing drawn uniformly over the region's area, its roll uniform.
    fn draw(self, random: &mut Random) -> Pointing {
        let l = 360.0 * random.uniform();
        let sin_b = match self {
            Region::Poles => {
                let low = 80f64.to_radians().sin();
                let sin_b = low + (1.0 - low) * random.uniform();
                if random.uniform() < 0.5 {
                    sin_b
                } else {
                    -sin_b
                }
            }
            Region::Plane => {
                let high = 5f64.to_radians().sin();
                -high + 2.0 * high * random.uniform()
            }
        };
        let (ra_deg, dec_deg) = galactic_to_icrs(l, sin_b.asin().to_degrees());
        Pointing {
            ra_deg,
            dec_deg,
            roll_deg: 360.0 * random.uniform(),
        }
    }
}

fn guide_database() -> PathBuf {
    match std::env::var_os("CYCLOPS_GUIDE_DB") {
        Some(path) => PathBuf::from(path),
        None => panic!(
            "CYCLOPS_GUIDE_DB is not set: it names the guide scope's database (band 2.07° to \
             2.53°), generated as 4_Firmware/solve/README.md, \"The guide scope's field\", says"
        ),
    }
}

fn load(params: Params) -> Solver {
    let path = guide_database();
    let start = Instant::now();
    let solver = Solver::load(&path, params).unwrap_or_else(|e| panic!("guide database: {e}"));
    let props = &solver.database().props;
    println!(
        "database={} load_ms={:.1} stars={} patterns={} limit_magnitude={} oversampling={}",
        path.display(),
        start.elapsed().as_secs_f64() * 1000.0,
        solver.database().star_catalog.len(),
        props.num_patterns,
        props.star_max_magnitude,
        props.lattice_field_oversampling,
    );
    solver
}

/// What one frame gave.
struct Result1 {
    extracted: usize,
    total: Duration,
    solve: Duration,
    /// `Ok(errors)` for an accepted solution: centre (″), roll (°), field (°); `Err(kind)` for
    /// a failure.
    result: Result<(f64, f64, f64), &'static str>,
}

fn millis(duration: Duration) -> f64 {
    duration.as_secs_f64() * 1000.0
}

/// Median and largest of `values`, or `None` if there are none.
fn median_max(mut values: Vec<f64>) -> Option<(f64, f64)> {
    if values.is_empty() {
        return None;
    }
    values.sort_by(f64::total_cmp);
    let n = values.len();
    let median = if n % 2 == 1 {
        values[n / 2]
    } else {
        (values[n / 2 - 1] + values[n / 2]) / 2.0
    };
    Some((median, values[n - 1]))
}

fn cell(values: Vec<f64>) -> String {
    median_max(values).map_or_else(|| "—".to_string(), |(m, x)| format!("{m:.2} / {x:.2}"))
}

fn judge(outcome: &Outcome, pointing: &Pointing, field: f64) -> Result1 {
    let solve = outcome.solve.unwrap_or_default();
    let result = match &outcome.result {
        Ok(solution) => Ok((
            separation_deg(
                solution.ra_deg,
                solution.dec_deg,
                pointing.ra_deg,
                pointing.dec_deg,
            ) * 3600.0,
            angle_difference_deg(solution.roll_deg, pointing.roll_deg),
            (solution.field_deg - field).abs(),
        )),
        Err(failure) => Err(failure.kind()),
    };
    Result1 {
        extracted: outcome.stars_extracted,
        total: outcome.extraction + solve,
        solve,
        result,
    }
}

/// The measurement: for each region and each star count, [`FRAMES`] frames whose field holds at
/// least that many stars, cut to it, solved at their true field.
#[test]
#[ignore = "needs the guide database, about 98 MB, never committed: CYCLOPS_GUIDE_DB"]
fn guide_frames_are_solved_within_half_a_pixel() {
    let mut solver = load(Params::default());
    let field = field_deg();
    let (position_tolerance, roll_tolerance, field_tolerance) = tolerances();
    let base = Rendering::for_limit_magnitude(solver.database().props.star_max_magnitude);
    println!(
        "geometry {WIDTH}x{HEIGHT} field_deg={field:.4} scale_arcsec={:.4}; tolerances: centre \
         {:.2}″, roll {roll_tolerance:.4}°, field {field_tolerance:.5}°",
        scale_arcsec(),
        position_tolerance * 3600.0
    );

    let mut centre_beyond = Vec::new();
    let mut rows = Vec::new();
    let mut frame_index: u64 = 0;
    for count in STAR_COUNTS {
        let mut by_count = Vec::new();
        for region in [Region::Poles, Region::Plane] {
            // One generator per region and count: each table row is drawn on its own.
            let mut random = Random::new(0x6A1D_E000 + 100 * count as u64 + region as u64);
            let mut results = Vec::new();
            let mut draws = 0;
            while results.len() < FRAMES && draws < MAX_DRAWS {
                draws += 1;
                let pointing = region.draw(&mut random);
                let available = synthetic::rendered_stars(
                    solver.database(),
                    &pointing,
                    field,
                    WIDTH,
                    HEIGHT,
                    None,
                )
                .len();
                if available < count {
                    continue;
                }
                frame_index += 1;
                let rendering = Rendering {
                    max_stars: Some(count),
                    seed: frame_index,
                    ..base
                };
                let pixels = synthetic::star_field(
                    solver.database(),
                    &pointing,
                    field,
                    WIDTH,
                    HEIGHT,
                    &rendering,
                );
                let (header, data) = synthetic::raw_mono_frame(&pixels, WIDTH, HEIGHT, frame_index);
                let outcome = solver.process_frame(&header, &data, field);
                let result = judge(&outcome, &pointing, field);
                match (&result.result, &outcome.result) {
                    (Ok((off, roll, field_off)), Ok(solution)) => {
                        let centre_out = *off > position_tolerance * 3600.0;
                        if centre_out || *roll > roll_tolerance || *field_off > field_tolerance {
                            println!(
                                "beyond half a pixel{} {} N={count} {pointing:?}: centre \
                                 {off:.2}″, roll {roll:.4}°, field {field_off:.5}°, {solution:?}",
                                if centre_out { " (CENTRE)" } else { "" },
                                region.name()
                            );
                        }
                        if centre_out {
                            centre_beyond.push((region.name(), count, pointing));
                        }
                    }
                    (Err(kind), Err(failure)) => {
                        let detail = match failure {
                            Failure::Rejected { solution, .. } => format!(
                                " (rejected: {failure}; its centre {:.2}″ from the truth)",
                                separation_deg(
                                    solution.ra_deg,
                                    solution.dec_deg,
                                    pointing.ra_deg,
                                    pointing.dec_deg
                                ) * 3600.0
                            ),
                            _ => String::new(),
                        };
                        println!(
                            "failed {} N={count} ra={:.4} dec={:.4} roll={:.2}: {kind}, {} \
                             extracted, {:.2} ms{detail}",
                            region.name(),
                            pointing.ra_deg,
                            pointing.dec_deg,
                            pointing.roll_deg,
                            result.extracted,
                            millis(result.total),
                        );
                    }
                    _ => unreachable!(),
                }
                results.push(result);
            }
            rows.push(row(region.name(), count, draws, &results, tolerances()));
            by_count.extend(results);
        }
        rows.push(row("both", count, 0, &by_count, tolerances()));
    }

    println!(
        "\n| Region | N | Fields holding N | Solved | Extracted, median (min–max) | Success: \
         total ms, median / worst | Success: solve ms | Failure: total ms | Failure: solve ms | \
         Failures | Largest error of a success: centre ″, roll °, field ° | Successes beyond half \
         a pixel: centre, roll, field |"
    );
    println!("|---|---|---|---|---|---|---|---|---|---|---|---|");
    for row in rows {
        println!("{row}");
    }
    assert!(
        centre_beyond.is_empty(),
        "{} accepted solutions whose centre is beyond half a pixel: {centre_beyond:?}",
        centre_beyond.len()
    );
}

fn row(
    region: &str,
    count: usize,
    draws: usize,
    results: &[Result1],
    (position, roll, field): (f64, f64, f64),
) -> String {
    let solved: Vec<&Result1> = results.iter().filter(|r| r.result.is_ok()).collect();
    let failed: Vec<&Result1> = results.iter().filter(|r| r.result.is_err()).collect();
    let mut extracted: Vec<usize> = results.iter().map(|r| r.extracted).collect();
    extracted.sort_unstable();
    let extracted = if extracted.is_empty() {
        "—".to_string()
    } else {
        format!(
            "{} ({}–{})",
            extracted[extracted.len() / 2],
            extracted[0],
            extracted[extracted.len() - 1]
        )
    };
    let mut kinds: Vec<(&str, usize)> = Vec::new();
    for result in &failed {
        let kind = result.result.unwrap_err();
        match kinds.iter_mut().find(|(k, _)| *k == kind) {
            Some((_, n)) => *n += 1,
            None => kinds.push((kind, 1)),
        }
    }
    let kinds = if kinds.is_empty() {
        "—".to_string()
    } else {
        kinds
            .iter()
            .map(|(k, n)| format!("{n} {k}"))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let worst = |f: fn(&(f64, f64, f64)) -> f64| {
        solved
            .iter()
            .map(|r| f(r.result.as_ref().unwrap()))
            .fold(0.0, f64::max)
    };
    let beyond = |f: fn(&(f64, f64, f64)) -> f64, tolerance: f64| {
        solved
            .iter()
            .filter(|r| f(r.result.as_ref().unwrap()) > tolerance)
            .count()
    };
    let fields = if draws == 0 {
        "—".to_string()
    } else {
        format!("{} of {draws}", results.len())
    };
    format!(
        "| {region} | {count} | {fields} | {}/{} | {extracted} | {} | {} | {} | {} | {kinds} | \
         {:.2}, {:.4}, {:.5} | {}, {}, {} |",
        solved.len(),
        results.len(),
        cell(solved.iter().map(|r| millis(r.total)).collect()),
        cell(solved.iter().map(|r| millis(r.solve)).collect()),
        cell(failed.iter().map(|r| millis(r.total)).collect()),
        cell(failed.iter().map(|r| millis(r.solve)).collect()),
        worst(|e| e.0),
        worst(|e| e.1),
        worst(|e| e.2),
        beyond(|e| e.0, position * 3600.0),
        beyond(|e| e.1, roll),
        beyond(|e| e.2, field),
    )
}

/// The negative corpus of `negative.rs`, at the guide scope's geometry, declared at the guide
/// database's band, under the same assertion: no solution is accepted, and no search is cut
/// short (the time bound raised to a minute).
#[test]
#[ignore = "needs the guide database, about 98 MB, never committed: CYCLOPS_GUIDE_DB"]
fn no_solution_is_accepted_on_the_negative_corpus_at_the_guide_scopes_field() {
    use common::{clouds_of, flat_of, hot_pixels_of, noise_of, random_stars_of};
    let (w, h) = (WIDTH, HEIGHT);
    let mut solver = load(Params {
        time_budget: Duration::from_secs(60),
        ..Params::default()
    });
    let mut images: Vec<(String, Vec<f32>)> = vec![
        ("black".into(), flat_of(w, h, 0.0)),
        ("flat".into(), flat_of(w, h, 200.0)),
        ("saturated".into(), flat_of(w, h, 16380.0)),
    ];
    for seed in 1..=3 {
        images.push((format!("noise σ5 seed {seed}"), noise_of(w, h, 5.0, seed)));
    }
    images.push(("noise σ50".into(), noise_of(w, h, 50.0, 4)));
    for seed in 1..=4 {
        images.push((format!("clouds seed {seed}"), clouds_of(w, h, seed)));
    }
    for (count, seed) in [(50, 1), (500, 2)] {
        images.push((
            format!("{count} hot pixels"),
            hot_pixels_of(w, h, count, seed),
        ));
    }
    for count in [1, 2, 3, 4, 5, 6, 7, 8, 10, 12] {
        for seed in 1..=2 {
            let pixels = random_stars_of(w, h, count, seed, noise_of(w, h, 5.0, seed));
            images.push((format!("{count} random stars, seed {seed}"), pixels));
        }
    }
    for count in [20, 40, 80, 150, 300] {
        for seed in 1..=2 {
            let pixels = random_stars_of(w, h, count, 100 + seed, noise_of(w, h, 5.0, seed));
            images.push((format!("{count} random stars, seed {seed}"), pixels));
        }
    }
    for (count, seed) in [(8, 1), (30, 2), (100, 3)] {
        let pixels = random_stars_of(w, h, count, 200 + seed, clouds_of(w, h, seed));
        images.push((
            format!("{count} random stars in clouds, seed {seed}"),
            pixels,
        ));
    }

    let mut accepted = Vec::new();
    let mut kinds: Vec<(&str, usize)> = Vec::new();
    let mut times = Vec::new();
    for (name, pixels) in images {
        let image = Image::from_luminance(w, h, pixels).expect("a guide image");
        for field in NEGATIVE_FIELDS_DEG {
            let outcome = solver.process(&image, field);
            let total = outcome.extraction + outcome.solve.unwrap_or_default();
            times.push(millis(total));
            match &outcome.result {
                Ok(solution) => {
                    println!("ACCEPTED {name}, declared {field}°: {solution:?}");
                    accepted.push(format!("{name} at {field}°"));
                }
                Err(failure) => {
                    println!(
                        "{name}, declared {field}°: {} stars, {failure}, {:.2} ms",
                        outcome.stars_extracted,
                        millis(total)
                    );
                    assert!(
                        !matches!(failure, Failure::Timeout { .. }),
                        "{name}, declared {field}°: the search was cut short"
                    );
                    let kind = failure.kind();
                    match kinds.iter_mut().find(|(k, _)| *k == kind) {
                        Some((_, n)) => *n += 1,
                        None => kinds.push((kind, 1)),
                    }
                }
            }
        }
    }
    println!(
        "negative corpus: {} searches, {} accepted, failures {kinds:?}, total ms median / worst {}",
        times.len(),
        accepted.len(),
        cell(times.clone())
    );
    assert!(accepted.is_empty(), "solutions accepted: {accepted:?}");
}
