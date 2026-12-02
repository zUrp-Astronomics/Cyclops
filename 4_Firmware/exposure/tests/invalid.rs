// SOURCE: cyclops — 4_Firmware/exposure/tests/invalid.rs, invalid inputs refused by a typed error
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active
//
// Incoherent bounds, negative or zero poses, NaN and infinities are refused by an `Error` that says
// which; a refused frame leaves the policy as it was. Nothing panics.

mod common;

use common::{CAMERA, NEED};
use cyclops_exposure::{Camera, Error, Frame, Need, Policy, Quantity};

fn camera_error(camera: Camera) -> Error {
    Policy::new(camera, NEED).expect_err("refused")
}

fn need_error(need: Need) -> Error {
    Policy::new(CAMERA, need).expect_err("refused")
}

#[test]
fn incoherent_cameras_are_refused() {
    for (value, what) in [
        (f64::NAN, Quantity::CameraExposureMin),
        (-1e-3, Quantity::CameraExposureMin),
        (0.0, Quantity::CameraExposureMin),
    ] {
        let e = camera_error(Camera {
            exposure_min: value,
            ..CAMERA
        });
        assert!(matches!(e, Error::NotPositive(w, _) if w == what), "{e:?}");
    }
    let e = camera_error(Camera {
        exposure_max: f64::INFINITY,
        ..CAMERA
    });
    assert!(matches!(
        e,
        Error::NotPositive(Quantity::CameraExposureMax, _)
    ));
    let e = camera_error(Camera {
        gain_min: -1.0,
        ..CAMERA
    });
    assert!(matches!(e, Error::NotPositive(Quantity::CameraGainMin, _)));
    let e = camera_error(Camera {
        gain_max: f64::NAN,
        ..CAMERA
    });
    assert!(matches!(e, Error::NotPositive(Quantity::CameraGainMax, _)));
    assert_eq!(
        camera_error(Camera {
            exposure_min: 2.0,
            exposure_max: 1.0,
            ..CAMERA
        }),
        Error::ExposureBoundsInverted { min: 2.0, max: 1.0 }
    );
    assert_eq!(
        camera_error(Camera {
            gain_min: 8.0,
            gain_max: 4.0,
            ..CAMERA
        }),
        Error::GainBoundsInverted { min: 8.0, max: 4.0 }
    );
    for value in [0.0, -0.1, 1.5, f64::NAN] {
        let e = camera_error(Camera {
            background_max: value,
            ..CAMERA
        });
        assert!(
            matches!(e, Error::BackgroundMaxOutOfRange(_)),
            "{value}: {e:?}"
        );
    }
    // Ranges that would need more than MAX_RUNGS rungs, or overflow.
    for camera in [
        Camera {
            exposure_min: 1e-300,
            exposure_max: 1e300,
            ..CAMERA
        },
        Camera {
            gain_min: 1.0,
            gain_max: 1e40,
            ..CAMERA
        },
    ] {
        assert_eq!(
            Policy::new(
                camera,
                Need {
                    exposure_max: 1e300,
                    ..NEED
                }
            )
            .expect_err("refused"),
            Error::LadderTooLong
        );
    }
}

#[test]
fn incoherent_needs_are_refused() {
    let e = need_error(Need {
        exposure_max: -2.0,
        ..NEED
    });
    assert!(matches!(
        e,
        Error::NotPositive(Quantity::NeedExposureMax, _)
    ));
    let e = need_error(Need {
        snr_threshold: f64::NAN,
        ..NEED
    });
    assert!(matches!(
        e,
        Error::NotPositive(Quantity::NeedSnrThreshold, _)
    ));
    assert_eq!(
        need_error(Need {
            exposure_max: 10e-6,
            ..NEED
        }),
        Error::CadenceBelowCameraMinimum {
            cadence: 10e-6,
            camera: CAMERA.exposure_min
        }
    );
    assert_eq!(
        need_error(Need {
            stars: 0,
            stars_min: 0,
            ..NEED
        }),
        Error::NoStarsAimed
    );
    assert_eq!(
        need_error(Need {
            stars: 10,
            stars_min: 11,
            ..NEED
        }),
        Error::StarsMinAboveAim {
            stars_min: 11,
            stars: 10
        }
    );
}

const GOOD: [f64; 3] = [6.0, 9.0, 40.0];

fn frame(exposure: f64, gain: f64, snr: &[f64], background: f64) -> Frame<'_> {
    Frame {
        exposure,
        gain,
        snr,
        saturated: 0,
        background,
    }
}

#[test]
fn invalid_frames_are_refused() {
    let mut policy = Policy::new(CAMERA, NEED).expect("valid");
    for (exposure, gain) in [
        (-0.1, 1.0),
        (0.0, 1.0),
        (f64::NAN, 1.0),
        (f64::INFINITY, 1.0),
    ] {
        let e = policy
            .observe(&frame(exposure, gain, &GOOD, 0.1))
            .expect_err("refused");
        assert!(
            matches!(e, Error::NotPositive(Quantity::FrameExposure, _)),
            "{e:?}"
        );
    }
    for gain in [f64::NAN, 0.0, -2.0, f64::NEG_INFINITY] {
        let e = policy
            .observe(&frame(0.1, gain, &GOOD, 0.1))
            .expect_err("refused");
        assert!(
            matches!(e, Error::NotPositive(Quantity::FrameGain, _)),
            "{e:?}"
        );
    }
    let e = policy
        .observe(&frame(0.1, 1.0, &[6.0, 7.0, f64::NAN], 0.1))
        .expect_err("refused");
    assert!(matches!(e, Error::SnrNotFinite { index: 2, .. }), "{e:?}");
    let e = policy
        .observe(&frame(0.1, 1.0, &[f64::INFINITY], 0.1))
        .expect_err("refused");
    assert!(matches!(e, Error::SnrNotFinite { index: 0, .. }), "{e:?}");
    let e = policy
        .observe(&frame(0.1, 1.0, &[6.0, 4.9], 0.1))
        .expect_err("refused");
    assert_eq!(
        e,
        Error::SnrBelowThreshold {
            index: 1,
            snr: 4.9,
            threshold: 5.0
        }
    );
    for background in [-0.01, 1.01, f64::NAN, f64::INFINITY] {
        let e = policy
            .observe(&frame(0.1, 1.0, &GOOD, background))
            .expect_err("refused");
        assert!(
            matches!(e, Error::BackgroundOutOfRange(_)),
            "{background}: {e:?}"
        );
    }
    // Every error says something.
    assert!(!e.to_string().is_empty());
}

#[test]
fn a_refused_frame_leaves_the_policy_as_it_was() {
    let mut clean = Policy::new(CAMERA, NEED).expect("valid");
    let mut fed = Policy::new(CAMERA, NEED).expect("valid");
    let many = vec![30.0; 200];
    let few = vec![30.0; 3];
    let sequence = [&few, &few, &many, &many, &few, &many, &many, &many];
    let mut exposure = 0.1;
    let mut exposure_fed = 0.1;
    for snr in sequence {
        // Between valid frames, invalid ones: none counts, none moves a hold.
        for bad in [
            frame(f64::NAN, 1.0, snr, 0.1),
            frame(exposure_fed, 1.0, snr, 2.0),
        ] {
            assert!(fed.observe(&bad).is_err());
        }
        let a = clean
            .observe(&frame(exposure, 1.0, snr, 0.01))
            .expect("valid");
        let b = fed
            .observe(&frame(exposure_fed, 1.0, snr, 0.01))
            .expect("valid");
        assert_eq!(a, b);
        exposure = a.setting.exposure;
        exposure_fed = b.setting.exposure;
    }
}

#[test]
fn every_error_displays() {
    for e in [
        Error::NotPositive(Quantity::FrameGain, -1.0),
        Error::ExposureBoundsInverted { min: 2.0, max: 1.0 },
        Error::GainBoundsInverted { min: 2.0, max: 1.0 },
        Error::BackgroundMaxOutOfRange(2.0),
        Error::CadenceBelowCameraMinimum {
            cadence: 1e-6,
            camera: 1e-5,
        },
        Error::NoStarsAimed,
        Error::StarsMinAboveAim {
            stars_min: 2,
            stars: 1,
        },
        Error::LadderTooLong,
        Error::SnrNotFinite {
            index: 0,
            snr: f64::NAN,
        },
        Error::SnrBelowThreshold {
            index: 0,
            snr: 1.0,
            threshold: 5.0,
        },
        Error::BackgroundOutOfRange(-1.0),
    ] {
        assert!(!e.to_string().is_empty());
    }
}
