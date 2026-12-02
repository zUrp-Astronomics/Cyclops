// SOURCE: cyclops — 4_Firmware/liaison/src/residue.rs, what the lone # of the opening made the board say
// AUTHOR: engineer
// DATE: 2026-10-17
// STATUS: active

//! The lone `#` of the opening (D5, step 1) runs whatever start of frame the board's buffer held
//! — the residue of a frame cut by a power failure of the Pi (CT § 2.6) — and the board answers it
//! on its channel. What the liaison receives then says what may have run (degradation F6, S10):
//! [`classify`] gives the candidates, the readings that follow the opening (`:GXAS#`, `:GXAn#`)
//! say which. The liaison publishes it; what to do of a sync or an alignment session that ran is
//! the pointing's (points 3 and 5).

use serde::Serialize;

/// What a reply to the lone `#` says may have run (degradation F6).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Class {
    /// Nothing: a refused `:CM`, a refused alignment form (`:A0,`, `:A0,r`, `:A3` outside a star
    /// session), a start without a command — or no residue at all.
    Silent,
    /// `N/A#`: an accepted `:CM`, a sync on the target of the moment.
    SyncRan,
    /// `1`: an accepted target (`:SrL`, `:SdL`, `:Sz`, `:Sa`), an alignment command (`:A0,r<n>`,
    /// `:A0`, `:A<k>`, `:AB`, `:AW`), or a `:MA` refused with code 1.
    TargetOrAlignmentOrClimbRefused,
    /// `0`: a refused truncated `:Sz` or `:Sa`, or an accepted `:MA` — a goto launched.
    PoseRefusedOrGotoLaunched,
    /// Another character, `2` to `?`: a refused `:MA`, with its code.
    ClimbRefused,
    /// A value ended by `#`: a truncated reading.
    TruncatedReading,
    /// Anything else.
    Unrecognised,
}

/// Classifies what the board sent after the lone `#`.
pub fn classify(reply: &[u8]) -> Class {
    match reply {
        [] => Class::Silent,
        b"N/A#" => Class::SyncRan,
        b"1" => Class::TargetOrAlignmentOrClimbRefused,
        b"0" => Class::PoseRefusedOrGotoLaunched,
        [c] if (b'2'..=b'?').contains(c) => Class::ClimbRefused,
        [.., b'#'] => Class::TruncatedReading,
        _ => Class::Unrecognised,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_reply_of_f6_has_its_class() {
        assert_eq!(classify(b""), Class::Silent);
        assert_eq!(classify(b"N/A#"), Class::SyncRan);
        assert_eq!(classify(b"1"), Class::TargetOrAlignmentOrClimbRefused);
        assert_eq!(classify(b"0"), Class::PoseRefusedOrGotoLaunched);
        assert_eq!(classify(b"5"), Class::ClimbRefused);
        assert_eq!(classify(b";"), Class::ClimbRefused);
        assert_eq!(classify(b"TeenAstro#"), Class::TruncatedReading);
        assert_eq!(classify(b"#"), Class::TruncatedReading);
        assert_eq!(classify(b"xy"), Class::Unrecognised);
    }
}
