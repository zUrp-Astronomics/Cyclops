// SOURCE: cyclops — 4_Firmware/solve/src/main.rs
// AUTHOR: engineer
// DATE: 2026-10-11 (revised 2026-10-19, #228: `--threads`; #260: `synth --stars`;
// #268: frames only, no JPEG)
// STATUS: active

//! `cyclops-solve`: solves `.cyraw` frames one after the other and prints, for each, its timings
//! and its solution or the reason it has none; or writes a synthetic frame. It runs on the Pi as
//! on a PC; the procedure is in `4_Firmware/solve/README.md`.

use std::fmt::Write as _;
use std::path::Path;
use std::process::ExitCode;
use std::time::{Duration, Instant, SystemTime};

use cyclops_capture::frame_file;
use cyclops_capture::frame_file::FrameHeader;
use cyclops_capture::settings::Sensor;
use cyclops_solve::args::{self, Command, USAGE};
use cyclops_solve::image::Image;
use cyclops_solve::outcome::{Failure, Outcome};
use cyclops_solve::solver::{NO_TIME_BOUND, Params, Solver};
use cyclops_solve::star_list::{self, Kind};
use cyclops_solve::synthetic::{self, Pointing, Rendering};

fn main() -> ExitCode {
    let argv: Result<Vec<String>, _> = std::env::args_os()
        .skip(1)
        .map(|arg| arg.into_string())
        .collect();
    let parsed = match argv {
        Ok(argv) => args::parse(&argv).map_err(|error| error.to_string()),
        Err(arg) => Err(format!("argument {arg:?} is not UTF-8")),
    };
    let command = match parsed {
        Ok(command) => command,
        Err(error) => {
            eprintln!("cyclops-solve: {error}\n\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    let result = match command {
        Command::Help => {
            print!("{USAGE}");
            Ok(())
        }
        Command::Solve {
            database,
            field_deg,
            threads,
            time_budget,
            list,
            frames,
        } => solve(
            &database,
            field_deg,
            threads,
            time_budget,
            list.as_deref(),
            &frames,
        ),
        Command::Synth {
            database,
            field_deg,
            ra_deg,
            dec_deg,
            roll_deg,
            sensor,
            mode,
            out_dir,
            stars,
            list,
        } => synth(
            &database,
            field_deg,
            Pointing {
                ra_deg,
                dec_deg,
                roll_deg,
            },
            sensor,
            (mode.width, mode.height),
            stars,
            (&out_dir, list.as_deref()),
        ),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("cyclops-solve: {error}");
            ExitCode::FAILURE
        }
    }
}

fn millis(duration: Duration) -> String {
    format!("{:.3}", duration.as_secs_f64() * 1000.0)
}

fn load(database: &Path, params: Params) -> Result<Solver, String> {
    let start = Instant::now();
    let solver = Solver::load(database, params).map_err(|e| e.to_string())?;
    let (min, max) = solver.band_deg();
    println!(
        "database={} load_ms={} stars={} patterns={} band_deg={min:.3}..{max:.3}",
        database.display(),
        millis(start.elapsed()),
        solver.database().star_catalog.len(),
        solver.database().props.num_patterns,
    );
    Ok(solver)
}

fn solve(
    database: &Path,
    field_deg: f64,
    threads: usize,
    time_budget: Duration,
    list: Option<&Path>,
    frames: &[std::path::PathBuf],
) -> Result<(), String> {
    let params = Params {
        threads,
        time_budget,
        ..Params::default()
    };
    let mut solver = load(database, params)?;
    let params = solver.params();
    println!(
        "params match_threshold={:e} min_matched_stars={} field_tolerance={} time_budget_ms={} fov_deg={field_deg} threads={}",
        params.validity.match_threshold,
        params.validity.min_matched_stars,
        params.validity.field_tolerance,
        if params.time_budget == NO_TIME_BOUND {
            "none".to_string()
        } else {
            params.time_budget.as_millis().to_string()
        },
        params.threads,
    );
    for frame in frames {
        let read = frame_file::read_file(frame).map_err(|error| error.to_string());
        let outcome = read
            .as_ref()
            .map(|(header, data)| solver.process_frame(header, data, field_deg))
            .map_err(String::clone);
        let line = match &outcome {
            Ok(outcome) => report(frame, outcome),
            Err(error) => format!(
                "frame={} result=unreadable reason=\"{error}\"",
                frame.display()
            ),
        };
        println!("{line}");
        if let Some(list) = list {
            let (header, data) = read?;
            let outcome = outcome?;
            write_extraction(
                &mut solver,
                database,
                field_deg,
                &header,
                &data,
                &outcome,
                list,
            )?;
        }
    }
    Ok(())
}

/// The fields every list of `solver`'s database starts with: the database, by file name and
/// SHA-256, and the catalogue it was generated from.
fn database_fields(solver: &Solver, database: &Path) -> Vec<(&'static str, String)> {
    let record = solver.record();
    let name = database.file_name().map_or_else(
        || database.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    );
    vec![
        ("database", name),
        ("database_sha256", record.database_sha256.clone()),
        ("catalog_package", record.catalog_package.clone()),
        ("catalog_version", record.catalog_version.clone()),
    ]
}

/// What a frame is read as: its 2×2 superpixels, or its pixels.
fn reading(superpixels: bool) -> String {
    if superpixels {
        "superpixels-2x2"
    } else {
        "pixels"
    }
    .to_string()
}

/// Writes the extraction of the frame just solved to `list`: the stars tetra3's extraction finds
/// in it, extracted again (the extraction does not depend on the thread count, and gives the same
/// stars on the same image); as many as the `stars=` of its line, or nothing is written.
fn write_extraction(
    solver: &mut Solver,
    database: &Path,
    field_deg: f64,
    header: &FrameHeader,
    data: &[u8],
    outcome: &Outcome,
    list: &Path,
) -> Result<(), String> {
    if let Err(failure @ (Failure::FieldOutsideDatabase { .. } | Failure::Image(_))) =
        &outcome.result
    {
        return Err(format!("no extraction to list: {failure}"));
    }
    let image = Image::from_frame(header, data).map_err(|e| e.to_string())?;
    let centroids = solver.extract(&image)?;
    if centroids.len() != outcome.stars_extracted {
        return Err(format!(
            "the extraction found {} stars, the solve {}: no list written",
            centroids.len(),
            outcome.stars_extracted
        ));
    }
    let superpixels = star_list::is_bayer(&header.pixel_format);
    let stars = star_list::extraction(&centroids, (header.width, header.height), superpixels);
    let mut fields = vec![
        ("camera_model", header.camera_model.clone()),
        ("pixel_format", header.pixel_format.clone()),
        ("width", header.width.to_string()),
        ("height", header.height.to_string()),
        ("extracted_on", reading(superpixels)),
        ("extractor", format!("tetra3-{}", solver.record().tetra3)),
        ("extractor_config", "default".to_string()),
        ("fov_deg", field_deg.to_string()),
    ];
    fields.extend(database_fields(solver, database));
    let text = star_list::render(Kind::Extraction, &fields, &stars);
    std::fs::write(list, text).map_err(|error| format!("{}: {error}", list.display()))
}

/// One line per frame, `key=value` fields separated by spaces.
fn report(frame: &Path, outcome: &Outcome) -> String {
    let mut line = format!("frame={}", frame.display());
    let timestamp = outcome
        .sensor_timestamp_ns
        .map_or_else(|| "none".to_string(), |t| t.to_string());
    let solve = outcome.solve.map_or_else(|| "none".to_string(), millis);
    let total = outcome.extraction + outcome.solve.unwrap_or_default();
    let _ = write!(
        line,
        " sensor_timestamp_ns={timestamp} stars={} extraction_ms={} solve_ms={solve} total_ms={}",
        outcome.stars_extracted,
        millis(outcome.extraction),
        millis(total),
    );
    match &outcome.result {
        Ok(solution) => {
            let _ = write!(
                line,
                " result=solved ra_deg={:.5} dec_deg={:.5} roll_deg={:.3} fov_deg={:.4} matched={} mirrored={} prob={:.3e} rmse_arcsec={:.1} pointing_sigma_arcsec={:.1}",
                solution.ra_deg,
                solution.dec_deg,
                solution.roll_deg,
                solution.field_deg,
                solution.matched_stars,
                solution.mirrored,
                solution.quality.false_match_probability,
                solution.quality.rmse_arcsec,
                solution.quality.pointing_sigma_arcsec,
            );
        }
        Err(failure) => {
            let _ = write!(line, " result={} reason=\"{failure}\"", failure.kind());
            if let Failure::Rejected { solution, .. } = failure {
                let _ = write!(
                    line,
                    " ra_deg={:.5} dec_deg={:.5} fov_deg={:.4} matched={} prob={:.3e}",
                    solution.ra_deg,
                    solution.dec_deg,
                    solution.field_deg,
                    solution.matched_stars,
                    solution.quality.false_match_probability,
                );
            }
        }
    }
    line
}

fn synth(
    database: &Path,
    field_deg: f64,
    pointing: Pointing,
    sensor: Sensor,
    (frame_width, frame_height): (u32, u32),
    stars: Option<usize>,
    (out_dir, list): (&Path, Option<&Path>),
) -> Result<(), String> {
    let solver = load(database, Params::default())?;
    // The image the frame is made from: the superpixel image of a Bayer mosaic is half its size,
    // a monochrome frame's image is the frame (`image.rs`).
    let (width, height) = match sensor {
        Sensor::Imx296 => (frame_width, frame_height),
        _ => (frame_width / 2, frame_height / 2),
    };
    // Without a cut, the default rendering, unchanged: the frames of the measurement image are
    // made this way. With one, the brightness follows the database's limit (README.md).
    let rendering = match stars {
        None => Rendering::default(),
        Some(count) => Rendering {
            max_stars: Some(count),
            ..Rendering::for_limit_magnitude(solver.database().props.star_max_magnitude)
        },
    };
    let pixels = synthetic::star_field(
        solver.database(),
        &pointing,
        field_deg,
        width,
        height,
        &rendering,
    );
    // A synthetic frame has no sensor clock: its timestamp is the wall clock, which also keeps
    // the names of successive frames apart.
    let timestamp = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_nanos()).unwrap_or(u64::MAX));
    let (header, data) = match sensor {
        Sensor::Imx296 => synthetic::raw_mono_frame(&pixels, width, height, timestamp),
        _ => synthetic::raw_frame(&pixels, width, height, timestamp),
    };
    let path = frame_file::save(out_dir, &header, &data).map_err(|e| e.to_string())?;
    let mut line = format!(
        "frame={} ra_deg={} dec_deg={} roll_deg={} fov_deg={field_deg}",
        path.display(),
        pointing.ra_deg,
        pointing.dec_deg,
        pointing.roll_deg,
    );
    if stars.is_some() {
        // How many were rendered: fewer than asked when the field holds fewer.
        let rendered = synthetic::rendered_stars(
            solver.database(),
            &pointing,
            field_deg,
            width,
            height,
            stars,
        );
        let _ = write!(line, " stars={}", rendered.len());
    }
    println!("{line}");
    if let Some(list) = list {
        let superpixels = sensor != Sensor::Imx296;
        let truth = star_list::truth(
            solver.database(),
            &pointing,
            field_deg,
            (header.width, header.height),
            superpixels,
            &rendering,
        );
        let mut fields = vec![
            ("sensor", sensor.to_string()),
            ("pixel_format", header.pixel_format.clone()),
            ("width", header.width.to_string()),
            ("height", header.height.to_string()),
            ("rendered_on", reading(superpixels)),
            ("ra_deg", pointing.ra_deg.to_string()),
            ("dec_deg", pointing.dec_deg.to_string()),
            ("roll_deg", pointing.roll_deg.to_string()),
            ("fov_deg", field_deg.to_string()),
            ("flux_mag0", rendering.flux_mag0.to_string()),
            ("background", rendering.background.to_string()),
            ("noise_sigma", rendering.noise_sigma.to_string()),
            ("psf_sigma_px", rendering.psf_sigma_px.to_string()),
            ("seed", rendering.seed.to_string()),
            (
                "max_stars",
                rendering
                    .max_stars
                    .map_or_else(|| "none".to_string(), |n| n.to_string()),
            ),
        ];
        fields.extend(database_fields(&solver, database));
        let text = star_list::render(Kind::Truth, &fields, &truth);
        std::fs::write(list, text).map_err(|error| format!("{}: {error}", list.display()))?;
    }
    Ok(())
}
