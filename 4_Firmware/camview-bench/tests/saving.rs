//! What decides a saving, without a camera: `cam`'s lines read, the header of a saved frame
//! (from them, or without them), the floor, the browser's time, the site kept.

use std::fs;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use cyclops_camview_bench::camlog::{CamReport, KEPT};
use cyclops_camview_bench::capture::Settings;
use cyclops_camview_bench::clock::{Clock, Source};
use cyclops_camview_bench::hub::{Geometry, RawFrame};
use cyclops_camview_bench::save;
use cyclops_camview_bench::sky::Site;
use cyclops_capture::frame_file;

fn report_of(stdout: &[&str], stderr: &[&str]) -> CamReport {
    let mut report = CamReport::default();
    for line in stdout {
        report.stdout_line(line);
    }
    for line in stderr {
        report.stderr_line(line);
    }
    report
}

#[test]
fn reads_cams_lines() {
    let report = report_of(
        &[
            "Using camera /base/soc/i2c0mux/i2c@1/imx296@1a as cam0",
            "3493.125000 (1.00 fps) cam0-stream0 seq: 000012 bytesused: 1984512",
            "\tExposureTime = 29994",
            "\tAnalogueGain = 3.548387",
            "\tSensorTimestamp = 3493124000000",
            "\tFrameDuration = 1000000",
            "3494.125000 (1.00 fps) cam0-stream0 seq: 000013 bytesused: 1984512",
            "a line of another shape",
            "\tAnalogueGain = nonsense",
        ],
        &[
            "[0:00:00.123] [1] INFO Camera camera_manager.cpp:340 libcamera v0.7.2+rpt20261009",
            "[0:00:00.200] [1] INFO RPI pisp.cpp:720 libcamera v9 is not the version",
        ],
    );
    assert_eq!(
        report.camera_id.as_deref(),
        Some("/base/soc/i2c0mux/i2c@1/imx296@1a")
    );
    assert_eq!(report.camera_model().as_deref(), Some("imx296"));
    assert_eq!(
        report.libcamera_version.as_deref(),
        Some("v0.7.2+rpt20261009")
    );
    assert!(!report.metadata_refused);
    let twelve = report.frame(12).unwrap();
    assert_eq!(twelve.exposure_us, Some(29_994));
    assert_eq!(twelve.analogue_gain, Some(3.548_387));
    assert_eq!(
        twelve.timestamp_ns(),
        Some((3_493_124_000_000, "SensorTimestamp"))
    );
    assert_eq!(twelve.buffer_timestamp_ns, Some(3_493_125_000_000));
    // Without its metadata: the buffer's timestamp, nothing else.
    let thirteen = report.frame(13).unwrap();
    assert_eq!(thirteen.exposure_us, None);
    assert_eq!(thirteen.analogue_gain, None);
    assert_eq!(
        thirteen.timestamp_ns(),
        Some((3_494_125_000_000, "cam's buffer timestamp"))
    );
    assert_eq!(report.frame(14), None);

    // The last KEPT frames only.
    let mut report = CamReport::default();
    for n in 0..KEPT as u64 + 5 {
        report.stdout_line(&format!(
            "{n}.000000 (1.00 fps) cam0-stream0 seq: {n:06} bytesused: 1"
        ));
    }
    assert_eq!(report.frames.len(), KEPT);
    assert!(report.frame(4).is_none() && report.frame(5).is_some());

    // A cam that refuses --metadata, and not its usage, which lists it.
    assert!(report_of(&[], &["Invalid option --metadata"]).metadata_refused);
    assert!(report_of(&[], &["cam: unrecognized option '--metadata'"]).metadata_refused);
    assert!(
        !report_of(
            &[],
            &["      --metadata                            Print the metadata for completed requests"]
        )
        .metadata_refused
    );
}

fn frame(bytes: Vec<u8>, sequence: u64, report: CamReport) -> RawFrame {
    RawFrame {
        id: 7,
        sequence,
        at: Instant::now(),
        settings: Settings::new(30_000, 3.55).unwrap(),
        bytes: Arc::new(bytes),
        report: Arc::new(Mutex::new(report)),
    }
}

const IMX296: fn() -> Geometry = || Geometry {
    width: 1456,
    height: 1088,
    pixel_format: "R10_CSI2P".to_string(),
};

#[test]
fn the_header_of_a_saved_frame_reads_back() {
    let dir = std::env::temp_dir().join(format!("camview-bench-header-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    assert_eq!(IMX296().bit_depth(), 10);
    assert_eq!(
        Geometry {
            pixel_format: "SRGGB12_CSI2P".into(),
            ..IMX296()
        }
        .bit_depth(),
        12
    );

    // With cam's metadata: the applied settings and the sensor's timestamp are cam's.
    let report = report_of(
        &[
            "Using camera /base/soc/i2c0mux/i2c@1/imx296@1a as cam0",
            "3493.125000 (1.00 fps) cam0-stream0 seq: 000012 bytesused: 1984512",
            "\tExposureTime = 29994",
            "\tAnalogueGain = 3.548387",
            "\tSensorTimestamp = 3493124000000",
        ],
        &["INFO libcamera v0.7.2+rpt20261009"],
    );
    let raw = frame(vec![3u8; 1824 * 1088], 12, report.clone());
    let (header, assumed) = save::header(&IMX296(), &raw, &report);
    assert_eq!(assumed, ["applied_analog_crop"]);
    assert_eq!(header.metadata.exposure_us, 29_994);
    assert_eq!(header.metadata.analogue_gain, 3.548_387);
    assert_eq!(header.metadata.sensor_timestamp_ns, 3_493_124_000_000);
    assert_eq!(header.requested.exposure_us, 30_000);
    assert_eq!(header.requested.analogue_gain, 3.55);
    assert_eq!((header.stride, header.data_bytes), (1824, 1824 * 1088));
    assert_eq!(header.frame_sequence, 12);
    assert_eq!(header.applied_mode.mode.to_string(), "1456x1088:10");
    assert_eq!(
        header
            .applied_mode
            .binning
            .map(|b| b.to_string())
            .as_deref(),
        Some("1x1")
    );
    let path = frame_file::save(&dir, &header, &raw.bytes).unwrap();
    assert_eq!(
        path.file_name().unwrap().to_str().unwrap(),
        "1456x1088-10bit-f012-t3493124000000.cyraw"
    );
    let (back, data) = frame_file::read_file(&path).unwrap();
    assert_eq!(back, header);
    assert_eq!(data, *raw.bytes);

    // Without it: what was asked, the names unknown, the timestamp 0 — each listed.
    let raw = frame(vec![3u8; 1824 * 1088], 3, CamReport::default());
    let (header, assumed) = save::header(&IMX296(), &raw, &CamReport::default());
    assert_eq!(
        assumed,
        [
            "sensor_timestamp_ns",
            "applied_exposure_us",
            "applied_analogue_gain",
            "camera_model",
            "camera_id",
            "libcamera_version",
            "applied_analog_crop"
        ]
    );
    assert_eq!(header.metadata.exposure_us, 30_000);
    assert_eq!(header.metadata.analogue_gain, 3.55);
    assert_eq!(header.metadata.sensor_timestamp_ns, 0);
    assert_eq!(header.camera_model, "unknown");
    let path = frame_file::save(&dir, &header, &raw.bytes).unwrap();
    assert_eq!(frame_file::read_file(&path).unwrap().0, header);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn the_floor() {
    let floor = 100_000_000;
    let frame = 1824 * 1088 + save::SIDE_BYTES;
    assert!(save::check_floor(500_000_000, frame, floor).is_ok());
    assert!(save::check_floor(floor + frame, frame, floor).is_ok());
    let refused = save::check_floor(floor + frame - 1, frame, floor).unwrap_err();
    assert!(refused.contains("under the floor of 100.0 MB"), "{refused}");
    assert!(save::check_floor(50_000_000, frame, floor).is_err());
    assert!(save::check_floor(0, 0, 0).is_ok());
    // A real filesystem has a free space.
    assert!(save::free_bytes(&std::env::temp_dir()).unwrap() > 0);
    assert_eq!(save::DEFAULT_FLOOR_MB, 100);
    assert_eq!(save::DEFAULT_DIR, "/data/camview");
}

#[test]
fn the_browsers_time() {
    let now = 1_793_000_000_000;
    // Unknown before a browser's time.
    let clock = Clock::default();
    assert_eq!(clock.now_ms(), None);
    assert_eq!(
        save::altaz_missing(false, None),
        Some("the time and the site")
    );
    assert_eq!(save::altaz_missing(true, None), Some("the site"));
    let site = Site::new(1.0, 2.0).ok();
    assert_eq!(save::altaz_missing(false, site), Some("the time"));
    assert_eq!(save::altaz_missing(true, site), None);

    // Within 2 s: the Pi's clock kept, nothing set.
    let mut clock = Clock::default();
    let said = clock.take_browser_time(now + 1500, now, true, |_| panic!("not to be set"));
    assert_eq!(clock.source, Some(Source::PiClock));
    assert_eq!(clock.offset_ms, 0);
    assert!(said.contains("kept"), "{said}");

    // Off, allowed to set it, and it is set: no offset.
    let mut clock = Clock::default();
    let mut set_to = None;
    let said = clock.take_browser_time(now + 600_000, now, true, |ms| {
        set_to = Some(ms);
        Ok(())
    });
    assert_eq!(set_to, Some(now + 600_000));
    assert_eq!(clock.source, Some(Source::SetFromBrowser));
    assert_eq!(clock.offset_ms, 0);
    assert!(
        said.contains("set from the browser's (it was 600.0 s off)"),
        "{said}"
    );

    // Off, and the setting refused: the browser's time kept beside the Pi's clock.
    let mut clock = Clock::default();
    let said = clock.take_browser_time(now - 60_000, now, true, |_| Err("EPERM".to_string()));
    assert_eq!(clock.source, Some(Source::BrowserOffset));
    assert_eq!(clock.offset_ms, -60_000);
    assert!(said.contains("EPERM"), "{said}");
    let known = clock.now_ms().unwrap();
    let pc = cyclops_camview_bench::clock::system_ms();
    assert!((known - (pc - 60_000)).abs() < 1000);

    // Off, without --set-clock: never set.
    let mut clock = Clock::default();
    let said = clock.take_browser_time(now + 10_000, now, false, |_| panic!("not to be set"));
    assert_eq!(clock.offset_ms, 10_000);
    assert!(said.contains("--set-clock not given"), "{said}");
}

#[test]
fn the_site_is_kept() {
    let dir = std::env::temp_dir().join(format!("camview-bench-site-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let file = dir.join("deep").join("site.txt");
    assert_eq!(save::read_site(&file), None);
    let site = Site::new(-33.87, 151.21).unwrap();
    save::write_site(&file, site).unwrap();
    assert_eq!(save::read_site(&file), Some(site));
    fs::write(&file, "lat_deg=95\nlon_deg=0\n").unwrap();
    assert_eq!(save::read_site(&file), None, "out of bounds");
    let _ = fs::remove_dir_all(&dir);
}
