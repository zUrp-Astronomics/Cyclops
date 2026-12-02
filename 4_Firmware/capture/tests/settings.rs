// SOURCE: cyclops — 4_Firmware/capture/tests/settings.rs
// AUTHOR: engineer
// DATE: 2026-10-11
// STATUS: active

//! Reading what libcamera reports, deriving the binning, resolving a mode by sensor, and judging a
//! frame against its request with its sensor's tolerances.

use std::time::Duration;

use cyclops_capture::settings::{
    AppliedMode, Binning, Crop, FrameMetadata, IMX296_FULL, IMX296_TOLERANCES, IMX477_BIN2X2,
    IMX477_FULL, IMX477_TOLERANCES, MetadataError, Mismatch, ModeArg, ModeRequest,
    ReportedMetadata, Requested, Sensor, SensorMode, Tolerances, compare, derive_binning,
    frame_duration_limits_us, frame_wait_bound, parse_mode,
};

/// The IMX477's tolerances, which the tests of the comparison judge with.
const T477: &Tolerances = &IMX477_TOLERANCES;

/// The analogue crop of the IMX477 full and 2×2 binned modes: the driver's 4056×3040 crop, at
/// (8, 16) in the pixel array.
const FULL_CROP: Crop = Crop {
    x: 8,
    y: 16,
    width: 4056,
    height: 3040,
};

/// The analogue crop of the IMX296 mode: the whole 1456×1088 array.
const IMX296_FULL_CROP: Crop = Crop {
    x: 0,
    y: 0,
    width: 1456,
    height: 1088,
};

fn requested(mode: ModeRequest, exposure_us: u32, analogue_gain: f32) -> Requested {
    Requested {
        mode,
        exposure_us,
        analogue_gain,
    }
}

fn metadata(exposure_us: u32, analogue_gain: f32) -> FrameMetadata {
    FrameMetadata {
        sensor_timestamp_ns: 1_234_567_890,
        exposure_us,
        analogue_gain,
    }
}

#[test]
fn binning_is_the_crop_over_the_output() {
    assert_eq!(
        derive_binning(FULL_CROP, 4056, 3040),
        Some(Binning { x: 1, y: 1 })
    );
    assert_eq!(
        derive_binning(FULL_CROP, 2028, 1520),
        Some(Binning { x: 2, y: 2 })
    );
    // The IMX477 120 fps mode: 2×2 binned out of a 2664×1980 crop.
    let small_crop = Crop {
        x: 704,
        y: 544,
        width: 2664,
        height: 1980,
    };
    assert_eq!(
        derive_binning(small_crop, 1332, 990),
        Some(Binning { x: 2, y: 2 })
    );
}

#[test]
fn no_binning_is_claimed_when_the_division_is_not_whole() {
    assert_eq!(derive_binning(FULL_CROP, 2000, 1520), None);
    assert_eq!(derive_binning(FULL_CROP, 2028, 1000), None);
    assert_eq!(derive_binning(FULL_CROP, 0, 1520), None);
    assert_eq!(derive_binning(FULL_CROP, 2028, 0), None);
    // An output larger than the crop is not a binning either.
    assert_eq!(derive_binning(FULL_CROP, 8112, 6080), None);
    let empty = Crop {
        x: 0,
        y: 0,
        width: 0,
        height: 0,
    };
    assert_eq!(derive_binning(empty, 2028, 1520), None);
}

#[test]
fn applied_mode_carries_its_derived_binning() {
    let mode = SensorMode {
        width: 2028,
        height: 1520,
        bit_depth: 12,
    };
    let applied = AppliedMode::new(mode, FULL_CROP);
    assert_eq!(applied.binning, Some(Binning { x: 2, y: 2 }));
    assert_eq!(applied.mode, mode);
    assert_eq!(applied.analog_crop, FULL_CROP);
}

#[test]
fn texts_round_trip() {
    for mode in [IMX477_FULL.mode, IMX477_BIN2X2.mode] {
        assert_eq!(SensorMode::parse(&mode.to_string()), Ok(mode));
    }
    assert_eq!(IMX477_FULL.mode.to_string(), "4056x3040:12");
    assert_eq!(FULL_CROP.to_string(), "8,16,4056x3040");
    assert_eq!(Crop::parse("8,16,4056x3040"), Ok(FULL_CROP));
    let negative = Crop {
        x: -4,
        y: -2,
        width: 10,
        height: 20,
    };
    assert_eq!(Crop::parse(&negative.to_string()), Ok(negative));
    assert_eq!(Binning::parse("2x2"), Ok(Binning { x: 2, y: 2 }));
    for bad in ["", "2", "2x", "x2", "0x2", "2x-1"] {
        assert!(Binning::parse(bad).is_err(), "{bad}");
    }
    for bad in ["", "8,16", "8,16,4056", "a,16,4056x3040", "8,16,0x3040"] {
        assert!(Crop::parse(bad).is_err(), "{bad}");
    }
}

#[test]
fn mode_names() {
    assert_eq!(parse_mode("full"), Ok(ModeArg::Full));
    assert_eq!(parse_mode("bin2x2"), Ok(ModeArg::Bin2x2));
    assert_eq!(
        parse_mode("1456x1088:10"),
        Ok(ModeArg::Explicit(IMX296_FULL.mode))
    );
    assert!(parse_mode("Full").is_err());
    for arg in [
        ModeArg::Full,
        ModeArg::Bin2x2,
        ModeArg::Explicit(IMX477_FULL.mode),
    ] {
        assert_eq!(parse_mode(&arg.to_string()), Ok(arg));
    }
}

#[test]
fn the_sensor_is_libcamera_s_model() {
    assert_eq!(Sensor::from_model("imx477"), Sensor::Imx477);
    assert_eq!(Sensor::from_model("imx296"), Sensor::Imx296);
    for other in ["imx219", "imx708", "IMX477", "imx296_mono", "unknown", ""] {
        assert_eq!(Sensor::from_model(other), Sensor::Unknown, "{other}");
    }
}

#[test]
fn aliases_are_the_imx477_modes_on_the_imx477() {
    assert_eq!(ModeArg::Full.resolve(Sensor::Imx477), Ok(IMX477_FULL));
    assert_eq!(ModeArg::Bin2x2.resolve(Sensor::Imx477), Ok(IMX477_BIN2X2));
}

#[test]
fn full_is_the_imx296_only_mode_and_bin2x2_is_refused() {
    assert_eq!(
        IMX296_FULL,
        ModeRequest {
            mode: SensorMode {
                width: 1456,
                height: 1088,
                bit_depth: 10,
            },
            expected_binning: Some(Binning { x: 1, y: 1 }),
        }
    );
    assert_eq!(ModeArg::Full.resolve(Sensor::Imx296), Ok(IMX296_FULL));
    let refused = ModeArg::Bin2x2.resolve(Sensor::Imx296).unwrap_err();
    assert!(
        refused.contains("no 2x2 binned mode") && refused.contains("1456x1088:10"),
        "{refused}"
    );
}

#[test]
fn an_unknown_sensor_takes_explicit_modes_only() {
    for alias in [ModeArg::Full, ModeArg::Bin2x2] {
        let refused = alias.resolve(Sensor::Unknown).unwrap_err();
        assert!(refused.contains("WIDTHxHEIGHT:BITS"), "{refused}");
    }
    let mode = SensorMode {
        width: 3280,
        height: 2464,
        bit_depth: 10,
    };
    for sensor in [Sensor::Unknown, Sensor::Imx477, Sensor::Imx296] {
        assert_eq!(
            ModeArg::Explicit(mode).resolve(sensor),
            Ok(ModeRequest {
                mode,
                expected_binning: None,
            })
        );
    }
}

#[test]
fn each_sensor_has_its_tolerances() {
    assert_eq!(Sensor::Imx477.tolerances(), IMX477_TOLERANCES);
    assert_eq!(Sensor::Imx296.tolerances(), IMX296_TOLERANCES);
    // An unknown sensor is judged with the widest known tolerances.
    assert_eq!(Sensor::Unknown.tolerances(), IMX477_TOLERANCES);
}

#[test]
fn complete_metadata_is_accepted() {
    let reported = ReportedMetadata {
        sensor_timestamp_ns: Some(987_654_321_000),
        exposure_us: Some(20_000),
        analogue_gain: Some(4.0),
    };
    assert_eq!(
        reported.interpret(),
        Ok(FrameMetadata {
            sensor_timestamp_ns: 987_654_321_000,
            exposure_us: 20_000,
            analogue_gain: 4.0,
        })
    );
}

#[test]
fn missing_metadata_is_named() {
    assert_eq!(
        ReportedMetadata::default().interpret(),
        Err(MetadataError::Missing(vec![
            "SensorTimestamp",
            "ExposureTime",
            "AnalogueGain"
        ]))
    );
    let no_timestamp = ReportedMetadata {
        sensor_timestamp_ns: None,
        exposure_us: Some(1000),
        analogue_gain: Some(1.0),
    };
    assert_eq!(
        no_timestamp.interpret(),
        Err(MetadataError::Missing(vec!["SensorTimestamp"]))
    );
}

#[test]
fn impossible_metadata_is_refused() {
    let good = ReportedMetadata {
        sensor_timestamp_ns: Some(1),
        exposure_us: Some(1),
        analogue_gain: Some(1.0),
    };
    assert!(good.interpret().is_ok());

    let cases = [
        (
            "SensorTimestamp",
            ReportedMetadata {
                sensor_timestamp_ns: Some(0),
                ..good
            },
        ),
        (
            "SensorTimestamp",
            ReportedMetadata {
                sensor_timestamp_ns: Some(-1),
                ..good
            },
        ),
        (
            "ExposureTime",
            ReportedMetadata {
                exposure_us: Some(0),
                ..good
            },
        ),
        (
            "ExposureTime",
            ReportedMetadata {
                exposure_us: Some(-100),
                ..good
            },
        ),
        (
            "AnalogueGain",
            ReportedMetadata {
                analogue_gain: Some(0.0),
                ..good
            },
        ),
        (
            "AnalogueGain",
            ReportedMetadata {
                analogue_gain: Some(f32::NAN),
                ..good
            },
        ),
        (
            "AnalogueGain",
            ReportedMetadata {
                analogue_gain: Some(f32::INFINITY),
                ..good
            },
        ),
    ];
    for (control, reported) in cases {
        match reported.interpret() {
            Err(MetadataError::Invalid {
                control: refused, ..
            }) => assert_eq!(refused, control),
            other => panic!("{reported:?} gave {other:?}"),
        }
    }
}

#[test]
fn a_faithful_frame_matches() {
    let applied = AppliedMode::new(IMX477_BIN2X2.mode, FULL_CROP);
    let asked = requested(IMX477_BIN2X2, 1_000_000, 8.0);
    assert_eq!(
        compare(&asked, &metadata(1_000_000, 8.0), &applied, T477),
        vec![]
    );
}

#[test]
fn wrong_mode_and_binning_are_reported() {
    let asked = requested(IMX477_BIN2X2, 10_000, 2.0);
    let full = AppliedMode::new(IMX477_FULL.mode, FULL_CROP);
    assert_eq!(
        compare(&asked, &metadata(10_000, 2.0), &full, T477),
        vec![
            Mismatch::Mode {
                requested: IMX477_BIN2X2.mode,
                applied: IMX477_FULL.mode,
            },
            Mismatch::Binning {
                expected: Binning { x: 2, y: 2 },
                applied: Some(Binning { x: 1, y: 1 }),
            },
        ]
    );

    // Same size, but read from a crop that makes it something else than a 2×2 binning.
    let cropped = AppliedMode::new(
        IMX477_BIN2X2.mode,
        Crop {
            x: 0,
            y: 0,
            width: 2028,
            height: 1520,
        },
    );
    assert_eq!(
        compare(&asked, &metadata(10_000, 2.0), &cropped, T477),
        vec![Mismatch::Binning {
            expected: Binning { x: 2, y: 2 },
            applied: Some(Binning { x: 1, y: 1 }),
        }]
    );
}

#[test]
fn explicit_mode_checks_the_mode_but_not_a_binning() {
    let explicit = ModeRequest {
        mode: IMX477_BIN2X2.mode,
        expected_binning: None,
    };
    let asked = requested(explicit, 10_000, 2.0);
    let odd_crop = AppliedMode::new(
        IMX477_BIN2X2.mode,
        Crop {
            x: 0,
            y: 0,
            width: 3000,
            height: 2000,
        },
    );
    assert_eq!(
        compare(&asked, &metadata(10_000, 2.0), &odd_crop, T477),
        vec![]
    );
}

#[test]
fn bit_depth_is_part_of_the_mode() {
    let asked = requested(IMX477_FULL, 10_000, 2.0);
    let ten_bits = SensorMode {
        bit_depth: 10,
        ..IMX477_FULL.mode
    };
    assert_eq!(
        compare(
            &asked,
            &metadata(10_000, 2.0),
            &AppliedMode::new(ten_bits, FULL_CROP),
            T477
        ),
        vec![Mismatch::Mode {
            requested: IMX477_FULL.mode,
            applied: ten_bits,
        }]
    );
}

#[test]
fn exposure_tolerance_is_absolute_for_short_exposures() {
    let applied = AppliedMode::new(IMX477_FULL.mode, FULL_CROP);
    let asked = requested(IMX477_FULL, 1000, 1.0);
    let at = |us| compare(&asked, &metadata(us, 1.0), &applied, T477);
    assert_eq!(at(1000 + T477.exposure_us), vec![]);
    assert_eq!(at(1000 - T477.exposure_us), vec![]);
    assert_eq!(
        at(1000 + T477.exposure_us + 1),
        vec![Mismatch::Exposure {
            requested_us: 1000,
            applied_us: 1101,
        }]
    );
    assert_eq!(at(1000 - T477.exposure_us - 1).len(), 1);
}

#[test]
fn exposure_tolerance_is_relative_for_long_exposures() {
    let applied = AppliedMode::new(IMX477_FULL.mode, FULL_CROP);
    let asked = requested(IMX477_FULL, 2_000_000, 1.0);
    let at = |us| compare(&asked, &metadata(us, 1.0), &applied, T477);
    assert_eq!(at(2_020_000), vec![]);
    assert_eq!(at(1_980_000), vec![]);
    assert_eq!(at(2_020_001).len(), 1);
    assert_eq!(at(1_979_999).len(), 1);
}

#[test]
fn gain_tolerance_covers_one_gain_code_at_the_maximum() {
    // The two highest IMX477 gain codes, 977 and 978, give 1024 / 47 and 1024 / 46. A request
    // just below the top gain is truncated to code 977: the widest gap one code step makes.
    let code_977 = 1024.0_f32 / 47.0;
    let code_978 = 1024.0_f32 / 46.0;
    let asked_gain = code_978 * 0.9999;
    assert!(f64::from(asked_gain - code_977) <= f64::from(asked_gain) * T477.gain_rel);

    let applied = AppliedMode::new(IMX477_FULL.mode, FULL_CROP);
    let asked = requested(IMX477_FULL, 10_000, asked_gain);
    assert_eq!(
        compare(&asked, &metadata(10_000, code_977), &applied, T477),
        vec![]
    );
}

#[test]
fn gain_beyond_tolerance_is_reported() {
    let applied = AppliedMode::new(IMX477_FULL.mode, FULL_CROP);
    let asked = requested(IMX477_FULL, 10_000, 16.0);
    assert_eq!(
        compare(&asked, &metadata(10_000, 16.3), &applied, T477),
        vec![]
    );
    assert_eq!(
        compare(&asked, &metadata(10_000, 15.5), &applied, T477),
        vec![Mismatch::Gain {
            requested: 16.0,
            applied: 15.5,
        }]
    );
    // A request above the sensor's maximum comes back as the maximum: that is not the request.
    let asked = requested(IMX477_FULL, 10_000, 40.0);
    assert_eq!(
        compare(&asked, &metadata(10_000, 22.26), &applied, T477).len(),
        1
    );
}

#[test]
fn frame_durations_leave_room_for_the_sensor_margin() {
    // What the Raspberry Pi IPA adds to an exposure (`frameIntegrationDiff` lines): 22 lines of
    // at most 78 µs on the IMX477, 4 lines of 14.815 µs on the IMX296.
    for (tolerances, sensor_margin_us) in [(&IMX477_TOLERANCES, 22 * 78), (&IMX296_TOLERANCES, 60)]
    {
        for exposure in [1, 10_000, 1_000_000, u32::MAX] {
            let [shortest, longest] = frame_duration_limits_us(exposure, tolerances);
            assert_eq!(shortest, i64::from(exposure));
            assert!(longest - shortest > sensor_margin_us);
        }
    }
}

/// The IMX296 as `cam_helper_imx296.cpp` drives it: the exposure it reports for a request, and
/// the gain it applies.
const IMX296_LINE_US: f64 = 550.0 / 37.125;
const IMX296_OFFSET_US: f64 = 14.26;

fn imx296_exposure(requested_us: u32) -> u32 {
    let lines = ((f64::from(requested_us) - IMX296_OFFSET_US) / IMX296_LINE_US).floor();
    (lines.max(1.0) * IMX296_LINE_US + IMX296_OFFSET_US) as u32
}

fn imx296_gain(requested: f32) -> f32 {
    let code = (200.0 * f64::from(requested).log10()).floor().min(239.0);
    10f64.powf(code / 200.0) as f32
}

#[test]
fn the_imx296_rounding_to_a_line_is_within_its_tolerance() {
    let applied = AppliedMode::new(IMX296_FULL.mode, IMX296_FULL_CROP);
    let t296 = &IMX296_TOLERANCES;
    // Short exposures, where the absolute part holds, at every phase of a line.
    for exposure in (100..400).chain([100_000, 1_000_000, 10_000_000]) {
        let asked = requested(IMX296_FULL, exposure, 2.0);
        let got = imx296_exposure(exposure);
        assert!(got <= exposure, "{exposure}: {got}");
        assert_eq!(
            compare(&asked, &metadata(got, imx296_gain(2.0)), &applied, t296),
            vec![],
            "{exposure} µs applied as {got} µs"
        );
    }
    // Two lines short is not a rounding.
    let asked = requested(IMX296_FULL, 1000, 2.0);
    assert_eq!(
        compare(
            &asked,
            &metadata(1000 - 30, imx296_gain(2.0)),
            &applied,
            t296
        )
        .len(),
        1
    );
}

#[test]
fn the_imx296_gain_code_step_is_within_its_tolerance() {
    let applied = AppliedMode::new(IMX296_FULL.mode, IMX296_FULL_CROP);
    let t296 = &IMX296_TOLERANCES;
    // Just below each code: the widest gap one code step makes, up to the last code.
    for code in 1..=239 {
        let asked_gain = (10f64.powf(f64::from(code) / 200.0) * 0.99999) as f32;
        if asked_gain < 1.0 {
            continue;
        }
        let asked = requested(IMX296_FULL, 100_000, asked_gain);
        let got = imx296_gain(asked_gain);
        assert_eq!(
            compare(&asked, &metadata(100_000, got), &applied, t296),
            vec![],
            "gain {asked_gain} applied as {got}"
        );
    }
    // Above the last code, the request comes back as 15.67: not the request.
    let asked = requested(IMX296_FULL, 100_000, 20.0);
    assert_eq!(
        compare(
            &asked,
            &metadata(100_000, imx296_gain(20.0)),
            &applied,
            t296
        )
        .len(),
        1
    );
}

#[test]
fn wait_bound_grows_with_the_exposure() {
    assert_eq!(frame_wait_bound(0), Duration::from_secs(10));
    assert_eq!(frame_wait_bound(1_000_000), Duration::from_secs(12));
    assert_eq!(
        frame_wait_bound(u32::MAX),
        Duration::from_micros(2 * u64::from(u32::MAX)) + Duration::from_secs(10)
    );
}
