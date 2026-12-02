// SOURCE: cyclops — 4_Firmware/lx200/tests/program.rs, the program cyclops-lx200 as it is run
// AUTHOR: engineer
// DATE: 2026-10-18
// STATUS: active
//
// The binary built by cargo (`CARGO_BIN_EXE_cyclops-lx200`), run as the image runs it: its
// arguments, their bounds and refusals (exit 2, the message on stderr), `--version`, `--help`, the
// configuration `--check` prints; then its server, on an ephemeral port of 127.0.0.1 (`--listen`,
// never 4030 nor 9999), at the system's clock, its journal read on its standard output. Every
// wait is bounded in real time, the program killed at the end.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::process::{Child, Command, Output, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use cyclops_lx200::astro;

const EXE: &str = env!("CARGO_BIN_EXE_cyclops-lx200");

/// How long the program may take to start, or to answer: far above its milliseconds, so that a
/// loaded machine does not fail the test.
const BOUND: Duration = Duration::from_secs(20);

fn run(args: &[&str]) -> Output {
    Command::new(EXE).args(args).output().unwrap()
}

fn stdout(out: &Output) -> String {
    String::from_utf8(out.stdout.clone()).unwrap()
}

/// `--check`'s `mount` line, for the arguments given after the position.
fn mount_line(args: &[&str]) -> String {
    let out = run(&[&["--position", "83.633333,22.014444", "--check"], args].concat());
    assert!(out.status.success(), "{args:?}: {out:?}");
    stdout(&out)
        .lines()
        .find_map(|l| l.strip_prefix("mount ").map(str::to_string))
        .unwrap_or_else(|| panic!("{args:?}: no mount line: {out:?}"))
}

/// The arguments refused: exit 2, the reason on stderr, the usage after it.
fn refused(args: &[&str], reason: &str) {
    let out = run(&[&["--position", "83.633333,22.014444"], args, &["--check"]].concat());
    assert_eq!(out.status.code(), Some(2), "{args:?}: {out:?}");
    let err = String::from_utf8(out.stderr).unwrap();
    assert!(
        err.starts_with(&format!("cyclops-lx200: {reason}")),
        "{args:?}: {err}"
    );
    assert!(err.contains("usage:"), "{args:?}: {err}");
}

#[test]
fn version_and_help_are_answered_on_stdout() {
    let out = run(&["--version"]);
    assert!(out.status.success(), "{out:?}");
    assert_eq!(
        stdout(&out),
        format!("cyclops-lx200 {}\n", env!("CARGO_PKG_VERSION"))
    );
    for help in ["--help", "-h", "help"] {
        let out = run(&[help]);
        assert!(out.status.success(), "{help}: {out:?}");
        let text = stdout(&out);
        assert!(
            text.starts_with("usage:\n  cyclops-lx200 --position RA,DEC"),
            "{text}"
        );
        assert!(text.contains("--slew-seconds S"), "{text}");
        assert!(out.stderr.is_empty(), "{out:?}");
    }
}

#[test]
fn the_mount_line_says_the_defaults_and_the_arguments_given() {
    assert_eq!(
        mount_line(&["--site", "48.85,2.35"]),
        "simulated position (no mount): RA 83.633333° Dec +22.014444° J2000 at start, goto in \
         8.0 s, minimum altitude -10.0°, site +48.850000° N +2.350000° E"
    );
    assert!(
        mount_line(&[
            "--site",
            "48.85,2.35",
            "--slew-seconds",
            "2.5",
            "--minimum-altitude",
            "-20"
        ])
        .contains("goto in 2.5 s, minimum altitude -20.0°,")
    );
}

#[test]
fn the_site_s_bounds_and_its_longitude_east_negative_above_180() {
    // A longitude in (180, 360] is written east-negative: 357.65° is −2.35° E.
    for (lon, east) in [
        ("2.35", "+2.350000° E"),
        ("357.65", "-2.350000° E"),
        ("180", "+180.000000° E"),
        ("180.5", "-179.500000° E"),
        ("360", "+0.000000° E"),
        ("-180", "-180.000000° E"),
    ] {
        let line = mount_line(&["--site", &format!("48.85,{lon}")]);
        assert!(
            line.ends_with(&format!("site +48.850000° N {east}")),
            "{lon}: {line}"
        );
    }
    assert!(mount_line(&["--site", "-90,0"]).ends_with("site -90.000000° N +0.000000° E"));
    assert!(mount_line(&["--site", "90,0"]).ends_with("site +90.000000° N +0.000000° E"));
    for bad in ["95,2.35", "-90.5,2.35", "48.85,360.5", "48.85,-180.5"] {
        refused(
            &["--site", bad],
            "--site: latitude in [-90, 90], longitude in [-180, 360]",
        );
    }
    refused(&["--site", "48.85"], "--site: two numbers");
    refused(&["--site", "48.85,east"], "--site: 'east' is not a number");
}

#[test]
fn the_goto_time_is_0_to_3600_seconds() {
    for ok in [
        ("0", "goto in 0.0 s,"),
        ("3600", "goto in 3600.0 s,"),
        ("8", "goto in 8.0 s,"),
    ] {
        let line = mount_line(&["--site", "48.85,2.35", "--slew-seconds", ok.0]);
        assert!(line.contains(ok.1), "{ok:?}: {line}");
    }
    for bad in ["-1", "-0.5", "3601", "nan", "inf", "eight"] {
        refused(
            &["--site", "48.85,2.35", "--slew-seconds", bad],
            &format!("--slew-seconds: 0 to 3600, not '{bad}'"),
        );
    }
}

#[test]
fn the_minimum_altitude_is_minus_90_to_90() {
    for ok in [("-90", "-90.0°"), ("0", "+0.0°"), ("90", "+90.0°")] {
        let line = mount_line(&["--site", "48.85,2.35", "--minimum-altitude", ok.0]);
        assert!(
            line.contains(&format!("minimum altitude {},", ok.1)),
            "{ok:?}: {line}"
        );
    }
    for bad in ["-91", "91", "low"] {
        refused(
            &["--site", "48.85,2.35", "--minimum-altitude", bad],
            &format!("--minimum-altitude: -90 to 90, not '{bad}'"),
        );
    }
}

#[test]
fn the_mount_type_is_alt_az_unless_named() {
    let config = |args: &[&str]| {
        let out = run(&[
            &["--position", "83.6,22.0", "--site", "48.85,2.35", "--check"],
            args,
        ]
        .concat());
        assert!(out.status.success(), "{args:?}: {out:?}");
        stdout(&out)
    };
    assert!(config(&[]).contains("\nmount_type altaz\n"));
    for name in ["altaz", "fork-alt", "fork", "gem"] {
        assert!(
            config(&["--mount-type", name]).contains(&format!("\nmount_type {name}\n")),
            "{name}"
        );
    }
    for bad in ["eq", "GEM", ""] {
        refused(
            &["--site", "48.85,2.35", "--mount-type", bad],
            &format!("--mount-type: altaz, fork-alt, fork or gem, not '{bad}'"),
        );
    }
    let help = stdout(&run(&["--help"]));
    assert!(help.contains("--mount-type TYPE"), "{help}");
}

/// The program serving, killed when dropped; its standard output read line by line.
struct Serving {
    child: Child,
    lines: Receiver<String>,
}

impl Serving {
    fn start(args: &[&str]) -> Serving {
        let mut child = Command::new(EXE)
            .args(args)
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let out = BufReader::new(child.stdout.take().unwrap());
        let (tx, lines) = mpsc::channel();
        std::thread::spawn(move || {
            for line in out.lines().map_while(Result::ok) {
                if tx.send(line).is_err() {
                    return;
                }
            }
        });
        Serving { child, lines }
    }

    /// The next line of the journal that holds `needle`, within [`BOUND`] of real time.
    fn line_with(&self, needle: &str) -> String {
        let t0 = Instant::now();
        loop {
            let left = BOUND.saturating_sub(t0.elapsed());
            match self.lines.recv_timeout(left) {
                Ok(line) if line.contains(needle) => return line,
                Ok(_) => {}
                Err(e) => panic!("the program's journal never says '{needle}' ({e})"),
            }
        }
    }
}

impl Drop for Serving {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn system_now() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs_f64()
}

/// `MM/DD/YY` of a Unix time, as `:GC#` serves it.
fn mmddyy(unix: f64) -> String {
    let c = astro::civil_from_unix(unix);
    format!("{:02}/{:02}/{:02}#", c.month, c.day, c.year.rem_euclid(100))
}

/// The Unix time of an instant of the journal, `YYYY-MM-DDTHH:MM:SS.ffffffZ`.
fn unix_of(wall: &str) -> f64 {
    let field = |a: usize, b: usize| wall[a..b].parse::<i64>().unwrap();
    let days = astro::days_from_civil(field(0, 4), field(5, 7) as u32, field(8, 10) as u32);
    (days * 86_400 + field(11, 13) * 3600 + field(14, 16) * 60 + field(17, 19)) as f64
        + field(20, 26) as f64 / 1e6
}

#[test]
fn the_program_serves_its_listen_address_at_the_system_s_time() {
    let before = system_now();
    let program = Serving::start(&[
        "--position",
        "83.633333,22.014444",
        "--site",
        "48.85,2.35",
        "--listen",
        "127.0.0.1:0",
        "--slew-seconds",
        "0",
    ]);
    // Its first line: what it serves, and the system's clock, set (NTP has passed here).
    let first = program.line_with("cyclops-lx200 ");
    assert!(
        first.contains(" - c0 note cyclops-lx200 ")
            && first.contains("simulated position (no mount)")
            && first.contains(":SC answered one (1); clock "),
        "{first}"
    );
    assert!(first.ends_with(" (set)"), "{first}");
    let clock = first.rsplit("clock ").next().unwrap();
    let clock = unix_of(&clock[..27]);
    let after = system_now();
    assert!(
        before - 1.0 <= clock && clock <= after + 1.0,
        "{before} {clock} {after}"
    );
    // The journal's own instant, on the same clock.
    let wall = unix_of(&first[..27]);
    assert!(
        before - 1.0 <= wall && wall <= after + 1.0,
        "{before} {wall} {after}"
    );

    let listening = program.line_with("note listening on ");
    let addr = listening
        .rsplit("listening on ")
        .next()
        .unwrap()
        .to_string();
    assert!(addr.starts_with("127.0.0.1:"), "{listening}");
    let mut c = TcpStream::connect(&addr).unwrap();
    c.set_read_timeout(Some(BOUND)).unwrap();
    let mut ask = |frame: &[u8]| {
        c.write_all(frame).unwrap();
        let mut reply = Vec::new();
        let mut byte = [0u8; 1];
        while reply.last() != Some(&b'#') {
            c.read_exact(&mut byte).unwrap();
            reply.push(byte[0]);
        }
        String::from_utf8(reply).unwrap()
    };
    // Stellarium's J2000: the start position as given.
    assert_eq!(ask(b"#:GR#"), "05:34:32#");
    assert_eq!(ask(b"#:GD#"), "+22*00:52#");
    // The date of the system's clock (either side of a midnight passed meanwhile).
    let (before, date, after) = (system_now(), ask(b"#:GC#"), system_now());
    assert!(date == mmddyy(before) || date == mmddyy(after), "{date}");
    assert_eq!(ask(b"#:GVN#"), format!("{}#", env!("CARGO_PKG_VERSION")));
    // What it read and wrote, in its journal.
    program.line_with("rx \"#:GVN#\"");
}
