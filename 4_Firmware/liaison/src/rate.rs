// SOURCE: cyclops — 4_Firmware/liaison/src/rate.rs, what the liaison keeps of the rate offset
// AUTHOR: engineer
// DATE: 2026-10-18 (#163, K4; RateKeeper::last_posed removed: 2026-10-19, #252)
// STATUS: active

//! **The rate offset, as the liaison keeps it** (CT § 6.4 ; `7_Docs/contrat-socket-liaison.md`
//! § 4.5): whose the offset read is, the lease, the mark « en vol », the last pose, and what is
//! published of them. The sequences on the line — the pose, the cancellation, the lease's end, the
//! opening — are the engine's (`engine/rate.rs`); this module holds no line.
//!
//! - **The owner**, after every valid `:GXAS#`: `cyclops` when bytes 68 and 76 are, to the bit,
//!   what the liaison's last pose may have left there; `other` when they are something else, not
//!   zero; `none` when both are zero. [I] « May have left »: each frame of the liaison that answered
//!   leaves its value; a frame whose exchange failed may or may not have been run by the board, so
//!   both its value and the one before stay possible until a reading tells. Without it, a pose cut by
//!   a lost reply would make the liaison's own offset look like another client's, and neither the
//!   lease nor a cancellation would ever take it back (G4).
//! - **The mark**: a file, written atomically (Q5) before the first frame of every pose, with the
//!   values posed; removed as soon as a reading shows no rate offset of Cyclops — zero, or another
//!   client's. It survives a restart of the liaison, not of the Pi (`/run`).
//! - **The lease**: renewed by each pose for `‹bail décalage›`, closed by a cancellation.
//! - **The cancellation due** (CT § 6.4, « À l'ouverture »): a cancellation of the opening, by the
//!   mark or the signature, that ends without a reading of zero stays due, under the cause that
//!   opened it, until zero is read or a pose of Cyclops replaces it. Meanwhile any non-zero rate
//!   offset read is Cyclops's — the rule of the opening, prolonged — so the judgement of the owner
//!   neither ends it nor removes the mark; and the mark carries it, written when it begins if it
//!   is not there (the signature's case), so that it survives a loss of the session and a restart
//!   of the liaison. The engine tries it again at most once per `‹période de reprise›`.

use std::fs;
use std::path::PathBuf;
use std::time::Duration;

use cyclops_messages::Readback;
use cyclops_messages::liaison::{
    MountStatus, RateCancelCause, RateCancelDue, RateOffsetState, RateOwner, RatePose, RateReadback,
};
use serde_json::json;

use crate::frame::{Rate, hex, ra_readback};
use crate::time::write_atomic;

fn ns(d: Duration) -> u64 {
    u64::try_from(d.as_nanos()).unwrap_or(u64::MAX)
}

/// Bytes 68 and 76 of a reading, as the liaison publishes them.
pub fn readback(readback: Readback, s: &MountStatus) -> RateReadback {
    RateReadback {
        reading: readback.reading,
        at_ns: readback.at_ns,
        ra_rate: s.rate_ra,
        dec_rate: s.rate_dec,
        ra_hex: hex(s.rate_ra.to_bits()),
        dec_hex: hex(s.rate_dec.to_bits()),
        tracking: s.tracking,
        mode: s.tracking_mode,
    }
}

/// Both rates read are zero.
pub fn zero(s: &MountStatus) -> bool {
    s.rate_ra == 0.0 && s.rate_dec == 0.0
}

/// What a frame of the liaison did to an axis, as its reply tells.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Taken {
    /// Replied `1`: the board holds the value.
    Yes,
    /// Replied `0` (`:SXRd` without the compensation on both axes): nothing changed.
    No,
    /// The exchange failed: the board may or may not have run it.
    Unknown,
}

/// A cancellation of the opening, due until zero is read or a pose of Cyclops replaces it.
#[derive(Debug)]
struct CancelDue {
    cause: RateCancelCause,
    since: Duration,
    attempts: u64,
    last_attempt: Duration,
    /// Why the last attempt failed; none while the first runs: the obligation is said once a
    /// cancellation has failed, not before.
    last_failure: Option<String>,
    next: Duration,
}

/// The rate offset the liaison keeps.
#[derive(Debug)]
pub struct RateKeeper {
    mark_path: Option<PathBuf>,
    mark: bool,
    mark_error: Option<String>,
    /// The values of byte 68 the liaison's frames may have left (ρ read back, CT § 4.9).
    ra: Vec<u64>,
    /// The values of byte 76 they may have left.
    dec: Vec<u64>,
    owner: Option<RateOwner>,
    readback: Option<RateReadback>,
    last_pose: Option<RatePose>,
    lease_until: Option<Duration>,
    due: Option<CancelDue>,
    /// An operation of the liaison is writing: the readings it makes meanwhile are not judged
    /// for the owner; its own readback is.
    pub busy: bool,
}

impl RateKeeper {
    /// A keeper whose mark is the file `mark_path`, if given; a mark left by the previous run of
    /// the liaison is taken as it is.
    pub fn new(mark_path: Option<PathBuf>) -> RateKeeper {
        let mark = mark_path.as_ref().is_some_and(|p| p.exists());
        RateKeeper {
            mark_path,
            mark,
            mark_error: None,
            ra: Vec::new(),
            dec: Vec::new(),
            owner: None,
            readback: None,
            last_pose: None,
            lease_until: None,
            due: None,
            busy: false,
        }
    }

    pub fn mark(&self) -> bool {
        self.mark
    }

    pub fn owner(&self) -> Option<RateOwner> {
        self.owner
    }

    pub fn lease_until(&self) -> Option<Duration> {
        self.lease_until
    }

    /// Ends the lease: a cancellation asked for, or the lease's end dealt with.
    pub fn close_lease(&mut self) {
        self.lease_until = None;
    }

    /// The owner of `s`'s rates, against what the liaison's frames may have left; while a
    /// cancellation is due, any non-zero offset is Cyclops's (the rule of the opening, prolonged).
    pub fn owner_of(&self, s: &MountStatus) -> RateOwner {
        if zero(s) {
            RateOwner::None
        } else if self.due.is_some()
            || self.ra.contains(&s.rate_ra.to_bits()) && self.dec.contains(&s.rate_dec.to_bits())
        {
            RateOwner::Cyclops
        } else {
            RateOwner::Other
        }
    }

    /// A reading the owner is not judged on: during the opening, or while an operation of the
    /// liaison writes.
    pub fn note(&mut self, rb: Readback, s: &MountStatus) {
        self.readback = Some(readback(rb, s));
    }

    /// A reading judged: the owner after it, and the owner before. The mark is removed when the
    /// reading shows no rate offset of Cyclops (CT § 6.4); zero read ends a cancellation due.
    pub fn observe(&mut self, rb: Readback, s: &MountStatus) -> (Option<RateOwner>, RateOwner) {
        self.readback = Some(readback(rb, s));
        if zero(s) {
            self.due = None;
        }
        let before = self.owner;
        let owner = self.owner_of(s);
        if owner == RateOwner::Cyclops {
            // The reading tells which of the values possible the board holds.
            self.ra = vec![s.rate_ra.to_bits()];
            self.dec = vec![s.rate_dec.to_bits()];
        } else {
            self.remove_mark();
        }
        self.owner = Some(owner);
        (before, owner)
    }

    /// Before the first frame of a pose: the mark written with the values posed, the lease
    /// renewed until `lease_until`, the pose kept. A cancellation due ends: the pose replaces it,
    /// under its new lease.
    pub fn pose(&mut self, pose: RatePose, lease_until: Duration) {
        // The pose goes all the same if the mark is not written: without it, an opening after a
        // restart of the liaison still knows its δ by the signature (CT § 6.4, « À l'ouverture »).
        self.write_mark(json!({
            "id": pose.id,
            "posed": pose.posed,
            "ra_hex": Rate::canonical(pose.posed.ra_rate).map(Rate::hex),
            "dec_hex": Rate::canonical(pose.posed.dec_rate).map(Rate::hex),
        }));
        self.due = None;
        self.last_pose = Some(pose);
        self.lease_until = Some(lease_until);
    }

    fn write_mark(&mut self, body: serde_json::Value) {
        let Some(path) = &self.mark_path else {
            return;
        };
        let bytes = serde_json::to_vec(&body).expect("a mark encodes");
        match write_atomic(path, &bytes) {
            Ok(()) => {
                self.mark = true;
                self.mark_error = None;
            }
            Err(e) => {
                self.mark = path.exists();
                self.mark_error = Some(format!("{}: {e}", path.display()));
            }
        }
    }

    /// The cause of the cancellation due, if one is.
    pub fn cancel_due(&self) -> Option<RateCancelCause> {
        self.due.as_ref().map(|d| d.cause)
    }

    /// When the cancellation due may be tried again: once one has failed, `‹période de reprise›`
    /// after the end of the last.
    pub fn cancel_due_at(&self) -> Option<Duration> {
        self.due
            .as_ref()
            .filter(|d| d.last_failure.is_some())
            .map(|d| d.next)
    }

    /// A cancellation of the opening, or of the obligation, starts at `now`: due from now on, under
    /// `cause` if none was due already (a due one keeps the cause that opened it).
    pub fn cancel_begins(&mut self, cause: RateCancelCause, now: Duration) {
        let due = self.due.get_or_insert(CancelDue {
            cause,
            since: now,
            attempts: 0,
            last_attempt: now,
            last_failure: None,
            next: now,
        });
        due.attempts += 1;
        due.last_attempt = now;
    }

    /// The last cancellation ended without zero read, for `failure`: still
    /// due, tried again at `next` at the earliest. True when it is the obligation's first failure:
    /// the mark is then written, if it is not there, with the reading the cancellation was decided
    /// on (`before`), so that the obligation survives a loss of the session and a restart of the
    /// liaison; a mark that cannot be written leaves the obligation in memory, its error said.
    pub fn cancel_failed(
        &mut self,
        failure: String,
        next: Duration,
        before: &RateReadback,
    ) -> bool {
        let Some(due) = self.due.as_mut() else {
            return false;
        };
        let first = due.last_failure.is_none();
        due.last_failure = Some(failure);
        due.next = next;
        let cause = due.cause;
        if first && !self.mark {
            self.write_mark(json!({
                "cancel_due": cause,
                "ra_hex": before.ra_hex,
                "dec_hex": before.dec_hex,
            }));
        }
        first
    }

    /// The last reading, as published.
    pub fn last_readback(&self) -> Option<&RateReadback> {
        self.readback.as_ref()
    }

    /// `:SXRr` posed `rho`, with what its reply tells.
    pub fn wrote_ra(&mut self, rho: Rate, taken: Taken) {
        wrote(&mut self.ra, ra_readback(rho), taken);
    }

    /// `:SXRd` posed `delta`, with what its reply tells.
    pub fn wrote_dec(&mut self, delta: Rate, taken: Taken) {
        wrote(&mut self.dec, delta.bits(), taken);
    }

    /// The board restarted: it holds no rate offset any more.
    pub fn board_restarted(&mut self) {
        self.ra.clear();
        self.dec.clear();
    }

    fn remove_mark(&mut self) {
        if !self.mark {
            return;
        }
        if let Some(path) = &self.mark_path {
            match fs::remove_file(path) {
                Ok(()) => self.mark_error = None,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => self.mark_error = None,
                Err(e) => self.mark_error = Some(format!("{}: {e}", path.display())),
            }
        }
        self.mark = false;
    }

    /// The lease left at `now`.
    pub fn lease_left(&self, now: Duration) -> Option<Duration> {
        self.lease_until.map(|until| until.saturating_sub(now))
    }

    /// The state, as published.
    pub fn state(&self, now: Duration) -> RateOffsetState {
        RateOffsetState {
            readback: self.readback.clone(),
            owner: self.owner,
            last_pose: self.last_pose.clone(),
            lease_ns: self.lease_left(now).map(ns),
            mark: self.mark,
            mark_error: self.mark_error.clone(),
            cancel_due: self.due.as_ref().and_then(|d| {
                Some(RateCancelDue {
                    cause: d.cause,
                    since_ns: ns(d.since),
                    attempts: d.attempts,
                    last_attempt_ns: ns(d.last_attempt),
                    last_failure: d.last_failure.clone()?,
                    next_attempt_ns: ns(d.next),
                })
            }),
        }
    }
}

fn wrote(values: &mut Vec<u64>, value: u64, taken: Taken) {
    match taken {
        Taken::Yes => *values = vec![value],
        Taken::No => {}
        Taken::Unknown => {
            if !values.contains(&value) {
                values.push(value);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cyclops_messages::liaison::Rates;

    fn status(ra: f64, dec: f64) -> MountStatus {
        let raw = [0u8; 102];
        let mut s = crate::gxas::Gxas { raw }.status();
        s.rate_ra = ra;
        s.rate_dec = dec;
        s
    }

    /// What the board reads back after `:SXRr` posed `rho` (CT § 4.9).
    fn back(rho: Rate) -> f64 {
        f64::from_bits(ra_readback(rho))
    }

    fn rb(n: u64) -> Readback {
        Readback {
            reading: n,
            at_ns: n,
        }
    }

    #[test]
    fn the_owner_is_what_the_last_pose_may_have_left() {
        let mut k = RateKeeper::new(None);
        assert_eq!(k.owner_of(&status(0.0, 0.0)), RateOwner::None);
        assert_eq!(k.owner_of(&status(0.5, 0.0)), RateOwner::Other);
        let rho = Rate::canonical(0.25).unwrap();
        let delta = Rate::SIGNATURE;
        k.wrote_ra(rho, Taken::Yes);
        k.wrote_dec(delta, Taken::Yes);
        let ours = status(back(rho), delta.value());
        assert_eq!(k.owner_of(&ours), RateOwner::Cyclops);
        // To the bit: ρ itself, not as the board reads it back, is not Cyclops's.
        assert_ne!(back(rho), rho.value());
        assert_eq!(
            k.owner_of(&status(rho.value(), delta.value())),
            RateOwner::Other
        );
        // A second pose whose :SXRd was lost: the board holds the new ρ with the old δ, or both.
        let rho2 = Rate::canonical(0.5).unwrap();
        let delta2 = Rate::canonical(2.0).unwrap();
        k.wrote_ra(rho2, Taken::Yes);
        k.wrote_dec(delta2, Taken::Unknown);
        assert_eq!(
            k.owner_of(&status(back(rho2), delta.value())),
            RateOwner::Cyclops
        );
        assert_eq!(
            k.owner_of(&status(back(rho2), delta2.value())),
            RateOwner::Cyclops
        );
        assert_eq!(
            k.owner_of(&status(back(rho), delta.value())),
            RateOwner::Other,
            ":SXRr answered: the old ρ is gone"
        );
        // The reading tells which.
        k.observe(rb(1), &status(back(rho2), delta2.value()));
        assert_eq!(
            k.owner_of(&status(back(rho2), delta.value())),
            RateOwner::Other
        );
        // :SXRd answered 0: δ unchanged.
        k.wrote_dec(Rate::canonical(3.0).unwrap(), Taken::No);
        assert_eq!(
            k.owner_of(&status(back(rho2), delta2.value())),
            RateOwner::Cyclops
        );
    }

    #[test]
    fn the_mark_is_written_before_the_pose_and_removed_when_no_offset_of_cyclops_is_read() {
        let dir = std::env::temp_dir().join(format!("cyclops-rate-mark-{}", std::process::id()));
        let path = dir.join("run").join("mark.json");
        let _ = fs::remove_dir_all(&dir);
        let mut k = RateKeeper::new(Some(path.clone()));
        assert!(!k.mark());
        let posed = Rates {
            ra_rate: Rate::canonical(0.1).unwrap().value(),
            dec_rate: Rate::SIGNATURE.value(),
        };
        k.pose(
            RatePose {
                id: 1,
                requested: Rates {
                    ra_rate: 0.1,
                    dec_rate: 0.0,
                },
                posed,
                at_ns: 0,
            },
            Duration::from_secs(5),
        );
        assert!(k.mark() && path.exists());
        assert!(
            RateKeeper::new(Some(path.clone())).mark(),
            "a new run finds it"
        );
        k.wrote_ra(Rate::canonical(0.1).unwrap(), Taken::Yes);
        k.wrote_dec(Rate::SIGNATURE, Taken::Yes);
        k.observe(
            rb(1),
            &status(back(Rate::canonical(0.1).unwrap()), posed.dec_rate),
        );
        assert!(k.mark(), "Cyclops's offset read: the mark stays");
        let (before, after) = k.observe(rb(2), &status(0.0, 0.0));
        assert_eq!((before, after), (Some(RateOwner::Cyclops), RateOwner::None));
        assert!(!k.mark() && !path.exists());
        assert_eq!(
            k.lease_left(Duration::from_secs(2)),
            Some(Duration::from_secs(3))
        );
        let _ = fs::remove_dir_all(&dir);
    }
}
