// SOURCE: cyclops — 4_Firmware/capture/tests/frame_file.rs
// AUTHOR: engineer
// DATE: 2026-10-11
// STATUS: active

//! The frame file: what is written reads back identical, and anything else is refused.

use std::fs;
use std::path::PathBuf;

use cyclops_capture::frame_file::{
    self, EXTENSION, FormatError, FrameHeader, MAGIC, MAX_HEADER_BYTES,
};
use cyclops_capture::settings::{
    AppliedMode, Binning, Crop, FrameMetadata, IMX477_BIN2X2, ModeRequest, Requested, SensorMode,
};

/// A 2×2 binned IMX477 frame, header as the camera code fills it: 2028 pixels of 12 bits packed
/// in CSI-2 fashion take 3042 bytes, padded by libcamera to a stride of 3072.
fn header(height: u32) -> FrameHeader {
    FrameHeader {
        camera_model: "imx477".into(),
        camera_id: "/base/soc/i2c0mux/i2c@1/imx477@1a".into(),
        libcamera_version: "v0.7.2+rpt20260817".into(),
        frame_index: 2,
        frame_sequence: 41,
        pixel_format: "SRGGB12_CSI2P".into(),
        width: 2028,
        height,
        stride: 3072,
        data_bytes: 3072 * u64::from(height),
        requested: Requested {
            mode: IMX477_BIN2X2,
            exposure_us: 1_500_000,
            analogue_gain: 7.3,
        },
        metadata: FrameMetadata {
            sensor_timestamp_ns: 4_271_828_182_845,
            exposure_us: 1_499_987,
            analogue_gain: 7.2953,
        },
        applied_mode: AppliedMode {
            mode: SensorMode {
                width: 2028,
                height: 1520,
                bit_depth: 12,
            },
            analog_crop: Crop {
                x: 8,
                y: 16,
                width: 4056,
                height: 3040,
            },
            binning: Some(Binning { x: 2, y: 2 }),
        },
    }
}

/// A small frame keeps the tests fast; the format does not care about the height.
const HEIGHT: u32 = 4;

fn data(header: &FrameHeader) -> Vec<u8> {
    (0..header.data_bytes)
        .map(|i| (i * 7 % 251) as u8)
        .collect()
}

fn file_bytes(header: &FrameHeader, data: &[u8]) -> Vec<u8> {
    let mut bytes = header.encode().unwrap().into_bytes();
    bytes.extend_from_slice(data);
    bytes
}

fn scratch_dir(test: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("frame_file-{test}"));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn a_frame_reads_back_identical() {
    let header = header(HEIGHT);
    let data = data(&header);
    let bytes = file_bytes(&header, &data);
    let (read, payload) = frame_file::parse(&bytes).unwrap();
    assert_eq!(read, header);
    assert_eq!(payload, &data[..]);
}

#[test]
fn unknown_binning_round_trips_as_none() {
    let mut header = header(HEIGHT);
    header.applied_mode.binning = None;
    header.requested.mode = ModeRequest {
        mode: header.requested.mode.mode,
        expected_binning: None,
    };
    let data = data(&header);
    let text = header.encode().unwrap();
    assert!(text.contains("\napplied_binning=none\n"));
    assert!(text.contains("\nrequested_binning=none\n"));
    let (read, _) = frame_file::parse(&file_bytes(&header, &data)).unwrap();
    assert_eq!(read, header);
}

#[test]
fn header_is_the_documented_text() {
    let text = header(HEIGHT).encode().unwrap();
    let expected = format!(
        "{MAGIC}
camera_model=imx477
camera_id=/base/soc/i2c0mux/i2c@1/imx477@1a
libcamera_version=v0.7.2+rpt20260817
frame_index=2
frame_sequence=41
sensor_timestamp_ns=4271828182845
pixel_format=SRGGB12_CSI2P
width=2028
height=4
stride=3072
data_bytes=12288
requested_mode=2028x1520:12
requested_binning=2x2
requested_exposure_us=1500000
requested_analogue_gain=7.3
applied_mode=2028x1520:12
applied_analog_crop=8,16,4056x3040
applied_binning=2x2
applied_exposure_us=1499987
applied_analogue_gain=7.2953

"
    );
    assert_eq!(text, expected);
    assert!(text.len() < MAX_HEADER_BYTES);
}

#[test]
fn save_writes_a_complete_file_and_never_overwrites() {
    let dir = scratch_dir("save");
    let header = header(HEIGHT);
    let data = data(&header);

    let path = frame_file::save(&dir, &header, &data).unwrap();
    assert_eq!(path, dir.join(header.file_name()));
    assert_eq!(
        header.file_name(),
        format!("2028x1520-12bit-f002-t4271828182845.{EXTENSION}")
    );
    assert_eq!(
        frame_file::read_file(&path).unwrap(),
        (header.clone(), data.clone())
    );
    // Nothing is left behind but the frame itself.
    let entries: Vec<_> = fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    assert_eq!(entries, vec![path.clone()]);

    match frame_file::save(&dir, &header, &data) {
        Err(FormatError::Exists(existing)) => assert_eq!(existing, path),
        other => panic!("second save gave {other:?}"),
    }
    assert_eq!(frame_file::read_file(&path).unwrap().1, data);
}

#[test]
fn save_refuses_data_that_does_not_match_the_header() {
    let dir = scratch_dir("mismatch");
    let header = header(HEIGHT);
    let mut data = data(&header);
    data.pop();
    match frame_file::save(&dir, &header, &data) {
        Err(FormatError::DataLength { declared, actual }) => {
            assert_eq!((declared, actual), (12288, 12287));
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 0);
}

#[test]
fn reading_a_missing_file_names_it() {
    let path = scratch_dir("missing").join("absent.cyraw");
    match frame_file::read_file(&path) {
        Err(FormatError::Io { path: named, .. }) => assert_eq!(named, path),
        other => panic!("{other:?}"),
    }
}

#[test]
fn header_values_that_would_break_lines_are_refused() {
    for field in ["model", "id", "version", "format"] {
        for bad in ["", "two\nlines", "carriage\rreturn"] {
            let mut header = header(HEIGHT);
            let target = match field {
                "model" => &mut header.camera_model,
                "id" => &mut header.camera_id,
                "version" => &mut header.libcamera_version,
                _ => &mut header.pixel_format,
            };
            *target = bad.to_string();
            assert!(
                matches!(header.encode(), Err(FormatError::Unwritable { .. })),
                "{field} = {bad:?}"
            );
        }
    }
    let mut header = header(HEIGHT);
    header.metadata.analogue_gain = f32::NAN;
    assert!(matches!(header.encode(), Err(FormatError::BadValue { .. })));
}

#[test]
fn a_header_declaring_less_than_its_geometry_is_refused() {
    let mut header = header(HEIGHT);
    header.data_bytes -= 1;
    assert!(matches!(
        header.encode(),
        Err(FormatError::ShortFrame {
            data_bytes: 12287,
            needed: 12288
        })
    ));
}

/// Parses `bytes` after replacing, in the header of a valid frame, `from` with `to`.
fn parse_edited(from: &str, to: &str) -> Result<(), FormatError> {
    let header = header(HEIGHT);
    let data = data(&header);
    let text = header.encode().unwrap();
    assert!(text.contains(from), "{from:?} is not in the header");
    let mut bytes = text.replacen(from, to, 1).into_bytes();
    bytes.extend_from_slice(&data);
    frame_file::parse(&bytes).map(|_| ())
}

#[test]
fn malformed_headers_are_refused() {
    assert!(matches!(
        parse_edited(MAGIC, "CYCLOPS-RAW 2"),
        Err(FormatError::BadMagic(_))
    ));
    assert!(matches!(
        parse_edited("width=2028\n", "width 2028\n"),
        Err(FormatError::BadLine(_))
    ));
    assert!(matches!(
        parse_edited("width=2028\n", "width=2028\nwidth=2028\n"),
        Err(FormatError::DuplicateKey(key)) if key == "width"
    ));
    assert!(matches!(
        parse_edited("width=2028\n", "width=2028\niso=800\n"),
        Err(FormatError::UnknownKey(key)) if key == "iso"
    ));
    assert!(matches!(
        parse_edited("stride=3072\n", ""),
        Err(FormatError::MissingKey("stride"))
    ));
    assert!(matches!(
        parse_edited("frame_index=2\n", "frame_index=-2\n"),
        Err(FormatError::BadValue {
            key: "frame_index",
            ..
        })
    ));
    assert!(matches!(
        parse_edited(
            "applied_analogue_gain=7.2953\n",
            "applied_analogue_gain=inf\n"
        ),
        Err(FormatError::BadValue {
            key: "applied_analogue_gain",
            ..
        })
    ));
    assert!(matches!(
        parse_edited("applied_binning=2x2\n", "applied_binning=2\n"),
        Err(FormatError::BadValue {
            key: "applied_binning",
            ..
        })
    ));
    assert!(matches!(
        parse_edited("camera_model=imx477\n", "camera_model=\n"),
        Err(FormatError::BadValue {
            key: "camera_model",
            ..
        })
    ));
    assert!(matches!(
        parse_edited("data_bytes=12288\n", "data_bytes=12000\n"),
        Err(FormatError::ShortFrame { .. })
    ));
}

#[test]
fn payload_must_be_exactly_the_declared_length() {
    let header = header(HEIGHT);
    let data = data(&header);
    let mut bytes = file_bytes(&header, &data);
    bytes.push(0);
    assert!(matches!(
        frame_file::parse(&bytes),
        Err(FormatError::DataLength {
            declared: 12288,
            actual: 12289
        })
    ));
    bytes.truncate(bytes.len() - 2);
    assert!(matches!(
        frame_file::parse(&bytes),
        Err(FormatError::DataLength {
            declared: 12288,
            actual: 12287
        })
    ));
}

#[test]
fn a_file_without_a_header_end_is_refused_without_reading_it_all() {
    let mut bytes = MAGIC.as_bytes().to_vec();
    bytes.push(b'\n');
    bytes.extend(std::iter::repeat_n(b'a', MAX_HEADER_BYTES * 4));
    // A header end beyond the bound does not count.
    bytes.extend_from_slice(b"\n\n");
    assert!(matches!(
        frame_file::parse(&bytes),
        Err(FormatError::NoHeaderEnd)
    ));
    assert!(matches!(
        frame_file::parse(b""),
        Err(FormatError::NoHeaderEnd)
    ));
}

#[test]
fn a_header_that_is_not_text_is_refused() {
    let mut bytes = b"CYCLOPS-RAW 1\ncamera_model=\xff\n\n".to_vec();
    bytes.extend_from_slice(&[0; 4]);
    assert!(matches!(
        frame_file::parse(&bytes),
        Err(FormatError::NotUtf8)
    ));
}
