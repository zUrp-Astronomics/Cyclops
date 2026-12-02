//! Star lists: the stars of a frame written to a text file, for a solver that takes a list of
//! stars rather than a frame, and for whoever compares two of them. Two kinds:
//!
//! - **the truth** of a synthetic frame: the stars [`synthetic::star_field`] rendered in it, each
//!   with its position, the flux it was rendered with and its catalogue magnitude;
//! - **the extraction** of any frame: the stars tetra3's extraction finds in it, those the solver
//!   then hands to tetra3's solve ([`Solver::extract`](crate::solver::Solver::extract)), each with
//!   its position and its flux.
//!
//! **The pixels are those of the frame**, as `7_Docs/contrat-camera-solveur.md` § 4.5 writes
//! them: `x` the column, `y` the line, the centre of the frame's first pixel at `(0, 0)`, `y`
//! growing downwards — never those of the image the solver extracted from, nor tetra3's
//! centroids, whose origin is the centre of that image. For a monochrome frame the image is the
//! frame: `x = x_tetra3 + (width − 1)/2`. For a Bayer frame the image is its 2×2 superpixels:
//! `x = 2 x_tetra3 + ⌊width/2⌋ − 1/2`, `width` the frame's; the same for `y` with `height`.
//!
//! The format, a header of `# key=value` lines and one line per star, is written down in
//! `4_Firmware/solve/README.md`, "Star lists", for a reader that has no code of Cyclops.

use std::fmt::Write as _;

use tetra3::{Centroid, SolverDatabase};

use crate::image::BAYER_PIXEL_FORMATS;
use crate::synthetic::{self, Pointing, Rendering};

/// The first line of every star list: the format and its version.
pub const FORMAT_LINE: &str = "# cyclops-solve star list 1";

/// What a star list holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// The stars rendered in a synthetic frame.
    Truth,
    /// The stars the solver's extraction finds in a frame.
    Extraction,
}

impl Kind {
    fn name(self) -> &'static str {
        match self {
            Kind::Truth => "truth",
            Kind::Extraction => "extraction",
        }
    }

    fn columns(self) -> &'static str {
        match self {
            Kind::Truth => "x_px,y_px,flux,mag",
            Kind::Extraction => "x_px,y_px,flux",
        }
    }
}

/// One star of a list, on the frame's grid.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Star {
    /// Column, pixels of the frame, the first pixel's centre at 0.
    pub x_px: f64,
    /// Line, pixels of the frame, the first pixel's centre at 0, growing downwards.
    pub y_px: f64,
    /// The truth: the total flux rendered ([`Rendering::flux`]). The extraction: tetra3's `mass`,
    /// the sum of the star's pixels over its local background; `None` if tetra3 gave none.
    pub flux: Option<f64>,
    /// The catalogue magnitude (the truth only).
    pub magnitude: Option<f32>,
}

/// Whether a frame of `pixel_format` is read by 2×2 superpixel (a Bayer format) rather than
/// pixel for pixel (`image.rs`).
pub fn is_bayer(pixel_format: &str) -> bool {
    BAYER_PIXEL_FORMATS.contains(&pixel_format)
}

/// Where a point of the extracted image, in tetra3's coordinates (origin at that image's centre,
/// `+y` down), lies on the grid of the frame of `frame_width × frame_height` pixels: contract
/// § 4.5. `superpixels`: the image is the frame's 2×2 superpixels (a Bayer frame); else it is
/// the frame.
pub fn to_frame(
    x: f64,
    y: f64,
    frame_width: u32,
    frame_height: u32,
    superpixels: bool,
) -> (f64, f64) {
    if superpixels {
        (
            2.0 * x + f64::from(frame_width / 2) - 0.5,
            2.0 * y + f64::from(frame_height / 2) - 0.5,
        )
    } else {
        (
            x + f64::from(frame_width - 1) / 2.0,
            y + f64::from(frame_height - 1) / 2.0,
        )
    }
}

/// The truth of a synthetic frame of `frame_width × frame_height` pixels: the stars
/// [`synthetic::rendered_stars`] gives for the image the frame is made from (its 2×2
/// superpixels when `superpixels`, else the frame itself) and `rendering.max_stars`, in that
/// order, on the frame's grid, with the flux `rendering` gives them and their catalogue
/// magnitude.
pub fn truth(
    database: &SolverDatabase,
    pointing: &Pointing,
    field_deg: f64,
    (frame_width, frame_height): (u32, u32),
    superpixels: bool,
    rendering: &Rendering,
) -> Vec<Star> {
    let (width, height) = if superpixels {
        (frame_width / 2, frame_height / 2)
    } else {
        (frame_width, frame_height)
    };
    // `rendered_stars` counts from the image's first pixel; `to_frame` from its centre.
    let (cx, cy) = (f64::from(width - 1) / 2.0, f64::from(height - 1) / 2.0);
    synthetic::rendered_stars(
        database,
        pointing,
        field_deg,
        width,
        height,
        rendering.max_stars,
    )
    .into_iter()
    .map(|(column, line, magnitude)| {
        let (x_px, y_px) = to_frame(
            column - cx,
            line - cy,
            frame_width,
            frame_height,
            superpixels,
        );
        Star {
            x_px,
            y_px,
            flux: Some(f64::from(rendering.flux(magnitude))),
            magnitude: Some(magnitude),
        }
    })
    .collect()
}

/// The extraction of a frame of `frame_width × frame_height` pixels: tetra3's `centroids`, in
/// their order, on the frame's grid, with their mass as flux.
pub fn extraction(
    centroids: &[Centroid],
    (frame_width, frame_height): (u32, u32),
    superpixels: bool,
) -> Vec<Star> {
    centroids
        .iter()
        .map(|centroid| {
            let (x_px, y_px) = to_frame(
                f64::from(centroid.x),
                f64::from(centroid.y),
                frame_width,
                frame_height,
                superpixels,
            );
            Star {
                x_px,
                y_px,
                flux: centroid.mass.map(f64::from),
                magnitude: None,
            }
        })
        .collect()
}

/// The text of a star list: [`FORMAT_LINE`], `# kind=…`, the `fields` as `# key=value` lines in
/// their order, `# stars=` and `# columns=`, then one line per star. A key or a value must hold
/// no space and no `=` in a key; the callers' are fixed names and numbers.
pub fn render(kind: Kind, fields: &[(&str, String)], stars: &[Star]) -> String {
    let mut text = format!("{FORMAT_LINE}\n# kind={}\n", kind.name());
    for (key, value) in fields {
        let _ = writeln!(text, "# {key}={value}");
    }
    let _ = writeln!(text, "# stars={}", stars.len());
    let _ = writeln!(text, "# columns={}", kind.columns());
    for star in stars {
        let _ = write!(text, "{:.4} {:.4} ", star.x_px, star.y_px);
        match star.flux {
            Some(flux) => {
                let _ = write!(text, "{flux:.3}");
            }
            None => text.push_str("none"),
        }
        if kind == Kind::Truth {
            match star.magnitude {
                Some(magnitude) => {
                    let _ = write!(text, " {magnitude:.4}");
                }
                None => text.push_str(" none"),
            }
        }
        text.push('\n');
    }
    text
}
