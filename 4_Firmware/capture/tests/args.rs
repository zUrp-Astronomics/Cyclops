// SOURCE: cyclops — 4_Firmware/capture/tests/args.rs
// AUTHOR: engineer
// DATE: 2026-10-11
// STATUS: active

//! The command line: what it accepts, what it turns it into, and what it refuses.

use std::path::PathBuf;

use cyclops_capture::args::{ArgsError, CaptureArgs, Command, DEFAULT_FRAMES, MAX_FRAMES, parse};
use cyclops_capture::settings::{
    Binning, IMX296_FULL, IMX477_BIN2X2, IMX477_FULL, ModeArg, ModeRequest, Requested, Sensor,
    SensorMode,
};

fn capture(args: &[&str]) -> Result<CaptureArgs, ArgsError> {
    let mut all = vec!["capture"];
    all.extend_from_slice(args);
    match parse(&all)? {
        Command::Capture(capture) => Ok(capture),
        other => panic!("`capture` parsed as {other:?}"),
    }
}

fn bad_option(error: ArgsError) -> &'static str {
    match error {
        ArgsError::BadValue { option, .. } => option,
        other => panic!("expected a bad value, got {other:?}"),
    }
}

const MINIMAL: [&str; 6] = ["--mode", "full", "--exposure-us", "1000", "--gain", "1"];

#[test]
fn full_capture_line_is_read_whole() {
    let parsed = capture(&[
        "--mode",
        "bin2x2",
        "--exposure-us",
        "500000",
        "--gain",
        "8.5",
        "--frames",
        "5",
        "--out",
        "/tmp/night",
    ])
    .unwrap();
    assert_eq!(
        parsed,
        CaptureArgs {
            mode: ModeArg::Bin2x2,
            exposure_us: 500_000,
            analogue_gain: 8.5,
            frames: 5,
            out_dir: PathBuf::from("/tmp/night"),
        }
    );
}

#[test]
fn options_come_in_any_order_and_defaults_fill_the_rest() {
    let parsed = capture(&["--gain", "2", "--exposure-us", "1000", "--mode", "full"]).unwrap();
    assert_eq!(parsed.mode, ModeArg::Full);
    assert_eq!(parsed.exposure_us, 1000);
    assert_eq!(parsed.analogue_gain, 2.0);
    assert_eq!(parsed.frames, DEFAULT_FRAMES);
    assert_eq!(parsed.out_dir, PathBuf::from("."));
}

#[test]
fn presets_are_the_imx477_driver_modes() {
    assert_eq!(
        IMX477_FULL,
        ModeRequest {
            mode: SensorMode {
                width: 4056,
                height: 3040,
                bit_depth: 12
            },
            expected_binning: Some(Binning { x: 1, y: 1 }),
        }
    );
    assert_eq!(
        IMX477_BIN2X2,
        ModeRequest {
            mode: SensorMode {
                width: 2028,
                height: 1520,
                bit_depth: 12
            },
            expected_binning: Some(Binning { x: 2, y: 2 }),
        }
    );
}

#[test]
fn the_request_follows_the_sensor() {
    let full = capture(&MINIMAL).unwrap();
    let asked = |mode| Requested {
        mode,
        exposure_us: 1000,
        analogue_gain: 1.0,
    };
    assert_eq!(full.requested(Sensor::Imx477), Ok(asked(IMX477_FULL)));
    assert_eq!(full.requested(Sensor::Imx296), Ok(asked(IMX296_FULL)));
    assert!(full.requested(Sensor::Unknown).is_err());

    let mut args = MINIMAL;
    args[1] = "bin2x2";
    let bin2x2 = capture(&args).unwrap();
    assert_eq!(bin2x2.requested(Sensor::Imx477), Ok(asked(IMX477_BIN2X2)));
    assert!(bin2x2.requested(Sensor::Imx296).is_err());
}

#[test]
fn explicit_mode_has_no_binning_expectation() {
    let parsed = capture(&[
        "--mode",
        "1332x990:10",
        "--exposure-us",
        "1000",
        "--gain",
        "1",
    ])
    .unwrap();
    assert_eq!(
        parsed.requested(Sensor::Unknown).unwrap().mode,
        ModeRequest {
            mode: SensorMode {
                width: 1332,
                height: 990,
                bit_depth: 10
            },
            expected_binning: None,
        }
    );
}

#[test]
fn other_commands() {
    assert_eq!(parse(&["modes"]), Ok(Command::ListModes));
    for help in ["help", "--help", "-h"] {
        assert_eq!(parse(&[help]), Ok(Command::Help));
    }
    assert_eq!(parse::<&str>(&[]), Err(ArgsError::NoCommand));
    assert_eq!(
        parse(&["shoot"]),
        Err(ArgsError::UnknownCommand("shoot".into()))
    );
    assert_eq!(
        parse(&["modes", "now"]),
        Err(ArgsError::Unexpected("now".into()))
    );
}

#[test]
fn every_required_option_is_required() {
    assert!(capture(&MINIMAL).is_ok());
    assert_eq!(
        capture(&["--exposure-us", "1000", "--gain", "1"]),
        Err(ArgsError::MissingOption("--mode"))
    );
    assert_eq!(
        capture(&["--mode", "full", "--gain", "1"]),
        Err(ArgsError::MissingOption("--exposure-us"))
    );
    assert_eq!(
        capture(&["--mode", "full", "--exposure-us", "1000"]),
        Err(ArgsError::MissingOption("--gain"))
    );
}

#[test]
fn malformed_lines_are_refused() {
    assert_eq!(
        capture(&[
            "--mode",
            "full",
            "--mode",
            "bin2x2",
            "--exposure-us",
            "1",
            "--gain",
            "1"
        ]),
        Err(ArgsError::Duplicate("--mode"))
    );
    assert_eq!(capture(&["--mode"]), Err(ArgsError::MissingValue("--mode")));
    assert_eq!(
        capture(&["--iso", "800"]),
        Err(ArgsError::UnknownOption("--iso".into()))
    );
    assert_eq!(
        capture(&["full"]),
        Err(ArgsError::Unexpected("full".into()))
    );
}

#[test]
fn exposure_must_fit_libcamera() {
    for value in ["0", "-5", "1.5", "abc", "2147483648"] {
        let mut args = MINIMAL;
        args[3] = value;
        assert_eq!(
            bad_option(capture(&args).unwrap_err()),
            "--exposure-us",
            "{value}"
        );
    }
    let mut args = MINIMAL;
    args[3] = "2147483647";
    assert_eq!(capture(&args).unwrap().exposure_us, 2_147_483_647);
}

#[test]
fn gain_is_at_least_one() {
    for value in ["0.99", "0", "-1", "NaN", "inf", "x"] {
        let mut args = MINIMAL;
        args[5] = value;
        assert_eq!(bad_option(capture(&args).unwrap_err()), "--gain", "{value}");
    }
    let mut args = MINIMAL;
    args[5] = "1.0";
    assert_eq!(capture(&args).unwrap().analogue_gain, 1.0);
}

#[test]
fn frame_count_is_bounded() {
    let with_frames = |n: &str| {
        let mut args: Vec<&str> = MINIMAL.to_vec();
        args.extend(["--frames", n]);
        capture(&args)
    };
    for value in ["0", "101", "-1", "many"] {
        assert_eq!(
            bad_option(with_frames(value).unwrap_err()),
            "--frames",
            "{value}"
        );
    }
    assert_eq!(with_frames("1").unwrap().frames, 1);
    assert_eq!(
        with_frames(&MAX_FRAMES.to_string()).unwrap().frames,
        MAX_FRAMES
    );
}

#[test]
fn bad_modes_are_refused() {
    for value in [
        "",
        "half",
        "4056x3040",
        "4056x3040:",
        "0x3040:12",
        "4056x3040:0",
        "4056:12",
        "axb:c",
    ] {
        let mut args = MINIMAL;
        args[1] = value;
        assert_eq!(
            bad_option(capture(&args).unwrap_err()),
            "--mode",
            "{value:?}"
        );
    }
}

#[test]
fn empty_output_directory_is_refused() {
    let mut args: Vec<&str> = MINIMAL.to_vec();
    args.extend(["--out", ""]);
    assert_eq!(bad_option(capture(&args).unwrap_err()), "--out");
}
