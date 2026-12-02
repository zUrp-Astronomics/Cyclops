// SOURCE: cyclops — 4_Firmware/skysim/src/presets.rs, the two mounts of the annexes, with their orders of magnitude
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! The two mounts the workshop's synthesis of 2026-10-18 sizes the loop for, with the orders of
//! magnitude its annexes give. Where an annex gives no figure the value is marked [E] in the
//! README's table: an order of magnitude to be measured, chosen to make the effect visible, not a
//! measure. The README gives the source of every value.

use crate::{
    AbsoluteMeasure, Axis, Config, Gaps, Geometry, Line, Measure, Mount, MountKind, RelativeNoise,
    Site, Spring, StickSlip, Turbulence, arcsec,
};

fn line(k: f64, amplitude_arcsec: f64, phase: f64) -> Line {
    Line {
        k,
        amplitude: arcsec(amplitude_arcsec),
        phase,
    }
}

fn site() -> Site {
    Site {
        latitude: 45f64.to_radians(),
        longitude: 0.0,
        gmst_at_zero: 0.0,
    }
}

/// The measurement of the 16 mm on the IMX296 at 10 Hz, both mounts.
fn measure() -> Measure {
    let relative = arcsec(0.15);
    Measure {
        first_frame_end: 0.1,
        frame_period: 0.1,
        exposure: 0.1,
        relative: RelativeNoise {
            covariance: [relative * relative, 0.0, relative * relative],
            rotation_sigma: arcsec(2.0),
        },
        absolute: AbsoluteMeasure {
            every: 10,
            sigma: arcsec(2.0),
            latency: 0.2,
            bias_sigma: arcsec(3.0),
            bias_time: 900.0,
        },
        turbulence: Turbulence {
            sigma: arcsec(1.08),
            low: 0.4,
            high: 263.0,
        },
        gaps: Gaps {
            clouds: Vec::new(),
            loss: 0.0,
            solve_failure: 0.0,
        },
    }
}

impl Config {
    /// The demonstration mount: an alt-az, printed, belt-driven, reductions 16 in azimuth and 8
    /// in altitude, 200-step motors, at latitude 45°.
    pub fn demo_altaz() -> Config {
        let belt = [Spring {
            kappa: 0.1,
            tau: 0.5,
        }; 2];
        let azimuth = Axis {
            reduction: 16.0,
            lines: vec![
                line(200.0, 30.0, 0.3),
                line(50.0, 10.0, 1.1),
                line(20.0, 3.0, 2.0),
            ],
            backlash: arcsec(30.0),
            spring: belt,
            stick_slip: StickSlip {
                breakaway: arcsec(2.0),
                residual: arcsec(0.5),
            },
        };
        let altitude = Axis {
            reduction: 8.0,
            lines: vec![
                line(200.0, 60.0, 2.5),
                line(50.0, 20.0, 0.4),
                line(20.0, 3.0, 4.0),
            ],
            backlash: arcsec(60.0),
            spring: belt,
            stick_slip: StickSlip {
                breakaway: 0.0,
                residual: 0.0,
            },
        };
        Config {
            seed: 0,
            site: site(),
            mount: Mount {
                kind: MountKind::AltAz,
                axes: [azimuth, altitude],
                geometry: Geometry {
                    tilt: [2f64.to_radians(), 0.0],
                    cone: arcsec(300.0),
                    non_perpendicularity: arcsec(120.0),
                    flexure: arcsec(20.0),
                },
            },
            measure: measure(),
        }
    }

    /// An EQ on harmonic drives: a German EQ, reductions 250 (a 2.5:1 belt to the wave
    /// generator of a 100:1 drive), no backlash, a stiff mount with the wind-up of its drives, at
    /// latitude 45°.
    pub fn harmonic_gem() -> Config {
        let windup = [
            Spring {
                kappa: 0.2,
                tau: 1.5,
            },
            Spring {
                kappa: 0.25,
                tau: 2.0,
            },
        ];
        let axis = |lines| Axis {
            reduction: 250.0,
            lines,
            backlash: 0.0,
            spring: windup,
            stick_slip: StickSlip {
                breakaway: 0.0,
                residual: 0.0,
            },
        };
        Config {
            seed: 0,
            site: site(),
            mount: Mount {
                kind: MountKind::GermanEq,
                axes: [
                    axis(vec![
                        line(0.8, 12.0, 0.7),
                        line(0.4, 4.0, 2.2),
                        line(200.0, 1.0, 1.3),
                        line(50.0, 0.5, 5.1),
                    ]),
                    axis(vec![line(0.8, 6.0, 3.0), line(200.0, 1.0, 0.2)]),
                ],
                geometry: Geometry {
                    tilt: [arcsec(180.0), arcsec(240.0)],
                    cone: arcsec(60.0),
                    non_perpendicularity: arcsec(30.0),
                    flexure: arcsec(5.0),
                },
            },
            measure: measure(),
        }
    }
}
