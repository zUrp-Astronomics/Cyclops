// SOURCE: cyclops — 4_Firmware/bench/tests/run.rs
// AUTHOR: engineer
// DATE: 2026-10-15
// STATUS: active

//! The program end to end, on a PC: `cyclops-bench run` and `verify` against fake variants of
//! cyclops-solve (shell scripts that print what it prints), with a fake GNU time and a fake
//! `/sys`, then the pages the server makes of what was kept.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use cyclops_bench::http::{Site, page};
use cyclops_bench::run::{Status, runs, status};
use cyclops_bench::system::System;

const BENCH: &str = env!("CARGO_BIN_EXE_cyclops-bench");

struct Card {
    root: PathBuf,
}

fn script(path: &Path, body: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, format!("#!/bin/sh\n{body}")).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

fn sha256(path: &Path) -> String {
    let out = Command::new("sha256sum").arg(path).output().unwrap();
    String::from_utf8(out.stdout).unwrap()[..64].to_owned()
}

/// A solver that answers the frame's pointing, read from its file name (`ra_dec_roll.cyraw`),
/// offset by `offset` degrees in right ascension.
fn solver(offset: f64) -> String {
    format!(
        r#"frame="$6"
name=$(basename "$frame" .cyraw)
ra=$(echo "$name" | cut -d_ -f1); dec=$(echo "$name" | cut -d_ -f2); roll=$(echo "$name" | cut -d_ -f3)
echo "database=$3 load_ms=5.0 stars=10 patterns=20 band_deg=20.000..24.000"
echo "params match_threshold=1e-5 fov_deg=$5"
ra=$(awk "BEGIN {{ print $ra + {offset} }}")
echo "frame=$frame sensor_timestamp_ns=1 stars=100 extraction_ms=10.0 solve_ms=1.0 total_ms=11.0 result=solved ra_deg=$ra dec_deg=$dec roll_deg=$roll fov_deg=$5 matched=50 mirrored=false"
"#
    )
}

impl Card {
    /// A card with variants `(name, body of its cyclops-solve)`, two frames, and a cpufreq tree
    /// that offers `performance`.
    fn new(name: &str, variants: &[(&str, &str)]) -> Card {
        let root =
            std::env::temp_dir().join(format!("cyclops-bench-it-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        let mut list = String::new();
        for (variant, body) in variants {
            let binary = root.join("lib").join(variant).join("cyclops-solve");
            script(&binary, body);
            list.push_str(&format!(
                "variant={variant} target=fake linkage=static libc=none linker=none cargo_env=\"\" rustflags=\"\" binary={variant}/cyclops-solve size=1 sha256={} checked=none about=\"fake {variant}\"\n",
                sha256(&binary)
            ));
        }
        fs::write(root.join("lib/variants.txt"), list).unwrap();
        fs::create_dir_all(root.join("share/frames")).unwrap();
        let mut frames = String::new();
        for (frame, ra, dec, roll) in [("orion", 83.8, -1.2, 0.0), ("crux", 187.5, -60.0, 180.0)] {
            let file = format!("frames/{ra}_{dec}_{roll}.cyraw");
            fs::write(root.join("share").join(&file), "frame").unwrap();
            frames.push_str(&format!(
                "image={frame} sensor=imx296 size=1456x1088 format=R10_CSI2P frame={file} db=db/x.t3db fov_deg=17.84 ra_deg={ra} dec_deg={dec} roll_deg={roll}\n"
            ));
        }
        fs::write(root.join("share/frames.txt"), frames).unwrap();
        // GNU time, as the bench calls it: -f FORMAT -o FILE COMMAND...
        script(
            &root.join("bin/time"),
            "shift 2; out=$2; shift 2\n\"$@\"; status=$?\necho \"cyclops-bench rss_kb=4321\" > \"$out\"\nexit $status\n",
        );
        let cpufreq = root.join("sys/sys/devices/system/cpu/cpufreq/policy0");
        fs::create_dir_all(&cpufreq).unwrap();
        for (file, text) in [
            ("scaling_governor", "ondemand\n"),
            ("scaling_available_governors", "ondemand performance\n"),
            ("cpuinfo_max_freq", "1000000\n"),
            ("cpuinfo_min_freq", "600000\n"),
            ("cpuinfo_cur_freq", "1000000\n"),
        ] {
            fs::write(cpufreq.join(file), text).unwrap();
        }
        let zone = root.join("sys/sys/class/thermal/thermal_zone0");
        fs::create_dir_all(&zone).unwrap();
        fs::write(zone.join("type"), "cpu-thermal\n").unwrap();
        fs::write(zone.join("temp"), "45000\n").unwrap();
        fs::create_dir_all(root.join("etc")).unwrap();
        fs::write(root.join("etc/build.txt"), "commit: test-commit\n").unwrap();
        fs::write(root.join("etc/ssh.txt"), "ssh: off\n").unwrap();
        Card { root }
    }

    fn options(&self) -> Vec<String> {
        let p = |rel: &str| self.root.join(rel).to_string_lossy().into_owned();
        [
            ("--state", p("state")),
            ("--runtime", p("run")),
            ("--build-info", p("etc/build.txt")),
            ("--ssh", p("etc/ssh.txt")),
            ("--variants", p("lib/variants.txt")),
            ("--frames", p("share/frames.txt")),
            ("--sys-root", p("sys")),
            ("--time", p("bin/time")),
        ]
        .into_iter()
        .flat_map(|(k, v)| [k.to_owned(), v])
        .collect()
    }

    fn run(&self, extra: &[&str]) -> Output {
        Command::new(BENCH)
            .arg("run")
            .args(self.options())
            .args([
                "--settle",
                "0",
                "--min-rounds",
                "2",
                "--max-rounds",
                "2",
                "--estimate",
                "1",
            ])
            .args(extra)
            .output()
            .unwrap()
    }

    fn site(&self) -> Site {
        Site {
            state: self.root.join("state"),
            build_info: self.root.join("etc/build.txt"),
            ssh: self.root.join("etc/ssh.txt"),
            system: System::new(self.root.join("sys")),
        }
    }
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn a_measurement_ranks_the_right_variants_and_flags_the_wrong_one() {
    let card = Card::new("rank", &[("R", &solver(0.0)), ("W", &solver(0.5))]);
    let output = card.run(&[]);
    assert!(output.status.success(), "{}", stderr(&output));

    let kept = runs(&card.root.join("state"));
    assert_eq!(kept.len(), 1);
    assert_eq!(status(&kept[0].1), Status::Complete);
    // A warm-up round and two measured rounds of 2 variants × 2 frames, a block per variant.
    let passes = fs::read_to_string(kept[0].1.join("passes.txt")).unwrap();
    assert_eq!(
        passes.lines().filter(|l| l.starts_with("pass ")).count(),
        12
    );
    assert_eq!(
        passes.lines().filter(|l| l.starts_with("block ")).count(),
        6
    );
    assert!(passes.contains("rss_kb=4321"), "{passes}");
    assert!(passes.contains("temp_before_c=45.0"), "{passes}");

    let results = page(&card.site(), "/");
    assert_eq!(results.code, 200);
    assert!(!results.refresh);
    let body = results.body;
    assert!(
        body.contains("run 1: COMPLETE — 2 measured rounds of 4 passes"),
        "{body}"
    );
    assert!(body.contains("commit: test-commit"), "{body}");
    assert!(body.contains("ssh: off"), "{body}");
    assert!(body.contains("\n1    R "), "{body}");
    assert!(body.contains("not ranked: W is WRONG"), "{body}");
    assert!(body.contains("0.5000° ra"), "{body}");
    assert!(
        body.contains("governor: ondemand at boot; performance set for the measurement (policy0)"),
        "{body}"
    );
    assert!(body.contains("throttling: none detected"), "{body}");
    // The governor is put back.
    let governor = card
        .root
        .join("sys/sys/devices/system/cpu/cpufreq/policy0/scaling_governor");
    assert_eq!(fs::read_to_string(governor).unwrap().trim(), "ondemand");

    assert!(
        page(&card.site(), "/passes")
            .body
            .contains("pass round=2 variant=W")
    );
    assert!(
        page(&card.site(), "/runs")
            .body
            .contains("/runs/1: complete")
    );
    assert!(
        page(&card.site(), "/runs/1/passes")
            .body
            .contains("block round=0")
    );
    assert_eq!(page(&card.site(), "/runs/7").code, 404);
    assert_eq!(page(&card.site(), "/nothing").code, 404);
}

#[test]
fn a_complete_measurement_is_kept_and_again_measures_anew() {
    let card = Card::new("again", &[("R", &solver(0.0))]);
    assert!(card.run(&[]).status.success());
    let kept = card.run(&[]);
    assert!(kept.status.success());
    assert!(
        stderr(&kept).contains("complete and kept"),
        "{}",
        stderr(&kept)
    );
    assert_eq!(runs(&card.root.join("state")).len(), 1);
    assert!(card.run(&["--again"]).status.success());
    let kept = runs(&card.root.join("state"));
    assert_eq!(kept.len(), 2);
    assert_eq!(status(&kept[1].1), Status::Complete);
}

#[test]
fn a_measurement_cut_short_is_kept_as_interrupted() {
    let card = Card::new("cut", &[("R", &solver(0.0))]);
    let dir = card.root.join("state/runs/1");
    fs::create_dir_all(&dir).unwrap();
    // A pid that cannot be a live cyclops-bench.
    fs::write(
        dir.join("status"),
        "running pid=4194999 boot=a-boot-before\n",
    )
    .unwrap();
    fs::write(dir.join("progress.txt"), "half of it\n").unwrap();
    assert!(card.run(&[]).status.success());
    let kept = runs(&card.root.join("state"));
    assert_eq!(status(&kept[0].1), Status::Interrupted);
    assert_eq!(status(&kept[1].1), Status::Complete);
    let old = page(&card.site(), "/runs/1").body;
    assert!(
        old.contains("INTERRUPTED") && old.contains("half of it"),
        "{old}"
    );
}

#[test]
fn a_crash_and_a_hang_are_wrong_and_do_not_stop_the_measurement() {
    let card = Card::new(
        "crash",
        &[
            ("R", &solver(0.0)),
            ("K", "echo \"database=x load_ms=1.0\"\nkill -SEGV $$\n"),
            ("H", "sleep 30\n"),
        ],
    );
    let output = card.run(&["--timeout", "1", "--min-rounds", "1", "--max-rounds", "1"]);
    assert!(output.status.success(), "{}", stderr(&output));
    let body = page(&card.site(), "/").body;
    assert!(body.contains("not ranked: K is WRONG"), "{body}");
    assert!(body.contains("not ranked: H is WRONG"), "{body}");
    assert!(body.contains("killed after 1 s"), "{body}");
    assert!(body.contains("\n1    R "), "{body}");
}

#[test]
fn a_binary_that_is_not_the_built_one_is_not_measured() {
    let card = Card::new("corrupt", &[("R", &solver(0.0)), ("C", &solver(0.0))]);
    let list = fs::read_to_string(card.root.join("lib/variants.txt")).unwrap();
    let c_line = list.lines().nth(1).unwrap();
    let sha = &c_line[c_line.find("sha256=").unwrap() + 7..][..64];
    fs::write(
        card.root.join("lib/variants.txt"),
        list.replace(sha, &"0".repeat(64)),
    )
    .unwrap();
    assert!(card.run(&[]).status.success());
    let body = page(&card.site(), "/").body;
    assert!(body.contains("not ranked: C was not measured"), "{body}");
    assert!(
        body.contains("C imx") || body.contains("C orion: no measured pass"),
        "{body}"
    );
}

#[test]
fn verify_says_right_or_wrong_by_its_exit_code() {
    let card = Card::new("verify", &[("R", &solver(0.0)), ("W", &solver(0.02))]);
    let verify = |variant: &str| {
        Command::new(BENCH)
            .args(["verify", "--variants"])
            .arg(card.root.join("lib/variants.txt"))
            .arg("--frames")
            .arg(card.root.join("share/frames.txt"))
            .args(["--variant", variant, "--wrapper", "env"])
            .output()
            .unwrap()
    };
    let right = verify("R");
    let text = String::from_utf8_lossy(&right.stdout);
    assert!(right.status.success(), "{text}");
    assert!(text.contains("cyclops-solve: frame="), "{text}");
    assert!(
        text.contains("verify variant=R wrapper=\"env\" frames=2 verdict=right"),
        "{text}"
    );
    let wrong = verify("W");
    let text = String::from_utf8_lossy(&wrong.stdout);
    assert_eq!(wrong.status.code(), Some(1), "{text}");
    assert!(text.contains("verdict=WRONG"), "{text}");
    assert_eq!(verify("nothing").status.code(), Some(1));
}

#[test]
fn bad_arguments_are_refused() {
    for args in [
        &["frobnicate"][..],
        &["run", "--min-rounds", "0"],
        &["run", "--settle"],
        &["run", "--what", "1"],
    ] {
        let output = Command::new(BENCH).args(args).output().unwrap();
        assert!(!output.status.success(), "{args:?}");
    }
    let help = Command::new(BENCH).arg("help").output().unwrap();
    assert!(help.status.success());
    assert!(String::from_utf8_lossy(&help.stdout).contains("cyclops-bench serve"));
}
