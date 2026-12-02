// SOURCE: cyclops — 4_Firmware/solve/tests/args.rs
// AUTHOR: engineer
// DATE: 2026-10-11 (revised 2026-10-19, #228: `--threads`; #260: `synth --stars`;
// #268: no JPEG; 2026-10-21, #321: the size guard of a synthetic frame, each side)
// STATUS: active

//! The command line of `cyclops-solve`.

use std::path::PathBuf;

use cyclops_capture::settings::{Sensor, SensorMode};
use cyclops_solve::args::{ArgsError, Command, parse};
use cyclops_solve::solver::{DEFAULT_TIME_BUDGET, NO_TIME_BOUND, max_threads};

#[test]
fn solve_takes_a_database_a_field_and_frames() {
    assert_eq!(
        parse(&[
            "solve", "--db", "b.t3db", "--fov", "22.2", "a.cyraw", "c.cyraw"
        ]),
        Ok(Command::Solve {
            database: PathBuf::from("b.t3db"),
            field_deg: 22.2,
            threads: 1,
            time_budget: DEFAULT_TIME_BUDGET,
            list: None,
            frames: vec![PathBuf::from("a.cyraw"), PathBuf::from("c.cyraw")],
        })
    );
    // Options and frames in any order.
    assert_eq!(
        parse(&["solve", "a.cyraw", "--fov", "22", "--db", "b.t3db"]),
        Ok(Command::Solve {
            database: PathBuf::from("b.t3db"),
            field_deg: 22.0,
            threads: 1,
            time_budget: DEFAULT_TIME_BUDGET,
            list: None,
            frames: vec![PathBuf::from("a.cyraw")],
        })
    );
}

#[test]
fn solve_takes_a_thread_count_up_to_the_machine_cores() {
    let max = max_threads();
    for threads in [1, max] {
        let value = threads.to_string();
        assert_eq!(
            parse(&[
                "solve",
                "--threads",
                &value,
                "--db",
                "b.t3db",
                "--fov",
                "22",
                "a"
            ]),
            Ok(Command::Solve {
                database: PathBuf::from("b.t3db"),
                field_deg: 22.0,
                threads,
                time_budget: DEFAULT_TIME_BUDGET,
                list: None,
                frames: vec![PathBuf::from("a")],
            }),
            "{value}"
        );
    }
    let above = (max + 1).to_string();
    for value in ["0", above.as_str(), "-1", "1.5", "two", ""] {
        let parsed = parse(&[
            "solve",
            "--db",
            "b.t3db",
            "--fov",
            "22",
            "--threads",
            value,
            "a",
        ]);
        assert!(
            matches!(
                &parsed,
                Err(ArgsError::BadValue {
                    option: "--threads",
                    ..
                })
            ),
            "{value}: {parsed:?}"
        );
    }
    // Out of range, the refusal says the bound.
    let refused = parse(&[
        "solve",
        "--db",
        "b.t3db",
        "--fov",
        "22",
        "--threads",
        &above,
        "a",
    ])
    .unwrap_err()
    .to_string();
    assert!(refused.contains(&format!("from 1 to {max}")), "{refused}");
    assert_eq!(
        parse(&[
            "solve",
            "--db",
            "b.t3db",
            "--fov",
            "22",
            "--threads",
            "1",
            "--threads",
            "1",
            "a"
        ]),
        Err(ArgsError::Duplicate("--threads"))
    );
}

#[test]
fn solve_refuses_what_it_cannot_use() {
    assert_eq!(
        parse(&["solve", "--db", "b.t3db", "--fov", "22"]),
        Err(ArgsError::NoFrame)
    );
    assert_eq!(
        parse(&["solve", "--fov", "22", "a.cyraw"]),
        Err(ArgsError::MissingOption("--db"))
    );
    assert_eq!(
        parse(&["solve", "--db", "b.t3db", "a.cyraw"]),
        Err(ArgsError::MissingOption("--fov"))
    );
    assert!(matches!(
        parse(&["solve", "--db", "b.bin", "--fov", "22", "a.cyraw"]),
        Err(ArgsError::BadValue { option: "--db", .. })
    ));
    for field in ["0", "-3", "180", "nan", "inf", "wide"] {
        assert!(
            matches!(
                parse(&["solve", "--db", "b.t3db", "--fov", field, "a.cyraw"]),
                Err(ArgsError::BadValue {
                    option: "--fov",
                    ..
                })
            ),
            "{field}"
        );
    }
    assert_eq!(
        parse(&[
            "solve", "--db", "b.t3db", "--db", "c.t3db", "--fov", "22", "a"
        ]),
        Err(ArgsError::Duplicate("--db"))
    );
    assert_eq!(
        parse(&["solve", "--db", "b.t3db", "--fov"]),
        Err(ArgsError::MissingValue("--fov"))
    );
    assert_eq!(
        parse(&[
            "solve", "--db", "b.t3db", "--fov", "22", "--budget", "3", "a"
        ]),
        Err(ArgsError::UnknownOption("--budget".into()))
    );
}

fn synth(extra: &[&str]) -> Result<Command, ArgsError> {
    let mut args = vec![
        "synth",
        "--db",
        "b.t3db",
        "--fov",
        "22",
        "--ra",
        "83.8",
        "--dec",
        "-1.2",
        "--roll",
        "0",
        "--out-dir",
        "out",
    ];
    args.extend_from_slice(extra);
    parse(&args)
}

#[test]
fn synth_writes_a_bin2x2_frame_by_default() {
    assert_eq!(
        synth(&[]),
        Ok(Command::Synth {
            database: PathBuf::from("b.t3db"),
            field_deg: 22.0,
            ra_deg: 83.8,
            dec_deg: -1.2,
            roll_deg: 0.0,
            sensor: Sensor::Imx477,
            mode: SensorMode {
                width: 2028,
                height: 1520,
                bit_depth: 12
            },
            out_dir: PathBuf::from("out"),
            stars: None,
            list: None,
        })
    );
    assert_eq!(synth(&["--sensor", "imx477"]), synth(&[]));
    assert!(matches!(
        synth(&["--mode", "full"]),
        Ok(Command::Synth {
            mode: SensorMode {
                width: 4056,
                height: 3040,
                bit_depth: 12
            },
            ..
        })
    ));
}

#[test]
fn synth_writes_the_imx296_mono_frame() {
    let imx296 = SensorMode {
        width: 1456,
        height: 1088,
        bit_depth: 10,
    };
    for extra in [
        &["--sensor", "imx296"][..],
        &["--sensor", "imx296", "--mode", "full"],
    ] {
        assert!(
            matches!(
                synth(extra),
                Ok(Command::Synth {
                    sensor: Sensor::Imx296,
                    mode,
                    ..
                }) if mode == imx296
            ),
            "{extra:?}"
        );
    }
    // The IMX296 has no binned mode; its frames are 10 bits.
    for mode in ["bin2x2", "2028x1520:12", "1456x1088:12"] {
        assert!(
            matches!(
                synth(&["--sensor", "imx296", "--mode", mode]),
                Err(ArgsError::BadValue {
                    option: "--mode",
                    ..
                })
            ),
            "{mode}"
        );
    }
    // A smaller explicit mono frame, of any width.
    assert!(matches!(
        synth(&["--sensor", "imx296", "--mode", "727x544:10"]),
        Ok(Command::Synth {
            mode: SensorMode {
                width: 727,
                height: 544,
                bit_depth: 10
            },
            ..
        })
    ));
    for sensor in ["imx219", "IMX296", "mono", ""] {
        assert!(
            matches!(
                synth(&["--sensor", sensor]),
                Err(ArgsError::BadValue {
                    option: "--sensor",
                    ..
                })
            ),
            "{sensor:?}"
        );
    }
}

#[test]
fn synth_refuses_frames_it_cannot_make() {
    for mode in [
        "1332x990:10",
        "2029x1520:12",
        "4058x3040:12",
        "2x2:12",
        "huge",
    ] {
        assert!(
            matches!(
                synth(&["--mode", mode]),
                Err(ArgsError::BadValue {
                    option: "--mode",
                    ..
                })
            ),
            "{mode}"
        );
    }
    let out_of_range = |option: &'static str, value: &'static str| {
        let mut args = vec![
            "synth",
            "--db",
            "b.t3db",
            "--fov",
            "22",
            "--ra",
            "1",
            "--dec",
            "1",
            "--roll",
            "0",
            "--out-dir",
            "out",
        ];
        let slot = args.iter().position(|a| *a == option).unwrap() + 1;
        args[slot] = value;
        matches!(parse(&args), Err(ArgsError::BadValue { option: o, .. }) if o == option)
    };
    assert!(out_of_range("--ra", "360"));
    assert!(out_of_range("--ra", "-1"));
    assert!(out_of_range("--dec", "90.5"));
    assert!(out_of_range("--roll", "nan"));
    assert!(matches!(synth(&["extra"]), Err(ArgsError::Unexpected(_))));
}

#[test]
fn a_synthetic_frame_has_4_pixels_a_side_or_more() {
    // The guard of a synthetic frame's size, each side alone and both at the bound (#321): a
    // mode with one side under 4 is refused by this guard, whichever side; 4 is accepted.
    let refused_for_its_size = |extra: &[&str]| {
        matches!(
            synth(extra),
            Err(ArgsError::BadValue { option: "--mode", reason, .. })
                if reason == "width and height must be 4 or more"
        )
    };
    for mode in ["2x2:12", "2x8:12", "8x2:12"] {
        assert!(refused_for_its_size(&["--mode", mode]), "{mode}");
    }
    for mode in ["3x8:10", "8x3:10", "3x3:10"] {
        assert!(
            refused_for_its_size(&["--sensor", "imx296", "--mode", mode]),
            "{mode}"
        );
    }
    let accepted = |extra: &[&str], width: u32, height: u32| {
        matches!(
            synth(extra),
            Ok(Command::Synth { mode, .. }) if (mode.width, mode.height) == (width, height)
        )
    };
    for (mode, width, height) in [("4x4:12", 4, 4), ("8x4:12", 8, 4), ("4x8:12", 4, 8)] {
        assert!(accepted(&["--mode", mode], width, height), "{mode}");
    }
    assert!(accepted(&["--sensor", "imx296", "--mode", "4x5:10"], 4, 5));
    assert!(accepted(&["--sensor", "imx296", "--mode", "5x4:10"], 5, 4));
}

#[test]
fn synth_cuts_the_field_to_its_brightest_stars() {
    // The guide scope's frame (#260): the IMX224's 1304 × 976 pixels, as a 10-bit monochrome
    // frame, cut to 20 stars.
    assert!(matches!(
        synth(&[
            "--sensor",
            "imx296",
            "--mode",
            "1304x976:10",
            "--stars",
            "20"
        ]),
        Ok(Command::Synth {
            sensor: Sensor::Imx296,
            mode: SensorMode {
                width: 1304,
                height: 976,
                bit_depth: 10
            },
            stars: Some(20),
            ..
        })
    ));
    assert!(matches!(
        synth(&["--stars", "1"]),
        Ok(Command::Synth { stars: Some(1), .. })
    ));
    for count in ["0", "-3", "2.5", "many", ""] {
        assert!(
            matches!(
                synth(&["--stars", count]),
                Err(ArgsError::BadValue {
                    option: "--stars",
                    ..
                })
            ),
            "{count:?}"
        );
    }
    assert_eq!(
        synth(&["--stars", "10", "--stars", "20"]),
        Err(ArgsError::Duplicate("--stars"))
    );
    assert_eq!(synth(&["--stars"]), Err(ArgsError::MissingValue("--stars")));
}

#[test]
fn help_and_unknown_commands() {
    assert_eq!(parse(&["help"]), Ok(Command::Help));
    assert_eq!(parse(&["--help"]), Ok(Command::Help));
    assert_eq!(parse::<&str>(&[]), Err(ArgsError::NoCommand));
    assert_eq!(
        parse(&["resolve"]),
        Err(ArgsError::UnknownCommand("resolve".into()))
    );
    assert_eq!(
        parse(&["help", "solve"]),
        Err(ArgsError::Unexpected("solve".into()))
    );
}

#[test]
fn solve_takes_no_time_bound_with_time_bound_none_and_nothing_else() {
    assert_eq!(
        parse(&[
            "solve",
            "--time-bound",
            "none",
            "--db",
            "b.t3db",
            "--fov",
            "22",
            "a"
        ]),
        Ok(Command::Solve {
            database: PathBuf::from("b.t3db"),
            field_deg: 22.0,
            threads: 1,
            time_budget: NO_TIME_BOUND,
            list: None,
            frames: vec![PathBuf::from("a")],
        })
    );
    for value in ["5000", "0", "default", ""] {
        assert!(
            matches!(
                parse(&[
                    "solve",
                    "--time-bound",
                    value,
                    "--db",
                    "b.t3db",
                    "--fov",
                    "22",
                    "a"
                ]),
                Err(ArgsError::BadValue {
                    option: "--time-bound",
                    ..
                })
            ),
            "{value}"
        );
    }
    assert_eq!(
        parse(&["solve", "--db", "b.t3db", "--fov", "22", "--time-bound"]),
        Err(ArgsError::MissingValue("--time-bound"))
    );
}

#[test]
fn solve_writes_the_list_of_one_frame() {
    assert_eq!(
        parse(&[
            "solve", "--db", "b.t3db", "--fov", "22", "--list", "a.txt", "a.cyraw"
        ]),
        Ok(Command::Solve {
            database: PathBuf::from("b.t3db"),
            field_deg: 22.0,
            threads: 1,
            time_budget: DEFAULT_TIME_BUDGET,
            list: Some(PathBuf::from("a.txt")),
            frames: vec![PathBuf::from("a.cyraw")],
        })
    );
    // A list is the stars of one frame.
    assert_eq!(
        parse(&[
            "solve", "--db", "b.t3db", "--fov", "22", "--list", "a.txt", "a.cyraw", "c.cyraw"
        ]),
        Err(ArgsError::ListOfManyFrames(2))
    );
    assert_eq!(
        parse(&[
            "solve", "--db", "b.t3db", "--fov", "22", "a.cyraw", "--list"
        ]),
        Err(ArgsError::MissingValue("--list"))
    );
}

#[test]
fn synth_writes_the_truth_on_demand() {
    assert!(matches!(
        synth(&["--list", "truth.txt"]),
        Ok(Command::Synth { list: Some(list), .. }) if list.as_path() == std::path::Path::new("truth.txt")
    ));
    assert!(matches!(synth(&[]), Ok(Command::Synth { list: None, .. })));
}
