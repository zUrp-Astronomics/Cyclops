// SOURCE: cyclops — 4_Firmware/centroid/tests/flags.rs, the hard cases are said, one test a case
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active
// REVISED: 2026-10-21, #313: the test of the flag `uncalibrated` removed with the flag

//! **The hard cases are said, not patched**: a star saturated, overflowing the window, beside a
//! neighbour, under the minimal SNR, or not converged carries its flag, and its position is not
//! presented as valid (`Star::valid` is false). One test a case, and a clean star for contrast.
//! (No flag says « outside the calibrated domain » any more, #313: the README says why.) The stars are Gaussians of the test sensor and sky (`common`),
//! with their noise, every seed fixed.

mod common;

use common::*;
use cyclops_centroid::{Centroider, Config, Guess, Star};

fn gaussian(x: f64, y: f64, fwhm: f64, flux: f64) -> Truth {
    Truth {
        x,
        y,
        flux,
        fwhm,
        profile: Profile::Gaussian,
    }
}

fn noisy(side: usize, stars: Vec<Truth>, seed: u64) -> Vec<u16> {
    Scene {
        width: side,
        height: side,
        sky: SKY,
        stars,
    }
    .render(Some(&mut Rng::new(seed)))
}

fn at(c: &mut Centroider, pixels: &[u16], side: usize, guess: [f64; 2]) -> Star {
    c.measure(
        &window(pixels, side),
        &Guess {
            position: guess,
            fwhm: None,
        },
    )
    .expect("a valid window")
}

/// The contrast: an isolated star of 2.5 px at SNR 100, well inside its window: no flag, and its
/// position within 4 σ of the truth.
#[test]
fn a_clean_star_has_no_flag() {
    let side = 15;
    let mut c = centroider(side);
    let flux = flux_for_snr(100.0, 2.5, Profile::Gaussian, side);
    for seed in 0..20 {
        let t = gaussian(7.3, 6.8, 2.5, flux);
        let star = measure(&mut c, &noisy(side, vec![t], seed), side, None);
        assert!(star.valid(), "seed {seed}: {:?}", star.flags);
        let z = whitened(&star, [t.x, t.y]);
        assert!(z[0].abs() < 4.0 && z[1].abs() < 4.0, "seed {seed}: {z:?}");
    }
}

/// A star whose peak exceeds the ADC's range is clipped at the saturation level: flagged. And the
/// level is the sensor's: the same image read with a saturation above its brightest pixel is not.
#[test]
fn saturated() {
    let side = 15;
    let mut c = centroider(side);
    let pixels = noisy(side, vec![gaussian(7.0, 7.0, 2.5, 1.0e6)], 1);
    assert!(pixels.contains(&65535), "the peak is clipped");
    let star = measure(&mut c, &pixels, side, None);
    assert!(star.flags.saturated, "{:?}", star.flags);
    assert!(!star.valid());

    let bright = noisy(side, vec![gaussian(7.0, 7.0, 2.5, 2.0e5)], 2);
    let peak = f64::from(*bright.iter().max().unwrap());
    let mut sensor = SENSOR;
    sensor.saturation = peak + 1.0;
    let mut above = Centroider::new(Config::new(sensor, side, side)).unwrap();
    assert!(!measure(&mut above, &bright, side, None).flags.saturated);
    sensor.saturation = peak;
    let mut at_level = Centroider::new(Config::new(sensor, side, side)).unwrap();
    let star = measure(&mut at_level, &bright, side, None);
    assert!(star.flags.saturated && !star.valid());
}

/// A star whose support (1.5 FWHM) leaves the inside of the window: near its border, or too wide
/// for it. The same stars, centred in a large enough window, are not flagged.
#[test]
fn at_the_edge() {
    let mut c = centroider(21);
    let flux = flux_for_snr(100.0, 2.0, Profile::Gaussian, 11);
    let near = at(
        &mut c,
        &noisy(11, vec![gaussian(2.2, 5.0, 2.0, flux)], 3),
        11,
        [2.0, 5.0],
    );
    assert!(near.flags.edge, "{:?}", near.flags);
    assert!(!near.valid());

    let wide_flux = flux_for_snr(100.0, 4.0, Profile::Gaussian, 9);
    let wide = measure(
        &mut c,
        &noisy(9, vec![gaussian(4.0, 4.0, 4.0, wide_flux)], 4),
        9,
        None,
    );
    assert!(wide.flags.edge, "{:?}", wide.flags);
    assert!(!wide.valid());

    let inside = measure(
        &mut c,
        &noisy(21, vec![gaussian(10.0, 10.0, 4.0, wide_flux)], 4),
        21,
        None,
    );
    assert!(!inside.flags.edge, "{:?}", inside.flags);
}

/// A star under the minimal SNR (5 by default) is flagged `faint`; the minimal SNR is the
/// configuration's: the same star at a minimal SNR of 2 is not.
#[test]
fn too_faint() {
    let side = 15;
    let flux = flux_for_snr(3.0, 2.5, Profile::Gaussian, side);
    let pixels = noisy(side, vec![gaussian(7.0, 7.0, 2.5, flux)], 5);
    let mut c = centroider(side);
    let star = measure(&mut c, &pixels, side, Some(2.5));
    assert!(star.snr < 5.0 && star.snr > 2.0, "SNR {}", star.snr);
    assert!(star.flags.faint && !star.valid(), "{:?}", star.flags);

    let mut config = Config::new(SENSOR, side, side);
    config.min_snr = 2.0;
    let mut lenient = Centroider::new(config).unwrap();
    assert!(!measure(&mut lenient, &pixels, side, Some(2.5)).flags.faint);

    // No star at all: a flux of noise, flagged.
    let sky = noisy(side, vec![], 6);
    let star = measure(&mut c, &sky, side, None);
    assert!(star.flags.faint && !star.valid(), "{:?}", star.flags);
}

/// A fit that cannot converge inside the window — a star centred outside it, its light reaching
/// in, without noise: the fit follows it out of the window — is flagged `not_converged`, its
/// position not valid but finite. (With noise, such a star may as well converge to a wide local
/// minimum inside, which the edge flag then says.)
#[test]
fn not_converged() {
    let side = 11;
    let mut c = centroider(side);
    for (x, guess) in [(-2.0, 0.0), (-1.0, 0.0), (11.5, 10.0)] {
        let pixels = Scene {
            width: side,
            height: side,
            sky: SKY,
            stars: vec![gaussian(x, 5.0, 2.0, 1.0e5)],
        }
        .render(None);
        let star = at(&mut c, &pixels, side, [guess, 5.0]);
        assert!(star.flags.not_converged, "x = {x}: {:?}", star.flags);
        assert!(!star.valid());
        assert!(star.position.iter().all(|p| p.is_finite()));
    }
}

/// A neighbour inside the window, at 3 FWHM, of half the star's flux, and one of a fifth at
/// 3.5 FWHM: light rises outwards, flagged. The same star alone is not (`a_clean_star_has_no_flag`;
/// the calibration bounds the false alarms on isolated stars).
#[test]
fn beside_a_neighbour() {
    let side = 21;
    let mut c = centroider(side);
    let flux = flux_for_snr(100.0, 2.0, Profile::Gaussian, side);
    for (seed, (dx, dy, ratio)) in [
        (6.0, 0.0, 0.5),
        (0.0, -6.0, 0.5),
        (5.0, 5.0, 0.2),
        (-4.9, 4.9, 0.2),
    ]
    .into_iter()
    .enumerate()
    {
        let main = gaussian(10.0, 10.0, 2.0, flux);
        let other = gaussian(10.0 + dx, 10.0 + dy, 2.0, ratio * flux);
        let star = measure(
            &mut c,
            &noisy(side, vec![main, other], 10 + seed as u64),
            side,
            None,
        );
        assert!(
            star.flags.neighbour,
            "({dx}, {dy}) × {ratio}: {:?}",
            star.flags
        );
        assert!(!star.valid());
    }
}

/// More than half of the frame rejected from the background — a gradient across the window —
/// is a neighbour too: the background is not the sky's.
#[test]
fn a_frame_not_of_the_sky() {
    let side = 15;
    let mut c = centroider(side);
    let flux = flux_for_snr(100.0, 2.5, Profile::Gaussian, side);
    let mut expected = Scene {
        width: side,
        height: side,
        sky: SKY,
        stars: vec![gaussian(7.0, 7.0, 2.5, flux)],
    }
    .expected();
    for j in 0..side {
        for i in 0..side {
            expected[j * side + i] += 40.0 * i as f64;
        }
    }
    let pixels = quantize(&expected, Some(&mut Rng::new(12)));
    let star = measure(&mut c, &pixels, side, None);
    assert!(star.flags.neighbour, "{:?}", star.flags);
    assert!(!star.valid());
}

/// A bright neighbour on the frame does not move the background: its pixels are clipped. The
/// star is a Gaussian of 2.5 px at SNR 30 in a 15 × 15 window; the neighbour, ten times brighter,
/// is centred on the frame's corner. The background stays within 3 σ of its noise
/// (`√(V(sky)/n_frame)`) of the sky's — whatever flags its light in the inside raises.
#[test]
fn a_neighbour_on_the_frame_is_clipped() {
    let side = 15;
    let mut c = centroider(side);
    let flux = flux_for_snr(30.0, 2.5, Profile::Gaussian, side);
    let read = SENSOR.read_noise / SENSOR.gain;
    let sigma_b = ((SKY / SENSOR.gain + read * read + 1.0 / 12.0) / (4 * side - 4) as f64).sqrt();
    for seed in 0..10 {
        let main = gaussian(7.0, 7.0, 2.5, flux);
        let corner = gaussian(0.0, 0.0, 1.5, 10.0 * flux);
        let star = measure(
            &mut c,
            &noisy(side, vec![main, corner], 20 + seed),
            side,
            None,
        );
        assert!(
            (star.background - SKY).abs() <= 3.0 * sigma_b + 0.5,
            "seed {seed}: background {} for a sky of {SKY}",
            star.background
        );
    }
}
