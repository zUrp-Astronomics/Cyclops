// SOURCE: cyclops — 4_Firmware/stardb/src/main.rs
// AUTHOR: engineer
// DATE: 2026-10-11
// STATUS: active

//! `cyclops-stardb`: generates the tetra3 databases of Cyclops from the pinned catalogue, and
//! checks a database against its record. A host tool: it runs on a PC or in CI, not on the Pi.

use std::fs;
use std::path::Path;
use std::process::ExitCode;

use cyclops_stardb::args::{self, Command};
use cyclops_stardb::catalog;
use cyclops_stardb::generate::generate;
use cyclops_stardb::params::Params;
use cyclops_stardb::record::Record;
use cyclops_stardb::record_path;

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
            eprintln!("cyclops-stardb: {error}\n\n{}", args::USAGE);
            return ExitCode::from(2);
        }
    };
    match run(command) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("cyclops-stardb: {error}");
            ExitCode::from(1)
        }
    }
}

fn run(command: Command) -> Result<(), String> {
    match command {
        Command::Help => {
            print!("{}", args::USAGE);
            Ok(())
        }
        Command::Catalog => {
            println!("package={}", catalog::PACKAGE);
            println!("version={}", catalog::PACKAGE_VERSION);
            println!("sdist_url={}", catalog::SDIST_URL);
            println!("sdist_sha256={}", catalog::SDIST_SHA256);
            println!("sdist_member={}", catalog::SDIST_MEMBER);
            println!("file_bytes={}", catalog::FILE_BYTES);
            println!("file_sha256={}", catalog::FILE_SHA256);
            Ok(())
        }
        Command::Check { database } => check(&database),
        Command::Generate {
            catalog,
            params,
            out,
        } => write(&catalog, &params, &out),
        Command::Regenerate {
            catalog,
            record,
            out,
        } => {
            let record = read_record(&record)?;
            write(&catalog, &record.params, &out)
        }
    }
}

fn read_record(path: &Path) -> Result<Record, String> {
    let text = fs::read_to_string(path)
        .map_err(|error| format!("cannot read the record {}: {error}", path.display()))?;
    Record::parse(&text).map_err(|error| format!("record {}: {error}", path.display()))
}

fn write(catalog: &Path, params: &Params, out: &Path) -> Result<(), String> {
    let generated = generate(catalog, params).map_err(|error| error.to_string())?;
    fs::write(out, &generated.bytes)
        .map_err(|error| format!("cannot write {}: {error}", out.display()))?;
    let record = record_path(out);
    fs::write(&record, generated.record.render())
        .map_err(|error| format!("cannot write {}: {error}", record.display()))?;
    eprintln!("{}", summary(out, &generated.record));
    Ok(())
}

fn check(database: &Path) -> Result<(), String> {
    let record = read_record(&record_path(database))?;
    let bytes = fs::read(database)
        .map_err(|error| format!("cannot read {}: {error}", database.display()))?;
    record
        .check(&bytes)
        .map_err(|mismatch| format!("{}: {mismatch}", database.display()))?;
    eprintln!("{}", summary(database, &record));
    Ok(())
}

fn summary(database: &Path, record: &Record) -> String {
    format!(
        "{}: band {}° to {}°, {} stars to magnitude {}, {} patterns, {} bytes, SHA-256 {}",
        database.display(),
        record.params.min_fov_deg,
        record.params.max_fov_deg,
        record.stars,
        record.star_max_magnitude_applied,
        record.patterns,
        record.database_bytes,
        record.database_sha256
    )
}
