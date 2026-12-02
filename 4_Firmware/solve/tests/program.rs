// SOURCE: cyclops — 4_Firmware/solve/tests/program.rs
// AUTHOR: engineer
// DATE: 2026-10-11 (revised 2026-10-19, #228: the thread count on the params line; #260: `synth
// --stars`; #268: a JPEG is not read; 2026-10-21, #321: `total_ms`, and the kind and the reason of
// a frame that does not solve)
// STATUS: active

//! The `cyclops-solve` program, as the procedure of README.md runs it on the Pi: `synth` writes
//! a frame, `solve` reads it back and reports one line per frame: its times, and its solution or
//! the kind and the reason of its failure. The frames are solved under `--time-bound none`, so
//! that no verdict here depends on the machine's speed (the product's 5 s is what the bound's own
//! tests, `processing.rs`, prove); the default is read on the params line of a run without it.

use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};

use cyclops_capture::frame_file;
use cyclops_solve::solver::max_threads;
use cyclops_solve::synthetic;
use cyclops_stardb::test_base_path;

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_cyclops-solve"))
        .args(args)
        .output()
        .expect("cyclops-solve runs")
}

fn field<'a>(line: &'a str, key: &str) -> &'a str {
    line.split(' ')
        .find_map(|part| part.strip_prefix(key)?.strip_prefix('='))
        .unwrap_or_else(|| panic!("no {key} in `{line}`"))
}

/// The text of `reason="…"`, which holds spaces.
fn reason(line: &str) -> &str {
    let start = line
        .find(" reason=\"")
        .unwrap_or_else(|| panic!("no reason in `{line}`"))
        + 9;
    let length = line[start..].find('"').expect("the reason's closing quote");
    &line[start..start + length]
}

/// `total_ms` is `extraction_ms` plus `solve_ms` (`extraction_ms` alone when the solver did not
/// run). Each of the three is the time rounded to the microsecond (`{:.3}` of milliseconds): the
/// sum of two rounded values is off the rounded sum by at most three half-microseconds, 0.0015 ms.
fn assert_total_is_the_sum(line: &str) {
    let ms = |key| -> f64 { field(line, key).parse().unwrap() };
    let solve = match field(line, "solve_ms") {
        "none" => 0.0,
        _ => ms("solve_ms"),
    };
    let sum = ms("extraction_ms") + solve;
    assert!((ms("total_ms") - sum).abs() <= 0.0015 + 1e-9, "{line}");
}

#[test]
fn a_synthetic_frame_written_by_synth_is_solved_by_solve() {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("solve-program");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let base = test_base_path();
    let base = base.to_str().unwrap();

    let synth = run(&[
        "synth",
        "--db",
        base,
        "--fov",
        "22.2",
        "--ra",
        "83.8",
        "--dec",
        "-1.2",
        "--roll",
        "10",
        "--out-dir",
        dir.to_str().unwrap(),
    ]);
    assert!(synth.status.success(), "{synth:?}");
    let frames: Vec<PathBuf> = fs::read_dir(&dir)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    assert_eq!(frames.len(), 1, "{frames:?}");
    let frame = frames[0].to_str().unwrap();
    assert!(
        frame.ends_with(".cyraw") && frame.contains("2028x1520-12bit"),
        "{frame}"
    );

    let missing = dir.join("missing.cyraw");
    let solve = run(&[
        "solve",
        "--db",
        base,
        "--fov",
        "22.2",
        "--time-bound",
        "none",
        frame,
        missing.to_str().unwrap(),
    ]);
    assert!(solve.status.success(), "{solve:?}");
    let stdout = String::from_utf8(solve.stdout).unwrap();
    println!("{stdout}");
    let lines: Vec<&str> = stdout.lines().collect();
    assert_eq!(lines.len(), 4, "database, params, two frames");
    assert!(lines[0].starts_with("database=") && lines[0].contains("band_deg=20.000..24.000"));
    assert!(lines[1].starts_with("params match_threshold=1e-5 min_matched_stars=10"));
    assert_eq!(field(lines[1], "threads"), "1", "the default thread count");
    assert_eq!(field(lines[1], "time_budget_ms"), "none", "{}", lines[1]);

    let solved = lines[2];
    assert_eq!(field(solved, "result"), "solved");
    let timestamp: u64 = field(solved, "sensor_timestamp_ns").parse().unwrap();
    assert!(timestamp > 0);
    assert!(field(solved, "extraction_ms").parse::<f64>().unwrap() > 0.0);
    assert!(field(solved, "solve_ms").parse::<f64>().unwrap() > 0.0);
    assert_total_is_the_sum(solved);
    let ra: f64 = field(solved, "ra_deg").parse().unwrap();
    let dec: f64 = field(solved, "dec_deg").parse().unwrap();
    let roll: f64 = field(solved, "roll_deg").parse().unwrap();
    assert!(
        (ra - 83.8).abs() < 0.01 && (dec + 1.2).abs() < 0.01,
        "{solved}"
    );
    assert!((roll - 10.0).abs() < 0.05, "{solved}");

    let unreadable = lines[3];
    assert_eq!(field(unreadable, "result"), "unreadable");
}

#[test]
fn an_imx296_mono_frame_written_by_synth_is_solved_by_solve() {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("solve-program-mono");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let base = test_base_path();
    let base = base.to_str().unwrap();

    let synth = run(&[
        "synth",
        "--db",
        base,
        "--fov",
        "22.2",
        "--ra",
        "187.5",
        "--dec",
        "-60",
        "--roll",
        "180",
        "--sensor",
        "imx296",
        "--out-dir",
        dir.to_str().unwrap(),
    ]);
    assert!(synth.status.success(), "{synth:?}");
    let frames: Vec<PathBuf> = fs::read_dir(&dir)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    assert_eq!(frames.len(), 1, "{frames:?}");
    let frame = frames[0].to_str().unwrap();
    assert!(frame.contains("1456x1088-10bit"), "{frame}");
    let bytes = fs::read(frame).unwrap();
    let header = String::from_utf8_lossy(&bytes[..400]);
    assert!(header.contains("\npixel_format=R10_CSI2P\n"), "{header}");

    let solve = run(&[
        "solve",
        "--db",
        base,
        "--fov",
        "22.2",
        "--time-bound",
        "none",
        frame,
    ]);
    assert!(solve.status.success(), "{solve:?}");
    let stdout = String::from_utf8(solve.stdout).unwrap();
    println!("{stdout}");
    let solved = stdout.lines().nth(2).expect("a line for the frame");
    assert_eq!(field(solved, "result"), "solved", "{solved}");
    let ra: f64 = field(solved, "ra_deg").parse().unwrap();
    let dec: f64 = field(solved, "dec_deg").parse().unwrap();
    let roll: f64 = field(solved, "roll_deg").parse().unwrap();
    assert!(
        (ra - 187.5).abs() < 0.02 && (dec + 60.0).abs() < 0.01,
        "{solved}"
    );
    assert!((roll - 180.0).abs() < 0.05, "{solved}");

    // On more threads, the same line but for its times; above the machine's cores, refused.
    let threads = max_threads().min(2).to_string();
    let parallel = run(&[
        "solve",
        "--db",
        base,
        "--fov",
        "22.2",
        "--threads",
        &threads,
        "--time-bound",
        "none",
        frame,
    ]);
    assert!(parallel.status.success(), "{parallel:?}");
    let stdout = String::from_utf8(parallel.stdout).unwrap();
    let lines: Vec<&str> = stdout.lines().collect();
    assert_eq!(field(lines[1], "threads"), threads);
    let untimed = |line: &str| {
        line.split(' ')
            .filter(|part| !part.contains("_ms="))
            .collect::<Vec<_>>()
            .join(" ")
    };
    assert_eq!(untimed(lines[2]), untimed(solved));
    let above = (max_threads() + 1).to_string();
    let refused = run(&[
        "solve",
        "--db",
        base,
        "--fov",
        "22.2",
        "--threads",
        &above,
        frame,
    ]);
    assert_eq!(refused.status.code(), Some(2), "{refused:?}");
}

#[test]
fn a_frame_cut_to_its_brightest_stars_by_synth_is_solved_by_solve() {
    // The guide scope's frame (#260) — the IMX224's 1304 × 976, 10-bit monochrome — cut to 15
    // stars, at a field of the test database (the guide database is not committed).
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("solve-program-stars");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let base = test_base_path();
    let base = base.to_str().unwrap();
    let synth = |extra: &[&str], out: &PathBuf| {
        let mut args = vec![
            "synth",
            "--db",
            base,
            "--fov",
            "22.2",
            "--ra",
            "83.8",
            "--dec",
            "-1.2",
            "--roll",
            "10",
            "--sensor",
            "imx296",
            "--mode",
            "1304x976:10",
            "--out-dir",
        ];
        args.push(out.to_str().unwrap());
        args.extend_from_slice(extra);
        let output = run(&args);
        assert!(output.status.success(), "{output:?}");
        String::from_utf8(output.stdout).unwrap()
    };

    let stdout = synth(&["--stars", "15"], &dir);
    let line = stdout.lines().last().expect("the frame's line");
    assert_eq!(field(line, "stars"), "15", "{line}");
    let frame = field(line, "frame").to_string();
    assert!(frame.contains("1304x976-10bit"), "{frame}");

    // Without --stars, the line is the one before the cut: the measurement image reads it.
    let uncut = dir.join("uncut");
    fs::create_dir_all(&uncut).unwrap();
    let stdout = synth(&[], &uncut);
    let line = stdout.lines().last().expect("the frame's line");
    assert!(!line.contains(" stars="), "{line}");

    let solve = run(&[
        "solve",
        "--db",
        base,
        "--fov",
        "22.2",
        "--time-bound",
        "none",
        &frame,
    ]);
    assert!(solve.status.success(), "{solve:?}");
    let stdout = String::from_utf8(solve.stdout).unwrap();
    println!("{stdout}");
    let solved = stdout.lines().nth(2).expect("a line for the frame");
    assert_eq!(field(solved, "result"), "solved", "{solved}");
    // The 15 stars, and the faint detections tetra3's extraction makes on the first line of a
    // 1304 × 976 frame (one or two, measured: README.md, "The guide scope's field").
    let extracted: usize = field(solved, "stars").parse().unwrap();
    assert!((15..=17).contains(&extracted), "{solved}");
    let ra: f64 = field(solved, "ra_deg").parse().unwrap();
    let dec: f64 = field(solved, "dec_deg").parse().unwrap();
    let roll: f64 = field(solved, "roll_deg").parse().unwrap();
    assert!(
        (ra - 83.8).abs() < 0.01 && (dec + 1.2).abs() < 0.01,
        "{solved}"
    );
    assert!((roll - 10.0).abs() < 0.05, "{solved}");
}

#[test]
fn a_frame_that_does_not_solve_says_its_kind_and_its_reason() {
    // Three failures on the binary's line, each with its kind (`result=`, the word the corpus
    // compares with `corpus.txt`) and its reason, the texts of `tests/texts.rs`: a field the
    // database was not made for, a sky without a star, and a solution the field gate turns down.
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("solve-program-failures");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let base = test_base_path();
    let base = base.to_str().unwrap();

    // A flat sky: no star to extract.
    let flat = vec![200.0; 1014 * 760];
    let (header, data) = synthetic::raw_frame(&flat, 1014, 760, 42);
    let flat = frame_file::save(&dir, &header, &data).unwrap();
    // Orion rendered at 24°, as `processing.rs` renders it: declared at 22°, tetra3 solves it at
    // its true field, and the gate (20.9° to 23.1°) refuses it.
    let wide = dir.join("wide");
    fs::create_dir_all(&wide).unwrap();
    let synth = run(&[
        "synth",
        "--db",
        base,
        "--fov",
        "24",
        "--ra",
        "83.8",
        "--dec",
        "-1.2",
        "--roll",
        "0",
        "--out-dir",
        wide.to_str().unwrap(),
    ]);
    assert!(synth.status.success(), "{synth:?}");
    let stdout = String::from_utf8(synth.stdout).unwrap();
    let wide = field(stdout.lines().last().expect("the frame's line"), "frame").to_string();

    let solve = |fov: &str, frame: &str| {
        let output = run(&[
            "solve",
            "--db",
            base,
            "--fov",
            fov,
            "--time-bound",
            "none",
            frame,
        ]);
        assert!(output.status.success(), "{output:?}");
        let stdout = String::from_utf8(output.stdout).unwrap();
        println!("{stdout}");
        stdout
            .lines()
            .nth(2)
            .expect("a line for the frame")
            .to_string()
    };

    let outside = solve("30", flat.to_str().unwrap());
    assert_eq!(
        field(&outside, "result"),
        "field-outside-database",
        "{outside}"
    );
    assert_eq!(
        reason(&outside),
        "expected field 30° is outside the database band 20.000°–24.000°"
    );
    assert_eq!(field(&outside, "solve_ms"), "none");
    assert_eq!(field(&outside, "total_ms"), "0.000");
    assert_eq!(field(&outside, "sensor_timestamp_ns"), "42");

    let empty = solve("22", flat.to_str().unwrap());
    assert_eq!(field(&empty, "result"), "too-few-stars", "{empty}");
    assert_eq!(reason(&empty), "too few stars to solve (0 extracted)");
    assert_eq!(field(&empty, "stars"), "0");
    assert_total_is_the_sum(&empty);

    let rejected = solve("22", &wide);
    assert_eq!(field(&rejected, "result"), "rejected", "{rejected}");
    let text = reason(&rejected);
    let solved: f64 = text
        .strip_prefix("solution rejected: field ")
        .and_then(|rest| rest.strip_suffix("° outside the gate 22° ± 5%"))
        .unwrap_or_else(|| panic!("{text}"))
        .parse()
        .unwrap();
    assert!((solved - 24.0).abs() < 0.05, "{rejected}");
    // The solution turned down is on the line, where it was rendered.
    let ra: f64 = field(&rejected, "ra_deg").parse().unwrap();
    let dec: f64 = field(&rejected, "dec_deg").parse().unwrap();
    assert!(
        (ra - 83.8).abs() < 0.01 && (dec + 1.2).abs() < 0.01,
        "{rejected}"
    );
    // The same field, to four decimals on the line and three in the reason.
    let fov: f64 = field(&rejected, "fov_deg").parse().unwrap();
    assert!((fov - solved).abs() <= 0.00055, "{rejected}");
    assert_total_is_the_sum(&rejected);
}

#[test]
fn a_jpeg_file_is_read_as_a_frame_and_refused() {
    // `cyclops-solve` reads the camera's frames only: a file named `.jpg`, whose bytes begin as a
    // JPEG's, is read as a `.cyraw` frame like any other, and reported unreadable.
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("solve-program-jpeg");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let image = dir.join("orion.jpg");
    fs::write(&image, b"\xFF\xD8\xFF\xE0\x00\x10JFIF\x00").unwrap();
    let solve = run(&[
        "solve",
        "--db",
        test_base_path().to_str().unwrap(),
        "--fov",
        "22",
        image.to_str().unwrap(),
    ]);
    assert!(solve.status.success(), "{solve:?}");
    let stdout = String::from_utf8(solve.stdout).unwrap();
    let line = stdout
        .lines()
        .find(|line| line.starts_with("frame="))
        .expect("a line for the file");
    assert_eq!(field(line, "result"), "unreadable", "{line}");
    // Without `--time-bound`, the product's bound.
    let params = stdout.lines().nth(1).expect("the params line");
    assert_eq!(field(params, "time_budget_ms"), "5000", "{params}");
}

#[test]
fn a_bad_command_line_exits_with_2_and_a_bad_database_with_1() {
    let bad = run(&["solve", "--fov", "22"]);
    assert_eq!(bad.status.code(), Some(2));
    let missing = run(&[
        "solve",
        "--db",
        "/nonexistent.t3db",
        "--fov",
        "22",
        "a.cyraw",
    ]);
    assert_eq!(missing.status.code(), Some(1));
}
