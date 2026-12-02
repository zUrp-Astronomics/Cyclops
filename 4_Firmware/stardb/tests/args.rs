// SOURCE: cyclops — 4_Firmware/stardb/tests/args.rs
// AUTHOR: engineer
// DATE: 2026-10-11 (--patterns-per-lattice-field refused, its 50 kept: 2026-10-19, #273)
// STATUS: active

//! The command line of `cyclops-stardb`: what it accepts, what it turns it into, what it refuses.

use std::path::PathBuf;

use cyclops_stardb::args::{ArgsError, Command, parse};
use cyclops_stardb::params::Params;

const BAND: [&str; 8] = [
    "--catalog",
    "gaia_merged.bin",
    "--min-fov",
    "20",
    "--max-fov",
    "24",
    "--out",
    "db/test.t3db",
];

fn generate(extra: &[&str]) -> Result<Command, ArgsError> {
    let mut all = vec!["generate"];
    all.extend_from_slice(&BAND);
    all.extend_from_slice(extra);
    parse(&all)
}

#[test]
fn generate_takes_the_band_and_tetra3_defaults() {
    assert_eq!(
        generate(&[]),
        Ok(Command::Generate {
            catalog: PathBuf::from("gaia_merged.bin"),
            params: Params::for_band(20.0, 24.0),
            out: PathBuf::from("db/test.t3db"),
        })
    );
}

#[test]
fn generate_takes_the_oversampling_override() {
    let mut params = Params::for_band(20.0, 24.0);
    params.lattice_field_oversampling = 10;
    match generate(&["--lattice-field-oversampling", "10"]) {
        Ok(Command::Generate { params: got, .. }) => assert_eq!(got, params),
        other => panic!("{other:?}"),
    }
}

/// `--patterns-per-lattice-field` is gone (#273: nothing passed it): a generated database takes
/// tetra3's 50, the value its record writes.
#[test]
fn generate_has_no_patterns_per_lattice_field_option() {
    assert_eq!(
        generate(&["--patterns-per-lattice-field", "20"]),
        Err(ArgsError::UnknownOption(
            "--patterns-per-lattice-field".to_string()
        ))
    );
    match generate(&[]) {
        Ok(Command::Generate { params, .. }) => assert_eq!(params.patterns_per_lattice_field, 50),
        other => panic!("{other:?}"),
    }
}

#[test]
fn generate_refuses_an_inverted_band() {
    let args = [
        "generate",
        "--catalog",
        "c.bin",
        "--min-fov",
        "24",
        "--max-fov",
        "20",
        "--out",
        "x.t3db",
    ];
    assert!(matches!(parse(&args), Err(ArgsError::Params(_))));
}

#[test]
fn generate_refuses_a_band_out_of_range() {
    let args = [
        "generate",
        "--catalog",
        "c.bin",
        "--min-fov",
        "0",
        "--max-fov",
        "20",
        "--out",
        "x.t3db",
    ];
    assert!(matches!(parse(&args), Err(ArgsError::Params(_))));
}

#[test]
fn generate_refuses_bad_values() {
    assert!(matches!(
        generate(&["--lattice-field-oversampling", "-3"]),
        Err(ArgsError::BadValue {
            option: "--lattice-field-oversampling",
            ..
        })
    ));
    let args = [
        "generate",
        "--catalog",
        "c.bin",
        "--min-fov",
        "inf",
        "--max-fov",
        "20",
        "--out",
        "x.t3db",
    ];
    assert!(matches!(
        parse(&args),
        Err(ArgsError::BadValue {
            option: "--min-fov",
            ..
        })
    ));
}

#[test]
fn generate_needs_every_required_option() {
    let args = [
        "generate",
        "--min-fov",
        "20",
        "--max-fov",
        "24",
        "--out",
        "x.t3db",
    ];
    assert_eq!(parse(&args), Err(ArgsError::MissingOption("--catalog")));
    let args = [
        "generate",
        "--catalog",
        "c",
        "--min-fov",
        "20",
        "--max-fov",
        "24",
    ];
    assert_eq!(parse(&args), Err(ArgsError::MissingOption("--out")));
}

#[test]
fn database_must_end_in_t3db() {
    let args = [
        "generate",
        "--catalog",
        "c.bin",
        "--min-fov",
        "20",
        "--max-fov",
        "24",
        "--out",
        "x.record",
    ];
    assert!(matches!(
        parse(&args),
        Err(ArgsError::BadValue {
            option: "--out",
            ..
        })
    ));
    assert!(matches!(
        parse(&["check", "x.bin"]),
        Err(ArgsError::BadValue {
            option: "check",
            ..
        })
    ));
}

#[test]
fn options_are_given_once() {
    assert_eq!(
        generate(&["--min-fov", "21"]),
        Err(ArgsError::Duplicate("--min-fov"))
    );
}

#[test]
fn regenerate_check_catalog_help() {
    assert_eq!(
        parse(&[
            "regenerate",
            "--catalog",
            "c.bin",
            "--record",
            "a.record",
            "--out",
            "b.t3db"
        ]),
        Ok(Command::Regenerate {
            catalog: PathBuf::from("c.bin"),
            record: PathBuf::from("a.record"),
            out: PathBuf::from("b.t3db"),
        })
    );
    assert_eq!(
        parse(&["check", "a.t3db"]),
        Ok(Command::Check {
            database: PathBuf::from("a.t3db")
        })
    );
    assert_eq!(parse(&["catalog"]), Ok(Command::Catalog));
    assert_eq!(parse(&["help"]), Ok(Command::Help));
}

#[test]
fn unknown_or_extra_arguments_are_refused() {
    assert_eq!(parse::<&str>(&[]), Err(ArgsError::NoCommand));
    assert_eq!(
        parse(&["solve"]),
        Err(ArgsError::UnknownCommand("solve".into()))
    );
    assert_eq!(
        parse(&["catalog", "x"]),
        Err(ArgsError::Unexpected("x".into()))
    );
    assert_eq!(
        generate(&["--magnitude", "7"]),
        Err(ArgsError::UnknownOption("--magnitude".into()))
    );
    assert_eq!(parse(&["check"]), Err(ArgsError::MissingValue("check")));
}
