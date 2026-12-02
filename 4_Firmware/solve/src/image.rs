// SOURCE: cyclops — 4_Firmware/solve/src/image.rs
// AUTHOR: engineer
// DATE: 2026-10-11 (revised 2026-10-19, #268: no JPEG; the corpus decodes its own)
// STATUS: active

//! The image a resolution starts from: a luminance image, `f32` per pixel, row-major, with the
//! sensor timestamp of its exposure when it has one.
//!
//! It is built from a luminance buffer (a synthetic image, for instance), from a raw frame as
//! `cyclops-capture` writes it (`.cyraw`, see `4_Firmware/capture/FORMAT.md`), Bayer or
//! monochrome. It reads no file format of its own: a host tool that has images in another format
//! decodes them to luminance itself (the real-sky corpus's JPEGs: `4_Firmware/corpus/`).
//!
//! **The frame's pixel format chooses the reading**, not the camera's model: the IMX296 exists in
//! colour and in monochrome under the same name, and the format is what says what the bytes hold.
//! A Bayer format ([`BAYER_PIXEL_FORMATS`]) is read by superpixel, a monochrome one
//! ([`MONO_PIXEL_FORMATS`]) at full resolution.
//!
//! **From Bayer to luminance: the 2×2 superpixel.** Each 2×2 cell of the mosaic (one red, two
//! green, one blue site) becomes one pixel, the sum of its four values. The image is half the
//! frame's size in each direction and covers the same field. The choice, and what it costs, are
//! in `4_Firmware/solve/README.md`; in short:
//! - no interpolation: a pixel is made of measured values only, and the sum keeps a star's flux;
//! - the colour of a star or of the sky does not imprint the mosaic's period on the image, which
//!   a mosaic read as grey would (a checkerboard the background estimate and the extraction's
//!   matched filter would see);
//! - the four orders of the mosaic (RGGB, GRBG, GBRG, BGGR, which follow the sensor's flips) give
//!   the same sum: the order needs no handling;
//! - a quarter of the pixels to extract from; the price is half the resolution, which a field
//!   of 20° over 2028 pixels (35″ per pixel) can afford.
//!
//! An odd last line or column of the frame, which has no complete cell, is dropped.
//!
//! **From a monochrome frame to luminance: each pixel as it is.** No colour filter, so no mosaic
//! to undo: the image is the frame, pixel for pixel, at its full resolution. Summing 2×2 cells
//! would buy none of what the superpixel buys a mosaic, and would halve the resolution: the
//! IMX296's 1456 × 1088 behind the 16 mm lens gives 44″ a pixel, 88″ once binned, coarser than
//! any image the suite proves. The choice and its cost are in `README.md`.

use cyclops_capture::frame_file::FrameHeader;
use std::fmt;

/// The largest image accepted, in pixels: the IMX477's full frame, 4056 × 3040. Extraction runs
/// in time and memory proportional to the pixel count, with no clock of its own: bounding the
/// size is what bounds it (`README.md`, "The time bound"). A Bayer frame becomes an image of a
/// quarter of its pixels, so every IMX477 mode fits; a monochrome frame keeps its pixels, and the
/// IMX296's 1456 × 1088 fits.
pub const MAX_PIXELS: u64 = 4056 * 3040;

/// The mosaic pixel formats read: CSI-2 packed, 10 or 12 bits, any of the four Bayer orders.
/// They are the raw formats of the IMX477 (and of the colour IMX296) under libcamera; `FORMAT.md`
/// describes the packing.
pub const BAYER_PIXEL_FORMATS: [&str; 8] = [
    "SRGGB12_CSI2P",
    "SGRBG12_CSI2P",
    "SGBRG12_CSI2P",
    "SBGGR12_CSI2P",
    "SRGGB10_CSI2P",
    "SGRBG10_CSI2P",
    "SGBRG10_CSI2P",
    "SBGGR10_CSI2P",
];

/// The monochrome pixel formats read: CSI-2 packed, 10 or 12 bits, packed as their Bayer kin.
/// `R10_CSI2P` is what the monochrome IMX296 gives: its driver's bus format is
/// `MEDIA_BUS_FMT_Y10_1X10`, which libcamera reads as `BayerFormat::MONO`, 10 bits, and its
/// Raspberry Pi pipeline delivers CSI-2 packed (`formats::R10_CSI2P`, V4L2 `Y10P`). `R12_CSI2P`
/// is its 12-bit kin, for a monochrome sensor that has one.
pub const MONO_PIXEL_FORMATS: [&str; 2] = ["R10_CSI2P", "R12_CSI2P"];

/// A luminance image, ready for extraction.
#[derive(Debug, Clone, PartialEq)]
pub struct Image {
    width: u32,
    height: u32,
    pixels: Vec<f32>,
    sensor_timestamp_ns: Option<u64>,
}

/// Why an image cannot be built.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImageError {
    /// Width or height is zero.
    Empty { width: u32, height: u32 },
    /// More pixels than [`MAX_PIXELS`].
    TooLarge { width: u32, height: u32 },
    /// The buffer does not hold `width × height` values.
    Length { expected: u64, actual: u64 },
    /// A pixel value is NaN or infinite.
    NotFinite { index: usize },
    /// The frame's pixel format is neither one of [`BAYER_PIXEL_FORMATS`] nor one of
    /// [`MONO_PIXEL_FORMATS`].
    PixelFormat(String),
    /// A line of the frame does not fit in its stride.
    Stride { stride: u32, needed: u64 },
    /// The frame holds less data than its lines need.
    Data { data_bytes: u64, needed: u64 },
}

impl fmt::Display for ImageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ImageError::Empty { width, height } => write!(f, "empty image ({width}×{height})"),
            ImageError::TooLarge { width, height } => {
                write!(f, "{width}×{height} is more than {MAX_PIXELS} pixels")
            }
            ImageError::Length { expected, actual } => {
                write!(f, "{actual} pixel values for an image of {expected}")
            }
            ImageError::NotFinite { index } => write!(f, "pixel {index} is not a finite number"),
            ImageError::PixelFormat(format) => write!(
                f,
                "pixel format `{format}` is not read (expected one of {}, {})",
                BAYER_PIXEL_FORMATS.join(", "),
                MONO_PIXEL_FORMATS.join(", ")
            ),
            ImageError::Stride { stride, needed } => {
                write!(f, "a line needs {needed} bytes, the stride is {stride}")
            }
            ImageError::Data { data_bytes, needed } => {
                write!(f, "{data_bytes} bytes of data, the lines need {needed}")
            }
        }
    }
}

impl std::error::Error for ImageError {}

impl Image {
    /// A luminance image from its pixels, row-major, `width × height` finite values. It has no
    /// sensor timestamp.
    pub fn from_luminance(width: u32, height: u32, pixels: Vec<f32>) -> Result<Image, ImageError> {
        check_size(width, height)?;
        let expected = u64::from(width) * u64::from(height);
        let actual = pixels.len() as u64;
        if actual != expected {
            return Err(ImageError::Length { expected, actual });
        }
        if let Some(index) = pixels.iter().position(|value| !value.is_finite()) {
            return Err(ImageError::NotFinite { index });
        }
        Ok(Image {
            width,
            height,
            pixels,
            sensor_timestamp_ns: None,
        })
    }

    /// The luminance image of a raw frame, with the frame's sensor timestamp: by 2×2 superpixel
    /// for a Bayer format, pixel for pixel for a monochrome one (module documentation). `data` is
    /// the frame's data as `frame_file::parse` returns it.
    pub fn from_frame(header: &FrameHeader, data: &[u8]) -> Result<Image, ImageError> {
        let format = header.pixel_format.as_str();
        let pixels = if let Some(index) = BAYER_PIXEL_FORMATS.iter().position(|f| *f == format) {
            let bits = if index < 4 { 12 } else { 10 };
            superpixels(header, data, bits)?
        } else if let Some(index) = MONO_PIXEL_FORMATS.iter().position(|f| *f == format) {
            let bits = if index == 0 { 10 } else { 12 };
            mono_pixels(header, data, bits)?
        } else {
            return Err(ImageError::PixelFormat(header.pixel_format.clone()));
        };
        let (width, height, pixels) = pixels;
        Ok(Image {
            width,
            height,
            pixels,
            sensor_timestamp_ns: Some(header.metadata.sensor_timestamp_ns),
        })
    }

    pub fn width(&self) -> u32 {
        self.width
    }

    pub fn height(&self) -> u32 {
        self.height
    }

    /// The pixels, row-major.
    pub fn pixels(&self) -> &[f32] {
        &self.pixels
    }

    /// The start of exposure of the frame this image comes from, in ns of `CLOCK_BOOTTIME`
    /// (`FORMAT.md`), or `None` for an image that does not come from the sensor.
    pub fn sensor_timestamp_ns(&self) -> Option<u64> {
        self.sensor_timestamp_ns
    }
}

/// The geometry of a packed frame checked against its data: the stride, as a `usize`, once every
/// line of the frame, `header.width` pixels of `bits` each, is known to be in `data`.
fn check_frame(header: &FrameHeader, data: &[u8], bits: u32) -> Result<usize, ImageError> {
    let line_bytes = packed_line_bytes(header.width, bits);
    let stride = u64::from(header.stride);
    if stride < line_bytes {
        return Err(ImageError::Stride {
            stride: header.stride,
            needed: line_bytes,
        });
    }
    let needed = stride * u64::from(header.height.saturating_sub(1)) + line_bytes;
    if (data.len() as u64) < needed {
        return Err(ImageError::Data {
            data_bytes: data.len() as u64,
            needed,
        });
    }
    Ok(stride as usize)
}

/// The 2×2 superpixel image of a Bayer frame: its width, height and pixels.
fn superpixels(
    header: &FrameHeader,
    data: &[u8],
    bits: u32,
) -> Result<(u32, u32, Vec<f32>), ImageError> {
    let frame_width = header.width;
    let (width, height) = (frame_width / 2, header.height / 2);
    check_size(width, height)?;
    let stride = check_frame(header, data, bits)?;

    // Two unpacked lines at a time: the memory used beyond the image is two lines.
    let mut top = vec![0u16; frame_width as usize];
    let mut bottom = vec![0u16; frame_width as usize];
    let mut pixels = Vec::with_capacity(width as usize * height as usize);
    for row in 0..height as usize {
        unpack_line(&data[2 * row * stride..], bits, &mut top);
        unpack_line(&data[(2 * row + 1) * stride..], bits, &mut bottom);
        for column in 0..width as usize {
            let (left, right) = (2 * column, 2 * column + 1);
            let sum = u32::from(top[left])
                + u32::from(top[right])
                + u32::from(bottom[left])
                + u32::from(bottom[right]);
            // At most 4 × 4095: exact in an f32.
            pixels.push(sum as f32);
        }
    }
    Ok((width, height, pixels))
}

/// The image of a monochrome frame, pixel for pixel: its width, height and pixels.
fn mono_pixels(
    header: &FrameHeader,
    data: &[u8],
    bits: u32,
) -> Result<(u32, u32, Vec<f32>), ImageError> {
    let (width, height) = (header.width, header.height);
    check_size(width, height)?;
    let stride = check_frame(header, data, bits)?;

    let mut line = vec![0u16; width as usize];
    let mut pixels = Vec::with_capacity(width as usize * height as usize);
    for row in 0..height as usize {
        unpack_line(&data[row * stride..], bits, &mut line);
        pixels.extend(line.iter().map(|&value| f32::from(value)));
    }
    Ok((width, height, pixels))
}

fn check_size(width: u32, height: u32) -> Result<(), ImageError> {
    if width == 0 || height == 0 {
        return Err(ImageError::Empty { width, height });
    }
    if u64::from(width) * u64::from(height) > MAX_PIXELS {
        return Err(ImageError::TooLarge { width, height });
    }
    Ok(())
}

/// Bytes of one packed line of `width` pixels: 12 bits pack 2 pixels in 3 bytes, 10 bits pack 4
/// in 5; a last incomplete group takes its whole size.
fn packed_line_bytes(width: u32, bits: u32) -> u64 {
    let width = u64::from(width);
    match bits {
        12 => width.div_ceil(2) * 3,
        _ => width.div_ceil(4) * 5,
    }
}

/// Unpacks the first `out.len()` pixels of a CSI-2 packed line (`FORMAT.md`).
fn unpack_line(line: &[u8], bits: u32, out: &mut [u16]) {
    if bits == 12 {
        // byte 0 = P0 bits 11..4, byte 1 = P1 bits 11..4, byte 2 = P1 bits 3..0 << 4 | P0 bits 3..0
        for (pair, bytes) in out.chunks_mut(2).zip(line.as_chunks::<3>().0) {
            let (b0, b1, b2) = (
                u16::from(bytes[0]),
                u16::from(bytes[1]),
                u16::from(bytes[2]),
            );
            pair[0] = (b0 << 4) | (b2 & 0x0F);
            if let Some(p1) = pair.get_mut(1) {
                *p1 = (b1 << 4) | (b2 >> 4);
            }
        }
    } else {
        // four bytes of bits 9..2, then one byte of the four pairs of bits 1..0, pixel 0 lowest
        for (group, bytes) in out.chunks_mut(4).zip(line.as_chunks::<5>().0) {
            let low = u16::from(bytes[4]);
            for (i, pixel) in group.iter_mut().enumerate() {
                *pixel = (u16::from(bytes[i]) << 2) | ((low >> (2 * i)) & 0x03);
            }
        }
    }
}
