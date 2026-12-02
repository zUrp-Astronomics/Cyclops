// SOURCE: cyclops — 4_Firmware/camview-bench/tests/service.rs
// AUTHOR: engineer
// DATE: 2026-10-17 (#151)
// STATUS: active — bench tool, throwaway

//! The program, whole, on a PC, with a fake `cam`: a shell script that records its arguments and
//! its capture script, then writes a frame cam's way (`frame-#.bin`, `#` → `cam0-stream0-NNNNNN`)
//! every FAKE_CAM_PERIOD seconds until it is killed, each followed by its lines of `cam
//! --metadata` (the exposure FAKE_CAM_EXPOSURE, the gain 2.5: not what was asked, as a sensor
//! rounds them) — or, with FAKE_CAM_FAIL, says it on its standard error and ends, as `cam` does
//! without a camera.
//!
//! - the page, the status, the two views over http, the frames directory kept to two frames;
//! - new settings from the page: `cam` started again with a new script;
//! - no camera: the page says there is no image, and why;
//! - a sensor that is not bounded: `cam` stopped;
//! - a `cam` left by an earlier run, which holds the camera: killed at the start;
//! - a synthetic sky: its resolution on the page, the alt-az once the browser's time and the site
//!   are given, the frame saved and solved again offline to the same solution, the continuous
//!   mode, the site kept across a restart;
//! - the floor: a saving refused under it, the continuous mode turned off by it;
//! - a `cam` that refuses `--metadata`: started again without it, the view as before;
//! - a frame tetra3 cannot solve: the failure's kind and reason on the page and in the sidecar;
//!   and a resolution slower than the frames (`--solve-pause-ms`): the view goes on at one frame
//!   a second meanwhile.

use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use cyclops_camview_bench::{capture, clock, sky};
use cyclops_capture::frame_file;
use cyclops_solve::solver::{Params, Solver};
use cyclops_solve::synthetic::{self, Pointing, Rendering};

const FAKE_CAM: &str = r#"#!/bin/sh
for a in "$@"; do
    case "$a" in
    --script=*) script="${a#--script=}" ;;
    --file=*) file="${a#--file=}" ;;
    --metadata) metadata=1 ;;
    esac
done
# Its standard output is a pipe to the program: a real cam left behind dies of it at its next
# line; this one does not, the worst case, a cam that keeps holding the camera.
trap '' PIPE
echo "$*" >>"$FAKE_CAM_LOG/calls"
cat "$script" >>"$FAKE_CAM_LOG/scripts"
echo "[0:00:00.1] INFO Camera camera_manager.cpp:340 libcamera v0.7.2+rpt20261009" >&2
# A cam without the option --metadata, when the test asks for one.
if [ -e "$FAKE_CAM_LOG/no-metadata" ]; then
    for a in "$@"; do
        if [ "$a" = --metadata ]; then
            echo "Invalid option --metadata" >&2
            echo "Options:" >&2
            exit 1
        fi
    done
fi
if [ -n "$FAKE_CAM_FAIL" ]; then
    echo "$FAKE_CAM_FAIL" >&2
    exit 1
fi
echo "Using camera /base/soc/i2c0mux/i2c@1/imx296@1a as cam0"
size="$(wc -c <"$FAKE_CAM_SRC")"
n=0
while :; do
    out="$(printf '%s' "$file" | sed "s/#/cam0-stream0-$(printf %06d "$n")/")"
    cp "$FAKE_CAM_SRC" "$out"
    # cam --metadata's lines: the buffer's timestamp, the sequence, then the request's metadata.
    printf '%d.250000 (1.00 fps) cam0-stream0 seq: %06d bytesused: %d\n' "$((1000 + n))" "$n" "$size"
    if [ -n "$metadata" ]; then
        printf '\tExposureTime = %s\n\tAnalogueGain = 2.5\n\tSensorTimestamp = %d250000123\n' "$FAKE_CAM_EXPOSURE" "$((1000 + n))"
    fi
    n=$((n + 1))
    sleep "$FAKE_CAM_PERIOD"
done
"#;

const WIDTH: usize = 64;
const HEIGHT: usize = 48;
const STRIDE: usize = 96;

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

/// A dim 64 × 48 frame with a bright square, `R10_CSI2P`, 96 bytes a line.
fn frame_bytes() -> Vec<u8> {
    let mut out = vec![0u8; STRIDE * HEIGHT];
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            let v: u16 = if (28..36).contains(&x) && (20..28).contains(&y) {
                1000
            } else {
                ((x + y) % 16 + 20) as u16 * 4
            };
            let group = y * STRIDE + (x / 4) * 5;
            out[group + x % 4] = (v >> 2) as u8;
            out[group + 4] |= ((v & 3) as u8) << (2 * (x % 4));
        }
    }
    out
}

/// The program, its address, its journal.
struct Server {
    child: Child,
    address: String,
    journal: Arc<Mutex<Vec<String>>>,
    dir: PathBuf,
}

impl Server {
    fn start(dir: &Path, frames_dir: &Path, period: &str, fail: &str) -> Server {
        Server::start_with(dir, frames_dir, period, fail, &[])
    }

    /// The program, `extra` after its arguments (a later `--stream` wins); the frame the fake cam
    /// copies is `dir/frame.src`, a 64 × 48 one unless the test wrote another first.
    fn start_with(
        dir: &Path,
        frames_dir: &Path,
        period: &str,
        fail: &str,
        extra: &[&str],
    ) -> Server {
        let cam = dir.join("fake-cam");
        if !cam.exists() {
            fs::write(&cam, FAKE_CAM).unwrap();
            fs::set_permissions(&cam, fs::Permissions::from_mode(0o755)).unwrap();
        }
        if !dir.join("frame.src").exists() {
            fs::write(dir.join("frame.src"), frame_bytes()).unwrap();
        }
        let mut child = Command::new(env!("CARGO_BIN_EXE_camview-bench"))
            .args([
                "--listen",
                "127.0.0.1:0",
                "--exposure-us",
                "1000",
                "--gain",
                "2",
            ])
            .arg("--cam")
            .arg(&cam)
            .args([
                "--stream",
                "role=raw,width=64,height=48,pixelformat=R10_CSI2P",
            ])
            .arg("--frames-dir")
            .arg(frames_dir)
            .arg("--save-dir")
            .arg(dir.join("saved"))
            // No time bound on a resolution: a verdict here must not depend on the machine's speed.
            .arg("--no-time-bound")
            .args(extra)
            .env("FAKE_CAM_LOG", dir)
            .env("FAKE_CAM_EXPOSURE", "999")
            .env("FAKE_CAM_SRC", dir.join("frame.src"))
            .env("FAKE_CAM_PERIOD", period)
            .env("FAKE_CAM_FAIL", fail)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let journal = Arc::new(Mutex::new(Vec::new()));
        let (tx, rx) = mpsc::channel();
        {
            let journal = Arc::clone(&journal);
            let stderr = child.stderr.take().unwrap();
            thread::spawn(move || {
                for line in BufReader::new(stderr).lines().map_while(Result::ok) {
                    if let Some(address) = line.strip_prefix("listening on ") {
                        let _ = tx.send(address.to_string());
                    }
                    journal.lock().unwrap().push(line);
                }
            });
        }
        let address = rx
            .recv_timeout(Duration::from_secs(10))
            .expect("the program says where it listens");
        Server {
            child,
            address,
            journal,
            dir: dir.to_path_buf(),
        }
    }

    fn request(&self, method: &str, target: &str) -> (u16, String, Vec<u8>) {
        let mut stream = TcpStream::connect(&self.address).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(10)))
            .unwrap();
        write!(stream, "{method} {target} HTTP/1.1\r\nHost: test\r\n\r\n").unwrap();
        let mut answer = Vec::new();
        stream.read_to_end(&mut answer).unwrap();
        let end = answer
            .windows(4)
            .position(|four| four == b"\r\n\r\n")
            .expect("an answer head");
        let head = String::from_utf8(answer[..end].to_vec()).unwrap();
        let code = head[9..12].parse().unwrap();
        (code, head, answer[end + 4..].to_vec())
    }

    fn status(&self) -> String {
        let (code, _, body) = self.request("GET", "/status.json");
        assert_eq!(code, 200);
        String::from_utf8(body).unwrap()
    }

    /// The status, once `done` holds of it (`seconds` at most).
    fn wait_status(&self, seconds: u64, done: impl Fn(&str) -> bool) -> String {
        let start = Instant::now();
        loop {
            let status = self.status();
            if done(&status) {
                return status;
            }
            assert!(
                start.elapsed() < Duration::from_secs(seconds),
                "status after {seconds} s: {status}\njournal:\n{}",
                self.journal.lock().unwrap().join("\n")
            );
            thread::sleep(Duration::from_millis(100));
        }
    }

    fn calls(&self) -> Vec<String> {
        fs::read_to_string(self.dir.join("calls"))
            .unwrap_or_default()
            .lines()
            .map(str::to_string)
            .collect()
    }

    fn kill(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.kill();
    }
}

/// The raw token of `key` in a flat JSON object.
fn field<'a>(json: &'a str, key: &str) -> &'a str {
    let at = json
        .find(&format!("\"{key}\":"))
        .unwrap_or_else(|| panic!("no {key} in {json}"))
        + key.len()
        + 3;
    let rest = &json[at..];
    let end = if rest.starts_with('[') {
        rest.find(']').unwrap() + 1
    } else {
        rest.find([',', '}']).unwrap()
    };
    &rest[..end]
}

/// The fake cams still writing into `frames_dir`, killed; how many there were.
fn kill_cams(frames_dir: &Path) -> usize {
    let arg = format!("--file={}/frame-#.bin", frames_dir.display());
    let pids = capture::processes_with_arg(&arg);
    for pid in &pids {
        let _ = Command::new("kill")
            .args(["-KILL", &pid.to_string()])
            .status();
    }
    pids.len()
}

fn bmp_size(bmp: &[u8]) -> (u32, u32) {
    assert_eq!(&bmp[..2], b"BM");
    (
        u32::from_le_bytes(bmp[18..22].try_into().unwrap()),
        u32::from_le_bytes(bmp[22..26].try_into().unwrap()),
    )
}

#[test]
fn serves_the_live_view_and_takes_new_settings() {
    let dir = temp_dir("live");
    let frames_dir = dir.join("frames");
    let mut server = Server::start(&dir, &frames_dir, "0.5", "");

    // Before the first frame, or with it: the page.
    let (code, head, body) = server.request("GET", "/");
    assert_eq!(code, 200);
    assert!(head.contains("Content-Type: text/html"), "{head}");
    let page = String::from_utf8(body).unwrap();
    assert!(page.contains("/status.json") && page.contains("setInterval(tick, 1000)"));

    let status = server.wait_status(15, |s| field(s, "frame") != "null");
    assert!(
        field(&status, "age_s").parse::<f64>().unwrap() < 3.0,
        "{status}"
    );
    assert!(
        field(&status, "brenner").parse::<f64>().unwrap() > 0.0,
        "{status}"
    );
    assert_eq!(field(&status, "brenner"), field(&status, "brenner_best"));
    assert_eq!(field(&status, "running"), "true");
    assert_eq!(field(&status, "exposure_us"), "1000");
    assert_eq!(field(&status, "gain"), "2");
    assert_eq!(field(&status, "frame_exposure_us"), "1000");

    // cam's arguments, and the script: the sensor bounded, the auto-exposure off.
    let calls = server.calls();
    assert_eq!(
        calls[0],
        format!(
            "--camera=1 --capture --metadata --stream=role=raw,width=64,height=48,pixelformat=R10_CSI2P --script={0}/script.yaml --file={0}/frame-#.bin",
            frames_dir.display()
        )
    );
    let scripts = fs::read_to_string(dir.join("scripts")).unwrap();
    for line in [
        "      AeEnable: false",
        "      ExposureTime: 1000",
        "      AnalogueGain: 2",
        "      FrameDurationLimits: [1000000, 1000000]",
    ] {
        assert!(scripts.lines().any(|l| l == line), "{scripts}");
    }

    // The views.
    let (code, head, body) = server.request("GET", "/full.bmp?f=1");
    assert_eq!(code, 200);
    assert!(head.contains("Content-Type: image/bmp"), "{head}");
    assert_eq!(bmp_size(&body), (32, 24));
    let (code, _, body) = server.request("GET", "/centre.bmp");
    assert_eq!(code, 200);
    assert_eq!(bmp_size(&body), (64, 48));

    // The frames directory holds two frames at most.
    for _ in 0..10 {
        let frames = fs::read_dir(&frames_dir)
            .unwrap()
            .filter(|e| {
                e.as_ref()
                    .unwrap()
                    .file_name()
                    .to_string_lossy()
                    .starts_with("frame-")
            })
            .count();
        assert!(frames <= 2, "{frames} frames in {}", frames_dir.display());
        thread::sleep(Duration::from_millis(150));
    }

    // Bad requests.
    assert_eq!(server.request("GET", "/nothing").0, 404);
    assert_eq!(server.request("DELETE", "/").0, 405);
    assert_eq!(
        server.request("POST", "/settings?exposure_us=0&gain=2").0,
        400
    );
    assert_eq!(server.request("POST", "/settings?gain=2").0, 400);
    assert_eq!(server.request("POST", "/best/reset").0, 200);
    let status = server.status();
    assert!(
        field(&status, "brenner_best") == "null"
            || field(&status, "brenner_best") == field(&status, "brenner"),
        "{status}"
    );

    // New settings: cam again, with its new script, at once.
    let (code, _, body) = server.request("POST", "/settings?exposure_us=5000&gain=4.5");
    assert_eq!(code, 200, "{}", String::from_utf8_lossy(&body));
    let status = server.wait_status(10, |s| field(s, "frame_exposure_us") == "5000");
    assert_eq!(field(&status, "exposure_us"), "5000");
    assert_eq!(field(&status, "gain"), "4.5");
    assert_eq!(field(&status, "frame_gain"), "4.5");
    assert_eq!(server.calls().len(), 2, "cam started again once");
    let scripts = fs::read_to_string(dir.join("scripts")).unwrap();
    assert!(
        scripts.lines().any(|l| l == "      ExposureTime: 5000"),
        "{scripts}"
    );
    assert!(
        scripts.lines().any(|l| l == "      AnalogueGain: 4.5"),
        "{scripts}"
    );
    assert_eq!(cams_count(&frames_dir, 1), 1, "one cam at a time");

    // The program killed hard: its cam stays, holding the camera. The next run kills it first.
    server.kill();
    thread::sleep(Duration::from_millis(300));
    assert_eq!(cams_count(&frames_dir, 1), 1, "the earlier cam is left");
    let mut again = Server::start(&dir, &frames_dir, "0.5", "");
    again.wait_status(15, |s| field(s, "frame") != "null");
    assert!(
        again
            .journal
            .lock()
            .unwrap()
            .iter()
            .any(|l| l.starts_with("killing an earlier cam")),
        "{:?}",
        again.journal.lock().unwrap()
    );
    assert_eq!(cams_count(&frames_dir, 1), 1, "one cam at a time");
    again.kill();
    kill_cams(&frames_dir);
    let _ = fs::remove_dir_all(&dir);
}

/// How many fake cams write into `frames_dir`. The fake cam is a shell script: its subshells
/// (`$(…)`) carry its arguments for a moment, so only the processes whose parent is not one of
/// them count; and a subshell left by a killed cam ends within a moment: the count is the first
/// that equals `want` within 10 s, or the last: a wait for the processes to start or to end,
/// which take milliseconds.
fn cams_count(frames_dir: &Path, want: usize) -> usize {
    let arg = format!("--file={}/frame-#.bin", frames_dir.display());
    let parent = |pid: u32| -> Option<u32> {
        let stat = fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
        stat.rsplit_once(") ")?.1.split(' ').nth(1)?.parse().ok()
    };
    let start = Instant::now();
    loop {
        let pids = capture::processes_with_arg(&arg);
        let count = pids
            .iter()
            .filter(|&&pid| parent(pid).is_none_or(|p| !pids.contains(&p)))
            .count();
        if count == want || start.elapsed() > Duration::from_secs(10) {
            return count;
        }
        thread::sleep(Duration::from_millis(100));
    }
}

#[test]
fn says_there_is_no_image_without_a_camera() {
    let dir = temp_dir("nocam");
    let frames_dir = dir.join("frames");
    let server = Server::start(&dir, &frames_dir, "0.5", "ERROR Camera 1 not found");
    let status = server.wait_status(10, |s| s.contains("cam ended"));
    assert_eq!(field(&status, "frame"), "null");
    assert_eq!(field(&status, "running"), "false");
    assert!(status.contains("Camera 1 not found"), "{status}");
    assert!(status.contains("started again in 5 s"), "{status}");
    assert_eq!(server.request("GET", "/full.bmp").0, 503);
    assert_eq!(server.request("GET", "/").0, 200);
    let page = String::from_utf8(server.request("GET", "/").2).unwrap();
    assert!(page.contains("no image"));
    // The journal has cam's lines.
    assert!(
        server
            .journal
            .lock()
            .unwrap()
            .iter()
            .any(|l| l == "cam: ERROR Camera 1 not found"),
        "{:?}",
        server.journal.lock().unwrap()
    );
    drop(server);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn stops_a_sensor_that_is_not_bounded() {
    let dir = temp_dir("fast");
    let frames_dir = dir.join("frames");
    let server = Server::start(&dir, &frames_dir, "0.05", "");
    let status = server.wait_status(15, |s| s.contains("not bounded"));
    assert_eq!(field(&status, "running"), "false");
    assert!(status.contains("started again in 60 s"), "{status}");
    thread::sleep(Duration::from_millis(300));
    assert_eq!(cams_count(&frames_dir, 0), 0, "cam stopped");
    drop(server);
    kill_cams(&frames_dir);
    let _ = fs::remove_dir_all(&dir);
}

/// The test database of the repository, its band 20° to 24°, and the field of the synthetic sky.
const FIELD_DEG: f64 = 22.0;
/// Where the synthetic sky points.
const POINTING: Pointing = Pointing {
    ra_deg: 83.8,
    dec_deg: -1.2,
    roll_deg: 30.0,
};

/// A synthetic sky of the test database at [`POINTING`], as the IMX296's frame of 1456 × 1088
/// `R10_CSI2P` (1824 bytes a line), the bytes cam writes: `cyclops-solve synth --sensor imx296`'s.
fn sky_frame_bytes() -> Vec<u8> {
    let solver = Solver::load(&cyclops_stardb::test_base_path(), Params::default()).unwrap();
    let pixels = synthetic::star_field(
        solver.database(),
        &POINTING,
        FIELD_DEG,
        1456,
        1088,
        &Rendering::default(),
    );
    let (header, data) = synthetic::raw_mono_frame(&pixels, 1456, 1088, 1);
    assert_eq!(header.stride, 1824);
    data
}

const SKY_STREAM: &str = "role=raw,width=1456,height=1088,pixelformat=R10_CSI2P";

/// The string of `key` in a flat JSON object, its escapes left as they are.
fn string(json: &str, key: &str) -> String {
    let at = json
        .find(&format!("\"{key}\":\""))
        .unwrap_or_else(|| panic!("no string {key} in {json}"))
        + key.len()
        + 4;
    let rest = &json[at..];
    let mut end = 0;
    let bytes = rest.as_bytes();
    while bytes[end] != b'"' {
        end += if bytes[end] == b'\\' { 2 } else { 1 };
    }
    rest[..end].to_string()
}

/// The number in a flat JSON object.
fn value(json: &str, key: &str) -> f64 {
    field(json, key)
        .parse()
        .unwrap_or_else(|_| panic!("{key} is not a number in {json}"))
}

/// The `key=value` lines of a sidecar.
fn sidecar_value(text: &str, key: &str) -> String {
    text.lines()
        .find_map(|l| l.strip_prefix(key)?.strip_prefix('='))
        .unwrap_or_else(|| panic!("no {key} in {text}"))
        .to_string()
}

fn saved_frames(dir: &Path) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = fs::read_dir(dir)
        .map(|entries| {
            entries
                .map(|e| e.unwrap().path())
                .filter(|p| p.extension().is_some_and(|x| x == "cyraw"))
                .collect()
        })
        .unwrap_or_default();
    files.sort();
    files
}

#[test]
fn solves_the_frame_shows_its_alt_az_saves_it_and_it_solves_again_offline() {
    let dir = temp_dir("sky");
    let frames_dir = dir.join("frames");
    let saved = dir.join("saved");
    fs::write(dir.join("frame.src"), sky_frame_bytes()).unwrap();
    let db = cyclops_stardb::test_base_path();
    let server = Server::start_with(
        &dir,
        &frames_dir,
        "0.5",
        "",
        &[
            "--stream",
            SKY_STREAM,
            "--db",
            db.to_str().unwrap(),
            "--fov",
            "22",
        ],
    );

    // The page: its two buttons, the continuous mode shown off; the browser's time sent when it
    // opens; the site's form.
    let page = String::from_utf8(server.request("GET", "/").2).unwrap();
    for want in [
        "<button id=\"save\">save</button>",
        "<button id=\"cont\">continuous: OFF</button>",
        "\"/time?unix_ms=\" + Date.now()",
        "\"/site?\" + q",
        "\"/save\" + (frameId === null",
        "\"/continuous?on=\" + (continuous ? \"0\" : \"1\")",
        "sendTime();\nsetInterval(tick, 1000);",
    ] {
        assert!(page.contains(want), "the page has no {want}");
    }

    // 1. The resolution, on the page: the centre, the roll, the field, its frame and its age.
    let status = server.wait_status(60, |s| field(s, "solve_result") == "\"solved\"");
    assert!(
        (value(&status, "ra_deg") - POINTING.ra_deg).abs() < 0.01,
        "{status}"
    );
    assert!(
        (value(&status, "dec_deg") - POINTING.dec_deg).abs() < 0.01,
        "{status}"
    );
    assert!(
        (value(&status, "roll_deg") - POINTING.roll_deg).abs() < 0.05,
        "{status}"
    );
    assert!(
        (value(&status, "fov_deg") - FIELD_DEG).abs() < 0.05,
        "{status}"
    );
    assert!(value(&status, "solve_age_s") >= 0.0, "{status}");
    assert!(value(&status, "solve_frame_id") >= 1.0, "{status}");
    assert_eq!(field(&status, "solve_reason"), "null");
    // Neither the time nor the site yet: no alt-az, and the page says what it lacks.
    assert_eq!(field(&status, "az_deg"), "null");
    assert_eq!(field(&status, "altaz_missing"), "\"the time and the site\"");
    assert_eq!(field(&status, "utc"), "null");

    // 2. The browser's time, an hour ahead of the PC's: without --set-clock, kept beside it.
    let browser_ms = clock::system_ms() + 3_600_000;
    let (code, _, body) = server.request("POST", &format!("/time?unix_ms={browser_ms}"));
    assert_eq!(code, 200);
    assert!(
        String::from_utf8_lossy(&body).contains("the browser's time is kept beside it"),
        "{}",
        String::from_utf8_lossy(&body)
    );
    let status = server.status();
    assert_eq!(field(&status, "altaz_missing"), "\"the site\"");
    assert_eq!(
        field(&status, "utc_from"),
        "\"the browser's time (the Pi's clock not set)\""
    );
    let utc = field(&status, "utc").trim_matches('"').to_string();
    assert!(
        utc.starts_with(&sky::utc_text(browser_ms)[..13]),
        "{utc} is not the browser's hour"
    );

    // 3. The site: the alt-az, at the solved frame's time, from the site; the site kept.
    let (code, _, _) = server.request("POST", "/site?lat=48.85&lon=2.35");
    assert_eq!(code, 200);
    assert!(
        fs::read_to_string(saved.join("site.txt"))
            .unwrap()
            .contains("lat_deg=48.85")
    );
    assert_eq!(server.request("POST", "/site?lat=91&lon=2").0, 400);
    let status = server.wait_status(10, |s| field(s, "az_deg") != "null");
    assert_eq!(field(&status, "altaz_missing"), "null");
    let site = sky::Site::new(48.85, 2.35).unwrap();
    let expected = sky::alt_az(
        value(&status, "ra_deg"),
        value(&status, "dec_deg"),
        browser_ms,
        site,
    );
    // At the browser's time within the few seconds of the test: 0.1° is 24 s of the sky's turn.
    assert!(
        (value(&status, "az_deg") - expected.az_deg).abs() < 0.1,
        "{status}"
    );
    assert!(
        (value(&status, "alt_deg") - expected.alt_deg).abs() < 0.1,
        "{status}"
    );

    // 4. « save » the frame whose resolution the page shows: its .cyraw and its sidecar.
    let (status, name) = loop {
        let status = server.wait_status(30, |s| field(s, "solve_result") == "\"solved\"");
        let id = field(&status, "solve_frame_id").to_string();
        let (code, _, body) = server.request("POST", &format!("/save?frame={id}"));
        let body = String::from_utf8(body).unwrap();
        if code == 200 {
            break (
                status,
                body.trim().strip_prefix("saved ").unwrap().to_string(),
            );
        }
        // Gone from memory between the status and the request: the next one.
        assert_eq!(code, 409, "{body}");
    };
    let path = saved.join(&name);
    let (header, data) = frame_file::read_file(&path).expect("a .cyraw the repository reads");
    assert_eq!(header.pixel_format, "R10_CSI2P");
    assert_eq!(
        (header.width, header.height, header.stride),
        (1456, 1088, 1824)
    );
    assert_eq!(header.camera_model, "imx296");
    assert_eq!(header.libcamera_version, "v0.7.2+rpt20261009");
    // The applied settings are cam's, not the request's; the date is the sensor's.
    assert_eq!(header.metadata.exposure_us, 999);
    assert_eq!(header.metadata.analogue_gain, 2.5);
    assert_eq!(header.requested.exposure_us, 1000);
    assert_eq!(header.requested.analogue_gain, 2.0);
    assert_eq!(
        header.metadata.sensor_timestamp_ns % 1_000_000_000,
        250_000_123
    );
    let side = fs::read_to_string(path.with_extension("txt")).unwrap();
    assert_eq!(sidecar_value(&side, "frame"), name);
    assert_eq!(sidecar_value(&side, "saved_by"), "button");
    assert_eq!(
        sidecar_value(&side, "applied_settings_from"),
        "cam --metadata"
    );
    assert_eq!(
        sidecar_value(&side, "sensor_timestamp_from"),
        "SensorTimestamp"
    );
    assert_eq!(sidecar_value(&side, "solution_of"), "this frame");
    assert_eq!(sidecar_value(&side, "solution_result"), "solved");
    assert!(sidecar_value(&side, "utc").ends_with('Z'), "{side}");
    assert_eq!(sidecar_value(&side, "site_lat_deg"), "48.85");
    sidecar_value(&side, "az_deg").parse::<f64>().unwrap();
    assert_eq!(sidecar_value(&side, "assumed"), "applied_analog_crop");

    // 5. The saved frame, solved offline by cyclops-solve: the solution the page showed.
    let mut solver = Solver::load(&db, Params::default()).unwrap();
    let outcome = solver.process_frame(&header, &data, FIELD_DEG);
    let solution = outcome.result.expect("solved again");
    assert!(
        (solution.ra_deg - value(&status, "ra_deg")).abs() < 1e-5,
        "{status}"
    );
    assert!(
        (solution.dec_deg - value(&status, "dec_deg")).abs() < 1e-5,
        "{status}"
    );
    assert!(
        (solution.roll_deg - value(&status, "roll_deg")).abs() < 1e-3,
        "{status}"
    );
    assert_eq!(
        format!("{:.5}", solution.ra_deg),
        sidecar_value(&side, "solution_ra_deg")
    );

    // 6. The continuous mode: off at the start; on, every frame saved and counted; off again.
    let status = server.status();
    assert_eq!(field(&status, "continuous"), "false");
    assert_eq!(field(&status, "saved"), "1");
    let (code, _, _) = server.request("POST", "/continuous?on=1");
    assert_eq!(code, 200);
    let status = server.wait_status(20, |s| value(s, "continuous_saved") >= 3.0);
    assert_eq!(field(&status, "continuous"), "true");
    assert_eq!(field(&status, "low_space"), "false");
    assert_eq!(server.request("POST", "/continuous?on=0").0, 200);
    let status = server.status();
    assert_eq!(field(&status, "continuous"), "false");
    let count = saved_frames(&saved).len();
    assert_eq!(count as f64, value(&status, "saved"), "{status}");
    thread::sleep(Duration::from_millis(1500));
    assert_eq!(saved_frames(&saved).len(), count, "off: nothing more saved");
    // Consecutive frames, each once: their sidecars say continuous.
    let continuous: Vec<String> = saved_frames(&saved)
        .iter()
        .map(|p| fs::read_to_string(p.with_extension("txt")).unwrap())
        .filter(|t| sidecar_value(t, "saved_by") == "continuous")
        .map(|t| sidecar_value(&t, "frame_id"))
        .collect();
    assert!(continuous.len() >= 3, "{continuous:?}");
    let ids: Vec<u64> = continuous.iter().map(|i| i.parse().unwrap()).collect();
    let mut sorted = ids.clone();
    sorted.sort_unstable();
    sorted.dedup();
    assert_eq!(sorted.len(), ids.len(), "{ids:?}");
    assert_eq!(
        sorted.last().unwrap() - sorted.first().unwrap() + 1,
        sorted.len() as u64,
        "every frame while on: {ids:?}"
    );
    assert_eq!(field(&status, "missed"), "0");

    // The site survives a restart of the program.
    drop(server);
    kill_cams(&frames_dir);
    let again = Server::start_with(&dir, &frames_dir, "0.5", "", &["--stream", SKY_STREAM]);
    let status = again.status();
    assert_eq!(field(&status, "lat_deg"), "48.85");
    assert_eq!(field(&status, "lon_deg"), "2.35");
    // Without a database: no resolution, and the page says why.
    let status = again.wait_status(10, |s| s.contains("no database given"));
    assert_eq!(field(&status, "solve_result"), "null");
    drop(again);
    kill_cams(&frames_dir);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn under_the_floor_the_saving_is_refused_and_the_continuous_mode_turns_off() {
    let dir = temp_dir("floor");
    let frames_dir = dir.join("frames");
    let saved = dir.join("saved");
    fs::write(dir.join("frame.src"), vec![7u8; 1824 * 1088]).unwrap();

    // A floor no filesystem holds: « save » refused, the continuous mode not turned on.
    let server = Server::start_with(
        &dir,
        &frames_dir,
        "0.5",
        "",
        &["--stream", SKY_STREAM, "--floor-mb", "1000000000000"],
    );
    server.wait_status(15, |s| field(s, "frame_id") != "null");
    let (code, _, body) = server.request("POST", "/save");
    let body = String::from_utf8(body).unwrap();
    assert_eq!(code, 507, "{body}");
    assert!(
        body.contains("NOT SAVED") && body.contains("floor"),
        "{body}"
    );
    let status = server.status();
    assert_eq!(field(&status, "low_space"), "true");
    assert!(
        string(&status, "save_message").contains("floor"),
        "{status}"
    );
    assert_eq!(field(&status, "saved"), "0");
    assert_eq!(server.request("POST", "/continuous?on=1").0, 507);
    assert_eq!(field(&server.status(), "continuous"), "false");
    assert!(saved_frames(&saved).is_empty());
    drop(server);
    kill_cams(&frames_dir);

    // The continuous mode saving, then the free space falling under the floor: refused, the
    // continuous mode off by itself, and the page says it. The free space is the test's figure
    // (--free-bytes-from): the runner's filesystem is shared, and moves under a floor set close
    // to it.
    let free_file = dir.join("free");
    fs::write(&free_file, "500000000").unwrap();
    let server = Server::start_with(
        &dir,
        &frames_dir,
        "0.5",
        "",
        &[
            "--stream",
            SKY_STREAM,
            "--free-bytes-from",
            free_file.to_str().unwrap(),
        ],
    );
    server.wait_status(15, |s| field(s, "frame_id") != "null");
    assert_eq!(field(&server.status(), "free_mb"), "500.000");
    assert_eq!(server.request("POST", "/continuous?on=1").0, 200);
    server.wait_status(20, |s| value(s, "continuous_saved") >= 2.0);
    fs::write(&free_file, "101000000").unwrap();
    let status = server.wait_status(20, |s| field(s, "low_space") == "true");
    assert_eq!(field(&status, "continuous"), "false");
    assert!(value(&status, "saved") >= 1.0, "{status}");
    let message = string(&status, "save_message");
    assert!(
        message.contains("NOT SAVED")
            && message.contains("floor")
            && message.contains("continuous mode turned off"),
        "{status}"
    );
    let count = saved_frames(&saved).len();
    thread::sleep(Duration::from_millis(1500));
    assert_eq!(
        saved_frames(&saved).len(),
        count,
        "nothing saved after the refusal"
    );
    drop(server);
    kill_cams(&frames_dir);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_cam_without_metadata_is_started_again_without_it() {
    let dir = temp_dir("nometa");
    let frames_dir = dir.join("frames");
    fs::write(dir.join("no-metadata"), "").unwrap();
    let server = Server::start(&dir, &frames_dir, "0.5", "");
    let status = server.wait_status(15, |s| field(s, "frame") != "null");
    assert_eq!(field(&status, "running"), "true");
    let calls = server.calls();
    assert!(calls[0].contains(" --metadata "), "{calls:?}");
    assert!(!calls[1].contains("--metadata"), "{calls:?}");
    assert!(
        server
            .journal
            .lock()
            .unwrap()
            .iter()
            .any(|l| l.contains("it refuses --metadata: started again without it")),
        "{:?}",
        server.journal.lock().unwrap()
    );
    // Its frames saved all the same, the request's settings in their header, said so.
    let (code, _, body) = server.request("POST", "/save");
    assert_eq!(code, 200, "{}", String::from_utf8_lossy(&body));
    let name = String::from_utf8(body)
        .unwrap()
        .trim()
        .strip_prefix("saved ")
        .unwrap()
        .to_string();
    let path = dir.join("saved").join(&name);
    let (header, _) = frame_file::read_file(&path).unwrap();
    assert_eq!(header.metadata.exposure_us, 1000);
    let side = fs::read_to_string(path.with_extension("txt")).unwrap();
    assert!(
        sidecar_value(&side, "applied_settings_from").starts_with("the request"),
        "{side}"
    );
    assert_eq!(sidecar_value(&side, "solution"), "none yet");
    drop(server);
    kill_cams(&frames_dir);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_failure_of_tetra3_says_why_and_a_slow_resolution_leaves_the_view_at_its_pace() {
    let dir = temp_dir("slow");
    let frames_dir = dir.join("frames");
    // A frame without a star: tetra3 extracts none, and says so.
    fs::write(dir.join("frame.src"), vec![7u8; 1824 * 1088]).unwrap();
    let db = cyclops_stardb::test_base_path();
    // One frame a second, the sensor's pace; each resolution held 10 s (--solve-pause-ms): slower
    // than the frames, whatever the machine, by enough that two new frames come within one
    // however loaded the machine is.
    let server = Server::start_with(
        &dir,
        &frames_dir,
        "1",
        "",
        &[
            "--stream",
            SKY_STREAM,
            "--db",
            db.to_str().unwrap(),
            "--fov",
            "22",
            "--solve-pause-ms",
            "10000",
        ],
    );

    // 1. The failure, its kind and its reason; the page shows them as « NO SOLUTION: … ».
    let status = server.wait_status(30, |s| field(s, "solve_result") != "null");
    assert_eq!(
        field(&status, "solve_result"),
        "\"too-few-stars\"",
        "{status}"
    );
    assert_eq!(
        string(&status, "solve_reason"),
        "too few stars to solve (0 extracted)"
    );
    assert_eq!(field(&status, "solve_stars"), "0");
    assert_eq!(field(&status, "ra_deg"), "null");
    assert_eq!(field(&status, "az_deg"), "null");
    let page = String::from_utf8(server.request("GET", "/").2).unwrap();
    assert!(
        page.contains("\"NO SOLUTION: \" + s.solve_reason")
            && page.contains("s.solve_result !== \"solved\" ? \"alert\""),
        "the page does not show a failure with its reason, in red"
    );
    // A frame saved now carries the failure in its sidecar.
    let (code, _, body) = server.request("POST", "/save");
    assert_eq!(code, 200, "{}", String::from_utf8_lossy(&body));
    let name = String::from_utf8(body)
        .unwrap()
        .trim()
        .strip_prefix("saved ")
        .unwrap()
        .to_string();
    let side = fs::read_to_string(dir.join("saved").join(&name).with_extension("txt")).unwrap();
    assert_eq!(sidecar_value(&side, "solution_result"), "too-few-stars");
    assert_eq!(
        sidecar_value(&side, "solution_reason"),
        "too few stars to solve (0 extracted)"
    );

    // 2. While a resolution runs (10 s and more), the view goes on: new frames, the last
    // resolution shown with its age growing. Two new frames are waited for, the resolution
    // still running; one that ends first is a view that held. How fresh each frame is, and how
    // many come in a given time, is not judged (the CI judges the code, not the machine's speed).
    let busy = server.wait_status(10, |s| field(s, "solve_busy") == "true");
    let (count, first, solved_age) = (
        field(&busy, "solve_count").to_string(),
        value(&busy, "frame_id"),
        value(&busy, "solve_age_s"),
    );
    let start = Instant::now();
    let mut last = busy;
    while value(&last, "frame_id") < first + 2.0 || start.elapsed() < Duration::from_millis(1600) {
        assert!(
            start.elapsed() < Duration::from_secs(30),
            "neither new frames nor the resolution's end: {last}"
        );
        thread::sleep(Duration::from_millis(200));
        let status = server.status();
        if field(&status, "solve_count") != count {
            break;
        }
        last = status;
    }
    assert_eq!(field(&last, "solve_busy"), "true", "{last}");
    assert_eq!(field(&last, "solve_count"), count, "{last}");
    assert!(
        value(&last, "frame_id") >= first + 2.0,
        "the view did not go on during the resolution: from frame {first} to {last}"
    );
    assert!(
        value(&last, "solve_age_s") >= solved_age + 1.5,
        "the last resolution's age does not grow: {last}"
    );
    // The resolution ends, later than its frame: a newer frame solved, the view never waited.
    let status = server.wait_status(30, |s| field(s, "solve_count") != count);
    assert!(value(&status, "solve_frame_id") > 1.0, "{status}");
    drop(server);
    kill_cams(&frames_dir);
    let _ = fs::remove_dir_all(&dir);
}
