//! The star lists of `cyclops-solve` (`synth --list`, `solve --list`), run as a reader would run
//! them, on the committed test database, and read back as the format of README.md ("Star lists")
//! says, without the library's writer:
//!
//! - the truth of a synthetic frame is the stars the projection renders, and no other, at the
//!   frame's pixels of `7_Docs/contrat-camera-solveur.md` § 4.5 — the projection's own pixels for
//!   a monochrome frame, `2 c + 1/2` of a superpixel's for a Bayer frame;
//! - the extraction is the stars tetra3's extraction finds in the frame, as many as the `stars=`
//!   `solve` prints for it, at the same frame pixels;
//! - the two agree, star for star, to a fraction of a pixel.
//!
//! The pixel expectations are written here by hand, not through `star_list::to_frame`: a list
//! moved by half a pixel, or turned upside down, fails here.

mod common;

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use cyclops_capture::frame_file;
use cyclops_solve::image::Image;
use cyclops_solve::synthetic::{self, Pointing, Rendering};
use cyclops_stardb::test_base_path;

/// Orion near the equator, the pointing of the program's test, turned by 10°.
const ORION: Pointing = Pointing {
    ra_deg: 83.8,
    dec_deg: -1.2,
    roll_deg: 10.0,
};

/// The frames of the tests: the monochrome IMX296's only mode, at a field of the test
/// database's band (its 16 mm lens's 17.84° is not), and the IMX477's 2×2 binned Bayer mode.
struct Geometry {
    sensor: &'static str,
    mode: &'static str,
    fov: &'static str,
    frame: (u32, u32),
    bayer: bool,
}

const IMX296: Geometry = Geometry {
    sensor: "imx296",
    mode: "full",
    fov: "22",
    frame: (1456, 1088),
    bayer: false,
};

const IMX477: Geometry = Geometry {
    sensor: "imx477",
    mode: "bin2x2",
    fov: "22.2",
    frame: (2028, 1520),
    bayer: true,
};

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_cyclops-solve"))
        .args(args)
        .output()
        .expect("cyclops-solve runs")
}

fn stdout(output: &Output) -> String {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout.clone()).unwrap()
}

fn field<'a>(line: &'a str, key: &str) -> &'a str {
    line.split(' ')
        .find_map(|part| part.strip_prefix(key)?.strip_prefix('='))
        .unwrap_or_else(|| panic!("no {key} in `{line}`"))
}

/// A star list read as README.md writes its format: the first line, `# key=value` lines, then
/// one line per star, its columns separated by one space.
struct List {
    header: BTreeMap<String, String>,
    rows: Vec<Vec<f64>>,
}

impl List {
    fn read(path: &Path) -> List {
        let text = fs::read_to_string(path).unwrap();
        let mut lines = text.lines();
        assert_eq!(lines.next(), Some("# cyclops-solve star list 1"));
        let mut header = BTreeMap::new();
        let mut rows: Vec<Vec<f64>> = Vec::new();
        for line in lines {
            if let Some(entry) = line.strip_prefix("# ") {
                assert!(rows.is_empty(), "a header line after a star: `{line}`");
                let (key, value) = entry.split_once('=').expect("key=value");
                assert!(!value.contains(' '), "{line}");
                assert!(header.insert(key.to_string(), value.to_string()).is_none());
            } else {
                rows.push(line.split(' ').map(|v| v.parse().unwrap()).collect());
            }
        }
        let columns = header["columns"].split(',').count();
        assert!(rows.iter().all(|row| row.len() == columns), "{columns}");
        assert_eq!(header["stars"], rows.len().to_string());
        List { header, rows }
    }

    fn get(&self, key: &str) -> &str {
        self.header
            .get(key)
            .unwrap_or_else(|| panic!("no {key} in the header"))
    }
}

/// A frame written by `synth`, its truth beside it, under `dir`.
fn synth(dir: &Path, geometry: &Geometry, extra: &[&str]) -> (PathBuf, PathBuf) {
    let _ = fs::remove_dir_all(dir);
    fs::create_dir_all(dir).unwrap();
    let base = test_base_path();
    let truth = dir.join("truth.txt");
    let mut args = vec![
        "synth",
        "--db",
        base.to_str().unwrap(),
        "--fov",
        geometry.fov,
        "--ra",
        "83.8",
        "--dec",
        "-1.2",
        "--roll",
        "10",
        "--sensor",
        geometry.sensor,
        "--mode",
        geometry.mode,
        "--out-dir",
        dir.to_str().unwrap(),
        "--list",
        truth.to_str().unwrap(),
    ];
    args.extend_from_slice(extra);
    stdout(&run(&args));
    let frames: Vec<PathBuf> = fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|e| e == "cyraw"))
        .collect();
    assert_eq!(frames.len(), 1);
    (frames[0].clone(), truth)
}

/// The extraction of `frame` by `solve --list`, and the `stars=` of its line.
fn extract(frame: &Path, fov: &str, list: &Path) -> (List, usize) {
    let base = test_base_path();
    let out = stdout(&run(&[
        "solve",
        "--db",
        base.to_str().unwrap(),
        "--fov",
        fov,
        "--time-bound",
        "none",
        "--list",
        list.to_str().unwrap(),
        frame.to_str().unwrap(),
    ]));
    let line = out.lines().last().unwrap();
    assert_eq!(field(line, "result"), "solved", "{line}");
    (List::read(list), field(line, "stars").parse().unwrap())
}

fn tmp(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name)
}

/// The SHA-256 the test database's record gives.
fn test_base_sha256() -> String {
    let record = fs::read_to_string(test_base_path().with_extension("record")).unwrap();
    record
        .lines()
        .find_map(|line| line.strip_prefix("database_sha256="))
        .unwrap()
        .to_string()
}

/// The rounding of the list's columns: four decimals for positions and magnitudes, three for
/// fluxes.
const POSITION_ROUNDING: f64 = 0.5e-4 + 1e-9;

#[test]
fn the_truth_lists_the_rendered_stars_at_the_frame_pixels() {
    let solver = common::solver();
    let database = solver.database();
    for geometry in [&IMX296, &IMX477] {
        let (frame, truth) = synth(&tmp(&format!("truth-{}", geometry.sensor)), geometry, &[]);
        let list = List::read(&truth);
        let (width, height) = geometry.frame;

        let expected_header = [
            ("kind", "truth".to_string()),
            ("sensor", geometry.sensor.to_string()),
            ("width", width.to_string()),
            ("height", height.to_string()),
            ("ra_deg", "83.8".to_string()),
            ("dec_deg", "-1.2".to_string()),
            ("roll_deg", "10".to_string()),
            ("fov_deg", geometry.fov.to_string()),
            ("database", "test-20-24.t3db".to_string()),
            ("database_sha256", test_base_sha256()),
            ("catalog_package", "gaia-catalog".to_string()),
            ("catalog_version", "0.1.2".to_string()),
            ("columns", "x_px,y_px,flux,mag".to_string()),
        ];
        for (key, value) in expected_header {
            assert_eq!(list.get(key), value, "{key}");
        }
        // The header's size is the frame's, as its file says.
        let (header, _) = frame_file::read_file(&frame).unwrap();
        assert_eq!((header.width, header.height), (width, height));
        assert_eq!(list.get("pixel_format"), header.pixel_format);

        // The stars the projection renders in the image the frame is made from: the frame
        // itself, or its superpixels (half its size). Their pixels on the frame: the same, or
        // the centre of the 2×2 cell of superpixel `c`, `2 c + 1/2`.
        let field_deg: f64 = geometry.fov.parse().unwrap();
        let (image_width, image_height, scale, offset) = if geometry.bayer {
            (width / 2, height / 2, 2.0, 0.5)
        } else {
            (width, height, 1.0, 0.0)
        };
        let rendered =
            synthetic::rendered_stars(database, &ORION, field_deg, image_width, image_height, None);
        assert!(rendered.len() > 100, "{}", rendered.len());
        assert_eq!(list.rows.len(), rendered.len(), "{}", geometry.sensor);
        let rendering = Rendering::default();
        for (row, (column, line, magnitude)) in list.rows.iter().zip(&rendered) {
            let (x, y) = (scale * column + offset, scale * line + offset);
            assert!((row[0] - x).abs() <= POSITION_ROUNDING, "{row:?} vs {x}");
            assert!((row[1] - y).abs() <= POSITION_ROUNDING, "{row:?} vs {y}");
            let flux = f64::from(rendering.flux_mag0) * 10f64.powf(-0.4 * f64::from(*magnitude));
            assert!(
                (row[2] - flux).abs() <= 1e-3 * flux.max(1.0),
                "{row:?} vs {flux}"
            );
            assert!((row[3] - f64::from(*magnitude)).abs() <= POSITION_ROUNDING);
            assert!((-0.5..f64::from(width) - 0.5).contains(&row[0]));
            assert!((-0.5..f64::from(height) - 0.5).contains(&row[1]));
        }
        assert_eq!(list.get("max_stars"), "none");
    }
}

#[test]
fn the_truth_of_a_cut_frame_is_its_rendered_stars_only() {
    let (_, truth) = synth(&tmp("truth-cut"), &IMX296, &["--stars", "20"]);
    let list = List::read(&truth);
    assert_eq!(list.rows.len(), 20);
    assert_eq!(list.get("max_stars"), "20");
    let solver = common::solver();
    let rendered = synthetic::rendered_stars(solver.database(), &ORION, 22.0, 1456, 1088, Some(20));
    for (row, (column, line, _)) in list.rows.iter().zip(&rendered) {
        assert!((row[0] - column).abs() <= POSITION_ROUNDING);
        assert!((row[1] - line).abs() <= POSITION_ROUNDING);
    }
}

#[test]
fn the_extraction_lists_what_the_solve_starts_from() {
    let mut solver = common::solver();
    for geometry in [&IMX296, &IMX477] {
        let dir = tmp(&format!("extraction-{}", geometry.sensor));
        let (frame, _) = synth(&dir, geometry, &[]);
        let (list, stars) = extract(&frame, geometry.fov, &dir.join("extraction.txt"));
        assert_eq!(list.rows.len(), stars, "{}", geometry.sensor);
        assert!(stars > 100, "{stars}");
        let (width, height) = geometry.frame;
        for (key, value) in [
            ("kind", "extraction".to_string()),
            ("width", width.to_string()),
            ("height", height.to_string()),
            ("fov_deg", geometry.fov.to_string()),
            ("database_sha256", test_base_sha256()),
            ("columns", "x_px,y_px,flux".to_string()),
        ] {
            assert_eq!(list.get(key), value, "{key}");
        }

        // tetra3's centroids, origin at the extracted image's centre: on the frame, the image's
        // centre is `(width − 1)/2` of a monochrome frame, `width/2 − 1/2` of a Bayer frame,
        // whose superpixels are two of its pixels.
        let (header, data) = frame_file::read_file(&frame).unwrap();
        let image = Image::from_frame(&header, &data).unwrap();
        let centroids = solver.extract(&image).unwrap();
        assert_eq!(centroids.len(), stars);
        let (scale, cx, cy) = if geometry.bayer {
            (
                2.0,
                f64::from(width) / 2.0 - 0.5,
                f64::from(height) / 2.0 - 0.5,
            )
        } else {
            (
                1.0,
                (f64::from(width) - 1.0) / 2.0,
                (f64::from(height) - 1.0) / 2.0,
            )
        };
        for (row, centroid) in list.rows.iter().zip(&centroids) {
            let x = cx + scale * f64::from(centroid.x);
            let y = cy + scale * f64::from(centroid.y);
            assert!((row[0] - x).abs() <= POSITION_ROUNDING, "{row:?} vs {x}");
            assert!((row[1] - y).abs() <= POSITION_ROUNDING, "{row:?} vs {y}");
            let mass = f64::from(centroid.mass.unwrap());
            assert!((row[2] - mass).abs() <= 0.5e-3 + 1e-6 * mass, "{row:?}");
        }
    }
}

/// The flux under which an extracted star is a peak of the noise: an eighth of the faintest star
/// the test database renders (magnitude 6.61, a flux of about 770).
const NOISE_PEAK_FLUX: f64 = 100.0;

#[test]
fn the_extraction_meets_the_truth() {
    for geometry in [&IMX296, &IMX477] {
        let dir = tmp(&format!("accord-{}", geometry.sensor));
        let (frame, truth) = synth(&dir, geometry, &[]);
        let truth = List::read(&truth);
        let (extraction, _) = extract(&frame, geometry.fov, &dir.join("extraction.txt"));

        // Two stars rendered closer than about eight PSF widths (1.2 px of the image, twice that
        // on the frame of superpixels) are extracted as one blob, whose centroid lies between
        // them: the distance to the second-nearest truth star tells a blend.
        let blend_px = if geometry.bayer { 2.0 * 9.6 } else { 9.6 };
        let mut offsets = Vec::new();
        let (mut blends, mut noise) = (0, 0);
        for star in &extraction.rows {
            let mut distances: Vec<f64> = truth
                .rows
                .iter()
                .map(|t| (star[0] - t[0]).hypot(star[1] - t[1]))
                .collect();
            distances.sort_by(f64::total_cmp);
            if distances[0] < 1.0 {
                offsets.push(distances[0]);
            } else if star[2] < NOISE_PEAK_FLUX {
                noise += 1;
            } else {
                assert!(
                    distances[1] < blend_px,
                    "{}: an extracted star {star:?} has no truth star within 1 px, and is neither \
                     a blend nor a noise peak: {:?}",
                    geometry.sensor,
                    &distances[..3]
                );
                blends += 1;
            }
        }
        let matched = offsets.len();
        let total = extraction.rows.len();
        offsets.sort_by(f64::total_cmp);
        let median = offsets[matched / 2];
        println!(
            "{}: {matched} of {total} extracted stars within 1 px of a truth star, median {median:.3} px; {blends} blends, {noise} noise peaks",
            geometry.sensor
        );
        assert!(
            matched * 100 >= total * 95,
            "{}: {matched} of {total}",
            geometry.sensor
        );
        assert!(median < 0.2, "{}: median {median}", geometry.sensor);
    }
}

#[test]
fn no_list_is_written_for_a_frame_the_solver_does_not_extract() {
    let dir = tmp("list-outside-band");
    let (frame, _) = synth(&dir, &IMX296, &[]);
    let list = dir.join("extraction.txt");
    let base = test_base_path();
    let output = run(&[
        "solve",
        "--db",
        base.to_str().unwrap(),
        "--fov",
        "17.84",
        "--list",
        list.to_str().unwrap(),
        frame.to_str().unwrap(),
    ]);
    assert_eq!(output.status.code(), Some(1));
    let out = String::from_utf8(output.stdout).unwrap();
    assert_eq!(field(out.lines().last().unwrap(), "stars"), "0");
    assert!(!list.exists());
}

/// The four lists of the trial E-0 committed in `star-lists/` (their README): each reads as the
/// format says, of the kind, geometry and database it claims, with the counts E-0 measured on the
/// card for the extraction (197 and 245 stars). They are regenerated by hand, with the database
/// the suite does not have; this keeps them from being edited apart from it.
#[test]
fn the_lists_of_e0_are_those_of_their_frames() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("star-lists");
    for (name, ra, dec, roll, truth_stars, extracted) in [
        ("imx296-orion", "83.8", "-1.2", "0", 218, 197),
        ("imx296-crux", "187.5", "-60", "180", 269, 245),
    ] {
        let truth = List::read(&dir.join(format!("{name}.truth.txt")));
        let extraction = List::read(&dir.join(format!("{name}.extraction.txt")));
        for (key, value) in [
            ("kind", "truth"),
            ("sensor", "imx296"),
            ("ra_deg", ra),
            ("dec_deg", dec),
            ("roll_deg", roll),
            ("max_stars", "none"),
            ("flux_mag0", "350000"),
        ] {
            assert_eq!(truth.get(key), value, "{name}: {key}");
        }
        assert_eq!(extraction.get("kind"), "extraction");
        for list in [&truth, &extraction] {
            for (key, value) in [
                ("width", "1456"),
                ("height", "1088"),
                ("pixel_format", "R10_CSI2P"),
                ("fov_deg", "17.84"),
                ("database", "imx296-16mm.t3db"),
                (
                    "database_sha256",
                    "20bd4e7efec2993906f12f21ebfd96005f263337c41adb1492df5c5bac808b67",
                ),
                ("catalog_package", "gaia-catalog"),
                ("catalog_version", "0.1.2"),
            ] {
                assert_eq!(list.get(key), value, "{name}: {key}");
            }
        }
        assert_eq!(truth.rows.len(), truth_stars, "{name}");
        assert_eq!(extraction.rows.len(), extracted, "{name}");
    }
}
