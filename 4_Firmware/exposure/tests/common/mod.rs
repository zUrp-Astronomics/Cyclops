// SOURCE: cyclops — 4_Firmware/exposure/tests/common/mod.rs, the simulated sensor and sky of the tests
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active
//
// A sensor and a sky simulated with nothing but std: a field of stars whose magnitudes follow the
// counts of the whole sky (N(<V) ∝ 10^(0.45 V), the workshop's annex B § 1.4, Allen), a sky
// background, read noise that falls with the gain, saturation at the ADC's full scale, a noise of
// one unit on each measured SNR, and a seeded generator (splitmix64). The numbers of the nominal
// sensor are those of annex B § 1.4 for the 16 mm f/1.4 on the IMX296: 1.0·10⁶ e⁻/s at V = 0
// (1.2·10¹⁰ e⁻/s/m² × π (5.7 mm)² × 0.8), 50 e⁻/s/px of sky (19 mag/″² at 44.5″/px), a limiting
// magnitude near 8 at 0.1 s and near 10 at 1 s, as the annex's table says.
//
// Ring 2 is played by `run`: it applies each proposal `delay` frames late, as a camera pipeline
// does, and records every frame.

#![allow(dead_code)]

use cyclops_exposure::{Camera, Frame, Need, Policy, Proposal, Setting, State};

/// splitmix64 (Steele, Lea, Flood 2014), the seeding generator of java.util.SplittableRandom.
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Rng {
        Rng(seed)
    }

    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// Uniform in (0, 1].
    pub fn uniform(&mut self) -> f64 {
        ((self.next_u64() >> 11) + 1) as f64 / (1u64 << 53) as f64
    }

    /// Standard normal (Box-Muller).
    pub fn gauss(&mut self) -> f64 {
        let u = self.uniform();
        let v = self.uniform();
        (-2.0 * u.ln()).sqrt() * (2.0 * std::f64::consts::PI * v).cos()
    }
}

/// The sensor behind its optics.
#[derive(Clone, Copy, Debug)]
pub struct Sensor {
    /// e⁻/s from a star of magnitude 0.
    pub flux0: f64,
    /// The effective number of pixels of a star's noise (6 px: a FWHM of 1.5 px, pixel included).
    pub npix: f64,
    /// The share of a star's flux in its brightest pixel.
    pub peak_share: f64,
    /// Read noise referred to the input, e⁻: before the gain stage, and after it at gain 1.
    pub read_before: f64,
    pub read_after: f64,
    /// The ADC's full scale at gain 1, e⁻ per pixel: at gain g, saturation is at full_scale / g.
    pub full_scale: f64,
    /// The relative noise of the background's estimate over a whole frame.
    pub background_noise: f64,
    /// The noise of a measured SNR, in SNR units (0 for a noise-free world).
    pub snr_noise: f64,
}

pub const NOMINAL: Sensor = Sensor {
    flux0: 1.0e6,
    npix: 6.0,
    peak_share: 0.3,
    read_before: 1.5,
    read_after: 3.0,
    full_scale: 3000.0,
    background_noise: 0.005,
    snr_noise: 1.0,
};

/// What the sky is doing at a frame.
#[derive(Clone, Copy, Debug)]
pub struct Sky {
    /// The share of the stars' light that comes through (1: clear; a cloud: less).
    pub transmission: f64,
    /// The sky background, e⁻/s/px.
    pub background: f64,
}

pub const CLEAR: Sky = Sky {
    transmission: 1.0,
    background: 50.0,
};

/// A field of stars, seen by a sensor.
pub struct World {
    pub sensor: Sensor,
    /// The stars' fluxes, e⁻/s, through a clear sky.
    pub fluxes: Vec<f64>,
}

impl World {
    /// A field with `brighter_than_8` stars brighter than V = 8 on average, its magnitudes drawn
    /// from N(<V) ∝ 10^(0.45 V) between V = −1 and `faintest`.
    pub fn field(sensor: Sensor, brighter_than_8: f64, faintest: f64, seed: u64) -> World {
        let law = |v: f64| 10f64.powf(0.45 * v);
        let (low, high) = (law(-1.0), law(faintest));
        let total = (brighter_than_8 * (high - low) / law(8.0)).round() as usize;
        let mut rng = Rng::new(seed);
        let fluxes = (0..total)
            .map(|_| {
                let v = (low + rng.uniform() * (high - low)).log10() / 0.45;
                sensor.flux0 * 10f64.powf(-0.4 * v)
            })
            .collect();
        World { sensor, fluxes }
    }

    /// The true SNR of a star of flux `flux` (e⁻/s), and whether its brightest pixel saturates.
    pub fn star(&self, flux: f64, setting: Setting, sky: Sky) -> (f64, bool) {
        let s = &self.sensor;
        let signal = flux * sky.transmission * setting.exposure;
        let sky_e = sky.background * setting.exposure;
        let read = (s.read_before.powi(2) + (s.read_after / setting.gain).powi(2)).sqrt();
        let snr = signal / (signal + s.npix * (sky_e + read * read)).sqrt();
        let peak = (signal * s.peak_share + sky_e) * setting.gain / s.full_scale;
        (snr, peak >= 1.0)
    }

    /// The usable stars expected without noise: the stars whose true SNR reaches the threshold
    /// and which do not saturate.
    pub fn expected(&self, setting: Setting, sky: Sky, threshold: f64) -> usize {
        self.fluxes
            .iter()
            .filter(|&&f| {
                let (snr, saturated) = self.star(f, setting, sky);
                snr >= threshold && !saturated
            })
            .count()
    }

    /// Measures a frame: fills `snr` with the measured SNRs of the usable stars, returns the
    /// saturated stars (those the extraction finds: true SNR at the threshold) and the background.
    pub fn measure(
        &self,
        setting: Setting,
        sky: Sky,
        threshold: f64,
        rng: &mut Rng,
        snr: &mut Vec<f64>,
    ) -> (u32, f64) {
        snr.clear();
        let mut saturated = 0;
        for &flux in &self.fluxes {
            let (truth, clipped) = self.star(flux, setting, sky);
            if clipped {
                if truth >= threshold {
                    saturated += 1;
                }
                continue;
            }
            let measured = truth + self.sensor.snr_noise * rng.gauss();
            if measured >= threshold {
                snr.push(measured);
            }
        }
        let level = sky.background * setting.exposure * setting.gain / self.sensor.full_scale;
        let background =
            (level * (1.0 + self.sensor.background_noise * rng.gauss())).clamp(0.0, 1.0);
        (saturated, background)
    }
}

/// The test camera: 50 µs to 15 s (the IMX296's range is of that order), gains 1 to 16.
pub const CAMERA: Camera = Camera {
    exposure_min: 50e-6,
    exposure_max: 15.0,
    gain_min: 1.0,
    gain_max: 16.0,
    background_max: 0.5,
};

/// The test need: a cadence that admits 2 s, 60 stars aimed at, 10 at least, SNR 5.
pub const NEED: Need = Need {
    exposure_max: 2.0,
    stars: 60,
    stars_min: 10,
    snr_threshold: 5.0,
    saturated_max: 3,
};

/// A frame of the run.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Step {
    /// The setting the frame was taken with.
    pub setting: Setting,
    pub found: usize,
    pub saturated: u32,
    pub background: f64,
    pub proposal: Proposal,
}

/// The SNR threshold of the simulated extraction: `NEED.snr_threshold`.
pub const THRESHOLD: f64 = 5.0;

/// Plays ring 2 from the policy's initial setting: see [`run_from`].
pub fn run(
    policy: &mut Policy,
    world: &World,
    frames: usize,
    delay: usize,
    seed: u64,
    sky: impl Fn(usize) -> Sky,
) -> Vec<Step> {
    let first = policy.initial();
    run_from(policy, first, world, frames, delay, seed, sky)
}

/// Plays ring 2: frame k is taken with the proposal of frame k − 1 − `delay` (`first` before),
/// measured, and given to the policy.
pub fn run_from(
    policy: &mut Policy,
    first: Setting,
    world: &World,
    frames: usize,
    delay: usize,
    seed: u64,
    sky: impl Fn(usize) -> Sky,
) -> Vec<Step> {
    let mut rng = Rng::new(seed);
    let mut snr = Vec::new();
    let mut steps: Vec<Step> = Vec::with_capacity(frames);
    let threshold = THRESHOLD;
    for k in 0..frames {
        let setting = if k > delay {
            steps[k - 1 - delay].proposal.setting
        } else {
            first
        };
        let (saturated, background) = world.measure(setting, sky(k), threshold, &mut rng, &mut snr);
        let frame = Frame {
            exposure: setting.exposure,
            gain: setting.gain,
            snr: &snr,
            saturated,
            background,
        };
        let proposal = policy.observe(&frame).expect("a simulated frame is valid");
        steps.push(Step {
            setting,
            found: snr.len(),
            saturated,
            background,
            proposal,
        });
    }
    steps
}

/// The index of a setting in the policy's ladder.
pub fn rung(policy: &Policy, setting: Setting) -> usize {
    policy
        .ladder()
        .position(|s| s == setting)
        .expect("a proposal is a rung of the ladder")
}

/// The number of times the proposal changes over the steps.
pub fn changes(steps: &[Step]) -> usize {
    steps
        .windows(2)
        .filter(|w| w[0].proposal.setting != w[1].proposal.setting)
        .count()
}

/// The moves of the proposal: (frame, from, to).
pub fn moves(steps: &[Step]) -> Vec<(usize, Setting, Setting)> {
    steps
        .windows(2)
        .enumerate()
        .filter(|(_, w)| w[0].proposal.setting != w[1].proposal.setting)
        .map(|(i, w)| (i + 1, w[0].proposal.setting, w[1].proposal.setting))
        .collect()
}

/// The number of times the proposal pumps within `frames` frames: A → B, B → A, A → B again, the
/// three moves no more than `frames` frames apart — the alternation the hysteresis forbids.
pub fn pumps(steps: &[Step], frames: usize) -> usize {
    moves(steps)
        .windows(3)
        .filter(|m| {
            m[2].0 - m[0].0 <= frames
                && m[1].1 == m[0].2
                && m[1].2 == m[0].1
                && m[2].1 == m[0].1
                && m[2].2 == m[0].2
        })
        .count()
}

/// Plays a scripted sky, every proposal applied at once: `script(frame, setting)` gives the SNRs
/// of the usable stars, the saturated stars and the background of the frame taken at `setting`.
pub fn drive(
    policy: &mut Policy,
    first: Setting,
    frames: usize,
    mut script: impl FnMut(usize, Setting) -> (Vec<f64>, u32, f64),
) -> Vec<Step> {
    let mut steps: Vec<Step> = Vec::with_capacity(frames);
    let mut setting = first;
    for k in 0..frames {
        let (snr, saturated, background) = script(k, setting);
        let frame = Frame {
            exposure: setting.exposure,
            gain: setting.gain,
            snr: &snr,
            saturated,
            background,
        };
        let proposal = policy.observe(&frame).expect("a scripted frame is valid");
        steps.push(Step {
            setting,
            found: snr.len(),
            saturated,
            background,
            proposal,
        });
        setting = proposal.setting;
    }
    steps
}

/// The number of frames whose state is `state` and whose previous frame's is not: the events.
pub fn events(steps: &[Step], wanted: impl Fn(State) -> bool) -> usize {
    let mut count = 0;
    let mut before = false;
    for step in steps {
        let now = wanted(step.proposal.state);
        if now && !before {
            count += 1;
        }
        before = now;
    }
    count
}

/// The usable stars a policy would predict at `to` from a noise-free frame at `from`: those whose
/// true SNR at `from`, scaled by min(1, t'/t) × min(1, g'/g), reaches the threshold (the
/// policy's rule, recomputed here on the truth).
pub fn predicted_noise_free(world: &World, from: Setting, to: Setting, sky: Sky) -> usize {
    let scale = (to.exposure / from.exposure).min(1.0) * (to.gain / from.gain).min(1.0);
    world
        .fluxes
        .iter()
        .filter(|&&f| {
            let (snr, saturated) = world.star(f, from, sky);
            !saturated && snr >= THRESHOLD && snr * scale >= THRESHOLD
        })
        .count()
}

/// The mean number of usable stars measured at `setting` over `frames` frames.
pub fn mean_found(world: &World, setting: Setting, sky: Sky, frames: usize, seed: u64) -> f64 {
    let mut rng = Rng::new(seed);
    let mut snr = Vec::new();
    let mut total = 0usize;
    for _ in 0..frames {
        world.measure(setting, sky, THRESHOLD, &mut rng, &mut snr);
        total += snr.len();
    }
    total as f64 / frames as f64
}
