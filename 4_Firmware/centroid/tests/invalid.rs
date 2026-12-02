// SOURCE: cyclops — 4_Firmware/centroid/tests/invalid.rs, every invalid input refused by its typed error
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! **Invalid inputs are refused by a typed error**, never a panic: every `Error`, on its input —
//! the empty window, the inconsistent row step, a gain ≤ 0, a position outside the window, a
//! minimal SNR ≤ 0 (the brief's list), and the others. The boundaries are checked on both sides.

mod common;

use common::*;
use cyclops_centroid::{Centroider, Config, Error, Guess, Input, MIN_WINDOW, Window};

fn config() -> Config {
    Config::new(SENSOR, 15, 15)
}

fn refused(config: Config) -> Error {
    Centroider::new(config).expect_err("refused")
}

#[test]
fn configuration() {
    let mut c = config();
    c.sensor.gain = 0.0;
    assert_eq!(refused(c), Error::GainNotPositive);
    c.sensor.gain = -1.0;
    assert_eq!(refused(c), Error::GainNotPositive);
    c.sensor.gain = f64::NAN;
    assert_eq!(refused(c), Error::NotFinite(Input::Gain));

    let mut c = config();
    c.sensor.read_noise = -0.1;
    assert_eq!(refused(c), Error::Negative(Input::ReadNoise));
    c.sensor.read_noise = f64::INFINITY;
    assert_eq!(refused(c), Error::NotFinite(Input::ReadNoise));

    let mut c = config();
    c.sensor.black = -1.0;
    assert_eq!(refused(c), Error::Negative(Input::Black));
    c.sensor.black = f64::NAN;
    assert_eq!(refused(c), Error::NotFinite(Input::Black));

    let mut c = config();
    c.sensor.saturation = c.sensor.black;
    assert_eq!(refused(c), Error::SaturationNotAboveBlack);
    c.sensor.saturation = f64::NEG_INFINITY;
    assert_eq!(refused(c), Error::NotFinite(Input::Saturation));

    let mut c = config();
    c.min_snr = 0.0;
    assert_eq!(refused(c), Error::MinSnrNotPositive);
    c.min_snr = -5.0;
    assert_eq!(refused(c), Error::MinSnrNotPositive);
    c.min_snr = f64::NAN;
    assert_eq!(refused(c), Error::NotFinite(Input::MinSnr));

    let mut c = config();
    c.max_width = MIN_WINDOW - 1;
    assert_eq!(refused(c), Error::MaxWindowTooSmall);
    let mut c = config();
    c.max_height = 0;
    assert_eq!(refused(c), Error::MaxWindowTooSmall);

    // The boundaries that are accepted.
    let mut c = Config::new(SENSOR, MIN_WINDOW, MIN_WINDOW);
    c.sensor.read_noise = 0.0;
    c.sensor.black = 0.0;
    c.sensor.saturation = 1.0;
    c.min_snr = f64::MIN_POSITIVE;
    assert!(Centroider::new(c).is_ok());
}

#[test]
fn window_and_guess() {
    let mut c = Centroider::new(config()).unwrap();
    let pixels = vec![150u16; 15 * 15];
    let guess = Guess {
        position: [4.0, 4.0],
        fwhm: None,
    };
    let w = |width, height, stride, len| Window {
        pixels: &pixels[..len],
        width,
        height,
        stride,
        origin: [0, 0],
    };
    let run = |c: &mut Centroider, window: Window<'_>, guess: Guess| c.measure(&window, &guess);

    assert_eq!(run(&mut c, w(0, 9, 9, 81), guess), Err(Error::EmptyWindow));
    assert_eq!(run(&mut c, w(9, 0, 9, 81), guess), Err(Error::EmptyWindow));
    assert_eq!(
        run(&mut c, w(4, 9, 9, 81), guess),
        Err(Error::WindowTooSmall)
    );
    assert_eq!(
        run(&mut c, w(9, 4, 9, 81), guess),
        Err(Error::WindowTooSmall)
    );
    assert_eq!(
        run(&mut c, w(16, 9, 16, 144), guess),
        Err(Error::WindowTooLarge)
    );
    assert_eq!(
        run(&mut c, w(9, 16, 9, 144), guess),
        Err(Error::WindowTooLarge)
    );
    assert_eq!(
        run(&mut c, w(9, 9, 8, 81), guess),
        Err(Error::StrideTooSmall)
    );
    // (9 − 1)·10 + 9 = 89 pixels needed.
    assert_eq!(
        run(&mut c, w(9, 9, 10, 88), guess),
        Err(Error::PixelsTooShort {
            needed: 89,
            given: 88
        })
    );
    assert!(run(&mut c, w(9, 9, 10, 89), guess).is_ok());
    // A stride whose product overflows is refused, not wrapped.
    let huge = Window {
        pixels: &pixels,
        width: 9,
        height: 9,
        stride: usize::MAX / 4,
        origin: [0, 0],
    };
    assert!(matches!(
        c.measure(&huge, &guess),
        Err(Error::PixelsTooShort { .. })
    ));

    let g = |x: f64, y: f64, fwhm: Option<f64>| Guess {
        position: [x, y],
        fwhm,
    };
    let nine = w(9, 9, 9, 81);
    for (x, y) in [(-0.51, 4.0), (8.51, 4.0), (4.0, -0.51), (4.0, 8.51)] {
        assert_eq!(
            run(&mut c, nine, g(x, y, None)),
            Err(Error::PositionOutsideWindow),
            "({x}, {y})"
        );
    }
    for (x, y) in [(-0.5, -0.5), (8.5, 8.5)] {
        assert!(run(&mut c, nine, g(x, y, None)).is_ok(), "({x}, {y})");
    }
    assert_eq!(
        run(&mut c, nine, g(f64::NAN, 4.0, None)),
        Err(Error::NotFinite(Input::Position))
    );
    assert_eq!(
        run(&mut c, nine, g(4.0, f64::INFINITY, None)),
        Err(Error::NotFinite(Input::Position))
    );
    assert_eq!(
        run(&mut c, nine, g(4.0, 4.0, Some(0.0))),
        Err(Error::FwhmNotPositive)
    );
    assert_eq!(
        run(&mut c, nine, g(4.0, 4.0, Some(-1.0))),
        Err(Error::FwhmNotPositive)
    );
    assert_eq!(
        run(&mut c, nine, g(4.0, 4.0, Some(f64::NAN))),
        Err(Error::NotFinite(Input::Fwhm))
    );
}

/// Whatever the pixels — all zero, all at the ADC's top, a checkerboard of both — and whatever the
/// start, a valid window gives a star with a finite position, never a panic nor a NaN; none of
/// them is a star, and none is presented as valid.
#[test]
fn extreme_pixels_never_panic() {
    let mut c = Centroider::new(config()).unwrap();
    let side = 9;
    let checker: Vec<u16> = (0..side * side)
        .map(|k| {
            if (k / side + k % side) % 2 == 0 {
                0
            } else {
                u16::MAX
            }
        })
        .collect();
    for pixels in [
        vec![0u16; side * side],
        vec![u16::MAX; side * side],
        checker,
    ] {
        for &(x, y) in &[(4.0, 4.0), (-0.5, -0.5), (8.5, 0.0)] {
            for fwhm in [None, Some(1e-9), Some(1e9)] {
                let star = c
                    .measure(
                        &window(&pixels, side),
                        &Guess {
                            position: [x, y],
                            fwhm,
                        },
                    )
                    .expect("a valid window");
                assert!(star.position.iter().all(|p| p.is_finite()));
                assert!(!star.flux.is_nan() && !star.snr.is_nan() && !star.fwhm.is_nan());
                assert!(!star.valid(), "{:?}", star.flags);
            }
        }
    }
}

#[test]
fn errors_say_why() {
    assert_eq!(
        Error::PixelsTooShort {
            needed: 89,
            given: 88
        }
        .to_string(),
        "the window needs 89 pixels, 88 given"
    );
    assert_eq!(
        Error::NotFinite(Input::Gain).to_string(),
        "Gain is not finite"
    );
}
