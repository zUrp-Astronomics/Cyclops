// SOURCE: cyclops — 4_Firmware/lx200/src/astro.rs, time, sidereal time, precession, horizon
// AUTHOR: engineer
// DATE: 2026-10-17
// STATUS: active

//! What the server computes of the sky: the civil date of a Unix time, Greenwich and local sidereal
//! time, the precession between J2000 and the mean equinox of a date, and the altitude and azimuth
//! of a position.
//!
//! **JNow, here, is the mean equinox of the date: precession only** (IAU 1976, Lieske's angles),
//! neither nutation (up to 17″) nor aberration (up to 20″). It is what TeenAstro's own hand
//! controller sends the board (`LX200Navigation.cpp`, `Ephemeris::
//! equatorialEquinoxToEquatorialJNowAtDateAndTime`: a precession to the date). What SkySafari,
//! Stellarium Mobile and Luminos mean by JNow is not known here: the trial E-3 shows what they send.
//! The time scale is UTC throughout (TT − UTC, 69 s, moves the precession by 0.003″).

/// A position on the sky, in degrees: right ascension in [0, 360), declination in [-90, 90].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Equatorial {
    pub ra_deg: f64,
    pub dec_deg: f64,
}

impl Equatorial {
    pub fn new(ra_deg: f64, dec_deg: f64) -> Equatorial {
        Equatorial {
            ra_deg: ra_deg.rem_euclid(360.0),
            dec_deg,
        }
    }

    fn vector(self) -> [f64; 3] {
        let (ra, dec) = (self.ra_deg.to_radians(), self.dec_deg.to_radians());
        [dec.cos() * ra.cos(), dec.cos() * ra.sin(), dec.sin()]
    }

    fn from_vector(v: [f64; 3]) -> Equatorial {
        let ra = v[1].atan2(v[0]).to_degrees();
        let dec = v[2].atan2((v[0] * v[0] + v[1] * v[1]).sqrt()).to_degrees();
        Equatorial::new(ra, dec)
    }

    /// `self − other`: the difference of right ascension on the sky (× cos δ of `self`) and of
    /// declination, in arcseconds; the right ascension's the short way round.
    pub fn offset_arcsec(self, other: Equatorial) -> (f64, f64) {
        let dra = wrap180(self.ra_deg - other.ra_deg);
        (
            dra * self.dec_deg.to_radians().cos() * 3600.0,
            (self.dec_deg - other.dec_deg) * 3600.0,
        )
    }
}

/// An angle in degrees, into (-180, 180].
pub fn wrap180(deg: f64) -> f64 {
    let a = deg.rem_euclid(360.0);
    if a > 180.0 { a - 360.0 } else { a }
}

/// The Julian date of a Unix time (seconds since 1970-01-01T00:00:00Z).
pub fn julian_date(unix_seconds: f64) -> f64 {
    unix_seconds / 86_400.0 + 2_440_587.5
}

/// Days since 1970-01-01 of a civil date (proleptic Gregorian calendar).
pub fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let m = i64::from(month);
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + i64::from(day) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// A civil date and time of day, UTC.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Civil {
    pub year: i64,
    pub month: u32,
    pub day: u32,
    /// Hours since midnight, fractional.
    pub hours: f64,
}

/// The civil date and time (UTC) of a Unix time.
pub fn civil_from_unix(unix_seconds: f64) -> Civil {
    let days = (unix_seconds / 86_400.0).floor();
    let seconds_of_day = unix_seconds - days * 86_400.0;
    let z = days as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let year = yoe + era * 400 + i64::from(month <= 2);
    Civil {
        year,
        month,
        day,
        hours: seconds_of_day / 3600.0,
    }
}

/// Greenwich mean sidereal time, in degrees [0, 360), at a Julian date (UT; Meeus 12.4).
pub fn gmst_deg(jd: f64) -> f64 {
    let d = jd - 2_451_545.0;
    let t = d / 36_525.0;
    (280.460_618_37 + 360.985_647_366_29 * d + 0.000_387_933 * t * t - t * t * t / 38_710_000.0)
        .rem_euclid(360.0)
}

/// Local mean sidereal time, in degrees [0, 360), at a longitude counted positive east.
pub fn lst_deg(jd: f64, longitude_east_deg: f64) -> f64 {
    (gmst_deg(jd) + longitude_east_deg).rem_euclid(360.0)
}

/// The IAU 1976 precession matrix from J2000 to the mean equinox of the Julian date `jd`
/// (Lieske 1977: ζ, z, θ), applied as `v_date = P · v_J2000`.
fn precession_matrix(jd: f64) -> [[f64; 3]; 3] {
    let t = (jd - 2_451_545.0) / 36_525.0;
    let arcsec = |a: f64| (a / 3600.0).to_radians();
    let zeta = arcsec(2306.2181 * t + 0.30188 * t * t + 0.017998 * t * t * t);
    let z = arcsec(2306.2181 * t + 1.09468 * t * t + 0.018203 * t * t * t);
    let theta = arcsec(2004.3109 * t - 0.42665 * t * t - 0.041833 * t * t * t);
    let (sz, cz) = zeta.sin_cos();
    let (s_z, c_z) = z.sin_cos();
    let (st, ct) = theta.sin_cos();
    [
        [
            cz * ct * c_z - sz * s_z,
            -sz * ct * c_z - cz * s_z,
            -st * c_z,
        ],
        [
            cz * ct * s_z + sz * c_z,
            -sz * ct * s_z + cz * c_z,
            -st * s_z,
        ],
        [cz * st, -sz * st, ct],
    ]
}

/// A J2000 position at the mean equinox of the Julian date `jd` (JNow).
pub fn j2000_to_date(eq: Equatorial, jd: f64) -> Equatorial {
    let p = precession_matrix(jd);
    let v = eq.vector();
    Equatorial::from_vector([
        p[0][0] * v[0] + p[0][1] * v[1] + p[0][2] * v[2],
        p[1][0] * v[0] + p[1][1] * v[1] + p[1][2] * v[2],
        p[2][0] * v[0] + p[2][1] * v[1] + p[2][2] * v[2],
    ])
}

/// A position at the mean equinox of the Julian date `jd` (JNow) in J2000: the inverse of
/// [`j2000_to_date`] (the transposed matrix).
pub fn date_to_j2000(eq: Equatorial, jd: f64) -> Equatorial {
    let p = precession_matrix(jd);
    let v = eq.vector();
    Equatorial::from_vector([
        p[0][0] * v[0] + p[1][0] * v[1] + p[2][0] * v[2],
        p[0][1] * v[0] + p[1][1] * v[1] + p[2][1] * v[2],
        p[0][2] * v[0] + p[1][2] * v[1] + p[2][2] * v[2],
    ])
}

/// Altitude and azimuth, in degrees (azimuth from the north, through the east, in [0, 360)), of a
/// position of the date seen from latitude `lat_deg` at local sidereal time `lst_deg`.
pub fn alt_az(eq: Equatorial, lst_deg: f64, lat_deg: f64) -> (f64, f64) {
    let h = (lst_deg - eq.ra_deg).to_radians();
    let (dec, lat) = (eq.dec_deg.to_radians(), lat_deg.to_radians());
    let alt = (lat.sin() * dec.sin() + lat.cos() * dec.cos() * h.cos())
        .clamp(-1.0, 1.0)
        .asin();
    let az = (-dec.cos() * h.sin()).atan2(dec.sin() * lat.cos() - dec.cos() * h.cos() * lat.sin());
    (alt.to_degrees(), az.to_degrees().rem_euclid(360.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn precession_matches_meeus_example_21b() {
        // Meeus, Astronomical Algorithms, example 21.b: θ Persei, its J2000 position moved by its
        // proper motion to 2028 November 13.19 TD (JDE 2462088.69), precessed rigorously.
        let j2000 = Equatorial::new(41.054_063, 49.227_750);
        let now = j2000_to_date(j2000, 2_462_088.69);
        assert!((now.ra_deg - 41.547_214).abs() < 2e-6, "{now:?}");
        assert!((now.dec_deg - 49.348_483).abs() < 2e-6, "{now:?}");
        // And back, to 1e-10° (0.36 µas): the transposed matrix is the inverse.
        let back = date_to_j2000(now, 2_462_088.69);
        assert!((back.ra_deg - j2000.ra_deg).abs() < 1e-10, "{back:?}");
        assert!((back.dec_deg - j2000.dec_deg).abs() < 1e-10, "{back:?}");
    }

    #[test]
    fn at_j2000_0_the_precession_is_the_identity() {
        // JD 2451545.0, t = 0: the mean equinox of the date is J2000's.
        for eq in [
            Equatorial::new(83.633_333, 22.014_444),
            Equatorial::new(0.0, 0.0),
            Equatorial::new(300.0, -60.0),
        ] {
            for got in [
                j2000_to_date(eq, 2_451_545.0),
                date_to_j2000(eq, 2_451_545.0),
            ] {
                assert!(
                    (got.ra_deg - eq.ra_deg).abs() < 1e-9
                        && (got.dec_deg - eq.dec_deg).abs() < 1e-9,
                    "{eq:?} -> {got:?}"
                );
            }
        }
    }

    #[test]
    fn the_poles_move_by_lieske_s_angles() {
        // v_date = R3(−z)·R2(θ)·R3(−ζ)·v_J2000 (Lieske 1977; Meeus (21.3)): the J2000 pole,
        // precessed, is at Dec 90° − θ and RA 180° + z; the pole of the date, in J2000, at
        // Dec 90° − θ and RA −ζ. At t = 2 Julian centuries (JD 2524595.0), Lieske's series
        // (Meeus (21.2)) evaluated by hand:
        //   ζ = 2306.2181·2 + 0.30188·4 + 0.017998·8 = 4613.787704″
        //   z = 2306.2181·2 + 1.09468·4 + 0.018203·8 = 4616.960544″
        //   θ = 2004.3109·2 − 0.42665·4 − 0.041833·8 = 4006.580536″
        let jd = 2_524_595.0;
        let pole = j2000_to_date(Equatorial::new(0.0, 90.0), jd);
        assert!((pole.ra_deg - 181.282_489_04).abs() < 1e-8, "{pole:?}");
        assert!((pole.dec_deg - 88.887_060_962_222).abs() < 1e-8, "{pole:?}");
        let pole_of_date = date_to_j2000(Equatorial::new(0.0, 90.0), jd);
        assert!(
            (pole_of_date.ra_deg - 358.718_392_304_444).abs() < 1e-8,
            "{pole_of_date:?}"
        );
        assert!(
            (pole_of_date.dec_deg - 88.887_060_962_222).abs() < 1e-8,
            "{pole_of_date:?}"
        );
    }

    #[test]
    fn an_offset_is_the_difference_on_the_sky_the_short_way_round() {
        // By hand: 1° of RA at Dec 60° is 1° × cos 60° = 1 800″ on the sky; 1° of Dec, 3 600″.
        let (dra, ddec) = Equatorial::new(10.0, 60.0).offset_arcsec(Equatorial::new(9.0, 59.0));
        assert!(
            (dra - 1800.0).abs() < 1e-6 && (ddec - 3600.0).abs() < 1e-6,
            "{dra} {ddec}"
        );
        // Across 0h: 1° − 359° is +2°, and 359° − 1° is −2° (at Dec 0, 7 200″).
        let (dra, _) = Equatorial::new(1.0, 0.0).offset_arcsec(Equatorial::new(359.0, 0.0));
        assert!((dra - 7200.0).abs() < 1e-6, "{dra}");
        let (dra, _) = Equatorial::new(359.0, 0.0).offset_arcsec(Equatorial::new(1.0, 0.0));
        assert!((dra + 7200.0).abs() < 1e-6, "{dra}");
        // (−180, 180]: 340° is −20°, 180° stays 180°, −180° is 180°.
        assert_eq!(wrap180(340.0), -20.0);
        assert_eq!(wrap180(190.0), -170.0);
        assert_eq!(wrap180(20.0), 20.0);
        assert_eq!(wrap180(180.0), 180.0);
        assert_eq!(wrap180(-180.0), 180.0);
    }

    #[test]
    fn civil_dates_round_trip() {
        let unix = (days_from_civil(2026, 10, 16) * 86_400) as f64 + 21.5 * 3600.0;
        let c = civil_from_unix(unix);
        assert_eq!((c.year, c.month, c.day), (2026, 10, 16));
        assert!((c.hours - 21.5).abs() < 1e-9);
        assert_eq!(days_from_civil(1970, 1, 1), 0);
        assert_eq!(days_from_civil(2000, 3, 1), 11_017);
        assert!((julian_date(946_728_000.0) - 2_451_545.0).abs() < 1e-9);
        // Two February days, by their Unix times: 2024-02-29 is 1 709 164 800 s, 2000-02-29
        // 951 782 400 s.
        assert_eq!(days_from_civil(2024, 2, 29), 19_782);
        assert_eq!(days_from_civil(2000, 2, 29), 11_016);
        let c = civil_from_unix(951_782_400.0);
        assert_eq!((c.year, c.month, c.day), (2000, 2, 29));
    }

    #[test]
    fn every_day_of_1600_to_2400_is_dated_as_the_calendar_dates_it() {
        // The calendar walked a day at a time, its rule written here, not taken from the code: a
        // year is leap when divisible by 4, but not by 100 unless by 400. 1600-01-01 is day
        // −135 140 of the Unix count (and the walk passes 1970-01-01 at day 0).
        let leap = |y: i64| (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
        let length = |y: i64, m: u32| match m {
            2 if leap(y) => 29,
            2 => 28,
            4 | 6 | 9 | 11 => 30,
            _ => 31,
        };
        let (mut y, mut m, mut d) = (1600_i64, 1_u32, 1_u32);
        let mut n: i64 = -135_140;
        while y <= 2400 {
            assert_eq!(days_from_civil(y, m, d), n, "{y}-{m:02}-{d:02}");
            let c = civil_from_unix(n as f64 * 86_400.0 + 43_200.0);
            assert_eq!((c.year, c.month, c.day), (y, m, d), "day {n}");
            assert!((c.hours - 12.0).abs() < 1e-9, "day {n}: {c:?}");
            if (y, m, d) == (1970, 1, 1) {
                assert_eq!(n, 0);
            }
            n += 1;
            d += 1;
            if d > length(y, m) {
                d = 1;
                m += 1;
                if m > 12 {
                    m = 1;
                    y += 1;
                }
            }
        }
        assert_eq!(n, 157_420, "2401-01-01");
    }

    #[test]
    fn sidereal_time_matches_meeus_example_12a() {
        // 1987 April 10, 0h UT: GMST 13h10m46.3668s.
        let jd = 2_446_895.5;
        let want = (13.0 + 10.0 / 60.0 + 46.3668 / 3600.0) * 15.0;
        // To 1e-6° (0.000 24 s): the value is given to 0.0001 s (4e-7°), and the t² term is
        // 6.2e-6° there — a tolerance of 1e-5° would not see it go.
        assert!((gmst_deg(jd) - want).abs() < 1e-6, "{}", gmst_deg(jd));
    }

    #[test]
    fn sidereal_time_matches_meeus_example_12b() {
        // 1987 April 10, 19h21m00s UT (JD 2446896.30625): GMST 8h34m57.0896s.
        let jd = 2_446_895.5 + (19.0 + 21.0 / 60.0) / 24.0;
        let want = (8.0 + 34.0 / 60.0 + 57.0896 / 3600.0) * 15.0;
        assert!((gmst_deg(jd) - want).abs() < 1e-6, "{}", gmst_deg(jd));
    }

    #[test]
    fn sidereal_time_far_from_j2000_is_meeus_12_4_term_by_term() {
        // At t = 2 Julian centuries (JD 2524595.0), where the t² term is 1.6e-3° and the t³ term
        // 2.1e-7°: Meeus (12.4), 280.46061837 + 360.98564736629·d + 0.000387933·t² − t³/38710000,
        // evaluated by hand in exact decimal arithmetic, modulo 360: 282.002 277 379 835 06°.
        // binary64 computes it to 2e-9°.
        let got = gmst_deg(2_524_595.0);
        assert!((got - 282.002_277_379_835_06).abs() < 2e-8, "{got}");
    }

    #[test]
    fn local_sidereal_time_is_greenwich_s_plus_the_east_longitude() {
        // Meeus 12.a and 12.b, the published GMST plus a longitude written by hand.
        let paris = 2.35;
        let gmst_12a = (13.0 + 10.0 / 60.0 + 46.3668 / 3600.0) * 15.0;
        let got = lst_deg(2_446_895.5, paris);
        assert!((got - (gmst_12a + paris)).abs() < 1e-6, "{got}");
        // Washington (USNO, Meeus 13.b): 77°03'56" W, east negative.
        let washington = -(77.0 + 3.0 / 60.0 + 56.0 / 3600.0);
        let gmst_12b = (8.0 + 34.0 / 60.0 + 57.0896 / 3600.0) * 15.0;
        let got = lst_deg(2_446_896.306_25, washington);
        assert!((got - (gmst_12b + washington)).abs() < 1e-6, "{got}");
    }

    #[test]
    fn the_pole_is_at_the_latitude_and_the_meridian_south() {
        let (alt, az) = alt_az(Equatorial::new(0.0, 90.0), 123.0, 48.85);
        assert!((alt - 48.85).abs() < 1e-9);
        assert!(az.abs() < 1e-6 || (az - 360.0).abs() < 1e-6);
        let (alt, az) = alt_az(Equatorial::new(123.0, 0.0), 123.0, 48.85);
        assert!((alt - 41.15).abs() < 1e-9);
        assert!((az - 180.0).abs() < 1e-9);
    }

    #[test]
    fn altitude_and_azimuth_match_meeus_example_13b() {
        // Venus, 1987 April 10, 19h21m00s UT, from the USNO (φ = +38°55'17"): α = 347.3193375°,
        // δ = −6°43'11.61", H = 64.352133°; h = 15.1249°, A = 68.0337° counted from the south
        // westward, 248.0337° from the north through the east.
        let venus = Equatorial::new(347.319_337_5, -(6.0 + 43.0 / 60.0 + 11.61 / 3600.0));
        let lat = 38.0 + 55.0 / 60.0 + 17.0 / 3600.0;
        let (alt, az) = alt_az(venus, venus.ra_deg + 64.352_133, lat);
        assert!((alt - 15.1249).abs() < 1e-4, "{alt}");
        assert!((az - 248.0337).abs() < 1e-4, "{az}");
    }

    #[test]
    fn on_the_equator_a_star_rises_at_90_minus_its_declination() {
        // From latitude 0, a star of declination δ rises (H = −90°) at azimuth 90° − δ and sets
        // (H = +90°) at 270° + δ, on the horizon.
        for dec in [-30.0, 0.0, 10.0, 45.0] {
            let star = Equatorial::new(100.0, dec);
            let (alt, az) = alt_az(star, 100.0 - 90.0, 0.0);
            assert!(
                alt.abs() < 1e-9 && (az - (90.0 - dec)).abs() < 1e-9,
                "{dec}: {alt} {az}"
            );
            let (alt, az) = alt_az(star, 100.0 + 90.0, 0.0);
            assert!(
                alt.abs() < 1e-9 && (az - (270.0 + dec)).abs() < 1e-9,
                "{dec}: {alt} {az}"
            );
        }
        // The east point is the equator at H = −90°, whatever the latitude.
        let (alt, az) = alt_az(Equatorial::new(100.0, 0.0), 10.0, 48.85);
        assert!(alt.abs() < 1e-9 && (az - 90.0).abs() < 1e-9, "{alt} {az}");
    }
}
