// SOURCE: cyclops — 4_Firmware/solve/src/synthetic.rs
// AUTHOR: engineer
// DATE: 2026-10-11 (revised 2026-10-19, #260: the cut to the N brightest stars, the brightness
// scaled to a database's limit)
// STATUS: active

//! Synthetic images: star fields rendered from a database's own catalogue at a known pointing,
//! and raw `.cyraw` frames made from them — 12-bit Bayer mosaics of the IMX477's geometry, or
//! 10-bit monochrome frames of the IMX296's. They are what proves, without a sky, that a database
//! and the parameters of validity can solve — on PC in the suite, and on the Pi by the
//! procedure of `4_Firmware/solve/README.md`.
//!
//! The rendering is deliberately simple, and documented so that nobody takes it for a model of
//! the camera: an ideal pinhole projection (no distortion), the catalogue's stars only (to the
//! database's magnitude limit, or its `N` brightest in the field when [`Rendering::max_stars`]
//! cuts them), a Gaussian point spread function, a flat background, Gaussian noise from a seeded
//! generator. The same inputs give the same image.

use cyclops_capture::frame_file::FrameHeader;
use cyclops_capture::settings::{
    AppliedMode, Crop, FrameMetadata, ModeRequest, Requested, SensorMode,
};
use tetra3::SolverDatabase;

/// A pointing: where the image centre is, and how the image is turned.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pointing {
    /// Right ascension of the image centre, degrees (ICRS).
    pub ra_deg: f64,
    /// Declination of the image centre, degrees (ICRS).
    pub dec_deg: f64,
    /// Position angle of the image's up direction, from North through East, degrees: the
    /// convention of [`Solution::roll_deg`](crate::outcome::Solution::roll_deg).
    pub roll_deg: f64,
}

/// How a star field is rendered.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rendering {
    /// Level of the flat background.
    pub background: f32,
    /// Standard deviation of the Gaussian noise added to every pixel.
    pub noise_sigma: f32,
    /// Standard deviation of the Gaussian point spread function, pixels.
    pub psf_sigma_px: f32,
    /// Total flux of a magnitude-0 star; a star of magnitude `m` has `flux_mag0 × 10^(−0.4 m)`.
    pub flux_mag0: f32,
    /// Seed of the noise.
    pub seed: u64,
    /// `Some(n)`: only the `n` brightest stars of the field are rendered (fewer if the field holds
    /// fewer), as a guide scope's short exposure sees a few stars of a field; `None`: every star
    /// of the database in the field.
    pub max_stars: Option<usize>,
}

/// The magnitude the default rendering's brightness is made for: the test database's limit
/// (`star_max_magnitude_applied=6.6142273` in `stardb/bases/test-20-24.record`), to a tenth.
pub const DEFAULT_LIMIT_MAGNITUDE: f32 = 6.6;

impl Default for Rendering {
    /// A star at the test database's limit (magnitude 6.6) peaks about 17σ over the background;
    /// the brightest stars exceed what a 12-bit frame holds, as they would on the sensor.
    fn default() -> Rendering {
        Rendering {
            background: 200.0,
            noise_sigma: 5.0,
            psf_sigma_px: 1.2,
            flux_mag0: 350_000.0,
            seed: 1,
            max_stars: None,
        }
    }
}

impl Rendering {
    /// The total flux a star of `magnitude` is rendered with, in units of the luminance image:
    /// `flux_mag0 × 10^(−0.4 magnitude)`, before the noise, and before a frame rounds and clips
    /// its pixels.
    pub fn flux(&self, magnitude: f32) -> f32 {
        self.flux_mag0 * 10f32.powf(-0.4 * magnitude)
    }

    /// The default rendering, its brightness moved so that a star at `limit_magnitude` — a
    /// database's limit, `props.star_max_magnitude` — peaks as a star at the test database's
    /// limit does in the default (about 17σ over the background): `flux_mag0` is multiplied by
    /// `10^(0.4 × (limit_magnitude − 6.6))`. So every star a database holds is rendered well over
    /// the extraction's 5σ threshold, whatever its limit; the brightest saturate a 10- or 12-bit
    /// frame, as they would on a sensor.
    ///
    /// The scale depends on the database, not on the field or on a cut: the stars common to two
    /// frames of the same pointing, cut at different counts, are rendered alike.
    pub fn for_limit_magnitude(limit_magnitude: f32) -> Rendering {
        let default = Rendering::default();
        Rendering {
            flux_mag0: default.flux_mag0
                * 10f32.powf(0.4 * (limit_magnitude - DEFAULT_LIMIT_MAGNITUDE)),
            ..default
        }
    }
}

/// The camera axes, in ICRS: x to the right of the image, y down, z along the boresight (the
/// frame of tetra3's `Solution::qicrs2cam`). Not mirrored: with North up, East is on the left,
/// as the sky is seen.
fn camera_axes(pointing: &Pointing) -> [[f64; 3]; 3] {
    let (ra, dec, roll) = (
        pointing.ra_deg.to_radians(),
        pointing.dec_deg.to_radians(),
        pointing.roll_deg.to_radians(),
    );
    let boresight = [dec.cos() * ra.cos(), dec.cos() * ra.sin(), dec.sin()];
    let north = [-dec.sin() * ra.cos(), -dec.sin() * ra.sin(), dec.cos()];
    let east = [-ra.sin(), ra.cos(), 0.0];
    let up: [f64; 3] = std::array::from_fn(|i| roll.cos() * north[i] + roll.sin() * east[i]);
    let y = up.map(|c| -c);
    let z = boresight;
    let x = [
        y[1] * z[2] - y[2] * z[1],
        y[2] * z[0] - y[0] * z[2],
        y[0] * z[1] - y[1] * z[0],
    ];
    [x, y, z]
}

fn dot(a: &[f64; 3], b: [f32; 3]) -> f64 {
    a[0] * f64::from(b[0]) + a[1] * f64::from(b[1]) + a[2] * f64::from(b[2])
}

/// Where the stars of `database` fall in an image of `width × height` pixels and horizontal
/// field `field_deg`, pointed at `pointing`: `(column, line, magnitude)`, column and line in
/// pixels from the first pixel's centre. Only the stars inside the image are returned.
pub fn project_stars(
    database: &SolverDatabase,
    pointing: &Pointing,
    field_deg: f64,
    width: u32,
    height: u32,
) -> Vec<(f64, f64, f32)> {
    let [x, y, z] = camera_axes(pointing);
    let focal_px = (f64::from(width) / 2.0) / (field_deg.to_radians() / 2.0).tan();
    // tetra3's centroids have their origin at ((width − 1) / 2, (height − 1) / 2).
    let (cx, cy) = (f64::from(width - 1) / 2.0, f64::from(height - 1) / 2.0);
    let stars = database.star_catalog.stars();
    database
        .star_vectors
        .iter()
        .zip(stars)
        .filter_map(|(vector, star)| {
            let depth = dot(&z, *vector);
            if depth <= 0.0 {
                return None;
            }
            let column = cx + focal_px * dot(&x, *vector) / depth;
            let line = cy + focal_px * dot(&y, *vector) / depth;
            let inside = (-0.5..f64::from(width) - 0.5).contains(&column)
                && (-0.5..f64::from(height) - 0.5).contains(&line);
            inside.then_some((column, line, star.mag))
        })
        .collect()
}

/// The stars [`star_field`] renders: those of [`project_stars`], cut to the `max_stars`
/// brightest (the lowest magnitudes; between equal magnitudes, the catalogue's order, which is
/// tetra3's brightness order) when `max_stars` is `Some`. Brightest first when cut.
pub fn rendered_stars(
    database: &SolverDatabase,
    pointing: &Pointing,
    field_deg: f64,
    width: u32,
    height: u32,
    max_stars: Option<usize>,
) -> Vec<(f64, f64, f32)> {
    let mut stars = project_stars(database, pointing, field_deg, width, height);
    if let Some(count) = max_stars {
        // A stable sort: tetra3 stores its catalogue brightest first, so this keeps its order.
        stars.sort_by(|a, b| a.2.total_cmp(&b.2));
        stars.truncate(count);
    }
    stars
}

/// A star field: the stars of `database` seen at `pointing`, in a luminance image of
/// `width × height` pixels and horizontal field `field_deg`, cut to the brightest if
/// `rendering.max_stars` says so ([`rendered_stars`]). Row-major pixels.
pub fn star_field(
    database: &SolverDatabase,
    pointing: &Pointing,
    field_deg: f64,
    width: u32,
    height: u32,
    rendering: &Rendering,
) -> Vec<f32> {
    let mut pixels = vec![rendering.background; width as usize * height as usize];
    let stars = rendered_stars(
        database,
        pointing,
        field_deg,
        width,
        height,
        rendering.max_stars,
    );
    for (column, line, magnitude) in stars {
        let flux = rendering.flux(magnitude);
        add_star(
            &mut pixels,
            width,
            column,
            line,
            flux,
            rendering.psf_sigma_px,
        );
    }
    add_noise(&mut pixels, rendering.noise_sigma, rendering.seed);
    pixels
}

/// Adds a star of total flux `flux`, a Gaussian of `sigma_px`, centred at `(column, line)`.
pub fn add_star(pixels: &mut [f32], width: u32, column: f64, line: f64, flux: f32, sigma_px: f32) {
    let width = width as usize;
    let height = pixels.len() / width;
    let sigma = f64::from(sigma_px);
    let reach = (4.0 * sigma).ceil() as i64;
    let peak = f64::from(flux) / (2.0 * std::f64::consts::PI * sigma * sigma);
    let (c0, l0) = (column.round() as i64, line.round() as i64);
    for l in (l0 - reach).max(0)..=(l0 + reach).min(height as i64 - 1) {
        for c in (c0 - reach).max(0)..=(c0 + reach).min(width as i64 - 1) {
            let (dc, dl) = (c as f64 - column, l as f64 - line);
            let value = peak * (-(dc * dc + dl * dl) / (2.0 * sigma * sigma)).exp();
            pixels[l as usize * width + c as usize] += value as f32;
        }
    }
}

/// Adds Gaussian noise of standard deviation `sigma` to every pixel, from `seed`.
pub fn add_noise(pixels: &mut [f32], sigma: f32, seed: u64) {
    let mut random = Random::new(seed);
    for pixel in pixels {
        *pixel += sigma * random.gaussian() as f32;
    }
}

/// A small seeded generator (SplitMix64): the same seed, the same sequence, on every machine.
/// For synthetic images only; nothing here needs randomness of quality.
#[derive(Debug, Clone)]
pub struct Random(u64);

impl Random {
    pub fn new(seed: u64) -> Random {
        Random(seed)
    }

    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Uniform in [0, 1).
    pub fn uniform(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }

    /// Standard normal (Box–Muller).
    pub fn gaussian(&mut self) -> f64 {
        let u1 = 1.0 - self.uniform();
        let u2 = self.uniform();
        (-2.0 * u1.ln()).sqrt() * (2.0 * std::f64::consts::PI * u2).cos()
    }
}

/// Pixel format of the synthetic Bayer frames.
pub const FRAME_PIXEL_FORMAT: &str = "SRGGB12_CSI2P";

/// Pixel format of the synthetic monochrome frames: the monochrome IMX296's
/// (`image::MONO_PIXEL_FORMATS`).
pub const MONO_FRAME_PIXEL_FORMAT: &str = "R10_CSI2P";

/// The largest value of a 10-bit pixel.
const MAX_10_BIT: f32 = 1023.0;

/// The stride of a line of `line_bytes`: libcamera pads lines, and 32 bytes is the alignment of
/// the Pi's raw buffers.
fn stride_of(line_bytes: usize) -> usize {
    line_bytes.div_ceil(32) * 32
}

/// A raw frame whose 2×2 superpixel image is `pixels` (`width × height`, luminance): a
/// `2·width × 2·height` mosaic, 12 bits, CSI-2 packed, each of the four sites of a cell holding a
/// quarter of its pixel, rounded and clipped to 0..4095 as a sensor clips. The mosaic is grey:
/// the four sites of a cell are equal, whatever their colour.
///
/// The header says what the frame is: camera `synthetic`, timestamp `sensor_timestamp_ns`.
/// Returns the header and the data, for `frame_file::save` or `FrameHeader::encode`.
pub fn raw_frame(
    pixels: &[f32],
    width: u32,
    height: u32,
    sensor_timestamp_ns: u64,
) -> (FrameHeader, Vec<u8>) {
    let (frame_width, frame_height) = (2 * width, 2 * height);
    let line_bytes = frame_width as usize / 2 * 3;
    let stride = stride_of(line_bytes);
    let mut data = vec![0u8; stride * frame_height as usize];
    for (row, line) in pixels.chunks_exact(width as usize).enumerate() {
        let mut packed = Vec::with_capacity(line_bytes);
        for value in line {
            let site = (value / 4.0).round().clamp(0.0, 4095.0) as u16;
            // Two equal pixels in three bytes (FORMAT.md, SRGGB12_CSI2P).
            let high = (site >> 4) as u8;
            let low = (site & 0x0F) as u8;
            packed.extend_from_slice(&[high, high, (low << 4) | low]);
        }
        for twin in 0..2 {
            let start = (2 * row + twin) * stride;
            data[start..start + line_bytes].copy_from_slice(&packed);
        }
    }
    let mode = SensorMode {
        width: frame_width,
        height: frame_height,
        bit_depth: 12,
    };
    let header = header(FRAME_PIXEL_FORMAT, mode, stride, &data, sensor_timestamp_ns);
    (header, data)
}

/// A monochrome raw frame whose image is `pixels` (`width × height`, luminance), pixel for pixel:
/// 10 bits, CSI-2 packed (`R10_CSI2P`, four pixels in five bytes, `capture/FORMAT.md`), each
/// pixel rounded and clipped to 0..1023 as a sensor clips. At 1456 × 1088 it is a frame of the
/// monochrome IMX296's only mode.
///
/// The header says what the frame is: camera `synthetic`, timestamp `sensor_timestamp_ns`.
/// Returns the header and the data, for `frame_file::save` or `FrameHeader::encode`.
pub fn raw_mono_frame(
    pixels: &[f32],
    width: u32,
    height: u32,
    sensor_timestamp_ns: u64,
) -> (FrameHeader, Vec<u8>) {
    let line_bytes = (width as usize).div_ceil(4) * 5;
    let stride = stride_of(line_bytes);
    let mut data = vec![0u8; stride * height as usize];
    for (row, line) in pixels.chunks_exact(width as usize).enumerate() {
        let start = row * stride;
        for (group, bytes) in line
            .chunks(4)
            .zip(data[start..start + line_bytes].as_chunks_mut::<5>().0)
        {
            // Four bytes of bits 9..2, then one byte of the four pairs of bits 1..0, pixel 0 in
            // the low bits (FORMAT.md, R10_CSI2P).
            for (i, value) in group.iter().enumerate() {
                let pixel = value.round().clamp(0.0, MAX_10_BIT) as u16;
                bytes[i] = (pixel >> 2) as u8;
                bytes[4] |= ((pixel & 0x03) as u8) << (2 * i);
            }
        }
    }
    let mode = SensorMode {
        width,
        height,
        bit_depth: 10,
    };
    let header = header(
        MONO_FRAME_PIXEL_FORMAT,
        mode,
        stride,
        &data,
        sensor_timestamp_ns,
    );
    (header, data)
}

/// The header of a synthetic frame of `mode`, uncropped and unbinned.
fn header(
    pixel_format: &str,
    mode: SensorMode,
    stride: usize,
    data: &[u8],
    sensor_timestamp_ns: u64,
) -> FrameHeader {
    FrameHeader {
        camera_model: "synthetic".into(),
        camera_id: "synthetic".into(),
        libcamera_version: "none".into(),
        frame_index: 0,
        frame_sequence: 0,
        pixel_format: pixel_format.into(),
        width: mode.width,
        height: mode.height,
        stride: stride as u32,
        data_bytes: data.len() as u64,
        requested: Requested {
            mode: ModeRequest {
                mode,
                expected_binning: None,
            },
            exposure_us: 1_000_000,
            analogue_gain: 1.0,
        },
        metadata: FrameMetadata {
            sensor_timestamp_ns,
            exposure_us: 1_000_000,
            analogue_gain: 1.0,
        },
        applied_mode: AppliedMode::new(
            mode,
            Crop {
                x: 0,
                y: 0,
                width: mode.width,
                height: mode.height,
            },
        ),
    }
}
