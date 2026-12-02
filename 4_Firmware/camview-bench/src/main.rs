// SOURCE: cyclops — 4_Firmware/camview-bench/src/main.rs
// AUTHOR: engineer
// DATE: 2026-10-17 (#151)
// STATUS: active — a BENCH TOOL, throwaway
//
// camview-bench: the live camera view of the hand controller's image (#151). A web page on TCP
// port 808 (http://cyclops-shc.local:808/) that shows what the camera sees, refreshed by itself
// about once a second: the full field (binned 2 x 2) or the centre at 1:1 (480 x 360), the
// contrast stretched, the age of the last frame (in alert when the stream is cut), and Brenner's
// sharpness of the centre with its best value, for the focusing of the lens. It runs Raspberry
// Pi's `cam`, the sensor bounded to one frame a second, the auto-exposure off; the exposure and the
// gain are set in /etc/default/camview-bench or from the page. Started at boot by
// /etc/init.d/S60camview-bench, after S20isp; `/etc/init.d/S60camview-bench stop` frees the
// camera for the procedures on the card. Journal: syslog, tags `camview-bench`, `camview-run`.
//
// Since #403, for the first night: where the camera points — the newest frame solved by
// cyclops-solve's library (the database and field of --db and --fov), on a thread of its own, its
// right ascension, declination, roll, field and age, or why it fails; the azimuth and height of the
// solved centre, from the browser's time (which sets the Pi's clock with --set-clock) and the site
// entered on the page — and the frames saved on demand (« save ») or all of them (« continuous »,
// off at the start), as .cyraw with a .txt sidecar in /data/camview, above a floor of 100 MB free.
//
// It is a bench tool and leaves in one block: E-2's camera process and the webapp's focusing slice
// replace it. ITS OWN FILES: 4_Firmware/camview-bench/ (this crate) and
// 4_Firmware/image/br2-external/package/camview-bench/ (its Buildroot package: the build, the init
// script, its supervisor, its defaults). ITS ANCHORS ELSEWHERE, to remove with them:
//   - 4_Firmware/Cargo.toml: the member "camview-bench" and its line in the header; Cargo.lock: the
//     package cyclops-camview-bench;
//   - 4_Firmware/image/br2-external/Config.in: its `source` line and its mention in the header;
//   - 4_Firmware/image/br2-external/configs/cyclops_shc_zero2w_defconfig: BR2_PACKAGE_CAMVIEW_BENCH
//     and its comment;
//   - 4_Firmware/ci/image-shc.sh: camview_checks, its call, its lines in image_before_build and
//     image_build_info, its paragraph in the header;
//   - 4_Firmware/capture/README.md ("Trial on the Pi") and 4_Firmware/solve/README.md ("On the Pi"):
//     the lines that stop it before the trial and start it after, beside S35shc's;
//   - 4_Firmware/image/br2-external/board/zero2w-shc/overlay/etc/avahi/services/http.service: the
//     whole file (the shc image's http announcement, pointing at port 808); without it, the image
//     falls back to board/zero2w/'s announcement of port 80;
//   - 4_Firmware/image/README.md: its bullet in "What it carries" of the hand controller's image,
//     and its step in "What the human checks on the card" (#403, the first night);
//   - the directory /data/camview on the card, which it makes: the frames saved and the site, not
//     in the repository.
//   - CLAUDE.md (root), section "## Harness": its two lines, 4_Firmware/camview-bench/tests and
//     4_Firmware/camview-bench/Cargo.toml.

use std::net::TcpListener;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;
use std::thread;

use cyclops_camview_bench::capture::{self, Config, Settings};
use cyclops_camview_bench::http;
use cyclops_camview_bench::hub::{Geometry, Hub};
use cyclops_camview_bench::save::{self, SaveConfig};
use cyclops_camview_bench::solving::{self, SolveConfig};

const USAGE: &str = "\
usage: camview-bench [OPTIONS]
  A bench tool: the live view of the camera, over http; where it points; its frames saved.
  --listen ADDRESS       where the page is served (default 0.0.0.0:808)
  --exposure-us N        the exposure, µs (default 30000)
  --gain G               the analogue gain (default 3.55)
  --cam PATH             libcamera's cam (default /usr/bin/cam)
  --camera ID            the camera, as cam --camera takes it (default 1)
  --stream SPEC          the stream, as cam --stream takes it, with its width= and height=
                         (default role=raw,width=1456,height=1088,pixelformat=R10_CSI2P)
  --frames-dir DIR       where cam writes its frames, in RAM (default /dev/shm/camview-bench)
  --no-cam-metadata      cam without --metadata (the saved frames then carry the settings asked)
  --db FILE.t3db         the plate-solving database, its record beside it (none: no resolution)
  --fov DEG              the horizontal field of the lens on the sensor (default 17.84)
  --solve-threads N      the solver's threads (default 1)
  --save-dir DIR         where the frames are saved (default /data/camview)
  --floor-mb N           the free space kept there, MB (default 100)
  --site-file FILE       where the site is kept (default SAVE-DIR/site.txt)
  --set-clock            a browser's time sets the Pi's clock if they disagree (root)
  --free-bytes-from FILE for the tests: the free space, in bytes, read from FILE
  --solve-pause-ms N     for the tests: each resolution held N ms longer (slower than the frames)
  --no-time-bound        for the tests: no time bound on a resolution, however slow the machine
                         (default: cyclops-solve's, 5 s)
  --check                print the configuration and the capture script, and exit
  --version, --help
";

const DEFAULT_LISTEN: &str = "0.0.0.0:808";
const DEFAULT_STREAM: &str = "role=raw,width=1456,height=1088,pixelformat=R10_CSI2P";
/// The IMX296 behind the 16 mm lens (solve/README.md, "The database of the field").
const DEFAULT_FOV_DEG: f64 = 17.84;

struct Options {
    listen: String,
    exposure_us: u32,
    gain: f64,
    cam: PathBuf,
    camera: String,
    stream: String,
    frames_dir: PathBuf,
    metadata: bool,
    db: Option<PathBuf>,
    fov_deg: f64,
    solve_threads: usize,
    solve_pause_ms: u64,
    no_time_bound: bool,
    save_dir: PathBuf,
    floor_mb: u64,
    site_file: Option<PathBuf>,
    set_clock: bool,
    free_from: Option<PathBuf>,
    check: bool,
}

fn number<T: std::str::FromStr>(arg: &str, value: String) -> Result<T, String> {
    value.parse().map_err(|_| format!("{arg} {value}"))
}

fn parse(args: &[String]) -> Result<Option<Options>, String> {
    let mut options = Options {
        listen: DEFAULT_LISTEN.to_string(),
        exposure_us: Settings::DEFAULT.exposure_us,
        gain: Settings::DEFAULT.gain,
        cam: PathBuf::from("/usr/bin/cam"),
        camera: "1".to_string(),
        stream: DEFAULT_STREAM.to_string(),
        frames_dir: capture::default_frames_dir().to_path_buf(),
        metadata: true,
        db: None,
        fov_deg: DEFAULT_FOV_DEG,
        solve_threads: 1,
        solve_pause_ms: 0,
        no_time_bound: false,
        save_dir: PathBuf::from(save::DEFAULT_DIR),
        floor_mb: save::DEFAULT_FLOOR_MB,
        site_file: None,
        set_clock: false,
        free_from: None,
        check: false,
    };
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        let mut value = || {
            args.next()
                .cloned()
                .ok_or_else(|| format!("{arg} needs a value"))
        };
        match arg.as_str() {
            "--help" | "-h" => {
                print!("{USAGE}");
                return Ok(None);
            }
            "--version" => {
                println!("camview-bench {}", env!("CARGO_PKG_VERSION"));
                return Ok(None);
            }
            "--check" => options.check = true,
            "--listen" => options.listen = value()?,
            "--exposure-us" => options.exposure_us = number(arg, value()?)?,
            "--gain" => options.gain = number(arg, value()?)?,
            "--cam" => options.cam = PathBuf::from(value()?),
            "--camera" => options.camera = value()?,
            "--stream" => options.stream = value()?,
            "--frames-dir" => options.frames_dir = PathBuf::from(value()?),
            "--no-cam-metadata" => options.metadata = false,
            "--db" => options.db = Some(PathBuf::from(value()?)),
            "--fov" => {
                options.fov_deg = number(arg, value()?)?;
                if !(options.fov_deg.is_finite() && options.fov_deg > 0.0) {
                    return Err(format!("--fov {}: a field in degrees", options.fov_deg));
                }
            }
            "--solve-threads" => {
                options.solve_threads = number(arg, value()?)?;
                cyclops_solve::solver::check_threads(options.solve_threads)?;
            }
            "--solve-pause-ms" => options.solve_pause_ms = number(arg, value()?)?,
            "--save-dir" => options.save_dir = PathBuf::from(value()?),
            "--floor-mb" => options.floor_mb = number(arg, value()?)?,
            "--site-file" => options.site_file = Some(PathBuf::from(value()?)),
            "--set-clock" => options.set_clock = true,
            "--no-time-bound" => options.no_time_bound = true,
            "--free-bytes-from" => options.free_from = Some(PathBuf::from(value()?)),
            other => return Err(format!("unknown argument {other}")),
        }
    }
    Ok(Some(options))
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let options = match parse(&args) {
        Ok(Some(options)) => options,
        Ok(None) => return ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("camview-bench: {error}\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    let settings = match Settings::new(options.exposure_us, options.gain) {
        Ok(settings) => settings,
        Err(error) => {
            eprintln!("camview-bench: {error}");
            return ExitCode::from(2);
        }
    };
    let (width, height) = match Config::size_of(&options.stream) {
        Ok(size) => size,
        Err(error) => {
            eprintln!("camview-bench: {error}");
            return ExitCode::from(2);
        }
    };
    let geometry = Geometry {
        width,
        height,
        pixel_format: Config::pixel_format_of(&options.stream)
            .unwrap_or_else(|| "R10_CSI2P".to_string()),
    };
    let config = Config {
        cam: options.cam,
        camera: options.camera,
        stream: options.stream,
        width,
        height,
        frames_dir: options.frames_dir,
        metadata: options.metadata,
    };
    let site_file = options
        .site_file
        .unwrap_or_else(|| options.save_dir.join("site.txt"));
    let save = SaveConfig {
        dir: options.save_dir,
        floor_bytes: options.floor_mb.saturating_mul(1_000_000),
        free_from: options.free_from,
    };
    let solve = options.db.map(|db| SolveConfig {
        db,
        fov_deg: options.fov_deg,
        threads: options.solve_threads,
        pause: std::time::Duration::from_millis(options.solve_pause_ms),
        time_budget: if options.no_time_bound {
            cyclops_solve::solver::NO_TIME_BOUND
        } else {
            cyclops_solve::solver::DEFAULT_TIME_BUDGET
        },
    });
    if options.check {
        println!("version {}", env!("CARGO_PKG_VERSION"));
        println!("listen {}", options.listen);
        println!(
            "cam {} {}",
            config.cam.display(),
            config.cam_args().join(" ")
        );
        println!("frame {width} x {height} {}", geometry.pixel_format);
        println!("exposure_us {}", settings.exposure_us);
        println!("gain {}", settings.gain);
        match &solve {
            Some(solve) => println!(
                "solve {} fov {} threads {}",
                solve.db.display(),
                solve.fov_deg,
                solve.threads
            ),
            None => println!("solve none"),
        }
        println!("save {} floor_mb {}", save.dir.display(), options.floor_mb);
        println!("site {}", site_file.display());
        println!("set_clock {}", options.set_clock);
        print!("{}", capture::script(settings));
        return ExitCode::SUCCESS;
    }
    let listener = match TcpListener::bind(&options.listen) {
        Ok(listener) => listener,
        Err(error) => {
            eprintln!(
                "camview-bench: cannot listen on {}: {error}",
                options.listen
            );
            return ExitCode::FAILURE;
        }
    };
    match listener.local_addr() {
        Ok(address) => eprintln!("listening on {address}"),
        Err(_) => eprintln!("listening on {}", options.listen),
    }
    let hub = Hub::new(
        settings,
        geometry,
        save,
        solve,
        options.set_clock,
        site_file,
    );
    if let Some(site) = save::read_site(&hub.site_file) {
        eprintln!(
            "site {}° N, {}° E, from {}",
            site.lat_deg,
            site.lon_deg,
            hub.site_file.display()
        );
        hub.lock().site = Some(site);
    }
    {
        let hub = Arc::clone(&hub);
        thread::spawn(move || {
            http::serve(hub, listener);
        });
    }
    {
        let hub = Arc::clone(&hub);
        thread::spawn(move || solving::run(&hub));
    }
    {
        let hub = Arc::clone(&hub);
        thread::spawn(move || save::run_continuous(&hub));
    }
    // The capture never returns: if its thread ends, it panicked, and the process ends with it, to
    // be started again by its supervisor (camview-run), which a page without frames would not be.
    let capture = thread::spawn(move || {
        capture::run(&config, &hub);
    });
    let _ = capture.join();
    eprintln!("camview-bench: the capture stopped (a panic): exiting");
    ExitCode::FAILURE
}
