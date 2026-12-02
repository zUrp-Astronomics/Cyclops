// SOURCE: cyclops — 4_Firmware/camview-bench/tests/analysis.rs
// AUTHOR: engineer
// DATE: 2026-10-17 (#151)
// STATUS: active — bench tool, throwaway

//! What the page shows of a raw frame: the unpacking of `R10_CSI2P`, the centre, the contrast
//! stretch, Brenner's sharpness, the views, the BMP; the frames directory; the capture script.

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use cyclops_camview_bench::capture::{self, Config, Settings};
use cyclops_camview_bench::frames::{self, Reader};
use cyclops_camview_bench::raw::{self, Frame};

/// Packs 10-bit values, row by row, as `R10_CSI2P`, each line padded to `stride`.
fn pack(
    width: usize,
    height: usize,
    stride: usize,
    value: impl Fn(usize, usize) -> u16,
) -> Vec<u8> {
    let mut out = vec![0u8; stride * height];
    for y in 0..height {
        for x in 0..width {
            let v = value(x, y);
            assert!(v < 1024);
            let group = y * stride + (x / 4) * 5;
            out[group + x % 4] = (v >> 2) as u8;
            out[group + 4] |= ((v & 3) as u8) << (2 * (x % 4));
        }
    }
    out
}

fn temp_dir(name: &str) -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let dir = std::env::temp_dir().join(format!(
        "camview-bench-{name}-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn unpacks_r10_csi2p_with_its_stride() {
    // 8 pixels, a stride of 16 bytes (10 packed, 6 of padding), 3 lines.
    let value = |x: usize, y: usize| ((x * 131 + y * 517) % 1024) as u16;
    let data = pack(8, 3, 16, value);
    let frame = Frame::new(8, 3, data).unwrap();
    assert_eq!(frame.stride, 16);
    for y in 0..3 {
        for x in 0..8 {
            assert_eq!(frame.value(x, y), value(x, y), "pixel ({x}, {y})");
            assert_eq!(frame.high(x, y), (value(x, y) >> 2) as u8);
        }
    }
    // The IMX296: 1456 pixels, 1820 bytes packed, 1824 a line in cam's files.
    assert_eq!(raw::packed_bytes(1456), 1820);
    let frame = Frame::new(1456, 1088, vec![0; 1824 * 1088]).unwrap();
    assert_eq!(frame.stride, 1824);
    // A size that is not lines of a packed line is refused.
    assert!(Frame::new(8, 3, vec![0; 3 * 9]).is_err());
    assert!(Frame::new(8, 3, vec![0; 3 * 16 + 1]).is_err());
}

#[test]
fn the_centre_is_480_by_360_in_the_middle() {
    let frame = Frame::new(1456, 1088, vec![0; 1824 * 1088]).unwrap();
    assert_eq!(frame.centre(), (488, 364, 480, 360));
    let small = Frame::new(64, 48, vec![0; 80 * 48]).unwrap();
    assert_eq!(small.centre(), (0, 0, 64, 48));
}

#[test]
fn brenner_on_the_sensors_values() {
    // Uniform: 0.
    let frame = Frame::new(64, 48, pack(64, 48, 80, |_, _| 513)).unwrap();
    assert_eq!(raw::brenner(&frame), 0.0);
    // Columns alternating 2 by 2 between 100 and 103: every (I(x+2) − I(x))² is 9 — a
    // difference only the 2 low bits carry (100 and 103 have the same 8 high bits).
    let frame = Frame::new(
        64,
        48,
        pack(64, 48, 80, |x, _| if (x / 2) % 2 == 0 { 100 } else { 103 }),
    )
    .unwrap();
    assert_eq!(raw::brenner(&frame), 9.0);
    // Sharper edges, larger value.
    let soft = Frame::new(64, 48, pack(64, 48, 80, |x, _| (x * 4) as u16)).unwrap();
    let hard = Frame::new(
        64,
        48,
        pack(64, 48, 80, |x, _| if x < 32 { 0 } else { 1000 }),
    )
    .unwrap();
    assert!(raw::brenner(&hard) > raw::brenner(&soft));
    // On the centre only: what lies outside it does not count.
    let outside = Frame::new(
        1456,
        1088,
        pack(1456, 1088, 1824, |x, y| {
            if x < 400 || y < 300 {
                (x % 7 * 100) as u16
            } else {
                200
            }
        }),
    )
    .unwrap();
    assert_eq!(raw::brenner(&outside), 0.0);
}

#[test]
fn stretch_between_the_percentiles() {
    // 1000 pixels: 4 at 0, 992 from 10 to 133, 4 at 255 — the extremes cut.
    let mut histogram = [0u64; 256];
    histogram[0] = 4;
    histogram[10..134].fill(8);
    histogram[255] = 4;
    assert_eq!(histogram.iter().sum::<u64>(), 1000);
    assert_eq!(raw::stretch(&histogram), (10, 133));
    assert_eq!(raw::apply(10, (10, 133)), 0);
    assert_eq!(raw::apply(133, (10, 133)), 255);
    assert_eq!(raw::apply(0, (10, 133)), 0);
    assert_eq!(raw::apply(255, (10, 133)), 255);
    // A uniform area keeps a range.
    let mut flat = [0u64; 256];
    flat[77] = 100;
    assert_eq!(raw::stretch(&flat), (77, 78));
    flat[77] = 0;
    flat[255] = 100;
    assert_eq!(raw::stretch(&flat), (254, 255));
}

#[test]
fn views_and_bmp() {
    // A dim frame (8 high bits from 20 to 35) with a bright square in its middle.
    let frame = Frame::new(
        64,
        48,
        pack(64, 48, 96, |x, y| {
            if (28..36).contains(&x) && (20..28).contains(&y) {
                1000
            } else {
                ((x + y) % 16 + 20) as u16 * 4
            }
        }),
    )
    .unwrap();
    let full = raw::full_view(&frame);
    assert_eq!((full.width, full.height), (32, 24));
    assert_eq!(full.pixels.len(), 32 * 24);
    assert!(
        full.stretch.0 >= 20 && full.stretch.1 <= 250,
        "stretch {:?}",
        full.stretch
    );
    assert_eq!(full.pixels[12 * 32 + 15], 255, "the square is white");
    let centre = raw::centre_view(&frame);
    assert_eq!((centre.width, centre.height), (64, 48));
    assert_eq!(centre.pixels[24 * 64 + 30], 255);

    let bmp = raw::bmp(&full);
    let u32_at = |at: usize| u32::from_le_bytes(bmp[at..at + 4].try_into().unwrap());
    assert_eq!(&bmp[..2], b"BM");
    assert_eq!(u32_at(2) as usize, bmp.len());
    assert_eq!(u32_at(10), 14 + 40 + 1024);
    assert_eq!(u32_at(18), 32);
    assert_eq!(u32_at(22), 24);
    assert_eq!(u16::from_le_bytes([bmp[28], bmp[29]]), 8);
    assert_eq!(bmp.len(), 14 + 40 + 1024 + 32 * 24);
    // Bottom-up: the first row of the file is the view's last.
    assert_eq!(&bmp[1078..1078 + 32], &full.pixels[23 * 32..24 * 32]);
    // A width that is not a multiple of 4 is padded.
    let odd = raw::View {
        width: 5,
        height: 2,
        pixels: vec![9; 10],
        stretch: (0, 1),
    };
    assert_eq!(raw::bmp(&odd).len(), 1078 + 8 * 2);

    // The IMX296's views.
    let frame = Frame::new(1456, 1088, vec![0x40; 1824 * 1088]).unwrap();
    let analysis = raw::analyse(&frame);
    assert_eq!(analysis.full.len(), 1078 + 728 * 544);
    assert_eq!(analysis.centre.len(), 1078 + 480 * 360);
}

#[test]
fn reads_the_newest_complete_frame_and_deletes_the_older() {
    let dir = temp_dir("frames");
    let name = |n: u64| dir.join(format!("frame-cam0-stream0-{n:06}.bin"));
    assert_eq!(frames::sequence("frame-cam0-stream0-000042.bin"), Some(42));
    assert_eq!(frames::sequence("frame-7.bin"), Some(7));
    assert_eq!(frames::sequence("script.yaml"), None);
    assert_eq!(frames::sequence("frame-cam0-stream.bin"), None);

    let mut reader = Reader::default();
    // One file, maybe being written: its size is not known yet.
    fs::write(name(0), [0u8; 100]).unwrap();
    assert_eq!(reader.next(&dir).unwrap(), None);
    // A successor: the first was whole; the second, shorter, is being written.
    fs::write(name(1), [1u8; 40]).unwrap();
    let (sequence, bytes) = reader.next(&dir).unwrap().unwrap();
    assert_eq!(reader.frame_size, Some(100));
    assert_eq!((sequence, bytes.len()), (0, 100));
    assert!(!name(0).exists(), "read, then deleted");
    assert!(name(1).exists(), "being written: kept");
    assert_eq!(reader.next(&dir).unwrap(), None);
    // Three more, whole: the newest is read, the older deleted.
    for n in 1..4 {
        fs::write(name(n), [n as u8; 100]).unwrap();
    }
    let (sequence, bytes) = reader.next(&dir).unwrap().unwrap();
    assert_eq!((sequence, bytes[0]), (3, 3));
    assert_eq!(frames::list(&dir).unwrap(), Vec::new());
    assert_eq!(reader.newest_seen, Some(3));
    // Clearing leaves the other files.
    fs::write(name(9), [0u8; 10]).unwrap();
    fs::write(dir.join("script.yaml"), "x").unwrap();
    frames::clear(&dir).unwrap();
    assert!(!name(9).exists());
    assert!(dir.join("script.yaml").exists());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn the_capture_script_bounds_the_sensor_and_turns_the_auto_exposure_off() {
    let script = capture::script(Settings::DEFAULT);
    for line in [
        "frames:",
        "  - 0:",
        "      AeEnable: false",
        "      ExposureTimeMode: 1",
        "      AnalogueGainMode: 1",
        "      ExposureTime: 30000",
        "      AnalogueGain: 3.55",
        "      FrameDurationLimits: [1000000, 1000000]",
    ] {
        assert!(
            script.lines().any(|l| l == line),
            "no line '{line}' in:\n{script}"
        );
    }
    assert!(Settings::new(0, 3.55).is_err());
    assert!(Settings::new(1_000_001, 3.55).is_err());
    assert!(Settings::new(30_000, 0.5).is_err());
    assert!(Settings::new(30_000, f64::NAN).is_err());
    assert!(Settings::new(1_000_000, 16.0).is_ok());

    assert_eq!(
        Config::size_of("role=raw,width=1456,height=1088,pixelformat=R10_CSI2P"),
        Ok((1456, 1088))
    );
    assert!(Config::size_of("role=raw,pixelformat=R10_CSI2P").is_err());
    let config = Config {
        cam: "/usr/bin/cam".into(),
        camera: "1".into(),
        stream: "role=raw,width=1456,height=1088,pixelformat=R10_CSI2P".into(),
        width: 1456,
        height: 1088,
        frames_dir: "/dev/shm/camview-bench".into(),
        metadata: true,
    };
    assert_eq!(
        config.cam_args(),
        [
            "--camera=1",
            "--capture",
            "--metadata",
            "--stream=role=raw,width=1456,height=1088,pixelformat=R10_CSI2P",
            "--script=/dev/shm/camview-bench/script.yaml",
            "--file=/dev/shm/camview-bench/frame-#.bin",
        ]
    );
    // Without the metadata (--no-cam-metadata, or a cam that refuses it).
    let config = Config {
        metadata: false,
        ..config
    };
    assert!(!config.cam_args().iter().any(|a| a == "--metadata"));
    assert_eq!(
        Config::pixel_format_of("role=raw,width=1456,height=1088,pixelformat=R10_CSI2P").as_deref(),
        Some("R10_CSI2P")
    );
    assert_eq!(Config::pixel_format_of("role=raw,width=8,height=8"), None);
    // The pause before cam starts again.
    let pauses: Vec<u64> = (1..8).map(|n| capture::pause(n).as_secs()).collect();
    assert_eq!(pauses, [5, 10, 20, 40, 60, 60, 60]);
}
