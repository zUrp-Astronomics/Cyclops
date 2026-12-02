// SOURCE: cyclops — 4_Firmware/corpus/src/jpeg.rs
// AUTHOR: engineer
// DATE: 2026-10-19 (#268: from `cyclops-solve`, which reads the camera's frames only)
// STATUS: active

//! How a JPEG of the corpus becomes the luminance image `cyclops-solve` solves
//! ([`Image::from_luminance`]). The decoder is the corpus's, not the product's: `cyclops-solve`
//! reads the camera's frames only, and the corpus's images are JPEG files.
//!
//! **The sum of its channels.** A grey JPEG's pixel is its value, 0 to 255; a colour JPEG's
//! pixel is the sum of its red, green and blue values, 0 to 765, for the reason `cyclops-solve`'s
//! superpixel sums its four sites: no weighting, so the colour of a star changes its brightness
//! as little as a sum can, and the image keeps its size. The values are taken as the file holds
//! them: no gamma is undone (a JPEG's values are usually not linear in the light; the extraction
//! thresholds against the background's own noise, so a monotonic encoding moves its detections
//! little, but it weighs a star's centroid differently). The image is the file's pixel grid as
//! stored: an EXIF orientation is not applied, so its up direction is its first stored line.
//!
//! Its size is checked against [`MAX_PIXELS`] from the file's header, before anything is decoded.

use std::fmt;
use std::io::Cursor;
use std::path::Path;

use cyclops_solve::image::{Image, ImageError, MAX_PIXELS};
use image::{ImageFormat, ImageReader, Limits};

/// Why a JPEG file does not give an image.
#[derive(Debug, Clone, PartialEq)]
pub enum JpegError {
    /// The file is not a JPEG that can be decoded.
    Decode(String),
    /// Its pixels are not an image `cyclops-solve` takes: larger than [`MAX_PIXELS`], or empty.
    Image(ImageError),
}

impl fmt::Display for JpegError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            JpegError::Decode(reason) => write!(f, "not a JPEG that can be decoded: {reason}"),
            JpegError::Image(error) => write!(f, "{error}"),
        }
    }
}

impl std::error::Error for JpegError {}

/// Whether `file` names a JPEG: its extension is `jpg` or `jpeg`, in any case.
pub fn is_jpeg_name(file: &str) -> bool {
    Path::new(file)
        .extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            extension.eq_ignore_ascii_case("jpg") || extension.eq_ignore_ascii_case("jpeg")
        })
}

/// The luminance image of a JPEG file's bytes (module documentation): a grey pixel as is, a
/// colour pixel as the sum of its three channels. It has no sensor timestamp.
pub fn luminance(bytes: &[u8]) -> Result<Image, JpegError> {
    let reader = || ImageReader::with_format(Cursor::new(bytes), ImageFormat::Jpeg);
    let decode = |error: image::ImageError| JpegError::Decode(error.to_string());
    let (width, height) = reader().into_dimensions().map_err(decode)?;
    if u64::from(width) * u64::from(height) > MAX_PIXELS {
        return Err(JpegError::Image(ImageError::TooLarge { width, height }));
    }

    let mut limits = Limits::default();
    limits.max_image_width = Some(width);
    limits.max_image_height = Some(height);
    let mut decoder = reader();
    decoder.limits(limits);
    let decoded = decoder.decode().map_err(decode)?;
    if (decoded.width(), decoded.height()) != (width, height) {
        return Err(JpegError::Decode(format!(
            "the header says {width}×{height}, the data {}×{}",
            decoded.width(),
            decoded.height()
        )));
    }
    let pixels = if decoded.color().has_color() {
        decoded
            .into_rgb8()
            .pixels()
            .map(|p| f32::from(u16::from(p[0]) + u16::from(p[1]) + u16::from(p[2])))
            .collect()
    } else {
        decoded
            .into_luma8()
            .pixels()
            .map(|p| f32::from(p[0]))
            .collect()
    };
    Image::from_luminance(width, height, pixels).map_err(JpegError::Image)
}
