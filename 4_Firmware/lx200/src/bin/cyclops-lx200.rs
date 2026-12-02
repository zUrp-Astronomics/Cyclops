// SOURCE: cyclops — 4_Firmware/lx200/src/bin/cyclops-lx200.rs, the LX200 server of the trial E-3
// AUTHOR: engineer
// DATE: 2026-10-17
// STATUS: active

//! `cyclops-lx200`: the server of the apps, on a simulated position. See [`USAGE`] and the crate's
//! README.

use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;

use cyclops_lx200::astro::Equatorial;
use cyclops_lx200::journal::Journal;
use cyclops_lx200::mount::{Mount, MountType, Site};
use cyclops_lx200::server::{self, APP_PORTS, Config, ScReply, Server, SystemClock};
use cyclops_lx200::sim::SimMount;

const USAGE: &str = "\
usage:
  cyclops-lx200 --position RA,DEC --site LAT,LON [--listen ADDRESS]... [--sc-reply one|meade]
                [--slew-seconds S] [--minimum-altitude DEG] [--mount-type TYPE] [--check]
  cyclops-lx200 --version | --help

  The LX200 server of the apps (Cyclops, trial E-3), on a simulated position, no mount behind.
  --position RA,DEC        the start position, J2000, decimal degrees (RA 0 to 360)
  --site LAT,LON           the site, decimal degrees, latitude north, longitude EAST positive
  --listen ADDRESS         an address to listen on; repeatable; default 0.0.0.0:4030 and 0.0.0.0:9999
  --sc-reply one|meade     how :SC…# is answered: `1` alone (TeenAstro's, the default) or the full
                           Meade reply INDI expects
  --slew-seconds S         how long a simulated goto takes (default 8)
  --minimum-altitude DEG   a goto under it is refused with `1` (default -10, TeenAstro's)
  --mount-type TYPE        the type of mount served, as TeenAstro's board answers the ACK and the
                           first byte of :GW#: altaz (`A`, the default), fork-alt (`A`), fork (`P`),
                           gem (`G`, German equatorial)
  --check                  print the configuration and exit
  Journal: on the standard output, one line per event (crate README, \"The journal\").";

struct Args {
    position: Equatorial,
    site: Site,
    listen: Vec<String>,
    sc_reply: ScReply,
    slew: Duration,
    minimum_altitude: f64,
    mount_type: MountType,
    check: bool,
}

fn pair(name: &str, value: &str) -> Result<(f64, f64), String> {
    let (a, b) = value
        .split_once(',')
        .ok_or_else(|| format!("{name}: two numbers separated by a comma, not '{value}'"))?;
    let parse = |s: &str| {
        s.trim()
            .parse::<f64>()
            .ok()
            .filter(|v| v.is_finite())
            .ok_or_else(|| format!("{name}: '{s}' is not a number"))
    };
    Ok((parse(a)?, parse(b)?))
}

fn parse_args(args: &[String]) -> Result<Args, String> {
    let mut position = None;
    let mut site = None;
    let mut listen = Vec::new();
    let mut sc_reply = ScReply::One;
    let mut slew = Duration::from_secs(8);
    let mut minimum_altitude = -10.0;
    let mut mount_type = MountType::AltAz;
    let mut check = false;
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        let mut value = || it.next().ok_or_else(|| format!("{arg} needs a value"));
        match arg.as_str() {
            "--position" => {
                let (ra, dec) = pair(arg, value()?)?;
                if !(0.0..360.0).contains(&ra) || !(-90.0..=90.0).contains(&dec) {
                    return Err(format!(
                        "--position: RA in [0, 360), Dec in [-90, 90], not {ra},{dec}"
                    ));
                }
                position = Some(Equatorial::new(ra, dec));
            }
            "--site" => {
                let (lat, lon) = pair(arg, value()?)?;
                if !(-90.0..=90.0).contains(&lat) || !(-180.0..=360.0).contains(&lon) {
                    return Err(format!(
                        "--site: latitude in [-90, 90], longitude in [-180, 360], not {lat},{lon}"
                    ));
                }
                site = Some(Site {
                    latitude_deg: lat,
                    longitude_east_deg: if lon > 180.0 { lon - 360.0 } else { lon },
                });
            }
            "--listen" => listen.push(value()?.clone()),
            "--sc-reply" => {
                sc_reply = match value()?.as_str() {
                    "one" => ScReply::One,
                    "meade" => ScReply::Meade,
                    other => return Err(format!("--sc-reply: one or meade, not '{other}'")),
                }
            }
            "--slew-seconds" => {
                let v = value()?;
                let s: f64 = v
                    .parse()
                    .ok()
                    .filter(|s: &f64| s.is_finite() && *s >= 0.0 && *s <= 3600.0)
                    .ok_or_else(|| format!("--slew-seconds: 0 to 3600, not '{v}'"))?;
                slew = Duration::from_secs_f64(s);
            }
            "--minimum-altitude" => {
                let v = value()?;
                minimum_altitude = v
                    .parse()
                    .ok()
                    .filter(|a: &f64| (-90.0..=90.0).contains(a))
                    .ok_or_else(|| format!("--minimum-altitude: -90 to 90, not '{v}'"))?;
            }
            "--mount-type" => {
                let v = value()?;
                mount_type = MountType::from_name(v).ok_or_else(|| {
                    format!("--mount-type: altaz, fork-alt, fork or gem, not '{v}'")
                })?;
            }
            "--check" => check = true,
            other => return Err(format!("unknown argument '{other}'")),
        }
    }
    if listen.is_empty() {
        listen = APP_PORTS.iter().map(|p| format!("0.0.0.0:{p}")).collect();
    }
    Ok(Args {
        position: position.ok_or("--position is required")?,
        site: site.ok_or("--site is required")?,
        listen,
        sc_reply,
        slew,
        minimum_altitude,
        mount_type,
        check,
    })
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("--version") => {
            println!("cyclops-lx200 {}", env!("CARGO_PKG_VERSION"));
            return ExitCode::SUCCESS;
        }
        Some("--help" | "-h" | "help") => {
            println!("{USAGE}");
            return ExitCode::SUCCESS;
        }
        _ => {}
    }
    let args = match parse_args(&args) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("cyclops-lx200: {e}\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    let mount = SimMount::new(args.position, args.site, args.slew, args.minimum_altitude)
        .with_mount_type(args.mount_type);
    if args.check {
        println!("version {}", env!("CARGO_PKG_VERSION"));
        println!("mount {}", mount.describe());
        println!("mount_type {}", mount.mount_type().name());
        println!("listen {}", args.listen.join(" "));
        println!("sc_reply {}", args.sc_reply.name());
        return ExitCode::SUCCESS;
    }

    let runtime = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(r) => r,
        Err(e) => {
            eprintln!("cyclops-lx200: no runtime: {e}");
            return ExitCode::FAILURE;
        }
    };
    let result = runtime.block_on(async {
        let server = Server::new(
            Box::new(mount),
            Arc::new(SystemClock),
            Journal::stdout(),
            Config {
                sc_reply: args.sc_reply,
            },
        );
        let mut listeners = Vec::new();
        for address in &args.listen {
            let listener = tokio::net::TcpListener::bind(address)
                .await
                .map_err(|e| format!("cannot listen on {address}: {e}"))?;
            listeners.push(listener);
        }
        server::serve(server, listeners)
            .await
            .map_err(|e| e.to_string())
    });
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            println!("cyclops-lx200: {e}");
            eprintln!("cyclops-lx200: {e}");
            ExitCode::FAILURE
        }
    }
}
