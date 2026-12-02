// SOURCE: cyclops — 4_Firmware/lx200/src/sim.rs, the simulated position of the trial E-3
// AUTHOR: engineer
// DATE: 2026-10-17
// STATUS: active

//! The simulated position the server reads for the trial E-3: no mount behind, no camera.
//!
//! - It starts at a position given at launch, J2000.
//! - A goto is refused under the minimum altitude (`1` to the app), computed at the system's time
//!   from the site given at launch; otherwise it takes the position to the target in a simulated
//!   time ([`SimMount::slew`]), along the short way in right ascension, linearly; `:D#` says the
//!   goto is under way meanwhile. A new goto starts from where the position is.
//! - `:Q#` stops the position where it is.
//! - `:CM#` measures the offset it would take — target minus position served, both J2000 — and
//!   applies nothing.
//! - The arrows and speeds do nothing: the server writes them in its journal.
//! - Its type of mount ([`SimMount::mount_type`]) is alt-azimuth unless set otherwise: the ACK and
//!   `:GW#` answer from it; nothing else of the simulation depends on it.

use std::time::Duration;

use crate::astro::{self, Equatorial};
use crate::mount::{GotoRefusal, Motion, Mount, MountType, Now, Site, SyncReport};

/// A goto under way.
#[derive(Debug, Clone, Copy)]
struct Slew {
    from: Equatorial,
    to: Equatorial,
    start: std::time::Instant,
}

/// The simulated position.
#[derive(Debug, Clone)]
pub struct SimMount {
    position: Equatorial,
    site: Site,
    /// How long a goto takes.
    pub slew: Duration,
    /// The minimum altitude of a target, degrees.
    pub minimum_altitude_deg: f64,
    /// The type of mount served: [`MountType::AltAz`] by default (`--mount-type`).
    pub mount_type: MountType,
    current: Option<Slew>,
}

impl SimMount {
    pub fn new(
        start: Equatorial,
        site: Site,
        slew: Duration,
        minimum_altitude_deg: f64,
    ) -> SimMount {
        SimMount {
            position: start,
            site,
            slew,
            minimum_altitude_deg,
            mount_type: MountType::AltAz,
            current: None,
        }
    }

    /// The same simulation, serving `mount_type`.
    pub fn with_mount_type(mut self, mount_type: MountType) -> SimMount {
        self.mount_type = mount_type;
        self
    }

    /// Moves the position along the goto under way, up to `now`.
    fn advance(&mut self, now: Now) {
        let Some(s) = self.current else { return };
        let elapsed = now.instant.saturating_duration_since(s.start);
        if elapsed >= self.slew {
            self.position = s.to;
            self.current = None;
            return;
        }
        let t = elapsed.as_secs_f64() / self.slew.as_secs_f64();
        let dra = astro::wrap180(s.to.ra_deg - s.from.ra_deg);
        self.position = Equatorial::new(
            s.from.ra_deg + dra * t,
            s.from.dec_deg + (s.to.dec_deg - s.from.dec_deg) * t,
        );
    }

    /// The altitude of a J2000 position, now, at the site (precessed to the date).
    pub fn altitude_deg(&self, target: Equatorial, unix: f64) -> f64 {
        let jd = astro::julian_date(unix);
        let of_date = astro::j2000_to_date(target, jd);
        let lst = astro::lst_deg(jd, self.site.longitude_east_deg);
        astro::alt_az(of_date, lst, self.site.latitude_deg).0
    }
}

impl Mount for SimMount {
    fn mount_type(&self) -> MountType {
        self.mount_type
    }

    fn position(&mut self, now: Now) -> Option<Equatorial> {
        self.advance(now);
        Some(self.position)
    }

    fn slewing(&mut self, now: Now) -> bool {
        self.advance(now);
        self.current.is_some()
    }

    fn goto(&mut self, target: Equatorial, now: Now) -> Result<(), GotoRefusal> {
        self.advance(now);
        let altitude_deg = self.altitude_deg(target, now.unix);
        if altitude_deg < self.minimum_altitude_deg {
            return Err(GotoRefusal::BelowMinimumAltitude {
                altitude_deg,
                minimum_deg: self.minimum_altitude_deg,
            });
        }
        if self.slew.is_zero() {
            self.position = target;
            self.current = None;
        } else {
            self.current = Some(Slew {
                from: self.position,
                to: target,
                start: now.instant,
            });
        }
        Ok(())
    }

    fn abort(&mut self, now: Now) -> bool {
        self.advance(now);
        self.current.take().is_some()
    }

    fn sync(&mut self, target: Equatorial, now: Now) -> SyncReport {
        self.advance(now);
        let (dra_arcsec, ddec_arcsec) = target.offset_arcsec(self.position);
        SyncReport::Measured {
            dra_arcsec,
            ddec_arcsec,
            applied: false,
        }
    }

    fn motion(&mut self, _motion: Motion, _now: Now) {}

    fn site(&self) -> Site {
        self.site
    }

    fn describe(&self) -> String {
        format!(
            "simulated position (no mount): RA {:.6}° Dec {:+.6}° J2000 at start, goto in {:.1} s, minimum altitude {:+.1}°, site {:+.6}° N {:+.6}° E",
            self.position.ra_deg,
            self.position.dec_deg,
            self.slew.as_secs_f64(),
            self.minimum_altitude_deg,
            self.site.latitude_deg,
            self.site.longitude_east_deg
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    fn now(instant: Instant, unix: f64) -> Now {
        Now { instant, unix }
    }

    #[test]
    fn a_goto_takes_the_position_to_the_target_in_its_time() {
        let site = Site {
            latitude_deg: 48.85,
            longitude_east_deg: 2.35,
        };
        let mut m = SimMount::new(
            Equatorial::new(350.0, 10.0),
            site,
            Duration::from_secs(10),
            -90.0,
        );
        let t0 = Instant::now();
        let unix = 1_792_000_000.0;
        m.goto(Equatorial::new(10.0, 30.0), now(t0, unix)).unwrap();
        assert!(m.slewing(now(t0 + Duration::from_secs(5), unix)));
        let mid = m.position(now(t0 + Duration::from_secs(5), unix)).unwrap();
        // The short way: through 0°, not through 180°.
        assert!(
            (mid.ra_deg - 0.0).abs() < 1e-9 || (mid.ra_deg - 360.0).abs() < 1e-9,
            "{mid:?}"
        );
        assert!((mid.dec_deg - 20.0).abs() < 1e-9);
        assert!(!m.slewing(now(t0 + Duration::from_secs(10), unix)));
        assert_eq!(
            m.position(now(t0 + Duration::from_secs(11), unix)),
            Some(Equatorial::new(10.0, 30.0))
        );
    }

    #[test]
    fn its_mount_type_is_alt_azimuth_unless_set() {
        let site = Site {
            latitude_deg: 48.85,
            longitude_east_deg: 2.35,
        };
        let m = SimMount::new(Equatorial::new(0.0, 0.0), site, Duration::ZERO, 0.0);
        assert_eq!(m.mount_type(), MountType::AltAz);
        for t in MountType::ALL {
            assert_eq!(m.clone().with_mount_type(t).mount_type(), t);
        }
    }

    #[test]
    fn a_target_under_the_minimum_altitude_is_refused() {
        let site = Site {
            latitude_deg: 48.85,
            longitude_east_deg: 2.35,
        };
        let mut m = SimMount::new(Equatorial::new(0.0, 0.0), site, Duration::from_secs(1), 0.0);
        // The south celestial pole is never above the horizon of Paris.
        let refusal = m.goto(
            Equatorial::new(0.0, -89.0),
            now(Instant::now(), 1_792_000_000.0),
        );
        assert!(
            matches!(refusal, Err(GotoRefusal::BelowMinimumAltitude { .. })),
            "{refusal:?}"
        );
    }

    #[test]
    fn a_target_exactly_at_the_minimum_altitude_is_accepted() {
        // The refusal is for a target *under* the minimum (README, `:MS#`): at it, the goto goes.
        let site = Site {
            latitude_deg: 48.85,
            longitude_east_deg: 2.35,
        };
        let (target, unix) = (Equatorial::new(150.0, 20.0), 1_792_000_000.0);
        let probe = SimMount::new(Equatorial::new(0.0, 0.0), site, Duration::ZERO, 0.0);
        let altitude = probe.altitude_deg(target, unix);
        let mut m = SimMount::new(Equatorial::new(0.0, 0.0), site, Duration::ZERO, altitude);
        assert_eq!(m.goto(target, now(Instant::now(), unix)), Ok(()));
        let mut m = SimMount::new(
            Equatorial::new(0.0, 0.0),
            site,
            Duration::ZERO,
            altitude + 1e-9,
        );
        assert!(m.goto(target, now(Instant::now(), unix)).is_err());
    }
}
