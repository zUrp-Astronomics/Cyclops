// SOURCE: cyclops — 4_Firmware/messages/src/version.rs, the protocol's version
// AUTHOR: engineer
// DATE: 2026-10-17 (1.2: 2026-10-18, #163; 1.3: 2026-10-21, #201; 2.0, the setting of the system's clock removed: 2026-10-21, #310)
// STATUS: active

//! The protocol's version, `MAJOR.MINOR`.
//!
//! - **The minor** grows when something is added that an older peer can ignore or refuse by name:
//!   a field, a message an older peer skips, an action (refused `unknown_action` by a publisher
//!   that does not know it), an event kind, a reason (read as [`crate::Reason::Unknown`]).
//! - **The major** grows when a peer of the previous major would misread a message: something
//!   removed, or whose meaning changed. Two peers of different majors do not talk: the publisher
//!   answers the client's `hello` with a `goodbye` whose reason is `incompatible_version`, and
//!   closes.

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

/// The version of the protocol this crate speaks.
/// `1.3` (#201): `1.2` with the mount type's name (`mount_type_name` of the status) and the state
/// `mount_type`, what is verified on it; H3 no longer `broken` (the mount type blocks nothing).
/// `2.0` (#310): `1.3` without the setting of the system's clock — the event `system_clock` and the
/// fields `setting`, `last_set_at_ns`, `last_set_utc` of the time's `system_clock` removed. A
/// removal is a major (`7_Docs/contrat-socket-liaison.md` § 10.7): a client of `1.x` is closed at
/// its `hello`.
/// `2.1` (#363): the reading of the commissioning — the state `commissioning` without its
/// operation, the action `mount.read_commissioning`, the event `commissioning_read`
/// (`7_Docs/contrat-socket-liaison.md` § 4.9). The first action added in a minor of `2.x`: a client
/// of `2.0` is answered `unknown_action` for it.
/// `2.2` (#370): the configuration of the board — the state `configuration`, the event
/// `configuration_changed` (`7_Docs/contrat-socket-liaison.md` §§ 3.1, 3.2); the commissioning
/// reads its microsteps in the same `:GXCS#`, its names unchanged.
/// `2.3` (#395): the cancellation of the opening that stays due — the field `cancel_due` of the
/// state `rate_offset`, the event `rate_offset_cancel_due` — and `time.system_clock.last_error`,
/// which says a failed removal of the origin's file as well as a failed write
/// (`7_Docs/contrat-socket-liaison.md` §§ 3.1, 4.5, 8).
/// `2.4` (#394): the bounds of the liaison's clients — the reason `over_limit`, the events
/// `client_refused` and `client_closed`, the state `socket`; in the state `relay`, `queued_peak`,
/// `outbox_peak_bytes`, `closed_not_reading`, `nodelay_failures`, `nodelay_error`; in the events
/// of the relay, `count` (`handset_refused`), `cause` (`handset_disconnected`), `nodelay_error`
/// (`handset_connected`) (`7_Docs/contrat-socket-liaison.md` §§ 2, 3.3, 10).
pub const PROTOCOL: Version = Version { major: 2, minor: 4 };

/// A protocol version, written `MAJOR.MINOR` on the wire.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Version {
    pub major: u16,
    pub minor: u16,
}

impl Version {
    /// Whether a peer speaking `other` can talk with a peer speaking `self`: the same major.
    pub fn compatible(self, other: Version) -> bool {
        self.major == other.major
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}", self.major, self.minor)
    }
}

impl FromStr for Version {
    type Err = String;

    fn from_str(s: &str) -> Result<Version, String> {
        let (major, minor) = s
            .split_once('.')
            .ok_or_else(|| format!("version {s:?}: MAJOR.MINOR expected"))?;
        let number = |part: &str| {
            part.parse::<u16>()
                .map_err(|_| format!("version {s:?}: MAJOR.MINOR expected"))
        };
        Ok(Version {
            major: number(major)?,
            minor: number(minor)?,
        })
    }
}

impl TryFrom<String> for Version {
    type Error = String;

    fn try_from(s: String) -> Result<Version, String> {
        s.parse()
    }
}

impl From<Version> for String {
    fn from(v: Version) -> String {
        v.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_version_reads_and_writes_major_dot_minor() {
        assert_eq!("1.4".parse::<Version>(), Ok(Version { major: 1, minor: 4 }));
        assert_eq!(Version { major: 2, minor: 0 }.to_string(), "2.0");
        assert!("1".parse::<Version>().is_err());
        assert!("1.x".parse::<Version>().is_err());
    }

    #[test]
    fn the_same_major_is_compatible_another_is_not() {
        let v = |major, minor| Version { major, minor };
        assert!(v(1, 0).compatible(v(1, 7)));
        assert!(!v(1, 0).compatible(v(2, 0)));
    }
}
