//! The alt-az of the page against reference values, each step and the whole chain, to 0.1° and
//! better:
//!
//! - Jean Meeus, *Astronomical Algorithms*, 2nd ed. (Willmann-Bell, 1998): example 12.a and 12.b
//!   (the sidereal time), 21.b (the precession of θ Persei), 13.b (Venus from Washington);
//! - Peter Duffett-Smith, *Practical Astronomy with your Calculator*, 3rd ed. (Cambridge, 1988):
//!   § 12 (from UT to the sidereal time), § 25 (from the equatorial to the horizon coordinates);
//! - astropy 8.0.2 (its IERS table as shipped, no download), `SkyCoord(…, frame="icrs")
//!   .transform_to(AltAz(obstime=Time(…, scale="utc"), location=EarthLocation(lat, lon,
//!   height=0)))`: without refraction (`pressure=0`) for the geometric height, with it at
//!   1010 hPa, 10 °C, relative humidity 0, 0.55 µm for the height the page shows — computed by the
//!   engineer on 2026-10-25 for #403, for the four stars below, their positions given to astropy
//!   as they are written here.

use cyclops_camview_bench::sky::{self, Site};

/// UTC milliseconds since 1970 of a civil date and time.
fn unix_ms(year: i64, month: i64, day: i64, hour: i64, minute: i64, second: f64) -> i64 {
    // Days from 1970-01-01, the inverse of the civil calendar (Hinnant's days_from_civil).
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (month + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    days * 86_400_000 + (hour * 3600 + minute * 60) * 1000 + (second * 1000.0).round() as i64
}

fn hms(h: f64, m: f64, s: f64) -> f64 {
    15.0 * (h + m / 60.0 + s / 3600.0)
}

fn dms(d: f64, m: f64, s: f64) -> f64 {
    d.signum() * (d.abs() + m / 60.0 + s / 3600.0)
}

fn close(what: &str, got: f64, want: f64, tolerance: f64) {
    let mut diff = (got - want).abs();
    if diff > 180.0 {
        diff = 360.0 - diff;
    }
    assert!(
        diff <= tolerance,
        "{what}: {got} for {want} ({diff} > {tolerance})"
    );
}

#[test]
fn the_sidereal_time_is_meeus_and_duffett_smith() {
    // Meeus 12.a: 1987 April 10, 0h UT, JD 2446895.5: θ0 = 13h10m46.3668s.
    assert_eq!(
        sky::julian_day(unix_ms(1987, 4, 10, 0, 0, 0.0)),
        2_446_895.5
    );
    close(
        "Meeus 12.a",
        sky::gmst_deg(2_446_895.5),
        hms(13.0, 10.0, 46.3668),
        1e-5,
    );
    // Meeus 12.b: 1987 April 10, 19h21m00s UT: θ0 = 8h34m57.0896s.
    close(
        "Meeus 12.b",
        sky::gmst_deg(sky::julian_day(unix_ms(1987, 4, 10, 19, 21, 0.0))),
        hms(8.0, 34.0, 57.0896),
        1e-5,
    );
    // Duffett-Smith § 12: 1980 April 22, 14h36m51.67s UT: GST 4h40m5.23s.
    close(
        "Duffett-Smith § 12",
        sky::gmst_deg(sky::julian_day(unix_ms(1980, 4, 22, 14, 36, 51.67))),
        hms(4.0, 40.0, 5.23),
        1e-4,
    );
}

#[test]
fn the_precession_is_meeus_21b() {
    // θ Persei, its J2000 position with its proper motion applied (Meeus's), to 2028 November
    // 13.19 TD, JD 2462088.69: α = 2h46m11.331s, δ = +49°20′54.54″.
    let (ra, dec) = sky::precess_from_j2000(41.054_063, 49.227_750, 2_462_088.69);
    close("Meeus 21.b α", ra, hms(2.0, 46.0, 11.331), 1e-4);
    close("Meeus 21.b δ", dec, dms(49.0, 20.0, 54.54), 1e-4);
    // Nothing at J2000 itself.
    let (ra, dec) = sky::precess_from_j2000(83.8, -1.2, sky::J2000_JD);
    close("J2000 α", ra, 83.8, 1e-9);
    close("J2000 δ", dec, -1.2, 1e-9);
}

#[test]
fn the_horizontal_coordinates_are_meeus_13b_and_duffett_smith() {
    // Meeus 13.b: Venus from the US Naval Observatory, φ = +38°55′17″, H = 64.352133°,
    // δ = −6°43′11.61″: A = 68.0337° from the South, h = 15.1249°.
    let (az, alt) = sky::horizontal(64.352_133, dms(-6.0, 43.0, 11.61), dms(38.0, 55.0, 17.0));
    close("Meeus 13.b azimuth", az, 68.0337 + 180.0, 1e-4);
    close("Meeus 13.b height", alt, 15.1249, 1e-4);
    // Duffett-Smith § 25: H = 5h51m44s, δ = +23°13′10″, φ = 52° N: A = 283°16′15.70″ (from the
    // North), a = 19°20′03.64″.
    let (az, alt) = sky::horizontal(hms(5.0, 51.0, 44.0), dms(23.0, 13.0, 10.0), 52.0);
    close(
        "Duffett-Smith § 25 azimuth",
        az,
        dms(283.0, 16.0, 15.70),
        1e-4,
    );
    close(
        "Duffett-Smith § 25 height",
        alt,
        dms(19.0, 20.0, 3.64),
        1e-4,
    );
}

#[test]
fn the_whole_chain_is_astropy_within_a_hundredth_of_a_degree() {
    // (name, J2000 α, δ, UTC, latitude, east longitude, astropy's azimuth, geometric height,
    // refracted height).
    let cases = [
        (
            "Vega, Paris",
            279.234_734_79,
            38.783_688_96,
            unix_ms(2026, 10, 27, 1, 0, 0.0),
            48.85,
            2.35,
            325.1660,
            6.9063,
            7.0275,
        ),
        (
            "Polaris, Paris",
            37.954_560_67,
            89.264_108_97,
            unix_ms(2026, 10, 27, 1, 0, 0.0),
            48.85,
            2.35,
            359.9066,
            49.4711,
            49.4849,
        ),
        (
            "Betelgeuse, Toulouse",
            88.792_938_99,
            7.407_063_99,
            unix_ms(2026, 10, 27, 3, 30, 0.0),
            43.6,
            1.44,
            180.4929,
            53.8123,
            53.8241,
        ),
        (
            "Acrux, Sydney",
            186.649_563_4,
            -63.099_092_86,
            unix_ms(2026, 3, 15, 22, 0, 0.0),
            -33.87,
            151.21,
            207.6762,
            22.5816,
            22.6200,
        ),
    ];
    for (name, ra, dec, at, lat, lon, az, alt_geometric, alt) in cases {
        let got = sky::alt_az(ra, dec, at, Site::new(lat, lon).unwrap());
        // The nutation and the aberration, left out, are under 0.01° together.
        close(&format!("{name} azimuth"), got.az_deg, az, 0.01);
        close(
            &format!("{name} geometric height"),
            got.alt_geometric_deg,
            alt_geometric,
            0.01,
        );
        // Sæmundsson's refraction beside ERFA's: within 0.01° from 7° up.
        close(&format!("{name} height"), got.alt_deg, alt, 0.01);
    }
}

#[test]
fn the_refraction_is_saemundsson() {
    // Meeus eq. 16.4, R = 1.02 / tan(h + 10.3 / (h + 5.11)) arcminutes: 29′ at the horizon, 1′
    // at 45°, nothing at the zenith (within its formula's 0.08′), none below −1°.
    close("R(0°)", sky::refraction_deg(0.0) * 60.0, 28.98, 0.01);
    close("R(45°)", sky::refraction_deg(45.0) * 60.0, 1.0127, 1e-3);
    assert!(sky::refraction_deg(90.0) * 60.0 < 0.1);
    assert_eq!(sky::refraction_deg(-5.0), 0.0);
}

#[test]
fn the_utc_text_and_the_site() {
    assert_eq!(sky::utc_text(0), "1970-01-01T00:00:00.000Z");
    assert_eq!(
        sky::utc_text(unix_ms(2026, 10, 27, 1, 59, 59.5)),
        "2026-10-27T01:59:59.500Z"
    );
    assert_eq!(
        sky::utc_text(unix_ms(2028, 2, 29, 23, 0, 0.0)),
        "2028-02-29T23:00:00.000Z"
    );
    assert_eq!(sky::utc_text(-1), "1969-12-31T23:59:59.999Z");
    assert!(Site::new(48.85, 2.35).is_ok());
    assert!(Site::new(-90.0, -180.0).is_ok());
    assert!(Site::new(90.5, 0.0).is_err());
    assert!(Site::new(0.0, 400.0).is_err());
    assert!(Site::new(f64::NAN, 0.0).is_err());
    assert_eq!(sky::normalise_deg(-30.0), 330.0);
    assert_eq!(sky::normalise_deg(720.0), 0.0);
}
