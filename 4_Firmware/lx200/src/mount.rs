// SOURCE: cyclops — 4_Firmware/lx200/src/mount.rs, the boundary between the server and what it asks
// AUTHOR: engineer
// DATE: 2026-10-17
// STATUS: active

//! The boundary between the server and the state it serves (E8 § 4: no frame of an app reaches the
//! board; the server reads and writes the daemon's state only).
//!
//! The server knows the LX200 side: the frames, the formats, the precision and the epoch of each
//! connection, the targets posed by each, the held target. Everything else it asks a [`Mount`]:
//! the type of the mount, where the tube points, whether a goto is under way, a goto, an abort, a
//! sync, the arrows and speeds, the site. Every position crossing this boundary is **J2000**, the internal epoch.
//!
//! For the trial E-3 the [`Mount`] is [`crate::sim::SimMount`], a simulated position. At point 3 of
//! the daemon's plan the daemon puts behind the same trait its resolved position, its goto with
//! re-centring and its sync of the eye–tube offset; the server does not change.

use std::time::Instant;

use crate::astro::Equatorial;

/// The instant of a request: the monotonic clock's, for durations, and the system's (Unix time,
/// UTC), for the sky.
#[derive(Debug, Clone, Copy)]
pub struct Now {
    pub instant: Instant,
    pub unix: f64,
}

/// The site, in degrees: latitude positive north, longitude positive **east**.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Site {
    pub latitude_deg: f64,
    pub longitude_east_deg: f64,
}

/// Why a goto is refused. The server answers `:MS#` with `1` for the first, `2` for any other (E8
/// § 4.2: no other code, any other resets Stellarium for 10 s); the reason goes to the journal.
#[derive(Debug, Clone, PartialEq)]
pub enum GotoRefusal {
    /// The target is under the minimum altitude.
    BelowMinimumAltitude { altitude_deg: f64, minimum_deg: f64 },
    /// Any other reason (too high, no resolution yet, the mount silent...).
    Other(String),
}

/// What a sync of the eye–tube offset (`:CM#`) did.
#[derive(Debug, Clone, PartialEq)]
pub enum SyncReport {
    /// The offset measured, target minus position served, in arcseconds: right ascension on the
    /// sky (× cos δ), declination. `applied`: whether the mount took it.
    Measured {
        dra_arcsec: f64,
        ddec_arcsec: f64,
        applied: bool,
    },
    /// Why none could be measured.
    Impossible(String),
}

/// A direction of the arrows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    North,
    South,
    East,
    West,
}

/// A speed of the arrows: `:RG#` guiding, `:RC#` centring, `:RM#` finding, `:RS#` the maximum, or
/// TeenAstro's indices `:R0#` to `:R4#` (`RG` is 0; E8 § 2.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rate {
    Guide,
    Centre,
    Find,
    Max,
    Index(u8),
}

/// The arrows and their speed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Motion {
    Start(Direction),
    Stop(Direction),
    Rate(Rate),
}

/// The type of a mount, as the TeenAstro board knows it (`MountTypes.h:21`, under
/// `fake-mount/upstream/TeenAstroMainUnit/`: `MOUNT_TYPE_GEM`, `_FORK`, `_ALTAZM`, `_FORK_ALT`).
/// The server answers the ACK and `:GW#` from it, with the board's letters ([`MountType::letter`]).
/// TeenAstro's `MOUNT_UNDEFINED` (`L`) is not one: a mount Cyclops serves has a type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MountType {
    /// A German equatorial mount, `MOUNT_TYPE_GEM`.
    GermanEquatorial,
    /// An equatorial fork, `MOUNT_TYPE_FORK`.
    Fork,
    /// An alt-azimuth mount, `MOUNT_TYPE_ALTAZM`.
    AltAz,
    /// An alt-azimuth fork, `MOUNT_TYPE_FORK_ALT`.
    ForkAltAz,
}

impl MountType {
    /// Every type, in the board's order.
    pub const ALL: [MountType; 4] = [
        MountType::GermanEquatorial,
        MountType::Fork,
        MountType::AltAz,
        MountType::ForkAltAz,
    ];

    /// The letter the board answers to the ACK and as the first byte of `:GW#`
    /// (`TeenAstroMainUnit/Command_ACK.cpp:11-27`, `Command_G.cpp:267-275`): `A` for both
    /// alt-azimuth types, `P` for the equatorial fork, `G` for the German mount.
    pub fn letter(self) -> u8 {
        match self {
            MountType::AltAz | MountType::ForkAltAz => b'A',
            MountType::Fork => b'P',
            MountType::GermanEquatorial => b'G',
        }
    }

    /// Its name, as `--mount-type` takes it and the journal writes it.
    pub fn name(self) -> &'static str {
        match self {
            MountType::GermanEquatorial => "gem",
            MountType::Fork => "fork",
            MountType::AltAz => "altaz",
            MountType::ForkAltAz => "fork-alt",
        }
    }

    /// The type of a name ([`MountType::name`]).
    pub fn from_name(name: &str) -> Option<MountType> {
        MountType::ALL.into_iter().find(|t| t.name() == name)
    }
}

/// What the server asks. Positions are J2000.
pub trait Mount: Send {
    /// The type of the mount: the ACK and the first byte of `:GW#`.
    fn mount_type(&self) -> MountType;
    /// Where the tube points, as served to the apps; `None` before there is anything to serve.
    fn position(&mut self, now: Now) -> Option<Equatorial>;
    /// Whether a goto (with its re-centring) is under way: `:D#`.
    fn slewing(&mut self, now: Now) -> bool;
    /// A goto to `target`, accepted or refused. A goto under way is abandoned and the new one
    /// started (E8 § 4.2: a new `:MS#` is absorbed).
    fn goto(&mut self, target: Equatorial, now: Now) -> Result<(), GotoRefusal>;
    /// `:Q#`: abandons the goto under way, stops the arrows; returns whether a goto was under way.
    /// Nothing else is undone (Stellarium sends `:Q#` before every goto and every sync).
    fn abort(&mut self, now: Now) -> bool;
    /// `:CM#`: the sync of the eye–tube offset on `target`, never passed to the board.
    fn sync(&mut self, target: Equatorial, now: Now) -> SyncReport;
    /// The arrows and their speed.
    fn motion(&mut self, motion: Motion, now: Now);
    /// The site served by `:Gt#`, `:Gg#`, and used for the altitude.
    fn site(&self) -> Site;
    /// One line saying what this mount is, for the journal.
    fn describe(&self) -> String;
}
