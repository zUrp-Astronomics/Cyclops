// SOURCE: cyclops — 4_Firmware/skysim/tests/common/mod.rs, what the tests share
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

#![allow(dead_code)]

use cyclops_skysim::{
    AbsoluteMeasure, Axis, Config, Gaps, Geometry, Measure, Mount, MountKind, Pilot, RelativeNoise,
    Sim, Site, Step, Turbulence,
};

pub const ARCSEC: f64 = cyclops_skysim::RAD_PER_ARCSEC;

/// A mount of `kind` and a camera with every effect and every noise off, at latitude 45°.
pub fn quiet(kind: MountKind) -> Config {
    let reduction = match kind {
        MountKind::AltAz => [16.0, 8.0],
        MountKind::GermanEq | MountKind::ForkEq => [250.0, 250.0],
    };
    Config {
        seed: 1,
        site: Site {
            latitude: 45f64.to_radians(),
            longitude: 0.3,
            gmst_at_zero: 1.1,
        },
        mount: Mount {
            kind,
            axes: [Axis::rigid(reduction[0]), Axis::rigid(reduction[1])],
            geometry: Geometry::PERFECT,
        },
        measure: Measure {
            first_frame_end: 0.1,
            frame_period: 0.1,
            exposure: 0.1,
            relative: RelativeNoise {
                covariance: [0.0; 3],
                rotation_sigma: 0.0,
            },
            absolute: AbsoluteMeasure {
                every: 10,
                sigma: 0.0,
                latency: 0.0,
                bias_sigma: 0.0,
                bias_time: 1.0,
            },
            turbulence: Turbulence {
                sigma: 0.0,
                low: 0.4,
                high: 263.0,
            },
            gaps: Gaps {
                clouds: Vec::new(),
                loss: 0.0,
                solve_failure: 0.0,
            },
        },
    }
}

/// Runs `config` under the pilot on `target` from t = 0, `steps` steps of `dt`.
pub fn run(config: &Config, target: [f64; 2], flip: f64, dt: f64, steps: usize) -> Vec<Step> {
    let mut pilot = Pilot::new(config, target, 0.0, flip).unwrap();
    let mut sim = Sim::new(config.clone()).unwrap();
    (0..steps)
        .map(|i| {
            let t = i as f64 * dt;
            let p = pilot.at(t).unwrap();
            sim.step(t, p.motor).unwrap()
        })
        .collect()
}

pub fn vector(ra: f64, dec: f64) -> [f64; 3] {
    [dec.cos() * ra.cos(), dec.cos() * ra.sin(), dec.sin()]
}

/// The angle between two positions on the sky, rad.
pub fn separation(a: [f64; 2], b: [f64; 2]) -> f64 {
    let (u, v) = (vector(a[0], a[1]), vector(b[0], b[1]));
    let c = [
        u[1] * v[2] - u[2] * v[1],
        u[2] * v[0] - u[0] * v[2],
        u[0] * v[1] - u[1] * v[0],
    ];
    let s = (c[0] * c[0] + c[1] * c[1] + c[2] * c[2]).sqrt();
    s.atan2(u[0] * v[0] + u[1] * v[1] + u[2] * v[2])
}

/// The offsets of `p` from `centre` on the tangent plane: `[east, north]`, rad.
pub fn offsets(centre: [f64; 2], p: [f64; 2]) -> [f64; 2] {
    let (a0, d0) = (centre[0], centre[1]);
    let (a, d) = (p[0], p[1]);
    let cosc = d0.sin() * d.sin() + d0.cos() * d.cos() * (a - a0).cos();
    [
        d.cos() * (a - a0).sin() / cosc,
        (d0.cos() * d.sin() - d0.sin() * d.cos() * (a - a0).cos()) / cosc,
    ]
}

pub fn wrap_pi(a: f64) -> f64 {
    let w = a - std::f64::consts::TAU * (a / std::f64::consts::TAU).round();
    if w <= -std::f64::consts::PI {
        w + std::f64::consts::TAU
    } else {
        w
    }
}

pub fn mean(x: &[f64]) -> f64 {
    x.iter().sum::<f64>() / x.len() as f64
}

pub fn variance(x: &[f64]) -> f64 {
    let m = mean(x);
    x.iter().map(|v| (v - m) * (v - m)).sum::<f64>() / (x.len() - 1) as f64
}

/// The lag-1 autocorrelation.
pub fn lag1(x: &[f64]) -> f64 {
    let m = mean(x);
    let num: f64 = x.windows(2).map(|w| (w[0] - m) * (w[1] - m)).sum();
    let den: f64 = x.iter().map(|v| (v - m) * (v - m)).sum();
    num / den
}
