// SOURCE: cyclops — 4_Firmware/corpus/src/main.rs
// AUTHOR: engineer
// DATE: 2026-10-12
// STATUS: active

//! `cyclops-corpus`: prints what the real-sky corpus needs (`plan`), or solves and judges it
//! (`check`). A host tool, run by `4_Firmware/ci/real-corpus.sh`.

use std::process::ExitCode;

use cyclops_corpus::args::{self, Command, USAGE};
use cyclops_corpus::check;
use cyclops_corpus::manifest::Manifest;

fn main() -> ExitCode {
    let argv: Result<Vec<String>, _> = std::env::args_os()
        .skip(1)
        .map(|arg| arg.into_string())
        .collect();
    let parsed = match argv {
        Ok(argv) => args::parse(&argv).map_err(|error| error.to_string()),
        Err(arg) => Err(format!("argument {arg:?} is not UTF-8")),
    };
    let command = match parsed {
        Ok(command) => command,
        Err(error) => {
            eprintln!("cyclops-corpus: {error}\n\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    let manifest = Manifest::builtin();
    match command {
        Command::Help => {
            print!("{USAGE}");
            ExitCode::SUCCESS
        }
        Command::Plan => {
            for band in manifest.bands() {
                println!("band {} {} {}", band.name, band.min_deg, band.max_deg);
            }
            for image in &manifest.images {
                println!(
                    "image {} {} {}",
                    image.file,
                    image.sha256,
                    manifest.url(image)
                );
            }
            ExitCode::SUCCESS
        }
        Command::Check {
            images,
            databases,
            reference,
        } => {
            let rows = check::run(&manifest, &images, &databases, &reference);
            for row in &rows {
                println!("{}", check::detail_line(row));
            }
            println!();
            print!("{}", check::table(&rows));
            println!();
            print!("{}", check::known_report(&rows));
            println!();
            let tally = check::Tally::of(&rows.iter().map(check::Row::status).collect::<Vec<_>>());
            let failures = check::assess(&tally, manifest.floor.as_ref());
            match &manifest.floor {
                Some(floor) => println!(
                    "asserted: no false solution; at least {} right (floor measured on {} at {}, band margin ±{}%)",
                    floor.right,
                    floor.date,
                    floor.commit,
                    manifest.margin * 100.0
                ),
                None => println!(
                    "asserted: no false solution; no floor yet (band margin ±{}%)",
                    manifest.margin * 100.0
                ),
            }
            if failures.is_empty() {
                println!("corpus: pass");
                ExitCode::SUCCESS
            } else {
                for failure in &failures {
                    eprintln!("cyclops-corpus: {failure}");
                }
                ExitCode::FAILURE
            }
        }
    }
}
