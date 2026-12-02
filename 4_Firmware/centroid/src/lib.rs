// SOURCE: cyclops — 4_Firmware/centroid/src/lib.rs, the centroid without threshold of a star in a window
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active
// REVISED: 2026-10-21, #313: the flag `uncalibrated` and `CALIBRATED_FWHM_MIN` removed

//! The centroid and the photometry of one star in a window of pixels, by an estimator **without
//! threshold**, fitted to every pixel with its noise (#277). A brick of the core, ring 0 (the
//! workshop's `plans/anneaux-noyau.md`), at the sensor's edge: it speaks pixels and ADU.
//!
//! - The **model**: a round Gaussian integrated exactly over each pixel, on a flat background,
//!   fitted by Levenberg-Marquardt on `(x, y, F, ln σ)` to every pixel inside the window's frame,
//!   each weighted by its noise (photons, read noise, quantization) — `fit.rs`.
//! - The **background**: the window's frame (its outer ring of pixels), sigma-clipped —
//!   `background.rs`, after PHD2.
//! - The **SNR**: Simonetti's formula (2004), PHD2's, with its `1/nbg` corrected to `n/nbg`.
//! - The **flags**: saturated, at the edge, too faint, not converged, a neighbour in the way
//!   (`neighbour.rs`). No flag says « outside the calibrated domain »: the domain (1.6 to 5 px of
//!   true FWHM, SNR 30 to 500) is a property of the optical setting, which the fitted FWHM of one
//!   star cannot tell (the README, « The required domain »); ring 2 checks it on a frame's stars.
//!
//! Pure and deterministic: no clock, no I/O, no thread, no global state; total: every input gives
//! a `Star` or a typed `Error`, never a panic; bounded: `Centroider::new` allocates for the largest
//! window it is built for, `Centroider::measure` allocates nothing. What it proves, and how: the
//! README.

mod background;
mod erf;
mod fit;
mod neighbour;

/// The minimal SNR by default: under the bottom of the domain the estimator is proved on (30) and of
/// the one it is measured on (10).
pub const DEFAULT_MIN_SNR: f64 = 5.0;

/// The smallest window, in pixels, on each side: a frame of one pixel for the background and an
/// inside of 3 × 3 to fit.
pub const MIN_WINDOW: usize = 5;

/// The radius of a star's support, in FWHM: the disk its light is counted in for the edge and
/// the saturation. At 1.5 FWHM (3.5 σ), a Gaussian's pixels are under 2·10⁻³ of its peak.
pub const SUPPORT_FWHM: f64 = 1.5;

/// `2·√(2·ln 2)`: a Gaussian's FWHM over its σ.
pub const FWHM_PER_SIGMA: f64 = 2.354_820_045_030_949_3;

/// What is known of the sensor. Every level is a raw value of the pixels, in ADU.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sensor {
    /// The gain, e⁻/ADU; finite, > 0.
    pub gain: f64,
    /// The read noise, e⁻ RMS; finite, ≥ 0.
    pub read_noise: f64,
    /// The black level, ADU, subtracted from every pixel; finite, ≥ 0.
    pub black: f64,
    /// The saturation level, ADU: a pixel at or above it is saturated; finite, above `black`.
    pub saturation: f64,
}

/// What a `Centroider` is built with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Config {
    pub sensor: Sensor,
    /// The SNR under which a star is flagged `faint`; finite, > 0.
    pub min_snr: f64,
    /// The largest window it measures, px; at least `MIN_WINDOW` on each side.
    pub max_width: usize,
    pub max_height: usize,
}

impl Config {
    /// A configuration with the default minimal SNR, `DEFAULT_MIN_SNR`.
    pub fn new(sensor: Sensor, max_width: usize, max_height: usize) -> Self {
        Config {
            sensor,
            min_snr: DEFAULT_MIN_SNR,
            max_width,
            max_height,
        }
    }
}

/// A window of a monochrome frame (a Bayer frame arrives as superpixels or grey).
///
/// Pixel `(i, j)` (column i, row j) is `pixels[j·stride + i]`; its centre is at `(i, j)` in the
/// window's coordinates, at `(origin[0] + i, origin[1] + j)` in the frame's.
#[derive(Clone, Copy, Debug)]
pub struct Window<'a> {
    pub pixels: &'a [u16],
    pub width: usize,
    pub height: usize,
    /// The step between two rows, in pixels; at least `width`.
    pub stride: usize,
    /// The window's first pixel in the frame, px: it only serves to give the frame's coordinates.
    pub origin: [u32; 2],
}

/// Where the star is expected.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Guess {
    /// The approximate position, px, **in the window's coordinates**: inside
    /// `[−0.5, width − 0.5] × [−0.5, height − 0.5]`.
    pub position: [f64; 2],
    /// The expected FWHM, px, if known: the fit's first σ (else 1 px). Finite, > 0.
    pub fwhm: Option<f64>,
}

/// What can be said of a star beyond its numbers. A flagged star's position is **not presented
/// as valid**: `Star::valid` is false.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Flags {
    /// A pixel of its support is at or above the saturation level.
    pub saturated: bool,
    /// Its support (`SUPPORT_FWHM` around it) leaves the inside of the window: the light is
    /// truncated, or reaches the frame the background is measured on.
    pub edge: bool,
    /// Its SNR is under the minimal SNR (a flux ≤ 0 included).
    pub faint: bool,
    /// The fit did not converge, or left the window, or its σ left `[0.05, size]` px, or its
    /// normal matrix is not invertible.
    pub not_converged: bool,
    /// Light rises outwards somewhere around it (another star), or more than half of the frame
    /// is rejected from the background. « Maybe in the way »: a test at 5 σ, which an isolated
    /// star fails now and then (the README, « The flags »); its numbers are returned as for any
    /// other star.
    pub neighbour: bool,
}

impl Flags {
    /// No flag raised.
    pub fn none(&self) -> bool {
        *self == Flags::default()
    }
}

/// One star, in the frame's pixels and in ADU.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Star {
    /// The sub-pixel position, px, in the frame's coordinates (pixel centres at integers).
    pub position: [f64; 2],
    /// The covariance of the position, px², the background's uncertainty included.
    pub covariance: [[f64; 2]; 2],
    /// The flux, ADU: the integral of the fitted profile over the plane, above the background.
    pub flux: f64,
    /// The flux's standard deviation, ADU.
    pub flux_sigma: f64,
    /// The fitted FWHM, px.
    pub fwhm: f64,
    /// The local background, ADU per pixel, above the black level.
    pub background: f64,
    /// Simonetti's SNR (dimensionless).
    pub snr: f64,
    pub flags: Flags,
}

impl Star {
    /// The position is presented as valid: no flag.
    pub fn valid(&self) -> bool {
        self.flags.none()
    }
}

/// Which input is not finite.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Input {
    Gain,
    ReadNoise,
    Black,
    Saturation,
    MinSnr,
    Position,
    Fwhm,
}

/// Why an input is refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    NotFinite(Input),
    /// The gain is ≤ 0.
    GainNotPositive,
    /// The read noise or the black level is < 0.
    Negative(Input),
    /// The saturation level is not above the black level.
    SaturationNotAboveBlack,
    /// The minimal SNR is ≤ 0.
    MinSnrNotPositive,
    /// The largest window is smaller than `MIN_WINDOW` on a side.
    MaxWindowTooSmall,
    /// The window has no pixel.
    EmptyWindow,
    /// The window is smaller than `MIN_WINDOW` on a side.
    WindowTooSmall,
    /// The window is larger than the `Centroider` was built for.
    WindowTooLarge,
    /// The row step is smaller than the width.
    StrideTooSmall,
    /// The pixels end before the window's last row does.
    PixelsTooShort {
        needed: usize,
        given: usize,
    },
    /// The approximate position is outside the window.
    PositionOutsideWindow,
    /// The expected FWHM is ≤ 0.
    FwhmNotPositive,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::NotFinite(input) => write!(f, "{input:?} is not finite"),
            Error::GainNotPositive => write!(f, "the gain is not positive"),
            Error::Negative(input) => write!(f, "{input:?} is negative"),
            Error::SaturationNotAboveBlack => {
                write!(f, "the saturation level is not above the black level")
            }
            Error::MinSnrNotPositive => write!(f, "the minimal SNR is not positive"),
            Error::MaxWindowTooSmall => {
                write!(f, "the largest window is under {MIN_WINDOW} px on a side")
            }
            Error::EmptyWindow => write!(f, "the window is empty"),
            Error::WindowTooSmall => write!(f, "the window is under {MIN_WINDOW} px on a side"),
            Error::WindowTooLarge => write!(f, "the window is larger than the centroider's"),
            Error::StrideTooSmall => write!(f, "the row step is smaller than the width"),
            Error::PixelsTooShort { needed, given } => {
                write!(f, "the window needs {needed} pixels, {given} given")
            }
            Error::PositionOutsideWindow => {
                write!(f, "the approximate position is outside the window")
            }
            Error::FwhmNotPositive => write!(f, "the expected FWHM is not positive"),
        }
    }
}

impl std::error::Error for Error {}

/// The noise of a pixel, from the sensor: `V(μ) = max(μ, 0)/g + (σ_r/g)² + 1/12` ADU², μ the
/// expected value above the black level, ADU.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Noise {
    inverse_gain: f64,
    floor: f64,
}

impl Noise {
    fn new(sensor: &Sensor) -> Self {
        let read = sensor.read_noise / sensor.gain;
        Noise {
            inverse_gain: 1.0 / sensor.gain,
            floor: read * read + 1.0 / 12.0,
        }
    }

    pub(crate) fn variance(&self, mean: f64) -> f64 {
        mean.max(0.0) * self.inverse_gain + self.floor
    }
}

/// The pixels of a checked window, above the black level.
#[derive(Clone, Copy)]
pub(crate) struct Pixels<'a> {
    raw: &'a [u16],
    pub(crate) width: usize,
    pub(crate) height: usize,
    stride: usize,
    black: f64,
}

impl Pixels<'_> {
    /// Pixel (i, j) above the black level, ADU.
    pub(crate) fn at(&self, i: usize, j: usize) -> f64 {
        f64::from(self.raw[j * self.stride + i]) - self.black
    }

    fn raw(&self, i: usize, j: usize) -> f64 {
        f64::from(self.raw[j * self.stride + i])
    }
}

/// The centroid of one star in a window; built once for the largest window, reused for every star.
#[derive(Clone, Debug)]
pub struct Centroider {
    config: Config,
    noise: Noise,
    scratch: Scratch,
}

/// The working memory of `measure`, sized at construction.
#[derive(Clone, Debug)]
pub(crate) struct Scratch {
    pub(crate) frame: Vec<f64>,
    pub(crate) fit: fit::Scratch,
    pub(crate) cells: Vec<neighbour::Cell>,
}

impl Centroider {
    /// Checks the configuration and allocates the working memory for its largest window: the
    /// weights, 8 bytes a pixel, and a few hundred bytes a side (6.4 kB for 15 × 15).
    pub fn new(config: Config) -> Result<Self, Error> {
        let s = &config.sensor;
        for (value, input) in [
            (s.gain, Input::Gain),
            (s.read_noise, Input::ReadNoise),
            (s.black, Input::Black),
            (s.saturation, Input::Saturation),
            (config.min_snr, Input::MinSnr),
        ] {
            if !value.is_finite() {
                return Err(Error::NotFinite(input));
            }
        }
        if s.gain <= 0.0 {
            return Err(Error::GainNotPositive);
        }
        if s.read_noise < 0.0 {
            return Err(Error::Negative(Input::ReadNoise));
        }
        if s.black < 0.0 {
            return Err(Error::Negative(Input::Black));
        }
        if s.saturation <= s.black {
            return Err(Error::SaturationNotAboveBlack);
        }
        if config.min_snr <= 0.0 {
            return Err(Error::MinSnrNotPositive);
        }
        if config.max_width < MIN_WINDOW || config.max_height < MIN_WINDOW {
            return Err(Error::MaxWindowTooSmall);
        }
        let (w, h) = (config.max_width, config.max_height);
        Ok(Centroider {
            noise: Noise::new(s),
            scratch: Scratch {
                frame: vec![0.0; 2 * (w + h)],
                fit: fit::Scratch::new(w, h),
                cells: vec![neighbour::Cell::default(); neighbour::cells(w, h)],
            },
            config,
        })
    }

    pub fn config(&self) -> &Config {
        &self.config
    }

    /// Measures the star near `guess` in `window`. Allocates nothing.
    pub fn measure(&mut self, window: &Window<'_>, guess: &Guess) -> Result<Star, Error> {
        let pixels = self.check(window, guess)?;
        let noise = self.noise;
        let (w, h) = (pixels.width, pixels.height);

        let bg = background::estimate(&pixels, &noise, &mut self.scratch.frame);
        let start = fit::start(&pixels, bg.level, guess);
        let fitted = fit::fit(&pixels, bg.level, &noise, start, &mut self.scratch.fit);

        let [x, y, flux, log_sigma] = fitted.parameters;
        let sigma = log_sigma.exp();
        let fwhm = FWHM_PER_SIGMA * sigma;

        // The background's uncertainty, propagated through the fit: an error δB of the level moves
        // the parameters by −q·δB, q = A⁻¹·Σ w·∂μ/∂p.
        let var_b = noise.variance(bg.level) / bg.kept as f64;
        let q = fitted.background_sensitivity;
        let c = &fitted.covariance;
        let covariance = [
            [c[0][0] + q[0] * q[0] * var_b, c[0][1] + q[0] * q[1] * var_b],
            [c[1][0] + q[1] * q[0] * var_b, c[1][1] + q[1] * q[1] * var_b],
        ];
        let flux_variance = c[2][2] + q[2] * q[2] * var_b;

        // Simonetti (2004): S/N = F / √(F/g + n·σ_bg²·(1 + n/n_bg)), n the noise-equivalent area of
        // the fitted profile (pixels), σ_bg² the background pixel's variance, n_bg its pixels.
        let n = fitted.equivalent_area;
        let sky = noise.variance(bg.level);
        let denominator = flux.max(0.0) * noise.inverse_gain + n * sky * (1.0 + n / bg.kept as f64);
        let snr = flux / denominator.sqrt();

        let radius = SUPPORT_FWHM * fwhm;
        let inside = |c: f64, size: usize| c - radius >= 0.5 && c + radius <= size as f64 - 1.5;
        let finite_cov = covariance.iter().flatten().all(|v| v.is_finite());
        let flags = Flags {
            saturated: saturated(&pixels, self.config.sensor.saturation, [x, y], radius),
            edge: !(inside(x, w) && inside(y, h)),
            faint: snr.is_nan() || snr < self.config.min_snr,
            not_converged: !fitted.converged || !finite_cov,
            neighbour: bg.crowded
                || neighbour::rises(&pixels, bg.level, &noise, [x, y], &mut self.scratch.cells),
        };

        Ok(Star {
            position: [
                x + f64::from(window.origin[0]),
                y + f64::from(window.origin[1]),
            ],
            covariance,
            flux,
            flux_sigma: flux_variance.max(0.0).sqrt(),
            fwhm,
            background: bg.level,
            snr,
            flags,
        })
    }

    fn check<'a>(&self, window: &Window<'a>, guess: &Guess) -> Result<Pixels<'a>, Error> {
        let (w, h) = (window.width, window.height);
        if w == 0 || h == 0 {
            return Err(Error::EmptyWindow);
        }
        if w < MIN_WINDOW || h < MIN_WINDOW {
            return Err(Error::WindowTooSmall);
        }
        if w > self.config.max_width || h > self.config.max_height {
            return Err(Error::WindowTooLarge);
        }
        if window.stride < w {
            return Err(Error::StrideTooSmall);
        }
        // (h − 1)·stride + w, refused rather than overflowed.
        let needed = (h - 1)
            .checked_mul(window.stride)
            .and_then(|n| n.checked_add(w))
            .ok_or(Error::PixelsTooShort {
                needed: usize::MAX,
                given: window.pixels.len(),
            })?;
        if window.pixels.len() < needed {
            return Err(Error::PixelsTooShort {
                needed,
                given: window.pixels.len(),
            });
        }
        let [gx, gy] = guess.position;
        if !gx.is_finite() || !gy.is_finite() {
            return Err(Error::NotFinite(Input::Position));
        }
        if !(-0.5..=w as f64 - 0.5).contains(&gx) || !(-0.5..=h as f64 - 0.5).contains(&gy) {
            return Err(Error::PositionOutsideWindow);
        }
        if let Some(fwhm) = guess.fwhm {
            if !fwhm.is_finite() {
                return Err(Error::NotFinite(Input::Fwhm));
            }
            if fwhm <= 0.0 {
                return Err(Error::FwhmNotPositive);
            }
        }
        Ok(Pixels {
            raw: window.pixels,
            width: w,
            height: h,
            stride: window.stride,
            black: self.config.sensor.black,
        })
    }
}

/// A pixel of the window at or above the saturation level, whose centre is within the support's
/// radius plus half a pixel's diagonal of the star (PHD2's test, at the known level).
fn saturated(pixels: &Pixels<'_>, level: f64, centre: [f64; 2], radius: f64) -> bool {
    let reach = radius + std::f64::consts::FRAC_1_SQRT_2;
    let range = |c: f64, size: usize| {
        let lo = (c - reach).ceil().max(0.0);
        let hi = (c + reach).floor().min(size as f64 - 1.0);
        // A NaN or a centre far outside gives an empty range.
        if lo <= hi {
            (lo as usize, hi as usize + 1)
        } else {
            (1, 0)
        }
    };
    let (i0, i1) = range(centre[0], pixels.width);
    let (j0, j1) = range(centre[1], pixels.height);
    for j in j0..j1 {
        for i in i0..i1 {
            let (dx, dy) = (i as f64 - centre[0], j as f64 - centre[1]);
            if dx * dx + dy * dy <= reach * reach && pixels.raw(i, j) >= level {
                return true;
            }
        }
    }
    false
}
