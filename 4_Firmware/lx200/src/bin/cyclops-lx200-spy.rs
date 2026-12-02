// SOURCE: cyclops — 4_Firmware/lx200/src/bin/cyclops-lx200-spy.rs, the TCP spy of the trial E-3
// AUTHOR: engineer
// DATE: 2026-10-17
// STATUS: active

//! `cyclops-lx200-spy`: a TCP proxy that journals both ways. See [`USAGE`] and the crate's README.

use std::process::ExitCode;

use cyclops_lx200::journal::Journal;
use cyclops_lx200::spy;

const USAGE: &str = "\
usage:
  cyclops-lx200-spy --listen ADDRESS --to HOST:PORT
  cyclops-lx200-spy --version | --help

  Listens on ADDRESS, relays each connection to HOST:PORT, unchanged, and writes both ways on the
  standard output, one line per read, in the journal format of cyclops-lx200 (crate README,
  \"The journal\"): rx, what the client sent; tx, what came back to it.
  Examples: in front of the TeenAstro board's Wi-Fi relay, the Cyclops server stopped:
    cyclops-lx200-spy --listen 0.0.0.0:9999 --to 192.168.1.42:9999
  in front of Cyclops's server:
    cyclops-lx200-spy --listen 0.0.0.0:4040 --to 127.0.0.1:4030";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut listen = None;
    let mut to = None;
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--version" => {
                println!("cyclops-lx200-spy {}", env!("CARGO_PKG_VERSION"));
                return ExitCode::SUCCESS;
            }
            "--help" | "-h" | "help" => {
                println!("{USAGE}");
                return ExitCode::SUCCESS;
            }
            "--listen" => listen = it.next().cloned(),
            "--to" => to = it.next().cloned(),
            other => {
                eprintln!("cyclops-lx200-spy: unknown argument '{other}'\n{USAGE}");
                return ExitCode::from(2);
            }
        }
    }
    let (Some(listen), Some(to)) = (listen, to) else {
        eprintln!("cyclops-lx200-spy: --listen and --to are required\n{USAGE}");
        return ExitCode::from(2);
    };
    let runtime = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(r) => r,
        Err(e) => {
            eprintln!("cyclops-lx200-spy: no runtime: {e}");
            return ExitCode::FAILURE;
        }
    };
    let result = runtime.block_on(async {
        let listener = tokio::net::TcpListener::bind(&listen)
            .await
            .map_err(|e| format!("cannot listen on {listen}: {e}"))?;
        spy::run(listener, to, Journal::stdout())
            .await
            .map_err(|e| e.to_string())
    });
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("cyclops-lx200-spy: {e}");
            ExitCode::FAILURE
        }
    }
}
