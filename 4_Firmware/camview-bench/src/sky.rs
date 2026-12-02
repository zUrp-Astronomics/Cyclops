//! Where the camera points on the local sky: the azimuth and the height of a J2000 position, at a
//! time and a site.
//!
//! The chain, Jean Meeus, *Astronomical Algorithms*, 2nd ed. (1998):
//!
//! 1. **The precession** from J2000 to the date ([`precess_from_j2000`]): Meeus eq. 21.3, the
//!    angles ζ, z, θ of 21.2 (Lieske's, the IAU 1976 precession).
//! 2. **The sidereal time** at Greenwich ([`gmst_deg`]): Meeus eq. 12.4, the mean sidereal time;
//!    UTC taken for UT1 (under a second apart, 0.004° at most).
//! 3. **The horizontal coordinates** ([`horizontal`]): Meeus eq. 13.5 and 13.6, the azimuth
//!    counted here from the North through the East (Meeus counts it from the South).
//! 4. **The refraction** ([`refraction_deg`]): Sæmundsson's formula, Meeus eq. 16.4, at 1010 hPa
//!    and 10 °C. It is added: the camera points where the stars *appear*, raised by the air, so the
//!    height of its direction is the height of the field's stars plus their refraction (0.6° at
//!    the horizon, under 0.1° above 10°).
//!
//! Left out: the nutation (17″ at most), the aberration (20″), the stars' proper motions — under
//! 0.02° together, beside the 0.1° asked. The tests hold the chain to Meeus's and Duffett-Smith's
//! worked examples and to astropy (`tests/sky.rs`).

use std::f64::consts::PI;

/// The Julian day of J2000.0.
pub const J2000_JD: f64 = 2_451_545.0;
/// The Julian day of the Unix epoch, 1970-01-01T00:00:00Z.
pub const UNIX_EPOCH_JD: f64 = 2_440_587.5;

/// A site of the Earth: latitude north positive, longitude **east** positive, degrees.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Site {
    pub lat_deg: f64,
    pub lon_deg: f64,
}

impl Site {
    /// Checks the bounds: latitude −90 to 90, longitude −180 to 360.
    pub fn new(lat_deg: f64, lon_deg: f64) -> Result<Site, String> {
        if !(lat_deg.is_finite() && (-90.0..=90.0).contains(&lat_deg)) {
            return Err(format!("latitude {lat_deg}: −90 to 90 (north positive)"));
        }
        if !(lon_deg.is_finite() && (-180.0..=360.0).contains(&lon_deg)) {
            return Err(format!("longitude {lon_deg}: −180 to 360 (east positive)"));
        }
        Ok(Site { lat_deg, lon_deg })
    }
}

/// An azimuth and a height, degrees.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AltAz {
    /// From the North through the East, 0 to 360.
    pub az_deg: f64,
    /// The height of the direction, the refraction included.
    pub alt_deg: f64,
    /// The geometric height, without the refraction.
    pub alt_geometric_deg: f64,
}

fn rad(deg: f64) -> f64 {
    deg * PI / 180.0
}

fn deg(rad: f64) -> f64 {
    rad * 180.0 / PI
}

/// `angle` in 0 to 360.
pub fn normalise_deg(angle: f64) -> f64 {
    let a = angle.rem_euclid(360.0);
    if a >= 360.0 { 0.0 } else { a }
}

/// The Julian day of a UTC instant in milliseconds since the Unix epoch.
pub fn julian_day(unix_ms: i64) -> f64 {
    UNIX_EPOCH_JD + unix_ms as f64 / 86_400_000.0
}

/// The mean sidereal time at Greenwich, degrees, at the Julian day `jd` (UT): Meeus eq. 12.4.
pub fn gmst_deg(jd: f64) -> f64 {
    let d = jd - J2000_JD;
    let t = d / 36_525.0;
    normalise_deg(
        280.460_618_37 + 360.985_647_366_29 * d + 0.000_387_933 * t * t - t * t * t / 38_710_000.0,
    )
}

/// A J2000 position (right ascension, declination, degrees) precessed to the mean equator and
/// equinox of the Julian day `jd`: Meeus eq. 21.2 and 21.3.
pub fn precess_from_j2000(ra_deg: f64, dec_deg: f64, jd: f64) -> (f64, f64) {
    let t = (jd - J2000_JD) / 36_525.0;
    let arcsec = |a: f64, b: f64, c: f64| rad((a * t + b * t * t + c * t * t * t) / 3600.0);
    let zeta = arcsec(2306.2181, 0.30188, 0.017998);
    let z = arcsec(2306.2181, 1.09468, 0.018203);
    let theta = arcsec(2004.3109, -0.42665, -0.041833);
    let (ra, dec) = (rad(ra_deg), rad(dec_deg));
    let a = dec.cos() * (ra + zeta).sin();
    let b = theta.cos() * dec.cos() * (ra + zeta).cos() - theta.sin() * dec.sin();
    let c = theta.sin() * dec.cos() * (ra + zeta).cos() + theta.cos() * dec.sin();
    (
        normalise_deg(deg(a.atan2(b) + z)),
        deg(c.clamp(-1.0, 1.0).asin()),
    )
}

/// The azimuth (from the North through the East) and the geometric height of a direction of hour
/// angle `hour_angle_deg` and declination `dec_deg`, seen from latitude `lat_deg`: Meeus eq. 13.5
/// and 13.6.
pub fn horizontal(hour_angle_deg: f64, dec_deg: f64, lat_deg: f64) -> (f64, f64) {
    let (h, dec, lat) = (rad(hour_angle_deg), rad(dec_deg), rad(lat_deg));
    // Meeus's azimuth, from the South through the West; from the North, 180° more.
    let from_south = h.sin().atan2(h.cos() * lat.sin() - dec.tan() * lat.cos());
    let alt = (lat.sin() * dec.sin() + lat.cos() * dec.cos() * h.cos())
        .clamp(-1.0, 1.0)
        .asin();
    (normalise_deg(deg(from_south) + 180.0), deg(alt))
}

/// The refraction of a direction of geometric height `alt_deg`, degrees: Sæmundsson's formula,
/// Meeus eq. 16.4, at 1010 hPa and 10 °C. Zero below −1°, where it is not defined.
pub fn refraction_deg(alt_deg: f64) -> f64 {
    if alt_deg < -1.0 {
        return 0.0;
    }
    let arcmin = 1.02 / rad(alt_deg + 10.3 / (alt_deg + 5.11)).tan();
    (arcmin / 60.0).max(0.0)
}

/// The azimuth and the height of the J2000 position (`ra_deg`, `dec_deg`) at the UTC instant
/// `unix_ms`, from `site`.
pub fn alt_az(ra_deg: f64, dec_deg: f64, unix_ms: i64, site: Site) -> AltAz {
    let jd = julian_day(unix_ms);
    let (ra, dec) = precess_from_j2000(ra_deg, dec_deg, jd);
    let hour_angle = gmst_deg(jd) + site.lon_deg - ra;
    let (az_deg, alt_geometric_deg) = horizontal(hour_angle, dec, site.lat_deg);
    AltAz {
        az_deg,
        alt_deg: alt_geometric_deg + refraction_deg(alt_geometric_deg),
        alt_geometric_deg,
    }
}

/// A UTC instant, milliseconds since the Unix epoch, as `YYYY-MM-DDTHH:MM:SS.mmmZ`.
pub fn utc_text(unix_ms: i64) -> String {
    let days = unix_ms.div_euclid(86_400_000);
    let ms = unix_ms.rem_euclid(86_400_000);
    let (year, month, day) = civil_from_days(days);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.{:03}Z",
        ms / 3_600_000,
        ms / 60_000 % 60,
        ms / 1000 % 60,
        ms % 1000
    )
}

/// The proleptic Gregorian date of a day counted from 1970-01-01: Howard Hinnant's
/// `civil_from_days` (<https://howardhinnant.github.io/date_algorithms.html>).
fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    (year, month, day)
}
