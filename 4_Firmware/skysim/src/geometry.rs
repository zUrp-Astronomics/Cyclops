// SOURCE: cyclops — 4_Firmware/skysim/src/geometry.rs, from a mount's axis angles to its sight on the sky
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! The geometry: from the two axes' angles to the sight on the sky, for an alt-az, a German EQ or
//! a fork EQ, at a site and an instant. One chain for every kind; what differs is the base (the
//! primary axis towards the zenith or the pole) and how the base's tilt is named.
//!
//! The local frame is NWU (`linalg`). The sight in the mount's own frame is
//! `R_z(θ₁)·R_x(np)·R_y(−θ₂)·(cos c, sin c, 0)`: θ₁ about the primary axis, θ₂ about the secondary
//! axis, `np` the secondary axis's tilt off the plane perpendicular to the primary, `c` the
//! optical axis's tilt off the plane perpendicular to the secondary (the cone). The mount's frame
//! is placed in NWU by the base, the ideal base `B₀` turned by the tilt.

use crate::linalg::{
    M3, V3, cross, dot, mul_mm, mul_mv, rot_x, rot_y, rot_z, rotation, unit, wrap_pi, wrap_tau,
};

/// The rate of the Earth's rotation angle, rad per second of UT1: 2π × 1.00273781191135448 turns a
/// day (IERS Conventions 2010, eq. 5.15). The simulation's time is UT1 seconds.
pub const EARTH_ROTATION_RATE: f64 = std::f64::consts::TAU * 1.002_737_811_911_354_5 / 86_400.0;

/// The kind of mount: it fixes the base and what the axes are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MountKind {
    /// θ₁ the azimuth, from the north through the east; θ₂ the altitude.
    AltAz,
    /// θ₁ the hour angle, westwards; θ₂ the declination on the `Normal` side, `π − δ` on the
    /// `Flipped` side (θ₁ then `H + π`). It flips at the meridian.
    GermanEq,
    /// The same axes as the German EQ, on its `Normal` side always: it never flips.
    ForkEq,
}

/// The two solutions of an EQ for one sight, told apart by the declination axis's angle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PierSide {
    /// cos θ₂ ≥ 0: θ₁ = H, θ₂ = δ.
    Normal,
    /// cos θ₂ < 0: θ₁ = H + π, θ₂ = π − δ.
    Flipped,
}

/// Where and when.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Site {
    /// rad, north positive, in [−π/2, π/2].
    pub latitude: f64,
    /// rad, east positive.
    pub longitude: f64,
    /// rad, the Greenwich sidereal angle at t = 0: it pins the simulation's time on the sky. The
    /// local sidereal angle is `gmst_at_zero + longitude + EARTH_ROTATION_RATE·t`.
    pub gmst_at_zero: f64,
}

/// The errors of the geometry; all rad, all 0 for a perfect mount.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Geometry {
    /// The primary axis's tilt. Alt-az: `[towards the north, towards the east]`, the azimuth
    /// axis's top leaning that way. EQ: `[upwards, towards the east]`, the polar axis above the
    /// celestial pole, then east of it, both as angles on the sky (the polar error).
    pub tilt: [f64; 2],
    /// The cone, `c`: positive moves the sight towards increasing θ₁, by `c / cos θ₂`.
    pub cone: f64,
    /// The non-perpendicularity of the axes, `np`: positive moves the sight towards decreasing θ₁,
    /// by `np · tan θ₂`.
    pub non_perpendicularity: f64,
    /// The tube's flexure: the sight sags towards the horizon by `flexure · cos h`, h its altitude.
    pub flexure: f64,
}

impl Geometry {
    pub const PERFECT: Geometry = Geometry {
        tilt: [0.0; 2],
        cone: 0.0,
        non_perpendicularity: 0.0,
        flexure: 0.0,
    };
}

/// A sight on the sky, at an instant.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sight {
    /// rad, [0, 2π): the right ascension, in the frame of date (no precession, nutation,
    /// aberration or refraction: see the README).
    pub ra: f64,
    /// rad, [−π/2, π/2].
    pub dec: f64,
    /// rad, (−π, π], westwards.
    pub hour_angle: f64,
    /// rad, [0, 2π), from the north through the east.
    pub azimuth: f64,
    /// rad, [−π/2, π/2].
    pub altitude: f64,
    /// rad, (−π, π]: the position angle, from the north through the east, of the camera's « up »,
    /// the direction of increasing θ₂ across the field. 0 where the north is undefined (the pole).
    pub position_angle: f64,
}

/// The geometry fixed at construction.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Model {
    pub(crate) kind: MountKind,
    lst0: f64,
    /// B₀ turned by the tilt.
    base: M3,
    /// B₀.
    ideal: M3,
    /// The equatorial frame of date in NWU: columns Q (H = 0, δ = 0), W (H = 6 h), P (the north
    /// celestial pole). It is its own inverse.
    eq: M3,
    pole: V3,
    cone: f64,
    np: f64,
    flexure: f64,
}

impl Model {
    pub(crate) fn new(kind: MountKind, site: &Site, g: &Geometry) -> Self {
        let (sp, cp) = site.latitude.sin_cos();
        let eq = [[-sp, 0.0, cp], [0.0, 1.0, 0.0], [cp, 0.0, sp]];
        let q = [-sp, 0.0, cp];
        let (ideal, tilt) = match kind {
            // Columns N, E, U: θ₁ the azimuth from the north through the east.
            MountKind::AltAz => {
                let b0 = [[1.0, 0.0, 0.0], [0.0, -1.0, 0.0], [0.0, 0.0, 1.0]];
                // R_y(β) brings the zenith towards the north, R_x(γ) towards the east.
                (b0, mul_mm(&rot_x(g.tilt[1]), &rot_y(g.tilt[0])))
            }
            // Columns Q, W, P: θ₁ the hour angle, θ₂ the declination.
            MountKind::GermanEq | MountKind::ForkEq => {
                // R_y(−a) brings the pole towards the zenith; the rotation by −m about Q moves it
                // east by m on the sky.
                (eq, mul_mm(&rotation(q, -g.tilt[1]), &rot_y(-g.tilt[0])))
            }
        };
        Model {
            kind,
            lst0: site.gmst_at_zero + site.longitude,
            base: mul_mm(&tilt, &ideal),
            ideal,
            eq,
            pole: [cp, 0.0, sp],
            cone: g.cone,
            np: g.non_perpendicularity,
            flexure: g.flexure,
        }
    }

    /// The local sidereal angle at `t`, rad, unwrapped.
    pub(crate) fn lst(&self, t: f64) -> f64 {
        self.lst0 + EARTH_ROTATION_RATE * t
    }

    /// The sight and the camera's up, unit vectors in NWU, for the axis angles `theta`: through
    /// the mount's errors (tilt, cone, non-perpendicularity, not the flexure) or through the ideal
    /// geometry.
    pub(crate) fn pointing(&self, theta: [f64; 2], errors: bool) -> (V3, V3) {
        let (cone, np, base) = if errors {
            (self.cone, self.np, &self.base)
        } else {
            (0.0, 0.0, &self.ideal)
        };
        let m = mul_mm(&rot_z(theta[0]), &mul_mm(&rot_x(np), &rot_y(-theta[1])));
        let m = mul_mm(base, &m);
        let (sc, cc) = cone.sin_cos();
        (mul_mv(&m, [cc, sc, 0.0]), mul_mv(&m, [0.0, 0.0, 1.0]))
    }

    /// The NWU vector `v` at `t` in the sky's frame: x towards (α = 0, δ = 0), z towards the
    /// north celestial pole, y towards α = 6 h. A rotation (`eq` and α = LST − H are both
    /// reflections): cross products keep their meaning.
    pub(crate) fn sky_vector(&self, v: V3, t: f64) -> V3 {
        let e = mul_mv(&self.eq, v);
        let (sl, cl) = self.lst(t).sin_cos();
        [cl * e[0] + sl * e[1], sl * e[0] - cl * e[1], e[2]]
    }

    /// The flexure applied to a sight and its up: both turned towards the horizon by
    /// `flexure · cos h`, about the horizontal axis across the sight. Returns them and the change
    /// of altitude (rad).
    pub(crate) fn flex(&self, s: V3, u: V3) -> (V3, V3, f64) {
        let cos_h = s[0].hypot(s[1]);
        let beta = -self.flexure * cos_h;
        match unit(cross(s, [0.0, 0.0, 1.0])) {
            Some(axis) if beta != 0.0 => {
                let r = rotation(axis, beta);
                let s2 = mul_mv(&r, s);
                let dh = s2[2].clamp(-1.0, 1.0).asin() - s[2].clamp(-1.0, 1.0).asin();
                (s2, mul_mv(&r, u), dh)
            }
            _ => (s, u, 0.0),
        }
    }

    /// The sight on the sky of the NWU vectors `s` (sight) and `u` (up) at `t`.
    pub(crate) fn sight(&self, s: V3, u: V3, t: f64) -> Sight {
        let e = mul_mv(&self.eq, s);
        let hour_angle = e[1].atan2(e[0]);
        let dec = e[2].clamp(-1.0, 1.0).asin();
        let p = self.pole;
        let ps = dot(p, s);
        let north = [p[0] - ps * s[0], p[1] - ps * s[1], p[2] - ps * s[2]];
        // |P × s| = |P − (P·s)s|: the two components share their scale.
        let position_angle = dot(u, cross(p, s)).atan2(dot(u, north));
        Sight {
            ra: wrap_tau(self.lst(t) - hour_angle),
            dec,
            hour_angle: wrap_pi(hour_angle),
            azimuth: wrap_tau((-s[1]).atan2(s[0])),
            altitude: s[2].clamp(-1.0, 1.0).asin(),
            position_angle: wrap_pi(position_angle),
        }
    }

    /// The axis angles that point the ideal mount at (H, δ), on the `Normal` side for an EQ; θ₁
    /// of an alt-az in (−π, π].
    pub(crate) fn ideal_angles(&self, hour_angle: f64, dec: f64) -> [f64; 2] {
        match self.kind {
            MountKind::GermanEq | MountKind::ForkEq => [hour_angle, dec],
            MountKind::AltAz => {
                let (sd, cd) = dec.sin_cos();
                let (sh, ch) = hour_angle.sin_cos();
                let s = mul_mv(&self.eq, [cd * ch, cd * sh, sd]);
                [(-s[1]).atan2(s[0]), s[2].clamp(-1.0, 1.0).asin()]
            }
        }
    }
}

/// The side of an EQ for its declination axis's angle; none for an alt-az.
pub(crate) fn pier_side(kind: MountKind, theta2: f64) -> Option<PierSide> {
    match kind {
        MountKind::AltAz => None,
        MountKind::GermanEq | MountKind::ForkEq => Some(if theta2.cos() >= 0.0 {
            PierSide::Normal
        } else {
            PierSide::Flipped
        }),
    }
}
