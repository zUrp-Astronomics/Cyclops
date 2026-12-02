// SOURCE: cyclops — 4_Firmware/liaison/src/gesture.rs, what the liaison reads of the hand controller's frames
// AUTHOR: engineer
// DATE: 2026-10-17 (:CS# and the family settings, tested: 2026-10-19, #252)
// STATUS: active

//! **The hand controller's gestures, by their effect on the tube** (CT § 13.2), and the frames the
//! relay's guards watch (CT § 0). The liaison sees each relayed frame whole, and its reply; it
//! deduces nothing from a frame's text that it can read back (CT § 13.2, « Comment la liaison le
//! lit »): this module says **which** frame is which gesture, the engine reads back what it did.
//!
//! The paths of the table are the CT § 13.2 rows, in its order; their frames are those the hand
//! controller sends (`TeenAstroSHC/…`, `libraries/TeenAstroLX200io/src/LX200Client.cpp`, cited
//! there).

use crate::lane::Direction;
use crate::time::Setting;

/// What a gesture is, for the target of Cyclops (CT § 13.2, « Ce que fait le démon »).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A goto to a target of the sky, `:MS#` or `:MU#`: accepted (`0`), the target read back is
    /// the target of Cyclops — but in an alignment session of the hand controller (proposition 6);
    /// refused, Cyclops keeps its own.
    GotoSky,
    /// A goto in alt-az, `:MA#`: accepted (`0`), Cyclops lets go.
    GotoElsewhere,
    /// Home `:hC#`, park `:hP#`, the spiral `:M@<n>#` (proposition 8): accepted (`1`), Cyclops lets
    /// go.
    DropOnAccept,
    /// An alignment session of the hand controller opened, `:AA#`, `:A0…#`, `:A*…#`: accepted
    /// (`1`), Cyclops lets go (proposition 6).
    AlignmentOpen,
    /// A move by hand started, `:M<d>#`.
    MoveStart(Direction),
    /// Its release, `:Q<d>#`: the guiding read back at 0 reframes during a holding.
    MoveStop(Direction),
    /// `:Q#`: a goto under way stopped (proposition 7); and every move by hand.
    StopAll,
    /// Nothing for the target: out of the park `:hR#`, the flip `:MF#` (no reply in alt-az,
    /// constat 28).
    Nothing,
    /// Relayed: the tube does not move — syncs, tracking, the pier side, the user position, time
    /// and site, settings, push-to, the other alignment frames. Cyclops keeps its target and its
    /// offset, and reads again.
    Relayed,
}

/// A gesture: the path of CT § 13.2, its kind, and the proposition of CT § 13.3 its row names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Gesture {
    pub name: &'static str,
    pub kind: Kind,
    pub proposition: Option<u8>,
}

const fn g(name: &'static str, kind: Kind, proposition: Option<u8>) -> Option<Gesture> {
    Some(Gesture {
        name,
        kind,
        proposition,
    })
}

/// The gesture a relayed frame is, or none: a reading (`:G…#`, the identification, the polling),
/// a target posed for a goto or a sync to come (`:Sr…`, `:Sd…`, `:Sz…`, `:Sa…`), the rate of the
/// moves (`:R<n>#`), the focuser, the reticule — « rien », in CT § 13.2.
pub fn classify(frame: &[u8]) -> Option<Gesture> {
    use Kind::*;
    let starts = |p: &[u8]| frame.starts_with(p);
    match frame {
        b":MS#" => return g("goto_radec", GotoSky, Some(3)),
        b":MU#" => return g("goto_user", GotoSky, Some(3)),
        b":MA#" => return g("goto_altaz", GotoElsewhere, Some(3)),
        b":hC#" => return g("home", DropOnAccept, None),
        b":hP#" => return g("park", DropOnAccept, None),
        b":hR#" => return g("unpark", Nothing, None),
        b":MF#" => return g("flip", Nothing, None),
        b":CM#" => return g("sync_radec", Relayed, None),
        b":CA#" => return g("sync_altaz", Relayed, None),
        b":CU#" => return g("sync_user", Relayed, None),
        b":CS#" => return g("sync", Relayed, None),
        b":hF#" => return g("sync_home", Relayed, Some(5)),
        b":hO#" => return g("sync_park", Relayed, None),
        b":Q#" => return g("goto_stop", StopAll, Some(7)),
        b":AA#" => return g("aa_session", AlignmentOpen, Some(6)),
        b":SU#" => return g("user_position", Relayed, None),
        b":gs#" | b":gt#" => return g("time_site", Relayed, Some(5)),
        _ => {}
    }
    if let [b':', b'M', d, b'#'] = frame
        && let Some(d) = Direction::from_letter(*d)
    {
        return g("move", MoveStart(d), Some(10));
    }
    if let [b':', b'Q', d, b'#'] = frame
        && let Some(d) = Direction::from_letter(*d)
    {
        return g("move", MoveStop(d), None);
    }
    if starts(b":M@") {
        return g("spiral", DropOnAccept, Some(8));
    }
    if starts(b":T") {
        return g("tracking", Relayed, Some(5));
    }
    if starts(b":A0") || starts(b":A*") {
        return g("alignment", AlignmentOpen, Some(6));
    }
    if starts(b":A") {
        return g("alignment", Relayed, Some(6));
    }
    if starts(b":Sm") {
        return g("pier_side", Relayed, Some(9));
    }
    if starts(b":Sr") || starts(b":Sd") || starts(b":Sz") || starts(b":Sa") {
        return None;
    }
    if starts(b":SL")
        || starts(b":SG")
        || starts(b":SC")
        || starts(b":St")
        || starts(b":Sg")
        || starts(b":Se")
        || starts(b":SXT")
    {
        return g("time_site", Relayed, None);
    }
    if let [b':', b'W', b'0'..=b'3', b'#'] = frame {
        return g("time_site", Relayed, Some(5));
    }
    if starts(b":EM") {
        return g("push_to", Relayed, None);
    }
    if restarts_board(frame) {
        return g("restart", Relayed, Some(12));
    }
    if starts(b":S") || starts(b":h") || starts(b":E") || starts(b":$") {
        return g("settings", Relayed, None);
    }
    None
}

/// `:MS#`, `:MA#`, `:MU#`: the gotos the relay does not pass while a goto is read (proposition
/// 3).
pub fn is_goto(frame: &[u8]) -> bool {
    matches!(frame, b":MS#" | b":MA#" | b":MU#")
}

/// A frame after which the board restarts (CT § 0, garde « redémarrage de la carte » ;
/// `Command.cpp:123-124`): `:$!#`, `:S!n#`, `:SXME,…#`, `:SXEE,…#`, `:SXOI,…#`, `:$$#`.
pub fn restarts_board(frame: &[u8]) -> bool {
    frame == b":$!#"
        || frame == b":$$#"
        || frame.starts_with(b":S!")
        || frame.starts_with(b":SXME,")
        || frame.starts_with(b":SXEE,")
        || frame.starts_with(b":SXOI,")
}

/// What a relayed frame makes the liaison read again before its next publication (CT § 0, garde
/// « réglages ») : `(settings and site, model)`. After a setting, the site, the time, park and home
/// (`:S…`, `:W…`, `:g…`, `:h…`, `:T…`, `:$…`), the settings and the site; after an alignment or a
/// sync (`:A…`, `:C…`), and after those that touch the model (`:S…`, `:W…`, `:g…`, `:h…`), the
/// model too.
pub fn rereads(frame: &[u8]) -> (bool, bool) {
    if frame.len() < 3 || frame[0] != b':' {
        return (false, false);
    }
    let family = frame[1];
    (
        matches!(family, b'S' | b'W' | b'g' | b'h' | b'T' | b'$'),
        matches!(family, b'A' | b'S' | b'W' | b'g' | b'h' | b'C'),
    )
}

/// A relayed frame that may change a point of the commissioning
/// (`7_Docs/contrat-mise-en-service.md` § 3.3) or the configuration the liaison publishes:
/// `:SXM…#`, the motors' configuration, the microsteps among it; `:T1#`, `:T2#`, the tracking compensation; `:SXTP…#`, the GNSS time of the
/// patch 0006; `:$…#`, the EEPROM cleaned or the board restarted.
pub fn may_change_commissioning(frame: &[u8]) -> bool {
    frame.starts_with(b":SXM")
        || matches!(frame, b":T1#" | b":T2#")
        || frame.starts_with(b":SXTP")
        || frame.starts_with(b":$")
}

/// A setting of the time or the date, relayed and replied `1` (proposition 1 ; the table of
/// `7_Docs/contrat-socket-liaison.md` § 8).
pub fn time_setting(frame: &[u8]) -> Option<Setting> {
    let starts = |p: &[u8]| frame.starts_with(p);
    if starts(b":SXT0") || starts(b":SL") {
        Some(Setting::Time)
    } else if starts(b":SXT1") || starts(b":SC") {
        Some(Setting::Date)
    } else if starts(b":SXT2") || frame == b":gt#" || frame == b":gs#" {
        Some(Setting::DateAndTime)
    } else {
        None
    }
}

/// The identification readings of the hand controller, in its order (`TeenAstroMountStatus.cpp:
/// 197-210`): `:GVP#`, `:GVN#`, `:GVD#`, `:GVB#`, `:GVb#`. Its index, for one of them.
pub fn identification(frame: &[u8]) -> Option<usize> {
    [&b":GVP#"[..], b":GVN#", b":GVD#", b":GVB#", b":GVb#"]
        .iter()
        .position(|f| *f == frame)
}

/// The syncs that consume a pier side asked for (proposition 9): `:CM#`, `:CA#`, `:CU#` replied
/// `N/A#`, or `:CS#`, which replies nothing.
pub fn consumes_pier_side(frame: &[u8], reply: &[u8]) -> bool {
    matches!(frame, b":CM#" | b":CA#" | b":CU#") && reply == b"N/A#" || frame == b":CS#"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_path_of_ct_13_2_has_its_gesture() {
        let name = |f: &[u8]| classify(f).map(|g| g.name);
        let kind = |f: &[u8]| classify(f).map(|g| g.kind);
        assert_eq!(kind(b":MS#"), Some(Kind::GotoSky));
        assert_eq!(kind(b":MU#"), Some(Kind::GotoSky));
        assert_eq!(kind(b":MA#"), Some(Kind::GotoElsewhere));
        assert_eq!(kind(b":hC#"), Some(Kind::DropOnAccept));
        assert_eq!(kind(b":hP#"), Some(Kind::DropOnAccept));
        assert_eq!(kind(b":hR#"), Some(Kind::Nothing));
        assert_eq!(kind(b":MF#"), Some(Kind::Nothing));
        assert_eq!(name(b":CM#"), Some("sync_radec"));
        assert_eq!(name(b":CA#"), Some("sync_altaz"));
        assert_eq!(name(b":CU#"), Some("sync_user"));
        assert_eq!(name(b":hF#"), Some("sync_home"));
        assert_eq!(name(b":hO#"), Some("sync_park"));
        assert_eq!(classify(b":CS#"), g("sync", Kind::Relayed, None));
        assert_eq!(kind(b":Mn#"), Some(Kind::MoveStart(Direction::N)));
        assert_eq!(kind(b":Qw#"), Some(Kind::MoveStop(Direction::W)));
        assert_eq!(kind(b":Q#"), Some(Kind::StopAll));
        assert_eq!(kind(b":M@2#"), Some(Kind::DropOnAccept));
        assert_eq!(name(b":Te#"), Some("tracking"));
        assert_eq!(name(b":TQ#"), Some("tracking"));
        assert_eq!(kind(b":AA#"), Some(Kind::AlignmentOpen));
        assert_eq!(kind(b":A0#"), Some(Kind::AlignmentOpen));
        assert_eq!(kind(b":A0,r4#"), Some(Kind::AlignmentOpen));
        assert_eq!(kind(b":A*,m#"), Some(Kind::AlignmentOpen));
        assert_eq!(kind(b":A2#"), Some(Kind::Relayed));
        assert_eq!(kind(b":AB#"), Some(Kind::Relayed));
        assert_eq!(name(b":SmW#"), Some("pier_side"));
        assert_eq!(name(b":SU#"), Some("user_position"));
        assert_eq!(name(b":SL21:00:00#"), Some("time_site"));
        assert_eq!(name(b":SC10/14/26#"), Some("time_site"));
        assert_eq!(name(b":W1#"), Some("time_site"));
        assert_eq!(name(b":St+45*00:00#"), Some("time_site"));
        assert_eq!(name(b":Sg+000*00:00#"), Some("time_site"));
        assert_eq!(name(b":gs#"), Some("time_site"));
        assert_eq!(name(b":SXT2,1792094400#"), Some("time_site"));
        assert_eq!(name(b":SXrg,y#"), Some("settings"));
        assert_eq!(name(b":hQ#"), Some("settings"));
        assert_eq!(name(b":S!3#"), Some("restart"));
        assert_eq!(name(b":$!#"), Some("restart"));
        assert_eq!(name(b":EMS#"), Some("push_to"));
        // The family « settings » of CT § 13.2 is every `:S`, `:h`, `:E` and `:$` frame no row
        // above takes: an `:E` that is not push-to, a `:$` that does not restart the board.
        assert_eq!(name(b":EAx#"), Some("settings"));
        assert_eq!(name(b":$X#"), Some("settings"));
        for none in [
            &b":GXAS#"[..],
            b":GVP#",
            b":SrL123.4#",
            b":SdL+45.0#",
            b":Sz120*00:00#",
            b":Sa+45*00'00#",
            b":R3#",
            b":Fa#",
            &[0x06],
        ] {
            assert_eq!(classify(none), None, "{}", String::from_utf8_lossy(none));
        }
    }

    #[test]
    fn the_guards_frames() {
        for f in [
            &b":$!#"[..],
            b":$$#",
            b":S!3#",
            b":SXME,y#",
            b":SXEE,n#",
            b":SXOI,1#",
        ] {
            assert!(restarts_board(f));
        }
        assert!(!restarts_board(b":SXrg,y#"));
        assert_eq!(rereads(b":SXrg,y#"), (true, true));
        assert_eq!(rereads(b":Te#"), (true, false));
        assert_eq!(rereads(b":CM#"), (false, true));
        assert_eq!(rereads(b":A1#"), (false, true));
        assert_eq!(rereads(b":GXAS#"), (false, false));
        assert_eq!(rereads(b":Mn#"), (false, false));
        for frame in [
            &b":SXMMR,8#"[..],
            b":SXMGD,1800000#",
            b":T2#",
            b":T1#",
            b":SXTP,1#",
            b":$$#",
        ] {
            assert!(may_change_commissioning(frame), "{}", frame.escape_ascii());
        }
        for frame in [&b":SXrg,y#"[..], b":Te#", b":TT#", b":GXMMR#", b":SXRd,0#"] {
            assert!(!may_change_commissioning(frame), "{}", frame.escape_ascii());
        }
        assert_eq!(time_setting(b":SL21:00:00#"), Some(Setting::Time));
        assert_eq!(time_setting(b":SXT0,x#"), Some(Setting::Time));
        assert_eq!(time_setting(b":SC10/14/26#"), Some(Setting::Date));
        assert_eq!(time_setting(b":SXT1,x#"), Some(Setting::Date));
        assert_eq!(time_setting(b":SXT2,1#"), Some(Setting::DateAndTime));
        assert_eq!(time_setting(b":gt#"), Some(Setting::DateAndTime));
        assert_eq!(time_setting(b":gs#"), Some(Setting::DateAndTime));
        assert_eq!(time_setting(b":SG-01.0#"), None);
        assert!(is_goto(b":MU#") && !is_goto(b":MF#"));
        assert_eq!(identification(b":GVb#"), Some(4));
        assert!(consumes_pier_side(b":CM#", b"N/A#") && consumes_pier_side(b":CS#", b""));
        assert!(!consumes_pier_side(b":CM#", b""));
    }
}
