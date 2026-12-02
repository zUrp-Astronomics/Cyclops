// SOURCE: cyclops — 4_Firmware/corpus/tests/args.rs
// AUTHOR: engineer
// DATE: 2026-10-12
// STATUS: active

//! The command line of `cyclops-corpus`.

use std::path::PathBuf;

use cyclops_corpus::args::{ArgsError, Command, parse};

#[test]
fn check_takes_its_three_directories_in_any_order() {
    let expected = Ok(Command::Check {
        images: PathBuf::from("i"),
        databases: PathBuf::from("d"),
        reference: PathBuf::from("r"),
    });
    assert_eq!(
        parse(&[
            "check",
            "--images",
            "i",
            "--databases",
            "d",
            "--reference",
            "r"
        ]),
        expected
    );
    assert_eq!(
        parse(&[
            "check",
            "--reference",
            "r",
            "--images",
            "i",
            "--databases",
            "d"
        ]),
        expected
    );
}

#[test]
fn plan_and_help_take_nothing() {
    assert_eq!(parse(&["plan"]), Ok(Command::Plan));
    assert_eq!(parse(&["help"]), Ok(Command::Help));
    assert_eq!(parse(&["-h"]), Ok(Command::Help));
    assert_eq!(
        parse(&["plan", "x"]),
        Err(ArgsError::Unexpected("x".into()))
    );
}

#[test]
fn a_bad_command_line_is_refused() {
    let none: [&str; 0] = [];
    assert_eq!(parse(&none), Err(ArgsError::NoCommand));
    assert_eq!(
        parse(&["solve"]),
        Err(ArgsError::UnknownCommand("solve".into()))
    );
    assert_eq!(
        parse(&["check", "--images", "i", "--databases", "d"]),
        Err(ArgsError::MissingOption("--reference"))
    );
    assert_eq!(
        parse(&["check", "--images"]),
        Err(ArgsError::MissingValue("--images"))
    );
    assert_eq!(
        parse(&["check", "--images", "a", "--images", "b"]),
        Err(ArgsError::Duplicate("--images"))
    );
    assert_eq!(
        parse(&["check", "--fov", "3"]),
        Err(ArgsError::UnknownOption("--fov".into()))
    );
    assert_eq!(
        parse(&["check", "stray"]),
        Err(ArgsError::Unexpected("stray".into()))
    );
}
