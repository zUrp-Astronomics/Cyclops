// SOURCE: cyclops — 4_Firmware/corpus/src/reference.rs
// AUTHOR: engineer
// DATE: 2026-10-12
// STATUS: active

//! The reference solution of an image, independent of tetra3: astrometry.net's `solve-field`,
//! run by `ci/real-corpus.sh` on the image itself, with its own star extraction and its own
//! catalogue (Tycho-2 index files). This module reads what it wrote, through astrometry.net's own
//! tools, so that no WCS arithmetic is redone here:
//!
//! - `wcsinfo <IMAGE>.wcs` gives the image size;
//! - `wcs-xy2rd` gives the sky position of four pixels of the image: its centre, a point a
//!   quarter of its height above the centre, and the middle of its left and right edges;
//! - `<IMAGE>.corr`, a FITS table, lists the stars the reference matched, with the position the
//!   solution gives each and its catalogue position: their distance is the reference's residual.
//!
//! **Pixel convention.** `solve-field` reads a JPEG as stored, first line first: its pixel
//! `(x, y)`, 1-based, is the centre of column `x − 1` and line `y − 1`, `y` growing downwards.
//! tetra3's centroids have their origin at the image centre, `((W − 1)/2, (H − 1)/2)` in 0-based
//! pixel centres: in this convention, `((W + 1)/2, (H + 1)/2)`. The edges of the image are at
//! `x = 0.5` and `x = W + 0.5`.
//!
//! From those points, the quantities are defined exactly as `cyclops-solve` defines its own
//! (`4_Firmware/solve/README.md`, "What it returns"):
//! - the centre is the sky position of the image centre;
//! - the roll is the position angle, at the centre, of the point above it;
//! - the horizontal field is the angle between the middle of the left edge and the middle of the
//!   right edge: for a gnomonic image of focal length `f` pixels, `2 atan(W / 2f)`, tetra3's
//!   definition of its field of view;
//! - the image is mirrored when the right edge is East of the up direction (90° from the roll
//!   through East) rather than West (270°): a camera's image of the sky has East on the left.

use std::path::Path;
use std::process::Command;

use cyclops_solve::solver::position_angle_deg;

use crate::fits;
use crate::judge::separation_deg;

/// The reference solution of one image.
#[derive(Debug, Clone, PartialEq)]
pub struct Reference {
    /// Image size, pixels.
    pub width: u32,
    pub height: u32,
    /// Sky position of the image centre, degrees (ICRS, J2000).
    pub ra_deg: f64,
    pub dec_deg: f64,
    /// Position angle of the image's up direction at its centre, East of North, degrees.
    pub roll_deg: f64,
    /// Angle between the middles of the left and right edges, degrees.
    pub field_deg: f64,
    pub mirrored: bool,
    /// Stars the reference matched.
    pub matched_stars: usize,
    /// RMS of the distances between the matched stars as the reference places them and their
    /// catalogue positions, arcseconds: the reference's own precision.
    pub residual_rms_arcsec: f64,
}

/// The sky positions of the four reference pixels of an image of `width × height`, in the order
/// centre, above the centre, left edge, right edge: `(x, y)` in `solve-field`'s convention.
pub fn reference_pixels(width: u32, height: u32) -> [(f64, f64); 4] {
    let (w, h) = (f64::from(width), f64::from(height));
    let (cx, cy) = ((w + 1.0) / 2.0, (h + 1.0) / 2.0);
    [(cx, cy), (cx, cy - h / 4.0), (0.5, cy), (w + 0.5, cy)]
}

impl Reference {
    /// The reference from the sky positions of [`reference_pixels`] and the matched stars.
    pub fn from_points(
        width: u32,
        height: u32,
        [centre, up, left, right]: [(f64, f64); 4],
        residuals_arcsec: &[f64],
    ) -> Reference {
        let roll_deg = position_angle_deg(centre.0, centre.1, up.0, up.1);
        let right_deg = position_angle_deg(centre.0, centre.1, right.0, right.1);
        // Right is 270° (West) from up on a direct image, 90° (East) on a mirrored one.
        let mirrored = (right_deg - roll_deg).rem_euclid(360.0) < 180.0;
        let squares: f64 = residuals_arcsec.iter().map(|r| r * r).sum();
        Reference {
            width,
            height,
            ra_deg: centre.0,
            dec_deg: centre.1,
            roll_deg,
            field_deg: separation_deg(left.0, left.1, right.0, right.1),
            mirrored,
            matched_stars: residuals_arcsec.len(),
            residual_rms_arcsec: (squares / residuals_arcsec.len().max(1) as f64).sqrt(),
        }
    }

    /// Reads the reference `solve-field` wrote for an image: `<stem>.wcs` and `<stem>.corr` in
    /// `dir`. Runs `wcsinfo` and `wcs-xy2rd`, which must be on the PATH.
    pub fn read(dir: &Path, stem: &str) -> Result<Reference, String> {
        let wcs = dir.join(format!("{stem}.wcs"));
        let corr = dir.join(format!("{stem}.corr"));
        if !wcs.is_file() {
            return Err(format!(
                "no reference: solve-field did not solve the image ({} is missing)",
                wcs.display()
            ));
        }
        let wcs_arg = wcs.to_str().ok_or("the reference path is not UTF-8")?;
        let (width, height) = parse_wcsinfo(&run("wcsinfo", &[wcs_arg])?)?;
        let mut points = [(0.0, 0.0); 4];
        for (point, (x, y)) in points.iter_mut().zip(reference_pixels(width, height)) {
            let (x, y) = (format!("{x}"), format!("{y}"));
            *point = parse_xy2rd(&run("wcs-xy2rd", &["-w", wcs_arg, "-x", &x, "-y", &y])?)?;
        }
        let bytes = std::fs::read(&corr).map_err(|e| format!("{}: {e}", corr.display()))?;
        let residuals = residuals_arcsec(&bytes).map_err(|e| format!("{}: {e}", corr.display()))?;
        if residuals.is_empty() {
            return Err(format!("{}: no matched star", corr.display()));
        }
        Ok(Reference::from_points(width, height, points, &residuals))
    }
}

fn run(program: &str, args: &[&str]) -> Result<String, String> {
    let output = Command::new(program)
        .args(args)
        .output()
        .map_err(|e| format!("cannot run {program}: {e}"))?;
    if !output.status.success() {
        return Err(format!(
            "{program} {}: {}, {}",
            args.join(" "),
            output.status,
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    String::from_utf8(output.stdout).map_err(|_| format!("{program} printed something not UTF-8"))
}

/// The image size from the output of `wcsinfo`: its `imagew` and `imageh` lines.
pub fn parse_wcsinfo(text: &str) -> Result<(u32, u32), String> {
    let get = |key: &str| -> Result<u32, String> {
        let value = text
            .lines()
            .find_map(|line| {
                let mut words = line.split_whitespace();
                (words.next() == Some(key)).then(|| words.next()).flatten()
            })
            .ok_or_else(|| format!("wcsinfo printed no `{key}`"))?;
        // wcsinfo prints the size as a number, which may carry decimals.
        match value.parse::<f64>() {
            Ok(v) if v >= 1.0 && v.fract() == 0.0 && v <= f64::from(u32::MAX) => Ok(v as u32),
            _ => Err(format!("wcsinfo: `{key} {value}` is not an image size")),
        }
    };
    Ok((get("imagew")?, get("imageh")?))
}

/// The sky position from the output of `wcs-xy2rd -x X -y Y`:
/// `Pixel (X, Y) -> RA,Dec (RA, DEC)`.
pub fn parse_xy2rd(text: &str) -> Result<(f64, f64), String> {
    let refuse = || format!("wcs-xy2rd printed `{}`", text.trim());
    let (_, sky) = text.split_once("RA,Dec (").ok_or_else(refuse)?;
    let (sky, _) = sky.split_once(')').ok_or_else(refuse)?;
    let (ra, dec) = sky.split_once(',').ok_or_else(refuse)?;
    let ra: f64 = ra.trim().parse().map_err(|_| refuse())?;
    let dec: f64 = dec.trim().parse().map_err(|_| refuse())?;
    if !(ra.is_finite() && dec.is_finite() && (-90.0..=90.0).contains(&dec)) {
        return Err(refuse());
    }
    Ok((ra.rem_euclid(360.0), dec))
}

/// The residual of each star the reference matched, arcseconds: the distance between where the
/// reference's solution places the star (`field_ra`, `field_dec`) and its catalogue position
/// (`index_ra`, `index_dec`), from the `.corr` table `solve-field` writes.
pub fn residuals_arcsec(corr: &[u8]) -> Result<Vec<f64>, String> {
    let columns = fits::read_columns(corr, &["field_ra", "field_dec", "index_ra", "index_dec"])?;
    let [field_ra, field_dec, index_ra, index_dec] = &columns[..] else {
        return Err("four columns asked, not four read".into());
    };
    Ok((0..field_ra.len())
        .map(|i| separation_deg(field_ra[i], field_dec[i], index_ra[i], index_dec[i]) * 3600.0)
        .collect())
}
