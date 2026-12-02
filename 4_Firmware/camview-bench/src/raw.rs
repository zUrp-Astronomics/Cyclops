// SOURCE: cyclops — 4_Firmware/camview-bench/src/raw.rs
// AUTHOR: engineer
// DATE: 2026-10-17 (#151)
// STATUS: active — bench tool, throwaway

//! A raw frame of the sensor as `cam` writes it, and what the page shows of it.
//!
//! The format is `R10_CSI2P`, the IMX296's only one: 10 bits per pixel, CSI-2 packed — each group
//! of four pixels is five bytes, the first four the **8 high bits** of the four pixels, the fifth
//! their 2 low bits (pixel `i` in bits `2i..2i+2`). A line is `stride` bytes (1824 for the 1456
//! pixels of the IMX296: 1820 rounded up by the driver), learned from the file's size.
//!
//! - **The contrast** is stretched on the 8 high bits of each pixel, between the percentiles 0.5
//!   and 99.5 of the area shown ([`stretch`]): what made the frame readable by hand.
//! - **The full view** is the frame binned 2 × 2 (728 × 544 for the IMX296), light enough for the
//!   wifi at one frame a second; **the centre** is 480 × 360 pixels of the sensor at 1:1.
//! - **The sharpness** is Brenner's gradient on the centre ([`brenner`]), on the 10-bit values of
//!   the sensor, not on the stretched image.
//! - The views are 8-bit greyscale BMP ([`bmp`]): no compression, nothing to depend on, read by
//!   every browser.

/// The centre shown at 1:1, and on which the sharpness is measured: width and height in pixels.
pub const CENTRE: (usize, usize) = (480, 360);
/// The percentiles between which the contrast is stretched, in thousandths.
pub const STRETCH_PERMILLE: (u64, u64) = (5, 995);

/// The bytes of a packed line of `width` pixels, padding excluded.
pub fn packed_bytes(width: usize) -> usize {
    width.div_ceil(4) * 5
}

/// One raw frame, `R10_CSI2P`.
#[derive(Debug, Clone)]
pub struct Frame {
    pub width: usize,
    pub height: usize,
    pub stride: usize,
    pub data: Vec<u8>,
}

impl Frame {
    /// The frame of `width` × `height` pixels in `data`, a file of `cam`: its stride is its size
    /// divided by the height, and must hold a packed line.
    pub fn new(width: usize, height: usize, data: Vec<u8>) -> Result<Frame, String> {
        if width == 0 || height == 0 {
            return Err(format!("a frame of {width} x {height} pixels"));
        }
        if !data.len().is_multiple_of(height) || data.len() / height < packed_bytes(width) {
            return Err(format!(
                "{} bytes are not {height} lines of at least {} bytes ({width} pixels, R10_CSI2P)",
                data.len(),
                packed_bytes(width)
            ));
        }
        let stride = data.len() / height;
        Ok(Frame {
            width,
            height,
            stride,
            data,
        })
    }

    /// The 8 high bits of pixel (`x`, `y`).
    pub fn high(&self, x: usize, y: usize) -> u8 {
        self.data[y * self.stride + (x / 4) * 5 + x % 4]
    }

    /// The 10-bit value of pixel (`x`, `y`).
    pub fn value(&self, x: usize, y: usize) -> u16 {
        let group = y * self.stride + (x / 4) * 5;
        let low = (self.data[group + 4] >> (2 * (x % 4))) & 3;
        (u16::from(self.data[group + x % 4]) << 2) | u16::from(low)
    }

    /// The centre: (x, y, width, height), [`CENTRE`] or the whole frame if it is smaller.
    pub fn centre(&self) -> (usize, usize, usize, usize) {
        let w = CENTRE.0.min(self.width);
        let h = CENTRE.1.min(self.height);
        ((self.width - w) / 2, (self.height - h) / 2, w, h)
    }
}

/// Brenner's gradient on the centre: the mean, over its pixels, of `(I(x+2, y) − I(x, y))²`, `I`
/// the 10-bit values of the sensor. Larger is sharper; 0 for a uniform area.
pub fn brenner(frame: &Frame) -> f64 {
    let (x0, y0, w, h) = frame.centre();
    if w < 3 {
        return 0.0;
    }
    let mut sum: u64 = 0;
    for y in y0..y0 + h {
        for x in x0..x0 + w - 2 {
            let d = i64::from(frame.value(x + 2, y)) - i64::from(frame.value(x, y));
            sum += (d * d) as u64;
        }
    }
    sum as f64 / ((w - 2) * h) as f64
}

/// The stretch of an area from its histogram of 8-bit values: (low, high), the percentiles
/// [`STRETCH_PERMILLE`]; `high > low` always.
pub fn stretch(histogram: &[u64; 256]) -> (u8, u8) {
    let total: u64 = histogram.iter().sum();
    let at = |permille: u64| -> u8 {
        // The smallest value whose cumulative count reaches the percentile (at least one pixel).
        let want = (total * permille).div_ceil(1000).max(1);
        let mut seen = 0;
        for (value, count) in histogram.iter().enumerate() {
            seen += count;
            if seen >= want {
                return value as u8;
            }
        }
        255
    };
    let low = at(STRETCH_PERMILLE.0);
    let high = at(STRETCH_PERMILLE.1);
    if high > low {
        (low, high)
    } else if low < 255 {
        (low, low + 1)
    } else {
        (254, 255)
    }
}

/// `value` stretched from (low, high) to 0–255.
pub fn apply(value: u8, (low, high): (u8, u8)) -> u8 {
    let v = i32::from(value) - i32::from(low);
    (v * 255 / (i32::from(high) - i32::from(low))).clamp(0, 255) as u8
}

/// A view: 8-bit grey pixels, row by row from the top, and the stretch it was drawn with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct View {
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<u8>,
    pub stretch: (u8, u8),
}

/// The full frame, binned 2 × 2 (the mean of the 8 high bits of four pixels), stretched on the
/// histogram of every pixel's 8 high bits.
pub fn full_view(frame: &Frame) -> View {
    let mut histogram = [0u64; 256];
    for y in 0..frame.height {
        for x in 0..frame.width {
            histogram[usize::from(frame.high(x, y))] += 1;
        }
    }
    let stretch = stretch(&histogram);
    let (width, height) = ((frame.width / 2).max(1), (frame.height / 2).max(1));
    let mut pixels = Vec::with_capacity(width * height);
    for by in 0..height {
        for bx in 0..width {
            let (x, y) = (
                (2 * bx).min(frame.width - 1),
                (2 * by).min(frame.height - 1),
            );
            let (x1, y1) = ((x + 1).min(frame.width - 1), (y + 1).min(frame.height - 1));
            let sum = u32::from(frame.high(x, y))
                + u32::from(frame.high(x1, y))
                + u32::from(frame.high(x, y1))
                + u32::from(frame.high(x1, y1));
            pixels.push(apply((sum / 4) as u8, stretch));
        }
    }
    View {
        width,
        height,
        pixels,
        stretch,
    }
}

/// The centre at 1:1, stretched on its own histogram.
pub fn centre_view(frame: &Frame) -> View {
    let (x0, y0, width, height) = frame.centre();
    let mut histogram = [0u64; 256];
    for y in y0..y0 + height {
        for x in x0..x0 + width {
            histogram[usize::from(frame.high(x, y))] += 1;
        }
    }
    let stretch = stretch(&histogram);
    let mut pixels = Vec::with_capacity(width * height);
    for y in y0..y0 + height {
        for x in x0..x0 + width {
            pixels.push(apply(frame.high(x, y), stretch));
        }
    }
    View {
        width,
        height,
        pixels,
        stretch,
    }
}

/// `view` as a BMP file: 8 bits per pixel, a grey palette, rows bottom-up, each padded to four
/// bytes.
pub fn bmp(view: &View) -> Vec<u8> {
    let row = view.width.div_ceil(4) * 4;
    let offset = 14 + 40 + 256 * 4;
    let size = offset + row * view.height;
    let mut out = Vec::with_capacity(size);
    out.extend_from_slice(b"BM");
    out.extend_from_slice(&(size as u32).to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&(offset as u32).to_le_bytes());
    // BITMAPINFOHEADER.
    out.extend_from_slice(&40u32.to_le_bytes());
    out.extend_from_slice(&(view.width as i32).to_le_bytes());
    out.extend_from_slice(&(view.height as i32).to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // planes
    out.extend_from_slice(&8u16.to_le_bytes()); // bits per pixel
    out.extend_from_slice(&0u32.to_le_bytes()); // BI_RGB
    out.extend_from_slice(&((row * view.height) as u32).to_le_bytes());
    out.extend_from_slice(&2835u32.to_le_bytes()); // 72 dpi
    out.extend_from_slice(&2835u32.to_le_bytes());
    out.extend_from_slice(&256u32.to_le_bytes()); // colours used
    out.extend_from_slice(&0u32.to_le_bytes());
    for grey in 0..=255u8 {
        out.extend_from_slice(&[grey, grey, grey, 0]);
    }
    for y in (0..view.height).rev() {
        out.extend_from_slice(&view.pixels[y * view.width..(y + 1) * view.width]);
        out.resize(out.len() + row - view.width, 0);
    }
    out
}

/// What the page shows of a frame.
#[derive(Debug, Clone)]
pub struct Analysis {
    pub full: Vec<u8>,
    pub centre: Vec<u8>,
    pub full_stretch: (u8, u8),
    pub centre_stretch: (u8, u8),
    pub brenner: f64,
}

/// The two views, as BMP, and the sharpness of the centre.
pub fn analyse(frame: &Frame) -> Analysis {
    let full = full_view(frame);
    let centre = centre_view(frame);
    Analysis {
        full: bmp(&full),
        centre: bmp(&centre),
        full_stretch: full.stretch,
        centre_stretch: centre.stretch,
        brenner: brenner(frame),
    }
}
