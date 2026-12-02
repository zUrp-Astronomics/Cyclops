// SOURCE: cyclops — 4_Firmware/centroid/tests/measure.rs, the measurements the README's tables come from
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active
// REVISED: 2026-10-21, #313: the table on every star whose only flag may be `neighbour`, with the
// fitted FWHM's mean and spread; the phase bias at 1.6 px too

//! The measurements of the README, too long for the suite (a few minutes in release): ignored,
//! played by hand, from `4_Firmware/`:
//!
//! ```text
//! cargo test --locked --release -p cyclops-centroid --test measure -- --ignored --nocapture --test-threads 1
//! ```
//!
//! They print the README's tables as they are. They assert nothing: what the suite proves is in
//! `calibration.rs`, `phase_bias.rs` and the others; this file says how far the proof is from
//! the edge, with more draws than the suite can afford.

mod common;

use common::*;
use std::time::Instant;

const FAMILIES: [Profile; 3] = [
    Profile::Gaussian,
    Profile::Moffat(2.5),
    Profile::Moffat(4.0),
];

/// The calibration and the widths, 3000 stars a cell, in and out of the required domain: the
/// whitened position errors of every star without a flag other than `neighbour` (`measured`), and
/// the mean and the spread of the fitted FWHM.
#[test]
#[ignore]
fn calibration_table() {
    println!(
        "| Profile | FWHM (px) | SNR | measured / 3000 | flags sat/edge/faint/nc/nb | mean | variance | kurtosis | fitted FWHM (px) | F̂/F | flux variance |"
    );
    println!("|---|---|---|---|---|---|---|---|---|---|---|");
    for (k, &profile) in FAMILIES.iter().enumerate() {
        for (l, &fwhm) in [0.7, 1.0, 1.3, 1.4, 1.5, 1.6, 2.5, 5.0].iter().enumerate() {
            for (m, &snr) in [10.0, 30.0, 100.0, 500.0].iter().enumerate() {
                let seed = 1000 + 100 * k as u64 + 10 * l as u64 + m as u64;
                let c = calibration(profile, fwhm, snr, 3000, seed);
                let f = c.flags;
                let stats = if c.measured < 2 {
                    "— | — | — | — | — | —".to_string()
                } else {
                    format!(
                        "{:+.3} | {:.3} | {:+.2} | {:.3} ± {:.3} | {:.3} | {:.3}",
                        c.mean,
                        c.variance,
                        c.kurtosis,
                        c.fwhm,
                        c.fwhm_sd,
                        c.flux_ratio,
                        c.flux_variance
                    )
                };
                println!(
                    "| {} | {fwhm} | {snr} | {} | {}/{}/{}/{}/{} | {stats} |",
                    profile.name(),
                    c.measured,
                    f[0],
                    f[1],
                    f[2],
                    f[3],
                    f[4],
                );
            }
        }
    }
}

/// The phase bias, on 16 × 16 phases: without noise, then from 256 noisy images a phase, at SNR
/// 100; and without noise at SNR 500; against the barycentre with threshold.
#[test]
#[ignore]
fn phase_table() {
    println!(
        "| Profile | FWHM (px) | SNR | noise | bias RMS (px) | bias max (px) | σ (px) | RMS/σ | max/σ | floor/σ | threshold RMS (px) | threshold max (px) | gain RMS | total RMS, fit / threshold (px) | left out |"
    );
    println!("|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|");
    for &profile in &FAMILIES {
        for &fwhm in &[0.7, 1.0, 1.5, 1.6, 2.5, 5.0] {
            for &(snr, draws) in &[(100.0, 0), (100.0, 256), (500.0, 0)] {
                let b = phase_bias(profile, fwhm, snr, 16, draws);
                // With noise, a bias under the floor is not resolved: said so, and the gain
                // bounded from below by the floor.
                let resolved = draws == 0 || b.rms > b.floor;
                // The reference's bias under its own noise: estimated at zero, unresolved.
                let threshold = if b.threshold_rms > 0.0 {
                    format!("{:.1e}", b.threshold_rms)
                } else {
                    "unresolved".to_string()
                };
                let (rms, ratio, gain) = if b.threshold_rms == 0.0 {
                    (
                        if resolved {
                            format!("{:.1e}", b.rms)
                        } else {
                            format!("< {:.1e}", b.floor)
                        },
                        if resolved {
                            format!("{:.3}", b.rms / b.sigma)
                        } else {
                            format!("< {:.3}", b.floor / b.sigma)
                        },
                        "—".to_string(),
                    )
                } else if resolved {
                    (
                        format!("{:.1e}", b.rms),
                        format!("{:.3}", b.rms / b.sigma),
                        format!("{:.1}", b.threshold_rms / b.rms),
                    )
                } else {
                    (
                        format!("< {:.1e}", b.floor),
                        format!("< {:.3}", b.floor / b.sigma),
                        format!("> {:.1}", b.threshold_rms / b.floor),
                    )
                };
                println!(
                    "| {} | {fwhm} | {snr} | {} | {rms} | {:.1e} | {:.1e} | {ratio} | {:.3} | {} | {} | {:.1e} | {gain} | {} | {} |",
                    profile.name(),
                    if draws == 0 {
                        "none".to_string()
                    } else {
                        format!("{draws} a phase")
                    },
                    b.max,
                    b.sigma,
                    b.max / b.sigma,
                    if draws == 0 {
                        "—".to_string()
                    } else {
                        format!("{:.3}", b.floor / b.sigma)
                    },
                    threshold,
                    b.threshold_max,
                    if draws == 0 {
                        "—".to_string()
                    } else {
                        format!("{:.1e} / {:.1e}", b.total, b.threshold_total)
                    },
                    b.skipped,
                );
            }
        }
    }
}

/// The time per star, on the host, the images rendered beforehand.
#[test]
#[ignore]
fn timing() {
    println!("| Window | FWHM (px) | SNR | time per star |");
    println!("|---|---|---|---|");
    for &(fwhm, side, snr) in &[
        (1.5, 9, 100.0),
        (1.5, 9, 10.0),
        (3.0, 15, 100.0),
        (3.0, 15, 10.0),
    ] {
        let mut rng = Rng::new(42);
        let flux = flux_for_snr(snr, fwhm, Profile::Gaussian, side);
        let mid = ((side - 1) / 2) as f64;
        let images: Vec<Vec<u16>> = (0..2000)
            .map(|_| {
                Scene {
                    width: side,
                    height: side,
                    sky: SKY,
                    stars: vec![Truth {
                        x: mid + rng.range(-0.5, 0.5),
                        y: mid + rng.range(-0.5, 0.5),
                        flux,
                        fwhm,
                        profile: Profile::Gaussian,
                    }],
                }
                .render(Some(&mut rng))
            })
            .collect();
        let mut c = centroider(side);
        let mut sink = 0.0;
        let start = Instant::now();
        let rounds = 10;
        for _ in 0..rounds {
            for image in &images {
                sink += measure(&mut c, image, side, None).position[0];
            }
        }
        let per = start.elapsed().as_secs_f64() / (rounds * images.len()) as f64;
        println!("| {side} × {side} | {fwhm} | {snr} | {:.0} µs |", per * 1e6);
        eprintln!("(checksum {sink:.3})");
    }
}

/// What the expected FWHM changes: the stars not converged, and the largest difference of the
/// positions where both converge, in units of σ.
#[test]
#[ignore]
fn hint_table() {
    println!(
        "| Profile | FWHM (px) | SNR | not converged, without | with the right FWHM | largest difference (σ) |"
    );
    println!("|---|---|---|---|---|---|");
    for &(profile, fwhm, snr) in &[
        (Profile::Gaussian, 0.7, 10.0),
        (Profile::Gaussian, 5.0, 10.0),
        (Profile::Moffat(2.5), 5.0, 10.0),
        (Profile::Gaussian, 1.5, 10.0),
    ] {
        let s = side(fwhm, profile);
        let mut c = centroider(s);
        let mut rng = Rng::new(77);
        let flux = flux_for_snr(snr, fwhm, profile, s);
        let mid = ((s - 1) / 2) as f64;
        let (mut nc_without, mut nc_with, mut worst) = (0, 0, 0.0f64);
        for _ in 0..3000 {
            let t = Truth {
                x: mid + rng.range(-0.5, 0.5),
                y: mid + rng.range(-0.5, 0.5),
                flux,
                fwhm,
                profile,
            };
            let pixels = Scene {
                width: s,
                height: s,
                sky: SKY,
                stars: vec![t],
            }
            .render(Some(&mut rng));
            let a = measure(&mut c, &pixels, s, None);
            let b = measure(&mut c, &pixels, s, Some(fwhm));
            nc_without += usize::from(a.flags.not_converged);
            nc_with += usize::from(b.flags.not_converged);
            if !a.flags.not_converged && !b.flags.not_converged {
                let d = (a.position[0] - b.position[0]).abs() / a.covariance[0][0].sqrt();
                worst = worst.max(d);
            }
        }
        println!(
            "| {} | {fwhm} | {snr} | {nc_without} | {nc_with} | {worst:.1e} |",
            profile.name()
        );
    }
}
