// SOURCE: cyclops — 4_Firmware/capture/src/main.rs
// AUTHOR: engineer
// DATE: 2026-10-11
// STATUS: active

//! `cyclops-capture`: captures raw frames from the camera through libcamera, with a requested
//! exposure, gain and sensor mode, and writes each frame with what libcamera reports it applied.

mod camera;

use std::process::ExitCode;

use cyclops_capture::args::{self, Command};

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    let command = match args::parse(&argv) {
        Ok(command) => command,
        Err(error) => {
            eprintln!("error: {error}\n\n{}", args::USAGE);
            return ExitCode::from(2);
        }
    };

    let outcome = match command {
        Command::Help => {
            print!("{}", args::USAGE);
            return ExitCode::SUCCESS;
        }
        Command::ListModes => camera::list_modes().map(|()| true),
        Command::Capture(capture) => camera::capture(&capture).map(|summary| {
            println!(
                "{} frame(s) written, {} matching the request",
                summary.frames,
                summary.frames - summary.mismatched
            );
            summary.mismatched == 0
        }),
    };

    match outcome {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(3),
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::from(1)
        }
    }
}
